//! `fandhe-frontend-pre-styled-ui`: pre-styled UI コンポーネント層（外部依存は
//! `fandhe-frontend-headless-ui` のみ）。
//!
//! chakra-ui 相当の pre-styled（既定スタイル付き）UI コンポーネント層を提供する。
//! `fandhe-frontend-headless-ui`（anatomy・`data-*`・WAI-ARIA）の上に
//! テーマトークン・variant API・静的 CSS 生成を重ね、styled 部品を実装する 2 層構造の
//! 上層を担う。
//!
//! # 本クレートの不変条件（REQ-1・REQ-2・REQ-5、`.claude/rules/coding-rust.md`）
//!
//! 1. コンポーネントは [`fandhe_frontend_headless_ui`] 経由で
//!    `fandhe_frontend_core::Node` を返す通常の Rust 関数として実装する
//!    （REQ-5、マクロ DSL は採用しない）。
//! 2. 出力は `fandhe_frontend_core::render` の既定エスケープを必ず経由する。
//!    **`raw_html()` の使用は [`stylesheet::StyleSheet::style_element`] 内の
//!    レビュー済み 1 箇所（`#[expect(clippy::disallowed_methods, reason =
//!    "ESCAPE-REVIEWED: ...")]` 付き）に限定する**。
//!    [`StyleSheet`] は検証済み CSS のみを保持する型であり、任意文字列からの
//!    直接構築経路を公開しないため、新たなエスケープ迂回経路を作らない
//!    （詳細は [`stylesheet`] モジュール doc 参照）。
//! 3. **`unsafe` コード禁止**: `#![forbid(unsafe_code)]` によりクレート全体で
//!    機械的に禁止する（`crates/core/tests/unsafe_boundary.rs` が workspace
//!    member を自動発見して強制する）。
//! 4. **外部依存は `fandhe-frontend-headless-ui`（path）のみ**:
//!    `pre-styled-ui/Cargo.toml` の `[dependencies]` にサードパーティクレートを
//!    追加しない。`fandhe-frontend-core` への直接依存は headless-ui 経由で
//!    間接的に得る（dev-dependency としてのみ利用、後述）。styled 部品の
//!    `Node` 型参照は `fandhe_frontend_headless_ui::fandhe_frontend_core::Node`
//!    （headless-ui が再エクスポートする core）経由で得る。
//!    **唯一の例外は Cargo feature `motion`（既定 off）**:
//!    有効化時のみ `fandhe-animation`（optional 依存）が依存グラフに加わる。
//!    詳細は下記「Cargo feature `motion`」節を参照。
//! 5. **フォーカスリングは [`recipe::focus_ring_declarations`] 経由**:
//!    各 styled 部品がキーボードフォーカスリング
//!    （`:focus-visible`/`:focus-within`/hidden-input パターン）を独自の
//!    `outline`/`box-shadow` 手書き宣言で表現しない。`outline` +
//!    `outline-offset` の 2 宣言・トークン参照（太さ/オフセット/色は
//!    `--fandhe-focus-ring-*`）に統一する規約の詳細・`size` バリアントの
//!    命名/既定/保有判定基準は
//!    `docs/design/pre-styled-ui-focus-ring-and-size-conventions.md` を参照
//!    （最初の適用は [`radio_group`]）。
//!
//! # Cargo feature `motion`（イシュー #2416、既定 off）
//!
//! アニメーション拡張（spring 近似 `linear()` プリセット・共通
//! `@keyframes`・stagger・scroll-driven）を、**無効時は crate サイズ・ビルド時間・
//! [`theme::Theme::to_css`] の処理量・CSS 出力サイズのいずれも増やさない**
//! 形で受け入れるための Cargo feature（`docs/design/motion-reference-adoption-policy.md`
//! §7「ゼロコスト方針」の実装）。
//!
//! - **gating の範囲は同文書 §7 を正とする**: `motion` が除外するのは
//!   「C 群のみに分類され実装対象と定められた拡張出力」（spring
//!   `linear()` プリセット等）。**presence は §7 が「既定出力に
//!   無条件で含む」と明示しており feature 配下には置かない**。
//!   `@keyframes`/scroll-driven は同文書 §4 各行の採用方針に従う。
//!   feature 配下の API:
//!   stagger（[`recipe::STAGGER_INDEX_VAR`]・
//!   [`recipe::stagger_delay_declaration`]・[`recipe::stagger_index_style`]・
//!   [`recipe::SlotRecipe::stagger_delay`]、
//!   `crates/pre-styled-ui/tests/motion_stagger_css.rs`）・
//!   scroll-driven reveal（[`recipe::SlotRecipe::scroll_reveal`]、
//!   `crates/pre-styled-ui/tests/motion_scroll_reveal_css.rs`）・
//!   scroll-linked parallax / sticky progress
//!   （[`recipe::SlotRecipe::parallax`]・[`recipe::ParallaxSpeed`]・
//!   [`recipe::SlotRecipe::sticky_progress`]、
//!   `crates/pre-styled-ui/tests/motion_parallax_css.rs`・
//!   `crates/pre-styled-ui/tests/motion_sticky_progress_css.rs`。
//!   非対応ブラウザ向けフォールバックは
//!   `fandhe-frontend-animation`/`fandhe-frontend-wasm-full` の
//!   `scroll_driver` モジュール〔`--fandhe-motion-scroll-progress` custom
//!   property〕を参照する）・
//!   spring 近似 easing プリセット
//!   （[`theme::Theme::push_spring_easing`]・
//!   [`theme::SPRING_EASING_LINEAR`]/[`theme::SPRING_DURATION_MS`]/
//!   [`theme::SPRING_SAMPLE_COUNT`]、
//!   `crates/pre-styled-ui/tests/motion_spring_css.rs`）。
//! - **[`theme::Theme::to_css`] 本体・`write_reduced_motion_block` の不変
//!   条件**: 走査ループへ `cfg!(feature = "motion")` 等の実行時分岐を
//!   追加しない。opt-in API（spring イージング等）は `#[cfg(feature =
//!   "motion")] impl Theme { ... }` の**別 impl ブロック**として追加し、
//!   feature off ではメソッド自体が存在しない形にする。
//! - **spring プリセットは実行時サンプリングしない**: `fandhe-animation`
//!   でテスト時に一致検証する `&'static str` 手書き固定値として実装する
//!   （`build.rs` は本クレートに導入しない、`docs/policy/dependency-graph-policy.md`
//!   §6 参照）。
//! - **無効時ゼロコストの契約テストは
//!   [`tests/motion_zero_cost.rs`](https://github.com/Fandhe-AI/fandhe-frontend/blob/main/crates/pre-styled-ui/tests/motion_zero_cost.rs)
//!   が固定する**（既定出力の golden 一致・`cargo tree` による依存グラフ
//!   非出現/出現の双方向確認・`to_css` ソース走査による分岐不在確認）。
//! - [`motion`] — 共通 `@keyframes` ライブラリ（opt-in、
//!   単一ファイル `src/motion.rs`。`src/motion/` ディレクトリは
//!   `crates/docs-site/tests/wrap_state.rs` の `NESTED_MODULE_DIRS` 制約に
//!   反するため採らない。同テストの `NON_PAGE_TOP_LEVEL` に `"motion"` を登録している）。`docs-site` が `motion` feature を有効化する
//!   ため、`structure.toml` の `directories.pre-styled-ui.depends_on` に
//!   `"animation"` を、`directories.animation.allowed_dependents` に
//!   `"pre-styled-ui"` を宣言している（別の利用者が有効化する場合も同じ宣言が要る）。
//! - 利用者向けの有効化手順・消費者別方針は
//!   `docs/guides/pre-styled-ui-motion-feature.md` を参照。
//!
//! # 実装済み API
//!
//! 各部品の契約（variant 軸・anatomy・属性）は各モジュール rustdoc を正とする。
//! 以下は役割と、軸の提供有無の判断のうち利用者が前提にすべきものだけを挙げる。
//!
//! - [`theme`] — テーマトークン・ダークモード基盤。角丸（`radii`）・影（`shadows`）・
//!   重なり順（`z-indices`）・`size` variant 軸に対応する `sizes`（`control-height`/
//!   `control-padding-x`/`control-font-size`）・レスポンシブブレークポイント
//!   （`breakpoints`。4 段、参照専用。
//!   [`recipe::SlotRecipe::breakpoint`] の `@media` 閾値には影響しない）の
//!   トークングループを持つ。
//! - [`css`] — CSS 宣言の低レベル表現・検証・シリアライズ。
//! - [`recipe`] — slot recipe 本体・
//!   [`recipe::SlotRecipe`]・[`recipe::VariantValue`]。標準
//!   `colorPalette` 軸（[`recipe::ColorPalette`]、`Neutral` を含む）と
//!   `size` 軸（[`recipe::Size`]、5 段 `Xs`〜`Xl`。既存部品の登録段・
//!   golden CSS はバイト不変、判断記録は
//!   `docs/design/pre-styled-ui-size-and-color-palette-axes.md`）を持つ。
//!   `@media (min-width: ...)` を伴う breakpoint 条件
//!   （[`recipe::Breakpoint`]・[`recipe::SlotRecipe::breakpoint`]）は
//!   states の後・hover ブロックの前に出力する（判断記録は
//!   `docs/design/pre-styled-ui-scale-tokens.md` §3.6）。
//!   compoundVariants 相当（複数 variant 軸の組み合わせ条件スタイル）は
//!   [`recipe::SlotRecipe::compound_variant`]・[`recipe::VariantCondition`]・
//!   [`recipe::when`]。疑似要素（`::before`/`::after`）は
//!   [`recipe::SlotRecipe::pseudo_element`]・[`recipe::PseudoElement`]。
//! - 状態機械を要しない単純 styled 部品（colorPalette 軸・radii/shadow トークン参照を持つ）:
//!   - [`button`](mod@button): [`button::button`]（単一 recipe、`<button type="button">`。
//!     `loading` 時は [`spinner`](mod@spinner) を子ノード先頭へ埋め込む。`palette`
//!     variant で色を切り替える）。CloseButton/IconButton は独立部品とせず、
//!     本 recipe の非公開 icon-only 修飾 variant として
//!     [`button::icon_button`]/[`button::close_button`] を提供する
//!     （`button.rs` モジュール doc 参照）。
//!   - [`badge`](mod@badge): [`badge::badge`]（単一 recipe、`<span>`。`palette` variant
//!     を持つ）。
//!   - [`spinner`](mod@spinner): [`spinner::spinner`]（単一 recipe、
//!     `<span role="status">`。`palette` variant を持つ）。
//!   - [`alert`](mod@alert): [`alert::root`] ほかパーツ関数群（slot recipe、
//!     root/indicator/content/title/description の 5 パーツ、`role="alert"`。
//!     `status`（[`alert::AlertStatus`]、内部で 6 役割の `--fandhe-palette-*`
//!     へ束ねる）/`variant`（[`alert::AlertVariant`]）/`size`
//!     （[`recipe::Size`]）の 3 軸を持つ）。
//!   - [`callout`](mod@callout): [`callout::root`] ほかパーツ関数群（slot
//!     recipe、root/icon/text の 3 パーツ）。本文フロー中に置く補足情報の
//!     ための静的部品であり、`alert` と異なり live region ではないため
//!     `role` を一切付与しない（`callout.rs` モジュール doc 参照）。
//!   - [`card`](mod@card): [`card::root`] ほかパーツ関数群（slot recipe、
//!     root/header/body/footer/title/description の 6 パーツ、装飾的コンテナ、
//!     role 付与なし。中立コンテナのため colorPalette 軸は付与しない。
//!     `variant`（[`card::CardVariant`]）/`size`（[`recipe::Size`]）の
//!     2 軸を [`card::CardProps`] へ束ねる）。
//!   - [`skeleton`](mod@skeleton): [`skeleton::skeleton`]（単一 recipe、`<div>`。
//!     ローディングプレースホルダー。`text`/`circle`/`rect` の `variant` と
//!     `pulse`/`shine`/`none` の `animation`（第 2 軸）を持ち、
//!     常時 `aria-hidden="true"`、`prefers-reduced-motion: reduce` でのアニメーション
//!     停止 CSS を持つ。装飾的占位要素のため card と同じ判断で colorPalette 軸を付与しない）。
//!   - [`separator`](mod@separator): [`separator::separator`]（単一 recipe、`<hr>`。
//!     中立的な罫線のため colorPalette 軸を付与しない。`orientation`（horizontal/vertical）・
//!     `variant`（solid/dashed/dotted）の 2 軸を持ち、`role="separator"`・
//!     `aria-orientation`・`data-orientation` を常時出力する。罫線の太さは
//!     `--fandhe-separator-thickness`（既定 `1px`）の上書きで変更する。
//!     [`separator::group_with`] + [`separator::SeparatorLabelPosition`]
//!     でラベル位置を `center`（既定）/`start` から opt-in で選べる）。
//!   - [`visually_hidden`](mod@visually_hidden): [`visually_hidden::root`]（単一
//!     recipe、`<span>`。variant 軸を持たず clip 手法の CSS のみを持つ。
//!     `aria-hidden` を一切出力しない）。
//!   - [`skip_nav`](mod@skip_nav): [`skip_nav::link`]/[`skip_nav::content`]
//!     （2 slot recipe、`<a>`/`<div>`。`link` は [`visually_hidden`](mod@visually_hidden) の
//!     clip 手法を base に持ち、[`recipe::StateCondition::FocusVisible`] で
//!     キーボードフォーカス時のみ視覚的に復元する）。
//!   - [`highlight`](mod@highlight): [`highlight::highlight`]（単一 recipe、
//!     `<span>` + `<mark>`。一致語句を正規表現を使わない決定的な部分文字列検索
//!     （ReDoS 非該当）で分割する。装飾的な強調表示のため colorPalette/size 軸は付与しない）。
//!
//!   いずれも variant/size/status は Rust enum（[`recipe::VariantValue`] 実装）
//!   として型安全に表現し、クラス名文字列を動的合成しない
//!   （[`recipe::SlotRecipe::variant_classes`] が決定的に生成する）。
//!   呼び出し側 `attrs` に含まれる `class` は `class_attr`（内部専用モジュール）
//!   が除去してから recipe 生成クラスと合成し、`class` 属性が常に単一になる
//!   ことを保証する。
//! - [`charts`](mod@charts): charts 基盤（座標スケーリング・SVG ノード木生成・
//!   `ChartData` モデル）。[`charts::data::ChartData`]/
//!   [`charts::scale::LinearScale`]/[`charts::svg`] で構成し、
//!   `docs/policy/intentional-non-adoption.md` §7 の chakra-ui charts 保留
//!   （recharts 依存のため）を、外部依存ゼロの SVG ノード木生成で置き換える
//!   （`docs/design/charts-foundation-design.md` 参照）。系列設定
//!   （`label`/`color`/`icon`、shadcn/ui `ChartConfig` 相当）は
//!   [`charts::data::Series::with_label`]/`with_color`/`with_icon`
//!   が提供し、[`charts::data::ChartData::series_color_var`] を経由して
//!   凡例・line/area/bar/radar の全消費者が同じ色を共有する。
//! - [`pie_chart`](mod@pie_chart) / [`donut_chart`](mod@donut_chart):
//!   [`charts::pie`] の円弧ジオメトリを用いた円グラフ・ドーナツ
//!   グラフ。系列 1 本専用（多系列は fail-closed で拒否）、`size` variant
//!   のみ（`color-palette` 軸は非提供、セグメント配色は
//!   [`charts::series_color_var`] の循環で決まるため）。
//! - [`radial_chart`](mod@radial_chart)（shadcn/ui Charts Radial 相当）: 同じく
//!   [`charts::pie`] の環状セクタジオメトリ（角丸端は
//!   [`charts::pie::annulus_sector_rounded_path`]）を用いた同心リング型
//!   グラフ。複数系列を積み上げ表示できる点が [`pie_chart`](mod@pie_chart)/
//!   [`donut_chart`](mod@donut_chart) と異なる（`size` variant のみ提供）。
//!
//! headless 状態機械を持つ複合部品の styled ラッパー（薄い委譲層。軸の提供基準は
//! 下記「複合部品の variant 統一方針」節。詳細は各モジュール rustdoc）:
//!
//! - [`dialog`](mod@dialog) / [`tabs`](mod@tabs) / [`accordion`](mod@accordion) / [`menu`](mod@menu) /
//!   [`select`](mod@select) / [`popover`](mod@popover) / [`tooltip`](mod@tooltip): 設計方針は
//!   下記「headless ラッパーの設計」節。examples・利用ガイドは別イシュー（#552）のスコープ。
//! - [`switch`](mod@switch): `data-state` 語彙は `"checked"/"unchecked"`（open/closed ではない）。
//!   `hidden-input` の視覚的非表示化は [`crate::select`] の `hidden-select` と同じ
//!   visually-hidden パターンを再利用する（[`switch`](mod@switch) rustdoc 参照）。
//! - [`radio_group`](mod@radio_group): `item-hidden-input` の visually-hidden 化は
//!   [`select`](mod@select) の `hidden-select` と同じ責務分担、フォーカスリングは
//!   [`recipe::StateCondition::FocusWithin`] を使う（モジュール rustdoc 参照）。
//! - [`avatar`](mod@avatar): `size`/`shape` の 2 軸 variant を持つ最初のラッパー。
//! - [`switch`](mod@switch)/[`radio_group`](mod@radio_group) の `size`/`color-palette` variant、
//!   [`tabs`](mod@tabs)/[`accordion`](mod@accordion)/[`dialog`](mod@dialog)/[`menu`](mod@menu)/
//!   [`select`](mod@select) の `size` variant（tabs のみ `color-palette` も）:
//!   下記「複合部品の variant 統一方針」節を参照。
//! - [`number_input`](mod@number_input): `size` variant のみを持つ。フォーム入力部品のため
//!   `color-palette` 軸は提供しない（詳細は [`number_input`](mod@number_input) rustdoc 参照）。
//! - [`pin_input`](mod@pin_input): `size` variant のみを持つ。[`number_input`](mod@number_input)
//!   と同型の判断で `color-palette` 軸は提供しない（詳細は [`pin_input`](mod@pin_input) rustdoc
//!   参照）。
//! - [`tags_input`](mod@tags_input): `size` variant のみを持つ。
//!   [`pin_input`](mod@pin_input)/[`number_input`](mod@number_input) と同型の
//!   判断で `color-palette` 軸は提供しない（詳細は [`tags_input`](mod@tags_input) rustdoc
//!   参照）。
//! - [`segment_group`](mod@segment_group): segmented control。`size` variant のみ。
//!   状態機械は [`radio_group`](mod@radio_group) へ全委譲し、indicator の位置表現・
//!   visually-hidden 化・フォーカスリングの設計は [`segment_group`](mod@segment_group) rustdoc 参照。
//! - [`listbox`](mod@listbox): Listbox/MultiListbox、常時展開のリスト選択。`size` variant のみ。
//!   [`select`](mod@select)（ポップアップ型、trigger/positioner を持つ）との責務境界・
//!   `content` 自身が DOM フォーカスを受ける設計は [`listbox`](mod@listbox) rustdoc 参照。
//! - [`checkbox`](mod@checkbox): `size`/`color-palette` variant・`data-focus-visible`
//!   フォーカスリングは [`switch`](mod@switch) と同型。`indicator` の `hidden` 属性意味論を
//!   CSS が壊さない設計（`display` 宣言を置かない）は [`checkbox`](mod@checkbox) rustdoc 参照。
//! - [`password_input`](mod@password_input): `data-state` 語彙は `"visible"/"hidden"`（表示切替）。
//!   実フォーカスを受ける `input` が `control` の子孫であるため hidden-input パターンではなく
//!   `:focus-within`（[`recipe::StateCondition::FocusWithin`]）でフォーカスリングを伝播する
//!   （[`password_input`](mod@password_input) rustdoc 参照）。パスワード値は一切扱わない
//!   （`value` を出力する API を持たない、headless 層のセキュリティ不変条件
//!   をそのまま継承）。
//! - 状態機械を持たない静的フォーム部品 3 種:
//!   [`input`](mod@input) / [`textarea`](mod@textarea) / [`native_select`](mod@native_select)。ブラウザ
//!   ネイティブ挙動をそのまま尊重し、アクセシビリティ配線（`id`・ネイティブ
//!   `disabled`/`required`/`readonly`・`aria-invalid`・`aria-describedby`・
//!   `data-*`）は `fandhe_frontend_headless_ui::field` へ全面委譲
//!   する。`variant`（`Outline`/`Subtle`/`Flushed`、NativeSelect のみ
//!   `Flushed` の代わりに `Plain`）と `size` の 2 軸を持つが、`color-palette`
//!   軸は提供しない（「複合部品の variant 統一方針」§3 参照。フォーム入力は
//!   選択・チェック状態を示す部品ではないため）。recipe scope は独自の scope
//!   を新設せず `"field"` を共有する設計判断は [`input`](mod@input) rustdoc 参照。
//!   [`input`](mod@input) のみ opt-in の `shape`（`Pill`/`Circle`）軸も持つ。
//! - [`rating_group`](mod@rating_group): 星形 indicator は SVG/icon font/画像 URL を一切
//!   参照しない `clip-path` によるインライン表現（外部リソース非参照）。
//!   `size`（Xs〜Xl、星の寸法）/`color-palette`（点灯時の塗り色）の 2 軸 variant を持つ
//!   （[`rating_group`](mod@rating_group) rustdoc 参照）。
//! - [`toggle`](mod@toggle) / [`toggle_group`](mod@toggle_group): 実フォーカスをネイティブ
//!   `<button>` 自身が受けるため（Switch/RadioGroup の hidden-input パターン
//!   非該当）、フォーカスリングは `data-focus-visible` 配線ではなく
//!   [`recipe::StateCondition::FocusVisible`] で足りる。`size`/
//!   `color-palette` variant を持つ（`toggle_group` は root のみへ
//!   クラスを付与する複合部品の統一方針に従う。[`toggle`](mod@toggle) rustdoc 参照）。
//! - [`tree_view`](mod@tree_view): 階層構造の展開・折りたたみ・選択。`size`（5 段、既定 `Md`）を
//!   [`tree_view::root`] へのみクラス付与する（[`accordion`](mod@accordion) と同型）。
//!   専用の `color-palette` 軸は提供しない（[`tree_view`](mod@tree_view) rustdoc
//!   「`size` variant」節参照）。branch のインデントは CSS custom property
//!   （`--fandhe-tree-view-indent`）で表現し、DOM ネストにより深さ分が自然に
//!   累積する（`size` では上書きしない）。
//! - [`breadcrumb`](mod@breadcrumb): 状態機械を持たない静的意味論ナビ
//!   （`docs/api/headless-ui-api.md` §4b の追加候補）。`size`/[`breadcrumb::BreadcrumbVariant`]
//!   （`link` の下線表示切り替え）の 2 軸 variant を root のみへ付与し、`link` への
//!   伝搬は root スコープ CSS custom property の継承で行う（[`switch`](mod@switch)
//!   と同型のパターン、[`breadcrumb`](mod@breadcrumb) rustdoc 参照）。
//! - [`hover_card`](mod@hover_card): hover/focus で開閉するオーバーレイ。構造上
//!   最も近い先行例は [`tooltip`](mod@tooltip) であり、`content` の開閉連動・
//!   `--fandhe-reference-width` 非消費・focus-visible リングの各方針を
//!   継承する（[`hover_card`](mod@hover_card) rustdoc 参照）。
//! - [`checkbox_card`](mod@checkbox_card)/[`radio_card`](mod@radio_card): カード型選択 UI。
//!   ark-ui には対応する headless anatomy が存在しないため、headless-ui は変更せず
//!   pre-styled 層で新規 anatomy `data-scope="checkbox-card"`/`"radio-card"` を定義する
//!   [`crate::card`] 型の構成。状態機械は headless の
//!   [`fandhe_frontend_headless_ui::checkbox::Checkbox`]/
//!   [`fandhe_frontend_headless_ui::radio_group::RadioGroup`] をそのまま
//!   再利用し、新規状態機械は作らない。
//! - [`steps`](mod@steps): [`fandhe_frontend_headless_ui::steps`] が自由関数を持たない
//!   （全パーツが `Steps` の inherent メソッド）ため、本モジュールの全パーツ関数が
//!   `state: &Steps` を受け取る点が他コンポーネントと異なる（[`steps`](mod@steps) rustdoc 参照）。
//!   `size`/`color-palette` variant を持つ。`trigger`/`prev-trigger`/`next-trigger` は
//!   ネイティブ `<button>` が実フォーカスを受けるため
//!   [`recipe::StateCondition::FocusVisible`] で足りる（`toggle`/`toggle_group` と同型）。
//! - [`carousel`](mod@carousel): `size` variant のみを持ち（`item-group` の縦横
//!   transform 切替は `data-orientation` 属性条件、[`segment_group`](mod@segment_group) と
//!   同型）、`color-palette` 軸は提供しない（選択・チェック状態を示す部品
//!   ではないため）。`--fandhe-carousel-index` CSS カスタムプロパティによる
//!   決定的なスライド位置表現・autoplay スコープ外は [`carousel`](mod@carousel) rustdoc 参照。
//! - [`drawer`](mod@drawer): dialog の変種。WAI-ARIA 上は同じ Dialog パターンのため、
//!   開閉状態機械は [`dialog`](mod@dialog) を再利用する headless 層の設計を引き継ぎ、
//!   本モジュールも新規状態機械を持たない。`size` variant のみを持ち `color-palette` 軸は
//!   提供しない（[`number_input`](mod@number_input) 等と同型の判断）。placement
//!   （`start`/`end`/`top`/`bottom`）は variant ではなく headless 層が出力する
//!   `data-placement` に連動する CSS で表現する（[`drawer`](mod@drawer) rustdoc 参照）。
//! - [`toast`](mod@toast): `placement`（`group` slot）/`status`（`root` slot、
//!   [`alert`](mod@alert) と同じ配色マッピング）の 2 軸 variant を持つが、各軸が別 slot へ
//!   付与されるため [`recipe::SlotRecipe::variant_class`]（単一軸専用 API）を
//!   スロットごとに個別に呼ぶ（[`toast`](mod@toast) rustdoc 参照）。
//! - [`progress`](mod@progress): linear + circular 対応。headless の値状態機械
//!   [`fandhe_frontend_headless_ui::progress::Progress`] の inherent メソッド
//!   （linear の Track/Range、circular の Circle/CircleTrack/CircleRange）へ CSS のみを
//!   追加する薄い委譲層で、新規状態機械は持たない。`size`/`variant`
//!   （`ProgressVariant`）/`color-palette` の 3 軸を持つ（`Progress` 型はあえて
//!   再エクスポートせず、styled [`root`](progress::root) と `--fandhe-progress-percent` を
//!   付与する styled [`range`](progress::range) のみを提供する。
//!   [`dialog`](mod@dialog)/[`switch`](mod@switch) と同型の判断。
//!   [`progress`](mod@progress) rustdoc 参照）。
//! - [`link`](mod@link)（`variant` の下線表示切り替え + `aria-current="page"`
//!   状態装飾 + colorPalette/hover/focus-visible/transition）・[`link_overlay`](mod@link_overlay)（`::before` 疑似要素の
//!   代わりに `overlay` 自身を `position: absolute; inset: 0;` で展開する
//!   カード全面クリック化。詳細は headless 層 rustdoc 参照）・
//!   [`nav_list`](mod@nav_list)（`docs/design/docs-site-styled-ui-adoption.md`
//!   §3.1 が指摘した `menu` ロール誤転用を解消する文書ナビ専用部品。`role`
//!   を一切付与しない）。`fandhe-frontend-docs-site` は本クレートの styled
//!   `root`/`stylesheet` ではなく headless 再エクスポート
//!   （[`nav_list::heading`]/[`nav_list::list`]/[`nav_list::item`]/
//!   [`nav_list::link`]）のみを使い、`site/assets/site.css` の自己完結
//!   不変条件（§3.4）を維持したまま §3.1/§3.2 の意味論不整合を解消する
//!   （[`nav_list`](mod@nav_list) rustdoc 参照）。
//! - 状態機械を要しない単純 styled 部品 3 種: [`tag`](mod@tag)
//!   （`variant`（`Surface` を含む）/`size`/`color-palette` の 3 軸。root/label/close-trigger の
//!   3 パーツで、close-trigger は状態機械を持たず `data-action` 属性の出力のみを担い、
//!   hover/フォーカスリング/transition を持つ。
//!   [`crate::badge`](mod@crate::badge) と同型の判断） /
//!   [`kbd`](mod@kbd)（同じ 3 軸の単一 slot） /
//!   [`code`](mod@code)（インライン `<code>`。同じ 3 軸の単一 slot。chakra-ui の
//!   CodeBlock は対象外確定済み）。詳細は各モジュール rustdoc 参照。
//! - [`action_bar`](mod@action_bar): 複数選択時に画面下部中央へ固定表示する操作バー。
//!   `size`/`color-palette` 軸は持たず、`positioner` の `position: fixed; bottom: ...; left: 50%;
//!   transform: translateX(-50%)` による画面下部固定配置と `data-state`
//!   連動の見た目切り替えのみを提供する（[`action_bar`](mod@action_bar) rustdoc 参照）。
//! - 状態機械を持たない静的表示部品 2 種: [`image`](mod@image)
//!   （`<img>` の `fit`（`object-fit`）/`aspect-ratio` の 2 軸 variant。
//!   [`fandhe_frontend_headless_ui::avatar`] の `ImageStatus` 状態機械とは独立）/
//!   [`icon`](mod@icon)（`<svg>` の `size` variant のみ。`color: currentColor` 継承のため
//!   `color-palette` 軸は提供しない。SVG 本体は呼び出し側がノード木 API で構築する）。
//!   いずれも中立的な表示部品のため `color-palette` 軸を持たない（[`card`](mod@card) と同型の判断）。
//! - 状態機械を要しない静的部品 2 種:
//!   [`status`](mod@status)（root/indicator の 2 パーツ、`size`/
//!   `color-palette` の 2 軸。ラベルテキスト自体が状態を
//!   伝えるため `role`/live region は付与しない）・[`empty_state`](mod@empty_state)
//!   （root/content/indicator/title/description/actions の
//!   6 パーツ、[`crate::card`] と同型の中立コンテナで `color-palette` 軸は
//!   提供しない。root の `variant`（`Plain`/`Outline`/`Subtle`）と
//!   `indicator` の `variant`（[`empty_state::indicator_with`]、`Plain`/`Boxed`）は
//!   shadcn/ui `Empty` 突合で純追加した）。
//! - タイポグラフィ静的部品 6 種: [`heading`](mod@heading)
//!   （[`heading::heading`]、`h1`〜`h6` のタグ選択 + `size` variant）・
//!   [`text`](mod@text)（[`text::text`]、`<p>`、`size` variant）・[`em`](mod@em)
//!   （[`em::em`]、`<em>`、variant なし）・[`mark`](mod@mark)（[`mark::mark`]、
//!   `<mark>`、`variant`/`color-palette` の 2 軸）・[`blockquote`](mod@blockquote)
//!   （[`blockquote::root`] ほかパーツ関数群、root/content/caption の 3
//!   パーツ、`variant`/`color-palette`）・[`list`](mod@list)（[`list::root`] ほか
//!   パーツ関数群、root/item/indicator の 3 パーツ、`ListType` によるタグ
//!   選択 + `variant`）。いずれも headless 状態機械を要しない静的部品
//!   （badge/skeleton と同型）。記事全体へのカスケードスタイル（chakra-ui の
//!   `Prose` 相当）は本クレートへ導入せず、`fandhe-frontend-docs-site` の
//!   `site/assets/site.css`（`.docs-content` 規則）が担う（役割分担
//!   の詳細は [`text`](mod@text) rustdoc 参照）。
//! - タイポグラフィ静的部品 2 種: [`quote`](mod@quote)
//!   （[`quote::quote`]、`<q>`、variant なし。短いインライン引用で
//!   [`blockquote`](mod@blockquote) のブロック引用とは役割が異なる。ブラウザ既定の
//!   引用符生成コンテンツは上書きしない）・[`strong`](mod@strong)（[`strong::strong`]、
//!   `<strong>`、variant なし。重要性の強調で [`em`](mod@em)（文法的な強勢）
//!   とは役割が異なり `font-weight: bold` で区別する）。いずれも上記 6 種と
//!   同じ「variant 軸を持たない slot recipe」パターン（[`em`](mod@em) と同型）。
//! - 状態機械を持たない静的表示部品 2 種:
//!   [`table`](mod@table)（`table`/`thead`/`tbody`/`tfoot`/`tr`/`th`/`td`/
//!   `caption`/`div`（`scroll-area`）の 9 パーツ。`variant`（`Line`/`Outline`）・
//!   `size`（Xs〜Xl）・`striped`・`sticky_header` の 4 軸。striped は
//!   [`recipe::StateCondition::NthChildEven`] で表現する）/
//!   [`data_list`](mod@data_list)（`dl`/`item`/`dt`/`dd` の 4 パーツ。
//!   `orientation`（`Vertical`/`Horizontal`）の 1 軸のみ）。
//!   いずれも [`card`](mod@card) と同型（headless-ui 側に対応する anatomy を持たず
//!   本クレートで新規 anatomy を定義する静的部品、状態機械不要）。詳細は
//!   各モジュール rustdoc 参照。
//! - 状態機械不要の静的部品 2 種: [`stat`](mod@stat)（
//!   `<dl>`/`<dt>`/`<dd>` を使う数値指標表示。`size` variant のみを持ち、
//!   [`card`](mod@card) と同型の判断で `color-palette` 軸は提供しない。
//!   増減インジケーターは [`rating_group`](mod@rating_group) の星形と同型に `clip-path`
//!   による三角形のインライン表現）/[`timeline`](mod@timeline)（`<ol>`/
//!   `<li>` を使う時系列一覧。`variant`/`size`/`color-palette` の 3 軸を
//!   root のみへ付与し `indicator`/`separator` へは CSS custom property の
//!   継承で伝搬する。`showLastSeparator` 相当は recipe 側で自動制御せず
//!   呼び出し側が最終 item へ `separator` パーツを含めないことで表現する
//!   契約）。いずれも ark-ui に対応する headless anatomy が存在しないため、
//!   [`checkbox_card`](mod@checkbox_card)/[`radio_card`](mod@radio_card) と同型の判断で
//!   headless-ui は変更せず pre-styled-ui 層のみで新規 anatomy を定義する。
//! - [`splitter`](mod@splitter)（`docs/policy/intentional-non-adoption.md` §7・
//!   `docs/design/component-coverage-map.md` の保留を解除した部品）:
//!   動的値は `panel` の `--fandhe-splitter-size`（flex-basis 経由）の 1 点のみ、
//!   `size` variant のみを root へ持ち（`resize-trigger` の厚みへ継承）、
//!   `color-palette` はセパレータの強調色にのみ使う。`resize-trigger` は
//!   ネイティブ `<div tabindex>` が実フォーカスを受けるため
//!   [`recipe::StateCondition::FocusVisible`] で足りる（`slider`/`toggle` と同型。
//!   [`splitter`](mod@splitter) rustdoc 参照）。
//! - [`json_tree_view`](mod@json_tree_view): JSON 風データ構造 [`json_tree_view::JsonValue`]
//!   のツリー表示。[`tree_view`](mod@tree_view) の派生であり、構造部は tree_view の
//!   既存パーツ関数・styled recipe をそのまま再利用する。JSON 固有の `key`/`value`
//!   （`data-scope="json-tree-view"`）の 2 パーツのみを持ち、`value` の `data-kind` へ
//!   型別配色（`string`/`number`/`bool`/`null` の 4 種、`object`/`array` は既定色のまま）を
//!   [`recipe::StateCondition::AttrEq`] で反応させる。[`tree_view`](mod@tree_view) と同型の
//!   判断で `size`/`color-palette` のいずれの variant も提供しない
//!   （[`json_tree_view`](mod@json_tree_view) rustdoc 参照）。
//! - [`scroll_area`](mod@scroll_area): Root/Viewport/Content/Scrollbar/Thumb/Corner の
//!   6 anatomy パーツを再エクスポートする。`viewport` へ
//!   `overflow: auto` + `scrollbar-width`/`scrollbar-color`（標準プロパティ）を付与し、
//!   `stylesheet()` が `::-webkit-scrollbar` 系規則を固定文字列として追記する
//!   （[`spinner`](mod@spinner) の `@keyframes` 追記と同型）。`scrollbar`/`thumb`/`corner` は
//!   JS スクロール位置追従がスコープ外のため非表示（`display: none`）。variant は非提供
//!   （`crate::scroll_area` rustdoc 参照）。
//! - [`color_swatch`](mod@color_swatch): `size`/`shape` の 2 軸 variant を持つ
//!   root 1 パーツ。色値は
//!   [`fandhe_frontend_headless_ui::color::Color`]（本モジュールが
//!   再エクスポート）経由のみで受け取り、任意文字列を受け取る API は
//!   持たない。[`crate::tag`]/[`crate::kbd`](mod@crate::kbd) と同型の「pre-styled 層で
//!   anatomy を直接宣言する単純 styled 部品」だが、headless 層には対応する
//!   anatomy を新設しない（`docs/design/component-coverage-map.md` 上も
//!   headless 列は「—」。[`color_swatch`](mod@color_swatch) rustdoc 参照）。
//! - [`marquee`](mod@marquee): 自動流動テキスト。`docs/policy/intentional-non-adoption.md`
//!   §3.24 の意図的非採用を、CSS のみ（JS ゼロ）・`prefers-reduced-motion: reduce` での
//!   アニメーション停止・`hover`/`focus-within` での常時一時停止という決定的設計案で
//!   §4 の再導入手続きに従い再導入した。root/content/item の 3 パーツ。`content` を内部で 2 回複製して
//!   シームレスループを実現する（2 個目は常時 `aria-hidden`）。`direction` の
//!   1 軸 variant のみを持つ（[`marquee`](mod@marquee) rustdoc 参照）。
//! - [`date_input`](mod@date_input)（`docs/policy/intentional-non-adoption.md` §7・
//!   `docs/design/component-coverage-map.md` の date-time 系保留のうち
//!   DateInput 分）: `size` variant のみを root へ持ち（`--fandhe-date-input-*`
//!   CSS custom property 経由で `segment`/`segment-group` へ継承）、`color-palette` は
//!   提供しない（[`number_input`](mod@number_input) と同型の判断、フォーム入力部品のため）。
//!   `segment` はネイティブ `<input>` ではなく `div role="spinbutton"` の
//!   ため [`recipe::StateCondition::FocusVisible`] で足りる（`splitter`
//!   の `resize-trigger` と同型。[`date_input`](mod@date_input) rustdoc 参照）。
//! - [`toolbar`](mod@toolbar)（Radix Primitives Toolbar 相当、`docs/design/component-coverage-map.md`）:
//!   Root/Button/Link/Separator/ToggleGroup/ToggleItem の
//!   6 パーツと roving tabindex 状態機械 [`toolbar::Toolbar`]。`size`/`color-palette`
//!   軸は持たず、`root` の `data-orientation` に応じた `flex-direction`
//!   切り替えと `separator` の向き別太さの出し分けのみを提供する
//!   （[`toolbar`](mod@toolbar) rustdoc 参照）。
//! - [`menubar`](mod@menubar)（Radix Primitives Menubar 相当、`docs/design/component-coverage-map.md`）:
//!   Root/Menu/Trigger/Positioner/Content/Item/ItemGroup/
//!   ItemGroupLabel/Separator/SubTrigger/SubContent の 11 パーツと roving tabindex + 単一
//!   開閉状態機械 [`menubar::Menubar`]。`size`/`color-palette` 軸は持たず、
//!   `root` の `data-orientation` に応じた `flex-direction` 切り替えのみを提供する
//!   （[`menubar`](mod@menubar) rustdoc 参照）。
//! - [`navigation_menu`](mod@navigation_menu)（Radix Primitives Navigation Menu 相当、
//!   `docs/design/component-coverage-map.md`）: Root/List/Item/Trigger/
//!   Content/Link の 6 パーツと [`crate::navigation_menu::NavigationMenu`]
//!   「高々 1 個の Trigger だけが開く」状態機械。`data-motion`・viewport
//!   寸法測定は `docs/policy/intentional-non-adoption.md` §3.25 規則 2 に
//!   より headless 層へ持ち込まないため本層でも実装しない
//!   （[`navigation_menu`](mod@navigation_menu) rustdoc 参照）。
//! - [`tab_nav`](mod@tab_nav)（pre-styled-ui 単独定義。Radix Themes Tab Nav 相当、
//!   `docs/design/component-coverage-map.md`）: `root`/`link`
//!   の 2 パーツ、新規 anatomy `data-scope="tab-nav"`。見た目は `role="tablist"`
//!   を一切出力せず `aria-current="page"` で現在地を示すナビゲーションリンク
//!   集合であり、[`crate::radio_card`]・[`crate::checkbox_card`] と同型に
//!   headless-ui へ mod を追加せず本層で anatomy を定義する。`size` 軸を
//!   持ち、`root_with` 経由で pill/bar variant（`TabNavVariant`）・
//!   `color-palette` 軸を opt-in で指定できる（既定の `root`
//!   は Line・palette なし。[`tab_nav`](mod@tab_nav) rustdoc 参照）。
//! - [`checkbox_group`](mod@checkbox_group)（Radix Themes Checkbox Group 相当、
//!   `docs/design/component-coverage-map.md`）: Root/Label/Item/ItemControl/ItemIndicator/ItemText の
//!   6 パーツと [`fandhe_frontend_headless_ui::checkbox_group::CheckboxGroup`]
//!   複数選択状態機械。単一選択版 [`radio_group`](mod@radio_group) と対称の構造。
//!   ネイティブ `<input type="checkbox">` は自前パーツを持たず
//!   [`checkbox`](mod@checkbox) の `hidden_input` の再利用で賄うため、利用時は本
//!   モジュールの `stylesheet()` に加えて [`crate::checkbox::stylesheet`]
//!   も併せて読み込む必要がある（[`checkbox_group`](mod@checkbox_group) rustdoc 参照）。
//!
//! # headless ラッパーの設計
//!
//! [`dialog`](mod@dialog)・[`accordion`](mod@accordion)・[`menu`](mod@menu)・[`select`](mod@select)・
//! [`tabs`](mod@tabs)・[`popover`](mod@popover)・[`tooltip`](mod@tooltip) はいずれも
//! `fandhe_frontend_headless_ui` の対応モジュールが出力する
//! `data-scope`/`data-part` 属性セレクタへ [`recipe::SlotRecipe`] で静的 CSS
//! を対応付ける薄い委譲層である。各モジュールの `stylesheet()` が生成する
//! CSS は静的 `.css` ファイルとして配信する、または
//! [`stylesheet::StyleSheet`] へ取り込んで `<style>` タグへインライン
//! 埋め込む、両方の利用形態を前提とする（不変条件 2 を参照）。新たな出力
//! 経路・エスケープ迂回は一切持たない。
//!
//! [`popover`](mod@popover)・[`tooltip`](mod@tooltip) はパーツ関数・状態機械を
//! headless 層からそのまま再エクスポートし（`pub use ...::*`）、variant
//! （size 等）ごとのクラス切り替えは提供しない（下記「複合部品の variant 統一方針」
//! 節 3 参照）。[`switch`](mod@switch)・[`radio_group`](mod@radio_group)・
//! [`tabs`](mod@tabs)/[`accordion`](mod@accordion)/[`dialog`](mod@dialog)/[`menu`](mod@menu)/
//! [`select`](mod@select) は variant を持つため、[`crate::avatar`]・[`crate::card`] と
//! 同型の選択的 re-export である（各モジュール rustdoc 参照）。
//!
//! # 複合部品の variant 統一方針（イシュー #708）
//!
//! 単純部品（button/badge/spinner）・avatar に続き、headless 状態機械を持つ
//! 複合部品ラッパーへ `size`/`color-palette` variant を拡張する際の統一方針:
//!
//! 1. **クラスは root slot のみに付与する**（[`crate::card::root`]・
//!    [`crate::avatar::root`] と同型）。子孫 slot（control/thumb/
//!    item-control 等）への寸法・色の伝搬は、root の variant 宣言が登録する
//!    **root スコープの CSS custom property**（`--fandhe-<scope>-*`
//!    名前空間）の通常の CSS 継承と、palette は既存の
//!    [`recipe::palette_declarations`]（`--fandhe-palette-*`）で行う。
//!    [`recipe::SlotRecipe`] へ子孫セレクタ機構は追加しない（recipe 無改変で
//!    決定的生成を維持する）。
//! 2. **base 規則の `var()` には Md/Accent 相当のフォールバック値を書く**
//!    （例: `width: var(--fandhe-switch-track-width, 2.5rem)`）。styled root
//!    を経由しない headless 直接利用マークアップでも現行外観を維持する
//!    （fail-safe）。
//! 3. **軸の提供基準**: `size` は寸法スケールに意味がある部品（フォーム操作
//!    部品・トリガー系）へ、`color-palette` はアクセント色で選択・チェック
//!    状態を示す部品へ提供する。オーバーレイの配置・寸法がコンテンツ/
//!    positioning 起因の popover/tooltip には提供しない（方針として確定）。
//! 4. **styled root の API 形**: [`crate::avatar`] 前例に従い、variant 引数
//!    （`size`, `palette`）を先頭に置いた styled `root` 関数を各モジュールで
//!    再定義し、glob 再エクスポートから選択的再エクスポートへ切り替える。
//!    inherent `root()` を持つ状態機械型（[`fandhe_frontend_headless_ui::switch::Switch`]）は
//!    [`crate::avatar::AvatarShape`] 前例と同じ理由（未スタイル root の静かな
//!    適用漏れを防ぐ fail-closed）で再エクスポートしない。必要な呼び出し側
//!    は [`fandhe_frontend_headless_ui`]（クレートルート再エクスポート、
//!    エスケープハッチ）経由で到達できる。この再エクスポート形式の
//!    選択自体は「headless 再エクスポートの形式規約（イシュー #1062）」
//!    節の規約 A の一般化である。
//! 5. **実装範囲**: [`switch`](mod@switch)・[`radio_group`](mod@radio_group) に加え、
//!    [`tabs`](mod@tabs)・[`accordion`](mod@accordion)・[`dialog`](mod@dialog)・[`menu`](mod@menu)・
//!    [`select`](mod@select) が `size`（sm/md/lg）を持つ（tabs のみ `color-palette`（5 値）も
//!    持つ）。tabs は headless 側に root への attrs 注入点が存在しなかったため、
//!    非破壊的な [`fandhe_frontend_headless_ui::tabs::tabs_with_root_attrs`] を headless 側へ
//!    置く（`crates/headless-ui/src/tabs.rs` rustdoc 参照）。popover/tooltip へは
//!    提供しない（方針 3 参照）。accordion/dialog/menu/select は `color-palette` 軸を
//!    持たない（`docs/api/pre-styled-ui-api.md` の variant 表参照）。
//!
//! # CSS の書き出し・埋め込みヘルパ
//!
//! [`theme`] が生成する CSS・styled 部品各モジュールの `css()`/`stylesheet()` は
//! 静的 `.css` ファイルとして配信する、または [`stylesheet::StyleSheet`] へ
//! 取り込んで `<style>` 要素へ埋め込む、両方の利用形態を前提とする。
//! [`stylesheet::StyleSheet`] は [`recipe::SlotRecipe::css`]・[`theme::Theme::to_css`]
//! ・各 styled 部品の `css()`/`stylesheet()` が返す決定的 CSS 文字列を集約し、
//! (a) [`stylesheet::StyleSheet::write_css_file`] による静的 `.css` ファイル
//! 書き出し（SSG・ビルドスクリプト向け）と、(b)
//! [`stylesheet::StyleSheet::style_element`] による SSR 用 `<style>` 要素
//! 埋め込みの 2 経路を提供する。検証済み CSS のみを保持する型で `raw_html()`
//! を内部に閉じ込め、呼び出し側へエスケープ迂回経路を公開しない（不変条件 2 の
//! 唯一の例外、詳細は [`stylesheet`] モジュール doc 参照）。
//!
//! # headless 型の再エクスポート契約
//!
//! [`dialog`](mod@dialog)・[`accordion`](mod@accordion)・[`menu`](mod@menu)・[`select`](mod@select)・
//! [`tabs`](mod@tabs)・[`popover`](mod@popover)・[`tooltip`](mod@tooltip) の各 `pub fn` シグネチャ・
//! `impl Component` の `Action` には、各モジュールの `pub use
//! fandhe_frontend_headless_ui::<mod>::*;` では到達しない
//! `fandhe_frontend_headless_ui::state`（[`OpenState`] 等の状態値・
//! `DisclosureAction`/`SingleSelectAction`/`MultiSelectAction`/
//! `CheckableAction` 等の dispatch action）・`data_attrs`（`tabs` の
//! [`Orientation`]）由来の型が露出する。呼び出し側が
//! `fandhe-frontend-pre-styled-ui` のみに依存してラッパーを呼び出せるよう、
//! 各モジュール内で明示 `pub use` により再エクスポートする
//! （棚卸し表は `docs/api/pre-styled-ui-api.md` 参照）。glob 再エクスポートを
//! 併用するか選択的個別再エクスポートのみにするかの形式選択規約は、下記「headless
//! 再エクスポートの形式規約（イシュー #1062）」節を参照。
//!
//! 加えて、`Node` を組み立てる `fandhe_frontend_core`（[`fandhe_frontend_core`]）
//! と headless 層自体（[`fandhe_frontend_headless_ui`]）をクレートルートから
//! 再エクスポートし、`fandhe_frontend_pre_styled_ui::fandhe_frontend_core::{el,
//! text, render, Node}` のような単独依存パスを完結させる。
//! `raw_html()` への到達パスがこの再エクスポートにより増えるが、`raw_html()` 自体は既存の明示的
//! オプトイン API であり新たな迂回経路ではない（REQ-1、`.claude/rules/security.md`
//! A03 参照）。頻用の状態値 [`OpenState`]・[`Orientation`] はルートからも
//! 再エクスポートし、docs-site 等の実利用パスと同型の import を可能にする。
//!
//! # interactive 層の再エクスポート契約と判断根拠
//!
//! 上記の headless-ui/core クレート再エクスポートに加え、
//! `fandhe_frontend_headless_ui::fandhe_frontend_interactive`（[`fandhe_frontend_core`]
//! と同格のクレートそのものの推移的再エクスポート）をルートへ追加する。
//! hydration/dispatch まで書く場合に必要な `Component`/`Hydrate`/`dispatch`/
//! `HydrateError`/`render_for_hydration`/`HYDRATE_ATTR_PREFIX`/`codec` モジュール/
//! `DirtyTracked` は `fandhe_frontend_pre_styled_ui::fandhe_frontend_interactive::{...}`
//! パスで全て到達可能になる（SSR に限らず hydration まで単独依存で完結する）。
//! ルート直下への個別型再エクスポートは、`dispatch` のような汎用名が名前衝突・
//! 責務混濁を招くため見送った。`OpenState`/`Orientation` はルートへ置く実利用パス
//! （docs-site）が既にあったため例外的に採用したが、interactive 系項目には現時点で
//! in-repo の実利用者がおらず、必要になれば非破壊的に追加できる。詳細な判断根拠・
//! 棄却案は `docs/api/pre-styled-ui-api.md` §3b を参照。
//!
//! # headless 再エクスポートの形式規約（イシュー #1062）
//!
//! 各 styled モジュールが `fandhe_frontend_headless_ui::<mod>` を再エクスポートする
//! 形式（glob / 選択的個別 / shadowing）は、モジュールが styled パーツ関数を
//! 再定義するか否かで一意に決まる。本節はその判定規約の正であり、
//! `docs/api/pre-styled-ui-api.md` §3a/§3c は要約と本節への参照に留める
//! （二重管理回避）。
//!
//! **原則 0**: 本節は再エクスポートの**形式**の規約であり、上記「headless 型の
//! 再エクスポート契約」（headless 型の到達性）・「interactive 層の再エクスポート契約と判断根拠」
//! （interactive 層のクレート再エクスポート）とは
//! 直交する。形式をどう選んでも「headless 型の再エクスポート契約」の明示 `pub use` 群は削らない。
//!
//! **規約 A（既定 = 選択的個別再エクスポート）**: styled パーツ関数（`root` 等）
//! を 1 つでも再定義するモジュールは選択的個別再エクスポートとする。次の
//! 項目は**再エクスポートしない**（fail-closed）:
//! - headless の同名自由関数（`root` 等）。styled 側の同名定義との名前衝突を
//!   Rust の暗黙 shadowing に委ねない。
//! - 未スタイルの inherent メソッド（例: `Avatar::root()`）を持つ headless
//!   状態機械型。Rust では外部型の inherent メソッドのみを選択的に隠せない
//!   ため、型自体を再エクスポートしないことが唯一の fail-closed 手段
//!   （[`avatar`](mod@avatar) で確立した判断、上記「複合部品の variant 統一方針」
//!   方針 4 も同型）。
//! - 除外した項目はモジュール rustdoc に除外理由と代替経路
//!   （`fandhe_frontend_headless_ui::<mod>::<item>` 直接 import、
//!   クレートルートの再エクスポートによるエスケープハッチ）を明記する。
//!
//! **規約 B（glob 再エクスポートを許す唯一の条件）**: 次の 4 条件をすべて
//! 満たすモジュールに限り `pub use fandhe_frontend_headless_ui::<mod>::*;` を
//! 許可する。
//! 1. 当該モジュールがトップレベルで定義する `pub` 項目が `stylesheet()`
//!    （必要なら `css()`）のみである（styled パーツ関数・variant 型を一切
//!    再定義しない）。
//! 2. variant 軸（`size`/`color-palette` 等）を提供しない（提供する場合は
//!    規約 A へ移行する。上記方針 3/4 と同じ既定路線）。
//! 3. CSS の到達手段が `[data-scope]`/`[data-part]` 属性セレクタのみであり、
//!    クラス付与に依存しない（＝ headless 直接呼び出しでも既定スタイルが
//!    効き、適用漏れが起きない）。
//! 4. glob 行の直前に `REEXPORT-GLOB-REVIEWED: <条件 1〜3 を満たす理由>` を
//!    含むコメントを置く。
//!
//! 上記 4 条件を満たし glob 形式のモジュールは
//! [`action_bar`](mod@action_bar)・[`popover`](mod@popover)・[`hover_card`](mod@hover_card)・[`tooltip`](mod@tooltip)・
//! [`toolbar`](mod@toolbar)・[`scroll_area`](mod@scroll_area)・
//! [`toggle_tip`](mod@toggle_tip)・[`menubar`](mod@menubar)・[`json_tree_view`](mod@json_tree_view)・
//! [`floating_panel`](mod@floating_panel)・[`timer`](mod@timer)・[`navigation_menu`](mod@navigation_menu)・
//! [`collapsible`](mod@collapsible) の 13
//! モジュールである（条件ごとの充足根拠は
//! `docs/internal/pre-styled-ui-implementation-notes.md` §3c 参照。
//! [`tree_view`](mod@tree_view) は `size` variant を持つ選択的再エクスポート
//! （規約 A）のため本一覧に含まれない）。
//! `crates/pre-styled-ui/tests/reexport_policy.rs` がこの一覧との双方向一致を
//! fail-closed に検証する。
//!
//! **規約 C（shadowing の禁止と例外）**: glob 由来の名前をローカル定義または
//! 同名の明示 `pub use` で上書きする**暗黙 shadowing を禁止**する。Rust は
//! glob より明示定義／明示 import を診断なしに優先させるため、読み手に
//! 差分が見えない。同名を styled 側で提供したい場合は、glob をやめて
//! 規約 A（選択的）へ移行する（[`avatar`](mod@avatar)・[`breadcrumb`](mod@breadcrumb) 等、
//! headless の同名自由関数・状態機械型をあえて再エクスポートしない多数の
//! 既存モジュールが、この規約の運用実体である）。例外を設けたい場合は、
//! glob 行の `REEXPORT-GLOB-REVIEWED:` にどの名前をどの理由で上書きするかを
//! 明記し、`reexport_policy.rs` の許可リストへ登録する（現時点で例外は
//! 0 件）。
//!
//! **規約 D（クレートルートの再エクスポート）**: ルート（本ファイル末尾）
//! への再エクスポート追加は、`fandhe_frontend_headless_ui`/
//! `fandhe_frontend_core`/`fandhe_frontend_interactive` の**クレート単位
//! 再エクスポート**を既定とし、個別型をルート直下へ置くのは実利用パスが
//! in-repo に存在する場合に限る（`OpenState`/`Orientation` が唯一の先例、
//! 上記「interactive 層の再エクスポート契約と判断根拠」の確定判断の再掲）。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod accordion;
pub mod action_bar;
pub mod alert;
pub mod angle_slider;
pub mod area_chart;
pub mod attachment;
pub mod avatar;
pub mod badge;
pub mod blockquote;
#[cfg(feature = "motion")]
pub mod border_beam;
pub mod breadcrumb;
pub mod bubble;
pub mod button;
pub mod button_group;
#[cfg(feature = "motion")]
pub mod button_motion;
pub mod calendar;
pub mod callout;
pub mod card;
pub mod carousel;
#[cfg(feature = "motion")]
pub mod carousel_motion;
pub mod charts;
pub mod checkbox;
pub mod checkbox_card;
pub mod checkbox_group;
mod class_attr;
pub mod clipboard;
pub mod code;
pub mod collapsible;
pub mod color_picker;
pub mod color_swatch;
pub mod combobox;
pub mod command;
pub mod css;
#[cfg(feature = "motion")]
pub mod cursor;
pub mod data_list;
pub mod data_table;
pub mod date_input;
pub mod date_picker;
pub mod dialog;
pub mod donut_chart;
pub mod download_trigger;
pub mod drawer;
pub mod editable;
pub mod em;
pub mod empty_state;
pub mod field;
pub mod fieldset;
pub mod file_upload;
pub mod floating_panel;
#[cfg(feature = "motion")]
pub mod forms_motion;
pub mod heading;
pub mod highlight;
pub mod hover_card;
pub mod icon;
pub mod image;
pub mod image_cropper;
pub mod input;
pub mod input_group;
pub mod item;
pub mod json_tree_view;
pub mod kbd;
pub mod line_chart;
pub mod link;
pub mod link_overlay;
pub mod list;
#[cfg(feature = "motion")]
pub mod list_motion;
pub mod listbox;
pub mod mark;
pub mod marker;
pub mod marquee;
#[cfg(feature = "motion")]
pub mod marquee_motion;
pub mod menu;
pub mod menubar;
pub mod message;
pub mod message_scroller;
#[cfg(feature = "motion")]
pub mod motion;
pub mod native_select;
pub mod nav_list;
pub mod navigation_menu;
pub mod number_input;
pub mod pagination;
pub mod password_input;
pub mod pie_chart;
pub mod pin_input;
pub mod popover;
pub mod progress;
pub mod qr_code;
pub mod questionnaire;
pub mod quote;
pub mod radial_chart;
pub mod radio_card;
pub mod radio_group;
pub mod rating_group;
pub mod recipe;
pub mod scroll_area;
pub mod segment_group;
pub mod select;
pub mod separator;
pub mod sidebar;
pub mod signature_pad;
pub mod skeleton;
pub mod skip_nav;
pub mod slider;
pub mod sparkline;
pub mod spinner;
pub mod splitter;
pub mod stat;
#[cfg(feature = "motion")]
pub mod stat_motion;
pub mod status;
pub mod steps;
pub mod strong;
pub mod stylesheet;
pub mod switch;
pub mod tab_nav;
pub mod table;
pub mod tabs;
pub mod tag;
pub mod tags_input;
pub mod text;
#[cfg(feature = "motion")]
pub mod text_reveal;
pub mod textarea;
pub mod theme;
pub mod timeline;
pub mod timer;
pub mod toast;
#[cfg(feature = "motion")]
pub mod toast_motion;
pub mod toggle;
pub mod toggle_group;
pub mod toggle_tip;
pub mod toolbar;
pub mod tooltip;
pub mod tour;
pub mod tree_view;
#[cfg(feature = "motion")]
pub mod view_transition;
pub mod visually_hidden;

