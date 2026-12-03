//! Command（shadcn/ui `Command` 相当）。`Input` は dialog を開閉せず `Select` も閉じない。ARIA は combobox/listbox を再利用する。
//!
//! # `data-empty` の付与先と SSR 決定性
//! [`root`]/[`list`]/[`empty`] は `empty: bool` が `true` のときのみ `data-empty` を出力する（`hidden` は付けない）。
//!
//! # `empty` / `separator` の配置制約
//! [`empty`] は [`list`]（`role="listbox"`）の外・[`root`] の直接の子に置く。[`separator`] は cmdk に合わせ `div`。
//!
//! # `item` の選択表現
//! [`item`] は `aria-selected`/`data-selected`/`data-value`/`id` を出力し、`data-highlighted`/`data-state` は出さない。
//!
//! # `input` の ARIA
//! [`input`] は `aria-controls`、[`list`] は `id`/`aria-label` を必須引数にして ARIA 関連付けを型で強制する。
//!
//! # セキュリティ不変条件
//! 属性名は `&'static str` 固定、動的値は既定エスケープ経由（`raw_html()` 不使用）。hydration 属性は改ざん入力として panic せず `HydrateError`。
//!
//! # out-of-scope（#2068 のスコープ外）
//! - #2069（wasm-full 配線: `MAPPING_TABLE`・`focus_trap`・`keynav`・Cmd/Ctrl+K・DOM 反映）と #2070（recipe・golden・`kbd`・表示切替 CSS）。
//! - 実行フック（Enter でのコマンド実行）はアプリケーション責務（`docs/policy/intentional-non-adoption.md` §3.25）。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::aria_autocomplete;
use crate::aria::{
    aria_activedescendant, aria_controls, aria_disabled, aria_expanded, aria_label,
    aria_labelledby, aria_modal, aria_orientation, aria_selected, role, AriaAutocomplete,
};
use crate::combobox::filter_options;
use crate::data_attrs::Orientation;
use crate::data_attrs::{data_disabled, data_state};
use crate::state::{
    Disclosure, DisclosureAction, OpenState, SingleSelect, SingleSelectAction, TextInput,
    TextInputAction,
};
use fandhe_frontend_core::Node;
use fandhe_frontend_interactive::{Component, Hydrate, HydrateError};

/// Command の anatomy（`data-scope="command"`）。
const ANATOMY: Anatomy = anatomy("command");

/// [`root`]/[`dialog`] が固定付与するキー一覧。
const STATEFUL_RESERVED: &[&str] = &["data-state"];

/// [`root`]/[`list`]/[`empty`] が固定付与しうるキー一覧（`data-empty`）。
const EMPTY_RESERVED: &[&str] = &["data-empty"];

/// [`root`] が固定付与するキー一覧（`data-state` + `data-empty`）。
const ROOT_RESERVED: &[&str] = &["data-state", "data-empty"];

/// [`input`] が固定付与するキー一覧。
const INPUT_RESERVED: &[&str] = &["data-state"];

/// [`list`] が固定付与するキー一覧（`data-empty`）。
const LIST_RESERVED: &[&str] = EMPTY_RESERVED;

/// [`item`] が固定付与するキー一覧。
const ITEM_RESERVED: &[&str] = &["data-selected", "data-disabled", "data-value"];

/// [`dialog`] が固定付与するキー一覧。
const DIALOG_RESERVED: &[&str] = STATEFUL_RESERVED;

/// 呼び出し側 `attrs` からフレームワーク固定キー（ASCII 大文字小文字無視）を
/// 除外する（[`crate::combobox::drop_reserved`] と同型の重複実装。モジュール
/// 間の相互依存を避けるため個別に定義する）。
fn drop_reserved<'a>(
    attrs: Vec<(&'a str, &'a str)>,
    reserved: &'static [&'static str],
) -> Vec<(&'a str, &'a str)> {
    attrs
        .into_iter()
        .filter(|(k, _)| !reserved.iter().any(|r| k.eq_ignore_ascii_case(r)))
        .collect()
}

