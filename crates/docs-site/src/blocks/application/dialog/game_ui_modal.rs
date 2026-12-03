//! `game-ui-modal` block（Phase 7 最終）。Motion+ `examples/game-ui`（ゲーム風 UI カテゴリで唯一の実例、モーダル
//! 入場アニメーション 1 種）を参照し Rust/CSS で再実装した合成例。取得手段・ファイル名・内部コンポーネント識別子は
//! 記載しない（購入者限定素材のライセンス上の転記制限、`docs/design/motion-reference-adoption-policy.md` §9 参照）。
//!
//! - 使用部品: `dialog`（構造・入場アニメーション）/ `badge`（報酬表示）/ `button`（操作）の 3 部品
//!   （`crate::blocks::Block::parts` と一致。`blocks_nav.rs`/`blocks_contract.rs` が検証）。
//! - 可否判定: 既存機能への写像のみで DOM 計測・rAF・WAAPI が不要なため Blocks 化（新規部品なし。既存クレートは変更しない）。
//! - `trigger` を置かない: JS ハイドレーションを行わないため、モーダルが既に開いた静的な初期状態のみを描く
//!   （`testimonials-stack`/`sidebar-07` と同じ判断）。
//! - reduced-motion: duration は `--fandhe-motion-duration-*` トークン参照で、`prefers-reduced-motion: reduce` 下で 0ms 化される。
//!   keyframes は [`motion::KEYFRAMES_CSS`] が同メディアクエリ内で opacity のみへ再定義し、本 block は無限反復 `@keyframes`・
//!   scroll-driven なアニメーションを使わないため、個別の `@media` は不要。
//!
//! | 構成要素 | 写像先 |
//! |---|---|
//! | 暗幕 + 中央パネルのモーダル構造 | [`dialog`] の root/backdrop/positioner/content/title/description/body/footer |
//! | scale + spring による入場 | [`motion::ZOOM_IN_KEYFRAMES_NAME`] + [`theme::SPRING_EASING_LINEAR`]（spring 近似 `linear()`） |
//! | 子要素（報酬行）の順送り出現 | [`STAGGER_INDEX_VAR`]/[`stagger_index_style`] + [`motion::SLIDE_FROM_BOTTOM_KEYFRAMES_NAME`] |
//! | 操作ボタン | [`button::button`]（Solid / Ghost） |
//! | 報酬・ステータス表示 | [`badge::badge`] |
use crate::blocks::{Block, BlockCategory, LayoutCss, Part};
use fandhe_frontend_pre_styled_ui::motion::{
    SLIDE_FROM_BOTTOM_KEYFRAMES_NAME, ZOOM_IN_KEYFRAMES_NAME,
};
use fandhe_frontend_pre_styled_ui::recipe::STAGGER_INDEX_VAR;
use fandhe_frontend_pre_styled_ui::theme::SPRING_EASING_LINEAR;

// blocks-code:begin
use fandhe_frontend_core::{li, text, ul, Node};
use fandhe_frontend_pre_styled_ui::badge::{self, BadgeProps, BadgeVariant};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps, ButtonVariant};
use fandhe_frontend_pre_styled_ui::dialog::{self, ContentIds, DialogRole, OpenState};
use fandhe_frontend_pre_styled_ui::recipe::stagger_index_style;
use fandhe_frontend_pre_styled_ui::{ColorPalette, Size};

/// 架空の報酬データ（実企業名・実クレデンシャルは使わない）。
const REWARDS: [(&str, ColorPalette); 3] = [
    ("+320 XP", ColorPalette::Success),
    ("レア装備 x1", ColorPalette::Info),
    ("称号「開拓者」", ColorPalette::Accent),
];

