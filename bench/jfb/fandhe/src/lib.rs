//! js-framework-benchmark（keyed）向けの fandhe-frontend 実装（`bench/PROTOCOL.md` §9）。
//!
//! 通常運用と同じ公開 API だけを使う。`Component` + `DirtyTracked` + `BindingSource` を実装し、
//! `Runtime::mount` に渡す。操作は JFB の実クリックが `data-action` 委譲リスナーを通って起きる。
//!
//! 行数が [`MAX_KEYED_LIST_ITEMS`] を超えると `keyed_list()` は `Err` になる（JFB 07 の 10,000 行）。
//! その場合は `data-bind-list` を持たない通常の `tbody` へフォールバックし、更新時に root 配下を
//! 作り直す（`docs/guides/wasm-full-features.md` §12.2）。ラベルは必ず `text()` を通す。

#![deny(unsafe_code)]

use fandhe_frontend_core::{
    button, div, h1,
    keyed::{keyed_list, MAX_KEYED_LIST_ITEMS},
    span, table, tbody, td, text, tr, Node,
};
use fandhe_frontend_interactive::{Component, DirtyTracked};
use fandhe_frontend_wasm_client::{BindingSource, BoundValue};

const ADJECTIVES: [&str; 25] = [
    "pretty",
    "large",
    "big",
    "small",
    "tall",
    "short",
    "long",
    "handsome",
    "plain",
    "quaint",
    "clean",
    "elegant",
    "easy",
    "angry",
    "crazy",
    "helpful",
    "mushy",
    "odd",
    "unsightly",
    "adorable",
    "important",
    "inexpensive",
    "cheap",
    "expensive",
    "fancy",
];
const COLOURS: [&str; 11] = [
    "red", "yellow", "blue", "green", "pink", "brown", "purple", "brown", "white", "black",
    "orange",
];
const NOUNS: [&str; 13] = [
    "table", "chair", "house", "bbq", "desk", "car", "pony", "cookie", "sandwich", "burger",
    "pizza", "mouse", "keyboard",
];

/// 1 行分の状態。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// JFB 規約の行 id（1 始まり・ラン間で単調増加）。
    pub id: u32,
    /// 表示ラベル。
    pub label: String,
}

/// JFB のボタンと行操作に対応するアクション。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// 1,000 行で置き換える。
    Run,
    /// 10,000 行で置き換える。
    RunLots,
    /// 1,000 行を末尾に追加する。
    Add,
    /// 10 行ごとに label 末尾へ ` !!!` を足す。
    Update,
    /// 全行を消す。
    Clear,
    /// index 1 と 998 を入れ替える。
    SwapRows,
    /// 行を選択する。
    Select(u32),
    /// 行を消す。
    Remove(u32),
}

/// JFB keyed アプリの状態。
pub struct JfbApp {
    rows: Vec<Row>,
    next_id: u32,
    selected: Option<u32>,
    rng: u64,
    dirty: &'static [&'static str],
}

impl Default for JfbApp {
    fn default() -> Self {
        Self::new()
    }
}

impl JfbApp {
    /// 空の初期状態を作る。
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            next_id: 1,
            selected: None,
            rng: 0x9E37_79B9_7F4A_7C15,
            dirty: &[],
        }
    }

    /// 現在の行一覧。
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// 選択中の行 id。
    pub fn selected(&self) -> Option<u32> {
        self.selected
    }

    /// xorshift64。ラベル生成の決定的な擬似乱数。
    fn rand(&mut self, bound: usize) -> usize {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x % bound as u64) as usize
    }

    fn build_rows(&mut self, count: usize) -> Vec<Row> {
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let a = ADJECTIVES[self.rand(ADJECTIVES.len())];
            let c = COLOURS[self.rand(COLOURS.len())];
            let n = NOUNS[self.rand(NOUNS.len())];
            out.push(Row {
                id: self.next_id,
                label: format!("{a} {c} {n}"),
            });
            self.next_id += 1;
        }
        out
    }
}

impl Component for JfbApp {
    type Action = Action;

