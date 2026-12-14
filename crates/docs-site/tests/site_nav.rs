//! `site/nav.toml`（実マニフェスト）と既存 docs 資産のドリフト検知テスト。
//!
//! 登録ページの網羅・サブセット外構文の残存によるレンダリング崩れ無し・
//! 内容不変更のうち、機械的に検証できる部分（パース成功・ページ登録数と
//! path・source 実在・ブロックレベルのレンダリング健全性）を本テストで
//! 担保する。
//!
//! `site/index.md` は存在すれば厳格検証（他ページと同様に `render_markdown` の
//! 健全性を確認）し、存在しなければ他ページの検証のみに縮退する。

use std::path::{Path, PathBuf};

use fandhe_frontend_core::Node;
use fandhe_frontend_docs_site::blocks;
use fandhe_frontend_docs_site::markdown::render_markdown;
use fandhe_frontend_docs_site::nav::{parse_nav, validate_sources, Nav};

/// `CARGO_MANIFEST_DIR`（`crates/docs-site`）から repo_root を解決する。
/// テストフィクスチャがクレート内に閉じず repo_root 配下の実ファイルを
/// 参照するため、`crates/docs-site` の 2 階層上を repo_root とみなす
/// （`Cargo.toml` の `members = ["crates/*"]` 構成に対応）。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo_root should resolve from CARGO_MANIFEST_DIR")
}

fn load_nav() -> Nav {
    let path = repo_root().join("site/nav.toml");
    let input = std::fs::read_to_string(&path).expect("site/nav.toml should be readable");
    parse_nav(&input).expect("site/nav.toml should conform to the fail-closed TOML subset")
}

#[test]
fn site_nav_parses_successfully() {
    let nav = load_nav();
    assert_eq!(nav.site.title, "fandhe-frontend");
    assert_eq!(nav.site.base_path, "/fandhe-frontend");
}

/// Primitives（`fandhe-frontend-headless-ui`）セクションは
/// Examples の後・Themes の前に並ぶ（設計 §2「Primitives → Themes」）。
#[test]
fn site_nav_registers_eight_sections_with_expected_titles() {
    let nav = load_nav();
    let titles: Vec<&str> = nav.sections.iter().map(|s| s.title.as_str()).collect();
    // Blocks セクション（shadcn/ui Blocks 相当の既存部品合成例）は Themes の直後・
    // API Reference の直前、Wireframes セクション
    // （`fandhe-frontend-wireframe-ui` の部品ページ）は Blocks の直後・
    // API Reference の直前に並ぶ（計 8 セクション）。
    assert_eq!(
        titles,
        vec![
            "Getting Started",
            "Guides",
            "Examples",
            "Primitives",
            "Themes",
            "Blocks",
            "Wireframes",
            "API Reference"
        ]
    );
}

/// イシュー #1010: `[[section]].index_path` が全セクションに宣言され、
/// 各値が期待どおりであることを固定する（`nav.rs` のパース時点で
/// `index_path` は当該セクション配下ページの `path` と完全一致すること
/// 自体は既に保証されているため、本テストは「値のドリフト」検知に限定する）。
///
/// イシュー #1018 でセクション名を「Components」から「Themes」へ改称し、
/// `index_path` を `/components/pre-styled-ui/` から `/themes/` へ移行した
/// （Primitives = `fandhe-frontend-headless-ui` との対称構成、
/// docs/design/docs-site-primitives-themes-split.md §3 参照）。旧 URL は
/// `site/redirects.toml` で互換維持する。イシュー #1021 で Primitives
/// セクション自体（`/primitives/`）が新設され、6 セクションになった。
#[test]
fn site_nav_declares_index_path_for_every_section() {
    let nav = load_nav();
    let actual: Vec<(&str, &str)> = nav
        .sections
        .iter()
        .map(|s| (s.title.as_str(), s.index_path.as_str()))
        .collect();
    assert_eq!(
        actual,
        vec![
            ("Getting Started", "/"),
            ("Guides", "/guides/"),
            ("Examples", "/examples/"),
            ("Primitives", "/primitives/"),
            ("Themes", "/themes/"),
            ("Blocks", "/blocks/"),
            ("Wireframes", "/wireframes/"),
            ("API Reference", "/api/"),
        ]
    );
}

