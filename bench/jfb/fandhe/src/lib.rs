//! js-framework-benchmark（keyed）向けの fandhe-frontend 実装（`bench/PROTOCOL.md` §9）。
//!
//! 新しい CSR ランタイム `OwnedRuntime` だけを使う。`Component` + `OwnedView` を実装して
//! `OwnedRuntime::mount` に渡し、操作は JFB の実クリックが `data-action` 委譲リスナーを通って起きる。
//! 画面の骨格は `index.html` の静的 HTML で、ランタイムが所有するのは `tbody#tbody` の keyed 一覧だけ。
//!
//! 行数が [`MAX_KEYED_LIST_ITEMS`] を超えると一覧の更新は `Err` になり DOM は変わらない。
//! このため `Add` は上限を超えるときは状態を変えない（PROTOCOL §9.4）。
//! 行の値は束縛点にだけ書かれる。

#![deny(unsafe_code)]

use fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS;
use fandhe_frontend_core::{template, text, Node, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedView, Region};
use std::borrow::Cow;

/// `Run`・`Add` が作る行数。
const BATCH: usize = 1_000;

/// `RunLots`（JFB 07）が作る行数。
const LOTS: usize = 10_000;
const _: () = assert!(LOTS <= MAX_KEYED_LIST_ITEMS);

