//! `fandhe-frontend-wasm-client`: 最小ハイドレーション方式のクライアントランタイム（TASK-6.2b）。
//!
//! REQ-6（`docs/spec/archive/04-requirements.pre-behavior.md`）の受け入れ基準「ハイドレーション
//! （`hydrate()`）が、サーバー出力済み DOM を再構築せず、既存 DOM へ
//! イベントリスナーを後付けする最小ハイドレーション方式で成立すること」を
//! 満たす実装クレート。設計は `docs/api/hydration-api.md`（TASK-6.2a、凍結済み）
//! に従う。実装と同書に乖離が生じた場合は同書を正とする。
//!
//! # 2 層構成（`fandhe-frontend-wasm-full` の先例を踏襲）
//!
//! 1. **純粋ロジック層**（本ファイル直下、ネイティブテスト可能）:
//!    `fandhe_frontend_app::Loader`（設計確定書
//!    `docs/design/loader-trait-design.md`）経由でデータを解決し
//!    `fandhe_frontend_core::render` を呼ぶ CSR 用 HTML 生成（[`render_list_page_html`] /
//!    [`render_detail_page_html`])、および `fandhe_frontend_core::find_attr_values` /
//!    `fandhe_frontend_core::find_nav_targets` を用いたハイドレーション対象の特定
//!    （[`find_hydrate_target_kinds`] / [`find_list_nav_targets`]）。実 DOM 型
//!    （`web-sys` 各型）には一切依存しないため、wasm ビルドを介さず
//!    `cargo test -p fandhe-frontend-wasm-client` で検証できる
//!    （`wasm-client/tests/hydration_targets.rs`）。`fandhe-frontend-server`
//!    （#348）・ `fandhe-frontend-wasm-full`（#349）と同一の Loader 契約を使う
//!    （「データ取得の実装は 1 箇所・モード別分岐なし」REQ-6）。
//! 2. **wasm32 配線層**（[`mod wiring`]、`#[cfg(target_arch = "wasm32")]`）:
//!    `#[wasm_bindgen]` エクスポート `hydrate` / `mount_csr`。実 DOM
//!    （`web-sys`）を操作するのはこの層のみに限定する。配線本体は
//!    `wasm-bindgen-exports` feature 非依存の共有 Rust API
//!    `wire_hydrate_targets` として公開しており、`hydrate` はこれを
//!    `#[wasm_bindgen]` でラップするだけの薄い層になっている
//!    （`fandhe-frontend-wasm-full`（`wasm-full/src/nav.rs`）の遷移後再配線が
//!    同じ本体を呼ぶ）。
//!
//! # セキュリティ不変条件（`docs/api/hydration-api.md` 第 6 節を引き継ぐ）
//!
//! 1. DOM への HTML 挿入は [`fandhe_frontend_core::render`] の出力（既定エスケープ済み）
//!    **のみ**を経由する。`format!` による HTML 断片組み立て・ユーザー入力
//!    の直接 `set_inner_html` 渡しを行わない。
//!    例外は `ParsedTemplate::new`（wasm32 限定）が `<template>` 要素へ入れる
//!    `fandhe_frontend_core::Template::html()` のみ（記述木から作るコンパイル時
//!    定数で、実行時の文字列を受けない。受け取る型は `Template` に限る）。
//! 2. `hydrate()` は対象 DOM に対し `set_inner_html` 等の再構築系 API を
//!    **一切呼ばない**。イベントリスナーの後付け（`add_event_listener_with_callback`）
//!    のみを行う。
//! 3. ハンドラ内 DOM 更新・束縛点ベースの最小更新（`binding`/`binding_dom`、
//!    イシュー #343）は `set_text_content` / `set_attribute` / `class_list`
//!    （`DomTokenList`）のテキスト・属性・class API に限定する。`data-bind-*`
//!    束縛点（`fandhe_frontend_core::bind`、#342）と `DirtyTracked::dirty_fields()`
//!    （`fandhe_frontend_interactive`、#341）から駆動する汎用経路（`binding_dom::BindingTable`）
//!    もこの限定に従い、DOM 再構築なし・イベントリスナー保持を維持する
//!    （`docs/design/dom-binding-update-design.md` §4.1・§9 不変条件 1〜4）。
//! 4. `fandhe_frontend_core::raw_html()` は本クレートから呼ばない。
//! 5. `#![deny(unsafe_code)]` を採用する（`#[wasm_bindgen]` 展開コードが
//!    内部で `unsafe` を含むため `forbid` は不採用。自作コードでの新規
//!    `unsafe` 追加はビルド時に検出される）。
//! 6. `JsValue` エラー・`web_sys::console` ログは英語・固定文言とし、内部
//!    パス・状態値・属性値の内容を含めない。
//! 7. `replace_subtree`（イシュー #1121）は `build_dom_node` のみを
//!    経由してサブツリーを構築する（`set_inner_html` は使わない。`RawHtml`
//!    混入時は fail-closed で `Err` を返し DOM を変更しない、上記
//!    不変条件 1 を継承）。
//! 8. `set_timeout_once`/`clear_timeout_once`（イシュー #1121）の
//!    `Closure` は `registry`（本ファイル `mod registry`）と同じく
//!    `forget()` を使わず、`thread_local!` レジストリで key 単位に有界
//!    保持する。
//! 9. `apply_keyed_list_with_previous`（イシュー #1324、`KeyedOp::Update`
//!    の DOM 適用）も `set_inner_html`/`insert_adjacent_html` を一切呼ばず、
//!    `create_element`/`set_text_content`/`setAttribute`/`removeAttribute`
//!    のみで完結する。`Node::RawHtml` を含む部分木は detached（ライブ DOM
//!    未挿入）の構築段階で検出し、当該アイテムのみ丸ごと skip する
//!    （ライブ DOM は一切変更しない、`keyed_apply` モジュール doc
//!    「Update op の DOM 適用」参照）。
//! 10. panic 整形機構を引き込む `unwrap`/`expect`/添字アクセスを製品コード
//!     （テストを除く）で使わない（イシュー #1388、機械強制はクレート属性の
//!     clippy deny。到達不能分岐は「DOM・キャッシュ無変更で `false`/`None`
//!     を返す」fail-closed へ倒す。既存の panic 回避方針（不変条件 6）の
//!     機械強制版）。
//! 11. `TemplateInstance`（wasm32 限定）の束縛点への書き込みは
//!     `TemplateInstance::set` のみで行い、`fandhe_frontend_core` の
//!     `Binding::checked` が返す `BoundValue` だけを受け取る（`&str` を直接
//!     書く経路を作らない。URL 属性の検証を型で強制するため）。テキストは
//!     `nodeValue`、属性は `setAttribute` で書く。`TemplateInstance::clear` は
//!     属性を外すかテキストを空にするだけで、値を書き込まない。
//!     `ParsedTemplate::adopt`（ハイドレーション）が DOM へ書くのは、SSR の空コメントを
//!     空の Text へ置き換える補正と、`textarea`/`title` への空の Text の追加だけ
//!     （`replaceChild`・`appendChild`）。採用の判定は `isEqualNode` の部分木全体の等価で行う。
//!
//! # テンプレート経路の入力境界（REQ-1）
//!
//! `ParsedTemplate::new` が受けるのは `fandhe_frontend_core::Template` だけで、
//! `Template` は公開 API（`#[doc(hidden)]` の `template::__private` を除く）では
//! `template!` のリテラルからしか作れない。`TemplateInstance::set` が
//! 受けるのは `fandhe_frontend_core::BoundValue` だけで、`BoundValue` は
//! `Binding::checked`（URL・`srcset` 検証つき）からしか作れない。実行時の文字列を
//! 静的部分へ渡す経路は無い。子一覧（`update_children`・`adopt_nested`）も雛形は `ParsedTemplate`、
//! 子の行の値は `BoundValue` だけで、文字列を HTML として受ける口は増えない。公開シグネチャと sink の行は
//! `tests/template_runtime_boundary.rs` が完全一致で固定する。
//!
//! 両型は wasm32 限定のため、次の doctest は host で見える core の型で境界を示す。
//! 各 `compile_fail` は 1 か所だけが違う正例と対にする。
//!
//! 実行時の文字列は `Template` として渡せない。
//!
//! ```compile_fail
//! use fandhe_frontend_core::Template;
//! fn parse(_: Template) {}
//! let s = String::from("<script>alert(1)</script>");
//! parse(s.as_str());
//! ```
//!
//! ```
//! use fandhe_frontend_core::{template, Template};
//! fn parse(_: Template) {}
//! const T: Template = template!("p"[text]);
//! parse(T);
//! ```
//!
//! 静的部分は文字列リテラルだけで、実行時の値は置けない。
//!
//! ```compile_fail
//! use fandhe_frontend_core::{template, Template};
//! const S: &str = "x";
//! const T: Template = template!("p"[S]);
//! ```
//!
//! ```
//! use fandhe_frontend_core::{template, Template};
//! const T: Template = template!("p"["x"]);
//! ```
//!
//! `BoundValue` は検証なしで作れない。
//!
//! ```compile_fail
//! use fandhe_frontend_core::BoundValue;
//! fn set(_: BoundValue<'_, '_>) {}
//! set("javascript:alert(1)");
//! ```
//!
//! ```
//! use fandhe_frontend_core::{template, BoundValue, Template};
//! fn set(_: BoundValue<'_, '_>) {}
//! const T: Template = template!("a"("href" = bind)[text]);
//! set(T.bindings()[0].checked("/ok").unwrap());
//! ```
//!
//! `on*` 属性は束縛点にできない（大文字小文字を問わずコンパイル時に拒否）。
//! 実行時の二重ガードは `template_dom` の単体テストが固定する。
//!
//! ```compile_fail
//! use fandhe_frontend_core::{template, Template};
//! const T: Template = template!("a"("onclick" = bind)[text]);
//! ```
//!
//! ```compile_fail
//! use fandhe_frontend_core::{template, Template};
//! const T: Template = template!("a"("OnMouseOver" = bind)[text]);
//! ```
//!
//! ```
//! use fandhe_frontend_core::{template, Template};
//! const T: Template = template!("a"("title" = bind)[text]);
//! ```