/// 受け入れ条件 1: 利用者向けドキュメントがサイト生成対象として登録されている
/// （トップ・Getting Started・Guides・Examples〔概説 + サンプル README〕・
/// API Reference〔`docs/api/*.md`〕・Themes 索引 `site/themes.md`・
/// `site/themes/<kebab>.md` の部品ページ・Guides / API Reference の
/// セクショントップページ `site/guides.md` / `site/api.md`）。
///
/// 部品ページ側は件数・代表エントリの spot-check に留め、台帳との三方突合・
/// 充足率計測は別テストの責務とする。部品ページの `source`/`path` は
/// `site/themes/<kebab>.md` / `/themes/<kebab>/`、索引ページは
/// `site/themes.md` / `/themes/` で、`/components/` 配下の本体ページは 0 件。
#[test]
fn site_nav_registers_all_pages_with_expected_paths() {
    let nav = load_nav();
    // `nav.all_pages()`（唯一の正規走査経路）で数える。
    let pages: Vec<(&str, &str)> = nav
        .all_pages()
        .map(|p| (p.source.as_str(), p.path.as_str()))
        .collect();

    // Blocks セクションは block ごとに本テストを書き換える運用が破綻するため、
    // Blocks 分のページ数は `blocks::all_blocks()`（唯一の正）から導出する。
    // Blocks 以外の合計ページ数は 286 で固定（イシュー #4401 で Guides に CSR ランタイム移行ガイドが加わり 285 → 286）する（内訳
    // 〔Getting Started / Guides / Examples / Primitives / Themes /
    // Wireframes / API Reference〕の増減履歴はコミット履歴を参照する）。
    let expected_blocks_page_count = blocks::all_blocks().len() + 1; // + 索引ページ
    let non_blocks_page_count = pages.len() - expected_blocks_page_count;
    assert_eq!(
        non_blocks_page_count,
        286,
        "expected 286 non-/blocks/ pages, got {non_blocks_page_count} \
         (total={}, blocks={expected_blocks_page_count})",
        pages.len()
    );

    // `/wireframes/` 配下は索引ページ（`/wireframes/` 自身）1 件 + 個別部品ページ
    // 49 件の計 50 件。部品が増えたら件数と下のメッセージの列挙を更新する。
    let wireframes_pages: Vec<&(&str, &str)> = pages
        .iter()
        .filter(|(_, path)| path.starts_with("/wireframes/"))
        .collect();
    assert_eq!(
        wireframes_pages.len(),
        50,
        "expected 50 /wireframes/ pages (index + annotation + grid + divider + stack + link + rich-text + paragraph + button + select + radio + switch + checkbox + textarea + slider + frame + tag + input + question + ratings + calendar + file-drop + text + tabs + stepper + nav-item + accordion + pagination + cursor + menu + breadcrumbs + tooltip + toast + alert + progress + spinner + modal + avatar + counter + emoji + stat + chart + image + card-basic + map + media + list + table + icon + brand), got {wireframes_pages:?}"
    );
    assert!(
        pages.contains(&("site/wireframes.md", "/wireframes/")),
        "nav.toml is missing the Wireframes index page"
    );

    // `/blocks/` 配下のページ件数は `blocks::all_blocks()`（唯一の正）から導出し、
    // 個別 block ごとの存在検証は `crates/docs-site/tests/blocks_nav.rs` の三方突合
    // （nav.toml ⇔ `blocks::all_blocks()` ⇔ `site/blocks/*.md`）へ委譲する。
    let blocks_pages: Vec<&(&str, &str)> = pages
        .iter()
        .filter(|(_, path)| path.starts_with("/blocks/"))
        .collect();
    assert_eq!(
        blocks_pages.len(),
        expected_blocks_page_count,
        "expected {expected_blocks_page_count} /blocks/ pages (registry \
         {} block(s) + 1 index), got {blocks_pages:?}",
        blocks::all_blocks().len()
    );
    assert!(
        pages.contains(&("site/blocks.md", "/blocks/")),
        "nav.toml is missing the Blocks index page"
    );

    // `/primitives/` 配下は部品ページ 75 件 + 索引ページ（`/primitives/` 自身）1 件の 76 件。
    let primitives_pages: Vec<&(&str, &str)> = pages
        .iter()
        .filter(|(_, path)| path.starts_with("/primitives/"))
        .collect();
    assert_eq!(
        primitives_pages.len(),
        76,
        "expected 76 /primitives/ pages (75 部品 + 1 索引), got {primitives_pages:?}"
    );
    let source_based_primitive_pages = pages
        .iter()
        .filter(|(source, _)| source.starts_with("site/primitives/"))
        .count();
    assert_eq!(
        source_based_primitive_pages, 75,
        "expected 75 pages sourced from site/primitives/"
    );
    assert!(
        pages.contains(&("site/primitives.md", "/primitives/")),
        "nav.toml is missing the Primitives index page"
    );
    // 代表 2 件（Themes 対応ページを持たない部品を含む）で (source, path) の
    // 一致を spot-check する。
    for expected_pair in [
        ("site/primitives/accordion.md", "/primitives/accordion/"),
        ("site/primitives/field.md", "/primitives/field/"),
    ] {
        assert!(
            pages.contains(&expected_pair),
            "nav.toml is missing expected primitive page {expected_pair:?}"
        );
    }

    // 索引ページ自体も `/themes/` へ移設済みで、
    // `/components/` 配下に残る本体ページは 0 件（旧 URL はすべて
    // site/redirects.toml でリダイレクト）。
    let component_index_pages: Vec<&(&str, &str)> = pages
        .iter()
        .filter(|(_, path)| path.starts_with("/components/"))
        .collect();
    assert_eq!(
        component_index_pages.len(),
        0,
        "expected 0 /components/ pages (all migrated to /themes/), got {component_index_pages:?}"
    );

    // `/themes/` 配下は部品ページ 123 件 + 索引ページ（`/themes/` 自身）1 件の 124 件。
    let themes_pages: Vec<&(&str, &str)> = pages
        .iter()
        .filter(|(_, path)| path.starts_with("/themes/"))
        .collect();
    assert_eq!(
        themes_pages.len(),
        124,
        "expected 124 /themes/ pages (123 部品 + 1 索引), got {themes_pages:?}"
    );

    let source_based_component_pages = pages
        .iter()
        .filter(|(source, _)| source.starts_with("site/themes/"))
        .count();
    assert_eq!(
        source_based_component_pages, 123,
        "expected 123 pages sourced from site/themes/"
    );

    // 代表 3 件で (source, path) の一致を spot-check する（台帳・レジストリ
    // との三方突合は別テストの責務）。
    for expected_pair in [
        ("site/themes/button.md", "/themes/button/"),
        // Demo なしスタブ（showcase レジストリ未登録の 11 件の 1 つ）。
        ("site/themes/toggle.md", "/themes/toggle/"),
        // charts mod に内包される Charts カテゴリの代表。
        ("site/themes/bar-chart.md", "/themes/bar-chart/"),
    ] {
        assert!(
            pages.contains(&expected_pair),
            "nav.toml is missing expected component page {expected_pair:?}"
        );
    }

    let expected = vec![
        ("site/index.md", "/"),
        ("docs/guides/quickstart.md", "/getting-started/quickstart/"),
        ("site/guides.md", "/guides/"),
        (
            "docs/guides/component-authoring.md",
            "/guides/component-authoring/",
        ),
        ("docs/guides/embedding-guide.md", "/guides/embedding-guide/"),
        (
            "docs/guides/view-transitions.md",
            "/guides/view-transitions/",
        ),
        ("docs/guides/npm-asset-build.md", "/guides/npm-asset-build/"),
        ("docs/guides/examples.md", "/examples/"),
        ("examples/ssr-routing/README.md", "/examples/ssr-routing/"),
        ("examples/ssg-blog/README.md", "/examples/ssg-blog/"),
        (
            "examples/dist-server-docker/README.md",
            "/examples/dist-server-docker/",
        ),
        (
            "examples/interactive-view-transitions/README.md",
            "/examples/interactive-view-transitions/",
        ),
        (
            "examples/headless-pre-styled-ui/README.md",
            "/examples/headless-pre-styled-ui/",
        ),
        ("site/themes.md", "/themes/"),
        ("site/api.md", "/api/"),
        ("docs/api/component-api.md", "/api/component-api/"),
        ("docs/api/app-api.md", "/api/app-api/"),
        ("docs/api/interactive-api.md", "/api/interactive-api/"),
        ("docs/api/hydration-api.md", "/api/hydration-api/"),
        (
            "docs/api/hydration-state-format.md",
            "/api/hydration-state-format/",
        ),
        (
            "docs/api/router-path-matching.md",
            "/api/router-path-matching/",
        ),
        ("docs/api/server-api.md", "/api/server-api/"),
        ("docs/api/headless-ui-api.md", "/api/headless-ui-api/"),
        ("docs/api/pre-styled-ui-api.md", "/api/pre-styled-ui-api/"),
        (
            "docs/api/pre-styled-recipe-api.md",
            "/api/pre-styled-recipe-api/",
        ),
    ];
    // `expected` は path/source の宣言内容そのものを厳格検証する部分集合で、
    // 個別に `contains` で照合する（総数チェックは冒頭の各アサーションが担う）。
    for expected_pair in &expected {
        assert!(
            pages.contains(expected_pair),
            "nav.toml is missing expected page {expected_pair:?}"
        );
    }
}

