//! Clipboard（値コピー・コピー済み表示）headless コンポーネント。
//!
//! ark-ui / chakra-ui の Clipboard に倣い、Root / Label / Control / Input / Trigger / Indicator /
//! ValueText の 7 パーツと、コピー済みかどうかの 2 値状態機械 [`Clipboard`] を提供する。
//! - 状態は [`crate::state`] の語彙に写像せず存在属性 `data-copied` で表し、`Component`/`Hydrate` を
//!   直接実装する（未知アクション no-op・fail-closed hydration）。
//! - コピー対象の `value` は状態機械に持たせず、呼び出し側が各パーツ関数へ渡す。[`root`] が出力する
//!   `data-value` を wasm-full が読む。コピー後の自動リセット（既定 3000ms）は wasm-full の
//!   `headless_clipboard` の責務で、本モジュールのアクションは `"clipboard:copy"`/`"clipboard:reset"` のみ。
//! - `"clipboard:"` で修飾するのは、`Runtime<C>` が `C` の型に関わらず Clipboard のイベント配線を行うため、
//!   裸の `"reset"` が Avatar・独自 AppState のアクションと衝突するのを避けるため。
//! - ARIA: [`label`] は `for`（`input_id`）で [`input`] と紐付け、[`trigger`] は `copied` で反転する既定
//!   `aria-label`（[`TRIGGER_ARIA_LABEL_IDLE`]/[`TRIGGER_ARIA_LABEL_COPIED`]）を持つ。呼び出し側 `attrs` が
//!   同名属性を指定すれば既定値は出さない。[`input`] は表示専用（`readonly`）。
//!
//! # セキュリティ不変条件
//!
//! 属性名は `&'static str` 固定で動的値は混入せず、動的値（`value`/`attrs`/`children`）は既定エスケープを
//! 必ず経由する（`raw_html()` 不使用）。hydration 属性（`data-hydrate-copied`）は改ざんされうる入力として
//! panic せず `HydrateError` を返す。`value` をログ・エラーへ出力する経路はない。

use crate::anatomy::{anatomy, Anatomy};
use crate::data_attrs::{data_copied, data_readonly, data_state};
use fandhe_frontend_core::Node;
use fandhe_frontend_interactive::{Component, Hydrate, HydrateError, HYDRATE_ATTR_PREFIX};

/// Clipboard の anatomy（`data-scope="clipboard"`）。
const ANATOMY: Anatomy = anatomy("clipboard");

/// [`trigger`] の既定 `aria-label`（未コピー時）。参照実装
/// （ark-ui/Zag.js `clipboard.connect.ts` の既定 `translations.triggerLabel`）
/// に合わせた固定英語リテラル（`.claude/rules/japanese-style.md`
/// のユーザー向け文字列は英語規約）。呼び出し側 `attrs` に独自の
/// `aria-label` があれば出力しない（本モジュール内の非公開ヘルパ
/// `has_caller_attr` 参照）。
pub const TRIGGER_ARIA_LABEL_IDLE: &str = "Copy to clipboard";

/// [`trigger`] の既定 `aria-label`（コピー済み時）。
/// `fandhe-frontend-wasm-full::headless_clipboard` はコピー成功/リセット時に
/// 現在値がこの 2 リテラルのいずれかと一致する場合のみ反転させる
/// （利用者の独自 `aria-label` を壊さない fail-closed 契約、
/// モジュール冒頭「ARIA について」節参照）。
pub const TRIGGER_ARIA_LABEL_COPIED: &str = "Copied to clipboard";

/// 呼び出し側 `attrs` に指定の属性キーが既に含まれるかを判定する
/// （[`crate::number_input`] の同名ヘルパと同型の dedup 判断、
/// fail-closed。重複属性による無効な HTML 出力・後勝ちの非決定的な描画を
/// 防ぐ）。
fn has_caller_attr(attrs: &[(&str, &str)], key: &str) -> bool {
    attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(key))
}

/// [`indicator`] の `data-state` 属性値 "visible"。
const DATA_STATE_VISIBLE: &str = "visible";
/// [`indicator`] の `data-state` 属性値 "hidden"。
const DATA_STATE_HIDDEN: &str = "hidden";

