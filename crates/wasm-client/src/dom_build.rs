//! `fandhe_frontend_core::Node` 木から DOM 部分木を構築する（wasm32 専用）。
//!
//! `set_inner_html` / `insert_adjacent_html` は呼ばず、`create_element` /
//! `set_attribute` / `append_child` だけで組み立てる。
//!
//! - `Node::RawHtml` を含む部分木は全体を構築失敗（`None`）にする（fail-closed）。
//!   debug ビルドのみ英語固定文言の警告を出す。
//! - イベントハンドラ属性・危険な URL・危険な `srcset` は書き込まない。
//! - `<svg>` は SVG 名前空間へ切り替え、子孫へ引き継ぐ。
//!
//! 呼び出し元は [`crate::subtree::replace_subtree`]、`fandhe-frontend-wasm-full`
//! の遷移描画、crate 内部の一覧挿入。

use fandhe_frontend_core::Node;
use web_sys::Document;

/// Node 木から detached な DOM 部分木を構築する（`RawHtml` を含めば `None`）。
///
/// `create_element` / `set_text_content` / `set_attribute` / `append_child` の
/// 再帰だけで組み立て、`innerHTML` / `insert_adjacent_html` は使わない。
/// テキスト・属性値は HTML としてパースされないため、既定エスケープと同じく
/// breakout 系 XSS の経路にならない。
///
/// - `Node::RawHtml` を含む部分木は全体を構築失敗（`None`）にする fail-closed。
///   debug ビルドのみ `console` へ英語固定文言の警告を出す。この契約は
///   呼び出し元を問わず不変。
/// - イベントハンドラ属性（`on*`）は書き込まない。
/// - URL 属性は `render_into`（fandhe-frontend-core）と同一の検証を通し、
///   危険なスキーム（`javascript:` 等）は書き込まない。`srcset` はカンマ区切りの
///   候補ごとに検証する（`docs/policy/attribute-output-policy.md`）。
///
/// 祖先の名前空間を持たない単独呼び出し（HTML 名前空間が既定）向けの薄い
/// ラッパー。祖先の名前空間を引き継ぐ構築は [`build_dom_node_with_namespace`]。
pub fn build_dom_node(document: &Document, node: &Node) -> Option<web_sys::Node> {
    build_dom_node_with_namespace(document, node, None)
}

