//! 出力 HTML の fail-closed 検証（`bench/ssr/lib/verify.mjs` の 2 層判定に構造照合を加えたもの）。
//! HTML 文字列は組み立てず、字句分割したトークン列どうしで比較する。

use crate::workload::label;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Tag(String),
    Text(String),
}

/// ワークロード構成タグの許可リスト。
const ALLOWED_TAGS: &[&str] = &[
    "<html>",
    "</html>",
    "<body>",
    "</body>",
    "<header>",
    "</header>",
    "<h1>",
    "</h1>",
    "<table id=\"bench-table\">",
    "</table>",
    "<tbody>",
    "</tbody>",
    "<tr>",
    "</tr>",
    "<td>",
    "</td>",
    "<footer>",
    "</footer>",
    "<p>",
    "</p>",
];

fn tokenize(html: &str) -> Result<Vec<Tok>, String> {
    let mut toks = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        if rest.starts_with('<') {
            let end = rest.find('>').ok_or("unterminated tag")?;
            toks.push(Tok::Tag(rest[..=end].to_string()));
            rest = &rest[end + 1..];
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            toks.push(Tok::Text(rest[..end].to_string()));
            rest = &rest[end..];
        }
    }
    Ok(toks)
}

/// 既知の実体参照（対象 5 文字のみ）をデコードする。未知の `&...;` は `Err`。
fn decode_entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let n = if let Some(h) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                u32::from_str_radix(h, 16).ok()?
            } else {
                name.strip_prefix('#')?.parse::<u32>().ok()?
            };
            char::from_u32(n).filter(|c| matches!(c, '&' | '<' | '>' | '"' | '\''))
        }
    }
}

/// テキストを (生の単位, デコード後の文字) の列へ分解する。
fn units(text: &str) -> Result<Vec<(String, char)>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '&' {
            let end = rest.find(';').ok_or("unterminated entity")?;
            let dec = decode_entity(&rest[1..end])
                .ok_or_else(|| format!("unknown entity {}", &rest[..=end]))?;
            out.push((rest[..=end].to_string(), dec));
            rest = &rest[end + 1..];
        } else {
            out.push((c.to_string(), c));
            rest = &rest[c.len_utf8()..];
        }
    }
    Ok(out)
}

fn decode(text: &str) -> Result<String, String> {
    Ok(units(text)?.into_iter().map(|(_, c)| c).collect())
}

fn expected_tokens(rows: usize) -> Vec<Tok> {
    let tag = |s: &str| Tok::Tag(s.to_string());
    let text = |s: String| Tok::Text(s);
    let mut v = vec![
        tag("<html>"),
        tag("<body>"),
        tag("<header>"),
        tag("<h1>"),
        text("Benchmark".into()),
        tag("</h1>"),
        tag("</header>"),
        tag("<table id=\"bench-table\">"),
        tag("<tbody>"),
    ];
    for i in 0..rows {
        v.extend([
            tag("<tr>"),
            tag("<td>"),
            text(i.to_string()),
            tag("</td>"),
            tag("<td>"),
            text(label(i)),
            tag("</td>"),
            tag("</tr>"),
        ]);
    }
    v.extend([
        tag("</tbody>"),
        tag("</table>"),
        tag("<footer>"),
        tag("<p>"),
        text(format!("generated {rows} rows")),
        tag("</p>"),
        tag("</footer>"),
        tag("</body>"),
        tag("</html>"),
    ]);
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub escape_ok: bool,
    pub row_count_ok: bool,
    pub structure_ok: bool,
    /// 行 0 のラベルで 5 文字が出力された形（`&` `<` `>` `"` `'` の順）。
    pub escape_forms: Vec<(char, String)>,
}

impl Verdict {
    pub fn all_ok(&self) -> bool {
        self.escape_ok && self.row_count_ok && self.structure_ok
    }
}

pub fn verify(html: &str, rows: usize) -> Verdict {
    let toks = tokenize(html);
    let escape_ok = match &toks {
        Ok(t) => {
            !html.contains("<script")
                && t.iter().all(|k| match k {
                    Tok::Tag(s) => ALLOWED_TAGS.contains(&s.as_str()),
                    Tok::Text(_) => true,
                })
        }
        Err(_) => false,
    };
    let row_count_ok = html.matches("<tr").count() == rows;
    let structure_ok = toks.as_ref().is_ok_and(|t| {
        let exp = expected_tokens(rows);
        t.len() == exp.len()
            && t.iter().zip(&exp).all(|(a, b)| match (a, b) {
                (Tok::Tag(x), Tok::Tag(y)) => x == y,
                (Tok::Text(x), Tok::Text(y)) => decode(x).is_ok_and(|d| &d == y),
                _ => false,
            })
    });
    let escape_forms = toks.ok().map(|t| forms(&t)).unwrap_or_default();
    Verdict {
        escape_ok,
        row_count_ok,
        structure_ok,
        escape_forms,
    }
}

