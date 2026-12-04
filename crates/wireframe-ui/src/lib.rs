#![forbid(unsafe_code)]

//! `fandhe-frontend-wireframe-ui`: blocks.pm 参照のローファイ・モノクロ
//! ワイヤーフレーム UI コンポーネント層。
//!
//! # 役割
//!
//! 画面設計初期段階での配置イメージ提示に特化した、非インタラクティブな
//! 表示専用プレースホルダー部品（計 49 部品、blocks.pm 由来 35 + 追加 14）
//! を提供する。詳細は `docs/design/wireframe-ui-architecture.md` を参照。
//!
//! # 責務境界
//!
//! - `fandhe-frontend-headless-ui`（Primitives）・`fandhe-frontend-pre-styled-ui`
//!   （Themes）とは独立した第 3 の UI コンポーネント層であり、両者への
//!   依存・両者からの依存のいずれも持たない
//! - 依存は `fandhe-frontend-core` のみ（外部依存ゼロ）
//! - **SSR 専用**。`wasm-full` 配線（ハイドレーション・インタラクション）
//!   は行わない。REQ-11 の gzip 計測（wasm-full/dist-server 経路）には
//!   非影響
//! - 全部品は非インタラクティブな表示専用プレースホルダーとする。対話的な
//!   WAI-ARIA セマンティクス（`role`/`aria-expanded`/`aria-haspopup` 等）・
//!   `tabindex`・キーボードイベントハンドラ・フォーカス管理・状態遷移は
//!   一切実装しない。ネイティブに対話セマンティクスを持つ HTML 要素
//!   （`button`/`input`/`select`/`a[href]` 等）も出力しない
//!
//! # 不変条件
//!
//! 1. `#![forbid(unsafe_code)]`（REQ-2）
//! 2. `[dependencies]` は `fandhe-frontend-core` のみ（REQ-3）
//! 3. テキスト引数は `fandhe-frontend-core` の既定エスケープ経由（REQ-1）
//!
//! # 現状
//!
//! 共通基盤: [`Size`]・[`Bold`]/[`Primary`]/[`Active`]/[`Disabled`]/
//! [`Orientation`]（共通型）・モノクロトークン（[`tokens`]）・
//! [`wireframe_css`]（CSS 集約出力）・[`class_list`]。
//! SVG アイコン基盤（[`icon`](mod@icon)）は 12 種以上のラインアートアイコンと
//! `Node` スロット規約
//! （`docs/design/wireframe-ui-architecture.md` §11）を持つ。
//! 各部品の設計判断は各モジュールの doc に従う。
//!
//! 部品は次の Phase 構成で出揃っている。Phase 1「レイアウト骨格」は
//! [`frame`]・[`grid`]・[`divider`]・[`stack`]。Phase 2「テキスト・注釈」は
//! [`annotation`]・[`rich_text`]・[`link`]・[`paragraph`]・[`tag`]・
//! [`text`]。Phase 3「Forms A」は [`button`]・[`input`]・[`select`]・
//! [`switch`]・[`checkbox`]・[`radio`]・[`textarea`]・[`slider`]。
//! Phase 4「Forms B」は [`question`]・[`ratings`]・[`calendar`]・
//! [`file_drop`]・[`stepper`]。Phase 5「Navigation」は [`tabs`]・
//! [`nav_item`]・[`accordion`]・[`pagination`]・[`cursor`]・[`menu::menu`]・
//! [`breadcrumbs`]。Phase 6「Overlay・Feedback」は [`tooltip`]・[`toast`]・
//! [`alert`]・[`progress`]・[`spinner`]・[`modal`]。Phase 7「Data display」は
//! [`avatar`]・[`counter`]・[`emoji`]・[`stat`]・[`card_basic`]・[`list`]・
//! [`icon()`](fn@icon)・[`brand`]。Phase 8「Media・データ表示」は
//! [`chart`]・[`image`]・[`map`]・[`media`]・[`table`]。
//!
//! アイコンスロットは `Option<Node>`（§11.4）で受ける。ただし [`avatar`]・
//! [`media`]・[`brand`] は `content: Option<Node>` が `None` のとき既定
//! アイコン（[`icon::user`]・[`icon::play`]・[`icon::brand`]）へ
//! フォールバックし、[`emoji`] は `glyph: &str` の 1 引数へ畳む。これらは
//! §11.4 からの意図的な逸脱である。[`brand`] は実在ブランドのロゴ・商標を
//! 模した SVG を持ち込まない。
//!
//! # class 命名規約
//!
//! 全 class は [`CLASS_PREFIX`]（`fw-wire-`）で始まる。部品ルートは
//! `fw-wire-<kebab>`、部品内パートは `fw-wire-<kebab>-<part>`、共通修飾
//! （部品名を含まない横断 class）は `fw-wire-size-<xs|sm|md|lg|xl>` /
//! `fw-wire-bold` / `fw-wire-primary` / `fw-wire-horizontal|vertical`。
//! 表示状態は class ではなく `data-active`/`data-disabled` で表す。CSS
//! カスタムプロパティは `--fw-wire-*`（pre-styled-ui の `--fandhe-*` とは
//! 意図的に別プレフィックス）。`fw-wire-icon-glyph`（[`icon`](mod@icon) モジュールの
//! 各グリフ関数が返す `<svg>` の class）は、単独使用（他部品の `Node`
//! スロットへ直接渡す場合）と [`icon()`](fn@icon) 部品
//! のパート class としての使用の両方を持つ（`icon()` のルート
//! `fw-wire-icon` の子要素として現れる）。
//! 詳細・追記契約は `docs/design/wireframe-ui-architecture.md` §10 を参照。

