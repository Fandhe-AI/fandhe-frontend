//! CheckboxGroup: 複数選択グループの headless anatomy と状態機械（[`crate::state::MultiSelect`] を埋め込む）。
//!
//! Root / Label / Item / ItemControl / ItemIndicator / ItemText の 6 パーツ。dispatch は `"select"`/`"deselect"`/
//! `"toggle"` のみで、未知は `None`（fail-closed）。root は `role="group"`（`aria-orientation` は出さず `data-orientation`）。
//! [`item_control`] は `role="checkbox"` を付けず [`item_indicator`] を入れ子にし、ネイティブ input は
//! [`crate::checkbox::hidden_input`] を [`item`] の children に使う。[`CheckboxGroupProps`] の状態は全パーツへ出力し、
//! [`CheckboxGroup::item_hidden_input`] は root の invalid/readonly も OR する。
//!
//! # セキュリティ不変条件
//! [`crate::anatomy::Anatomy::part`] へ委譲し `raw_html()` を持たず、動的値は既定エスケープを経由する（REQ-1）。
//! hydration は [`crate::state::MultiSelect`] へ全委譲し、panic せず `HydrateError`（重複値は fail-closed で拒否）。
//!
//! # out-of-scope（#997 スコープ外・#1603 でも継続）
//! - Space トグルの実 DOM 配線は wasm-full の後続責務。矢印キーによる項目間移動（roving focus）は不採用。
//! - 全選択/一部選択の集約 API は未提供（`docs/policy/intentional-non-adoption.md` §3.25 規則 1）。
//! - Field の `aria-describedby` 連携・`checkbox_card` を item にするグループ構成は対象外。
//! - Radix の `button role="checkbox"` 型 item・ark-ui の `data-hover`/`data-active`/`data-focus` には追随しない。

use crate::anatomy::{anatomy, Anatomy};
use crate::aria::{aria_labelledby, role};
use crate::data_attrs::{
    data_disabled, data_invalid, data_orientation, data_readonly, data_state, Orientation,
};
use crate::state::{checked_data_state, MultiSelect, MultiSelectAction};
use fandhe_frontend_core::Node;
use fandhe_frontend_interactive::{Component, Hydrate, HydrateError, HYDRATE_ATTR_PREFIX};

/// `data-state` 属性値 "checked"。[`crate::radio_group::DATA_STATE_CHECKED`]
/// と同じ共通機械 [`crate::state::Checkable`] の値語彙（互換 re-export）。
pub use crate::state::DATA_STATE_CHECKED;
/// `data-state` 属性値 "unchecked"。[`DATA_STATE_CHECKED`] 参照。
pub use crate::state::DATA_STATE_UNCHECKED;

/// CheckboxGroup の anatomy（`data-scope="checkbox-group"` 固定）。
const ANATOMY: Anatomy = anatomy("checkbox-group");

/// 状態フラグ（[`crate::angle_slider::AngleSliderProps`] と同型の 3 フィールド構成）。
///
/// ark-ui `Checkbox.Group` の `disabled`/`readOnly`/`invalid` props に対応し、各フラグは
/// `state_attrs` 経由で `data-disabled`/`data-readonly`/`data-invalid` の存在属性へ写像される
/// （値は持たない、[`crate::data_attrs`] の boolean 属性規約）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CheckboxGroupProps {
    /// グループ全体の無効化状態。
    pub disabled: bool,
    /// グループ全体の読み取り専用状態。ネイティブ checkbox に `readonly`
    /// 属性は無効なため、表示上の `data-readonly` 契約のみを担う
    /// （[`crate::checkbox::CheckboxProps::readonly`] と同型の判断）。
    pub readonly: bool,
    /// グループ全体の入力検証エラー状態。
    pub invalid: bool,
}

/// [`CheckboxGroupProps`] から root/item 系パーツ共通の状態属性列を組み立てる
/// 非公開ヘルパ（[`crate::angle_slider::state_attrs`] と同型のパターン）。
fn state_attrs(props: &CheckboxGroupProps) -> Vec<(&'static str, &'static str)> {
    let mut attrs: Vec<(&'static str, &'static str)> = Vec::new();
    attrs.extend(data_disabled(props.disabled));
    attrs.extend(data_invalid(props.invalid));
    attrs.extend(data_readonly(props.readonly));
    attrs
}

/// Root パーツ（`div`、`role="group"`）。
///
/// `labelled_by` が `Some` のときのみ `aria-labelledby` を付与する（[`label`] パーツの `id` と
/// 対で使う。名前なしの関連付けを作らないため `None` のときは属性ごと出力しない）。
/// `orientation` が `Some` のときのみ `data-orientation` を付与する
/// （[`crate::radio_group::root`] と同型。`aria-orientation` は WAI-ARIA 1.2 で
/// `group` ロールの対象外のため付与しない）。
#[must_use]
pub fn root<'a>(
    props: &CheckboxGroupProps,
    orientation: Option<Orientation>,
    labelled_by: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![role("group")];
    if let Some(orientation) = orientation {
        merged.push(data_orientation(orientation));
    }
    if let Some(id) = labelled_by {
        merged.push(aria_labelledby(id));
    }
    merged.extend(state_attrs(props));
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// Label パーツ（`span`）。CheckboxGroup 全体の見出し。`id` が `Some` のとき
/// [`root`] の `labelled_by` と対で使う `id` 属性を出力する（関連付け自体は
/// 呼び出し側の責務。`<label>` ではなく `<span>` を採用する理由はモジュール
/// doc 参照）。
#[must_use]
pub fn label<'a>(id: Option<&'a str>, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    if let Some(id) = id {
        merged.push(("id", id));
    }
    merged.extend(attrs);
    ANATOMY.part("label", "span", merged, children)
}

/// Item パーツ（`label`）。選択肢 1 個のラップ要素。ネイティブ `<label>` により、
/// 入れ子にした [`crate::checkbox::hidden_input`] へのクリック委譲が JS なしで機能する。
///
/// `value` は `data-value` として動的値のまま出力し、`render()` の既定
/// エスケープを必ず経由する（REQ-1）。
#[must_use]
pub fn item<'a>(
    checked: bool,
    props: &CheckboxGroupProps,
    value: &'a str,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        data_state(checked_data_state(checked)),
        ("data-value", value),
    ];
    merged.extend(state_attrs(props));
    merged.extend(attrs);
    ANATOMY.part("item", "label", merged, children)
}

/// ItemControl パーツ（`span`、視覚的なチェックボックスの外枠）。
///
/// チェック状態のセマンティクスは入れ子の
/// [`crate::checkbox::hidden_input`] のネイティブ `<input type="checkbox">`
/// が担うため、本要素へ `role="checkbox"`/`aria-checked` は付与しない
/// （二重読み上げ防止）。
///
/// [`crate::checkbox::control`] と同型で `children` を受け取る。[`item_indicator`] を本パーツの
/// 子として入れ子にすること（`item` 直下の兄弟にすると、styled `item-control` recipe の
/// `justify-content: center` が効かずチェックマークが横にずれる。
/// `crates/docs-site/src/showcase.rs` の実例を参照）。
#[must_use]
pub fn item_control<'a>(
    checked: bool,
    props: &CheckboxGroupProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![data_state(checked_data_state(checked))];
    merged.extend(state_attrs(props));
    merged.extend(attrs);
    ANATOMY.part("item-control", "span", merged, children)
}