    fn update(&mut self, action: Action) {
        self.dirty = &["rows"];
        match action {
            Action::Run => self.rows = self.build_rows(1_000),
            Action::RunLots => self.rows = self.build_rows(10_000),
            Action::Add => {
                let more = self.build_rows(1_000);
                self.rows.extend(more);
            }
            Action::Update => {
                for row in self.rows.iter_mut().step_by(10) {
                    row.label.push_str(" !!!");
                }
            }
            Action::Clear => {
                self.rows.clear();
                self.selected = None;
            }
            Action::SwapRows => {
                if self.rows.len() > 998 {
                    self.rows.swap(1, 998);
                }
            }
            Action::Select(id) => self.selected = Some(id),
            Action::Remove(id) => self.rows.retain(|r| r.id != id),
        }
    }

    fn view(&self) -> Node {
        let tbody_node = self.tbody_node();
        let buttons: Vec<Node> = [
            ("run", "Create 1,000 rows"),
            ("runlots", "Create 10,000 rows"),
            ("add", "Append 1,000 rows"),
            ("update", "Update every 10th row"),
            ("clear", "Clear"),
            ("swaprows", "Swap Rows"),
        ]
        .into_iter()
        .map(|(id, label)| {
            div(
                vec![("class", "col-sm-6 smallpad")],
                vec![button(
                    vec![
                        ("type", "button"),
                        ("class", "btn btn-primary btn-block"),
                        ("id", id),
                        ("data-action", id),
                    ],
                    vec![text(label)],
                )],
            )
        })
        .collect();
        div(
            vec![("class", "container")],
            vec![
                div(
                    vec![("class", "jumbotron")],
                    vec![div(
                        vec![("class", "row")],
                        vec![
                            div(
                                vec![("class", "col-md-6")],
                                vec![h1(vec![], vec![text("fandhe-keyed")])],
                            ),
                            div(
                                vec![("class", "col-md-6")],
                                vec![div(vec![("class", "row")], buttons)],
                            ),
                        ],
                    )],
                ),
                table(
                    vec![("class", "table table-hover table-striped test-data")],
                    vec![tbody_node],
                ),
                span(
                    vec![
                        ("class", "preloadicon glyphicon glyphicon-remove"),
                        ("aria-hidden", "true"),
                    ],
                    vec![],
                ),
            ],
        )
    }

    fn decode_action(name: &str, payload: &str) -> Option<Action> {
        match name {
            "run" => Some(Action::Run),
            "runlots" => Some(Action::RunLots),
            "add" => Some(Action::Add),
            "update" => Some(Action::Update),
            "clear" => Some(Action::Clear),
            "swaprows" => Some(Action::SwapRows),
            "select" => payload.parse().ok().map(Action::Select),
            "remove" => payload.parse().ok().map(Action::Remove),
            _ => None,
        }
    }
}

impl JfbApp {
    fn row_node(&self, row: &Row) -> Node {
        let id = row.id.to_string();
        let class = if self.selected == Some(row.id) {
            "danger"
        } else {
            ""
        };
        let attrs = if class.is_empty() {
            vec![]
        } else {
            vec![("class", class)]
        };
        tr(
            attrs,
            vec![
                td(vec![("class", "col-md-1")], vec![text(id.clone())]),
                td(
                    vec![("class", "col-md-4")],
                    vec![fandhe_frontend_core::a(
                        vec![("data-action", "select"), ("data-payload", &id)],
                        vec![text(row.label.clone())],
                    )],
                ),
                td(
                    vec![("class", "col-md-1")],
                    vec![fandhe_frontend_core::a(
                        vec![("data-action", "remove"), ("data-payload", &id)],
                        vec![span(
                            vec![
                                ("class", "remove glyphicon glyphicon-remove"),
                                ("aria-hidden", "true"),
                            ],
                            vec![],
                        )],
                    )],
                ),
                td(vec![("class", "col-md-6")], vec![]),
            ],
        )
    }

