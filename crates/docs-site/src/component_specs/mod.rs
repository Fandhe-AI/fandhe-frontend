//! 部品ページ原稿データ（[`crate::component_page::ComponentPageSpec`] の
//! 集約モジュール）。
//!
//! # 責務境界
//!
//! [`crate::showcase`] が Demo（`/themes/` ショーケース
//! ページの実体でもある）の**正**であるのに対し、本モジュールは
//! Features・API Reference の引数表・Examples・Accessibility という
//! Radix / Ark UI 流の読み物構造の原稿データのみを持つ。
//! [`crate::component_page::generated_content`] がカテゴリ別テーブル
//! （`crate::component_page::SPEC_TABLES`）越しに参照する。
//!
//! `showcase::COMPONENT_PAGES` に登録の無い部品（Demo 節を持たない部品）は
//! 本モジュール側の [`crate::component_page::ComponentPageSpec::demo`] が
//! Demo 節を供給する。`showcase.rs` は原稿データの追加では編集しない。
//!
//! # サブモジュール
//!
//! カテゴリ 1 個につき 1 モジュールを追加する（`site/nav.toml` の
//! `[[section.group]] title = "<カテゴリ名>"` と対応）。
//!
//! - [`forms`] — Forms カテゴリ 32 件（`forms.rs` モジュール doc 参照）
//! - [`typography`] — Typography カテゴリ追補 2 件（Quote / Strong。既存 9 件は
//!   [`crate::component_page_specs_948`] が供給）
//! - [`navigation`] — Link / Link Overlay / Nav List 3 件（台帳上のカテゴリは
//!   Typography/Utilities/Interactive と分かれるが、ナビゲーション系
//!   リンク部品という共通点で 1 モジュールへ束ねる、`navigation.rs`
//!   モジュール doc 参照）
//! - [`interactive_utilities`] — Clipboard（Interactive）/ Skip Nav
//!   （Utilities）2 件（Demo フォールバック機構で供給する）
//!
//! `interactive` / `data_display` 等のカテゴリ別モジュールは今後追加し得る。

pub mod forms;
pub mod interactive_utilities;
pub mod navigation;
pub mod typography;
