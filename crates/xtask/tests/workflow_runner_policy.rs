//! `.claude/rules/ci.md` の Runner 方針（ホステッドランナー既定・
//! `runs-on: self-hosted` 禁止。さらに `runs-on` は `ubuntu-latest` と、
//! 軽量ジョブ用の単独の `gha-light-public`（承認済み 2026-12-10）に限定）を
//! `.github/workflows/*.yml` に対して fail-closed に機械強制する契約テスト。
//!
//! ## 契約の意味論（その 2: `runs-on` は `ubuntu-latest` か単独の `gha-light-public`）
//!
//! 非コメント行の `runs-on` キーの値が、リテラル `ubuntu-latest`、または
//! 軽量ジョブ用の単独のリテラル `gha-light-public`（組織の軽量ランナーの
//! public 用。条件は Fandhe-AI/actions の `docs/runner-policy.md` §3。
//! 承認済み 2026-12-10）と完全一致することを契約とする（クォート有無は不問）。
//! `[self-hosted, gha-light-public]` のような配列・式・他のラベルは許さない。キーと `:` の
//! 間の空白（`runs-on : windows-latest`。YAML では合法）も正規化して
//! 検査する（正規化を怠ると空白 1 つで検知を回避できる fail-open に
//! なる）。
//! `windows-latest` / `macos-latest` / `ubuntu-24.04-arm` 等の他 OS・他
//! イメージはもちろん、`${{ matrix.os }}` のような非リテラル指定、
//! block sequence / `labels:` mapping 形もすべて不一致＝ FAIL とする
//! （実 runner を YAML の 1 行から決定的に読み取れない書き方を許すと、
//! 間接指定経由で他 OS が入り込む経路がサイレントに開くため）。
//!
//! ### 本テストの射程外（ai-review 例外との両立）
//!
//! reusable workflow の呼び出しジョブ（job-level `uses:`）は `runs-on` を
//! 持たないため、本テストの走査対象に現れない。`.claude/rules/ci.md` が
//! 唯一の例外として承認している `ai-review.yml` が呼ぶ review ジョブ
//! （provider: codex・antigravity。runner は呼び出し先で provider 名の
//! ラベルに決まる）は、この射程外で成立している。`ubuntu-latest` 単一化は
//! OS・イメージ選択に関する規則であり、既承認の ai-review 例外を撤回する
//! ものではない。
//!
//! 同様に、wrapper（`ai-review.yml`）の `with:` の `post-feedback-runner` /
//! `gate-runner` に書く `gha-light-public`（AI レビューの preflight /
//! post_feedback / gate 用の組織の軽量ランナー。ユーザー承認済み 2026-12-09）は
//! `runs-on` でも `self-hosted` でもないため本テストの走査に掛からない。
//! 軽量ジョブの `runs-on: gha-light-public`（承認済み 2026-12-10）は、その 2 契約のうち
//! `runs-on` の契約が単独のリテラルだけを許す。`self-hosted` の契約は緩めない。許可の
//! 範囲（`ai-review.yml` の 2 キーの値 `gha-light-public` と、任意のワークフローの
//! 単独の `runs-on: gha-light-public`）は専用の契約
//! `light_public_label_only_in_allowed_places` が fail-closed に強制する。
//!
//! ## 契約の意味論（その 1: `self-hosted` 禁止）
//!
//! 「`.github/workflows/` 配下の全ワークフロー YAML について、コメントを
//! 除去した後の内容に `self-hosted` トークンが一切現れない」ことを契約と
//! する。`runs-on:` キーの値のみを解析対象にする案よりも意図的に広い
//! 走査範囲を取る。理由は、`runs-on: ${{ matrix.os }}` + `matrix.os:
//! [self-hosted]` のような間接指定や、スカラー / flow sequence / block
//! sequence / `labels:` mapping 形などの YAML 表記揺れを、行ベース走査の
//! まま漏れなく検知するため（`runs-on` の値解析に限定すると表記揺れ
//! ごとに検知器を追随させる保守が必要になり、追随漏れがサイレント PASS
//! になる）。副作用として `run:` スクリプト内の文字列リテラル等で
//! `self-hosted` と書いても FAIL するが、方針上そのような記述は不要で
//! あり、歴史的経緯の言及はコメントに書けば足りるため、この厳格性は
//! 意図的である。
//!
//! ## コメントとして誤検知しない対象
//!
//! `.github/workflows/` には旧 self-hosted 方針時代の経緯コメント
//! （`ci.yml` / `image-size.yml` / `musl-smoke.yml` 等の移行経緯コメント）が
//! 多数残っており、これらは正当な歴史記録として維持される
//! （`.claude/rules/ci.md` 参照）。本契約はコメントを除去したうえで走査
//! するため、これらの行を誤検知しない。
//!
//! ## 外部 YAML パーサ不採用
//!
//! `workflow_shared_target_contract.rs` / `template_deny_workflow.rs` と
//! 同じく、行ベースの文字列走査に留め外部クレートへの依存を追加しない
//! （REQ-3・xtask 外部依存ゼロ方針）。
//!
//! ## スコープ外
//!
//! `templates/default/.github/workflows/`（`fw new` が生成するユーザー
//! プロジェクト向けテンプレート）は本契約の対象外とする。ユーザー
//! プロジェクトの runner 方針は本リポジトリ自身の CI 運用（本契約の
//! 対象）とは別論点であり、拡張するかは別途判断する
//! （`.claude/rules/out-of-scope-tracking.md` 参照）。

