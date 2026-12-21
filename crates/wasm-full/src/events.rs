//! イベント委譲によるクリック/入力処理。
//!
//! `fandhe-frontend-wasm-full` は REQ-11（WASM 完全方式）の既定実装であり、クライアントの
//! イベント処理・DOM 更新を JS グルーへ漏らさず safe Rust の範囲に閉じ込める
//! ことが目的である。本モジュールはその「イベント処理」区画を担当し、
//! DOM 更新とは責務を分離する。`mount()`/`hydrate()` の既定実装化は
//! `wasm-full/src/lib.rs` の `OwnedRuntime` が `wire_events` を呼び出す形で統合する
//! （本モジュール自体は `OwnedRuntime` に依存しない）。
//!
//! # 設計（PoC-5 `wasm-runtime-split/wasm-full/src/lib.rs` の一般化）
//!
//! - ルート要素へ `click` / `input` / `change` / `compositionend` リスナーを
//!   **マウント時に 1 回だけ**委譲登録する（`wire_events`）。再描画で子要素が
//!   入れ替わってもルートのリスナーは保持されるため、再描画のたびにリスナーを
//!   張り直す必要がない。
//! - リスナー登録は [`wasm_bindgen::closure::Closure::forget`] を click / input /
//!   change / compositionend の 4 回に限定する。`forget` は safe API であり
//!   `unsafe` ブロックを要しないが、登録回数を定数個に抑えることで無制限リーク
//!   （メモリ枯渇 DoS）を構造的に回避する（A04: 安全でない設計への対策）。
//! - 属性からのアクション判定ロジック（[`action_from_click`] / [`action_from_input`]）
//!   は web-sys に依存しない純粋関数として切り出し、native の `cargo test` で
//!   検証できるようにする（配線層のみ `#[cfg(target_arch = "wasm32")]` でゲート
//!   し、native ビルドへ web-sys 依存を混入させない）。
//!
//! # 他クレート・他モジュールとの契約
//!
//! - [`ActionRef`] の `action` / `payload` は `fandhe_frontend_interactive::dispatch` の
//!   `name` / `payload` 引数仕様と一致する（`data-action` / `data-payload` 属性、
//!   `interactive/src/lib.rs` の `render_with_root_attrs` が出力する DOM 契約）。
//! - `wire_events` は状態更新（`dispatch`）・再描画（DOM 更新）を
//!   直接呼ばず、すべて `on_action` コールバックへ委譲する。これにより本モジュールは
//!   `fandhe-frontend-interactive` の具象状態にも DOM 更新実装にも結合しない。
//! - 再描画出力は呼び出し側が `fandhe_frontend_core::render()`（既定エスケープ）を
//!   経由させる前提であり、本モジュールは HTML 文字列を一切組み立てない
//!   （REQ-1 不変条件、`.claude/rules/coding-rust.md`）。
//!
//! # keydown 属性契約
//!
//! `data-action-keydown`（action 名）・`data-keys`（対象キー）・
//! `data-keydown-prevent-default`・`data-keydown-ignore-repeat`（いずれも opt-in）の
//! 解釈、キー絞り込み、IME 変換中の除外、 payload（`data-payload` 優先、
//! 無ければキーの正規トークン）は web-sys 非依存の純粋関数
//! （[`action_from_keydown`] ほか）として本モジュールに置く。
//! リスナー登録・祖先探索・`preventDefault()` の実呼び出し・部品専用配線との
//! 優先順位・feature は配線層（`wiring::wire_keydown`）で扱う。

/// クリック/入力イベントから判定した「dispatch すべきアクション」への参照。
///
/// `action` は `data-action` 属性値、`payload` は `data-payload`（クリック時）
/// または入力値そのもの（input 時）に対応する。`fandhe_frontend_interactive::dispatch`
/// （`interactive/src/lib.rs`）の `(name, payload)` 引数へそのまま渡せる形。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionRef {
    /// `data-action` 属性値（`fandhe_frontend_interactive::Component::decode_action` の `name`）。
    pub action: String,
    /// dispatch へ渡す payload（`fandhe_frontend_interactive::Component::decode_action` の `payload`）。
    pub payload: String,
}

/// イベントターゲット（祖先方向の探索結果を含む）の属性読み取り抽象。
///
/// `web_sys::Element` とテストダブルの双方が実装できるようにし、
/// [`action_from_click`] を native の `cargo test` で検証可能にする。
pub trait AttrSource {
    /// 指定名の属性値を読む。属性が存在しなければ `None`。
    fn attr(&self, name: &str) -> Option<String>;
}

/// click イベントのターゲット属性から dispatch すべきアクションを判定する。
///
/// `data-action` 属性が無ければフレームワーク管轄外のクリックとして `None`
/// を返す（安全側 no-op）。`data-payload` が無い場合は空文字列を payload
/// とする（`fandhe_frontend_interactive::Component::decode_action` 側が未知/不正な
/// payload を no-op として扱う契約に委ねる、不変条件 4）。
///
/// 配線層（`wire_events`）は `target.closest("[data-action]")`
/// （`web_sys::Element::closest`）で得た祖先要素を `target` として渡す想定
/// であり、本関数自体は「渡された 1 要素の属性を読む」責務のみを持つ
/// （祖先探索は DOM API 依存のため配線層の責務とし、ここでは扱わない）。
pub fn action_from_click<T: AttrSource>(target: &T) -> Option<ActionRef> {
    let action = target.attr("data-action")?;
    let payload = target.attr("data-payload").unwrap_or_default();
    Some(ActionRef { action, payload })
}

/// input イベントから draft 更新アクションを判定する。
///
/// 対象は `id="draft-input"` の入力欄のみ（`interactive/src/lib.rs` の
/// `render_with_root_attrs` が出力するフォーム入力欄の id 契約に合わせる）。
/// 他 id の input イベントはフレームワーク管轄外として `None` を返す。
///
/// input イベント後の更新は束縛点更新（`set_text_content`/`set_attribute`、
/// 変更フィールド数に比例する冪等な最小更新）で行うため、フォーカス・
/// キャレット破壊を避けるための再描画スキップは持たない
/// （`docs/design/dom-binding-update-design.md` #345 実装確定節 §6.1）。
/// キャレット位置の保持は `wasm-client::binding_dom` の value プロパティ
/// 等値ガード（現在値と等しければ `set_value` を呼ばない）が担う。
///
/// # レガシー経路
///
/// `id` ハードコードは PoC-5 由来のデモ専用経路であり、`<select>`/`<textarea>`
/// への一般化ができない・利用者アプリが `draft-input` という id を偶然
/// 共有しない限り再利用できないという課題がある。新規アプリは
/// [`ACTION_INPUT_ATTR`]（`data-action-input` 属性契約）を使う
/// [`action_from_form_control`] を使用すべきであり、本関数は既存の
/// `interactive::AppState` デモ・ブラウザテスト・
/// `docs/api/interactive-api.md` の id 契約との後方互換のためにのみ残す
/// （`wiring::wire_events` が `data-action-input` 属性がない場合のみ本関数へ
/// フォールバックする）。
pub fn action_from_input(id: &str, value: &str) -> Option<ActionRef> {
    if id != "draft-input" {
        return None;
    }
    Some(ActionRef {
        action: "set_draft".to_string(),
        payload: value.to_string(),
    })
}

/// input イベント配線で `data-action-input` 属性値をアクション名として使う
/// ことを示す属性契約。
///
/// [`action_from_input`]（`id="draft-input"` ハードコード）の一般化。値
/// フォーム要素（`<input>`/`<textarea>`/`<select>`）に `data-action-input`
/// を付けるだけで input イベントを dispatch へ配線できる。
pub const ACTION_INPUT_ATTR: &str = "data-action-input";

/// change イベント配線で `data-action-change` 属性値をアクション名として
/// 使うことを示す属性契約。
///
/// `<select>`/`<input type="checkbox">`/`<input type="radio">`/`<input
/// type="date">` 等、input イベントではなく change イベントで確定する
/// フォーム要素を dispatch へ配線するための契約。
pub const ACTION_CHANGE_ATTR: &str = "data-action-change";

/// フォーム要素（`input`/`change` の対象）から `attr` 属性値をアクション名、
/// `value` を payload として [`ActionRef`] を組み立てる純粋関数。
///
/// `attr` は [`ACTION_INPUT_ATTR`] または [`ACTION_CHANGE_ATTR`] を渡す想定。
/// 属性が付いていない要素（フレームワーク管轄外の input/change）は `None`
/// を返す（安全側 no-op、[`action_from_click`] と同じ方針）。`value` の
/// 抽出（`checked`/`value` のどちらを使うか）は配線層
/// （`wiring::extract_form_value`）の責務であり、本関数は文字列化済みの
/// `value` を受け取るだけの薄いロジックに留める。
pub fn action_from_form_control<T: AttrSource>(
    target: &T,
    attr: &str,
    value: &str,
) -> Option<ActionRef> {
    let action = target.attr(attr)?;
    Some(ActionRef {
        action,
        payload: value.to_string(),
    })
}

/// クリック伝播境界における要素の分類。`crates/wasm-full/src/keynav.rs` の
/// RadioGroup readonly クリック抑止・本モジュールの `wiring::wire_events`
/// `data-action` 解決の双方から共有する純粋ロジック。web-sys 非依存のため
/// native `cargo test` で検証できる（配線層のみが `web_sys::Element` から
/// この型を組み立てる）。
///
/// # 背景（HTML の label activation behavior）
///
/// HTML 仕様の `<label>` activation behavior は、click イベントの
/// `target` が「interactive content」
/// （<https://html.spec.whatwg.org/multipage/dom.html#interactive-content>
/// の一覧: `a[href]`/`audio[controls]`/`button`/`details`/`embed`/
/// `iframe`/`img[usemap]`/`input`〔`type=hidden` を除く〕/`label`/
/// `object[usemap]`/`select`/`summary`/`textarea`/`video[controls]`）の
/// ときは発火しない
/// （<https://html.spec.whatwg.org/multipage/forms.html#the-label-element>
/// の `run pre-click activation steps` は non-interactive-content 判定を
/// 前提とする）。一方、ARIA ロールや `tabindex`・`contenteditable` の
/// 付与は HTML 仕様上のこの判定に一切影響しない（ブラウザは role 属性を
/// 見て activation behavior の可否を変えない）ため、これらの「独自
/// ウィジェット」を click target にしても label の activation behavior
/// 自体は止まらず、呼び出し側が明示的に `preventDefault` する必要がある。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractiveBoundaryClass {
    /// (A) HTML interactive content。label の activation behavior
    /// 自体が発火しないため、呼び出し側は `preventDefault`/
    /// `stop_propagation` のいずれも行わず、ネイティブ動作・子要素の
    /// イベントハンドラを一切妨げてはならない（この分類を
    /// スキップして一律に抑止すると、`<a href>` のようなネイティブ要素の
    /// クリックまで祖先パーツの選択操作として抑止してしまう）。
    Html,
    /// (B) ARIA ロール（`ARIA_INTERACTIVE_ROLES`）・`tabindex`・
    /// `[contenteditable]`（`"false"` を除く）を持つ要素とその子孫
    /// （別コンポーネントの独自ウィジェット境界）。HTML 上は非
    /// interactive content のため label の activation behavior 自体は
    /// 止まらず、呼び出し側が `preventDefault` で明示的に阻止する必要が
    /// ある。ただし要素自身のイベントハンドラへイベントを届ける必要が
    /// あるため `stop_propagation` は行ってはならない（capture フェーズで
    /// `stop_propagation` すると、 `role="checkbox"` 等の子要素自身の click
    /// ハンドラへイベントが到達できなくなる）。**`data-scope` が異なる
    /// ことだけを理由には境界としない**（装飾用の
    /// 別 scope 子孫、例えば `pre-styled-ui::button::close_button` 内の
    /// `data-scope="icon"` の `<svg>` は対話ロール・`tabindex`・
    /// `contenteditable` のいずれも持たないため `Ordinary` のまま）。
    Aria,
    /// (C) 上記以外（パーツ自身・装飾用の子孫・対話性を持たない別
    /// `data-scope` の子孫等）。選択操作・`data-action` 解決の一部として
    /// 扱ってよく、呼び出し側は `preventDefault`/`stop_propagation` の
    /// 双方で抑止してよい。
    Ordinary,
}

