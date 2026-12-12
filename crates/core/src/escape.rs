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

use std::borrow::Cow;

/// 対象 5 文字（いずれも 0x40 未満）のビット集合。bit `b` が立つバイト `b` がエスケープ対象。
const TARGET_MASK: u64 = (1 << b'&') | (1 << b'<') | (1 << b'>') | (1 << b'"') | (1 << b'\'');

/// バイトが対象 5 文字のいずれかか。分岐のない 1 回のビット判定で行う。
#[inline(always)]
fn is_target(b: u8) -> bool {
    b < 64 && (TARGET_MASK >> b) & 1 == 1
}

/// 対象バイトに対応するエンティティを返す。`is_target` が真のバイトにだけ呼ぶ。
#[inline(always)]
fn entity_for(b: u8) -> &'static str {
    match b {
        b'&' => "&amp;",
        b'<' => "&lt;",
        b'>' => "&gt;",
        b'"' => "&quot;",
        _ => "&#x27;",
    }
}

/// 入力を既定のエスケープ規則で HTML エンティティ化する。
///
/// - 戻り値: 対象 5 文字を 1 つも含まない入力は `Cow::Borrowed`（確保なし）、含む入力は `Cow::Owned`。
/// - どちらも、テキストノード・属性値の両コンテキストへ安全に埋め込める文字列を表す。
///
/// # Examples
///
/// ```
/// use std::borrow::Cow;
/// use fandhe_frontend_core::escape_html;
///
/// assert_eq!(escape_html("<script>"), "&lt;script&gt;");
/// assert!(matches!(escape_html("plain text"), Cow::Borrowed("plain text")));
/// ```
pub fn escape_html(input: &str) -> Cow<'_, str> {
    let bytes = input.as_bytes();
    let Some(first) = bytes.iter().position(|&b| is_target(b)) else {
        return Cow::Borrowed(input);
    };
    let mut out = String::with_capacity(input.len() + input.len() / 8 + 8);
    out.push_str(&input[..first]);
    escape_tail(input, first, &mut out);
    Cow::Owned(out)
}

/// [`escape_html`] の書き込み先を呼び出し側の `String` バッファに委ねる版。
///
/// `render_into` のように確保済みバッファへ追記する呼び出し元向けで、中間 `String` を作らない。
/// エスケープ規則・処理順序は [`escape_html`] と同一。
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
    escape_tail(input, 0, out);
}

/// `input[start..]` を走査し、対象バイトの手前までを一括コピーしてエンティティへ置換する。
///
/// - 前提: `input[..start]` は呼び出し側が出力済みで、`start` は char boundary。
/// - 対象 5 文字は ASCII で、UTF-8 の多バイト文字を構成するバイトは常に 0x80 以上。
///   一致位置は必ず char boundary になるため、スライスは panic しない。
/// - 入力順の 1 パスで置換するため、生成したエンティティの `&` を再エスケープしない。
#[inline]
fn escape_tail(input: &str, start: usize, out: &mut String) {
    let bytes = input.as_bytes();
    let mut last_end = start;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if is_target(b) {
            out.push_str(&input[last_end..i]);
            out.push_str(entity_for(b));
            last_end = i + 1;
        }
        i += 1;
    }
    out.push_str(&input[last_end..]);
}

/// 描画時のエスケープ範囲。既定は [`EscapeProfile::Strict`]（全経路で 5 文字）。
///
/// [`EscapeProfile::Minimal`] は呼び出しごとの明示オプトインで、`render_with` にだけ渡せる。
/// 本文は `& < >`、二重引用符で囲んだ属性値は `& " < >` だけを置換する（`'` は通す）。
/// 前提: 属性値は常に二重引用符で囲む（レンダラが保証）。出力を単一引用符・引用符なしの属性値や
/// JS / CSS 文脈へ埋め込む用途には使えない。
/// `Node::Text` 単体の出力（`"` を通す）は、二重引用符を含むどの属性値文脈にも流用できない。URL・srcset・`on*`・属性名・タグ名の扱いは両者で同一。
/// 設計判断は `docs/design/escape-profile-opt-in.md`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EscapeProfile {
    /// 既定。`& < > " '` の 5 文字を本文・属性値の両方で置換する。
    #[default]
    Strict,
    /// 本文 `& < >`、二重引用符属性値 `& " < >` のみ置換する。
    Minimal,
}

/// 本文（要素の子テキスト）への書き込み先。属性値用の関数へは渡せない。
pub(crate) struct TextSink<'a>(&'a mut String);

