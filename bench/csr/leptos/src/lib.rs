//! payload 計測（`bench/PROTOCOL.md` §2.3）向けの leptos CSR アプリ。
//! `bench/csr/fandhe/` と同じ行 UI を持ち、`window.__bench.{create,update,clear}` を提供する。
//!
//! label は `view!` のテキスト補間（テキストノード）でのみ出力し、`inner_html` は使わない。
//! 各 export は leptos のエフェクトが DOM へ反映されるまで待ってから解決する
//! （run_csr の「戻り値の await 完了時点で DOM 反映済み」契約）。

#![deny(unsafe_code)]

use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::HtmlElement;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

/// ベンチ対象 tbody の DOM id（`index.html` と対応する固定契約）。
const TBODY_ID: &str = "bench-body";

#[derive(Clone, Copy)]
struct Row {
    id: u32,
    label: RwSignal<String>,
}

thread_local! {
    static ROWS: std::cell::Cell<Option<RwSignal<Vec<Row>>>> = const { std::cell::Cell::new(None) };
}

fn rows_signal() -> Result<RwSignal<Vec<Row>>, JsValue> {
    ROWS.with(std::cell::Cell::get)
        .ok_or_else(|| JsValue::from_str("bench_init has not been called"))
}

/// PROTOCOL §2.2 のラベル生成規則（既定エスケープ対象 5 文字と `<script>` を含む）。
fn build_label(id: u32) -> String {
    format!("Row {id} & \"quoted\" 'single' <script>alert(1)</script>")
}

/// tbody へアプリをマウントする。起動時に 1 度だけ呼ぶ。
#[wasm_bindgen]
pub fn bench_init() -> Result<(), JsValue> {
    let tbody = leptos::prelude::document()
        .get_element_by_id(TBODY_ID)
        .ok_or_else(|| JsValue::from_str("tbody#bench-body not found"))?
        .dyn_into::<HtmlElement>()
        .map_err(|_| JsValue::from_str("#bench-body is not an HTMLElement"))?;
    let handle = mount_to(tbody, || {
        let rows = RwSignal::new(Vec::<Row>::new());
        ROWS.with(|cell| cell.set(Some(rows)));
        view! {
            <For
                each=move || rows.get()
                key=|row| row.id
                children=|row| {
                    view! {
                        <tr>
                            <td>{row.id}</td>
                            <td>{move || row.label.get()}</td>
                        </tr>
                    }
                }
            />
        }
    });
    handle.forget();
    Ok(())
}

/// 1,000 行を生成する。
#[wasm_bindgen]
pub async fn bench_create() -> Result<(), JsValue> {
    let rows = rows_signal()?;
    // keyed な `For` は同じ id の行を再利用して古い label signal を握り続けるため、
    // 既存行の signal は作り直さず値を set で初期化して再利用する。
    let old = rows.get_untracked();
    let next: Vec<Row> = (0..1000)
        .map(|id| match old.get(id as usize).filter(|row| row.id == id) {
            Some(row) => {
                row.label.set(build_label(id));
                *row
            }
            None => Row {
                id,
                label: RwSignal::new(build_label(id)),
            },
        })
        .collect();
    rows.set(next);
    leptos::task::tick().await;
    Ok(())
}

/// `id % 10 == 0` の行の label 末尾へ ` !!!` を追記する。
#[wasm_bindgen]
pub async fn bench_update() -> Result<(), JsValue> {
    let rows = rows_signal()?;
    rows.with_untracked(|list| {
        for row in list.iter().filter(|row| row.id % 10 == 0) {
            row.label.update(|label| label.push_str(" !!!"));
        }
    });
    leptos::task::tick().await;
    Ok(())
}

/// 全行を削除する。
#[wasm_bindgen]
pub async fn bench_clear() -> Result<(), JsValue> {
    let rows = rows_signal()?;
    rows.set(Vec::new());
    leptos::task::tick().await;
    Ok(())
}
