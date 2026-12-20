//! コンパイル時テンプレート（`template!`）と、静的 HTML 定数・束縛点の型（ADR-3、`docs/design/csr-dom-ownership-model.md`）。
//!
//! # 不変条件（REQ-1）
//!
//! - 静的部分の出どころは `template!` の引数に書いたリテラルだけ。マッチャはリテラルとキーワード
//!   （`text` / `bind` / `rows`）しか受けず、変数・式は `no rules expected` でコンパイルエラーになる。
//! - 子の `rows` は子一覧の置き場（要素の子はこれだけ、雛形全体で 1 つ、印は出さない）。入れ子は 1 段で、
//!   行の雛形は [`Template::nest_check`] を通す。
//! - 検証・エスケープ・HTML 生成・束縛点の収集は core の `const fn` が行う。違反は const 評価の失敗
//!   （E0080）になる。静的テキストと静的属性値は [`escape_html`](crate::escape_html) と同一規則でエスケープする。
//! - [`Template`] は記述木だけを入力に取る隠し API からしか作れない。生成済み HTML や束縛点配列を
//!   外から受ける口は無く、隠し API を実行時に直接呼んでも検証とエスケープを通る。
//! - `on*` 属性・`script`・`style`・`base`・`meta`・`link` 等はコンパイル時に拒否する。URL 属性・`srcset` の静的な値は
//!   実行時の [`is_safe_url`](crate::is_safe_url) より厳しい検証を通し、束縛した URL 属性の
//!   種類は属性名から自動で [`BindKind::UrlAttr`] になる。
//! - 束縛へ値を書く入口は [`Binding::checked`] だけで、戻り値の [`BoundValue`] は検証を通った値からしか
//!   作れない（フィールド非公開・`From`/`Default` なし）。CSR ランタイム・SSR 描画の書き込み関数は
//!   `&str` ではなく [`BoundValue`] を受ける形にして、書き込みを必ずこの入口へ通す。
//! - `srcdoc` は束縛できない。`style` は束縛できるが、値の検証は行わない（インライン CSS を許す
//!   CSP を前提にしない運用が必要）。`is` 等のカスタム要素用属性も通常の属性として束縛できる。
//!
//! # パスの契約
//!
//! [`Binding::path`] は `<template>` へパースした後のルート要素からの子インデックス列。
//! 子の間に空白を出さず、隣り合うテキスト・空テキスト・パーサが再構成する入れ子
//! （`table>tr`、`p>div`、暗黙に閉じる `rp>rp`・`optgroup>optgroup` 等、子孫全体での `a`・`button`・`form`・`nobr`・
//! 見出しの入れ子、`p` の子孫の `p` 終了要素、`li`・`dd`・`dt` の子孫の同種要素、`textarea`・`title` の子要素、
//! `option` の子要素）・`pre` 先頭改行・静的テキスト／静的属性値の CR と NUL を拒否して、記述木の添字と
//! DOM の添字を一致させる。`select` の子は `option`・`optgroup`、`optgroup` の子は `option` に限る。
//! テキスト束縛は雛形上では空白 1 文字のテキストノードになる。
//!
//! 子孫の規則は祖先の集合で判定するため、パーサが実際には付け替えない並び（`a>table>td>a` 等）も保守的に拒否する。
//! 既知の制限: 上記以外のパーサ補正（`<template>` 文脈のドキュメントモード依存の挙動等）は塞いでいない。
//! 実パースとの一致は CSR ランタイム側の wasm テストで確認する。
//!
//! # SSR 描画とハイドレーションの契約
//!
//! [`HtmlWriter::template`](crate::HtmlWriter::template) / [`render_template`](crate::render_template) は、
//! `values[i]` を `bindings()[i]` に対応させて書く。値は [`Binding::checked`] の戻り値（[`BoundValue`]）だけで、
//! `&str` を直接渡す口は無い。テキストは本文用、属性は属性用の既定エスケープを通り、URL 属性は書く直前にも再検証する。
//! `None` の属性は出さず、`None` のテキストは空として扱う。個数不一致・別の束縛の値は何も書かずに `Err`。
//! 照合は [`Binding`] の値の等価（種類・属性名・パス）で行う。同形の束縛なら検証は同一のため安全。
//!
//! ハイドレーション用の印は付けない。束縛点は [`Binding::path`]（ルート要素からの
//! 子インデックス列）で見つける。SSR の出力は [`Template::html`] と同じ要素・子の並びで、パス通りに辿れる。
//! 補正は 2 つだけ。
//!
//! - 空のテキスト束縛（値が空文字・`None`・NUL だけ）は、テキストノードが作られず後続の兄弟の添字がずれるため
//!   空コメント `<!---->` を書く。CSR 側はテキスト束縛のパスにコメントがあれば空の Text ノードに置き換える。
//!   親が `textarea` / `title` のときは空文字・`None` だけが対象で、何も書かない（子は 1 つだけで、CSR 側は
//!   Text が無ければ作る。RCDATA では NUL は U+FFFD になり Text が作られる）。
//! - `pre` / `textarea` / `listing` の先頭の子がテキスト束縛で値が `\n` か `\r` で始まるとき（`pre` / `listing`
//!   では先頭の NUL を除いて判定）、パーサが先頭の LF を 1 つ落とすため `\n` を 1 つ足す。
//!
//! 既知の制限: 値中の CR はパーサが LF に、NUL は除去または置換するため、Text の内容が値と一致しないことがある。
//! 子の位置は上の補正で保つ。ハイドレーション時の内容検証で不一致なら作り直す（fail-closed）。
//! マウント先からテンプレートのルート要素を見つける方法は呼び出し側の責務。
//!
//! # 例
//!
//! ```
//! use fandhe_frontend_core::{template, BindKind, Template};
//!
//! const ROW: Template = template!(
//!     "tr" ("class" = bind) [
//!         ("td" [ text ])
//!         ("td" [ ("a" ("href" = bind, "title" = "x") [ text ]) ])
//!     ]
//! );
//! assert_eq!(
//!     ROW.html(),
//!     r#"<tr><td> </td><td><a title="x"> </a></td></tr>"#
//! );
//! let kinds: Vec<_> = ROW.bindings().iter().map(|b| (b.kind(), b.path().to_vec())).collect();
//! assert_eq!(kinds[0], (BindKind::Attr("class"), vec![]));
//! assert_eq!(kinds[1], (BindKind::Text, vec![0, 0]));
//! assert_eq!(kinds[2], (BindKind::UrlAttr("href"), vec![1, 0]));
//! ```
//!
//! 実行時の値は静的部分へ渡せない（コンパイルエラー）。
//!
//! ```compile_fail
//! use fandhe_frontend_core::template;
//! let s = String::from("x");
//! let _ = template!("p" [ s ]);
//! ```
//!
//! 対になる正例（違いは `s` をリテラルにした 1 トークンだけ）。
//!
//! ```
//! use fandhe_frontend_core::template;
//! let _ = template!("p" [ "x" ]);
//! ```
//!
//! ```compile_fail
//! use fandhe_frontend_core::template;
//! let s = String::from("x");
//! let _ = template!("p" ("title" = s) [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("p" ("onclick" = "x") [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("p" ("onclick" = bind) [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("script" [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("a" ("href" = "javascript:alert(1)") [ "x" ]);
//! ```
//!
//! 対になる正例（`href` の値だけが違う）。
//!
//! ```
//! use fandhe_frontend_core::template;
//! let _ = template!("a" ("href" = "/x") [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("div onclick=x" [ "x" ]);
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("p" [ "a" text ]);
//! ```
//!
//! `rows` は要素の唯一の子に限る。
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("ul" [ rows "x" ]);
//! ```
//!
//! 対になる正例。
//!
//! ```
//! use fandhe_frontend_core::template;
//! let t = template!("li" [ text ("ul" [ rows ]) ]);
//! assert_eq!(t.html(), "<li> <ul></ul></li>");
//! assert_eq!(t.rows_path(), Some(&[1u16][..]));
//! ```
//!
//! ```compile_fail,E0080
//! use fandhe_frontend_core::template;
//! let _ = template!("div" [ ("ul" [ rows ]) ("ol" [ rows ]) ]);
//! ```

