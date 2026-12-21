//! `<template>` からの実体化と、束縛点への直接書き込み（wasm32 配線層）。
//!
//! HTML のパース入口は [`ParsedTemplate::new`] の 1 か所で、入力は core の
//! [`Template`]（コンパイル時定数）だけ。動的な値は [`BoundValue`] を受ける
//! [`TemplateInstance`] の `set`・`set_at`・`clear` からのみ、テキストは `nodeValue`、属性は `setAttribute` で書く。
//! 一括作成（`row_batch`）の値は `RowRecord` が記録し、JS 1 関数が Text の `nodeValue` へだけ書く。
//! DOM は読み戻さない（前回値は Rust 側が持つ）。判定は `template_slot` を使う。
//! 実行時の文字列を HTML や静的部分として受ける経路は無い（根拠は crate doc「テンプレート経路の
//! 入力境界」の doctest と `tests/template_runtime_boundary.rs`）。

use crate::form_safe::{append_child, is_equal_node, replace_child, step, tag_name, Dir};
use crate::row_record::RowPrev;
use crate::template_list::{TemplateList, TemplateListError};
use crate::template_slot::{
    drop_prev, find_slot, find_slot_at, flatten_plan, is_rcdata_tag, needs_clear, needs_write,
    read_prev, set_prev, walk_plan, walk_visit, Span, SpanSlot, WalkStep,
};
use fandhe_frontend_core::{BindKind, Binding, BoundValue, Template};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlInputElement as InputField, HtmlTemplateElement, Node};

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// 属性へ書けない値なら `true`（`on*`・危険な URL・不正な `srcset`）。
///
/// [`BoundValue`] の検証に加え、属性 sink の直前でも同じ判定を名前で行う二重の fail-closed。
/// 種別（`Attr`/`UrlAttr`）に依らず属性名で判定する。
fn is_attr_write_rejected(name: &str, value: &str) -> bool {
    fandhe_frontend_core::is_event_handler_attr(name)
        || (fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value))
        || (name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value))
}

/// 1 回だけパースした雛形。`instantiate` で複製して使う。
///
/// `Clone` は JS ハンドルと走査手順の共有で、再パースしない。
#[derive(Clone)]
pub struct ParsedTemplate {
    template: Template,
    root: Element,
    plan: Rc<[WalkStep]>,
    /// 雛形のどこかに `<form>` がある（一括作成の対象外。走査は部品の名前に隠されない `prototype` の getter で行う）。
    has_form: bool,
}

/// 雛形の HTML に `<form>`・`<form ` がある。
///
/// 前提: `html()` は `<` を本文・属性値ではエスケープし、タグ名は小文字なので、この 2 つはタグの開始だけに現れる。
/// `str::contains` は検索器のコードを持ち込み配布物が増えるので、バイト列の窓で調べる。
fn has_form_tag(markup: &str) -> bool {
    markup
        .as_bytes()
        .windows(6)
        .any(|w| w.starts_with(b"<form") && matches!(w.last(), Some(b'>' | b' ')))
}

impl ParsedTemplate {
    /// `template.html()` を `<template>` へ 1 回だけパースする。ルートが単一要素でなければ `Err`。
    ///
    /// 引数は `Template` だけで、実行時の `&str`/`String` を受ける経路は無い。
    pub fn new(document: &Document, template: Template) -> Result<Self, JsValue> {
        let el = document.create_element("template")?;
        let tpl: HtmlTemplateElement = el
            .dyn_into()
            .map_err(|_| err("template: not a template element"))?;
        tpl.set_inner_html(template.html());
        let content = tpl.content();
        let first = content
            .first_child()
            .ok_or_else(|| err("template: empty content"))?;
        let has_form = has_form_tag(template.html());
        // `form` を含む雛形は、部品の名前が `nextSibling` を隠し得るので `prototype` の getter で辿る。
        if step(has_form, &first, Dir::NextSibling).is_some() {
            return Err(err("template: multiple roots"));
        }
        let root = first
            .dyn_into::<Element>()
            .map_err(|_| err("template: root is not an element"))?;
        let plan = walk_plan(template.bindings()).into();
        Ok(Self {
            template,
            root,
            plan,
            has_form,
        })
    }

