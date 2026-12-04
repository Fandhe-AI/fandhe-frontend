//! styled Select（headless ラッパー。`size` variant 展開あり）。
//!
//! `fandhe_frontend_headless_ui::select` の Root / Label / Control / Trigger / ValueText /
//! ClearTrigger / Indicator / Positioner / Content / ItemGroup / ItemGroupLabel / Item / ItemText /
//! ItemIndicator / HiddenSelect / Separator / ScrollUpButton / ScrollDownButton 18 anatomy
//! パーツ（後 3 者は下記「Separator / ScrollButton の着装」節参照）を再エクスポートし、
//! [`stylesheet`] で既定 CSS を追加提供する。薄い委譲の根拠・スコープ外事項は [`crate::dialog`]
//! の rustdoc と同じ方針に従う。
//!
//! # 選択的 re-export（`pub use ...::*` を使わない理由、`Select` 型・headless
//! `root` を再エクスポートしない理由、イシュー #729）
//!
//! `size` variant クラス付与のため styled [`root`]（[`crate::dialog::root`] と同型）
//! を本モジュールで新設する。headless 自由関数 `root` と名前が衝突するため、
//! `pub use ...::*` ではなく必要な識別子のみを選択的に再エクスポートする。状態機械
//! [`fandhe_frontend_headless_ui::select::Select`] は**あえて**再エクスポートしない
//! （[`crate::switch`]/[`crate::dialog`]/[`crate::menu`] の状態機械非再エクスポートと
//! 同じ理由）。`Select` による状態管理・hydration が必要な呼び出し側は
//! `fandhe_frontend_headless_ui::select::Select` を直接 import し、
//! 実際の描画は本モジュールの styled [`root`]（および再エクスポート済みのパーツ関数）
//! を組み合わせて構築すること。
//!
//! # data-state とスタイルの連動（イシュー #551 受け入れ条件）
//!
//! `trigger`（listbox 開閉）・`item`（選択有無、`data-state` を再利用）の `data-state` に応じた
//! 見た目の切り替えを `recipe` へ登録する（[`crate::recipe::SlotRecipe::state`]）。
//!
//! # キーボード操作系属性の反映（イシュー #643）
//!
//! `item` は [`crate::menu`] と同じ virtual focus パターンを使い、実 DOM フォーカスは `trigger`
//! に留まる。ハイライト中の項目には `data-highlighted` が付与されるため、highlight 表示は
//! [`crate::recipe::StateCondition::Attr`]`("data-highlighted")` で反映し（選択済み
//! `item[data-state="open"]` とは背景色を変えて視覚的に区別する）、`item` へ `:focus-visible` は
//! 付けない。実際にフォーカスを受ける `trigger` には `:focus-visible` を登録する。
//!
//! # `--fandhe-reference-width` の消費（イシュー #643）
//!
//! [`crate::menu`] と同じ理由（モジュール rustdoc 参照）で、`content` の `min-width` が
//! `var(--fandhe-reference-width, auto)` を参照し、listbox 幅がトリガー幅へ追随する sameWidth
//! 相当の見た目を実現する。Menu のフォールバック値（`10rem`）とは異なり `auto` を採用する:
//! Select の `content` は元々固定 `min-width` を持たず（trigger 由来の `control`/`hidden-select`
//! の幅で視覚的に揃う設計）、変数未設定時の SSR 静的表示での見た目変化を避けるため。
//!
//! # 位置ジオメトリ（`--fandhe-x`/`--fandhe-y`）の消費（イシュー #663）
//!
//! [`crate::menu`] と同じ理由・同じ仕組み（モジュール rustdoc 参照）で、 `positioner` へ
//! `data-positioned` マーカーが付与されたときのみ確定座標（viewport 座標系の
//! `position: fixed`）へ切り替える。arrow は `PositionedKind::has_arrow()` が Select を対象外と
//! する（ADR §4.2）ため、 `--fandhe-arrow-*` の消費は Select には追加しない。

//!
//! # variant 軸（イシュー #3121、親 #3116）
//!
//! `native_select::NativeSelectVariant`・chakra-ui `Select` の
//! `variant: outline | subtle` に揃え、`SelectVariant { Outline, Subtle }` を持つ。
//! `trigger` の `background`/`border` は CSS 変数参照
//! （`--fandhe-select-trigger-bg`/`--fandhe-select-trigger-border-color`、
//! フォールバックは固定値と同一）で、`Subtle` が root スコープでこれらを
//! `var(--fandhe-color-bg-subtle)`/`transparent` へ上書きする
//! （`--fandhe-select-trigger-radius` と同型の root → trigger
//! 伝搬）。**`default_variant` は登録しない**: `Outline` のとき `selection` へ
//! `("variant", ..)` を積まず、[`crate::recipe::SlotRecipe::variant_classes`] は
//! `default_variant` 未登録の axis を補完しないため class を一切出さない。これにより
//! `Shape::None` と同じく既存出力をバイト単位で変えない。 `Circle` は select の
//! trigger が value-text + indicator を横並びにする構造で真円にする用途がな
//! く、#3117/native_select 共通テキストボタンの判断を踏襲し未登録のままとする。

//!
//! # hidden-select の視覚的非表示化・positioner のオーバーレイ配置
//!
//! `hidden-select` は form 送信用のネイティブ `<select>` を保持する専用パーツで、
//! headless 層（`crates/headless-ui/src/select.rs`）は `aria-hidden`/`tabindex`
//! のみを設定し視覚的な非表示化は行わない契約になっている。styled
//! 層である本モジュールが visually-hidden パターン（`position: absolute` + 1px
//! クリップ）で覆い隠す責務を負う（`recipe` の `hidden-select` 規則）。また
//! `positioner` は `position: absolute` で配置し、開いた listbox
//! が通常のフローに残らずオーバーレイ表示になるようにする（[`crate::dialog`] の
//! `positioner` と同じ配置責務）。`control`/`positioner` は headless 側 `root`
//! （同ファイル）の子として並置される兄弟要素であり、`control` は `positioner`
//! の祖先になれない。そのため containing block を提供する `position: relative`
//! は共通の祖先である `root` に付与する。