mod build;

pub(crate) use build::is_void;
pub use build::MAX_DEPTH;

/// [`HtmlWriter::template`](crate::HtmlWriter::template) / [`render_template`](crate::render_template) へ渡した値列の不整合。
///
/// どちらの場合も何も書かない（fail-closed）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateValueError {
    /// 値の個数が [`Template::bindings`] の個数と違う。
    CountMismatch {
        /// 束縛点の個数。
        expected: usize,
        /// 渡された値の個数。
        got: usize,
    },
    /// `index` 番目の値が、その位置の束縛点で [`Binding::checked`] を通したものではない。
    BindingMismatch {
        /// 不一致の位置。
        index: usize,
    },
}

impl core::fmt::Display for TemplateValueError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::CountMismatch { expected, got } => {
                write!(f, "template: expected {expected} values, got {got}")
            }
            Self::BindingMismatch { index } => {
                write!(f, "template: value {index} does not belong to its binding")
            }
        }
    }
}

impl std::error::Error for TemplateValueError {}

/// [`HtmlWriter::template_nested`](crate::HtmlWriter::template_nested) や
/// [`Template::nest_check`] が拒否した入れ子の不整合。何も書かない（fail-closed）。値は含めない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TemplateNestError {
    /// 親の雛形が子一覧の置き場（`rows`）を持たない。
    NoRowsSlot,
    /// 子の雛形も置き場を持つ（入れ子は 1 段だけ）。
    ChildHasRowsSlot,
    /// 子の雛形が置き場の要素の中に置けない並び。
    ChildNotAllowed,
    /// 子の行数が [`MAX_KEYED_LIST_ITEMS`](crate::keyed::MAX_KEYED_LIST_ITEMS) を超えた。
    TooManyRows {
        /// 渡された行数。
        count: usize,
    },
    /// 親の値列の不整合。
    Parent(TemplateValueError),
    /// 子の `row` 行目の値列の不整合。
    Row {
        /// 行の位置。
        row: usize,
        /// 不整合の内容。
        error: TemplateValueError,
    },
}