    /// 雛形のどこかに `<form>` がある。
    pub(crate) fn has_form(&self) -> bool {
        self.has_form
    }

    /// 一括作成できる雛形（束縛がすべて Text・置き場なし・どこにも `form` がない）なら、平坦化した走査手順。
    /// 呼ぶたびに作る。行の実体の大きさを変えないため、ここには保持しない。
    pub(crate) fn batch_plan(&self) -> Option<Vec<u32>> {
        let text_only = self
            .template
            .bindings()
            .iter()
            .all(|b| b.kind() == BindKind::Text);
        // `form` は中の部品の `name`・`id` が自分の `ownerDocument`・`nextSibling` などを隠し、複製とたどりが壊れる。
        if text_only && !self.has_form && self.template.rows_path().is_none() {
            flatten_plan(&self.plan)
        } else {
            None
        }
    }

    /// 複製元の根。
    pub(crate) fn proto(&self) -> &Element {
        &self.root
    }

    /// JS が型を確かめて返した `[根, Text...]` の並びと前回値から、`recs` と同数の実体を組み立てる。
    /// 個数か前回値の範囲が合わなければ `Err`。
    pub(crate) fn batch_instances<'a>(
        &self,
        mut nodes: impl ExactSizeIterator<Item = Node>,
        recs: impl ExactSizeIterator<Item = RowPrev<'a>>,
        out: &mut Vec<TemplateInstance>,
    ) -> Result<(), JsValue> {
        let count = || err("template: batch node count mismatch");
        if nodes.len() != recs.len() * (self.template.bindings().len() + 1) {
            return Err(count());
        }
        for rec in recs {
            let root = nodes.next().ok_or_else(count)?.unchecked_into::<Element>();
            let (prev_buf, spans) = rec.into_prev().map_err(|_| mismatch())?;
            let mut slots = Vec::with_capacity(spans.len());
            for prev in spans {
                slots.push(Slot {
                    target: SlotTarget::Text(nodes.next().ok_or_else(count)?),
                    prev,
                });
            }
            out.push(TemplateInstance {
                template: self.template,
                root,
                slots,
                prev_buf,
                slot: None,
                child: None,
            });
        }
        Ok(())
    }

    /// 元の雛形。
    pub fn template(&self) -> Template {
        self.template
    }

    /// 雛形を複製し、全束縛点を解決する。解決できなければ `Err`（fail-closed）。
    pub fn instantiate(&self) -> Result<TemplateInstance, JsValue> {
        let root = self
            .root
            .clone_node_with_deep(true)?
            .dyn_into::<Element>()
            .map_err(|_| err("template: clone is not an element"))?;
        let slots = self.resolve_all(&root)?;
        let slot = resolve_rows_slot(&self.template, &root, self.has_form)?;
        Ok(TemplateInstance {
            template: self.template,
            root,
            slots,
            prev_buf: String::new(),
            slot,
            child: None,
        })
    }

    /// `root` の文書。`form` を含む雛形では、`root` の `ownerDocument` が部品に隠され得るので、ウィンドウの文書を使う。
    fn owner_document(&self, root: &Element) -> Result<Document, JsValue> {
        let document = if self.has_form {
            web_sys::window().and_then(|w| w.document())
        } else {
            root.owner_document()
        };
        document.ok_or_else(|| err("template: no owner document"))
    }

    /// 全束縛点を走査手順で解決し、`Slot` を直接組み立てる。束縛ごとに型を確かめ、位置か型が合わなければ `Err`。
    /// 型確認は走査と交互に行うが、どちらの失敗でも DOM には触れず `Err` になる。
    /// `form` を含む雛形は `prototype` の getter で辿り、含まない雛形の走査は変えない。
    fn resolve_all(&self, root: &Element) -> Result<Vec<Slot>, JsValue> {
        let form = self.has_form;
        self.resolve_with(
            root,
            |n| step(form, n, Dir::FirstChild),
            |n| step(form, n, Dir::NextSibling),
        )
    }

    fn resolve_with(
        &self,
        root: &Element,
        first_child: impl Fn(&Node) -> Option<Node>,
        next_sibling: impl Fn(&Node) -> Option<Node>,
    ) -> Result<Vec<Slot>, JsValue> {
        let bindings = self.template.bindings();
        let mut slots = Vec::with_capacity(bindings.len());
        walk_visit(
            &self.plan,
            Node::from(root.clone()),
            first_child,
            next_sibling,
            |i, n| {
                let b = bindings
                    .get(i)
                    .ok_or_else(|| err("template: binding path out of range"))?;
                slots.push(Slot {
                    target: typed(n.clone(), b)?,
                    prev: None,
                });
                Ok(())
            },
            || err("template: binding path out of range"),
        )?;
        Ok(slots)
    }

    /// 描画済みの SSR の `root` を部分木全体の等価（`isEqualNode`）で検証して採用する。
    /// - 前提: `values[i]` は `bindings()[i]` の値（`None` は属性なし・テキスト空）
    /// - 戻り値: 完全一致なら前回値を `values` で初期化した `Ok(Some)`、不一致は `Ok(None)`（呼び出し側が作り直す）
    /// - エラー: 個数の不一致・別の束縛の値
    /// - 副作用: `root` へは core のハイドレーション契約の 2 種の補正（空コメント→空 Text、
    ///   `textarea`/`title` への空 Text 追加）だけを行い、表示は変わらない
    pub fn adopt(
        &self,
        root: &Element,
        values: &[Option<BoundValue<'_, '_>>],
    ) -> Result<Option<TemplateInstance>, JsValue> {
        let bindings = self.template.bindings();
        let expected = self.expected_with(values)?;
        let document = self.owner_document(root)?;
        for b in bindings {
            if b.kind() == BindKind::Text
                && !normalize_empty_text(&document, root, b, self.has_form)?
            {
                return Ok(None);
            }
        }
        if !is_equal_node(self.has_form, root, expected.root()) {
            return Ok(None);
        }
        let (slots, prev_buf) = self.adopted_slots(root, values)?;
        Ok(Some(TemplateInstance {
            template: self.template,
            root: root.clone(),
            slots,
            prev_buf,
            slot: resolve_rows_slot(&self.template, root, self.has_form)?,
            child: None,
        }))
    }

    /// 子一覧（`rows` の置き場）つきの SSR の `root` を、親・子の行ごとの値で採用する。
    ///
    /// - 前提: `values` は親の、`rows[i]` は子の `i` 行目の値列。`keys` は子の行のキー列で `rows` と同順
    /// - 戻り値: 部分木全体の等価（`isEqualNode`）を 1 回だけ確かめ、一致なら親と各子の行の前回値を
    ///   初期化した `Ok(Some)`、不一致（行数・要素の並び・内容）は `Ok(None)`（呼び出し側が作り直す）
    /// - エラー: 入れ子の不可（`Template::nest_check`）・個数や対応の不一致・キー列の検証失敗
    pub fn adopt_nested<'b, 'v, K, R>(
        &self,
        root: &Element,
        values: &[Option<BoundValue<'_, '_>>],
        child: &ParsedTemplate,
        keys: &[K],
        rows: &[R],
    ) -> Result<Option<TemplateInstance>, JsValue>
    where
        K: AsRef<str>,
        R: AsRef<[Option<BoundValue<'b, 'v>>]>,
    {
        self.template
            .nest_check(&child.template)
            .map_err(|_| err("template: invalid nesting"))?;
        if keys.len() != rows.len() {
            return Err(err("template: key count mismatch"));
        }
        // DOM の補正より前に検証し、不正なキー列では DOM に触れず `Err` を返す。
        TemplateList::check_keys(keys).map_err(|e| err(&e.to_string()))?;
        let bindings = self.template.bindings();
        let expected = self.expected_with(values)?;
        let document = self.owner_document(root)?;
        for b in bindings {
            if b.kind() == BindKind::Text
                && !normalize_empty_text(&document, root, b, self.has_form)?
            {
                return Ok(None);
            }
        }
        let Ok(Some(slot)) = resolve_rows_slot(&self.template, root, self.has_form) else {
            return Ok(None);
        };
        let mut row_roots = Vec::with_capacity(rows.len());
        let form = self.has_form || child.has_form;
        let mut node = step(form, &slot, Dir::FirstChild);
        while let Some(n) = node {
            let Ok(el) = n.clone().dyn_into::<Element>() else {
                return Ok(None);
            };
            row_roots.push(el);
            node = step(form, &n, Dir::NextSibling);
        }
        if row_roots.len() != rows.len() {
            return Ok(None);
        }
        let expected_slot = expected
            .slot
            .clone()
            .ok_or_else(|| err("template: no rows slot"))?;
        for (el, r) in row_roots.iter().zip(rows) {
            for b in child.template.bindings() {
                if b.kind() == BindKind::Text
                    && !normalize_empty_text(&document, el, b, child.has_form)?
                {
                    return Ok(None);
                }
            }
            let row = child.expected_with(r.as_ref())?;
            append_child(form, &expected_slot, row.root())?;
        }
        if !is_equal_node(form, root, expected.root()) {
            return Ok(None);
        }
        let (slots, prev_buf) = self.adopted_slots(root, values)?;
        let mut instances = Vec::with_capacity(rows.len());
        for (el, r) in row_roots.iter().zip(rows) {
            let (slots, prev_buf) = child.adopted_slots(el, r.as_ref())?;
            instances.push(TemplateInstance {
                template: child.template,
                root: el.clone(),
                slots,
                prev_buf,
                slot: None,
                child: None,
            });
        }
        let list = TemplateList::from_adopted(slot.clone(), child.clone(), keys, instances)
            .map_err(|e| match e {
                TemplateListError::Dom(v) => v,
                other => err(&other.to_string()),
            })?;
        Ok(Some(TemplateInstance {
            template: self.template,
            root: root.clone(),
            slots,
            prev_buf,
            slot: Some(slot),
            child: Some(Box::new(list)),
        }))
    }

    /// 雛形から作り、値（`None` の属性は外し、テキストは空）を書いた期待木の行。
    fn expected_with(
        &self,
        values: &[Option<BoundValue<'_, '_>>],
    ) -> Result<TemplateInstance, JsValue> {
        let bindings = self.template.bindings();
        if values.len() != bindings.len() {
            return Err(err("template: value count mismatch"));
        }
        let mut expected = self.instantiate()?;
        for (b, v) in bindings.iter().zip(values) {
            match v {
                Some(v) if v.binding() == b => {
                    expected.set(*v)?;
                }
                Some(_) => return Err(err("template: value does not belong to its binding")),
                None => match b.kind() {
                    BindKind::Text => {
                        if let Some(empty) = b.checked("") {
                            expected.set(empty)?;
                        }
                    }
                    _ => expected.clear(b)?,
                },
            }
        }
        Ok(expected)
    }

    /// 採用した `root` の束縛点を解決し、前回値を `values` で初期化する。
    fn adopted_slots(
        &self,
        root: &Element,
        values: &[Option<BoundValue<'_, '_>>],
    ) -> Result<(Vec<Slot>, String), JsValue> {
        let bindings = self.template.bindings();
        let mut slots = self.resolve_all(root)?;
        let mut buf = String::new();
        for (i, (b, v)) in bindings.iter().zip(values).enumerate() {
            let init = match (v, b.kind()) {
                (Some(v), _) => Some(v.as_str()),
                (None, BindKind::Text) => Some(""),
                (None, _) => None,
            };
            if let Some(text) = init {
                set_prev(&mut buf, &mut slots, i, text).map_err(|_| mismatch())?;
            }
        }
        Ok((slots, buf))
    }

    /// 同じ雛形（静的 HTML と束縛点が一致）なら `true`。
    pub(crate) fn same_as(&self, other: &ParsedTemplate) -> bool {
        self.template.html() == other.template.html()
            && self.template.bindings() == other.template.bindings()
    }
}