//!
//! # 担当パートの是正（イシュー #1501、親 #1500 の 1/2 分割。`control` /
//! `trigger` / `value-text` / `indicator` のみ担当）
//!
//! 親イシュー #1500 の 7 軸チェックリスト（サイズ / バリアント / 色 / 状態 / ダーク / フォーカス /
//! 余白・角丸・影 + hover / disabled / トランジション）に対し、担当 4 パートの是正と意図的に合わせ
//! なかった点を記録する（`content`/`item`/`item-group`/`item-indicator` は 2/2 （#1502）の担当）。
//!
//! - **`trigger`**: `border-radius` を `var(--fandhe-radius-md)` へトークン化
//!   （生リテラル`0.375rem` と同値、外観不変。 date-picker 1/3 と同じ判断）。
//!   [`crate::recipe::hover_bg_muted`] + [`crate::recipe::StateCondition::Hover`] で
//!   hover 背景、 [`crate::recipe::disabled_declarations`] と
//!   `StateCondition::Attr("data-disabled")` で disabled 視覚反映、
//!   [`crate::recipe::transition_declarations`] で `border-color, background, color`
//!   の遷移を持つ。`:focus-visible` は [`crate::recipe::focus_ring_declarations`]
//!   （`FocusRingColor::Token`。select は `ColorPalette` 軸を持たないため）を用いる。
//! - **`value-text`**: headless 層が付与する `data-placeholder-shown` （プレースホルダ表示中）に
//!   muted 色の視覚差を付ける。トリガー幅を超える長い選択値のための truncation
//!   （`white-space: nowrap` + `overflow: hidden` + `text-overflow: ellipsis` + `min-width: 0`）
//!   も持つ（参照サイトの valueText 相当）。
//! - **`indicator`**: 開閉 `data-state` に応じたシェブロン回転（`transform: rotate(180deg)`、
//!   accordion `item-indicator` と同型）とそのための `display: inline-block`・muted 色・transition
//!   を持つ。
//! - **`control`（意図的に大きな変更を加えなかった判断）**: select の実フィールドは `trigger`
//!   自身であり、`control` は `positioner` との containing block 分離のためだけに存在する薄い
//!   兄弟ラッパー（headless `root` の子、モジュール冒頭「hidden-select の視覚的非表示化」節参照）。
//!   そのため hover/disabled/focus の実適用先は `trigger` へ集約し、`control` 自体には追加しない
//!   （combobox の `control` がテキスト入力を直接持つのとは構造が異なるための判断）。
//! - **`size` variant 軸**: Xs〜Xl 5 段（イシュー #729）を維持。参照サイト固有の追加 variant 名は
//!   本イシューの担当範囲に含めていない（必要なら親イシュー #1500 側で判断）。
//!
//! # スタイル調整（イシュー #1502、親 #1500 の 2/2 分割。`content` /
//! `item` / `item-group`（`item-group-label` 含む）/ `item-indicator` の
//! みを担当。`trigger`/`value-text`/`indicator`/`control` は 1/2（#1501/
//! PR #1774）が既に是正済みのため触れていない）
//!
//! 先例は combobox 2/2（イシュー #1468）であり、宣言内容・判断理由をこれに揃える。
//!
//! - **色トークン化**: `content` の `border-radius`（生 `0.375rem` → `var(--fandhe-radius-md)`）・
//!   `box-shadow`（生 `rgba(0, 0, 0, 0.15)` → `var(--fandhe-shadow-md)`）、`item` の
//!   `border-radius`（生 `0.25rem` → `var(--fandhe-radius-sm)`）をトークン化する。
//! - **`item` の状態表現**: headless（`crates/headless-ui/src/select.rs::item`）が出す
//!   `data-disabled` を [`crate::recipe::disabled_declarations`] で消費し、hover は
//!   [`crate::recipe::hover_bg_muted`]（base）+
//!   [`crate::recipe::StateCondition::HoverExceptAttr`]`("data-highlighted")` +
//!   [`crate::recipe::hover_surface_declarations`] で表現する。
//!   `Hover`（無条件）ではなく `HoverExceptAttr` を使う理由は combobox 2/2 と同じ: 素の
//!   `:hover:not([data-disabled])` は selector specificity （0,4,0）が `[data-highlighted]`
//!   （0,3,0）より高く、highlight 中の item にポインタが重なると muted 背景が accent 背景
//!   （virtual focus の視覚状態）を上書きしてコントラストが崩れるため、highlight 中の item 自体を
//!   hover 適用の対象から除外する。
//! - **`item` はチェックマーク右端整列レイアウト**: `display: flex` / `align-items: center` /
//!   `gap: var(--fandhe-space-2)` を持ち、`item-indicator` へ `margin-left: auto` を付ける。
//! - **`item-indicator` に `display` を宣言しない**: headless
//!   （`crates/headless-ui/src/select.rs::item_indicator`）は非選択時に存在属性 `hidden` で表示
//!   制御する契約であり、`display` を明示すると `hidden` 属性の初期表示抑制（UA 既定
//!   `display: none`）を上書きして非選択項目にもチェックマークが見えてしまう。combobox 2/2 と
//!   同じ根拠であり、`margin-left`/`flex-shrink` 相当の非 `display` 宣言のみに留める。
//! - **`item-group` へ視覚宣言を追加しない**: `item-group` はコンテナで、見た目は
//!   `item-group-label` が既に担っている。参照サイトにも `item-group` 自体への視覚宣言は実質なく、
//!   combobox 2/2 と同じ判断。
//! - **`content` の max-height + スクロール導入は #1502 では見送り**（イシュー #2019 で覆した。
//!   下記「shadcn/ui 突合」節参照）: `positioner`/`content` の位置ジオメトリ契約
//!   （`--fandhe-reference-width`/`data-positioned`/`--fandhe-x`/`--fandhe-y`、イシュー #663）への
//!   影響評価が必要なため combobox 2/2 と同じく見送った。
//!
//! # shadcn/ui 突合（イシュー #2019）
//!
//! shadcn/ui（`https://ui.shadcn.com/docs/components/base/select`）と突合した結果を記録する。
//! グループ見出し（`item-group-label`）・disabled 項目・ `size` の `sm`/`default` 相当は既存対応
//! （#729/#1502）のまま差分なし。以下は補完した点である。
//!
//! - **`content` へ `max-height` + `overflow-y: auto`**: [`crate::listbox`] が同型の `content`
//!   パーツへ既に `overflow-y: auto` + `--fandhe-listbox-content-max-height`（固定 rem スケール）を
//!   実装済みであり、`--fandhe-reference-width`/`--fandhe-x`/`--fandhe-y`（wasm positioning 契約、
//!   #663）とは独立したプロパティのため安全に追加できる。同じ変数命名規則
//!   （`--fandhe-select-content-max-height`）・同じスケール（Xs=8rem / Sm=12rem / Md=16rem /
//!   Lg=20rem / Xl=24rem）を `recipe` の `size` variant へ流用する。shadcn/ui はビューポート由来の
//!   可変高さ（Radix `--radix-select-content-available-height` 相当）を採るが、ビューポート実測は
//!   `fandhe-frontend-wasm-full` の positioning 契約（#663）側の責務であるため、listbox と同じ
//!   固定 rem スケールを採用する。長いリストで highlight 中の項目が可視領域外に出た場合の
//!   `scrollIntoView` 相当の追随は、
//!   `fandhe-frontend-wasm-full::keynav::wiring::set_highlight_on_host`（Menu/Select/Listbox/
//!   Combobox 共通の highlight 更新経路）が担う。
//!   ArrowDown/ArrowUp/Home/End/typeahead のいずれの経路も同関数を経由する。
//! - **`trigger` の `data-invalid`/`data-readonly` を消費**: headless
//!   （`crates/headless-ui/src/select.rs::state_attrs`）は `SelectProps` の
//!   `invalid`/`readonly` から `data-invalid`/`data-readonly` を出力する。**参照競合の
//!   判定**: shadcn/ui の `aria-invalid` 表現（box-shadow リング）ではなく、
//!   chakra-ui/Radix Themes 基準の本リポジトリ既存視覚言語（`input.rs`）に揃え
//!   `border-color: var(--fandhe-color-danger)` を採る。理由は native-select（#2017）
//!   が同種の 3 者競合で下した判断（部品横断の視覚言語一貫性優先）を踏襲するため。
//!   `data-readonly` は `date_input.rs::segment` と同じ `cursor: default` とし、
//!   `data-disabled` 規則より前に登録して disabled かつ readonly が同時に真の場合は
//!   disabled の `cursor: not-allowed` を後勝ちで優先させる（`date_input.rs`
//!   該当コメントと同じ理由）。
//! - **見送り・対象外**: Align Item トグル（選択項目をトリガーへ位置合わせする挙動）は位置
//!   ジオメトリの拡張が必要で `wasm-full` の positioning 契約（#663）に踏み込むため対象外。
//!
//! # Separator / ScrollButton の着装（イシュー #2186）
//!
//! `fandhe-frontend-headless-ui::select` の [`separator`]/[`scroll_up_button`]/
//! [`scroll_down_button`]（18 anatomy パーツ）を再エクスポートし、`recipe` へ着装する。
//!
//! - **`separator`**: shadcn/ui `SelectSeparator`
//!   （`bg-border pointer-events-none -mx-1 my-1 h-px`）を採る。参照競合の判定:
//!   chakra-ui/Radix Themes に対応要素がないため純追加分として shadcn-ui
//!   の値を採用する。`menu.rs::separator`（`hr` + `border-top`）とは要素種別（`div`）
//!   が異なるため同型化せず、`height`/`background` で区切り線を表現する。shadcn は
//!   Content の固定 `p-1` を `-mx-1` で打ち消すが、本リポジトリの `content` padding は
//!   `size` variant で可変（`--fandhe-select-content-padding`）のため、
//!   固定値ではなく同じ変数の負値
//!   （`calc(-1 * var(--fandhe-select-content-padding, ...))`）で打ち消す。
//! - **`scroll-up-button`/`scroll-down-button`**: 同じく shadcn-ui の値
//!   （`flex cursor-default items-center justify-center py-1`）を採る。 Radix は
//!   `Content`（flex 列）配下の `Viewport`（スクロール要素）の**外側**にボタンを置く
//!   が、本リポジトリは Viewport パーツを持たず `content` 自身が `overflow-y: auto`
//!   （#2019）のスクロール要素であるため、ボタンを `content` 内に置くと一緒にスクロー
//!   ルしてしまう。 `position: sticky` + 不透明背景（`var(--fandhe-color-bg)`）で
//!   `content` の上下端に固定することで、構造を増やさず Themes
//!   側の装飾のみでこの差分を吸収する（`docs/policy/intentional-non-adoption.md`
//!   §3.25 規則 2 の配置：計測・装飾は headless へ持ち込まない）。
//! - **`size` variant への変数追加なし**: padding は固定の `space-1` とし、既存 variant
//!   （`--fandhe-select-content-padding` 等）の出力・golden は不変。
//! - **sticky ボタンの highlight 隠れ補正**: `keynav::set_highlight_on_host` の
//!   `scroll_item_into_view_if_needed` は `content` の矩形から `[data-scope="select"][data-part=
//!   "scroll-up-button"/"scroll-down-button"]` の実測高さを差し引いた実効領域
//!   （`wiring::effective_scroll_band`）を基準に `scrollTop` を補正するため、矢印キーで進めた項目が
//!   sticky ボタンの下に隠れない（`crates/wasm-full/src/keynav.rs`。ボタンを持たない
//!   Menu/Combobox/Command 等の呼び出し元では `content` 矩形そのものを band とするため挙動は
//!   変わらない）。可視性判定（スクロール可能かの計測）・押下時の実スクロールはいずれも
//!   `fandhe-frontend-wasm-full` の後続イシューの範囲であり、本イシューでは扱わない。
//!
//! # スタイル調整（イシュー #2195、Forms 家族横断の disabled / required 規則）
//!
//! 詳細な決定根拠・対応表は `docs/design/pre-styled-ui-forms-disabled-required-matrix.md` を正と
//! する（[`crate::date_picker`]/[`crate::combobox`] 同名節と同型の記録方針）。
//!
//! - **`control[data-disabled]` は `cursor: not-allowed` のみ**: headless が `control` へ
//!   `data-disabled` を出すようになった（headless-ui 0.41.0、#1627）が、`trigger` という葉パーツが
//!   既に `disabled_declarations()` を適用する葉所有型のため、レイアウトのみの `control` へ opacity
//!   を重ねない
//! - **`clear-trigger[data-disabled]` は `disabled_declarations()`**: `clear-trigger` は `trigger`
//!   と同格の単独クリック可能な `<button>` （葉）であるため適用する
//! - **`label` の `data-required` 視覚化は見送る（決定として確定）**: `field::required_indicator`
//!   による表現へ統一する Forms 家族横断規則（R2）であり、CSS 生成コンテンツは追加しない
//!
//! # presence_transition 適用（イシュー #2391）
//!
//! [`crate::recipe::SlotRecipe::presence_transition`]（transition ベースの preset。`motion` feature
//! を経由しない既定出力）を `content` slot へ適用し、開閉時にフェード + 軽いスケールの
//! enter/exit アニメーションを付与する。
//!
//! - **衝突なし**: `content` は `overflow-y: auto` + `max-height`
//!   （`--fandhe-select-content-max-height`）を持つが、 `presence_transition`
//!   が宣言するのは `opacity`/`transform`/`transition-*` のみで交差しない。
//! - **duration は `Fast`**: `trigger` の border-color/background・ `indicator` の transform 遷移が
//!   既に `MotionDuration::Fast` を使う視覚言語に揃える（tooltip/hover_card と同じ選定根拠）。
//! - **exit 方向は positioner の `display: none` に隠れる**: `positioner` 自体は
//!   `presence_transition` を持たないため、閉じる際は祖先の UA 既定 `display: none` が即座に効き、
//!   `content` の exit アニメーションは実質視覚化されない（tooltip/hover_card と同じ既知の制約、
//!   `docs/design/collapsible-height-animation.md` §12.3 の再評価トリガーに委ねる）。
//!
//! # 選択インジケータ位置（イシュー #3124）
//!
//! `item-indicator`（チェックマーク）は `margin-left: auto` で項目右端に固定されるが、「チェックを
//! 項目左端に置き、非選択項目のテキストと開始位置を揃える」レイアウト（Radix Themes 系の左
//! インジケータパターン、Blocks 取り込み対応表 R1235 参照）は既存部品では表現できないため、
//! [`ItemIndicatorPlacement`] の opt-in 配置軸で提供する。
//!
//! - **既定は `End`**: `End` のとき variant class を一切出さない（`default_variant`
//!   も登録しない）。既存呼び出し元の出力・golden はバイト不変（`Shape::Pill`
//!   未指定時と同じ安全側契約）。
//! - **`Start` の実現方法（`order` + 空き枠方式）**: `root` variant で 3 本の CSS 変数
//!   （`--fandhe-select-item-indicator-order`/`--fandhe-select-item-indicator-margin-left`/
//!   `--fandhe-select-item-indicator-placeholder-display`）を切り替える。 `item-indicator` は
//!   `headless-ui` 側で選択状態にかかわらず常に DOM へ出力され、非選択時のみ存在属性 `hidden` が
//!   付く契約（ `fandhe_frontend_headless_ui::select::item_indicator` 参照）。この既存ノードを
//!   そのまま「空き枠」に転用する: `item` は `display: flex` のため `item-indicator` も flex item
//!   であり、 `order: -1` で先頭へ、`margin-left: 0` で寄せ解除する state 規則を `[data-state]`
//!   （選択状態にかかわらず item-indicator が常に持つ属性）へ適用し、非選択時は `[hidden]` 規則で
//!   `display`（UA 既定の `none` を上書き）+ `visibility: hidden` を宣言して不可視のまま同じ幅を
//!   確保する。絶対配置も疑似要素も使わないため、`item` の `padding` 等の既存宣言には一切触れず
//!   そのまま活きる。
//! - **子要素の順序に依存しない**: `order` は flex コンテナ内の視覚的な並び順のみを制御する仕様
//!   （CSS Flexbox §5.4）であり、`item_indicator` を `item_text` の前後どちらに置いても
//!   `order: -1` で先頭に来る。絶対配置を使わないため、静的位置が子の並び順に左右される問題は
//!   構造上発生しない。
//! - **RTL でも正しい側に来る**: `order` は物理方向ではなく書字方向に従って解決される（flex の
//!   inline axis）ため、`direction: rtl` でも正しい側（inline-start）に配置される。
//! - **`hidden` の `display` 宣言は常に `visibility: hidden` と同じブロックに置く**: 非選択項目の
//!   チェックマークが見えてしまう事故（#1502 の「`display` を宣言しない」契約の趣旨）を防ぐ不変
//!   条件で、単体テストで固定する。`aria-hidden="true"` は選択状態にかかわらず固定で付いており
//!   （ `fandhe_frontend_headless_ui::select::item_indicator` 参照）、 `visibility: hidden` も a11y
//!   ツリーから外れるため、支援技術への露出は変わらない。
//! - **既知の制約**: 呼び出し側が非選択項目で `item_indicator` を省略すると空き枠ができず揃わない。
//!   選択中・非選択とも同じ内容の `item_indicator` を置くことを前提にする。

