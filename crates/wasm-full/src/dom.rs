//! DOM 更新の内部モジュール（`docs/design/wasm-full-architecture.md` 第 3.1 節）。
//!
//! 各配線モジュール共通の DOM 補助（`set_dom_attribute` 等）。

/// `element.set_attribute(name, value)` の薄いガード付きラッパー
/// （イシュー #401 の `fw gate` `url_validation_check` 契約に準拠、
/// `.claude/rules/security.md`）。各配線モジュール（`sidebar`/
/// `focus_visible`/`focus_trap`/`position`/`message_scroller` 等）の
/// 共通実装（REQ-11 gzip バンドルサイズ抑制）。
/// 呼び出し側は多くの場合 `&'static str` リテラルの属性名・値のみを
/// 渡すが、将来 DOM/アプリ由来の動的な `name`/`value` が渡されても
/// `fandhe_frontend_core::url` のガード関数群
/// （`is_event_handler_attr`/`is_url_attr`/`is_safe_url`/
/// `is_safe_srcset`）を経由する防御を保つ。`style` 属性は利用者の
/// インラインスタイルを破壊しないよう CSSOM の `set_property`
/// （`content_height`/`position` の `apply_css_vars` 等）で反映すべきで
/// あり、本関数では扱わない。
#[cfg(target_arch = "wasm32")]
pub(crate) fn set_dom_attribute(element: &web_sys::Element, name: &str, value: &str) {
    debug_assert!(
        !name.eq_ignore_ascii_case("style"),
        "style 属性は apply_css_vars を使うこと（利用者スタイルの上書き防止）"
    );
    if fandhe_frontend_core::is_event_handler_attr(name) {
        return;
    }
    if fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value) {
        return;
    }
    if name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value) {
        return;
    }
    let _ = element.set_attribute(name, value);
}

/// `start` から `root`（含む）まで祖先方向へ辿り、`data-scope`/`data-part`
/// が指定値と一致する最初の要素を返す。多数の配線モジュール
/// （`questionnaire`/`headless_timer`/`splitter`/`angle_slider`/`sidebar`/
/// `headless_clipboard`/`message_scroller` 等）の共通実装（REQ-11 gzip
/// バンドルサイズ抑制）。
#[cfg(target_arch = "wasm32")]
pub(crate) fn closest_matching(
    root: &web_sys::Element,
    start: &web_sys::Element,
    scope: &str,
    part: &str,
) -> Option<web_sys::Element> {
    let mut current = Some(start.clone());
    while let Some(element) = current {
        if !root.contains(Some(&element)) {
            break;
        }
        if crate::form_safe::get_attribute(&element, "data-scope").as_deref() == Some(scope)
            && crate::form_safe::get_attribute(&element, "data-part").as_deref() == Some(part)
        {
            return Some(element);
        }
        if element == *root {
            break;
        }
        current = crate::form_safe::parent_element(&element);
    }
    None
}

/// [`set_dom_attribute`] の `Result` 版（`element.set_attribute` の失敗を
/// 呼び出し元へ伝播したい配線層向け）。`headless_select`/`questionnaire`/
/// `headless_timer`/`headless_file_upload`/`headless_clipboard`/
/// `headless_avatar` の共通実装（REQ-11 gzip バンドルサイズ抑制）。
#[cfg(target_arch = "wasm32")]
pub(crate) fn set_dom_attribute_result(
    element: &web_sys::Element,
    name: &str,
    value: &str,
) -> Result<(), wasm_bindgen::JsValue> {
    if fandhe_frontend_core::is_event_handler_attr(name) {
        return Ok(());
    }
    if fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value) {
        return Ok(());
    }
    if name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value) {
        return Ok(());
    }
    element.set_attribute(name, value)
}

/// `start` から `root`（含む）まで祖先方向を辿り、`data-disabled` を持つ
/// 要素が 1 つでもあれば `true`（disabled な祖先・`root` 自身を境界とする
/// fail-closed 判定）。`sidebar`/`splitter`/`number_input` の共通実装
/// （REQ-11 gzip バンドルサイズ抑制）。
#[cfg(target_arch = "wasm32")]
pub(crate) fn has_disabled_ancestor(root: &web_sys::Element, start: &web_sys::Element) -> bool {
    let mut current = Some(start.clone());
    while let Some(element) = current {
        if crate::form_safe::has_attribute(&element, "data-disabled") {
            return true;
        }
        if !root.contains(Some(&element)) || element == *root {
            break;
        }
        current = crate::form_safe::parent_element(&element);
    }
    false
}

#[cfg(all(test, target_arch = "wasm32"))]
mod tests {
    use super::{closest_matching, has_disabled_ancestor};
    use wasm_bindgen_test::wasm_bindgen_test;

    wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

    /// `form` の部品の名前が `parentElement`・`getAttribute`・`hasAttribute` を隠しても、祖先の探索は正しい親を辿り、`root` に届いて属性を読む。
    #[wasm_bindgen_test]
    fn ancestor_walks_reach_the_root_through_a_form_whose_control_hides_parent_element() {
        let document = web_sys::window().unwrap().document().unwrap();
        let host = document.create_element("div").unwrap();
        document.body().unwrap().append_child(&host).unwrap();
        let probe = |controls: &str| {
            host.set_inner_html(&format!(
                r#"<div id="dom-r" data-scope="s" data-part="root" data-disabled="">
                     <form>{controls}<button id="dom-b">x</button></form>
                   </div>"#
            ));
            let root = document.get_element_by_id("dom-r").unwrap();
            let start = document.get_element_by_id("dom-b").unwrap();
            (
                closest_matching(&root, &start, "s", "root").is_some(),
                has_disabled_ancestor(&root, &start),
            )
        };
        // 部品が 1 つ・2 つ（`RadioNodeList`）・`contains` も隠す場合のどれも、`root` に届く。
        let failed: Vec<_> = [
            r#"<input name="other">"#,
            r#"<input name="parentElement">"#,
            r#"<input name="parentElement"><input name="parentElement">"#,
            r#"<input name="parentElement"><input name="contains">"#,
            // 部品の名前・id が属性の読み取りを隠す場合（1 つ・2 つ〔`RadioNodeList`〕）。
            r#"<input name="getAttribute">"#,
            r#"<input name="hasAttribute">"#,
            r#"<input name="getAttribute"><input name="getAttribute">"#,
            r#"<input id="getAttribute"><input id="hasAttribute">"#,
        ]
        .into_iter()
        .filter(|controls| probe(controls) != (true, true))
        .collect();
        host.remove();
        assert!(failed.is_empty(), "walk did not reach the root: {failed:?}");
    }
}
