//! 祖先の探索で、`form` の部品の名前が `parentElement`・`getAttribute`・`hasAttribute`・`tagName`・
//! `matches`・`contains` を隠しても正しい値を得る。
//!
//! `HTMLFormElement` は、部品の名前・`id` と同じ名前のプロパティで部品を返す（`form.parentElement` が
//! `<input name="parentElement">` になり、`form.getAttribute` が要素になって呼べなくなる）。そこで
//! `Node.prototype`・`Element.prototype` の getter・メソッドを、対象を receiver にして呼ぶ
//! （`final`。ページの DOM が対象の node に付けた名前は読まない）。
//!
//! 対象は、無効・読み取り専用などの抑止の判定が祖先方向に辿る要素（利用者の `form` を含みうる）への
//! 呼び出しに限る。自前の anatomy 要素を selector で引いた先への呼び出しには使わない。

use web_sys::Element;

mod proto {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        /// グローバルの `Node`。`final` の getter が `Node.prototype` から直接引かれる。
        pub type Node;

        #[wasm_bindgen::prelude::wasm_bindgen(method, getter, final, js_name = parentElement)]
        pub fn parent_element(this: &Node) -> Option<web_sys::Element>;

        #[wasm_bindgen::prelude::wasm_bindgen(method, final)]
        pub fn contains(this: &Node, other: Option<&web_sys::Node>) -> bool;

        /// グローバルの `Element`。`final` の呼び出しが `Element.prototype` から直接引かれる。
        pub type Element;

        #[wasm_bindgen::prelude::wasm_bindgen(method, final, js_name = getAttribute)]
        pub fn get_attribute(this: &Element, name: &str) -> Option<String>;

        #[wasm_bindgen::prelude::wasm_bindgen(method, final, js_name = hasAttribute)]
        pub fn has_attribute(this: &Element, name: &str) -> bool;

        #[wasm_bindgen::prelude::wasm_bindgen(method, getter, final, js_name = tagName)]
        pub fn tag_name(this: &Element) -> String;

        #[wasm_bindgen::prelude::wasm_bindgen(method, final, catch)]
        pub fn matches(this: &Element, selector: &str) -> Result<bool, wasm_bindgen::JsValue>;
    }
}

fn proto_element(el: &Element) -> &proto::Element {
    wasm_bindgen::JsCast::unchecked_ref::<proto::Element>(el)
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

/// `root.contains(other)` と同じ結果を、`root` が `form` で部品が `contains` を隠していても返す。
///
/// 配線の root が利用者の `form` のとき、抑止（`preventDefault`）を行うリスナーの先頭の範囲判定が
/// 例外で終わると抑止が外れる（fail-open）ので、そのリスナーの判定はここを通す。
pub(crate) fn contains(root: &Element, other: &Element) -> bool {
    wasm_bindgen::JsCast::unchecked_ref::<proto::Node>(root).contains(Some(other))
}

/// `Element.getAttribute` と同じ結果（属性がなければ `None`）を、`el` が `form` で部品が
/// `getAttribute` を隠していても返す。
pub(crate) fn get_attribute(el: &Element, name: &str) -> Option<String> {
    proto_element(el).get_attribute(name)
}

/// `Element.hasAttribute` と同じ結果を、`el` が `form` で部品が `hasAttribute` を隠していても返す。
pub(crate) fn has_attribute(el: &Element, name: &str) -> bool {
    proto_element(el).has_attribute(name)
}

/// `Element.tagName` と同じ結果を、`el` が `form` で部品が `tagName` を隠していても返す。
pub(crate) fn tag_name(el: &Element) -> String {
    proto_element(el).tag_name()
}

/// `Element.matches` と同じ結果を、`el` が `form` で部品が `matches` を隠していても返す。
///
/// `Err`（不正な selector）は呼び出し側で `false` として扱う。呼び出し側の selector は定数なので、
/// 実際には起きない。
pub(crate) fn matches(el: &Element, selector: &str) -> Result<bool, wasm_bindgen::JsValue> {
    proto_element(el).matches(selector)
}

#[cfg(test)]
mod tests {
    use super::{contains, get_attribute, has_attribute, matches, parent_element, tag_name};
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

    /// 部品の名前・`id` が `getAttribute`・`hasAttribute`・`tagName`・`matches` を隠す `form` でも、
    /// 組み込みの値が返る。`form` でない要素は通常の呼び出しと同じ結果になる。
    #[wasm_bindgen_test]
    fn reads_a_form_whose_controls_hide_the_element_methods() {
        let mut failed = Vec::new();
        for (case, controls) in [
            ("getAttribute", r#"<input name="getAttribute">"#),
            ("hasAttribute", r#"<input name="hasAttribute">"#),
            (
                "radio-node-list",
                r#"<input name="getAttribute"><input name="getAttribute">"#,
            ),
            ("id", r#"<input id="hasAttribute">"#),
            ("tagName", r#"<input name="tagName">"#),
            ("matches", r#"<input name="matches">"#),
        ] {
            let host = doc().create_element("div").unwrap();
            doc().body().unwrap().append_child(&host).unwrap();
            host.set_inner_html(&format!(r#"<form id="fs-a" data-x="1">{controls}</form>"#));
            let form = doc().get_element_by_id("fs-a").unwrap();
            // 前提: 通常の呼び出しは部品に隠されて関数ではない（隠されないなら試験にならない）。
            let hidden = ["getAttribute", "hasAttribute", "tagName", "matches"]
                .iter()
                .any(|n| {
                    let v = js_sys::Reflect::get(&form, &(*n).into()).unwrap();
                    v.is_object() && !v.is_function()
                });
            if !hidden {
                failed.push(format!("{case}: not clobbered"));
            }
            if get_attribute(&form, "data-x").as_deref() != Some("1")
                || get_attribute(&form, "data-none").is_some()
                || !has_attribute(&form, "data-x")
                || has_attribute(&form, "data-none")
                || tag_name(&form) != "FORM"
                || matches(&form, "form[data-x]") != Ok(true)
                || matches(&form, "div") != Ok(false)
                || matches(&form, "[").is_ok()
            {
                failed.push(format!("{case}: wrong value"));
            }
            host.remove();
        }
        // `form` 自身が `contains` を隠しても、範囲の判定は組み込みの結果を返す。
        let host = doc().create_element("div").unwrap();
        doc().body().unwrap().append_child(&host).unwrap();
        host.set_inner_html(r#"<form id="fs-c"><input name="contains"><b id="fs-in"></b></form><i id="fs-out"></i>"#);
        let form = doc().get_element_by_id("fs-c").unwrap();
        let inside = doc().get_element_by_id("fs-in").unwrap();
        let outside = doc().get_element_by_id("fs-out").unwrap();
        assert!(contains(&form, &inside) && contains(&form, &form) && !contains(&form, &outside));
        host.remove();
        host.set_inner_html(r#"<u id="fs-u" data-y="2"></u>"#);
        let plain = host.first_element_child().unwrap();
        assert_eq!(get_attribute(&plain, "data-y").as_deref(), Some("2"));
        assert!(has_attribute(&plain, "data-y") && !has_attribute(&plain, "data-z"));
        assert_eq!(tag_name(&plain), "U");
        assert!(failed.is_empty(), "{failed:?}");
    }
}