/// `visible`/`hidden` から `data-state` 属性値文字列へ変換する内部ヘルパ
/// （[`crate::avatar`] の同名ヘルパと同型）。
const fn visibility_str(visible: bool) -> &'static str {
    if visible {
        DATA_STATE_VISIBLE
    } else {
        DATA_STATE_HIDDEN
    }
}

/// Root パーツ（`div`）。
///
/// `value`（コピー対象値）を `data-value` としてそのまま出力する
/// （[`crate::select::item`] の `data-value` と同型のパターン、
/// `render()` の既定エスケープを必ず経由する）。クライアント側
/// （`fandhe-frontend-wasm-full`）はこの `data-value` を読み取って
/// `navigator.clipboard.writeText` へ渡す契約（モジュール冒頭「呼び出し
/// 文脈」節参照）。`copied` が `true` のときのみ [`data_copied`] により
/// `data-copied` を付与する。
#[must_use]
pub fn root<'a>(
    value: &'a str,
    copied: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![("data-value", value)];
    merged.extend(data_copied(copied));
    merged.extend(attrs);
    ANATOMY.part("root", "div", merged, children)
}

/// Label パーツ（`label`）。
///
/// `input_id`（[`input`] の `id`）を渡すと `for` で明示的に紐付ける
/// （参照実装 ark-ui/Zag.js の `htmlFor` 相当、イシュー #1631 是正）。
/// `copied` に応じ [`data_copied`] により `data-copied` を付与する。
#[must_use]
pub fn label<'a>(
    copied: bool,
    input_id: Option<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    if let Some(id) = input_id {
        if !has_caller_attr(&attrs, "for") {
            merged.push(("for", id));
        }
    }
    merged.extend(data_copied(copied));
    merged.extend(attrs);
    ANATOMY.part("label", "label", merged, children)
}

/// Control パーツ（`div`）。[`input`]/[`trigger`] を内包するラッパー。
#[must_use]
pub fn control<'a>(copied: bool, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = Vec::new();
    merged.extend(data_copied(copied));
    merged.extend(attrs);
    ANATOMY.part("control", "div", merged, children)
}

/// Input パーツ（`input type="text" readonly`）。
///
/// コピー元テキストの表示専用であり、フォーム送信を目的としない
/// （`name` 属性を持たない）。`value` は既定エスケープを経由した属性値
/// として出力する。
#[must_use]
pub fn input<'a>(value: &'a str, copied: bool, attrs: Vec<(&'a str, &'a str)>) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> =
        vec![("type", "text"), ("readonly", ""), ("value", value)];
    merged.extend(data_readonly(true));
    merged.extend(data_copied(copied));
    merged.extend(attrs);
    ANATOMY.part("input", "input", merged, Vec::new())
}

/// Trigger パーツ（`button type="button"`）。クリックでコピーを実行する
/// 唯一の操作パーツ（クライアント配線層 `fandhe-frontend-wasm-full` の
/// `headless_clipboard`〔イシュー #773 / PR #816〕はこのパーツへの
/// クリックのみを監視する契約）。
#[must_use]
pub fn trigger<'a>(copied: bool, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let mut merged: Vec<(&'a str, &'a str)> = vec![("type", "button")];
    if !has_caller_attr(&attrs, "aria-label") {
        let label = if copied {
            TRIGGER_ARIA_LABEL_COPIED
        } else {
            TRIGGER_ARIA_LABEL_IDLE
        };
        merged.push(("aria-label", label));
    }
    merged.extend(data_copied(copied));
    merged.extend(attrs);
    ANATOMY.part("trigger", "button", merged, children)
}

