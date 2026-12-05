//! `fandhe-frontend-headless-ui`: headless UI コンポーネント層（外部依存は
//! `fandhe-frontend-core` / `fandhe-frontend-interactive`（いずれも path）のみ）。
//!
//! ark-ui 相当の headless（unstyled）UI コンポーネント層を提供する。
//! anatomy（部品構成）・`data-*` 属性・WAI-ARIA 属性付与のための共通 API を
//! 本クレートで整備し、その上に styled 層（`fandhe-frontend-pre-styled-ui`）
//! が重なる 2 層構造の下層を担う。
//!
//! # 本クレートの不変条件（REQ-1・REQ-2・REQ-5、`.claude/rules/coding-rust.md`）
//!
//! 1. コンポーネントは [`fandhe_frontend_core::Node`] を返す通常の Rust 関数として
//!    実装する（REQ-5、マクロ DSL は採用しない）。
//! 2. 出力は [`fandhe_frontend_core::render`] の既定エスケープを必ず経由する。
//!    **本クレート内では `raw_html()` を使用しない**（新たなエスケープ迂回経路を
//!    作らない）。
//! 3. **`unsafe` コード禁止**: `#![forbid(unsafe_code)]` によりクレート全体で
//!    機械的に禁止する（`crates/core/tests/unsafe_boundary.rs` が workspace
//!    member を自動発見して強制する）。
//! 4. **外部依存は `fandhe-frontend-core` / `fandhe-frontend-interactive`
//!    （いずれも path）のみ**: `headless-ui/Cargo.toml` の `[dependencies]` に
//!    サードパーティクレートを追加しない。
//!
//! # 責務境界（2 層構成、`docs/policy/intentional-non-adoption.md` §3.25）
//!
//! 本クレートと `fandhe-frontend-pre-styled-ui` の 2 層構成における責務
//! 境界は `docs/policy/intentional-non-adoption.md` §3.25 が正であり、
//! 以下は要約のみ（規則本文はそちらを参照）。
//!
//! - **規則 1（非採用）**: 本クレートが担うのは anatomy（構造）・
//!   アクセシビリティ（WAI-ARIA・キーボード操作）・表示状態（`data-*`）
//!   までとする。バリデーション・送信処理・データ整形・永続化といった
//!   アプリケーションロジックを内包する部品は、参照軸（ark-ui /
//!   chakra-ui / Radix）に存在しても実装しない（Radix `Form` が確定
//!   対象。構造部分は [`field`](mod@field)/[`fieldset`](mod@fieldset) が担う）。
//! - **規則 2（層の割り当て）**: 装飾・アニメーション・レイアウト計測の
//!   関心（Radix の `data-motion`、viewport 測定等）は本クレートへ
//!   持ち込まず、上層の `fandhe-frontend-pre-styled-ui`（実 DOM 計測は
//!   `fandhe-frontend-wasm-full`）の責務とする。適用例は
//!   [`navigation_menu`](mod@navigation_menu)。
//! - **境界事例**: [`positioning`](mod@positioning) は viewport 寸法を引数で受け取るが
//!   計測主体（実 DOM 接触・再計算トリガーの所有）ではないため規則 2 の
//!   対象外である。判別根拠は同モジュールのモジュールレベル rustdoc を
//!   参照。
//!
//! # 再エクスポート契約
//!
//! [`fandhe_frontend_core`]・[`fandhe_frontend_interactive`] はクレートその
//! ものを再エクスポートする（型/値単位の個別再エクスポートではない）。これに
//! より本クレートのみに依存する利用者も `fandhe_frontend_headless_ui::fandhe_frontend_core`
//! / `fandhe_frontend_headless_ui::fandhe_frontend_interactive` 経由で
//! `Component`/`Hydrate`/`dispatch`/`HydrateError`/`render_for_hydration` を
//! 含む hydration API まで単独依存で到達できる（`docs/api/headless-ui-api.md`
//! 参照）。ルート直下への個別型再エクスポート（例: `pub use
//! fandhe_frontend_interactive::Component;`）は、実利用パスが確認できるまで
//! 見送る（`dispatch` 等の汎用名を UI クレートのルートへ置くと
//! 名前衝突・責務の混濁を招くため）。
//!
//! # 実装済み API
//!
//! - [`anatomy`](mod@anatomy): `data-scope` / `data-part` を付与してパーツノードを組み立てる
//!   [`anatomy::Anatomy`]（全コンポーネント共通の anatomy 基盤）。
//! - [`data_attrs`] — `data-state` / `data-disabled` 等の状態属性ヘルパ。
//! - [`aria`] — `role` / `aria-*` の WAI-ARIA 属性ヘルパ。
//! - [`state`]: `fandhe-frontend-interactive` の
//!   [`fandhe_frontend_interactive::Component`]/[`fandhe_frontend_interactive::Hydrate`]
//!   抽象へ乗る状態機械（[`state::Disclosure`]/[`state::SingleSelect`]/
//!   [`state::MultiSelect`]/[`state::Checkable`]）。
//!   Dialog / Accordion / Tabs / Collapsible / Popover / Tooltip が共通で使う
//!   「open/closed・selected」の dispatch 契約・`data-state` 整合・SSR/hydration
//!   契約、および Switch / Checkbox / RadioGroup が共通で使う「checked/unchecked」
//!   の同契約をここに一度だけ実装し、各コンポーネントはフィールドとして
//!   埋め込んで再利用する。[`state::MultiSelect`] は 0 個以上の同時選択
//!   （[`accordion::MultiAccordion`] の multiple モード）向けに
//!   [`state::SingleSelect`]（高々 1 個選択）を補完する。[`state::Checkable`]
//!   は [`switch`](mod@switch) から共通化した。[`state::TextInput`] は自由入力文字列 1 個を
//!   持つ状態機械であり、[`combobox`](mod@combobox) が埋め込む。
//! - [`tabs`](mod@tabs): WAI-ARIA APG の Tabs パターンに準拠したマークアップを組み立てる
//!   [`tabs::tabs`]。SSR 時点の静的な選択状態のみを扱い、クリック操作・
//!   状態機械連携は `fandhe-frontend-wasm-full` の `headless::MAPPING_TABLE`
//!   （クリック→`select` dispatch）・`keynav`（キーボード操作）が実装済み。
//!   [`tabs::TabsProps`] の `activation_mode`/`loop_focus` は `list` パーツへ
//!   `data-activation-mode`/`data-loop-focus` として出力され、
//!   `fandhe-frontend-wasm-full` の `keynav` モジュールがキーボード操作時の
//!   活性化タイミング・フォーカス循環を分岐するために読む契約。
//!   [`tabs::TabsProps::indicator`]（既定 `false` の opt-in）は選択タブの位置を示す
//!   `indicator` パーツを追加し、SSR では `data-*` フックと CSS 変数
//!   （`--left`/`--top`/`--width`/`--height`）の初期値のみを出力する
//!   （動的計測は wasm/CSR 層の後続責務）。
//! - [`collapsible`](mod@collapsible): Root/Trigger/Indicator/Content の anatomy パーツ関数群と、
//!   [`state::Disclosure`] を埋め込んだ [`collapsible::Collapsible`] 状態機械。
//!   [`state`] を具象コンポーネントへ適用する最初の例。
//! - [`accordion`](mod@accordion): Root / Item / ItemTrigger / ItemIndicator / ItemContent の
//!   5 anatomy パーツと [`state::SingleSelect`] を埋め込んだ single モード
//!   Accordion（[`accordion::Accordion`]）、および
//!   [`state::MultiSelect`] を埋め込んだ multiple モード Accordion
//!   （[`accordion::MultiAccordion`]）。`AccordionProps`（`orientation`/`disabled`）
//!   が全パーツへ `data-orientation` を、item-trigger へ
//!   `aria-disabled`、item-indicator へ常時 `aria-hidden="true"`、
//!   item-indicator/item-content へ `data-disabled` を付与する。
//! - [`tooltip`](mod@tooltip): Root/Trigger/Positioner/Content/Arrow/ArrowTip の anatomy
//!   パーツ関数群と、[`state::Disclosure`] を埋め込んだ [`tooltip::Tooltip`]
//!   状態機械。WAI-ARIA tooltip パターンに従い `aria-describedby`
//!   を使う点が [`collapsible`](mod@collapsible) との違い。
//! - [`dialog`](mod@dialog): [`dialog::Dialog`] — Root / Trigger / Backdrop /
//!   Positioner / Content / Title / Description / CloseTrigger の 8 anatomy
//!   パーツと [`state::Disclosure`] を埋め込んだモーダルダイアログ。
//!   CloseTrigger は [`dialog::close_trigger_with_variant`] で
//!   `data-variant`（[`dialog::CloseTriggerVariant`]、`icon`/`text`）を
//!   選択でき、footer 内の平文ボタンとしても再利用できる。
//! - [`drawer`](mod@drawer): Dialog パターンの変種（画面端からスライドインするパネル）
//!   である [`drawer::Drawer`]。dialog と同じ 8 anatomy パーツ（`data-scope="drawer"`）
//!   を持つが、開閉状態機械は新設せず [`dialog::Dialog`] へ全委譲する
//!   （[`segment_group::SegmentGroup`] が [`radio_group::RadioGroup`] へ
//!   全委譲するのと同型のパターン）。固有に持つのは画面端の方向を表す
//!   [`drawer::DrawerPlacement`]（`data-placement`）のみ。`content`
//!   は `tabindex="-1"` 固定。CloseTrigger
//!   は dialog と対称に [`drawer::close_trigger_with_variant`] を持つが、
//!   `fandhe-frontend-wasm-full` が drawer scope 自体を未配線のため
//!   text variant を置いても現状 inert（#2193）。
//! - [`download_trigger`](mod@download_trigger): `root`（`a[download]`）1 anatomy パーツ。
//!   ark-ui/chakra-ui の DownloadTrigger（JS の `Blob`
//!   生成前提）を `a[download]` 属性による宣言的トリガーとして静的部品化
//!   したもので、[`link`](mod@link)/[`breadcrumb`](mod@breadcrumb) と同型の状態機械なし純粋
//!   関数のみで構成する。
//! - [`radio_group`](mod@radio_group): Root / Label / Item / ItemControl / ItemText /
//!   ItemHiddenInput の 6 anatomy パーツと [`state::SingleSelect`] を埋め込んだ
//!   [`radio_group::RadioGroup`]。クライアント由来の文字列
//!   dispatch は `"select"` のみを受理する（WAI-ARIA radio パターンに選択解除
//!   ジェスチャは存在しないため、型付き API の `Deselect` のみプログラム的な
//!   選択解除を許す）。[`radio_group::RadioGroupProps`]（`disabled`/
//!   `readonly`/`invalid`/`required`）が各パーツの `data-*`/ARIA 属性を
//!   決定する。
//! - [`segment_group`](mod@segment_group): Root / Indicator / Item / ItemText / ItemControl /
//!   ItemHiddenInput の 6 anatomy パーツと、状態機械・dispatch・hydration の
//!   すべてを [`radio_group::RadioGroup`] へ全委譲する
//!   [`segment_group::SegmentGroup`]。segmented
//!   control は WAI-ARIA radio パターンそのものであるため独自の状態機械を
//!   新設しない。固有に持つのは segment 用 anatomy と、選択項目の
//!   `(index, count)` から CSS カスタムプロパティ 2 種を導出する
//!   [`segment_group::indicator`] の SSR 決定的な位置表現のみ（詳細は
//!   [`segment_group`](mod@segment_group) module doc 参照）。[`segment_group::SegmentGroupProps`]
//!   （`disabled`/`readonly`/`invalid`/`required`）が各パーツの `data-*`/
//!   ARIA 属性を決定する（[`radio_group::RadioGroupProps`] と同じパート別反映契約）。
//! - [`popover`]: Root / Trigger / Anchor / Positioner / Arrow / ArrowTip /
//!   Content / Title / Description / CloseTrigger / Indicator の 11 anatomy
//!   パーツと [`state::Disclosure`] を埋め込んだ [`popover::Popover`] を提供する
//!   headless Popover コンポーネント。`content` に
//!   `tabindex="-1"` を固定付与する。
//! - [`field`](mod@field): Root / Label / Input / Textarea / Select / HelperText /
//!   ErrorText / RequiredIndicator の 8 anatomy パーツ関数群
//!   （[`field::FieldProps`] から決定的に描画する純粋関数）。
//!   `invalid`/`disabled`/`required`/`readonly` は SSR 静的な props であり、
//!   開閉のような時間変化する内部状態を持たないため [`state`](mod@state) の状態機械を
//!   適用しない（[`tabs`](mod@tabs) と同型の判断）。[`field::FieldProps::ids`]
//!   （[`field::FieldIds`]）による派生 id の個別上書き、[`field::textarea`]
//!   の `autoresize` 引数（`data-autoresize` フックのみ）、[`field::select`]
//!   の readonly 解消（`<select readonly>` は無効な HTML のためネイティブ
//!   属性を出力しない）を持つ。
//! - [`fieldset`](mod@fieldset): Root / Legend / HelperText / ErrorText の 4 anatomy
//!   パーツ関数群（[`fieldset::FieldsetProps`] から決定的に描画する純粋関数）。
//!   [`fieldset::FieldsetProps::merge_field_props`] で
//!   `disabled` を内包する [`field::FieldProps`] へ OR 伝播する（`invalid` は
//!   伝播しない）。[`field`](mod@field) と同じく状態機械を適用しない。
//!   [`fieldset::legend_with_variant`] で `data-variant`
//!   （[`fieldset::LegendVariant`]、`legend`/`label`）を出力し、
//!   shadcn/ui `FieldLegend` の 2 段見出しサイズと突合する
//!   （[`fieldset::legend`] は `data-variant` を出力しない）。
//! - [`input_group`](mod@input_group): Root / Addon / Text / Button の 4 anatomy パーツ
//!   関数群（[`input_group::InputGroupProps`] から決定的に描画する純粋関数）。
//!   shadcn/ui の Input Group 相当で、実際の
//!   `<input>`/`<textarea>` は本モジュールが出力せず [`field`](mod@field) の
//!   [`field::input`]/[`field::textarea`] を呼び出し側が合成する契約。
//!   [`input_group::InputGroupProps::merge_field_props`] は `disabled`・
//!   `invalid` の双方を OR 伝播する（[`fieldset`](mod@fieldset) と異なり `invalid` も
//!   伝播する理由は [`input_group`](mod@input_group) module doc 参照）。[`field`](mod@field) と
//!   同じく状態機械を適用しない。
//! - [`listbox`](mod@listbox): Root / Label / Content / ItemGroup / ItemGroupLabel /
//!   Item / ItemText / ItemIndicator / ValueText の 9 anatomy パーツと、
//!   single モード [`state::SingleSelect`] を埋め込んだ
//!   [`listbox::Listbox`]、multiple モード [`state::MultiSelect`] を
//!   埋め込んだ [`listbox::MultiListbox`]。
//!   [`select`](mod@select)（ポップアップ型、`Disclosure` + trigger/positioner/
//!   hidden-select を持つ）とは異なり、Listbox は常時展開で開閉状態を
//!   持たない（責務境界の詳細は [`listbox`](mod@listbox) module doc 参照）。
//! - [`menu`](mod@menu): Root / Trigger / Indicator / Positioner / Content / Arrow /
//!   ArrowTip / Item / ItemText / ItemIndicator / ItemGroup / ItemGroupLabel /
//!   Separator / TriggerItem / ContextTrigger / CheckboxItem /
//!   RadioItemGroup / RadioItem の 18 anatomy パーツと [`state::Disclosure`]
//!   を埋め込んだ [`menu::Menu`]（headless Menu コンポーネント）。構造上最も近い先行例は
//!   [`popover::Popover`]（trigger 起点のオーバーレイ + `Disclosure` 埋め込み）
//!   であり、本モジュールはそのパターンに完全準拠する。CheckboxItem/
//!   RadioItemGroup/RadioItem は checked 状態を [`state::Checkable`]/
//!   [`state::SingleSelect`] を埋め込んだ [`menu::MenuCheckboxItem`]/
//!   [`menu::MenuRadioItemGroup`] で表現し、`Menu` の開閉状態とは独立させる。
//! - [`select`](mod@select): Root / Label / Control / Trigger / ValueText /
//!   ClearTrigger / Indicator / Positioner / Content / ItemGroup /
//!   ItemGroupLabel / Item / ItemText / ItemIndicator / HiddenSelect の 15
//!   anatomy パーツと、[`state::Disclosure`]（listbox 開閉）+
//!   [`state::SingleSelect`]（選択値）を合成した [`select::Select`] 状態機械。
//!   Disclosure と SingleSelect を 1 コンポーネントに
//!   合成する初の例。[`select::item`] の `highlighted`/`id` 引数と
//!   [`select::content`] の `activedescendant` 引数が `data-highlighted`/
//!   `aria-activedescendant` の SSR 静的表現を提供する。
//!   [`select::SelectProps`]（`disabled`/`readonly`/`invalid`/`required`）は
//!   trigger の `data-placeholder-shown`・item の root disabled 伝播と
//!   `data-selected`・item-text の 3 状態属性を決定する。
//! - [`switch`](mod@switch): Root / Control / Thumb / Label / HiddenInput の 5 anatomy
//!   パーツと、[`state::Checkable`] を埋め込んだ [`switch::Switch`] 状態機械。
//!   ark-ui 準拠の `"checked"`/`"unchecked"` 値語彙が
//!   [`state::Disclosure`] の `"open"`/`"closed"` と異なるため
//!   [`state::Checkable`]（[`state::Disclosure`] とは別の共通機械）を
//!   埋め込む点が [`collapsible`](mod@collapsible) との違い。
//! - [`avatar`](mod@avatar): Root / Image / Fallback の 3 anatomy パーツと、画像読み込み
//!   ステータス（`"loading"`/`"loaded"`/`"error"`）の [`avatar::Avatar`] 状態
//!   機械。[`switch`](mod@switch) と同様、[`state`] を埋め込まず
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する（3 値ステータス
//!   が [`state::Disclosure`]/[`state::SingleSelect`] のいずれにも写像
//!   できないため）。`data-state`（`"visible"`/`"hidden"`）は Image/Fallback
//!   のみに付与し、ark-ui 準拠で Root には付与しない。
//! - [`progress`](mod@progress): Root / Label / ValueText / Track / Range の 5 anatomy
//!   パーツと、数値 `value`（`min`..=`max`、または indeterminate を表す
//!   `None`）を持つ [`progress::Progress`] 状態機械。
//!   `data-state` 値語彙（`"indeterminate"`/`"loading"`/`"complete"`）が
//!   [`state::Disclosure`] と異なるため、[`state`] を埋め込まず
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。加えて
//!   Circular（SVG）用の Circle/CircleTrack/CircleRange の 3 パーツを持つ。
//!   CSS 変数（`--size`/`--thickness`）参照の固定 `style` で描画し、状態機械・
//!   hydration フォーマットへの追加はない（詳細は [`progress`] モジュール doc
//!   の circular 節を参照）。
//! - [`number_input`](mod@number_input): Root / Label / Control / Input / IncrementTrigger /
//!   DecrementTrigger / ValueText の 7 anatomy パーツと、数値 `value`
//!   （`min`..=`max`、または未入力を表す `None`）を持つ
//!   [`number_input::NumberInput`] 値状態機械。[`progress`](mod@progress) と同じく
//!   `data-state` を持たず、[`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。ark-ui の
//!   Scrubber パーツ・キーボード操作の DOM 配線は引き続きスコープ外
//!   （[`number_input`] モジュール doc 参照）。
//! - [`rating_group`](mod@rating_group): Root / Label / Control / Item / HiddenInput の 5
//!   anatomy パーツと、`1..=count` の数値評価値（未評価は `None`）+ hover
//!   プレビューを持つ [`rating_group::RatingGroup`] 状態機械。
//!   `hover` は SSR 非活性・hydration 非直列化（[`rating_group`]
//!   モジュール doc 参照）。`allow_half`（0.5 刻み）・hover/クリック/
//!   キーボードナビの DOM 配線はスコープ外。
//! - [`pin_input`](mod@pin_input): Root / Label / Control / Input / HiddenInput の 5
//!   anatomy パーツと、固定桁数の文字配列 + フォーカス位置を持つ
//!   [`pin_input::PinInput`] 状態機械。[`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。
//!   [`pin_input::PinInputProps`]（disabled/readonly/invalid/required）・
//!   `data-index`/`data-filled`・dispatch `"delete"`/`"prev"`/`"next"` を持つ。
//! - [`editable`](mod@editable): Root / Label / Area / Input / Preview / Control /
//!   EditTrigger / SubmitTrigger / CancelTrigger の 9 anatomy パーツと、
//!   `preview`/`edit` の 2 モードを持つ [`editable::Editable`] 状態機械。
//!   [`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。activationMode/
//!   submitMode の実挙動・autoResize はスコープ外
//!   （[`editable`] モジュール doc 参照）。`label`/`area`/`preview`/`input` は
//!   [`editable::EditableInputFlags::invalid`]/`required` 由来の
//!   `data-invalid`/`data-required` を、`preview` は `tabindex`/`aria-*` を
//!   出力する（詳細は [`editable`] モジュール doc「参照突合」節参照）。
//! - [`combobox`](mod@combobox): Root / Label / Control / Input / Trigger /
//!   ClearTrigger / Positioner / Content / ItemGroup / ItemGroupLabel /
//!   Item / ItemText / ItemIndicator / LiveRegion の 14 anatomy パーツと、
//!   [`state::Disclosure`]（listbox 開閉）と [`state::SingleSelect`]（選択値）
//!   と [`state::TextInput`]（入力値）を合成した
//!   [`combobox::Combobox`] 状態機械。候補列は
//!   [`select`](mod@select) と同じ `(value, label)` タプル列で表現し、
//!   [`combobox::filter_options`] が大文字小文字非区別の部分一致フィルタを
//!   提供する。ARIA 1.2 combobox パターンに準拠し `aria-activedescendant`
//!   は `content`（[`select`](mod@select)）ではなく `input` 側に配線する
//!   （[`combobox`] モジュール doc 参照）。フィルタの実 DOM 配線・
//!   キーボードナビゲーションは wasm 層の後続イシューのスコープ。
//!   `live_region` は候補件数の変化を通知する live region
//!   （`role="status"`、`aria-live="polite"`、`aria-atomic="true"` 固定）。
//! - [`tags_input`](mod@tags_input): Root / Label / Control / Input / Item / ItemPreview /
//!   ItemText / ItemInput / ItemDeleteTrigger / ClearTrigger / HiddenInput /
//!   LiveRegion の 12 anatomy パーツと、可変長タグ文字列リスト + 編集中/
//!   強調中インデックスを持つ [`tags_input::TagsInput`] 状態機械。
//!   [`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。`control`/
//!   `item_preview` は `role` を持たない（zag/ark 準拠）。`live_region` は
//!   タグ数の変化を通知する live region（[`combobox`](mod@combobox) の
//!   `live_region` と同型）。
//! - [`file_upload`](mod@file_upload): Root / Label / Dropzone / Trigger / ItemGroup /
//!   Item / ItemName / ItemSizeText / ItemDeleteTrigger / ClearTrigger /
//!   HiddenInput の 11 anatomy パーツと、ファイルメタデータ（[`file_upload::FileUploadItem`]:
//!   name / size_bytes / mime_type、`File` オブジェクト自体は非保持）の
//!   受理済み一覧 + 直近拒否履歴を持つ [`file_upload::FileUpload`] 状態機械
//!   （`docs/policy/intentional-non-adoption.md` §7 の保留解除済み）。
//!   [`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。実 `File` API
//!   接触は `fandhe-frontend-wasm-full` 側に隔離する（[`file_upload`](mod@file_upload)
//!   モジュール doc 参照）。disabled/readonly/invalid/required の状態束は
//!   [`file_upload::FileUploadProps`] が担い、item 系パーツの受理/拒否種別は
//!   [`file_upload::ItemType`] 固定語彙が `data-type` として表す。
//! - [`steps`](mod@steps): Root / List / Item / Trigger / Indicator / Separator /
//!   Content / CompletedContent / PrevTrigger / NextTrigger / Progress の
//!   11 anatomy パーツと、
//!   `count`（全 step 数）+ `step`（現在位置、`0..=count`）を持つ
//!   [`steps::Steps`] 状態機械（`docs/internal/headless-ui-implementation-notes.md`
//!   §4b.3 の保留解除済み）。[`state`] の
//!   既存語彙に収まらないため、[`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。item は
//!   complete/current/incomplete の 3 状態を持ち、current な item の
//!   trigger のみ `aria-current="step"` を付与する。`linear`（順序強制）・
//!   `isStepValid`/`isStepSkippable`・キーボード操作/roving focus は
//!   スコープ外（[`steps`] モジュール doc §out-of-scope 参照）。
//! - [`carousel`](mod@carousel): Root / Control / PrevTrigger / NextTrigger /
//!   ItemGroup / Item / IndicatorGroup / Indicator の 8 anatomy パーツと、
//!   `0..slide_count` を循環し得る index 値を持つ [`carousel::Carousel`]
//!   状態機械。[`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。ARIA carousel
//!   パターン準拠で、`item` は `role="group"` + `aria-roledescription="slide"` +
//!   位置ラベル（`"{n} of {m}"`）、`indicator` は `aria-current`（現在位置のみ）
//!   を出力する。`data-orientation` は全 8 パーツ、`data-index`（0-origin）は
//!   `item`/`indicator`、`data-inview` は `item` が持つ。dispatch は Home/End
//!   相当の `"first"`/`"last"` を含む（zag.js 準拠）。autoplay（play/pause/
//!   `aria-live` 切替）・pointer ドラッグ/キーボード操作の DOM 配線は
//!   スコープ外（[`carousel`] モジュール doc 参照）。
//! - [`pagination`](mod@pagination): Root / Item / Ellipsis / PrevTrigger / NextTrigger /
//!   FirstTrigger / LastTrigger の 7 anatomy パーツと、
//!   [`pagination::page_range`]（総件数・ページサイズ・現在ページ・
//!   sibling/boundary 件数から省略記号を含むページ列を導出する決定的な
//!   純粋関数）、および [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する
//!   [`pagination::Pagination`] 値状態機械を提供する
//!   （`docs/internal/headless-ui-implementation-notes.md`
//!   §4b.3 の保留解除済み。
//!   FirstTrigger/LastTrigger と [`pagination::item`] の `data-index` は
//!   ark-ui との参照突合に基づく）。
//!   [`number_input`](mod@number_input)/[`progress`](mod@progress) と同じく `data-state` を持たず、
//!   現在ページは `aria-current="page"`/`data-selected` で、端到達は
//!   `disabled`/`data-disabled` で表現する。ページ列生成は
//!   `O(boundary_count + sibling_count)` で `total_pages` を全列挙しない
//!   （巨大 `count` でも有界、モジュール doc 参照）。wasm 層のクリック配線は
//!   スコープ外（キーボードナビゲーションは ark-ui もネイティブ
//!   `<button>`/`<a>` の既定操作に委ねる契約のため未実装）。
//! - [`action_bar`](mod@action_bar): Root / Positioner / Content / SelectionTrigger /
//!   Separator / CloseTrigger の 6 anatomy パーツと [`state::Disclosure`] を
//!   埋め込んだ [`action_bar::ActionBar`] 状態機械（複数選択時に画面下部へ
//!   表示される操作バー）。構造上最も近い先行例は
//!   [`dialog::Dialog`]（`Disclosure` 埋め込み + positioner/close-trigger
//!   構成）であり、本モジュールはそのパターンに完全準拠する。`content` は
//!   `role="dialog"`（非モーダル、参照基準の chakra-ui/Ark Popover に合わせる。
//!   `"toolbar"` ではない） + `aria-label` +
//!   開状態のみの `data-expanded` + `tabindex="-1"`、`separator` は
//!   `role="separator"` + `aria-orientation="vertical"` を出力する。
//!   `close-trigger` は呼び出し側が `aria-label` を指定せず、かつ
//!   `children` が空（可視テキストを持たないボタン）のときに限り既定値
//!   `"close"` を出力する。選択件数から `open` を導出する
//!   糖衣 API は持たず、開閉は呼び出し側が dispatch（`"open"`/`"close"`/
//!   `"toggle"`）で制御する（[`action_bar`] モジュール doc「選択件数から
//!   open を導出する糖衣 API は持たない」節参照）。
//! - [`hover_card`](mod@hover_card): Root/Trigger/Positioner/Content/Arrow/ArrowTip の
//!   6 anatomy パーツ関数群と、[`state::Disclosure`] を埋め込んだ
//!   [`hover_card::HoverCard`] 状態機械。
//!   [`tooltip`](mod@tooltip) に最も近い構造だが、trigger がリンク先プレビュー用途の
//!   `a` 要素である点が異なる。`openDelay`/`closeDelay`
//!   （[`hover_card::HoverCardDelays`]、ark-ui 既定 600ms/300ms）は
//!   決定的な SSR 設定値として `root` の `data-open-delay`/
//!   `data-close-delay` へ出力するのみで、実タイマー駆動・DOM 読み取り
//!   配線は `fandhe-frontend-wasm-full` の後続イシューのスコープ
//!   （[`hover_card`] モジュール doc「スコープ外（out-of-scope）」節参照）。
//! - [`toast`](mod@toast): group（live region）/ root / title / description /
//!   action-trigger / close-trigger の 6 anatomy パーツと、有界なキュー
//!   （`max` 超過時に最古を押し出す）を管理する [`toast::Toaster`] 状態機械。
//!   [`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。`aria-live` は
//!   [`toast::ToastStatus`] から決定的に導出し（`Error` のみ `"assertive"`）、
//!   タイマーによる自動 dismiss の実配線・`"push"` の文字列 dispatch は
//!   `fandhe-frontend-wasm-full` の後続イシューのスコープ。root は
//!   `data-state="open"`（固定値のみ）/`tabindex="0"`、group は
//!   `tabindex="-1"` を出力し、`Toaster::view` の group ラベル既定値は
//!   [`toast::DEFAULT_GROUP_LABEL`]（詳細は [`toast`](mod@toast) モジュール
//!   doc「参照突合」節参照）。
//! - [`toggle_tip`](mod@toggle_tip): Root / Trigger / Positioner / Content / Arrow /
//!   ArrowTip の 6 anatomy パーツと、[`state::Disclosure`] を埋め込んだ
//!   [`toggle_tip::ToggleTip`] 状態機械。
//!   chakra-ui の ToggleTip（「見た目は Tooltip・挙動は Popover」の変種）に
//!   倣い、[`toggle_tip::trigger`] は `aria-expanded`/`aria-controls` を持つが
//!   `aria-haspopup` は付与せず、[`toggle_tip::content`] は `role="tooltip"`
//!   を持たない（[`tooltip`](mod@tooltip)・[`popover`](mod@popover) との 3 者境界は
//!   [`toggle_tip`](mod@toggle_tip) モジュール doc §3 者境界参照）。click-outside
//!   dismiss・Escape 閉鎖の DOM 配線はスコープ外。
//! - [`visually_hidden`](mod@visually_hidden): `root`（`span`）1 anatomy パーツ。
//!   視覚的には隠すが支援技術には読ませ続けるテキストコンテナで、
//!   [`field`](mod@field)/[`link`](mod@link) と同型の状態機械なし純粋関数。`aria-hidden` を
//!   一切出力しない不変条件がある（[`visually_hidden`] モジュール doc「`aria-hidden`
//!   を付けない不変条件」節参照）。
//! - [`skip_nav`](mod@skip_nav): `link`（`a`）/ `content`（`div`）の 2 anatomy パーツ。
//!   WCAG 2.1 SC 2.4.1 Bypass Blocks 対応の
//!   「本文へスキップ」リンク。[`skip_nav::link`] は呼び出し側から任意の
//!   URL を受け取らず常に `#<id>` のみを組み立てるため、スキーム注入経路を
//!   構造的に持たない（[`skip_nav`](mod@skip_nav) モジュール doc「href の構成」節参照）。
//! - [`clipboard`](mod@clipboard): Root / Label / Control / Input / Trigger / Indicator /
//!   ValueText の 7 anatomy パーツと、コピー済みかどうかの 2 値状態機械
//!   [`clipboard::Clipboard`]。[`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。コピー済み
//!   表示は `data-state` 値語彙ではなく `data-copied`
//!   （[`data_attrs::data_copied`]）存在属性で表現する ark-ui/chakra-ui の
//!   慣習に従う。コピー対象値（`value`）は状態機械に持たせず、
//!   [`clipboard::root`]の `data-value` 属性としてのみ出力する（[`clipboard`] モジュール doc
//!   「`value` は状態機械に持たせない」節参照）。`navigator.clipboard`
//!   実配線・タイムアウトによる自動リセットは
//!   `fandhe-frontend-wasm-full` の後続のスコープ。
//!   [`clipboard::label`] は `for`（`input_id` 引数）と `data-copied`、
//!   [`clipboard::input`] は `data-readonly`、[`clipboard::trigger`] は既定
//!   `aria-label`（呼び出し側 `attrs` で上書き可）を出力する（ark-ui/Zag.js 準拠）。
//! - [`splitter`](mod@splitter): Root / Panel / ResizeTrigger / ResizeTriggerIndicator の
//!   4 anatomy パーツと、パネルサイズ状態機械 [`splitter::Splitter`]
//!   （`docs/policy/intentional-non-adoption.md` §7・
//!   `docs/design/component-coverage-map.md` の「保留」を解除済み）。
//!   [`state`] の既存語彙に収まらないため
//!   [`fandhe_frontend_interactive::Component`]/
//!   [`fandhe_frontend_interactive::Hydrate`] を直接実装する。
//!   `resize-trigger` は `role="separator"` + `aria-valuemin`/`aria-valuemax`/
//!   `aria-valuenow`（先行パネルのサイズ%）+ `aria-orientation`（セパレータ
//!   自体の向き、パネルレイアウトの向きとは逆。[`splitter`] モジュール doc
//!   参照）+ `aria-controls`（隣接 2 パネルの id）+ `data-id`
//!   （`"<leading>:<trailing>"`）を出力する WAI-ARIA Window Splitter
//!   パターン準拠。`panel` は `data-index`/`data-id` を出力する。パネル構成の
//!   正規化は fail-closed（[`splitter::Splitter::new`] 参照）。ark-ui docs/zag.js/
//!   APG と参照突合済みで、`SplitterAction::IncrementLarge`/`DecrementLarge`
//!   （zag.js `keyboardResizeBy` 既定値 ×10 相当の状態機械のみ、DOM 配線は
//!   未実装）と `drop_reserved`（呼び出し側 `attrs` からの予約キーなりすまし
//!   除去）を持つ。`data-focus`/`data-dragging`・Enter（collapse/expand）・
//!   F6（フォーカス循環）は意図的に非採用（`splitter` モジュール doc
//!   「参照突合」節参照）。Arrow/Home/End キーの DOM 配線は
//!   `fandhe-frontend-wasm-full` が実装済み、Shift+Arrow・F6 は未配線
//!   （[`splitter`](mod@splitter) モジュール doc §スコープ外参照）。
//! - [`floating_panel`](mod@floating_panel): Root / Trigger / Positioner / Content / Header /
//!   Title / Control / StageTrigger / CloseTrigger / Body の 10 anatomy
//!   パーツと、[`state::Disclosure`]（開閉）+ 独自 [`floating_panel::Stage`]
//!   （default/minimized/maximized）+ 座標（x, y）を持つ
//!   [`floating_panel::FloatingPanel`] 状態機械（`docs/policy/intentional-non-adoption.md`
//!   §7 の保留解除済み）。[`popover`](mod@popover) と同じく [`state::Disclosure`] を
//!   埋め込みつつ、`stage` は既存語彙に収まらないため独自 enum とする
//!   （[`steps`](mod@steps) と同型の判断）。座標出力（[`floating_panel::FloatingPanel::position_style`]）は
//!   [`positioning`](mod@positioning) の `--fandhe-x`/`--fandhe-y` 変数名を再利用するが、
//!   anchor 相対の placement 計算自体は行わない（ドラッグ操作によるビュー
//!   ポート絶対座標のため）。ドラッグ移動・リサイズの実 DOM 配線は
//!   `fandhe-frontend-wasm-full` の将来イシューのスコープ（詳細は
//!   [`floating_panel`] モジュール doc §スコープ外参照）。
//!
//! # `fandhe-frontend-core` の再エクスポート
//!
//! `fandhe-frontend-pre-styled-ui` は方針上 `fandhe-frontend-core` を直接の
//! ランタイム依存に持たず（`crates/pre-styled-ui/Cargo.toml` 参照。`core` は
//! dev-dependency のみ）、styled 部品が組み立てる [`fandhe_frontend_core::Node`]
//! への型参照は本クレート経由の間接依存で得る契約になっている。そのため
//! [`fandhe_frontend_core`] クレート自体を本クレートのルートから再エクスポート
//! する（`pre_styled_ui` 側は `fandhe_frontend_headless_ui::fandhe_frontend_core::Node`
//! のようにアクセスする）。新規の外部依存追加ではなく、既存 path 依存の可視性を
//! 広げるだけであり `structure.toml` の depends_on 検証には影響しない。
//!
//! いずれも [`fandhe_frontend_core::el`] への薄い委譲・属性タプルの組み立てに
//! 留め、独自のエスケープ経路や HTML 文字列組み立てを持たない
//! （`docs/api/component-api.md` 不変条件準拠）。`data-state` 属性名自体は
//! [`data_attrs::data_state`] が一元管理し、[`state`] モジュールはそれを
//! 呼び出して値（`"open"`/`"closed"`）を決める側に徹する（属性名の重複定義を
//! 避ける）。
//!
//! - [`checkbox`](mod@checkbox): ark-ui Checkbox 相当の anatomy と、
//!   [`state::Checkable`] を埋め込んだ [`checkbox::Checkbox`] 状態機械
//!   （dispatch 統合）。indeterminate（3 値目）は
//!   [`state::Checkable`] のスコープ外のため SSR 静的 props
//!   （[`checkbox::CheckedState`]）としてのみ表現する。
//! - [`checkbox_group`](mod@checkbox_group): Root / Label / Item / ItemControl /
//!   ItemIndicator / ItemText の 6 anatomy パーツと [`state::MultiSelect`]
//!   を埋め込んだ [`checkbox_group::CheckboxGroup`]（複数選択グループ）。
//!   [`radio_group`](mod@radio_group) と対称の構造だが、ネイティブ
//!   `<input type="checkbox">` は自前パーツを持たず [`checkbox::hidden_input`]
//!   の再利用で賄う。クライアント由来の文字列 dispatch は `"select"`/
//!   `"deselect"`/`"toggle"` の 3 語彙を受理する（WAI-ARIA checkbox パターン
//!   には選択解除ジェスチャが実在するため、[`radio_group::RadioGroup`] が
//!   `"select"` のみに絞るのとは意図的に異なる）。root/item 系パーツ共通の
//!   disabled/readonly/invalid 状態束は [`checkbox_group::CheckboxGroupProps`]
//!   が担う（ark-ui `Checkbox.Group` props 相当）。
//! - [`positioning`](mod@positioning): anchor positioning の位置計算純粋関数モジュール
//!   （[`positioning::compute_position`]、正の規範
//!   文書は `docs/design/anchor-positioning-design.md`）。12 placement 語彙
//!   （[`positioning::Placement`]）・flip/shift/sameWidth・CSS 変数出力
//!   （[`positioning::css_vars_style`]）を提供し、Popover/Tooltip/Menu/Select
//!   の `positioner`/`arrow`/`arrow_tip` の位置を決める。実 DOM 計測は
//!   `fandhe-frontend-wasm-full`（`position` モジュール）の責務であり、
//!   本クレートは `web-sys` 非依存のまま維持する。
//! - [`autocomplete`](mod@autocomplete): `autocomplete` 属性値の固定語彙型
//!   [`autocomplete::AutocompleteToken`]（field 名〔`one-time-code` を含む〕+ 任意の `webauthn` トークン、または単独の `off`。`field::input_with_autocomplete` でも利用、
//!   任意文字列は受け付けない）。
//! - [`password_input`](mod@password_input): Root / Label / Control / Input /
//!   VisibilityTrigger / Indicator の 6 anatomy パーツと、表示切替
//!   （`"visible"`/`"hidden"`）の [`password_input::PasswordInput`] 状態機械。
//!   [`switch`](mod@switch)/[`avatar`](mod@avatar) と同じく、既存の
//!   [`state::Checkable`]/[`state::Disclosure`] のいずれとも値語彙が一致
//!   しないため [`state`] を埋め込まず個別実装する。**パスワード値そのもの
//!   は一切扱わない**（`value` を出力する API を持たない。セキュリティ
//!   不変条件はモジュール doc 参照）。
//! - [`toggle`](mod@toggle): ark-ui Toggle 相当の Root/Indicator anatomy と、
//!   [`state::Checkable`] を埋め込んだ [`toggle::Toggle`] 状態機械。
//!   Switch と同じ [`state::Checkable`] を再利用しつつ
//!   `data-state` 語彙は `"on"`/`"off"`（[`state::pressed_data_state`]）で
//!   分離する（意味論差はモジュール doc 参照）。
//! - [`toggle_group`](mod@toggle_group): Root/Item anatomy と、[`state::SingleSelect`] を
//!   埋め込んだ single モード [`toggle_group::ToggleGroup`]、
//!   [`state::MultiSelect`] を埋め込んだ multiple モード
//!   [`toggle_group::MultiToggleGroup`]。
//!   [`toggle_group::ToggleGroupProps::roving_focus`]（既定 `false`）で
//!   SSR 側の roving tabindex を opt-in 出力できるが、
//!   矢印キーの実 DOM 配線は引き続き wasm keynav 層のスコープ
//!   （[`toggle_group`](mod@toggle_group) モジュール doc「out-of-scope」節参照）。
//! - [`tree_view`](mod@tree_view): Root / Label / Tree / Branch / BranchControl /
//!   BranchIndicator / BranchText / BranchContent / BranchIndentGuide / Item /
//!   ItemText / ItemIndicator の 12 anatomy パーツと、[`state::MultiSelect`]
//!   （展開中のブランチ値の集合）+ [`state::SingleSelect`]（選択中のノード値）
//!   を合成した [`tree_view::TreeView`] 状態機械。ツリーデータは [`tree_view::TreeNode`]（決定的な静的
//!   コレクション）で表現し、[`tree_view::TreeView::render_nodes`] が深さ・
//!   `aria-posinset`/`aria-setsize` を再帰的に計算しながら描画する。両埋め込み
//!   状態機械がともに `"selected"` フィールド名を使うため、hydration 属性名の
//!   衝突回避（展開集合側のみ `"expanded"` へ書き換え）を行う点が
//!   [`combobox`](mod@combobox) 以前の合成例と異なる（[`tree_view`] モジュール doc
//!   §hydration フィールド名 参照）。checkbox モード・複数選択・
//!   lazy loading はスコープ外だが、キーボードナビゲーション
//!   （矢印キー・Home/End・Enter/Space・typeahead）の DOM 配線は
//!   `fandhe-frontend-wasm-full` `keynav.rs` §TreeView で実装済み。
//!   [`tree_view::TreeItemProps`] が `data-branch`/`branch-control`
//!   の `data-value`/`data-depth`/インジケータ・テキスト系の
//!   `data-selected`/`data-disabled`/`data-state` を決める（ark-ui docs / zag.js
//!   との参照突合。詳細は [`tree_view`](mod@tree_view) モジュール doc「参照突合（イシュー #1667）」節）。
//! - [`breadcrumb`](mod@breadcrumb): `root`（`nav`）/ `list`（`ol`）/ `item`（`li`）/
//!   `link`（`a`）/ `current-link`（`span`）/ `separator`（`li`）/
//!   `ellipsis`（`li`）の 7 anatomy パーツと利便ビルダー
//!   [`breadcrumb::breadcrumb`]（`docs/internal/headless-ui-implementation-notes.md`
//!   §4b.3 の追加候補）。[`field`](mod@field)/[`tabs`](mod@tabs) と同じく SSR 静的な
//!   意味論ナビであり状態機械を持たない。現在位置は `aria-current="page"`
//!   （[`aria::AriaCurrent`]）+ `data-current`（[`data_attrs::data_current`]）
//!   の併用で表現する。
//! - [`link`](mod@link): `root`（`a`）1 anatomy パーツ（`docs/internal/headless-ui-implementation-notes.md`
//!   §4b.3 の追加候補）。`external`
//!   オプトインは `target="_blank"` + `rel="noopener noreferrer"` を不可分に
//!   付与する（reverse tabnabbing 対策）。`current` は [`breadcrumb`](mod@breadcrumb) と
//!   同じ `aria-current`/`data-current` 語彙を共有する。
//! - [`link_overlay`](mod@link_overlay): `root`（`div`）/ `overlay`（`a`）の 2 anatomy
//!   パーツ。chakra-ui の LinkBox/LinkOverlay パターンに
//!   倣い、カード全面クリック化を提供する。`::before` 疑似要素の代わりに
//!   `overlay` 自身を `position: absolute; inset: 0;` で展開する方式を採る
//!   （styled 層の CSS 責務、モジュール doc「全面拡張の実装方針」参照）。
//! - [`nav_list`](mod@nav_list): `root`（`nav`）/ `heading`（`h2`）/ `list`（`ul`）/
//!   `item`（`li`）/ `link`（`a`）の 5 anatomy パーツ。
//!   `docs/design/docs-site-styled-ui-adoption.md` §3.1 が
//!   指摘した「`menu` ロールの文書ナビへの誤転用」を避けるため、**`role`
//!   を一切付与しない**（モジュール doc 参照）。
//! - [`json_tree_view`](mod@json_tree_view): JSON 風データ構造 [`json_tree_view::JsonValue`]
//!   （外部依存ゼロの自前 enum）をツリー表示する（[`tree_view`](mod@tree_view)
//!   の派生）。構造部は [`tree_view`](mod@tree_view) の既存パーツ関数・
//!   [`tree_view::TreeView`] 状態機械をそのまま再利用し、JSON 固有の `key`/
//!   `colon`/`value`（`data-scope="json-tree-view"`）の 3 パーツを
//!   `branch-text`/`item-text` の内側へ入れ子にして追加する
//!   （`data-kind` 語彙は
//!   `"null"`/`"boolean"`/`"number"`/`"string"`/`"array"`/`"object"` の
//!   6 値）。ノード識別子は RFC 6901 JSON Pointer で決定的に導出する
//!   （[`json_tree_view::render_json`] モジュール doc 参照）。
//! - [`scroll_area`](mod@scroll_area): Root / Viewport / Content / Scrollbar / Thumb /
//!   Corner の 6 anatomy パーツ（`docs/design/component-coverage-map.md`
//!   保留解除済み）。[`breadcrumb`](mod@breadcrumb)/[`nav_list`](mod@nav_list) と同じく状態機械を持たない
//!   自由関数のみで構成する。`viewport` は WAI 慣行に従い `tabindex="0"` を
//!   固定付与し、`scrollbar`/`corner` はネイティブスクロールバーと意味が
//!   重複する装飾要素のため `aria-hidden="true"` を固定付与する。JS による
//!   スクロール位置追従・thumb drag はスコープ外（モジュール doc
//!   参照）。
//! - [`color`](mod@color): RGB / HSL / HSV / HEX の相互変換を提供する外部依存ゼロ・
//!   整数演算のみの純粋関数モジュール
//!   （`docs/design/component-coverage-map.md` の ColorSwatch 保留解除済み）。`qr_encode`
//!   と同型の「標準ライブラリのみで完結する決定的アルゴリズム
//!   モジュール」であり、ブラウザ API 依存がなく wasm 境界隔離の対象外
//!   （純粋計算のみ）。`fandhe-frontend-pre-styled-ui::color_swatch`
//!   （ColorSwatch）と ColorPicker（#837 配下）が本モジュールの
//!   型・変換関数を土台にする。anatomy を持たない（headless 列は
//!   coverage-map 上も「—」）。
//! - [`date`](mod@date): 決定的な暦計算コア（proleptic Gregorian・date-only）。
//!   [`date::PlainDate`]（年月日）・
//!   [`date::Weekday`]・[`date::month_grid`] を提供し、現在時刻を一切取得
//!   しない（「今日」は常に呼び出し側が明示的に渡す）。date-time 系 4 部品
//!   （Calendar / DatePicker / DateInput / Timer）が描画前の
//!   暦計算に共通で使う先行前提であり、本モジュール自体は非描画の純計算
//!   モジュールで anatomy・状態機械を持たない。
//! - [`color_picker`](mod@color_picker): HSV + アルファ + [`state::Disclosure`] を埋め込んだ
//!   ColorPicker（`docs/design/component-coverage-map.md`
//!   保留解除済み）。Root / Label / Control / Trigger / Positioner / Content /
//!   Area / AreaBackground / AreaThumb / ChannelSlider(+Track/+Thumb) /
//!   ChannelInput / ValueText / HiddenInput の各 anatomy パーツを提供する。
//!   [`color`](mod@color) の型・変換関数（外部依存ゼロ・整数演算のみ）のみを土台に
//!   し、色領域・色相/アルファスライダーの見た目は CSS グラデーション +
//!   thumb 位置（本モジュールの導出 getter が算出する割合）で表現する
//!   canvas 非依存の設計（`docs/policy/intentional-non-adoption.md` §7
//!   再評価トリガー充足）。
//! - [`date_input`](mod@date_input): Root / Label / Control / SegmentGroup / Segment /
//!   HiddenInput の 6 anatomy パーツと、年/月/日セグメント + フォーカス位置を
//!   持つ [`date_input::DateInput`] 状態機械
//!   （`docs/policy/intentional-non-adoption.md` §7・
//!   `docs/design/component-coverage-map.md` の「保留」を DateInput 分のみ
//!   解除済み）。[`date`](mod@date) の [`date::PlainDate::new`]/[`date::PlainDate::parse_iso`]/
//!   [`date::days_in_month`] を利用し、3 セグメント充足時のみ実在日付として
//!   検証する fail-closed 契約（[`date_input::DateInput::value`]）を持つ。
//!   `date_input::segment_group` は [`segment_group`](mod@segment_group)（segmented control）
//!   とは無関係の別 anatomy スコープ（[`date_input`](mod@date_input) モジュール doc
//!   参照）。granularity（時分秒）・range 選択・locale 依存整形は
//!   スコープ外（[`date_input`] モジュール doc「スコープ外」節参照）。
//!   ark-ui（zag.js `date-input` machine）の Data Attributes 表・
//!   キーボード操作・WAI-ARIA と突合済みで、`DateInputProps`（全パーツ共通の
//!   4 フィールド）・`data-type`/`data-value`/`data-editable`/
//!   `data-placeholder-shown`・`data-focus`（control/segment-group）・
//!   `role="group"`（segment-group）・wrap-around な Increment/Decrement・
//!   PageUp/PageDown・Home/End・矢印キーによるセグメント間フォーカス移動・
//!   Backspace を持つ（キーボード操作の実 DOM 配線は引き続き
//!   `fandhe-frontend-wasm-full` 側のスコープ外）。
//! - [`timer`](mod@timer): Root / Area / Item / ItemValue / ItemLabel / Separator /
//!   Control / ActionTrigger の 8 anatomy パーツと、idle/running/paused/
//!   completed の 4 値状態機械 [`timer::Timer`]（`docs/design/component-coverage-map.md`
//!   保留解除済み）。tick（経過ミリ秒）を
//!   外部から明示的に注入する決定的状態機械であり、`std::time`/`Instant`
//!   等の時計 API に一切依存しない（[`timer`](mod@timer) モジュール doc 参照）。
//!   実 tick 駆動（`setInterval`）は `fandhe-frontend-wasm-full` の
//!   `headless_timer` モジュールの責務。zag.js `timer.connect.ts` と突合済みで、
//!   `area` は `role="timer"`/`aria-atomic`/`aria-label`、`separator` は
//!   `aria-hidden`、`action_trigger` は `phase` 引数による `hidden` 導出を持つ
//!   （`TimerControl` は 5 値、`Restart` を意図的に追加）。
//! - [`format`](mod@format): byte / number / time / relative-time の Format 系
//!   ユーティリティ。ark-ui `format-byte`/
//!   `format-number`/`format-time`/`format-relative-time` 相当を、JS の
//!   `Intl` API に依存せず外部依存ゼロの決定的純関数として実装する
//!   （`docs/policy/intentional-non-adoption.md` §3.23 の非採用判断を
//!   「headless-ui 内モジュール化」で解消）。ノードを返さない `String` 純
//!   関数であり anatomy を持たない（coverage-map 上も「—」）。現在時刻 API
//!   を一切呼ばず、[`format::format_relative_time`] の基準時刻は呼び出し側
//!   が明示的に注入する（[`timer`](mod@timer)/[`date`](mod@date) と同型の「時刻を渡さ
//!   れる」設計）。ロケールは [`format::Locale`]（en/ja）を
//!   各 `Format*Options::locale` フィールド経由で呼び出し側が明示的に渡す
//!   値型として実装し、`LocaleProvider` の Context/Provider 機構・グローバ
//!   ル既定ロケールは持たない。
//! - [`toolbar`](mod@toolbar): Root / Button / Link / Separator / ToggleGroup /
//!   ToggleItem の 6 anatomy パーツと、roving tabindex（`focused`/
//!   `item_count`/`loop_focus`/`orientation`）の状態機械 [`toolbar::Toolbar`]
//!   （`docs/design/component-coverage-map.md` 保留解除済み、
//!   Radix Primitives Toolbar 相当）。押下状態の管理は独自実装せず
//!   [`toggle_group::ToggleGroup`]/[`toggle_group::MultiToggleGroup`] を
//!   [`toolbar`](mod@toolbar) から再エクスポートして再利用する（[`toolbar`](mod@toolbar)
//!   モジュール doc 参照）。矢印キーの実 DOM 配線は
//!   `fandhe-frontend-wasm-full` の後続責務。
//! - [`button_group`](mod@button_group): Root / Separator / Text の 3 anatomy パーツ
//!   （shadcn/ui Button Group 相当）。
//!   `role="group"` の**静的な**グループ化であり、[`toolbar`](mod@toolbar) の
//!   roving tabindex 状態機械とは異なりネイティブ Tab 順序に委ねる
//!   （[`fieldset`](mod@fieldset) と同じく状態機械を持たない）。`role="group"` へ
//!   `aria-orientation` は付与せず `data-orientation` のみで向きを表現し、
//!   先頭/末尾ボタンの角丸連結は CSS（`:first-child`/`:last-child`）に
//!   委ねる（`docs/policy/intentional-non-adoption.md` §3.25 の責務境界）。ネスト
//!   （グループ内グループ）を許容する。
//! - [`item`](mod@item): Root / Media / Content / Title / Description / Actions /
//!   Header / Footer / Group / Separator の 10 anatomy パーツ
//!   （shadcn/ui `Item` 相当）。media（アイコン・画像）
//!   と title/description と actions からなる汎用リスト行を表現する。
//!   [`button_group`](mod@button_group) と同じく状態機械を持たない静的部品。
//!   [`item::root`] は `href` 指定時に `a` として描画し（[`link`](mod@link) と
//!   同じ `external` 不可分付与）、[`item::group`] は `role="group"`
//!   （`a[href]` が `listitem` ロールを持てないため shadcn の
//!   `role="list"` から意図的に差分化、[`item`](mod@item) モジュール doc参照）。
//! - [`menubar`](mod@menubar): Root / Menu / Trigger / Positioner / Content / Arrow /
//!   ArrowTip / Item / ItemText / ItemIndicator / ItemGroup /
//!   ItemGroupLabel / Separator / SubTrigger / SubContent / CheckboxItem /
//!   RadioItemGroup / RadioItem の 18 anatomy パーツ（Radix Primitives
//!   Menubar と突合済み）と、
//!   roving tabindex + 単一開閉（`focused`/`trigger_count`/`open`/
//!   `loop_focus`/`orientation`）の状態機械 [`menubar::Menubar`]
//!   （`docs/design/component-coverage-map.md` 保留解除済み、
//!   Radix Primitives Menubar 相当）。複数 [`menu`](mod@menu) を水平（または
//!   垂直）に並べ、開いている Menu を跨いだ左右移動を提供する
//!   （[`menubar`](mod@menubar) モジュール doc「開いている Menu を跨いだ左右移動」
//!   参照）。[`menu`](mod@menu) の anatomy はそのまま再利用せず、状態機械・値
//!   語彙のみを再利用する（[`menubar`](mod@menubar) モジュール doc「`menu` mod
//!   再利用の内訳」参照）。矢印キーの実 DOM 配線は
//!   `fandhe-frontend-wasm-full` に実装済み（[`menubar`](mod@menubar) モジュール doc
//!   「参考サイトとの意図的な差分（イシュー #1652 で Radix Primitives
//!   Menubar と参照突合）」参照）。
//! - [`message`](mod@message): Root / Avatar / Header / Content / Footer / Group の
//!   6 anatomy パーツ（shadcn/ui `Message` 相当）。AI チャット UI の「会話 1 発言」を表現し、
//!   [`item`](mod@item)/[`button_group`](mod@button_group) と同じく状態機械を持たない静的
//!   部品。[`message::root`] は `role="listitem"` を固定付与し、
//!   [`message::group`] は required context を満たす `role="list"` +
//!   任意 `aria-label` を固定付与する（`a[href]` を持たない点で
//!   [`item`](mod@item) の `role="group"` 差分化とは異なる、[`message`](mod@message)
//!   モジュール doc「`role="listitem"`/`role="list"`」参照）。`data-role`
//!   （`user`/`assistant`/`system`）・`data-align`（`start`/`end`。
//!   `data-role` から独立した軸）・`data-loading`/`data-error`
//!   （存在属性）は会話系 4 部品（message/bubble/attachment/marker）が
//!   共有する語彙として本モジュールが最初に確定する（[`message`](mod@message)
//!   モジュール doc「会話系 4 部品の共通語彙」参照）。`aria-live`/
//!   `aria-busy` は付けない（ストリーミング通知・応答待ちの読み上げは
//!   アプリ責務、[`message`](mod@message) モジュール doc参照）。
//! - [`message_scroller`](mod@message_scroller): Root / Viewport / Content / Anchor /
//!   JumpToLatest / LoadMore の 6 anatomy パーツ（shadcn/ui `Message Scroller` 相当）。会話ログの
//!   スクロールコンテナを表現し、[`message`](mod@message) と同じく状態機械を持た
//!   ない静的部品。最下部追従・新着検知・スクロール位置の計測・復元は
//!   一切内包しない（`docs/policy/intentional-non-adoption.md` §3.25 規則 2、
//!   `fandhe-frontend-wasm-full` 側の配線は #2122）。[`message_scroller::root`]
//!   は `data-stuck`（`bottom`/`free`）・`data-has-new`（存在属性）を、
//!   [`message_scroller::viewport`] は [`scroll_area`](mod@scroll_area) と同じ
//!   `tabindex="0"` 固定契約（`scroll_area` へは委譲せず本 scope 自身の
//!   パーツとして再実装、[`message_scroller`](mod@message_scroller) モジュール doc「`viewport`
//!   は `message-scroller` scope 自身のパーツ」参照）を出力する。
//!   [`message_scroller::content`] は `role="log"` を固定付与しない純
//!   スロット（[`message`](mod@message) と同じくストリーミング通知はアプリ責務、
//!   [`message_scroller`](mod@message_scroller) モジュール doc参照）。
//! - [`bubble`](mod@bubble): Root / Content / Reactions / Reaction / CollapseTrigger /
//!   CollapseContent の 6 anatomy パーツ（shadcn/ui `Bubble` 相当）。[`message`](mod@message) と同じく
//!   状態機械を持たない静的部品。`data-align` は
//!   [`crate::message::MessageAlign`] を再利用し（[`message`](mod@message)
//!   モジュール doc「会話系 4 部品の共通語彙」の正を継承）、
//!   `data-variant`（`solid`/`outline`/`plain`）は shadcn の 7 色調を
//!   「塗り・枠線・無装飾」の 3 形態へ縮約する（色調軸は
//!   `fandhe-frontend-pre-styled-ui` の `ColorPalette` へ委ねる）。
//!   `data-group-position`（`single`/`first`/`middle`/`last`）は連続発言の
//!   角丸連結用の表示状態のみを持ち、算出は利用者責務（[`bubble`](mod@bubble)
//!   モジュール doc参照）。[`bubble::collapse_trigger`]/
//!   [`bubble::collapse_content`] は [`collapsible`](mod@collapsible) の属性契約
//!   （`OpenState`・`aria-expanded`・`aria-controls`）を bubble scope の
//!   まま再利用する。`fandhe-frontend-wasm-full` の折りたたみクリック配線は
//!   未整備（[`bubble`](mod@bubble) モジュール doc「wasm-full 未配線」参照）。
//! - [`attachment`](mod@attachment): Root / Media / Content / Name / Meta / Progress /
//!   Actions / Action の 8 anatomy パーツ（shadcn/ui `Attachment` 相当）。「添付ファイル 1 件の
//!   表示」を表現し、[`message`](mod@message)/[`bubble`](mod@bubble) と同じく状態機械を
//!   持たない静的部品。イシュータイトルの 7 パーツに加え、削除等の個別
//!   操作を担う [`attachment::action`]（`button` + 任意 `aria-label`）を
//!   8 番目のパーツとして追加する（[`attachment`](mod@attachment) モジュール doc
//!   「イシュータイトルとの差分」参照）。`data-variant`（`file`/`image`）・
//!   `data-state`（`idle`/`uploading`/`error`）・`data-disabled` を
//!   [`attachment::root`] に付与するが、`data-role`/`data-align`
//!   （会話系共通語彙、[`message`](mod@message) モジュール doc参照）は意図的に
//!   持たない（[`attachment`](mod@attachment) モジュール doc「会話系 4 部品の共通
//!   語彙への不追随」参照）。[`attachment::progress`] は
//!   [`crate::progress::Progress`] のパーツを attachment scope のまま
//!   入れ子にするスロットであり、`data-scope="progress"` を内包しない
//!   （[`attachment`](mod@attachment) モジュール doc「`progress` は attachment scope
//!   のスロット」参照）。
//! - [`marker`](mod@marker): Root / Icon / Content の 3 anatomy パーツ（shadcn/ui `Marker` 相当）。会話
//!   スレッド内のインライン注記行を表現し、[`message`](mod@message)/[`bubble`](mod@bubble)/
//!   [`attachment`](mod@attachment) と同じく状態機械を持たない静的部品。
//!   `data-variant`（`note`/`divider`/`label`）・`data-tone`
//!   （`neutral`/`info`/`warning`/`danger`、`fandhe-frontend-pre-styled-ui`
//!   `recipe::ColorPalette` の同名語彙の部分集合）を [`marker::root`] に
//!   付与するが、`data-role`/`data-align`（会話系共通語彙、
//!   [`message`](mod@message) モジュール doc参照）は意図的に持たない
//!   （[`marker`](mod@marker) モジュール doc「会話系 4 部品の共通語彙への
//!   不追随」参照）。`divider`/`label` variant の区切り線は本モジュールが
//!   出力せず、上位層（`fandhe-frontend-pre-styled-ui`）が `separator`
//!   パーツを再利用して描く契約とする（[`marker`](mod@marker) モジュール doc
//!   「区切り線は headless で描かない」参照）。
//! - [`navigation_menu`](mod@navigation_menu): Root / List / Item / Trigger / ItemIndicator /
//!   Content / Link / Indicator の 8 anatomy パーツと、
//!   [`crate::state::SingleSelect`] を埋め込んだ「高々 1 個の Trigger だけが
//!   開く」状態機械 [`navigation_menu::NavigationMenu`]
//!   （`docs/design/component-coverage-map.md` 実装対象、Radix Primitives
//!   Navigation Menu 相当。ルートレベルの Indicator はスライドポインタで、
//!   構造 + `data-state` のみ）。Radix が primitives 層に持ち込んでいる viewport 寸法
//!   測定・`data-motion`（アニメーション方向の露出）は
//!   `docs/policy/intentional-non-adoption.md` §3.25 規則 2（層の割り当て）
//!   により本クレートへは持ち込まない（[`navigation_menu`](mod@navigation_menu) モジュール
//!   doc参照）。[`nav_list`](mod@nav_list)（状態機械を持たない静的リンク集）とは
//!   ディスクロージャの有無で使い分ける（[`navigation_menu`](mod@navigation_menu) モジュール
//!   doc「`nav_list` との使い分け」参照）。
//! - [`questionnaire`](mod@questionnaire): Root / Progress / Question / Prompt /
//!   Description / Options / Freeform / Actions / Back / Next / Skip の
//!   11 anatomy パーツ（shadcn/ui
//!   `Questionnaire` 相当）と、[`steps`](mod@steps) と同型に
//!   `count`/`step` から 3 状態を導出する状態機械
//!   [`questionnaire::Questionnaire`]。
//!   イシュータイトルの 6 パーツ
//!   （root/progress/question/options/freeform/actions）に、親イシューが
//!   列挙する prompt/description/back/next/skip を加えた 11 パーツを持つ
//!   （[`questionnaire`](mod@questionnaire) モジュール doc「イシュータイトルとの差分」
//!   参照）。`data-state` は [`steps`](mod@steps) とは異なる値語彙
//!   （`active`/`completed`/`upcoming`）を持つ（[`questionnaire`](mod@questionnaire)
//!   モジュール doc参照）。回答値の保持・検証・分岐・送信は
//!   アプリケーション責務であり本クレートへ持ち込まない
//!   （`docs/policy/intentional-non-adoption.md` §3.25 規則 1）。
//!   選択肢は [`radio_group`](mod@radio_group)/[`checkbox_group`](mod@checkbox_group)、自由記述は
//!   [`crate::field::textarea`] を options/freeform スロットへ入れ子に
//!   する契約とする。`fandhe-frontend-wasm-full` への配線・
//!   `fandhe-frontend-pre-styled-ui` のスタイル済み recipe はそれぞれ
//!   後続イシュー #2118/#2119 のスコープ（[`questionnaire`](mod@questionnaire) モジュール
//!   doc「out-of-scope」参照）。
//! - [`data_table`](mod@data_table): Root / Toolbar / ColumnHeader / SortTrigger /
//!   SelectAll / SelectRow / Footer / SelectionCount の 8 anatomy パーツ
//!   （shadcn/ui `Data Table` 相当）と、ソート方向・非表示列の**表示状態のみ**を
//!   持つ最小の状態機械 [`data_table::DataTable`]。`<table>`/`<thead>`/
//!   `<tbody>`/`<tr>` は本クレートで生成せず（`crates/pre-styled-ui/src/`
//!   にのみ表組みの anatomy がある）、セル単位の表示状態は
//!   [`data_table::column_attrs`]/[`data_table::column_header_attrs`]/
//!   [`data_table::row_attrs`] という属性ヘルパで提供する（[`data_table`](mod@data_table)
//!   モジュール doc「イシュータイトルとの差分」参照）。`aria-sort`/
//!   `data-sort` の値域（none/ascending/descending/other）は
//!   [`data_table::SortDirection`] が一元管理する。並べ替え・フィルタ・
//!   ページング処理・行選択集合の保持はアプリケーション責務であり本
//!   クレートへ持ち込まない（`docs/policy/intentional-non-adoption.md`
//!   §3.25 規則 1）。`fandhe-frontend-wasm-full` への配線・
//!   `fandhe-frontend-pre-styled-ui` の recipe/Themes ページはそれぞれ
//!   後続イシュー #2126/#2127 のスコープ（[`data_table`](mod@data_table) モジュール
//!   doc「out-of-scope」参照）。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod accordion;
pub mod action_bar;
pub mod anatomy;
pub mod angle_slider;
pub mod aria;
pub mod attachment;
pub mod autocomplete;
pub mod avatar;
pub mod breadcrumb;
pub mod bubble;
pub mod button_group;
pub mod calendar;
pub mod carousel;
pub mod checkbox;
pub mod checkbox_group;
pub mod clipboard;
pub mod collapsible;
pub mod color;
pub mod color_picker;
pub mod combobox;
pub mod command;
pub mod data_attrs;
pub mod data_table;
pub mod date;
pub mod date_input;
pub mod date_picker;
pub mod dialog;
pub mod download_trigger;
pub mod drawer;
pub mod editable;
pub mod field;
pub mod fieldset;
pub mod file_upload;
pub mod floating_panel;
pub mod format;
pub mod hover_card;
// `image_cropper` は `ImageCropperProps`（`data-disabled`/`data-dragging`）を持ち、
// キーボード操作の受け口は selection（`role="slider"` の 2D slider 意味論）にある。
// `action_for_key`（キー → アクションの純粋関数）を提供する。詳細は
// `image_cropper` モジュール doc「参照突合」節参照。
pub mod image_cropper;
pub mod input_group;
pub mod item;
pub mod json_tree_view;
pub mod link;
pub mod link_overlay;
pub mod listbox;
pub mod marker;
pub mod menu;
pub mod menubar;
pub mod message;
pub mod message_scroller;
pub mod nav_list;
pub mod navigation_menu;
pub mod number_input;
pub mod pagination;
pub mod password_input;
pub mod pin_input;
pub mod popover;
pub mod positioning;
pub mod progress;
pub mod qr_code;
mod qr_encode;
pub mod questionnaire;
pub mod radio_group;
pub mod rating_group;
pub mod scroll_area;
pub mod segment_group;
pub mod select;
pub mod sidebar;
pub mod signature_pad;
pub mod skip_nav;
pub mod slider;
pub mod splitter;
pub mod state;
pub mod steps;
pub mod switch;
pub mod tabs;
pub mod tags_input;
pub mod timer;
pub mod toast;
pub mod toggle;
pub mod toggle_group;
pub mod toggle_tip;
pub mod toolbar;
pub mod tooltip;
pub mod tour;
pub mod tree_view;
pub mod visually_hidden;

