//! `layout_flip::capture_before_rows`/`play_after_rows`（イシュー #2518）の実ブラウザ
//! 統合テスト（`wasm-pack test --headless --chrome`）。
//!
//! `stagger_index_browser.rs` と同型の構成（本ファイル専用の最小
//! component `ListState` で keyed list 操作を誘発）で、
//! [`FLIP_AUTO_ATTR`] 付き keyed list の行を並べ替えた直後に対象行の
//! `style.transform` が一時的に補正値を持ち、収束後に解除されることを
//! 確認する。

#![cfg(target_arch = "wasm32")]
// `fandhe-frontend-animation` は `layout-animation` feature（既定 on）が有効な
// 場合のみ依存として解決される optional 依存（`Cargo.toml` `layout-animation =
// ["dep:fandhe-frontend-animation"]`）のため、feature matrix の
// `--no-default-features` 構成（イシュー #2328 baseline ジョブ）でもコンパイル
// できるよう本ファイル全体を feature ゲートする（`animate_browser.rs` と同型）。
#![cfg(feature = "layout-animation")]

use fandhe_frontend_wasm_full::layout_flip::FLIP_AUTO_ATTR;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::Element;

wasm_bindgen_test_configure!(run_in_browser);

/// `stagger_index_browser.rs::RemoveOnDrop` と同じ意図。
struct RemoveOnDrop(Element);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// `flip_browser.rs::sleep_ms` と同じ意図: 実タイマーを `Promise` 化して
/// `await` する決定的な待機。
async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _reject| {
        let window = web_sys::window().expect("window must exist");
        let callback = Closure::once_into_js(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), ms)
            .expect("setTimeout must not fail in test environment");
    });
    JsFuture::from(promise)
        .await
        .expect("setTimeout promise must not reject");
}

/// `OwnedRuntime`（所有権モデル）版。行は DOM に目印を持たず、`OwnedRuntime` の一覧フックが
/// 行の見た目の矩形を測って FLIP を動かす。opt-in は List 領域のコンテナの
/// [`FLIP_AUTO_ATTR`]。
mod owned {
    use super::{sleep_ms, RemoveOnDrop, FLIP_AUTO_ATTR};
    use fandhe_frontend_core::{template, Template};
    use fandhe_frontend_interactive::Component;
    use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
    use std::borrow::Cow;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;
    use web_sys::{Element, HtmlElement};

    const ROW: Template = template!("li"[text]);
    const STYLED: Template = template!("li"("style" = bind)[text]);

    /// 2 つの一覧（`of-a`・`of-b`）。行の文字列はキーと同じ。
    #[derive(Default)]
    struct App {
        a: Vec<String>,
        b: Vec<String>,
        /// `b` の行の本文（キーと別に変えたいとき用）。空ならキーを使う。
        text: Vec<String>,
    }

    /// 行が `style` を束縛する一覧（`of-s`）。行は (キー, style)。
    #[derive(Default)]
    struct Styled {
        rows: Vec<(String, String)>,
    }

    macro_rules! component {
        ($t:ty) => {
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
        };
    }
    component!(App);
    component!(Styled);