use std::path::PathBuf;

/// workspace ルート（`xtask/` の親ディレクトリ）の絶対パスを返す。
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/xtask/ から 2 段上でワークスペースルートに到達する（イシュー #436）")
        .to_path_buf()
}

fn workflows_dir() -> PathBuf {
    workspace_root().join(".github/workflows")
}

/// 1 行からコメント部分を切り落とす。
///
/// トリム後に `#` で始まる行は行全体をコメントとして扱い空文字列を返す。
/// 行中コメントは、シングル/ダブルクォートの外側かつ直前が空白（または
/// 行頭）の `#` 以降を切り落とす。クォート状態は行ごとにリセットする
/// （`run: |` の複数行シェルブロックに崩れたクォートが含まれていても、
/// 次の行の判定を汚染しないため。ファイル全体で 1 パスの状態機械にすると
/// シェルコード中の不釣り合いなクォートで `#` 除去が誤作動し、正当な
/// 歴史記録コメントを非コメット扱いする過検知が起き得る）。
fn strip_comment(line: &str) -> String {
    let trimmed_start = line.trim_start();
    if trimmed_start.starts_with('#') {
        return String::new();
    }

    let mut result = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_char: Option<char> = None;

    for ch in line.chars() {
        if ch == '\'' && !in_double {
            in_single = !in_single;
            result.push(ch);
            prev_char = Some(ch);
            continue;
        }
        if ch == '"' && !in_single {
            in_double = !in_double;
            result.push(ch);
            prev_char = Some(ch);
            continue;
        }
        if ch == '#' && !in_single && !in_double {
            let boundary_ok = match prev_char {
                None => true,
                Some(c) => c.is_whitespace(),
            };
            if boundary_ok {
                break;
            }
        }
        result.push(ch);
        prev_char = Some(ch);
    }

    result
}

/// ファイル内容から `self-hosted` の非コメント出現箇所を検出する。
///
/// 戻り値は (1-indexed 行番号, 元の行内容) のリスト。
fn find_self_hosted_violations(content: &str) -> Vec<(usize, String)> {
    content
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            let stripped = strip_comment(line);
            if stripped.contains("self-hosted") {
                Some((idx + 1, line.to_string()))
            } else {
                None
            }
        })
        .collect()
}

/// 方針上許容される runner ラベル（`.claude/rules/ci.md` Runner 方針）。
/// ホステッドの既定。
const ALLOWED_RUNNER: &str = "ubuntu-latest";

/// 先頭のクォート（`"` / `'`）で囲まれたトークンを剥がし、(中身, 残り) を
/// 返す。クォートで始まらない場合は `None`。
fn split_quoted(s: &str, quote: char) -> Option<(&str, &str)> {
    let inner = s.strip_prefix(quote)?;
    let end = inner.find(quote)?;
    Some((&inner[..end], &inner[end + quote.len_utf8()..]))
}

/// 両端のクォートを剥がした文字列を返す（クォートされていなければそのまま）。
fn unquote(s: &str) -> &str {
    split_quoted(s, '"')
        .or_else(|| split_quoted(s, '\''))
        .filter(|(_, rest)| rest.trim().is_empty())
        .map(|(inner, _)| inner)
        .unwrap_or(s)
}

/// 1 行が `runs-on` キーの正規形の行なら、そのスカラー値（クォートを剥がしたもの）を返す。
///
/// 許容する表記揺れは以下に限定する（いずれも GitHub Actions が同一の
/// `runs-on` キーとして解釈するもの）。
///
/// - キーのクォート: `"runs-on"` / `'runs-on'`
/// - キーと `:` の間の空白: `runs-on : ubuntu-latest`
/// - 値のクォート: `"ubuntu-latest"` / `'ubuntu-latest'`
///
/// これ以外（エスケープ・行継続・別行の値・配列・式など）は `None` で、
/// 呼び出し側で非許容になる（下記 `find_non_ubuntu_runs_on` の
/// 反転判定と組み合わせて fail-closed になる）。
fn runs_on_literal(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    // キー部（クォート有無の両方）を剥がす。
    let rest = match split_quoted(rest, '"').or_else(|| split_quoted(rest, '\'')) {
        Some(("runs-on", rest)) => rest,
        Some(_) => return None,
        None => rest.strip_prefix("runs-on")?,
    };
    let rest = rest.trim_start();
    rest.strip_prefix(':').map(|value| unquote(value.trim()))
}

