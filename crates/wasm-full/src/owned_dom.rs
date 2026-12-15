//! 所有権モデルの CSR ランタイム（feature `owned-dom`、既定 on）。
//!
//! コンパイル時テンプレート（`fandhe_frontend_core::template!`）から DOM を実体化し、束縛点へ
//! 直接書く。更新は前回値との比較（一覧は前回のキー列との差分）で、依存追跡は持たない。
//! 配線は `mount`・`hydrate` 共通の `OwnedRuntime::wire` 1 か所で行う（イベントのルート委譲、
//! readonly click guard、headless のクリック、各 feature の部品配線。並びは旧 `Runtime` と同じ）。
//!
//! - 領域: [`Region`] の定数列で宣言する。領域の入れ子・重複は事前検証で `Err`。行の中の子一覧は
//!   [`Region::NestedList`] で 1 段だけ
//! - ハイドレーション: 部分木全体の等価で 1 回だけ検証し、不一致なら作り直す（fail-closed）
//! - 安全性: DOM へは検証済みの `BoundValue` だけを書き、HTML の解釈口は持たない
//! - 配線の受け口: `shared_component`（状態の共有）・`refresher`（反映）・`retain`（配線が持つ値の保持）
//! - View Transition 付きの反映: `apply_with_view_transition*`（feature `view-transitions` / `view-transition-preset`）
//! - layout-animation: 一覧の FLIP と shared-layout は `owned_list_hooks` の前段・後段で動く。実 VT では UA に任せる
//!
//! 契約の詳細は `docs/guides/wasm-full-features.md` §15 を参照。

use fandhe_frontend_core::{BindKind, Template};
use std::borrow::Cow;

/// 描画領域の宣言（コンパイル時定数）。
#[derive(Clone, Copy, Debug)]
pub enum Region {
    /// `container`（要素 id）の直下に `template` の実体を 1 つ置く。
    Single {
        /// コンテナ要素の id。
        container: &'static str,
        /// 実体化するテンプレート。
        template: Template,
    },
    /// `container`（要素 id）の子を `row` の keyed 一覧として持つ。
    List {
        /// コンテナ要素の id。
        container: &'static str,
        /// 1 行のテンプレート。
        row: Template,
    },
    /// `List` と同じ keyed 一覧で、各行の中に子の keyed 一覧を 1 段だけ持つ。
    /// `row` は子一覧の置き場（`rows`）を 1 つ持ち、`child` は置き場を持たない。
    NestedList {
        /// コンテナ要素の id。
        container: &'static str,
        /// 親の行のテンプレート（`rows` の置き場を持つ）。
        row: Template,
        /// 子の行のテンプレート。
        child: Template,
    },
}

/// 領域の値を供給する状態。添字は `REGIONS`・`Template::bindings()` の添字。
pub trait OwnedView: fandhe_frontend_interactive::Component + 'static {
    /// 描画領域。
    const REGIONS: &'static [Region];

    /// Single 領域の束縛点の値。`None` は属性なし・テキスト空。
    fn value(&self, region: usize, binding: usize) -> Option<Cow<'_, str>>;

    /// List 領域の行数。
    fn row_count(&self, _region: usize) -> usize {
        0
    }

    /// List 領域の行のキー（一覧内で一意）。
    fn row_key(&self, _region: usize, _row: usize) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    /// List 領域の行の束縛点の値。
    fn row_value(&self, _region: usize, _row: usize, _binding: usize) -> Option<Cow<'_, str>> {
        None
    }

    /// NestedList 領域の `row` 行目の子の行数。
    fn child_row_count(&self, _region: usize, _row: usize) -> usize {
        0
    }

    /// NestedList 領域の `row` 行目の子の行のキー（その行の子一覧内で一意）。
    fn child_row_key(&self, _region: usize, _row: usize, _child: usize) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    /// NestedList 領域の子の行の束縛点の値。
    fn child_row_value(
        &self,
        _region: usize,
        _row: usize,
        _child: usize,
        _binding: usize,
    ) -> Option<Cow<'_, str>> {
        None
    }

    /// 配線が dispatch 後の状態を DOM へ書き戻すために読む予約 field（現状は pin-input の
    /// `pin-input.<n>.focused` / `pin-input.<n>.digit.<i>` のみ。`pin_input` モジュール doc 参照）。
    /// 既定は `None`（読み戻さない。pin-input は DOM を書かず dispatch だけ行う fail-closed）。
    /// 値は OTP を含むため、表示用の束縛点（`value`）には使わない。
    fn read_back(&self, _field: &str) -> Option<fandhe_frontend_wasm_client::BoundValue> {
        None
    }
}

/// 束縛点への書き込み操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteOp<'a> {
    /// 値を書く。
    Set(&'a str),
    /// 属性を外す。
    Clear,
}

/// 検証済みの値から書き込み操作を決める。`None` は、テキストは空、属性は外す。
pub fn write_op<'a>(kind: BindKind, value: Option<&'a str>) -> WriteOp<'a> {
    match (value, kind) {
        (Some(s), _) => WriteOp::Set(s),
        (None, BindKind::Text) => WriteOp::Set(""),
        (None, _) => WriteOp::Clear,
    }
}

/// 外部から付けられても残してはならない属性なら `true`。
pub fn is_dangerous_attr(name: &str, value: &str) -> bool {
    fandhe_frontend_core::is_event_handler_attr(name)
        || (fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value))
        || (name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value))
}

/// 配線が持つ値の保持先。drop で保持した値をすべて解放する。
/// 利用者の入口は `OwnedRuntime::retain` だけなので crate 内に閉じる。
#[cfg(any(target_arch = "wasm32", test))]
#[derive(Default)]
pub(crate) struct Retained(Vec<Box<dyn std::any::Any>>);

#[cfg(any(target_arch = "wasm32", test))]
impl Retained {
    /// 値を保持する。
    pub(crate) fn push<T: 'static>(&mut self, value: T) {
        self.0.push(Box::new(value));
    }

    /// 保持している値の数。
    #[cfg(test)]
    fn len(&self) -> usize {
        self.0.len()
    }

    /// 何も保持していなければ `true`。
    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(target_arch = "wasm32")]
pub use runtime::{OwnedRuntime, Refresher};