/// 置き場へルートからの子インデックス列で降りる。置き場が無い雛形は `None`、
/// 辿れない・要素でないなら `Err`（fail-closed）。
fn resolve_rows_slot(
    template: &Template,
    root: &Element,
    form: bool,
) -> Result<Option<Element>, JsValue> {
    let Some(path) = template.rows_path() else {
        return Ok(None);
    };
    let mut node: Node = root.clone().into();
    for &idx in path {
        let mut c = step(form, &node, Dir::FirstChild);
        for _ in 0..idx {
            c = c.and_then(|x| step(form, &x, Dir::NextSibling));
        }
        node = c.ok_or_else(|| err("template: rows slot path out of range"))?;
    }
    node.dyn_into::<Element>()
        .map(Some)
        .map_err(|_| err("template: rows slot is not an element"))
}

/// テキスト束縛の位置にある空コメントを空の Text へ置き換える（`textarea`/`title` では Text が
/// 無ければ足す）。位置まで辿れなければ `false`（採用できない）。
fn normalize_empty_text(
    document: &Document,
    root: &Element,
    binding: &Binding,
    form: bool,
) -> Result<bool, JsValue> {
    let path = binding.path();
    let Some((&last, parents)) = path.split_last() else {
        return Ok(false);
    };
    let mut parent: Node = root.clone().into();
    for &idx in parents {
        let mut child = step(form, &parent, Dir::FirstChild);
        for _ in 0..idx {
            child = child.and_then(|c| step(form, &c, Dir::NextSibling));
        }
        match child {
            Some(c) => parent = c,
            None => return Ok(false),
        }
    }
    let mut child = step(form, &parent, Dir::FirstChild);
    for _ in 0..last {
        child = child.and_then(|c| step(form, &c, Dir::NextSibling));
    }
    match child {
        Some(c) => {
            if c.node_type() == Node::COMMENT_NODE && c.node_value().as_deref() == Some("") {
                replace_child(form, &parent, &document.create_text_node(""), &c)?;
            }
        }
        None => {
            let rcdata = parent
                .dyn_ref::<Element>()
                .is_some_and(|e| is_rcdata_tag(&tag_name(form, e)));
            if rcdata && last == 0 {
                // 親は `textarea`・`title`（`form` ではない）ので、通常の呼び出しのまま。
                parent.append_child(&document.create_text_node(""))?;
            }
        }
    }
    Ok(true)
}

