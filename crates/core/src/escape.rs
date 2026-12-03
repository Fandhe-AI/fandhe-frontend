//! `fandhe-frontend-core` の既定エスケープ実装（TASK-1.1a）。
//!
//! ノード木 API がテキストノード・属性値を HTML へシリアライズする際は、**必ずこのモジュールの関数を経由する**。
//! 迂回できるのは明示的オプトインの `raw_html()` のみで、新規の迂回経路を作らないことが全体の不変条件（REQ-1）。
//!
//! # 対象文字（OWASP XSS Prevention Cheat Sheet Rule #1 準拠）
//!
//! テキストノード・属性値の両コンテキストで次の 5 文字を同一の規則でエスケープする。
//!
//! - `&` → `&amp;`: **必ず最初に処理する**（他の置換結果を再エスケープしないため。順序はテストで固定）。
//! - `<` → `&lt;` / `>` → `&gt;`: タグ開始・終端の無効化。
//! - `"` → `&quot;` / `'` → `&#x27;`: 属性値からの脱出防止（`&apos;` は HTML4 非対応のため数値参照）。
//!
//! # 契約
//!
//! - 入力が既にエスケープ済みかは判定しない。`"&amp;"` は `"&amp;amp;"` になり、冪等ではない（REQ-1 の
//!   「常に同じ規則」を保つ仕様）。呼び出し元は「文字列は 1 回だけこの関数を通る」ことを守る。
//! - 属性値は常に二重引用符で囲むことをレンダリング側の責務とする。非 ASCII 文字は変更せず透過する。
//! - 対象外: JavaScript / CSS コンテキスト、タグ名・属性名の検証。URL の危険スキームはここでは防げず
//!   [`crate::is_safe_url`]（`docs/policy/attribute-output-policy.md`）が扱う。

/// 入力文字列を既定のエスケープ規則に従って HTML エンティティ化した新しい
/// `String` を返す。
///
/// テキストノード・属性値の両コンテキストで安全に埋め込める文字列を返す
/// （上表 5 文字を置換し、それ以外の文字はそのまま透過する）。
///
/// `fandhe-frontend-core` のノード木 API（TASK-1.1b）が、ユーザー由来の文字列を
/// テキストノード・属性値としてシリアライズする際に呼び出すことを想定する。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::escape_html;
///
/// assert_eq!(escape_html("<script>"), "&lt;script&gt;");
/// assert_eq!(escape_html("plain text"), "plain text");
/// ```
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    escape_html_into(input, &mut out);
    out
}