/// `data-empty` 存在属性。`empty` が `true` のときのみ付与する
/// （[`crate::data_attrs::data_disabled`] と同じ「存在で真を表す」規約。
/// 本モジュール専用の絞り込み結果 0 件表現のため、汎用 `data_attrs`
/// モジュールへは追加しない。[`crate::signature_pad`]/[`crate::tags_input`]
/// も同名の `data-empty` 語彙をモジュール内で個別定義しており、本関数は
/// それと同じパターンを踏襲する）。
fn data_empty(empty: bool) -> Option<(&'static str, &'static str)> {
    empty.then_some(("data-empty", ""))
}

/// `data-selected` 存在属性。`selected` が `true` のときのみ付与する
/// （[`data_empty`] と同じ規約。[`crate::listbox`]/[`crate::pagination`]/
/// [`crate::select`]/[`crate::tree_view`]/[`crate::calendar`] も同名の
/// `data-selected` 語彙を個別定義しており、本関数はそれと同じパターンを
/// 踏襲する。本モジュールは [`crate::state::OpenState`] の `data-state`
/// 語彙を選択表現に使わない〔モジュール doc 参照〕
/// ため、専用の presence 属性として定義する）。
fn data_selected(selected: bool) -> Option<(&'static str, &'static str)> {
    selected.then_some(("data-selected", ""))
}

/// Root パーツ（`div`）。dialog の開閉状態と絞り込み結果 0 件かどうかを
/// `data-*` へ反映する。
#[must_use]
pub fn root<'a>(
    state: OpenState,
    empty: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ROOT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![data_state(state.as_data_state())];
    merged.extend(data_empty(empty));
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// Dialog パーツ（`div`）。command palette を dialog 内へ表示する構成
/// （shadcn/ui `CommandDialog`）向けの独立パーツ（`crate::dialog` へ委譲しない理由はモジュール doc 参照）。
///
/// `role="dialog"` + `aria-modal="true"` + `tabindex="-1"` を固定付与する。
/// `label` が空文字列でないときのみ `aria-label` を付与する（dialog の
/// アクセシブルネーム、[`crate::dialog`](mod@crate::dialog) の `title`/`aria-labelledby`
/// 経由の関連付けとは異なり、本パーツは単体で完結するため直接
/// `aria-label` を渡す設計にする）。closed のとき `hidden` 存在属性を
/// 付与する。
#[must_use]
pub fn dialog<'a>(
    state: OpenState,
    label: &'a str,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, DIALOG_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        role("dialog"),
        aria_modal(true),
        data_state(state.as_data_state()),
        ("tabindex", "-1"),
    ];
    if !label.is_empty() {
        merged.push(aria_label(label));
    }
    if !state.is_open() {
        merged.push(("hidden", ""));
    }
    merged.extend(attrs);
    ANATOMY.part("dialog", "div", merged, children)
}

/// Input パーツ（`input`）。ARIA 1.2 combobox パターンを再利用する
/// （モジュール doc 参照）。
///
/// `role="combobox"` + `aria-autocomplete="list"` + `autocomplete="off"`
/// を固定付与する。`aria-expanded` は現在の状態（[`Command`] では dialog
/// 開閉状態を渡す想定）を反映する。`list_id` は必須引数で
/// `aria-controls` として常に出力する（`Option` opt-in にしない、
/// モジュール doc 参照）。`activedescendant` が `Some` のとき
/// `aria-activedescendant` を付与し、値は現在選択中の [`item`] の `id`
/// と対応させる。`value` は現在のクエリをそのまま `value` 属性へ反映する
/// （動的値、`render()` の既定エスケープを必ず経由する）。
///
/// `<input>` は void element であるため `children` 引数は持たない。
#[must_use]
pub fn input<'a>(
    state: OpenState,
    value: &'a str,
    list_id: &'a str,
    activedescendant: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
) -> Node {
    let attrs = drop_reserved(attrs, INPUT_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        role("combobox"),
        aria_expanded(state.is_open()),
        aria_autocomplete(AriaAutocomplete::List),
        ("autocomplete", "off"),
        aria_controls(list_id),
        data_state(state.as_data_state()),
        ("value", value),
    ];
    if let Some(activedescendant) = activedescendant {
        merged.push(aria_activedescendant(activedescendant));
    }
    merged.extend(attrs);
    ANATOMY.part("input", "input", merged, Vec::new())
}

