//! `fandhe-frontend-docs-site` のライブラリ入口。
//!
//! 公式 docs サイト（自前 SSG ドッグフーディング）のページ生成ロジックを束ねるクレート。
//! バイナリ本体（`src/main.rs`）は [`build::build_site`] / `build_site_with` を呼ぶ薄いラッパーで、
//! 統合テスト（`tests/`）から `layout` / `markdown` / `nav` の各モジュールを直接検証
//! できるように `[lib]` ターゲットを併設する。crate 外部への公開・配布は
//! 行わない（`Cargo.toml` の `publish = false`）。
//!
//! - [`layout`] — docs レイアウトコンポーネント
//! - [`markdown`] — Markdown ブロック構文 → Node 木レンダラ
//! - [`nav`] — `site/nav.toml` のパース・サイドバー / 前後ナビ生成
//! - [`linkcheck`]: `.md` リンクのサイト内パスへの書き換え・内部リンク突合検証
//! - [`build`]: `nav.toml` 読込 → ページ組み立て → linkcheck →
//!   `generate_pages()` 書き出し → アセットコピーの一連のビルドパイプライン本体
//! - [`showcase`]: pre-styled-ui コンポーネントを実レンダリングして掲載する
//!   UI ショーケースページの Rust 生成コンテンツと専用 CSS
//!   （`StyleSheet` 経由）。Markdown パイプラインの後段で [`build`] が
//!   `page.path` 照会により合成する
//! - [`component_page`][]: 部品ページ（`/themes/<kebab>/`）の雛形レンダラ。
//!   [`showcase`] の部品単位デモを「Demo」節として受け取り、
//!   Features/Anatomy/API Reference/Examples/Accessibility と合わせた 6 節
//!   （H2 固定）へ組み立て直す。Anatomy・`data-*` 属性表・CSS 変数表は
//!   headless-ui/pre-styled-ui の出力から機械導出し、[`build`] は `page.path`
//!   照会をこのモジュール経由に切り替える（索引ページ `showcase::PAGE_PATH` は
//!   Rust 生成コンテンツを持たず `None` を返す）
//! - [`component_page_specs_948`] — Typography / Utilities / Charts 系ほか 28 ページ分の
//!   `ComponentPageSpec` 原稿データ。[`component_page`] の `SPEC_TABLES` から他カテゴリ
//!   （[`component_specs`] / `component_specs_nav_data` / `component_specs_overlay`）
//!   と並列に集約される（コンフリクト最小化のため、担当単位（イシュー番号）ごとの
//!   フラットな別モジュールに分離する方式。§9 参照）
//! - [`admonition`]: `> [!NOTE]` 等の admonition 構文（[`markdown`] が検出し
//!   pre-styled-ui の alert 部品で描画する）が参照する専用 CSS の組み立てと、
//!   ページが admonition を含むかどうかの判定
//! - [`site_theme`]: サイト骨格（ヘッダー・3 カラム grid・サイドバー・本文
//!   タイポグラフィ・toc・前後ナビ）が使う CSS（`assets/site.css`）の
//!   ビルド時生成。`--fandhe-*` テーマトークンへ一本化する。右カラム目次は
//!   独立カラムで sticky 追従する
//! - [`script`]: docs サイトが出力する外部 JS 2 本（`assets/theme-init.js`・`assets/site.js`）の
//!   生成。`theme-init.js` は `<head>` 先頭で同期読み込みして FOUC を抑止し
//!   （インライン script は持たない）、テーマトグル（ダーク/ライト切替）・
//!   GitHub リンクのため docs サイトへクライアント側 JS を持ち込む
//! - [`search_index`]: ビルド時に `assets/search-index.json`
//!   （nav 登録全ページのタイトル・見出し・本文プレーンテキスト）を決定的に
//!   生成する。検索 UI が `fetch()` で遅延読み込みする契約であり、
//!   HTML へのインライン化は行わない
//! - [`redirect`] — 旧 URL 互換のリダイレクトページ生成機構（`site/redirects.toml`）。
//!   `meta refresh` + `rel=canonical` のクロームなし案内ページを [`nav::Nav`] とは
//!   独立に生成し、`search_index` / `linkcheck` / `nav.toml` ページ数契約への
//!   除外述語を持ち込まない（[`redirect`] モジュール doc 参照）
//! - [`primitives_catalog`][]: Primitives（`fandhe-frontend-headless-ui`）
//!   部品ページ（`/primitives/<kebab>/`）64 件の台帳（mod 名・path・title・
//!   カテゴリ）と基盤モジュール 9 件の一覧。headless-ui ソースとの
//!   ドリフトは `tests/primitives_catalog.rs` が fail-closed に検知する
//! - [`primitive_specs`][]: Primitives 部品ページの原稿レジストリ（`SPEC_TABLES`）。
//!   [`component_page`] が `Layer::Primitives` のとき本モジュールのみを
//!   探索する（`/themes/` 側 `component_specs` 系とは独立）
//! - [`highlight`][]: フェンスコードブロック本文のビルド時トークナイズ
//!   （Rust/TOML/HTML、外部依存ゼロ）。[`markdown`] の `parse_fence` が
//!   `<pre><code>` の子ノードを組み立てる際に呼び出し、未対応言語・
//!   トークナイズ失敗時は無色プレーン表示へフォールバックする
//! - [`blocks`][]: Blocks（`/blocks/`）セクションのレジストリ・専用レンダラ。
//!   shadcn/ui Blocks 相当の「既存部品を合成した実例」を掲載する。
//!   [`showcase`]/[`primitive_showcase`] と並ぶ第 3 の Rust 生成コンテンツ
//!   供給元だが、[`component_page`] の `generated_content`/`Layer` 経路には
//!   乗せず [`build`] から独立分岐で呼ばれる（詳細は [`blocks`] モジュール doc 参照）。
//!   専用 CSS（`assets/blocks.css`）は `crates/docs-site/tests/blocks_contract.rs` 等が固定する
//! - [`wireframes`][]: Wireframes（`/wireframes/`）セクションのレジストリ・簡略レンダラ。
//!   `fandhe-frontend-wireframe-ui`（Primitives/Themes と独立した第 3 の UI 層、
//!   SSR 専用・非インタラクティブ）の部品ページを掲載する第 4 の Rust 生成
//!   コンテンツ供給元であり、[`blocks`] と同型に [`component_page`] の
//!   `generated_content`/`Layer` 経路には乗せない（詳細は [`wireframes`] モジュール
//!   doc 参照）。専用 CSS（`assets/wireframes.css`）は
//!   `crates/docs-site/tests/wireframes_contract.rs` 等が固定する
//! - [`page_header`] — 本文先頭のパンくず付きページ見出し。
//!   [`build`] が生成節の挿入後に適用し、Markdown 由来の h1 を見出し部へ移す
//! - [`page_sections`][]: 任意ページへ Rust 生成節を差し込む汎用フック。
//!   ページパスを鍵とする登録表から生成関数を引く第 5 の Rust 生成コンテンツ
//!   供給元で、[`build`] が `render_markdown` の直後（blocks / wireframes の後）に適用する
//!
//! `fandhe-frontend-core` / `fandhe-frontend-app` / `fandhe-frontend-server` /
//! `fandhe-frontend-pre-styled-ui` / `fandhe-frontend-wireframe-ui` のみに
//! 依存し、外部クレートは追加しない
//! （`Cargo.toml` の REQ-3 非影響コメント参照）。headless 型が必要な場合は
//! pre-styled-ui のルート再エクスポート経由で得るため
//! headless-ui への直接依存は持たない。
//!
//! サイト骨格（`layout` / `nav` / `markdown` が生成する `assets/site.css` の
//! クラス名契約）は [`site_theme`] が pre-styled-ui のテーマトークンで
//! ビルド時生成する（`docs/design/docs-site-styled-ui-adoption.md` §3.4 参照）。
//! [`showcase`] の分離 CSS 方式（サイト骨格のカスケードへ影響させない適用境界）は
//! showcase/admonition 専用 CSS について維持する。
//!
//! `#![forbid(unsafe_code)]` は `crates/core` / `crates/interactive` と同様に
//! 本クレートでも維持する（`.claude/rules/coding-rust.md` の一般規約）。

#![forbid(unsafe_code)]

pub mod admonition;
pub mod blocks;
pub mod build;
pub mod category_index;
pub mod chrome_text;
pub mod code_copy;
pub mod component_index;
pub mod component_page;
pub mod component_page_specs_948;
pub mod component_specs;
pub(crate) mod component_specs_nav_data;
pub mod component_specs_overlay;
pub mod csp;
pub mod favicon;
pub mod highlight;
pub mod landing;
pub mod layout;
pub mod linkcheck;
pub mod markdown;
pub mod menu_index;
pub mod nav;
pub mod not_found;
pub mod page_header;
pub mod page_sections;
pub mod primitive_showcase;
pub mod primitive_specs;
pub mod primitives_catalog;
pub mod redirect;
pub mod script;
pub mod search_index;
pub mod section_index;
pub mod showcase;
pub mod site_footer;
pub mod site_theme;
pub mod site_version;
pub mod skip_nav;
#[cfg(test)]
mod test_scratch;
pub mod themes_catalog;
pub mod timing;
pub mod wireframes;