/// 行テンプレート。束縛の並びは `tests::row_template_shape` が固定する。
const ROW: Template = template!(
    "tr" ("class" = bind) [
        ("td" ("class" = "col-md-1") [ text ])
        ("td" ("class" = "col-md-4") [
            ("a" ("data-action" = "select", "data-payload" = bind) [ text ])
        ])
        ("td" ("class" = "col-md-1") [
            ("a" ("data-action" = "remove", "data-payload" = bind) [
                ("span" ("class" = "remove glyphicon glyphicon-remove", "aria-hidden" = "true") [])
            ])
        ])
        ("td" ("class" = "col-md-6") [])
    ]
);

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
    /// `id` の 10 進文字列。行キー・id 列・`data-payload` に共用する。
    key: String,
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
    /// 1,000 行を末尾に追加する。追加後に [`MAX_KEYED_LIST_ITEMS`] を超えるなら何もしない。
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
                key: self.next_id.to_string(),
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
        match action {
            Action::Run => self.rows = self.build_rows(BATCH),
            Action::RunLots => self.rows = self.build_rows(LOTS),
            Action::Add => {
                // 上限を超える状態は DOM に反映されず乖離するため、行も id も作らない。
                if self.rows.len() + BATCH <= MAX_KEYED_LIST_ITEMS {
                    let more = self.build_rows(BATCH);
                    self.rows.extend(more);
                }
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

    /// 空のテキストを返すだけで、画面には使われない。
    ///
    /// `Component` の必須メソッドだが、`OwnedRuntime` は `view()` を呼ばず、
    /// 骨格は `index.html` の静的 HTML、行は `OwnedView` の束縛点から書く。
    fn view(&self) -> Node {
        text("")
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

/// `ROW` の束縛番号（`tests::row_template_shape` の並び）。
const BIND_ROW_CLASS: usize = 0;
const BIND_ID_TEXT: usize = 1;
const BIND_SELECT_PAYLOAD: usize = 2;
const BIND_LABEL: usize = 3;
const BIND_REMOVE_PAYLOAD: usize = 4;

impl OwnedView for JfbApp {
    const REGIONS: &'static [Region] = &[Region::List {
        container: "tbody",
        row: ROW,
    }];

    fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
        None
    }

    fn row_count(&self, _region: usize) -> usize {
        self.rows.len()
    }

    fn row_key(&self, _region: usize, row: usize) -> Cow<'_, str> {
        self.rows
            .get(row)
            .map_or(Cow::Borrowed(""), |r| Cow::Borrowed(r.key.as_str()))
    }

    /// 行の class は選択行だけ `danger`、id 列と `data-payload` は id、ラベルは label。
    fn row_value(&self, _region: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        let r = self.rows.get(row)?;
        match binding {
            BIND_ROW_CLASS => (self.selected == Some(r.id)).then_some(Cow::Borrowed("danger")),
            BIND_ID_TEXT | BIND_SELECT_PAYLOAD | BIND_REMOVE_PAYLOAD => {
                Some(Cow::Borrowed(r.key.as_str()))
            }
            BIND_LABEL => Some(Cow::Borrowed(r.label.as_str())),
            _ => None,
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod entry {
    use super::JfbApp;
    use fandhe_frontend_wasm_full::owned_dom::OwnedRuntime;
    use std::cell::RefCell;
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsValue;

    thread_local! {
        static RUNTIME: RefCell<Option<OwnedRuntime<JfbApp>>> = const { RefCell::new(None) };
    }

    /// `root_id` 要素へ JFB アプリをマウントする。
    ///
    /// # Errors
    ///
    /// 要素・一覧のコンテナが無い、またはイベント配線に失敗した場合。
    #[wasm_bindgen]
    pub fn mount(root_id: &str) -> Result<(), JsValue> {
        let runtime = OwnedRuntime::mount(root_id, JfbApp::new())?;
        RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render_template, BindKind, Binding, BoundValue};

    fn run(app: &mut JfbApp, name: &str, payload: &str) {
        let a = JfbApp::decode_action(name, payload).expect("decodes");
        app.update(a);
    }

    #[test]
    fn row_template_shape() {
        assert_eq!(
            ROW.html(),
            concat!(
                "<tr><td class=\"col-md-1\"> </td>",
                "<td class=\"col-md-4\"><a data-action=\"select\"> </a></td>",
                "<td class=\"col-md-1\"><a data-action=\"remove\">",
                "<span class=\"remove glyphicon glyphicon-remove\" aria-hidden=\"true\"></span></a></td>",
                "<td class=\"col-md-6\"></td></tr>"
            )
        );
        let got: Vec<(BindKind, Vec<u16>)> = ROW
            .bindings()
            .iter()
            .map(|b| (b.kind(), b.path().to_vec()))
            .collect();
        assert_eq!(
            got,
            vec![
                (BindKind::Attr("class"), vec![]),
                (BindKind::Text, vec![0, 0]),
                (BindKind::Attr("data-payload"), vec![1, 0]),
                (BindKind::Text, vec![1, 0, 0]),
                (BindKind::Attr("data-payload"), vec![2, 0]),
            ]
        );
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
    }

    #[test]
    fn row_values_follow_bindings() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        assert_eq!(app.row_count(0), 1_000);
        assert_eq!(app.row_key(0, 0), "1");
        assert_eq!(app.row_value(0, 0, 1).as_deref(), Some("1"));
        assert_eq!(app.row_value(0, 0, 2).as_deref(), Some("1"));
        assert_eq!(app.row_value(0, 0, 4).as_deref(), Some("1"));
        assert_eq!(
            app.row_value(0, 0, 3).as_deref(),
            Some(app.rows()[0].label.as_str())
        );
        assert_eq!(app.row_value(0, 0, 5), None);
        assert_eq!(app.row_value(0, 1_000, 1), None);
        assert_eq!(app.row_key(0, 1_000), "");
    }

    #[test]
    fn selected_row_has_danger_class() {
        let mut app = JfbApp::new();
        run(&mut app, "run", "");
        run(&mut app, "select", "2");
        let danger = (0..app.row_count(0))
            .filter(|&i| app.row_value(0, i, 0).as_deref() == Some("danger"))
            .count();
        assert_eq!(danger, 1);
        assert_eq!(app.row_value(0, 1, 0).as_deref(), Some("danger"));
    }

    /// `runlots` は 10,000 行を連番で作り、上限内に収まる。
    #[test]
    fn runlots_creates_ten_thousand_sequential_rows() {
        assert_eq!(JfbApp::decode_action("runlots", ""), Some(Action::RunLots));
        let mut app = JfbApp::new();
        run(&mut app, "runlots", "");
        assert_eq!(app.row_count(0), 10_000);
        assert!(app.row_count(0) <= MAX_KEYED_LIST_ITEMS);
        assert!(app.rows().iter().zip(1u32..).all(|(r, id)| r.id == id));
        run(&mut app, "runlots", "");
        assert_eq!(app.rows()[0].id, 10_001);
    }

    /// 上限を超える `Add` は行も id も進めない。
    #[test]
    fn add_beyond_keyed_limit_leaves_state_unchanged() {
        let mut app = JfbApp::new();
        run(&mut app, "runlots", "");
        while app.rows().len() + BATCH <= MAX_KEYED_LIST_ITEMS {
            run(&mut app, "add", "");
        }
        let before = app.rows().to_vec();
        let next = app.rows().len() as u32 + 1;
        run(&mut app, "add", "");
        assert_eq!(app.rows(), before.as_slice());
        run(&mut app, "clear", "");
        run(&mut app, "run", "");
        assert_eq!(app.rows()[0].id, next);
    }

    #[test]
    fn label_is_escaped_by_template() {
        let bindings = ROW.bindings();
        let vals: Vec<Option<BoundValue>> = bindings
            .iter()
            .map(|b: &Binding| match b.kind() {
                BindKind::Text => b.checked("<script>x</script>"),
                _ => b.checked("1"),
            })
            .collect();
        let html = render_template(&ROW, &vals).expect("renders");
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}
