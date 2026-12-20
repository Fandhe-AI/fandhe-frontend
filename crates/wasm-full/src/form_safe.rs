//! 祖先の探索で、`form` の部品の名前が `parentElement` を隠しても正しい親を得る。
//!
//! `HTMLFormElement` は、部品の名前と同じ名前のプロパティで部品を返す（`form.parentElement` が
//! `<input name="parentElement">` になる）。そこで `Node.prototype` の `parentElement` getter を、
//! 対象を receiver にして呼ぶ（`final`。ページの DOM が対象の node に付けた名前は読まない）。

use web_sys::Element;

mod proto {
    use web_sys::Element;

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        /// グローバルの `Node`。`final` の getter が `Node.prototype` から直接引かれる。
        pub type Node;

        #[wasm_bindgen::prelude::wasm_bindgen(method, getter, final, js_name = parentElement)]
        pub fn parent_element(this: &Node) -> Option<Element>;
    }
}

/// `el` の親要素。`Element.parentElement` と同じ結果（親が要素でなければ `None`）を、
/// `el` が `form` で部品が `parentElement` を隠していても返す。
///
/// - 戻り値: 切り離された木・`shadow root` 直下・文書直下では `None`
/// - 祖先の探索はここから先へ進めるので、`form` を越えても無効・読み取り専用の判定は落ちない
/// - `Node.prototype` が書き換えられて getter が投げたときは、`None` にせず例外になる
pub(crate) fn parent_element(el: &Element) -> Option<Element> {
    wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(el).parent_element()
}

#[cfg(test)]
mod tests {
    use super::parent_element;
    use wasm_bindgen_test::wasm_bindgen_test;

    wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

    fn doc() -> web_sys::Document {
        web_sys::window().unwrap().document().unwrap()
    }

    /// `form` の親を部品が隠す 4 つのやり方。返る親は、どれも `#fs-p`。
    fn cases() -> [(&'static str, &'static str); 4] {
        [
            // 1 つの部品が `parentElement` を隠す。
            (
                "hidden",
                r#"<div id="fs-p"><form id="fs-f"><input name="parentElement"></form></div>"#,
            ),
            // 部品が 2 つで、`parentElement` が `RadioNodeList` を返す。
            (
                "radio-node-list",
                r#"<div id="fs-p"><form id="fs-f"><input name="parentElement"><input name="parentElement"></form></div>"#,
            ),
            // `contains` も隠す（親が `form` を含むかを `contains` で確かめる実装を壊す）。
            (
                "contains",
                r#"<div id="fs-p"><form id="fs-f"><input name="parentElement"><input name="contains"></form></div>"#,
            ),
            // `form=` つきの `fieldset` が `form` の部品になり、`form` を含まない別の要素を返す。
            (
                "fieldset",
                r#"<fieldset name="parentElement" form="fs-f"></fieldset><div id="fs-p"><form id="fs-f"></form></div>"#,
            ),
        ]
    }

    #[wasm_bindgen_test]
    fn returns_the_built_in_parent_of_a_form() {
        let mut failed = Vec::new();
        for (case, markup) in cases() {
            let host = doc().create_element("div").unwrap();
            doc().body().unwrap().append_child(&host).unwrap();
            host.set_inner_html(markup);
            let form = doc().get_element_by_id("fs-f").unwrap();
            let p = doc().get_element_by_id("fs-p").unwrap();
            // 前提: 通常の `parentElement` は部品に隠され、`#fs-p` ではない（隠されないなら試験にならない）。
            // 戻り値は `RadioNodeList` かもしれないので、メソッドを呼ばずに同一性だけを比べる。
            let raw = js_sys::Reflect::get(&form, &"parentElement".into()).unwrap();
            if raw == wasm_bindgen::JsValue::from(p.clone()) {
                failed.push(format!("{case}: not clobbered"));
            }
            match parent_element(&form) {
                Some(got) if got.is_same_node(Some(&p)) => {}
                _ => failed.push(format!("{case}: wrong parent")),
            }
            host.remove();
        }
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[wasm_bindgen_test]
    fn matches_the_getter_for_detached_shadow_and_document_parents() {
        let d = doc();
        // 切り離された `form` は `None`。
        let holder = d.create_element("div").unwrap();
        holder.set_inner_html(r#"<form><input name="parentElement"></form>"#);
        let detached = holder.first_element_child().unwrap();
        detached.remove();
        assert!(parent_element(&detached).is_none());
        // `shadow root` 直下の要素は `None`。
        let host = d.create_element("div").unwrap();
        let shadow = host
            .attach_shadow(&web_sys::ShadowRootInit::new(web_sys::ShadowRootMode::Open))
            .unwrap();
        let in_shadow = d.create_element("form").unwrap();
        shadow.append_child(&in_shadow).unwrap();
        assert!(parent_element(&in_shadow).is_none());
        // `html` の親は文書で、要素ではないので `None`。
        assert!(parent_element(&d.document_element().unwrap()).is_none());
        // `form` でない要素は通常の親。
        let wrap = d.create_element("div").unwrap();
        let child = d.create_element("u").unwrap();
        wrap.append_child(&child).unwrap();
        assert!(parent_element(&child).unwrap().is_same_node(Some(&wrap)));
    }
}
