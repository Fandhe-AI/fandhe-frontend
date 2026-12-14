//! 新 API: `OwnedRuntime`（`template!` + 所有権モデル）で create/update/clear を行う。
//!
//! 値は検証済みの `BoundValue` 経由でテキスト束縛にだけ書く。HTML 文字列の組み立ては行わない。
//! mount は最初の `bench_*` 呼び出しで遅延して行うため、初期化時間の計測には含まれない。

use crate::{build_label, u32_string};
use fandhe_frontend_core::{template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
use fandhe_frontend_wasm_full::DispatchOutcome;
use std::borrow::Cow;
use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

/// 束縛 0 が id、束縛 1 が label のテキスト。
const ROW: Template = template!("tr"[("td"[text])("td"[text])]);

struct Bench {
    /// (id, id の 10 進文字列〔キーと id テキストを兼ねる〕, label)
    rows: Vec<(u32, String, String)>,
}

enum Act {
    Create,
    Update,
    Clear,
}

impl Component for Bench {
    type Action = Act;

    fn update(&mut self, action: Act) {
        match action {
            Act::Create => {
                self.rows = (0..1000u32)
                    .map(|id| (id, u32_string(id), build_label(id)))
                    .collect();
            }
            Act::Update => {
                for (id, _, label) in self.rows.iter_mut() {
                    if *id % 10 == 0 {
                        label.push_str(" !!!");
                    }
                }
            }
            Act::Clear => self.rows = Vec::new(),
        }
    }

    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }

    fn decode_action(name: &str, _payload: &str) -> Option<Act> {
        match name {
            "create" => Some(Act::Create),
            "update" => Some(Act::Update),
            "clear" => Some(Act::Clear),
            _ => None,
        }
    }
}

impl OwnedView for Bench {
    const REGIONS: &'static [Region] = &[Region::List {
        container: "bench-body",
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
            .map_or(Cow::Borrowed(""), |r| Cow::Borrowed(r.1.as_str()))
    }

    fn row_value(&self, _region: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        let r = self.rows.get(row)?;
        match binding {
            0 => Some(Cow::Borrowed(r.1.as_str())),
            1 => Some(Cow::Borrowed(r.2.as_str())),
            _ => None,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<OwnedRuntime<Bench>>> = const { RefCell::new(None) };
}

/// 初回だけ mount し、`name` の action を dispatch する。`Dispatched` 以外は `Err`（fail-closed）。
fn run(name: &str) -> Result<(), JsValue> {
    RUNTIME.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(OwnedRuntime::mount(
                "bench-table",
                Bench { rows: Vec::new() },
            )?);
        }
        match slot.as_ref().map(|rt| rt.dispatch_action(name, "")) {
            Some(Ok(DispatchOutcome::Dispatched)) => Ok(()),
            Some(Err(e)) => Err(e),
            _ => Err(JsValue::from_str("bench: action not dispatched")),
        }
    })
}

/// create: 1,000 行を描画する。
///
/// # Errors
///
/// mount・dispatch・DOM 更新のいずれかが失敗したとき。
#[wasm_bindgen]
pub fn bench_create() -> Result<(), JsValue> {
    run("create")
}

/// update: `id % 10 == 0` の行の label へ ` !!!` を追記する。
///
/// # Errors
///
/// [`bench_create`] と同じ。
#[wasm_bindgen]
pub fn bench_update() -> Result<(), JsValue> {
    run("update")
}

/// clear: 全行を削除する。
///
/// # Errors
///
/// [`bench_create`] と同じ。
#[wasm_bindgen]
pub fn bench_clear() -> Result<(), JsValue> {
    run("clear")
}
