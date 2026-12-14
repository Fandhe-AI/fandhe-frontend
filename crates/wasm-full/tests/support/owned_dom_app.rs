//! `owned_dom` のブラウザテスト共通の部品（コンポーネント・領域・SSR 描画）。

#![allow(dead_code)]

use fandhe_frontend_core::{render_template, template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedView, Region};
use std::borrow::Cow;
use web_sys::{Document, Element};

pub const HDR: Template = template!("div"("class" = bind)[
    ("span"[text])
    ("a"("href" = bind)[text])
    ("button"("data-action" = "inc")["+"])
    ("input"("data-action-input" = "label")[])
]);
pub const ROW: Template = template!("li"("class" = bind)[text]);

#[derive(Default)]
pub struct App {
    pub n: u32,
    pub href: String,
    pub label: String,
    pub rows: Vec<(String, String)>,
}

pub enum Act {
    Inc,
    Href(String),
    Label(String),
    Push(String, String),
    Reverse,
}

impl Component for App {
    type Action = Act;
    fn update(&mut self, a: Act) {
        match a {
            Act::Inc => self.n += 1,
            Act::Href(h) => self.href = h,
            Act::Label(l) => self.label = l,
            Act::Push(k, t) => self.rows.push((k, t)),
            Act::Reverse => self.rows.reverse(),
        }
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(name: &str, payload: &str) -> Option<Act> {
        Some(match name {
            "inc" => Act::Inc,
            "href" => Act::Href(payload.to_owned()),
            "label" => Act::Label(payload.to_owned()),
            "push" => {
                let (k, t) = payload.split_once('|')?;
                Act::Push(k.to_owned(), t.to_owned())
            }
            "reverse" => Act::Reverse,
            _ => return None,
        })
    }
}

impl OwnedView for App {
    const REGIONS: &'static [Region] = &[
        Region::Single {
            container: "hdr",
            template: HDR,
        },
        Region::List {
            container: "list",
            row: ROW,
        },
    ];
    fn value(&self, _region: usize, b: usize) -> Option<Cow<'_, str>> {
        match b {
            0 => Some(Cow::Owned(format!("n{}", self.n))),
            1 => Some(Cow::Owned(self.n.to_string())),
            2 => (!self.href.is_empty()).then_some(Cow::Borrowed(self.href.as_str())),
            _ => Some(Cow::Borrowed(self.label.as_str())),
        }
    }
    fn row_count(&self, _r: usize) -> usize {
        self.rows.len()
    }
    fn row_key(&self, _r: usize, row: usize) -> Cow<'_, str> {
        Cow::Borrowed(self.rows[row].0.as_str())
    }
    fn row_value(&self, _r: usize, row: usize, b: usize) -> Option<Cow<'_, str>> {
        let t = self.rows[row].1.as_str();
        match b {
            0 => t.starts_with('!').then_some(Cow::Borrowed("hot")),
            _ => Some(Cow::Borrowed(t)),
        }
    }
}

/// `render_template` の出力（SSR）を、領域のコンテナへ投入した `#root` を作る。
pub fn ssr_page(document: &Document, app: &App) -> Element {
    for id in ["root", "outside"] {
        if let Some(old) = document.get_element_by_id(id) {
            old.remove();
        }
    }
    let root = document.create_element("div").unwrap();
    root.set_id("root");
    let hdr = document.create_element("div").unwrap();
    hdr.set_id("hdr");
    let list = document.create_element("ul").unwrap();
    list.set_id("list");
    root.append_child(&hdr).unwrap();
    root.append_child(&list).unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let vals = |t: &Template, f: &dyn Fn(usize) -> Option<String>| -> Vec<Option<String>> {
        (0..t.bindings().len()).map(f).collect()
    };
    let hv = vals(&HDR, &|b| app.value(0, b).map(|c| c.into_owned()));
    hdr.set_inner_html(&render(&HDR, &hv));
    let mut rows = String::new();
    for r in 0..app.rows.len() {
        let rv = vals(&ROW, &|b| app.row_value(1, r, b).map(|c| c.into_owned()));
        rows.push_str(&render(&ROW, &rv));
    }
    list.set_inner_html(&rows);
    root
}

fn render(t: &Template, vals: &[Option<String>]) -> String {
    let bv: Vec<_> = t
        .bindings()
        .iter()
        .zip(vals)
        .map(|(b, v)| v.as_deref().and_then(|s| b.checked(s)))
        .collect();
    render_template(t, &bv).unwrap()
}

/// 空のページ（mount 用）。
pub fn empty_page(document: &Document) -> Element {
    ssr_page(document, &App::default());
    let root = document.get_element_by_id("root").unwrap();
    document
        .get_element_by_id("hdr")
        .unwrap()
        .set_text_content(Some(""));
    document
        .get_element_by_id("list")
        .unwrap()
        .set_text_content(Some(""));
    root
}

/// ルート配下に `on*` 属性・危険な `href` を持つ要素があれば `true`。
pub fn has_dangerous_attr(root: &Element) -> bool {
    let all = root.query_selector_all("*").unwrap();
    for i in 0..all.length() {
        let el: Element = wasm_bindgen::JsCast::dyn_into(all.item(i).unwrap()).unwrap();
        let attrs = el.attributes();
        for j in 0..attrs.length() {
            let a = attrs.item(j).unwrap();
            let name = a.name();
            if name.starts_with("on")
                || (name == "href" && a.value().to_ascii_lowercase().contains("javascript:"))
            {
                return true;
            }
        }
    }
    root.has_attribute("onclick")
}
