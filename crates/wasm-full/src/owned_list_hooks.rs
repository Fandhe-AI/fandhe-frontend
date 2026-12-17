//! `OwnedRuntime` の一覧の更新前後のフック（crate 内専用）。
//!
//! 行は DOM に目印を出さず、`TemplateList` のキー列とハンドル表で識別する。反映（`Inner::apply`）は
//! `MotionPlan::begin` で全領域の更新の前に `ListSnapshot` を控え（前段）、`ApplyPass::finish` で
//! 更新の後に [`ListChange`] を計算して渡す（後段）。全行を挿入として扱うのは初回だけにする。
//! 利用者には公開せず、順序は固定する。
//!
//! - 要否: mount 時に 1 回だけ [`MotionPlan`] を作る。opt-in の属性を後から付け外しても反映しない
//! - 外部 DOM の走査・除去・修復はしない。差分は Rust 側のキー列だけから作り、DOM を読み戻さない
//! - 後段は装飾なので失敗しても反映の結果にしない。後段から `Refresher` を呼ばない（再入になる）
//! - 雛形は `Template` の公開情報（束縛の属性名と `html()` の開始タグ）だけで調べる。偽陽性は
//!   その領域でフックが動く費用だけで、偽陰性は配線が効かない不具合なので偽陽性側へ倒す
//! - 前段・後段の呼び出し順の契約は `docs/design/csr-dom-ownership-model.md` の追補に従う
//! - FLIP は List 領域だけ。shared-layout は Single 領域の雛形が作る要素も対象にする
//!   （id が別の要素へ移る構成を表すため。対象は領域のコンテナの子孫だけ）
use fandhe_frontend_core::{BindKind, Template};
use std::collections::{HashMap, HashSet};

