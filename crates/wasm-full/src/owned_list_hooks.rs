//! `OwnedRuntime` の一覧の更新前後のフック（crate 内専用）。
//!
//! 行は DOM に目印を出さず、`TemplateList` のキー列とハンドル表で識別する。反映（`Inner::apply`）は
//! 全領域の更新の前に [`ListSnapshot`] を控え（前段）、後に [`ListChange`] を計算して渡す（後段）。
//! 利用者には公開せず、順序は固定する。
//!
//! - 要否: mount 時に 1 回だけ [`MotionPlan`] を作る。opt-in の属性を後から付け外しても反映しない
//! - 外部 DOM の走査・除去・修復はしない。差分は Rust 側のキー列だけから作り、DOM を読み戻さない
//! - 後段は装飾なので失敗しても反映の結果にしない。後段から `Refresher` を呼ばない（再入になる）
//! - 雛形は `Template` の公開情報（束縛の属性名と `html()` の開始タグ）だけで調べる。偽陽性は
//!   その領域でフックが動く費用だけで、偽陰性は配線が効かない不具合なので偽陽性側へ倒す
//! - 呼び出し順の契約（各配線は後続イシューでこの順に足す）
//!   - 前段: shared-layout の捕捉 → FLIP の計測と停止 → presence の撮影 → shared-layout の停止
//!   - 後段: stagger → presence のゴースト → drag → FLIP の再生 → shared-layout の再生
//! - 対象は List 領域だけ。shared-layout を Single 領域へ広げるかは #4426 で判断する
// feature の組み合わせと対象 arch で読まれない項目が出るため、dead_code を許す。
#![allow(dead_code)]

use fandhe_frontend_core::{BindKind, Template};
use std::collections::HashMap;

/// 更新前後のキー列の差分。位置は更新後（`inserted`・`moved`）または更新前（`removed`）の添字。
///
/// - `inserted`: 更新前に無いキーの更新後の位置
/// - `removed`: 更新後に無いキーの更新前の位置
/// - `moved`: 両方にあるキーのうち、残った行どうしの相対順位が変わったものの更新後の位置
///   （`[a,b,c]` から `[c,b,a]` で `b` は順位が変わらないので入らない）
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListChange {
    pub(crate) inserted: Vec<usize>,
    pub(crate) removed: Vec<usize>,
    pub(crate) moved: Vec<usize>,
}

impl ListChange {
    /// 更新前のキー列（初回は空）と更新後のキー列から差分を作る。キーは各列内で一意とする。
    pub(crate) fn between<K: AsRef<str>>(before: &[K], after: &[K]) -> Self {
        let mut before_pos: HashMap<&str, usize> = HashMap::with_capacity(before.len());
        for (i, k) in before.iter().enumerate() {
            before_pos.insert(k.as_ref(), i);
        }
        let mut after_set: HashMap<&str, ()> = HashMap::with_capacity(after.len());
        let mut out = Self::default();
        // 更新前の列で、更新後にも残るキーの更新前の位置（更新前の順）。
        let mut survivors_before: Vec<usize> = Vec::new();
        for (i, k) in after.iter().enumerate() {
            after_set.insert(k.as_ref(), ());
            if !before_pos.contains_key(k.as_ref()) {
                out.inserted.push(i);
            }
        }
        for (i, k) in before.iter().enumerate() {
            if after_set.contains_key(k.as_ref()) {
                survivors_before.push(i);
            } else {
                out.removed.push(i);
            }
        }
        // 残った行の更新前の順位（survivors_before 内の添字）。
        let mut rank_before: HashMap<usize, usize> = HashMap::with_capacity(survivors_before.len());
        for (rank, pos) in survivors_before.iter().enumerate() {
            rank_before.insert(*pos, rank);
        }
        let mut rank_after = 0usize;
        for (i, k) in after.iter().enumerate() {
            if let Some(pos) = before_pos.get(k.as_ref()) {
                if rank_before.get(pos) != Some(&rank_after) {
                    out.moved.push(i);
                }
                rank_after += 1;
            }
        }
        out
    }
}

