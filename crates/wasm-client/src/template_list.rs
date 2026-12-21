//! 前回のキー列と行ハンドルの表だけで一覧を更新する `TemplateList`（wasm32 配線層）。
//!
//! 差分は `template_keyed::reconcile` が決め、ここはその操作を DOM の書き込みへ写す。
//! 一覧更新の経路では、コンテナ・接続済みの行・その子孫に対する読み出し API
//! （`firstChild`・`nextSibling`・`childNodes`・`textContent`・`getAttribute`・`querySelector*` 等）を呼ばない。
//! 例外は新規行の実体化（`ParsedTemplate::instantiate`、一括作成では JS 1 関数）が、複製直後の未接続ノードを辿ることだけ。
//! 行の値の書き込み口は `TemplateInstance`（`set`・`set_at`・`clear`）と一括作成の `RowRecord` の 2 つで、
//! どちらも検証済みの `BoundValue` だけを受ける（`&str` を DOM へ直接書く口は持たない）。

use crate::form_safe::{insert_before, is_form, is_same_node, remove, step, Dir};
use crate::key_list::KeyList;
use crate::row_batch::{build_run, RowRecord};
use crate::template_dom::{ParsedTemplate, TemplateInstance};
use crate::template_keyed::{reconcile, validate_keys, Host, Ref};
use fandhe_frontend_core::keyed::KeyedListError;
use std::ops::Range;
use wasm_bindgen::JsValue;
use web_sys::{Document, DocumentFragment, Element, Node};

/// [`TemplateList::update`] のエラー。メッセージにキー値を含めない。
#[derive(Debug)]
#[non_exhaustive]
pub enum TemplateListError {
    /// キー列の検証に落ちた。DOM と一覧の状態は変わらない。
    Key(KeyedListError),
    /// DOM 操作または行の書き込みに失敗した。`update` ではコンテナは空になり一覧は空へ戻る
    /// （`from_adopted` では DOM を変えない）。
    Dom(JsValue),
}

impl From<JsValue> for TemplateListError {
    fn from(value: JsValue) -> Self {
        Self::Dom(value)
    }
}

impl From<KeyedListError> for TemplateListError {
    fn from(value: KeyedListError) -> Self {
        Self::Key(value)
    }
}

impl std::fmt::Display for TemplateListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Key(e) => write!(f, "{e}"),
            Self::Dom(_) => f.write_str("template list: DOM operation failed"),
        }
    }
}

impl std::error::Error for TemplateListError {}

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// コンテナ 1 つを所有する keyed 一覧。以後、コンテナの子はこの一覧だけが変える。
///
/// コンテナの末尾に一覧以外の子（退場中のゴーストなど）があっても、行どうしの順序と内容は正しい。
/// - anchor が `None` の挿入・移動は、その子より後ろに入る
/// - 一括消去（N 件から 0 件・前回のキーが 1 つも残らない全置換・[`TemplateList::clear`]）と
///   検証後の失敗（fail-closed）は、コンテナの子をすべて消す
/// - [`TemplateList::from_adopted`] はハイドレーションの時だけ使う
pub struct TemplateList {
    container: Element,
    /// 置き場が `form` か（作成時に 1 回だけ判定。`form` の置き場は `prototype` 経由で操作する）。
    form_container: bool,
    template: ParsedTemplate,
    keys: KeyList,
    rows: Vec<TemplateInstance>,
}

impl TemplateList {
    /// `container` の既存の子を `textContent` の消去で取り除き、所有する。
    pub fn new(container: Element, template: ParsedTemplate) -> Self {
        let form_container = is_form(&container);
        container.set_text_content(Some(""));
        Self {
            container,
            form_container,
            template,
            keys: KeyList::default(),
            rows: Vec::new(),
        }
    }