enum SlotTarget {
    Text(Node),
    Element(Element),
}

struct Slot {
    target: SlotTarget,
    prev: Option<Span>,
}

impl SpanSlot for Slot {
    fn span_mut(&mut self) -> &mut Option<Span> {
        &mut self.prev
    }
}

fn mismatch() -> JsValue {
    err("template: prev state mismatch")
}

/// 解決したノードの型を確かめる（fail-closed）。`nodeType` の Text は Text インターフェースに限られる。
fn typed(node: Node, binding: &Binding) -> Result<SlotTarget, JsValue> {
    match binding.kind() {
        BindKind::Text => {
            if node.node_type() == Node::TEXT_NODE {
                Ok(SlotTarget::Text(node))
            } else {
                Err(err("template: binding is not a text node"))
            }
        }
        BindKind::Attr(_) | BindKind::UrlAttr(_) => node
            .dyn_into::<Element>()
            .map(SlotTarget::Element)
            .map_err(|_| err("template: binding is not an element")),
    }
}

/// 複製済みの 1 件。挿入・移動は呼び出し側が行う。
pub struct TemplateInstance {
    template: Template,
    root: Element,
    slots: Vec<Slot>,
    /// 各 `slots[i].prev` の前回値を連結したバッファ（行ごとの確保を 1 つに抑える）。
    prev_buf: String,
    /// 子一覧の置き場の要素（雛形が `rows` を持つとき）。
    slot: Option<Element>,
    /// 置き場を所有する子一覧。行を並べ替えても付いて動くよう、行の実体が持つ。
    /// 子一覧を持たない行の実体を小さくするため、間接参照にする。
    child: Option<Box<TemplateList>>,
}