/// 1 行が許容される runner 指定の正規形（`runs-on: ubuntu-latest`、または
/// 軽量ジョブ用の単独の `runs-on: gha-light-public`）と一致するかを判定する。
fn is_allowed_runs_on_line(line: &str) -> bool {
    matches!(
        runs_on_literal(line),
        Some(value) if value == ALLOWED_RUNNER || value == LIGHT_PUBLIC_LABEL
    )
}

/// ファイル内容から、非コメント部分に `runs-on`
/// を含みながら許容形（`runs-on: ubuntu-latest` か単独の
/// `runs-on: gha-light-public`）に一致しない行を検出する。
///
/// 戻り値は (1-indexed 行番号, 元の行内容) のリスト。
///
/// ## 判定を反転させている理由（fail-closed）
///
/// 「`runs-on:` 行を認識して値を検査する」形（許容形の列挙）では、YAML
/// には同じキーを表す表記が多数あり（キーと `:` の間の空白、キーのクォート、
/// flow mapping `{runs-on: windows-latest}`、アンカー・エイリアス、tag
/// 指定等）、認識器が知らない表記はすべて「`runs-on`
/// 行ではない」として素通りする fail-open になる。そこで「非コメント内容に
/// `runs-on` の文字列が現れる行は、上記 `is_allowed_runs_on_line`
/// の正規形に一致しない限りすべて違反」とし、
/// 未知の表記を自動的に違反側へ倒す。同ファイルの `self-hosted`
/// 禁止契約が全文走査を取るのと同じ設計方針である。副作用として `run:`
/// スクリプト内の文字列リテラル等で `runs-on` と書いた行も違反になるが、
/// そのような記述は不要で、歴史的経緯の言及はコメントへ書けば足りるため、
/// この厳格性は意図的である。
///
/// ## 検知プローブ（エスケープ・行継続の正規化）
///
/// 生の行への部分文字列一致だけでは、double-quoted scalar の表現力で
/// `runs-on` を綴り替えて素通りできる。
/// エスケープ（`"runs-on": windows-latest`）も、
/// 行末 `\` の行継続（`"runs-\` + 次行 `on": windows-latest`）も、
/// YAML では `runs-on` キーになる。
/// そこで検知側は各行について、行継続を連結しエスケープをデコードした
/// プローブ文字列（`detection_probe`）に `runs-on` が現れるかで判定する
/// （デコードは一致を増やす方向にしか働かず、見逃しは増えない）。
/// 一方、**許容判定（`is_allowed_runs_on_line`）は生の行に対して行う**。
/// エスケープや行継続で綴られたキーは、値が `ubuntu-latest` でも違反になる。
/// runner 指定は素直な平文で書けば足りるため、この非対称性は意図的な
/// fail-closed 設計である。
///
/// 外部 YAML パーサの採用は見送る（xtask 外部依存ゼロ方針・REQ-3）。本判定は
/// パーサ同等の網羅性を「許容形の限定 + 反転判定 + 正規化済みプローブ」で
/// 代替する。
fn find_non_ubuntu_runs_on(content: &str) -> Vec<(usize, String)> {
    let stripped: Vec<String> = content.lines().map(strip_comment).collect();

    content
        .lines()
        .enumerate()
        .filter_map(|(idx, line)| {
            if !detection_probe(&stripped, idx).contains("runs-on")
                || is_allowed_runs_on_line(&stripped[idx])
            {
                return None;
            }
            Some((idx + 1, line.to_string()))
        })
        .collect()
}

/// 行継続の連結上限。異常な YAML で連結が暴走しないための保険であり、
/// 正当なワークフローがこの深さの継続を必要とすることはない。
/// `idx` 行目の検知用プローブ文字列を作る。
///
/// 行末の `\`（double-quoted scalar の行継続）が続く限り後続行を連結し、
/// 最後に YAML のエスケープをデコードする。連結・デコードはいずれも
/// 「`runs-on` に一致し得る綴り」を増やす方向にのみ働く。連結回数に固定
/// 上限は設けない（途中打ち切りは、上限超の行継続でキーを分割する迂回に
/// 対して fail-open になる。走査はファイル末尾で必ず停止するため有界）。
fn detection_probe(stripped: &[String], idx: usize) -> String {
    let mut probe = stripped[idx].clone();
    let mut cursor = idx;

    while cursor + 1 < stripped.len() {
        let trimmed = probe.trim_end();
        match trimmed.strip_suffix('\\') {
            Some(head) => {
                probe = head.to_string();
                probe.push_str(stripped[cursor + 1].trim_start());
                cursor += 1;
            }
            None => break,
        }
    }

    decode_yaml_escapes(&probe)
}

