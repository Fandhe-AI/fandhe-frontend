//! JSON-LD（構造化データ）を安全に `<script type="application/ld+json">` として埋め込む正規 API。
//!
//! `<script>` の内容は raw text で実体参照が復号されないため、既定エスケープ（[`crate::escape_html`]）を JSON に
//! 適用すると `"` が `&quot;` になり壊れる。[`crate::raw_html`] を利用者に直接使わせると迂回の監査対象
//! （`docs/policy/raw-html-review-gate.md`）が利用者コードへ転嫁されるため、内部で一度だけ審査した wrapper にする。
//!
//! # 設計: 中立化
//!
//! [`json_ld`] は `<` `>` `&` と U+2028 / U+2029（JS 行終端子。JS コンテキスト流用への多層防御）を
//! `\uXXXX` へ全置換して [`crate::raw_html`] へ渡す。`"` `\` や制御文字は JSON 構文なので触れない。
//! 妥当な JSON ではこれらの文字は文字列リテラル内にしか現れないため、`JSON.parse` の結果は変わらない。
//! `crates/docs-site/src/search_index.rs::escape_json_string` は文字列リテラル 1 個を組み立てる関数で、
//! 本モジュールはシリアライズ済みの文書全体を受け取る点が異なる。
//!
//! # JSON を検証しない理由（fail-safe）
//!
//! 不正な入力でも中立化後は `<` `>` `&` が残らず、script 要素からの breakout は起きない
//! （最悪でも不活性テキストが出るだけ）。URL 検証（[`crate::is_safe_url`]）と違い fail-closed にする
//! 必要はなく、JSON パーサを持つ保守コスト・攻撃面拡大を避ける。

use crate::{el, raw_html, Node};

/// シリアライズ済みの JSON 文字列を中立化して
/// `<script type="application/ld+json">...</script>` ノードを組み立てる。
///
/// 引数は JSON としてシリアライズ済みの文字列で、HTML エスケープ済みの文字列は渡さない
/// （JSON が壊れる）。`serde_json::to_string(&value)` の結果をそのまま渡せる
/// （本クレートは外部依存ゼロのため `serde_json` には依存せず、利用者側の任意依存とする）。
///
/// # Security
///
/// 中立化により出力に生の `<` `>` `&` が含まれず、`</script>` による script 要素の早期終了・
/// `<!--` コメント注入が構造的に不可能。詳細はモジュール doc を参照。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{json_ld, render};
///
/// let node = json_ld(r#"{"@context":"https://schema.org","name":"A"}"#);
/// assert_eq!(
///     render(&node),
///     r#"<script type="application/ld+json">{"@context":"https://schema.org","name":"A"}</script>"#
/// );
/// ```
///
/// `serde_json` と組み合わせる例（利用者側の任意依存）:
///
/// ```ignore
/// use fandhe_frontend_core::json_ld;
///
/// let value = serde_json::json!({ "@context": "https://schema.org", "@type": "Article" });
/// let node = json_ld(serde_json::to_string(&value).expect("serialize"));
/// ```
pub fn json_ld(json: impl Into<String>) -> Node {
    let neutralized = escape_json_for_script(&json.into());
    // ESCAPE-REVIEWED: `escape_json_for_script` が `<` `>` `&` および
    // U+2028/U+2029 を `\uXXXX` 化済みであり、出力に HTML 活性文字が
    // 一切残らないことをモジュール内テスト（xss 回帰含む）が固定する。
    // json_ld() はこの中立化を経由する唯一の呼び出し元であり、
    // raw_html() の新たな迂回経路を追加するものではない（不変条件 2）。
    #[expect(
        clippy::disallowed_methods,
        reason = "ESCAPE-REVIEWED: 中立化済み JSON（< > & U+2028/2029 を \\uXXXX 化済みで HTML 活性文字を含まない）のみを渡す。json_ld のテストが出力に生の < > & が残らないことを固定する"
    )]
    let content = raw_html(neutralized);
    el(
        "script",
        vec![("type", "application/ld+json")],
        vec![content],
    )
}

