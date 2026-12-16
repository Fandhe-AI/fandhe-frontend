//! `layout_flip`（keyed list の並べ替え FLIP）と `shared_layout`（別要素
//! への引き継ぎ FLIP）が同一更新内で共存する際の相互作用を検証する実
//! ブラウザ統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! `Runtime::apply_update_for_dirty` は `layout_flip::play_after` が
//! transform を適用した行要素を `shared_layout::play_after_excluding`
//! から除外する。除外対象が keyed list コンテナ（`<ul
//! data-fandhe-flip-auto>` 自体）だと、同一 keyed list 内に新規挿入された
//! 行の中の `data-fandhe-layout-id` 要素までコンテナ丸ごと除外に巻き込まれ、
//! 共有レイアウト遷移を一度も受け取れない。本
//! テストは、新規挿入行の中へ移動してくる `data-fandhe-layout-id` 要素
//! （detail view から一覧へ戻るカードの再現）が、同じ更新内で
//! `FLIP_AUTO_ATTR` リストの構造変化が起きていても正しく共有レイアウト
//! 遷移を受け取ることを確認する。

#![cfg(target_arch = "wasm32")]
// `layout_flip`/`shared_layout` はいずれも `layout-animation` feature
// （既定 on）配下（`animate_browser.rs` と同型のゲート方針）。
#![cfg(feature = "layout-animation")]

use fandhe_frontend_wasm_full::layout_flip::FLIP_AUTO_ATTR;
use fandhe_frontend_wasm_full::shared_layout::LAYOUT_ID_ATTR;
use wasm_bindgen_test::*;
use web_sys::{Document, Element};

wasm_bindgen_test_configure!(run_in_browser);

/// `layout_flip_browser.rs::create_placeholder` と同じ意図。
fn create_placeholder(document: &Document, id: &str) -> Element {
    let container = document
        .create_element("div")
        .expect("create_element must not fail for a plain div");
    container.set_id(id);
    document
        .body()
        .expect("document body must exist in browser test environment")
        .append_child(&container)
        .expect("append_child must not fail for a detached div");
    container
}