impl core::fmt::Display for TemplateNestError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoRowsSlot => f.write_str("template: parent has no rows slot"),
            Self::ChildHasRowsSlot => f.write_str("template: nesting is limited to one level"),
            Self::ChildNotAllowed => f.write_str("template: child row is not allowed here"),
            Self::TooManyRows { count } => write!(f, "template: too many child rows ({count})"),
            Self::Parent(e) => write!(f, "template: parent: {e}"),
            Self::Row { row, error } => write!(f, "template: child row {row}: {error}"),
        }
    }
}

impl std::error::Error for TemplateNestError {}

/// 束縛点の種類。属性名から自動で決まり、利用者は選べない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindKind {
    /// テキストノードの内容。
    Text,
    /// 通常の属性（属性名）。
    Attr(&'static str),
    /// URL 属性（[`URL_ATTRS`](crate::URL_ATTRS) と `srcset`）。値は [`Binding::checked`] が検証する。
    UrlAttr(&'static str),
}

/// 雛形上の動的な書き込み先。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    kind: BindKind,
    path: [u16; MAX_DEPTH],
    len: u8,
}

impl Binding {
    pub(crate) const EMPTY: Binding = Binding {
        kind: BindKind::Text,
        path: [0; MAX_DEPTH],
        len: 0,
    };

    /// `path[len..]` は 0 で埋める。収集時の作業領域に残る深い添字を持ち込まず、
    /// derive の等価が種類と [`Binding::path`] だけで決まるようにする。
    pub(crate) const fn new(kind: BindKind, path: &[u16; MAX_DEPTH], len: usize) -> Binding {
        let mut p = [0u16; MAX_DEPTH];
        let mut i = 0;
        while i < len {
            p[i] = path[i];
            i += 1;
        }
        Binding {
            kind,
            path: p,
            len: len as u8,
        }
    }

    /// 束縛点の種類。
    pub const fn kind(&self) -> BindKind {
        self.kind
    }

    /// ルート要素からの子インデックス列。空列はルート要素自身。
    pub fn path(&self) -> &[u16] {
        &self.path[..self.len as usize]
    }

    /// 束縛へ書く値の唯一の入口。URL 属性は `is_safe_url`、`srcset` は `is_safe_srcset` を通し、
    /// 通らなければ `None`。戻り値の [`BoundValue`] は検証元のこの束縛と不可分で、書き込み側は
    /// [`BoundValue`] だけを受け取り、書き込み先は [`BoundValue::binding`] から取る
    /// （別の `Binding` を併用しない）。通常の属性とテキストは変換せず通す
    /// （出力時のエスケープは書き込み側の責務で、既定エスケープ経路を使う）。
    #[inline(always)]
    pub fn checked<'b, 'v>(&'b self, value: &'v str) -> Option<BoundValue<'b, 'v>> {
        bound::check(self, value)
    }
}

/// 検証済みの値を専用モジュールに閉じ、検証を通さない生成を同モジュール外から書けないようにする。
mod bound {
    use super::{BindKind, Binding};

    /// [`Binding::checked`] を通った値と、その検証元の束縛。この型は検証以外では作れない。
    ///
    /// 書き込み先（パス・属性名・種別）は [`BoundValue::binding`] から取る。別の `Binding` と
    /// 組み合わせて書くことはできない。
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct BoundValue<'b, 'v> {
        binding: &'b Binding,
        value: &'v str,
    }

    impl<'b, 'v> BoundValue<'b, 'v> {
        /// 検証元の束縛（書き込み先）。
        pub const fn binding(&self) -> &'b Binding {
            self.binding
        }

        /// 検証済みの文字列。
        pub const fn as_str(&self) -> &'v str {
            self.value
        }
    }

    #[inline(always)]
    pub(super) fn check<'b, 'v>(
        binding: &'b Binding,
        value: &'v str,
    ) -> Option<BoundValue<'b, 'v>> {
        let ok = match binding.kind() {
            BindKind::UrlAttr(name) if name.eq_ignore_ascii_case("srcset") => {
                crate::is_safe_srcset(value)
            }
            BindKind::UrlAttr(_) => crate::is_safe_url(value),
            BindKind::Text | BindKind::Attr(_) => true,
        };
        ok.then_some(BoundValue { binding, value })
    }
}

