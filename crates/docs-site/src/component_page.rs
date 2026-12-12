//! 部品ページ雛形レンダラ（設計 `docs/design/docs-site-component-pages.md` §7）。
//!
//! # 役割・呼び出し文脈
//!
//! `crate::build::build_site` は `page.path` ごとに Rust 生成コンテンツを
//! 1 回だけ [`generated_content`] で照会する。本モジュールは
//! [`crate::showcase`]（`path -> 部品デモ` レジストリ）の出力を「Demo」節として
//! 受け取り、Radix / Ark UI 流の読み物構造（Demo → Features → Anatomy →
//! API Reference → Examples → Accessibility の 6 節、H2 固定）へ組み立て直す。
//!
//! - [`showcase::PAGE_PATH`]（`/themes/` 索引ページ）は索引（凡例 + カテゴリ別
//!   リンク集）であり、Rust 生成コンテンツを持たない（[`showcase::generated_content`]
//!   が `None` を返すため、本モジュールも同ページに対しては `None` を返す）。
//! - `showcase::COMPONENT_PAGES` レジストリの部品ページ（`/themes/<kebab>/`）
//!   のみ、本モジュールの 6 節合成を適用する。
//!
//! # Anatomy の機械導出（受け入れ条件 2）
//!
//! パーツ構成（Anatomy）は headless-ui 側の `Anatomy::part`（`data-scope`/
//! `data-part` 属性）から**機械導出**し、docs 側に手書きのパーツ一覧を
//! 持たない。一次情報は Demo 節（[`showcase::generated_content`] の出力）
//! を走査して得た `data-scope`/`data-part` の出現のみであり、デモが
//! 描画しなかったパーツ（例: popover デモの `anchor`/`arrow`/`arrow-tip`/
//! `indicator`）は導出結果に含まれない（**デモが実際に描画したパーツの部分集合**である
//! ことを `tests/component_pages.rs` が固定する）。Anatomy の完全列挙のために
//! headless-ui へパーツ列挙 API を追加する案は、公開クレートのバンプと
//! 「headless-ui への直接依存を持たない」方針への抵触を伴うため見送る。
//!
//! # セキュリティ不変条件（REQ-1）
//!
//! 本モジュールはノード木 API（[`fandhe_frontend_core::el`] /
//! [`fandhe_frontend_core::text`] とそのタグヘルパー）のみで組み立てる。
//! `raw_html()` および HTML 文字列の直接組み立て（`format!("<td>{}</td>", …)`）
//! は使わない。Anatomy コードブロック・`data-*` 属性表・CSS 変数表は
//! いずれも [`text`] 経由のリテラルテキストとして出力し、`render()` が
//! 常にエスケープする（`tests/component_pages.rs` が XSS 回帰として固定）。
//!
//! # 節の省略規則
//!
//! `docs/design/docs-site-component-pages.md` §7 のとおり、各節は内容が
//! 空なら見出しごと省略する（想定外の空 HTML を出さない）。Demo が無い
//! パス（[`showcase::component_page_paths`] 未登録）は本モジュールの対象外
//! として `None` を返す。
//!
//! # 層（Themes / Primitives）による差分
//!
//! `docs/design/docs-site-primitives-themes-split.md` §5 のとおり、本モジュールは
//! `/themes/`（`fandhe-frontend-pre-styled-ui`）と `/primitives/`
//! （`fandhe-frontend-headless-ui`）の 2 層を [`Layer`] で区別し、以下 4 点のみで
//! 分岐する（Anatomy・`data-*` 属性表の走査は層非依存で共通のまま流用する）。
//!
//! | 箇所 | Themes | Primitives |
//! |---|---|---|
//! | CSS 変数表（`API Reference` 節） | 抽出する | **恒常的に省略**（headless-ui に CSS の概念が無い） |
//! | Demo ラッパ class | [`THEMES_SHOWCASE_CLASS`] | [`PRIMITIVES_SHOWCASE_CLASS`] |
//! | Demo 供給元 | [`showcase::generated_content`]（`/themes/` 専用の `COMPONENT_PAGES`） | [`crate::primitive_showcase::generated_content`]（headless-ui 専用） |
//! | 原稿レジストリ | [`component_specs`] 系 `SPEC_TABLES` | [`crate::primitive_specs::SPEC_TABLES`] |
//!
//! [`crate::primitive_showcase`] が Primitives 75 部品の Demo を供給するため、
//! `/primitives/<kebab>/` は Rust 生成コンテンツを持つ（Anatomy・`data-*`
//! 属性表もこの Demo 木から機械導出される）。[`crate::primitive_specs::SPEC_TABLES`]
//! は 6 カテゴリ別サブモジュールが 75 部品分の原稿（Features / API Reference
//! 引数表 / Examples / Accessibility の 4 節）を持つ（カテゴリと担当の対応は
//! [`crate::primitive_specs`] のモジュール doc 参照）。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use fandhe_frontend_core::{
    code, div, el, h2, h3, li, p, pre, table, tbody, td, text, th, thead, tr, ul, Node,
};

use crate::component_specs;
use crate::showcase;

/// Demo ラッパ class（Themes 層）。`showcase::stylesheet()` に対応セレクタが
/// 実在することを `tests/site_css_contract.rs` が固定する。
pub const THEMES_SHOWCASE_CLASS: &str = "pre-styled-showcase";

/// Demo ラッパ class（Primitives 層）。イシュー #1022 で
/// [`crate::primitive_showcase`] が Primitives 75 部品の Demo を供給して
/// 以降、実 HTML に出現する。対応 CSS セレクタ（`assets/primitives-showcase.css`）
/// の実在は `tests/site_css_contract.rs` の契約リストが fail-closed に
/// 固定する（設計 §5 / §9 A05）。
pub const PRIMITIVES_SHOWCASE_CLASS: &str = "primitives-showcase";

/// Themes の Demo 実演部をまとめるプレビュー枠 class（#3619）。`docs-*` ではなく
/// `showcase-*` 接頭辞にするのは `STRUCTURE_CLASS_CONTRACT` の対象外とし、
/// `showcase::SHOWCASE_LAYOUT_CSS` にセレクタを置くため。
pub const THEMES_PREVIEW_CLASS: &str = "showcase-preview";

/// Themes の Anatomy 節 `section` の class（#3619）。
pub const THEMES_ANATOMY_CLASS: &str = "showcase-anatomy";

/// Primitives の Anatomy 節 `section` の class（#3619）。
pub const PRIMITIVES_ANATOMY_CLASS: &str = "primitives-demo-anatomy";

/// 部品ページが属する層。`fandhe-frontend-pre-styled-ui`（スタイル済み・
/// `/themes/`）と `fandhe-frontend-headless-ui`（unstyled・`/primitives/`）の
/// 2 層を区別し、[`render_component_page`] の分岐（CSS 変数表・ラッパ class・
/// 原稿レジストリ）を切り替える（設計 §5）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// `fandhe-frontend-pre-styled-ui` 由来のスタイル済み部品ページ（`/themes/`）。
    Themes,
    /// `fandhe-frontend-headless-ui` 由来の unstyled 部品ページ（`/primitives/`）。
    Primitives,
}