pub use alert::{AlertProps, AlertStatus, AlertVariant};
pub use badge::{badge, BadgeProps, BadgeVariant};
pub use blockquote::BlockquoteVariant;
pub use button::{button, close_button, icon_button, ButtonProps, ButtonVariant};
pub use callout::{CalloutProps, CalloutVariant};
pub use card::{CardProps, CardVariant};
pub use code::code;
pub use color_swatch::{color_swatch, ColorSwatchProps, SwatchShape};
pub use css::{decl, Declaration};
pub use em::em;
pub use empty_state::{EmptyStateIndicatorVariant, EmptyStateProps, EmptyStateVariant};
pub use field::{FieldOrientation, FieldRootProps};
pub use fieldset::FieldsetRootProps;
pub use heading::{heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight};
pub use highlight::{highlight, HighlightProps};
pub use icon::{icon, IconProps};
pub use image::{image, AspectRatio, ImageFit, ImageProps, ImageShape};
pub use input::{input, InputProps, InputVariant};
pub use kbd::{kbd, KbdProps, KbdVariant};
pub use link::{LinkProps, LinkVariant};
pub use list::{ListType, ListVariant};
pub use mark::{mark, MarkProps, MarkVariant};
pub use marquee::{marquee, MarqueeDirection, MarqueeProps};
pub use native_select::{native_select, NativeSelectProps, NativeSelectVariant};
pub use quote::quote;
pub use recipe::{when, ColorPalette, Shape, Size, SlotRecipe, VariantCondition, VariantValue};
pub use separator::{separator, SeparatorLabelPosition, SeparatorProps, SeparatorVariant};
pub use skeleton::{skeleton, SkeletonAnimation, SkeletonProps, SkeletonVariant};
pub use spinner::{spinner, SpinnerProps};
pub use status::StatusProps;
pub use strong::strong;
pub use stylesheet::{StyleSheet, StylesheetError};
pub use table::TableVariant;
pub use tag::TagVariant;
pub use text::{text, TextProps, TextSize, TextVariant, TextWeight};
pub use textarea::{textarea, TextareaProps, TextareaVariant};