/// YAML double-quoted scalar のエスケープを剥がす。
///
/// `\uXXXX` / `\UXXXXXXXX` / `\xXX` は対応するコードポイントへ、その他の
/// `\<char>` は `<char>` そのものへ落とす（検知目的では実文字への厳密な
/// 変換より「エスケープによる綴り替えを無効化する」ことが本質のため）。
fn decode_yaml_escapes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            None => out.push('\\'),
            Some('x') => push_hex_escape(&mut chars, 'x', 2, &mut out),
            Some('u') => push_hex_escape(&mut chars, 'u', 4, &mut out),
            Some('U') => push_hex_escape(&mut chars, 'U', 8, &mut out),
            Some(other) => out.push(other),
        }
    }

    out
}

/// 16 進エスケープの桁を読み取り、対応する文字を `out` へ push する。
///
/// 桁が足りない・コードポイントとして不正な場合はエスケープ種別文字と
/// 読み取った桁をそのまま残す（デコード失敗で文字が消え、結果として
/// 一致が減ることのないようにするため）。
fn push_hex_escape(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    kind: char,
    digits: usize,
    out: &mut String,
) {
    let mut buf = String::with_capacity(digits);
    for _ in 0..digits {
        match chars.peek() {
            Some(c) if c.is_ascii_hexdigit() => {
                buf.push(*c);
                chars.next();
            }
            _ => break,
        }
    }

    match u32::from_str_radix(&buf, 16).ok().and_then(char::from_u32) {
        Some(c) => out.push(c),
        None => {
            out.push(kind);
            out.push_str(&buf);
        }
    }
}

/// `.github/workflows/*.yml` を列挙する。
///
/// `.yaml` 拡張子は本リポジトリでは使われていないが、将来の追加を
/// 見逃さないよう `.yml` / `.yaml` の双方を対象にする。IO エラーは
/// fail-closed に即 panic する（環境エラーとテストのすり抜けを区別
/// しない設計は他契約テストと同型）。
fn workflow_files() -> Vec<PathBuf> {
    let dir = workflows_dir();
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!(".github/workflows/ の読み込みに失敗した: {dir:?}: {e}"));

    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && matches!(
                    path.extension().and_then(|ext| ext.to_str()),
                    Some("yml") | Some("yaml")
                )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn workflows_have_no_self_hosted_outside_comments() {
    let mut violations: Vec<String> = Vec::new();

    for path in workflow_files() {
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{path:?} の読み込みに失敗した: {e}"));
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("<unknown>");

        for (line_no, line) in find_self_hosted_violations(&content) {
            violations.push(format!("{file_name}:{line_no}: {}", line.trim()));
        }
    }

    assert!(
        violations.is_empty(),
        "runs-on の self-hosted 残置を検知した（`.claude/rules/ci.md` \
         Runner 方針違反）。ホステッドランナーへ移行するか、歴史的経緯の \
         記述はコメントへ移すこと:\n{}",
        violations.join("\n")
    );
}

#[test]
fn workflows_run_only_on_ubuntu_latest() {
    let mut violations: Vec<String> = Vec::new();

    for path in workflow_files() {
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{path:?} の読み込みに失敗した: {e}"));
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("<unknown>");

        for (line_no, line) in find_non_ubuntu_runs_on(&content) {
            violations.push(format!("{file_name}:{line_no}: {}", line.trim()));
        }
    }

    assert!(
        violations.is_empty(),
        "runs-on に `{ALLOWED_RUNNER}` と単独の `{LIGHT_PUBLIC_LABEL}`（軽量ジョブ用）以外の指定を\
         検知した（`.claude/rules/ci.md` Runner 方針違反）。windows-latest / macos-latest 等の他 OS・他イメージ、\
         および `${{{{ matrix.os }}}}` 等の非リテラル指定は使用しない:\n{}",
        violations.join("\n")
    );
}

/// 組織の軽量ランナー（ラベル `gha-light-public`）を書いてよい場所は次の 2 つだけ。
///
/// 1. AI レビューの gate / preflight / post_feedback 用（ユーザー承認済み 2026-12-09）:
///    `ai-review.yml` の `with:` の `post-feedback-runner` と `gate-runner` の 2 キー
///    （値は `gha-light-public` のリテラル。表記揺れは値のクォートとコロン前の空白のみ）。
/// 2. 軽量ジョブ用（承認済み 2026-12-10。条件は Fandhe-AI/actions の
///    `docs/runner-policy.md` §3）: 任意のワークフローの単独の
///    `runs-on: gha-light-public`（1 行の `キー: 値`。配列・式は不可。表記揺れは
///    `runs_on_literal` と同じで、キーのクォート・コロン前の空白・値のクォートのみ）。
///    ジョブが軽量の条件（ビルド・テスト・Docker・sudo・apt・`GITHUB_TOKEN` 以外の
///    secrets を使わない等）を満たすかは本テストでは検証せず、変更のレビューで確かめる。
const LIGHT_PUBLIC_FILE: &str = "ai-review.yml";
const LIGHT_PUBLIC_KEYS: [&str; 2] = ["post-feedback-runner", "gate-runner"];
const LIGHT_PUBLIC_LABEL: &str = "gha-light-public";