impl Layer {
    /// `page_path` から層を判定する全域関数。`/primitives/` 始まりのみ
    /// [`Layer::Primitives`]、それ以外はすべて [`Layer::Themes`] とする
    /// （Themes は歴史的既定であり、他の登録レジストリが存在しないため。
    /// 部品ページでない path は [`generated_content`] が層判定より前に
    /// `None` を返すため、層の誤判定が出力へ波及することはない）。
    #[must_use]
    pub fn from_page_path(page_path: &str) -> Layer {
        if page_path.starts_with("/primitives/") {
            Layer::Primitives
        } else {
            Layer::Themes
        }
    }

    /// Anatomy 節 `section` へ付ける層別 class（`pre` の見た目をプレビュー枠へ
    /// そろえる CSS フック。h2 と `pre > code` の隣接は変えない）。
    fn anatomy_class(self) -> &'static str {
        match self {
            Layer::Themes => THEMES_ANATOMY_CLASS,
            Layer::Primitives => PRIMITIVES_ANATOMY_CLASS,
        }
    }

    /// Demo ラッパ class。
    fn showcase_class(self) -> &'static str {
        match self {
            Layer::Themes => THEMES_SHOWCASE_CLASS,
            Layer::Primitives => PRIMITIVES_SHOWCASE_CLASS,
        }
    }
}

/// 引数表（`API Reference` 節）1 行。Phase 4（#945〜#948）が原稿データを
/// 供給するまでは `SPEC_SOURCES` に該当エントリが無いため空。
#[derive(Debug, Clone, Copy)]
pub struct ArgRow {
    /// 引数名（例: `variant`）。
    pub name: &'static str,
    /// 型（例: `ButtonVariant`）。
    pub kind: &'static str,
    /// 既定値（無ければ空文字列）。
    pub default: &'static str,
    /// 説明文。
    pub description: &'static str,
}

/// キーボード操作表（`Accessibility` 節）1 行。
#[derive(Debug, Clone, Copy)]
pub struct KeyRow {
    /// キー表記（例: `ArrowDown`）。
    pub key: &'static str,
    /// 動作説明。
    pub description: &'static str,
}

/// WAI-ARIA 対応表（`Accessibility` 節）1 行。
#[derive(Debug, Clone, Copy)]
pub struct AriaRow {
    /// 属性名（例: `aria-expanded`）。
    pub attribute: &'static str,
    /// 動作説明。
    pub description: &'static str,
}

/// `Examples` 節 1 件（見出し + 説明文 + Rust 生成ノード）。
#[derive(Debug, Clone, Copy)]
pub struct ExampleEntry {
    /// H3 見出しテキスト。
    pub title: &'static str,
    /// 説明文。
    pub description: &'static str,
    /// デモ本体を組み立てる関数（`fn` ポインタ、`const` テーブルに埋め込める）。
    pub render: fn() -> Node,
}

/// 部品 1 ページ分の原稿データ（Phase 4 充填対象）。
///
/// Demo（[`showcase`] 由来）・Anatomy（機械導出）・`data-*` 属性表・CSS
/// 変数表（いずれも機械導出）を**除く**、原稿側供給が必要な項目のみを持つ。
/// 未登録パス（`SPEC_SOURCES` に該当エントリなし）は [`ComponentPageSpec::EMPTY`]
/// として扱われ、Features/API 引数表/Examples/Accessibility の 4 節が
/// すべて省略される（Phase 3 の段階でビルドを赤くしないための既定動作）。
#[derive(Debug, Clone, Copy)]
pub struct ComponentPageSpec {
    /// `Features` 節の箇条書き。
    pub features: &'static [&'static str],
    /// `API Reference` 節の引数表（`Arguments`）。
    pub arguments: &'static [ArgRow],
    /// `Examples` 節のエントリ列。
    pub examples: &'static [ExampleEntry],
    /// `Accessibility` 節のキーボード操作表。
    pub keyboard: &'static [KeyRow],
    /// `Accessibility` 節の WAI-ARIA 対応表。
    pub aria: &'static [AriaRow],
    /// Demo フォールバック供給口（イシュー #945）。`showcase::COMPONENT_PAGES`
    /// に該当エントリを持たない部品（`showcase.rs` を Phase 4 で編集しない
    /// ための機構）のために、`Demo` 節を組み立てる `fn` ポインタを保持する。
    /// [`showcase::generated_content`] が `None` を返した場合のみ本フィールド
    /// を照会する（[`generated_content`] 参照）。両方 `None`（`showcase` 未登録
    /// かつ本フィールドも `None`）ならページ全体が `None`（従来どおり Markdown
    /// のみのページとして扱う）。
    pub demo: Option<fn() -> Node>,
}

impl ComponentPageSpec {
    /// 全節が空の既定値（未登録パス用）。
    pub const EMPTY: ComponentPageSpec = ComponentPageSpec {
        features: &[],
        arguments: &[],
        examples: &[],
        keyboard: &[],
        aria: &[],
        demo: None,
    };
}

/// イシュー #947（Navigation / Data Display 系、27 件）の
/// `path -> ComponentPageSpec` テーブル。実体は
/// [`crate::component_specs_nav_data`] の個別定数を参照する（forms.rs のような
/// 集約 `SPECS` スライスをモジュール側で持たないため、本ファイル側で
/// テーブル化する）。
const NAV_DATA_SPECS: &[(&str, ComponentPageSpec)] = &[
    // ---- イシュー #947（Navigation / Data Display 系、27 件）ここから ----
    ("/themes/alert/", crate::component_specs_nav_data::ALERT),
    ("/themes/avatar/", crate::component_specs_nav_data::AVATAR),
    ("/themes/badge/", crate::component_specs_nav_data::BADGE),
    ("/themes/callout/", crate::component_specs_nav_data::CALLOUT),
    ("/themes/card/", crate::component_specs_nav_data::CARD),
    (
        "/themes/data-list/",
        crate::component_specs_nav_data::DATA_LIST,
    ),
    (
        "/themes/data-table/",
        crate::component_specs_nav_data::DATA_TABLE,
    ),
    (
        "/themes/empty-state/",
        crate::component_specs_nav_data::EMPTY_STATE,
    ),
    (
        "/themes/json-tree-view/",
        crate::component_specs_nav_data::JSON_TREE_VIEW,
    ),
    ("/themes/item/", crate::component_specs_nav_data::ITEM),
    ("/themes/message/", crate::component_specs_nav_data::MESSAGE),
    (
        "/themes/message-scroller/",
        crate::component_specs_nav_data::MESSAGE_SCROLLER,
    ),
    ("/themes/bubble/", crate::component_specs_nav_data::BUBBLE),
    (
        "/themes/attachment/",
        crate::component_specs_nav_data::ATTACHMENT,
    ),
    ("/themes/marker/", crate::component_specs_nav_data::MARKER),
    ("/themes/sidebar/", crate::component_specs_nav_data::SIDEBAR),
    (
        "/themes/progress/",
        crate::component_specs_nav_data::PROGRESS,
    ),
    (
        "/themes/skeleton/",
        crate::component_specs_nav_data::SKELETON,
    ),
    ("/themes/spinner/", crate::component_specs_nav_data::SPINNER),
    ("/themes/stat/", crate::component_specs_nav_data::STAT),
    ("/themes/status/", crate::component_specs_nav_data::STATUS),
    ("/themes/table/", crate::component_specs_nav_data::TABLE),
    ("/themes/tag/", crate::component_specs_nav_data::TAG),
    (
        "/themes/tree-view/",
        crate::component_specs_nav_data::TREE_VIEW,
    ),
    (
        "/themes/color-swatch/",
        crate::component_specs_nav_data::COLOR_SWATCH,
    ),
    ("/themes/icon/", crate::component_specs_nav_data::ICON),
    ("/themes/image/", crate::component_specs_nav_data::IMAGE),
    (
        "/themes/timeline/",
        crate::component_specs_nav_data::TIMELINE,
    ),
    (
        "/themes/breadcrumb/",
        crate::component_specs_nav_data::BREADCRUMB,
    ),
    ("/themes/tab-nav/", crate::component_specs_nav_data::TAB_NAV),
    (
        "/themes/carousel/",
        crate::component_specs_nav_data::CAROUSEL,
    ),
    (
        "/themes/pagination/",
        crate::component_specs_nav_data::PAGINATION,
    ),
    (
        "/themes/splitter/",
        crate::component_specs_nav_data::SPLITTER,
    ),
    ("/themes/steps/", crate::component_specs_nav_data::STEPS),
    ("/themes/marquee/", crate::component_specs_nav_data::MARQUEE),
    (
        "/themes/scroll-area/",
        crate::component_specs_nav_data::SCROLL_AREA,
    ),
    (
        "/themes/separator/",
        crate::component_specs_nav_data::SEPARATOR,
    ),
    // ---- イシュー #947 ここまで ----
];