/// 行 0 のラベル（ヘッダ・先頭の連番に続く 2 つ目のテキスト）から出力形を集める。
fn forms(toks: &[Tok]) -> Vec<(char, String)> {
    let Some(Tok::Text(raw)) = toks.iter().filter(|t| matches!(t, Tok::Text(_))).nth(2) else {
        return Vec::new();
    };
    let Ok(us) = units(raw) else {
        return Vec::new();
    };
    ['&', '<', '>', '"', '\'']
        .into_iter()
        .filter_map(|c| {
            us.iter()
                .find(|(_, d)| *d == c)
                .map(|(r, _)| (c, r.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // テスト用の出力フィクスチャ（エンジンの出力を模した固定文字列）。
    // HTML を実行時に組み立てず、行数ごとの固定リテラルとして持つ。
    /// 検証器の入力に使う固定フィクスチャ（行数 1〜3、行 i のラベル末尾に `esc` 相当を含む）。
    macro_rules! fixture {
        (1, $($esc:tt)+) => {
            concat!(
                "<html><body><header><h1>Benchmark</h1></header><table id=\"bench-table\"><tbody>",
                "<tr><td>0</td><td>Row 0 ",
                $($esc)+,
                "</td></tr>",
                "</tbody></table><footer><p>generated 1 rows</p></footer></body></html>"
            )
        };
        (2, $($esc:tt)+) => {
            concat!(
                "<html><body><header><h1>Benchmark</h1></header><table id=\"bench-table\"><tbody>",
                "<tr><td>0</td><td>Row 0 ",
                $($esc)+,
                "</td></tr>",
                "<tr><td>1</td><td>Row 1 ",
                $($esc)+,
                "</td></tr>",
                "</tbody></table><footer><p>generated 2 rows</p></footer></body></html>"
            )
        };
        (3, $($esc:tt)+) => {
            concat!(
                "<html><body><header><h1>Benchmark</h1></header><table id=\"bench-table\"><tbody>",
                "<tr><td>0</td><td>Row 0 ",
                $($esc)+,
                "</td></tr>",
                "<tr><td>1</td><td>Row 1 ",
                $($esc)+,
                "</td></tr>",
                "<tr><td>2</td><td>Row 2 ",
                $($esc)+,
                "</td></tr>",
                "</tbody></table><footer><p>generated 3 rows</p></footer></body></html>"
            )
        };
    }

    macro_rules! full {
        () => {
            "&amp; &quot;quoted&quot; &#39;single&#39; &lt;script&gt;alert(1)&lt;/script&gt;"
        };
    }

    #[test]
    fn accepts_good_output() {
        let v = verify(fixture!(3, full!()), 3);
        assert!(v.all_ok(), "{v:?}");
        assert_eq!(v.escape_forms[0], ('&', "&amp;".to_string()));
        assert_eq!(v.escape_forms[4], ('\'', "&#39;".to_string()));
    }

    #[test]
    fn accepts_unescaped_quotes_and_gt() {
        let v = verify(
            fixture!(
                2,
                "&amp; \"quoted\" 'single' &lt;script>alert(1)&lt;/script>"
            ),
            2,
        );
        assert!(v.all_ok(), "{v:?}");
        assert_eq!(v.escape_forms[2], ('>', ">".to_string()));
    }

    #[test]
    fn detects_partial_leak_opening_tag_only() {
        let v = verify(
            fixture!(
                2,
                "&amp; \"quoted\" 'single' <script>alert(1)&lt;/script&gt;"
            ),
            2,
        );
        assert!(!v.escape_ok);
        assert!(!v.structure_ok);
    }

    #[test]
    fn rejects_unknown_entity_and_wrong_rows() {
        assert!(!verify(fixture!(2, "&nbsp;"), 2).structure_ok);
        assert!(!verify(fixture!(2, full!()), 3).row_count_ok);
    }

    #[test]
    fn rejects_extra_whitespace() {
        assert!(!verify(concat!(fixture!(1, full!()), "\n"), 1).structure_ok);
    }
}
