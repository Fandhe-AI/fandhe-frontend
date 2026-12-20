//! 計測する一覧（`#bench-table`）。束縛はテキストだけで、一括生成の対象になる雛形。
//!
//! `bench/csr/fandhe/src/owned.rs` と同じ 1,000 行・同じ操作（create・update・clear）。違いは次の 2 点だけ。
//! - mount は起動時（`bench_mount`）に行う。`bench_hydrate` は SSR 済みの 1,000 行を引き継ぐ
//! - 引き継いだ行へ同じ更新を繰り返し測るため、状態を初期値へ戻す `reset` を足した（行は作り直さず、値だけ書き戻す）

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

/// `OwnedRuntime::mount` / `hydrate` の root（`index.html` / `hydrated.html` の `<table>`）。
const ROOT_ID: &str = "bench-table";

struct Bench {
    /// (id, id の 10 進文字列〔キーと id テキストを兼ねる〕, label)
    rows: Vec<(u32, String, String)>,
}

impl Bench {
    /// 1,000 行（create 直後の状態。SSR が出す初期の DOM と同じ値）。
    fn full() -> Self {
        Self {
            rows: (0..1000u32)
                .map(|id| (id, u32_string(id), build_label(id)))
                .collect(),
        }
    }
}

enum Act {
    Create,
    Update,
    Clear,
    Reset,
}

impl Component for Bench {
    type Action = Act;

    fn update(&mut self, action: Act) {
        match action {
            Act::Create | Act::Reset => *self = Self::full(),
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
            "reset" => Some(Act::Reset),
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

fn run(name: &str) -> Result<(), JsValue> {
    RUNTIME.with(|cell| match cell.borrow().as_ref() {
        Some(rt) => match rt.dispatch_action(name, "") {
            Ok(DispatchOutcome::Dispatched) => Ok(()),
            Ok(_) => Err(JsValue::from_str("bench: action not dispatched")),
            Err(e) => Err(e),
        },
        None => Err(JsValue::from_str("bench: not started")),
    })
}

fn keep(runtime: OwnedRuntime<Bench>) {
    RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
}

/// 空の一覧へ mount する（`index.html`）。
///
/// # Errors
///
/// root が無い、またはイベント配線・初回の反映が失敗したとき。
#[wasm_bindgen]
pub fn bench_mount() -> Result<(), JsValue> {
    keep(OwnedRuntime::mount(ROOT_ID, Bench { rows: Vec::new() })?);
    Ok(())
}

/// SSR 済みの 1,000 行を引き継ぐ（`hydrated.html`）。DOM が状態と食い違えば一覧を作り直す。
///
/// # Errors
///
/// [`bench_mount`] と同じ。
#[wasm_bindgen]
pub fn bench_hydrate() -> Result<(), JsValue> {
    keep(OwnedRuntime::hydrate(ROOT_ID, Bench::full())?);
    Ok(())
}

/// create: 1,000 行を描画する。
///
/// # Errors
///
/// 起動前、または dispatch・DOM 更新が失敗したとき。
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

/// reset: 状態を 1,000 行の初期値へ戻す。キーが同じなので行は作り直さず、変わった label だけを書き戻す。
///
/// # Errors
///
/// [`bench_create`] と同じ。
#[wasm_bindgen]
pub fn bench_reset() -> Result<(), JsValue> {
    run("reset")
}