/// イシュー #946（Overlay / Disclosure 系、18 件。button-group はイシュー
/// #2060 で追加）の `path -> ComponentPageSpec` テーブル。実体は
/// [`crate::component_specs_overlay`] の個別定数を参照する。
const OVERLAY_SPECS: &[(&str, ComponentPageSpec)] = &[
    (
        "/themes/accordion/",
        crate::component_specs_overlay::ACCORDION,
    ),
    (
        "/themes/collapsible/",
        crate::component_specs_overlay::COLLAPSIBLE,
    ),
    (
        "/themes/action-bar/",
        crate::component_specs_overlay::ACTION_BAR,
    ),
    (
        "/themes/button-group/",
        crate::component_specs_overlay::BUTTON_GROUP,
    ),
    ("/themes/dialog/", crate::component_specs_overlay::DIALOG),
    ("/themes/drawer/", crate::component_specs_overlay::DRAWER),
    (
        "/themes/floating-panel/",
        crate::component_specs_overlay::FLOATING_PANEL,
    ),
    (
        "/themes/hover-card/",
        crate::component_specs_overlay::HOVER_CARD,
    ),
    ("/themes/menu/", crate::component_specs_overlay::MENU),
    ("/themes/menubar/", crate::component_specs_overlay::MENUBAR),
    (
        "/themes/navigation-menu/",
        crate::component_specs_overlay::NAVIGATION_MENU,
    ),
    ("/themes/popover/", crate::component_specs_overlay::POPOVER),
    ("/themes/tabs/", crate::component_specs_overlay::TABS),
    ("/themes/toast/", crate::component_specs_overlay::TOAST),
    (
        "/themes/toggle-tip/",
        crate::component_specs_overlay::TOGGLE_TIP,
    ),
    ("/themes/toolbar/", crate::component_specs_overlay::TOOLBAR),
    ("/themes/tooltip/", crate::component_specs_overlay::TOOLTIP),
    ("/themes/tour/", crate::component_specs_overlay::TOUR),
];

/// `path -> ComponentPageSpec` レジストリを供給するカテゴリ別テーブルの集約。
/// Phase 4（#945〜#948）の各 issue はカテゴリ 1 個につき 1 テーブルを追加し、
/// 本配列へ 1 行追記する想定（[`spec_for`] が全テーブルを線形探索するため、
/// モジュール間の重複パスは想定しない）。イシュー #948（Typography /
/// Utilities / Charts 系ほか 29 件、#2080 で radial-chart 追加）は他カテゴリと異なりイシュー番号ごとの
/// フラットな別モジュール（[`crate::component_page_specs_948`]）に
/// `pub const SPECS` を持たせる方式を採ったため、ここでは他カテゴリの
/// テーブルと同列に 1 要素として追記する。
const SPEC_TABLES: &[&[(&str, ComponentPageSpec)]] = &[
    component_specs::forms::SPECS,
    component_specs::typography::SPECS,
    component_specs::navigation::SPECS,
    component_specs::interactive_utilities::SPECS,
    NAV_DATA_SPECS,
    OVERLAY_SPECS,
    crate::component_page_specs_948::SPECS,
];

/// `page_path` に対応する [`ComponentPageSpec`] を返す。`layer` に応じて
/// Themes（[`SPEC_TABLES`]）/ Primitives（[`crate::primitive_specs::SPEC_TABLES`]）
/// いずれかのテーブル集合のみを探索する（`/themes/accordion/` の spec が
/// `/primitives/accordion/` へ漏れないことを構造で保証する）。未登録パスは
/// [`ComponentPageSpec::EMPTY`]（fail-closed で「節を省略」側へ倒す）。
fn spec_for(page_path: &str, layer: Layer) -> ComponentPageSpec {
    let tables: &[&[(&str, ComponentPageSpec)]] = match layer {
        Layer::Themes => SPEC_TABLES,
        Layer::Primitives => crate::primitive_specs::SPEC_TABLES,
    };
    tables
        .iter()
        .flat_map(|table| table.iter())
        .find(|(path, _)| *path == page_path)
        .map(|(_, spec)| *spec)
        .unwrap_or(ComponentPageSpec::EMPTY)
}

/// 部品ノード木の走査で想定外に深いネストへ迷い込んだ場合の安全弁。
/// 本モジュールの入力は Rust コードが静的に組み立てるショーケースの
/// デモ木（外部入力に由来しない）だが、`markdown.rs::MAX_DEPTH` と同じ
/// 考え方でスタックオーバーフローを構造的に避ける（A04 対策）。
const MAX_WALK_DEPTH: usize = 64;

/// `page_path` が Rust 生成コンテンツを持つページなら、Markdown 本文の後ろへ
/// 追記する `Node` 木を返す。
///
/// - `showcase::COMPONENT_PAGES` レジストリの部品ページは 6 節（Demo /
///   Features / Anatomy / API Reference / Examples / Accessibility）を
///   合成して返す。
/// - [`showcase::PAGE_PATH`]（索引ページ）を含め、レジストリに未登録の
///   パスは `None`（Markdown のみの通常ページ。索引ページの本文は
///   `site/themes.md` 側で完結する、イシュー #943）。
/// - `showcase::COMPONENT_PAGES` に無いパスでも、[`ComponentPageSpec::demo`]
///   が `Some` を返せば Demo 節を供給できる（イシュー #945、`showcase.rs` を
///   Phase 4 で編集しないための機構。デモを持たない部品向け）。
#[must_use]
pub fn generated_content(page_path: &str) -> Option<Node> {
    let layer = Layer::from_page_path(page_path);
    let spec = spec_for(page_path, layer);
    // 層で Demo の照会先レジストリを切り替える（イシュー #1022）。
    // Themes は `showcase::generated_content`（`/themes/` 専用の
    // `COMPONENT_PAGES`）、Primitives は `crate::primitive_showcase`
    // （headless-ui 専用のデモレジストリ、モジュール doc 参照）を照会する。
    // どちらも見つからない場合のみ `ComponentPageSpec::demo`（原稿供給、
    // Phase 5〔#1024〜#1029〕）へフォールバックする。層を跨いだ Demo の
    // 混入（`/themes/accordion/` のデモが `/primitives/accordion/` へ
    // 漏れる等）が起きないことは `spec_for` と同じく構造で保証される。
    let supplied = match layer {
        Layer::Themes => showcase::generated_content(page_path),
        Layer::Primitives => crate::primitive_showcase::generated_content(page_path),
    };
    let demo = match supplied {
        Some(node) => node,
        None => (spec.demo?)(),
    };
    Some(render_component_page(page_path, demo, &spec, layer))
}