    /// SSR が描画済みの行を採用して所有する（ハイドレーション用）。
    ///
    /// `rows` は `ParsedTemplate::adopt` で採用した行で、`keys` と同順。キー列の検証に加え、
    /// 件数の一致、全行が `template` から作られたこと、`container` の子が `rows` の根と
    /// 同一の並びであること（この 1 回だけ読み出す）を確かめる。どれかに落ちたら
    /// DOM を変えずに `Err` を返す。
    pub fn from_adopted<K: AsRef<str>>(
        container: Element,
        template: ParsedTemplate,
        keys: &[K],
        rows: Vec<TemplateInstance>,
    ) -> Result<Self, TemplateListError> {
        validate_keys(keys)?;
        if keys.len() != rows.len() || !rows.iter().all(|r| r.is_from(&template)) {
            return Err(TemplateListError::Dom(err("template list: adopt mismatch")));
        }
        // `form` を含む雛形は、部品の名前が `nextSibling` などを隠し得るので `prototype` の getter で辿る。
        // 置き場が `form` のときも、置き場の `firstChild` は部品の名前に隠され得る。
        let form_container = is_form(&container);
        let form = template.has_form() || form_container;
        let mut node = step(form, &container, Dir::FirstChild);
        for row in &rows {
            match node {
                Some(n) if is_same_node(form, &n, row.root()) => {
                    node = step(form, &n, Dir::NextSibling)
                }
                _ => return Err(TemplateListError::Dom(err("template list: adopt mismatch"))),
            }
        }
        if node.is_some() {
            return Err(TemplateListError::Dom(err("template list: adopt mismatch")));
        }
        Ok(Self {
            container,
            form_container,
            template,
            keys: KeyList::from_keys(keys),
            rows,
        })
    }

    /// この一覧が `parsed` と同じ雛形の行を持つなら `true`。
    pub(crate) fn uses_template(&self, parsed: &ParsedTemplate) -> bool {
        self.template.same_as(parsed)
    }

    /// キー列の検証だけを行う（DOM には触れない。件数・キー総バイト数・空キー・重複）。
    pub fn check_keys<K: AsRef<str>>(keys: &[K]) -> Result<(), KeyedListError> {
        validate_keys(keys)
    }

    /// 現在のキー列。
    pub fn keys(&self) -> &KeyList {
        &self.keys
    }

    /// 現在の行（`keys()` と同順）。
    pub fn rows(&self) -> &[TemplateInstance] {
        &self.rows
    }

    /// 行数。
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// 行が無ければ `true`。
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 全行を取り除く（`textContent` の消去 1 回）。
    pub fn clear(&mut self) {
        self.container.set_text_content(Some(""));
        self.keys.clear();
        self.rows.clear();
    }

    /// キー列を揃え、各行について `fill(新しい位置, 行)` をちょうど 1 回呼ぶ。
    ///
    /// 呼び出し順は未規定（新規行は挿入前の未接続の状態で、残る行は並べ替えの後）。
    /// キー検証に落ちたら DOM も状態も変えない。検証後の失敗は読み戻して直せないため、
    /// コンテナを空にして一覧を空へ戻し、次の `update` は空から作り直す（fail-closed）。
    /// 新規行の挿入は連続区間ごとに 1 回で、2 件以上は fragment 1 つにまとめる
    /// （1 件は fragment を作らず直接挿入する）。
    pub fn update<K, F>(
        &mut self,
        document: &Document,
        keys: &[K],
        fill: F,
    ) -> Result<(), TemplateListError>
    where
        K: AsRef<str>,
        F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
    {
        self.update_with(document, keys, fill, OneByOne)
    }

