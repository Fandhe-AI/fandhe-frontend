//! 計測する一覧とは別の `OwnedRuntime<Side>`（`#side`）。起動のたびに SSR 済みの DOM を `hydrate` で引き継ぐ。
//!
//! 領域は 3 つ。テキストだけの一覧（`feed`、一括生成の対象）、属性束縛つきの一覧（`links`、一括の対象外）、単一の `count`。
//! 計測する `Bench` とは型が違うため、`OwnedRuntime` の反映・一括の経路が別の単相化として wasm に入る。
//! 操作は `#side` 内のボタン（`data-action`）のクリックで起き、ルート委譲の配線を通る。

use crate::{build_label, u32_string};
use fandhe_frontend_core::{template, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
use std::borrow::Cow;
use std::cell::RefCell;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

const FEED_ROW: Template = template!("li"[text]);
const LINK_ROW: Template = template!("a"("href" = bind)[text]);
const COUNT: Template = template!("p"[text]);

const ROOT_ID: &str = "side";

/// SSR が出す初期の件数。`page.mjs` の `SIDE_INITIAL` と同じ値。
const INITIAL: u32 = 3;

struct Side {
    /// (キー, テキスト)
    feed: Vec<(String, String)>,
    /// (キー, href, テキスト)
    links: Vec<(String, String, String)>,
}

impl Side {
    fn new() -> Self {
        let mut s = Self {
            feed: Vec::new(),
            links: Vec::new(),
        };
        s.push_many(INITIAL);
        s
    }

    fn push_many(&mut self, n: u32) {
        let base = u32::try_from(self.feed.len()).unwrap_or(u32::MAX);
        for id in base..base.saturating_add(n) {
            let key = u32_string(id);
            let mut href = String::from("/docs/");
            href.push_str(&key);
            self.feed.push((key.clone(), build_label(id)));
            self.links.push((key, href, build_label(id)));
        }
    }
}

enum Act {
    Add,
    Fill,
    Clear,
}

impl Component for Side {
    type Action = Act;

    fn update(&mut self, action: Act) {
        match action {
            Act::Add => self.push_many(1),
            // 2 件以上の連続する新規行（テキストだけの `feed` は一括の対象）。
            Act::Fill => self.push_many(5),
            Act::Clear => {
                self.feed = Vec::new();
                self.links = Vec::new();
            }
        }
    }

    fn view(&self) -> fandhe_frontend_core::Node {
        fandhe_frontend_core::text("")
    }

    fn decode_action(name: &str, _payload: &str) -> Option<Act> {
        match name {
            "add" => Some(Act::Add),
            "fill" => Some(Act::Fill),
            "clear" => Some(Act::Clear),
            _ => None,
        }
    }
}

impl OwnedView for Side {
    const REGIONS: &'static [Region] = &[
        Region::List {
            container: "feed",
            row: FEED_ROW,
        },
        Region::List {
            container: "links",
            row: LINK_ROW,
        },
        Region::Single {
            container: "count",
            template: COUNT,
        },
    ];

    fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
        Some(Cow::Owned(u32_string(
            u32::try_from(self.feed.len()).unwrap_or(u32::MAX),
        )))
    }

    fn row_count(&self, region: usize) -> usize {
        match region {
            0 => self.feed.len(),
            _ => self.links.len(),
        }
    }

    fn row_key(&self, region: usize, row: usize) -> Cow<'_, str> {
        let key = match region {
            0 => self.feed.get(row).map(|r| r.0.as_str()),
            _ => self.links.get(row).map(|r| r.0.as_str()),
        };
        Cow::Borrowed(key.unwrap_or_default())
    }

    fn row_value(&self, region: usize, row: usize, binding: usize) -> Option<Cow<'_, str>> {
        match (region, binding) {
            (0, 0) => self.feed.get(row).map(|r| Cow::Borrowed(r.1.as_str())),
            // `links` の束縛 0 は href、束縛 1 はテキスト。
            (_, 0) => self.links.get(row).map(|r| Cow::Borrowed(r.1.as_str())),
            (_, 1) => self.links.get(row).map(|r| Cow::Borrowed(r.2.as_str())),
            _ => None,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<OwnedRuntime<Side>>> = const { RefCell::new(None) };
}

/// `#side` の SSR 済みの DOM を引き継ぎ、イベントを配線する。
///
/// # Errors
///
/// root が無い、またはイベント配線が失敗したとき。
#[wasm_bindgen]
pub fn side_hydrate() -> Result<(), JsValue> {
    let runtime = OwnedRuntime::hydrate(ROOT_ID, Side::new())?;
    RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
    Ok(())
}