/// [`generated_content`] の本体。`demo` は [`showcase::generated_content`]
/// の生出力（部品名 `h2` を含む）、`spec` は原稿データ、`layer` は
/// Themes/Primitives の別（イシュー #1021、モジュール doc の層差表参照）。
/// テストが合成フィクスチャで全 6 節の順序を固定できるよう `pub` で公開する。
#[must_use]
pub fn render_component_page(
    page_path: &str,
    demo: Node,
    spec: &ComponentPageSpec,
    layer: Layer,
) -> Node {
    let scope = resolve_anatomy_scope(page_path, &demo);
    let anatomy_parts = scope
        .as_deref()
        .map(|s| collect_anatomy_parts(&demo, s))
        .unwrap_or_default();

    let data_attrs = scope
        .as_deref()
        .map(|s| collect_data_attrs_from_tree(&demo, s))
        .unwrap_or_default();

    let mut sections = Vec::new();
    sections.push(demo_section(demo, layer));
    if let Some(s) = features_section(spec) {
        sections.push(s);
    }
    if let Some(s) = anatomy_section(&anatomy_parts, layer) {
        sections.push(s);
    }
    if let Some(s) = api_reference_section(scope.as_deref(), spec, &data_attrs, layer) {
        sections.push(s);
    }
    if let Some(s) = examples_section(spec) {
        sections.push(s);
    }
    if let Some(s) = accessibility_section(spec) {
        sections.push(s);
    }

    div(vec![("class", layer.showcase_class())], sections)
}

/// `Demo` 節: [`showcase`] の生出力から先頭の部品名 `h2`（重複見出し。
/// §3.3 参照）を 1 個だけ除去して `Demo` 見出し配下へ格納する。
///
/// Themes 層のみ、先頭 `section` の説明文（先頭から続く `p`）を枠の外へ残し、
/// 残りの実演部を `div.showcase-preview` で包む（#3619）。想定外の形は無加工。
/// 枠は `data-scope` を持たないため Anatomy 導出・検索インデックスに影響しない。
fn demo_section(demo: Node, layer: Layer) -> Node {
    let stripped = strip_demo_heading(demo);
    let stripped = match layer {
        Layer::Themes => wrap_preview_frame(stripped),
        Layer::Primitives => stripped,
    };
    el(
        "section",
        vec![],
        vec![h2(vec![], vec![text("Demo")]), stripped],
    )
}

/// `div > section` の `section` 子要素を「先頭の連続 `p`（説明文）」と
/// 「残り（実演部）」に分け、後者を `div.showcase-preview` で包む。
/// 形が違えば無加工で返す全域関数（再帰なし）。
fn wrap_preview_frame(node: Node) -> Node {
    let Node::Element {
        tag,
        attrs,
        mut children,
    } = node
    else {
        return node;
    };
    if tag != "div" || children.is_empty() {
        return Node::Element {
            tag,
            attrs,
            children,
        };
    }
    let first = children.remove(0);
    let first = match first {
        Node::Element {
            tag: stag,
            attrs: sattrs,
            children: mut schildren,
        } if stag == "section" => {
            let lead = schildren
                .iter()
                .take_while(|c| matches!(c, Node::Element { tag, .. } if *tag == "p"))
                .count();
            let rest = schildren.split_off(lead);
            schildren.push(div(vec![("class", THEMES_PREVIEW_CLASS)], rest));
            Node::Element {
                tag: stag,
                attrs: sattrs,
                children: schildren,
            }
        }
        other => other,
    };
    children.insert(0, first);
    Node::Element {
        tag,
        attrs,
        children,
    }
}

/// `showcase::generated_content` が返す `div.pre-styled-showcase > section >
/// [h2, p, …]` の先頭 `section` 直下の先頭 `h2` だけを取り除く。`h2` が
/// 見つからない場合は無加工で返す（fail-closed に「壊さない」側へ倒す）。
fn strip_demo_heading(demo: Node) -> Node {
    let Node::Element {
        tag,
        attrs,
        children,
    } = demo
    else {
        return demo;
    };
    if tag != "div" {
        return Node::Element {
            tag,
            attrs,
            children,
        };
    }
    let mut children = children;
    if !children.is_empty() {
        let first = children.remove(0);
        children.insert(0, strip_first_h2_in_section(first));
    }
    Node::Element {
        tag,
        attrs,
        children,
    }
}

/// `strip_demo_heading` が委譲する内側の除去処理。`section` 直下の先頭
/// 子要素が `h2` の場合にのみそれを取り除く。
fn strip_first_h2_in_section(node: Node) -> Node {
    let Node::Element {
        tag,
        attrs,
        children,
    } = node
    else {
        return node;
    };
    if tag != "section" {
        return Node::Element {
            tag,
            attrs,
            children,
        };
    }
    let mut children = children;
    if !children.is_empty() {
        let is_h2 = matches!(&children[0], Node::Element { tag, .. } if *tag == "h2");
        if is_h2 {
            children.remove(0);
        }
    }
    let new_children = children;
    Node::Element {
        tag,
        attrs,
        children: new_children,
    }
}

/// `Features` 節。`spec.features` が空なら節ごと省略する。
fn features_section(spec: &ComponentPageSpec) -> Option<Node> {
    if spec.features.is_empty() {
        return None;
    }
    let items = spec
        .features
        .iter()
        .map(|feature| li(vec![], crate::markdown::inline_code_nodes(feature)))
        .collect();
    Some(el(
        "section",
        vec![],
        vec![h2(vec![], vec![text("Features")]), ul(vec![], items)],
    ))
}

/// `Anatomy` 節。導出パーツが 0 件なら節ごと省略する。パーツ名をインデント
/// 表現（入れ子深さ = 半角スペース 2 個/段）で `pre > code` に列挙する
/// （設計 §7 のコードブロック形式。`raw_html` を使わずリテラルテキストで
/// 出力するため `text()` に委ねる）。
fn anatomy_section(parts: &[AnatomyPart], layer: Layer) -> Option<Node> {
    if parts.is_empty() {
        return None;
    }
    let mut body = String::new();
    for (idx, part) in parts.iter().enumerate() {
        if idx > 0 {
            body.push('\n');
        }
        body.push_str(&"  ".repeat(part.depth));
        body.push_str(&part.name);
    }
    Some(el(
        "section",
        vec![("class", layer.anatomy_class())],
        vec![
            h2(vec![], vec![text("Anatomy")]),
            pre(vec![], vec![code(vec![], vec![text(body)])]),
        ],
    ))
}