/// Indicator パーツ（`span`）。
///
/// copied 用/idle 用の 2 変種を SSR で両方描画し、現在状態
/// （`copied`）と不一致の側へ `hidden` を付与する（[`crate::avatar::image`]/
/// [`crate::avatar::fallback`] の可視性切り替えと同型のパターン。
/// `fandhe-frontend-pre-styled-ui` の [`crate::anatomy::Anatomy`] ベースの
/// recipe は同一要素上の属性のみをセレクタにできるため、子孫セレクタを
/// 使わずに済むこの表現を採る）。`is_copied_variant` に `true` を渡すと
/// 「コピー済み」表示用の変種（例: チェックマーク）を、`false` を渡すと
/// 「未コピー」表示用の変種（例: コピーアイコン）を組み立てる。
#[must_use]
pub fn indicator<'a>(
    is_copied_variant: bool,
    copied: bool,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let visible = is_copied_variant == copied;
    // `data-variant`（`"copied"`/`"idle"`、固定リテラル）: 2 変種の indicator
    // が同じ `data-scope`/`data-part` を共有するため、`data-state`
    // （現在の可視性）だけではクライアント側（`fandhe-frontend-wasm-full`）が
    // 「どちらの変種か」を区別できない。コピー成功/リセット時に可視性を
    // 再計算するために必要な変種識別子として付与する（ユーザー入力ではなく
    // 呼び出し側が渡す固定引数由来の値のため、動的値のエスケープ対象では
    // ない）。
    let variant = if is_copied_variant { "copied" } else { "idle" };
    let mut merged: Vec<(&'a str, &'a str)> = vec![
        data_state(visibility_str(visible)),
        ("data-variant", variant),
    ];
    if !visible {
        merged.push(("hidden", ""));
    }
    merged.extend(attrs);
    ANATOMY.part("indicator", "span", merged, children)
}

/// ValueText パーツ（`span`）。コピー対象値をテキストとして表示する
/// 装飾用パーツ（`children` は呼び出し側が組み立てる）。
#[must_use]
pub fn value_text<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("value-text", "span", attrs, children)
}

/// Clipboard のアクション（WASM 境界の文字列 dispatch と
/// [`Clipboard::decode_action`] で接続する）。payload は使用しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardAction {
    /// コピー成功へ遷移する（`navigator.clipboard.writeText` 成功後にのみ
    /// クライアント側から発火する想定、モジュール冒頭「セキュリティ不変
    /// 条件」節参照）。
    Copy,
    /// 未コピー状態へ戻す（タイムアウト経過後にクライアント側から発火する
    /// 想定）。
    Reset,
}

/// Clipboard のコピー済み状態機械。
///
/// `data-copied` と実際のコピー済み状態の整合を型レベルで保証する入口
/// として、各パーツ関数（[`root`]/[`control`]/[`input`]/[`trigger`]/
/// [`indicator`]）へ `self.copied` を注入する利便メソッドを提供する。SSR
/// での自由関数直接利用（本型を経由しない構成）も引き続き可能。`Default`
/// は未コピー（SSR の状態なし初期描画に対応する既定値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Clipboard {
    copied: bool,
}

impl Clipboard {
    /// `data-hydrate-copied` 属性名のフィールド部分
    /// （`docs/api/hydration-state-format.md` の `<field>` 命名規約に従う）。
    pub const FIELD_COPIED: &'static str = "copied";

    /// `data-hydrate-copied` 属性値 "copied"。
    const HYDRATE_VALUE_COPIED: &'static str = "copied";
    /// `data-hydrate-copied` 属性値 "not-copied"。
    const HYDRATE_VALUE_NOT_COPIED: &'static str = "not-copied";

    /// 指定した初期状態で Clipboard を生成する。
    #[must_use]
    pub fn new(copied: bool) -> Self {
        Self { copied }
    }

    /// 現在コピー済みかどうか。
    #[must_use]
    pub fn is_copied(&self) -> bool {
        self.copied
    }

    /// [`root`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn root<'a>(
        &self,
        value: &'a str,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        root(value, self.copied, attrs, children)
    }

    /// [`label`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn label<'a>(
        &self,
        input_id: Option<&'a str>,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        label(self.copied, input_id, attrs, children)
    }

    /// [`control`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn control<'a>(&self, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
        control(self.copied, attrs, children)
    }

    /// [`input`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn input<'a>(&self, value: &'a str, attrs: Vec<(&'a str, &'a str)>) -> Node {
        input(value, self.copied, attrs)
    }

    /// [`trigger`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn trigger<'a>(&self, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
        trigger(self.copied, attrs, children)
    }

    /// [`indicator`] へ現在の状態を注入する利便メソッド。
    #[must_use]
    pub fn indicator<'a>(
        &self,
        is_copied_variant: bool,
        attrs: Vec<(&'a str, &'a str)>,
        children: Vec<Node>,
    ) -> Node {
        indicator(is_copied_variant, self.copied, attrs, children)
    }
}

