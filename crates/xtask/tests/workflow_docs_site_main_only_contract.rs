//! イシュー #3927「docs-site.yml の workflow_dispatch を main に限定する」の
//! ガードと concurrency を固定する契約テスト。
//!
//! 意図的に生テキストの完全一致だけで検査する（YAML の手書き走査はしない）。
//! `docs-site.yml` の該当箇所を変えたら、本ファイルの期待文字列も更新する。
//! 固定する性質は次のとおり。
//! 1. `build` ジョブ先頭から最初の `- name: Checkout` の直前までが期待文字列と
//!    完全一致する（ガードが先頭ステップで checkout より前であることを兼ねる）。
//! 2. `concurrency:` ブロックが期待文字列と完全一致する。
//! 3. ガード失敗後に後続が動く経路（`always(`・`failure(`・`cancelled(`・
//!    `continue-on-error`・`if:`）がファイル全体に無い。
//! 4. jobs は build と deploy のみで、deploy は `needs: build` を持つ。
//! 5. ガードの `run:` を bash で実行して挙動を確認する（1 の一致後のみ）。
//!
//! `on:` ブロックは検査しない（ガードが `github.ref` を見るため）。

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// ガードの `run:` 本文（インデント 10 を除いた形）。
const GUARD_SCRIPT: &str = r#"set -euo pipefail
if [ "${DOCS_SITE_RUN_REF}" != "refs/heads/main" ]; then
  echo "::error::docs-site must run from refs/heads/main only."
  exit 1
fi
"#;

/// `  build:` から最初の `- name: Checkout` の直前まで（コメント込みの生テキスト）。
const EXPECTED_BUILD_HEAD: &str = r#"  build:
    name: "build: docs site (SSG + linkcheck)"
    runs-on: ubuntu-latest
    # クリーンな使い捨て VM でのフルコールドビルド（cache miss 時）を考慮。
    # docs-site の依存閉包は内部クレートのみ・外部依存ゼロで ci.yml test
    # ジョブより軽量なため、値 30 は self-hosted 時代から据え置く
    # （docs/ci/hosted-runner-migration.md §5）。
    timeout-minutes: 30
    steps:
      - name: "guard: main 以外からの実行を build 前に拒否（イシュー #3927）"
        # workflow_dispatch は任意のブランチ・タグを --ref に指定できる。
        # 配信の境界は環境 github-pages の branch:main 制限であり、main 以外の
        # run は deploy で拒否される（ビルド後に初めて落ちる）。dispatch した
        # ref 側の workflow ファイルが実行されるため、本ガードは境界ではなく
        # 誤操作防止と多層防御として、build を始める前に fail-closed で止める
        # （ジョブレベル if: は skip で緑に見えるため使わない）。
        # ref は env 経由で受け取り、run へ ${{ }} を直接展開しない。
        # エラー文に ref 名は出さない。契約は
        # crates/xtask/tests/workflow_docs_site_main_only_contract.rs が固定する。
        shell: bash
        env:
          DOCS_SITE_RUN_REF: ${{ github.ref }}
        run: |
          set -euo pipefail
          if [ "${DOCS_SITE_RUN_REF}" != "refs/heads/main" ]; then
            echo "::error::docs-site must run from refs/heads/main only."
            exit 1
          fi

"#;

const EXPECTED_CONCURRENCY: &str = r#"concurrency:
  # main（保護ブランチ）は固定グループ、それ以外は ref 別にして、main 以外の
  # dispatch が待機中の main の run を押し出さないようにする（#3927）。
  # `==` は大文字小文字を区別しないため使わず、`Main` 等の未保護 ref は
  # main と衝突しない。ref_protected が false になっても main 同士は
  # 同じグループのままで、直列性は保たれる。
  group: ${{ github.ref_protected && 'docs-site-pages-main' || format('docs-site-pages-{0}', github.ref) }}
  cancel-in-progress: false # Pages デプロイ中断による中途半端な公開状態を避ける
  # （他ワークフローの cancel-in-progress: true とは意図的に異なる設定）"#;

const EXPECTED_DEPLOY_HEAD: &str =
    "  deploy:\n    name: Deploy to GitHub Pages\n    needs: build\n";

fn read_workflow() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf();
    std::fs::read_to_string(root.join(".github/workflows/docs-site.yml"))
        .expect(".github/workflows/docs-site.yml の読み込みに失敗した")
}

/// `if` キー（`- if:`・引用符付き・空白付きを含む）で始まる行か。
fn is_if_key(line: &str) -> bool {
    let t = line.trim_start().trim_start_matches("- ").trim_start();
    let t = t.trim_start_matches(['"', '\'']);
    t.strip_prefix("if").is_some_and(|r| {
        r.trim_start_matches(['"', '\''])
            .trim_start()
            .starts_with(':')
    })
}