use crate::class_attr::drop_class_attr;
use crate::css::decl;
use crate::recipe::{
    disabled_declarations, focus_ring_declarations, hover_bg_muted, hover_surface_declarations,
    transition_declarations, FocusRingColor, FocusRingOffset, MotionDuration, Shape, Size,
    SlotRecipe, StateCondition, VariantValue,
};

// headless 自由関数 `root`・状態機械 `Select` はあえて再エクスポートしない
// （本モジュール冒頭の rustdoc「選択的 re-export」節参照）。未スタイル・
// variant クラス非付与の実体・状態管理が必要な呼び出し側は
// `fandhe_frontend_headless_ui::select` を直接 import する。
use fandhe_frontend_headless_ui::fandhe_frontend_core::Node;
pub use fandhe_frontend_headless_ui::select::{
    clear_trigger, content, control, hidden_select, indicator, item, item_group, item_group_label,
    item_indicator, item_text, label, positioner, scroll_down_button, scroll_up_button, separator,
    trigger, value_text, SelectProps,
};
// `control`/`trigger` 等の `state` 引数はいずれも `state` モジュール由来で
// 上記選択的再エクスポートでは到達しない。呼び出し側が
// `fandhe-frontend-pre-styled-ui` のみに依存して呼び出せることを保証するための
// 明示再エクスポート（イシュー #685）。
pub use fandhe_frontend_headless_ui::state::OpenState;

/// Select の見た目 variant（イシュー #3121。`native_select::NativeSelectVariant`・
/// chakra-ui `Select` の `variant: outline | subtle` に揃える。モジュール
/// rustdoc「variant 軸（イシュー #3121）」節参照）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectVariant {
    /// 枠線あり（既定）。
    #[default]
    Outline,
    /// 淡色背景・枠線なし。
    Subtle,
}

impl VariantValue for SelectVariant {
    fn axis(self) -> &'static str {
        "variant"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Outline => "outline",
            Self::Subtle => "subtle",
        }
    }
}

/// headless `select` anatomy の `data-part` 一覧（`crates/headless-ui/src/select.rs`
/// の `ANATOMY.part(...)` 呼び出しと同期させる契約）。
const SLOTS: &[&str] = &[
    "root",
    "label",
    "control",
    "trigger",
    "value-text",
    "clear-trigger",
    "indicator",
    "positioner",
    "content",
    "item-group",
    "item-group-label",
    "item",
    "item-text",
    "item-indicator",
    "hidden-select",
    "separator",
    "scroll-up-button",
    "scroll-down-button",
];

/// 選択インジケータ（`item-indicator`）の配置軸（イシュー #3124）。
///
/// `End`（既定）は項目右端固定の既存レイアウトのまま variant class を
/// 一切出さない。`Start` は項目左端へ寄せ、非選択項目のテキスト開始位置と
/// 揃える（モジュール rustdoc「選択インジケータ位置（イシュー #3124）」
/// 節参照）。[`Shape`] と同じく `Default` は実装しない（既定は
/// [`root_with`] の呼び出し側が明示的に `End` を渡す契約、[`root`] が
/// その委譲を担う）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemIndicatorPlacement {
    /// 項目右端（既定、現行レイアウト）。
    End,
    /// 項目左端。非選択項目のテキスト開始位置と揃う。
    Start,
}

impl VariantValue for ItemIndicatorPlacement {
    fn axis(self) -> &'static str {
        "item-indicator-placement"
    }

    fn value(self) -> &'static str {
        match self {
            ItemIndicatorPlacement::End => "end",
            ItemIndicatorPlacement::Start => "start",
        }
    }
}

