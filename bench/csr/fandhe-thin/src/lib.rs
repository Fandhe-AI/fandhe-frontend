//! wasm-thin 構成の payload 参考アプリ（`bench/PROTOCOL.md` §2.2 と同一ワークロード）。
//!
//! 各エクスポートは `ThinRuntime` が返す既定エスケープ済み HTML を返す。JS グルー（`bootstrap.js`）は
//! 戻り値を加工せず `innerHTML` へ代入する（`docs/design/opt-in-thin-js-glue.md` §3.1）。
//! エクスポート名は wasm-thin の `demo` feature 有効時のエクスポートとの衝突を避けるため `bench_` 接頭辞を付ける。
//! `raw_html` と HTML 文字列の直接組み立ては使わない（REQ-1）。
//!
//! `#[wasm_bindgen]` 展開コードが `unsafe` を含むため `forbid` ではなく `deny` とする
//! （`docs/policy/unsafe-boundary.md` 第 2 節）。

#![deny(unsafe_code)]

use std::cell::RefCell;

use fandhe_frontend_core::{tbody, td, text, tr, Node};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_thin::ThinRuntime;
use wasm_bindgen::prelude::wasm_bindgen;

/// ベンチの行状態。(id, label) の順序付きリスト。
struct Rows {
    rows: Vec<(u32, String)>,
}

/// 文字列境界から復号するアクション。
enum Action {
    Create,
    Update,
    Clear,
}

/// §2.2 のラベル生成規則。既定エスケープ対象の 5 文字と `<script>` を含む。
fn build_label(id: u32) -> String {
    format!("Row {id} & \"quoted\" 'single' <script>alert(1)</script>")
}

impl Component for Rows {
    type Action = Action;

    fn update(&mut self, action: Action) {
        match action {
            Action::Create => {
                self.rows = (0..1000u32).map(|id| (id, build_label(id))).collect();
            }
            Action::Update => {
                for (id, label) in self.rows.iter_mut() {
                    if *id % 10 == 0 {
                        label.push_str(" !!!");
                    }
                }
            }
            Action::Clear => self.rows.clear(),
        }
    }

    /// 単一根 `tbody`。テキストは必ず [`text`]（既定エスケープ）を通す。
    fn view(&self) -> Node {
        let rows = self
            .rows
            .iter()
            .map(|(id, label)| {
                tr(
                    vec![],
                    vec![
                        td(vec![], vec![text(id.to_string())]),
                        td(vec![], vec![text(label.clone())]),
                    ],
                )
            })
            .collect();
        tbody(vec![("id", "bench-body")], rows)
    }

    /// 未知のアクション名は `None`（状態は変わらない）。
    fn decode_action(name: &str, _payload: &str) -> Option<Action> {
        match name {
            "create" => Some(Action::Create),
            "update" => Some(Action::Update),
            "clear" => Some(Action::Clear),
            _ => None,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<ThinRuntime<Rows>> =
        RefCell::new(ThinRuntime::new(Rows { rows: Vec::new() }));
}

fn apply(name: &str) -> String {
    RUNTIME.with(|r| r.borrow_mut().apply(name, ""))
}

/// 初期状態（空の tbody）の HTML を返す。
#[wasm_bindgen]
pub fn bench_initial_html() -> String {
    RUNTIME.with(|r| r.borrow().html())
}

/// 1,000 行を生成した後の HTML を返す。
#[wasm_bindgen]
pub fn bench_create() -> String {
    apply("create")
}

/// `i % 10 == 0` の行へ ` !!!` を追記した後の HTML を返す。
#[wasm_bindgen]
pub fn bench_update() -> String {
    apply("update")
}

/// 全行削除後の HTML を返す。
#[wasm_bindgen]
pub fn bench_clear() -> String {
    apply("clear")
}
