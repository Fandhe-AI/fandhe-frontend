//! release.yml の `run: bash tools/ci/release-*.sh [サブコマンド]` を、スクリプトの実ファイルから
//! 展開する共有ヘルパ（イシュー #3943）。`workflow_release_expected_sha_contract.rs` と
//! `workflow_release_version_single_line_contract.rs` が `#[path]` で取り込む。
//!
//! release.yml の `run:` は固定の 1 行（`bash tools/ci/<name>.sh [固定の引数]`）にしてあり、処理の本体は
//! `tools/ci/` のスクリプトにある。既存の契約テスト（ステップ全文の固定・cargo の行の許可リスト・
//! トークンの扱い・時間の予算・変異テスト）は「ステップの `run: |` の本文」を検査する形で書かれているため、
//! 実ファイルのスクリプトを読んで `run: |` の本文へ戻した「展開済みのワークフロー」を作り、同じ検査をそのまま
//! 適用する。展開は実ファイルの内容だけから決まる（テスト側に本文のコピーを持たない）。スクリプトの本文を
//! 変えれば展開結果が変わり、固定内容との不一致で検査が落ちる。
//!
//! スクリプトの形（形そのものも検査する）:
//! - 1 行目は `#!/usr/bin/env bash`。続く行は `#` コメントか空行だけで、直後に `ROOT_CHECK`（`set -euo pipefail` と
//!   リポジトリルートの確認）が 1 度だけ来る。
//! - 単一目的のスクリプト: `ROOT_CHECK` の後ろが本文。展開は `set -euo pipefail` + 本文。
//! - 複数サブコマンドのスクリプト: `ROOT_CHECK` の後ろは、列 0 の `name() {` から列 0 の `}` までの関数定義の並びと、
//!   最後のディスパッチャ（`case "${1:-}" in ... esac`）だけ。`cmd_<サブコマンド>` がサブコマンドの本体、
//!   それ以外が補助関数。展開は `set -euo pipefail` + 当該サブコマンドが（推移的に）呼ぶ補助関数の定義 + 本体。
//! - 関数本文・本文には `#` コメント行を置かない（展開先のブロックスカラーにコメント行を置けないため）。説明は
//!   ファイル冒頭のコメントに書く。

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// リポジトリルートの確認までの固定の前置き（全スクリプト共通。`release-config-guard.sh` と同じ形）。
pub const ROOT_CHECK: &str = "set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo \"::error::run this script from the repository root.\"
  exit 1
fi
";

/// 展開の対象外（既存の契約テストが 1 行のまま扱う、設定の検査のスクリプト）。
const UNEXPANDED_SCRIPT: &str = "release-config-guard.sh";

/// `run:` の行（字下げ 8）の接頭辞。
const RUN_PREFIX: &str = "        run: bash tools/ci/";

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf()
}

/// `tools/ci/<name>` の実ファイルを読む。
pub fn read_script(name: &str) -> String {
    let rel = format!("tools/ci/{name}");
    std::fs::read_to_string(repo_root().join(&rel))
        .unwrap_or_else(|e| panic!("{rel} の読み込みに失敗した: {e}"))
}

/// release.yml の生のテキスト（展開しない）。
pub fn read_raw_workflow() -> String {
    std::fs::read_to_string(repo_root().join(".github/workflows/release.yml"))
        .expect(".github/workflows/release.yml の読み込みに失敗した")
}

/// 実ファイルのスクリプトで展開した release.yml。
pub fn read_expanded_workflow() -> String {
    expand_workflow(&read_raw_workflow(), &|name| read_script(name))
        .unwrap_or_else(|e| panic!("release.yml のスクリプト展開に失敗した: {e}"))
}

/// 解析済みのスクリプト。
#[derive(Debug)]
pub struct Parsed {
    /// 単一目的のスクリプトの本文（複数サブコマンドのときは空）。
    pub body: Vec<String>,
    /// 関数定義（名前と、字下げ 2 を除いた本文）。定義順。
    pub funcs: Vec<(String, Vec<String>)>,
    /// ディスパッチャが列挙するサブコマンド（定義順）。
    pub subs: Vec<String>,
}