/// List パーツ（`div`）。`role="listbox"` を固定付与する。
///
/// `id`（[`input`] の `list_id` と対）・`label`（`aria-label`）はいずれも
/// 必須引数で常に出力する（`Option` opt-in にしない）。`empty` が `true` のときのみ `data-empty`
/// を付与する（[`root`]/[`empty`] と同じ規約）。
#[must_use]
pub fn list<'a>(
    id: &'a str,
    label: &'a str,
    empty: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, LIST_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![role("listbox"), ("id", id), aria_label(label)];
    merged.extend(data_empty(empty));
    merged.extend(attrs);
    ANATOMY.part("list", "div", merged, children)
}

/// Empty パーツ（`div`）。絞り込み結果 0 件時の表示。[`list`] の外、
/// [`root`] の直接の子として置く（モジュール doc 参照）。
///
/// `present` が `true` のときのみ `data-empty` を付与する。`hidden` は
/// 付与しない（表示切替は呼び出し側/`fandhe-frontend-pre-styled-ui` の
/// CSS の責務）。
#[must_use]
pub fn empty<'a>(present: bool, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let attrs = drop_reserved(attrs, EMPTY_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    merged.extend(data_empty(present));
    merged.extend(attrs);
    ANATOMY.part("empty", "div", merged, children)
}

/// Group パーツ（`div`）。[`crate::combobox::item_group`] と同型。
/// `labelledby` が `Some` のときのみ `role="group"` + `aria-labelledby`
/// を付与する（[`group_heading`] の `id` と対）。
#[must_use]
pub fn group<'a>(
    labelledby: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    if let Some(labelledby) = labelledby {
        merged.push(role("group"));
        merged.push(aria_labelledby(labelledby));
    }
    merged.extend(attrs);
    ANATOMY.part("group", "div", merged, children)
}

/// GroupHeading パーツ（`div`）。[`crate::combobox::item_group_label`] と
/// 同型。`aria-labelledby` の参照先 `id` を持つ要素が必要なため
/// 新設した 10 番目のパーツ。
#[must_use]
pub fn group_heading<'a>(
    id: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    if let Some(id) = id {
        merged.push(("id", id));
    }
    merged.extend(attrs);
    ANATOMY.part("group-heading", "div", merged, children)
}

/// Item パーツ（`div`）。1 個のコマンド候補の選択状態・disabled 状態を
/// `data-*`/ARIA へ反映する。
///
/// `role="option"` を固定付与する。`data-selected`（presence）+
/// `aria-selected` で選択有無を表す（`data-highlighted`/`data-state` は
/// 出力しない、モジュール doc 参照）。`value` は
/// `data-value` として動的値のまま出力する。`disabled` が `true` のとき
/// `aria-disabled="true"` と `data-disabled` を対で付与する。`id` が
/// `Some` のとき、[`input`] の `activedescendant` 引数の参照先として
/// 使う識別子になる。
#[must_use]
pub fn item<'a>(
    selected: bool,
    disabled: bool,
    value: &'a str,
    id: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let attrs = drop_reserved(attrs, ITEM_RESERVED);
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        role("option"),
        aria_selected(selected),
        ("data-value", value),
    ];
    merged.extend(data_selected(selected));
    if let Some(id) = id {
        merged.push(("id", id));
    }
    if disabled {
        merged.push(aria_disabled(true));
    }
    merged.extend(data_disabled(disabled));
    merged.extend(attrs);
    ANATOMY.part("item", "div", merged, children)
}