// `fandhe_frontend_headless_ui` クレートそのものの再エクスポート。
// 各ラッパーモジュールの glob 再エクスポートでは到達しない headless API 全域
// （`positioning`/`aria` 等）への逃げ道を pre-styled-ui 経由でも確保する。
pub use fandhe_frontend_headless_ui;
// `Node` を組み立てる core API（`el`/`text`/`render` 等）への推移的再エクスポート。
// headless-ui 経由で得ることで pre-styled-ui の `Cargo.toml` に
// `fandhe-frontend-core` への直接依存を追加せずに単独依存パスを完結させる
// （不変条件 4 参照）。
pub use fandhe_frontend_headless_ui::fandhe_frontend_core;
// `fandhe_frontend_interactive` クレートそのものへの推移的再エクスポート。
// hydration/dispatch まで書く場合に必要な `Component`/`Hydrate`/`dispatch` 等を
// 利用者に `fandhe-frontend-interactive` への直接依存なしで使わせ、利用者側の
// バージョン指定が内部の依存とズレて「別バージョンの `Component` を実装している」
// というトレイト不一致エラーを踏む余地を無くす。ルート直下への個別型再エクスポートは
// 汎用名の名前衝突・責務混濁を避けるため見送る
// （`docs/api/pre-styled-ui-api.md` §3b 参照）。
pub use fandhe_frontend_headless_ui::fandhe_frontend_interactive;
// ラッパー呼び出しに頻出する状態値をルートからも再エクスポートする
// （`docs-site` の実利用パス `fandhe_frontend_headless_ui::{OpenState,
// Orientation}` と同型の import を pre-styled-ui 単独依存で可能にする）。
pub use fandhe_frontend_headless_ui::{OpenState, Orientation};
