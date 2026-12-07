//! `feature-vertical-tabs` block。左列に縦に並んだ feature タブ、右列に
//! 選択中 feature の詳細（見出し・チェック付き機能一覧・画像）を置く
//! 合成例。対応表 ID は R0480（主参照。他に集約元はなく「集約元の差分」は
//! 該当しない）のみを記す（取得手段・ファイル名・内部コンポーネント識別子
//! は記載しない）。
//!
//! # 全パネルを静的に読めるようにする
//!
//! [`demo`] は [`FEATURES`] の 4 タブそれぞれを選択済みにした 4 インスタンス
//! を縦に並べる（`build`/`observe` は [`PanelLayout::ListFirst`]、
//! `deploy`/`secure` は [`PanelLayout::ImageFirst`]）。4 パネルが全て可視に
//! なる（`sidebar_07`・`pricing_tiers_morph` と同型）。データは既存定数
//! （`FEATURES`・`dummy_assets`）を再利用する。
//!
//! # trigger 先頭のアイコン
//!
//! R0480 にない装飾として 4 タブに 1 意匠の自作幾何アイコンを付ける
//! （「自作幾何アイコン」節）。隣に可視テキストがあり装飾扱い
//! （[`IconProps::label`] は `None`、`aria-hidden="true"`）。
//!
//! # 使用部品
//!
//! `heading` / `text` / `image` / `icon` の 4 部品（[`BLOCK`] の `parts` に
//! 一致させる契約、`crates/docs-site/tests/blocks_nav.rs`/
//! `blocks_contract.rs` が検証する）。`tabs` は
//! `fandhe_frontend_pre_styled_ui::tabs::tabs` を呼ばず独自 class で模すため
//! 含めない（`feature_tabs_panel` と同型）。新規 UI 部品は追加しない。
//!
//! # 無 JS での扱い（実物の `tabs::tabs` は一切使わない）
//!
//! JS ハイドレーションの無い docs では `tabs::tabs` の trigger（`role="tab"`/
//! `type="button"`/`tabindex`）は切り替わらないのに操作可能に見える。非選択
//! タブだけ `disabled` にしても、選択中タブが押せるボタンのまま残り支援技術
//! には切り替え可能な UI と伝わる（`docs/design/docs-site-blocks-section.md`
//! §19。`feature_tabs_panel::static_tab_list` と同型）。そのため**一切使わ
//! ない**。タブ列は [`static_tab_list`]（`role`/`tabindex`/`<button>`/
//! `data-scope`/`data-part`/`data-state`/`data-orientation` を持たない `div`、
//! 見た目は [`LAYOUT_CSS`] の独自 class）で模し、選択中パネルは
//! [`vertical_tabs`] が `panel_body` 経由で描画する。残り 3 パネルは別
//! インスタンスで可視になるためプレビュー併記は不要。trigger には
//! `aria-hidden` を付けない（隠すと [`FEATURES`] の `summary` がパネル本文に
//! 再掲されておらず支援技術の利用者だけが読めなくなる。[`static_tab_list`]
//! の doc 参照）。
//!
//! # id 規約
//!
//! 基底 id は `blocks-feature-vertical-tabs-<接尾辞>`。接尾辞は選択済みタブの
//! `value`（`build`/`deploy`/`observe`/`secure`）で、[`vertical_tabs`] が組む
//! `<id_prefix>-trigger-<value>`/`<id_prefix>-content-<value>` を全域で一意に
//! する。`aria-controls`/`aria-labelledby` の相互参照は無く、id は一意性のみが
//! 目的。
//!
//! # recipe セレクタから完全に切り離す理由
//!
//! `<div>` に `data-scope="tabs"`/`data-part="list"`/`"trigger"`/`"content"`/
//! `data-orientation="vertical"` という `fandhe_frontend_pre_styled_ui::tabs`
//! の recipe セレクタを付けると、全ページ共通 `pre-styled-ui.css` の recipe
//! CSS を間借りし、`trigger` base の `cursor: pointer` と `@media (hover:
//! hover)` のホバー面（`--fandhe-hover-bg`。`fandhe_frontend_pre_styled_ui::
//! tabs::recipe`）で押せるように見える。`pointer-events: none` は子要素経由の
//! hover を止められない（`feature_tabs_panel` も同じ）。そのため [`LAYOUT_CSS`]
//! は recipe と一致するセレクタを持たない: `data-scope`/`data-part`/
//! `data-state`/`data-orientation` を出力せず、
//! `blocks-feature-vertical-tabs-tabs-root`/`-tablist`/`-tab`/`-tab-active`/
//! `-panel` の block 固有 class だけで縦並び・区切り線・選択中の強調を定義
//! する（`cursor`/hover/フォーカスリングは定義しない）。recipe の改修とも
//! 無関係に安定する。
//!
//! # レスポンシブ（64rem をブレークポイントとする理由）
//!
//! `< 64rem` は `.blocks-feature-vertical-tabs-tabs-root` を `flex-direction:
//! column`（タブ列がパネルの上）、`>= 64rem` で左の縦タブ列 + 右のパネル。
//! `@media` 内ではトークンを解決できない（CSS custom property は宣言側のみ
//! 有効）ため、[`fandhe_frontend_pre_styled_ui::recipe::Breakpoint`] の `Lg`
//! （1024px = 64rem）と一致するリテラル `63.99rem`/`64rem` を [`LAYOUT_CSS`]
//! へ直書きする（`feature_expand`/`feature_split_list_image` と同じ）。lg
//! 未満でも `.blocks-feature-vertical-tabs-tablist` の軸は縦積みのまま
//! `max-width` 制約だけ外す。`role="tablist"`/`aria-orientation` を出さない
//! ため見た目と意味論は食い違わない。
//!
//! # trigger は phrasing content だけで組む
//!
//! trigger は `<div>` だが、見た目を独自 class で整えるうえで単純さを保つため、
//! `<h*>`（`heading::heading`）や `<p>`（`styled_text::text`）は使わず
//! phrasing content のみで組む。[`trigger_body`] は
//! `span[data-blocks-feature-vertical-tabs-trigger-body]` 内に、タイトル用
//! `span[data-blocks-feature-vertical-tabs-trigger-title]` と説明用
//! `span[data-blocks-feature-vertical-tabs-trigger-desc]` を core の
//! `span`/`text` で置く。lg 未満も縦積みのため説明文は常に表示する。
//!
//! # CSS フックの選び方
//!
//! `heading`/`text`/`image`/`icon` は `attrs` の `class` を除去するため
//! `data-blocks-feature-vertical-tabs-*` 属性でフックする。`tabs` 部分は
//! 「recipe セレクタから完全に切り離す理由」節のとおり block 固有 class で
//! 完結し、詳細度勝負は起きない。`image`（(0,2,0)）だけは実物の `image::image`
//! のため `[data-scope="image"][data-part="root"]
//! [data-blocks-feature-vertical-tabs-image]` の 3 セレクタ構成（(0,3,0)）で
//! 上書きする（`feature_split_list_image`/`feature_image_cards` と同型）。
//! `image`/`icon`/`heading`/`text` は実物のコンポーネントで非対話のため、
//! recipe 継承それ自体は問題にならない。
//!
//! # `text` の名前衝突
//!
//! `fandhe_frontend_pre_styled_ui::text::text` と `fandhe_frontend_core::text`
//! が同名のため、styled 側を `styled_text` として取り込む。
//!
//! # 自作幾何アイコン
//!
//! lucide 等の path を複製しないため、`feature_split_list_image::geo_icon` と
//! 同型の [`geo_icon`]（`path` に `fill="none"` + `stroke="currentColor"` を
//! 明示して線画にする）で描く。チェックマーク（[`check_icon`]）と trigger
//! アイコン（[`FeatureTab::icon`]、歯車/稲妻/円/盾）はこれに統一する。隣に
//! 可視テキストがあり装飾扱い（[`IconProps::label`] は `None`、
//! `aria-hidden="true"`）。
//!
//! # trigger アイコンの CSS
//!
//! アイコンとタイトル列の横並び（`display: inline-flex; gap:
//! var(--fandhe-space-2);`）は `.blocks-feature-vertical-tabs-tab` 自身で
//! 定義し、アイコンには `flex-shrink: 0`（縦積みの列に潰されないように）。
//!
//! # alt を空文字列にする理由
//!
//! 隣接する見出し・機能一覧で内容が伝わる装飾用途のため `alt=""`
//! （`feature_alternating_rows`/`feature_split_list_image` と同じ）。
//!
//! # `<form>` を持たない・データ取得/送信を行わない
//!
//! `crate::blocks` モジュール doc「`<form>` を使わない」節・「セキュリティ
//! 不変条件」節に従う。trigger は `<div>` で送信先を持たない。文言は架空（実
//! 企業名・実クレデンシャル・PII を含まない）。画像は
//! [`crate::blocks::dummy_assets`] の定数（ビルド時生成 SVG）・`alt=""`。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use crate::blocks::dummy_assets;
use fandhe_frontend_core::{div, el_owned, span, text as core_text, Node};
use fandhe_frontend_pre_styled_ui::heading::{
    self, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::icon::{icon, IconProps};
use fandhe_frontend_pre_styled_ui::image::{self, AspectRatio, ImageFit, ImageProps, ImageShape};
use fandhe_frontend_pre_styled_ui::text::{
    self as styled_text, TextProps, TextSize, TextVariant, TextWeight,
};
use fandhe_frontend_pre_styled_ui::Size;

/// 装飾用の自作幾何アイコン（lucide 等の既存アイコンセットの path を複製
/// しないための単純図形、`feature_split_list_image::geo_icon` と同型の判断。
/// `Size::Sm` 固定。チェックマーク・trigger アイコンの双方をこの 1 つの
/// ヘルパへ統一する）。`attrs` は呼び出し側の CSS フック注入用
/// （trigger アイコンは `data-blocks-feature-vertical-tabs-trigger-icon`
/// を渡す）。
fn geo_icon(path_d: &'static str, attrs: Vec<(&'static str, &'static str)>) -> Node {
    icon(
        &IconProps {
            size: Size::Sm,
            ..IconProps::default()
        },
        attrs,
        vec![fandhe_frontend_core::el(
            "path",
            vec![
                ("d", path_d),
                ("fill", "none"),
                ("stroke", "currentColor"),
                ("stroke-width", "2"),
                ("stroke-linecap", "round"),
                ("stroke-linejoin", "round"),
            ],
            vec![],
        )],
    )
}

/// チェックマークの幾何アイコン（機能一覧の各項目に添える）。
fn check_icon() -> Node {
    geo_icon("M5 12l4 4L19 7", vec![])
}

/// trigger 先頭アイコン共通の CSS フック属性。
const TRIGGER_ICON_ATTRS: [(&str, &str); 1] =
    [("data-blocks-feature-vertical-tabs-trigger-icon", "")];

/// 歯車の幾何アイコン（`build` タブの trigger に添える）。
fn gear_icon() -> Node {
    geo_icon(
        "M12 8a4 4 0 100 8 4 4 0 000-8z M12 2v3 M12 19v3 M4.2 4.2l2.1 2.1 M17.7 17.7l2.1 2.1 M2 12h3 M19 12h3 M4.2 19.8l2.1-2.1 M17.7 6.3l2.1-2.1",
        TRIGGER_ICON_ATTRS.to_vec(),
    )
}

/// 稲妻の幾何アイコン（`deploy` タブの trigger に添える）。
fn bolt_icon() -> Node {
    geo_icon("M13 3L5 14h5l-1 7 8-11h-5z", TRIGGER_ICON_ATTRS.to_vec())
}

/// 円の幾何アイコン（`observe` タブの trigger に添える）。
fn circle_icon() -> Node {
    geo_icon(
        "M12 3a9 9 0 100 18 9 9 0 000-18z",
        TRIGGER_ICON_ATTRS.to_vec(),
    )
}

/// 盾の幾何アイコン（`secure` タブの trigger に添える）。
fn shield_icon() -> Node {
    geo_icon(
        "M12 3l7 3v5c0 5-3.5 8.5-7 10-3.5-1.5-7-5-7-10V6z",
        TRIGGER_ICON_ATTRS.to_vec(),
    )
}

/// 機能一覧 1 項目分の架空データ。
struct DetailPoint {
    title: &'static str,
    body: &'static str,
}

/// タブ 1 枚分の架空データ（trigger のタイトル/説明 + パネルの見出し/機能
/// 一覧 3 件/画像）。
struct FeatureTab {
    /// タブ識別 value（ASCII kebab-case）。
    value: &'static str,
    /// trigger 先頭に添える自作幾何アイコン（`Block.demo: fn() -> Node` と
    /// 同型の const 互換フィールド）。
    icon: fn() -> Node,
    /// trigger タイトル。
    title: &'static str,
    /// trigger の短い説明。
    summary: &'static str,
    /// パネル見出し。
    panel_title: &'static str,
    points: [DetailPoint; 3],
    image_src: &'static str,
}

/// 4 タブ分のデータ（画像はタブごとに異なる `dummy_assets` 定数を割り当てる）。
const FEATURES: [FeatureTab; 4] = [
    FeatureTab {
        value: "build",
        icon: gear_icon,
        title: "ビルド",
        summary: "型で表現された構造から静的ファイルを組み立てます。",
        panel_title: "決定的なビルド",
        points: [
            DetailPoint {
                title: "外部依存ゼロの描画コア",
                body: "描画コアは外部クレートに依存しません。",
            },
            DetailPoint {
                title: "型で表現するスロットと props",
                body: "コンポーネントの構造は Rust の型で表現されます。",
            },
            DetailPoint {
                title: "決定的な出力",
                body: "同じ入力からは常に同じ静的ファイルを生成します。",
            },
        ],
        image_src: dummy_assets::PRODUCT_SRC,
    },
    FeatureTab {
        value: "deploy",
        icon: bolt_icon,
        title: "デプロイ",
        summary: "単一実行ファイルへまとめて配布できます。",
        panel_title: "単一バイナリ配布",
        points: [
            DetailPoint {
                title: "SSR/SSG を単一実行ファイルへ",
                body: "サーバー機能を単一バイナリへまとめられます。",
            },
            DetailPoint {
                title: "Docker 想定の配布形態",
                body: "コンテナイメージへそのまま組み込めます。",
            },
            DetailPoint {
                title: "オフライン決定性",
                body: "配布物は同一構成から常に同じ内容になります。",
            },
        ],
        image_src: dummy_assets::SCREENSHOT_SRC,
    },
    FeatureTab {
        value: "observe",
        icon: circle_icon,
        title: "観測",
        summary: "機械検証可能な構成で挙動を追跡します。",
        panel_title: "機械検証可能な構成",
        points: [
            DetailPoint {
                title: "構造マニフェストによる検証",
                body: "依存関係を構造マニフェストが機械検証します。",
            },
            DetailPoint {
                title: "無 JS の静的表示",
                body: "JS ハイドレーションを行わない決定的な表示です。",
            },
            DetailPoint {
                title: "依存グラフ上限の遵守",
                body: "標準構成の依存パッケージ数は上限内に収めます。",
            },
        ],
        image_src: dummy_assets::BACKGROUND_SRC,
    },
    FeatureTab {
        value: "secure",
        icon: shield_icon,
        title: "保護",
        summary: "既定エスケープと限定された unsafe 境界で守ります。",
        panel_title: "既定エスケープと安全な境界",
        points: [
            DetailPoint {
                title: "既定エスケープ",
                body: "テキスト補間は既定でエスケープされます。",
            },
            DetailPoint {
                title: "限定された unsafe 境界",
                body: "描画コア・状態管理コアでは unsafe を使用しません。",
            },
            DetailPoint {
                title: "明示的なオプトイン API",
                body: "エスケープの迂回経路は明示的な API に限られます。",
            },
        ],
        image_src: dummy_assets::LOGO_SRC,
    },
];

/// セクション見出し（heading H3 + リード文）を組み立てる。ページ側が
/// `## Demo` として `h2` を出すため H3 にする（`feature_split_list_image`
/// と同じ判断）。
fn section_header() -> Node {
    div(
        vec![("class", "blocks-feature-vertical-tabs-header")],
        vec![
            heading::heading(
                HeadingLevel::H3,
                &HeadingProps {
                    size: HeadingSize::Xl2,
                    weight: HeadingWeight::Bold,
                },
                vec![],
                vec![core_text("4 つの機能を確認する")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    ..TextProps::default()
                },
                vec![("data-blocks-feature-vertical-tabs-lead", "")],
                vec![core_text(
                    "機能ごとにタブを選択した状態のパネルを並べて掲載しています。",
                )],
            ),
        ],
    )
}

/// trigger の中身（アイコン + span、phrasing content 制約に従う。モジュール
/// doc「trigger 内は phrasing content だけで組む」節参照。`<svg>` は
/// phrasing content に該当するため制約に抵触しない）。
fn trigger_body(tab: &FeatureTab) -> Vec<Node> {
    vec![
        (tab.icon)(),
        span(
            vec![("data-blocks-feature-vertical-tabs-trigger-body", "")],
            vec![
                span(
                    vec![("data-blocks-feature-vertical-tabs-trigger-title", "")],
                    vec![core_text(tab.title)],
                ),
                span(
                    vec![("data-blocks-feature-vertical-tabs-trigger-desc", "")],
                    vec![core_text(tab.summary)],
                ),
            ],
        ),
    ]
}

/// 機能一覧 1 項目（チェックアイコン + タイトル + 説明）。
fn detail_point(point: &DetailPoint) -> Node {
    div(
        vec![("class", "blocks-feature-vertical-tabs-point")],
        vec![
            check_icon(),
            div(
                vec![("class", "blocks-feature-vertical-tabs-point-text")],
                vec![
                    styled_text::text(
                        &TextProps {
                            weight: TextWeight::Bold,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![core_text(point.title)],
                    ),
                    styled_text::text(
                        &TextProps {
                            size: TextSize::Sm,
                            variant: TextVariant::Muted,
                            ..TextProps::default()
                        },
                        vec![],
                        vec![core_text(point.body)],
                    ),
                ],
            ),
        ],
    )
}

/// パネルの構成違い（#2776「パネルを画像主体にした別の形」）。DOM 順を
/// 直接入れ替える（`order` は使わない、`feature_split_list_image` と同じ
/// 判断）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum PanelLayout {
    /// 既定: 見出し → 機能一覧 → 画像（#2775 と同じ、画像は下寄せ）。
    ListFirst,
    /// 画像主体: 見出し → 画像 → 機能一覧（画像は見出しと機能一覧の両側に
    /// 余白を持つ。見出しは `margin: 0` のため上マージンを省くと見出しに
    /// 密着してしまう、#2776 codex-review Medium 是正）。
    ImageFirst,
}

/// パネル画像（レイアウトごとに別の CSS フックを使うため、見出しの直後・
/// 一覧の直前いずれの位置でも margin が競合しない）。
fn panel_image(tab: &FeatureTab, layout: PanelLayout) -> Node {
    let hook = match layout {
        PanelLayout::ListFirst => "data-blocks-feature-vertical-tabs-image",
        PanelLayout::ImageFirst => "data-blocks-feature-vertical-tabs-image-primary",
    };
    image::image(
        &ImageProps {
            fit: ImageFit::Cover,
            aspect_ratio: AspectRatio::Landscape,
            shape: ImageShape::Rounded,
            ..ImageProps::new(tab.image_src, "")
        },
        vec![(hook, "")],
    )
}

/// パネル（content）の中身（見出し H4 + `layout` に応じた一覧/画像の順序）。
fn panel_body(tab: &FeatureTab, layout: PanelLayout) -> Vec<Node> {
    let heading_node = heading::heading(
        HeadingLevel::H4,
        &HeadingProps {
            size: HeadingSize::Lg,
            weight: HeadingWeight::Semibold,
        },
        vec![],
        vec![core_text(tab.panel_title)],
    );
    let points = div(
        vec![("class", "blocks-feature-vertical-tabs-points")],
        tab.points.iter().map(detail_point).collect(),
    );
    let image_node = panel_image(tab, layout);
    match layout {
        PanelLayout::ListFirst => vec![heading_node, points, image_node],
        PanelLayout::ImageFirst => vec![heading_node, image_node, points],
    }
}

/// 状態違い・パネル形違いの並記に使う見出し（`feature_accordion_image::
/// variant_label` と同一実装）。
fn variant_label(label: &'static str) -> Node {
    styled_text::text(
        &TextProps {
            size: TextSize::Sm,
            variant: TextVariant::Muted,
            ..TextProps::default()
        },
        vec![],
        vec![core_text(label)],
    )
}

/// 実物の `tabs::tabs` を一切使わない非対話タブ列（モジュール doc「無 JS
/// での扱い（実物の `tabs::tabs` は一切使わない）」節・「recipe セレクタ
/// から完全に切り離す理由」節、`feature_tabs_panel::static_tab_list` と
/// 同型の判断）。`role`/`tabindex`/`<button>` に加え、`data-scope`/
/// `data-part`/`data-state`/`data-orientation`（`fandhe_frontend_pre_
/// styled_ui::tabs` の recipe が読むセレクタ）もいずれも持たない `div` の
/// みで構成し、block 固有 class（`blocks-feature-vertical-tabs-tablist`/
/// `-tab`/`-tab-active`）だけで見た目を独自に定義する（recipe の
/// `cursor: pointer`/hover 面/フォーカスリング等インタラクティブ向け
/// スタイルを一切継承しないため操作可能に見えない、レビュー指摘（Medium） 是正）。
/// trigger 自体には `aria-hidden` を付与しない（codex-review P1 是正:
/// `aria-hidden="true"` を trigger 全体へ付けると、[`FEATURES`] の
/// `summary`（[`trigger_body`] が描画するタイトル・短い説明）まで支援
/// 技術のツリーから丸ごと除外されてしまい、視覚利用者だけが得られる
/// 情報になっていた。パネル本文には `summary` の再掲がないため、この
/// 除外は実害のある情報欠落だった）。装飾目的で隠したいのは trigger 先頭
/// の自作アイコンのみであり、そちらは [`geo_icon`] が
/// `IconProps::label: None` で `icon::icon` へ渡すことで
/// `aria-hidden="true"` を個別に持つ（モジュール doc「trigger 先頭の
/// アイコン」節）。
///
/// 選択中トリガー（`tab.value == selected`）にのみ `aria-current="true"`
/// を付与し、`-tab-active` class という見た目だけでは伝わらない選択状態を
/// 支援技術へも伝える（#3263）。`role`/`tabindex` は付与しないため非対話の
/// ままである。
fn static_tab_list(id_prefix: &'static str, selected: &'static str) -> Node {
    div(
        vec![("class", "blocks-feature-vertical-tabs-tablist")],
        FEATURES
            .iter()
            .map(|tab| {
                let is_selected = tab.value == selected;
                let class = if is_selected {
                    "blocks-feature-vertical-tabs-tab blocks-feature-vertical-tabs-tab-active"
                } else {
                    "blocks-feature-vertical-tabs-tab"
                };
                let mut attrs = vec![
                    ("class".to_string(), class.to_string()),
                    (
                        "id".to_string(),
                        format!("{id_prefix}-trigger-{0}", tab.value),
                    ),
                ];
                // 選択中トリガーのみに `aria-current="true"` を付与し、
                // 見た目（class）だけでは伝わらない選択状態を支援技術へも
                // 伝える（#3263）。`role`/`tabindex` は引き続き持たせない。
                if is_selected {
                    attrs.push(("aria-current".to_string(), "true".to_string()));
                }
                el_owned("div", attrs, trigger_body(tab))
            })
            .collect(),
    )
}

/// 縦並びタブ列（見た目のみ模す）+ 選択中パネル本体を組み立てる（並記
/// インスタンス間で再利用する共通ヘルパ。`id_prefix` は呼び出し側が
/// リテラルで完全指定する）。実物の `tabs::tabs` を使わないため、選択中
/// パネル 1 件のみを直接描画する（他パネルは同 block の別インスタンスで
/// 可視になる、モジュール doc「全パネルを静的に読めるようにする」節）。
fn vertical_tabs(id_prefix: &'static str, selected: &'static str, layout: PanelLayout) -> Node {
    let selected_tab = FEATURES
        .iter()
        .find(|tab| tab.value == selected)
        .unwrap_or_else(|| panic!("unknown tab value: {selected}"));
    let content = el_owned(
        "div",
        vec![
            (
                "class".to_string(),
                "blocks-feature-vertical-tabs-panel".to_string(),
            ),
            (
                "id".to_string(),
                format!("{id_prefix}-content-{0}", selected_tab.value),
            ),
        ],
        panel_body(selected_tab, layout),
    );
    div(
        vec![("class", "blocks-feature-vertical-tabs-tabs-root")],
        vec![static_tab_list(id_prefix, selected), content],
    )
}

/// `feature-vertical-tabs` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数（他 block と同じ状態を持たない設計）。[`FEATURES`] の 4 タブ
/// それぞれを選択済みにした 4 インスタンスを縦に並べる（モジュール doc
/// 「全パネルを静的に読めるようにする」節参照。#2776 の codex-review P1
/// 是正）。
#[must_use]
pub fn demo() -> Node {
    div(
        vec![("class", "blocks-feature-vertical-tabs-layout")],
        vec![
            section_header(),
            variant_label("ビルド（機能一覧が主体）"),
            vertical_tabs(
                "blocks-feature-vertical-tabs-build",
                "build",
                PanelLayout::ListFirst,
            ),
            variant_label("デプロイ（画像主体）"),
            vertical_tabs(
                "blocks-feature-vertical-tabs-deploy",
                "deploy",
                PanelLayout::ImageFirst,
            ),
            variant_label("観測（機能一覧が主体）"),
            vertical_tabs(
                "blocks-feature-vertical-tabs-observe",
                "observe",
                PanelLayout::ListFirst,
            ),
            variant_label("保護（画像主体）"),
            vertical_tabs(
                "blocks-feature-vertical-tabs-secure",
                "secure",
                PanelLayout::ImageFirst,
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/feature-vertical-tabs/",
    title: "feature-vertical-tabs",
    category: BlockCategory::Feature,
    rust_source: "crates/docs-site/src/blocks/marketing/feature/feature_vertical_tabs.rs",
    demo_class: "blocks-feature-vertical-tabs",
    parts: &[
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Image",
            path: "/themes/image/",
        },
        Part {
            label: "Icon",
            path: "/themes/icon/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `feature_vertical_tabs` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節）。セレクタは
/// `.blocks-feature-vertical-tabs-*` と `[data-blocks-feature-vertical-tabs-*]`
/// のみで完結する。実物のコンポーネントである `image`（`[data-scope="image"]
/// [data-part="root"][data-blocks-feature-vertical-tabs-image*]`）を除き、
/// `[data-scope=...]`/`[data-part=...]` セレクタは一切使わない（モジュール
/// doc「recipe セレクタから完全に切り離す理由」節）。
/// 他 block や部品の素のセレクタへは影響させない。
///
/// `.blocks-feature-vertical-tabs-tabs-root` へ `align-items` を明示しない
/// （`flex-start` を指定すると `.blocks-feature-vertical-tabs-tablist`/
/// `-panel` が root の高さへストレッチされず、`tablist` の
/// `border-inline-end`（区切り線）が `panel` 全体の高さに沿わない。既定
/// `align-items: normal`（flex コンテナでは `stretch` として解決される）を
/// 維持することで両側の高さが揃う。旧・実物の `tabs` recipe 継承時代から
/// 引き継ぐ判断、`fandhe_frontend_pre_styled_ui::tabs` recipe 側コメント
/// 参照）。
const LAYOUT_CSS: &str = "\
.blocks-feature-vertical-tabs-layout {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-feature-vertical-tabs-header {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n}\n\
[data-scope=\"text\"][data-part=\"root\"][data-blocks-feature-vertical-tabs-lead] {\n  margin: 0;\n}\n\
.blocks-feature-vertical-tabs-tabs-root {\n  display: flex;\n  gap: var(--fandhe-space-8);\n}\n\
.blocks-feature-vertical-tabs-tablist {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n  flex: 0 0 auto;\n  max-width: 20rem;\n  border-inline-end: 1px solid var(--fandhe-color-border);\n}\n\
.blocks-feature-vertical-tabs-tab {\n  display: inline-flex;\n  align-items: flex-start;\n  gap: var(--fandhe-space-2);\n  padding: var(--fandhe-space-2) var(--fandhe-space-4);\n  margin-inline-end: -1px;\n  font-size: var(--fandhe-font-font-size-sm);\n  font-weight: var(--fandhe-font-font-weight-medium);\n  line-height: var(--fandhe-font-line-height-normal);\n  color: var(--fandhe-color-fg-muted);\n  text-align: start;\n  white-space: normal;\n  border-inline-end: 2px solid transparent;\n}\n\
.blocks-feature-vertical-tabs-tab-active {\n  color: var(--fandhe-color-fg);\n  border-inline-end-color: var(--fandhe-palette, var(--fandhe-color-accent));\n}\n\
@media (forced-colors: active) {\n  \
.blocks-feature-vertical-tabs-tab-active {\n    border-inline-end-color: CanvasText;\n  }\n\
}\n\
.blocks-feature-vertical-tabs-panel {\n  flex: 1;\n  min-width: 0;\n  color: var(--fandhe-color-fg);\n}\n\
[data-blocks-feature-vertical-tabs-trigger-body] {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n}\n\
[data-blocks-feature-vertical-tabs-trigger-title] {\n  font-weight: var(--fandhe-font-font-weight-semibold);\n}\n\
[data-blocks-feature-vertical-tabs-trigger-desc] {\n  color: var(--fandhe-color-fg-muted);\n  font-size: var(--fandhe-font-font-size-sm);\n}\n\
[data-blocks-feature-vertical-tabs-trigger-icon] {\n  flex-shrink: 0;\n}\n\
.blocks-feature-vertical-tabs-points {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-3);\n  margin-block: var(--fandhe-space-4) 0;\n}\n\
.blocks-feature-vertical-tabs-point {\n  display: flex;\n  align-items: flex-start;\n  gap: var(--fandhe-space-2);\n}\n\
.blocks-feature-vertical-tabs-point-text {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-1);\n}\n\
[data-scope=\"image\"][data-part=\"root\"][data-blocks-feature-vertical-tabs-image] {\n  display: block;\n  width: 100%;\n  margin-top: var(--fandhe-space-4);\n}\n\
[data-scope=\"image\"][data-part=\"root\"][data-blocks-feature-vertical-tabs-image-primary] {\n  display: block;\n  width: 100%;\n  margin: var(--fandhe-space-4) 0;\n}\n\
@media (max-width: 63.99rem) {\n  \
.blocks-feature-vertical-tabs-tabs-root {\n    flex-direction: column;\n  }\n  \
.blocks-feature-vertical-tabs-tablist {\n    max-width: none;\n  }\n\
}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    /// Demo が期待する部品・構造・非対話制約を満たしていることの単体
    /// 回帰（`crates/docs-site/tests/blocks_contract.rs` の横断検査と重複
    /// し過ぎない範囲での個別固定）。実物の `tabs::tabs` を使わないため
    /// `<button>` は出力しない（モジュール doc「無 JS での扱い（実物の
    /// `tabs::tabs` は一切使わない）」節）。
    #[test]
    fn demo_composes_expected_parts_and_avoids_forms() {
        let html = render(&demo());
        for scope in [
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
            "data-scope=\"image\"",
            "data-scope=\"icon\"",
            "class=\"blocks-feature-vertical-tabs-tablist\"",
            "class=\"blocks-feature-vertical-tabs-tab\"",
        ] {
            assert!(html.contains(scope), "demo output should contain {scope}");
        }
        assert!(!html.contains("<button"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("src=\"data:"));
    }

    /// 実物の `tabs::tabs` を一切使わず、その recipe が読むセレクタ
    /// （`data-scope="tabs"`/`data-part="..."`/`data-state`/
    /// `data-orientation`）も一切出力しないこと（セレクタが一致するだけで
    /// `pre-styled-ui.css` の `cursor: pointer`/hover 面を継承し、無 JS で
    /// 実際には切り替わらないのに操作可能に見えてしまう。モジュール doc
    /// 「recipe セレクタから完全に切り離す理由」節）。`role="tablist"`/`role="tab"`/
    /// `role="tabpanel"`/`tabindex`/`aria-selected`/`aria-controls`/
    /// `disabled`/`aria-disabled`/`hidden`/`aria-orientation` も一切
    /// 出力しないこと。
    #[test]
    fn no_tabs_instance_is_interactive() {
        let html = render(&demo());
        for forbidden in [
            "data-scope=\"tabs\"",
            "data-part=\"list\"",
            "data-part=\"trigger\"",
            "data-part=\"content\"",
            "data-state=",
            "data-orientation",
            "role=\"tablist\"",
            "role=\"tab\"",
            "role=\"tabpanel\"",
            "tabindex",
            "aria-selected",
            "aria-controls",
            "aria-labelledby",
            "aria-orientation",
            "disabled",
            "aria-disabled",
            " hidden",
        ] {
            assert!(
                !html.contains(forbidden),
                "demo output should never contain {forbidden}"
            );
        }
    }

    /// [`super::FEATURES`] の全 4 タブが、それぞれ自分専用のインスタンス
    /// のパネル本文として実際に出力されること（全パネルが静的に到達可能
    /// であることの固定、モジュール doc「全パネルを静的に読めるようにする」
    /// 節）。各インスタンスの id 接頭辞が選択タブの `value` と一致する設計
    /// （「id 規約」節）のため、`id="...-<value>-content-<value>"` は全域で
    /// ちょうど 1 回だけ現れる。
    #[test]
    fn demo_makes_every_feature_panel_reachable_without_js() {
        let html = render(&demo());
        for tab in super::FEATURES {
            let panel_id = format!(
                "id=\"blocks-feature-vertical-tabs-{0}-content-{0}\"",
                tab.value
            );
            assert!(
                html.contains(&panel_id),
                "panel for {} should exist and be reachable: {panel_id}",
                tab.value
            );
        }
        // 実物の `tabs::tabs` を使わないため、非選択パネルの本文は同じ
        // インスタンス内には存在しない（`class="blocks-feature-vertical-
        // tabs-panel"` は 4 インスタンス分＝4 件のみ。
        // `no_tabs_instance_is_interactive` が `hidden` 属性の不在を
        // 別途固定する）。
        assert_eq!(
            html.matches("class=\"blocks-feature-vertical-tabs-panel\"")
                .count(),
            4
        );
    }

    /// 4 インスタンスそれぞれの id 接頭辞が選択タブの `value` と一致する
    /// こと（全域で一意になることも兼ねて確認する、モジュール doc「id 規約」
    /// 節）。
    #[test]
    fn demo_uses_expected_id_prefix() {
        let html = render(&demo());
        for tab in super::FEATURES {
            assert!(html.contains(&format!(
                "id=\"blocks-feature-vertical-tabs-{0}-trigger-{0}\"",
                tab.value
            )));
            assert!(html.contains(&format!(
                "id=\"blocks-feature-vertical-tabs-{0}-content-{0}\"",
                tab.value
            )));
        }
    }

    /// trigger（`class="blocks-feature-vertical-tabs-tab"`/`"...tab-active"`
    /// の `<div>...</div>` 区間、実物の `tabs::tabs` を使わないため
    /// `<button>` ではない）が phrasing content のみで構成されること
    /// （モジュール doc「trigger は phrasing content だけで組む」節の
    /// 不変条件）。`blocks-feature-vertical-tabs-tab` は
    /// `blocks-feature-vertical-tabs-tablist`/`-tabs-root` と文字列としては
    /// 前方一致してしまうため、`class="..."` の完全一致リテラル 2 種
    /// （非選択/選択済み）のみを対象にし誤検知を避ける。
    #[test]
    fn trigger_contains_no_block_level_elements() {
        let html = render(&demo());
        let mut checked = 0;
        for needle in [
            "class=\"blocks-feature-vertical-tabs-tab\"",
            "class=\"blocks-feature-vertical-tabs-tab blocks-feature-vertical-tabs-tab-active\"",
        ] {
            let mut start = 0;
            while let Some(attr_rel) = html[start..].find(needle) {
                let attr_pos = start + attr_rel;
                let open = html[..attr_pos]
                    .rfind('<')
                    .expect("class attribute should be inside an opening tag");
                let open_end = html[open..].find('>').map(|i| open + i + 1).unwrap();
                let close = html[open_end..]
                    .find("</div>")
                    .map(|i| open_end + i)
                    .unwrap();
                let inner = &html[open_end..close];
                // `"<p"` 単体だと trigger アイコンの `<path>`（svg 要素、
                // phrasing content として許容される）を誤検知するため
                // `"<p "`（属性付き `<p ...>` の開きタグのみ）で判定する
                // （`styled_text::text` は常に `class`/`data-*` 属性を持つ
                // ため属性なし `<p>` は存在しない）。
                assert!(
                    !inner.contains("<p "),
                    "trigger must not contain <p>: {inner}"
                );
                assert!(
                    !inner.contains("<h"),
                    "trigger must not contain heading tags: {inner}"
                );
                assert!(
                    !inner.contains("<div"),
                    "trigger must not contain nested block elements: {inner}"
                );
                start = close + "</div>".len();
                checked += 1;
            }
        }
        assert_eq!(checked, 16);
    }

    /// trigger アイコンが 4 インスタンス × 4 タブ分（16 件）出力されること
    /// （モジュール doc「trigger 先頭のアイコン」節）。
    #[test]
    fn demo_renders_trigger_icon_for_every_tab_in_every_instance() {
        let html = render(&demo());
        assert_eq!(
            html.matches("data-blocks-feature-vertical-tabs-trigger-icon=\"\"")
                .count(),
            16
        );
    }

    /// trigger（`class="blocks-feature-vertical-tabs-tab"`/`"...-active"`）
    /// 自体は `aria-hidden` を持たず、装飾アイコン（`<svg>`）だけが
    /// `aria-hidden="true"` を持つこと（trigger 全体を `aria-hidden="true"`
    /// にすると [`super::FEATURES`] の `summary`（trigger の短い説明）まで
    /// 支援技術から読めなくなるため）。`aria-hidden="true"` の出現回数が `<svg`
    /// の出現回数と一致することで、アイコン以外に `aria-hidden` を持つ
    /// 要素が無いことを relational に固定する。
    #[test]
    fn demo_hides_only_decorative_icons_not_the_whole_trigger() {
        let html = render(&demo());
        let svg_count = html.matches("<svg").count();
        assert!(svg_count > 0, "demo should render at least one <svg> icon");
        assert_eq!(
            html.matches("aria-hidden=\"true\"").count(),
            svg_count,
            "aria-hidden should only ever be attached to <svg> icons"
        );

        for needle in [
            "class=\"blocks-feature-vertical-tabs-tab\"",
            "class=\"blocks-feature-vertical-tabs-tab blocks-feature-vertical-tabs-tab-active\"",
        ] {
            let mut start = 0;
            while let Some(rel) = html[start..].find(needle) {
                let pos = start + rel;
                let open = html[..pos]
                    .rfind('<')
                    .expect("class attribute should be inside an opening tag");
                let open_end = html[open..].find('>').map(|i| open + i + 1).unwrap();
                let tag = &html[open..open_end];
                assert!(
                    !tag.contains("aria-hidden"),
                    "trigger tag should not have aria-hidden: {tag}"
                );
                start = open_end;
            }
        }

        for tab in super::FEATURES {
            assert!(
                html.contains(tab.summary),
                "trigger summary for {} should remain readable (not hidden)",
                tab.value
            );
        }
    }

    /// [`super::PanelLayout::ListFirst`] のインスタンス（`build`/`observe`）
    /// は機能一覧が画像より DOM 順で先に現れ、[`super::PanelLayout::
    /// ImageFirst`] のインスタンス（`deploy`/`secure`）は画像が機能一覧
    /// より先に現れること（モジュール doc「全パネルを静的に読めるように
    /// する」節の不変条件）。
    #[test]
    fn demo_orders_panel_image_and_points_per_instance_layout() {
        let html = render(&demo());
        for (value, image_hook) in [
            ("build", "data-blocks-feature-vertical-tabs-image=\"\""),
            ("observe", "data-blocks-feature-vertical-tabs-image=\"\""),
        ] {
            let content_start = html
                .find(&format!(
                    "id=\"blocks-feature-vertical-tabs-{value}-content-{value}\""
                ))
                .unwrap_or_else(|| panic!("{value} content should exist"));
            let panel = &html[content_start..];
            let points_index = panel
                .find("blocks-feature-vertical-tabs-points")
                .expect("ListFirst panel should render the points list");
            let image_index = panel
                .find(image_hook)
                .expect("ListFirst panel should render the image hook");
            assert!(
                points_index < image_index,
                "{value} (ListFirst) should render points before the image"
            );
        }
        for value in ["deploy", "secure"] {
            let content_start = html
                .find(&format!(
                    "id=\"blocks-feature-vertical-tabs-{value}-content-{value}\""
                ))
                .unwrap_or_else(|| panic!("{value} content should exist"));
            let panel = &html[content_start..];
            let image_index = panel
                .find("data-blocks-feature-vertical-tabs-image-primary=\"\"")
                .expect("ImageFirst panel should render the ImageFirst image hook");
            let points_index = panel
                .find("blocks-feature-vertical-tabs-points")
                .expect("ImageFirst panel should render the points list");
            assert!(
                image_index < points_index,
                "{value} (ImageFirst) should render the image before points"
            );
        }
    }

    /// [`LAYOUT_CSS`] が lg 未満で root を縦積みへ切り替える上書きを持ち、
    /// `list` の軸（縦積み）を崩さないこと（モジュール doc「レスポンシブ」
    /// 節）。
    #[test]
    fn layout_css_declares_lg_breakpoint_overrides() {
        assert!(LAYOUT_CSS.contains("@media (max-width: 63.99rem)"));
        assert!(LAYOUT_CSS
            .contains(".blocks-feature-vertical-tabs-tabs-root {\n    flex-direction: column;"));
        assert!(
            LAYOUT_CSS.contains(".blocks-feature-vertical-tabs-tablist {\n    max-width: none;")
        );
        assert!(!LAYOUT_CSS.contains("flex-direction: row;"));
        // recipe セレクタ（`[data-scope=...]`/`[data-part=...]`）は tabs
        // 部分から完全に排除されていること（モジュール doc「recipe
        // セレクタから完全に切り離す理由」節）。`image` 向けの `[data-scope="image"]...` セレクタは実物の
        // コンポーネントのため対象外とし、`tabs`/`list`/`trigger`/`content`
        // という値のみを対象にする。
        for forbidden in [
            "[data-scope=\"tabs\"]",
            "[data-part=\"list\"]",
            "[data-part=\"trigger\"]",
            "[data-part=\"content\"]",
            "cursor: pointer",
        ] {
            assert!(
                !LAYOUT_CSS.contains(forbidden),
                "LAYOUT_CSS should never contain {forbidden}"
            );
        }
    }

    /// 各インスタンスにつき選択中タブ 1 件のみが `blocks-feature-vertical-
    /// tabs-tab-active` を追加で持ち、残り 3 件は `blocks-feature-vertical-
    /// tabs-tab` のみになること（4 インスタンス分、モジュール doc「無 JS
    /// での扱い（実物の `tabs::tabs` は一切使わない）」節）。強調表示は
    /// この class 差だけで CSS へ伝え、`disabled`/`aria-disabled`（実物の
    /// `tabs::tabs` が持っていた「操作できない見た目」）は
    /// [`no_tabs_instance_is_interactive`] のとおり一切出力しない。
    #[test]
    fn demo_marks_exactly_one_active_trigger_per_instance() {
        let html = render(&demo());
        assert_eq!(
            html.matches("blocks-feature-vertical-tabs-tab-active")
                .count(),
            4
        );
        assert_eq!(
            html.matches("class=\"blocks-feature-vertical-tabs-tab\"")
                .count(),
            12
        );
    }

    /// 各インスタンスの選択中トリガー（`id="...-trigger-{value}"` が
    /// `selected` と一致する trigger）にのみ `aria-current="true"` が付き、
    /// 非選択トリガーには付かないこと（#3263 の回帰テスト。`class` だけ
    /// では伝わらない選択状態を支援技術へも伝える）。
    #[test]
    fn demo_marks_only_the_selected_trigger_as_current() {
        let html = render(&demo());
        assert_eq!(html.matches("aria-current=\"true\"").count(), 4);
        for tab in super::FEATURES {
            let expected = format!(
                "id=\"blocks-feature-vertical-tabs-{0}-trigger-{0}\" aria-current=\"true\"",
                tab.value
            );
            assert!(
                html.contains(&expected),
                "expected selected trigger for {:?} to carry aria-current=\"true\"",
                tab.value
            );
        }
        // 非選択トリガー（plain class のみ）の開始タグに `aria-current` が
        // 続かないこと（12 件全てが対象）。
        let mut idx = 0;
        let mut plain_trigger_count = 0;
        while let Some(pos) = html[idx..].find("class=\"blocks-feature-vertical-tabs-tab\" id=") {
            let start = idx + pos;
            let tag_end = html[start..]
                .find('>')
                .map(|p| start + p)
                .unwrap_or(html.len());
            assert!(
                !html[start..tag_end].contains("aria-current"),
                "expected non-selected trigger to have no aria-current"
            );
            plain_trigger_count += 1;
            idx = tag_end;
        }
        assert_eq!(plain_trigger_count, 12);
    }

    /// ルート class（`demo_class` とは別名）が `demo()` の出力へ実際に
    /// 現れること（モジュール doc「CSS フックの選び方」節の契約）。
    #[test]
    fn layout_root_class_differs_from_demo_class() {
        let html = render(&demo());
        assert!(html.contains("class=\"blocks-feature-vertical-tabs-layout\""));
        assert_ne!(
            super::BLOCK.demo_class,
            "blocks-feature-vertical-tabs-layout"
        );
    }
}