/// 1 行が許可形（`ai-review.yml` の `post-feedback-runner: gha-light-public` /
/// `gate-runner: gha-light-public`、または任意のワークフローの
/// `runs-on: gha-light-public`）に一致するかを判定する。許容する表記揺れは、
/// wrapper の 2 キーが値のクォートとコロン前の空白、`runs-on` がキーのクォート・
/// コロン前の空白・値のクォート（`runs_on_literal`）。
fn is_allowed_light_public_line(file_name: &str, line: &str) -> bool {
    if runs_on_literal(line) == Some(LIGHT_PUBLIC_LABEL) {
        return true;
    }
    if file_name != LIGHT_PUBLIC_FILE {
        return false;
    }
    let Some((key, value)) = line.split_once(':') else {
        return false;
    };
    LIGHT_PUBLIC_KEYS.contains(&key.trim()) && unquote(value.trim()) == LIGHT_PUBLIC_LABEL
}

/// 軽量ランナーのラベル（`gha-light` で始まるもの。private 用の `gha-light` と
/// public 用の `gha-light-public` を含む）の非コメント出現箇所のうち、許可形
/// （`ai-review.yml` の `post-feedback-runner` / `gate-runner` の 2 キーで値が
/// `gha-light-public`、または単独の `runs-on: gha-light-public`）以外を返す。
/// `runner`・`runner-label` など他のキー、`ai-review.yml` 以外での
/// `post-feedback-runner` / `gate-runner`、配列・式、private 用の `gha-light`、
/// キーと値が別行に分かれた形、エスケープや行継続で綴った形はすべて違反側へ
/// 倒れる（fail-closed）。
fn find_light_runner_violations(file_name: &str, content: &str) -> Vec<(usize, String)> {
    let stripped: Vec<String> = content.lines().map(strip_comment).collect();
    let mut violations = Vec::new();

    for (idx, raw) in stripped.iter().enumerate() {
        let probe = detection_probe(&stripped, idx);
        // runner ラベルは大文字・小文字を区別せず照合されるため、検知は小文字化して行う
        if !probe.to_lowercase().contains("gha-light") && !raw.to_lowercase().contains("gha-light")
        {
            continue;
        }
        // 許可判定は生の行に対して行う（エスケープ・行継続で綴った形は許可しない）
        let allowed = is_allowed_light_public_line(file_name, raw);
        if !allowed {
            violations.push((idx + 1, content.lines().nth(idx).unwrap_or("").to_string()));
        }
    }

    violations
}

#[test]
fn light_public_label_only_in_allowed_places() {
    let mut violations: Vec<String> = Vec::new();

    for path in workflow_files() {
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{path:?} の読み込みに失敗した: {e}"));
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("<unknown>");

        for (line_no, line) in find_light_runner_violations(file_name, &content) {
            violations.push(format!("{file_name}:{line_no}: {}", line.trim()));
        }
    }

    assert!(
        violations.is_empty(),
        "軽量ランナーのラベル（gha-light*）が許可された場所以外に現れた（\
         `.claude/rules/ci.md` Runner 方針違反）。許可するのは `{LIGHT_PUBLIC_FILE}` の \
         `post-feedback-runner` / `gate-runner` の値 `{LIGHT_PUBLIC_LABEL}` と、\
         単独の `runs-on: {LIGHT_PUBLIC_LABEL}` だけ:\n{}",
        violations.join("\n")
    );
}

/// 検知器自体が何も読まずに PASS してしまう退行（glob ミス・ディレクトリ
/// 移動・`strip_comment` の暴走等）を防ぐための非空性チェック。
#[test]
fn workflow_scan_is_not_vacuous() {
    let files = workflow_files();
    assert!(
        !files.is_empty(),
        ".github/workflows/ 配下にワークフロー YAML が 1 件も見つからなかった"
    );
    assert!(
        files
            .iter()
            .any(|p| p.file_name().and_then(|n| n.to_str()) == Some("ci.yml")),
        "ci.yml が走査対象に含まれていない"
    );

    let mut runs_on_count = 0usize;
    for path in &files {
        let content = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("{path:?} の読み込みに失敗した: {e}"));
        for line in content.lines() {
            let stripped = strip_comment(line);
            if is_allowed_runs_on_line(&stripped) {
                runs_on_count += 1;
            }
        }
    }
    assert!(
        runs_on_count > 0,
        "走査対象の非コメント行に許容形の runs-on キーが 1 件も見つからなかった \
         （strip_comment がコメント除去を暴走させ正当な行まで消していないか、\
         is_allowed_runs_on_line が過剰に厳しくなっていないか確認する）"
    );
}

#[test]
fn detects_scalar_self_hosted() {
    let content = "jobs:\n  test:\n    runs-on: self-hosted\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 3);
}

#[test]
fn detects_flow_sequence_self_hosted() {
    let content = "jobs:\n  test:\n    runs-on: [self-hosted, Windows]\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
}

#[test]
fn detects_block_sequence_self_hosted() {
    let content = "jobs:\n  test:\n    runs-on:\n      - self-hosted\n      - linux\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 4);
}