#[test]
fn site_nav_has_no_duplicate_paths_or_sources() {
    let nav = load_nav();
    let mut seen_paths = std::collections::BTreeSet::new();
    let mut seen_sources = std::collections::BTreeSet::new();
    // `nav.all_pages()`（唯一の正規走査経路）で走査する。
    // `section.pages` を直接走査すると `[[section.group]]` 配下のページが
    // 対象から漏れ、グループ配下のページで重複検知が沈黙する。
    for page in nav.all_pages() {
        assert!(
            seen_paths.insert(page.path.clone()),
            "duplicate page.path: {}",
            page.path
        );
        assert!(
            seen_sources.insert(page.source.clone()),
            "duplicate page.source: {}",
            page.source
        );
    }
}

/// `site/index.md` を除く 11 source は #465〜#469 マージ済みの時点で必ず
/// repo_root 配下に実在する（#472 に依存しない既存資産）。
#[test]
fn site_nav_sources_other_than_site_index_exist() {
    let root = repo_root();
    let nav = load_nav();
    // `nav.all_pages()`（唯一の正規走査経路）で走査する。
    // `section.pages` を直接走査すると `[[section.group]]` 配下のページが
    // 対象から漏れ、グループ配下のページで実在確認が沈黙する。
    for page in nav.all_pages() {
        if page.source == "site/index.md" {
            continue;
        }
        let full_path = root.join(&page.source);
        assert!(
            full_path.is_file(),
            "expected source file to exist: {}",
            page.source
        );
    }
}