/// 更新前後のキー列の差分。位置は更新後（`inserted`・`moved`）または更新前（`removed`）の添字。
///
/// - `inserted`: 更新前に無いキーの更新後の位置
/// - `removed`: 更新後に無いキーの更新前の位置
/// - `moved`: 両方にあるキーのうち、残った行どうしの相対順位が変わったものの更新後の位置
///   （`[a,b,c]` から `[c,b,a]` で `b` は順位が変わらないので入らない）
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListChange {
    pub(crate) inserted: Vec<usize>,
    pub(crate) removed: Vec<usize>,
    pub(crate) moved: Vec<usize>,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl ListChange {
    /// 更新前のキー列（初回は空）と更新後のキー列から差分を作る。キーは各列内で一意とする。
    pub(crate) fn between<'a, B, A>(before: B, after: A) -> Self
    where
        B: Iterator<Item = &'a str> + Clone,
        A: Iterator<Item = &'a str> + Clone,
    {
        let mut before_pos: HashMap<&str, usize> = HashMap::with_capacity(before.size_hint().0);
        for (i, k) in before.clone().enumerate() {
            before_pos.insert(k, i);
        }
        let mut after_set: HashSet<&str> = HashSet::with_capacity(after.size_hint().0);
        let mut out = Self::default();
        // 更新前の列で、更新後にも残るキーの更新前の位置（更新前の順）。
        let mut survivors_before: Vec<usize> = Vec::new();
        for (i, k) in after.clone().enumerate() {
            after_set.insert(k);
            if !before_pos.contains_key(k) {
                out.inserted.push(i);
            }
        }
        for (i, k) in before.enumerate() {
            if after_set.contains(k) {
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
        for (i, k) in after.enumerate() {
            if let Some(pos) = before_pos.get(k) {
                if rank_before.get(pos) != Some(&rank_after) {
                    out.moved.push(i);
                }
                rank_after += 1;
            }
        }
        out
    }

    /// 差分が無ければ `true`。
    #[cfg_attr(not(feature = "stagger"), allow(dead_code))]
    pub(crate) fn is_empty(&self) -> bool {
        self.inserted.is_empty() && self.removed.is_empty() && self.moved.is_empty()
    }
}

/// コンテナの opt-in 属性の有無（DOM から切り離した入力）。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ContainerOptIn {
    #[cfg_attr(not(feature = "layout-animation"), allow(dead_code))]
    pub(crate) flip_auto: bool,
    #[cfg_attr(not(feature = "presence"), allow(dead_code))]
    pub(crate) presence_auto: bool,
    #[cfg_attr(not(feature = "stagger"), allow(dead_code))]
    pub(crate) stagger_auto_first: bool,
    /// stagger の添字で、値が増える方向の上書きを止めるか（コンテナの `data-fandhe-presence-auto`）。
    #[cfg_attr(not(feature = "stagger"), allow(dead_code))]
    pub(crate) stagger_freeze: bool,
}

/// 1 領域の要否。有効な feature の分のフィールドだけを持つ。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RegionPlan {
    #[cfg(feature = "layout-animation")]
    pub(crate) flip: bool,
    #[cfg(feature = "layout-animation")]
    pub(crate) layout_id: bool,
    /// `layout_id` かつ雛形が `style` を束縛する（進行中の shared の復元が束縛値を上書きしない
    /// ように、書き込みの前に止める）。
    #[cfg(feature = "layout-animation")]
    pub(crate) layout_style: bool,
    #[cfg(feature = "presence")]
    pub(crate) presence: bool,
    #[cfg(feature = "stagger")]
    pub(crate) stagger: bool,
    #[cfg(feature = "stagger")]
    pub(crate) stagger_freeze: bool,
    #[cfg(feature = "drag-gesture")]
    pub(crate) drag: bool,
    #[cfg(feature = "drag-gesture")]
    pub(crate) drag_restore: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl RegionPlan {
    /// List 領域の要否を、コンテナの opt-in と行の雛形から導く。
    #[allow(unused_variables)]
    pub(crate) fn derive(optin: ContainerOptIn, row: &Template) -> Self {
        Self {
            #[cfg(feature = "layout-animation")]
            flip: optin.flip_auto,
            #[cfg(feature = "layout-animation")]
            layout_id: template_has_attr(row, "data-fandhe-layout-id"),
            #[cfg(feature = "layout-animation")]
            layout_style: template_has_attr(row, "data-fandhe-layout-id")
                && template_binds_attr(row, "style"),
            #[cfg(feature = "presence")]
            presence: optin.presence_auto,
            #[cfg(feature = "stagger")]
            stagger: optin.stagger_auto_first,
            #[cfg(feature = "stagger")]
            stagger_freeze: optin.stagger_auto_first && optin.stagger_freeze,
            #[cfg(feature = "drag-gesture")]
            drag: template_has_attr(row, "data-fandhe-drag"),
            // 復元が要るのは、行の更新で書き換わりうる `style`・軸・`data-fandhe-drag` を束縛するときだけ。
            #[cfg(feature = "drag-gesture")]
            drag_restore: template_has_attr(row, "data-fandhe-drag")
                && (template_binds_attr(row, "style")
                    || template_binds_attr(row, "data-fandhe-drag-axis")
                    || template_binds_attr(row, "data-fandhe-drag")),
        }
    }

    /// Single 領域の要否。立てるのは `layout_id`・`layout_style` だけ（FLIP・presence・stagger は
    /// 一覧の配線で、drag を Single へ広げるかは別途判断する）。
    #[allow(unused_variables)]
    pub(crate) fn derive_single(template: &Template) -> Self {
        Self {
            #[cfg(feature = "layout-animation")]
            layout_id: template_has_attr(template, "data-fandhe-layout-id"),
            #[cfg(feature = "layout-animation")]
            layout_style: template_has_attr(template, "data-fandhe-layout-id")
                && template_binds_attr(template, "style"),
            ..Self::default()
        }
    }

    /// 更新前の行の根の控えが要るなら `true`（前段の計測と presence の撮影）。
    /// キー列は [`Self::needs_after`] の領域なら常に控える。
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

    /// 入力が前回と同じなら前段の FLIP の計測と停止を省ける領域なら `true`
    /// （FLIP か、束縛した `style` を守るための shared の停止を行う領域）。
    #[cfg(feature = "layout-animation")]
    pub(crate) fn layout_before(&self) -> bool {
        self.flip || self.layout_style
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
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, Default)]
pub(crate) struct MotionPlan {
    pub(crate) regions: Vec<RegionPlan>,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
impl MotionPlan {
    /// どの領域も要らなければ `true`。この場合、反映はフックのために何もしない。
    pub(crate) fn is_empty(&self) -> bool {
        self.regions.iter().all(RegionPlan::is_empty)
    }
}

/// 領域の更新結果。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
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
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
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
// 雛形を調べるのは layout-animation と drag-gesture の要否だけ。
#[cfg_attr(
    any(
        not(target_arch = "wasm32"),
        not(any(feature = "layout-animation", feature = "drag-gesture"))
    ),
    allow(dead_code)
)]
pub(crate) fn template_has_attr(t: &Template, name: &str) -> bool {
    template_binds_attr(t, name) || html_has_attr(t.html(), name)
}

/// 雛形が属性 `name` を束縛するなら `true`。
// 雛形を調べるのは layout-animation と drag-gesture の要否だけ。
#[cfg_attr(
    any(
        not(target_arch = "wasm32"),
        not(any(feature = "layout-animation", feature = "drag-gesture"))
    ),
    allow(dead_code)
)]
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
// 雛形を調べるのは layout-animation と drag-gesture の要否だけ。
#[cfg_attr(
    any(
        not(target_arch = "wasm32"),
        not(any(feature = "layout-animation", feature = "drag-gesture"))
    ),
    allow(dead_code)
)]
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
mod dom {
    use super::{after_targets, ContainerOptIn, ListChange, MotionPlan, RegionOutcome, RegionPlan};
    use crate::owned_dom::Region;
    #[cfg(feature = "layout-animation")]
    use fandhe_frontend_animation::flip::Rect;
    #[cfg(feature = "layout-animation")]
    use fandhe_frontend_animation::shared_layout::SharedSnapshot;
    use fandhe_frontend_wasm_client::{KeyList, TemplateInstance, TemplateList};
    #[cfg(feature = "layout-animation")]
    use std::collections::HashMap;
    use web_sys::Element;

