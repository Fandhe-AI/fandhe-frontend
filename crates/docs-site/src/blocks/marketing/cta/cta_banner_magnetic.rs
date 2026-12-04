//! `cta-banner-magnetic` block（Motion+ `sections/cta-sections` 由来の合成例）。
//!
//! # 使用部品
//!
//! `button`（CTA、`data-fandhe-magnetic` opt-in 属性を付与）のみ（[`BLOCK`] の `parts` に一致させる契約、
//! `crates/docs-site/tests/blocks_nav.rs`/`blocks_contract.rs` が検証する）。見出し・説明文は
//! `heading`/素の `p` で構成し `Part` には含めない（合成の主役になる部品のみ列挙する既存 block と同じ方針）。
//!
//! # magnetic 効果の実体（`fandhe-frontend-wasm-full` の `magnetic` feature）
//!
//! `data-fandhe-magnetic`（値なし存在属性）は `crates/wasm-full/src/magnetic.rs` が消費する opt-in
//! マーカー。実アプリで `wasm-full` の `magnetic` feature（既定 on）を有効にすると、ポインタに追従してボタンが吸い付く
//! （`fandhe_frontend_animation::magnetic::compute_pull`/`write_offset` が `--fandhe-motion-magnetic-x`/`-y`
//! を書き込み、[`LAYOUT_CSS`] の `transform: translate(var(..))` が消費する）。
//!
//! # no-JS（docs サイト）での静的表示（重要な既知の制約）
//!
//! docs サイトは JS ハイドレーションを行わない（`crate::blocks` モジュール doc 参照）ため `pointermove` は
//! 発生せず、ポインタ追従は起きない。本 Demo はマークアップと opt-in 属性の使い方（付与位置・
//! `--fandhe-motion-magnetic-x`/`-y` を消費する CSS フック）を示す静的な実例で、効果が連続的なポインタ追従で
//! 離散的な状態を持たないため、`sidebar_07`/`pricing_tiers_morph` のような複数状態の静的併記は適用できず
//! 単一インスタンスのみ掲載する。
//!
//! # `<form>` を使わない
//!
//! `crate::blocks` モジュール doc の不変条件どおり `<form>` を出力しない。CTA ボタンは `button::button` の
//! 既定 `type="button"` のまま送信先を持たない。
//!
//! # CSS フックの選び方（`drop_class_attr` の契約）
//!
//! `drop_class_attr` が `button::button`・`heading::heading` の `class` を除去するため、CTA ボタンのフックは
//! `data-blocks-cta-banner-magnetic-cta` 属性で渡し、見出しの余白調整も `data-*` で渡す。[`LAYOUT_CSS`] も
//! 同じ属性セレクタにする（`crate::blocks` の `LAYOUT_CSS` doc「セレクタが `class` と `[data-*]` で混在する
//! 理由」節参照）。素の `div`/`p` には `class` がそのまま効く。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, p, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps};
use fandhe_frontend_pre_styled_ui::heading::{
    heading, HeadingLevel, HeadingProps, HeadingSize, HeadingWeight,
};
use fandhe_frontend_pre_styled_ui::Size;

/// `cta-banner-magnetic` の Demo 本体。呼び出しごとに同一の `Node` を返す
/// 純関数。
pub fn demo() -> Node {
    let title = heading(
        HeadingLevel::H3,
        &HeadingProps {
            size: HeadingSize::Xl,
            weight: HeadingWeight::Bold,
        },
        vec![("data-blocks-cta-banner-magnetic-title", "")],
        vec![text("Ready to get started?")],
    );
    let description = p(
        vec![("class", "blocks-cta-banner-magnetic-description")],
        vec![text(
            "Join teams already shipping faster with a framework built for AI-era security.",
        )],
    );
    let cta = button::button(
        &ButtonProps {
            size: Size::Lg,
            ..ButtonProps::default()
        },
        vec![
            ("data-blocks-cta-banner-magnetic-cta", ""),
            ("data-fandhe-magnetic", ""),
        ],
        vec![text("Get started")],
    );

    div(
        vec![("data-blocks-cta-banner-magnetic-banner", "")],
        vec![title, description, cta],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/cta-banner-magnetic/",
    title: "cta-banner-magnetic",
    category: BlockCategory::Cta,
    rust_source: "crates/docs-site/src/blocks/marketing/cta/cta_banner_magnetic.rs",
    demo_class: "blocks-cta-banner-magnetic",
    parts: &[Part {
        label: "Button",
        path: "/themes/button/",
    }],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `cta_banner_magnetic` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節。`login_01` 等と同型で `pub(super)`
/// として `super::stylesheet` から連結される）。
///
/// `[data-blocks-cta-banner-magnetic-cta]` の `transform: translate(...)` は
/// `fandhe_frontend_animation::magnetic::write_offset` が書き込む 2 個の
/// CSS カスタムプロパティ（既定値 `0px`、未配線環境でも安全に無効値へ
/// フォールバックする `var(.., 0px)` 形式）を消費する。`transition` は
/// 既存の motion トークン（`--fandhe-motion-duration-fast`/
/// `--fandhe-motion-easing-standard`、`Theme::to_css` の既定出力）を使う
/// ため、`prefers-reduced-motion: reduce` 下で `Theme::to_css` が一括 0 化
/// する既存機構がそのまま効く（個別の `@media` 追加は不要、
/// `crates/frontend-animation/src/magnetic.rs` モジュール doc参照）。
const LAYOUT_CSS: &str = "\
.blocks-cta-banner-magnetic {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: 1rem;\n  text-align: center;\n  padding: 3rem 1.5rem;\n}\n\
[data-blocks-cta-banner-magnetic-banner] {\n  display: flex;\n  flex-direction: column;\n  align-items: center;\n  gap: 1rem;\n  max-width: 32rem;\n}\n\
.blocks-cta-banner-magnetic-description {\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-blocks-cta-banner-magnetic-cta] {\n  transform: translate(var(--fandhe-motion-magnetic-x, 0px), var(--fandhe-motion-magnetic-y, 0px));\n  transition-property: transform;\n  transition-duration: var(--fandhe-motion-duration-fast);\n  transition-timing-function: var(--fandhe-motion-easing-standard);\n}\n";
