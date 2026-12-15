//! テンプレート記述木の検証・HTML 生成・束縛点収集（すべて `const fn`）。
//!
//! 入力は `&'static` の記述木だけで、生成済み文字列を外から受ける口を持たない。
//! 検証違反は `Err` で返り、コンパイル時評価の中では const panic（E0080）になる。

use super::{BindKind, Binding};

/// ルートからの要素の段数の上限（束縛点パスの長さの上限でもある）。
pub const MAX_DEPTH: usize = 16;

/// 属性値の記述。
#[derive(Clone, Copy, Debug)]
pub enum TVal {
    /// 開発者が書いたリテラル。
    Static(&'static str),
    /// 実行時に束縛する値。
    Bind,
}

/// 属性の記述。
#[derive(Clone, Copy, Debug)]
pub struct TAttr {
    /// 属性名。
    pub name: &'static str,
    /// 属性値。
    pub value: TVal,
}

/// 子ノードの記述。
#[derive(Clone, Copy, Debug)]
pub enum TChild {
    /// 静的テキスト。
    Text(&'static str),
    /// テキスト束縛（雛形上は空白 1 文字のテキストノード）。
    BindText,
    /// 子一覧の置き場。この要素の子はこれだけで、印は出力しない。
    Rows,
    /// 子要素。
    El(&'static TNode),
}

/// 要素の記述。
#[derive(Clone, Copy, Debug)]
pub struct TNode {
    /// タグ名。
    pub tag: &'static str,
    /// 属性列。
    pub attrs: &'static [TAttr],
    /// 子ノード列。
    pub children: &'static [TChild],
}

/// パーサが挿入直後に閉じる要素（子を書くと兄弟へ付け替わり束縛点パスが崩れる）。
const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "hr", "img", "input", "keygen",
    "link", "meta", "param", "source", "track", "wbr",
];

/// 静的部分に書けない要素。パース結果が素直な子ノード列にならない、実行系を持つ、
/// または文書全体の遷移・解決先を変えるもの（`base`・`meta`・`link`）。
const FORBIDDEN: &[&str] = &[
    "script",
    "base",
    "meta",
    "link",
    "style",
    "template",
    "iframe",
    "noembed",
    "noframes",
    "noscript",
    "xmp",
    "plaintext",
    "svg",
    "math",
    "html",
    "head",
    "body",
    "frame",
    "frameset",
    "image",
    "object",
    "embed",
    "applet",
    "portal",
    "fencedframe",
];

/// 直前の `p` を自動で閉じる要素（HTML Standard の p 終了条件）。
const P_CLOSERS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "li",
    "listing",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "ul",
    "dd",
    "dt",
];

const TABLE_FAMILY: &[&str] = &[
    "tr", "td", "th", "thead", "tbody", "tfoot", "caption", "colgroup", "col",
];

/// 中身を RCDATA としてパースする要素（子要素を作れない）。
const RCDATA: &[&str] = &["textarea", "title"];

/// 「generate implied end tags」で閉じられる要素。
const IMPLIED_END: &[&str] = &[
    "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc",
];

/// テキストの子を持てない要素（パーサがテキストを移動・破棄する）。
const NO_TEXT_PARENTS: &[&str] = &[
    "table", "thead", "tbody", "tfoot", "tr", "colgroup", "select",
];

const fn eq(a: &str, b: &str) -> bool {
    eq_with(a, b, false)
}

const fn eq_ic(a: &str, b: &str) -> bool {
    eq_with(a, b, true)
}

const fn eq_with(a: &str, b: &str, ic: bool) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        let (x, y) = if ic {
            (a[i].to_ascii_lowercase(), b[i].to_ascii_lowercase())
        } else {
            (a[i], b[i])
        };
        if x != y {
            return false;
        }
        i += 1;
    }
    true
}