#[test]
fn detects_labels_mapping_self_hosted() {
    let content = "jobs:\n  test:\n    runs-on:\n      group: pool\n      labels: [self-hosted]\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
}

#[test]
fn detects_matrix_indirect_self_hosted() {
    let content = "jobs:\n  test:\n    strategy:\n      matrix:\n        os: [self-hosted]\n    runs-on: ${{ matrix.os }}\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
}

#[test]
fn detects_quoted_self_hosted() {
    let content = "jobs:\n  test:\n    runs-on: \"self-hosted\"\n";
    let violations = find_self_hosted_violations(content);
    assert_eq!(violations.len(), 1);
}

#[test]
fn does_not_flag_full_line_comment() {
    // 旧 fw-new-windows-verify.yml（削除済み）が持って
    // いた引用コメントと同型のパターン。歴史的経緯の記述は引き続き許容される。
    let content = "# （`runs-on: [self-hosted, Windows]`。Windows ラベルの self-hosted runner が\n";
    let violations = find_self_hosted_violations(content);
    assert!(violations.is_empty());
    assert!(find_non_ubuntu_runs_on(content).is_empty());
}

#[test]
fn detects_windows_runner() {
    let content = "jobs:\n  verify:\n    runs-on: windows-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 3);
}

#[test]
fn detects_macos_runner() {
    let content = "jobs:\n  verify:\n    runs-on: macos-latest\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 1);
}

#[test]
fn detects_non_latest_ubuntu_image() {
    // `ubuntu-24.04` / `ubuntu-24.04-arm` のようなイメージ固定・arm 変種も、
    // 「ubuntu-latest だけ」の規則に反するため検知する。
    let content = "jobs:\n  a:\n    runs-on: ubuntu-24.04\n  b:\n    runs-on: ubuntu-24.04-arm\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 2);
}

#[test]
fn detects_matrix_indirect_runner() {
    let content = "jobs:\n  test:\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n    runs-on: ${{ matrix.os }}\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 6);
}

#[test]
fn detects_block_sequence_runner() {
    // 値が次行以降へ続く書き方は 1 行から runner を確定できないため違反扱い。
    let content = "jobs:\n  test:\n    runs-on:\n      - ubuntu-latest\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 1);
}

#[test]
fn detects_runner_with_whitespace_before_colon() {
    // YAML はキーと `:` の間の空白を許す。空白 1 つで検知を回避できると
    // fail-open になるため、この表記でも違反として検出する。
    let content = "jobs:\n  a:\n    runs-on : windows-latest\n  b:\n    runs-on\t: macos-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 2);
    assert_eq!(violations[0].0, 3);
    assert_eq!(violations[1].0, 5);
}

#[test]
fn accepts_ubuntu_latest_with_whitespace_before_colon() {
    let content = "jobs:\n  test:\n    runs-on : ubuntu-latest\n";
    assert!(find_non_ubuntu_runs_on(content).is_empty());
}

#[test]
fn detects_quoted_runs_on_key() {
    // `"runs-on": windows-latest` / `'runs-on': macos-latest` は GitHub Actions
    // が同一キーとして解釈する有効な YAML であり、検知を回避できてはならない。
    let content =
        "jobs:\n  a:\n    \"runs-on\": windows-latest\n  b:\n    'runs-on': macos-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 2);
    assert_eq!(violations[0].0, 3);
    assert_eq!(violations[1].0, 5);
}

#[test]
fn accepts_quoted_runs_on_key_with_allowed_runner() {
    let content =
        "jobs:\n  a:\n    \"runs-on\": ubuntu-latest\n  b:\n    'runs-on' : \"ubuntu-latest\"\n";
    assert!(find_non_ubuntu_runs_on(content).is_empty());
}

#[test]
fn detects_unicode_escaped_runs_on_key() {
    // `"runs\u002don"` は YAML パーサに `runs-on` として解釈される。
    // 生文字列への一致だけでは素通りするため、デコード後に判定する。
    let content = "jobs:\n  a:\n    \"runs\\u002don\": windows-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 3);
}

#[test]
fn detects_hex_and_uppercase_escaped_runs_on_key() {
    // `\xXX` 形・大文字 hex・`\UXXXXXXXX` 形も同様にデコードして検知する。
    // 値が許容 runner でも、エスケープされたキーは許容形に一致しないため
    // 違反になる（意図的な非対称性）。
    let content = "jobs:\n  a:\n    \"runs\\x2Don\": ubuntu-latest\n  b:\n    \"runs\\U0000002don\": ubuntu-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 2);
}

#[test]
fn detects_line_continuation_split_runs_on_key() {
    // double-quoted scalar 内の行末 `\` は改行を打ち消すため、次行と合わせて
    // `runs-on` キーになる。連結後のプローブで検知する。
    let content = "jobs:\n  a:\n    \"runs-\\\n      on\": windows-latest\n";
    let violations = find_non_ubuntu_runs_on(content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 3);
}