/// ItemIndicator パーツ（`span`、チェックマーク等の視覚的インジケータ）。
/// 未チェックのときは `hidden` 存在属性を付与する
/// （[`crate::checkbox::indicator`] の規約に揃える）。
#[must_use]
pub fn item_indicator<'a>(
    checked: bool,
    props: &CheckboxGroupProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![data_state(checked_data_state(checked))];
    if !checked {
        merged.push(("hidden", ""));
    }
    merged.extend(state_attrs(props));
    merged.extend(attrs);
    ANATOMY.part("item-indicator", "span", merged, children)
}

/// ItemText パーツ（`span`）。選択肢のラベルテキスト。
#[must_use]
pub fn item_text<'a>(
    checked: bool,
    props: &CheckboxGroupProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![data_state(checked_data_state(checked))];
    merged.extend(state_attrs(props));
    merged.extend(attrs);
    ANATOMY.part("item-text", "span", merged, children)
}

/// [`MultiSelect`] を埋め込んだ CheckboxGroup の状態機械。
/// [`crate::radio_group::RadioGroup`] が [`crate::state::SingleSelect`] を薄くラップするのと
/// 対称に、[`MultiSelect`] をそのまま再利用する。
///
/// [`Self::is_checked`]/[`Self::item_checked_data_state`] が各項目のチェック状態を決め、
/// 各パーツ関数（[`item`]/[`item_control`]/[`item_indicator`]/[`item_text`]）へ注入する
/// 利便メソッドを提供する（[`label`] は状態非依存）。自由関数の直接利用も可能。
/// `Default` は未選択・[`CheckboxGroupProps::default`]（すべて false）。
///
/// # root props の伝播
///
/// `props` はグループ全体の disabled/readonly/invalid を保持し、
/// [`Self::set_disabled`]/[`Self::with_disabled`] または [`Self::set_props`]/[`Self::with_props`]
/// で設定する。各利便メソッドは「項目単体の [`CheckboxGroupProps`]」と `self.props`（root）を
/// OR した実効値（[`Self::item_effective_props`]）を各パーツへ注入する。
/// [`Component::view`] は `self.props` を [`root`] へ渡す。`props` は
/// [`Component::update`]/dispatch では変化しないが、hydration 状態
/// （`docs/api/hydration-state-format.md` の [`Self::FIELD_DISABLED`]/[`Self::FIELD_INVALID`]/
/// [`Self::FIELD_READONLY`]）として往復させる（往復しないと hydration 後に解除される）。
/// SSR 自由関数の直接利用時は、呼び出し側が各パーツへ同じ props を明示的に渡す。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckboxGroup {
    select: MultiSelect,
    props: CheckboxGroupProps,
}

impl CheckboxGroup {
    /// `data-hydrate-disabled` 属性名のフィールド部分（イシュー #1760
    /// P1 是正: root disabled を hydration 状態形式へ往復させる。
    /// [`crate::carousel::Carousel::FIELD_LOOP`] と同じ `"true"`/`"false"`
    /// 文字列エンコードを踏襲する）。
    pub const FIELD_DISABLED: &'static str = "disabled";

    /// `data-hydrate-invalid` 属性名のフィールド部分（イシュー #1603、
    /// [`Self::FIELD_DISABLED`] と同型のエンコード）。
    pub const FIELD_INVALID: &'static str = "invalid";

    /// `data-hydrate-readonly` 属性名のフィールド部分（イシュー #1603、
    /// [`Self::FIELD_DISABLED`] と同型のエンコード）。
    pub const FIELD_READONLY: &'static str = "readonly";

    /// 現在選択中の項目値の一覧。
    #[must_use]
    pub fn selected(&self) -> &[String] {
        self.select.selected()
    }

    /// 指定した項目値が選択中かどうか。
    #[must_use]
    pub fn is_checked(&self, value: &str) -> bool {
        self.select.is_selected(value)
    }