/// パーサが挿入直後に閉じる要素か（SSR 描画の終了タグ省略の判定）。
pub(crate) const fn is_void(tag: &str) -> bool {
    has(VOID, tag)
}

const fn has(list: &[&str], s: &str) -> bool {
    let mut i = 0;
    while i < list.len() {
        if eq(list[i], s) {
            return true;
        }
        i += 1;
    }
    false
}

const fn is_heading(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 2 && b[0] == b'h' && b[1] >= b'1' && b[1] <= b'6'
}

/// 小文字 ASCII 英字で始まり、小文字英数字と `-` だけで続くタグ名。
const fn valid_tag(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || !b[0].is_ascii_lowercase() {
        return false;
    }
    let mut i = 1;
    while i < b.len() {
        if !(b[i].is_ascii_lowercase() || b[i].is_ascii_digit() || b[i] == b'-') {
            return false;
        }
        i += 1;
    }
    true
}

const fn valid_attr(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if !(c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b':') {
            return false;
        }
        i += 1;
    }
    true
}

const fn is_event_attr(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 2 && b[0].eq_ignore_ascii_case(&b'o') && b[1].eq_ignore_ascii_case(&b'n')
}

const fn is_srcset(name: &str) -> bool {
    eq_ic(name, "srcset")
}

const fn is_url_name(name: &str) -> bool {
    let mut i = 0;
    while i < crate::URL_ATTRS.len() {
        if eq_ic(crate::URL_ATTRS[i], name) {
            return true;
        }
        i += 1;
    }
    false
}

/// 静的 URL の検証。実行時の `is_safe_url` より厳しい部分集合
/// （非 ASCII・制御文字・空白を含む値を拒否したうえで、スキームを許可リストで判定する）。
const fn safe_url_token(v: &[u8]) -> bool {
    let mut i = 0;
    while i < v.len() {
        let c = v[i];
        if c <= 0x20 || c >= 0x7f {
            return false;
        }
        i += 1;
    }
    let mut colon = v.len();
    i = 0;
    while i < v.len() {
        if v[i] == b':' {
            colon = i;
            break;
        }
        if matches!(v[i], b'/' | b'?' | b'#' | b'\\') {
            return true;
        }
        i += 1;
    }
    if colon == v.len() || colon == 0 || !v[0].is_ascii_alphabetic() {
        return true;
    }
    let mut j = 1;
    while j < colon {
        let c = v[j];
        if !(c.is_ascii_alphanumeric() || c == b'+' || c == b'.' || c == b'-') {
            return true;
        }
        j += 1;
    }
    scheme_is(v, colon, "http")
        || scheme_is(v, colon, "https")
        || scheme_is(v, colon, "mailto")
        || scheme_is(v, colon, "tel")
}