pub mod accordion;
pub mod alert;
pub mod annotation;
pub mod avatar;
pub mod brand;
pub mod breadcrumbs;
pub mod button;
pub mod calendar;
pub mod card_basic;
pub mod chart;
pub mod checkbox;
pub mod class;
pub mod counter;
pub mod css;
pub mod cursor;
pub mod divider;
pub mod emoji;
pub mod file_drop;
pub mod frame;
pub mod grid;
pub mod icon;
pub mod image;
pub mod input;
pub mod link;
pub mod list;
pub mod map;
pub mod media;
pub mod menu;
pub mod modal;
pub mod nav_item;
pub mod pagination;
pub mod paragraph;
pub mod progress;
pub mod props;
pub mod question;
pub mod radio;
pub mod ratings;
pub mod rich_text;
pub mod select;
pub mod size;
pub mod slider;
pub mod spinner;
pub mod stack;
pub mod stat;
pub mod stepper;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod tag;
pub mod text;
pub mod textarea;
pub mod toast;
pub mod tokens;
pub mod tooltip;

pub use accordion::accordion;
pub use alert::{alert, Severity};
pub use annotation::annotation;
pub use avatar::avatar;
pub use brand::brand;
pub use breadcrumbs::breadcrumbs;
pub use button::button;
pub use calendar::{calendar, MAX_WEEKS};
pub use card_basic::card_basic;
pub use chart::{chart, MAX_BARS};
pub use checkbox::checkbox;
pub use class::{class_list, CLASS_PREFIX};
pub use counter::counter;
pub use css::{wireframe_css, PARTS};
pub use cursor::{cursor, CursorKind};
pub use divider::divider;
pub use emoji::emoji;
pub use file_drop::file_drop;
pub use frame::frame;
pub use grid::{grid, MAX_COLUMNS};
pub use icon::icon;
pub use image::image;
pub use input::input;
pub use link::link;
pub use list::list;
pub use map::{map, MapZoom};
pub use media::media;
pub use menu::{menu, MenuItem};
pub use modal::modal;
pub use nav_item::nav_item;
pub use pagination::pagination;
pub use paragraph::paragraph;
pub use progress::{progress, ProgressShape};
pub use props::{Active, Bold, Disabled, Orientation, Primary};
pub use question::question;
pub use radio::radio;
pub use ratings::{ratings, STAR_COUNT};
pub use rich_text::rich_text;
pub use select::select;
pub use size::Size;
pub use slider::slider;
pub use spinner::spinner;
pub use stack::stack;
pub use stat::{stat, StatDelta, StatTrend};
pub use stepper::stepper;
pub use switch::switch;
pub use table::{table, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS};
pub use tabs::tabs;
pub use tag::tag;
pub use text::text;
pub use textarea::{textarea, MAX_ROWS};
pub use toast::toast;
pub use tooltip::{tooltip, TooltipSide};