/// コンテナの opt-in 属性の有無（DOM から切り離した入力）。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ContainerOptIn {
    pub(crate) flip_auto: bool,
    pub(crate) presence_auto: bool,
    pub(crate) stagger_auto_first: bool,
}

/// 1 領域の要否。有効な feature の分のフィールドだけを持つ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RegionPlan {
    #[cfg(feature = "layout-animation")]
    pub(crate) flip: bool,
    #[cfg(feature = "layout-animation")]
    pub(crate) layout_id: bool,
    #[cfg(feature = "presence")]
    pub(crate) presence: bool,
    #[cfg(feature = "stagger")]
    pub(crate) stagger: bool,
    #[cfg(feature = "drag-gesture")]
    pub(crate) drag: bool,
    #[cfg(feature = "drag-gesture")]
    pub(crate) drag_restore: bool,
}

impl RegionPlan {
    /// List 領域の要否を、コンテナの opt-in と行の雛形から導く。
    #[allow(unused_variables)]
    pub(crate) fn derive(optin: ContainerOptIn, row: &Template) -> Self {
        Self {
            #[cfg(feature = "layout-animation")]
            flip: optin.flip_auto,
            #[cfg(feature = "layout-animation")]
            layout_id: template_has_attr(row, "data-fandhe-layout-id"),
            #[cfg(feature = "presence")]
            presence: optin.presence_auto,
            #[cfg(feature = "stagger")]
            stagger: optin.stagger_auto_first,
            #[cfg(feature = "drag-gesture")]
            drag: template_has_attr(row, "data-fandhe-drag"),
            #[cfg(feature = "drag-gesture")]
            drag_restore: template_binds_attr(row, "style")
                || template_binds_attr(row, "data-fandhe-drag-axis"),
        }
    }

    /// 更新前の控え（キー列と行の根）が要るなら `true`。
    pub(crate) fn needs_before(&self) -> bool {
        #[allow(unused_mut)]
        let mut need = false;
        #[cfg(feature = "layout-animation")]
        {
            need |= self.flip || self.layout_id;
        }
        #[cfg(feature = "presence")]
        {
            need |= self.presence;
        }
        need
    }

    /// 後段のフックが要るなら `true`。
    pub(crate) fn needs_after(&self) -> bool {
        !self.is_empty()
    }

    /// どの配線も要らなければ `true`。
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// 領域ごとの要否表。添字は `OwnedView::REGIONS`。
#[derive(Clone, Debug, Default)]
pub(crate) struct MotionPlan {
    pub(crate) regions: Vec<RegionPlan>,
}

impl MotionPlan {
    /// どの領域も要らなければ `true`。この場合、反映はフックのために何もしない。
    pub(crate) fn is_empty(&self) -> bool {
        self.regions.iter().all(RegionPlan::is_empty)
    }
}

/// 領域の更新結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionOutcome {
    /// 一覧ではない領域。
    NotList,
    /// 更新できた。
    Updated,
    /// キー検証か DOM 操作に失敗した。後段の対象にしない。
    Failed,
}

/// 後段の対象にする領域の添字。失敗した領域は種類によらず外す。
pub(crate) fn after_targets(outcomes: &[RegionOutcome], plan: &MotionPlan) -> Vec<usize> {
    outcomes
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            **o == RegionOutcome::Updated && plan.regions.get(*i).is_some_and(|r| r.needs_after())
        })
        .map(|(i, _)| i)
        .collect()
}

/// 雛形が属性 `name` を静的にも束縛でも持つなら `true`。
pub(crate) fn template_has_attr(t: &Template, name: &str) -> bool {
    template_binds_attr(t, name) || html_has_attr(t.html(), name)
}

