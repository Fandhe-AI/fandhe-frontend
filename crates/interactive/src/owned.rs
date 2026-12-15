//! [`AppState`] を `OwnedRuntime`（所有権モデルの CSR ランタイム）で描画するための雛形・値の対応・SSR。
//!
//! 雛形は `template!` の定数で、CSR（`OwnedView`）と SSR（[`AppState::write_owned_for_hydration`]）が
//! 同じ雛形と同じ値の対応（`owned_*`）を使う。値は `Binding::checked` を通した `BoundValue` だけが
//! 書き込まれ、`raw_html` は使わない。

use crate::{AppState, Hydrate};
use fandhe_frontend_core::{template, BoundValue, HtmlWriter, Template, TemplateValueError};
use std::borrow::Cow;

/// ルート要素の id（`OwnedRuntime::mount`/`hydrate` に渡す）。
pub const OWNED_ROOT_ID: &str = "interactive-root";
/// Single 領域（カウンターとフォーム）のコンテナ id。
pub const OWNED_CONTROLS_ID: &str = "interactive-controls";
/// List 領域（項目の一覧）のコンテナ id。
pub const OWNED_ITEMS_ID: &str = "interactive-items";
/// 一覧コンテナの `data-testid`。
pub const OWNED_ITEMS_TESTID: &str = "item-list";
/// 領域 0: カウンターとフォーム。
pub const REGION_CONTROLS: usize = 0;
/// 領域 1: 項目の一覧。
pub const REGION_ITEMS: usize = 1;

/// [`Hydrate::hydration_attrs`] の属性名（同じ順序）。
///
/// `HtmlWriter::element` は属性名に `&'static str` を求め、`hydration_attrs` の名前は
/// `String` のため、SSR ではこの定数の名前を使う。順序の一致はテストで固定する。
const HYDRATE_ATTR_NAMES: [&str; 4] = [
    "data-hydrate-counter",
    "data-hydrate-draft",
    "data-hydrate-items",
    "data-hydrate-item-ids",
];

/// 領域 0 の雛形。束縛点は 0 = カウンターのテキスト、1 = `input` の `value`。
pub const OWNED_CONTROLS: Template = template!("div" [
    ("div" ("data-testid" = "counter") [
        "カウント: "
        ("span" ("data-testid" = "counter-value") [ text ])
        ("button" ("data-action" = "increment", "data-testid" = "inc-btn") [ "+1" ])
        ("button" ("data-action" = "decrement", "data-testid" = "dec-btn") [ "-1" ])
        ("button" ("data-action" = "reset", "data-testid" = "reset-btn") [ "リセット" ])
    ])
    ("div" ("data-testid" = "form") [
        ("input" ("id" = "draft-input", "data-testid" = "draft-input", "value" = bind) [])
        ("button" ("data-action" = "add_item", "data-testid" = "add-btn") [ "追加" ])
    ])
]);

/// 領域 1 の行の雛形。束縛点は 0 = 項目テキスト、1 = `data-payload`（行の id）。
pub const OWNED_ITEM_ROW: Template = template!(
    "li"[text(
        "button"(
            "data-action" = "remove_item",
            "data-payload" = bind,
            "data-testid" = "remove-btn"
        )["削除"]
    )]
);