/// この styled Select の既定 CSS を組み立てる（内部ヘルパ、[`stylesheet`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    SlotRecipe::new("select", SLOTS)
        .base("root", vec![decl("position", "relative")])
        .base(
            "label",
            vec![
                decl("display", "block"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("font-size", "var(--fandhe-font-font-size-sm)"),
                decl("margin-bottom", "var(--fandhe-space-1)"),
            ],
        )
        .base("control", vec![decl("display", "inline-flex")])
        .base(
            "trigger",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("justify-content", "space-between"),
                decl("gap", "var(--fandhe-space-2)"),
                // イシュー #3121: root の `SelectVariant::Subtle` variant が
                // `--fandhe-select-trigger-bg`/`--fandhe-select-trigger-
                // border-color` を上書きすることで trigger を淡色背景化
                // する（`--fandhe-select-trigger-radius` と同型の root →
                // trigger 伝搬イディオム）。フォールバック値は変更前の
                // 固定値と同一のため、variant 未指定時の描画結果はバイト
                // 同一値のまま（モジュール rustdoc「variant 軸（イシュー
                // #3121）」節参照）。
                decl(
                    "background",
                    "var(--fandhe-select-trigger-bg, var(--fandhe-color-bg))",
                ),
                decl("color", "var(--fandhe-color-fg)"),
                decl(
                    "border",
                    "1px solid var(--fandhe-select-trigger-border-color, var(--fandhe-color-border))",
                ),
                // イシュー #3117: root の `Shape::Pill` variant が
                // `--fandhe-select-trigger-radius` を上書きすることで
                // trigger を pill 形状にする（`--fandhe-select-trigger-
                // padding` と同型の root → trigger 伝搬イディオム）。
                // フォールバック値は変更前の固定値と同一のため、shape
                // 未指定時の描画結果はバイト同一値のまま（CSS 出力バイトは
                // この 1 行のみ変わる、モジュール rustdoc「shape 軸
                // （イシュー #3117）」節参照）。
                decl(
                    "border-radius",
                    "var(--fandhe-select-trigger-radius, var(--fandhe-radius-md))",
                ),
                decl(
                    "padding",
                    "var(--fandhe-select-trigger-padding, var(--fandhe-space-2) var(--fandhe-space-3))",
                ),
                decl("cursor", "pointer"),
                hover_bg_muted(),
            ],
        )
        // `base` は同一 slot への複数回登録が許され出力順で連結される
        // （date-picker 1/3、combobox 1/2 と同型のパターン、イシュー #1501）。
        .base(
            "trigger",
            transition_declarations("border-color, background, color", MotionDuration::Fast),
        )
        .base(
            "value-text",
            vec![
                // トリガー幅を超える長い選択値をトリガー内へ収める
                // truncation（参照サイトの valueText 相当、イシュー #1501）。
                // flex 子（`trigger` は `display: flex`）で ellipsis を効かせる
                // には `min-width: 0` の明示が必要（初期値 `auto` のままだと
                // コンテンツ幅ぶん縮まず overflow が発生しない）。
                decl("min-width", "0"),
                decl("white-space", "nowrap"),
                decl("overflow", "hidden"),
                decl("text-overflow", "ellipsis"),
            ],
        )
        .base(
            "indicator",
            vec![
                // `transform: rotate()` を効かせるための display
                // （[`crate::accordion`] の `item-indicator` と同じ根拠、
                // モジュール rustdoc「担当パートの是正」節参照）。
                decl("display", "inline-block"),
                decl("color", "var(--fandhe-color-fg-muted)"),
            ],
        )
        .base(
            "indicator",
            transition_declarations("transform", MotionDuration::Fast),
        )
        .base(
            "positioner",
            vec![
                decl("position", "absolute"),
                decl("top", "100%"),
                decl("left", "0"),
                decl("z-index", "10"),
                decl("margin-top", "var(--fandhe-space-1)"),
            ],
        )
        .base(
            "content",
            vec![
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("border", "1px solid var(--fandhe-color-border)"),
                decl("border-radius", "var(--fandhe-radius-md)"),
                decl("box-shadow", "var(--fandhe-shadow-md)"),
                decl(
                    "padding",
                    "var(--fandhe-select-content-padding, var(--fandhe-space-2))",
                ),
                decl("min-width", "var(--fandhe-reference-width, auto)"),
                // 長いリストのスクロール対応（listbox #1502 見送りを覆す
                // 方針転換、イシュー #2019。listbox（同型の `content`
                // パーツ）が先行実装済みの固定 rem スケールと同じ変数命名
                // 規則（`--fandhe-select-content-max-height`）を踏襲する。
                // `--fandhe-reference-width`/`--fandhe-x`/`--fandhe-y`
                // （wasm positioning 契約、#663）とは独立したプロパティの
                // ため安全に追加できる。モジュール rustdoc「shadcn/ui
                // 突合（イシュー #2019）」節参照）。
                decl("overflow-y", "auto"),
                decl(
                    "max-height",
                    "var(--fandhe-select-content-max-height, 16rem)",
                ),
            ],
        )
        .base(
            "item",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("gap", "var(--fandhe-space-2)"),
                decl(
                    "padding",
                    "var(--fandhe-select-item-padding, var(--fandhe-space-2) var(--fandhe-space-3))",
                ),
                decl("cursor", "pointer"),
                decl("border-radius", "var(--fandhe-radius-sm)"),
                hover_bg_muted(),
            ],
        )
        // `base` は同一 slot への複数回登録が許され出力順で連結されるため、
        // 上記 base ブロックを書き換えずに純追加する（combobox 2/2 #1468 と
        // 同型のパターン、モジュール rustdoc「スタイル調整（#1502）」節参照）。
        .base(
            "item",
            transition_declarations("background, color", MotionDuration::Fast),
        )
        // チェックマーク（item-indicator）を item 末尾へ寄せる。`display` は
        // ここでは宣言しない（headless の非選択時 `hidden` 存在属性による
        // 表示制御と衝突するため、モジュール rustdoc「スタイル調整（#1502）」
        // 節参照）。`item` の `gap` 設定下で項目幅・テキスト長が異なると
        // インジケータ（選択時チェックマーク／非選択時の placement-start
        // 空き枠、イシュー #3124）が flex item として縮小し、テキスト開始
        // 位置の整列が崩れるため `flex-shrink: 0` で縮小を禁止する（旧
        // `item::before` 実装の `flex: none` と同じ根拠）。
        .base(
            "item-indicator",
            vec![decl("margin-left", "auto"), decl("flex-shrink", "0")],
        )
        .base(
            "item-group-label",
            vec![
                decl("color", "var(--fandhe-color-fg-muted)"),
                decl("font-size", "var(--fandhe-font-font-size-xs)"),
                decl("padding", "var(--fandhe-space-2) var(--fandhe-space-3)"),
            ],
        )
        .base(
            "clear-trigger",
            vec![
                decl("cursor", "pointer"),
                decl("color", "var(--fandhe-color-fg-muted)"),
            ],
        )
        .base(
            "hidden-select",
            vec![
                decl("position", "absolute"),
                decl("width", "1px"),
                decl("height", "1px"),
                decl("padding", "0"),
                decl("margin", "-1px"),
                decl("overflow", "hidden"),
                decl("clip", "rect(0, 0, 0, 0)"),
                decl("white-space", "nowrap"),
                decl("border", "0"),
            ],
        )
        // イシュー #2186: separator / scroll-up-button / scroll-down-button
        // の着装。SLOTS 末尾へ追加したため既存 base ブロックの並び順（root 〜
        // hidden-select）は不変であり、golden 上はここに 3 ブロックが
        // 挿入される（純追加原則。モジュール冒頭「Separator / ScrollButton
        // の着装（イシュー #2186）」節参照）。
        .base(
            "separator",
            vec![
                decl("height", "1px"),
                decl("background", "var(--fandhe-color-border-muted)"),
                decl(
                    "margin",
                    "var(--fandhe-space-1) calc(-1 * var(--fandhe-select-content-padding, var(--fandhe-space-2)))",
                ),
                decl("pointer-events", "none"),
            ],
        )
        .base(
            "scroll-up-button",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("justify-content", "center"),
                decl("cursor", "default"),
                decl("padding", "var(--fandhe-space-1) 0"),
                decl(
                    "margin",
                    "0 calc(-1 * var(--fandhe-select-content-padding, var(--fandhe-space-2)))",
                ),
                decl("position", "sticky"),
                decl("top", "0"),
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg-muted)"),
                decl("z-index", "1"),
            ],
        )
        .base(
            "scroll-down-button",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("justify-content", "center"),
                decl("cursor", "default"),
                decl("padding", "var(--fandhe-space-1) 0"),
                decl(
                    "margin",
                    "0 calc(-1 * var(--fandhe-select-content-padding, var(--fandhe-space-2)))",
                ),
                decl("position", "sticky"),
                decl("bottom", "0"),
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg-muted)"),
                decl("z-index", "1"),
            ],
        )
        // イシュー #551 受け入れ条件: `trigger`（開閉）・`item`（選択済み）の見た目の切り替え。
        .state(
            "trigger",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("border-color", "var(--fandhe-color-accent)")],
        )
        .state(
            "item",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("background", "var(--fandhe-color-bg-muted)")],
        )
        // イシュー #643 受け入れ条件: virtual focus の highlight 表示
        // （`item` は実 DOM フォーカスを受けないため `:focus-visible` ではなく
        // `data-highlighted` で表現する。既存の選択済み表示（背景
        // `bg-muted`）とは異なる強度にして視覚的に区別する、モジュール
        // rustdoc 参照）。
        .state(
            "item",
            StateCondition::Attr("data-highlighted"),
            vec![
                decl("background", "var(--fandhe-color-accent)"),
                decl("color", "var(--fandhe-color-accent-fg)"),
            ],
        )
        // イシュー #1502: headless（`crates/headless-ui/src/select.rs::item`）
        // が `aria-disabled` と対で出す `data-disabled` を消費する
        // （combobox 2/2 #1468 と同型）。
        .state(
            "item",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        // イシュー #1502: item の hover 実適用。`StateCondition::Hover` では
        // なく `StateCondition::HoverExceptAttr("data-highlighted")` を使う
        // 理由は combobox 2/2（#1468）と同じ: 素の `Hover` は selector specificity が
        // `[data-highlighted]` より高く、highlight 中の item にポインタが
        // 重なると muted 背景が accent 背景を上書きしコントラストが崩れる
        // ため、highlight 中の item 自体を hover の対象から除外する。
        .state(
            "item",
            StateCondition::HoverExceptAttr("data-highlighted"),
            hover_surface_declarations(),
        )
        // イシュー #643 → #1501 で canonical ヘルパへ置換: `trigger` は
        // キーボード操作時のみのフォーカスリング。select は palette 軸を
        // 持たないため `FocusRingColor::Token`（date-picker 1/3・combobox
        // 1/2 と同じ選択、モジュール rustdoc「担当パートの是正」節参照）。
        .state(
            "trigger",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Outside),
        )
        // イシュー #2019: headless `trigger`（`crates/headless-ui/src/
        // select.rs::state_attrs`）が付与する `data-invalid` を消費する。
        // shadcn/ui は box-shadow リングで invalid を表現するが、本リポジトリ
        // 既存の視覚言語（`input.rs`）に揃えて `border-color` のみとする
        // （モジュール rustdoc「shadcn/ui 突合（イシュー #2019）」節参照）。
        .state(
            "trigger",
            StateCondition::Attr("data-invalid"),
            vec![decl("border-color", "var(--fandhe-color-danger)")],
        )
        // イシュー #2019: 同じく `state_attrs` が付与する `data-readonly` を
        // 消費する（`date_input.rs::segment` と同型の `cursor: default`）。
        // `data-disabled` 規則より前に登録し、両方が真の場合は disabled の
        // `cursor: not-allowed` を後勝ちで優先させる（`date_input.rs`
        // 該当コメントと同じ理由）。
        .state(
            "trigger",
            StateCondition::Attr("data-readonly"),
            vec![decl("cursor", "default")],
        )
        // イシュー #1501: headless `trigger`（`crates/headless-ui/src/
        // select.rs`）が `disabled` 属性と対で付与する `data-disabled` を
        // 消費する（combobox 1/2・date-picker 1/3 と同型）。
        .state(
            "trigger",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        // `control[data-disabled]`（イシュー #2195、Forms 家族横断の
        // disabled 規則。詳細は
        // `docs/design/pre-styled-ui-forms-disabled-required-matrix.md`）:
        // headless（`control`）が `data-disabled` を出すようになった
        // （headless-ui 0.41.0、#1627）。`trigger` という葉パーツが既に
        // `disabled_declarations()` を適用する葉所有型のため、レイアウト
        // のみの `control` は `cursor: not-allowed` のみに留める。
        .state(
            "control",
            StateCondition::Attr("data-disabled"),
            vec![decl("cursor", "not-allowed")],
        )
        // `clear-trigger[data-disabled]`（イシュー #2195）: `clear-trigger`
        // は `trigger` と同格の単独クリック可能な `<button>`（葉）である
        // ため `disabled_declarations()` を適用する。
        .state(
            "clear-trigger",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        // イシュー #1501: trigger の hover 実適用（`--fandhe-hover-bg` の
        // 間接参照経由。`@media (hover: hover)` + `:not([data-disabled])`
        // は `Hover` 側が自動付与する、モジュール rustdoc「担当パートの
        // 是正」節参照）。
        .state(
            "trigger",
            StateCondition::Hover,
            hover_surface_declarations(),
        )
        // イシュー #1501: headless `value_text`（`crates/headless-ui/src/
        // select.rs`）が付与する `data-placeholder-shown` を消費し、
        // プレースホルダ表示中は muted 色にする（editable `preview` の
        // 同属性処理〔`crate::editable`〕と同型）。
        .state(
            "value-text",
            StateCondition::Attr("data-placeholder-shown"),
            vec![decl("color", "var(--fandhe-color-fg-muted)")],
        )
        // イシュー #1501: headless `indicator`（`crates/headless-ui/src/
        // select.rs`）が開閉状態を反映する `data-state` を消費し、開いて
        // いる間はシェブロンを反転させる（accordion `item-indicator` の
        // `data-state="open"` 規則と同型、モジュール rustdoc「担当パート
        // の是正」節参照）。
        .state(
            "indicator",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("transform", "rotate(180deg)")],
        )
        // イシュー #663: wasm 層が `data-positioned` マーカーを付与したら
        // 確定座標（viewport 座標系の `position: fixed`）へ切り替える
        // （[`crate::menu`] と同じ契約、モジュール rustdoc 参照）。
        .state(
            "positioner",
            StateCondition::Attr("data-positioned"),
            vec![
                decl("position", "fixed"),
                decl("top", "0"),
                decl("left", "0"),
                decl("margin-top", "0"),
                decl(
                    "transform",
                    "translate3d(var(--fandhe-x, 0px), var(--fandhe-y, 0px), 0)",
                ),
            ],
        )
        // イシュー #729: `size` variant（root スコープの CSS custom property。
        // Md はフォールバック値と同一の現行外観を維持する）。`--fandhe-reference-width`/
        // `--fandhe-x`/`--fandhe-y`（wasm positioning 契約、#663）には手を
        // 触れない（モジュール rustdoc 参照）。
        .variant(
            Size::Xs,
            "root",
            vec![
                decl("--fandhe-select-trigger-padding", "var(--fandhe-space-0-5) var(--fandhe-space-1)"),
                decl("--fandhe-select-item-padding", "var(--fandhe-space-0-5) var(--fandhe-space-1)"),
                decl("--fandhe-select-content-padding", "var(--fandhe-space-0-5)"),
                decl("--fandhe-select-content-max-height", "8rem"),
            ],
        )
        .variant(
            Size::Sm,
            "root",
            vec![
                decl(
                    "--fandhe-select-trigger-padding",
                    "var(--fandhe-space-1) var(--fandhe-space-2)",
                ),
                decl(
                    "--fandhe-select-item-padding",
                    "var(--fandhe-space-1) var(--fandhe-space-2)",
                ),
                decl("--fandhe-select-content-padding", "var(--fandhe-space-1)"),
                decl("--fandhe-select-content-max-height", "12rem"),
            ],
        )
        .variant(
            Size::Md,
            "root",
            vec![
                decl(
                    "--fandhe-select-trigger-padding",
                    "var(--fandhe-space-2) var(--fandhe-space-3)",
                ),
                decl(
                    "--fandhe-select-item-padding",
                    "var(--fandhe-space-2) var(--fandhe-space-3)",
                ),
                decl("--fandhe-select-content-padding", "var(--fandhe-space-2)"),
                decl("--fandhe-select-content-max-height", "16rem"),
            ],
        )
        .variant(
            Size::Lg,
            "root",
            vec![
                decl(
                    "--fandhe-select-trigger-padding",
                    "var(--fandhe-space-3) var(--fandhe-space-4)",
                ),
                decl(
                    "--fandhe-select-item-padding",
                    "var(--fandhe-space-3) var(--fandhe-space-4)",
                ),
                decl("--fandhe-select-content-padding", "var(--fandhe-space-3)"),
                decl("--fandhe-select-content-max-height", "20rem"),
            ],
        )
        .variant(
            Size::Xl,
            "root",
            vec![
                decl("--fandhe-select-trigger-padding", "var(--fandhe-space-4) var(--fandhe-space-5)"),
                decl("--fandhe-select-item-padding", "var(--fandhe-space-4) var(--fandhe-space-5)"),
                decl("--fandhe-select-content-padding", "var(--fandhe-space-4)"),
                decl("--fandhe-select-content-max-height", "24rem"),
            ],
        )
        // イシュー #3117: 共通 shape 軸。size variant 登録の後に置く（純追加、
        // `Circle` は未登録）。trigger の `border-radius` 行が参照する
        // `--fandhe-select-trigger-radius` を root スコープで上書きする
        // （root → trigger の伝搬は size 軸と同型のイディオム）。
        .variant(
            Shape::Pill,
            "root",
            vec![decl(
                "--fandhe-select-trigger-radius",
                "var(--fandhe-radius-full)",
            )],
        )
        // イシュー #3121: variant 軸。`default_variant` は登録しない
        // （`Outline` のとき class を一切出さず既存出力を不変に保つ、
        // モジュール rustdoc「variant 軸（イシュー #3121）」節参照）。
        .variant(
            SelectVariant::Subtle,
            "root",
            vec![
                decl(
                    "--fandhe-select-trigger-bg",
                    "var(--fandhe-color-bg-subtle)",
                ),
                decl("--fandhe-select-trigger-border-color", "transparent"),
            ],
        )
        // イシュー #3124: 選択インジケータ位置軸。`variant` 軸の後に置く
        // （純追加。`Default` を実装しない [`ItemIndicatorPlacement`] は
        // `Start` のみ登録し `End` は class を出さない、モジュール rustdoc
        // 参照）。root スコープで 3 本の CSS 変数を切り替え、実際の配置は
        // `item-indicator` の state 規則（`[data-state]`/`[hidden]`、下記）
        // が担う（`order` + 空き枠方式、モジュール rustdoc参照）。
        .variant(
            ItemIndicatorPlacement::Start,
            "root",
            vec![
                decl("--fandhe-select-item-indicator-order", "-1"),
                decl("--fandhe-select-item-indicator-margin-left", "0"),
                decl(
                    "--fandhe-select-item-indicator-placeholder-display",
                    "block",
                ),
            ],
        )
        .default_variant(Size::Md)
        // イシュー #2391: `content` へ presence（enter/exit）のフェード +
        // scale トランジションを適用する。duration は select 内の他の
        // トランジション（`trigger`/`indicator`）が軒並み
        // `MotionDuration::Fast` を使う既存の視覚言語に合わせて選ぶ
        // （tooltip/hover_card と同じ選定根拠、上記「presence_transition
        // 適用（イシュー #2391）」節参照）。`content` は `overflow-y: auto`
        // + `max-height`（イシュー #2019）を既に持つが、
        // `presence_transition` が宣言するのは `opacity`/`transform`/
        // `transition-*` のみで交差しないため衝突しない。
        // イシュー #3124: `item-indicator` は選択状態にかかわらず常に
        // `data-state` を持つ（headless `item_indicator` 参照）ため、この
        // 条件を使えば非選択項目（空き枠）にも同じ `order`/`margin-left`
        // が及ぶ。フォールバック値は CSS の初期値（`0`/`auto`）のため、
        // `Start` 未指定時の計算値は変わらない。base ブロックへ混入させ
        // ない（SLOTS 順に出力される base と異なり、state は既存の前半
        // golden を不変に保ったまま純追加できる）。
        .state(
            "item-indicator",
            StateCondition::Attr("data-state"),
            vec![
                decl("order", "var(--fandhe-select-item-indicator-order, 0)"),
                decl(
                    "margin-left",
                    "var(--fandhe-select-item-indicator-margin-left, auto)",
                ),
            ],
        )
        // イシュー #3124: 非選択項目の `item-indicator`（headless が
        // `hidden` 存在属性を付与、上記 state 規則と同じ条件文脈）を
        // `Start` のときだけ不可視の空き枠として表示させる。`display` は
        // 必ず `visibility: hidden` と同じブロックに置く（モジュール
        // rustdoc「既知の制約」節の前段落参照。非選択項目のチェックが
        // 見えてしまう事故を防ぐ）。既定（`End`）はフォールバック `none`
        // のため UA 既定の非表示のまま計算値は変わらない。
        .state(
            "item-indicator",
            StateCondition::Attr("hidden"),
            vec![
                decl(
                    "display",
                    "var(--fandhe-select-item-indicator-placeholder-display, none)",
                ),
                decl("visibility", "hidden"),
            ],
        )
        .presence_transition("content", MotionDuration::Fast)
}