/// [`escape_html`] の書き込み先を呼び出し側の `String` バッファに委ねる版。
///
/// `render_into` のような呼び出し元が、ノード木のシリアライズ中に確保済みの
/// バッファへ直接追記できるようにし、中間 `String` の割り当てを避けるための
/// 契約を提供する。エスケープ規則・処理順序は [`escape_html`] と同一。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::escape_html_into;
///
/// let mut buf = String::from("prefix:");
/// escape_html_into("<b>", &mut buf);
/// assert_eq!(buf, "prefix:&lt;b&gt;");
/// ```
pub fn escape_html_into(input: &str, out: &mut String) {
    // エスケープ不要文字が続く区間はまとめて push_str し、置換が必要な
    // 1 文字ごとに都度 push_str するオーバーヘッドを避ける（区間一括コピー方式）。
    //
    // 走査自体は `char_indices` による UTF-8 デコードを伴う文字単位ではなく、
    // バイト列に対する対象 5 バイトの位置検索（`iter().position`）で行う
    // （イシュー #1325）。対象 5 文字（`&` `<` `>` `"` `'`）はすべて ASCII で
    // あり、UTF-8 の構造上マルチバイト文字を構成するバイトは先頭・継続バイト
    // ともに必ず 0x80 以上になる（ASCII バイトは常に 0x00〜0x7F）。したがって
    // 対象バイトへの一致はマルチバイト文字の内部バイトと偽陽性を起こさず、
    // 一致した位置 `idx` は常に char boundary（ASCII 1 文字の先頭かつ終端）
    // であるため `&input[last_end..idx]` のスライスは panic しない
    // （`unsafe` 不使用・`forbid(unsafe_code)` 維持）。
    //
    // `&` を最初に判定することが仕様上重要: 他の分岐が生成するエンティティ
    // （例: `&lt;`）自体を後から再エスケープしてしまう（二重エスケープ）
    // 事態を避けるため、判定順序ではなく元入力の走査順で `&` を検出した
    // 時点でそのまま `&amp;` に置換する（走査は 1 パスなので二重エスケープは
    // 発生しない）。この性質はバイト走査に置換しても不変（走査順序自体は
    // 変えていないため）。
    let bytes = input.as_bytes();
    let mut last_end = 0;
    while let Some(offset) = bytes[last_end..]
        .iter()
        .position(|&b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\''))
    {
        let idx = last_end + offset;
        let entity = match bytes[idx] {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            // `position` の述語が対象 5 バイトに限定済みのため、上記 4 分岐に
            // 一致しなければ残るのは `'` のみ。
            _ => "&#x27;",
        };
        out.push_str(&input[last_end..idx]);
        out.push_str(entity);
        // 対象 5 文字はいずれも ASCII（1 バイト）であるため `idx + 1` で
        // 次の走査開始位置へ進める（`ch.len_utf8()` 相当の可変長考慮は不要）。
        last_end = idx + 1;
    }
    out.push_str(&input[last_end..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 対象 5 文字それぞれが仕様どおりのエンティティに置換されることを固定する。
    #[test]
    fn escapes_each_target_character_to_its_specified_entity() {
        assert_eq!(escape_html("&"), "&amp;");
        assert_eq!(escape_html("<"), "&lt;");
        assert_eq!(escape_html(">"), "&gt;");
        assert_eq!(escape_html("\""), "&quot;");
        assert_eq!(escape_html("'"), "&#x27;");
    }

    /// PoC-3 と同型の XSS ペイロードが無害化されることを確認する
    /// （script タグ・属性脱出用の引用符を含む代表ケース）。
    #[test]
    fn neutralizes_script_tag_xss_payload() {
        assert_eq!(
            escape_html("<script>alert('xss')</script>"),
            "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;"
        );
    }

    /// `&` の先行処理を固定する: 入力中の `<` が生成した `&lt;` の `&` を
    /// 再度エスケープして `&amp;lt;` になってしまう二重エスケープ不全がないことを保証する。
    #[test]
    fn does_not_double_escape_generated_entities() {
        let escaped = escape_html("<");
        assert_eq!(escaped, "&lt;");
        assert_ne!(escaped, "&amp;lt;");
    }

    /// 非 ASCII（日本語・絵文字などマルチバイト UTF-8）は対象外文字として
    /// 破壊されず透過することを確認する。
    #[test]
    fn passes_through_non_ascii_characters_unchanged() {
        assert_eq!(escape_html("日本語テキスト"), "日本語テキスト");
        assert_eq!(escape_html("絵文字🎉です"), "絵文字🎉です");
        assert_eq!(escape_html("<日本語>"), "&lt;日本語&gt;");
    }

    /// 空文字列・エスケープ不要文字列はそのまま返る（無駄な確保・変更がない）ことを確認する。
    #[test]
    fn returns_input_unchanged_when_no_escaping_needed() {
        assert_eq!(escape_html(""), "");
        assert_eq!(
            escape_html("plain text without special chars"),
            "plain text without special chars"
        );
    }

    /// `escape_html_into` が呼び出し側バッファへの追記として機能し、
    /// 既存内容を破壊しないことを確認する（render_into からの利用契約）。
    #[test]
    fn escape_html_into_appends_to_existing_buffer() {
        let mut buf = String::from("prefix:");
        escape_html_into("<b>&\"'</b>", &mut buf);
        assert_eq!(buf, "prefix:&lt;b&gt;&amp;&quot;&#x27;&lt;/b&gt;");
    }

    /// 対象文字が連続する境界ケース。`char_indices` を使った区間コピー実装
    /// （`last_end` の更新）が連続する置換文字の間で 1 文字も取りこぼさない
    /// ことを固定する。
    #[test]
    fn escapes_consecutive_special_characters() {
        assert_eq!(
            escape_html("<<>>&&\"\"''"),
            "&lt;&lt;&gt;&gt;&amp;&amp;&quot;&quot;&#x27;&#x27;"
        );
    }

    /// 対象文字が入力の先頭・末尾に位置する境界ケース。区間コピーの開始位置
    /// （`last_end = 0`）・終了位置（走査末尾の `out.push_str(&input[last_end..])`）
    /// が正しく機能することを固定する。
    #[test]
    fn escapes_special_characters_at_string_boundaries() {
        assert_eq!(escape_html("<start"), "&lt;start");
        assert_eq!(escape_html("end>"), "end&gt;");
        assert_eq!(escape_html("&"), "&amp;");
    }

    /// 対象文字がマルチバイト UTF-8 文字（日本語・絵文字）に隣接する境界ケース。
    /// `ch.len_utf8()` によるバイトオフセット計算が対象文字の前後にある
    /// マルチバイト文字の境界を破壊しない（パニックしない・文字化けしない）
    /// ことを確認する。
    #[test]
    fn escapes_special_characters_adjacent_to_multibyte() {
        assert_eq!(escape_html("日<本>語"), "日&lt;本&gt;語");
        assert_eq!(escape_html("🎉&🎉"), "🎉&amp;🎉");
        assert_eq!(escape_html("<日本語>"), "&lt;日本語&gt;");
    }

    /// 再エスケープ仕様（本モジュール rustdoc 参照）を固定する: 既にエンティティ
    /// 化された入力を渡すと、その `&` も対象文字として扱われ二重エスケープ
    /// される。「賢い」既エスケープ判定は行わない設計を回帰的に保証する。
    #[test]
    fn re_escapes_already_escaped_input() {
        assert_eq!(escape_html("&amp;"), "&amp;amp;");
        assert_eq!(escape_html("&lt;"), "&amp;lt;");
    }

    /// 5 文字すべてが 1 つのペイロードに混在するケースを一括で固定する
    /// （実際の XSS ペイロードに近い、属性脱出＋タグ注入の混在パターン）。
    #[test]
    fn escapes_all_five_targets_in_mixed_payload() {
        let payload = "\"'<script>&</script>'\"";
        let escaped = escape_html(payload);
        assert_eq!(
            escaped,
            "&quot;&#x27;&lt;script&gt;&amp;&lt;/script&gt;&#x27;&quot;"
        );
    }

    /// 制御文字（改行・タブ・復帰）は対象外文字として変更されず透過することを
    /// 確認する（対象文字は上表 5 種のみという仕様の反対側の境界）。
    #[test]
    fn passes_through_control_characters_unchanged() {
        assert_eq!(
            escape_html("line1\nline2\ttab\rcr"),
            "line1\nline2\ttab\rcr"
        );
        assert_eq!(escape_html("<a\n&b>"), "&lt;a\n&amp;b&gt;");
    }

    /// `char_indices` を使う素朴な参照実装（本テスト内に閉じたプライベート
    /// 関数）。バイト位置検索方式（`escape_html_into` 本体、イシュー #1325）
    /// への置換前後で出力が変わっていないことを突合するための基準実装。
    fn reference_escape_html(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut last_end = 0;
        for (idx, ch) in input.char_indices() {
            let entity = match ch {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\'' => "&#x27;",
                _ => continue,
            };
            out.push_str(&input[last_end..idx]);
            out.push_str(entity);
            last_end = idx + ch.len_utf8();
        }
        out.push_str(&input[last_end..]);
        out
    }

    /// バイト位置検索方式の新実装が、`char_indices` ベースの参照実装と
    /// 境界クラスを網羅した決定的入力集合で完全に同一の出力を返すことを
    /// 固定する（イシュー #1325: 走査方式変更が既定エスケープの意味論
    /// （対象 5 文字・エンティティ・処理順序）を一切変えないことの保証）。
    #[test]
    fn matches_reference_char_indices_implementation() {
        let cases = [
            "",
            "&",
            "<",
            ">",
            "\"",
            "'",
            "&<>\"'",
            "'\"><&",
            "日本語テキスト",
            "絵文字🎉です",
            "<日本語>",
            "日<本>語",
            "🎉&🎉",
            "plain text without special chars",
            "line1\nline2\ttab\rcr",
            "<a\n&b>",
            "\"'<script>&</script>'\"",
            "<<>>&&\"\"''",
            "<start",
            "end>",
            &"safe text ".repeat(50),
            &format!("{}&{}", "x".repeat(200), "y".repeat(200)),
        ];
        for case in cases {
            assert_eq!(
                escape_html(case),
                reference_escape_html(case),
                "mismatch for input: {case:?}"
            );
        }
    }
}