    /// 項目 `value` の現在の `data-state` 値（`"checked"`/`"unchecked"`）。
    #[must_use]
    pub fn item_checked_data_state(&self, value: &str) -> &'static str {
        checked_data_state(self.is_checked(value))
    }

    /// グループ全体の disabled 状態を設定する（イシュー #1741）。
    pub fn set_disabled(&mut self, disabled: bool) {
        self.props.disabled = disabled;
    }

    /// [`Self::set_disabled`] のビルダー版。
    #[must_use]
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    /// グループ全体の disabled 状態。
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        self.props.disabled
    }

    /// グループ全体の invalid 状態を設定する（イシュー #1603）。
    pub fn set_invalid(&mut self, invalid: bool) {
        self.props.invalid = invalid;
    }

    /// グループ全体の readonly 状態を設定する（イシュー #1603）。
    pub fn set_readonly(&mut self, readonly: bool) {
        self.props.readonly = readonly;
    }

    /// グループ全体の [`CheckboxGroupProps`] を一括設定する（イシュー
    /// #1603）。
    pub fn set_props(&mut self, props: CheckboxGroupProps) {
        self.props = props;
    }

    /// [`Self::set_props`] のビルダー版。
    #[must_use]
    pub fn with_props(mut self, props: CheckboxGroupProps) -> Self {
        self.props = props;
        self
    }

    /// グループ全体の [`CheckboxGroupProps`]。
    #[must_use]
    pub fn props(&self) -> CheckboxGroupProps {
        self.props
    }

    /// 項目単体の `item_disabled` と `self.props.disabled`（root disabled）を
    /// OR した実効 disabled を返す（イシュー #1741）。[`Self::item_effective_props`]
    /// の disabled フィールドと同じ計算経路。
    #[must_use]
    pub fn item_effective_disabled(&self, item_disabled: bool) -> bool {
        self.props.disabled || item_disabled
    }

    /// 項目単体の [`CheckboxGroupProps`] と root の `self.props` を
    /// フィールドごとに OR した実効値を返す（イシュー #1603）。各利便
    /// メソッドがパーツへ注入する値の唯一の計算経路。
    #[must_use]
    pub fn item_effective_props(&self, item: CheckboxGroupProps) -> CheckboxGroupProps {
        CheckboxGroupProps {
            disabled: self.item_effective_disabled(item.disabled),
            readonly: self.props.readonly || item.readonly,
            invalid: self.props.invalid || item.invalid,
        }
    }

    /// [`item`] へ項目 `value` の現在状態と実効 props を注入する
    /// 利便メソッド。`item` は項目単体の [`CheckboxGroupProps`]（root との
    /// OR は内部で自動計算する、[`Self`] rustdoc「root props の伝播」節
    /// 参照）。
    #[must_use]
    pub fn item<'a>(
        &self,
        value: &'a str,
        item: CheckboxGroupProps,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        let effective = self.item_effective_props(item);
        crate::checkbox_group::item(self.is_checked(value), &effective, value, attrs, children)
    }

    /// [`item_control`] へ項目 `value` の現在状態と実効 props を注入する
    /// 利便メソッド（[`Self::item`] rustdoc の props 契約参照）。
    #[must_use]
    pub fn item_control<'a>(
        &self,
        value: &str,
        item: CheckboxGroupProps,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        let effective = self.item_effective_props(item);
        crate::checkbox_group::item_control(self.is_checked(value), &effective, attrs, children)
    }

    /// [`item_indicator`] へ項目 `value` の現在状態と実効 props を注入する
    /// 利便メソッド（[`Self::item`] rustdoc の props 契約参照）。
    #[must_use]
    pub fn item_indicator<'a>(
        &self,
        value: &str,
        item: CheckboxGroupProps,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        let effective = self.item_effective_props(item);
        crate::checkbox_group::item_indicator(self.is_checked(value), &effective, attrs, children)
    }

    /// [`item_text`] へ項目 `value` の現在状態と実効 props を注入する
    /// 利便メソッド（[`Self::item`] rustdoc の props 契約参照）。
    #[must_use]
    pub fn item_text<'a>(
        &self,
        value: &str,
        item: CheckboxGroupProps,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        let effective = self.item_effective_props(item);
        crate::checkbox_group::item_text(self.is_checked(value), &effective, attrs, children)
    }

    /// 項目 `value` のネイティブ `<input type="checkbox">`（[`crate::checkbox::hidden_input`]
    /// の再利用）へ実効 disabled/invalid/readonly と現在の checked 状態を注入する利便メソッド。
    ///
    /// - `props.disabled`/`invalid`/`readonly` は項目単体の値で、root との OR は内部で計算する
    ///   （[`Self::item`] の props 契約と同型）。
    /// - `props.checked` は呼び出し側の指定を使わず `self.is_checked(value)` で常に上書きする
    ///   （[`crate::checkbox::Checkbox::hidden_input`] と同型）。dispatch 後に `data-state` と
    ///   ネイティブ `checked`・フォーム送信値が食い違うのを防ぐ。
    /// - 実効値は `aria-invalid`/`data-readonly` と native `disabled` へ反映し、タブ順序・
    ///   フォーム送信を実際に無効化する。anatomy パーツは新設せず `data-scope="checkbox"` のまま。
    #[must_use]
    pub fn item_hidden_input<'a>(
        &self,
        value: &'a str,
        mut props: crate::checkbox::CheckboxProps,
        name: &'a str,
        attrs: Vec<(&'a str, &'a str)>,
    ) -> Node {
        props.disabled = self.item_effective_disabled(props.disabled);
        props.invalid = self.props.invalid || props.invalid;
        props.readonly = self.props.readonly || props.readonly;
        props.checked = if self.is_checked(value) {
            crate::checkbox::CheckedState::Checked
        } else {
            crate::checkbox::CheckedState::Unchecked
        };
        crate::checkbox::hidden_input(&props, name, value, attrs)
    }
}

impl Component for CheckboxGroup {
    type Action = MultiSelectAction;

    fn update(&mut self, action: MultiSelectAction) {
        self.select.update(action);
    }

    /// 共通契約（hydration ルート）のみを表す最小正準ビュー（[`root`]、children 空）。
    /// [`MultiSelect::view`] は `data-state="open"`/`"closed"` を持つ素の `div` を返すため使わず、
    /// 本モジュールの `root` に `self.props` を渡して上書きする
    /// （`render_for_hydration` がルートを `Node::Element` と仮定する不変条件は維持される。
    /// [`crate::radio_group::RadioGroup::view`] と同型）。
    fn view(&self) -> Node {
        root(&self.props, None, None, Vec::new(), Vec::new())
    }

    /// クライアント由来の文字列アクション名を `"select"`/`"deselect"`/
    /// `"toggle"` の 3 語彙に絞る（fail-closed、未知アクションは `None`）。
    /// [`MultiSelect::decode_action`] へ委譲する（モジュール doc
    /// 「セキュリティ不変条件」節参照。[`crate::radio_group::RadioGroup::decode_action`]
    /// との非対称は意図的な設計判断）。
    fn decode_action(name: &str, payload: &str) -> Option<MultiSelectAction> {
        MultiSelect::decode_action(name, payload)
    }
}

/// hydration 属性値のブール文字列（`"true"`/`"false"`）を解析する非公開
/// ヘルパ。欠落は `default` へフォールバックし（既存 hydration 入力との
/// 後方互換）、`"true"`/`"false"` 以外の明示値は
/// [`HydrateError::InvalidValue`] を返す（panic しない fail-closed 契約、
/// [`crate::carousel::Carousel::from_hydration_attrs`] の `loop` 解析と同型）。
fn parse_hydrate_bool(
    attrs: &[(String, String)],
    field: &'static str,
    default: bool,
) -> Result<bool, HydrateError> {
    let attr_name = format!("{HYDRATE_ATTR_PREFIX}{field}");
    let raw = attrs
        .iter()
        .find(|(k, _)| *k == attr_name)
        .map(|(_, v)| v.as_str());
    match raw {
        None => Ok(default),
        Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(_) => Err(HydrateError::InvalidValue {
            attr: attr_name,
            reason: "expected \"true\" or \"false\"".to_string(),
        }),
    }
}

impl Hydrate for CheckboxGroup {
    /// [`MultiSelect::hydration_attrs`] の選択状態に加え、
    /// [`Self::FIELD_DISABLED`]/[`Self::FIELD_INVALID`]/[`Self::FIELD_READONLY`]
    /// として root props を往復させる。`props` は dispatch では変化しないが、
    /// 往復させないと true な状態が hydration 後に `false` へ解除されてしまう。
    fn hydration_attrs(&self) -> Vec<(String, String)> {
        let mut attrs = self.select.hydration_attrs();
        attrs.push((
            format!("{HYDRATE_ATTR_PREFIX}{}", Self::FIELD_DISABLED),
            self.props.disabled.to_string(),
        ));
        attrs.push((
            format!("{HYDRATE_ATTR_PREFIX}{}", Self::FIELD_INVALID),
            self.props.invalid.to_string(),
        ));
        attrs.push((
            format!("{HYDRATE_ATTR_PREFIX}{}", Self::FIELD_READONLY),
            self.props.readonly.to_string(),
        ));
        attrs
    }