    /// 後段へ渡す一覧の見え方。
    pub(crate) struct ListView<'a> {
        pub(crate) region: usize,
        // container と rows は後続の配線（FLIP・stagger・presence・drag）が読む。
        pub(crate) container: &'a Element,
        pub(crate) keys: &'a KeyList,
        pub(crate) rows: &'a [TemplateInstance],
    }

    /// 前段で控える更新前のキー列と各行の根。後段の終わりに drop する。
    /// 行の根は `needs_before` の領域だけ控え、それ以外は空（キー列だけの安価な控え）。
    pub(crate) struct ListSnapshot {
        pub(crate) keys: KeyList,
        pub(crate) rows: Vec<Element>,
        /// 前段で測った更新前の見た目の矩形（FLIP の領域だけ）。
        #[cfg(feature = "layout-animation")]
        pub(crate) flip_first: Option<HashMap<String, Rect>>,
        /// presence の領域だけ埋める、削除前の行の座標（`HtmlElement` の行だけ）。
        #[cfg(feature = "presence")]
        pub(crate) presence: Vec<fandhe_frontend_animation::presence::RowSnapshot>,
    }

    impl ListSnapshot {
        /// `rows` が `None` ならキー列だけを控える。
        pub(crate) fn capture(keys: &KeyList, rows: Option<&[TemplateInstance]>) -> Self {
            Self {
                keys: keys.clone(),
                rows: rows
                    .map_or_else(Vec::new, |rs| rs.iter().map(|r| r.root().clone()).collect()),
                #[cfg(feature = "layout-animation")]
                flip_first: None,
                #[cfg(feature = "presence")]
                presence: Vec::new(),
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
                    Region::Single { template, .. } => RegionPlan::derive_single(template),
                    Region::List { row, .. } | Region::NestedList { row, .. } => {
                        RegionPlan::derive(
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
                                stagger_auto_first: c
                                    .has_attribute("data-fandhe-stagger-auto-first"),
                                #[cfg(not(feature = "stagger"))]
                                stagger_auto_first: false,
                                #[cfg(feature = "stagger")]
                                stagger_freeze: c
                                    .has_attribute(crate::stagger_index::PRESENCE_AUTO_ATTR),
                                #[cfg(not(feature = "stagger"))]
                                stagger_freeze: false,
                            },
                            row,
                        )
                    }
                })
                .collect();
            Self { regions }
        }
    }

    /// 1 回の反映の前段の控えと各領域の結果。[`MotionPlan::begin`] で作り [`ApplyPass::finish`] で
    /// 後段を呼ぶ。フックが要らない反映では何も控えず、各メソッドは何もしない。
    pub(crate) struct ApplyPass<'p> {
        plan: &'p MotionPlan,
        track: bool,
        initial: bool,
        snapshots: Vec<Option<ListSnapshot>>,
        outcomes: Vec<RegionOutcome>,
        /// UA に任せる View Transition の反映。FLIP と shared-layout は JS 側で動かさない。
        #[cfg(feature = "layout-animation")]
        ua_vt: bool,
        #[cfg(feature = "layout-animation")]
        shared: Option<SharedSnapshot>,
    }

    impl MotionPlan {
        /// 前段。`lists` は全領域を順に（一覧でない領域は `None`）。`initial` は初回の反映で、
        /// 更新前を空とみなすので控えない。後段を持つ領域はキー列を、前段が要る領域は行の根も控える。
        ///
        /// layout-animation は初回でなく `ua_vt` でもないとき、次の順で行う。
        /// 1. shared の捕捉 2. FLIP の計測と停止（束縛の書き込みより前に止める）
        /// 3. 束縛した `style` を上書きし得る shared と、行自身の shared を止める
        /// - `unchanged[i]` が真の領域（入力が前回の成功した反映と同じ）は 2・3 を省く
        /// - `ua_vt` のときは計測せず、全領域で 2・3 の停止と、`layout_id` の領域の配下の shared の停止だけを行う
        #[cfg_attr(
            not(all(feature = "layout-animation", feature = "presence")),
            allow(unused_variables, unused_mut)
        )]
        pub(crate) fn begin<'a>(
            &self,
            lists: impl Iterator<Item = Option<&'a TemplateList>>,
            initial: bool,
            root: &Element,
            containers: &[Element],
            ua_vt: bool,
            unchanged: &[bool],
        ) -> ApplyPass<'_> {
            let track = !self.is_empty();
            let mut snapshots: Vec<Option<ListSnapshot>> = if track && !initial {
                lists
                    .zip(self.regions.iter())
                    .enumerate()
                    .map(|(i, (l, r))| match l {
                        Some(l) if r.needs_after() => {
                            #[allow(unused_mut)]
                            let mut snap =
                                ListSnapshot::capture(l.keys(), r.needs_before().then(|| l.rows()));
                            #[cfg(feature = "presence")]
                            if r.presence {
                                snap.presence = capture_presence(containers.get(i), l);
                            }
                            Some(snap)
                        }
                        _ => None,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            #[cfg(feature = "layout-animation")]
            let shared = match (track && !initial, ua_vt) {
                (true, false) => self.capture_layout(&mut snapshots, root, containers, unchanged),
                (true, true) => {
                    self.stop_layout(&snapshots, root, containers, &[]);
                    // UA が書き込み後の状態を取り込むので、静的な style の子孫の shared も止める。
                    for scope in self.layout_scopes(containers, |_| true) {
                        crate::shared_layout::stop_within(root, &scope);
                    }
                    None
                }
                (false, _) => None,
            };
            ApplyPass {
                plan: self,
                track,
                initial,
                snapshots,
                outcomes: Vec::new(),
                #[cfg(feature = "layout-animation")]
                ua_vt,
                #[cfg(feature = "layout-animation")]
                shared,
            }
        }

        #[cfg(feature = "layout-animation")]
        fn capture_layout(
            &self,
            snapshots: &mut [Option<ListSnapshot>],
            root: &Element,
            containers: &[Element],
            unchanged: &[bool],
        ) -> Option<SharedSnapshot> {
            let scopes = self.layout_scopes(containers, |_| true);
            let shared = if scopes.is_empty() {
                None
            } else {
                crate::shared_layout::capture_before_in(&scopes)
            };
            for (i, snap) in snapshots.iter_mut().enumerate() {
                let (Some(snap), Some(plan), Some(container)) =
                    (snap.as_mut(), self.regions.get(i), containers.get(i))
                else {
                    continue;
                };
                if plan.flip && !unchanged.get(i).copied().unwrap_or(false) {
                    let pairs: Vec<(&str, &Element)> =
                        snap.keys.iter().zip(snap.rows.iter()).collect();
                    snap.flip_first =
                        Some(crate::layout_flip::capture_before_rows(container, &pairs));
                }
            }
            self.stop_layout(snapshots, root, containers, unchanged);
            shared
        }

        /// 書き込みの前に止める: FLIP（計測済みの領域は停止済み）、束縛した `style` を上書きし得る
        /// shared、行自身の shared。`unchanged[i]` が真の領域は止めない。
        #[cfg(feature = "layout-animation")]
        fn stop_layout(
            &self,
            snapshots: &[Option<ListSnapshot>],
            root: &Element,
            containers: &[Element],
            unchanged: &[bool],
        ) {
            for (i, container) in containers.iter().enumerate() {
                let Some(plan) = self.regions.get(i) else {
                    continue;
                };
                if unchanged.get(i).copied().unwrap_or(false) {
                    continue;
                }
                let snap = snapshots.get(i).and_then(Option::as_ref);
                if let (true, Some(snap)) = (plan.flip, snap) {
                    if snap.flip_first.is_none() {
                        crate::layout_flip::stop_rows(container, snap.keys.iter());
                    }
                }
                if plan.layout_style {
                    crate::shared_layout::stop_within(root, container);
                }
                if let (true, Some(snap)) = (plan.flip && plan.layout_id, snap) {
                    crate::shared_layout::stop_elements(root, &snap.rows);
                }
            }
        }

        /// `layout_id` が立った領域のうち `keep(領域の添字)` が真のコンテナ。
        #[cfg(feature = "layout-animation")]
        pub(crate) fn layout_scopes(
            &self,
            containers: &[Element],
            keep: impl Fn(usize) -> bool,
        ) -> Vec<Element> {
            self.regions
                .iter()
                .zip(containers)
                .enumerate()
                .filter(|(i, (r, _))| r.layout_id && keep(*i))
                .map(|(_, (_, c))| c.clone())
                .collect()
        }
    }

    /// presence の前段。コンテナを座標の基準にしてから、削除前の行の座標を撮る。
    #[cfg(feature = "presence")]
    fn capture_presence(
        container: Option<&Element>,
        list: &TemplateList,
    ) -> Vec<fandhe_frontend_animation::presence::RowSnapshot> {
        use wasm_bindgen::JsCast;
        if let Some(c) = container.and_then(|c| c.dyn_ref::<web_sys::HtmlElement>()) {
            fandhe_frontend_animation::presence::ensure_positioned(c);
        }
        fandhe_frontend_animation::presence::snapshot_keyed_rows(
            list.keys()
                .iter()
                .zip(list.rows().iter().map(TemplateInstance::root)),
        )
    }

    impl ApplyPass<'_> {
        /// 領域の更新結果を領域の順に記録する。`None` は一覧でない領域、`Some(ok)` は一覧の更新の成否。
        pub(crate) fn record(&mut self, list_ok: Option<bool>) {
            if self.track {
                self.outcomes.push(match list_ok {
                    None => RegionOutcome::NotList,
                    Some(true) => RegionOutcome::Updated,
                    Some(false) => RegionOutcome::Failed,
                });
            }
        }

        /// 後段。失敗した領域は対象にしない。`lists` と `containers` は全領域を順に。
        /// 一覧ごとの後段（FLIP は最後）の後に、shared-layout を root 単位で 1 回再生する。
        #[cfg_attr(not(feature = "layout-animation"), allow(unused_variables, unused_mut))]
        pub(crate) fn finish<'a>(
            mut self,
            lists: impl Iterator<Item = Option<&'a TemplateList>>,
            containers: &[Element],
            root: &Element,
        ) {
            if !self.track {
                return;
            }
            #[cfg(feature = "layout-animation")]
            let mut flipped: Vec<Element> = Vec::new();
            let targets = after_targets(&self.outcomes, self.plan);
            for (i, list) in lists.enumerate() {
                if !targets.contains(&i) {
                    continue;
                }
                if let (Some(list), Some(container)) = (list, containers.get(i)) {
                    let view = ListView {
                        region: i,
                        container,
                        keys: list.keys(),
                        rows: list.rows(),
                    };
                    let Some(plan) = self.plan.regions.get(i) else {
                        continue;
                    };
                    run_after(
                        &view,
                        plan,
                        self.initial,
                        self.snapshots.get(i).and_then(Option::as_ref),
                    );
                    // FLIP は stagger・presence・drag の後に動かす。
                    #[cfg(feature = "layout-animation")]
                    if let (false, Some(before)) = (
                        self.ua_vt,
                        self.snapshots
                            .get_mut(i)
                            .and_then(Option::as_mut)
                            .and_then(|s| s.flip_first.take()),
                    ) {
                        let pairs: Vec<(&str, &Element)> = view
                            .keys
                            .iter()
                            .zip(view.rows.iter().map(|r| r.root()))
                            .collect();
                        flipped.extend(
                            crate::layout_flip::play_after_rows(container, before, &pairs)
                                .into_iter()
                                .map(Element::from),
                        );
                    }
                }
            }
            #[cfg(feature = "layout-animation")]
            if let (false, Some(snapshot)) = (self.ua_vt, self.shared.take()) {
                let outcomes = &self.outcomes;
                let scopes = self.plan.layout_scopes(containers, |i| {
                    outcomes.get(i) != Some(&RegionOutcome::Failed)
                });
                crate::shared_layout::play_after_excluding_in(
                    root,
                    &scopes,
                    Some(snapshot),
                    &flipped,
                );
            }
        }
    }

    /// 後段の入口。差分を計算して配線へ渡す（配線は後続イシューで足す）。
    /// 初回（`initial`）だけ更新前を空とみなす。初回でないのに控えが無ければ、既存の行を
    /// 挿入と取り違えないよう差分を作らず何もしない。
    #[cfg_attr(
        not(any(feature = "drag-gesture", feature = "presence", feature = "stagger")),
        allow(unused_variables)
    )]
    pub(crate) fn run_after(
        view: &ListView<'_>,
        region: &RegionPlan,
        initial: bool,
        snapshot: Option<&ListSnapshot>,
    ) {
        let empty = KeyList::default();
        let before: &KeyList = match (initial, snapshot) {
            (true, _) => &empty,
            (false, Some(s)) => &s.keys,
            (false, None) => return,
        };
        let change = ListChange::between(before.iter(), view.keys.iter());
        let removed: Vec<Element> = snapshot
            .map(|s| {
                change
                    .removed
                    .iter()
                    .filter_map(|&i| s.rows.get(i).cloned())
                    .collect()
            })
            .unwrap_or_default();
        // stagger: 初回と構造の変化の後だけ全行へ位置を書く。値だけの更新では触らない。
        #[cfg(feature = "stagger")]
        if region.stagger && (initial || !change.is_empty()) {
            crate::stagger_index::sync_stagger_index_rows(
                view.rows.iter().map(TemplateInstance::root),
                region.stagger_freeze,
            );
        }
        // 後段の順序は stagger → presence → drag → FLIP → shared-layout。
        // 初回は配線時の root 全体の再同期が全行を attach するので、ここでは何もしない。
        #[cfg(feature = "presence")]
        presence_after(view, region, initial, snapshot, &change);
        #[cfg(feature = "drag-gesture")]
        drag_after(view, region, initial, &change);
        let _ = (view.region, view.container, view.rows, initial);
        #[cfg(test)]
        record::push(view, initial, before, &change, removed);
        #[cfg(not(test))]
        let _ = (change, removed);
    }

    /// 退場アニメーション。削除された行を元の座標のままコンテナ末尾へ戻し、終了後に除く。
    /// 同じキーの行は同じ要素が保たれるので、置換の判定（`key_still_present`）は要らない。
    #[cfg(feature = "presence")]
    fn presence_after(
        view: &ListView<'_>,
        region: &RegionPlan,
        initial: bool,
        snapshot: Option<&ListSnapshot>,
        change: &ListChange,
    ) {
        use fandhe_frontend_animation::presence::{
            insert_exit_ghost, remove_when_settled, RowSnapshot,
        };
        let Some(s) = snapshot else { return };
        if initial || !region.presence || change.removed.is_empty() {
            return;
        }
        let by_key: std::collections::HashMap<&str, &RowSnapshot> =
            s.presence.iter().map(|r| (r.key.as_str(), r)).collect();
        for &i in &change.removed {
            let Some(row) = s.keys.get(i).and_then(|k| by_key.get(k)) else {
                continue;
            };
            if let Some(ghost) = insert_exit_ghost(view.container, row, false) {
                strip_event_attrs(&ghost);
                crate::dom::set_dom_attribute(&ghost, crate::events::EXIT_GHOST_ATTR, "");
                remove_when_settled(ghost);
            }
        }
    }

    /// イベント委譲が見る属性。退場中の行から action が発火しないよう剥がす。
    #[cfg(feature = "presence")]
    const GHOST_STRIPPED_ATTRS: [&str; 4] = [
        "data-action",
        crate::events::ACTION_INPUT_ATTR,
        crate::events::ACTION_CHANGE_ATTR,
        crate::events::ACTION_KEYDOWN_ATTR,
    ];

    /// `ghost` 自身と子孫から [`GHOST_STRIPPED_ATTRS`] を剥がす。セレクタは固定リテラルだけから作る。
    #[cfg(feature = "presence")]
    fn strip_event_attrs(ghost: &web_sys::HtmlElement) {
        use wasm_bindgen::JsCast;
        for attr in GHOST_STRIPPED_ATTRS {
            let _ = ghost.remove_attribute(attr);
        }
        let selector = GHOST_STRIPPED_ATTRS
            .iter()
            .map(|a| format!("[{a}]"))
            .collect::<Vec<_>>()
            .join(",");
        let Ok(nodes) = ghost.query_selector_all(&selector) else {
            return;
        };
        for i in 0..nodes.length() {
            if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                for attr in GHOST_STRIPPED_ATTRS {
                    let _ = el.remove_attribute(attr);
                }
            }
        }
    }

    /// drag の付け直し。挿入行は先行 attach、`drag_restore` の領域は全行の復元も行う。
    #[cfg(feature = "drag-gesture")]
    fn drag_after(view: &ListView<'_>, region: &RegionPlan, initial: bool, change: &ListChange) {
        if initial || !region.drag {
            return;
        }
        if region.drag_restore {
            for row in view.rows {
                crate::drag_gesture::resync_drag_gesture_attachments(row.root());
            }
        } else {
            for &i in &change.inserted {
                if let Some(row) = view.rows.get(i) {
                    crate::drag_gesture::resync_drag_gesture_attachments(row.root());
                }
            }
        }
    }

    // 記録を読むブラウザテストは layout-animation か presence のときだけ入る。
    #[cfg(test)]
    #[cfg_attr(
        not(any(feature = "layout-animation", feature = "presence")),
        allow(dead_code)
    )]
    pub(crate) mod record {
        use super::{ListChange, ListView};
        use fandhe_frontend_wasm_client::KeyList;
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
            before: &KeyList,
            change: &ListChange,
            removed_els: Vec<Element>,
        ) {
            let after = |idx: &[usize]| -> Vec<String> {
                idx.iter()
                    .filter_map(|&i| view.keys.get(i).map(str::to_owned))
                    .collect()
            };
            let call = HookCall {
                region: view.region,
                initial,
                before: before.to_vec(),
                inserted: after(&change.inserted),
                moved: after(&change.moved),
                removed: change
                    .removed
                    .iter()
                    .filter_map(|&i| before.get(i).map(str::to_owned))
                    .collect(),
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
        ListChange::between(b.iter().copied(), a.iter().copied())
    }

    #[test]
    fn change_is_empty_only_without_any_diff() {
        assert!(ch(&["a", "b"], &["a", "b"]).is_empty());
        assert!(!ch(&["a"], &["a", "b"]).is_empty());
        assert!(!ch(&["a", "b"], &["b", "a"]).is_empty());
        assert!(!ch(&["a", "b"], &["a"]).is_empty());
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
        assert!(p.flip && !p.drag_restore && !p.drag && !p.presence && p.needs_before());
        let p = RegionPlan::derive(
            ContainerOptIn {
                stagger_auto_first: true,
                stagger_freeze: true,
                ..Default::default()
            },
            &template!("li"[text]),
        );
        assert!(p.stagger && p.stagger_freeze && !p.needs_before() && p.needs_after());
        let p = RegionPlan::derive(
            ContainerOptIn::default(),
            &template!("li"("data-fandhe-drag" = "")[text]),
        );
        assert!(p.drag && !p.drag_restore && !p.needs_before() && p.needs_after());
        let styled = template!("li"("data-fandhe-drag" = "", "style" = bind)[text]);
        assert!(RegionPlan::derive(ContainerOptIn::default(), &styled).drag_restore);
        let late = template!("li"("data-fandhe-drag" = bind)[text]);
        let p = RegionPlan::derive(ContainerOptIn::default(), &late);
        assert!(p.drag && p.drag_restore);
    }

    #[cfg(feature = "layout-animation")]
    #[test]
    fn single_region_plan_sets_only_layout_flags() {
        let p = RegionPlan::derive_single(&template!("div"("data-fandhe-layout-id" = bind)[text]));
        assert!(p.layout_id && !p.layout_style && !p.flip && p.needs_before());
        let p = RegionPlan::derive_single(&template!(
            "div"("data-fandhe-layout-id" = bind, "style" = bind)[text]
        ));
        assert!(p.layout_id && p.layout_style && !p.flip);
        // layout-id が無ければ style の束縛だけでは立たない。
        let p = RegionPlan::derive_single(&template!("div"("style" = bind)[text]));
        assert!(p.is_empty());
        let plan = MotionPlan {
            regions: vec![RegionPlan::derive_single(&template!(
                "div"("data-fandhe-layout-id" = "x")[text]
            ))],
        };
        assert!(!plan.is_empty());
        // Single 領域（結果は NotList）は一覧ごとの後段の対象にならない。
        assert!(after_targets(&[RegionOutcome::NotList], &plan).is_empty());
    }

    #[cfg(feature = "layout-animation")]
    #[test]
    fn list_layout_style_needs_layout_id_and_style_binding() {
        let row = template!("li"("data-fandhe-layout-id" = bind, "style" = bind)[text]);
        let p = RegionPlan::derive(ContainerOptIn::default(), &row);
        assert!(p.layout_id && p.layout_style);
        let p = RegionPlan::derive(
            ContainerOptIn::default(),
            &template!("li"("style" = bind)[text]),
        );
        assert!(!p.layout_style);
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
    use super::dom::record::{take, HookCall};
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
        page_with(
            opt_a,
            opt_b,
            &["data-fandhe-flip-auto", "data-fandhe-presence-auto"],
        )
    }

    /// `page` と同じ構成で、opt-in の一覧に付ける属性を `attrs` で選ぶ。
    fn page_with(opt_a: bool, opt_b: bool, attrs: &[&str]) -> Element {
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
                for a in attrs {
                    ul.toggle_attribute_with_force(a, true).unwrap();
                }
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

    /// 前段の控えが要らない（stagger だけの）領域も、2 回目以降は新しい行だけを挿入とする。
    #[cfg(feature = "stagger")]
    #[wasm_bindgen_test]
    fn after_only_region_diffs_against_previous_keys() {
        page_with(true, false, &["data-fandhe-stagger-auto-first"]);
        let rt = OwnedRuntime::mount(
            "hk-root",
            App {
                a: keys(&["a", "b"]),
                b: vec![],
            },
        )
        .unwrap();
        let calls = take();
        assert!(calls_for(&calls, 0)[0].initial);
        assert_eq!(calls_for(&calls, 0)[0].inserted, ["a", "b"]);

        assert!(set(&rt, &["b", "a", "n"], &[]).unwrap());
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert!(!c.initial);
        assert_eq!(c.before, ["a", "b"]);
        assert_eq!(c.inserted, ["n"]);
        assert_eq!(c.moved, ["b", "a"]);

        assert!(set(&rt, &["b", "n"], &[]).unwrap());
        let calls = take();
        let c = &calls_for(&calls, 0)[0];
        assert!(c.inserted.is_empty());
        assert_eq!(c.removed, ["a"]);
        // 行の根は控えないので、除去された要素は渡さない。
        assert!(c.removed_els.is_empty());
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