const fn scheme_is(v: &[u8], len: usize, s: &str) -> bool {
    let s = s.as_bytes();
    if len != s.len() {
        return false;
    }
    let mut i = 0;
    while i < len {
        if v[i].to_ascii_lowercase() != s[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn safe_srcset(v: &str) -> bool {
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] < 0x20 || b[i] >= 0x7f {
            return false;
        }
        i += 1;
    }
    // 候補ごと（`,` 区切り）に先頭トークンを検証する。
    let mut start = 0;
    while start <= b.len() {
        let mut end = start;
        while end < b.len() && b[end] != b',' {
            end += 1;
        }
        let mut s = start;
        while s < end && b[s] == b' ' {
            s += 1;
        }
        let mut e = s;
        while e < end && b[e] != b' ' {
            e += 1;
        }
        let (_, tail) = b.split_at(s);
        let (tok, _) = tail.split_at(e - s);
        if !safe_url_token(tok) {
            return false;
        }
        start = end + 1;
    }
    true
}

const fn static_url_ok(name: &str, value: &str) -> bool {
    if is_srcset(name) {
        safe_srcset(value)
    } else if is_url_name(name) {
        safe_url_token(value.as_bytes())
    } else {
        true
    }
}

pub(crate) const fn child_allowed(parent: &str, child: &str) -> bool {
    if has(RCDATA, parent) {
        return false;
    }
    // ruby の子は直前の暗黙に閉じる要素を閉じる（rp/rt は rtc を閉じない）。
    if eq(child, "rb") || eq(child, "rtc") {
        if has(IMPLIED_END, parent) {
            return false;
        }
    } else if (eq(child, "rp") || eq(child, "rt")) && has(IMPLIED_END, parent) && !eq(parent, "rtc")
    {
        return false;
    }
    if eq(parent, "table") {
        return eq(child, "caption")
            || eq(child, "colgroup")
            || eq(child, "thead")
            || eq(child, "tbody")
            || eq(child, "tfoot");
    }
    if eq(parent, "thead") || eq(parent, "tbody") || eq(parent, "tfoot") {
        return eq(child, "tr");
    }
    if eq(parent, "tr") {
        return eq(child, "td") || eq(child, "th");
    }
    if eq(parent, "colgroup") {
        return eq(child, "col");
    }
    if eq(parent, "select") {
        return eq(child, "option") || eq(child, "optgroup");
    }
    // select の子孫はブラウザ（customizable select の対応有無）でパース結果が変わるため、
    // option はテキストだけ、optgroup は option だけを許す。
    if eq(parent, "option") {
        return false;
    }
    if eq(parent, "optgroup") {
        return eq(child, "option");
    }
    if has(TABLE_FAMILY, child) {
        return false;
    }
    if eq(parent, "p") {
        return !has(P_CLOSERS, child);
    }
    if eq(parent, "li") {
        return !eq(child, "li");
    }
    if eq(parent, "dd") || eq(parent, "dt") {
        return !(eq(child, "dd") || eq(child, "dt"));
    }
    if eq(parent, "a") {
        return !eq(child, "a");
    }
    if eq(parent, "button") {
        return !eq(child, "button");
    }
    // form は form element pointer が設定済みだと内側の開始タグが無視され、
    // nobr は adoption agency で兄弟へ付け替わる。
    if eq(parent, "form") {
        return !eq(child, "form");
    }
    if eq(parent, "nobr") {
        return !eq(child, "nobr");
    }
    if is_heading(parent) {
        return !is_heading(child);
    }
    true
}

const ANC_A: u32 = 1;
const ANC_BUTTON: u32 = 1 << 1;
const ANC_FORM: u32 = 1 << 2;
const ANC_NOBR: u32 = 1 << 3;
const ANC_P: u32 = 1 << 4;
const ANC_HEADING: u32 = 1 << 5;
const ANC_LI: u32 = 1 << 6;
const ANC_DD: u32 = 1 << 7;

/// 祖先の集合へ `tag` を加える。`li` は `ul` 等、`dd`/`dt` は `dl` が境界になるので、そこで集合から外す。
const fn anc_with(anc: u32, tag: &str) -> u32 {
    let mut a = anc;
    if eq(tag, "ul") || eq(tag, "ol") || eq(tag, "menu") || eq(tag, "dir") {
        a &= !ANC_LI;
    }
    if eq(tag, "dl") {
        a &= !ANC_DD;
    }
    if eq(tag, "a") {
        a |= ANC_A;
    }
    if eq(tag, "button") {
        a |= ANC_BUTTON;
    }
    if eq(tag, "form") {
        a |= ANC_FORM;
    }
    if eq(tag, "nobr") {
        a |= ANC_NOBR;
    }
    if eq(tag, "p") {
        a |= ANC_P;
    }
    if is_heading(tag) {
        a |= ANC_HEADING;
    }
    if eq(tag, "li") {
        a |= ANC_LI;
    }
    if eq(tag, "dd") || eq(tag, "dt") {
        a |= ANC_DD;
    }
    a
}

/// 祖先のどれかが `child` の開始で閉じられる・付け替えられる組か（間接の入れ子を含む保守的な判定）。
pub(crate) const fn anc_conflict(anc: u32, child: &str) -> bool {
    (anc & ANC_A != 0 && eq(child, "a"))
        || (anc & ANC_BUTTON != 0 && eq(child, "button"))
        || (anc & ANC_FORM != 0 && eq(child, "form"))
        || (anc & ANC_NOBR != 0 && eq(child, "nobr"))
        || (anc & ANC_P != 0 && has(P_CLOSERS, child))
        || (anc & ANC_HEADING != 0 && is_heading(child))
        || (anc & ANC_LI != 0 && eq(child, "li"))
        || (anc & ANC_DD != 0 && (eq(child, "dd") || eq(child, "dt")))
}

/// パーサが正規化（CR）・破棄（NUL）する文字を含むか。
const fn has_cr_or_nul(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\r' || b[i] == 0 {
            return true;
        }
        i += 1;
    }
    false
}