pub use autocomplete::{AutocompleteField, AutocompleteToken};

// `pub use fandhe_frontend_core;` はクレートそのものの再エクスポート（型/値の
// 再エクスポートではない）。`missing_docs` は extern crate 再エクスポートには
// 適用されないため doc コメントは不要（rustc の既定挙動）。
pub use fandhe_frontend_core;

// `pub use fandhe_frontend_interactive;` も同型のクレート再エクスポート。
// [`state`] モジュールが `fandhe_frontend_interactive::Component`/`Hydrate` を内部で
// 利用しており、hydration/dispatch まで書く利用者が `Component`/`Hydrate`/
// `dispatch`/`HydrateError`/`render_for_hydration` へ本クレート経由で到達できる
// ようにする（`fandhe-frontend-interactive` への直接依存を強いない）。再エクスポート
// により、依存元の `fandhe-frontend-interactive` バージョン指定が本クレート内部の
// 依存（`Cargo.toml` 参照）とズレて「別バージョンの `Component` を実装している」
// というトレイト不一致エラーを踏む余地を無くす（core 再エクスポートと同じ動機）。
// `fandhe_frontend_interactive` は `raw_html()` を公開せず、
// `Component::view`/`render_for_hydration` の戻り値は `Node` のみで既定
// エスケープを必ず経由するため、この再エクスポートは新たなエスケープ迂回
// 経路を作らない（REQ-1 を弱めない）。
pub use fandhe_frontend_interactive;