/// この styled Select が生成する静的 CSS 全量を返す（決定的。[`crate::dialog::stylesheet`]
/// と同じ契約）。
#[must_use]
pub fn stylesheet() -> String {
    recipe().css()
}

/// styled root パーツを組み立てる。`size` に応じたクラスを付与する唯一の
/// パーツ（`drop_class_attr` により呼び出し側の `class` は除去してから
/// 合成する）。実体は [`fandhe_frontend_headless_ui::select::root`] へ委譲する。
/// `props`（[`SelectProps`]）は headless 層の `disabled`/`readonly`/
/// `invalid`/`required` 状態束をそのまま透過する（combobox styled `root`
/// と同型、イシュー #1619 参照突合。CSS 側の視覚反映は Themes 側〔#1500
/// 系〕の判断に委ね、本 PR では recipe を変更しない）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::select::{self, OpenState, SelectProps};
/// use fandhe_frontend_pre_styled_ui::Size;
///
/// let node = select::root(Size::Md, OpenState::Open, &SelectProps::default(), vec![], vec![]);
/// assert!(render(&node).contains(r#"data-scope="select" data-part="root""#));
/// ```
#[must_use]
pub fn root<'a>(
    size: Size,
    state: OpenState,
    props: &SelectProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    root_with(
        size,
        None,
        SelectVariant::Outline,
        ItemIndicatorPlacement::End,
        state,
        props,
        attrs,
        children,
    )
}