impl TemplateInstance {
    /// 複製したルート要素。
    pub fn root(&self) -> &Element {
        &self.root
    }

    /// 子一覧の置き場の要素（雛形が `rows` を持つとき）。
    pub fn rows_slot(&self) -> Option<&Element> {
        self.slot.as_ref()
    }

    /// 子一覧（`update_children` の後、または入れ子の採用で作られる）。
    pub fn child_list(&self) -> Option<&TemplateList> {
        self.child.as_deref()
    }

    /// 置き場の子一覧のキー列を揃え、各子の行について `fill(新しい位置, 行)` をちょうど 1 回呼ぶ。
    ///
    /// - 前提: この行の雛形が置き場を持ち、`child` が `Template::nest_check` を通る
    /// - エラー: 置き場が無い・入れ子の不可・子一覧が別の雛形で作られている（`Dom`）、
    ///   キー列の検証失敗（`Key`。DOM は変えない）
    pub fn update_children<K, F>(
        &mut self,
        document: &Document,
        child: &ParsedTemplate,
        keys: &[K],
        fill: F,
    ) -> Result<(), TemplateListError>
    where
        K: AsRef<str>,
        F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
    {
        let slot = self
            .slot
            .clone()
            .ok_or_else(|| TemplateListError::Dom(err("template: no rows slot")))?;
        self.template
            .nest_check(&child.template)
            .map_err(|_| TemplateListError::Dom(err("template: invalid nesting")))?;
        // 子一覧の作成（置き場を空にする）より前に検証し、失敗では DOM も雛形も確定させない。
        TemplateList::check_keys(keys).map_err(TemplateListError::Key)?;
        let list = self
            .child
            .get_or_insert_with(|| Box::new(TemplateList::new(slot, child.clone())));
        if !list.uses_template(child) {
            return Err(TemplateListError::Dom(err(
                "template: child template changed",
            )));
        }
        list.update(document, keys, fill)
    }