type Check = Result<(), &'static str>;

macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(m) => return Err(m),
        }
    };
}

const fn check_attrs(node: &TNode) -> Check {
    let mut i = 0;
    while i < node.attrs.len() {
        let a = &node.attrs[i];
        if !valid_attr(a.name) {
            return Err("template: invalid attribute name");
        }
        if is_event_attr(a.name) {
            return Err("template: event handler attributes (on*) are not allowed");
        }
        let mut j = 0;
        while j < i {
            if eq_ic(node.attrs[j].name, a.name) {
                return Err("template: duplicate attribute on one element");
            }
            j += 1;
        }
        match a.value {
            TVal::Static(v) => {
                if has_cr_or_nul(v) {
                    return Err(
                        "template: CR and NUL in static attribute value are rewritten by the parser",
                    );
                }
                if !static_url_ok(a.name, v) {
                    return Err("template: static URL attribute value is not a safe URL");
                }
            }
            TVal::Bind => {
                if eq_ic(a.name, "srcdoc") {
                    return Err("template: srcdoc cannot be bound");
                }
            }
        }
        i += 1;
    }
    Ok(())
}

const fn check_children(node: &TNode, depth: usize, anc: u32) -> Check {
    if node.children.len() > u16::MAX as usize {
        return Err("template: too many children");
    }
    let no_text = has(NO_TEXT_PARENTS, node.tag);
    let mut prev_text = false;
    let mut i = 0;
    while i < node.children.len() {
        let is_text = match &node.children[i] {
            TChild::Text(s) => {
                if s.is_empty() {
                    return Err("template: empty static text is not a DOM node");
                }
                if has_cr_or_nul(s) {
                    return Err("template: CR and NUL in static text are rewritten by the parser");
                }
                if i == 0
                    && s.as_bytes()[0] == b'\n'
                    && (eq(node.tag, "pre") || eq(node.tag, "textarea") || eq(node.tag, "listing"))
                {
                    return Err("template: leading newline in pre/textarea/listing is dropped");
                }
                true
            }
            TChild::BindText => true,
            TChild::Rows => {
                if node.children.len() != 1 {
                    return Err("template: rows must be the only child of its element");
                }
                if has(RCDATA, node.tag) || eq(node.tag, "option") {
                    return Err("template: rows is not allowed in this element");
                }
                false
            }
            TChild::El(child) => {
                if !child_allowed(node.tag, child.tag) || anc_conflict(anc, child.tag) {
                    return Err("template: element is not allowed here (parser would restructure)");
                }
                tri!(check_in(child, depth + 1, anc));
                false
            }
        };
        if is_text {
            if no_text {
                return Err("template: text is not allowed directly in this element");
            }
            if prev_text {
                return Err("template: adjacent text nodes would be merged");
            }
        }
        prev_text = is_text;
        i += 1;
    }
    Ok(())
}