impl AppState {
    /// Single 領域（0）の束縛点の値。空の下書きも `Some("")` を返す（`None` は属性を外す）。
    pub fn owned_value(&self, region: usize, binding: usize) -> Option<Cow<'_, str>> {
        match (region, binding) {
            (REGION_CONTROLS, 0) => Some(Cow::Owned(self.counter.to_string())),
            (REGION_CONTROLS, 1) => Some(Cow::Borrowed(self.draft.as_str())),
            _ => None,
        }
    }

    /// 一覧領域の行数。`items` と `item_ids` の短い方（食い違っても範囲外を引かない）。
    pub fn owned_row_count(&self, region: usize) -> usize {
        if region == REGION_ITEMS {
            self.items.len().min(self.item_ids.len())
        } else {
            0
        }
    }

    /// 行のキー（安定 id）。範囲外は空文字。
    pub fn owned_row_key(&self, region: usize, row: usize) -> Cow<'_, str> {
        match (region, self.item_ids.get(row)) {
            (REGION_ITEMS, Some(id)) => Cow::Owned(id.to_string()),
            _ => Cow::Borrowed(""),
        }
    }

    /// 行の束縛点の値。範囲外は `None`。
    pub fn owned_row_value(
        &self,
        region: usize,
        row: usize,
        binding: usize,
    ) -> Option<Cow<'_, str>> {
        if region != REGION_ITEMS {
            return None;
        }
        match binding {
            0 => self.items.get(row).map(|s| Cow::Borrowed(s.as_str())),
            1 => self.item_ids.get(row).map(|id| Cow::Owned(id.to_string())),
            _ => None,
        }
    }

    /// `OwnedRuntime::hydrate` 向けの SSR 出力を `w` へ書く。
    ///
    /// - 構造: ルート `div#interactive-root`（`data-hydrate-*` 付き）の下に 2 つのコンテナ
    /// - エラー: `Err` のとき `w` には途中まで書かれている。呼び出し側は出力全体を捨てる
    /// - 安全性: 動的な値は `BoundValue` だけで、テキスト・属性とも既定エスケープを通る
    pub fn write_owned_for_hydration(&self, w: &mut HtmlWriter) -> Result<(), TemplateValueError> {
        let hydrate = self.hydration_attrs();
        let mut attrs: Vec<(&'static str, &str)> =
            vec![("id", OWNED_ROOT_ID), ("data-testid", OWNED_ROOT_ID)];
        for (name, (_, value)) in HYDRATE_ATTR_NAMES.iter().zip(&hydrate) {
            attrs.push((name, value.as_str()));
        }

        let single: Vec<Option<Cow<'_, str>>> = (0..OWNED_CONTROLS.bindings().len())
            .map(|b| self.owned_value(REGION_CONTROLS, b))
            .collect();
        let single_bound = bind_all(&OWNED_CONTROLS, &single);
        let rows: Vec<Vec<Option<Cow<'_, str>>>> = (0..self.owned_row_count(REGION_ITEMS))
            .map(|r| {
                (0..OWNED_ITEM_ROW.bindings().len())
                    .map(|b| self.owned_row_value(REGION_ITEMS, r, b))
                    .collect()
            })
            .collect();
        let rows_bound: Vec<Vec<Option<BoundValue<'_, '_>>>> =
            rows.iter().map(|r| bind_all(&OWNED_ITEM_ROW, r)).collect();

        let mut result: Result<(), TemplateValueError> = Ok(());
        w.element("div", &attrs, |w| {
            w.element("div", &[("id", OWNED_CONTROLS_ID)], |w| {
                keep_first(&mut result, w.template(&OWNED_CONTROLS, &single_bound));
            });
            w.element(
                "ul",
                &[("id", OWNED_ITEMS_ID), ("data-testid", OWNED_ITEMS_TESTID)],
                |w| {
                    for values in &rows_bound {
                        keep_first(&mut result, w.template(&OWNED_ITEM_ROW, values));
                    }
                },
            );
        });
        result
    }
}

fn bind_all<'b, 'v>(
    t: &'b Template,
    values: &'v [Option<Cow<'_, str>>],
) -> Vec<Option<BoundValue<'b, 'v>>> {
    t.bindings()
        .iter()
        .zip(values)
        .map(|(b, v)| v.as_deref().and_then(|s| b.checked(s)))
        .collect()
}