    /// 束縛点（文書順）。
    pub fn bindings(&self) -> &'static [Binding] {
        self.template.bindings()
    }

    /// `parsed` と同じテンプレート（静的 HTML と束縛点が一致）から作った行なら `true`。
    pub(crate) fn is_from(&self, parsed: &ParsedTemplate) -> bool {
        self.template.html() == parsed.template.html()
            && self.template.bindings() == parsed.template.bindings()
    }

    /// 検証済みの値を束縛点へ書く。書いたら `true`、同値スキップなら `false`。
    ///
    /// 対応する束縛点が無ければ `Err` で DOM は変えない。URL 属性は同値でも毎回書く。
    /// 属性 sink の直前の再検証に落ちた値は書かず、その属性を外して `Err` を返す。
    ///
    /// 引数は検証済みの `BoundValue` だけで、未検証の `&str` を書く経路は無い。
    pub fn set(&mut self, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {
        let idx = find_slot(self.template.bindings(), value.binding())
            .ok_or_else(|| err("template: unknown binding"))?;
        self.apply_slot(idx, value)
    }

    /// `set` と同じ書き込みをする。`index` は `bindings()` 上の位置の目安。
    ///
    /// その位置の束縛が `value.binding()` と値で等しければ探索を省き、違えば `set` と同じく探し直す。
    /// 結果・エラー・DOM への作用は `set` と同じ。
    pub fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {
        let idx = find_slot_at(self.template.bindings(), index, value.binding())
            .ok_or_else(|| err("template: unknown binding"))?;
        self.apply_slot(idx, value)
    }

    fn apply_slot(&mut self, idx: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {
        let binding = value.binding();
        let slot = self
            .slots
            .get(idx)
            .ok_or_else(|| err("template: unknown binding"))?;
        let next = value.as_str();
        let prev = read_prev(&self.prev_buf, slot.prev).map_err(|_| mismatch())?;
        if !needs_write(binding.kind(), prev, next) {
            return Ok(false);
        }
        match (&slot.target, binding.kind()) {
            (SlotTarget::Text(t), BindKind::Text) => t.set_node_value(Some(next)),
            (SlotTarget::Element(e), BindKind::Attr(name) | BindKind::UrlAttr(name)) => {
                if is_attr_write_rejected(name, next) {
                    e.remove_attribute(name)?;
                    drop_prev(&mut self.prev_buf, &mut self.slots, idx).map_err(|_| mismatch())?;
                    return Err(err("template: attribute value rejected"));
                }
                e.set_attribute(name, next)?;
                sync_input_value(e, name, Some(next));
            }
            _ => return Err(err("template: binding kind mismatch")),
        }
        set_prev(&mut self.prev_buf, &mut self.slots, idx, next).map_err(|_| mismatch())?;
        Ok(true)
    }

    /// 束縛点の値を取り除く（属性は外し、テキストは空にする）。検証不合格の URL を残さないために使う。
    ///
    /// 既に取り除いた状態なら DOM を呼ばない。URL 属性は外部の書き換えを正すため毎回外す。
    pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {
        let idx = find_slot(self.template.bindings(), binding)
            .ok_or_else(|| err("template: unknown binding"))?;
        let slot = self
            .slots
            .get(idx)
            .ok_or_else(|| err("template: unknown binding"))?;
        let prev = read_prev(&self.prev_buf, slot.prev).map_err(|_| mismatch())?;
        if !needs_clear(binding.kind(), prev) {
            return Ok(());
        }
        match (&slot.target, binding.kind()) {
            (SlotTarget::Text(t), BindKind::Text) => {
                t.set_node_value(Some(""));
                set_prev(&mut self.prev_buf, &mut self.slots, idx, "").map_err(|_| mismatch())?;
            }
            (SlotTarget::Element(e), BindKind::Attr(name) | BindKind::UrlAttr(name)) => {
                e.remove_attribute(name)?;
                sync_input_value(e, name, None);
                drop_prev(&mut self.prev_buf, &mut self.slots, idx).map_err(|_| mismatch())?;
            }
            _ => return Err(err("template: binding kind mismatch")),
        }
        Ok(())
    }
}

/// `input` の `value` 属性束縛を live value にも反映する（属性だけでは入力後の表示が変わらないため）。
/// 検証済みの値を `value` プロパティへ書くだけで、読み戻さない。
///
/// `type="file"` は対象外: 非空の値の代入は `InvalidStateError` を投げ、`set_value` は例外を `Result` で返せない。
fn sync_input_value(el: &web_sys::Element, name: &str, value: Option<&str>) {
    if !name.eq_ignore_ascii_case("value") {
        return;
    }
    if let Some(input) = el.dyn_ref::<InputField>() {
        if input.type_().eq_ignore_ascii_case("file") {
            return;
        }
        input.set_value(value.unwrap_or(""));
    }
}

#[cfg(test)]
mod tests {
    use super::{is_attr_write_rejected, ParsedTemplate};
    use crate::row_record::RunRec;
    use fandhe_frontend_core::{template, Template};
    use wasm_bindgen_test::*;

    const SHAPE: Template = template!("div"("class" = bind)[("p"[text])("a"("href" = bind)[text])]);

    fn parsed() -> (ParsedTemplate, web_sys::Document) {
        let doc = web_sys::window().unwrap().document().unwrap();
        (ParsedTemplate::new(&doc, SHAPE).unwrap(), doc)
    }

    fn el(doc: &web_sys::Document, html: &str) -> web_sys::Element {
        let e = doc.create_element("div").unwrap();
        e.set_inner_html(html);
        e
    }

    #[wasm_bindgen_test]
    fn resolve_all_accepts_matching_shape() {
        let (p, _) = parsed();
        assert_eq!(p.instantiate().unwrap().bindings().len(), 4);
    }

    #[wasm_bindgen_test]
    fn resolve_all_rejects_wrong_node_types_and_ranges() {
        let (p, doc) = parsed();
        // テキスト位置が要素 / 属性位置の要素が無い / 経路が範囲外 / テキスト位置がコメント。
        for html in [
            "<p><b>x</b></p><a>y</a>",
            "<p>x</p>",
            "<p></p><a></a>",
            "<p><!--c--></p><a>y</a>",
            "<p>x</p>text",
        ] {
            let root = el(&doc, html);
            assert!(p.resolve_all(&root).is_err(), "{html}");
        }
        assert!(p.resolve_all(&el(&doc, "<p>x</p><a>y</a>")).is_ok());
    }

    #[wasm_bindgen_test]
    fn batch_instances_rejects_wrong_node_counts_before_taking_any() {
        const ROW: Template = template!("li"[("b"[text])("i"[text])]);
        let doc = web_sys::window().unwrap().document().unwrap();
        let p = ParsedTemplate::new(&doc, ROW).unwrap();
        let mut rec = RunRec::new(p.template().bindings(), 2, 1024);
        rec.end_row().unwrap();
        rec.end_row().unwrap();
        let chunks = rec.finish().unwrap();
        assert_eq!((chunks.len(), chunks[0].rows().len()), (1, 2));
        for (count, ok) in [(0, false), (5, false), (6, true), (7, false), (9, false)] {
            let mut taken = 0;
            let mut out = Vec::new();
            let nodes = (0..count).map(|_| {
                taken += 1;
                doc.create_text_node("").into()
            });
            assert_eq!(
                p.batch_instances(nodes, chunks[0].rows(), &mut out).is_ok(),
                ok,
                "{count}"
            );
            let want = if ok { (6, 2) } else { (0, 0) };
            assert_eq!((taken, out.len()), want, "{count}");
        }
    }

    #[wasm_bindgen_test]
    fn attr_guard_rejects_event_handler_attrs() {
        for name in ["onclick", "ONERROR", "onLoad"] {
            assert!(is_attr_write_rejected(name, "alert(1)"), "{name}");
            assert!(is_attr_write_rejected(name, ""), "{name}");
        }
    }

    #[wasm_bindgen_test]
    fn attr_guard_rejects_unsafe_url_attrs() {
        for (name, v) in [
            ("href", "javascript:alert(1)"),
            ("HREF", " JavaScript:alert(1)"),
            ("src", "data:text/html,<script>alert(1)</script>"),
            ("action", "vbscript:msgbox(1)"),
            ("srcset", "/a.png 1x, javascript:alert(1) 2x"),
        ] {
            assert!(is_attr_write_rejected(name, v), "{name}={v}");
        }
    }

    #[wasm_bindgen_test]
    fn attr_guard_allows_safe_values() {
        for (name, v) in [
            ("href", "/ok"),
            ("href", "https://example.com/"),
            ("srcset", "/a.png 1x, /b.png 2x"),
            ("class", "javascript:alert(1)"),
            ("title", "<script>"),
        ] {
            assert!(!is_attr_write_rejected(name, v), "{name}={v}");
        }
    }
}