    /// 上限以内は keyed list、超過・`Err` 時は束縛点なしの通常 `tbody`。
    fn tbody_node(&self) -> Node {
        if self.rows.len() <= MAX_KEYED_LIST_ITEMS {
            let items = self
                .rows
                .iter()
                .map(|r| (r.id.to_string(), self.row_node(r)))
                .collect();
            if let Ok(node) = keyed_list("tbody", vec![("id", "tbody")], "rows", items) {
                return node;
            }
        }
        tbody(
            vec![("id", "tbody")],
            self.rows.iter().map(|r| self.row_node(r)).collect(),
        )
    }
}

impl DirtyTracked for JfbApp {
    fn dirty_fields(&self) -> &[&'static str] {
        self.dirty
    }
}

impl BindingSource for JfbApp {
    fn bound_value(&self, _field: &str) -> Option<BoundValue> {
        None
    }
}

#[cfg(target_arch = "wasm32")]
mod entry {
    use super::JfbApp;
    use fandhe_frontend_wasm_full::Runtime;
    use std::cell::RefCell;
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsValue;

    thread_local! {
        static RUNTIME: RefCell<Option<Runtime<JfbApp>>> = const { RefCell::new(None) };
    }

    /// `root_id` 要素へ JFB アプリをマウントする。
    ///
    /// # Errors
    ///
    /// 要素が無い、またはイベント配線に失敗した場合。
    #[wasm_bindgen]
    pub fn mount(root_id: &str) -> Result<(), JsValue> {
        let runtime = Runtime::mount(root_id, JfbApp::new())?;
        RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    fn run(app: &mut JfbApp, name: &str, payload: &str) {
        let a = JfbApp::decode_action(name, payload).expect("decodes");
        app.update(a);
    }

    #[test]
    fn decode_accepts_and_rejects() {
        assert_eq!(
            JfbApp::decode_action("select", "7"),
            Some(Action::Select(7))
        );
        assert_eq!(JfbApp::decode_action("remove", "x"), None);
        assert_eq!(JfbApp::decode_action("select", ""), None);
        assert_eq!(JfbApp::decode_action("nope", ""), None);
    }

    #[test]
    fn run_ids_are_sequential_and_monotonic_across_runs() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        assert_eq!(app.rows().len(), 1_000);
        assert_eq!(app.rows()[0].id, 1);
        run(&mut app, "run", "");
        assert_eq!(app.rows()[0].id, 1_001);
        run(&mut app, "add", "");
        assert_eq!(app.rows().len(), 2_000);
    }

    #[test]
    fn update_every_tenth_and_swap_bounds() {
        let mut app = JfbApp::new();
        run(&mut app, "swaprows", "");
        run(&mut app, "run", "");
        let (a, b) = (app.rows()[1].id, app.rows()[998].id);
        run(&mut app, "swaprows", "");
        assert_eq!((app.rows()[1].id, app.rows()[998].id), (b, a));
        run(&mut app, "update", "");
        assert!(app.rows()[0].label.ends_with(" !!!"));
        assert!(!app.rows()[1].label.ends_with(" !!!"));
        assert!(app.rows()[10].label.ends_with(" !!!"));
    }

    #[test]
    fn select_remove_clear() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        run(&mut app, "select", "3");
        assert_eq!(app.selected(), Some(3));
        run(&mut app, "remove", "3");
        assert_eq!(app.rows().len(), 999);
        run(&mut app, "clear", "");
        assert!(app.rows().is_empty());
        assert_eq!(app.selected(), None);
        assert_eq!(app.dirty_fields(), &["rows"]);
    }

    #[test]
    fn view_uses_keyed_list_up_to_limit_and_plain_tbody_beyond() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        assert!(render(&app.view()).contains("data-bind-list"));
        run(&mut app, "runlots", "");
        let html = render(&app.view());
        assert!(!html.contains("data-bind-list"));
        assert!(html.contains("id=\"tbody\""));
    }

    #[test]
    fn selected_row_has_danger_class() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        run(&mut app, "select", "2");
        assert_eq!(render(&app.view()).matches("class=\"danger\"").count(), 1);
    }
}