/// HTML 仕様上 label の activation behavior を止める「interactive
/// content」（<https://html.spec.whatwg.org/multipage/dom.html#interactive-content>）
/// のうち、属性条件なしで常に該当するタグ名（小文字比較）。
///
/// `a`（`has_href` 条件）・`input`（`type=hidden` 除外）・`audio`/`video`
/// （`controls` 条件）・`img`/`object`（`usemap` 条件）は別途
/// [`classify_interactive_boundary`] 内で個別に判定する。
/// `label` は「別コンポーネントの `<label>`」を Html 境界として扱うための
/// 追加（radio-group の `item` 自身が `<label>` として実装されるため、
/// 呼び出し側は item 自身・item 内の自パーツを本関数へ渡す前に除外する
/// 契約を維持する。除外しないと `item` 自身が毎回 Html 境界化し、
/// readonly クリック抑止の [`FullSuppression`](
/// crate::keynav::RadioGroupReadonlyClickOutcome::FullSuppression) 経路が
/// 消えてしまう）。
const HTML_UNCONDITIONAL_INTERACTIVE_TAGS: &[&str] = &[
    "button", "select", "textarea", "summary", "details", "label", "embed", "iframe",
];

/// ARIA ロールのうち、独自の対話ウィジェットとして扱うロール一覧。
/// `button`/`link` は native HTML 要素ではなく ARIA ロールとしての付与
/// （`role="button"`/`role="link"`）を想定しており、HTML interactive
/// content の判定（[`HTML_UNCONDITIONAL_INTERACTIVE_TAGS`] 等）とは独立に
/// 扱う（`role="button"`/`role="link"` は native
/// `<button>`/`<a href>` と異なり label activation behavior を止める
/// HTML 仕様上の根拠が無いため、`preventDefault` を要する (B) 分類に置く）。
const ARIA_INTERACTIVE_ROLES: &[&str] = &[
    "button",
    "link",
    "checkbox",
    "switch",
    "radio",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "tab",
    "slider",
    "spinbutton",
    "textbox",
    "searchbox",
    "combobox",
    "listbox",
    "treeitem",
];

/// WAI-ARIA のロール解決規則
/// (<https://www.w3.org/TR/wai-aria-1.2/#host_general_role>) における
/// 「認識できる非 abstract ロール」のうち、[`ARIA_INTERACTIVE_ROLES`] に
/// 含まれない代表的な非対話ロール一覧。`role` 属性はスペース区切りの
/// フォールバック候補列であり、UA は左から順に「認識できる」トークンを
/// 探し、そのトークンだけで対話性を確定する（未知トークンは読み飛ばして
/// 次の候補を見る）。本一覧に載っているトークンで確定した場合は
/// 「認識できたが非対話」を意味し、それ以降の候補は見ない
/// （例: `role="presentation button"` は `presentation` で確定し
/// `button` は見ない。網羅は必須ではないが、少なくとも UI コンポーネント
/// 層が実際に使う `presentation`/`none` 等の主要な非対話ロールは含める）。
const ARIA_KNOWN_NON_INTERACTIVE_ROLES: &[&str] = &[
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "blockquote",
    "caption",
    "cell",
    "columnheader",
    "complementary",
    "contentinfo",
    "definition",
    "dialog",
    "directory",
    "document",
    "feed",
    "figure",
    "form",
    "generic",
    "grid",
    "group",
    "heading",
    "img",
    "list",
    "listitem",
    "log",
    "main",
    "marquee",
    "math",
    "meter",
    "navigation",
    "none",
    "note",
    "paragraph",
    "presentation",
    "progressbar",
    "radiogroup",
    "region",
    "row",
    "rowgroup",
    "rowheader",
    "scrollbar",
    "search",
    "separator",
    "status",
    "table",
    "tabpanel",
    "term",
    "timer",
    "toolbar",
    "tooltip",
    "tree",
    "treegrid",
];

/// `role` 属性値を WAI-ARIA のロール解決規則
/// (<https://www.w3.org/TR/wai-aria-1.2/#host_general_role>) に従って
/// 解決する。複数ロールのフォールバック列（`role="switch checkbox"`）・
/// 大文字小文字混在（`role="Button"`）・前後の空白（`role=" button "`）を
/// 解釈できるよう、`role` 属性値全体を単一トークンとしては扱わない。
///
/// ASCII 空白区切りでトークン化し、各トークンを ASCII 小文字化した上で
/// 左から順に走査する。最初に [`ARIA_INTERACTIVE_ROLES`] に一致した
/// トークンがあれば `Some(true)`、[`ARIA_KNOWN_NON_INTERACTIVE_ROLES`] に
/// 一致したトークンがあれば `Some(false)` を返す。いずれのトークンも
/// 認識できなければ `None`（呼び出し側は `role` 自体が無いのと同様に
/// 扱う）。
fn resolve_role_interactive(role: &str) -> Option<bool> {
    for token in role.split_ascii_whitespace() {
        let lower = token.to_ascii_lowercase();
        if ARIA_INTERACTIVE_ROLES.contains(&lower.as_str()) {
            return Some(true);
        }
        if ARIA_KNOWN_NON_INTERACTIVE_ROLES.contains(&lower.as_str()) {
            return Some(false);
        }
    }
    None
}

/// [`classify_interactive_boundary`] への入力を束ねる構造体。wasm32 側の配線層
/// （`events::wiring`/`keynav::wiring`）が `web_sys::Element` から属性を
/// 一度だけ抽出して組み立て、native の `cargo test` からは手組みの値で
/// 直接構築できる（web-sys 非依存を維持するための橋渡し）。
///
/// フィールドの多くは `Option<&str>` だが、`has_*`/`is_*` 系は真偽値の
/// 属性有無（例: `controls`/`usemap`/`tabindex` は値を問わない属性の
/// 存在自体が意味を持つブーリアン属性）。
#[derive(Debug, Clone, Copy, Default)]
pub struct BoundaryProbe<'a> {
    /// 対象要素のタグ名（大文字小文字は問わない）。
    pub tag: &'a str,
    /// `<a>` が `href` 属性を持つか（`href` の無い `<a>` は interactive
    /// content ではない）。
    pub has_href: bool,
    /// `<audio>`/`<video>` が `controls` 属性を持つか（ブーリアン属性、
    /// 存在自体が interactive content の条件）。
    pub has_controls: bool,
    /// `<img>`/`<object>` が `usemap` 属性を持つか。
    pub has_usemap: bool,
    /// `<input>` の `type` 属性値（無ければ既定の `text` 相当として
    /// 対話性ありと扱う）。`type="hidden"`（大文字小文字を問わない）は
    /// interactive content ではない。
    pub input_type: Option<&'a str>,
    /// `role` 属性値（無ければ `None`）。空白区切りの複数トークンを
    /// 許容し、`resolve_role_interactive` で解決する。
    pub role: Option<&'a str>,
    /// `tabindex` 属性の有無（値は問わない。値の妥当性検証は呼び出し側の
    /// 関心事ではない）。
    pub has_tabindex_attr: bool,
    /// `contenteditable` 属性値（無ければ `None`）。`"false"`（大文字
    /// 小文字を問わない）は「編集不可」を意味し無指定と同義に扱う
    /// （HTML 仕様の contenteditable 属性値契約）。
    pub contenteditable: Option<&'a str>,
    /// 対象要素の `data-scope` 属性値（無ければ `None`）。
    pub element_scope: Option<&'a str>,
    /// 保持者（`closest("[data-action]")` 等で解決した基準要素）の
    /// `data-scope` 属性値（無ければ `None`）。
    ///
    /// **`element_scope`/`holder_scope` は単独では境界条件にならない**
    /// （別 `data-scope`
    /// であること自体を無条件に境界とすると、`pre-styled-ui::
    /// button::close_button` 内の装飾用アイコン（`data-scope="icon"` の
    /// `<svg>`）のような、対話性を持たない装飾パーツまで境界化して
    /// しまい `data-action` の dispatch を止めてしまう）。現状この 2
    /// フィールドは分類結果を左右しないが、将来「同一 scope 内のみ通過を
    /// 許す」等の scope 依存判定を追加する余地を残すため
    /// （`classify_interactive_boundary` 1 箇所に判定を集約する設計）
    /// ごと維持する。
    pub holder_scope: Option<&'a str>,
}

impl<'a> BoundaryProbe<'a> {
    /// `tag` のみを指定し、他は「対話性の手がかりなし」で初期化する
    /// テスト・単純呼び出し向けの入口。
    #[must_use]
    pub fn new(tag: &'a str) -> Self {
        Self {
            tag,
            ..Default::default()
        }
    }

    /// `has_href` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn href(mut self, has_href: bool) -> Self {
        self.has_href = has_href;
        self
    }

    /// `has_controls` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn controls(mut self, has_controls: bool) -> Self {
        self.has_controls = has_controls;
        self
    }

    /// `has_usemap` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn usemap(mut self, has_usemap: bool) -> Self {
        self.has_usemap = has_usemap;
        self
    }

    /// `input_type` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn input_type(mut self, input_type: &'a str) -> Self {
        self.input_type = Some(input_type);
        self
    }

    /// `role` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn role(mut self, role: &'a str) -> Self {
        self.role = Some(role);
        self
    }

    /// `has_tabindex_attr` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn tabindex(mut self, has_tabindex_attr: bool) -> Self {
        self.has_tabindex_attr = has_tabindex_attr;
        self
    }

    /// `contenteditable` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn contenteditable(mut self, contenteditable: &'a str) -> Self {
        self.contenteditable = Some(contenteditable);
        self
    }

    /// `element_scope` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn element_scope(mut self, element_scope: &'a str) -> Self {
        self.element_scope = Some(element_scope);
        self
    }

    /// `holder_scope` を設定する（ビルダー、テスト向け）。
    #[must_use]
    pub fn holder_scope(mut self, holder_scope: &'a str) -> Self {
        self.holder_scope = Some(holder_scope);
        self
    }
}

/// [`InteractiveBoundaryClass`] を判定する純粋関数。
///
/// 引数は [`BoundaryProbe`] を参照。呼び出し側（wasm32 配線層）は
/// `web_sys::Element` から一度だけ属性を抽出して [`BoundaryProbe`] を
/// 組み立てる契約。native の `cargo test` からは手組みの値で直接検証
/// できる（web-sys 非依存を維持する設計、`crates/wasm-full/src/
/// keynav.rs::radio_group_readonly_click_outcome` の doc 参照）。
#[must_use]
pub fn classify_interactive_boundary(probe: &BoundaryProbe<'_>) -> InteractiveBoundaryClass {
    let tag_lower = probe.tag.to_ascii_lowercase();
    let is_html_interactive = match tag_lower.as_str() {
        "a" => probe.has_href,
        "input" => !probe
            .input_type
            .is_some_and(|t| t.eq_ignore_ascii_case("hidden")),
        "audio" | "video" => probe.has_controls,
        "img" | "object" => probe.has_usemap,
        other => HTML_UNCONDITIONAL_INTERACTIVE_TAGS.contains(&other),
    };
    if is_html_interactive {
        return InteractiveBoundaryClass::Html;
    }
    if probe
        .role
        .is_some_and(|r| resolve_role_interactive(r) == Some(true))
    {
        return InteractiveBoundaryClass::Aria;
    }
    if probe.has_tabindex_attr {
        return InteractiveBoundaryClass::Aria;
    }
    if probe
        .contenteditable
        .is_some_and(|v| !v.eq_ignore_ascii_case("false"))
    {
        return InteractiveBoundaryClass::Aria;
    }
    InteractiveBoundaryClass::Ordinary
}

