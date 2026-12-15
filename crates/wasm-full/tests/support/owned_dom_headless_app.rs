//! headless-ui の状態型を `OwnedView` へ包むテスト共通部品（`owned_dom_headless_browser` 用）。

#![allow(dead_code)]

use fandhe_frontend_core::{render_template, template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedView, Region};
use std::borrow::Cow;
use std::fmt::Debug;
use web_sys::{Document, Element};

/// root 1 つとボタン 3 つと span 1 つ。`data-scope`・`data-part`・`data-value` は状態でなく
/// 構成から束縛し、`data-probe`（属性）と span（テキスト）へ状態の Debug 表現を束縛する。
pub const TPL: Template = template!(
    "div"(
        "data-scope" = bind,
        "data-part" = "root",
        "data-probe" = bind
    )[("button"("data-scope" = bind, "data-part" = bind, "data-value" = bind)["x"])(
        "button"("data-scope" = bind, "data-part" = bind, "data-value" = bind)["x"]
    )("button"("data-scope" = bind, "data-part" = bind, "data-value" = bind)["x"])(
        "span"("data-part" = "text-probe")[text]
    )]
);

/// ボタンごとの `(data-part, data-value)`。
pub type Parts = [(&'static str, Option<&'static str>); 3];

/// headless-ui の状態 `C` を包む。状態の遷移・復号は `C` へ委譲する。
pub struct HeadlessView<C> {
    pub inner: C,
    pub scope: &'static str,
    pub parts: Parts,
}

impl<C: Component> Component for HeadlessView<C> {
    type Action = C::Action;
    fn update(&mut self, a: C::Action) {
        self.inner.update(a);
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(name: &str, payload: &str) -> Option<C::Action> {
        C::decode_action(name, payload)
    }
}

impl<C: Component + Debug + 'static> OwnedView for HeadlessView<C> {
    const REGIONS: &'static [Region] = &[Region::Single {
        container: "hv",
        template: TPL,
    }];
    fn value(&self, _region: usize, b: usize) -> Option<Cow<'_, str>> {
        match b {
            0 => Some(Cow::Borrowed(self.scope)),
            1 | 11 => Some(Cow::Owned(format!("{:?}", self.inner))),
            n => {
                let (part, value) = self.parts[(n - 2) / 3];
                match (n - 2) % 3 {
                    0 => Some(Cow::Borrowed(self.scope)),
                    1 => Some(Cow::Borrowed(part)),
                    _ => value.map(Cow::Borrowed),
                }
            }
        }
    }
    fn row_count(&self, _r: usize) -> usize {
        0
    }
    fn row_key(&self, _r: usize, _row: usize) -> Cow<'_, str> {
        Cow::Borrowed("")
    }
    fn row_value(&self, _r: usize, _row: usize, _b: usize) -> Option<Cow<'_, str>> {
        None
    }
}

fn reset(document: &Document) -> (Element, Element) {
    if let Some(old) = document.get_element_by_id("root") {
        old.remove();
    }
    let root = document.create_element("div").unwrap();
    root.set_id("root");
    let hv = document.create_element("div").unwrap();
    hv.set_id("hv");
    let extra = document.create_element("div").unwrap();
    extra.set_id("extra");
    root.append_child(&hv).unwrap();
    root.append_child(&extra).unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    (root, hv)
}

/// 空のページ（mount 用）。`#extra` は領域外で、keynav 用の手組み DOM を入れる。
pub fn empty_page(document: &Document) -> Element {
    reset(document).0
}

/// `view` を `render_template` で描画して `#hv` へ入れたページ（hydrate 用）。
pub fn ssr_page<C: Component + Debug + 'static>(
    document: &Document,
    view: &HeadlessView<C>,
) -> Element {
    let (root, hv) = reset(document);
    let vals: Vec<Option<String>> = (0..TPL.bindings().len())
        .map(|b| view.value(0, b).map(|c| c.into_owned()))
        .collect();
    let refs: Vec<_> = TPL
        .bindings()
        .iter()
        .zip(&vals)
        .map(|(bind, v)| v.as_deref().and_then(|s| bind.checked(s)))
        .collect();
    hv.set_inner_html(&render_template(&TPL, &refs).unwrap());
    root
}