    /// [`update`](Self::update) と同じ契約で、連続する新規行（2 件以上）だけをまとめて作る。
    ///
    /// - 各行は `fill`（残る行・1 件だけの新規行）か `record`（まとめて作る行）のどちらかで 1 回だけ値を受ける
    /// - 前提: `fill` と `record` は同じ位置に同じ値を書く。違えば、行の表示がどちらで作られたかに左右される
    /// - 雛形に Text 以外の束縛か置き場があれば `update` と同じ動作になる
    #[doc(hidden)]
    pub fn update_batched<K, F, R>(
        &mut self,
        document: &Document,
        keys: &[K],
        fill: F,
        record: R,
    ) -> Result<(), TemplateListError>
    where
        K: AsRef<str>,
        F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
        R: FnMut(usize, &mut RowRecord<'_>) -> Result<(), JsValue>,
    {
        self.update_with(document, keys, fill, Batched(record))
    }

    fn update_with<K, F, B>(
        &mut self,
        document: &Document,
        keys: &[K],
        mut fill: F,
        mut batch: B,
    ) -> Result<(), TemplateListError>
    where
        K: AsRef<str>,
        F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
        B: RunBuilder,
    {
        // 検証済みの現在のキー列と完全一致なら検証結果も同じなので、検証と再確保を省く。
        // 空列は省かず必ず検証する（fail-closed 後の `self.keys` も空）。
        let same = !keys.is_empty() && self.keys.eq_keys(keys);
        if !same {
            validate_keys(keys)?;
        }
        let old_keys = std::mem::take(&mut self.keys);
        let old_rows = std::mem::take(&mut self.rows);
        match self.apply(document, &old_keys, old_rows, keys, &mut fill, &mut batch) {
            Ok(rows) => {
                self.keys = if same {
                    old_keys
                } else {
                    KeyList::from_keys(keys)
                };
                self.rows = rows;
                Ok(())
            }
            Err(e) => {
                self.container.set_text_content(Some(""));
                Err(TemplateListError::Dom(e))
            }
        }
    }

    fn apply<K, F, B>(
        &self,
        document: &Document,
        old_keys: &KeyList,
        old_rows: Vec<TemplateInstance>,
        keys: &[K],
        fill: &mut F,
        batch: &mut B,
    ) -> Result<Vec<TemplateInstance>, JsValue>
    where
        K: AsRef<str>,
        F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
        B: RunBuilder,
    {
        if old_keys.len() != old_rows.len() {
            return Err(err("template list: state mismatch"));
        }
        // 空からの作成は、作った行の `Vec` をそのまま一覧にする（位置ごとの置き場を経由しない）。
        let direct = old_rows.is_empty() && !keys.is_empty();
        let slots = if direct { 0 } else { keys.len() };
        let mut host = DomHost {
            container: &self.container,
            form_container: self.form_container,
            document,
            template: &self.template,
            old: &old_rows,
            fresh: (0..slots).map(|_| None).collect(),
            fill,
            batch,
        };
        if direct {
            return host.insert_rows(0..keys.len(), None);
        }
        let mapping = reconcile(&mut host, old_keys, keys)?;
        let mut fresh = host.fresh;
        let mut old_slots: Vec<Option<TemplateInstance>> = old_rows.into_iter().map(Some).collect();
        let mut rows = Vec::with_capacity(keys.len());
        for (i, source) in mapping.iter().enumerate() {
            let row = match source {
                Some(j) => {
                    let mut row = old_slots
                        .get_mut(*j)
                        .and_then(Option::take)
                        .ok_or_else(|| err("template list: missing old row"))?;
                    fill(i, &mut row)?;
                    row
                }
                None => fresh
                    .get_mut(i)
                    .and_then(Option::take)
                    .ok_or_else(|| err("template list: missing new row"))?,
            };
            rows.push(row);
        }
        Ok(rows)
    }
}

/// 連続する新規行をまとめて作る手段。
trait RunBuilder {
    /// `run` の行を作って `fragment` へ追加する。`Ok(None)` なら何もせず、呼び出し側が 1 行ずつ作る。
    fn build(
        &mut self,
        template: &ParsedTemplate,
        run: Range<usize>,
        fragment: &DocumentFragment,
    ) -> Result<Option<Vec<TemplateInstance>>, JsValue>;
}

struct OneByOne;

impl RunBuilder for OneByOne {
    fn build(
        &mut self,
        _: &ParsedTemplate,
        _: Range<usize>,
        _: &DocumentFragment,
    ) -> Result<Option<Vec<TemplateInstance>>, JsValue> {
        Ok(None)
    }
}

struct Batched<R>(R);

impl<R> RunBuilder for Batched<R>
where
    R: FnMut(usize, &mut RowRecord<'_>) -> Result<(), JsValue>,
{
    fn build(
        &mut self,
        template: &ParsedTemplate,
        run: Range<usize>,
        fragment: &DocumentFragment,
    ) -> Result<Option<Vec<TemplateInstance>>, JsValue> {
        let Some(plan) = template.batch_plan() else {
            return Ok(None);
        };
        build_run(template, &plan, run, fragment, &mut self.0).map(Some)
    }
}

struct DomHost<'a, F, B> {
    container: &'a Element,
    form_container: bool,
    document: &'a Document,
    template: &'a ParsedTemplate,
    old: &'a [TemplateInstance],
    fresh: Vec<Option<TemplateInstance>>,
    fill: &'a mut F,
    batch: &'a mut B,
}

impl<F, B> DomHost<'_, F, B>
where
    F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
    B: RunBuilder,
{
    fn node(&self, r: Ref) -> Result<&Node, JsValue> {
        let row = match r {
            Ref::Old(j) => self.old.get(j),
            Ref::New(i) => self.fresh.get(i).and_then(Option::as_ref),
        };
        row.map(|row| row.root().as_ref())
            .ok_or_else(|| err("template list: unknown row"))
    }

    fn create(&mut self, i: usize) -> Result<TemplateInstance, JsValue> {
        let mut row = self.template.instantiate()?;
        (self.fill)(i, &mut row)?;
        Ok(row)
    }

    /// `run` の行を未接続で作り、`anchor` の直前へ 1 回で挿入して、`run` と同順・同数で返す。
    fn insert_rows(
        &mut self,
        run: Range<usize>,
        anchor: Option<&Node>,
    ) -> Result<Vec<TemplateInstance>, JsValue> {
        let container: &Node = self.container.as_ref();
        if run.len() == 1 {
            let row = self.create(run.start)?;
            insert_before(self.form_container, container, row.root(), anchor)?;
            return Ok(vec![row]);
        }
        let fragment = self.document.create_document_fragment();
        let rows = match self.batch.build(self.template, run.clone(), &fragment)? {
            // 呼び出し側の `zip` は短い側で黙って止まるので、先に個数を確かめて fail-closed にする。
            Some(rows) if rows.len() != run.len() => {
                return Err(err("template list: batch row count mismatch"));
            }
            Some(rows) => rows,
            None => {
                let mut rows = Vec::with_capacity(run.len());
                for i in run {
                    let row = self.create(i)?;
                    fragment.append_child(row.root())?;
                    rows.push(row);
                }
                rows
            }
        };
        insert_before(self.form_container, container, &fragment, anchor)?;
        Ok(rows)
    }

    fn store(&mut self, i: usize, row: TemplateInstance) -> Result<(), JsValue> {
        *self
            .fresh
            .get_mut(i)
            .ok_or_else(|| err("template list: new row out of range"))? = Some(row);
        Ok(())
    }
}

impl<F, B> Host for DomHost<'_, F, B>
where
    F: FnMut(usize, &mut TemplateInstance) -> Result<(), JsValue>,
    B: RunBuilder,
{
    type Error = JsValue;

    fn remove_all(&mut self) -> Result<(), JsValue> {
        self.container.set_text_content(Some(""));
        Ok(())
    }

    fn remove(&mut self, old: usize) -> Result<(), JsValue> {
        let root = self
            .old
            .get(old)
            .ok_or_else(|| err("template list: unknown row"))?
            .root();
        remove(self.template.has_form(), root);
        Ok(())
    }

    fn insert_new_run(&mut self, run: Range<usize>, anchor: Option<Ref>) -> Result<(), JsValue> {
        let anchor_node = match anchor {
            Some(a) => Some(self.node(a)?.clone()),
            None => None,
        };
        // 1 件の追加は多いので、行を受け渡す `Vec` を作らない。
        if run.len() == 1 {
            let row = self.create(run.start)?;
            let container: &Node = self.container.as_ref();
            insert_before(
                self.form_container,
                container,
                row.root(),
                anchor_node.as_ref(),
            )?;
            return self.store(run.start, row);
        }
        let rows = self.insert_rows(run.clone(), anchor_node.as_ref())?;
        for (i, row) in run.zip(rows) {
            self.store(i, row)?;
        }
        Ok(())
    }

    fn move_before(&mut self, old: usize, anchor: Option<Ref>) -> Result<(), JsValue> {
        let anchor_node = match anchor {
            Some(a) => Some(self.node(a)?.clone()),
            None => None,
        };
        let node = self.node(Ref::Old(old))?;
        let container: &Node = self.container.as_ref();
        insert_before(self.form_container, container, node, anchor_node.as_ref())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{template, Template};
    use wasm_bindgen_test::*;

    const ROW: Template = template!("li"[("b"[text])]);

    /// 要求と違う個数の行を返す一括作成。
    struct Wrong(usize);

    impl RunBuilder for Wrong {
        fn build(
            &mut self,
            template: &ParsedTemplate,
            _: Range<usize>,
            _: &DocumentFragment,
        ) -> Result<Option<Vec<TemplateInstance>>, JsValue> {
            (0..self.0)
                .map(|_| template.instantiate())
                .collect::<Result<_, _>>()
                .map(Some)
        }
    }

    #[wasm_bindgen_test]
    fn batch_row_count_mismatch_fails_closed_and_recovers() {
        let doc = web_sys::window().unwrap().document().unwrap();
        let keys = ["a", "b", "c"];
        for n in [0, 2, 4] {
            let container = doc.create_element("ul").unwrap();
            let mut list =
                TemplateList::new(container.clone(), ParsedTemplate::new(&doc, ROW).unwrap());
            let result = list.update_with(&doc, &keys, |_, _| Ok(()), Wrong(n));
            assert!(matches!(result, Err(TemplateListError::Dom(_))), "n={n}");
            assert_eq!(
                (list.len(), container.child_element_count()),
                (0, 0),
                "n={n}"
            );
            list.update(&doc, &keys, |_, _| Ok(())).unwrap();
            assert_eq!(
                (list.len(), container.child_element_count()),
                (3, 3),
                "n={n}"
            );
        }
    }
}