pub use action_bar::ActionBar;
pub use anatomy::{anatomy, Anatomy};
pub use angle_slider::{AngleSlider, AngleSliderAction, AngleSliderProps};
pub use aria::{
    aria_activedescendant, aria_atomic, aria_autocomplete, aria_checked, aria_controls,
    aria_current, aria_describedby, aria_disabled, aria_expanded, aria_haspopup, aria_hidden,
    aria_invalid, aria_label, aria_labelledby, aria_live, aria_modal, aria_orientation,
    aria_pressed, aria_roledescription, aria_selected, role, AriaAutocomplete, AriaChecked,
    AriaCurrent, AriaLive, AriaPopup,
};
pub use attachment::{AttachmentRootProps, AttachmentState, AttachmentVariant};
pub use avatar::{Avatar, AvatarAction, ImageStatus};
pub use breadcrumb::{breadcrumb, BreadcrumbItem};
pub use bubble::{BubbleGroupPosition, BubbleRootProps, BubbleVariant};
pub use calendar::{Calendar, CalendarAction};
pub use carousel::{Carousel, CarouselAction};
pub use checkbox::{Checkbox, CheckboxFlags};
pub use checkbox_group::{CheckboxGroup, CheckboxGroupProps};
pub use clipboard::{Clipboard, ClipboardAction};
pub use color::{Color, ColorError, Hsl, Hsv, Rgb};
pub use combobox::{Combobox, ComboboxAction};
pub use command::{Command, CommandAction};
pub use data_attrs::{
    data_checked, data_complete, data_copied, data_current, data_disabled, data_highlighted,
    data_incomplete, data_invalid, data_orientation, data_pressed, data_readonly, data_required,
    data_state, Orientation,
};
pub use data_table::{
    ColumnHeaderProps, ColumnProps, DataTable, DataTableAction, DataTableProps, SortDirection,
};
pub use date_input::{DateInput, DateInputAction, DateInputProps, DateSegment};
pub use date_picker::{DatePicker, DatePickerAction};
pub use dialog::Dialog;
pub use drawer::{Drawer, DrawerPlacement};
pub use editable::{Editable, EditableAction};
pub use field::{FieldIds, FieldProps};
pub use fieldset::FieldsetProps;
pub use floating_panel::{FloatingPanel, FloatingPanelAction, Stage};
pub use format::{
    format_byte, format_number, format_relative_time, format_time, ByteUnit, FormatByteOptions,
    FormatNumberOptions, FormatRelativeTimeOptions, FormatTimeOptions, Locale, NumberStyle,
    SignDisplay, UnitDisplay, UnitSystem,
};
pub use hover_card::{HoverCard, HoverCardDelays};
pub use input_group::{InputGroupAlign, InputGroupProps};
pub use item::{ItemMediaVariant, ItemRootProps, ItemSize, ItemVariant};
pub use marker::{MarkerRootProps, MarkerTone, MarkerVariant};
pub use menu::{Menu, MenuCheckboxItem, MenuRadioItemGroup};
pub use menubar::{Menubar, MenubarAction};
pub use message::{MessageAlign, MessageRole, MessageRootProps};
pub use message_scroller::{MessageScrollerRootProps, MessageScrollerStuck};
pub use navigation_menu::NavigationMenu;
pub use number_input::{NumberInput, NumberInputAction, NumberInputFlags};
pub use pagination::{ItemMode, PageEntry, Pagination, PaginationAction};
pub use password_input::{
    PasswordAutocomplete, PasswordInput, PasswordInputAction, PasswordInputProps,
};
pub use pin_input::{PinInput, PinInputAction, PinInputKind, PinInputProps};
pub use positioning::{
    compute_position, css_vars_style, data_align, data_side, placement_attrs, Align, ArrowPosition,
    Placement, PositioningConfig, Rect, ResolvedPosition, Side, Size,
};
pub use progress::{Progress, ProgressAction};
pub use qr_code::{ErrorCorrectionLevel, QrEncodeError, QrMatrix};
pub use questionnaire::{QuestionProps, Questionnaire, QuestionnaireAction};
pub use radio_group::{RadioGroup, RadioGroupProps};
pub use rating_group::{RatingGroup, RatingGroupAction, RatingGroupProps, RatingItemFlags};
pub use segment_group::{SegmentGroup, SegmentGroupProps};
pub use sidebar::{
    Sidebar, SidebarAction, SidebarCollapsible, SidebarMenuButtonProps, SidebarMenuButtonSize,
    SidebarMenuButtonVariant, SidebarMenuSubButtonProps, SidebarMenuSubButtonSize, SidebarProps,
    SidebarSide, SidebarState, SidebarVariant,
};
pub use signature_pad::{Point, SignaturePad, SignaturePadAction, Stroke, StrokeError};
pub use slider::{Slider, SliderAction, SliderProps};
pub use splitter::{PanelSpec, Splitter, SplitterAction};
pub use state::{
    Checkable, CheckableAction, Disclosure, DisclosureAction, MultiSelect, MultiSelectAction,
    OpenState, SingleSelect, SingleSelectAction, TextInput, TextInputAction, DATA_STATE_CHECKED,
    DATA_STATE_CLOSED, DATA_STATE_OFF, DATA_STATE_ON, DATA_STATE_OPEN, DATA_STATE_UNCHECKED,
};
pub use steps::{Steps, StepsAction};
pub use switch::{Switch, SwitchAction};
pub use tabs::{tabs, ActivationMode, TabItem, TabsProps};
pub use tags_input::{TagItem, TagsInput, TagsInputAction, TagsInputProps};
pub use toast::{ToastAction, ToastEntry, ToastPlacement, ToastStatus, Toaster};
pub use toggle::{Toggle, ToggleAction};
pub use toggle_group::{MultiToggleGroup, ToggleGroup, ToggleGroupProps};
pub use toggle_tip::ToggleTip;
pub use toolbar::{Toolbar, ToolbarAction};
pub use tooltip::Tooltip;
pub use tour::{
    ContentIds as TourContentIds, Tour, TourAction, TourStatus, TourStep, TourTriggerKind,
};
pub use tree_view::{TreeItemProps, TreeNode, TreeView, TreeViewAction};