#![deny(unsafe_code)]
#![warn(missing_docs)]
// panic 整形機構（`unwrap`/`expect`/添字アクセス由来の
// `escape_debug_ext`・`Formatter::pad`・`slice_error_fail` 等）が
// wasm payload を押し上げるため（イシュー #1388 実測）、製品コード
// （テストを除く）での使用を機械的に禁止する。テストコードは
// `.claude/rules/coding-rust.md` の例外規定により対象外。
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)
)]

use fandhe_frontend_app::{
    assemble_detail_page, assemble_list_page, DemoItemDetailLoader, DemoItemsLoader, Item, Loader,
};
use fandhe_frontend_core::Node;

mod binding;
pub use binding::*;

#[cfg(target_arch = "wasm32")]
mod template_dom;
#[cfg(any(test, target_arch = "wasm32"))]
mod template_keyed;
#[cfg(target_arch = "wasm32")]
mod template_list;
#[cfg(any(test, target_arch = "wasm32"))]
mod template_slot;
#[cfg(target_arch = "wasm32")]
pub use template_dom::{ParsedTemplate, TemplateInstance};
#[cfg(target_arch = "wasm32")]
pub use template_list::{TemplateList, TemplateListError};

#[cfg(target_arch = "wasm32")]
mod binding_dom;
#[cfg(target_arch = "wasm32")]
pub use binding_dom::BindingTable;