/// readonly が「値を変更する操作」を抑止する対象パーツの allowlist
/// （`(data-scope, data-part)` の組）。
///
/// `wiring::holder_instance_is_readonly` は `data-readonly` を持つ祖先の
/// 有無だけで dispatch 抑止を決めると、readonly を「値変更操作の抑止」
/// ではなく「そのインスタンス配下の全 `data-action` クリックの抑止」へ
/// 拡大解釈してしまう。これは `crates/headless-ui/src/password_input.rs`
/// の `visibility_trigger`（`data-readonly` を出力するが、表示切替は値を
/// 変更しないため readonly でも操作可能という既存の公開契約、同モジュール
/// rustdoc 281〜289 行・432〜433 行参照）を壊し得る。本 allowlist は
/// `holder`（`closest("[data-action]")` の解決結果）自身の
/// `(data-scope, data-part)` がここに列挙された「値を変更する操作パーツ」
/// である場合に限り、readonly 抑止の対象とすることを明示する契約である。
///
/// 新たに readonly 対応するコンポーネントを配線する場合は、値を変更する
/// 操作パーツ（例: 選択・入力確定操作）だけをここへ追加登録する。表示
/// 切替・独立した子操作（例: ヘルプボタン）などの値を変更しない操作は
/// 含めない。
pub const READONLY_VALUE_CHANGING_PARTS: &[(&str, &str)] = &[
    ("radio-group", "item"),
    ("radio-group", "item-hidden-input"),
    ("radio-group", "item-control"),
];

/// `(scope, part)` が [`READONLY_VALUE_CHANGING_PARTS`] allowlist に
/// 含まれるかどうかを判定する純粋関数（native の `cargo test` で検証
/// 可能にするため `wiring` の外に置く）。
#[must_use]
pub fn is_readonly_value_changing_part(scope: &str, part: &str) -> bool {
    READONLY_VALUE_CHANGING_PARTS.contains(&(scope, part))
}
// ---------------------------------------------------------------------
// 汎用 keydown 属性契約。純粋ロジック層のみ。
// ---------------------------------------------------------------------

/// keydown 配線で action 名として読む属性（`data-action-keydown`）。
///
/// アプリ固有のキー操作（処理中の Esc で停止する等）を `Component` の action へ
/// 宣言的に渡す口。値が空文字列の場合は誤発火を避けるため不正値として扱う
/// （[`action_from_click`] が空文字列の `data-action` を受け付けるのとは異なる）。
pub const ACTION_KEYDOWN_ATTR: &str = "data-action-keydown";

/// 対象キーの絞り込み属性（`data-keys`）。
///
/// 値は ASCII 空白区切りのトークン列で、各トークンは `[修飾キー+]*キー名`
/// （WAI-ARIA `aria-keyshortcuts` の書式に寄せる）。必須であり、無ければ
/// action にしない（全キー対象のワイルドカードは提供しない）。文法は [`parse_keys`] を参照。
pub const KEYS_ATTR: &str = "data-keys";

/// `preventDefault()` の opt-in 属性（`data-keydown-prevent-default`）。
///
/// 値が空文字列または `"true"` のときだけ有効（[`prevent_default_from_attr`]）。
/// 適用対象は照合に成功した keydown のみ。実際の呼び出しは配線層が担う。
pub const KEYDOWN_PREVENT_DEFAULT_ATTR: &str = "data-keydown-prevent-default";

/// 自動リピート抑止の opt-in 属性（`data-keydown-ignore-repeat`）。
///
/// 値が空文字列または `"true"` のときだけ有効（[`ignore_repeat_from_attr`]）。
/// 押しっぱなしで発生する `KeyboardEvent.repeat == true` の 2 回目以降の keydown だけを
/// dispatch の対象から外し、最初の keydown は常に通す。抑止中も `data-keydown-prevent-default` の
/// opt-in があれば `preventDefault()` は維持する（既定動作の漏れを防ぐため。抑止するのは dispatch のみ）。
pub const KEYDOWN_IGNORE_REPEAT_ATTR: &str = "data-keydown-ignore-repeat";

/// `data-keys` 全体の最大バイト長。属性値の処理コストを一定以内に抑える（DoS 対策）。
pub const MAX_KEYS_ATTR_LEN: usize = 512;
/// `data-keys` のトークン数の上限。
pub const MAX_KEY_TOKENS: usize = 16;
/// 1 トークン内のキー名（修飾キーを除く）の最大バイト長。
pub const MAX_KEY_NAME_LEN: usize = 64;

/// 修飾キーの押下状態。`keynav::Modifiers` とは別型である。
///
/// `keynav::Modifiers` は Shift を持たず「修飾キー付きなら無視する」という部品操作向けの
/// 方針だが、本型は Shift も含め 4 つすべてを **完全一致** で照合するため意図的に分けている。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    /// Control キー。
    pub ctrl: bool,
    /// Alt キー。
    pub alt: bool,
    /// Shift キー。
    pub shift: bool,
    /// Meta キー。
    pub meta: bool,
}

/// keydown イベントから配線層が取り出す、照合に必要な値一式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeydownInput<'a> {
    /// `KeyboardEvent.key`。
    pub key: &'a str,
    /// 修飾キーの押下状態。
    pub modifiers: KeyModifiers,
    /// `KeyboardEvent.isComposing`。
    pub is_composing: bool,
    /// `KeyboardEvent.keyCode`（IME 変換中は 229）。
    pub key_code: u32,
    /// `KeyboardEvent.repeat`（押しっぱなしによる自動リピートか）。
    pub repeat: bool,
}

/// `data-keys` の 1 トークンを解釈した結果（実キー値 + 修飾キー集合）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyShortcut {
    key: String,
    modifiers: KeyModifiers,
}

impl KeyShortcut {
    /// 照合に使う `KeyboardEvent.key` 相当の実キー値（`Space` は `" "`、`Plus` は `"+"` に写し済み）。
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// 要求する修飾キー集合（完全一致で照合される）。
    #[must_use]
    pub fn modifiers(&self) -> KeyModifiers {
        self.modifiers
    }
}

/// `data-keys` の不正値の分類。外部へ送る文字列は持たない（情報漏えい回避）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysParseError {
    /// 空、または空白のみ。
    Empty,
    /// 全長が [`MAX_KEYS_ATTR_LEN`] を超過。
    TooLong,
    /// トークン数が [`MAX_KEY_TOKENS`] を超過。
    TooManyTokens,
    /// 空のセグメント（`++`、先頭・末尾の `+`）。
    EmptySegment,
    /// 未知の修飾キー名（`Control`/`Alt`/`Shift`/`Meta` 以外。大文字小文字区別）。
    UnknownModifier,
    /// 同一トークン内で修飾キーが重複。
    DuplicateModifier,
    /// キー名に制御文字を含む、または [`MAX_KEY_NAME_LEN`] を超過。
    InvalidKeyName,
}

/// `data-keys` 属性値を解釈する。1 つでも不正なら全体を `Err` とする（部分採用しない、fail-closed）。
///
/// 文法: ASCII 空白区切りのトークン列。各トークンは `+` 区切りで、最後がキー名、
/// それより前が修飾キー（`Control`/`Alt`/`Shift`/`Meta`、別名なし）。キー名は
/// `KeyboardEvent.key` と完全一致で比べ、大文字小文字は折り畳まない。表記できない
/// 2 キーのみ別名を持つ（`Space` は `" "`、`Plus` は `"+"`）。
///
/// ブラウザは Shift+a を `key == "A"` で報告するため、`Shift+a` は一致せず `Shift+A`
/// と書く必要がある。`?` は `Shift+?` と書く。
///
/// # Errors
///
/// 不正値は [`KeysParseError`] の各分類で返す。
pub fn parse_keys(value: &str) -> Result<Vec<KeyShortcut>, KeysParseError> {
    if value.len() > MAX_KEYS_ATTR_LEN {
        return Err(KeysParseError::TooLong);
    }
    let tokens: Vec<&str> = value.split_ascii_whitespace().collect();
    if tokens.is_empty() {
        return Err(KeysParseError::Empty);
    }
    if tokens.len() > MAX_KEY_TOKENS {
        return Err(KeysParseError::TooManyTokens);
    }
    tokens.into_iter().map(parse_key_token).collect()
}

fn parse_key_token(token: &str) -> Result<KeyShortcut, KeysParseError> {
    let segments: Vec<&str> = token.split('+').collect();
    if segments.iter().any(|s| s.is_empty()) {
        return Err(KeysParseError::EmptySegment);
    }
    let (name, mods) = segments.split_last().ok_or(KeysParseError::EmptySegment)?;
    let mut modifiers = KeyModifiers::default();
    for m in mods {
        let slot = match *m {
            "Control" => &mut modifiers.ctrl,
            "Alt" => &mut modifiers.alt,
            "Shift" => &mut modifiers.shift,
            "Meta" => &mut modifiers.meta,
            _ => return Err(KeysParseError::UnknownModifier),
        };
        if *slot {
            return Err(KeysParseError::DuplicateModifier);
        }
        *slot = true;
    }
    if name.len() > MAX_KEY_NAME_LEN || name.chars().any(char::is_control) {
        return Err(KeysParseError::InvalidKeyName);
    }
    let key = match *name {
        "Space" => " ",
        "Plus" => "+",
        other => other,
    };
    Ok(KeyShortcut {
        key: key.to_string(),
        modifiers,
    })
}

/// IME 変換中の keydown かを判定する。
///
/// `command.rs`・`number_input.rs` の既存の安全網（`isComposing || keyCode == 229`）と
/// 同じ形。変換確定の Enter や Esc で意図しない action を起こさないために使う。
#[must_use]
pub fn is_composing_keydown(is_composing: bool, key_code: u32) -> bool {
    is_composing || key_code == 229
}