pub use bound::BoundValue;

/// コンパイル時に確定した静的 HTML と束縛点。
#[derive(Clone, Copy, Debug)]
pub struct Template {
    html: &'static str,
    bindings: &'static [Binding],
    tree: &'static build::TNode,
    rows: Option<build::RowsSlot>,
}

impl Template {
    /// `<template>` へ入れる静的 HTML。
    pub const fn html(&self) -> &'static str {
        self.html
    }

    /// 束縛点を文書順に並べたもの（同じ要素では属性が先、子が後）。
    pub const fn bindings(&self) -> &'static [Binding] {
        self.bindings
    }

    /// 子一覧の置き場（`rows` を子に持つ要素）のルートからの子インデックス列。無ければ `None`。
    pub fn rows_path(&self) -> Option<&[u16]> {
        self.rows.as_ref().map(build::RowsSlot::path)
    }

    /// 子一覧の置き場を持つか。
    pub const fn has_rows(&self) -> bool {
        self.rows.is_some()
    }

    /// `child` を行として置き場へ入れてよいか。入れ子は 1 段だけで、パーサが付け替える並びは拒否する。
    ///
    /// - 前提: `self` が置き場を持ち、`child` は持たない
    /// - エラー: 置き場の要素の子として不可、または置き場の祖先と衝突する並び
    pub fn nest_check(&self, child: &Template) -> Result<(), TemplateNestError> {
        let slot = self.rows.ok_or(TemplateNestError::NoRowsSlot)?;
        if child.rows.is_some() {
            return Err(TemplateNestError::ChildHasRowsSlot);
        }
        let root = child.tree;
        if !build::child_allowed(slot.tag, root.tag)
            || build::anc_conflict(slot.anc, root.tag)
            || build::check_in(root, 1, slot.anc).is_err()
        {
            return Err(TemplateNestError::ChildNotAllowed);
        }
        Ok(())
    }

    /// 記述木（クレート内の描画用）。
    pub(crate) const fn tree(&self) -> &'static build::TNode {
        self.tree
    }
}

/// `template!` の展開先。直接使わない。
#[doc(hidden)]
pub mod __private {
    pub use super::build::{TAttr, TChild, TNode, TVal};
    use super::{build, Binding, Template};