/// keyed list（`fandhe_frontend_core::keyed`、#344）の DOM 適用: 純粋 diff 層（イシュー
/// #345）。`binding`/`binding_dom` と同じ 2 層構成方針を踏襲する。
pub mod keyed_diff;

/// keyed list の DOM 適用: op 適用アルゴリズム本体（イシュー #1318）。
/// `keyed_diff`/`keyed_dom` の 2 層構成をもう一段拡張し、走査アルゴリズム
/// を `KeyedListDom` トレイト越しに DOM 非依存へ切り出すことで、
/// wasm32 ゲート配下だった DOM 操作コストを native から決定的に検証可能
/// にする。非公開（`keyed_dom` の内部実装詳細）。
///
/// 本番経路では wasm32 配線層 [`keyed_dom`] のみが本モジュールを消費する
/// ため、`target_arch = "wasm32"` でコンパイルする。加えて host（native）
/// の `cargo test` から DOM 操作コストの決定的テスト（本モジュール内
/// `#[cfg(test)]`）を実行できるよう `test` cfg でも有効化する（host の
/// 通常ビルドでは未使用になり `-D warnings` の dead_code に抵触するため
/// 常時有効化はしない）。
#[cfg(any(test, target_arch = "wasm32"))]
mod keyed_apply;

