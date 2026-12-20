//! 一括生成の実行時の安全面の確認用アプリ（`rows-safety.mjs` が操作する）。計測には使わない。
//!
//! `rows-spike.sh safety` が `bench/csr/fandhe/src/lib.rs` と置き換えてビルドする。
//! 任意の文字列を `OwnedRuntime` の一覧へ流すだけで、HTML 文字列は組み立てない。

#![deny(unsafe_code)]

use fandhe_frontend_core::{template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
use std::borrow::Cow;
use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

/// 一括の対象（束縛がテキストだけ）。
const TEXT_ROW: Template = template!("tr"[("td"[text])("td"[text])]);
/// 一括の対象外（属性・URL の束縛がある）。束縛は href、title、テキストの順。
const ATTR_ROW: Template = template!("tr"[("td"[("a"("href" = bind, "title" = bind)[text])])]);

#[derive(Default)]
struct Rows {
    keys: Vec<String>,
    /// `行 * 束縛数 + 束縛` 番目の値。
    values: Vec<Option<String>>,
}

struct App {
    regions: [Rows; 2],
}

impl Component for App {
    type Action = ();

    fn update(&mut self, _: ()) {}

    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }

    fn decode_action(_: &str, _: &str) -> Option<()> {
        None
    }
}

impl OwnedView for App {
    const REGIONS: &'static [Region] = &[
        Region::List {
            container: "bench-body",
            row: TEXT_ROW,
        },
        Region::List {
            container: "safety-attr",
            row: ATTR_ROW,
        },
    ];

    fn value(&self, _: usize, _: usize) -> Option<Cow<'_, str>> {
        None
    }

    fn row_count(&self, region: usize) -> usize {
        self.regions.get(region).map_or(0, |r| r.keys.len())
    }

    fn row_key(&self, region: usize, row: usize) -> Cow<'_, str> {
        self.regions
            .get(region)
            .and_then(|r| r.keys.get(row))
            .map_or(Cow::Borrowed(""), |k| Cow::Borrowed(k.as_str()))
    }

    fn row_value(&self, region: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        let r = self.regions.get(region)?;
        let per_row = r.values.len().checked_div(r.keys.len())?;
        r.values
            .get(row * per_row + binding)?
            .as_deref()
            .map(Cow::Borrowed)
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<OwnedRuntime<App>>> = const { RefCell::new(None) };
}

/// `region` の行を差し替えて反映する。`unset` は値なしにする `values` の添字。
///
/// # Errors
///
/// 引数の個数の不一致、mount・DOM 更新の失敗。
#[wasm_bindgen]
pub fn safety_set(
    region: usize,
    keys: Vec<String>,
    values: Vec<String>,
    unset: Vec<u32>,
) -> Result<(), JsValue> {
    let mut values: Vec<Option<String>> = values.into_iter().map(Some).collect();
    for i in unset {
        if let Some(v) = values.get_mut(i as usize) {
            *v = None;
        }
    }
    RUNTIME.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let app = App {
                regions: Default::default(),
            };
            *slot = Some(OwnedRuntime::mount("bench-table", app)?);
        }
        let rt = slot
            .as_ref()
            .ok_or_else(|| JsValue::from_str("safety: not mounted"))?;
        {
            let shared = rt.shared_component();
            let mut app = shared
                .try_borrow_mut()
                .map_err(|_| JsValue::from_str("safety: busy"))?;
            *app.regions
                .get_mut(region)
                .ok_or_else(|| JsValue::from_str("safety: unknown region"))? =
                Rows { keys, values };
        }
        match rt.refresher().refresh()? {
            true => Ok(()),
            false => Err(JsValue::from_str("safety: not applied")),
        }
    })
}