/// Shortcut パーツ（`span`）。固定属性を持たない（`fandhe-frontend-pre-styled-ui`（#2070）が
/// 内側へ `kbd` 部品を合成できるよう、`span` に留める）。
#[must_use]
pub fn shortcut<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("shortcut", "span", attrs, children)
}

/// Separator パーツ（`div`）。`role="separator"` + `aria-orientation`
/// を固定付与する（モジュール doc 参照。`hr` ではなく `div` を採用する意図的な差分）。
#[must_use]
pub fn separator<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> =
        vec![role("separator"), aria_orientation(Orientation::Horizontal)];
    merged.extend(attrs);
    ANATOMY.part("separator", "div", merged, children)
}

/// 候補列 `items`（`(value, label)` の決定的な列、[`crate::combobox`] と
/// 同じ表現）を `query` でフィルタする純粋関数。
///
/// [`crate::combobox::filter_options`] へ全委譲する（新規の絞り込み
/// アルゴリズムを持ち込まない、モジュール doc 参照）。
#[must_use]
pub fn filter_items<'a>(items: &[(&'a str, &'a str)], query: &str) -> Vec<(&'a str, &'a str)> {
    filter_options(items, query)
}

/// [`Command`] に対する型付きアクション。
///
/// WASM 境界の文字列 dispatch（`name`/`payload`）とは
/// [`Command::decode_action`] で接続する。[`crate::state::Disclosure`] の
/// `"open"`/`"close"`/`"toggle"`、[`crate::state::TextInput`] の
/// `"input"`/`"clear"`、[`crate::state::SingleSelect`] の
/// `"select"`/`"deselect"` を合成するが、`"toggle"` の意味論は
/// [`crate::combobox::ComboboxAction`] と同じ理由（開閉状態機械の二重
/// 定義の衝突回避）でいずれの埋め込み状態機械へも委譲せず本 enum が
/// 独自にデコードする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandAction {
    /// dialog を開く。
    Open,
    /// dialog を閉じる。
    Close,
    /// dialog の開閉を反転する（Cmd/Ctrl+K 相当。実キー配線は #2069）。
    Toggle,
    /// 検索クエリを置換する。[`crate::combobox::ComboboxAction::Input`] と
    /// 異なり dialog を開閉しない（モジュール doc 参照）。
    Input(String),
    /// 検索クエリをクリアする。
    Clear,
    /// 指定した候補値を選択する（キーボードでの行選択に相当。dialog を
    /// 閉じない、モジュール doc 参照）。
    Select(String),
    /// 選択を解除する。
    Deselect,
}

/// [`Disclosure`]（dialog の開閉）+ [`TextInput`]（検索クエリ）+
/// [`SingleSelect`]（選択中 item の value）を埋め込んだ Command の状態
/// 機械。
///
/// `data-state`/`aria-selected`/`aria-expanded`/`value` と実際の状態の
/// 整合を型レベルで保証する入口として、状態を取る各パーツ関数
/// （[`root`]/[`dialog`]/[`input`]/[`item`]）へ現在状態を注入する利便
/// メソッドを提供する。状態を取らないパーツ（[`list`]/[`empty`]/
/// [`group`]/[`group_heading`]/[`shortcut`]/[`separator`]）は自由関数の
/// みを提供する。SSR での自由関数直接利用（本型を経由しない構成）も
/// 引き続き可能。`Default` は closed・空クエリ・未選択（SSR の状態なし
/// 初期描画に対応する既定値）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Command {
    dialog: Disclosure,
    query: TextInput,
    selection: SingleSelect,
}

impl Command {
    /// 現在の dialog 開閉状態。
    #[must_use]
    pub fn open_state(&self) -> OpenState {
        self.dialog.state()
    }