/// keyed list ハンドルキャッシュ（[`crate::keyed_dom::WebSysKeyedDom`] の
/// `children` フィールド本体）の汎用データ構造（イシュー #1374）。
/// `keyed_apply` と同じ理由（wasm32 ゲート配下の
/// `keyed_dom` からは native `cargo test` で計算量保証を検証できない）で
/// `target_arch = "wasm32"` に加え `test` cfg でも有効化する。
#[cfg_attr(
    not(any(test, target_arch = "wasm32")),
    allow(
        dead_code,
        reason = "native 非 test では `keyed_dom_state` の型だけが参照する"
    )
)]
mod keyed_children_cache;

/// [`KeyedListApplyResult`] の DOM 非依存な定義（イシュー #1381）。
/// `web-sys` に依存しないため `keyed_dom`（wasm32 配線層）とは独立に
/// ゲートせず常時コンパイルし、`fandhe-frontend-wasm-full` の判定ロジック
/// が native `cargo test` から本型を直接構築してテストできるようにする
/// （モジュール doc 参照）。
mod keyed_apply_result;
pub use keyed_apply_result::KeyedListApplyResult;

/// keyed list コンテナの外部変更を検知する `MutationObserver` 監視。
/// `KeyedDomState` が保持する型のため native でもコンパイルする（生成は wasm32 のみ）。
#[cfg_attr(
    not(target_arch = "wasm32"),
    allow(dead_code, reason = "生成と判定は wasm32 の keyed_dom だけが呼ぶ")
)]
mod child_list_watch;

/// keyed 適用系のハッシャと入れ子 field 名集合の型。
mod keyed_hash;
pub use keyed_hash::{KeyedBuildHasher, NestedFieldSet};

/// 適用間で持ち越す children ハンドルキャッシュ。`web-sys` の型を持つだけで
/// native でもコンパイルでき（常に空）、`wasm-full` の native テストが使う。
#[cfg_attr(
    not(target_arch = "wasm32"),
    allow(
        dead_code,
        reason = "取り出し・書き戻しは wasm32 の keyed_dom だけが呼ぶ"
    )
)]
mod keyed_dom_state;
pub use keyed_dom_state::KeyedDomState;

#[cfg(target_arch = "wasm32")]
mod keyed_dom;
#[cfg(target_arch = "wasm32")]
pub use keyed_dom::{
    apply_keyed_list, apply_keyed_list_with_previous, clear_keyed_list_container,
    collect_keyed_list_nodes, find_keyed_list_node, find_list_element,
    sanitize_keyed_list_node_for_achieved, take_keyed_list_node, take_keyed_list_nodes_for_cache,
};

/// `Node` 木から DOM 部分木を構築する（`RawHtml` は fail-closed に拒否）。
#[cfg(target_arch = "wasm32")]
mod dom_build;
#[cfg(target_arch = "wasm32")]
pub use dom_build::build_dom_node;

/// view 外パラメータ付き部分描画（サブツリー再マウント）の safe ヘルパ
/// （イシュー #1121、`docs/api/hydration-api.md` 第 12 節参照）。
#[cfg(target_arch = "wasm32")]
mod subtree;
#[cfg(target_arch = "wasm32")]
pub use subtree::replace_subtree;

/// ワンショット副作用（一度きりのタイマー）向け Closure 寿命管理
/// （イシュー #1121、`docs/api/hydration-api.md` 第 12 節参照）。
#[cfg(target_arch = "wasm32")]
mod timer;
#[cfg(target_arch = "wasm32")]
pub use timer::{clear_timeout_once, set_timeout_once};

// イシュー #403: 配線本体（[`wire_hydrate_targets`]、下記 `hydrate_dom`
// モジュール）を `wasm-bindgen-exports` feature 非依存の共有 Rust API へ
// 切り出したため、
// `registry`（Closure 寿命管理）も同 feature ゲートを外し wasm32 ターゲット
// 全体で利用可能にする。`wasm-full`（`default-features = false` で依存）から
// `wire_hydrate_targets` 経由で `registry::replace_handles` 等を使うため。
#[cfg(target_arch = "wasm32")]
mod registry;

/// ハイドレーション対象を示す属性名（`fandhe_frontend_app::detail_page` が「いいね」
/// ボタンに付与する `data-hydrate` 属性、`docs/api/app-api.md` 第 3 節・
/// `docs/api/hydration-api.md` 第 3.1 節の契約）。
///
/// 純粋ロジック層（[`find_hydrate_target_kinds`]）・wasm32 配線層
/// （`wire_hydrate_targets`）の双方が同じ属性名を参照することで、
/// 「どの属性を見て対象を判定するか」の契約を一箇所に固定する。
pub const HYDRATE_ATTR: &str = "data-hydrate";