/// `API Reference` 節。引数表（原稿供給）・`data-*` 属性表（機械導出）・
/// CSS 変数表（機械導出、Themes 層のみ）の 3 表すべてが空なら節ごと省略する。
/// Primitives 層は headless-ui に CSS の概念が無いため CSS 変数表を
/// 恒常的に省略する（モジュール doc の層差表参照、イシュー #1021）。
fn api_reference_section(
    scope: Option<&str>,
    spec: &ComponentPageSpec,
    data_attrs: &[DataAttrRow],
    layer: Layer,
) -> Option<Node> {
    let arguments_table = arguments_table(spec.arguments);
    let data_attrs_table = data_attrs_table(data_attrs);
    let css_vars = match layer {
        Layer::Themes => scope.map(collect_css_vars_for_scope).unwrap_or_default(),
        Layer::Primitives => Vec::new(),
    };
    let css_vars_table = css_vars_table(&css_vars);

    if arguments_table.is_none() && data_attrs_table.is_none() && css_vars_table.is_none() {
        return None;
    }

    let mut children = vec![h2(vec![], vec![text("API Reference")])];
    if let Some(t) = arguments_table {
        children.push(h3(vec![], vec![text("Arguments")]));
        children.push(t);
    }
    if let Some(t) = data_attrs_table {
        children.push(h3(vec![], vec![text("Data Attributes")]));
        children.push(t);
    }
    if let Some(t) = css_vars_table {
        children.push(h3(vec![], vec![text("CSS Variables")]));
        children.push(t);
    }
    Some(el("section", vec![], children))
}

/// API 表（3 種）の識別に使う `table` 要素の属性名（イシュー #3621）。
///
/// `docs-*` class ではなく `data-*` 属性を CSS フックにするのは、
/// `tests/site_css_contract.rs` の class 契約（全部品ページの `docs-*` class を
/// 契約表で固定）へ手を入れずに、`site_theme::API_TABLE_CSS` から表を
/// 狙い撃ちするため。値はコンパイル時定数のみで外部入力は入らない。
/// pre-styled-ui の recipe 部品を使わないのは、`data-scope` 部分木が検索索引から
/// 除外されること、Primitives ページが recipe CSS を読まないことによる。
pub const API_TABLE_ATTR: &str = "data-docs-api-table";
/// Arguments 表の [`API_TABLE_ATTR`] 値。
pub const API_TABLE_ARGUMENTS: &str = "arguments";
/// Data Attributes 表の [`API_TABLE_ATTR`] 値。
pub const API_TABLE_DATA_ATTRIBUTES: &str = "data-attributes";
/// CSS Variables 表の [`API_TABLE_ATTR`] 値。
pub const API_TABLE_CSS_VARIABLES: &str = "css-variables";
/// 空値のプレースホルダ `span` に付ける属性名（見た目を弱める CSS フック）。
pub const API_PLACEHOLDER_ATTR: &str = "data-docs-api-placeholder";
/// 既定値が空のセルに出す記号。
pub const EMPTY_DEFAULT_MARK: &str = "\u{2014}";
/// 観測値が空文字（属性はあるが値が空）のときに出す表記。
pub const EMPTY_VALUE_MARK: &str = "（値なし）";

const COL_NAME: &str = "Name";
const COL_TYPE: &str = "Type";
const COL_DEFAULT: &str = "Default";
const COL_DESCRIPTION: &str = "Description";
const COL_PART: &str = "Part";
const COL_ATTRIBUTE: &str = "Attribute";
const COL_OBSERVED: &str = "Observed Values";
const COL_VARIABLE: &str = "Variable";

/// 空値プレースホルダ。値が無いことを示し、空欄との区別を付ける。
fn placeholder(mark: &str) -> Node {
    el(
        "span",
        vec![(API_PLACEHOLDER_ATTR, "")],
        vec![text(mark.to_string())],
    )
}

/// バッククォートを含めばインラインコード変換、含まなければ全体を `code` にする。
/// 文字列は常に `text()` 経由で既定エスケープされる（REQ-1）。
fn code_or_inline(s: &str) -> Vec<Node> {
    if s.contains('`') {
        crate::markdown::inline_code_nodes(s)
    } else {
        vec![code(vec![], vec![text(s.to_string())])]
    }
}

/// Default 列のセル内容。空・`-`・`—` はプレースホルダ、非 ASCII を含む
/// 散文（例: `(必須)`）は `code` にせず、それ以外は `code`。
fn default_cell_nodes(s: &str) -> Vec<Node> {
    let t = s.trim();
    if t.is_empty() || t == "-" || t == EMPTY_DEFAULT_MARK {
        return vec![placeholder(EMPTY_DEFAULT_MARK)];
    }
    if t.contains('`') || !t.is_ascii() {
        return crate::markdown::inline_code_nodes(s);
    }
    code_or_inline(s)
}

/// 列見出し行。`data-label` と同じ定数から生成して二重管理を避ける。
fn header_row(cols: &[&str]) -> Node {
    tr(
        vec![],
        cols.iter()
            .map(|c| th(vec![], vec![text(c.to_string())]))
            .collect(),
    )
}

/// 狭幅の縦積み表示用に `data-label` を持つ本文セル。
fn labeled_td(label: &'static str, children: Vec<Node>) -> Node {
    td(vec![("data-label", label)], children)
}

fn api_table(kind: &'static str, header: Node, body_rows: Vec<Node>) -> Node {
    table(
        vec![(API_TABLE_ATTR, kind)],
        vec![thead(vec![], vec![header]), tbody(vec![], body_rows)],
    )
}

/// 引数表（`Arguments`）。空なら `None`。
fn arguments_table(rows: &[ArgRow]) -> Option<Node> {
    if rows.is_empty() {
        return None;
    }
    let header = header_row(&[COL_NAME, COL_TYPE, COL_DEFAULT, COL_DESCRIPTION]);
    let body_rows = rows
        .iter()
        .map(|row| {
            tr(
                vec![],
                vec![
                    th(
                        vec![("scope", "row"), ("data-label", COL_NAME)],
                        code_or_inline(row.name),
                    ),
                    labeled_td(COL_TYPE, code_or_inline(row.kind)),
                    labeled_td(COL_DEFAULT, default_cell_nodes(row.default)),
                    labeled_td(
                        COL_DESCRIPTION,
                        crate::markdown::inline_code_nodes(row.description),
                    ),
                ],
            )
        })
        .collect();
    Some(api_table(API_TABLE_ARGUMENTS, header, body_rows))
}

/// `data-*` 属性表（`Data Attributes`）。空なら `None`。
fn data_attrs_table(rows: &[DataAttrRow]) -> Option<Node> {
    if rows.is_empty() {
        return None;
    }
    let header = header_row(&[COL_PART, COL_ATTRIBUTE, COL_OBSERVED]);
    let body_rows = rows
        .iter()
        .map(|row| {
            let mut values: Vec<Node> = Vec::new();
            for (i, v) in row.values.iter().enumerate() {
                if i > 0 {
                    values.push(text(", "));
                }
                if v.is_empty() {
                    values.push(placeholder(EMPTY_VALUE_MARK));
                } else {
                    values.push(code(vec![], vec![text(v.clone())]));
                }
            }
            tr(
                vec![],
                vec![
                    labeled_td(COL_PART, vec![code(vec![], vec![text(row.part.clone())])]),
                    labeled_td(
                        COL_ATTRIBUTE,
                        vec![code(vec![], vec![text(row.attr.clone())])],
                    ),
                    labeled_td(COL_OBSERVED, values),
                ],
            )
        })
        .collect();
    Some(api_table(API_TABLE_DATA_ATTRIBUTES, header, body_rows))
}