    /// dialog が開いているかどうか。
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.dialog.state().is_open()
    }

    /// 現在の検索クエリ。
    #[must_use]
    pub fn query(&self) -> &str {
        self.query.value()
    }

    /// 候補列 `items` を現在のクエリでフィルタした結果を返す
    /// （[`filter_items`] へ現在状態を注入する利便メソッド）。
    #[must_use]
    pub fn filtered_items<'a>(&self, items: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        filter_items(items, self.query())
    }

    /// 候補列 `items` を現在のクエリでフィルタした結果が 0 件かどうか
    /// （[`root`]/[`list`]/[`empty`] の `empty` 引数へそのまま渡す想定）。
    #[must_use]
    pub fn is_empty(&self, items: &[(&str, &str)]) -> bool {
        self.filtered_items(items).is_empty()
    }

    /// 現在選択中の候補値（未選択なら `None`）。
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        self.selection.selected()
    }

    /// 指定した候補値が選択中かどうか（[`item`] の `selected` 引数へ
    /// そのまま渡す想定）。
    #[must_use]
    pub fn is_selected(&self, value: &str) -> bool {
        self.selection.is_selected(value)
    }

    /// [`root`] へ現在の dialog 開閉状態を注入する利便メソッド。
    #[must_use]
    pub fn root<'a>(
        &self,
        empty: bool,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        root(self.open_state(), empty, attrs, children)
    }

    /// [`dialog`] へ現在の dialog 開閉状態を注入する利便メソッド。
    #[must_use]
    pub fn dialog<'a>(
        &self,
        label: &'a str,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        dialog(self.open_state(), label, attrs, children)
    }

    /// [`input`] へ現在の dialog 開閉状態・検索クエリを注入する利便
    /// メソッド。
    #[must_use]
    pub fn input<'a>(
        &'a self,
        list_id: &'a str,
        activedescendant: Option<&'a str>,
        attrs: Vec<(&'a str, &'a str)>,
    ) -> Node {
        input(
            self.open_state(),
            self.query(),
            list_id,
            activedescendant,
            attrs,
        )
    }

    /// [`item`] へ候補 `value` の現在の選択状態を注入する利便メソッド。
    #[must_use]
    pub fn item<'a>(
        &self,
        value: &'a str,
        disabled: bool,
        id: Option<&'a str>,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        item(
            self.is_selected(value),
            disabled,
            value,
            id,
            attrs,
            children,
        )
    }
}

impl Component for Command {
    type Action = CommandAction;

    fn update(&mut self, action: CommandAction) {
        match action {
            CommandAction::Open => self.dialog.update(DisclosureAction::Open),
            CommandAction::Close => self.dialog.update(DisclosureAction::Close),
            CommandAction::Toggle => self.dialog.update(DisclosureAction::Toggle),
            CommandAction::Input(value) => self.query.update(TextInputAction::Input(value)),
            CommandAction::Clear => self.query.update(TextInputAction::Clear),
            CommandAction::Select(value) => {
                self.selection.update(SingleSelectAction::Select(value));
            }
            CommandAction::Deselect => self.selection.update(SingleSelectAction::Deselect),
        }
    }

    /// 共通契約（`data-state` 整合・hydration ルート）のみを表す最小正準
    /// ビュー（root > input + list(children 空)、id は固定文字列、
    /// [`crate::combobox::Combobox::view`] と同じ位置付けであり、公開 UI
    /// としての利用は想定しない。
    fn view(&self) -> Node {
        let state = self.open_state();
        self.root(
            self.is_empty(&[]),
            Vec::new(),
            vec![
                input(state, self.query(), "command-list", None, Vec::new()),
                list(
                    "command-list",
                    "Suggestions",
                    self.is_empty(&[]),
                    Vec::new(),
                    Vec::new(),
                ),
            ],
        )
    }