/// 要素 1 つ（と子孫）を検証する。
pub const fn check_node(node: &TNode, depth: usize) -> Check {
    if count_rows(node) > 1 {
        return Err("template: at most one rows slot is allowed");
    }
    check_in(node, depth, 0)
}

const fn count_rows(node: &TNode) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < node.children.len() {
        match &node.children[i] {
            TChild::Rows => n += 1,
            TChild::El(c) => n += count_rows(c),
            _ => {}
        }
        i += 1;
    }
    n
}

/// 子一覧の置き場（`rows` を子に持つ要素）の位置と、入れ子の可否判定に使う文脈。
#[derive(Clone, Copy, Debug)]
pub struct RowsSlot {
    path: [u16; MAX_DEPTH],
    len: u8,
    /// 置き場の要素のタグ名。
    pub tag: &'static str,
    /// 置き場の要素自身を含む祖先の集合。
    pub anc: u32,
}

impl RowsSlot {
    /// ルート要素からの子インデックス列。
    pub fn path(&self) -> &[u16] {
        &self.path[..self.len as usize]
    }
}

const fn find_rows_in(
    node: &TNode,
    path: &mut [u16; MAX_DEPTH],
    len: usize,
    anc: u32,
) -> Option<RowsSlot> {
    let anc = anc_with(anc, node.tag);
    let mut i = 0;
    while i < node.children.len() {
        match &node.children[i] {
            TChild::Rows => {
                let mut p = [0u16; MAX_DEPTH];
                let mut k = 0;
                while k < len {
                    p[k] = path[k];
                    k += 1;
                }
                return Some(RowsSlot {
                    path: p,
                    len: len as u8,
                    tag: node.tag,
                    anc,
                });
            }
            TChild::El(c) if len < MAX_DEPTH => {
                path[len] = i as u16;
                if let Some(r) = find_rows_in(c, path, len + 1, anc) {
                    return Some(r);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// 検証済みの木から置き場を探す。
pub const fn find_rows(root: &TNode) -> Option<RowsSlot> {
    let mut path = [0u16; MAX_DEPTH];
    find_rows_in(root, &mut path, 0, 0)
}

/// `anc` は `node` の祖先（`node` を含まない）の集合。
pub(crate) const fn check_in(node: &TNode, depth: usize, anc: u32) -> Check {
    if depth > MAX_DEPTH {
        return Err("template: nesting is too deep");
    }
    if !valid_tag(node.tag) {
        return Err("template: invalid tag name");
    }
    if has(FORBIDDEN, node.tag) {
        return Err("template: this element is not allowed in a static template");
    }
    tri!(check_attrs(node));
    if has(VOID, node.tag) && !node.children.is_empty() {
        return Err("template: void element cannot have children");
    }
    check_children(node, depth, anc_with(anc, node.tag))
}

struct Sink<'a> {
    buf: &'a mut [u8],
    pos: usize,
    write: bool,
}

impl Sink<'_> {
    const fn put(&mut self, b: u8) {
        if self.write && self.pos < self.buf.len() {
            self.buf[self.pos] = b;
        }
        self.pos += 1;
    }

    const fn puts(&mut self, s: &str) {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            self.put(b[i]);
            i += 1;
        }
    }

    /// `escape_html`（Strict）と同一の規則。
    const fn esc(&mut self, s: &str) {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'&' => self.puts("&amp;"),
                b'<' => self.puts("&lt;"),
                b'>' => self.puts("&gt;"),
                b'"' => self.puts("&quot;"),
                b'\'' => self.puts("&#x27;"),
                c => self.put(c),
            }
            i += 1;
        }
    }

    const fn emit(&mut self, node: &TNode) {
        self.put(b'<');
        self.puts(node.tag);
        let mut i = 0;
        while i < node.attrs.len() {
            if let TVal::Static(v) = node.attrs[i].value {
                self.put(b' ');
                self.puts(node.attrs[i].name);
                self.puts("=\"");
                self.esc(v);
                self.put(b'"');
            }
            i += 1;
        }
        self.put(b'>');
        if has(VOID, node.tag) {
            return;
        }
        i = 0;
        while i < node.children.len() {
            match &node.children[i] {
                TChild::Text(s) => self.esc(s),
                TChild::BindText => self.put(b' '),
                TChild::Rows => {}
                TChild::El(c) => self.emit(c),
            }
            i += 1;
        }
        self.puts("</");
        self.puts(node.tag);
        self.put(b'>');
    }
}