fn dispatcher_text(subs: &[String]) -> String {
    let mut s = String::from("case \"${1:-}\" in\n");
    for x in subs {
        s.push_str(&format!("  {x}) cmd_{} ;;\n", x.replace('-', "_")));
    }
    s.push_str("  *)\n    echo \"::error::unknown subcommand.\"\n    exit 1\n    ;;\nesac\n");
    s
}

/// スクリプトの形を検査して解析する（形が違えば Err）。
pub fn parse_script(text: &str) -> Result<Parsed, String> {
    if text.contains('\r') {
        return Err("スクリプトに CR がある".into());
    }
    let at = text
        .find(ROOT_CHECK)
        .ok_or("スクリプトに固定の前置き（ROOT_CHECK）が無い")?;
    if text[at + ROOT_CHECK.len()..].contains(ROOT_CHECK) {
        return Err("ROOT_CHECK が 2 回以上ある".into());
    }
    let head = &text[..at];
    let mut head_lines = head.lines();
    if head_lines.next() != Some("#!/usr/bin/env bash") {
        return Err("1 行目が `#!/usr/bin/env bash` でない".into());
    }
    for l in head_lines {
        if !(l.is_empty() || l.starts_with('#')) {
            return Err(format!("前置きより前にコメントと空行以外の行がある: {l:?}"));
        }
    }
    let rest = &text[at + ROOT_CHECK.len()..];
    if !rest.ends_with('\n') {
        return Err("スクリプトが改行で終わらない".into());
    }
    let lines: Vec<&str> = rest.lines().collect();
    for l in &lines {
        if l.trim_start().starts_with('#') {
            return Err(format!("本文にコメント行がある（説明は冒頭に書く）: {l:?}"));
        }
    }
    let is_func_start = |l: &str| {
        l.ends_with("() {")
            && l.len() > 4
            && l[..l.len() - 4]
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '_')
    };
    if lines.first().is_none_or(|l| !is_func_start(l)) {
        return Ok(Parsed {
            body: lines.iter().map(|l| l.to_string()).collect(),
            funcs: Vec::new(),
            subs: Vec::new(),
        });
    }
    let mut funcs: Vec<(String, Vec<String>)> = Vec::new();
    let mut i = 0;
    while i < lines.len() && is_func_start(lines[i]) {
        let name = lines[i][..lines[i].len() - 4].to_string();
        let mut body = Vec::new();
        i += 1;
        loop {
            let l = *lines
                .get(i)
                .ok_or(format!("関数 {name} が `}}` で閉じていない"))?;
            i += 1;
            if l == "}" {
                break;
            }
            if let Some(b) = l.strip_prefix("  ") {
                body.push(b.to_string());
            } else if l.is_empty() {
                body.push(String::new());
            } else {
                return Err(format!("関数 {name} の本文の字下げが 2 でない: {l:?}"));
            }
        }
        if funcs.iter().any(|(n, _)| *n == name) {
            return Err(format!("関数 {name} が重複している"));
        }
        funcs.push((name, body));
    }
    let tail: String = lines[i..].iter().map(|l| format!("{l}\n")).collect();
    let subs: Vec<String> = tail
        .lines()
        .filter_map(|l| l.strip_prefix("  "))
        .filter(|l| !l.starts_with(' ') && !l.starts_with('*'))
        .filter_map(|l| l.split_once(") ").map(|(s, _)| s.to_string()))
        .collect();
    if tail != dispatcher_text(&subs) {
        return Err("ディスパッチャが固定の形（case ... esac）と一致しない".into());
    }
    let cmd_fns: Vec<String> = funcs
        .iter()
        .filter(|(n, _)| n.starts_with("cmd_"))
        .map(|(n, _)| n.clone())
        .collect();
    let want: Vec<String> = subs
        .iter()
        .map(|s| format!("cmd_{}", s.replace('-', "_")))
        .collect();
    if cmd_fns != want {
        return Err(format!(
            "`cmd_` 関数の並びがディスパッチャのサブコマンドと一致しない: {cmd_fns:?} / {want:?}"
        ));
    }
    Ok(Parsed {
        body: Vec::new(),
        funcs,
        subs,
    })
}