/// [`HYDRATE_ATTR`] の値のうち、「いいね」ボタンに割り当てられる値
/// （`fandhe_frontend_app::LIKE_BUTTON_ID` と対になる契約）。
pub const LIKE_HYDRATE_VALUE: &str = "like";

/// loader 解決失敗時の fail-closed ビュー（`server/src/ssr.rs::loader_error_response`
/// と同型の構造的保証、イシュー #375）。`fandhe-frontend-wasm-full` は本関数を独自実装せず
/// `wasm-full/src/csr.rs` から再エクスポートして共有する。
///
/// **呼び出し元はこの関数へ `Loader::Error` の値を渡さない**（意図的に
/// シグネチャへ含めない）。`Display`/`Debug` を一切経由しないため、loader
/// 実装が `Error` に機微情報を含めていても出力へ混入する経路が型レベルで
/// 存在しない（`security.md`「機微情報の露出」）。本文はノード木 API
/// （[`fandhe_frontend_core`]）のみで組み立て、`format!` によるタグ文字列の直接組み立て
/// は行わない（REQ-1・不変条件 1）。英語固定文言とする
/// （`.claude/rules/japanese-style.md`「エラーメッセージ・ログ等のユーザー
/// 向け文字列は英語」）。
///
/// 現行の参照 loader（[`DemoItemsLoader`] / [`DemoItemDetailLoader`]、
/// `Error = Infallible`）では実行時に到達しないが、将来 loader を差し替えた
/// 場合でも機微情報が非露出であることを構造的に保証するために用意する。
pub fn loader_error_view() -> Node {
    fandhe_frontend_core::div(
        vec![("data-fandhe-frontend", "csr-error")],
        vec![fandhe_frontend_core::p(
            vec![],
            vec![fandhe_frontend_core::text(
                "Something went wrong. Please try again.",
            )],
        )],
    )
}

/// 一覧画面向け CSR loader 解決（イシュー #375）。`fandhe-frontend-wasm-full` は
/// `wasm-full/src/csr.rs` から本関数を再エクスポートして共有する。
///
/// `assemble_list_page(loader, &())` の `Ok` はそのまま返し、`Err(_)` は
/// 値に一切触れず [`loader_error_view`] へ変換する（fail-closed、未解決
/// データで描画を続行しない）。`L::Output` が `Vec<Item>` でない loader を
/// 渡すとコンパイルエラーになる（`where` 束縛による型接続）。
pub fn resolve_list_node<L>(loader: &L) -> Node
where
    L: Loader<Input = (), Output = Vec<Item>>,
{
    match assemble_list_page(loader, &()) {
        Ok(node) => node,
        Err(_) => loader_error_view(),
    }
}

/// 詳細画面向け CSR loader 解決（イシュー #375）。`fandhe-frontend-wasm-full` は
/// `wasm-full/src/csr.rs` から本関数を再エクスポートして共有する。
///
/// `assemble_detail_page(loader, id)` の `Ok` はそのまま返す。`Output`
/// （`Option<Item>`）が `None`（未知の id、404 相当）の場合は
/// `detail_page(None)` の既存契約どおり描画する（見つからない、を
/// `Error` として扱わない）。`Err(_)` のみ値に触れず [`loader_error_view`]
/// へ変換する。
pub fn resolve_detail_node<D>(loader: &D, id: &str) -> Node
where
    D: Loader<Input = String, Output = Option<Item>>,
{
    match assemble_detail_page(loader, &id.to_string()) {
        Ok(node) => node,
        Err(_) => loader_error_view(),
    }
}

/// CSR 用の一覧ページ HTML を生成する純粋関数（`mount_csr` の中核）。
///
/// [`DemoItemsLoader`]（参照 loader、`Error = Infallible`）を
/// [`resolve_list_node`] 経由で解決し `fandhe_frontend_core::render` を呼ぶ。
/// SSR/SSG（`fandhe-frontend-server`、TASK-6.1c）が同一の `fandhe_frontend_app::Loader` 契約
/// （`assemble_list_page` → `list_page`）を同一入力で解決した場合と文字列
/// 完全一致することを、CSR が SSR/SSG と同一関数を呼ぶという REQ-6 の
/// 受け入れ基準として保証する（`docs/api/hydration-api.md` 第 3.1 節・
/// `docs/design/loader-trait-design.md`）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_wasm_client::render_list_page_html;
/// use fandhe_frontend_app::{list_page, demo_items};
/// use fandhe_frontend_core::render;
///
/// assert_eq!(
///     render_list_page_html(),
///     render(&list_page(&demo_items()))
/// );
/// ```
pub fn render_list_page_html() -> String {
    fandhe_frontend_core::render(&resolve_list_node(&DemoItemsLoader))
}