/// 検証して出力バイト数を返す。
pub const fn measure(root: &TNode) -> Result<usize, &'static str> {
    tri!(check_node(root, 1));
    let mut s = Sink {
        buf: &mut [],
        pos: 0,
        write: false,
    };
    s.emit(root);
    Ok(s.pos)
}

/// 検証して `N` バイトへ書き出す。長さ不一致は `Err`。
pub const fn render_array<const N: usize>(root: &TNode) -> Result<[u8; N], &'static str> {
    tri!(check_node(root, 1));
    let mut arr = [0u8; N];
    let mut s = Sink {
        buf: &mut arr,
        pos: 0,
        write: true,
    };
    s.emit(root);
    if s.pos != N {
        return Err("template: rendered length mismatch");
    }
    Ok(arr)
}

/// 実行時に可変長で書き出す（テスト用）。
#[cfg(test)]
pub fn render_vec(root: &TNode) -> Result<Vec<u8>, &'static str> {
    let n = measure(root)?;
    let mut v = vec![0u8; n];
    let mut s = Sink {
        buf: &mut v,
        pos: 0,
        write: true,
    };
    s.emit(root);
    Ok(v)
}

const fn attr_kind(name: &'static str) -> BindKind {
    if is_srcset(name) || is_url_name(name) {
        BindKind::UrlAttr(name)
    } else {
        BindKind::Attr(name)
    }
}

const fn push(
    out: &mut [Binding],
    n: &mut usize,
    kind: BindKind,
    path: &[u16; MAX_DEPTH],
    len: usize,
) {
    if *n < out.len() {
        out[*n] = Binding::new(kind, path, len);
    }
    *n += 1;
}

const fn collect_into(
    node: &TNode,
    path: &mut [u16; MAX_DEPTH],
    len: usize,
    out: &mut [Binding],
    n: &mut usize,
) {
    let mut i = 0;
    while i < node.attrs.len() {
        if let TVal::Bind = node.attrs[i].value {
            push(out, n, attr_kind(node.attrs[i].name), path, len);
        }
        i += 1;
    }
    i = 0;
    while i < node.children.len() {
        if len < MAX_DEPTH {
            path[len] = i as u16;
            match &node.children[i] {
                TChild::BindText => push(out, n, BindKind::Text, path, len + 1),
                TChild::El(c) => collect_into(c, path, len + 1, out, n),
                TChild::Text(_) | TChild::Rows => {}
            }
        }
        i += 1;
    }
}

/// 検証して束縛点の数を返す。
pub const fn binding_count(root: &TNode) -> Result<usize, &'static str> {
    tri!(check_node(root, 1));
    let mut path = [0u16; MAX_DEPTH];
    let mut n = 0;
    collect_into(root, &mut path, 0, &mut [], &mut n);
    Ok(n)
}

/// 検証して束縛点を文書順に `M` 個集める。個数不一致は `Err`。
pub const fn collect_array<const M: usize>(root: &TNode) -> Result<[Binding; M], &'static str> {
    tri!(check_node(root, 1));
    let mut path = [0u16; MAX_DEPTH];
    let mut out = [Binding::EMPTY; M];
    let mut n = 0;
    collect_into(root, &mut path, 0, &mut out, &mut n);
    if n != M {
        return Err("template: binding count mismatch");
    }
    Ok(out)
}