    /// クライアント改ざん入力として扱う。[`Self::FIELD_DISABLED`]/
    /// [`Self::FIELD_INVALID`]/[`Self::FIELD_READONLY`] の**欠落**は既存 hydration
    /// 入力契約との後方互換のため `false` として扱う（`MissingAttr` で拒否しない）。
    /// 値が明示されているのに `"true"`/`"false"` 以外の不正値であるときのみ
    /// [`HydrateError::InvalidValue`] を返す（panic しない、`parse_hydrate_bool` 参照）。
    fn from_hydration_attrs(attrs: &[(String, String)]) -> Result<Self, HydrateError> {
        // select の復元を先に行う（既存の MissingAttr/InvalidValue 優先順位
        // ── 「data-hydrate-selected」欠落・不正値を最初に報告する既存の
        // テスト契約 ── を崩さないため。disabled/invalid/readonly 不正値の
        // 判定は select 復元が成功した後に、この順で行う）。
        let select = MultiSelect::from_hydration_attrs(attrs)?;

        let disabled = parse_hydrate_bool(attrs, Self::FIELD_DISABLED, false)?;
        let invalid = parse_hydrate_bool(attrs, Self::FIELD_INVALID, false)?;
        let readonly = parse_hydrate_bool(attrs, Self::FIELD_READONLY, false)?;

        Ok(Self {
            select,
            props: CheckboxGroupProps {
                disabled,
                readonly,
                invalid,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkbox::{hidden_input, CheckboxProps, CheckedState};
    use fandhe_frontend_core::{render, text};
    use fandhe_frontend_interactive::{dispatch, render_for_hydration};

    // --- 各パーツの data-scope/data-part/data-state/ARIA 出力 ---

    #[test]
    fn root_outputs_group_role() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            None,
            None,
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="checkbox-group""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"role="group""#));
        assert!(!html.contains("data-disabled"));
        assert!(!html.contains("data-invalid"));
        assert!(!html.contains("data-readonly"));
        assert!(!html.contains("aria-labelledby"));
        assert!(!html.contains("orientation"));
    }

    #[test]
    fn root_disabled_true_adds_data_disabled() {
        let props = CheckboxGroupProps {
            disabled: true,
            ..Default::default()
        };
        let html = render(&root(&props, None, None, vec![], vec![]));
        assert!(html.contains(r#"data-disabled="""#));
    }

    #[test]
    fn root_invalid_and_readonly_true_add_data_attrs() {
        // イシュー #1603 D1 是正: root の invalid/readonly が data-invalid/
        // data-readonly として出力される（ark-ui Checkbox.Group props 相当）。
        let props = CheckboxGroupProps {
            disabled: false,
            readonly: true,
            invalid: true,
        };
        let html = render(&root(&props, None, None, vec![], vec![]));
        assert!(html.contains(r#"data-invalid="""#));
        assert!(html.contains(r#"data-readonly="""#));
        assert!(!html.contains("data-disabled"));
    }

    #[test]
    fn root_labelled_by_some_outputs_aria_labelledby() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            None,
            Some("group-label"),
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"aria-labelledby="group-label""#));
    }

    #[test]
    fn root_orientation_some_outputs_data_orientation_without_aria_orientation() {
        // イシュー #1603 D2 是正: role="group" は WAI-ARIA 1.2 の
        // aria-orientation Used in Roles に含まれないため付与しない
        // （data-orientation は CSS セレクタが依存するため維持）。
        let html = render(&root(
            &CheckboxGroupProps::default(),
            Some(Orientation::Vertical),
            None,
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"data-orientation="vertical""#));
        assert!(!html.contains("aria-orientation"));
    }

    #[test]
    fn root_orientation_none_omits_orientation_attrs() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            None,
            None,
            vec![],
            vec![],
        ));
        assert!(!html.contains("orientation"));
    }

    #[test]
    fn label_id_some_outputs_id_and_children() {
        let html = render(&label(Some("group-label"), vec![], vec![text("Colors")]));
        assert_eq!(
            html,
            r#"<span data-scope="checkbox-group" data-part="label" id="group-label">Colors</span>"#
        );
    }

    #[test]
    fn label_id_none_omits_id() {
        let html = render(&label(None, vec![], vec![]));
        assert!(!html.contains(" id="));
    }

    #[test]
    fn item_reflects_checked_state_and_disabled() {
        let checked = render(&item(
            true,
            &CheckboxGroupProps::default(),
            "red",
            vec![],
            vec![],
        ));
        assert!(checked.contains(r#"data-state="checked""#));
        assert!(checked.contains(r#"data-value="red""#));
        assert!(!checked.contains("data-disabled"));

        let disabled_props = CheckboxGroupProps {
            disabled: true,
            ..Default::default()
        };
        let unchecked_disabled = render(&item(false, &disabled_props, "blue", vec![], vec![]));
        assert!(unchecked_disabled.contains(r#"data-state="unchecked""#));
        assert!(unchecked_disabled.contains(r#"data-value="blue""#));
        assert!(unchecked_disabled.contains(r#"data-disabled="""#));
    }

    #[test]
    fn item_control_carries_state_without_checkbox_role() {
        let html = render(&item_control(
            true,
            &CheckboxGroupProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"data-part="item-control""#));
        assert!(html.contains(r#"data-state="checked""#));
        assert!(!html.contains("role=\"checkbox\""));
        assert!(!html.contains("aria-checked"));
    }

    #[test]
    fn item_control_accepts_item_indicator_as_nested_child() {
        // item_indicator は item_control の子として入れ子にできる（兄弟配置だと
        // styled recipe の `justify-content: center` が効かず中央からずれる）。
        let html = render(&item_control(
            true,
            &CheckboxGroupProps::default(),
            vec![],
            vec![item_indicator(
                true,
                &CheckboxGroupProps::default(),
                vec![],
                vec![],
            )],
        ));
        assert!(html.contains(r#"data-part="item-control""#));
        let control_pos = html.find(r#"data-part="item-control""#).unwrap();
        let indicator_pos = html.find(r#"data-part="item-indicator""#).unwrap();
        assert!(control_pos < indicator_pos);
    }

    #[test]
    fn item_indicator_hidden_when_unchecked_and_visible_when_checked() {
        let unchecked = render(&item_indicator(
            false,
            &CheckboxGroupProps::default(),
            vec![],
            vec![],
        ));
        assert!(unchecked.contains(r#"hidden="""#));
        assert!(unchecked.contains(r#"data-state="unchecked""#));

        let checked = render(&item_indicator(
            true,
            &CheckboxGroupProps::default(),
            vec![],
            vec![],
        ));
        assert!(!checked.contains(r#"hidden="""#));
        assert!(checked.contains(r#"data-state="checked""#));
    }

    #[test]
    fn item_text_carries_state_and_children() {
        let html = render(&item_text(
            false,
            &CheckboxGroupProps::default(),
            vec![],
            vec![text("Red")],
        ));
        assert!(html.contains(r#"data-state="unchecked""#));
        assert!(html.contains("Red"));
    }

    #[test]
    fn data_state_open_closed_vocabulary_never_appears() {
        // MultiSelect::item_data_state ("open"/"closed") ではなく
        // checked_data_state ("checked"/"unchecked") を使うことの回帰固定
        // （モジュール doc「data-state 語彙」節参照）。
        let html = render(&item(
            true,
            &CheckboxGroupProps::default(),
            "red",
            vec![],
            vec![],
        ));
        assert!(!html.contains("\"open\""));
        assert!(!html.contains("\"closed\""));
    }

    // --- イシュー #1603: 参考サイト突合契約 ---

    #[test]
    fn reference_anatomy_part_names_match_reference() {
        // 6 パーツ全てが data-scope="checkbox-group" と期待 data-part を
        // 持つ（ark-ui Checkbox.Group / Radix Themes CheckboxGroup との
        // anatomy 突合）。
        let props = CheckboxGroupProps::default();
        let checks: &[(&str, &str)] = &[
            ("root", "root"),
            ("label", "label"),
            ("item", "item"),
            ("item-control", "item-control"),
            ("item-indicator", "item-indicator"),
            ("item-text", "item-text"),
        ];
        let html_root = render(&root(&props, None, None, vec![], vec![]));
        let html_label = render(&label(None, vec![], vec![]));
        let html_item = render(&item(false, &props, "red", vec![], vec![]));
        let html_item_control = render(&item_control(false, &props, vec![], vec![]));
        let html_item_indicator = render(&item_indicator(false, &props, vec![], vec![]));
        let html_item_text = render(&item_text(false, &props, vec![], vec![]));
        let htmls = [
            html_root,
            html_label,
            html_item,
            html_item_control,
            html_item_indicator,
            html_item_text,
        ];
        for ((_, expected_part), html) in checks.iter().zip(htmls.iter()) {
            assert!(html.contains(r#"data-scope="checkbox-group""#));
            assert!(html.contains(&format!(r#"data-part="{expected_part}""#)));
        }
    }

    #[test]
    fn data_state_vocabulary_is_two_valued_on_every_item_part() {
        let props = CheckboxGroupProps::default();
        for html in [
            render(&item(true, &props, "red", vec![], vec![])),
            render(&item_control(true, &props, vec![], vec![])),
            render(&item_indicator(true, &props, vec![], vec![])),
            render(&item_text(true, &props, vec![], vec![])),
        ] {
            assert!(html.contains(r#"data-state="checked""#));
            assert!(!html.contains("\"open\""));
            assert!(!html.contains("\"closed\""));
        }
    }

    #[test]
    fn props_flags_are_data_attrs_on_root_and_every_item_part() {
        // イシュー #1603 D1: disabled/readonly/invalid が root と item 系
        // 4 パーツへ一律出力される（false のときは出ない）。
        let all_true = CheckboxGroupProps {
            disabled: true,
            readonly: true,
            invalid: true,
        };
        let all_false = CheckboxGroupProps::default();

        let with_flags = [
            render(&root(&all_true, None, None, vec![], vec![])),
            render(&item(true, &all_true, "red", vec![], vec![])),
            render(&item_control(true, &all_true, vec![], vec![])),
            render(&item_indicator(true, &all_true, vec![], vec![])),
            render(&item_text(true, &all_true, vec![], vec![])),
        ];
        for html in &with_flags {
            assert!(html.contains(r#"data-disabled="""#));
            assert!(html.contains(r#"data-readonly="""#));
            assert!(html.contains(r#"data-invalid="""#));
        }

        let without_flags = [
            render(&root(&all_false, None, None, vec![], vec![])),
            render(&item(true, &all_false, "red", vec![], vec![])),
            render(&item_control(true, &all_false, vec![], vec![])),
            render(&item_indicator(true, &all_false, vec![], vec![])),
            render(&item_text(true, &all_false, vec![], vec![])),
        ];
        for html in &without_flags {
            assert!(!html.contains("data-disabled"));
            assert!(!html.contains("data-readonly"));
            assert!(!html.contains("data-invalid"));
        }
    }

    #[test]
    fn no_part_outputs_pointer_or_focus_interaction_attrs() {
        // ark-ui の data-hover/data-active/data-focus は DOM ローカルな pointer/focus 状態で
        // SSR 静的出力の関心外（`docs/policy/intentional-non-adoption.md` §3.25 規則 2）。
        // data-focus-visible は wasm-full の写像が供給するため headless 側には出さない。
        let props = CheckboxGroupProps {
            disabled: true,
            readonly: true,
            invalid: true,
        };
        let html = render(&root(
            &props,
            Some(Orientation::Horizontal),
            Some("group-label"),
            vec![],
            vec![
                label(Some("group-label"), vec![], vec![text("Colors")]),
                item(
                    true,
                    &props,
                    "red",
                    vec![],
                    vec![
                        item_control(
                            true,
                            &props,
                            vec![],
                            vec![item_indicator(true, &props, vec![], vec![])],
                        ),
                        item_text(true, &props, vec![], vec![text("Red")]),
                    ],
                ),
            ],
        ));
        assert!(!html.contains("data-hover"));
        assert!(!html.contains("data-active"));
        assert!(!html.contains("data-focus="));
        assert!(!html.contains("data-motion"));
    }

    #[test]
    fn root_has_group_role_without_aria_orientation() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            Some(Orientation::Horizontal),
            None,
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"role="group""#));
        assert!(html.contains(r#"data-orientation="horizontal""#));
        assert!(!html.contains("aria-orientation"));
    }

    #[test]
    fn item_control_has_no_checkbox_role_or_aria_checked() {
        let html = render(&item_control(
            true,
            &CheckboxGroupProps::default(),
            vec![],
            vec![],
        ));
        assert!(!html.contains(r#"role="checkbox""#));
        assert!(!html.contains("aria-checked"));
    }

    #[test]
    fn item_indicator_hidden_only_when_unchecked() {
        let props = CheckboxGroupProps::default();
        assert!(render(&item_indicator(false, &props, vec![], vec![])).contains(r#"hidden="""#));
        assert!(!render(&item_indicator(true, &props, vec![], vec![])).contains(r#"hidden="""#));
    }

    #[test]
    fn item_hidden_input_propagates_group_invalid_and_readonly() {
        // イシュー #1603 D3: root の invalid/readonly が item_hidden_input
        // のネイティブ <input> へ OR 伝播する（aria-invalid/data-readonly）。
        let g = CheckboxGroup::default().with_props(CheckboxGroupProps {
            disabled: false,
            readonly: true,
            invalid: true,
        });
        let html = render(&g.item_hidden_input(
            "red",
            CheckboxProps {
                checked: CheckedState::Unchecked,
                disabled: false,
                invalid: false,
                required: false,
                readonly: false,
            },
            "colors",
            vec![],
        ));
        assert!(html.contains(r#"aria-invalid="true""#));
        assert!(html.contains("data-invalid"));
        assert!(html.contains("data-readonly"));
    }

    // --- Anatomy::part fail-closed 回帰（呼び出し側の data-scope/data-part 偽装除去） ---

    #[test]
    fn caller_attrs_cannot_override_anatomy_scope_and_part() {
        let html = render(&item(
            true,
            &CheckboxGroupProps::default(),
            "red",
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="checkbox-group""#));
        assert!(html.contains(r#"data-part="item""#));
        assert!(!html.contains("attacker"));
    }

    // --- root > label + item(item_control + item_indicator + item_text + checkbox::hidden_input) の組み立て ---

    #[test]
    fn full_assembly_with_checkbox_hidden_input_reused() {
        let props = CheckboxGroupProps::default();
        let node = root(
            &props,
            None,
            Some("group-label"),
            vec![],
            vec![
                label(Some("group-label"), vec![], vec![text("Colors")]),
                item(
                    true,
                    &props,
                    "red",
                    vec![],
                    vec![
                        hidden_input(
                            &CheckboxProps {
                                checked: CheckedState::Checked,
                                disabled: false,
                                invalid: false,
                                required: false,
                                readonly: false,
                            },
                            "colors",
                            "red",
                            vec![],
                        ),
                        item_control(
                            true,
                            &props,
                            vec![],
                            vec![item_indicator(true, &props, vec![], vec![])],
                        ),
                        item_text(true, &props, vec![], vec![text("Red")]),
                    ],
                ),
            ],
        );
        let html = render(&node);
        assert!(html.contains(r#"data-scope="checkbox-group" data-part="root""#));
        assert!(html.contains(r#"role="group""#));
        assert!(html.contains(r#"aria-labelledby="group-label""#));
        assert!(html.contains(r#"data-scope="checkbox""#));
        assert!(html.contains(r#"type="checkbox""#));
        assert!(html.contains(r#"name="colors""#));
        assert!(html.contains(r#"value="red""#));
        assert!(html.contains(r#"checked=""#));
    }

    // --- CheckboxGroup: dispatch 統合（multi モード、select/deselect/toggle を受理） ---

    #[test]
    fn checkbox_group_default_is_all_unchecked() {
        let g = CheckboxGroup::default();
        assert_eq!(g.selected(), &[] as &[String]);
        assert!(!g.is_checked("red"));
    }

    #[test]
    fn checkbox_group_dispatch_select_and_deselect_allows_multiple() {
        let mut g = CheckboxGroup::default();
        assert!(dispatch(&mut g, "select", "red"));
        assert!(dispatch(&mut g, "select", "blue"));
        assert!(g.is_checked("red"));
        assert!(g.is_checked("blue"));

        assert!(dispatch(&mut g, "deselect", "red"));
        assert!(!g.is_checked("red"));
        assert!(g.is_checked("blue"));
    }

    #[test]
    fn checkbox_group_dispatch_toggle_flips_state() {
        let mut g = CheckboxGroup::default();
        assert!(dispatch(&mut g, "toggle", "red"));
        assert!(g.is_checked("red"));

        assert!(dispatch(&mut g, "toggle", "red"));
        assert!(!g.is_checked("red"));
    }

    #[test]
    fn checkbox_group_dispatch_ignores_unknown_action() {
        let mut g = CheckboxGroup::default();
        dispatch(&mut g, "select", "red");

        assert!(!dispatch(&mut g, "no_such_action", "red"));
        assert!(g.is_checked("red"));
    }

    // --- CheckboxGroup: 利便メソッド経由の描画が状態機械と一致 ---

    #[test]
    fn checkbox_group_convenience_methods_reflect_state() {
        let mut g = CheckboxGroup::default();
        dispatch(&mut g, "select", "red");

        let item_red = render(&g.item("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(item_red.contains(r#"data-state="checked""#));

        let item_blue = render(&g.item("blue", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(item_blue.contains(r#"data-state="unchecked""#));

        let indicator_red =
            render(&g.item_indicator("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(!indicator_red.contains(r#"hidden="""#));

        let indicator_blue =
            render(&g.item_indicator("blue", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(indicator_blue.contains(r#"hidden="""#));
    }

    // --- CheckboxGroup: root disabled の伝播（イシュー #1741） ---

    #[test]
    fn checkbox_group_root_disabled_false_by_default() {
        let g = CheckboxGroup::default();
        assert!(!g.is_disabled());
        let html = render(&root(&g.props(), None, None, vec![], vec![]));
        assert!(!html.contains("data-disabled"));
    }

    #[test]
    fn checkbox_group_set_disabled_reflects_in_root() {
        let mut g = CheckboxGroup::default();
        g.set_disabled(true);
        assert!(g.is_disabled());
        let html = render(&root(&g.props(), None, None, vec![], vec![]));
        assert!(html.contains(r#"data-disabled="""#));
    }

    #[test]
    fn checkbox_group_with_disabled_is_builder_equivalent_to_set_disabled() {
        let mut a = CheckboxGroup::default();
        a.set_disabled(true);
        let b = CheckboxGroup::default().with_disabled(true);
        assert_eq!(a, b);
    }

    #[test]
    fn checkbox_group_set_invalid_and_set_readonly_reflect_in_props() {
        // イシュー #1603: disabled 以外のフラグも set_* / props() 経由で
        // 設定・取得できる。
        let mut g = CheckboxGroup::default();
        g.set_invalid(true);
        g.set_readonly(true);
        assert!(g.props().invalid);
        assert!(g.props().readonly);
    }

    #[test]
    fn checkbox_group_with_props_is_builder_equivalent_to_set_props() {
        let mut a = CheckboxGroup::default();
        a.set_props(CheckboxGroupProps {
            disabled: true,
            readonly: true,
            invalid: true,
        });
        let b = CheckboxGroup::default().with_props(CheckboxGroupProps {
            disabled: true,
            readonly: true,
            invalid: true,
        });
        assert_eq!(a, b);
    }

    #[test]
    fn checkbox_group_item_effective_disabled_ors_root_and_item() {
        let mut g = CheckboxGroup::default();
        assert!(!g.item_effective_disabled(false));
        assert!(g.item_effective_disabled(true));
        g.set_disabled(true);
        assert!(g.item_effective_disabled(false));
        assert!(g.item_effective_disabled(true));
    }

    #[test]
    fn checkbox_group_item_effective_props_ors_each_field_independently() {
        // イシュー #1603: root と item のフラグはフィールドごとに独立して
        // OR される（一方だけを true にした root/item の組み合わせで検証）。
        let g = CheckboxGroup::default().with_props(CheckboxGroupProps {
            disabled: true,
            readonly: false,
            invalid: false,
        });
        let effective = g.item_effective_props(CheckboxGroupProps {
            disabled: false,
            readonly: true,
            invalid: false,
        });
        assert!(effective.disabled);
        assert!(effective.readonly);
        assert!(!effective.invalid);
    }

    #[test]
    fn checkbox_group_root_disabled_true_propagates_to_item_convenience_methods() {
        let g = CheckboxGroup::default().with_disabled(true);

        let item = render(&g.item("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(item.contains(r#"data-disabled="""#));

        let control = render(&g.item_control("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(control.contains(r#"data-disabled="""#));

        let indicator =
            render(&g.item_indicator("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(indicator.contains(r#"data-disabled="""#));

        let text = render(&g.item_text("red", CheckboxGroupProps::default(), vec![], vec![]));
        assert!(text.contains(r#"data-disabled="""#));
    }

    #[test]
    fn checkbox_group_root_disabled_false_and_item_false_keeps_prior_output() {
        // root disabled 未設定時（既定値 false）は従来出力と完全一致する
        // 回帰なし不変条件（[`CheckboxGroup`] rustdoc「root props の伝播」
        // 節参照）。
        let mut g = CheckboxGroup::default();
        dispatch(&mut g, "select", "red");

        let item_via_convenience =
            render(&g.item("red", CheckboxGroupProps::default(), vec![], vec![]));
        let item_via_free_fn = render(&item(
            true,
            &CheckboxGroupProps::default(),
            "red",
            vec![],
            vec![],
        ));
        assert_eq!(item_via_convenience, item_via_free_fn);
    }

    #[test]
    fn checkbox_group_item_hidden_input_reflects_root_disabled() {
        use crate::checkbox::CheckboxProps;

        let g = CheckboxGroup::default().with_disabled(true);
        let html = render(&g.item_hidden_input(
            "red",
            CheckboxProps {
                checked: CheckedState::Unchecked,
                disabled: false,
                invalid: false,
                required: false,
                readonly: false,
            },
            "colors",
            vec![],
        ));
        assert!(html.contains("disabled"));
        assert!(html.contains(r#"type="checkbox""#));
    }

    #[test]
    fn checkbox_group_item_hidden_input_item_disabled_true_still_disabled_when_root_false() {
        use crate::checkbox::CheckboxProps;

        let g = CheckboxGroup::default();
        let html = render(&g.item_hidden_input(
            "red",
            CheckboxProps {
                checked: CheckedState::Unchecked,
                disabled: true,
                invalid: false,
                required: false,
                readonly: false,
            },
            "colors",
            vec![],
        ));
        assert!(html.contains("disabled"));
    }

    #[test]
    fn checkbox_group_item_hidden_input_overrides_checked_from_select_state() {
        // 呼び出し側が渡した `props.checked` を無視し、`self.is_checked(value)` から常に
        // 上書きする（[`crate::checkbox::Checkbox::hidden_input`] と同型）。select/toggle 後も
        // ネイティブ `<input>` の `checked` 属性・フォーム送信値が `data-state` と一致する。
        use crate::checkbox::CheckboxProps;

        let mut g = CheckboxGroup::default();
        dispatch(&mut g, "select", "red");

        // 呼び出し側が誤って Unchecked を渡しても、実際の選択状態
        // （Checked）が優先される。
        let checked_html = render(&g.item_hidden_input(
            "red",
            CheckboxProps {
                checked: CheckedState::Unchecked,
                disabled: false,
                invalid: false,
                required: false,
                readonly: false,
            },
            "colors",
            vec![],
        ));
        assert!(checked_html.contains(" checked"));

        // 未選択の項目値は呼び出し側が Checked を渡しても Unchecked へ
        // 上書きされる。
        let unchecked_html = render(&g.item_hidden_input(
            "blue",
            CheckboxProps {
                checked: CheckedState::Checked,
                disabled: false,
                invalid: false,
                required: false,
                readonly: false,
            },
            "colors",
            vec![],
        ));
        assert!(!unchecked_html.contains(" checked"));
    }

    // --- CheckboxGroup: SSR 状態なし初期描画 ---

    #[test]
    fn checkbox_group_default_ssr_view_has_no_hydrate_attr() {
        let rendered = render(&CheckboxGroup::default().view());
        assert!(!rendered.contains("data-hydrate-"));
    }

    #[test]
    fn checkbox_group_view_root_is_element_for_render_for_hydration() {
        // render_for_hydration はルートが Node::Element であることを前提に
        // 属性を合成する（`crates/interactive/src/lib.rs` 参照）。
        let node = CheckboxGroup::default().view();
        assert!(matches!(node, Node::Element { .. }));
    }

    #[test]
    fn checkbox_group_view_never_emits_open_closed_vocabulary() {
        // MultiSelect::view の素の data-state="open"/"closed" ではなく
        // 本モジュールの root（role="group"）を経由することの回帰固定。
        let rendered = render(&CheckboxGroup::default().view());
        assert!(!rendered.contains("data-state"));
        assert!(rendered.contains(r#"role="group""#));
    }

    #[test]
    fn checkbox_group_view_reflects_root_disabled() {
        // Component::view は self.disabled を root へ渡すため、render_for_hydration(&group) 等の
        // 標準描画経路でも data-disabled が出力される。
        let disabled_group = CheckboxGroup::default().with_disabled(true);
        let rendered = render(&disabled_group.view());
        assert!(rendered.contains(r#"data-disabled="""#));

        let enabled_group = CheckboxGroup::default();
        let rendered = render(&enabled_group.view());
        assert!(!rendered.contains("data-disabled"));
    }

    // --- CheckboxGroup: hydration 経路 ---

    #[test]
    fn checkbox_group_hydration_round_trip_checked() {
        let mut g = CheckboxGroup::default();
        dispatch(&mut g, "select", "red");
        dispatch(&mut g, "select", "blue");
        let rendered = render(&render_for_hydration(&g));
        assert!(rendered.contains("data-hydrate-selected="));
        assert!(rendered.contains("red"));

        let restored = CheckboxGroup::from_hydration_attrs(&g.hydration_attrs()).unwrap();
        assert_eq!(restored, g);
    }

    #[test]
    fn checkbox_group_hydration_round_trip_unchecked() {
        let g = CheckboxGroup::default();
        let restored = CheckboxGroup::from_hydration_attrs(&g.hydration_attrs()).unwrap();
        assert_eq!(restored, g);
    }

    #[test]
    fn checkbox_group_hydration_attrs_includes_disabled_field() {
        // hydration_attrs が disabled を状態属性として運ぶ（data-hydrate-disabled）。
        let g = CheckboxGroup::default().with_disabled(true);
        let attrs = g.hydration_attrs();
        assert!(attrs
            .iter()
            .any(|(k, v)| k == "data-hydrate-disabled" && v == "true"));
    }

    #[test]
    fn checkbox_group_hydration_attrs_includes_invalid_and_readonly_fields() {
        // イシュー #1603: hydration_attrs が invalid/readonly も状態属性
        // として運ぶことの直接確認（data-hydrate-invalid/data-hydrate-readonly）。
        let g = CheckboxGroup::default().with_props(CheckboxGroupProps {
            disabled: false,
            readonly: true,
            invalid: true,
        });
        let attrs = g.hydration_attrs();
        assert!(attrs
            .iter()
            .any(|(k, v)| k == "data-hydrate-invalid" && v == "true"));
        assert!(attrs
            .iter()
            .any(|(k, v)| k == "data-hydrate-readonly" && v == "true"));
    }

    #[test]
    fn checkbox_group_hydration_round_trip_preserves_root_disabled_true() {
        // hydration_attrs が disabled を保存し from_hydration_attrs が復元するため、
        // disabled=true な CheckboxGroup は往復後も is_disabled() が true のまま。
        let g = CheckboxGroup::default().with_disabled(true);
        let restored = CheckboxGroup::from_hydration_attrs(&g.hydration_attrs()).unwrap();
        assert!(restored.is_disabled());
        assert_eq!(restored, g);
    }

    #[test]
    fn checkbox_group_hydration_round_trip_preserves_root_disabled_false() {
        let g = CheckboxGroup::default();
        let restored = CheckboxGroup::from_hydration_attrs(&g.hydration_attrs()).unwrap();
        assert!(!restored.is_disabled());
    }

    #[test]
    fn checkbox_group_hydration_round_trip_preserves_invalid_and_readonly_true() {
        // イシュー #1603: invalid/readonly も disabled と同型の往復保証を
        // 持つ（欠落は false、往復後も値が保持される）。
        let g = CheckboxGroup::default().with_props(CheckboxGroupProps {
            disabled: false,
            readonly: true,
            invalid: true,
        });
        let restored = CheckboxGroup::from_hydration_attrs(&g.hydration_attrs()).unwrap();
        assert!(restored.props().readonly);
        assert!(restored.props().invalid);
        assert_eq!(restored, g);
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_missing_disabled_attr_defaults_to_false() {
        // data-hydrate-selected はあるが data-hydrate-disabled/-invalid/-readonly が
        // 欠落した入力は、後方互換のため全て false として復元する
        // （欠落を MissingAttr として拒否すると既存の hydration 入力契約を壊す）。
        use fandhe_frontend_interactive::codec;
        let attrs = vec![(
            "data-hydrate-selected".to_string(),
            codec::encode_list(&Vec::<String>::new()),
        )];
        let restored = CheckboxGroup::from_hydration_attrs(&attrs).unwrap();
        assert!(!restored.is_disabled());
        assert!(!restored.props().invalid);
        assert!(!restored.props().readonly);
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_invalid_disabled_value_rejected_fail_closed() {
        use fandhe_frontend_interactive::codec;
        let attrs = vec![
            (
                "data-hydrate-selected".to_string(),
                codec::encode_list(&Vec::<String>::new()),
            ),
            ("data-hydrate-disabled".to_string(), "yes".to_string()),
        ];
        let err = CheckboxGroup::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_invalid_invalid_value_rejected_fail_closed() {
        // イシュー #1603: data-hydrate-invalid の不正値も fail-closed で
        // 拒否する（disabled と同型の契約）。
        use fandhe_frontend_interactive::codec;
        let attrs = vec![
            (
                "data-hydrate-selected".to_string(),
                codec::encode_list(&Vec::<String>::new()),
            ),
            ("data-hydrate-invalid".to_string(), "yes".to_string()),
        ];
        let err = CheckboxGroup::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_invalid_readonly_value_rejected_fail_closed() {
        // イシュー #1603: data-hydrate-readonly の不正値も fail-closed で
        // 拒否する（disabled と同型の契約）。
        use fandhe_frontend_interactive::codec;
        let attrs = vec![
            (
                "data-hydrate-selected".to_string(),
                codec::encode_list(&Vec::<String>::new()),
            ),
            ("data-hydrate-readonly".to_string(), "yes".to_string()),
        ];
        let err = CheckboxGroup::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_missing_attr_does_not_panic() {
        let err = CheckboxGroup::from_hydration_attrs(&[]).unwrap_err();
        assert_eq!(
            err,
            HydrateError::MissingAttr("data-hydrate-selected".to_string())
        );
    }

    #[test]
    fn checkbox_group_from_hydration_attrs_duplicate_values_rejected_fail_closed() {
        // 改ざん耐性: from_hydration_attrs は重複値を含む入力を panic せず・
        // 黙って dedupe せず拒否する（MultiSelect の既存保証を CheckboxGroup
        // 経由でも固定する）。
        use fandhe_frontend_interactive::codec;
        let bogus = codec::encode_list(&["red".to_string(), "red".to_string()]);
        let attrs = vec![("data-hydrate-selected".to_string(), bogus)];
        let err = CheckboxGroup::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }

    // --- XSS 回帰: value/id/labelled_by/呼び出し側 attrs/children/dispatch payload/hydration にペイロードを渡してもエスケープされる ---

    const ATTR_BREAK_PAYLOAD: &str = "\" onmouseover=\"alert(1)";

    #[test]
    fn root_labelled_by_payload_is_escaped_on_render() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            None,
            Some(ATTR_BREAK_PAYLOAD),
            vec![],
            vec![],
        ));
        assert!(!html.contains("onmouseover=\"alert(1)"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn label_id_payload_is_escaped_on_render() {
        let html = render(&label(Some(ATTR_BREAK_PAYLOAD), vec![], vec![]));
        assert!(!html.contains("onmouseover=\"alert(1)"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn item_value_payload_is_escaped_on_render() {
        let html = render(&item(
            false,
            &CheckboxGroupProps::default(),
            ATTR_BREAK_PAYLOAD,
            vec![],
            vec![],
        ));
        assert!(!html.contains("onmouseover=\"alert(1)"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn caller_attrs_payload_is_escaped_on_render() {
        let html = render(&root(
            &CheckboxGroupProps::default(),
            None,
            None,
            vec![("data-testid", ATTR_BREAK_PAYLOAD)],
            vec![],
        ));
        assert!(!html.contains("onmouseover=\"alert(1)"));
    }

    #[test]
    fn children_text_is_escaped_on_render() {
        let html = render(&item_text(
            false,
            &CheckboxGroupProps::default(),
            vec![],
            vec![text("<script>alert(1)</script>")],
        ));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn checkbox_group_dispatch_select_payload_is_escaped_on_render() {
        let mut g = CheckboxGroup::default();
        let payload = "\"><script>alert(1)</script>";
        assert!(dispatch(&mut g, "select", payload));

        let rendered = render(&render_for_hydration(&g));
        assert!(rendered.contains("data-hydrate-selected="));
        assert!(rendered.contains("&lt;script&gt;"));
        assert!(!rendered.contains("<script>alert(1)</script>"));
        assert!(!rendered.contains(r#""><script"#));
    }

    #[test]
    fn checkbox_group_xss_payload_in_hydration_selected_is_rejected_not_rendered() {
        // 改ざん耐性: from_hydration_attrs は不正な値を panic せず拒否する
        // （MultiSelect の既存保証を CheckboxGroup 経由でも固定する）。
        use fandhe_frontend_interactive::codec;
        let bogus = codec::encode_list(&[
            "<script>alert(1)</script>".to_string(),
            "<script>alert(1)</script>".to_string(),
        ]);
        let attrs = vec![("data-hydrate-selected".to_string(), bogus)];
        let err = CheckboxGroup::from_hydration_attrs(&attrs).unwrap_err();
        assert!(matches!(err, HydrateError::InvalidValue { .. }));
    }
}