/// [`root`] の shape / variant / 選択インジケータ位置引数付き版（イシュー
/// #3117、variant はイシュー #3121、item_indicator_placement はイシュー
/// #3124 で追加）。`shape: None` + `SelectVariant::Outline` +
/// `item_indicator_placement: ItemIndicatorPlacement::End` で [`root`] と
/// 完全に同じ出力になる（`crate::layer::layer_with`/`frame_with`〔#2131〕と
/// 同型の `_with` 先例。既存 [`root`] の位置引数シグネチャは変えず後方互換を
/// 保つ）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::select::{self, ItemIndicatorPlacement, OpenState, SelectProps, SelectVariant};
/// use fandhe_frontend_pre_styled_ui::{Shape, Size};
///
/// let node = select::root_with(
///     Size::Md,
///     Some(Shape::Pill),
///     SelectVariant::Subtle,
///     ItemIndicatorPlacement::Start,
///     OpenState::Closed,
///     &SelectProps::default(),
///     vec![],
///     vec![],
/// );
/// let html = render(&node);
/// assert!(html.contains("fd-select--shape-pill"));
/// assert!(html.contains("fd-select--variant-subtle"));
/// assert!(html.contains("fd-select--item-indicator-placement-start"));
/// ```
// イシュー #3124: `item_indicator_placement` 引数の追加で 7→8 引数となった
// （`crates/toggle_group.rs::root` 等の複合部品コンストラクタと同型の
// 許容、位置引数を素直に積む薄い組み立て関数のため分割は行わない）。
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn root_with<'a>(
    size: Size,
    shape: Option<Shape>,
    variant: SelectVariant,
    item_indicator_placement: ItemIndicatorPlacement,
    state: OpenState,
    props: &SelectProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let recipe = recipe();
    let mut selection: Vec<(&str, &str)> = vec![("size", size.value())];
    if let Some(shape) = shape {
        selection.push(("shape", shape.value()));
    }
    if variant != SelectVariant::Outline {
        selection.push(("variant", variant.value()));
    }
    if item_indicator_placement == ItemIndicatorPlacement::Start {
        selection.push((
            "item-indicator-placement",
            ItemIndicatorPlacement::Start.value(),
        ));
    }
    let class = recipe.variant_classes(&selection);
    let mut merged: Vec<(&str, &str)> = vec![("class", class.as_str())];
    merged.extend(drop_class_attr(attrs));
    fandhe_frontend_headless_ui::select::root(state, props, merged, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;
    use fandhe_frontend_headless_ui::state::OpenState;

    /// `css` 中で `selector_with_brace`（例: `"...[data-disabled] {"`）から
    /// 対応する `}` までの本文を抜き出す（イシュー #2195 の
    /// `control_and_clear_trigger_consume_data_disabled_per_forms_matrix`
    /// テスト専用ヘルパ。`date_picker.rs`/`combobox.rs` の同名ヘルパと同型）。
    fn extract_block<'a>(css: &'a str, selector_with_brace: &str) -> &'a str {
        let block_start = css
            .find(selector_with_brace)
            .unwrap_or_else(|| panic!("selector not found: {selector_with_brace}, css={css}"));
        let body_start = block_start + selector_with_brace.len();
        let body_end = css[body_start..]
            .find('}')
            .map(|offset| body_start + offset)
            .unwrap_or_else(|| panic!("unterminated block for {selector_with_brace}"));
        &css[body_start..body_end]
    }

    #[test]
    fn stylesheet_is_deterministic_and_targets_data_scope_selectors() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        assert!(a.contains(r#"[data-scope="select"][data-part="trigger"]"#));
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let css = stylesheet();
        assert!(!css.contains("</style"));
        assert!(!css.contains('<'));
    }

    #[test]
    fn hidden_select_is_visually_hidden_and_positioner_is_absolute() {
        // hidden-select が視覚的に隠され、positioner がオーバーレイ配置に
        // なっていることを固定する。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="hidden-select"]"#));
        assert!(css.contains("clip: rect(0, 0, 0, 0);"));
        assert!(css.contains(r#"[data-scope="select"][data-part="positioner"]"#));
        assert!(css.contains("position: absolute;"));
    }

    #[test]
    fn root_provides_containing_block_for_positioner() {
        // `control` と `positioner` は headless
        // `root` の下の兄弟要素であり、`control` は `positioner` の祖先には
        // なれない。そのため `position: relative` は共通祖先である `root`
        // に付与されていることを固定する（`control` への誤付与への回帰防止）。
        let css = stylesheet();
        assert!(css
            .contains("[data-scope=\"select\"][data-part=\"root\"] {\n  position: relative;\n}\n"));
    }

    #[test]
    fn reexported_root_renders_with_headless_anatomy_attrs() {
        let html = render(&root(
            Size::Md,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="select""#));
        assert!(html.contains(r#"data-part="root""#));
    }

    // --- イシュー #729: size variant ---

    #[test]
    fn size_variant_appends_single_class_to_root_and_drops_caller_class() {
        for size in [Size::Xs, Size::Sm, Size::Md, Size::Lg, Size::Xl] {
            let html = render(&root(
                size,
                OpenState::Closed,
                &SelectProps::default(),
                vec![("class", "attacker")],
                vec![],
            ));
            let expected_class = format!("fd-select--size-{}", size.value());
            assert!(html.contains(&expected_class), "html={html}");
            assert!(!html.contains("attacker"));
            assert_eq!(html.matches("class=\"").count(), 1);
        }
    }

    // --- イシュー #3117: shape 軸 ---

    #[test]
    fn root_output_is_unchanged_when_shape_is_none() {
        let via_root = render(&root(
            Size::Md,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        let via_root_with = render(&root_with(
            Size::Md,
            None,
            SelectVariant::Outline,
            ItemIndicatorPlacement::End,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert_eq!(via_root, via_root_with);
        assert!(!via_root.contains("fd-select--shape"));
        assert!(!via_root.contains("fd-select--variant"));
        assert!(!via_root.contains("fd-select--item-indicator-placement"));
    }

    #[test]
    fn root_with_shape_pill_appends_shape_class() {
        let html = render(&root_with(
            Size::Md,
            Some(Shape::Pill),
            SelectVariant::Outline,
            ItemIndicatorPlacement::End,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains("fd-select--shape-pill"));
        assert!(!html.contains("fd-select--item-indicator-placement"));
    }

    // --- イシュー #3124: item-indicator-placement 軸 ---

    #[test]
    fn root_with_item_indicator_placement_start_appends_class() {
        let html = render(&root_with(
            Size::Md,
            None,
            SelectVariant::Outline,
            ItemIndicatorPlacement::Start,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains("fd-select--item-indicator-placement-start"));
    }

    #[test]
    fn stylesheet_contains_item_indicator_placement_start_blocks() {
        let css = stylesheet();
        // root variant（3 本の CSS 変数切り替え）。
        assert!(css.contains(
            r#"[data-scope="select"][data-part="root"].fd-select--item-indicator-placement-start {"#
        ));
        assert!(css.contains("--fandhe-select-item-indicator-order: -1;"));
        assert!(css.contains("--fandhe-select-item-indicator-margin-left: 0;"));
        assert!(css.contains("--fandhe-select-item-indicator-placeholder-display: block;"));
        // state 規則（item-indicator は `[data-state]`・`[hidden]` の 2 件）。
        let order_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="item-indicator"][data-state] {"#,
        );
        assert!(order_block.contains("order: var(--fandhe-select-item-indicator-order, 0);"));
        assert!(order_block
            .contains("margin-left: var(--fandhe-select-item-indicator-margin-left, auto);"));
        let hidden_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="item-indicator"][hidden] {"#,
        );
        assert!(hidden_block
            .contains("display: var(--fandhe-select-item-indicator-placeholder-display, none);"));
        assert!(hidden_block.contains("visibility: hidden;"));
    }

    #[test]
    fn item_padding_is_untouched_by_item_indicator_placement_axis() {
        // `order` + 空き枠方式は絶対配置も疑似要素も使わないため、`item` の
        // 余白を決める既存宣言（`--fandhe-select-item-padding` 参照の
        // `padding` のみ）は一切変更されない（モジュール rustdoc 参照）。
        let css = stylesheet();
        assert!(!css.contains("padding-inline"), "css={css}");
        assert!(!css.contains("padding-left"), "css={css}");
        assert!(!css.contains("padding-right"), "css={css}");
        let item_paddings: Vec<&str> = css
            .split("}\n")
            .filter(|block| block.contains(r#"[data-part="item"]"#))
            .flat_map(|block| block.lines())
            .filter(|line| line.trim_start().starts_with("padding"))
            .collect();
        assert_eq!(
            item_paddings,
            vec!["  padding: var(--fandhe-select-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));"]
        );
    }

    #[test]
    fn item_indicator_base_block_is_unchanged_by_item_indicator_placement_axis() {
        // 既存 base ブロック（#1502 の `margin-left: auto;` + #3124 レビュー
        // 指摘対応の `flex-shrink: 0;`）は item-indicator-placement 軸の
        // 追加（state 側で配置）によって変化しない（モジュール rustdoc 参照）。
        let css = stylesheet();
        let block = extract_block(
            &css,
            "[data-scope=\"select\"][data-part=\"item-indicator\"] {",
        );
        assert_eq!(block.trim(), "margin-left: auto;\n  flex-shrink: 0;");
    }

    #[test]
    fn item_indicator_hidden_display_and_visibility_share_the_same_block() {
        // 不変条件（モジュール rustdoc「既知の制約」節参照）: 非選択項目の
        // `item-indicator` へ `display` を宣言するブロックは必ず
        // `visibility: hidden` も同時に持つ。これが崩れると `Start` の
        // 空き枠が可視のチェックマークとして露出してしまう。
        let css = stylesheet();
        let hidden_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="item-indicator"][hidden] {"#,
        );
        assert!(hidden_block.contains("display:"));
        assert!(hidden_block.contains("visibility: hidden;"));
    }

    // --- イシュー #3121: variant 軸 ---

    #[test]
    fn root_with_outline_variant_emits_no_variant_class() {
        // `default_variant` を登録していないため、`Outline`（既定）のとき
        // `variant` axis 自体が不在として扱われ class が一切出ない
        // （モジュール rustdoc「variant 軸（イシュー #3121）」節参照）。
        let html = render(&root_with(
            Size::Md,
            None,
            SelectVariant::Outline,
            ItemIndicatorPlacement::End,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(!html.contains("fd-select--variant"));
    }

    #[test]
    fn root_with_subtle_variant_appends_variant_class() {
        let html = render(&root_with(
            Size::Md,
            None,
            SelectVariant::Subtle,
            ItemIndicatorPlacement::End,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains("fd-select--variant-subtle"));
    }

    #[test]
    fn root_with_pill_and_subtle_combine_both_classes() {
        let html = render(&root_with(
            Size::Md,
            Some(Shape::Pill),
            SelectVariant::Subtle,
            ItemIndicatorPlacement::End,
            OpenState::Closed,
            &SelectProps::default(),
            vec![],
            vec![],
        ));
        assert!(html.contains("fd-select--shape-pill"));
        assert!(html.contains("fd-select--variant-subtle"));
    }

    #[test]
    fn subtle_variant_declares_trigger_bg_and_border_color_vars_on_root() {
        let css = stylesheet();
        let root_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="root"].fd-select--variant-subtle {"#,
        );
        assert!(root_block.contains("--fandhe-select-trigger-bg: var(--fandhe-color-bg-subtle);"));
        assert!(root_block.contains("--fandhe-select-trigger-border-color: transparent;"));
    }

    #[test]
    fn trigger_background_and_border_reference_variant_vars_with_fallback() {
        let css = stylesheet();
        let trigger_start = css
            .find(r#"[data-scope="select"][data-part="trigger"] {"#)
            .expect("trigger base rule must exist");
        let trigger_block_end = css[trigger_start..]
            .find("}\n")
            .map(|idx| trigger_start + idx)
            .expect("trigger base rule must be closed");
        let trigger_block = &css[trigger_start..trigger_block_end];
        assert!(trigger_block
            .contains("background: var(--fandhe-select-trigger-bg, var(--fandhe-color-bg));"));
        assert!(trigger_block.contains(
            "border: 1px solid var(--fandhe-select-trigger-border-color, var(--fandhe-color-border));"
        ));
    }

    #[test]
    fn default_variant_is_md_and_matches_pre_729_fallback() {
        // Md はフォールバック値と同一の現行外観を維持する（不変条件）。
        let css = stylesheet();
        assert!(css.contains(
            "padding: var(--fandhe-select-trigger-padding, var(--fandhe-space-2) var(--fandhe-space-3));"
        ));
        assert!(css.contains(
            "padding: var(--fandhe-select-item-padding, var(--fandhe-space-2) var(--fandhe-space-3));"
        ));
        assert!(
            css.contains("padding: var(--fandhe-select-content-padding, var(--fandhe-space-2));")
        );
    }

    #[test]
    fn stylesheet_links_data_state_to_style_open() {
        // イシュー #551 受け入れ条件: 「headless 層の data-state とスタイルの
        // 連動テスト（[data-state='open'] セレクタ等）」を固定する。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="trigger"][data-state="open"]"#));
        assert!(css.contains(r#"[data-scope="select"][data-part="item"][data-state="open"]"#));
    }

    #[test]
    fn ssr_and_hydration_round_trip_via_reexported_select_state_machine() {
        // イシュー #551 受け入れ条件: 「SSR / hydration 両経路の動作確認」を
        // headless `Select`（イシュー #729 により本モジュールから再エクスポート
        // しないため、エスケープハッチ経由で直接 import する。モジュール
        // 冒頭の rustdoc「選択的 re-export」節参照）経由で固定する。
        use fandhe_frontend_headless_ui::select::Select;
        use fandhe_frontend_interactive::{dispatch, render_for_hydration, Hydrate};

        let mut s = Select::default();
        assert_eq!(s.open_state(), OpenState::Closed);

        let ssr_html = render(&s.root(&SelectProps::default(), vec![], vec![]));
        assert!(ssr_html.contains(r#"data-state="closed""#));

        assert!(dispatch(&mut s, "open", ""));
        let hydrate_html = render(&render_for_hydration(&s));
        assert!(hydrate_html.contains("data-hydrate-"));

        let restored = Select::from_hydration_attrs(&s.hydration_attrs()).unwrap();
        assert_eq!(restored.open_state(), OpenState::Open);
    }

    #[test]
    fn item_highlighted_attr_is_styled_and_trigger_has_focus_visible_ring() {
        // イシュー #643 受け入れ条件: virtual focus の highlight 表示
        // （`data-highlighted`）とキーボード操作系属性（`:focus-visible`）が
        // recipe 経由で反映されることを固定する。イシュー #1501 で
        // `trigger` の focus ring を canonical ヘルパ
        // （[`crate::recipe::focus_ring_declarations`]）へ置換したため、
        // 期待値をトークン参照形へ更新した。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="item"][data-highlighted] {"#));
        assert!(css.contains(r#"[data-scope="select"][data-part="trigger"]:focus-visible {"#));
        assert!(css.contains(
            "outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));"
        ));
    }

    // --- イシュー #1501: trigger / value-text / indicator のスタイル調整 ---

    #[test]
    fn trigger_border_radius_uses_radius_md_token() {
        // radius トークン化（外観不変、date-picker 1/3 と同じ判断）。
        // `content`/`item`（2/2・#1502 の担当）は本イシューの対象外のため
        // 生リテラルのまま残り得る点に注意し、`trigger` ブロックのみを
        // 切り出して検証する。
        let css = stylesheet();
        let trigger_start = css
            .find(r#"[data-scope="select"][data-part="trigger"] {"#)
            .expect("trigger base rule must exist");
        let trigger_block_end = css[trigger_start..]
            .find(
                "}
",
            )
            .map(|idx| trigger_start + idx)
            .expect("trigger base rule must be closed");
        let trigger_block = &css[trigger_start..trigger_block_end];
        // イシュー #3117: フォールバック値として `--fandhe-radius-md` を
        // 保つ既存契約はそのまま、直接参照から
        // `var(--fandhe-select-trigger-radius, ...)` 経由へ変わった
        // （shape 軸が root スコープでこの CSS 変数を上書きする）。
        assert!(trigger_block.contains(
            "border-radius: var(--fandhe-select-trigger-radius, var(--fandhe-radius-md));"
        ));
        assert!(!trigger_block.contains("border-radius: 0.375rem;"));
    }

    #[test]
    fn trigger_disabled_attr_is_styled() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="trigger"][data-disabled] {"#));
        assert!(css.contains("opacity: 0.5;"));
        assert!(css.contains("cursor: not-allowed;"));
    }

    #[test]
    fn control_and_clear_trigger_consume_data_disabled_per_forms_matrix() {
        // イシュー #2195（Forms 家族横断の disabled 規則、R1「opacity 単一
        // 階層」）: `trigger` が opacity を所有する葉所有型のため `control`
        // は `cursor: not-allowed` のみ、`clear-trigger` は `trigger` と
        // 同格の葉として `disabled_declarations()` を適用する。
        let css = stylesheet();
        let control_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="control"][data-disabled] {"#,
        );
        assert!(
            !control_block.contains("opacity"),
            "control[data-disabled] must not own opacity: {control_block}"
        );
        assert!(control_block.contains("cursor: not-allowed"));

        let clear_trigger_block = extract_block(
            &css,
            r#"[data-scope="select"][data-part="clear-trigger"][data-disabled] {"#,
        );
        assert!(clear_trigger_block.contains("opacity: 0.5"));
        assert!(clear_trigger_block.contains("cursor: not-allowed"));
    }

    #[test]
    fn trigger_hover_rule_is_scoped_to_hover_capable_devices_and_excludes_disabled() {
        // `StateCondition::Hover` は `@media (hover: hover)` 配下へ集約され
        // `:not([data-disabled])` を自動付与する（`crate::recipe` 契約、
        // モジュール rustdoc「担当パートの是正」節参照）。
        let css = stylesheet();
        assert!(css.contains("@media (hover: hover)"));
        assert!(css
            .contains(r#"[data-scope="select"][data-part="trigger"]:hover:not([data-disabled])"#));
        assert!(css.contains("background: var(--fandhe-hover-bg);"));
    }

    #[test]
    fn trigger_has_transition_declarations() {
        let css = stylesheet();
        assert!(css.contains("transition-property: border-color, background, color;"));
    }

    #[test]
    fn value_text_truncates_and_reflects_placeholder_shown() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="value-text"] {"#));
        assert!(css.contains("white-space: nowrap;"));
        assert!(css.contains("overflow: hidden;"));
        assert!(css.contains("text-overflow: ellipsis;"));
        assert!(css.contains(
            r#"[data-scope="select"][data-part="value-text"][data-placeholder-shown] {"#
        ));
        assert!(css.contains("color: var(--fandhe-color-fg-muted);"));
    }

    #[test]
    fn indicator_rotates_when_open() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="select"][data-part="indicator"] {"#));
        assert!(css.contains("display: inline-block;"));
        assert!(
            css.contains(r#"[data-scope="select"][data-part="indicator"][data-state="open"] {"#)
        );
        assert!(css.contains("transform: rotate(180deg);"));
    }

    #[test]
    fn content_min_width_consumes_fandhe_reference_width_css_var() {
        // イシュー #643 受け入れ条件: `--fandhe-reference-width` を CSS
        // 継承で消費する sameWidth 相当のスタイルが反映されることを固定する
        // （SSR 静的表示では auto へフォールバックし従来の見た目を維持する）。
        let css = stylesheet();
        assert!(css.contains("min-width: var(--fandhe-reference-width, auto);"));
    }

    #[test]
    fn positioner_switches_to_fixed_geometry_when_data_positioned_marker_is_present() {
        // イシュー #663 受け入れ条件: wasm 層が付与する `data-positioned`
        // マーカーが立っているときのみ、positioner が確定座標（viewport
        // 座標系の `position: fixed`）へ切り替わることをゴールデンで固定する。
        let css = stylesheet();
        assert!(css.contains(
            "[data-scope=\"select\"][data-part=\"positioner\"][data-positioned] {\n  \
             position: fixed;\n  \
             top: 0;\n  \
             left: 0;\n  \
             margin-top: 0;\n  \
             transform: translate3d(var(--fandhe-x, 0px), var(--fandhe-y, 0px), 0);\n\
             }\n"
        ));
    }

    #[test]
    fn positioner_base_rule_keeps_static_ssr_fallback_geometry() {
        // イシュー #663: `data-positioned` マーカー不在（SSR 静的表示・wasm
        // 未稼働）では従来どおり absolute + ローカル座標系のままであることの
        // 回帰固定。
        let css = stylesheet();
        assert!(css.contains("position: absolute;"));
        assert!(css.contains("top: 100%;"));
    }

    #[test]
    fn select_stylesheet_never_consumes_fandhe_arrow_geometry() {
        // イシュー #663: Select は `PositionedKind::has_arrow() == false`
        // （ADR §4.2）のため arrow ジオメトリ変数を一切消費しないことを固定する。
        let css = stylesheet();
        assert!(!css.contains("--fandhe-arrow-"));
    }

    #[test]
    fn position_geometry_var_references_never_lack_an_explicit_fallback() {
        // fail-closed 回帰（イシュー #663 §5 手順 6）: 本イシューが導入する
        // 位置ジオメトリ変数（`--fandhe-x`/`--fandhe-y`）への参照はすべて
        // 明示フォールバック値を持つ（裸の `var(--x)` 禁止）。変数未定義
        // （SSR・wasm 失敗時）でも表示が壊れないことを保証する（テーマ
        // トークン系の `--fandhe-color-*` 等はフォールバック不要の常時
        // 定義済み変数のため対象外とする）。
        let css = stylesheet();
        for marker in ["var(--fandhe-x", "var(--fandhe-y"] {
            for (idx, _) in css.match_indices(marker) {
                let close = css[idx..]
                    .find(')')
                    .expect("every var( occurrence must be closed within the stylesheet");
                let inside = &css[idx + "var(".len()..idx + close];
                assert!(
                    inside.contains(','),
                    "var() reference without an explicit fallback found: var({inside})"
                );
            }
        }
    }
}
