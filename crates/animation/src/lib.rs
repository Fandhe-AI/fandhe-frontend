#![forbid(unsafe_code)]

//! `fandhe-animation`: プラットフォーム非依存のアニメーション演算基幹。
//!
//! 値・イージング・補間・spring・keyframes・timeline・confetti の**計算のみ**を担い、
//! DOM・requestAnimationFrame・Web Animations API には一切触れない。
//!
//! - 責務境界: フレームループの駆動・DOM 書き込みは `fandhe-frontend-animation`（Web アダプタ）、
//!   `data-*` 属性のハイドレーション配線は `fandhe-frontend-wasm-full` が担う。
//!   3 層構成は `docs/design/motion-reference-adoption-policy.md` §6・
//!   `docs/design/animation-core-architecture.md` §2/§6 を参照。
//! - 不変条件: `#![forbid(unsafe_code)]`（REQ-2）。`[dependencies]` は常に空（REQ-3）。
//!   `fandhe-frontend-*` へも依存しない（`docs/design/animation-core-architecture.md` §5）。
//! - 依存方向: `fandhe-animation ← fandhe-frontend-animation ← wasm-full(optional)`。
//!   唯一の依存元は `fandhe-frontend-animation`。

pub mod confetti;
pub mod driver;
pub mod easing;
pub mod interpolate;
pub mod keyframes;
pub mod spring;
pub mod target;
pub mod timeline;
