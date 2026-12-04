//! Primitives（`fandhe-frontend-headless-ui`）75 部品ページの原稿レジストリ
//! （親トラッキング #1035 Phase 4）。
//!
//! # 役割・呼び出し文脈
//!
//! `crate::component_page::spec_for` が `Layer::Primitives` のときに探索するテーブル集合。
//! `/themes/` 側（[`crate::component_specs`] 系）と同じ [`crate::component_page::ComponentPageSpec`]
//! 型を再利用する（節構成は層で変わらない。差は「CSS 変数表を出すか」だけであり、原稿データ構造を
//! 分ける理由がない、設計 §5）。
//!
//! # Phase 5（#1024〜#1029）の追加規約・進捗
//!
//! Phase 5 の全 6 カテゴリ・75 部品が出揃っている。各カテゴリのテーブルは 1 モジュール 1 定数で
//! 保持され、対象部品の `/primitives/<kebab>/` はいずれも Features / API Reference 引数表 /
//! Examples / Accessibility の 4 節を持つ（カテゴリと担当 issue の対応は
//! `crate::primitives_catalog::PrimitiveCategory::spec_issue` と同一）。
//!
//! | カテゴリ | 対応 issue | 状態 |
//! |---|---|---|
//! | Forms A（13 件） | #1024 | 充填済み |
//! | Forms B（12 件） | #1025 | 充填済み |
//! | Forms C・日付・状態表示（10 件） | #1026 | 充填済み |
//! | Overlay / Disclosure（10 件） | #1027 | 充填済み |
//! | Navigation（13 件） | #1028 | 充填済み |
//! | Data Display / Utilities（17 件） | #1029 | 充填済み |
//!
//! 追加時は本モジュール配下にカテゴリ別サブモジュールを新設し、`(path, ComponentPageSpec)` の
//! テーブルを 1 モジュール 1 定数で持たせたうえで本ファイルの [`SPEC_TABLES`] へ 1 行追記する
//! （`/themes/` 側 `component_page::SPEC_TABLES` と同じ集約方式）。テーブル**間**の path 重複の
//! 検査（`component_page.rs` 内の `spec_tables_have_no_cross_table_duplicate_paths`）へ本レジストリを
//! 含めるのは、全 6 カテゴリ充填完了後にまとめて拡張する想定で未対応（#1025 スコープ外）。
//! 兄弟 issue の PR 間で追記行が衝突した場合は「両方の行を残す」ことで解決する（1 モジュール 1 issue のため意味的な衝突は生じない）。

use crate::component_page::ComponentPageSpec;

mod data_display_utilities;
pub mod forms_a;
pub mod forms_b;
pub mod forms_c_date_status;
pub mod navigation;
mod overlay_disclosure;

/// `path -> ComponentPageSpec` レジストリを供給するカテゴリ別テーブルの集約。
/// Phase 5 の各 issue はカテゴリ 1 個につき 1 テーブルを追加し、本配列へ
/// 1 行追記する（`crate::component_page::SPEC_TABLES` と同型の集約方式）。
pub const SPEC_TABLES: &[&[(&str, ComponentPageSpec)]] = &[
    forms_a::SPECS,
    forms_b::SPECS,
    forms_c_date_status::SPECS,
    overlay_disclosure::SPECS,
    navigation::SPECS,
    data_display_utilities::SPECS,
];