/// CSS 変数表（`CSS Variables`）。空なら `None`。
fn css_vars_table(rows: &[CssVarRow]) -> Option<Node> {
    if rows.is_empty() {
        return None;
    }
    let header = header_row(&[COL_VARIABLE, COL_DEFAULT]);
    let body_rows = rows
        .iter()
        .map(|row| {
            let default = if row.default.trim().is_empty() {
                vec![placeholder(EMPTY_DEFAULT_MARK)]
            } else {
                vec![code(vec![], vec![text(row.default.clone())])]
            };
            tr(
                vec![],
                vec![
                    labeled_td(
                        COL_VARIABLE,
                        vec![code(vec![], vec![text(row.name.clone())])],
                    ),
                    labeled_td(COL_DEFAULT, default),
                ],
            )
        })
        .collect();
    Some(api_table(API_TABLE_CSS_VARIABLES, header, body_rows))
}

/// `Examples` 節。空なら `None`。
fn examples_section(spec: &ComponentPageSpec) -> Option<Node> {
    if spec.examples.is_empty() {
        return None;
    }
    let mut children = vec![h2(vec![], vec![text("Examples")])];
    for example in spec.examples {
        children.push(h3(
            vec![],
            crate::markdown::inline_code_nodes(example.title),
        ));
        children.push(p(
            vec![],
            crate::markdown::inline_code_nodes(example.description),
        ));
        // Examples の `pre`（CSS スニペット等）へヘッダーを付ける。部品デモ本体
        // （`data-scope`）と Anatomy は包まない（#3620）。
        children.extend(crate::code_copy::wrap_code_blocks_outside_scopes(vec![
            (example.render)(),
        ]));
    }
    Some(el("section", vec![], children))
}

/// `Accessibility` 節。キーボード操作表・WAI-ARIA 対応表の両方が空なら
/// 節ごと省略する。
fn accessibility_section(spec: &ComponentPageSpec) -> Option<Node> {
    if spec.keyboard.is_empty() && spec.aria.is_empty() {
        return None;
    }
    let mut children = vec![h2(vec![], vec![text("Accessibility")])];
    if !spec.keyboard.is_empty() {
        let header = tr(
            vec![],
            vec![
                th(vec![], vec![text("Key")]),
                th(vec![], vec![text("Description")]),
            ],
        );
        let rows = spec
            .keyboard
            .iter()
            .map(|row| {
                tr(
                    vec![],
                    vec![
                        td(vec![], crate::markdown::inline_code_nodes(row.key)),
                        td(vec![], crate::markdown::inline_code_nodes(row.description)),
                    ],
                )
            })
            .collect();
        children.push(h3(vec![], vec![text("Keyboard Interactions")]));
        children.push(table(
            vec![],
            vec![thead(vec![], vec![header]), tbody(vec![], rows)],
        ));
    }
    if !spec.aria.is_empty() {
        let header = tr(
            vec![],
            vec![
                th(vec![], vec![text("Attribute")]),
                th(vec![], vec![text("Description")]),
            ],
        );
        let rows = spec
            .aria
            .iter()
            .map(|row| {
                tr(
                    vec![],
                    vec![
                        td(vec![], crate::markdown::inline_code_nodes(row.attribute)),
                        td(vec![], crate::markdown::inline_code_nodes(row.description)),
                    ],
                )
            })
            .collect();
        children.push(h3(vec![], vec![text("WAI-ARIA")]));
        children.push(table(
            vec![],
            vec![thead(vec![], vec![header]), tbody(vec![], rows)],
        ));
    }
    Some(el("section", vec![], children))
}

// ---------------------------------------------------------------------
// Anatomy 機械導出（ノード木走査）
// ---------------------------------------------------------------------

/// 導出した 1 パーツの出現（部品名 + 入れ子深さ）。深さは対象スコープの
/// anatomy パーツ同士の入れ子のみを数え、途中に挟まる無関係な `div` 等
/// では加算しない（§3.4/§3.5、`collect_anatomy_parts` 参照）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct AnatomyPart {
    name: String,
    depth: usize,
}

/// `page_path` の末尾セグメント（kebab-case）を対象スコープの第一候補と
/// し、デモ内に出現すればそれを採用する。出現しなければデモ内で最も
/// 外側（最小木深さ・最初に出現）の `data-scope` を採用し、どちらも
/// 無ければ `None`（Anatomy 節は省略、§3.4）。
fn resolve_anatomy_scope(page_path: &str, demo: &Node) -> Option<String> {
    let candidate = page_path.trim_matches('/').rsplit('/').next()?.to_string();
    let mut occurrences = Vec::new();
    collect_data_scope_occurrences(demo, 0, &mut 0usize, &mut occurrences);
    if occurrences.iter().any(|(_, _, scope)| *scope == candidate) {
        return Some(candidate);
    }
    occurrences
        .into_iter()
        .min_by_key(|(depth, order, _)| (*depth, *order))
        .map(|(_, _, scope)| scope)
}

/// `node` 配下の `data-scope` 属性の出現を `(木の深さ, 出現順, 値)` として
/// 収集する。`order` は呼び出し全体で単調増加させ、同深さの複数候補から
/// 「最初に出現したもの」を一意に選べるようにする。
fn collect_data_scope_occurrences(
    node: &Node,
    depth: usize,
    order: &mut usize,
    out: &mut Vec<(usize, usize, String)>,
) {
    if depth >= MAX_WALK_DEPTH {
        return;
    }
    if let Node::Element {
        attrs, children, ..
    } = node
    {
        if let Some((_, scope)) = attrs.iter().find(|(name, _)| name == "data-scope") {
            out.push((depth, *order, scope.clone()));
            *order += 1;
        }
        for child in children {
            collect_data_scope_occurrences(child, depth + 1, order, out);
        }
    }
}

/// `scope` の `data-part` 出現を文書順に収集し、対象スコープの anatomy
/// 入れ子深さを付与する。同名パーツが複数回出現する場合は最初の出現の
/// 深さ・順序を採用し重複除去する（デモが複数アイテムを描画する場合の
/// 冗長表示を避ける、§3.5）。
fn collect_anatomy_parts(demo: &Node, scope: &str) -> Vec<AnatomyPart> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut ordered: Vec<AnatomyPart> = Vec::new();
    walk_anatomy_parts(demo, scope, 0, &mut seen, &mut ordered);
    ordered
}

/// [`collect_anatomy_parts`] の内部再帰実装。`anatomy_depth` は対象
/// スコープのパーツ同士の入れ子のみを数える（無関係な `div`/`span` 等の
/// レイアウト要素は加算しない）。
fn walk_anatomy_parts(
    node: &Node,
    scope: &str,
    anatomy_depth: usize,
    seen: &mut BTreeMap<String, usize>,
    ordered: &mut Vec<AnatomyPart>,
) {
    if anatomy_depth >= MAX_WALK_DEPTH {
        return;
    }
    let Node::Element {
        attrs, children, ..
    } = node
    else {
        return;
    };
    let is_target_scope = attrs
        .iter()
        .any(|(name, value)| name == "data-scope" && value == scope);
    let part_name = attrs
        .iter()
        .find(|(name, _)| name == "data-part")
        .map(|(_, value)| value.clone());

    let next_depth = if is_target_scope {
        if let Some(name) = part_name {
            if !seen.contains_key(&name) {
                seen.insert(name.clone(), ordered.len());
                ordered.push(AnatomyPart {
                    name,
                    depth: anatomy_depth,
                });
            }
        }
        anatomy_depth + 1
    } else {
        anatomy_depth
    };

    for child in children {
        walk_anatomy_parts(child, scope, next_depth, seen, ordered);
    }
}

// ---------------------------------------------------------------------
// data-* 属性表の機械導出
// ---------------------------------------------------------------------