impl Component for Clipboard {
    type Action = ClipboardAction;

    fn update(&mut self, action: ClipboardAction) {
        self.copied = match action {
            ClipboardAction::Copy => true,
            ClipboardAction::Reset => false,
        };
    }

    /// 共通契約（`data-copied` 整合・hydration ルート）のみを表す最小正準
    /// ビュー（root > trigger、`value` は空文字列・children 空・呼び出し側
    /// attrs なし）。[`crate::switch::Switch::view`]/
    /// [`crate::avatar::Avatar::view`] と同じ位置付けであり、公開 UI
    /// としての利用は想定しない（実際の UI 構築は §パーツ関数群を呼び出し側
    /// が組み合わせる）。
    fn view(&self) -> Node {
        self.root("", Vec::new(), vec![self.trigger(Vec::new(), Vec::new())])
    }

    fn decode_action(name: &str, _payload: &str) -> Option<ClipboardAction> {
        // アクション名は "clipboard:" 名前空間で修飾する（モジュール冒頭
        // 「アクション名を "clipboard:" 名前空間で修飾する理由」節参照。
        // 裸の "copy"/"reset" は Avatar/独自 AppState の既存アクション名と
        // 衝突しうるため使わない）。
        match name {
            "clipboard:copy" => Some(ClipboardAction::Copy),
            "clipboard:reset" => Some(ClipboardAction::Reset),
            _ => None,
        }
    }
}

impl Hydrate for Clipboard {
    fn hydration_attrs(&self) -> Vec<(String, String)> {
        let value = if self.copied {
            Self::HYDRATE_VALUE_COPIED
        } else {
            Self::HYDRATE_VALUE_NOT_COPIED
        };
        vec![(
            format!("{HYDRATE_ATTR_PREFIX}{}", Self::FIELD_COPIED),
            value.to_string(),
        )]
    }