#[test]
fn detects_runs_on_key_split_across_many_line_continuations() {
    // 行継続を 1 文字ごとに挟んで `runs-on` を十数行へ分割しても、連結に
    // 固定上限を設けないため完全なキーがプローブへ組み上がり検知される
    // （8 回で打ち切る実装では、9 回超の分割が fail-open になる）。
    // 1 文字ごとに「行継続 + 空の継続行」を挟む（7 文字 × 2 = 14 連結）。
    let split_key: String = "runs-on"
        .chars()
        .map(|c| format!("{c}\\\n      \\\n      "))
        .collect();
    let content = format!("jobs:\n  a:\n    \"{split_key}\": windows-latest\n");
    let violations = find_non_ubuntu_runs_on(&content);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].0, 3);
}

#[test]
fn decode_yaml_escapes_is_match_monotonic() {
    // デコードは一致を増やす方向にのみ働く（平文はそのまま残る）。
    assert_eq!(
        decode_yaml_escapes("runs-on: ubuntu-latest"),
        "runs-on: ubuntu-latest"
    );
    assert_eq!(decode_yaml_escapes("runs\\u002don"), "runs-on");
    assert_eq!(decode_yaml_escapes("runs\\x2don"), "runs-on");
    // 桁不足・不正コードポイントは読み取った桁を残す（一致を減らさない）。
    assert_eq!(decode_yaml_escapes("a\\uZZ"), "auZZ");
}

#[test]
fn detects_flow_mapping_and_anchor_forms() {
    // 認識器が知らない表記（flow mapping・エイリアス・tag 指定）は、判定の
    // 反転により自動的に違反側へ倒れる（fail-closed）。
    let content = "jobs:\n  a: {runs-on: windows-latest}\n  b:\n    runs-on: *runner\n  c:\n    runs-on: !!str macos-latest\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 3);
}

#[test]
fn flags_runs_on_mentioned_outside_key_position() {
    // 意図的な厳格性: 非コメント行に `runs-on` の文字列が現れれば、キー位置
    // でなくても違反として報告する（未知表記の素通りを許さないため）。
    // 歴史的経緯の言及はコメントへ書けば足りる（self-hosted 契約と同方針）。
    let content =
        "jobs:\n  test:\n    runs-on-note: ubuntu-latest\n    steps:\n      - run: echo runs-on\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 2);
}

#[test]
fn accepts_quoted_ubuntu_latest() {
    let content = "jobs:\n  a:\n    runs-on: \"ubuntu-latest\"\n  b:\n    runs-on: 'ubuntu-latest'\n  c:\n    runs-on: ubuntu-latest # 旧: windows-latest\n";
    assert!(find_non_ubuntu_runs_on(content).is_empty());
}

#[test]
fn does_not_flag_trailing_comment() {
    let content = "jobs:\n  test:\n    runs-on: ubuntu-latest # 旧: self-hosted\n";
    let violations = find_self_hosted_violations(content);
    assert!(violations.is_empty());
}

#[test]
fn does_not_flag_workflow_without_self_hosted() {
    let content =
        "jobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hello\n";
    let violations = find_self_hosted_violations(content);
    assert!(violations.is_empty());
}

#[test]
fn accepts_light_public_wrapper_inputs() {
    // AI レビューの wrapper が書く `with:` の入力（`post-feedback-runner` /
    // `gate-runner` に `gha-light-public`。承認済み 2026-12-09）は、`runs-on` でも
    // `self-hosted` でもないため、どちらの契約にも掛からない。
    let content = "jobs:\n  ai-review:\n    uses: Fandhe-AI/actions/.github/workflows/ai-review-multi.yml@latest\n    with:\n      post-feedback-runner: gha-light-public\n      gate-runner: gha-light-public\n";
    assert!(find_self_hosted_violations(content).is_empty());
    assert!(find_non_ubuntu_runs_on(content).is_empty());
}

#[test]
fn accepts_light_public_runs_on() {
    // 軽量ジョブの単独の `runs-on: gha-light-public`（承認済み 2026-12-10）は、
    // 3 契約のどれにも掛からない。クォート・コロン前の空白・行末コメントは表記揺れとして許容。
    let content = "jobs:\n  a:\n    runs-on: gha-light-public\n  b:\n    runs-on: \"gha-light-public\"\n  c:\n    runs-on: 'gha-light-public'\n  d:\n    runs-on : gha-light-public # 軽量\n  e:\n    \"runs-on\": gha-light-public\n";
    assert!(find_self_hosted_violations(content).is_empty());
    assert!(find_non_ubuntu_runs_on(content).is_empty());
    for file in ["ci.yml", "main-red-notify.yml", "ai-review.yml"] {
        assert!(
            find_light_runner_violations(file, content).is_empty(),
            "{file}"
        );
    }
}