/// `data-*` 属性表の 1 行（パーツ名 × 属性名 × 観測値集合）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct DataAttrRow {
    part: String,
    attr: String,
    /// 観測値（決定性のため昇順ソート済み）。空文字は「属性はあるが値が空」。
    values: Vec<String>,
}

/// `demo` を走査し、`scope` の各パーツの `data-*`（`data-scope`/`data-part`
/// を除く）属性を収集する。
fn collect_data_attrs_from_tree(demo: &Node, scope: &str) -> Vec<DataAttrRow> {
    let mut table: BTreeMap<(String, String), std::collections::BTreeSet<String>> = BTreeMap::new();
    walk_data_attrs(demo, scope, &mut table);
    table
        .into_iter()
        .map(|((part, attr), values)| DataAttrRow {
            part,
            attr,
            values: values.into_iter().collect(),
        })
        .collect()
}

/// [`collect_data_attrs_from_tree`] の内部再帰実装。
fn walk_data_attrs(
    node: &Node,
    scope: &str,
    table: &mut BTreeMap<(String, String), std::collections::BTreeSet<String>>,
) {
    let Node::Element {
        attrs, children, ..
    } = node
    else {
        return;
    };
    let is_target_scope = attrs
        .iter()
        .any(|(name, value)| name == "data-scope" && value == scope);
    if is_target_scope {
        let part_name = attrs
            .iter()
            .find(|(name, _)| name == "data-part")
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| "root".to_string());
        for (name, value) in attrs {
            if name == "data-scope" || name == "data-part" {
                continue;
            }
            if !name.starts_with("data-") {
                continue;
            }
            table
                .entry((part_name.clone(), name.clone()))
                .or_default()
                .insert(value.clone());
        }
    }
    for child in children {
        walk_data_attrs(child, scope, table);
    }
}

// ---------------------------------------------------------------------
// CSS 変数表の機械導出
// ---------------------------------------------------------------------

/// CSS 変数表の 1 行。
#[derive(Debug, Clone, PartialEq, Eq)]
struct CssVarRow {
    name: String,
    default: String,
}

/// [`showcase::stylesheet`] の CSS 文字列をプロセス内で一度だけ組み立てて
/// キャッシュする（§3.5「ページごとに再構築しない」）。組み立てに失敗した
/// 場合（[`fandhe_frontend_pre_styled_ui::StylesheetError`]）は `None` を
/// キャッシュし、CSS 変数表のみを省略する（ページ生成自体は継続する
/// fail-closed 方針、`build::build_site` 側の成否判定は変えない）。
fn showcase_css_cache() -> &'static Option<String> {
    static CACHE: OnceLock<Option<String>> = OnceLock::new();
    CACHE.get_or_init(|| {
        showcase::stylesheet()
            .ok()
            .map(|sheet| sheet.as_css().to_string())
    })
}

/// `scope` の `--fandhe-<scope>-*` 変数を CSS 文字列から抽出する。
/// 抽出は正規表現を使わず素の文字列走査で行う（外部クレート追加禁止、
/// REQ-3）。同名変数が複数回出現する場合は最初に見つかった既定値を採用し
/// `BTreeMap` で名前順に整列する（決定性）。
///
/// `scope` に対する所有権判定は単純な前方一致ではなく
/// [`owning_data_scope`] による最長一致で行う。`image` と
/// `image-cropper`、`checkbox` と `checkbox-card`/`checkbox-group`、
/// `toggle` と `toggle-group`/`toggle-tip`、`link` と `link-overlay` の
/// ように scope 名が接頭辞包含関係にあるペアが実在し、単純な前方一致
/// （`name.starts_with("--fandhe-{scope}-")`）では短い方の scope ページ
/// （例: `/themes/image/`）が長い方の scope（`image-cropper`）の変数を
/// 誤って列挙してしまう。
fn collect_css_vars_for_scope(scope: &str) -> Vec<CssVarRow> {
    css_var_index()
        .and_then(|index| index.get(scope))
        .cloned()
        .unwrap_or_default()
}

/// 集約 CSS から scope 別の CSS 変数表をプロセス内で一度だけ導出する。
/// CSS を組み立てられなかった場合は `None`（表を省略する fail-closed）。
fn css_var_index() -> Option<&'static BTreeMap<String, Vec<CssVarRow>>> {
    static INDEX: OnceLock<Option<BTreeMap<String, Vec<CssVarRow>>>> = OnceLock::new();
    INDEX
        .get_or_init(|| showcase_css_cache().as_deref().map(build_css_var_index))
        .as_ref()
}

/// `css` を 1 パス走査し、所有 scope（最長一致）ごとに変数名昇順の行を作る。
/// 同名変数は最初に出現した既定値を採用する。
fn build_css_var_index(css: &str) -> BTreeMap<String, Vec<CssVarRow>> {
    let scopes = known_data_scopes(css);
    let mut found: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    let mut search_from = 0usize;
    while let Some(rel) = css[search_from..].find("var(") {
        let var_start = search_from + rel + "var(".len();
        let rest = &css[var_start..];
        let name_end = rest.find([',', ')']).unwrap_or(rest.len());
        let name = rest[..name_end].trim();
        if let Some(after_name) = rest.as_bytes().get(name_end) {
            if let Some(owner) = owning_data_scope(name, &scopes) {
                let default = if *after_name == b',' {
                    extract_balanced_default(&rest[name_end + 1..])
                } else {
                    String::new()
                };
                found
                    .entry(owner)
                    .or_default()
                    .entry(name.to_string())
                    .or_insert(default);
            }
        }
        // 次の探索は変数名末尾より後ろから再開する（無限ループ防止・
        // ネストした `var(...)` の取りこぼし防止のため `)` までは進めない）。
        search_from = var_start + name_end.max(1);
    }
    found
        .into_iter()
        .map(|(scope, vars)| {
            let rows = vars
                .into_iter()
                .map(|(name, default)| CssVarRow { name, default })
                .collect();
            (scope.to_string(), rows)
        })
        .collect()
}

/// 集約 CSS 中に実在する `data-scope="..."` の値をすべて収集する。
/// `[data-scope="X"][data-part="Y"]` セレクタ（`recipe.rs` が生成）を素の
/// 文字列走査で拾い、[`owning_data_scope`] の候補集合として使う。
fn known_data_scopes(css: &str) -> std::collections::BTreeSet<String> {
    let mut scopes = std::collections::BTreeSet::new();
    let marker = "data-scope=\"";
    let mut search_from = 0usize;
    while let Some(rel) = css[search_from..].find(marker) {
        let start = search_from + rel + marker.len();
        let Some(end_rel) = css[start..].find('"') else {
            break;
        };
        scopes.insert(css[start..start + end_rel].to_string());
        search_from = start + end_rel + 1;
    }
    scopes
}

/// `name`（`--fandhe-*` 変数名）の所有 scope を、`scopes` 中で最も長く
/// 前方一致する（または完全一致する）scope 名として決定する（最長一致）。
///
/// 前方一致・完全一致の双方が候補になり得る場合（`--fandhe-image-cropper-x`
/// は scope `image` にも `image-cropper` にも前方一致する）、最長の scope
/// 名を優先することで、より具体的な scope（`image-cropper`）を所有者とし、
/// 上位互換の短い scope（`image`）への誤帰属を防ぐ。
fn owning_data_scope<'a>(
    name: &str,
    scopes: &'a std::collections::BTreeSet<String>,
) -> Option<&'a str> {
    let rest = name.strip_prefix("--fandhe-")?;
    scopes
        .iter()
        .filter(|scope| {
            let scope = scope.as_str();
            rest == scope
                || (rest.starts_with(scope) && rest.as_bytes().get(scope.len()) == Some(&b'-'))
        })
        .max_by_key(|scope| scope.len())
        .map(String::as_str)
}