/// 押されたキーを `data-keys` と同じ文法の正規トークン文字列にする（payload 用）。
///
/// 対象要素に `data-payload` が無いときの payload フォールバック値。
///
/// 修飾キーは `Control+Alt+Shift+Meta` の固定順、`" "` は `Space`、`"+"` は `Plus`。
/// 照合成功後にだけ作るため、常に文法上妥当な文字列になる。
#[must_use]
pub fn keydown_payload(key: &str, modifiers: KeyModifiers) -> String {
    let mut out = String::new();
    for (on, name) in [
        (modifiers.ctrl, "Control"),
        (modifiers.alt, "Alt"),
        (modifiers.shift, "Shift"),
        (modifiers.meta, "Meta"),
    ] {
        if on {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(match key {
        " " => "Space",
        "+" => "Plus",
        other => other,
    });
    out
}

/// [`KEYDOWN_PREVENT_DEFAULT_ATTR`] の値を解釈する。空文字列または `"true"` のみ `true`。
///
/// 属性なし・それ以外（`"false"` を含む）は `false`（既存の挙動を変えない）。
#[must_use]
pub fn prevent_default_from_attr(value: Option<&str>) -> bool {
    matches!(value, Some("") | Some("true"))
}

/// [`KEYDOWN_IGNORE_REPEAT_ATTR`] の値を解釈する。空文字列または `"true"` のみ `true`。
///
/// 属性なし・それ以外（`"false"` を含む）は `false`（従来どおり抑止しない）。
#[must_use]
pub fn ignore_repeat_from_attr(value: Option<&str>) -> bool {
    matches!(value, Some("") | Some("true"))
}

/// [`action_from_keydown`] の成功結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeydownAction {
    /// dispatch へ渡す action 名と payload（`data-payload`、無ければ押されたキーの正規トークン）。
    pub action_ref: ActionRef,
    /// 配線層が `preventDefault()` を呼ぶべきか。照合成功時にだけ意味を持つ。
    pub prevent_default: bool,
    /// 自動リピートのため dispatch を抑止すべきか（`data-keydown-ignore-repeat` の opt-in かつ
    /// `repeat == true`）。`true` でも `prevent_default` は有効なままで、配線層は
    /// `preventDefault()` を呼んだうえで dispatch だけを見送る。
    pub repeat_suppressed: bool,
}

/// keydown の対象要素の属性から dispatch すべき action を判定する純粋関数。
///
/// 配線層が `closest("[data-action-keydown]")` で見つけた要素を渡す。判定順:
/// IME 変換中は `None` → action 名が無い/空なら `None` → `data-keys` が無い/不正なら
/// `None` → どのトークンにも一致しなければ `None` → 一致で `Some`。修飾キーは完全一致。
/// payload は要素の `data-payload` を優先し、無ければキーの正規トークンとする（click と値をそろえる）。
/// 自動リピートの判定は一致確定後に行い、抑止時も `Some`（`repeat_suppressed == true`）を返す
/// （`preventDefault` を維持するため）。
/// 同一要素上の部品専用配線との優先順位は配線層の責務でありここでは扱わない。
#[must_use]
pub fn action_from_keydown<T: AttrSource>(
    target: &T,
    input: &KeydownInput<'_>,
) -> Option<KeydownAction> {
    if is_composing_keydown(input.is_composing, input.key_code) {
        return None;
    }
    let action = target.attr(ACTION_KEYDOWN_ATTR).filter(|a| !a.is_empty())?;
    let shortcuts = parse_keys(&target.attr(KEYS_ATTR)?).ok()?;
    let matched = shortcuts
        .iter()
        .any(|s| s.key == input.key && s.modifiers == input.modifiers);
    if !matched {
        return None;
    }
    let repeat_suppressed =
        input.repeat && ignore_repeat_from_attr(target.attr(KEYDOWN_IGNORE_REPEAT_ATTR).as_deref());
    Some(KeydownAction {
        repeat_suppressed,
        action_ref: ActionRef {
            action,
            // click 経路（`action_from_click`）と同じ `data-payload` を優先し、属性が無いときだけ
            // キーの正規トークンへフォールバックする（設計記録 §40.6）。
            // 空属性も「属性あり」として空文字列をそのまま使う。
            payload: target
                .attr("data-payload")
                .unwrap_or_else(|| keydown_payload(input.key, input.modifiers)),
        },
        prevent_default: prevent_default_from_attr(
            target.attr(KEYDOWN_PREVENT_DEFAULT_ATTR).as_deref(),
        ),
    })
}

// ---------------------------------------------------------------------
// 配線層: web-sys 依存。wasm32 ターゲットでのみコンパイル対象とし、
// native の `cargo test --workspace` に本層の DOM 依存コードを混入させない。
// ---------------------------------------------------------------------
/// IME 確定（`compositionend`）で dispatch 済みの (対象要素, 現在値, 確定時の値) の 1 ショットガード。
/// `wire_events` の `input` が同一要素・同一値の追加 `input` を捨てるために使う。現在値は他の配線が
/// 値を正規化して書き戻したとき（pin-input の大文字化等）に [`rebase_composed_dispatched_value`] で更新する。
#[cfg(target_arch = "wasm32")]
type ComposedGuardSlot = Option<(web_sys::EventTarget, String, String)>;

/// `wire_events` 1 回の配線ごとが持つガードの共有ハンドル。
#[cfg(target_arch = "wasm32")]
type ComposedGuard = std::rc::Rc<std::cell::RefCell<ComposedGuardSlot>>;

// 配線ごとのガードを全件登録する。ガードは配線単位に独立させ、内外 root に `wire_events` を
// 重ねても、内側が `take()` した後に外側が同じ確定値を再 dispatch しないようにする。
// 登録簿は pin-input 側の値書き戻し（`rebase_composed_dispatched_value`）が全配線のガードへ
// 現在値を反映するために使う。配線はアプリ生存期間に 1 度きりのため登録簿は縮退させない。
#[cfg(target_arch = "wasm32")]
thread_local! {
    static COMPOSED_GUARDS: std::cell::RefCell<Vec<ComposedGuard>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// 配線 1 回分のガードを新規作成して登録簿へ載せる。
#[cfg(target_arch = "wasm32")]
fn new_composed_guard() -> ComposedGuard {
    let guard: ComposedGuard = std::rc::Rc::new(std::cell::RefCell::new(None));
    COMPOSED_GUARDS.with(|g| g.borrow_mut().push(guard.clone()));
    guard
}

#[cfg(target_arch = "wasm32")]
fn take_composed_dispatched(guard: &ComposedGuard) -> Option<(web_sys::EventTarget, String)> {
    guard
        .borrow_mut()
        .take()
        .map(|(t, current, _)| (t, current))
}

#[cfg(target_arch = "wasm32")]
fn set_composed_dispatched(guard: &ComposedGuard, target: web_sys::EventTarget, value: String) {
    *guard.borrow_mut() = Some((target, value.clone(), value));
}

#[cfg(target_arch = "wasm32")]
fn clear_composed_dispatched_if(
    guard: &ComposedGuard,
    target: &web_sys::EventTarget,
    original: &str,
) {
    let mut slot = guard.borrow_mut();
    if slot
        .as_ref()
        .is_some_and(|(t, _, o)| js_sys::Object::is(t, target) && o == original)
    {
        slot.take();
    }
}

/// `target` のガードが残っていれば、比較用の現在値を `new_value`（書き戻し後の DOM 値）へ更新する。
/// 値を正規化して書き戻す配線（pin-input の `AlphanumericUppercase` 等）が、`compositionend` 後の
/// 追加 `input` で同じ確定操作を再 dispatch させないために呼ぶ。全配線のガードが対象。
/// pin-input feature 無効の構成では呼び出し元がないため同 feature でゲートする。
#[cfg(all(target_arch = "wasm32", feature = "pin-input"))]
pub(crate) fn rebase_composed_dispatched_value(target: &web_sys::EventTarget, new_value: &str) {
    COMPOSED_GUARDS.with(|guards| {
        for guard in guards.borrow().iter() {
            if let Some((t, current, _)) = guard.borrow_mut().as_mut() {
                if js_sys::Object::is(t, target) {
                    *current = new_value.to_owned();
                }
            }
        }
    });
}

/// 退場ゴースト（presence が一覧から外した行を退場アニメーションの間だけ戻したもの）の根に
/// 付ける目印。委譲リスナーは target がこの目印の内側なら何も dispatch しない。ゴーストは
/// `id` を残すため、属性を剥がすだけではレガシー経路（`id="draft-input"`）を止められない。
#[cfg(target_arch = "wasm32")]
#[cfg_attr(not(feature = "presence"), allow(dead_code))]
pub(crate) const EXIT_GHOST_ATTR: &str = "data-exit-ghost";

#[cfg(target_arch = "wasm32")]
const EXIT_GHOST_SELECTOR: &str = "[data-exit-ghost]";

#[cfg(target_arch = "wasm32")]
mod wiring {
    use super::{
        action_from_click, action_from_form_control, action_from_input,
        classify_interactive_boundary, is_readonly_value_changing_part, ActionRef, AttrSource,
        BoundaryProbe, InteractiveBoundaryClass, ACTION_CHANGE_ATTR, ACTION_INPUT_ATTR,
        EXIT_GHOST_SELECTOR,
    };
    #[cfg(feature = "action-keydown")]
    use super::{action_from_keydown, KeyModifiers, KeydownInput, ACTION_KEYDOWN_ATTR};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    #[cfg(feature = "action-keydown")]
    use web_sys::KeyboardEvent;
    use web_sys::{
        Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, InputEvent,
    };

    /// `web_sys::Element` を [`AttrSource`] に橋渡しする薄いラッパー。
    ///
    /// 配線層（本モジュール）専用のアダプタであり、純粋ロジック層
    /// （[`action_from_click`]）を web-sys の具象型から独立させたまま保つ。
    struct ElementAttrSource<'a>(&'a Element);

    /// `el` か祖先が退場ゴーストの根なら真（[`super::EXIT_GHOST_ATTR`]）。
    fn in_exit_ghost(el: &Element) -> bool {
        matches!(el.closest(EXIT_GHOST_SELECTOR), Ok(Some(_)))
    }

    impl AttrSource for ElementAttrSource<'_> {
        fn attr(&self, name: &str) -> Option<String> {
            crate::form_safe::get_attribute(self.0, name)
        }
    }

    /// input/change イベントターゲットからフォーム値を文字列として抽出する。
    ///
    /// `HtmlInputElement`（`type="checkbox"`/`type="radio"` は `checked` を
    /// `"true"`/`"false"` に文字列化、それ以外は `value`）→
    /// `HtmlSelectElement`（`value`）→ `HtmlTextAreaElement`（`value`）の順に
    /// キャストを試み、いずれにも該当しない要素（フレームワークが関知しない
    /// カスタム要素等）は `None` を返す（安全側 no-op）。
    fn extract_form_value(target: &web_sys::EventTarget) -> Option<String> {
        if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
            let input_type = input.type_();
            return Some(if input_type == "checkbox" || input_type == "radio" {
                input.checked().to_string()
            } else {
                input.value()
            });
        }
        if let Some(select) = target.dyn_ref::<HtmlSelectElement>() {
            return Some(select.value());
        }
        if let Some(textarea) = target.dyn_ref::<HtmlTextAreaElement>() {
            return Some(textarea.value());
        }
        None
    }

    /// `target`（クリックイベントの解決起点）から `holder`（`closest("[data-action]")`
    /// で解決した要素、`target` 自身を含む）まで祖先方向へ
    /// 辿り、途中に「`holder` の `data-action` とは無関係な独立対話要素」
    /// （[`classify_interactive_boundary`] が `Html`/`Aria` と判定する要素）
    /// が挟まっているかどうかを判定する（`item[data-readonly][data-action="select"]`
    /// 内のリンクをクリックすると、リンク自体は独立要素として readonly 抑止を
    /// すり抜ける一方、`closest("[data-action]")` が親 `item` を拾ってしまい
    /// readonly を確認せず `select` を dispatch するため）。
    ///
    /// `holder` 自身に到達する前に境界要素へ遭遇した場合は `true`
    /// （呼び出し側は dispatch を行わない）。境界に遭遇せず `holder` へ
    /// 到達できた場合は `false`。境界判定は
    /// [`classify_interactive_boundary`] に委譲しており、`data-scope` が
    /// `holder` と異なることだけを理由には境界としない
    /// （`pre-styled-ui::button::close_button` のような `data-action` 付き要素が、
    /// 装飾用の別 `data-scope` 子孫（`data-scope="icon"` の `<svg>` 等）を
    /// 内包していても、その子孫をクリックしたときに dispatch が止まっては
    /// ならない）。
    ///
    /// # 例外: holder 自身が持つ labelable control
    ///
    /// `holder` が `<label>` であり、`el` がその子孫の `input`/`select`/
    /// `textarea`（[`InteractiveBoundaryClass::Html`] に分類される native
    /// フォームコントロール）の場合は境界とみなさない。これらは
    /// `holder`（`<label data-action="select">` 相当）自身が意味的に
    /// 保持する制御であり、キーボード Space 決定等でこの input 自身へ
    /// 合成 click が飛んだ場合に `data-action` の解決を止めてしまうと
    /// 正常な選択操作まで壊れる（`crates/headless-ui/src/radio_group.rs`
    /// の `item` は native `<label>` として実装され、内包する
    /// `item_hidden_input` への操作を label 経由で受ける契約）。
    fn foreign_action_boundary_between(target: &Element, holder: &Element) -> bool {
        let holder_is_label = crate::form_safe::tag_name(holder).eq_ignore_ascii_case("label");
        let holder_scope = crate::form_safe::get_attribute(holder, "data-scope");
        let mut current = Some(target.clone());
        while let Some(el) = current {
            if el == *holder {
                return false;
            }
            let tag_name = crate::form_safe::tag_name(&el);
            let is_holder_own_control = holder_is_label
                && matches!(
                    tag_name.to_ascii_lowercase().as_str(),
                    "input" | "select" | "textarea"
                );
            if !is_holder_own_control {
                let has_href = crate::form_safe::has_attribute(&el, "href");
                let has_controls = crate::form_safe::has_attribute(&el, "controls");
                let has_usemap = crate::form_safe::has_attribute(&el, "usemap");
                let input_type = crate::form_safe::get_attribute(&el, "type");
                let role = crate::form_safe::get_attribute(&el, "role");
                let has_tabindex_attr = crate::form_safe::has_attribute(&el, "tabindex");
                let contenteditable = crate::form_safe::get_attribute(&el, "contenteditable");
                let element_scope = crate::form_safe::get_attribute(&el, "data-scope");
                let probe = BoundaryProbe {
                    tag: &tag_name,
                    has_href,
                    has_controls,
                    has_usemap,
                    input_type: input_type.as_deref(),
                    role: role.as_deref(),
                    has_tabindex_attr,
                    contenteditable: contenteditable.as_deref(),
                    element_scope: element_scope.as_deref(),
                    holder_scope: holder_scope.as_deref(),
                };
                let class = classify_interactive_boundary(&probe);
                if !matches!(class, InteractiveBoundaryClass::Ordinary) {
                    return true;
                }
            }
            current = crate::form_safe::parent_element(&el);
        }
        false
    }

    /// `holder`（`closest("[data-action]")` で解決した要素）自身が
    /// readonly な headless-ui インスタンスの「値を変更する操作パーツ」で
    /// あるかどうかを DOM 上で判定する（[`is_readonly_value_changing_part`]
    /// allowlist ゲートを持つ）。
    ///
    /// `crates/wasm-full/src/headless.rs::instance_is_readonly` と同じ
    /// 判定方針を DOM 直接走査で再現するが、**探索の起点は `holder` 自身に
    /// 限定し、`holder` に `data-scope` が無い場合は祖先を遡って探しに
    /// 行かない**（readonly item 内に独立した `button[data-action="show_help"]`
    /// を置くと、 `closest("[data-action]")` は `button` 自身を `holder` として
    /// 解決する。ここで祖先方向へ `data-scope` を探しに行ってしまうと、無関係の
    /// `button` が祖先 `item` の readonly を継承してしまい、`show_help` の
    /// ような独立した子操作まで抑止してしまう。`button` はそのコンポーネント
    /// 自身の選択操作パーツではないため、readonly 判定の対象外とする）。
    ///
    /// **`holder` 自身の `(data-scope, data-part)` が
    /// [`READONLY_VALUE_CHANGING_PARTS`] allowlist に含まれない場合は、
    /// `data-readonly` の有無にかかわらず一切抑止しない**（`data-readonly` の
    /// 有無だけで判定すると、 readonly を「値変更操作の抑止」ではなく
    /// 「そのインスタンス配下の全 `data-action` クリックの抑止」へ
    /// 拡大解釈してしまい、 `crates/headless-ui/src/password_input.rs` の
    /// `visibility_trigger`（`data-readonly` を出力するが表示切替は値を
    /// 変更しないため readonly でも操作可能という既存の公開契約）を壊し得る。
    /// allowlist ゲートはこのすり替えを構造的に防ぐ）。
    ///
    /// 判定手順:
    /// 1. `holder` 自身に `data-scope`/`data-part` が無い、または
    ///    その組が allowlist に無ければ直ちに `false`（headless-ui の
    ///    anatomy と無関係な独立要素、既存の非 headless-ui アプリの
    ///    `data-action` 経路、または値を変更しない操作パーツ。readonly
    ///    判定の対象外）。
    /// 2. `holder` 自身が `data-readonly` を持てば直ちに `true`。
    /// 3. `holder` を起点に祖先方向へ同じ `data-scope` の要素だけを見ながら
    ///    `data-readonly` の有無を確認し、`data-part="root"` に到達したら
    ///    打ち切る（異なる `data-scope` の要素は無関係な別コンポーネント
    ///    としてスキップして継続し、`root` を越えて別インスタンスの
    ///    readonly が越境伝播しないようにする）。これは `holder` がコンポーネント自身の
    ///    選択操作パーツ（例: `[data-scope="radio-group"][data-part="item"]`）
    ///    である場合に、同一インスタンスの readonly を正しく反映するための
    ///    経路である。
    ///
    /// `click_root` は探索範囲を配線対象の root 内へ限定する（`root` より
    /// 外側の祖先まで走査しない）。
    fn holder_instance_is_readonly(holder: &Element, click_root: &Element) -> bool {
        let Some(scope) = crate::form_safe::get_attribute(holder, "data-scope") else {
            return false;
        };
        let Some(part) = crate::form_safe::get_attribute(holder, "data-part") else {
            return false;
        };
        if !is_readonly_value_changing_part(&scope, &part) {
            return false;
        }
        if crate::form_safe::has_attribute(holder, "data-readonly") {
            return true;
        }

        let mut current = Some(holder.clone());
        while let Some(el) = current {
            if crate::form_safe::get_attribute(&el, "data-scope").as_deref() == Some(scope.as_str())
            {
                if crate::form_safe::has_attribute(&el, "data-readonly") {
                    return true;
                }
                if crate::form_safe::get_attribute(&el, "data-part").as_deref() == Some("root") {
                    break;
                }
            }
            if el == *click_root {
                break;
            }
            current = crate::form_safe::parent_element(&el);
        }
        false
    }

    /// input イベントの `target` が属性契約 [`ACTION_INPUT_ATTR`] を持つ
    /// 祖先要素に一致する場合のみ [`ActionRef`] を組み立てる。一致しない・
    /// `root` の子孫でない・フォーム値が抽出できない
    /// ・属性値が付いていないのいずれかであれば `None`（呼び出し側は
    /// レガシー経路へフォールバックする、`wire_events` doc 参照）。
    ///
    /// `selector`（`"[data-action-input]"`）は [`wire_events`] がマウント時に
    /// 1 回だけ組み立てて渡す（毎イベントで `format!` を呼ぶアロケーションを
    /// 避けるため）。
    fn attribute_input_action(
        root: &Element,
        target: &web_sys::EventTarget,
        selector: &str,
    ) -> Option<ActionRef> {
        let element = target.dyn_ref::<Element>()?;
        let matched = element.closest(selector).ok().flatten()?;
        if !root.contains(Some(&matched)) {
            return None;
        }
        let value = extract_form_value(target)?;
        let source = ElementAttrSource(&matched);
        action_from_form_control(&source, ACTION_INPUT_ATTR, &value)
    }

    /// ルート要素へ `click` / `input` の委譲リスナーをマウント時に 1 回だけ登録する。
    ///
    /// - `click`: `event.target()` から `closest("[data-action]")` で祖先方向に
    ///   `data-action` 属性を持つ要素を探索する（ボタン内の子要素クリックを
    ///   取りこぼさないための対策）。`event.target()` がテキストノード
    ///   （`fandhe_frontend_core::text` が生成するボタン文言等）の場合は `Element` への
    ///   キャストが失敗するため、`Node::parent_element()` で直近の親要素まで
    ///   遡ってから `closest` を呼ぶ（テキストノードクリックの取りこぼし対策）。
    ///   `Element::closest` は呼び出し要素自身
    ///   から祖先方向へ辿るのみで文書全体は走査しないが、`root` より外側の
    ///   祖先に `data-action` 要素があれば理論上そこまで一致し得るため、本関数は
    ///   `contains` で「ヒットした要素が root の子孫（root 自身を含む）であること」
    ///   を確認してから採用する。
    /// - `input`: `event.target()` から `closest("[data-action-input]")`（click と
    ///   同型の祖先探索。値要素自身が属性を持つ通常のケースでは 1 ステップで
    ///   一致する）で属性契約 [`ACTION_INPUT_ATTR`] 一致を試み、
    ///   [`action_from_form_control`] へ渡す。一致しない場合は
    ///   `event.target()` を `HtmlInputElement` へキャストできた場合のみ
    ///   レガシー経路 [`action_from_input`]（`id="draft-input"` ハードコード）
    ///   へフォールバックする（既存デモ・回帰テストの非退行）。
    /// - `change`: `event.target()` から `closest("[data-action-change]")` で
    ///   属性契約 [`ACTION_CHANGE_ATTR`] 一致を試みる（`<select>`/checkbox/
    ///   radio/date 等、input イベントでは確定しないフォーム要素向け）。
    /// - `compositionend`: IME 変換確定時の補完 dispatch（[`dispatch_input_action`]
    ///   doc「IME 確定時の補完 dispatch」節参照）。`input` リスナーは変換中
    ///   （`InputEvent::is_composing()` が真）の "input" を dispatch せず
    ///   延期するが、確定後に必ず新しい "input" が発火するとは限らない
    ///   （Chrome は Enter で変換候補を確定する操作等で、確定直後の
    ///   "input" を発火しないことがある既知挙動）。放置すると確定した
    ///   最終値がアプリへ一切反映されない。`compositionend` は仕様上
    ///   必ず発火するため、ここで確定値を直接 dispatch することで
    ///   取りこぼしを防ぐ。
    ///
    /// アクション判定に成功した場合のみ `on_action` を呼ぶ（状態更新・再描画は
    /// 呼び出し側の責務。本関数は関知しない）。
    ///
    /// `Closure::forget` は click / input / change / compositionend の
    /// 4 回のみに限定する。マウントはアプリ生存期間に 1 度だけの
    /// 前提であり、リーク数は定数個に収まる（`forget` は safe API であり
    /// `unsafe` を要しない）。
    /// `input`/`compositionend` 双方から共有する dispatch 本体。
    ///
    /// # IME 確定時の補完 dispatch
    ///
    /// 変換中（`isComposing`）の "input" を延期する既存の安全網（[`wire_events`]
    /// doc 参照）は、ブラウザが変換確定（`compositionend`）直後に必ず
    /// 新しい "input" を発火するという前提に依存するが、この前提は
    /// 実ブラウザで常に成立するとは限らない（Chrome の一部確定操作で
    /// 確定後の "input" が発火されない既知挙動）。本関数を `input`
    /// クロージャと `compositionend` クロージャの双方から呼ぶことで、
    /// どちらの経路で確定しても取りこぼさない。
    ///
    /// 属性契約 [`ACTION_INPUT_ATTR`] 一致 → レガシー経路
    /// （`id="draft-input"`）の順に試み、dispatch した場合のみ使用した
    /// 値を `Some` で返す（呼び出し側が「実際に dispatch したか」を
    /// 判定できるようにする。二重 dispatch 回避に使う、[`wire_events`]
    /// 内クロージャ doc 参照）。
    fn dispatch_input_action(
        input_root: &Element,
        input_selector: &str,
        target: &web_sys::EventTarget,
        on_action_input: &std::rc::Rc<std::cell::RefCell<impl FnMut(ActionRef) + 'static>>,
    ) -> Option<String> {
        if target.dyn_ref::<Element>().is_some_and(in_exit_ghost) {
            return None;
        }
        if let Some(action_ref) = attribute_input_action(input_root, target, input_selector) {
            let value = action_ref.payload.clone();
            (on_action_input.borrow_mut())(action_ref);
            return Some(value);
        }
        let input = target.dyn_ref::<HtmlInputElement>()?;
        let value = input.value();
        let action_ref = action_from_input(&input.id(), &value)?;
        (on_action_input.borrow_mut())(action_ref);
        Some(value)
    }

    pub fn wire_events(
        root: Element,
        on_action: impl FnMut(ActionRef) + 'static,
    ) -> Result<(), JsValue> {
        let click_root = root.clone();
        let on_action_click = std::rc::Rc::new(std::cell::RefCell::new(on_action));
        let on_action_input = on_action_click.clone();
        let on_action_change = on_action_click.clone();
        let on_action_compositionend = on_action_click.clone();
        let input_root = root.clone();
        let change_root = root.clone();
        let compositionend_root = root.clone();
        // `closest` へ渡すセレクタ文字列はマウント時に 1 回だけ組み立てる
        // （毎イベントで `format!` を呼ぶアロケーションを避けるため）。
        let input_selector = format!("[{ACTION_INPUT_ATTR}]");
        let compositionend_selector = input_selector.clone();
        let input_guard = super::new_composed_guard();
        let compositionend_guard = input_guard.clone();
        // IME 確定（`compositionend`）で dispatch 済みの (対象 input 要素,
        // 値) の組。直後にブラウザが
        // 追加で "input" を発火する場合（Safari/Firefox 等）に、同一入力欄
        // への同一値の再 dispatch（二重 dispatch）を防ぐための 1 ショット
        // ガード。`root` 全体で共有されるため、値だけで一致判定すると
        // 「入力欄 A で確定した値と同じ文字列を、別の入力欄 B へ貼り付けた」
        // ケースで B の正当な "input" まで誤って抑制してしまう。
        // 対象要素（`EventTarget`）を値と併せて
        // 保持し、`input` 側では `js_sys::Object::is`（参照同一性、
        // `Object.is` 相当）で対象要素が一致する場合に限りスキップする。
        // `compositionend` 側で `Some((要素, 値))` を書き込み、`input` 側で
        // 読み取り次第 `take()` して消費する（次の関係ない input まで
        // 誤ってスキップし続けない）。
        // ガードは配線ごとに持ち、登録簿（`super::COMPOSED_GUARDS`）へも載せる。他の配線
        // （pin-input 等）が値を正規化して書き戻したときに `rebase_composed_dispatched_value`
        // で現在値を更新し、追加 `input` を二重 dispatch しないようにするため。
        let change_selector = format!("[{ACTION_CHANGE_ATTR}]");

        let click_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            let Some(target) = event.target() else {
                return;
            };
            // `event.target()` はクリックされた最も深いノードを指し、テキスト
            // ノード（`fandhe_frontend_core::text` が生成する `data-action` ボタン内の文言
            // 等）であることがある。テキストノードは `Element` ではないため
            // `dyn_ref::<Element>()` は `None` を返すが、これは「フレームワーク
            // 管轄外のクリック」ではなく「祖先探索の起点を要素まで遡る必要が
            // ある」ケースである。`Node::parent_element()` で直近の親要素へ
            // 遡ってから `closest` を呼ぶことで、テキストノードクリックでも
            // `data-action` 祖先探索を取りこぼさないようにする。
            let target_element: Element = match target.dyn_ref::<Element>() {
                Some(element) => element.clone(),
                None => {
                    let Some(node) = target.dyn_ref::<web_sys::Node>() else {
                        return;
                    };
                    let Some(parent) = node.parent_element() else {
                        return;
                    };
                    parent
                }
            };
            if in_exit_ghost(&target_element) {
                return;
            }
            // data-action を持つ祖先要素を探索する。探索失敗（None）・
            // クエリ不正（Err）はいずれもフレームワーク管轄外のクリックとして
            // 無視する（安全側 no-op）。
            let Ok(Some(matched)) = target_element.closest("[data-action]") else {
                return;
            };
            // click_root の子孫でない要素（closest が別ツリーへ抜けた場合）は
            // 採用しない。`contains` は自分自身も含むため matched == root の
            // ケースも許容する。
            if !click_root.contains(Some(&matched)) {
                return;
            }
            // `target_element` から
            // `matched`（`data-action` 解決結果）までの間に独立対話要素の
            // 境界があれば、その境界より外側の `data-action` は解決しない
            // （[`foreign_action_boundary_between`] doc 参照）。
            if foreign_action_boundary_between(&target_element, &matched) {
                return;
            }
            // 解決した `matched` が readonly な headless-ui パーツの
            // インスタンス内にある場合は dispatch しない
            // （[`holder_instance_is_readonly`] doc 参照）。
            if holder_instance_is_readonly(&matched, &click_root) {
                return;
            }
            let source = ElementAttrSource(&matched);
            if let Some(action_ref) = action_from_click(&source) {
                (on_action_click.borrow_mut())(action_ref);
            }
        });
        root.add_event_listener_with_callback("click", click_closure.as_ref().unchecked_ref())?;
        click_closure.forget();

        let input_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            // IME 変換中は dispatch を延期する。本リスナーは `root` へ登録された唯一の "input"
            // ハンドラであり、`data-action-input` を持つ input
            // （`crate::command::wiring::handle_input` 等、下流の各配線が
            // 個別に IME 判定を行う消費者）に対しても、その消費者側の
            // ハンドラより**先に**この dispatch が走る。ここで
            // `on_action` を呼ぶと状態更新・再描画（要素の差し替え
            // 含む）が起き、変換中の input 要素ごと再描画で差し替わって
            // IME 入力が中断され得る。下流ハンドラが独自に `is_composing`
            // を確認していても、この dispatch 自体を止めなければ手遅れ
            // （`crate::command` モジュール冒頭 doc「セキュリティ不変
            // 条件」節、`command::wiring::handle_input` の同型ガードと
            // 対）。変換確定（compositionend）時の確定値反映は下記
            // `compositionend_closure` が別途担う（ブラウザが確定後に必ず
            // 追加の "input" を発火するとは限らないため、この no-op のみに
            // 依存しない）。
            if event
                .dyn_ref::<InputEvent>()
                .is_some_and(InputEvent::is_composing)
            {
                return;
            }
            let Some(target) = event.target() else {
                return;
            };
            // 二重 dispatch 回避:
            // 直前の `compositionend` で既に確定値を dispatch 済みの場合、
            // ブラウザがその直後に追加で発火する非 composing な "input"
            // （**同一入力欄**かつ現在値が確定値と同一）はスキップする。
            // 対象入力欄が異なる場合（別の入力欄への貼り付け等）や値が
            // 異なる場合（そのまま入力が続いた等）は通常どおり dispatch
            // する。1 ショットのみ有効（`take()` で消費、次の無関係な
            // input まで誤ってスキップし続けない）。
            if let Some((dispatched_target, dispatched_value)) =
                super::take_composed_dispatched(&input_guard)
            {
                let same_target = js_sys::Object::is(&dispatched_target, &target);
                if same_target
                    && extract_form_value(&target).as_deref() == Some(dispatched_value.as_str())
                {
                    return;
                }
            }
            dispatch_input_action(&input_root, &input_selector, &target, &on_action_input);
        });
        root.add_event_listener_with_callback("input", input_closure.as_ref().unchecked_ref())?;
        input_closure.forget();

        let compositionend_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            // IME 確定時の補完 dispatch（[`dispatch_input_action`] doc「IME 確定時の補完
            // dispatch」節参照）。`compositionend` は `isComposing` 判定を
            // 要さず常に「変換確定済み」を意味するため、そのまま
            // `dispatch_input_action` を呼んでよい。
            let Some(target) = event.target() else {
                return;
            };
            if let Some(value) = dispatch_input_action(
                &compositionend_root,
                &compositionend_selector,
                &target,
                &on_action_compositionend,
            ) {
                // 直後にブラウザが追加で "input" を発火する場合の二重
                // dispatch を防ぐガードへ記録する（対象要素も併せて記録、
                // `input_closure` 側で消費、上記コメント参照）。
                super::set_composed_dispatched(
                    &compositionend_guard,
                    target.clone(),
                    value.clone(),
                );
                // ガードを直後の 1 マクロタスクに限定する。対応する追加 "input" が
                // 発火しない場合、このガードが `take()` されずに無期限へ
                // 残留し、無関係な後続の同一入力欄・同一値の独立した
                // 入力（貼り付け等）まで誤って二重 dispatch 抑止してしまう
                // （`composed_dispatched_value` doc 参照）。`set_timeout`
                // の 0ms 遅延で「同じ確定操作に対しブラウザが同一マクロ
                // タスク内で発火させる追加 "input"」だけを救い、それ以降の
                // ユーザー操作（必ず新しいマクロタスクで発生する）には
                // 影響しないようにする。
                if let Some(window) = web_sys::window() {
                    let expected_target = target.clone();
                    let expected_value = value;
                    let reset_guard = compositionend_guard.clone();
                    let reset = Closure::once_into_js(move || {
                        super::clear_composed_dispatched_if(
                            &reset_guard,
                            &expected_target,
                            &expected_value,
                        );
                    });
                    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                        reset.unchecked_ref(),
                        0,
                    );
                }
            }
        });
        root.add_event_listener_with_callback(
            "compositionend",
            compositionend_closure.as_ref().unchecked_ref(),
        )?;
        compositionend_closure.forget();

        let change_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            let Some(target) = event.target() else {
                return;
            };
            let Some(element) = target.dyn_ref::<Element>() else {
                return;
            };
            if in_exit_ghost(element) {
                return;
            }
            let Ok(Some(matched)) = element.closest(&change_selector) else {
                return;
            };
            if !change_root.contains(Some(&matched)) {
                return;
            }
            let Some(value) = extract_form_value(&target) else {
                return;
            };
            let source = ElementAttrSource(&matched);
            if let Some(action_ref) = action_from_form_control(&source, ACTION_CHANGE_ATTR, &value)
            {
                (on_action_change.borrow_mut())(action_ref);
            }
        });
        root.add_event_listener_with_callback("change", change_closure.as_ref().unchecked_ref())?;
        change_closure.forget();

        Ok(())
    }

    /// 汎用 keydown 配線。root に keydown の委譲リスナーを 1 つだけ登録する。
    ///
    /// `OwnedRuntime::wire_keydown` が `Self::wire` の閉包（dispatch -> dirty 検査 -> 差分更新）を
    /// `on_action` として渡して呼ぶ。属性解釈・キー照合・IME 除外は純粋ロジック層
    /// （[`action_from_keydown`]）が担い、本関数は DOM の読み取りと `preventDefault()` だけを行う。
    ///
    /// # 対象要素
    ///
    /// keydown の target はフォーカス中の要素である。`closest("[data-action-keydown]")` で
    /// target か祖先の属性を探し、root の子孫（root 自身を含む）に限って解釈する。何もフォーカス
    /// されていないと target は `body` になり no-op になるため、属性はフォーカスされうる要素か
    /// その祖先に置くこと。click 用の境界ガード（`foreign_action_boundary_between` 等）は
    /// 再利用しない。入力欄の内側で Esc を受けるのが主用途で、`input` を境界とみなすと
    /// 目的に反するため。
    ///
    /// # 部品専用配線との優先順位
    ///
    /// keynav・command・number_input・angle_slider・splitter の keydown リスナーは root の
    /// bubble フェーズに登録される。同一 target・同一フェーズのリスナーは登録順に動き、
    /// `stopPropagation` は同一要素上の他リスナーを止めないため、判別には `defaultPrevented`
    /// だけが使える。そこで本リスナーは `mount`/`hydrate` の最後の配線として登録し（呼び出し側の
    /// 不変条件）、冒頭で `default_prevented()` が真なら何もしない。部品専用配線が処理して
    /// `preventDefault` したキーは部品側が優先され、処理しなかったキーを本配線が受け取る。
    ///
    /// この規則がカバーしないケースは、document/window の部品との排他方式 2b
    /// （設計記録 §41.5）で扱う。overlay の `Escape`（document）・sidebar の Cmd/Ctrl+B と `Escape`
    /// （document）・command の Ctrl/Cmd+K（window）は root の bubble より後に動くため
    /// `defaultPrevented` では排他にできない。そこで各部品が [`crate::keydown_claim`] へ
    /// 「この keydown を消費するか」の述語を登録し、本配線は照合成功後・`preventDefault` と
    /// dispatch の前に問い合わせる。真なら何もせず（`preventDefault` もしない）部品が単独で処理する。
    ///
    /// - overlay の述語が `Escape` で真になるのは、`overlay::OverlayCloseController` を生成して
    ///   閉鎖可能な overlay が登録されているとき（最上位が `close_on_escape` のとき）に限る。
    ///   コントローラを使わない構成では従来どおり並行発火する。
    /// - keynav は Menu・Menubar の Escape で overlay に観測させるため意図的に
    ///   `preventDefault` を呼ばない。その overlay が上記コントローラに登録されていれば
    ///   述語により排他になる。登録がない構成の汎用 `Escape` は keynav の後始末と並行して発火する。
    ///   その場合に排他にしたいときはオーバーレイを内包しない要素に `data-action-keydown` を置く。
    ///
    /// # その他の契約
    ///
    /// - `preventDefault()` は照合成功かつ `data-keydown-prevent-default` の opt-in があるときだけ、
    ///   dispatch より前に呼ぶ（dispatch 結果の `UnknownAction`/`Reentrant` には左右されない）。
    /// - `stopPropagation()` は呼ばない（document/window の配線を壊さないため）。
    /// - `KeyboardEvent.repeat`（押しっぱなし）は `data-keydown-ignore-repeat` の opt-in があるときだけ
    ///   dispatch を抑止する。抑止時も `data-keydown-prevent-default` の opt-in があれば
    ///   `preventDefault()` は呼ぶ（既定動作の漏れ防止）。属性なしの挙動は従来どおり。
    /// - `Closure::forget` は 1 回に限り、リスナー数を定数に抑える（A04）。
    ///
    /// # Errors
    ///
    /// `add_event_listener_with_callback` が失敗した場合に `JsValue` を返す。
    #[cfg(feature = "action-keydown")]
    pub fn wire_keydown(
        root: Element,
        mut on_action: impl FnMut(ActionRef) + 'static,
    ) -> Result<(), JsValue> {
        let selector = format!("[{ACTION_KEYDOWN_ATTR}]");
        let boundary = root.clone();
        let closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            if event.default_prevented() {
                return;
            }
            let Some(ke) = event.dyn_ref::<KeyboardEvent>() else {
                return;
            };
            let Some(target) = event.target() else {
                return;
            };
            let Some(target) = target.dyn_ref::<Element>() else {
                return;
            };
            if in_exit_ghost(target) {
                return;
            }
            let Ok(Some(matched)) = target.closest(&selector) else {
                return;
            };
            if !boundary.contains(Some(&matched)) {
                return;
            }
            let key = ke.key();
            let input = KeydownInput {
                key: &key,
                modifiers: KeyModifiers {
                    ctrl: ke.ctrl_key(),
                    alt: ke.alt_key(),
                    shift: ke.shift_key(),
                    meta: ke.meta_key(),
                },
                is_composing: ke.is_composing(),
                key_code: ke.key_code(),
                repeat: ke.repeat(),
            };
            let Some(keydown) = action_from_keydown(&ElementAttrSource(&matched), &input) else {
                return;
            };
            // 部品（overlay・sidebar・command）がこの keydown を消費するなら見送る
            // （方式 2b、設計記録 §41.5）。`preventDefault` も行わず部品が単独で処理する。
            let event_document = matched.owner_document();
            let claim_input = crate::keydown_claim::KeydownClaimInput {
                document: event_document.as_ref().map(|doc| doc as &dyn std::any::Any),
                key: &key,
                ctrl: input.modifiers.ctrl,
                alt: input.modifiers.alt,
                shift: input.modifiers.shift,
                meta: input.modifiers.meta,
            };
            // 先に登録された別リスナーが `stopPropagation()` 済みなら、document/window の
            // 部品ハンドラにはイベントが届かない。消費述語を信用せず汎用処理へ進める。
            if !event.cancel_bubble() && crate::keydown_claim::claims(&claim_input) {
                return;
            }
            if keydown.prevent_default {
                event.prevent_default();
            }
            if keydown.repeat_suppressed {
                return;
            }
            on_action(keydown.action_ref);
        });
        root.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())?;
        closure.forget();
        Ok(())
    }

    #[cfg(test)]
    mod form_tests {
        use super::{foreign_action_boundary_between, holder_instance_is_readonly};
        use wasm_bindgen_test::wasm_bindgen_test;

        /// `form` の部品が、祖先の探索で呼ぶ名前を隠す書き方（1 つ・2 つ〔`RadioNodeList`〕・`id`）。
        const CLOBBERING_CONTROLS: [&str; 12] = [
            r#"<input name="other">"#,
            r#"<input name="parentElement">"#,
            r#"<input name="parentElement"><input name="parentElement">"#,
            r#"<input name="parentElement"><input name="contains">"#,
            r#"<input name="getAttribute">"#,
            r#"<input name="hasAttribute">"#,
            r#"<input name="getAttribute"><input name="getAttribute">"#,
            r#"<input name="hasAttribute"><input name="hasAttribute">"#,
            r#"<input id="getAttribute">"#,
            r#"<input id="hasAttribute">"#,
            r#"<input name="tagName"><input name="isSameNode">"#,
            r#"<input name="getAttribute"><input name="hasAttribute"><input name="tagName">"#,
        ];

        wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

        /// `form` の部品の名前が `parentElement` を隠しても、readonly な祖先を見つける（見逃さない）。
        #[wasm_bindgen_test]
        fn readonly_is_found_through_a_form_whose_control_hides_parent_element() {
            let document = web_sys::window().unwrap().document().unwrap();
            let host = document.create_element("div").unwrap();
            document.body().unwrap().append_child(&host).unwrap();
            let mut failed = Vec::new();
            for controls in CLOBBERING_CONTROLS {
                host.set_inner_html(&format!(
                    r#"<div id="ev-r" data-scope="radio-group" data-part="root" data-readonly="">
                         <form>{controls}<button id="ev-h" data-scope="radio-group" data-part="item">x</button></form>
                       </div>"#
                ));
                let root = document.get_element_by_id("ev-r").unwrap();
                let holder = document.get_element_by_id("ev-h").unwrap();
                if !holder_instance_is_readonly(&holder, &root) {
                    failed.push(controls);
                }
            }
            host.remove();
            assert!(failed.is_empty(), "readonly was missed: {failed:?}");
        }

        /// `holder` から `target` までの途中に `form` があり、その部品の名前・id が `getAttribute`・
        /// `hasAttribute`・`tagName`・`isSameNode` を隠しても、境界の判定は投げずに `false`（境界なし）を返す。
        #[wasm_bindgen_test]
        fn boundary_walk_survives_a_form_whose_control_hides_element_methods() {
            let document = web_sys::window().unwrap().document().unwrap();
            let host = document.create_element("div").unwrap();
            document.body().unwrap().append_child(&host).unwrap();
            let mut failed = Vec::new();
            for controls in CLOBBERING_CONTROLS {
                host.set_inner_html(&format!(
                    r#"<div id="ev-h2" data-action="pick"><form>{controls}<span id="ev-t">x</span></form></div>"#
                ));
                let holder = document.get_element_by_id("ev-h2").unwrap();
                let target = document.get_element_by_id("ev-t").unwrap();
                // 前提: 名前を挙げた部品は、実際に `form` のメソッド・プロパティを隠している。
                let form = holder.first_element_child().unwrap();
                let expect_hidden = ["getAttribute", "hasAttribute", "tagName", "isSameNode"]
                    .iter()
                    .any(|name| controls.contains(&format!("\"{name}\"")));
                let hidden = ["getAttribute", "hasAttribute", "tagName", "isSameNode"]
                    .iter()
                    .any(|name| {
                        js_sys::Reflect::get(&form, &(*name).into())
                            .map(|v| v.is_object() && !v.is_function())
                            .unwrap_or(false)
                    });
                if expect_hidden && !hidden {
                    failed.push(controls);
                }
                if foreign_action_boundary_between(&target, &holder) {
                    failed.push(controls);
                }
            }
            host.remove();
            assert!(failed.is_empty(), "boundary walk was wrong: {failed:?}");
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wiring::wire_events;
#[cfg(all(target_arch = "wasm32", feature = "action-keydown"))]
pub use wiring::wire_keydown;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// native `cargo test` 用のテストダブル。web-sys 非依存で
    /// [`action_from_click`] の判定ロジックを検証する。
    struct FakeElement {
        attrs: HashMap<&'static str, &'static str>,
    }

    impl AttrSource for FakeElement {
        fn attr(&self, name: &str) -> Option<String> {
            self.attrs.get(name).map(|v| v.to_string())
        }
    }

    fn element(attrs: &[(&'static str, &'static str)]) -> FakeElement {
        FakeElement {
            attrs: attrs.iter().copied().collect(),
        }
    }

    #[test]
    fn click_with_action_and_payload_dispatches() {
        let target = element(&[("data-action", "remove_item"), ("data-payload", "2")]);
        let action_ref = action_from_click(&target).expect("data-action present");
        assert_eq!(action_ref.action, "remove_item");
        assert_eq!(action_ref.payload, "2");
    }

    #[test]
    fn click_without_data_action_is_ignored() {
        let target = element(&[("data-testid", "some-div")]);
        assert_eq!(action_from_click(&target), None);
    }

    #[test]
    fn click_with_action_but_no_payload_uses_empty_payload() {
        let target = element(&[("data-action", "increment")]);
        let action_ref = action_from_click(&target).expect("data-action present");
        assert_eq!(action_ref.action, "increment");
        assert_eq!(action_ref.payload, "");
    }

    #[test]
    fn click_with_unknown_action_still_produces_action_ref() {
        // 未知アクション名の判定自体は本モジュールの責務ではない。
        // no-op 化は fandhe_frontend_interactive::dispatch/decode_action 側の契約
        // （不変条件 4）に委ねる。
        let target = element(&[("data-action", "no_such_action")]);
        let action_ref = action_from_click(&target).expect("data-action present");
        assert_eq!(action_ref.action, "no_such_action");
    }

    #[test]
    fn input_on_draft_input_dispatches_set_draft() {
        let action_ref = action_from_input("draft-input", "hello").expect("draft-input matches");
        assert_eq!(action_ref.action, "set_draft");
        assert_eq!(action_ref.payload, "hello");
    }

    #[test]
    fn input_on_other_id_is_ignored() {
        assert_eq!(action_from_input("other-input", "hello"), None);
    }

    /// REQ-1（既定エスケープ）の経路一貫性回帰テスト:
    /// イベント判定 → dispatch → `fandhe_frontend_core::render` の一連の経路を通しても
    /// 生タグが出力に現れないこと（`docs/spec/archive/04-requirements.pre-behavior.md` の
    /// 「イベント処理・DOM 更新経由の出力にも同一のエスケープ保証」対応）。
    #[test]
    fn event_to_dispatch_to_render_roundtrip_escapes_script_payload() {
        use fandhe_frontend_interactive::{dispatch, AppState, Component};

        let target = element(&[
            ("data-action", "set_draft"),
            ("data-payload", "<script>alert(1)</script>"),
        ]);
        let action_ref = action_from_click(&target).expect("data-action present");

        let mut state = AppState::new();
        assert!(dispatch(
            &mut state,
            &action_ref.action,
            &action_ref.payload
        ));
        // set_draft だけでは items へ反映されないため、描画確認用に add_item も
        // dispatch して draft の内容を items へ確定させる。
        assert!(dispatch(&mut state, "add_item", ""));

        let html = fandhe_frontend_core::render(&state.view());
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;alert"));
    }

    /// `data-idx`/payload の数値パース失敗が panic しないこと
    /// （`remove_item` は `fandhe_frontend_interactive::AppState::decode_action` 側で
    /// `parse::<usize>()` の失敗を no-op とする契約、境界外・非数値入力）。
    #[test]
    fn remove_item_with_non_numeric_payload_is_noop_not_panic() {
        use fandhe_frontend_interactive::{dispatch, AppState};

        let target = element(&[
            ("data-action", "remove_item"),
            ("data-payload", "not-a-number"),
        ]);
        let action_ref = action_from_click(&target).expect("data-action present");

        let mut state = AppState::new();
        let before = state.clone();
        let dispatched = dispatch(&mut state, &action_ref.action, &action_ref.payload);
        assert!(!dispatched);
        assert_eq!(state, before);
    }

    // -----------------------------------------------------------------
    // `data-action-input`/`data-action-change` 属性契約
    // （`action_from_form_control`）の native テスト。
    // -----------------------------------------------------------------

    #[test]
    fn form_control_with_matching_attr_dispatches() {
        let target = element(&[(ACTION_INPUT_ATTR, "select_status")]);
        let action_ref = action_from_form_control(&target, ACTION_INPUT_ATTR, "shipped")
            .expect("data-action-input present");
        assert_eq!(action_ref.action, "select_status");
        assert_eq!(action_ref.payload, "shipped");
    }

    #[test]
    fn form_control_without_matching_attr_is_ignored() {
        let target = element(&[("data-testid", "some-select")]);
        assert_eq!(
            action_from_form_control(&target, ACTION_INPUT_ATTR, "shipped"),
            None
        );
    }

    #[test]
    fn form_control_with_empty_value_uses_empty_payload() {
        let target = element(&[(ACTION_CHANGE_ATTR, "select_status")]);
        let action_ref = action_from_form_control(&target, ACTION_CHANGE_ATTR, "")
            .expect("data-action-change present");
        assert_eq!(action_ref.action, "select_status");
        assert_eq!(action_ref.payload, "");
    }

    /// REQ-1（既定エスケープ）の経路一貫性回帰テスト（属性契約経路版）:
    /// `data-action-input`/`data-action-change` 経由でも XSS ペイロードが
    /// エスケープされること（`event_to_dispatch_to_render_roundtrip_escapes_script_payload`
    /// と同型）。
    #[test]
    fn form_control_to_dispatch_to_render_roundtrip_escapes_script_payload() {
        use fandhe_frontend_interactive::{dispatch, AppState, Component};

        let target = element(&[(ACTION_INPUT_ATTR, "set_draft")]);
        let action_ref =
            action_from_form_control(&target, ACTION_INPUT_ATTR, "<script>alert(1)</script>")
                .expect("data-action-input present");

        let mut state = AppState::new();
        assert!(dispatch(
            &mut state,
            &action_ref.action,
            &action_ref.payload
        ));
        assert!(dispatch(&mut state, "add_item", ""));

        let html = fandhe_frontend_core::render(&state.view());
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;alert"));
    }

    // --- classify_interactive_boundary（RadioGroup readonly クリック抑止と
    // wire_events の data-action 解決の双方から共有する分類ロジックの表テスト） ---

    #[test]
    fn classify_anchor_with_href_is_html() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("a").href(true)),
            InteractiveBoundaryClass::Html
        );
    }

    #[test]
    fn classify_anchor_without_href_is_not_html() {
        assert_ne!(
            classify_interactive_boundary(&BoundaryProbe::new("a")),
            InteractiveBoundaryClass::Html
        );
    }

    #[test]
    fn classify_native_form_and_disclosure_controls_are_html() {
        for tag in [
            "button", "input", "select", "textarea", "summary", "details",
        ] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new(tag)),
                InteractiveBoundaryClass::Html,
                "tag={tag} は HTML interactive content として扱うべき"
            );
        }
    }

    #[test]
    fn classify_audio_video_with_controls_is_html() {
        // HTML 標準の interactive content
        // (https://html.spec.whatwg.org/multipage/dom.html#interactive-content)
        // には `audio[controls]`/`video[controls]` が含まれる。
        for tag in ["audio", "video"] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new(tag).controls(true)),
                InteractiveBoundaryClass::Html,
                "tag={tag}[controls] は HTML interactive content として扱うべき"
            );
        }
    }

    #[test]
    fn classify_audio_without_controls_is_ordinary() {
        // `controls` 属性が無い `<audio>`/`<video>` は interactive content
        // ではない。
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("audio")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_img_and_object_with_usemap_is_html() {
        for tag in ["img", "object"] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new(tag).usemap(true)),
                InteractiveBoundaryClass::Html,
                "tag={tag}[usemap] は HTML interactive content として扱うべき"
            );
        }
    }

    #[test]
    fn classify_img_without_usemap_is_ordinary() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("img")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_embed_and_iframe_are_html() {
        for tag in ["embed", "iframe"] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new(tag)),
                InteractiveBoundaryClass::Html,
                "tag={tag} は HTML interactive content として扱うべき"
            );
        }
    }

    #[test]
    fn classify_input_hidden_is_ordinary() {
        // `input[type=hidden]` は HTML 標準の interactive content 一覧から
        // 明示的に除外される。
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("input").input_type("hidden")),
            InteractiveBoundaryClass::Ordinary
        );
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("input").input_type("HIDDEN")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_input_without_type_or_non_hidden_type_is_html() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("input")),
            InteractiveBoundaryClass::Html
        );
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("input").input_type("text")),
            InteractiveBoundaryClass::Html
        );
    }

    #[test]
    fn classify_label_of_other_component_is_html() {
        // `label` は HTML 標準の interactive content に含まれる。radio-group の `item`
        // 自身（同じく `<label>`）は呼び出し側が自パーツ判定で本関数へ
        // 渡す前に除外する契約であり、本テストは「別コンポーネントの
        // label」が Html 境界になることを固定する。
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("label")),
            InteractiveBoundaryClass::Html
        );
    }

    #[test]
    fn classify_aria_button_and_link_roles_are_aria_not_html() {
        // role="button"/"link" は native <button>/<a href> と
        // 異なり label activation behavior を止める HTML 仕様上の根拠が
        // 無いため、独立要素として preventDefault を要する Aria 分類に置く。
        for role in ["button", "link"] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new("span").role(role)),
                InteractiveBoundaryClass::Aria
            );
        }
    }

    #[test]
    fn classify_aria_widget_roles_are_aria() {
        // role="checkbox"/"switch" 等の独自ウィジェットは Aria に分類する
        // （Ordinary 扱いだと、祖先の stop_propagation が子要素自身の
        // クリックハンドラへの到達を阻むため）。
        for role in ["checkbox", "switch", "tab", "menuitem", "option"] {
            assert_eq!(
                classify_interactive_boundary(&BoundaryProbe::new("span").role(role)),
                InteractiveBoundaryClass::Aria
            );
        }
    }

    #[test]
    fn classify_unknown_role_is_ordinary() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role("presentation")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_role_token_list_uses_first_recognized_token() {
        // WAI-ARIA のロール解決規則
        // (https://www.w3.org/TR/wai-aria-1.2/#host_general_role)。
        // 空白区切りの複数トークンは左から順に走査し、最初に認識できる
        // 非 abstract ロールで確定する。
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role("switch checkbox")),
            InteractiveBoundaryClass::Aria,
            "role=\"switch checkbox\" は最初のトークン switch で対話ロールに確定するべき"
        );
    }

    #[test]
    fn classify_role_is_ascii_case_insensitive() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role("CHECKBOX")),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_role_trims_surrounding_whitespace() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role(" button ")),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_role_skips_unknown_tokens_before_recognized_one() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role("unknown button")),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_role_presentation_is_ordinary() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").role("presentation")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_tabindex_attribute_is_aria() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span").tabindex(true)),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_contenteditable_true_and_empty_are_aria() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("div").contenteditable("")),
            InteractiveBoundaryClass::Aria
        );
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("div").contenteditable("true")),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_contenteditable_false_is_not_aria() {
        // advisor 指摘: contenteditable="false" は「編集不可」を意味し
        // 無指定と同義に扱う（HTML 仕様の contenteditable 属性値契約）。
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("div").contenteditable("false")),
            InteractiveBoundaryClass::Ordinary
        );
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("div").contenteditable("FALSE")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_foreign_data_scope_alone_is_not_boundary() {
        // 別 `data-scope` である
        // ことだけを理由に境界化すると、対話性のない別コンポーネントの
        // 装飾パーツ（例: 別 scope の `<div>`）まで境界にしてしまう。
        // ARIA ロール・`tabindex`・`contenteditable` のいずれも無ければ
        // `Ordinary` のままであるべき。
        assert_eq!(
            classify_interactive_boundary(
                &BoundaryProbe::new("div")
                    .element_scope("combobox")
                    .holder_scope("radio-group")
            ),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_same_data_scope_is_not_boundary() {
        assert_eq!(
            classify_interactive_boundary(
                &BoundaryProbe::new("div")
                    .element_scope("radio-group")
                    .holder_scope("radio-group")
            ),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_decorative_icon_scope_in_close_button_is_ordinary() {
        // `pre-styled-ui::button::close_button`（`data-action` 付き）内の
        // 装飾用アイコン（`data-scope="icon"` の `<svg>`）は、別 `data-scope`
        // であっても対話ロール・`tabindex`・`contenteditable` を持たない
        // ため境界にならず、クリックが `data-action` へ dispatch される。
        assert_eq!(
            classify_interactive_boundary(
                &BoundaryProbe::new("svg")
                    .element_scope("icon")
                    .holder_scope("button")
            ),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_non_interactive_role_in_foreign_scope_is_ordinary() {
        // `role="dialog"` は対話ウィジェットロールではない
        // （[`ARIA_INTERACTIVE_ROLES`] 非該当）ため、別 `data-scope` と
        // 組み合わさっても `Ordinary` のままとする（対話ロール一覧に
        // よってのみ境界を判定する）。
        assert_eq!(
            classify_interactive_boundary(
                &BoundaryProbe::new("div")
                    .role("dialog")
                    .element_scope("dialog")
                    .holder_scope("radio-group")
            ),
            InteractiveBoundaryClass::Ordinary
        );
    }

    #[test]
    fn classify_interactive_role_in_foreign_scope_is_still_aria() {
        // 別 `data-scope` であっても、対話ウィジェットロール
        // （`role="checkbox"` 等）自体は引き続き (B) Aria に分類される
        // （scope の異同はもはや判定に寄与しないが、ロール単体の判定は
        // 維持されることの確認）。
        assert_eq!(
            classify_interactive_boundary(
                &BoundaryProbe::new("span")
                    .role("checkbox")
                    .element_scope("checkbox")
                    .holder_scope("radio-group")
            ),
            InteractiveBoundaryClass::Aria
        );
    }

    #[test]
    fn classify_plain_span_is_ordinary() {
        assert_eq!(
            classify_interactive_boundary(&BoundaryProbe::new("span")),
            InteractiveBoundaryClass::Ordinary
        );
    }

    // --- is_readonly_value_changing_part（readonly 抑止を値変更パーツの
    // allowlist へ限定） ---

    #[test]
    fn radio_group_item_parts_are_readonly_value_changing() {
        for part in ["item", "item-hidden-input", "item-control"] {
            assert!(
                is_readonly_value_changing_part("radio-group", part),
                "radio-group の {part} は値を変更する操作パーツとして \
                 allowlist に含まれるべき"
            );
        }
    }

    #[test]
    fn radio_group_non_operation_parts_are_not_readonly_value_changing() {
        // root/label/item-text は選択操作そのものではないため、たとえ
        // `data-action` が付いていても readonly 抑止の対象にしない。
        for part in ["root", "label", "item-text"] {
            assert!(!is_readonly_value_changing_part("radio-group", part));
        }
    }

    #[test]
    fn password_input_visibility_trigger_is_not_readonly_value_changing() {
        // `crates/headless-ui/src/password_input.rs` の `visibility_trigger`
        // は `data-readonly` を出力するが、表示切替は値を変更しないため
        // readonly でも操作可能という既存の公開契約（同モジュール
        // rustdoc 281〜289 行・432〜433 行）を allowlist ゲートで保持する。
        assert!(!is_readonly_value_changing_part(
            "password-input",
            "visibility-trigger"
        ));
    }

    #[test]
    fn unknown_scope_is_not_readonly_value_changing() {
        assert!(!is_readonly_value_changing_part("unknown-scope", "item"));
    }

    // 汎用 keydown 属性契約。網羅ケースは tests/keydown_native.rs。
    #[test]
    fn parse_keys_maps_aliases_and_modifiers() {
        let v = parse_keys("Control+Shift+Space Plus").expect("valid");
        assert_eq!(v[0].key(), " ");
        assert_eq!(
            v[0].modifiers(),
            KeyModifiers {
                ctrl: true,
                shift: true,
                ..KeyModifiers::default()
            }
        );
        assert_eq!(v[1].key(), "+");
    }

    #[test]
    fn parse_keys_rejects_duplicate_and_unknown_modifiers() {
        assert_eq!(
            parse_keys("Alt+Alt+K"),
            Err(KeysParseError::DuplicateModifier)
        );
        assert_eq!(parse_keys("Ctrl+K"), Err(KeysParseError::UnknownModifier));
        assert_eq!(parse_keys("A++"), Err(KeysParseError::EmptySegment));
    }

    #[test]
    fn keydown_requires_keys_attr() {
        let target = element(&[(ACTION_KEYDOWN_ATTR, "stop")]);
        let input = KeydownInput {
            key: "Escape",
            modifiers: KeyModifiers::default(),
            is_composing: false,
            key_code: 27,
            repeat: false,
        };
        assert_eq!(action_from_keydown(&target, &input), None);
    }

    #[test]
    fn ignore_repeat_attr_grammar() {
        assert!(ignore_repeat_from_attr(Some("")));
        assert!(ignore_repeat_from_attr(Some("true")));
        assert!(!ignore_repeat_from_attr(None));
        assert!(!ignore_repeat_from_attr(Some("false")));
        assert!(!ignore_repeat_from_attr(Some("TRUE")));
        assert!(!ignore_repeat_from_attr(Some("1")));
    }
}