/// CSR 用の詳細ページ HTML を生成する純粋関数。[`render_list_page_html`] と
/// 同様、[`DemoItemDetailLoader`] を [`resolve_detail_node`] 経由で解決し
/// `fandhe_frontend_core::render` を呼ぶ。該当 `id` が存在しない場合は
/// `fandhe_frontend_app::detail_page` の 404 相当ノードを返す（呼び出し元での
/// `panic!` を避ける、`.claude/rules/coding-rust.md`）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_wasm_client::render_detail_page_html;
///
/// let html = render_detail_page_html("1");
/// assert!(html.contains("Rust 製フロントエンド基盤の構想"));
/// ```
pub fn render_detail_page_html(id: &str) -> String {
    fandhe_frontend_core::render(&resolve_detail_node(&DemoItemDetailLoader, id))
}

/// 指定 `id` の詳細ページのノード木から、[`HYDRATE_ATTR`] を持つ要素の値を
/// [`fandhe_frontend_core::find_attr_values`] で列挙する。
///
/// DOM 非依存の純粋関数のため wasm ビルドを介さずネイティブテスト可能
/// （`wasm-client/tests/hydration_targets.rs`）。実 DOM 上でのハイドレーション
/// 配線（`wire_hydrate_targets`、wasm32 配線層）は、本関数と同じ属性名契約
/// （[`HYDRATE_ATTR`]）を使って `web_sys::Element::query_selector_all` で
/// 実要素を検索する。両者は同じ属性名定数を共有することで、対象特定ロジックの
/// 契約が単一箇所に保たれる。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_wasm_client::{find_hydrate_target_kinds, LIKE_HYDRATE_VALUE};
///
/// assert_eq!(find_hydrate_target_kinds("1"), vec![LIKE_HYDRATE_VALUE.to_string()]);
/// assert!(find_hydrate_target_kinds("missing-id").is_empty());
/// ```
pub fn find_hydrate_target_kinds(id: &str) -> Vec<String> {
    let tree = resolve_detail_node(&DemoItemDetailLoader, id);
    fandhe_frontend_core::find_attr_values(&tree, HYDRATE_ATTR)
}

/// 一覧ページのノード木から `data-nav` 属性値を [`fandhe_frontend_core::find_nav_targets`]
/// で列挙する。`wasm-client` 側のクライアントルーティング配線はイシュー #405
/// で非採用確定（`docs/policy/intentional-non-adoption.md` §3.19）。配線は
/// `fandhe-frontend-wasm-full` の `nav`（`wasm-full/src/nav.rs`）のみが実装し、本関数は
/// 将来の再評価トリガー充足時に備えた対象特定契約として維持する。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_wasm_client::find_list_nav_targets;
///
/// let targets = find_list_nav_targets();
/// assert!(targets.contains(&"/items/1".to_string()));
/// ```
pub fn find_list_nav_targets() -> Vec<String> {
    let tree = resolve_list_node(&DemoItemsLoader);
    fandhe_frontend_core::find_nav_targets(&tree)
}

// ---------------------------------------------------------------------
// wasm32 配線本体: 実 DOM（web-sys）を操作するのはこのモジュールに限定する。
// native の `cargo test -p fandhe-frontend-wasm-client` にはコンパイル対象外
// （wasm-full/src/events.rs の wiring モジュールと同じ切り分け方針）。
// `wasm-bindgen-exports` feature には依存しない（イシュー #403: `wasm-full`
// が `default-features = false` で依存した状態からも [`wire_hydrate_targets`]
// を呼べるようにするため、`#[wasm_bindgen]` エクスポート面と本体を分離する）。
// ---------------------------------------------------------------------
#[cfg(target_arch = "wasm32")]
mod hydrate_dom {
    use super::{HYDRATE_ATTR, LIKE_HYDRATE_VALUE};
    use crate::registry;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::JsValue;
    use web_sys::{Element, Event};