#[test]
fn detects_light_public_runs_on_non_literal_forms() {
    // 単独のリテラル以外（配列・式・他のラベル・大文字・別行・エスケープ・行継続）は
    // `runs-on` の契約か軽量ラベルの契約のどちらかが必ず違反にする。
    for content in [
        "jobs:\n  v:\n    runs-on: [gha-light-public]\n",
        "jobs:\n  v:\n    runs-on: [self-hosted, gha-light-public]\n",
        "jobs:\n  v:\n    runs-on:\n      - gha-light-public\n",
        "jobs:\n  v:\n    runs-on:\n      labels: gha-light-public\n",
        "jobs:\n  v:\n    runs-on: gha-light-public extra\n",
        "jobs:\n  v:\n    runs-on: gha-light-public-x\n",
        "jobs:\n  v:\n    runs-on: gha-light\n",
        "jobs:\n  v:\n    runs-on: GHA-LIGHT-PUBLIC\n",
        "jobs:\n  v:\n    runs-on: ${{ github.event.repository.private && 'gha-light' || 'gha-light-public' }}\n",
        "jobs:\n  v:\n    runs-on: ${{ matrix.runner }}\n",
        "jobs:\n  v:\n    runs-on:\n      gha-light-public\n",
        "jobs:\n  v:\n    \"runs\\x2don\": gha-light-public\n",
        "jobs:\n  v:\n    \"runs-\\\n    on\": gha-light-public\n",
        "jobs:\n  v:\n    runs-on: \"gha\\x2dlight-public\"\n",
    ] {
        assert!(
            !find_non_ubuntu_runs_on(content).is_empty()
                || !find_light_runner_violations("ci.yml", content).is_empty(),
            "{content}"
        );
    }
}

#[test]
fn detects_light_public_runs_on_with_private_label() {
    // private 用の `gha-light` は `runs-on` の契約も軽量ラベルの契約も通さない。
    let content = "jobs:\n  verify:\n    runs-on: gha-light\n";
    assert_eq!(find_non_ubuntu_runs_on(content).len(), 1);
    assert_eq!(find_light_runner_violations("ci.yml", content).len(), 1);
}

#[test]
fn accepts_light_public_only_in_ai_review_wrapper_inputs() {
    let content = "jobs:\n  ai-review:\n    with:\n      post-feedback-runner: gha-light-public\n      gate-runner: \"gha-light-public\"\n      gate-runner : 'gha-light-public' # 承認済み\n";
    assert!(find_light_runner_violations("ai-review.yml", content).is_empty());
}

#[test]
fn detects_light_public_in_other_workflow() {
    let content = "      post-feedback-runner: gha-light-public\n";
    assert_eq!(find_light_runner_violations("ci.yml", content).len(), 1);
}

#[test]
fn detects_light_public_under_other_keys() {
    for key in [
        "runner",
        "runner-label",
        "runner-json",
        "post-feedback-runners",
    ] {
        let content = format!("    with:\n      {key}: gha-light-public\n");
        assert_eq!(
            find_light_runner_violations("ai-review.yml", &content).len(),
            1,
            "{key}"
        );
    }
}

#[test]
fn detects_light_public_split_or_flow_forms() {
    for content in [
        "      gate-runner:\n        gha-light-public\n",
        "      gate-runner: [gha-light-public]\n",
        "      gate-runner: gha-light-public-x\n",
        "      gate-runner: gha-light\n",
        "      gate-runner: gha-light-public extra\n",
        "      gate-runner: \"gha\\x2dlight-public\"\n",
        "      runs-on: [self-hosted, gha-light-public]\n",
        "      runs-on: [gha-light-public]\n",
        "      runs-on: gha-light-public extra\n",
    ] {
        assert!(
            !find_light_runner_violations("ai-review.yml", content).is_empty(),
            "{content}"
        );
    }
}

#[test]
fn detects_wrapper_keys_with_runs_on_label_outside_ai_review() {
    // `post-feedback-runner` / `gate-runner` は ai-review.yml でだけ許す。
    // 軽量ジョブの許可（`runs-on`）は、このキーを他のワークフローへ広げない。
    for key in LIGHT_PUBLIC_KEYS {
        let content = format!("    with:\n      {key}: gha-light-public\n");
        assert_eq!(
            find_light_runner_violations("ci.yml", &content).len(),
            1,
            "{key}"
        );
    }
}

#[test]
fn does_not_flag_light_public_in_comment() {
    let content = "# post-feedback-runner: gha-light-public（承認済み 2026-12-09）\njobs: {}\n";
    assert!(find_light_runner_violations("ci.yml", content).is_empty());
}

#[test]
fn detects_light_public_label_case_variants() {
    for content in [
        "      gate-runner: GHA-LIGHT-PUBLIC\n",
        "      post-feedback-runner: Gha-Light-Public\n",
        "    runs-on: [GHA-Light]\n",
        "    runs-on: GHA-LIGHT-PUBLIC\n",
        "    runs-on: Gha-Light-Public\n",
    ] {
        assert!(
            !find_light_runner_violations("ai-review.yml", content).is_empty(),
            "{content}"
        );
    }
}