/// JSON 文書全体から HTML/JS コンテキストで活性化しうる文字のみを
/// `\uXXXX` 形式へ全置換する（`"` `\` 制御文字には触れない。モジュール
/// doc の「意味保存の根拠」参照）。
fn escape_json_for_script(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        match c {
            '<' => out.push_str("\\u003C"),
            '>' => out.push_str("\\u003E"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;

    #[test]
    fn renders_expected_script_element_without_mangling_quotes() {
        let node = json_ld(r#"{"@context":"https://schema.org","name":"A"}"#);
        assert_eq!(
            render(&node),
            r#"<script type="application/ld+json">{"@context":"https://schema.org","name":"A"}</script>"#
        );
    }

    #[test]
    fn neutralizes_script_breakout_attempt() {
        let payload = r#"{"name":"</script><script>alert(1)</script>"}"#;
        let node = json_ld(payload);
        let html = render(&node);
        assert!(
            !html.contains('<') || html.matches("<script").count() == 1,
            "生の < が script 開始タグ以外に出現した: {html}"
        );
        assert!(
            !html.contains("</script><script>"),
            "script breakout 断片がそのまま出力された: {html}"
        );
        // 出力全体で `<` `>` `&` が使われるのは開始・終了タグそのものだけ
        // （中身は \uXXXX 化済み）であることを固定する。
        let inner_start = html.find('>').unwrap() + 1;
        let inner_end = html.rfind("</script>").unwrap();
        let inner = &html[inner_start..inner_end];
        assert!(!inner.contains('<'));
        assert!(!inner.contains('>'));
        assert!(!inner.contains('&'));
    }

    #[test]
    fn neutralizes_html_comment_injection_attempt() {
        let payload = r#"{"name":"<!--><script>alert(1)</script>-->"}"#;
        let html = render(&json_ld(payload));
        let inner_start = html.find('>').unwrap() + 1;
        let inner_end = html.rfind("</script>").unwrap();
        let inner = &html[inner_start..inner_end];
        assert!(!inner.contains('<'));
        assert!(!inner.contains('>'));
    }

    #[test]
    fn neutralizes_ampersand() {
        let payload = r#"{"name":"Tom & Jerry"}"#;
        let html = render(&json_ld(payload));
        assert!(!html.contains("Tom & Jerry"));
        assert!(html.contains(r"Tom \u0026 Jerry"));
    }

    #[test]
    fn neutralizes_line_terminators() {
        let payload = "{\"name\":\"a\u{2028}b\u{2029}c\"}";
        let html = render(&json_ld(payload));
        assert!(!html.contains('\u{2028}'));
        assert!(!html.contains('\u{2029}'));
        assert!(html.contains("a\\u2028b\\u2029c"));
    }

    #[test]
    fn empty_input_renders_empty_script_element() {
        let html = render(&json_ld(""));
        assert_eq!(html, r#"<script type="application/ld+json"></script>"#);
    }

    #[test]
    fn preserves_json_syntax_characters_untouched() {
        // `"` `\` および JSON エスケープ済み表記（`\n` 等）は中立化の
        // 対象外であり、JSON 構文を壊さずそのまま透過する。
        let payload = r#"{"quote":"a\"b","backslash":"a\\b","newline":"a\nb"}"#;
        let html = render(&json_ld(payload));
        assert!(html.contains(r#"a\"b"#));
        assert!(html.contains(r"a\\b"));
        assert!(html.contains(r"a\nb"));
    }

    #[test]
    fn invalid_json_input_still_produces_html_inert_output() {
        // json_ld は JSON バリデーションを行わない（fail-safe 設計）。
        // 不正な入力でも出力に生の HTML 活性文字が残らないことを固定する。
        let payload = "<script>alert(1)</script> not valid json &";
        let html = render(&json_ld(payload));
        let inner_start = html.find('>').unwrap() + 1;
        let inner_end = html.rfind("</script>").unwrap();
        let inner = &html[inner_start..inner_end];
        assert!(!inner.contains('<'));
        assert!(!inner.contains('>'));
        assert!(!inner.contains('&'));
    }
}