/// 雛形が属性 `name` を束縛するなら `true`。
pub(crate) fn template_binds_attr(t: &Template, name: &str) -> bool {
    t.bindings().iter().any(|b| match b.kind() {
        BindKind::Attr(n) | BindKind::UrlAttr(n) => n.eq_ignore_ascii_case(name),
        BindKind::Text => false,
    })
}

/// `Template::html()` の開始タグの属性名に `name` があれば `true`。
///
/// html はコンパイル時に作られ、属性値は二重引用符で囲まれ `"`・`<` はエスケープ済み。
/// テキストや属性値の中の文字列を属性名と取り違えない。
pub(crate) fn html_has_attr(html: &str, name: &str) -> bool {
    let b = html.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        i += 1;
        if html[i..].starts_with("!--") {
            i = html[i..].find("-->").map_or(b.len(), |p| i + p + 3);
            continue;
        }
        if i < b.len() && (b[i] == b'/' || b[i] == b'!') {
            i = html[i..].find('>').map_or(b.len(), |p| i + p + 1);
            continue;
        }
        // タグ名を読み飛ばす。
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && b[i] != b'/' {
            i += 1;
        }
        // 属性列。
        loop {
            while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
                i += 1;
            }
            if i >= b.len() || b[i] == b'>' {
                i += 1;
                break;
            }
            let start = i;
            while i < b.len()
                && !b[i].is_ascii_whitespace()
                && b[i] != b'='
                && b[i] != b'>'
                && b[i] != b'/'
            {
                i += 1;
            }
            if html[start..i].eq_ignore_ascii_case(name) {
                return true;
            }
            if i < b.len() && b[i] == b'=' {
                i += 1;
                match b.get(i) {
                    Some(q @ (b'"' | b'\'')) => {
                        let q = *q;
                        i += 1;
                        while i < b.len() && b[i] != q {
                            i += 1;
                        }
                        i += 1;
                    }
                    _ => {
                        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                            i += 1;
                        }
                    }
                }
            }
        }
    }
    false
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::*;

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::{ContainerOptIn, ListChange, MotionPlan, RegionPlan};
    use crate::owned_dom::Region;
    use fandhe_frontend_wasm_client::TemplateInstance;
    use web_sys::Element;

    /// 後段へ渡す一覧の見え方。
    pub(crate) struct ListView<'a> {
        pub(crate) region: usize,
        // container と rows は後続の配線（FLIP・stagger・presence・drag）が読む。
        #[allow(dead_code)]
        pub(crate) container: &'a Element,
        pub(crate) keys: &'a [String],
        #[allow(dead_code)]
        pub(crate) rows: &'a [TemplateInstance],
    }

    /// 前段で控える更新前のキー列と各行の根。後段の終わりに drop する。
    pub(crate) struct ListSnapshot {
        pub(crate) keys: Vec<String>,
        pub(crate) rows: Vec<Element>,
    }

    impl ListSnapshot {
        pub(crate) fn capture(keys: &[String], rows: &[TemplateInstance]) -> Self {
            Self {
                keys: keys.to_vec(),
                rows: rows.iter().map(|r| r.root().clone()).collect(),
            }
        }
    }

    impl MotionPlan {
        /// mount 時に 1 回だけ作る。DOM 読み出しは List 領域のコンテナの `has_attribute` だけ。
        #[cfg_attr(
            not(any(
                feature = "layout-animation",
                feature = "presence",
                feature = "stagger"
            )),
            allow(unused_variables)
        )]
        pub(crate) fn build(regions: &[Region], containers: &[Element]) -> Self {
            let regions = regions
                .iter()
                .zip(containers)
                .map(|(r, c)| match r {
                    Region::Single { .. } => RegionPlan::default(),
                    Region::List { row, .. } => RegionPlan::derive(
                        ContainerOptIn {
                            #[cfg(feature = "layout-animation")]
                            flip_auto: c.has_attribute("data-fandhe-flip-auto"),
                            #[cfg(not(feature = "layout-animation"))]
                            flip_auto: false,
                            #[cfg(feature = "presence")]
                            presence_auto: c.has_attribute("data-fandhe-presence-auto"),
                            #[cfg(not(feature = "presence"))]
                            presence_auto: false,
                            #[cfg(feature = "stagger")]
                            stagger_auto_first: c.has_attribute("data-fandhe-stagger-auto-first"),
                            #[cfg(not(feature = "stagger"))]
                            stagger_auto_first: false,
                        },
                        row,
                    ),
                })
                .collect();
            Self { regions }
        }
    }

    /// 後段の入口。差分を計算して配線へ渡す（配線は後続イシューで足す）。
    /// `snapshot` が `None`（初回・控え不要）なら更新前は空とみなす。
    pub(crate) fn run_after(view: &ListView<'_>, initial: bool, snapshot: Option<&ListSnapshot>) {
        let empty: [String; 0] = [];
        let before: &[String] = snapshot.map_or(&empty[..], |s| &s.keys[..]);
        let change = ListChange::between(before, view.keys);
        let removed: Vec<Element> = snapshot
            .map(|s| {
                change
                    .removed
                    .iter()
                    .filter_map(|&i| s.rows.get(i).cloned())
                    .collect()
            })
            .unwrap_or_default();
        #[cfg(test)]
        record::push(view, initial, before, &change, removed);
        #[cfg(not(test))]
        let _ = (
            view.region,
            view.container,
            view.rows,
            initial,
            change,
            removed,
        );
    }

    #[cfg(test)]
    pub(crate) mod record {
        use super::{ListChange, ListView};
        use std::cell::RefCell;
        use web_sys::Element;

        pub(crate) struct HookCall {
            pub(crate) region: usize,
            pub(crate) initial: bool,
            pub(crate) before: Vec<String>,
            pub(crate) inserted: Vec<String>,
            pub(crate) moved: Vec<String>,
            pub(crate) removed: Vec<String>,
            pub(crate) removed_els: Vec<Element>,
        }

        thread_local! {
            static CALLS: RefCell<Vec<HookCall>> = const { RefCell::new(Vec::new()) };
        }

        pub(super) fn push(
            view: &ListView<'_>,
            initial: bool,
            before: &[String],
            change: &ListChange,
            removed_els: Vec<Element>,
        ) {
            let after = |idx: &[usize]| -> Vec<String> {
                idx.iter().map(|&i| view.keys[i].clone()).collect()
            };
            let call = HookCall {
                region: view.region,
                initial,
                before: before.to_vec(),
                inserted: after(&change.inserted),
                moved: after(&change.moved),
                removed: change.removed.iter().map(|&i| before[i].clone()).collect(),
                removed_els,
            };
            CALLS.with(|c| c.borrow_mut().push(call));
        }

        pub(crate) fn take() -> Vec<HookCall> {
            CALLS.with(|c| std::mem::take(&mut *c.borrow_mut()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::template;

    fn ch(b: &[&str], a: &[&str]) -> ListChange {
        ListChange::between(b, a)
    }

    #[test]
    fn change_initial_inserts_everything() {
        let c = ch(&[], &["a", "b"]);
        assert_eq!(
            (c.inserted, c.removed, c.moved),
            (vec![0, 1], vec![], vec![])
        );
    }

    #[test]
    fn change_insert_append_remove_clear() {
        assert_eq!(ch(&["a", "c"], &["a", "b", "c"]).inserted, vec![1]);
        assert_eq!(ch(&["a"], &["a", "b"]).inserted, vec![1]);
        let c = ch(&["a", "b", "c"], &["a", "c"]);
        assert_eq!((c.removed, c.moved, c.inserted), (vec![1], vec![], vec![]));
        let c = ch(&["a", "b"], &[]);
        assert_eq!(c.removed, vec![0, 1]);
        let c = ch(&["a", "b"], &["x", "y"]);
        assert_eq!((c.inserted, c.removed), (vec![0, 1], vec![0, 1]));
    }

    #[test]
    fn change_moves_use_rank_among_survivors() {
        assert_eq!(ch(&["a", "b"], &["b", "a"]).moved, vec![0, 1]);
        assert_eq!(ch(&["a", "b", "c"], &["c", "b", "a"]).moved, vec![0, 2]);
        assert_eq!(
            ch(&["a", "b", "c"], &["a", "b", "c"]),
            ListChange::default()
        );
        // 削除と挿入が混ざっても、残った行の相対順位だけで決まる。
        let c = ch(&["a", "x", "b"], &["n", "a", "b"]);
        assert_eq!((c.inserted, c.removed, c.moved), (vec![0], vec![1], vec![]));
    }

    #[test]
    fn html_scan_matches_attribute_names_only() {
        let h = r#"<li data-fandhe-drag-axis="x" title="data-fandhe-drag">data-fandhe-drag &lt;b data-fandhe-drag&gt;</li>"#;
        assert!(html_has_attr(h, "data-fandhe-drag-axis"));
        assert!(!html_has_attr(h, "data-fandhe-drag"));
        assert!(html_has_attr(
            r#"<li data-fandhe-drag>x</li>"#,
            "data-fandhe-drag"
        ));
        assert!(html_has_attr(
            r#"<ul><li id="a"><b class="c" data-fandhe-drag></b></li></ul>"#,
            "data-fandhe-drag"
        ));
        assert!(!html_has_attr("<li>x</li>", "data-fandhe-drag"));
    }

    #[test]
    fn template_attr_detection_covers_static_and_bound() {
        let stat = template!("li"("data-fandhe-layout-id" = "x")[text]);
        let bound = template!("li"("data-fandhe-layout-id" = bind)[text]);
        let none = template!("li"("class" = bind)[text]);
        assert!(template_has_attr(&stat, "data-fandhe-layout-id"));
        assert!(template_has_attr(&bound, "data-fandhe-layout-id"));
        assert!(!template_has_attr(&none, "data-fandhe-layout-id"));
        assert!(template_binds_attr(&none, "CLASS"));
        assert!(!template_binds_attr(&stat, "data-fandhe-layout-id"));
    }

    #[cfg(all(
        feature = "layout-animation",
        feature = "presence",
        feature = "stagger",
        feature = "drag-gesture"
    ))]
    #[test]
    fn region_plan_derivation() {
        let row = template!("li"("style" = bind)[text]);
        let none = RegionPlan::derive(ContainerOptIn::default(), &template!("li"[text]));
        assert!(none.is_empty() && !none.needs_before() && !none.needs_after());
        let p = RegionPlan::derive(
            ContainerOptIn {
                flip_auto: true,
                ..Default::default()
            },
            &row,
        );
        assert!(p.flip && p.drag_restore && !p.drag && !p.presence && p.needs_before());
        let p = RegionPlan::derive(
            ContainerOptIn {
                stagger_auto_first: true,
                ..Default::default()
            },
            &template!("li"[text]),
        );
        assert!(p.stagger && !p.needs_before() && p.needs_after());
        let p = RegionPlan::derive(
            ContainerOptIn::default(),
            &template!("li"("data-fandhe-drag" = "")[text]),
        );
        assert!(p.drag && !p.needs_before() && p.needs_after());
    }

    #[test]
    fn empty_plan_is_empty() {
        assert!(MotionPlan::default().is_empty());
        assert!(MotionPlan {
            regions: vec![RegionPlan::default(); 2]
        }
        .is_empty());
    }

    #[test]
    fn failed_regions_are_not_after_targets() {
        #[allow(unused_mut)]
        let mut p = RegionPlan::default();
        #[cfg(feature = "stagger")]
        {
            p.stagger = true;
        }
        let plan = MotionPlan {
            regions: vec![p; 4],
        };
        let outcomes = [
            RegionOutcome::NotList,
            RegionOutcome::Updated,
            RegionOutcome::Failed,
            RegionOutcome::Updated,
        ];
        #[cfg(feature = "stagger")]
        assert_eq!(after_targets(&outcomes, &plan), vec![1, 3]);
        #[cfg(not(feature = "stagger"))]
        assert!(after_targets(&outcomes, &plan).is_empty());
    }
}