/// 二重引用符で囲んだ属性値への書き込み先。本文用の関数へは渡せない。
pub(crate) struct DqAttrSink<'a>(&'a mut String);

/// プロファイルごとの文脈別エスケープ。非公開・封印（利用者は実装も呼び出しもできない）。
pub(crate) trait EscapeCtx {
    /// 本文を書き込む。
    fn text(input: &str, sink: &mut TextSink<'_>);
    /// 二重引用符属性値の中身を書き込む。
    fn dq_attr(input: &str, sink: &mut DqAttrSink<'_>);
}

/// [`EscapeProfile::Strict`] の実装。両文脈で [`escape_html_into`] と同一の規則。
pub(crate) struct StrictCtx;

/// [`EscapeProfile::Minimal`] の実装。
pub(crate) struct MinimalCtx;

const MINIMAL_TEXT_MASK: u64 = (1 << b'&') | (1 << b'<') | (1 << b'>');
const MINIMAL_DQ_ATTR_MASK: u64 = (1 << b'&') | (1 << b'<') | (1 << b'>') | (1 << b'"');

impl EscapeCtx for StrictCtx {
    #[inline]
    fn text(input: &str, sink: &mut TextSink<'_>) {
        escape_html_into(input, sink.0);
    }
    #[inline]
    fn dq_attr(input: &str, sink: &mut DqAttrSink<'_>) {
        escape_html_into(input, sink.0);
    }
}

impl EscapeCtx for MinimalCtx {
    #[inline]
    fn text(input: &str, sink: &mut TextSink<'_>) {
        escape_masked::<MINIMAL_TEXT_MASK>(input, sink.0);
    }
    #[inline]
    fn dq_attr(input: &str, sink: &mut DqAttrSink<'_>) {
        escape_masked::<MINIMAL_DQ_ATTR_MASK>(input, sink.0);
    }
}

/// 本文を `P` の規則で `out` へ追記する。
#[inline]
pub(crate) fn push_text<P: EscapeCtx>(out: &mut String, input: &str) {
    P::text(input, &mut TextSink(out));
}

/// ` name=` に続く `="値"` を書く。開き引用符・エスケープ・閉じ引用符を 1 箇所にまとめ、
/// [`DqAttrSink`] をここでしか作らないことで本文用規則の属性値への流用を型で防ぐ。
#[inline]
pub(crate) fn push_dq_attr_value<P: EscapeCtx>(out: &mut String, input: &str) {
    out.push_str("=\"");
    P::dq_attr(input, &mut DqAttrSink(out));
    out.push('"');
}

/// `MASK` に立つ ASCII バイトだけを置換する走査（区間一括コピー）。`MASK` は 0x40 未満のバイトのみ。
#[inline]
fn escape_masked<const MASK: u64>(input: &str, out: &mut String) {
    let bytes = input.as_bytes();
    let mut last_end = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 64 && (MASK >> b) & 1 == 1 {
            out.push_str(&input[last_end..i]);
            out.push_str(entity_for(b));
            last_end = i + 1;
        }
        i += 1;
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

    /// 決定的 LCG（外部依存なし）。
    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 33
    }

    fn has_target(s: &str) -> bool {
        s.chars().any(|c| matches!(c, '&' | '<' | '>' | '"' | '\''))
    }

    /// 1 入力について参照実装・`escape_html_into`・Cow の契約を一括検証する。
    fn check(input: &str) {
        let got = escape_html(input);
        assert_eq!(got, reference_escape_html(input), "input: {input:?}");
        let mut buf = String::new();
        escape_html_into(input, &mut buf);
        assert_eq!(buf, got, "into mismatch: {input:?}");
        match got {
            Cow::Borrowed(b) => {
                assert!(!has_target(input), "borrowed with target: {input:?}");
                assert_eq!(b.as_ptr(), input.as_ptr());
                assert_eq!(b.len(), input.len());
            }
            Cow::Owned(_) => assert!(has_target(input), "owned without target: {input:?}"),
        }
    }

    /// 全 ASCII 値を各長さ・各オフセットに置く網羅差分（8 バイト境界の前後を通す）。
    #[test]
    fn exhaustive_ascii_placement_matches_reference() {
        for len in 0..=33usize {
            for offset in 0..len.min(17) {
                for v in 0u8..128 {
                    let mut bytes = vec![b'a'; len];
                    bytes[offset] = v;
                    check(std::str::from_utf8(&bytes).unwrap());
                }
            }
        }
    }

    /// 多バイト文字が境界をまたぐ配置・対象文字との隣接を網羅する。
    #[test]
    fn multibyte_placements_match_reference() {
        for mb in ["日", "🎉", "é"] {
            for pre in 0..=17usize {
                for target in ["", "&", "<", ">", "\"", "'"] {
                    for post in 0..=9usize {
                        let s = format!("{}{mb}{target}{mb}{}", "a".repeat(pre), "b".repeat(post));
                        check(&s);
                        let s = format!("{}{target}{mb}{}", "a".repeat(pre), "b".repeat(post));
                        check(&s);
                    }
                }
            }
        }
    }

    /// 5 文字・ASCII・制御文字・多バイトを混ぜた擬似乱数入力で参照実装と一致する。
    #[test]
    fn pseudo_random_inputs_match_reference() {
        let pool = [
            "&", "<", ">", "\"", "'", "a", "Z", "0", " ", "\n", "\t", "\u{0}", "\u{7f}", "日",
            "🎉", "é",
        ];
        let mut state = 0x1234_5678_9abc_def0u64;
        for _ in 0..5000 {
            let len = (lcg(&mut state) % 48) as usize;
            let mut s = String::new();
            for _ in 0..len {
                s.push_str(pool[(lcg(&mut state) % pool.len() as u64) as usize]);
            }
            check(&s);
        }
    }

    /// 対象を含まない入力は借用で返り、含む入力は所有で返る。
    #[test]
    fn cow_borrows_only_when_no_target() {
        assert!(matches!(escape_html(""), Cow::Borrowed("")));
        assert!(matches!(escape_html("日本語🎉"), Cow::Borrowed(_)));
        assert!(matches!(escape_html("a'b"), Cow::Owned(_)));
    }
    fn min_text(s: &str) -> String {
        let mut o = String::new();
        push_text::<MinimalCtx>(&mut o, s);
        o
    }

    fn min_attr(s: &str) -> String {
        let mut o = String::new();
        push_dq_attr_value::<MinimalCtx>(&mut o, s);
        o
    }

    /// Minimal 本文は `& < >` のみ置換し、`"` と `'` は通す。
    #[test]
    fn minimal_text_escapes_only_amp_lt_gt() {
        assert_eq!(min_text("&<>\"'"), "&amp;&lt;&gt;\"'");
        assert_eq!(min_text("日本語<🎉>"), "日本語&lt;🎉&gt;");
        assert_eq!(min_text(""), "");
        assert_eq!(min_text("<<&&"), "&lt;&lt;&amp;&amp;");
    }

    /// Minimal 属性値は `& " < >` を置換し、`'` は通す。引用符で囲む。
    #[test]
    fn minimal_attr_escapes_amp_quote_lt_gt_and_wraps() {
        assert_eq!(min_attr("&<>\"'"), "=\"&amp;&lt;&gt;&quot;'\"");
        assert_eq!(
            min_attr("\" onmouseover=\"x"),
            "=\"&quot; onmouseover=&quot;x\""
        );
        assert_eq!(min_attr(""), "=\"\"");
    }

    /// 陰性対照: 本文用の出力は属性値として使うと `"` が生で残り判定に落ちる。
    #[test]
    fn minimal_text_rule_is_unsafe_in_attribute_negative_control() {
        let wrongly = format!("=\"{}\"", min_text("a\" b=\"c"));
        assert_eq!(wrongly, "=\"a\" b=\"c\"");
        assert_ne!(wrongly, min_attr("a\" b=\"c"));
    }

    /// ASCII 全値を含む入力で、参照実装（1 文字ずつの match）と一致する。
    #[test]
    fn minimal_matches_reference_over_ascii_and_pseudo_random() {
        fn reference(s: &str, quote: bool) -> String {
            let mut o = String::new();
            for c in s.chars() {
                match c {
                    '&' => o.push_str("&amp;"),
                    '<' => o.push_str("&lt;"),
                    '>' => o.push_str("&gt;"),
                    '"' if quote => o.push_str("&quot;"),
                    c => o.push(c),
                }
            }
            o
        }
        let all: String = (0u8..128).map(char::from).collect();
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut inputs = vec![all, "é&<日>\"'本".to_string()];
        for _ in 0..200 {
            let mut s = String::new();
            for _ in 0..40 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let pool = ['&', '<', '>', '"', '\'', 'a', 'é', '日', '🎉', ' '];
                s.push(pool[(seed % pool.len() as u64) as usize]);
            }
            inputs.push(s);
        }
        for s in &inputs {
            assert_eq!(min_text(s), reference(s, false));
            assert_eq!(min_attr(s), format!("=\"{}\"", reference(s, true)));
        }
    }
}