/// `game-ui-modal` の Demo 本体（既に開いた静的な初期状態のみ描く）。
pub fn demo() -> Node {
    let title_id = "blocks-game-ui-modal-title";
    let description_id = "blocks-game-ui-modal-description";

    let rewards: Vec<Node> = REWARDS
        .iter()
        .enumerate()
        .map(|(index, (label, palette))| {
            let style = stagger_index_style(index);
            li(
                vec![("data-blocks-game-ui-modal-reward", ""), ("style", &style)],
                vec![badge::badge(
                    &BadgeProps {
                        variant: BadgeVariant::Solid,
                        size: Size::Md,
                        palette: *palette,
                        shape: None,
                    },
                    vec![],
                    vec![text(*label)],
                )],
            )
        })
        .collect();

    dialog::root(
        Size::Md,
        OpenState::Open,
        vec![("data-blocks-game-ui-modal-root", "")],
        vec![
            dialog::backdrop(OpenState::Open, vec![], vec![]),
            dialog::positioner(
                OpenState::Open,
                vec![],
                vec![dialog::content(
                    OpenState::Open,
                    DialogRole::Dialog,
                    // 静的デモは閉じる機構を持たず外側に説明・コード・
                    // ナビゲーションがあるため、表示実態と一致させ
                    // aria-modal は false にする（支援技術が外側を
                    // 無視しないようにする、イシュー #2552 レビュー指摘）。
                    false,
                    ContentIds {
                        id: Some("blocks-game-ui-modal-content"),
                        labelledby: Some(title_id),
                        describedby: Some(description_id),
                    },
                    vec![("data-blocks-game-ui-modal-content", "")],
                    vec![
                        dialog::title(Some(title_id), vec![], vec![text("Quest Complete")]),
                        dialog::description(
                            Some(description_id),
                            vec![],
                            vec![text("討伐クエスト「北の遺跡」を制覇しました。")],
                        ),
                        dialog::body(vec![], vec![ul(vec![], rewards)]),
                        dialog::footer(
                            vec![],
                            vec![
                                button::button(
                                    &ButtonProps {
                                        variant: ButtonVariant::Ghost,
                                        ..ButtonProps::default()
                                    },
                                    vec![],
                                    vec![text("Later")],
                                ),
                                button::button(
                                    &ButtonProps::default(),
                                    vec![],
                                    vec![text("Claim rewards")],
                                ),
                            ],
                        ),
                    ],
                )],
            ),
        ],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/game-ui-modal/",
    title: "game-ui-modal",
    category: BlockCategory::Dialog,
    rust_source: "crates/docs-site/src/blocks/application/dialog/game_ui_modal.rs",
    demo_class: "blocks-game-ui-modal",
    parts: &[
        Part {
            label: "Dialog",
            path: "/themes/dialog/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Badge",
            path: "/themes/badge/",
        },
    ],
    layout_css: LayoutCss::Dynamic(layout_css),
    demo,
};

/// `game_ui_modal` 固有のレイアウト規則を組み立てる（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同じ役割）。`super::stylesheet`
/// から `&game_ui_modal::layout_css()` として呼ばれ連結される。
///
/// - デモ枠内での掲示（`showcase.rs` の中和・`bento_staggered` 先例と同型）: `dialog::positioner`/`backdrop` の
///   `position: fixed; inset: 0` を、`.blocks-game-ui-modal` 配下の属性セレクタで `position: relative`・`inset: auto` へ
///   差し替え、暗色グラデーション背景の枠として positioner を前面に重ねる。`.blocks-demo.blocks-game-ui-modal` は
///   scale の overshoot がクリップされないよう `overflow: visible`。`[data-blocks-game-ui-modal-root]` へ
///   `position: relative` を設定し、`position: absolute; inset: 0` の positioner の包含ブロックをデモ枠自身にする
///   （兄弟 backdrop の `position: relative` は基準にならない）。`dialog::title` の `h2` は `.docs-content` の
///   タイポグラフィ（`border-top`/`padding-top`/`letter-spacing`）を継承するため、`showcase.rs` の
///   pre-styled-showcase と同型のリセットを併せて当てる。
/// - 入場アニメーション: content に [`ZOOM_IN_KEYFRAMES_NAME`] + [`SPRING_EASING_LINEAR`]（spring 近似）を適用する。
///   既存の `presence_transition`（`content` の `transition` + `@starting-style`）と同方向（opacity/scale の
///   フェードイン）で、併走しても破綻しない。報酬行は [`SLIDE_FROM_BOTTOM_KEYFRAMES_NAME`] を [`STAGGER_INDEX_VAR`]
///   による段階遅延（`stagger_delay_declaration` と同型の `calc()` 式を直書き、`testimonials_stack::layout_css`
///   先例）で順送りに表示する。
fn layout_css() -> String {
    format!(
        ".blocks-game-ui-modal.blocks-demo {{
  overflow: visible;
}}
[data-blocks-game-ui-modal-root] {{
  position: relative;
}}
.blocks-game-ui-modal [data-scope=\"dialog\"] h2 {{
  border-top: none;
  padding-top: 0;
  letter-spacing: normal;
}}
.blocks-game-ui-modal [data-scope=\"dialog\"][data-part=\"backdrop\"] {{
  position: relative;
  inset: auto;
  z-index: auto;
  width: 100%;
  min-height: 20rem;
  border-radius: 0.5rem;
  background: linear-gradient(160deg, #1b1033 0%, #05070f 100%);
}}
.blocks-game-ui-modal [data-scope=\"dialog\"][data-part=\"positioner\"] {{
  position: absolute;
  inset: 0;
  z-index: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 1.5rem;
}}
.blocks-game-ui-modal [data-scope=\"dialog\"][data-part=\"content\"] {{
  position: relative;
  animation: {zoom_in} var(--fandhe-motion-duration-slower) {spring} both;
  border: 2px solid var(--fandhe-color-border-accent, var(--fandhe-color-border));
  box-shadow: var(--fandhe-shadow-lg);
}}
[data-blocks-game-ui-modal-reward] {{
  list-style: none;
  animation: {slide_up} var(--fandhe-motion-duration-slow) var(--fandhe-motion-easing-emphasized) both;
  animation-delay: calc(var({stagger}, 0) * var(--fandhe-motion-duration-normal));
}}
",
        zoom_in = ZOOM_IN_KEYFRAMES_NAME,
        spring = SPRING_EASING_LINEAR,
        slide_up = SLIDE_FROM_BOTTOM_KEYFRAMES_NAME,
        stagger = STAGGER_INDEX_VAR,
    )
}