fn mentions_word(lines: &[String], name: &str) -> bool {
    lines.iter().any(|l| {
        l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|w| w == name)
    })
}

/// `run: |` の本文（字下げ 0 の行の並び）へ展開する。`sub` は複数サブコマンドのスクリプトでだけ指定する。
pub fn expand_run(text: &str, sub: Option<&str>) -> Result<Vec<String>, String> {
    let p = parse_script(text)?;
    let mut out = vec!["set -euo pipefail".to_string()];
    match (p.subs.is_empty(), sub) {
        (true, None) => out.extend(p.body),
        (true, Some(s)) => return Err(format!("単一目的のスクリプトに引数 {s:?} が付いている")),
        (false, None) => return Err("複数サブコマンドのスクリプトに引数が無い".into()),
        (false, Some(s)) => {
            if !p.subs.iter().any(|x| x == s) {
                return Err(format!("未知のサブコマンド {s:?}"));
            }
            let main = format!("cmd_{}", s.replace('-', "_"));
            let main_body = &p.funcs.iter().find(|(n, _)| *n == main).unwrap().1;
            // 補助関数を推移的に集める（定義順で出す）。
            let mut used: Vec<String> = Vec::new();
            let mut grew = true;
            while grew {
                grew = false;
                for (n, b) in p.funcs.iter().filter(|(n, _)| !n.starts_with("cmd_")) {
                    if used.contains(n) {
                        continue;
                    }
                    let called = mentions_word(main_body, n)
                        || p.funcs
                            .iter()
                            .filter(|(m, _)| used.contains(m))
                            .any(|(_, ub)| mentions_word(ub, n));
                    let _ = b;
                    if called {
                        used.push(n.clone());
                        grew = true;
                    }
                }
            }
            for (n, b) in p.funcs.iter().filter(|(n, _)| used.contains(n)) {
                out.push(format!("{n}() {{"));
                out.extend(b.iter().map(|l| {
                    if l.is_empty() {
                        l.clone()
                    } else {
                        format!("  {l}")
                    }
                }));
                out.push("}".to_string());
            }
            out.extend(main_body.clone());
        }
    }
    Ok(out)
}

/// `run: bash tools/ci/<name>.sh [引数]` の 1 行を `(スクリプト名, 引数)` へ分解する。
pub fn parse_run_line(line: &str) -> Option<(String, Option<String>)> {
    let rest = line.strip_prefix(RUN_PREFIX)?;
    let (name, arg) = match rest.split_once(' ') {
        Some((n, a)) => (n, Some(a.to_string())),
        None => (rest, None),
    };
    if !name.ends_with(".sh") || name.contains('/') {
        return None;
    }
    Some((name.to_string(), arg))
}

/// 生の release.yml のスクリプト呼び出し行を、`script(name)` が返すスクリプトの展開で置き換える。
/// 設定の検査のスクリプトの行は、既存の契約テストが 1 行のまま扱うため展開しない。
pub fn expand_workflow(raw: &str, script: &dyn Fn(&str) -> String) -> Result<String, String> {
    let mut out = String::new();
    for l in raw.split_inclusive('\n') {
        let line = l.trim_end_matches('\n');
        match parse_run_line(line) {
            Some((name, arg)) if name != UNEXPANDED_SCRIPT => {
                let body = expand_run(&script(&name), arg.as_deref())
                    .map_err(|e| format!("{name} {arg:?}: {e}"))?;
                out.push_str("        run: |\n");
                for b in body {
                    if b.is_empty() {
                        out.push('\n');
                    } else {
                        out.push_str(&format!("          {b}\n"));
                    }
                }
            }
            _ => out.push_str(l),
        }
    }
    Ok(out)
}

/// `rel`（リポジトリルートからの相対パス）の各要素が作業ツリーでシンボリックリンクでないこと。
pub fn check_no_symlink_components(root: &Path, rel: &str) -> Result<(), String> {
    let mut cur = root.to_path_buf();
    for part in rel.split('/') {
        cur.push(part);
        let meta = std::fs::symlink_metadata(&cur)
            .map_err(|e| format!("{} を調べられない: {e}", cur.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{rel} の要素 `{part}` がシンボリックリンクである"));
        }
    }
    Ok(())
}