    fn from_hydration_attrs(attrs: &[(String, String)]) -> Result<Self, HydrateError> {
        let attr_name = format!("{HYDRATE_ATTR_PREFIX}{}", Self::FIELD_COPIED);
        let raw = attrs
            .iter()
            .find(|(k, _)| *k == attr_name)
            .map(|(_, v)| v.as_str())
            .ok_or_else(|| HydrateError::MissingAttr(attr_name.clone()))?;
        let copied = match raw {
            Self::HYDRATE_VALUE_COPIED => true,
            Self::HYDRATE_VALUE_NOT_COPIED => false,
            _ => {
                return Err(HydrateError::InvalidValue {
                    attr: attr_name.clone(),
                    reason: "expected \"copied\" or \"not-copied\"".to_string(),
                })
            }
        };
        Ok(Self { copied })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{render, text};
    use fandhe_frontend_interactive::{dispatch, render_for_hydration};

    // --- 各パーツの data-scope/data-part/data-copied/data-value 出力 ---

    #[test]
    fn root_outputs_scope_part_and_data_value() {
        let html = render(&root("https://example.com", false, vec![], vec![]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(html.contains(r#"data-value="https://example.com""#));
        assert!(html.contains("<div"));
        assert!(!html.contains("data-copied"));
    }

    #[test]
    fn root_copied_true_adds_data_copied() {
        let html = render(&root("v", true, vec![], vec![]));
        assert!(html.contains(r#"data-copied="""#));
    }

    #[test]
    fn label_outputs_scope_and_part() {
        let html = render(&label(false, None, vec![], vec![text("Label")]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="label""#));
        assert!(html.contains("<label"));
        assert!(html.contains("Label"));
        assert!(!html.contains(" for="));
        assert!(!html.contains("data-copied"));
    }

    #[test]
    fn label_with_input_id_adds_for() {
        let html = render(&label(false, Some("clipboard-input"), vec![], vec![]));
        assert!(html.contains(r#"for="clipboard-input""#));
    }

    #[test]
    fn label_copied_true_adds_data_copied() {
        let html = render(&label(true, None, vec![], vec![]));
        assert!(html.contains(r#"data-copied="""#));
    }

    #[test]
    fn label_caller_for_overrides_input_id_without_duplication() {
        // 呼び出し側が独自の "for" を attrs に渡した場合、input_id 由来の
        // 既定値と重複させない（イシュー #1631 Review 指摘、trigger の
        // aria-label dedup と同型）。
        let html = render(&label(
            false,
            Some("clipboard-input"),
            vec![("for", "custom-input")],
            vec![],
        ));
        assert_eq!(html.matches(" for=").count(), 1);
        assert!(html.contains(r#"for="custom-input""#));
        assert!(!html.contains(r#"for="clipboard-input""#));
    }

    #[test]
    fn control_outputs_scope_part_and_data_copied_when_true() {
        let html = render(&control(true, vec![], vec![]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="control""#));
        assert!(html.contains(r#"data-copied="""#));
    }

    #[test]
    fn control_not_copied_omits_data_copied() {
        let html = render(&control(false, vec![], vec![]));
        assert!(!html.contains("data-copied"));
    }

    #[test]
    fn input_has_type_text_readonly_and_value() {
        let html = render(&input("secret-value", false, vec![]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="input""#));
        assert!(html.contains(r#"type="text""#));
        assert!(html.contains(r#"readonly="""#));
        assert!(html.contains(r#"data-readonly="""#));
        assert!(html.contains(r#"value="secret-value""#));
        assert!(!html.contains("data-copied"));
    }

    #[test]
    fn input_copied_true_adds_data_copied() {
        let html = render(&input("v", true, vec![]));
        assert!(html.contains(r#"data-copied="""#));
    }

    #[test]
    fn trigger_has_type_button_and_data_copied_when_true() {
        let html = render(&trigger(true, vec![], vec![text("Copy")]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="trigger""#));
        assert!(html.contains(r#"type="button""#));
        assert!(html.contains(r#"data-copied="""#));
        assert!(html.contains("Copy"));
    }

    #[test]
    fn trigger_not_copied_omits_data_copied() {
        let html = render(&trigger(false, vec![], vec![]));
        assert!(!html.contains("data-copied"));
    }

    #[test]
    fn trigger_default_aria_label_reflects_copied_state() {
        let idle_html = render(&trigger(false, vec![], vec![]));
        assert!(idle_html.contains(r#"aria-label="Copy to clipboard""#));

        let copied_html = render(&trigger(true, vec![], vec![]));
        assert!(copied_html.contains(r#"aria-label="Copied to clipboard""#));
    }

    #[test]
    fn trigger_caller_aria_label_overrides_default_without_duplication() {
        let html = render(&trigger(false, vec![("aria-label", "Copy URL")], vec![]));
        assert!(html.contains(r#"aria-label="Copy URL""#));
        assert!(!html.contains("Copy to clipboard"));
        // 属性は 1 個だけであること（既定値との重複出力がないこと）を
        // 出現回数で確認する。
        assert_eq!(html.matches("aria-label=").count(), 1);
    }

    #[test]
    fn value_text_outputs_scope_and_part() {
        let html = render(&value_text(vec![], vec![text("https://example.com")]));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="value-text""#));
        assert!(html.contains("https://example.com"));
    }

    // --- Indicator の可視性切り替え ---

    #[test]
    fn indicator_copied_variant_visible_when_copied() {
        let html = render(&indicator(true, true, vec![], vec![]));
        assert!(html.contains(r#"data-state="visible""#));
        assert!(html.contains(r#"data-variant="copied""#));
        assert!(!html.contains("hidden"));
    }

    #[test]
    fn indicator_copied_variant_hidden_when_not_copied() {
        let html = render(&indicator(true, false, vec![], vec![]));
        assert!(html.contains(r#"data-state="hidden""#));
        assert!(html.contains(r#"data-variant="copied""#));
        assert!(html.contains(r#"hidden="""#));
    }

    #[test]
    fn indicator_idle_variant_visible_when_not_copied() {
        let html = render(&indicator(false, false, vec![], vec![]));
        assert!(html.contains(r#"data-state="visible""#));
        assert!(html.contains(r#"data-variant="idle""#));
        assert!(!html.contains("hidden"));
    }

    #[test]
    fn indicator_idle_variant_hidden_when_copied() {
        let html = render(&indicator(false, true, vec![], vec![]));
        assert!(html.contains(r#"data-state="hidden""#));
        assert!(html.contains(r#"data-variant="idle""#));
        assert!(html.contains(r#"hidden="""#));
    }

    // --- XSS 回帰: data-value/input value のエスケープ ---

    #[test]
    fn root_data_value_attribute_breakout_payload_is_escaped() {
        const PAYLOAD: &str = "\" onmouseover=\"alert(1)";
        let html = render(&root(PAYLOAD, false, vec![], vec![]));
        assert!(!html.contains("onmouseover=\"alert(1)"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn input_value_attribute_breakout_payload_is_escaped() {
        const PAYLOAD: &str = "\" onmouseover=\"alert(1)";
        let html = render(&input(PAYLOAD, false, vec![]));
        assert!(!html.contains("onmouseover=\"alert(1)"));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn value_text_children_are_escaped_on_render() {
        let html = render(&value_text(vec![], vec![text("<script>alert(1)</script>")]));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;"));
    }

    // --- 状態機械: dispatch・decode_action ---

    #[test]
    fn default_clipboard_is_not_copied() {
        let c = Clipboard::default();
        assert!(!c.is_copied());
    }

    #[test]
    fn decode_action_accepts_copy_and_reset_and_rejects_unknown() {
        assert!(<Clipboard as Component>::decode_action("clipboard:copy", "").is_some());
        assert!(<Clipboard as Component>::decode_action("clipboard:reset", "").is_some());
        assert!(<Clipboard as Component>::decode_action("no_such_action", "").is_none());
    }

    /// 裸の `"copy"`/`"reset"` は Avatar/独自 AppState の既存アクション名と
    /// 衝突しうるため受理しない回帰テスト（`"clipboard:"` 修飾の理由はモジュール doc 参照）。
    #[test]
    fn decode_action_rejects_unnamespaced_copy_and_reset() {
        assert!(<Clipboard as Component>::decode_action("copy", "").is_none());
        assert!(<Clipboard as Component>::decode_action("reset", "").is_none());
    }

    #[test]
    fn copy_action_sets_copied_true_and_reset_sets_false() {
        let mut c = Clipboard::default();
        assert!(dispatch(&mut c, "clipboard:copy", ""));
        assert!(c.is_copied());
        assert!(dispatch(&mut c, "clipboard:reset", ""));
        assert!(!c.is_copied());
    }

    #[test]
    fn unknown_dispatch_action_is_no_op() {
        let mut c = Clipboard::default();
        assert!(!dispatch(&mut c, "no_such_action", ""));
        assert!(!c.is_copied());
    }

    // --- SSR view: hydrate 属性を出力しない ---

    #[test]
    fn ssr_default_view_has_no_hydrate_attrs() {
        let html = render(&Clipboard::default().view());
        assert!(!html.contains("data-hydrate"));
    }

    // --- Hydrate: 正常・異常系 ---

    #[test]
    fn ssr_and_hydration_round_trip() {
        let mut c = Clipboard::default();
        assert!(dispatch(&mut c, "clipboard:copy", ""));

        let hydrate_html = render(&render_for_hydration(&c));
        assert!(hydrate_html.contains(r#"data-hydrate-copied="copied""#));

        let restored = Clipboard::from_hydration_attrs(&c.hydration_attrs()).unwrap();
        assert_eq!(restored, c);
    }

    #[test]
    fn hydration_missing_attr_is_error() {
        let result = Clipboard::from_hydration_attrs(&[]);
        assert!(matches!(result, Err(HydrateError::MissingAttr(_))));
    }

    #[test]
    fn hydration_invalid_value_is_error_not_panic() {
        let attrs = vec![("data-hydrate-copied".to_string(), "maybe".to_string())];
        let result = Clipboard::from_hydration_attrs(&attrs);
        assert!(matches!(result, Err(HydrateError::InvalidValue { .. })));
    }

    // --- fail-closed: 呼び出し側の data-scope/data-part 偽装は無視される ---

    #[test]
    fn caller_data_scope_and_part_spoofing_is_dropped() {
        let html = render(&root(
            "v",
            false,
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="clipboard""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(!html.contains("attacker"));
    }
}