/// `var(<name>, ` の直後（既定値の先頭）から、対応する `)` までを括弧の
/// 対応を数えながら切り出す。ネストした `var(...)` を既定値に含む形式
/// （`var(--fandhe-x, var(--fandhe-y))`）に対応する。
fn extract_balanced_default(rest: &str) -> String {
    let mut depth = 1i32;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return rest[..i].trim().to_string();
                }
            }
            _ => {}
        }
    }
    rest.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    #[test]
    fn strip_demo_heading_removes_only_leading_h2_under_first_section() {
        let demo = div(
            vec![("class", "pre-styled-showcase")],
            vec![el(
                "section",
                vec![],
                vec![
                    h2(vec![], vec![text("Button")]),
                    p(vec![], vec![text("desc")]),
                    div(vec![], vec![h2(vec![], vec![text("Nested")])]),
                ],
            )],
        );
        let stripped = strip_demo_heading(demo);
        let html = render(&stripped);
        assert!(!html.contains("<h2>Button</h2>"));
        assert!(html.contains("<h2>Nested</h2>"));
    }

    #[test]
    fn strip_demo_heading_is_noop_without_leading_h2() {
        let demo = div(
            vec![("class", "pre-styled-showcase")],
            vec![el(
                "section",
                vec![],
                vec![p(vec![], vec![text("no heading")])],
            )],
        );
        let before = render(&demo.clone());
        let after = render(&strip_demo_heading(demo));
        assert_eq!(before, after);
    }

    /// `SPEC_TABLES` を構成する各カテゴリ別テーブル間で `path` が重複して
    /// いないこと。`spec_for` は `.find(...)` の first-wins で解決するため、
    /// 重複登録があってもコンパイル・実行時エラーにはならず、後発テーブル側
    /// の（しばしばより充実した）spec が黙って無効化されデッドコード化する。
    /// テーブル内部の重複は各テーブル自身の契約テスト
    /// （例: `component_page_specs_948.rs` の `specs_has_no_duplicate_paths`）
    /// が別途検知するため、本テストはテーブル**間**の重複のみを対象にする。
    #[test]
    fn spec_tables_have_no_cross_table_duplicate_paths() {
        let mut seen: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let mut cross_table_duplicates: Vec<&str> = Vec::new();
        for (table_index, table) in SPEC_TABLES.iter().enumerate() {
            for (path, _) in table.iter() {
                if let Some(first_table_index) = seen.get(path) {
                    if *first_table_index != table_index {
                        cross_table_duplicates.push(path);
                    }
                } else {
                    seen.insert(path, table_index);
                }
            }
        }
        assert!(
            cross_table_duplicates.is_empty(),
            "SPEC_TABLES registers the following path(s) in more than one table \
             (first-wins resolution silently discards the later table's spec): \
             {cross_table_duplicates:?}"
        );
    }

    #[test]
    fn collect_anatomy_parts_orders_by_first_occurrence_and_depth() {
        let demo = el(
            "div",
            vec![("data-scope", "accordion"), ("data-part", "root")],
            vec![
                el(
                    "div",
                    vec![("data-scope", "accordion"), ("data-part", "item")],
                    vec![
                        el(
                            "h3",
                            vec![("data-scope", "accordion"), ("data-part", "item-trigger")],
                            vec![],
                        ),
                        el(
                            "div",
                            vec![("data-scope", "accordion"), ("data-part", "item-content")],
                            vec![],
                        ),
                    ],
                ),
                // 2 個目の item は既出パーツ名なので重複除去される。
                el(
                    "div",
                    vec![("data-scope", "accordion"), ("data-part", "item")],
                    vec![],
                ),
            ],
        );
        let parts = collect_anatomy_parts(&demo, "accordion");
        assert_eq!(
            parts,
            vec![
                AnatomyPart {
                    name: "root".to_string(),
                    depth: 0
                },
                AnatomyPart {
                    name: "item".to_string(),
                    depth: 1
                },
                AnatomyPart {
                    name: "item-trigger".to_string(),
                    depth: 2
                },
                AnatomyPart {
                    name: "item-content".to_string(),
                    depth: 2
                },
            ]
        );
    }

    #[test]
    fn resolve_anatomy_scope_prefers_path_kebab_match() {
        let demo = el(
            "div",
            vec![],
            vec![el(
                "div",
                vec![("data-scope", "radio-group"), ("data-part", "root")],
                vec![],
            )],
        );
        assert_eq!(
            resolve_anatomy_scope("/themes/radio-group/", &demo),
            Some("radio-group".to_string())
        );
    }

    #[test]
    fn resolve_anatomy_scope_falls_back_to_outermost_scope() {
        let demo = el(
            "div",
            vec![],
            vec![el(
                "div",
                vec![("data-scope", "card"), ("data-part", "root")],
                vec![el(
                    "div",
                    vec![("data-scope", "button"), ("data-part", "root")],
                    vec![],
                )],
            )],
        );
        assert_eq!(
            resolve_anatomy_scope("/themes/does-not-exist/", &demo),
            Some("card".to_string())
        );
    }

    #[test]
    fn resolve_anatomy_scope_none_without_any_data_scope() {
        let demo = el("div", vec![], vec![p(vec![], vec![text("plain")])]);
        assert_eq!(resolve_anatomy_scope("/themes/plain/", &demo), None);
    }

    #[test]
    fn collect_data_attrs_from_tree_collects_observed_values_deterministically() {
        let demo = el(
            "div",
            vec![],
            vec![
                el(
                    "div",
                    vec![
                        ("data-scope", "accordion"),
                        ("data-part", "item-trigger"),
                        ("data-state", "open"),
                    ],
                    vec![],
                ),
                el(
                    "div",
                    vec![
                        ("data-scope", "accordion"),
                        ("data-part", "item-trigger"),
                        ("data-state", "closed"),
                    ],
                    vec![],
                ),
            ],
        );
        let rows = collect_data_attrs_from_tree(&demo, "accordion");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].part, "item-trigger");
        assert_eq!(rows[0].attr, "data-state");
        assert_eq!(rows[0].values, vec!["closed", "open"]);
    }

    #[test]
    fn css_var_index_uses_longest_scope_first_default_and_sorted_names() {
        let css = r#"[data-scope="image"]{} [data-scope="image-cropper"]{}
            a{x:var(--fandhe-image-z, 1px)} b{x:var(--fandhe-image-a)}
            c{x:var(--fandhe-image-cropper-k, 2px)} d{x:var(--fandhe-image-z, 9px)}
            e{x:var(--fandhe-image"#;
        let index = build_css_var_index(css);
        let image: Vec<_> = index["image"]
            .iter()
            .map(|r| (r.name.as_str(), r.default.as_str()))
            .collect();
        assert_eq!(
            image,
            vec![("--fandhe-image-a", ""), ("--fandhe-image-z", "1px")]
        );
        assert_eq!(index["image-cropper"].len(), 1);
        assert_eq!(index["image-cropper"][0].name, "--fandhe-image-cropper-k");
    }

    #[test]
    fn extract_balanced_default_handles_nested_var() {
        let rest = "var(--fandhe-space-4)) rest";
        assert_eq!(extract_balanced_default(rest), "var(--fandhe-space-4)");
    }
}