    /// 1 つの記述木から一括で作った検証済みの HTML と束縛点。記述木からしか作れない。
    pub struct Compiled<const N: usize, const M: usize>(&'static TNode, [u8; N], [Binding; M]);

    impl<const N: usize, const M: usize> Compiled<N, M> {
        /// 記述木を検証し、HTML と束縛点を同じ木から作る。
        pub const fn build(root: &'static TNode) -> Self {
            let html = match build::render_array::<N>(root) {
                Ok(a) => a,
                Err(m) => panic!("{}", m),
            };
            let binds = match build::collect_array::<M>(root) {
                Ok(a) => a,
                Err(m) => panic!("{}", m),
            };
            Compiled(root, html, binds)
        }
    }

    /// 検証後の HTML バイト数。
    pub const fn html_len(root: &TNode) -> usize {
        match build::measure(root) {
            Ok(n) => n,
            Err(m) => panic!("{}", m),
        }
    }

    /// 検証後の束縛点数。
    pub const fn binding_count(root: &TNode) -> usize {
        match build::binding_count(root) {
            Ok(n) => n,
            Err(m) => panic!("{}", m),
        }
    }

    /// 検証済みの部品から `Template` を作る。記述木・HTML・束縛点は同じ `Compiled` から取る。
    pub const fn seal<const N: usize, const M: usize>(c: &'static Compiled<N, M>) -> Template {
        let html = match core::str::from_utf8(&c.1) {
            Ok(s) => s,
            Err(_) => panic!("template: rendered HTML is not UTF-8"),
        };
        Template {
            html,
            bindings: &c.2,
            tree: c.0,
            rows: build::find_rows(c.0),
        }
    }
}

/// コンパイル時テンプレートを作る。文法と制約はモジュール doc を参照。
///
/// - 要素: `"tag" ("name" = "literal", "name2" = bind)? [ 子... ]`
/// - 子: `"静的テキスト"` / `text`（テキスト束縛）/ `( 要素 )`
#[macro_export]
macro_rules! template {
    ($($t:tt)*) => {{
        const TREE: &'static $crate::template::__private::TNode = $crate::__fandhe_tpl_el!($($t)*);
        const LEN: usize = $crate::template::__private::html_len(TREE);
        const NB: usize = $crate::template::__private::binding_count(TREE);
        const C: $crate::template::__private::Compiled<LEN, NB> =
            $crate::template::__private::Compiled::build(TREE);
        $crate::template::__private::seal(&C)
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fandhe_tpl_el {
    ($tag:literal ( $($an:literal = $av:tt),* $(,)? ) [ $($c:tt)* ]) => {
        &$crate::template::__private::TNode {
            tag: $tag,
            attrs: &[ $( $crate::__fandhe_tpl_attr!($an, $av) ),* ],
            children: &[ $( $crate::__fandhe_tpl_child!($c) ),* ],
        }
    };
    ($tag:literal [ $($c:tt)* ]) => {
        &$crate::template::__private::TNode {
            tag: $tag,
            attrs: &[],
            children: &[ $( $crate::__fandhe_tpl_child!($c) ),* ],
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fandhe_tpl_attr {
    ($n:literal, bind) => {
        $crate::template::__private::TAttr {
            name: $n,
            value: $crate::template::__private::TVal::Bind,
        }
    };
    ($n:literal, $v:literal) => {
        $crate::template::__private::TAttr {
            name: $n,
            value: $crate::template::__private::TVal::Static($v),
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __fandhe_tpl_child {
    (text) => {
        $crate::template::__private::TChild::BindText
    };
    (rows) => {
        $crate::template::__private::TChild::Rows
    };
    (( $($e:tt)* )) => {
        $crate::template::__private::TChild::El($crate::__fandhe_tpl_el!($($e)*))
    };
    ($l:literal) => {
        $crate::template::__private::TChild::Text($l)
    };
}

#[cfg(test)]
mod tests {
    use super::build::{check_node, render_vec, TAttr, TChild, TNode, TVal};
    use super::*;
    use crate::{el, escape_html, render, text};

    const fn n(tag: &'static str, attrs: &'static [TAttr], children: &'static [TChild]) -> TNode {
        TNode {
            tag,
            attrs,
            children,
        }
    }
    const fn sa(name: &'static str, v: &'static str) -> TAttr {
        TAttr {
            name,
            value: TVal::Static(v),
        }
    }
    const fn ba(name: &'static str) -> TAttr {
        TAttr {
            name,
            value: TVal::Bind,
        }
    }

    fn ln(tag: &'static str, attrs: &[TAttr], children: &[TChild]) -> TNode {
        n(
            tag,
            Box::leak(attrs.to_vec().into_boxed_slice()),
            Box::leak(children.to_vec().into_boxed_slice()),
        )
    }

    fn err(node: &TNode) -> &'static str {
        match check_node(node, 1) {
            Err(m) => m,
            Ok(()) => "OK",
        }
    }

    #[test]
    fn equals_node_tree() {
        const T: Template = template!(
            "div" ("class" = "a&b<", "title" = "\"q\"'", "id" = bind) [
                "<script>alert(1)</script> é&"
                ("br" [])
                ("span" [ text ])
                ("p" [ ("b" [ "x" ]) text ])
            ]
        );
        let expect = el(
            "div",
            vec![("class", "a&b<"), ("title", "\"q\"'")],
            vec![
                text("<script>alert(1)</script> é&"),
                el("br", vec![], vec![]),
                el("span", vec![], vec![text(" ")]),
                el(
                    "p",
                    vec![],
                    vec![el("b", vec![], vec![text("x")]), text(" ")],
                ),
            ],
        );
        assert_eq!(T.html(), render(&expect));
        let got: Vec<_> = T
            .bindings()
            .iter()
            .map(|b| (b.kind(), b.path().to_vec()))
            .collect();
        assert_eq!(
            got,
            vec![
                (BindKind::Attr("id"), vec![]),
                (BindKind::Text, vec![2, 0]),
                (BindKind::Text, vec![3, 1]),
            ]
        );
    }

    #[test]
    fn static_escape_matches_escape_html() {
        const SAMPLES: &[&str] = &["", "plain", "<>&\"'", "日本語<b>", "a&amp;b", "'\"<script>"];
        for s in SAMPLES {
            let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
            let attrs: &'static [TAttr] = Box::leak(Box::new([sa("title", leaked)]));
            let node = ln("i", attrs, &[]);
            let out = String::from_utf8(render_vec(&node).unwrap()).unwrap();
            assert_eq!(out, format!("<i title=\"{}\"></i>", escape_html(s)));
        }
    }

    #[test]
    fn const_url_is_subset_of_runtime() {
        let ok = [
            "/a",
            "a/b",
            "#x",
            "?q=1",
            "https://e.com",
            "HTTP://E.COM",
            "mailto:a@b",
            "tel:+81",
            "",
            "/p/a:b",
            "//h/x",
        ];
        let ng = [
            "javascript:alert(1)",
            "JavaScript:x",
            "data:text/html,x",
            "vbscript:x",
            "java\tscript:x",
            " javascript:x",
            "\u{1}javascript:x",
            "blob:x",
            "日本:x",
            "http://a b",
        ];
        for (list, want) in [(&ok[..], true), (&ng[..], false)] {
            for v in list {
                let attrs: &'static [TAttr] = Box::leak(Box::new([sa(
                    "href",
                    Box::leak(v.to_string().into_boxed_str()),
                )]));
                let accepted = check_node(&ln("a", attrs, &[]), 1).is_ok();
                assert_eq!(accepted, want, "{v:?}");
                if accepted {
                    assert!(crate::is_safe_url(v), "{v:?}");
                }
            }
        }
        for (v, want) in [
            ("/a.png 1x, /b.png 2x", true),
            ("/a.png 1x, javascript:x 2x", false),
            ("data:x", false),
        ] {
            let attrs: &'static [TAttr] = Box::leak(Box::new([sa(
                "srcset",
                Box::leak(v.to_string().into_boxed_str()),
            )]));
            let accepted = check_node(&ln("img", attrs, &[]), 1).is_ok();
            assert_eq!(accepted, want, "{v:?}");
            if accepted {
                assert!(crate::is_safe_srcset(v));
            }
        }
    }

    #[test]
    fn rules_reject() {
        const T: &[TChild] = &[TChild::Text("a")];
        const E: &[TChild] = &[];
        assert!(err(&ln("script", &[], E)).contains("not allowed"));
        assert!(err(&ln("style", &[], E)).contains("not allowed"));
        assert!(err(&ln("svg", &[], E)).contains("not allowed"));
        assert!(err(&ln("div", &[sa("onclick", "x")], E)).contains("on*"));
        assert!(err(&ln("div", &[ba("ONCLICK")], E)).contains("on*"));
        assert!(err(&ln("div", &[sa("a b", "x")], E)).contains("attribute name"));
        assert!(err(&ln("Div", &[], E)).contains("tag name"));
        assert!(err(&ln("div onclick=x", &[], E)).contains("tag name"));
        assert!(err(&ln("div", &[sa("a", "1"), ba("A")], E)).contains("duplicate"));
        assert!(err(&ln("br", &[], T)).contains("void"));
        static VB: TNode = n("b", &[], &[]);
        for tag in ["param", "keygen", "basefont", "bgsound"] {
            assert!(err(&ln(tag, &[], T)).contains("void"), "{tag}");
            assert!(
                err(&ln(tag, &[], &[TChild::El(&VB)])).contains("void"),
                "{tag}"
            );
        }
        assert!(err(&ln("a", &[sa("href", "javascript:x")], E)).contains("URL"));
        assert!(err(&ln("div", &[], &[TChild::Text("a"), TChild::BindText])).contains("adjacent"));
        assert!(err(&ln("div", &[], &[TChild::BindText, TChild::Text("a")])).contains("adjacent"));
        assert!(err(&ln("div", &[], &[TChild::Text("")])).contains("empty"));
        assert!(err(&ln("pre", &[], &[TChild::Text("\nx")])).contains("newline"));
        static TD: TNode = n("td", &[], &[]);
        static TR: TNode = n("tr", &[], &[]);
        static DIV: TNode = n("div", &[], &[]);
        assert!(err(&ln("table", &[], &[TChild::El(&TR)])).contains("not allowed here"));
        assert!(err(&ln("p", &[], &[TChild::El(&DIV)])).contains("not allowed here"));
        assert!(err(&ln("div", &[], &[TChild::El(&TD)])).contains("not allowed here"));
        assert!(err(&ln("tr", &[], &[TChild::BindText])).contains("text"));
        assert_eq!(err(&ln("tr", &[], &[TChild::El(&TD)])), "OK");
        for tag in ["base", "meta", "link"] {
            assert!(
                err(&ln(tag, &[ba("href")], E)).contains("not allowed"),
                "{tag}"
            );
        }
        static B: TNode = n("b", &[], &[]);
        static RP: TNode = n("rp", &[], &[]);
        static RT: TNode = n("rt", &[], &[]);
        static RB: TNode = n("rb", &[], &[]);
        static OG: TNode = n("optgroup", &[], &[]);
        static SEARCH: TNode = n("search", &[], &[]);
        static FORM: TNode = n("form", &[], &[]);
        static NOBR: TNode = n("nobr", &[], &[]);
        static A: TNode = n("a", &[], &[]);
        static BUTTON: TNode = n("button", &[], &[]);
        for (parent, child) in [
            ("textarea", &B),
            ("title", &B),
            ("rp", &RP),
            ("rt", &RP),
            ("rp", &RT),
            ("rtc", &RB),
            ("p", &RT),
            ("optgroup", &OG),
            ("option", &OG),
            ("p", &SEARCH),
            ("form", &FORM),
            ("nobr", &NOBR),
            ("a", &A),
            ("button", &BUTTON),
        ] {
            let node = ln(parent, &[], Box::leak(Box::new([TChild::El(child)])));
            assert!(
                err(&node).contains("not allowed here"),
                "{parent}>{}",
                child.tag
            );
        }
        static RTC: TNode = n("rtc", &[], &[TChild::El(&RT)]);
        assert_eq!(err(&ln("ruby", &[], &[TChild::El(&RTC)])), "OK");
        assert_eq!(
            err(&ln("ruby", &[], &[TChild::El(&RB), TChild::El(&RP)])),
            "OK"
        );
        for t in ["\r\nx", "a\rb", "\0", "a\0b"] {
            let t: &'static str = Box::leak(t.to_string().into_boxed_str());
            let kids: &'static [TChild] = Box::leak(Box::new([TChild::Text(t)]));
            assert!(err(&ln("pre", &[], kids)).contains("CR and NUL"), "{t:?}");
            assert!(err(&ln("div", &[], kids)).contains("CR and NUL"), "{t:?}");
        }
        assert_eq!(err(&TR), "OK");
    }

    #[test]
    fn indirect_nesting_rejected() {
        static A: TNode = n("a", &[], &[]);
        static BTN: TNode = n("button", &[], &[]);
        static FORM: TNode = n("form", &[], &[]);
        static NOBR: TNode = n("nobr", &[], &[]);
        static DIV: TNode = n("div", &[], &[]);
        static P: TNode = n("p", &[], &[]);
        static H2: TNode = n("h2", &[], &[]);
        static LI: TNode = n("li", &[], &[]);
        static DD: TNode = n("dd", &[], &[]);
        static UL: TNode = n("ul", &[], &[TChild::El(&LI)]);
        static DL: TNode = n("dl", &[], &[TChild::El(&DD)]);
        static TABLE: TNode = n("table", &[], &[]);
        // 中継の `b` を挟んだ組（祖先, 子孫）。
        for (outer, inner) in [
            ("a", &A),
            ("button", &BTN),
            ("form", &FORM),
            ("nobr", &NOBR),
            ("p", &DIV),
            ("p", &P),
            ("p", &TABLE),
            ("p", &UL),
            ("h1", &H2),
            ("li", &LI),
            ("dt", &DD),
        ] {
            let mid = ln("b", &[], Box::leak(Box::new([TChild::El(inner)])));
            let mid: &'static TNode = Box::leak(Box::new(mid));
            let node = ln(outer, &[], Box::leak(Box::new([TChild::El(mid)])));
            assert!(
                err(&node).contains("not allowed here"),
                "{outer}>b>{}",
                inner.tag
            );
            // 2 段挟んでも拒否される。
            let mid2 = ln("i", &[], Box::leak(Box::new([TChild::El(mid)])));
            let mid2: &'static TNode = Box::leak(Box::new(mid2));
            let node = ln(outer, &[], Box::leak(Box::new([TChild::El(mid2)])));
            assert!(err(&node).contains("not allowed here"), "{outer}>i>b>..");
        }
        // 境界の `ul` / `dl` を挟む li・dd は許す。
        let n1 = ln("li", &[], Box::leak(Box::new([TChild::El(&UL)])));
        assert_eq!(err(&n1), "OK");
        let n2 = ln("dd", &[], Box::leak(Box::new([TChild::El(&DL)])));
        assert_eq!(err(&n2), "OK");
        // 無関係な子孫は許す。
        static SPAN: TNode = n("span", &[], &[TChild::Text("x")]);
        let mid = ln("b", &[], Box::leak(Box::new([TChild::El(&SPAN)])));
        let mid: &'static TNode = Box::leak(Box::new(mid));
        assert_eq!(
            err(&ln("p", &[], Box::leak(Box::new([TChild::El(mid)])))),
            "OK"
        );
        // 兄弟位置の同名は許す（祖先ではない）。
        let sib = ln(
            "div",
            &[],
            Box::leak(Box::new([TChild::El(&A), TChild::El(&A)])),
        );
        assert_eq!(err(&sib), "OK");
    }

    #[test]
    fn select_family_children() {
        static OPT: TNode = n("option", &[], &[TChild::Text("x")]);
        static OG: TNode = n("optgroup", &[], &[TChild::El(&OPT)]);
        static B: TNode = n("b", &[], &[]);
        static HR: TNode = n("hr", &[], &[]);
        static DIV: TNode = n("div", &[], &[]);
        assert_eq!(
            err(&ln("select", &[], &[TChild::El(&OG), TChild::El(&OPT)])),
            "OK"
        );
        for (parent, child) in [
            ("option", &B),
            ("option", &DIV),
            ("optgroup", &B),
            ("optgroup", &DIV),
            ("select", &B),
            ("select", &HR),
            ("select", &DIV),
        ] {
            let node = ln(parent, &[], Box::leak(Box::new([TChild::El(child)])));
            assert!(
                err(&node).contains("not allowed here"),
                "{parent}>{}",
                child.tag
            );
        }
        assert_eq!(err(&ln("option", &[], &[TChild::Text("t")])), "OK");
    }

    #[test]
    fn static_attr_cr_nul_and_new_forbidden() {
        for v in ["a\rb", "a\0b", "\r\n"] {
            let v: &'static str = Box::leak(v.to_string().into_boxed_str());
            let attrs: &'static [TAttr] = Box::leak(Box::new([sa("title", v)]));
            assert!(err(&ln("i", attrs, &[])).contains("CR and NUL"), "{v:?}");
        }
        let attrs: &'static [TAttr] = Box::leak(Box::new([sa("title", "a\nb\tc")]));
        assert_eq!(err(&ln("i", attrs, &[])), "OK");
        for tag in [
            "object",
            "embed",
            "applet",
            "portal",
            "fencedframe",
            "iframe",
        ] {
            assert!(err(&ln(tag, &[], &[])).contains("not allowed"), "{tag}");
        }
    }

    #[test]
    fn srcdoc_bind_rejected_style_allowed() {
        assert!(err(&ln("div", &[ba("srcdoc")], &[])).contains("srcdoc"));
        assert!(err(&ln("div", &[ba("SRCDOC")], &[])).contains("srcdoc"));
        assert_eq!(err(&ln("div", &[ba("style")], &[])), "OK");
        assert_eq!(err(&ln("div", &[ba("is")], &[])), "OK");
    }

    #[test]
    fn depth_limit() {
        static L0: TNode = n("b", &[], &[]);
        static L1: TNode = n("b", &[], &[TChild::El(&L0)]);
        static L2: TNode = n("b", &[], &[TChild::El(&L1)]);
        static L3: TNode = n("b", &[], &[TChild::El(&L2)]);
        static L4: TNode = n("b", &[], &[TChild::El(&L3)]);
        static L5: TNode = n("b", &[], &[TChild::El(&L4)]);
        static L6: TNode = n("b", &[], &[TChild::El(&L5)]);
        static L7: TNode = n("b", &[], &[TChild::El(&L6)]);
        static L8: TNode = n("b", &[], &[TChild::El(&L7)]);
        static L9: TNode = n("b", &[], &[TChild::El(&L8)]);
        static L10: TNode = n("b", &[], &[TChild::El(&L9)]);
        static L11: TNode = n("b", &[], &[TChild::El(&L10)]);
        static L12: TNode = n("b", &[], &[TChild::El(&L11)]);
        static L13: TNode = n("b", &[], &[TChild::El(&L12)]);
        static L14: TNode = n("b", &[], &[TChild::El(&L13)]);
        static L15: TNode = n("b", &[], &[TChild::El(&L14)]);
        static L16: TNode = n("b", &[], &[TChild::El(&L15)]);
        assert_eq!(err(&L15), "OK");
        assert!(err(&L16).contains("deep"));
    }

    #[test]
    fn kinds_and_accepts() {
        const T: Template =
            template!("a"("href" = bind, "SRC" = bind, "srcset" = bind, "class" = bind)[text]);
        let b = T.bindings();
        assert_eq!(b[0].kind(), BindKind::UrlAttr("href"));
        assert_eq!(b[1].kind(), BindKind::UrlAttr("SRC"));
        assert_eq!(b[2].kind(), BindKind::UrlAttr("srcset"));
        assert_eq!(b[3].kind(), BindKind::Attr("class"));
        assert_eq!(b[4].kind(), BindKind::Text);
        assert!(b[0].checked("javascript:alert(1)").is_none());
        assert_eq!(b[0].checked("/x").map(|v| v.as_str()), Some("/x"));
        assert!(b[2].checked("/a 1x, javascript:x 2x").is_none());
        assert!(b[2].checked("/a 1x, /b 2x").is_some());
        assert!(b[3].checked("javascript:ok-for-class").is_some());
        assert_eq!(b[4].path(), &[0]);
    }

    #[test]
    fn name_validators_agree_with_runtime() {
        for name in [
            "a", "a-b", "a1", "1a", "A", "", "a b", "a_b", "a:b", "x\"y", "a=b",
        ] {
            let node = ln(
                "div",
                Box::leak(Box::new([sa(
                    Box::leak(name.to_string().into_boxed_str()),
                    "v",
                )])),
                &[],
            );
            let ours = check_node(&node, 1).is_ok() && !crate::is_event_handler_attr(name);
            if ours {
                assert!(super::super::is_valid_attr_name(name), "{name:?}");
            }
            let tag: &'static str = Box::leak(name.to_string().into_boxed_str());
            if check_node(&ln(tag, &[], &[]), 1).is_ok() {
                assert!(super::super::is_valid_tag_name(tag), "{tag:?}");
            }
        }
    }
}