fn check_static(src: &str) -> Result<(), String> {
    // 1. build 先頭からチェックアウト直前まで。
    let start = src.find("\n  build:\n").ok_or("build ジョブが無い")? + 1;
    let end = start
        + src[start..]
            .find("      - name: Checkout")
            .ok_or("checkout が無い")?;
    if &src[start..end] != EXPECTED_BUILD_HEAD || src.matches(EXPECTED_BUILD_HEAD).count() != 1 {
        return Err("build 先頭（ガード）が期待文字列と一致しない".into());
    }
    // 2. concurrency。
    if src.matches(&format!("\n{EXPECTED_CONCURRENCY}\n")).count() != 1 {
        return Err("concurrency が期待文字列と一致しない".into());
    }
    // 3. 後続ステップを動かし続ける構文の禁止（大文字小文字を問わない）。
    let lower = src.to_lowercase();
    for n in ["always(", "failure(", "cancelled(", "continue-on-error"] {
        if lower.contains(n) {
            return Err(format!("禁止構文 {n} がある"));
        }
    }
    if src.lines().any(is_if_key) {
        return Err("`if:` で始まる行がある".into());
    }
    // 4. jobs は build / deploy のみ、deploy は needs: build。
    let jobs: Vec<&str> = src
        .lines()
        .skip_while(|l| *l != "jobs:")
        .filter(|l| {
            l.starts_with("  ")
                && l.ends_with(':')
                && l[2..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_:".contains(c))
                && !l[2..].starts_with(':')
        })
        .collect();
    if jobs != ["  build:", "  deploy:"] {
        return Err(format!("jobs が build / deploy 以外を含む: {jobs:?}"));
    }
    if src.matches(EXPECTED_DEPLOY_HEAD).count() != 1 {
        return Err("deploy が `needs: build` を持たない".into());
    }
    Ok(())
}

#[test]
fn real_workflow_matches_contract() {
    if let Err(m) = check_static(&read_workflow()) {
        panic!("docs-site.yml が契約を満たさない: {m}");
    }
}

#[test]
fn guard_script_is_embedded_in_expected_head() {
    // 挙動テストで実行する本文が、完全一致で固定した build 先頭にそのまま含まれる。
    let indented: String = GUARD_SCRIPT
        .lines()
        .map(|l| format!("          {l}\n"))
        .collect();
    assert!(EXPECTED_BUILD_HEAD.contains(&indented));
}

#[test]
fn guard_script_behavior() {
    // 静的一致を確認した後にだけ、定数の本文を実行する。
    check_static(&read_workflow()).expect("静的契約が先に満たされる必要がある");
    let marker = "ZZ-distinct-ref-name";
    let cases: [(Option<&str>, bool); 8] = [
        (Some("refs/heads/main"), true),
        (Some("refs/heads/x"), false),
        (Some("refs/tags/main"), false),
        (Some("refs/heads/Main"), false),
        (Some("refs/heads/main2"), false),
        (Some("refs/heads/ZZ-distinct-ref-name"), false),
        (Some(""), false),
        (None, false),
    ];
    for (r, ok) in cases {
        let mut cmd = Command::new("bash");
        cmd.arg("-c")
            .arg(GUARD_SCRIPT)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .stdin(Stdio::null());
        if let Some(r) = r {
            cmd.env("DOCS_SITE_RUN_REF", r);
        }
        let out = cmd.output().expect("bash を起動できない");
        assert_eq!(out.status.success(), ok, "ref={r:?}");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!text.contains(marker), "出力に ref が含まれる: {text}");
    }
}

/// 実ファイルへ変異を加えて `check_static` が拒否することを確認する。
fn assert_rejected(from: &str, to: &str) {
    let src = read_workflow();
    assert!(src.contains(from), "変異元が無い: {from}");
    assert!(
        check_static(&src.replacen(from, to, 1)).is_err(),
        "変異を見逃した: {from:?} -> {to:?}"
    );
}

#[test]
fn mutations_are_rejected() {
    // 比較の反転・exit の削除。
    assert_rejected("!= \"refs/heads/main\"", "== \"refs/heads/main\"");
    assert_rejected("  exit 1\n", "");
    // ガードの前にステップを追加。
    assert_rejected(
        "    steps:\n      - name: \"guard",
        "    steps:\n      - run: echo x\n      - name: \"guard",
    );
    // 後続ステップの無効化・常時実行。
    assert_rejected(
        "      - name: Checkout\n",
        "      - name: Checkout\n        if: always()\n",
    );
    assert_rejected(
        "      - name: Checkout\n",
        "      - name: Checkout\n        \"if\" : true\n",
    );
    // concurrency を ref のみのグループへ戻す。
    assert_rejected(
        "group: ${{ github.ref_protected && 'docs-site-pages-main' || format('docs-site-pages-{0}', github.ref) }}",
        "group: docs-site-pages-${{ github.ref }}",
    );
    // needs の削除。
    assert_rejected("    needs: build\n", "");
    // build 以外の独立ジョブの追加。
    let extra = format!(
        "{}\n  extra:\n    runs-on: ubuntu-latest\n",
        read_workflow()
    );
    assert!(check_static(&extra).is_err());
}
