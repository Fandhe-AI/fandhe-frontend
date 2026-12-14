//! テンプレート実体の束縛点まわりの純ロジック（DOM 非依存）。
//!
//! 書き込み先の特定（`Binding` の値の等価）と、前回値との比較による書き込み要否を決める。
//! URL 属性は外部の書き換えを次の更新で正すため、同値でも毎回書く。
//! `template_dom`（wasm32 配線層）がこの判定を使う。

use fandhe_frontend_core::{BindKind, Binding};

/// `bindings` の中から `target` と値が等しい束縛の添字を返す。無ければ `None`。
///
/// core は 1 要素内の属性重複を拒否するため、値の等価でスロットは一意に決まる。
/// 出所のテンプレートは見ないので、別テンプレート由来でも path と種別が同じ束縛は受け付ける。
pub(crate) fn find_slot(bindings: &[Binding], target: &Binding) -> Option<usize> {
    bindings.iter().position(|b| b == target)
}

/// 書き込みが必要なら `true`。前回値が無い、値が違う、または URL 属性なら `true`。
pub(crate) fn needs_write(kind: BindKind, prev: Option<&str>, next: &str) -> bool {
    match kind {
        BindKind::UrlAttr(_) => true,
        BindKind::Text | BindKind::Attr(_) => prev != Some(next),
    }
}

/// `clear` が DOM を書く必要があるなら `true`。
///
/// 属性は前回値が無ければ既に無いので書かない。テキストは前回値が空なら書かない。
/// URL 属性は外部の書き換えを正すため毎回外す。
pub(crate) fn needs_clear(kind: BindKind, prev: Option<&str>) -> bool {
    match kind {
        BindKind::UrlAttr(_) => true,
        BindKind::Attr(_) => prev.is_some(),
        BindKind::Text => prev != Some(""),
    }
}

/// 子のテキストが空のとき Text ノードを持たない親（RCDATA）なら `true`。
pub(crate) fn is_rcdata_tag(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("textarea") || tag.eq_ignore_ascii_case("title")
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{template, Template};

    const A: Template = template!("p"("class" = bind)[("a"("href" = bind)[text]) text]);
    const B: Template = template!("div"("id" = bind)[text]);

    #[test]
    fn find_slot_matches_by_value() {
        let bs = A.bindings();
        assert_eq!(bs.len(), 4);
        for (i, b) in bs.iter().enumerate() {
            assert_eq!(find_slot(bs, b), Some(i));
        }
    }

    #[test]
    fn find_slot_rejects_foreign_binding() {
        let foreign = B.bindings().first().unwrap();
        assert_eq!(find_slot(A.bindings(), foreign), None);
    }

    #[test]
    fn needs_write_truth_table() {
        for kind in [BindKind::Text, BindKind::Attr("class")] {
            assert!(needs_write(kind, None, " "));
            assert!(needs_write(kind, Some("a"), "b"));
            assert!(!needs_write(kind, Some("a"), "a"));
        }
        let url = BindKind::UrlAttr("href");
        assert!(needs_write(url, None, "/x"));
        assert!(needs_write(url, Some("/x"), "/x"));
        assert!(needs_write(url, Some("/x"), "/y"));
    }

    #[test]
    fn needs_clear_truth_table() {
        assert!(needs_clear(BindKind::Text, None));
        assert!(needs_clear(BindKind::Text, Some("a")));
        assert!(!needs_clear(BindKind::Text, Some("")));
        assert!(!needs_clear(BindKind::Attr("class"), None));
        assert!(needs_clear(BindKind::Attr("class"), Some("a")));
        assert!(needs_clear(BindKind::UrlAttr("href"), None));
        assert!(needs_clear(BindKind::UrlAttr("href"), Some("/x")));
    }

    #[test]
    fn rcdata_tags() {
        assert!(is_rcdata_tag("TEXTAREA"));
        assert!(is_rcdata_tag("title"));
        assert!(!is_rcdata_tag("p"));
    }
}