/// `layout_flip_browser.rs::RemoveOnDrop` と同じ意図。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// `OwnedRuntime`（所有権モデル）版。FLIP の領域（一覧）と shared-layout の要素
/// （待避場所の一覧から別の一覧の行へ移るバッジ）が同じ反映で共存する。
mod owned {
    use super::{FLIP_AUTO_ATTR, LAYOUT_ID_ATTR};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, HtmlElement};

    // 待避場所は一覧にする（バッジを外すと行ごと DOM から外れ、突合が「引き継ぎ」と読める）。
    const PARKED: Template = template!("span"(
        "data-testid" = "parked",
        "data-fandhe-layout-id" = "badge",
        "style" = "position:absolute;left:300px;top:300px;width:20px;height:20px"
    )[]);
    // 行は絶対配置で、束縛した `style` に位置を持つ。バッジは行の子。
    const ABS_ROW: Template = template!("li"("style" = bind)[
        text
        ("span"(
            "data-testid" = "in-row",
            "data-fandhe-layout-id" = bind,
            "style" = "position:absolute;left:0px;top:0px;width:20px;height:20px"
        )[])
    ]);
    const FLAT_ROW: Template = template!("li"("style" = "position:relative")[
        ("span"("data-testid" = "label", "title" = bind)["label"])
        ("span"(
            "data-testid" = "in-row",
            "data-fandhe-layout-id" = bind,
            "style" = "position:absolute;left:0px;top:0px;width:20px;height:20px"
        )[])
    ]);

    /// バッジの置き場（一覧）と一覧。`in_row` が真ならバッジは最後の行の中にある。
    #[derive(Default)]
    struct Badge {
        rows: usize,
        in_row: bool,
        label: &'static str,
        flat: bool,
    }

    macro_rules! view {
        ($t:ident, $row:expr) => {
            struct $t(Badge);
            impl Component for $t {
                type Action = ();
                fn update(&mut self, _: ()) {}
                fn view(&self) -> fandhe_frontend_core::Node {
                    fandhe_frontend_core::text("")
                }
                fn decode_action(_: &str, _: &str) -> Option<()> {
                    None
                }
            }
            impl OwnedView for $t {
                const REGIONS: &'static [Region] = &[
                    Region::List {
                        container: "ob-slot",
                        row: PARKED,
                    },
                    Region::List {
                        container: "ob-list",
                        row: $row,
                    },
                ];
                fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
                    None
                }
                fn row_count(&self, r: usize) -> usize {
                    match r {
                        0 => usize::from(!self.0.in_row),
                        _ => self.0.rows,
                    }
                }
                fn row_key(&self, r: usize, row: usize) -> Cow<'_, str> {
                    match r {
                        0 => Cow::Borrowed("badge"),
                        _ => Cow::Owned((row + 1).to_string()),
                    }
                }
                fn row_value(&self, r: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
                    if r == 0 {
                        return None;
                    }
                    let last = row + 1 == self.0.rows;
                    let badge = (self.0.in_row && last).then_some(Cow::Borrowed("badge"));
                    if self.0.flat {
                        // 0: label の title, 1: バッジ
                        match b {
                            0 => Some(Cow::Borrowed(self.0.label)),
                            _ => badge,
                        }
                    } else {
                        // 0: 行の style, 1: 本文, 2: バッジ
                        match b {
                            0 => Some(Cow::Owned(format!(
                                "position:absolute;top:{}px;left:0px;",
                                row * 50
                            ))),
                            1 => Some(Cow::Owned(row.to_string())),
                            _ => badge,
                        }
                    }
                }
            }
        };
    }
    view!(Abs, ABS_ROW);
    view!(Flat, FLAT_ROW);

    fn page(id: &str) -> (Element, super::RemoveOnDrop) {
        let d = web_sys::window().unwrap().document().unwrap();
        let root = super::create_placeholder(&d, id);
        let slot = d.create_element("div").unwrap();
        slot.set_id("ob-slot");
        let list = d.create_element("ul").unwrap();
        list.set_id("ob-list");
        list.set_attribute(FLIP_AUTO_ATTR, "").unwrap();
        root.append_child(&slot).unwrap();
        root.append_child(&list).unwrap();
        (root.clone(), super::RemoveOnDrop(root))
    }

    /// バッジ（id を持つ要素）の transform。
    fn badge_transform(root: &Element) -> String {
        root.query_selector(&format!("[{LAYOUT_ID_ATTR}]"))
            .unwrap()
            .expect("badge must exist")
            .unchecked_into::<HtmlElement>()
            .style()
            .get_property_value("transform")
            .unwrap()
    }

    #[wasm_bindgen_test]
    fn owned_newly_inserted_row_carries_shared_layout_element_despite_list_flip() {
        let (root, _g) = page("ob-root-1");
        let rt = OwnedRuntime::mount(
            "ob-root-1",
            Abs(Badge {
                rows: 2,
                ..Default::default()
            }),
        )
        .unwrap();
        assert!(badge_transform(&root).is_empty());
        {
            let c = rt.shared_component();
            let mut c = c.borrow_mut();
            c.0.rows = 3;
            c.0.in_row = true;
        }
        assert!(rt.refresher().refresh().unwrap());
        assert!(
            !badge_transform(&root).is_empty(),
            "新しい行へ移ったバッジは同じ反映で FLIP が動いても shared の補正を受ける"
        );
    }

    /// FLIP の領域の行の中で shared が進行中でも、同じ行の別の要素の束縛だけを変える反映は
    /// 進行中の shared を止めない。束縛の値自体は反映される。
    #[wasm_bindgen_test]
    fn owned_binding_only_update_keeps_in_progress_shared_layout_in_flip_row() {
        let (root, _g) = page("ob-root-2");
        let rt = OwnedRuntime::mount(
            "ob-root-2",
            Flat(Badge {
                rows: 2,
                label: "before",
                flat: true,
                ..Default::default()
            }),
        )
        .unwrap();
        {
            rt.shared_component().borrow_mut().0.in_row = true;
        }
        assert!(rt.refresher().refresh().unwrap());
        assert!(
            !badge_transform(&root).is_empty(),
            "前提: 行へ移ったバッジの shared が進行中"
        );
        {
            rt.shared_component().borrow_mut().0.label = "after";
        }
        assert!(rt.refresher().refresh().unwrap());
        let label = root
            .query_selector("[data-testid='label']")
            .unwrap()
            .unwrap();
        assert_eq!(label.get_attribute("title").as_deref(), Some("after"));
        assert!(
            !badge_transform(&root).is_empty(),
            "束縛だけの更新では進行中の shared を止めない"
        );
    }
}