/// `site/index.md`（#472）が既にマージされていれば、`validate_sources` は
/// 全ページを対象に成功しなければならない。未マージであれば本テストは
/// 早期リターンし、他 11 ページ分の検証は上記テストに委ねる。#472 マージ後は
/// 本テストが自動的に全件厳格検証へ切り替わる。
#[test]
fn site_nav_validate_sources_covers_all_pages_once_site_index_exists() {
    let root = repo_root();
    if !root.join("site/index.md").is_file() {
        // #472（site/index.md 新設）が未マージ。フォールバックとして
        // 他 11 ページの実在確認は site_nav_sources_other_than_site_index_exist
        // が担保する。
        return;
    }
    let nav = load_nav();
    validate_sources(&nav, &root)
        .expect("all page.source entries should exist once site/index.md is present");
}

/// 受け入れ条件 2: サブセット外構文の残存によるレンダリング崩れがない。
///
/// `render_markdown` はブロックレベル解釈のみを担う（インライン構文は
/// #467 が別途差し替える契約、`markdown.rs` の `inline_nodes` 参照）ため、
/// 本テストはブロック構造の健全性（先頭が見出しであること・フェンス
/// コードの閉じ忘れがテキストノードに漏れ出していないこと）のみを確認する。
#[test]
fn every_existing_source_renders_without_fence_leakage_and_starts_with_a_heading() {
    let root = repo_root();
    let nav = load_nav();
    // `nav.all_pages()`（唯一の正規走査経路）で走査する。
    // `section.pages` を直接走査すると `[[section.group]]` 配下のページ
    // （部品ページ）が対象から漏れ、レンダリング健全性検証が沈黙する。
    for page in nav.all_pages() {
        let full_path = root.join(&page.source);
        if !full_path.is_file() {
            // site/index.md が未マージの場合はスキップ（#472 依存）。
            continue;
        }
        let input = std::fs::read_to_string(&full_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", page.source));
        // トップページの本文はすべて `landing::render` が生成する（#3612〜#3614 で
        // 旧 `site/index.md` の節を移した）ため、原稿が空であることを許容する。
        if page.path == "/" && input.trim().is_empty() {
            continue;
        }
        let blocks = render_markdown(&input);
        assert!(
            !blocks.is_empty(),
            "{} rendered to an empty block list",
            page.source
        );
        assert!(
            is_heading(&blocks[0]),
            "{} does not start with a heading (H1 expected as the page title)",
            page.source
        );
        for block in &blocks {
            assert!(
                !contains_unclosed_fence_marker(block),
                "{} contains a stray ``` marker in rendered text, likely an unclosed fence",
                page.source
            );
        }
    }
}

fn is_heading(node: &Node) -> bool {
    matches!(
        node,
        Node::Element { tag, .. } if matches!(*tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
    )
}

/// テキストノードに ``` （フェンス開始/終了マーカー）がそのまま残っていないか
/// 再帰的に確認する。閉じ忘れたフェンスはブロックパーサが段落テキストとして
/// フォールバックするため、マーカー文字列がテキストノードに漏れ出る形で検知できる。
fn contains_unclosed_fence_marker(node: &Node) -> bool {
    match node {
        Node::Text(s) => s.contains("```"),
        Node::RawHtml(_) => false,
        Node::Element { children, .. } => children.iter().any(contains_unclosed_fence_marker),
    }
}

/// イシュー #955（設計 `docs/design/docs-site-api-reference-split.md` §3-3）:
/// `docs/internal/` は内部設計メモ置き場であり、サイト非出力を「nav 未登録」
/// だけで構造的に担保する契約（除外リスト・後付けフィルタは設けない、
/// 同文書 §4 A05）。本テストは `docs/internal/*.md` を実ディレクトリ走査で
/// 列挙し、どのファイルも `nav.all_pages()` の `source` と一致しないこと、
/// および逆方向（どの登録済み `source` も `docs/internal/` 配下を指さない
/// こと）を双方向に固定する。将来 `docs/internal/` へファイルが追加されても
/// 本テストは走査ベースのため自動的に対象へ含まれ、誤って nav へ登録された
/// 瞬間にリポジトリが public である以上サイト経由で公開されてしまう回帰を
/// fail-closed に検知する。
#[test]
fn docs_internal_notes_are_never_registered_in_nav() {
    let root = repo_root();
    let internal_dir = root.join("docs/internal");
    assert!(
        internal_dir.is_dir(),
        "docs/internal/ should exist as the internal design-notes directory (design doc §3-3)"
    );

    let mut internal_sources = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&internal_dir)
        .unwrap_or_else(|e| panic!("failed to read docs/internal/: {e}"))
    {
        let entry = entry.unwrap_or_else(|e| panic!("failed to read docs/internal/ entry: {e}"));
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("md") {
            continue;
        }
        let relative = path
            .strip_prefix(&root)
            .expect("docs/internal/ entries should be under repo_root")
            .to_str()
            .expect("docs/internal/ entry path should be valid UTF-8")
            .replace('\\', "/");
        internal_sources.insert(relative);
    }
    assert!(
        !internal_sources.is_empty(),
        "docs/internal/ should contain at least the known implementation-notes files \
         (headless-ui-implementation-notes.md / pre-styled-ui-implementation-notes.md / \
         pre-styled-recipe-implementation-notes.md); an empty directory likely signals a \
         layout change this test was not updated for"
    );

    let nav = load_nav();
    let registered_sources: std::collections::BTreeSet<&str> =
        nav.all_pages().map(|p| p.source.as_str()).collect();

    for internal_source in &internal_sources {
        assert!(
            !registered_sources.contains(internal_source.as_str()),
            "docs/internal/ note {internal_source} must never be registered in site/nav.toml \
             (design doc §3-3: sites non-publication is guaranteed solely by nav non-registration; \
             the repository is public, so registering this would publish it via the docs site)"
        );
    }

    for source in &registered_sources {
        assert!(
            !source.starts_with("docs/internal/"),
            "site/nav.toml registers {source} under docs/internal/, which must stay unregistered \
             (design doc §3-3 / §4 A05)"
        );
    }
}