    impl OwnedView for App {
        const REGIONS: &'static [Region] = &[
            Region::List {
                container: "of-a",
                row: ROW,
            },
            Region::List {
                container: "of-b",
                row: ROW,
            },
        ];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, r: usize) -> usize {
            self.list(r).len()
        }
        fn row_key(&self, r: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.list(r)[row].as_str())
        }
        fn row_value(&self, r: usize, row: usize, _: usize) -> Option<Cow<'_, str>> {
            let t = if r == 1 { self.text.get(row) } else { None };
            Some(Cow::Borrowed(t.unwrap_or(&self.list(r)[row]).as_str()))
        }
    }

    impl App {
        fn list(&self, r: usize) -> &[String] {
            if r == 0 {
                &self.a
            } else {
                &self.b
            }
        }
    }

    impl OwnedView for Styled {
        const REGIONS: &'static [Region] = &[Region::List {
            container: "of-s",
            row: STYLED,
        }];
        fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
            None
        }
        fn row_count(&self, _: usize) -> usize {
            self.rows.len()
        }
        fn row_key(&self, _: usize, row: usize) -> Cow<'_, str> {
            Cow::Borrowed(self.rows[row].0.as_str())
        }
        fn row_value(&self, _: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(match b {
                0 => self.rows[row].1.as_str(),
                _ => self.rows[row].0.as_str(),
            }))
        }
    }

    fn keys(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    /// `#of-root` の下に一覧のコンテナを作る。`flip` が真の一覧には opt-in を付ける。
    fn page(lists: &[(&str, bool)]) -> (Element, RemoveOnDrop) {
        let d = web_sys::window().unwrap().document().unwrap();
        if let Some(old) = d.get_element_by_id("of-root") {
            old.remove();
        }
        let root = d.create_element("div").unwrap();
        root.set_id("of-root");
        for (id, flip) in lists {
            let ul = d.create_element("ul").unwrap();
            ul.set_id(id);
            if *flip {
                ul.set_attribute(FLIP_AUTO_ATTR, "").unwrap();
            }
            root.append_child(&ul).unwrap();
        }
        d.body().unwrap().append_child(&root).unwrap();
        (root.clone(), RemoveOnDrop(root))
    }

    fn rows(list_id: &str) -> Vec<HtmlElement> {
        let d = web_sys::window().unwrap().document().unwrap();
        let list = d.get_element_by_id(list_id).unwrap();
        (0..list.children().length())
            .map(|i| list.children().item(i).unwrap().unchecked_into())
            .collect()
    }

    fn transforms(list_id: &str) -> Vec<String> {
        rows(list_id)
            .iter()
            .map(|r| r.style().get_property_value("transform").unwrap())
            .collect()
    }

    fn set(rt: &OwnedRuntime<App>, a: &[&str], b: &[&str]) -> Result<bool, wasm_bindgen::JsValue> {
        {
            let c = rt.shared_component();
            let mut c = c.borrow_mut();
            c.a = keys(a);
            c.b = keys(b);
            c.text.clear();
        }
        rt.refresher().refresh()
    }

    fn computed_transform(el: &HtmlElement) -> String {
        web_sys::window()
            .unwrap()
            .get_computed_style(el)
            .unwrap()
            .unwrap()
            .get_property_value("transform")
            .unwrap()
    }

    fn mount(b: &[&str]) -> OwnedRuntime<App> {
        OwnedRuntime::mount(
            "of-root",
            App {
                a: vec![],
                b: keys(b),
                text: vec![],
            },
        )
        .unwrap()
    }

    #[wasm_bindgen_test]
    async fn owned_swap_applies_transient_transform_then_settles() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = mount(&["a", "b", "c"]);
        assert!(
            transforms("of-b").iter().all(|t| t.is_empty()),
            "初回の mount では FLIP を動かさない"
        );
        assert!(set(&rt, &[], &["c", "b", "a"]).unwrap());
        let t = transforms("of-b");
        assert!(
            t.iter().any(|t| !t.is_empty()),
            "並べ替え直後は補正 transform: {t:?}"
        );
        sleep_ms(3_000).await;
        let t = transforms("of-b");
        assert!(t.iter().all(|t| t.is_empty()), "収束後は解除: {t:?}");
    }

    #[wasm_bindgen_test]
    fn owned_swap_without_opt_in_leaves_transform_untouched() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", false)]);
        let rt = mount(&["a", "b", "c"]);
        assert!(set(&rt, &[], &["c", "b", "a"]).unwrap());
        assert_eq!(transforms("of-b"), ["", "", ""]);
    }

    #[wasm_bindgen_test]
    async fn owned_touch_content_during_flip_continues_smoothly() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = mount(&["a", "b", "c"]);
        assert!(set(&rt, &[], &["c", "b", "a"]).unwrap());
        assert!(transforms("of-b").iter().any(|t| !t.is_empty()));
        // 並びは変えず先頭行の本文だけを変える。進行中の見た目を引き継ぐので直後も補正が残る。
        {
            let c = rt.shared_component();
            c.borrow_mut().text = keys(&["C!", "b", "a"]);
        }
        assert!(rt.refresher().refresh().unwrap());
        assert!(
            transforms("of-b").iter().any(|t| !t.is_empty()),
            "内容だけの更新で進行中の補正を跳ばさない"
        );
        sleep_ms(3_000).await;
        assert!(transforms("of-b").iter().all(|t| t.is_empty()));
    }

    #[wasm_bindgen_test]
    async fn owned_swap_during_own_transform_transition_converges_to_settled_target() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = mount(&["a", "b", "c"]);
        let first = rows("of-b")[0].clone();
        first
            .style()
            .set_property("transition", "transform 2000ms linear")
            .unwrap();
        let _ = first.offset_width();
        first.style().set_property("transform", "scale(2)").unwrap();
        sleep_ms(200).await;
        let before = first.get_bounding_client_rect();
        assert!(set(&rt, &[], &["c", "b", "a"]).unwrap());
        let after = first.get_bounding_client_rect();
        assert!(
            (after.x() - before.x()).abs() < 2.0
                && (after.y() - before.y()).abs() < 2.0
                && (after.width() - before.width()).abs() < 2.0,
            "直後の見た目は並べ替え直前と連続: before={before:?} after={after:?}"
        );
        sleep_ms(3_000).await;
        assert_eq!(computed_transform(&first), "matrix(2, 0, 0, 2, 0, 0)");
    }

    fn styled(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter()
            .map(|(k, s)| ((*k).to_owned(), (*s).to_owned()))
            .collect()
    }

    fn set_styled(rt: &OwnedRuntime<Styled>, r: &[(&str, &str)]) {
        rt.shared_component().borrow_mut().rows = styled(r);
        assert!(rt.refresher().refresh().unwrap());
    }

    const PLAIN: &str = "height:20px";
    const SCALED: &str = "height:20px;transform:scale(1.5)";

    fn row_by_text(t: &str) -> HtmlElement {
        rows("of-s")
            .into_iter()
            .find(|r| r.text_content().as_deref() == Some(t))
            .unwrap()
    }

    /// 並べ替えと同じ反映で束縛した `style` を書いても、進行中の FLIP の停止（復元）に消されない。
    #[wasm_bindgen_test]
    async fn owned_binding_write_survives_old_flip_stop_during_same_update() {
        let (_root, _g) = page(&[("of-s", true)]);
        let rt = OwnedRuntime::mount(
            "of-root",
            Styled {
                rows: styled(&[("1", PLAIN), ("2", PLAIN)]),
            },
        )
        .unwrap();
        set_styled(&rt, &[("2", PLAIN), ("1", PLAIN)]);
        assert!(transforms("of-s").iter().any(|t| !t.is_empty()));
        set_styled(&rt, &[("1", SCALED), ("2", PLAIN)]);
        sleep_ms(3_000).await;
        assert_eq!(
            computed_transform(&row_by_text("1")),
            "matrix(1.5, 0, 0, 1.5, 0, 0)"
        );
    }

    /// 並べ替えの後の別の反映で `style` だけを変えても、進行中の FLIP の停止に消されない。
    #[wasm_bindgen_test]
    async fn owned_binding_only_write_survives_old_flip_stop_across_separate_update() {
        let (_root, _g) = page(&[("of-s", true)]);
        let rt = OwnedRuntime::mount(
            "of-root",
            Styled {
                rows: styled(&[("1", PLAIN), ("2", PLAIN)]),
            },
        )
        .unwrap();
        set_styled(&rt, &[("2", PLAIN), ("1", PLAIN)]);
        assert!(transforms("of-s").iter().any(|t| !t.is_empty()));
        set_styled(&rt, &[("2", PLAIN), ("1", SCALED)]);
        sleep_ms(50).await;
        sleep_ms(3_000).await;
        assert_eq!(
            computed_transform(&row_by_text("1")),
            "matrix(1.5, 0, 0, 1.5, 0, 0)"
        );
    }

    /// 上の FLIP の対象外の一覧に行が増えて下の一覧が押し下げられる反映では、
    /// Last を全領域の書き込み後に測るので、下の行の最初の見た目は動かない。
    /// 下の一覧も同じ反映で内容を変える（入力が前回と同じ一覧は計測しないため）。
    #[wasm_bindgen_test]
    async fn owned_play_after_uses_last_measured_after_all_regions_are_written() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = OwnedRuntime::mount(
            "of-root",
            App {
                a: keys(&["u1"]),
                b: keys(&["x", "y"]),
                text: vec![],
            },
        )
        .unwrap();
        let lower_first = rows("of-b")[0].clone();
        let before_top = lower_first.get_bounding_client_rect().top();
        {
            let c = rt.shared_component();
            let mut c = c.borrow_mut();
            c.a = keys(&["u1", "u2", "u3"]);
            c.text = keys(&["x!", "y"]);
        }
        assert!(rt.refresher().refresh().unwrap());
        let frame0_top = lower_first.get_bounding_client_rect().top();
        assert!(
            (frame0_top - before_top).abs() < 2.0,
            "FLIP の frame 0 は視覚的に不動: before={before_top} frame0={frame0_top}"
        );
        assert!(
            !transforms("of-b")[0].is_empty(),
            "押し下げられた行へ補正が掛かっている"
        );
        sleep_ms(3_000).await;
        assert!(transforms("of-b").iter().all(|t| t.is_empty()));
    }

    #[wasm_bindgen_test]
    fn owned_failed_region_does_not_play_flip() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = mount(&["p", "q"]);
        assert!(set(&rt, &[], &["d", "d"]).is_err());
        assert_eq!(transforms("of-b"), ["", ""]);
    }

    /// UA に任せる View Transition の反映でも、束縛した `style` の書き込みの前に進行中の FLIP を止める
    /// （行の要素は使い回されるので、止めないと収束時の復元が束縛値を上書きする）。
    #[cfg(feature = "view-transitions")]
    #[wasm_bindgen_test]
    async fn owned_binding_write_survives_old_flip_stop_in_real_view_transition() {
        let d = web_sys::window().unwrap().document().unwrap();
        assert!(
            js_sys::Reflect::get(&d, &"startViewTransition".into())
                .unwrap()
                .is_function(),
            "実 VT の経路を通すには document.startViewTransition が要る"
        );
        let (_root, _g) = page(&[("of-s", true)]);
        let rt = OwnedRuntime::mount(
            "of-root",
            Styled {
                rows: styled(&[("1", PLAIN), ("2", PLAIN)]),
            },
        )
        .unwrap();
        set_styled(&rt, &[("2", PLAIN), ("1", PLAIN)]);
        assert!(transforms("of-s").iter().any(|t| !t.is_empty()));
        rt.shared_component().borrow_mut().rows = styled(&[("2", PLAIN), ("1", SCALED)]);
        rt.apply_with_view_transition();
        sleep_ms(3_000).await;
        assert_eq!(
            row_by_text("1").get_attribute("style").as_deref(),
            Some(SCALED),
            "実 VT の反映で束縛した style が書かれている"
        );
        assert_eq!(
            computed_transform(&row_by_text("1")),
            "matrix(1.5, 0, 0, 1.5, 0, 0)"
        );
    }

    /// FLIP の対象外の一覧だけが変わる反映を繰り返しても、FLIP の一覧の進行中の FLIP を
    /// 測り直して止めない（再始動し続けず、通常どおり収束する）。
    #[wasm_bindgen_test]
    async fn owned_unrelated_region_updates_do_not_restart_flip() {
        let (_root, _g) = page(&[("of-b", true), ("of-a", false)]);
        let rt = mount(&["a", "b", "c"]);
        assert!(set(&rt, &[], &["c", "b", "a"]).unwrap());
        assert!(transforms("of-b").iter().any(|t| !t.is_empty()));
        // 一覧 b は変えず、下にある一覧 a だけを 20ms ごとに変える。
        for n in 0..100 {
            let a = if n % 2 == 0 { vec!["u"] } else { vec![] };
            assert!(set(&rt, &a, &["c", "b", "a"]).unwrap());
            let t = transforms("of-b");
            if t.iter().all(|t| t.is_empty()) {
                return;
            }
            sleep_ms(20).await;
        }
        panic!(
            "無関係な反映の間も FLIP は収束するはず: {:?}",
            transforms("of-b")
        );
    }

    /// 入力が前回と同じ FLIP の一覧は、別の一覧の行の増減で押し下げられても FLIP しない。
    #[wasm_bindgen_test]
    fn owned_unchanged_flip_region_is_not_measured_when_shifted_by_another_region() {
        let (_root, _g) = page(&[("of-a", false), ("of-b", true)]);
        let rt = mount(&["x", "y"]);
        assert!(set(&rt, &["u1", "u2", "u3"], &["x", "y"]).unwrap());
        assert_eq!(transforms("of-b"), ["", ""]);
    }
}