#[cfg(target_arch = "wasm32")]
mod runtime {
    use super::{is_dangerous_attr, write_op, OwnedView, Region, Retained, WriteOp};
    use crate::events::{wire_events, ActionRef};
    use crate::DispatchOutcome;
    use fandhe_frontend_core::{Binding, BoundValue};
    use fandhe_frontend_wasm_client::{ParsedTemplate, TemplateInstance, TemplateList};
    use std::borrow::Cow;
    use std::cell::{Ref, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::JsValue;
    use web_sys::{Document, Element};
    // 一覧フックの feature が無いときは中身の無いスタブ（`no_hooks`）に差し替え、呼び出し側に cfg を置かない。
    #[cfg(all(
        feature = "owned-dom",
        any(
            feature = "layout-animation",
            feature = "presence",
            feature = "stagger",
            feature = "drag-gesture"
        )
    ))]
    use crate::owned_list_hooks::MotionPlan;
    #[cfg(not(all(
        feature = "owned-dom",
        any(
            feature = "layout-animation",
            feature = "presence",
            feature = "stagger",
            feature = "drag-gesture"
        )
    )))]
    use no_hooks::MotionPlan;

    /// 一覧フックの feature が無いときの `MotionPlan` と `ApplyPass` の代わり。何も持たず何もしない。
    #[cfg(not(all(
        feature = "owned-dom",
        any(
            feature = "layout-animation",
            feature = "presence",
            feature = "stagger",
            feature = "drag-gesture"
        )
    )))]
    mod no_hooks {
        use fandhe_frontend_wasm_client::TemplateList;
        use web_sys::Element;

        pub(super) struct MotionPlan;
        pub(super) struct ApplyPass;

        impl MotionPlan {
            #[inline(always)]
            pub(super) fn build(_: &[super::Region], _: &[Element]) -> Self {
                Self
            }

            #[inline(always)]
            pub(super) fn begin<'a>(
                &self,
                _: impl Iterator<Item = Option<&'a TemplateList>>,
                _: bool,
                _: &Element,
                _: &[Element],
                _: bool,
                _: &[bool],
            ) -> ApplyPass {
                ApplyPass
            }
        }

        impl ApplyPass {
            #[inline(always)]
            pub(super) fn record(&mut self, _: Option<bool>) {}

            #[inline(always)]
            pub(super) fn finish<'a>(
                self,
                _: impl Iterator<Item = Option<&'a TemplateList>>,
                _: &[Element],
                _: &Element,
            ) {
            }
        }
    }

    fn err(msg: &str) -> JsValue {
        JsValue::from_str(msg)
    }

    enum State {
        Single(TemplateInstance),
        List(TemplateList),
        NestedList {
            list: TemplateList,
            child: ParsedTemplate,
        },
    }

    impl State {
        fn as_list(&self) -> Option<&TemplateList> {
            match self {
                State::List(l) | State::NestedList { list: l, .. } => Some(l),
                State::Single(_) => None,
            }
        }
    }

    struct Inner<C> {
        component: Rc<RefCell<C>>,
        root: Element,
        document: Document,
        containers: Vec<Element>,
        regions: RefCell<Vec<State>>,
        motion: MotionPlan,
        /// 領域ごとの前回の成功した反映の入力（`RegionPlan::layout_before` の領域だけ）。
        #[cfg(feature = "layout-animation")]
        layout_seen: RefCell<Vec<Option<LayoutInputs>>>,
    }

    /// 領域の入力（キー列と全束縛点の値）。同じなら書き込みで DOM は変わらない。
    #[cfg(feature = "layout-animation")]
    #[derive(PartialEq, Eq)]
    struct LayoutInputs {
        keys: Vec<String>,
        values: Vec<Option<String>>,
    }

    #[cfg(feature = "layout-animation")]
    impl LayoutInputs {
        /// 領域の入力を所有化して控える。
        /// - 戻り値: NestedList 領域が `collect_nested_keys` の上限・キー検証に落ちたら `None`
        ///   （上限超過の入力を所有化しない。`apply_nested` と同じ検証を共有する）
        fn read<C: OwnedView>(comp: &C, i: usize, region: &Region) -> Option<Self> {
            let own = |v: Option<Cow<'_, str>>| v.map(Cow::into_owned);
            Some(match region {
                Region::Single { template, .. } => Self {
                    keys: Vec::new(),
                    values: (0..template.bindings().len())
                        .map(|b| own(comp.value(i, b)))
                        .collect(),
                },
                Region::List { row, .. } => {
                    let n = comp.row_count(i);
                    let width = row.bindings().len();
                    Self {
                        keys: (0..n).map(|r| comp.row_key(i, r).into_owned()).collect(),
                        values: (0..n)
                            .flat_map(|r| (0..width).map(move |b| (r, b)))
                            .map(|(r, b)| own(comp.row_value(i, r, b)))
                            .collect(),
                    }
                }
                // 子の行のキーと値も入力に含める（子だけが変わった反映を「変化なし」と見なさない）。
                Region::NestedList { row, child, .. } => {
                    let (parents, children) = collect_nested_keys(comp, i)?;
                    let mut keys = Vec::new();
                    let mut values = Vec::new();
                    for (r, (key, ck)) in parents.iter().zip(&children).enumerate() {
                        keys.push(key.to_string());
                        values.extend(
                            (0..row.bindings().len()).map(|b| own(comp.row_value(i, r, b))),
                        );
                        keys.push(ck.len().to_string());
                        for (cpos, ckey) in ck.iter().enumerate() {
                            keys.push(ckey.to_string());
                            values.extend(
                                (0..child.bindings().len())
                                    .map(|b| own(comp.child_row_value(i, r, cpos, b))),
                            );
                        }
                    }
                    Self { keys, values }
                }
            })
        }
    }

    /// 所有権モデルのランタイム。[`OwnedView::REGIONS`] の領域だけを所有する。
    pub struct OwnedRuntime<C: OwnedView> {
        inner: Rc<Inner<C>>,
        retained: Retained,
    }

    /// 反映の入口。clone 可能で、配線のクロージャへ持たせられる。
    pub struct Refresher<C: OwnedView> {
        inner: Rc<Inner<C>>,
    }

    impl<C: OwnedView> Clone for Refresher<C> {
        fn clone(&self) -> Self {
            Self {
                inner: self.inner.clone(),
            }
        }
    }

    impl<C: OwnedView> Refresher<C> {
        /// 借用済みの状態 `comp` を全領域へ反映する。配線が状態の借用を握ったまま呼ぶ入口。
        /// - 前提: `comp` は `shared_component()` と同じ状態
        /// - 戻り値: 反映したら `true`、反映中の再入で見送ったら `false`（DOM は不変）
        /// - エラー: DOM 書き込みのどこかが失敗した（他の領域は続けて処理済み）
        pub fn apply(&self, comp: &C) -> Result<bool, JsValue> {
            self.inner.apply(comp)
        }

        /// 共有している状態を借用して反映する。状態が可変借用中なら見送って `false`。
        pub fn refresh(&self) -> Result<bool, JsValue> {
            self.inner.refresh_shared(false)
        }

        /// action を dispatch して反映する。結果の意味は [`OwnedRuntime::dispatch_action`] と同じ。
        pub fn dispatch(&self, name: &str, payload: &str) -> Result<DispatchOutcome, JsValue> {
            {
                let Ok(mut c) = self.inner.component.try_borrow_mut() else {
                    return Ok(DispatchOutcome::Reentrant);
                };
                if !fandhe_frontend_interactive::dispatch(&mut *c, name, payload) {
                    return Ok(DispatchOutcome::UnknownAction);
                }
            }
            self.inner
                .refresh_shared(false)
                .map(|_| DispatchOutcome::Dispatched)
        }

        /// 既存配線の `on_update` 引数へ渡せる反映コールバック。失敗は返し先が無いため捨てる。
        pub fn on_update(&self) -> impl FnMut(&C, &Element) + 'static {
            let me = self.clone();
            move |c, _| {
                let _ = me.apply(c);
            }
        }
    }

    fn write(inst: &mut TemplateInstance, b: &Binding, v: Option<&str>) -> Result<(), JsValue> {
        let checked = v.and_then(|s| b.checked(s));
        match (write_op(b.kind(), checked.map(|c| c.as_str())), checked) {
            (WriteOp::Set(_), Some(bv)) => inst.set(bv).map(|_| ()),
            // 値なしのテキストは clear が空文字を書く。
            _ => inst.clear(b),
        }
    }

    /// 領域のコンテナ要素を解決し、ルート配下・非重複・非入れ子を確かめる（DOM は変えない）。
    fn resolve_containers(
        document: &Document,
        root: &Element,
        regions: &[Region],
    ) -> Result<Vec<Element>, JsValue> {
        if regions.is_empty() {
            return Err(err("owned-dom: no regions"));
        }
        let mut found: Vec<Element> = Vec::with_capacity(regions.len());
        for r in regions {
            let id = match r {
                Region::Single { container, .. }
                | Region::List { container, .. }
                | Region::NestedList { container, .. } => container,
            };
            let el = document
                .get_element_by_id(id)
                .ok_or_else(|| err("owned-dom: container not found"))?;
            if !root.contains(Some(&el)) {
                return Err(err("owned-dom: container is outside the root"));
            }
            for prev in &found {
                if prev.contains(Some(&el)) || el.contains(Some(prev)) {
                    return Err(err("owned-dom: regions overlap"));
                }
            }
            found.push(el);
        }
        Ok(found)
    }

    fn strip_dangerous_attrs(el: &Element) -> Result<(), JsValue> {
        // 属性が無ければ除去対象も無い。
        if !el.has_attributes() {
            return Ok(());
        }
        let attrs = el.attributes();
        let mut bad: Vec<String> = Vec::new();
        for i in 0..attrs.length() {
            if let Some(a) = attrs.item(i) {
                if is_dangerous_attr(&a.name(), &a.value()) {
                    bad.push(a.name());
                }
            }
        }
        for name in bad {
            el.remove_attribute(&name)?;
        }
        Ok(())
    }

    /// 最初のエラーだけを残す。
    fn keep_first(first: &mut Option<JsValue>, r: Result<(), JsValue>) {
        if let (None, Err(e)) = (&*first, r) {
            *first = Some(e);
        }
    }

    impl<C: OwnedView> Inner<C> {
        /// 全領域を前回値と比べて書き、各領域の危険属性を外す。
        /// - 1 領域の失敗で止めず、後ろの領域の更新と全領域の危険属性の除去を必ず行う
        /// - 戻り値: 領域が反映中（再入）なら何もせず `Ok(false)`
        /// - エラー: 最初に起きた失敗（一覧のキー検証に落ちた領域は DOM を変えない）
        fn apply(&self, comp: &C) -> Result<bool, JsValue> {
            self.apply_with(comp, false, false)
        }

        /// `initial` は初回の反映（更新前を空とみなして後段のフックへ伝える）。`ua_vt` は UA に任せる
        /// View Transition の反映で、layout-animation の JS 側の動きを止める。
        /// 前段・後段のフックは領域の書き込みの外（前と後）で呼び、書き込みの中身は変えない。
        fn apply_with(&self, comp: &C, initial: bool, ua_vt: bool) -> Result<bool, JsValue> {
            let Ok(mut states) = self.regions.try_borrow_mut() else {
                return Ok(false);
            };
            #[cfg(feature = "layout-animation")]
            let (mut inputs, unchanged) = self.layout_inputs(comp);
            #[cfg(not(feature = "layout-animation"))]
            let unchanged: Vec<bool> = Vec::new();
            let mut pass = self.motion.begin(
                states.iter().map(State::as_list),
                initial,
                &self.root,
                &self.containers,
                ua_vt,
                &unchanged,
            );
            let mut first: Option<JsValue> = None;
            #[cfg_attr(
                not(feature = "layout-animation"),
                allow(unused_variables, unused_assignments)
            )]
            for (i, st) in states.iter_mut().enumerate() {
                let mut region_ok = true;
                match st {
                    State::Single(inst) => {
                        for (b, binding) in inst.bindings().iter().enumerate() {
                            let v = comp.value(i, b);
                            let r = write(inst, binding, v.as_deref());
                            region_ok &= r.is_ok();
                            keep_first(&mut first, r);
                        }
                        keep_first(&mut first, strip_dangerous_attrs(inst.root()));
                        pass.record(None);
                    }
                    State::NestedList { list, child } => {
                        let result = self.apply_nested(comp, i, list, child);
                        region_ok = result.is_ok();
                        pass.record(Some(region_ok));
                        keep_first(&mut first, result);
                        if let Some(c) = self.containers.get(i) {
                            keep_first(&mut first, strip_dangerous_attrs(c));
                        }
                        for row in list.rows() {
                            keep_first(&mut first, strip_dangerous_attrs(row.root()));
                            if let Some(slot) = row.rows_slot() {
                                keep_first(&mut first, strip_dangerous_attrs(slot));
                            }
                            for c in row.child_list().map(TemplateList::rows).unwrap_or_default() {
                                keep_first(&mut first, strip_dangerous_attrs(c.root()));
                            }
                        }
                    }
                    State::List(list) => {
                        let n = comp.row_count(i);
                        let keys: Vec<Cow<'_, str>> = (0..n).map(|r| comp.row_key(i, r)).collect();
                        let result = list.update(&self.document, &keys, |pos, row| {
                            for (b, binding) in row.bindings().iter().enumerate() {
                                let v = comp.row_value(i, pos, b);
                                write(row, binding, v.as_deref())?;
                            }
                            Ok(())
                        });
                        region_ok = result.is_ok();
                        pass.record(Some(region_ok));
                        let updated = result.map_err(|_| err("owned-dom: list update failed"));
                        keep_first(&mut first, updated);
                        if let Some(c) = self.containers.get(i) {
                            keep_first(&mut first, strip_dangerous_attrs(c));
                        }
                        for row in list.rows() {
                            keep_first(&mut first, strip_dangerous_attrs(row.root()));
                        }
                    }
                }
                // 失敗した領域は DOM が入力と食い違い得るので、次の反映で同じ入力でも変化ありとみなす。
                #[cfg(feature = "layout-animation")]
                if let Some(slot) = inputs.get_mut(i) {
                    if !region_ok {
                        *slot = None;
                    }
                }
            }
            #[cfg(feature = "layout-animation")]
            if let Ok(mut seen) = self.layout_seen.try_borrow_mut() {
                *seen = inputs;
            }
            // 後段は装飾なので結果は反映の成否に含めず、`Refresher` は呼ばない（再入になる）。
            pass.finish(
                states.iter().map(State::as_list),
                &self.containers,
                &self.root,
            );
            first.map_or(Ok(true), Err)
        }

        /// NestedList 領域を書く。DOM に触れる前に、親・子のキー列と総行数を検証する
        /// （落ちたら DOM を変えない）。検証後の失敗は外側の一覧が fail-closed で空に戻す。
        fn apply_nested(
            &self,
            comp: &C,
            i: usize,
            list: &mut TemplateList,
            child: &ParsedTemplate,
        ) -> Result<(), JsValue> {
            let Some((keys, child_keys)) = collect_nested_keys(comp, i) else {
                return Err(err("owned-dom: nested list rejected"));
            };
            list.update(&self.document, &keys, |pos, row| {
                for (b, binding) in row.bindings().iter().enumerate() {
                    write(row, binding, comp.row_value(i, pos, b).as_deref())?;
                }
                let ck = child_keys
                    .get(pos)
                    .ok_or_else(|| err("owned-dom: child keys out of range"))?;
                row.update_children(&self.document, child, ck, |cpos, crow| {
                    for (b, binding) in crow.bindings().iter().enumerate() {
                        write(
                            crow,
                            binding,
                            comp.child_row_value(i, pos, cpos, b).as_deref(),
                        )?;
                    }
                    Ok(())
                })
                .map_err(|_| err("owned-dom: child list update failed"))
            })
            .map_err(|_| err("owned-dom: list update failed"))
        }

        /// `layout_before` の領域の今回の入力と、前回の成功した反映と同じかどうか（領域の順）。
        /// 同じ領域は前段の FLIP の計測と停止を省く（無関係な反映で進行中の FLIP を再始動しない）。
        #[cfg(feature = "layout-animation")]
        fn layout_inputs(&self, comp: &C) -> (Vec<Option<LayoutInputs>>, Vec<bool>) {
            let inputs: Vec<Option<LayoutInputs>> = C::REGIONS
                .iter()
                .zip(&self.motion.regions)
                .enumerate()
                .map(|(i, (r, p))| {
                    p.layout_before()
                        .then(|| LayoutInputs::read(comp, i, r))
                        .flatten()
                })
                .collect();
            let seen = self.layout_seen.try_borrow();
            let unchanged = inputs
                .iter()
                .enumerate()
                .map(
                    |(i, now)| match (now, seen.as_ref().ok().and_then(|s| s.get(i))) {
                        (Some(now), Some(Some(prev))) => now == prev,
                        _ => false,
                    },
                )
                .collect();
            (inputs, unchanged)
        }

        /// 共有状態を借用して反映する。可変借用中なら `Ok(false)`。`ua_vt` は [`Self::apply_with`] を参照。
        fn refresh_shared(&self, ua_vt: bool) -> Result<bool, JsValue> {
            let Ok(comp) = self.component.try_borrow() else {
                return Ok(false);
            };
            self.apply_with(&comp, false, ua_vt)
        }
    }

    /// 親と子のキー列を集め、検証する（DOM を見ない）。
    /// - 戻り値: 親・各親の行の子のキー列が `check_keys` を通り、子の総行数と総キーバイト数が上限内なら `Some`
    /// - 上限は収集の途中で確かめ、超えた時点で確保をやめて `None` を返す（上限をアロケーションの制限として効かせる）
    #[allow(clippy::type_complexity)]
    fn collect_nested_keys<C: OwnedView>(
        comp: &C,
        i: usize,
    ) -> Option<(Vec<Cow<'_, str>>, Vec<Vec<Cow<'_, str>>>)> {
        use fandhe_frontend_core::keyed::{MAX_KEYED_LIST_ITEMS, MAX_KEYED_LIST_KEY_BYTES};
        let n = comp.row_count(i);
        if n > MAX_KEYED_LIST_ITEMS {
            return None;
        }
        let keys: Vec<Cow<'_, str>> = (0..n).map(|r| comp.row_key(i, r)).collect();
        TemplateList::check_keys(&keys).ok()?;
        let mut total = 0usize;
        let mut bytes = 0usize;
        let mut child_keys = Vec::with_capacity(n);
        for r in 0..n {
            let c = comp.child_row_count(i, r);
            total = total.saturating_add(c);
            if total > MAX_KEYED_LIST_ITEMS {
                return None;
            }
            let mut ck = Vec::with_capacity(c);
            for cpos in 0..c {
                let k = comp.child_row_key(i, r, cpos);
                bytes = bytes.saturating_add(k.len());
                if bytes > MAX_KEYED_LIST_KEY_BYTES {
                    return None;
                }
                ck.push(k);
            }
            TemplateList::check_keys(&ck).ok()?;
            child_keys.push(ck);
        }
        Some((keys, child_keys))
    }

    fn all_elements(container: &Element) -> Option<Vec<Element>> {
        let mut out = Vec::new();
        let mut node = container.first_child();
        while let Some(n) = node {
            out.push(wasm_bindgen::JsCast::dyn_into::<Element>(n.clone()).ok()?);
            node = n.next_sibling();
        }
        Some(out)
    }

    fn build_single(
        document: &Document,
        container: &Element,
        template: fandhe_frontend_core::Template,
    ) -> Result<State, JsValue> {
        let inst = ParsedTemplate::new(document, template)?.instantiate()?;
        container.set_text_content(Some(""));
        container.append_child(inst.root())?;
        Ok(State::Single(inst))
    }

    fn build_list(
        document: &Document,
        container: &Element,
        row: fandhe_frontend_core::Template,
    ) -> Result<State, JsValue> {
        Ok(State::List(TemplateList::new(
            container.clone(),
            ParsedTemplate::new(document, row)?,
        )))
    }

    fn build_nested(
        document: &Document,
        container: &Element,
        row: fandhe_frontend_core::Template,
        child: fandhe_frontend_core::Template,
    ) -> Result<State, JsValue> {
        Ok(State::NestedList {
            list: TemplateList::new(container.clone(), ParsedTemplate::new(document, row)?),
            child: ParsedTemplate::new(document, child)?,
        })
    }

    impl<C: OwnedView> OwnedRuntime<C> {
        /// `root_id` の配下へ全領域を新規に描画する（CSR）。
        pub fn mount(root_id: &str, component: C) -> Result<Self, JsValue> {
            Self::start(root_id, component, false)
        }

        /// `root_id` の配下の SSR 出力を検証して採用する。不一致の領域は作り直す。
        pub fn hydrate(root_id: &str, component: C) -> Result<Self, JsValue> {
            Self::start(root_id, component, true)
        }

        fn start(root_id: &str, component: C, adopt: bool) -> Result<Self, JsValue> {
            let document = web_sys::window()
                .and_then(|w| w.document())
                .ok_or_else(|| err("owned-dom: no document"))?;
            let root = document
                .get_element_by_id(root_id)
                .ok_or_else(|| err("owned-dom: root not found"))?;
            for r in C::REGIONS {
                if let Region::NestedList { row, child, .. } = r {
                    row.nest_check(child)
                        .map_err(|_| err("owned-dom: invalid nested list"))?;
                }
            }
            let containers = resolve_containers(&document, &root, C::REGIONS)?;
            let mut states = Vec::with_capacity(containers.len());
            for (i, (region, container)) in C::REGIONS.iter().zip(containers.iter()).enumerate() {
                let st = match region {
                    Region::Single { template, .. } => {
                        match adopt
                            .then(|| {
                                Self::adopt_single(&document, container, template, &component, i)
                            })
                            .transpose()?
                            .flatten()
                        {
                            Some(inst) => State::Single(inst),
                            None => build_single(&document, container, *template)?,
                        }
                    }
                    Region::List { row, .. } => {
                        match adopt
                            .then(|| Self::adopt_list(&document, container, row, &component, i))
                            .transpose()?
                            .flatten()
                        {
                            Some(list) => State::List(list),
                            None => build_list(&document, container, *row)?,
                        }
                    }
                    Region::NestedList { row, child, .. } => {
                        match adopt
                            .then(|| {
                                Self::adopt_nested_list(
                                    &document, container, row, child, &component, i,
                                )
                            })
                            .transpose()?
                            .flatten()
                        {
                            Some(st) => st,
                            None => build_nested(&document, container, *row, *child)?,
                        }
                    }
                };
                states.push(st);
            }
            let motion = MotionPlan::build(C::REGIONS, &containers);
            let inner = Rc::new(Inner {
                component: Rc::new(RefCell::new(component)),
                root,
                document,
                containers,
                regions: RefCell::new(states),
                motion,
                #[cfg(feature = "layout-animation")]
                layout_seen: RefCell::new(Vec::new()),
            });
            // 初回の反映は更新前を空とみなす（hydrate は採用済みの行を持つため）。
            {
                let comp = inner.component.borrow();
                inner.apply_with(&comp, true, false)?;
            }
            let mut rt = Self {
                inner,
                retained: Retained::default(),
            };
            rt.wire()?;
            Ok(rt)
        }

        /// `mount`・`hydrate` 共通の配線の並び。`start` が 1 回だけ呼ぶ唯一の置き場で、
        /// 配線の追加はここへ足せば両経路に効く。値を保持する配線は `&mut self` 経由で
        /// [`OwnedRuntime::retain`] へ渡す。
        ///
        /// - 先頭は `events::wire_events`、続けて `keynav::wire_readonly_click_guard`・
        ///   `headless::wire_headless_component`（クリック dispatch、反映は `on_update`。
        ///   `position` feature 有効時は配線時の positioner 配置と dispatch 後の再配置もここが担う）を
        ///   （position 処理は `headless::wire_headless_component` 内の `reposition_within`・`ensure_global_controller`）
        ///   常時配線（feature ゲートなし）で足す。`keynav::wire_keynav` は `keynav` feature 付き
        /// - feature ゲート付きの配線は `#[cfg(feature = "...")]` 付きの 1 文として `Cargo.toml` の
        ///   `default` 配列の順に足す
        /// - `action-keydown` の汎用 keydown 配線は最後に足す（部品専用の keydown が
        ///   `preventDefault` したキーを譲るため）
        /// - 失敗は `?` で返す。DOM イベント経路の反映の失敗は返し先が無いので捨てる
        ///   （危険属性の除去は反映が失敗時も行う）
        fn wire(&mut self) -> Result<(), JsValue> {
            let handler = self.refresher();
            let root = self.inner.root.clone();
            wire_events(root.clone(), move |a: ActionRef| {
                let _ = handler.dispatch(&a.action, &a.payload);
            })?;
            // readonly RadioGroup の click capture 保護は keynav feature に依存させない。
            crate::keynav::wire_readonly_click_guard(root.clone())?;
            crate::headless::wire_headless_component(
                root.clone(),
                self.shared_component(),
                self.refresher().on_update(),
            )?;
            #[cfg(feature = "keynav")]
            crate::keynav::wire_keynav(root.clone())?;
            #[cfg(feature = "focus-visible")]
            crate::focus_visible::wire_focus_visible(root.clone())?;
            #[cfg(feature = "avatar")]
            self.wire_avatar(root.clone())?;
            #[cfg(feature = "clipboard")]
            self.wire_clipboard(root.clone())?;
            #[cfg(feature = "timer")]
            self.wire_timer()?;
            #[cfg(feature = "angle-slider")]
            self.wire_angle_slider()?;
            #[cfg(feature = "splitter")]
            self.wire_splitter()?;
            #[cfg(feature = "signature-pad")]
            self.wire_signature_pad()?;
            #[cfg(feature = "number-input")]
            self.wire_number_input()?;
            #[cfg(feature = "pin-input")]
            self.wire_pin_input()?;
            #[cfg(feature = "command")]
            self.wire_command()?;
            #[cfg(feature = "sidebar")]
            crate::sidebar::wire_sidebar_events(root.clone())?;
            #[cfg(feature = "chart")]
            crate::chart::wire_chart_events(root.clone())?;
            #[cfg(feature = "chart-range")]
            crate::chart_range::wire_chart_range_events(root.clone())?;
            #[cfg(feature = "questionnaire")]
            self.wire_questionnaire()?;
            #[cfg(feature = "message-scroller")]
            self.wire_message_scroller()?;
            #[cfg(feature = "data-table")]
            self.wire_data_table()?;
            #[cfg(feature = "in-view")]
            crate::in_view::wire_in_view(&root)?;
            #[cfg(feature = "gesture")]
            crate::gesture::wire_gesture(root.clone())?;
            #[cfg(feature = "scroll-driver")]
            crate::scroll_driver::wire_scroll_driver(&root)?;
            #[cfg(feature = "drag-gesture")]
            crate::drag_gesture::wire_drag_gesture(root.clone())?;
            #[cfg(feature = "confetti")]
            crate::confetti::wire_confetti(root.clone())?;
            #[cfg(feature = "svg-path")]
            crate::svg_path::wire_svg_path(&root)?;
            #[cfg(feature = "hold-to-confirm")]
            crate::hold_to_confirm::wire_hold_to_confirm(root.clone())?;
            #[cfg(feature = "add-to-basket")]
            crate::add_to_basket::wire_add_to_basket(root.clone())?;
            #[cfg(feature = "magnetic")]
            crate::magnetic::wire_magnetic(root.clone())?;
            #[cfg(feature = "ticker")]
            crate::ticker::wire_ticker(root.clone())?;
            #[cfg(feature = "carousel-motion")]
            self.wire_carousel_motion()?;
            #[cfg(feature = "text-animation")]
            self.wire_text_animation(root.clone())?;
            #[cfg(feature = "cursor")]
            crate::cursor::wire_cursor(root.clone())?;
            #[cfg(feature = "count-up")]
            crate::count_up::wire_count_up(&root)?;
            #[cfg(feature = "action-keydown")]
            self.wire_keydown()?;
            Ok(())
        }

        /// avatar 画像の load/error を dispatch し、状態を反映したうえで可視性を DOM へ書く。
        /// 可視性の書き込み失敗は返し先が無いので捨てる。
        #[cfg(feature = "avatar")]
        fn wire_avatar(&self, root: Element) -> Result<(), JsValue> {
            let handler = self.refresher();
            let avatar_root = root.clone();
            crate::headless_avatar::wire_avatar_events(root, move |a: ActionRef| {
                if !matches!(
                    handler.dispatch(&a.action, &a.payload),
                    Ok(DispatchOutcome::Dispatched) | Err(_)
                ) {
                    return;
                }
                if let Some(visible) = crate::headless_avatar::image_visible_after_action(&a.action)
                {
                    let _ = crate::headless_avatar::apply_avatar_visibility(&avatar_root, visible);
                }
            })
        }

        /// clipboard の copy/reset を dispatch し、状態を反映したうえで `data-copied` を DOM へ書く。
        #[cfg(feature = "clipboard")]
        fn wire_clipboard(&self, root: Element) -> Result<(), JsValue> {
            let handler = self.refresher();
            let clipboard_root = root.clone();
            crate::headless_clipboard::wire_clipboard_events(root, move |a: ActionRef| {
                if !matches!(
                    handler.dispatch(&a.action, &a.payload),
                    Ok(DispatchOutcome::Dispatched) | Err(_)
                ) {
                    return;
                }
                let copied = a.action == crate::headless_clipboard::ACTION_COPY;
                let _ = crate::headless_clipboard::apply_clipboard_copied(&clipboard_root, copied);
            })
        }

        /// 文字アニメーションを張り、ループを runtime の寿命で保持する。
        #[cfg(feature = "text-animation")]
        fn wire_text_animation(&mut self, root: Element) -> Result<(), JsValue> {
            let loops = crate::text_animation::wire_text_animation(root)?;
            self.retain(loops);
            Ok(())
        }

        /// Timer の配線。`ActionRef` を dispatch でき次第、状態を領域へ反映する。
        #[cfg(feature = "timer")]
        fn wire_timer(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::headless_timer::wire_timer_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        /// NumberInput の配線。反映は `Refresher::on_update` に任せ、配線自身は DOM を書かない。
        #[cfg(feature = "number-input")]
        fn wire_number_input(&self) -> Result<(), JsValue> {
            crate::number_input::wire_number_input_component(
                self.inner.root.clone(),
                self.shared_component(),
                self.refresher().on_update(),
            )
        }

        /// PinInput の配線。読み戻しは [`OwnedView::read_back`]（既定 `None` は DOM を書かない）。
        /// dispatch 後の反映で借用を解放してから読むため、読み戻しの借用は成功する。
        #[cfg(feature = "pin-input")]
        fn wire_pin_input(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            let comp = self.shared_component();
            crate::pin_input::wire_pin_input_events(
                self.inner.root.clone(),
                // `Err` は状態更新済みで DOM 書き込みだけ失敗した場合のため、dispatch 済みとして扱う。
                move |a: ActionRef| {
                    matches!(
                        r.dispatch(&a.action, &a.payload),
                        Ok(DispatchOutcome::Dispatched) | Err(_)
                    )
                },
                move |field: &str| comp.try_borrow().ok().and_then(|s| s.read_back(field)),
            )
        }

        /// Command の配線。反映は `Refresher::on_update` に任せる。
        #[cfg(feature = "command")]
        fn wire_command(&self) -> Result<(), JsValue> {
            crate::command::wire_command_component(
                self.inner.root.clone(),
                self.shared_component(),
                self.refresher().on_update(),
            )
        }

        /// angle-slider の pointer・keydown 配線。操作は `Refresher::dispatch` へ渡す。
        #[cfg(feature = "angle-slider")]
        fn wire_angle_slider(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::angle_slider::wire_angle_slider_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        /// splitter の pointer・keydown 配線。操作は `Refresher::dispatch` へ渡す。
        #[cfg(feature = "splitter")]
        fn wire_splitter(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::splitter::wire_splitter_events(self.inner.root.clone(), move |a: ActionRef| {
                let _ = r.dispatch(&a.action, &a.payload);
            })
        }

        /// carousel のドラッグ配線。閾値超えの release で `goto` を dispatch する。
        #[cfg(feature = "carousel-motion")]
        fn wire_carousel_motion(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::carousel_motion::wire_carousel_motion_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        /// 汎用 keydown 配線。部品専用の keydown が `preventDefault` したキーを譲るため最後に登録する。
        /// overlay・sidebar・command との排他は `keydown_claim` の登録簿が担う。
        #[cfg(feature = "action-keydown")]
        fn wire_keydown(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::events::wire_keydown(self.inner.root.clone(), move |a: ActionRef| {
                let _ = r.dispatch(&a.action, &a.payload);
            })
        }

        /// SignaturePad のポインタ入力を配線し、`add-stroke` の反映を `Refresher` で行う。
        /// ClearTrigger は headless のクリック配線が dispatch する。
        /// 線（svg）は `template!` が svg を持てないため描画しない。
        #[cfg(feature = "signature-pad")]
        fn wire_signature_pad(&self) -> Result<(), JsValue> {
            crate::headless_signature_pad::wire_signature_pad_component(
                self.inner.root.clone(),
                self.shared_component(),
                self.refresher().on_update(),
            )
        }

        /// Questionnaire の back / next / skip を配線し、通知を `dispatch` で反映する。
        #[cfg(feature = "questionnaire")]
        fn wire_questionnaire(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::questionnaire::wire_questionnaire_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        /// MessageScroller を配線し、`load-more` の通知を `dispatch` で反映する（配線時に無いインスタンスは対象外）。
        #[cfg(feature = "message-scroller")]
        fn wire_message_scroller(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::message_scroller::wire_message_scroller_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        /// DataTable のソート・列表示・ページングを配線し、通知を `dispatch` で反映する（配線時に無いインスタンスは対象外）。
        #[cfg(feature = "data-table")]
        fn wire_data_table(&self) -> Result<(), JsValue> {
            let r = self.refresher();
            crate::data_table::wire_data_table_events(
                self.inner.root.clone(),
                move |a: ActionRef| {
                    let _ = r.dispatch(&a.action, &a.payload);
                },
            )
        }

        fn adopt_single(
            document: &Document,
            container: &Element,
            template: &fandhe_frontend_core::Template,
            comp: &C,
            region: usize,
        ) -> Result<Option<TemplateInstance>, JsValue> {
            let (Some(el), true) = (
                container.first_element_child(),
                container.child_nodes().length() == 1,
            ) else {
                return Ok(None);
            };
            let parsed = ParsedTemplate::new(document, *template)?;
            let owned: Vec<Option<Cow<'_, str>>> = (0..template.bindings().len())
                .map(|b| comp.value(region, b))
                .collect();
            let values = bound_values(template, &owned);
            parsed.adopt(&el, &values)
        }

        fn adopt_list(
            document: &Document,
            container: &Element,
            row: &fandhe_frontend_core::Template,
            comp: &C,
            region: usize,
        ) -> Result<Option<TemplateList>, JsValue> {
            let n = comp.row_count(region);
            let Some(els) = all_elements(container) else {
                return Ok(None);
            };
            if els.len() != n {
                return Ok(None);
            }
            let parsed = ParsedTemplate::new(document, *row)?;
            let mut rows = Vec::with_capacity(n);
            for (pos, el) in els.iter().enumerate() {
                let owned: Vec<Option<Cow<'_, str>>> = (0..row.bindings().len())
                    .map(|b| comp.row_value(region, pos, b))
                    .collect();
                match parsed.adopt(el, &bound_values(row, &owned))? {
                    Some(inst) => rows.push(inst),
                    None => return Ok(None),
                }
            }
            let keys: Vec<Cow<'_, str>> = (0..n).map(|r| comp.row_key(region, r)).collect();
            Ok(TemplateList::from_adopted(container.clone(), parsed, &keys, rows).ok())
        }

        /// 入れ子の一覧を採用する。親の行数・要素の並びが合わない、キー・総行数が上限を超える、
        /// 1 行でも等価でない場合は `None`（一覧全体を作り直す）。
        fn adopt_nested_list(
            document: &Document,
            container: &Element,
            row: &fandhe_frontend_core::Template,
            child: &fandhe_frontend_core::Template,
            comp: &C,
            region: usize,
        ) -> Result<Option<State>, JsValue> {
            let n = comp.row_count(region);
            let Some(els) = all_elements(container) else {
                return Ok(None);
            };
            if els.len() != n {
                return Ok(None);
            }
            let Some((keys, child_keys)) = collect_nested_keys(comp, region) else {
                return Ok(None);
            };
            let parsed = ParsedTemplate::new(document, *row)?;
            let cparsed = ParsedTemplate::new(document, *child)?;
            let mut rows = Vec::with_capacity(n);
            for (pos, el) in els.iter().enumerate() {
                let owned: Vec<Option<Cow<'_, str>>> = (0..row.bindings().len())
                    .map(|b| comp.row_value(region, pos, b))
                    .collect();
                let child_owned: Vec<Vec<Option<Cow<'_, str>>>> = (0..child_keys[pos].len())
                    .map(|c| {
                        (0..child.bindings().len())
                            .map(|b| comp.child_row_value(region, pos, c, b))
                            .collect()
                    })
                    .collect();
                let child_values: Vec<Vec<Option<BoundValue<'_, '_>>>> =
                    child_owned.iter().map(|o| bound_values(child, o)).collect();
                match parsed.adopt_nested(
                    el,
                    &bound_values(row, &owned),
                    &cparsed,
                    &child_keys[pos],
                    &child_values,
                )? {
                    Some(inst) => rows.push(inst),
                    None => return Ok(None),
                }
            }
            Ok(
                TemplateList::from_adopted(container.clone(), parsed, &keys, rows)
                    .ok()
                    .map(|list| State::NestedList {
                        list,
                        child: cparsed,
                    }),
            )
        }

        /// DOM イベントを経由せず action を dispatch して更新を当てる。
        /// - 戻り値: 借用が取れなければ `Reentrant`、未知 action・不正 payload は `UnknownAction`（状態も DOM も不変）
        /// - エラー: 状態は更新済みで、DOM 更新のどこかが失敗した（他の領域の更新と危険属性の除去は済んでいる）
        pub fn dispatch_action(
            &self,
            name: &str,
            payload: &str,
        ) -> Result<DispatchOutcome, JsValue> {
            self.refresher().dispatch(name, payload)
        }

        /// 配線と共有する状態。既存の `wire_*_component` へそのまま渡せる。
        /// ただし `wire_headless_component` など `wire` が配線済みのものへ渡すと二重配線になる。
        pub fn shared_component(&self) -> Rc<RefCell<C>> {
            self.inner.component.clone()
        }

        /// 反映の入口を取得する。
        pub fn refresher(&self) -> Refresher<C> {
            Refresher {
                inner: self.inner.clone(),
            }
        }

        /// 配線が持つ値を runtime と同じ寿命で保持する（drop で解放し、`AnimationLoop` などが止まる）。
        pub fn retain<T: 'static>(&mut self, value: T) {
            self.retained.push(value);
        }

        /// 状態への共有借用。
        ///
        /// # Panics
        ///
        /// `shared_component()` の状態が可変借用中（配線や利用者が `borrow_mut` を握ったまま）だと panic する。
        pub fn component(&self) -> Ref<'_, C> {
            self.inner.component.borrow()
        }

        /// ルート要素。
        pub fn root(&self) -> &Element {
            &self.inner.root
        }
    }

    #[cfg(any(feature = "view-transitions", feature = "view-transition-preset"))]
    impl<C: OwnedView> Refresher<C> {
        /// View Transition で包んで共有状態を差分反映する（feature `view-transitions`）。
        ///
        /// - 状態はコールバックの実行時に読む（遅れて実行されても最新を反映する）
        /// - 非対応のブラウザや呼び出しが throw したときは同期で反映する
        /// - 状態が可変借用中・反映中で見送ったとき、DOM は変えない（失敗も捨てる）
        /// - 呼ぶ前に状態の借用を解放しておく
        #[cfg(feature = "view-transitions")]
        pub fn apply_with_view_transition(&self) {
            self.refresh_in_view_transition(None);
        }

        /// プリセット付きの [`Self::apply_with_view_transition`]（feature `view-transition-preset`）。
        #[cfg(feature = "view-transition-preset")]
        pub fn apply_with_view_transition_named(
            &self,
            preset: crate::view_transition_preset::ViewTransitionPreset,
        ) {
            self.refresh_in_view_transition(Some(preset));
        }

        fn refresh_in_view_transition(
            &self,
            preset: Option<crate::view_transition_preset::ViewTransitionPreset>,
        ) {
            let inner = self.inner.clone();
            // layout-animation: UA が使えるなら旧要素側の名前を呼び出し前に付け、実 VT の
            // コールバックでは JS の FLIP を止めて新要素側にも付ける（同期フォールバックなら JS で動かす）。
            #[cfg(feature = "layout-animation")]
            let scopes = inner.motion.layout_scopes(&inner.containers, |_| true);
            #[cfg(feature = "layout-animation")]
            if !scopes.is_empty() && crate::view_transition::is_supported(&inner.document) {
                crate::shared_layout::assign_transition_names_in(&inner.root, &scopes);
            }
            let document = self.inner.document.clone();
            crate::view_transition::with_view_transition(&document, preset, move |is_real_vt| {
                let _ = inner.refresh_shared(is_real_vt);
                #[cfg(feature = "layout-animation")]
                if is_real_vt && !scopes.is_empty() {
                    crate::shared_layout::assign_transition_names_in(&inner.root, &scopes);
                }
            });
        }
    }

    #[cfg(any(feature = "view-transitions", feature = "view-transition-preset"))]
    impl<C: OwnedView> OwnedRuntime<C> {
        /// [`Refresher::apply_with_view_transition`] へ委譲する。
        #[cfg(feature = "view-transitions")]
        pub fn apply_with_view_transition(&self) {
            self.refresher().apply_with_view_transition();
        }

        /// [`Refresher::apply_with_view_transition_named`] へ委譲する。
        #[cfg(feature = "view-transition-preset")]
        pub fn apply_with_view_transition_named(
            &self,
            preset: crate::view_transition_preset::ViewTransitionPreset,
        ) {
            self.refresher().apply_with_view_transition_named(preset);
        }
    }

    fn bound_values<'b, 'v>(
        t: &'b fandhe_frontend_core::Template,
        owned: &'v [Option<Cow<'_, str>>],
    ) -> Vec<Option<BoundValue<'b, 'v>>> {
        t.bindings()
            .iter()
            .zip(owned)
            .map(|(b, v)| v.as_deref().and_then(|s| b.checked(s)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_op_truth_table() {
        for k in [
            BindKind::Text,
            BindKind::Attr("class"),
            BindKind::UrlAttr("href"),
        ] {
            assert_eq!(write_op(k, Some("v")), WriteOp::Set("v"));
        }
        assert_eq!(write_op(BindKind::Text, None), WriteOp::Set(""));
        assert_eq!(write_op(BindKind::Attr("class"), None), WriteOp::Clear);
        assert_eq!(write_op(BindKind::UrlAttr("href"), None), WriteOp::Clear);
    }

    #[test]
    fn retained_keeps_values_until_drop() {
        let a = std::rc::Rc::new(1u8);
        let b = std::rc::Rc::new(String::from("x"));
        let mut r = Retained::default();
        r.push(a.clone());
        r.push(b.clone());
        assert_eq!(
            (std::rc::Rc::strong_count(&a), std::rc::Rc::strong_count(&b)),
            (2, 2)
        );
        drop(r);
        assert_eq!(
            (std::rc::Rc::strong_count(&a), std::rc::Rc::strong_count(&b)),
            (1, 1)
        );
    }

    #[test]
    fn retained_len_and_is_empty() {
        let mut r = Retained::default();
        assert!(r.is_empty());
        r.push(1u32);
        assert_eq!(r.len(), 1);
        assert!(!r.is_empty());
    }

    #[test]
    fn dangerous_attr_rules() {
        assert!(is_dangerous_attr("onclick", ""));
        assert!(is_dangerous_attr("HREF", "javascript:alert(1)"));
        assert!(is_dangerous_attr("srcset", "javascript:x 1x"));
        assert!(!is_dangerous_attr("href", "/ok"));
        assert!(!is_dangerous_attr("class", "javascript:x"));
    }
}