fn keep_first(slot: &mut Result<(), TemplateValueError>, next: Result<(), TemplateValueError>) {
    if slot.is_ok() {
        *slot = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render_for_hydration, Action, Component};
    use fandhe_frontend_core::render;

    fn ssr(state: &AppState) -> String {
        let mut w = HtmlWriter::new();
        state.write_owned_for_hydration(&mut w).unwrap();
        w.finish()
    }

    fn collect(html: &str, key: &str) -> Vec<String> {
        let pat = format!("{key}=\"");
        let mut out = Vec::new();
        let mut rest = html;
        while let Some(i) = rest.find(&pat) {
            rest = &rest[i + pat.len()..];
            if let Some(j) = rest.find('"') {
                out.push(rest[..j].to_string());
            }
        }
        out.sort();
        out.dedup();
        out
    }

    fn rich() -> AppState {
        let mut s = AppState::new();
        s.update(Action::SetDraft("下書き".into()));
        s.update(Action::AddItem);
        s.update(Action::SetDraft("x".into()));
        s
    }

    #[test]
    fn hydrate_attr_names_match_hydration_attrs() {
        let names: Vec<String> = AppState::new()
            .hydration_attrs()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(names, HYDRATE_ATTR_NAMES);
    }

    #[test]
    fn ssr_default_state_matches_golden() {
        let html = ssr(&AppState::new());
        let expected = concat!(
            r#"<div id="interactive-root" data-testid="interactive-root" data-hydrate-counter="0" data-hydrate-draft="" data-hydrate-items=""#,
            "\u{1f}",
            r#"最初の項目" data-hydrate-item-ids=""#,
            "\u{1f}",
            r#"0">"#,
            r#"<div id="interactive-controls"><div><div data-testid="counter">カウント: <span data-testid="counter-value">0</span>"#,
            r#"<button data-action="increment" data-testid="inc-btn">+1</button>"#,
            r#"<button data-action="decrement" data-testid="dec-btn">-1</button>"#,
            r#"<button data-action="reset" data-testid="reset-btn">リセット</button></div>"#,
            r#"<div data-testid="form"><input id="draft-input" data-testid="draft-input" value="">"#,
            r#"<button data-action="add_item" data-testid="add-btn">追加</button></div></div></div>"#,
            r#"<ul id="interactive-items" data-testid="item-list"><li>最初の項目"#,
            r#"<button data-action="remove_item" data-payload="0" data-testid="remove-btn">削除</button></li></ul></div>"#,
        );
        assert_eq!(html, expected);
    }

    #[test]
    fn ssr_has_no_bind_markers_and_keeps_empty_draft_value() {
        let html = ssr(&AppState::new());
        assert!(!html.contains("data-bind-"));
        assert!(!html.contains("data-key"));
        assert!(html.contains(r#"value="""#));
    }

    #[test]
    fn ssr_matches_view_action_and_testid_sets() {
        let s = rich();
        let view = render(&render_for_hydration(&s));
        let owned = ssr(&s);
        for key in ["data-action", "data-testid"] {
            assert_eq!(collect(&view, key), collect(&owned, key), "{key}");
        }
    }

    #[test]
    fn empty_item_text_binding_writes_empty_comment() {
        let mut s = AppState::new();
        s.items = vec![String::new()];
        assert!(ssr(&s).contains("<li><!---->"));
    }

    #[test]
    fn mismatched_lengths_do_not_panic() {
        let mut s = rich();
        s.item_ids.pop();
        assert_eq!(s.owned_row_count(REGION_ITEMS), s.item_ids.len());
        assert!(s.owned_row_value(REGION_ITEMS, 99, 0).is_none());
        assert_eq!(s.owned_row_key(REGION_ITEMS, 99), "");
        let _ = ssr(&s);
        s.items.clear();
        let _ = ssr(&s);
    }

    #[test]
    fn values_follow_state() {
        let s = rich();
        assert_eq!(s.owned_value(REGION_CONTROLS, 0).unwrap(), "0");
        assert_eq!(s.owned_value(REGION_CONTROLS, 1).unwrap(), "x");
        assert_eq!(s.owned_row_key(REGION_ITEMS, 1), "1");
        assert_eq!(s.owned_row_value(REGION_ITEMS, 1, 0).unwrap(), "下書き");
    }
}