    fn decode_action(name: &str, payload: &str) -> Option<CommandAction> {
        match name {
            "open" => Some(CommandAction::Open),
            "close" => Some(CommandAction::Close),
            "toggle" => Some(CommandAction::Toggle),
            "input" => Some(CommandAction::Input(payload.to_string())),
            "clear" => Some(CommandAction::Clear),
            "select" => Some(CommandAction::Select(payload.to_string())),
            "deselect" => Some(CommandAction::Deselect),
            _ => None,
        }
    }
}

impl Hydrate for Command {
    fn hydration_attrs(&self) -> Vec<(String, String)> {
        let mut attrs = self.dialog.hydration_attrs();
        attrs.extend(self.query.hydration_attrs());
        attrs.extend(self.selection.hydration_attrs());
        attrs
    }

    fn from_hydration_attrs(attrs: &[(String, String)]) -> Result<Self, HydrateError> {
        Ok(Self {
            dialog: Disclosure::from_hydration_attrs(attrs)?,
            query: TextInput::from_hydration_attrs(attrs)?,
            selection: SingleSelect::from_hydration_attrs(attrs)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text};
    use fandhe_frontend_interactive::{dispatch, render_for_hydration};

    // --- 各パーツの data-scope/data-part 出力 ---

    #[test]
    fn root_outputs_scope_part_state_and_empty() {
        let html = render(&root(OpenState::Open, true, vec![], vec![]));
        assert!(html.contains(r#"data-scope="command""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"data-state="open""#));
        assert!(html.contains("data-empty"));
    }

    #[test]
    fn root_closed_and_non_empty_omits_data_empty() {
        let html = render(&root(OpenState::Closed, false, vec![], vec![]));
        assert!(html.contains(r#"data-state="closed""#));
        assert!(!html.contains("data-empty"));
    }

    #[test]
    fn root_drops_caller_supplied_reserved_keys() {
        let html = render(&root(
            OpenState::Open,
            true,
            vec![("data-state", "attacker"), ("data-empty", "attacker")],
            vec![],
        ));
        assert_eq!(html.matches("data-state").count(), 1);
        assert_eq!(html.matches("data-empty").count(), 1);
        assert!(html.contains(r#"data-state="open""#));
    }

    #[test]
    fn dialog_open_has_role_modal_and_no_hidden() {
        let html = render(&dialog(OpenState::Open, "Command Menu", vec![], vec![]));
        assert!(html.contains(r#"role="dialog""#));
        assert!(html.contains(r#"aria-modal="true""#));
        assert!(html.contains(r#"aria-label="Command Menu""#));
        assert!(html.contains(r#"tabindex="-1""#));
        assert!(!html.contains("hidden"));
    }

    #[test]
    fn dialog_closed_has_hidden() {
        let html = render(&dialog(OpenState::Closed, "Command Menu", vec![], vec![]));
        assert!(html.contains("hidden"));
        assert!(html.contains(r#"data-state="closed""#));
    }

    #[test]
    fn dialog_empty_label_omits_aria_label() {
        let html = render(&dialog(OpenState::Open, "", vec![], vec![]));
        assert!(!html.contains("aria-label"));
    }

    #[test]
    fn input_outputs_combobox_role_and_required_controls() {
        let html = render(&input(
            OpenState::Open,
            "fr",
            "command-list-1",
            None,
            vec![],
        ));
        assert!(html.contains(r#"role="combobox""#));
        assert!(html.contains(r#"aria-expanded="true""#));
        assert!(html.contains(r#"aria-controls="command-list-1""#));
        assert!(html.contains(r#"aria-autocomplete="list""#));
        assert!(html.contains(r#"autocomplete="off""#));
        assert!(html.contains(r#"value="fr""#));
        assert!(!html.contains("aria-activedescendant"));
    }

    #[test]
    fn input_activedescendant_some_outputs_attr() {
        let html = render(&input(
            OpenState::Open,
            "",
            "command-list-1",
            Some("command-item-2"),
            vec![],
        ));
        assert!(html.contains(r#"aria-activedescendant="command-item-2""#));
    }

    #[test]
    fn list_outputs_listbox_role_id_and_label() {
        let html = render(&list(
            "command-list-1",
            "Suggestions",
            false,
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"role="listbox""#));
        assert!(html.contains(r#"id="command-list-1""#));
        assert!(html.contains(r#"aria-label="Suggestions""#));
        assert!(!html.contains("data-empty"));
    }

    #[test]
    fn list_empty_true_outputs_data_empty() {
        let html = render(&list("command-list-1", "Suggestions", true, vec![], vec![]));
        assert!(html.contains("data-empty"));
    }

    #[test]
    fn empty_present_true_outputs_data_empty_without_hidden() {
        let html = render(&empty(true, vec![], vec![text("No results found.")]));
        assert!(html.contains("data-empty"));
        assert!(!html.contains("hidden"));
        assert!(html.contains("No results found."));
    }

    #[test]
    fn empty_present_false_omits_data_empty() {
        let html = render(&empty(false, vec![], vec![]));
        assert!(!html.contains("data-empty"));
    }

    #[test]
    fn group_labelledby_some_outputs_role_and_aria_labelledby() {
        let html = render(&group(Some("group-heading-1"), vec![], vec![]));
        assert!(html.contains(r#"role="group""#));
        assert!(html.contains(r#"aria-labelledby="group-heading-1""#));
    }

    #[test]
    fn group_labelledby_none_omits_role_and_aria_labelledby() {
        let html = render(&group(None, vec![], vec![]));
        assert!(!html.contains("role="));
        assert!(!html.contains("aria-labelledby"));
    }

    #[test]
    fn group_heading_id_some_outputs_id() {
        let html = render(&group_heading(
            Some("group-heading-1"),
            vec![],
            vec![text("Suggestions")],
        ));
        assert!(html.contains(r#"id="group-heading-1""#));
    }

    #[test]
    fn item_selected_outputs_aria_selected_true_and_data_selected() {
        let html = render(&item(
            true,
            false,
            "calendar",
            Some("command-item-1"),
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"role="option""#));
        assert!(html.contains(r#"aria-selected="true""#));
        assert!(html.contains("data-selected"));
        assert!(html.contains(r#"data-value="calendar""#));
        assert!(html.contains(r#"id="command-item-1""#));
        assert!(!html.contains("data-highlighted"));
        assert!(!html.contains(r#"data-state"#));
    }

    #[test]
    fn item_unselected_omits_data_selected() {
        let html = render(&item(false, false, "calendar", None, vec![], vec![]));
        assert!(html.contains(r#"aria-selected="false""#));
        assert!(!html.contains("data-selected"));
    }

    #[test]
    fn item_disabled_outputs_aria_disabled_and_data_disabled() {
        let html = render(&item(false, true, "calendar", None, vec![], vec![]));
        assert!(html.contains(r#"aria-disabled="true""#));
        assert!(html.contains("data-disabled"));
    }

    #[test]
    fn item_drops_caller_supplied_reserved_keys() {
        let html = render(&item(
            true,
            false,
            "calendar",
            None,
            vec![("data-value", "attacker"), ("data-selected", "attacker")],
            vec![],
        ));
        assert_eq!(html.matches("data-value").count(), 1);
        assert_eq!(html.matches("data-selected").count(), 1);
        assert!(html.contains(r#"data-value="calendar""#));
    }

    #[test]
    fn shortcut_has_scope_part_and_span_tag() {
        let html = render(&shortcut(vec![], vec![text("⌘K")]));
        assert!(html.contains("<span"));
        assert!(html.contains(r#"data-part="shortcut""#));
        assert!(html.contains("⌘K"));
    }

    #[test]
    fn separator_has_div_tag_role_and_aria_orientation() {
        let html = render(&separator(vec![], vec![]));
        assert!(html.contains("<div"));
        assert!(html.contains(r#"role="separator""#));
        assert!(html.contains(r#"aria-orientation="horizontal""#));
    }

    // --- filter_items ---

    #[test]
    fn filter_items_delegates_to_combobox_filter_options() {
        let items = [("calendar", "Calendar"), ("search", "Search Emoji")];
        assert_eq!(filter_items(&items, "cal"), vec![("calendar", "Calendar")]);
        assert_eq!(filter_items(&items, ""), items.to_vec());
    }

    // --- Command 状態機械 ---

    #[test]
    fn command_default_is_closed_empty_query_and_unselected() {
        let c = Command::default();
        assert!(!c.is_open());
        assert_eq!(c.query(), "");
        assert_eq!(c.selected(), None);
    }

    #[test]
    fn command_input_does_not_open_dialog() {
        let mut c = Command::default();
        c.update(CommandAction::Input("cal".to_string()));
        assert_eq!(c.query(), "cal");
        assert!(!c.is_open(), "Input は dialog を開閉しない契約");
    }

    #[test]
    fn command_select_does_not_close_dialog() {
        let mut c = Command::default();
        c.update(CommandAction::Open);
        c.update(CommandAction::Select("calendar".to_string()));
        assert_eq!(c.selected(), Some("calendar"));
        assert!(c.is_open(), "Select は dialog を閉じない契約");
    }

    #[test]
    fn command_open_close_toggle() {
        let mut c = Command::default();
        assert!(!c.is_open());
        c.update(CommandAction::Open);
        assert!(c.is_open());
        c.update(CommandAction::Toggle);
        assert!(!c.is_open());
        c.update(CommandAction::Close);
        assert!(!c.is_open());
    }

    #[test]
    fn command_clear_resets_query() {
        let mut c = Command::default();
        c.update(CommandAction::Input("cal".to_string()));
        c.update(CommandAction::Clear);
        assert_eq!(c.query(), "");
    }

    #[test]
    fn command_deselect_clears_selection() {
        let mut c = Command::default();
        c.update(CommandAction::Select("calendar".to_string()));
        c.update(CommandAction::Deselect);
        assert_eq!(c.selected(), None);
    }

    #[test]
    fn command_filtered_items_and_is_empty() {
        let c = Command::default();
        let items = [("calendar", "Calendar"), ("search", "Search Emoji")];
        assert!(!c.is_empty(&items));
        let mut c2 = Command::default();
        c2.update(CommandAction::Input("zzz".to_string()));
        assert!(c2.is_empty(&items));
        assert_eq!(c2.filtered_items(&items), Vec::<(&str, &str)>::new());
    }

    #[test]
    fn command_dispatch_open_then_select() {
        let mut c = Command::default();
        dispatch(&mut c, "open", "");
        assert!(c.is_open());
        dispatch(&mut c, "select", "calendar");
        assert_eq!(c.selected(), Some("calendar"));
    }

    #[test]
    fn command_decode_action_rejects_unknown_name() {
        assert_eq!(Command::decode_action("bogus", ""), None);
    }

    #[test]
    fn command_hydration_round_trip() {
        let mut c = Command::default();
        c.update(CommandAction::Open);
        c.update(CommandAction::Input("cal".to_string()));
        c.update(CommandAction::Select("calendar".to_string()));
        let restored = Command::from_hydration_attrs(&c.hydration_attrs()).unwrap();
        assert_eq!(c, restored);
    }

    #[test]
    fn command_from_hydration_attrs_missing_attrs_does_not_panic() {
        let err = Command::from_hydration_attrs(&[]).unwrap_err();
        assert!(matches!(err, HydrateError::MissingAttr(_)));
    }

    #[test]
    fn command_render_for_hydration_contains_hydrate_attrs() {
        let c = Command::default();
        let rendered = render(&render_for_hydration(&c));
        assert!(rendered.contains("data-hydrate-state"));
        assert!(rendered.contains("data-hydrate-input"));
        assert!(rendered.contains("data-hydrate-selected"));
    }
}