#[cfg(all(
    test,
    target_arch = "wasm32",
    any(feature = "layout-animation", feature = "presence")
))]
mod browser_tests {
    use super::record::{take, HookCall};
    use crate::owned_dom::{OwnedRuntime, OwnedView, Region};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use std::borrow::Cow;
    use wasm_bindgen_test::*;
    use web_sys::{Document, Element};

    wasm_bindgen_test_configure!(run_in_browser);

    const ROW: Template = template!("li"[text]);

    #[derive(Default)]
    struct App {
        a: Vec<String>,
        b: Vec<String>,
    }

    impl Component for App {
        type Action = ();
        fn update(&mut self, _: ()) {}
        fn view(&self) -> fandhe_frontend_core::Node {
            fandhe_frontend_core::text("")
        }
        fn decode_action(_: &str, _: &str) -> Option<()> {
            None
        }
    }

    impl OwnedView for App {
        const REGIONS: &'static [Region] = &[
            Region::List {
                container: "hk-a",
                row: ROW,
            },
            Region::List {
                container: "hk-b",
                row: ROW,
            },
        ];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, r: usize) -> usize {
            self.list(r).len()
        }
        fn row_key(&self, r: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.list(r)[row].as_str())
        }
        fn row_value(&self, r: usize, row: usize, _: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.list(r)[row].as_str()))
        }
    }

    impl App {
        fn list(&self, r: usize) -> &[String] {
            if r == 0 {
                &self.a
            } else {
                &self.b
            }
        }
    }

    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    fn doc() -> Document {
        web_sys::window().unwrap().document().unwrap()
    }

    /// `#hk-root` の下に 2 つの一覧のコンテナを作る。`opt_in` が偽の一覧は属性を付けない。
    fn page(opt_a: bool, opt_b: bool) -> Element {
        let d = doc();
        if let Some(old) = d.get_element_by_id("hk-root") {
            old.remove();
        }
        let root = d.create_element("div").unwrap();
        root.set_id("hk-root");
        for (id, opt) in [("hk-a", opt_a), ("hk-b", opt_b)] {
            let ul = d.create_element("ul").unwrap();
            ul.set_id(id);
            if opt {
                ul.set_attribute("data-fandhe-flip-auto", "").unwrap();
                ul.set_attribute("data-fandhe-presence-auto", "").unwrap();
            }
            root.append_child(&ul).unwrap();
        }
        d.body().unwrap().append_child(&root).unwrap();
        root
    }

    fn set(rt: &OwnedRuntime<App>, a: &[&str], b: &[&str]) -> Result<bool, wasm_bindgen::JsValue> {
        {
            let c = rt.shared_component();
            let mut c = c.borrow_mut();
            c.a = keys(a);
            c.b = keys(b);
        }
        rt.refresher().refresh()
    }

    fn calls_for(calls: &[HookCall], region: usize) -> Vec<&HookCall> {
        calls.iter().filter(|c| c.region == region).collect()
    }

    #[wasm_bindgen_test]
    fn mount_is_initial_and_inserts_every_row() {
        page(true, false);
        let _ = take();
        let _rt = OwnedRuntime::mount(
            "hk-root",
            App {
                a: keys(&["x", "y"]),
                b: vec![],
            },
        )
        .unwrap();
        let calls = take();
        assert_eq!(calls.len(), 1);
        let c = &calls[0];
        assert!(c.initial && c.region == 0 && c.before.is_empty());
        assert_eq!(c.inserted, ["x", "y"]);
        assert!(c.moved.is_empty() && c.removed.is_empty());
    }

    #[wasm_bindgen_test]
    fn insert_move_remove_report_the_right_diff() {
        let root = page(true, false);
        let rt = OwnedRuntime::mount(
            "hk-root",
            App {
                a: keys(&["a", "b", "c"]),
                b: vec![],
            },
        )
        .unwrap();
        let _ = take();
        let list = root.query_selector("#hk-a").unwrap().unwrap();
        let before: Vec<Element> = (0..3).map(|i| list.children().item(i).unwrap()).collect();

        assert!(set(&rt, &["a", "n", "b", "c"], &[]).unwrap());
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert!(!c.initial);
        assert_eq!(
            (c.inserted.clone(), c.moved.len(), c.removed.len()),
            (keys(&["n"]), 0, 0)
        );

        assert!(set(&rt, &["c", "n", "b", "a"], &[]).unwrap());
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert!(c.inserted.is_empty() && c.removed.is_empty());
        assert_eq!(c.moved, ["c", "a"]);
        // 移動は同じノードのまま。
        assert!(list
            .children()
            .item(0)
            .unwrap()
            .is_same_node(Some(&before[2])));

        assert!(set(&rt, &["c", "n", "a"], &[]).unwrap());
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert_eq!(c.removed, ["b"]);
        assert_eq!(c.removed_els.len(), 1);
        assert!(c.removed_els[0].is_same_node(Some(&before[1])));
        assert!(!c.removed_els[0].is_connected());
    }

    #[wasm_bindgen_test]
    fn lists_without_opt_in_never_call_hooks() {
        page(false, false);
        let rt = OwnedRuntime::mount(
            "hk-root",
            App {
                a: keys(&["a"]),
                b: keys(&["b"]),
            },
        )
        .unwrap();
        let _ = take();
        assert!(set(&rt, &["a", "z"], &["q"]).unwrap());
        assert!(take().is_empty());
    }

    #[wasm_bindgen_test]
    fn failed_region_skips_its_hook_and_the_other_still_runs() {
        page(true, true);
        let rt = OwnedRuntime::mount("hk-root", App::default()).unwrap();
        let _ = take();
        // 領域 0 は重複キーで検証に落ちる。
        assert!(set(&rt, &["d", "d"], &["ok"]).is_err());
        let calls = take();
        assert!(calls_for(&calls, 0).is_empty());
        assert_eq!(calls_for(&calls, 1).len(), 1);
        assert_eq!(calls_for(&calls, 1)[0].inserted, ["ok"]);
    }

    #[wasm_bindgen_test]
    fn reentrant_refresh_does_not_call_hooks() {
        page(true, false);
        let rt = OwnedRuntime::mount("hk-root", App::default()).unwrap();
        let _ = take();
        let shared = rt.shared_component();
        let _guard = shared.borrow_mut();
        assert!(!rt.refresher().refresh().unwrap());
        assert!(take().is_empty());
    }

    #[wasm_bindgen_test]
    fn hydrate_first_pass_is_initial_with_all_rows_inserted() {
        let root = page(true, false);
        let list = root.query_selector("#hk-a").unwrap().unwrap();
        for k in ["p", "q"] {
            let li = doc().create_element("li").unwrap();
            li.set_text_content(Some(k));
            list.append_child(&li).unwrap();
        }
        let _ = take();
        let _rt = OwnedRuntime::hydrate(
            "hk-root",
            App {
                a: keys(&["p", "q"]),
                b: vec![],
            },
        )
        .unwrap();
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert!(c.initial && c.before.is_empty());
        assert_eq!(c.inserted, ["p", "q"]);
    }
}