    /// REQ-6 受け入れ基準の中核 API。`root` 配下の**サーバー出力済み DOM
    /// を再構築せず**（`set_inner_html` 等を一切呼ばない、不変条件 2）、
    /// 既存要素へイベントリスナーを後付けする。
    ///
    /// `registry_key` はクロージャの寿命管理（[`registry::replace_handles`]）
    /// の単位。REQ-6 デモ（[`crate::wiring::hydrate`]、feature
    /// `wasm-bindgen-exports`）は `root_id` をそのままキーとして渡す。
    /// `fandhe-frontend-wasm-full`（`wasm-full/src/nav.rs::render_route`）は
    /// 遷移完了後に `root` 要素の `id`（実運用 `app-root`）をキーとして渡し、
    /// 別 wasm インスタンス・別 registry（本クレートのデモ用エクスポートとは
    /// キー空間・呼び出し元が異なる）として衝突なく共存する。
    ///
    /// ハイドレーション対象は [`HYDRATE_ATTR`] を持つ子孫要素を
    /// `query_selector_all` で特定する（純粋ロジック層
    /// [`super::find_hydrate_target_kinds`] と同一の属性名契約）。値が
    /// [`LIKE_HYDRATE_VALUE`] の要素にのみ `click` リスナーを登録し、
    /// ハンドラ内では `class_list`（`DomTokenList::toggle`）のみを操作する
    /// （`set_text_content`/`class_list` に限定、不変条件 3）。
    ///
    /// クロージャは [`registry::replace_handles`] が `registry_key` 単位で
    /// 保持する（`closure.forget()` は使わない、`docs/api/hydration-api.md`
    /// 判断 4）。同一キーへの再呼び出しは旧ハンドルを解除してから差し替える
    /// ため、遷移のたびに呼んでもリスナー・Closure は現存 DOM 分に有界。
    ///
    /// # Errors
    ///
    /// `query_selector_all` / イベントリスナー登録が失敗した場合に `Err`
    /// を返す。呼び出し元（`wasm-full::nav::render_route` 等）は fail-safe
    /// として `Err` でも遷移自体は成立させ、警告ログのみに留めることを
    /// 想定する。
    pub fn wire_hydrate_targets(registry_key: &str, root: &Element) -> Result<(), JsValue> {
        let selector = format!("[{HYDRATE_ATTR}]");
        let targets = root
            .query_selector_all(&selector)
            .map_err(|_| JsValue::from_str("query_selector_all failed"))?;

        let mut handles = Vec::new();
        for i in 0..targets.length() {
            let Some(node) = targets.get(i) else {
                continue;
            };
            let Ok(element) = node.dyn_into::<Element>() else {
                continue;
            };
            let kind = element.get_attribute(HYDRATE_ATTR).unwrap_or_default();
            if kind != LIKE_HYDRATE_VALUE {
                // v1 最小スコープでは「いいね」ボタン以外の data-hydrate 値は
                // 未対応（`docs/api/hydration-api.md` 第 3.1 節）。
                continue;
            }

            let target_for_closure = element.clone();
            let closure = Closure::<dyn FnMut(Event)>::new(move |_event: Event| {
                // ハンドラ内 DOM 更新は class_list（DomTokenList）に限定する
                // （set_inner_html 等の再構築系 API を呼ばない不変条件 2・3）。
                let _ = target_for_closure.class_list().toggle("liked");
            });
            match element
                .add_event_listener_with_callback("click", closure.as_ref().unchecked_ref())
            {
                Ok(()) => {
                    handles.push(registry::Handle::new(element, "click", closure));
                }
                Err(_) => {
                    // 部分失敗時の孤立防止: この呼び出し内で既に登録済みの
                    // DOM リスナーをここで解除してから Err を返す
                    // （ローカル handles の Drop だけに任せると、Closure は
                    // 破棄されるのに DOM 側リスナーだけ残ってしまう）。
                    // 既存レジストリ（前回までの呼び出し分）には触れない。
                    registry::rollback_partial_handles(handles);
                    return Err(JsValue::from_str("add_event_listener_with_callback failed"));
                }
            }
        }

        registry::replace_handles(registry_key, handles);
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
pub use hydrate_dom::wire_hydrate_targets;

// ---------------------------------------------------------------------
// wasm32 配線層（`#[wasm_bindgen]` エクスポート面）: REQ-6 デモ用の
// `hydrate`/`mount_csr` をここでのみ公開する。
// ---------------------------------------------------------------------
// イシュー #345: `fandhe-frontend-wasm-full` が本クレートを rlib として依存し
// `BindingTable`/`keyed_diff`/`keyed_dom`（DOM 依存だが `#[wasm_bindgen]`
// ではない通常の Rust API）のみを消費する。`wiring::hydrate`/`mount_csr`
// は REQ-6（本クレート独自の最小ハイドレーション CSR デモ、#48）向けの
// `#[wasm_bindgen]` エクスポートであり、`wasm-full` 側にも同名の
// `#[wasm_bindgen] pub fn hydrate`/`mount`（`entry.rs`）が存在するため、
// 両クレートを 1 つの wasm バイナリへ静的リンクすると
// `__wbindgen_describe_hydrate`/`hydrate` のシンボルが重複しリンクエラーに
// なる（`wasm-bindgen` の "describe" シンボルはクレートで名前空間分離され
// ない）。`wasm-bindgen-exports` feature（既定 on）でこの 2 エクスポートを
// 切り離せるようにし、`wasm-full/Cargo.toml` は
// `default-features = false` で依存することでこの衝突を避ける
// （本クレートを単体で使う既存の利用者には影響しない、既定 on のまま）。
// イシュー #403: 配線本体は [`wire_hydrate_targets`]（`wasm-bindgen-exports`
// feature 非依存）へ切り出したため、ここでは `#[wasm_bindgen]` によるラップ
// のみを行う。
#[cfg(all(target_arch = "wasm32", feature = "wasm-bindgen-exports"))]
mod wiring {
    use wasm_bindgen::prelude::*;
    use web_sys::{Document, Element};

    /// `window().document()` を解決する。いずれかが取得できない環境
    /// （テストランナーの合成 DOM 以外の非ブラウザ実行等）では `Err` を返す。
    /// エラー文字列は固定の英語文言とし、内部状態を含めない（不変条件 6）。
    fn document() -> Result<Document, JsValue> {
        web_sys::window()
            .ok_or_else(|| JsValue::from_str("window is unavailable"))?
            .document()
            .ok_or_else(|| JsValue::from_str("document is unavailable"))
    }

    /// 指定 `root_id` のルート要素を取得する。存在しない場合は `Err`
    /// （呼び出し元へ内部情報を含まない固定文言で伝える、不変条件 6）。
    fn get_root(root_id: &str) -> Result<Element, JsValue> {
        document()?
            .get_element_by_id(root_id)
            .ok_or_else(|| JsValue::from_str("root element not found"))
    }

    /// REQ-6 デモ用エクスポート。[`super::wire_hydrate_targets`]（配線本体）を
    /// `root_id` をそのまま registry キーとして呼ぶ薄いラッパー
    /// （`#[wasm_bindgen]` 展開面のみをここに閉じる、イシュー #403）。
    ///
    /// # Errors
    ///
    /// `root_id` に対応する要素が存在しない場合、または `query_selector_all`
    /// / イベントリスナー登録が失敗した場合に `Err` を返す。
    #[wasm_bindgen]
    pub fn hydrate(root_id: &str) -> Result<(), JsValue> {
        let root = get_root(root_id)?;
        super::wire_hydrate_targets(root_id, &root)
    }

    /// CSR エントリポイント。[`super::render_list_page_html`]（純粋ロジック層、
    /// SSR/SSG と同一関数の呼び出し結果）を `root_id` 要素へ `set_inner_html`
    /// で反映する。REQ-6 の「CSR が SSR/SSG と同一関数を呼び `innerHTML` へ
    /// 反映すること」という受け入れ基準に対応する CSR 経路そのものであり、
    /// `hydrate()`（不変条件 2）とは異なり本関数は意図的に DOM を構築する
    /// （初回マウント時のみ呼ばれる想定で、`hydrate()` の対象にはならない）。
    ///
    /// # Errors
    ///
    /// `root_id` に対応する要素が存在しない場合に `Err` を返す。
    #[wasm_bindgen]
    pub fn mount_csr(root_id: &str) -> Result<(), JsValue> {
        let root = get_root(root_id)?;
        root.set_inner_html(&super::render_list_page_html());
        Ok(())
    }
}

#[cfg(all(target_arch = "wasm32", feature = "wasm-bindgen-exports"))]
pub use wiring::{hydrate, mount_csr};