/// SVG 要素の名前空間 URI
/// （[MDN: Element.namespaceURI](https://developer.mozilla.org/en-US/docs/Web/API/Element/namespaceURI)）。
pub(crate) const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// [`build_dom_node`] の名前空間対応版（内部実装）。
///
/// `Document::create_element` は常に HTML 名前空間の要素を生成する。HTML
/// パーサと違い `<svg>` 配下を自動で SVG 名前空間へ切り替えないため、
/// 祖先の名前空間を `namespace` 引数で明示的に引き継ぐ。
///
/// `tag` 自体が `"svg"` の場合は、渡された `namespace`（祖先から引き継いだ
/// 値）に関わらず SVG 名前空間へ切り替える。これにより `<svg>` 要素それ
/// 自体を含むノード木をまるごと新規構築するケース（`fandhe-frontend-wasm-full`
/// の遷移描画 `nav.rs` 等、`namespace` が `None` から始まる呼び出し）でも
/// HTML パーサと同じ挙動を再現する。決定した名前空間は子孫へそのまま
/// 引き継ぐ（`foreignObject` 等での名前空間の再切り替えは本経路のスコープ
/// 外、SignaturePad の SVG 構造には現れない）。
pub(crate) fn build_dom_node_with_namespace(
    document: &Document,
    node: &Node,
    namespace: Option<&str>,
) -> Option<web_sys::Node> {
    match node {
        Node::Text(text) => Some(document.create_text_node(text).into()),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let element_namespace = if *tag == "svg" {
                Some(SVG_NAMESPACE)
            } else {
                namespace
            };
            // `.ok()?`: `create_element`/`create_element_ns` の失敗（不正な
            // タグ名等）は関数冒頭であり、まだ何も構築していないため
            // ロールバック対象は存在しない。失敗を `?` で即座に呼び出し元へ
            // 伝播する（本関数「fail-closed」契約と同型）。
            let element = match element_namespace {
                Some(ns) => document.create_element_ns(Some(ns), tag).ok()?,
                None => document.create_element(tag).ok()?,
            };
            for (name, value) in attrs {
                if fandhe_frontend_core::is_event_handler_attr(name) {
                    // イベントハンドラ属性は一律出力しない（`lib.rs` 不変条件 1）。
                    continue;
                }
                if fandhe_frontend_core::is_url_attr(name)
                    && !fandhe_frontend_core::is_safe_url(value)
                {
                    // 危険スキームの URL 属性は書き込まない（fail-closed）。
                    continue;
                }
                // `srcset` はカンマ区切りの URL 候補を持つ特殊構文のため
                // `is_url_attr` の対象外。`render_into`/`binding_dom.rs` と
                // 同一の `is_safe_srcset` で候補分割検証する。
                if name.eq_ignore_ascii_case("srcset")
                    && !fandhe_frontend_core::is_safe_srcset(value)
                {
                    continue;
                }
                // 属性書き込み失敗（不正な属性名等の `InvalidCharacterError`
                // 相当）を無視すると、当該属性が欠落した不完全な要素が
                // あたかも完全に構築できたかのように呼び出し元へ返り、
                // `insert_before_batch`/`replace_root`/`replace_item_children`
                // 等の後続コミット処理がそれを「達成」として確定してしまう。
                // `element` は本関数外にまだ一切共有されていない detached
                // ノードのため、ここで `None` を返すだけで実 DOM への
                // 副作用は残らない（fail-closed、本関数の「部分木全体を
                // 構築失敗として伝播する」契約と同型）。
                element.set_attribute(name, value).ok()?;
            }
            // 子孫のいずれかが `RawHtml`（あるいは要素生成失敗）で `None` を
            // 返した場合、その子だけを無言で読み飛ばさず部分木全体を
            // 構築失敗として呼び出し元へ伝播する（fail-closed）。
            // `crate::subtree::replace_subtree` はこの関数を「`RawHtml` が
            // 部分木のどこに現れても DOM を一切変更せず `Err` を返す」契約
            // （不変条件 7）で呼ぶため、ここで子 1 件だけをスキップして
            // `Some` を返すと、`div` の子が `raw_html()` のケースのように
            // 危険なノードだけを除いた「一部だけ反映された」DOM が挿入され
            // てしまい契約違反になる。
            let mut built_children = Vec::with_capacity(children.len());
            for child in children {
                let child_node = build_dom_node_with_namespace(document, child, element_namespace)?;
                built_children.push(child_node);
            }
            for child_node in &built_children {
                // `element`（親）はここでもまだ detached のため、
                // `append_child` 失敗時も `None` を返すだけで実 DOM への
                // 副作用は残らない（上記 `set_attribute` と同じ理由）。
                element.append_child(child_node).ok()?;
            }
            Some(element.into())
        }
        Node::RawHtml(_) => {
            // 呼び出し元を問わず raw_html は DOM へ書き込まず、部分木全体を
            // 構築失敗にする（fail-closed、設計書 §9 不変条件 4）。ログは
            // 内容を含めない固定英語文言のみ（不変条件 6）。
            // 診断は debug ビルドのみ。release では `None` の戻り値だけで伝える。
            #[cfg(debug_assertions)]
            web_sys::console::warn_1(
                &"fandhe-frontend-wasm-client: skipped an unsupported RawHtml node".into(),
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::el;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::Element;

    wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

    /// [`build_dom_node`]（公開 API）が `<svg>` 自体をルートとするノード木を
    /// 新規構築する場合も、`<svg>`・その子孫（`<path>`）の双方が SVG 名前
    /// 空間で生成されること（`fandhe-frontend-wasm-full` の遷移描画
    /// `nav.rs` のようにノード木をまるごと構築する呼び出し経路の回帰固定）。
    #[wasm_bindgen_test]
    fn build_dom_node_creates_svg_subtree_in_svg_namespace() {
        let document = web_sys::window().unwrap().document().unwrap();
        let svg_node = el(
            "svg",
            vec![("viewBox", "0 0 300 150")],
            vec![el("path", vec![("d", "M0.00,0.00 L1.00,1.00")], vec![])],
        );
        let built = build_dom_node(&document, &svg_node).unwrap();
        let svg_element: Element = built.unchecked_into();
        assert_eq!(svg_element.namespace_uri().as_deref(), Some(SVG_NAMESPACE));

        let path = svg_element.query_selector("path").unwrap().unwrap();
        assert_eq!(path.namespace_uri().as_deref(), Some(SVG_NAMESPACE));
    }

    /// `srcset` の候補の 1 件でも危険スキームを含む場合、`is_safe_srcset` の
    /// 候補分割検証により属性ごと書き込まない（`render_into`・`binding_dom.rs`
    /// と同一の保証）。
    #[wasm_bindgen_test]
    fn build_dom_node_xss_drops_srcset_when_a_candidate_has_a_dangerous_scheme() {
        let document = web_sys::window().unwrap().document().unwrap();
        let node = el(
            "img",
            vec![("srcset", "/safe.png 1x, javascript:alert(1) 2x")],
            vec![],
        );
        let img: Element = build_dom_node(&document, &node).unwrap().unchecked_into();
        assert!(
            img.get_attribute("srcset").is_none(),
            "srcset 候補の 1 件でも危険スキームを含む場合、属性全体が書き込まれないこと（fail-closed）"
        );
    }

    /// 全候補が安全な URL の `srcset` はそのまま書き込む（過剰ブロックでないこと）。
    #[wasm_bindgen_test]
    fn build_dom_node_xss_keeps_srcset_when_all_candidates_are_safe() {
        let document = web_sys::window().unwrap().document().unwrap();
        let node = el("img", vec![("srcset", "/a.png 1x, /b.png 2x")], vec![]);
        let img: Element = build_dom_node(&document, &node).unwrap().unchecked_into();
        assert_eq!(
            img.get_attribute("srcset").as_deref(),
            Some("/a.png 1x, /b.png 2x"),
            "全候補が安全な URL の srcset は反映されること"
        );
    }

    /// イベントハンドラ属性（`on*`）は大文字小文字を問わず書き込まず、
    /// 他の属性はそのまま書き込む。
    #[wasm_bindgen_test]
    fn build_dom_node_xss_skips_event_handler_attributes() {
        let document = web_sys::window().unwrap().document().unwrap();
        let node = el(
            "button",
            vec![
                ("onclick", "alert(1)"),
                ("ONMOUSEOVER", "alert(2)"),
                ("class", "safe"),
            ],
            vec![el("img", vec![("onerror", "alert(3)")], vec![])],
        );
        let button: Element = build_dom_node(&document, &node).unwrap().unchecked_into();
        assert!(button.get_attribute("onclick").is_none());
        assert!(button.get_attribute("onmouseover").is_none());
        assert_eq!(button.get_attribute("class").as_deref(), Some("safe"));
        let img = button.query_selector("img").unwrap().unwrap();
        assert!(img.get_attribute("onerror").is_none());
    }
}
