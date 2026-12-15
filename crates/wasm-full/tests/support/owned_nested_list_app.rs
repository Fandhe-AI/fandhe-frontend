//! 入れ子の一覧（`Region::NestedList`、イシュー #4434）のブラウザテスト用の状態・SSR 描画。

#![allow(dead_code)]

use fandhe_frontend_core::{template, HtmlWriter, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedView, Region};
use std::borrow::Cow;
use web_sys::{Document, Element};

pub const TITLE: Template = template!("p"[text]);
pub const GROUP: Template = template!("li"[("span"[text])("ul"[rows])]);
pub const ITEM: Template = template!("li"[("a"("href" = bind)[text])]);

#[derive(Clone, Default)]
pub struct Item {
    pub key: String,
    pub text: String,
    pub href: String,
}

#[derive(Clone, Default)]
pub struct Group {
    pub key: String,
    pub label: String,
    pub items: Vec<Item>,
}

#[derive(Default)]
pub struct Groups {
    pub title: String,
    pub groups: Vec<Group>,
}

pub fn item(key: &str, text: &str, href: &str) -> Item {
    Item {
        key: key.into(),
        text: text.into(),
        href: href.into(),
    }
}

pub fn group(key: &str, label: &str, items: Vec<Item>) -> Group {
    Group {
        key: key.into(),
        label: label.into(),
        items,
    }
}

pub enum Act {
    Label(String, String),
    Add(String, Item),
    Remove(String, String),
    Reverse,
    Both(String, String, Item),
}

impl Groups {
    fn group_mut(&mut self, key: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.key == key)
    }
}

impl Component for Groups {
    type Action = Act;
    fn update(&mut self, a: Act) {
        match a {
            Act::Label(k, l) => {
                if let Some(g) = self.group_mut(&k) {
                    g.label = l;
                }
            }
            Act::Add(k, i) => {
                if let Some(g) = self.group_mut(&k) {
                    g.items.push(i);
                }
            }
            Act::Remove(k, ck) => {
                if let Some(g) = self.group_mut(&k) {
                    g.items.retain(|i| i.key != ck);
                }
            }
            Act::Reverse => self.groups.reverse(),
            Act::Both(k, l, i) => {
                if let Some(g) = self.group_mut(&k) {
                    g.label = l;
                    g.items.push(i);
                }
            }
        }
    }
    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(name: &str, payload: &str) -> Option<Act> {
        let p: Vec<&str> = payload.split('|').collect();
        Some(match (name, p.as_slice()) {
            ("label", [k, l]) => Act::Label((*k).into(), (*l).into()),
            ("add", [k, ck, t, h]) => Act::Add((*k).into(), item(ck, t, h)),
            ("rm", [k, ck]) => Act::Remove((*k).into(), (*ck).into()),
            ("reverse", _) => Act::Reverse,
            ("both", [k, l, ck, t, h]) => Act::Both((*k).into(), (*l).into(), item(ck, t, h)),
            _ => return None,
        })
    }
}

impl OwnedView for Groups {
    const REGIONS: &'static [Region] = &[
        Region::Single {
            container: "ntitle",
            template: TITLE,
        },
        Region::NestedList {
            container: "ngroups",
            row: GROUP,
            child: ITEM,
        },
    ];
    fn value(&self, _region: usize, _b: usize) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(self.title.as_str()))
    }
    fn row_count(&self, _r: usize) -> usize {
        self.groups.len()
    }
    fn row_key(&self, _r: usize, row: usize) -> Cow<'_, str> {
        Cow::Borrowed(self.groups[row].key.as_str())
    }
    fn row_value(&self, _r: usize, row: usize, _b: usize) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(self.groups[row].label.as_str()))
    }
    fn child_row_count(&self, _r: usize, row: usize) -> usize {
        self.groups[row].items.len()
    }
    fn child_row_key(&self, _r: usize, row: usize, c: usize) -> Cow<'_, str> {
        Cow::Borrowed(self.groups[row].items[c].key.as_str())
    }
    fn child_row_value(&self, _r: usize, row: usize, c: usize, b: usize) -> Option<Cow<'_, str>> {
        let i = &self.groups[row].items[c];
        match b {
            0 => (!i.href.is_empty()).then_some(Cow::Borrowed(i.href.as_str())),
            _ => Some(Cow::Borrowed(i.text.as_str())),
        }
    }
}

fn bound<'b, 'v>(
    t: &'b Template,
    vals: &'v [Option<Cow<'_, str>>],
) -> Vec<Option<fandhe_frontend_core::BoundValue<'b, 'v>>> {
    t.bindings()
        .iter()
        .zip(vals)
        .map(|(b, v)| v.as_deref().and_then(|s| b.checked(s)))
        .collect()
}

/// `HtmlWriter::template_nested` の出力（SSR）を投入した `#root` を作る。`ssr_override` があれば
/// 親の行の出力のあとに置換前後の文字列として適用する（改ざんの再現用）。
pub fn ssr_page(document: &Document, s: &Groups, tamper: impl Fn(String) -> String) -> Element {
    for id in ["root", "outside"] {
        if let Some(old) = document.get_element_by_id(id) {
            old.remove();
        }
    }
    let root = document.create_element("div").unwrap();
    root.set_id("root");
    let title = document.create_element("div").unwrap();
    title.set_id("ntitle");
    let list = document.create_element("ul").unwrap();
    list.set_id("ngroups");
    root.append_child(&title).unwrap();
    root.append_child(&list).unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let tv = [s.value(0, 0)];
    let mut w = HtmlWriter::new();
    w.template(&TITLE, &bound(&TITLE, &tv)).unwrap();
    title.set_inner_html(&w.finish());
    let mut html = String::new();
    for r in 0..s.groups.len() {
        let gv = [s.row_value(1, r, 0)];
        let owned: Vec<Vec<Option<Cow<'_, str>>>> = (0..s.child_row_count(1, r))
            .map(|c| (0..2).map(|b| s.child_row_value(1, r, c, b)).collect())
            .collect();
        let rows: Vec<_> = owned.iter().map(|o| bound(&ITEM, o)).collect();
        let mut w = HtmlWriter::new();
        w.template_nested(&GROUP, &bound(&GROUP, &gv), &ITEM, &rows)
            .unwrap();
        html.push_str(&w.finish());
    }
    list.set_inner_html(&tamper(html));
    root
}

/// 空のページ（mount 用）。
pub fn empty_page(document: &Document) -> Element {
    let root = ssr_page(document, &Groups::default(), |h| h);
    document
        .get_element_by_id("ntitle")
        .unwrap()
        .set_text_content(Some(""));
    root
}
