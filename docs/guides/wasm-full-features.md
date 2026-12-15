# wasm-full feature 選択ガイド

本ドキュメントはイシュー #2330 を契機に作成しました。`fandhe-frontend-wasm-full`
（イシュー #2326/#2327）が持つ 2 軸の Cargo feature（配線群別 33 件・
scope 別 16 件、いずれも既定 on。このほか別枠 9 件と `owned-dom`〔§15〕
も既定 on で、既定の合計は 59 件）と、`fandhe-frontend-dist-server`
（イシュー #2329）が配布する最小構成を、利用者向けに一箇所へ集約します。
機械可読な一次情報（対応表そのもの）は `crates/wasm-full/src/lib.rs`
クレート doc・`crates/wasm-full/Cargo.toml` の `[features]` 直前コメント
であり、本書はそれを利用者の目的別に読みやすく再構成したものです。

## 1. 対象読者

- `fandhe-frontend-wasm-full` を直接依存に持つアプリ（`examples/interactive-view-transitions`
  のように `default-features = false` で必要な feature だけを選びたい利用者）
- `fandhe-frontend-dist-server` を利用し、配布 WASM に含まれる部品を把握
  したい利用者（`examples/dist-server-docker` 相当）

## 2. feature の 2 軸と既定 on

`fandhe-frontend-wasm-full` の feature は独立した 2 軸に分かれます。

- **配線群別 feature**（イシュー #2326）: `Runtime::mount`/`hydrate` が呼ぶ
  `wire_*` 呼び出し 1 件を feature 1 件でゲートします。off にすると、その
  配線自体が `mount`/`hydrate` から呼ばれなくなります。
- **scope feature**（イシュー #2327）: `keynav::wire_keynav` 内部の
  `match scope` 分岐（部品ごとの 1 arm）と `headless::MAPPING_TABLE` の
  該当行を feature 1 件でゲートします。off にすると、`keynav::wire_keynav`
  自体は呼ばれ続けますが、その部品のキーボード操作・クリック配線のみが
  失われます。

両軸は独立しているため、部品ごとに次の組み合わせを選べます。

- **クリック操作のみで良い** = 当該 scope feature のみを有効にする
  （`keynav` は off のままで良い）
- **キーボード操作も使う** = `keynav` feature + 当該 scope feature の両方
  を有効にする

いずれも既定はすべて on（`default-features = false` を指定しない限り、
既存の挙動は変わりません）。

## 3. 配線群別 feature 対応表（イシュー #2326、0.19.0 で追加）

| 配線 | feature |
|---|---|
| `events::wire_events` | ゲートしない（`data-action` 委譲、全構成必須） |
| `keynav::wire_readonly_click_guard` | ゲートしない（readonly RadioGroup の click capture 保護） |
| `Runtime::wire_headless` | ゲートしない（`headless::MAPPING_TABLE` 全行のクリック dispatch） |
| `keynav::wire_keynav` | `keynav` |
| `focus_visible::wire_focus_visible` | `focus-visible` |
| `Runtime::wire_avatar` | `avatar` |
| `Runtime::wire_clipboard` | `clipboard` |
| `Runtime::wire_timer` | `timer` |
| `Runtime::wire_angle_slider` | `angle-slider` |
| `Runtime::wire_splitter` | `splitter` |
| `Runtime::wire_signature_pad` | `signature-pad` |
| `Runtime::wire_number_input` | `number-input` |
| `Runtime::wire_pin_input` | `pin-input` |
| `Runtime::wire_command` | `command` |
| `Runtime::wire_sidebar` | `sidebar` |
| `Runtime::wire_chart` | `chart` |
| `Runtime::wire_chart_range` | `chart-range` |
| `Runtime::wire_questionnaire` | `questionnaire` |
| `Runtime::wire_message_scroller` | `message-scroller` |
| `Runtime::wire_data_table` | `data-table` |
| `Runtime::wire_in_view` | `in-view` |
| `Runtime::wire_gesture` | `gesture` |
| `Runtime::wire_scroll_driver` | `scroll-driver` |
| `Runtime::wire_drag_gesture` | `drag-gesture` |
| `Runtime::wire_confetti` | `confetti` |
| `Runtime::wire_svg_path` | `svg-path` |
| `Runtime::wire_hold_to_confirm` | `hold-to-confirm` |
| `Runtime::wire_add_to_basket` | `add-to-basket` |
| `Runtime::wire_magnetic` | `magnetic` |
| `Runtime::wire_carousel_motion` | `carousel-motion` |
| `Runtime::wire_count_up` | `count-up` |
| `Runtime::wire_keydown` | `action-keydown` |
| `Runtime::wire_text_animation` | `text-animation` |
| `Runtime::wire_ticker` | `ticker` |
| `Runtime::wire_cursor` | `cursor` |

`cursor` feature（0.36.0 で追加、イシュー #2542）は `scroll-driver`/
`confetti`/`hold-to-confirm`/`magnetic`/`text-animation` と同型（配線群かつ
`dep:fandhe-frontend-animation` 有効化）で、カスタムカーソル要素
（`data-fandhe-cursor` opt-in）をポインタに spring で追従させます。hover 対象
（`data-fandhe-cursor-target`）の `data-*` 値をカーソル要素へ写してバリアント
切替・ラベル表示を行い、`data-fandhe-cursor-target-magnetic` 付き対象では
中心へ吸着します。`fandhe-frontend-animation::cursor::CursorAnimator` が
spring 演算・rAF 駆動・DOM 書き込みを担い、`prefers-reduced-motion: reduce`・
`pointer: coarse` のいずれかが真なら配線自体を行いません。

`magnetic` feature（0.31.0 で追加、イシュー #2550）は `scroll-driver`/
`confetti`/`hold-to-confirm` と同型（配線群かつ
`dep:fandhe-frontend-animation` 有効化）で、ポインタに追従して吸い付く
CTA ボタン（`data-fandhe-magnetic` opt-in）のオフセットを
`fandhe-frontend-animation::magnetic::compute_pull`/`write_offset` で
計算・書き込みます。rAF ループ・spring 計算は使わず、`pointermove` ごとに
直接 CSS カスタムプロパティ（`--fandhe-motion-magnetic-x`/`-y`）へ書き込み、
実際の追従感は既存の CSS motion トークンによる `transition` へ委ねる設計
です（`crates/frontend-animation/src/magnetic.rs` モジュール doc参照）。

`count-up` feature（0.36.0 で追加、イシュー #2539）は `magnetic`/
`hold-to-confirm` と同型（配線群かつ `dep:fandhe-frontend-animation` 有効化）
で、stat の数値表示（`data-fandhe-count-up` opt-in）を 0 から目標値へ
補間しながら `textContent` へ書き込みます。整形済み文字列の書式（桁区切り・
prefix/suffix）を保存したまま数値部分だけを補間する
`fandhe-frontend-animation::count_up::NumberText`/`start` を消費し、
本 feature 自体は候補収集・トリガー判定（マウント時 / `data-fandhe-
count-up-trigger="in-view"`）・`MutationObserver` による外部更新の再補間
起動のみを担います（`crates/wasm-full/src/count_up.rs` モジュール doc
参照）。

`action-keydown` feature（0.43.0 で追加、イシュー #3754）は追加依存を持たない
配線群で、`data-action-keydown`（action 名）・`data-keys`（対象キー）を持つ要素
（またはその祖先）で押されたキーを `Component` の action として dispatch します。
`Runtime::mount`/`hydrate` の最後の配線として登録されるため、部品専用の keydown
配線が `preventDefault` したキーはそちらが優先されます。`preventDefault()` は
`data-keydown-prevent-default` の opt-in があるときだけ呼びます。IME 変換中は
action になりません。押しっぱなしの自動リピートを無視したい要素には
`data-keydown-ignore-repeat`（空文字列または `true`、0.44.0 で追加、イシュー #3763）を
付けます。2 回目以降の keydown（`KeyboardEvent.repeat`）だけ dispatch せず、最初の
keydown は通ります。`data-keydown-prevent-default` も付けていれば repeat 中も
`preventDefault()` は維持されます。属性なしの挙動は従来どおりです。
ペイロードは、要素に `data-payload` を付ければ click と同じ値になります（0.45.0 で追加、
イシュー #3764）。付けない場合は従来どおりキーの正規トークン（例: `Control+Enter`）で、
付けるとキー情報は payload に入りません。
document/window に登録される部品の keydown とは排他になります（0.46.0 で追加、
イシュー #3768）。overlay（`OverlayCloseController`）の Escape（最上位が
`close_on_escape` のとき）、sidebar の Cmd/Ctrl+B（有効な trigger/rail があるとき）と
Escape（モバイル drawer または開いている menu-button tooltip があるとき）、command の
Ctrl/Cmd+K（Shift・Alt なし、有効な dialog があるとき）では、部品が消費するため汎用
action は見送られ（`preventDefault()` も呼ばれません）、部品だけが動きます。部品が消費しない
状況（overlay が閉じている・最上位が opt-out・trigger が無効・dialog がない等）や、
`OverlayCloseController` を使わない構成では従来どおり汎用 action が動きます。
`entry.rs` の参照実装（`mount`/`hydrate`）は `Runtime::mount`/`hydrate` を呼ぶため、
この配線は追加コードなしで有効になります（`AppState` では `increment` 等に加え、
`data-payload` を付ければ `set_draft`・`remove_item` も keydown で使えます）。
詳細は `docs/design/wasm-full-architecture.md` §40.5・§41 を参照してください。

`text-animation` feature（0.35.0 で追加、イシュー #2532）は `scroll-driver`/
`confetti`/`hold-to-confirm`/`magnetic` と同型（配線群かつ
`dep:fandhe-frontend-animation` 有効化）で、`data-fandhe-typewriter`/
`data-fandhe-scramble` opt-in 要素の `.fd-text-reveal__display` 子要素へ
`fandhe-frontend-animation::text_animation::play_typewriter`/
`play_scramble`（`AnimationLoop`/`RafDriver` を消費）で 1 文字送り・乱数
置換のフレームを毎フレーム書き込みます。split-text reveal（`chars`/
`words`）は SSR + CSS `@keyframes` のみで完結する
`fandhe_frontend_pre_styled_ui::text_reveal`（`motion` feature）側の責務
であり、本 feature の対象外です。

`ticker` feature（0.36.0 で追加、イシュー #2540）は `magnetic` と同型
（配線群かつ `dep:fandhe-frontend-animation` 有効化）で、marquee の JS
駆動拡張（実測に基づく複製数決定・rAF による offset 前進・hover/scroll
速度連動）を `data-fandhe-ticker` opt-in 要素へ配線します。純計算・DOM
駆動は `fandhe-frontend-animation::ticker::Ticker` の責務であり、本
feature は opt-in 要素の走査・イベント委譲・`prefers-reduced-motion`
判定のみを担います（`crates/wasm-full/src/ticker.rs` モジュール doc
参照）。

`carousel-motion` feature（0.36.0 で追加、イシュー #2541）も同型で、
`data-fandhe-carousel-drag` opt-in root 配下の `item-group` へのポインタ
ドラッグを `fandhe-frontend-animation::carousel::CarouselTrack`（spring
スナップ + `AnimationLoop`/`RafDriver`）で追従させ、release 後に `"goto"`
を dispatch します。coverflow 3D 表示（CSS のみ）は
`fandhe_frontend_pre_styled_ui::carousel_motion`（`motion` feature）側の
責務であり、本 feature とは独立です。

`magnetic` feature（0.31.0 で追加、イシュー #2550）は `scroll-driver`/
`confetti`/`hold-to-confirm` と同型（配線群かつ
`dep:fandhe-frontend-animation` 有効化）で、ポインタに追従して吸い付く
CTA ボタン（`data-fandhe-magnetic` opt-in）のオフセットを
`fandhe-frontend-animation::magnetic::compute_pull`/`write_offset` で
計算・書き込みます。rAF ループ・spring 計算は使わず、`pointermove` ごとに
直接 CSS カスタムプロパティ（`--fandhe-motion-magnetic-x`/`-y`）へ書き込み、
実際の追従感は既存の CSS motion トークンによる `transition` へ委ねる設計
です（`crates/frontend-animation/src/magnetic.rs` モジュール doc参照）。

`hold-to-confirm` feature（0.30.0 で追加、イシュー #2538）は `scroll-driver`/
`confetti` と同型（配線群かつ `dep:fandhe-frontend-animation` 有効化）で、
`fandhe-frontend-animation` の `AnimationLoop`/`RafDriver`/`DomTarget`
（#2403/#2517）を消費して長押し確定ボタンの進行度を毎フレーム DOM へ
書き込みます。`add-to-basket` feature（同 0.30.0、同イシュー）は
`data-state` 状態機械 + タイマーのみで完結し（`headless_clipboard.rs` と
同型のパターン）、`fandhe-frontend-animation` への依存追加は伴いません。

`scroll-driver` feature（0.27.0 で追加、イシュー #2521）は配線群別
feature でありながら `fandhe-frontend-animation` を optional 依存として
有効化する初めての feature です（`animation-driver`/`animate` は別枠・
非配線の feature、`scroll-driver` は配線群かつ optional dep 有効化という
新パターン）。`drag-gesture` feature・`confetti` feature（マージコミット
注記: 両者はそれぞれ独立に 0.28.0 へ到達したのち衝突し、`.claude/rules/
coding-rust.md` #638 条項に従い +1 して 0.29.0 で合流、イシュー
#2535/#2533）も `scroll-driver` と同型（配線群かつ optional dep 有効化）
です。`drag-gesture` は pointer capture ベースの汎用ドラッグ
（`drag_gesture` モジュール）を配線し、
`fandhe_frontend_animation::drag::DragController` の軸制約・範囲クランプ・
離脱速度推定・spring 復帰を pointer/keyboard イベントへ繋ぎます。
`confetti` は `wasm-full` が canvas 系 web-sys feature
（`CanvasRenderingContext2d`/`HtmlCanvasElement`）を一切追加しません
（`fandhe-frontend-animation::confetti::fire` が `web_sys::Element` を
受け取り、canvas への cast は `fandhe-frontend-animation` 側で完結する
設計。SignaturePad 由来の「canvas を使わない」方針を維持）。`svg-path`
feature（0.32.0 で追加、イシュー #2519）も `scroll-driver`/`confetti` と
同型（配線群かつ `dep:fandhe-frontend-animation` 有効化）です。全長取得
（`getTotalLength()`）・`stroke-dasharray`/`stroke-dashoffset` の初期値
計算・WAAPI 呼び出しはいずれも `fandhe-frontend-animation::svg_path` の
責務であり、`wasm-full` 側は `[data-fandhe-svg-path-draw]` 要素の走査・
呼び出し配線のみを担います（duration/easing 等のカスタマイズは扱わない
固定既定値のみ）。

0.29.0（イシュー #2534。main の #2533 取り込みに伴う 0.28.0 同士の
版数衝突の再バンプ）で `scroll-driver` の挙動を拡張し、
`data-fandhe-scroll-progress` 属性値により進捗の計算範囲を選べるように
なりました（新規 feature の追加は伴いません）。`""`（存在マーカーのみ）・
`"entry"` は従来どおりの entry 進捗、`"cover"`/`"contain"` は
`fandhe-frontend-pre-styled-ui` の `SlotRecipe::parallax`/
`SlotRecipe::sticky_progress` のネイティブ範囲（`animation-range: cover
0% cover 100%`/`contain 0% contain 100%`）に対応するフォールバック進捗を
書き込みます。未知の属性値は `"entry"` へ fail-closed します
（`fandhe_frontend_wasm_full::scroll_driver::progress_range_from_attr`）。

`position` feature（0.20.1 で追加）はこの表とは別枠です。
`headless::wire_headless_component` 内の自動 positioning 呼び出し
（`ensure_global_controller`・配線時/dispatch 後の `reposition_within`）
のみをゲートし、`position` モジュール自体・公開 API（`PositionController`
等）はゲート対象外です。

`stagger` feature（0.21.0 で追加、イシュー #2397）も同じく別枠です。
`Runtime::apply_update_for_dirty` の keyed list 構造反映（`Insert`/
`Move`）直後の `stagger_index::sync_stagger_index` 呼び出しのみをゲート
し、`stagger_index` モジュール自体・公開関数（`stagger_index_value`）は
ゲート対象外です。`OwnedRuntime` では、一覧の後段のフック（初回と、挿入・
削除・移動の後）から公開関数 `stagger_index::sync_stagger_index_rows`
（行の列の位置を書く。キーは受け取らない）を呼び、同じ feature でゲート
します。

`animation-driver` feature（0.25.0 で追加、イシュー #2403/#2517）も同じく
別枠です。`fandhe-frontend-animation`（rAF Driver・DOM Target）を optional
依存として有効化し、`animation_driver` モジュール（`fandhe-frontend-animation`
の型の薄い再公開のみ）を公開します。`Runtime::mount`/`hydrate` からの
新規呼び出しは伴いません。`data-*` 属性からの実消費配線は後続 issue
（親トラッキング #2508）が追加します。

`view-transitions` feature（0.25.0 で追加、イシュー #2400）も同じく
別枠です。`Runtime::apply_with_view_transition`（任意の状態更新を
`document.startViewTransition()` でラップする新規公開 API）のみをゲート
し、`view_transition` モジュール自体・`view_transition::with_view_transition`
（`nav.rs` の router 経由 View Transitions、イシュー #404 が使う共有実装）
はゲート対象外です。`nav.rs` 側の呼び出しは本 feature の有効・無効に
関わらず無条件で動作し続けます。

`view-transition-name` feature（0.25.0 で追加、イシュー #2515）も別枠
ですが、`position`/`stagger` とはゲート対象が異なります: `Runtime` 内部の
呼び出し箇所ではなく、`view_transition_name::set_view_transition_name`
（`Runtime` を経由しないアプリ直接利用 API）という公開関数**そのもの**
の存在をゲートします。`view_transition_name` モジュール自体・純粋関数
（`is_valid_view_transition_name`）はゲート対象外です。off にすると
`set_view_transition_name` が使えなくなります。

`view-transition-preset` feature（0.32.3 で追加、イシュー #2516）も別枠
です。`Runtime::apply_with_view_transition_named`（named view transition
プリセット選択、`view_transition_preset::ViewTransitionPreset`）という
公開メソッドの存在をゲートします。`view_transition_preset` モジュール自体・
`VIEW_TRANSITION_PRESET_ATTR`/`ViewTransitionPreset` はゲート対象外です。
off にすると `apply_with_view_transition_named` が使えなくなります
（`apply_with_view_transition`〔unnamed、`view-transitions` feature〕は
影響を受けません）。`ViewTransitionPreset` はイシュー #2537（0.34.0）で
`Iris`/`Doors`/`Shutter`/`Blinds`/`Strips`/`Pixels`/`MaskWipe`/`MaskRadial`
の 8 バリアントを追加しました。既存の `match` を exhaustive に書いている
利用者は、この feature の on/off に関わらずコンパイルが壊れる点に注意
してください（`_ =>` の網羅、または新バリアントへの対応が必要です）。

`animate` feature（0.25.0 で追加、イシュー #2398）も同じく別枠です。
ただし `position`/`stagger`/`view-transition-name` とは異なり、ゲート
対象の `wire_*` 呼び出し自体が存在しません。optional 依存
`fandhe-frontend-animation`（`element.animate()` WAAPI 薄いラッパ）を
有効化し、`pub use fandhe_frontend_animation;` で本クレート経由に
再エクスポートするだけの feature です。`data-*` 属性からの自動トリガー
配線は本 issue のスコープ外（後続 Phase 4 issue の責務）です。有効なら
自前で `fandhe-frontend-animation` に依存を追加しなくても
`fandhe_frontend_wasm_full::fandhe_frontend_animation::animate::{animate,
AnimateOptions, WaapiKeyframe}` を呼び出せます。off にするとこの再
エクスポートが消え、アプリ側で直接呼び出せなくなります。

`layout-animation` feature（イシュー #2518。main との複数回の同一版数
衝突〔#638 条項の「+1」運用〕を経て到達した具体的な版数は下表「7.
`default-features = false` 利用者の移行手順」を正とする）も別枠です。
`Runtime::apply_update_for_dirty` の keyed list 構造変化コミット前後で
`fandhe_frontend_animation::flip`（layout FLIP アニメーション）の
Before/After 計測・Invert・Play を起動する呼び出し（`layout_flip::
capture_before`/`play_after`）をゲートします。`layout_flip` モジュール
自体・座標計測やアニメーション計算のロジックは `fandhe-frontend-animation`
側の責務であり、本クレートはいつ呼ぶかのみを担います。対象リストは
親要素に `data-fandhe-flip-auto` 属性を持つ keyed list へオプトインで
限定されるため、off にすると当該属性を付けたリストでも並べ替えアニメー
ションが起動しなくなります。

**入れ子 FLIP リストの所有権契約（codex-review 追加ラウンド 2 巡目是正、
イシュー #2518）**: `data-fandhe-flip-auto` を持つ keyed list が、同属性
を持つ祖先リストの配下にある場合、その内側リストは自分では capture/play
しません。**最外側の FLIP リストがサブツリー全体のアニメーションを
所有し**、内側リストの並べ替え差分は外側リストの行（内側リストを含む）
の Before/Last 矩形の変化として自然に取り込まれます。内側リストが dirty
のときは祖先 FLIP リスト全件を停止・捕捉しますが、実際に play するのは
常に最外側リストのみであり、この挙動は dirty field の列挙順に依存しま
せん。詳細な契約は `crates/wasm-full/src/layout_flip.rs` モジュール doc
「入れ子 FLIP リストの所有権契約」節を正とします。「入れ子リストそれぞれ
が独立にアニメーションする」ことは本契約の対象外です（最外側リストが
サブツリー全体の Invert 変形を所有する設計上のスコープ外であり、将来の
課題として扱います）。

**共有レイアウト遷移（イシュー #2536）を含む**: `layout-animation`
feature は上記の同一要素向け layout FLIP に加え、`crate::shared_layout`
（`data-fandhe-layout-id` 属性、旧要素→新要素の id 突合による共有レイア
ウト遷移。motion.dev `layoutId` 相当）もゲートします。新規 feature は
切らず既存 `layout-animation` を再利用しているため、off にすると両方の
アニメーションが同時に無効化されます。詳細は
[アニメーション機能ガイド §12](./animation.md#12-共有レイアウト遷移-layoutid-相当)
を参照してください。

`presence` feature（イシュー #2544、既定 on）も `layout-animation` と
同型の別枠です。`Runtime::apply_update_for_dirty` の keyed list 構造
変化コミットの前後で、`fandhe_frontend_animation::presence`（削除行の
座標スナップショット撮影・退場ゴースト配置・実測 CSS アニメーション時間
経過後の除去）を起動する呼び出し（`list_presence::capture_before`/
`play_exit_after`）をゲートします。`OwnedRuntime` は一覧の後段のフックから同じ feature で呼びます。`list_presence` モジュール自体・
座標計測やタイマー処理のロジックは `fandhe-frontend-animation` 側の
責務であり、本クレートはいつ呼ぶかのみを担います。対象リストは親要素に
`data-fandhe-flip-auto` と同型の `data-fandhe-presence-auto` 属性を持つ
keyed list へオプトインで限定されるため、off にすると当該属性を付けた
リストでも削除行の退場アニメーションが起動しなくなります（並べ替え
〔`layout-animation`〕・追加行の入場（`fandhe-frontend-pre-styled-ui`
`motion` feature の `list_motion` が提供する CSS、`stagger` feature の
`--fandhe-motion-stagger-index` 同期）とは独立の feature です）。

**ゴースト方式**: 削除された行は DOM から即座に取り除かれるのではなく、
元の座標（`offsetTop`/`offsetLeft`/`offsetWidth`/`offsetHeight`）へ
`position: absolute` で list 末尾へ再挿入され、`inert`・
`aria-hidden="true"`・`data-state="exiting"` を付与されます
（Motion の `AnimatePresence`〔`popLayout`〕相当）。ゴーストからは
`data-key`/`data-bind-*`/`data-action` を剥がすため、次回の keyed list
差分・FLIP・束縛点走査・イベント委譲のいずれにも拾われません。除去は
`animationend` イベントに依存せず、computed `animation-duration`/
`animation-delay` から求めた実測時間 + 50ms 後のタイマーで行うため、
`motion` feature 未読み込み・`prefers-reduced-motion: reduce`・
`animation-duration: 0s` のいずれでもゴーストは即座に除去されます
（fail-safe）。ゴーストは絶対配置のため後続行は FLIP で即座に詰まります
（既知の視覚的挙動、Motion popLayout と同じ見え方）。

## 4. scope feature 対応表（イシュー #2327、0.20.0 で追加）

feature 名は `headless::MAPPING_TABLE` の `scope` 文字列と一致します
（keynav の match arm リテラルが異なる場合のみ併記）。

| feature | MAPPING_TABLE 行数 | keynav の match arm |
|---|---|---|
| `accordion` | 1 | `"accordion"` |
| `calendar` | 3 | `"calendar"` |
| `collapsible` | 1 | なし |
| `combobox` | 3 | `"combobox"` |
| `dialog` | 2 | なし |
| `listbox` | 0（keynav 専用） | `"listbox"` |
| `menu` | 4 | `"menu"` |
| `menubar` | 3 | `"menubar"` |
| `navigation-menu` | 1 | `"navigation-menu-trigger"`・`"navigation-menu-link"` |
| `popover` | 2 | なし |
| `radio-group` | 1 | `"radio"`・`change` リスナー |
| `select` | 3 | `"select"` |
| `tabs` | 1 | `"tabs"`・bubble click |
| `toggle-group` | 1 | `"toggle-group"` |
| `tooltip` | 1 | なし |
| `tree-view` | 2 | `"tree-view"`・tree 復元 |

配線群別 feature である `sidebar`（MAPPING_TABLE 2 行）・`signature-pad`
（同 1 行）・`pin-input`（同 1 行、境界行）も、それぞれ同名 feature で MAPPING_TABLE 行を追加ゲートします
（上表とは別枠）。

readonly RadioGroup の click capture 保護（`keynav::wire_readonly_click_guard`）
はいずれの scope feature にも依存しない常時配線です。`radio-group` を off
にしても、この保護は失われません。

## 5. feature に関わらず常時有効な配線

- `events::wire_events`（`data-action` 委譲）
- `keynav::wire_readonly_click_guard`（readonly RadioGroup の click capture 保護）
- `Runtime::wire_headless`（`headless::MAPPING_TABLE` 全行のクリック dispatch）。`OwnedRuntime` は `headless::wire_headless_component` を同じ条件で配線する

## 6. gating 対象外の直接利用 API

`overlay` / `tooltip` / `position` / `focus_trap` / `headless_file_upload` /
`headless_select` モジュール（`Runtime` を経由せずアプリが直接呼び出す
公開 API）は、いずれの feature でもゲートされません。

**名前の衝突に注意してください**: `tooltip` / `select` / `menu` 等の
feature 名は、上記モジュール名と同じ文字列ですが、feature が実際に
ゲートするのは `headless::MAPPING_TABLE` 行・`keynav` の match arm のみで、
`tooltip` モジュール自体や `headless_select` モジュール自体の公開 API を
無効化するものではありません。

## 7. `default-features = false` 利用者の移行手順

`fandhe-frontend-wasm-full` は以下の版数で feature を追加しました
（いずれも 0.x の破壊的変更として minor バンプ）。

| 版数 | 追加内容 |
|---|---|
| 0.19.0 | 配線群別 feature 14 件（イシュー #2326） |
| 0.20.0 | scope feature 16 件（イシュー #2327） |
| 0.20.1 | `position` feature（イシュー #2209/#2332） |
| 0.20.5 | `message-scroller` feature（イシュー #2122） |
| 0.20.8 | `data-table` feature（イシュー #2126） |
| 0.21.0 | `stagger` feature（イシュー #2397）・`in-view` feature（イシュー #2396） |
| 0.22.0 | `view-transition-name` feature（イシュー #2515） |
| 0.23.0 | `view-transitions` feature（イシュー #2400。main の #2515 取り込みに伴う版数衝突の再バンプ、PR #2553） |
| 0.24.0 | `animate` feature（イシュー #2398。main の #2400 取り込みに伴う 0.23.0 同士の版数衝突の再バンプ、PR #2475） |
| 0.25.0 | `animation-driver` feature（イシュー #2403/#2517。main の #2515/#2400/#2398 取り込みに伴う版数衝突の再バンプ、PR #2554） |
| 0.26.0 | `gesture` feature（イシュー #2520。main の #2515/#2400/#2398/#2403/#2517 取り込みに伴う版数衝突の再バンプ、PR #2555） |
| 0.27.0 | `scroll-driver` feature（イシュー #2521） |
| 0.28.0 | `layout-animation` feature（イシュー #2518）と `confetti` feature（イシュー #2533、origin/main）が独立に 0.27.0 から同一版数へ到達（並行衝突。以降のマージで main 側の 0.28.0〜0.30.0 系列と本 PR 側の再バンプが個別に進んだ） |
| 0.29.0 | `scroll-driver` の挙動拡張（`data-fandhe-scroll-progress`、イシュー #2534。main の #2533 取り込みに伴う 0.28.0 同士の版数衝突の再バンプ） |
| 0.30.0 | `drag-gesture` feature（イシュー #2535。本 PR（#2535）と main（#2534）が独立に 0.28.0 から 0.29.0 へ同一版数バンプしており衝突。`.claude/rules/coding-rust.md` #638 条項の「同一版数も衝突として +1」運用に従い、さらに +1 して 0.30.0 とした） |
| 0.31.0 | `hold-to-confirm`/`add-to-basket` feature（イシュー #2538。本 PR（#2535 到達の 0.30.0）と main（#2538 到達の 0.30.0）が独立に同一版数へバンプしており衝突。#638 条項に従いさらに +1 して 0.31.0 とする） |
| 0.32.0 | feature 追加なし。イシュー #2518 の layout FLIP 視覚矩形ベース再設計に伴う `fandhe-frontend-animation` 依存 version 要求の更新（`layout-animation` feature 自体は #2518 で既に導入済み）。本 PR（#2518、`layout-animation` feature 追加で 0.30.0 → 0.31.0 へ到達）と main（#2538 到達の 0.31.0）が独立に同一版数へバンプしており衝突。#638 条項に従いさらに +1 して 0.32.0 とする（origin/main 側では `svg-path` feature〔イシュー #2519〕が同じ 0.32.0 へ独立到達しており、以降の各コミットは同一版数として記載する） |
| 0.32.1 | main（PR #2572）: magnetic の中心計算を transform 込みの矩形から静止位置基準へ是正（イシュー #2550、レビュー指摘。公開 API は変更しないため patch バンプ） |
| 0.32.2 | main（PR #2572）: magnetic の中心計算を transition 中も決定的にする再是正（イシュー #2550、codex-review P1 指摘。公開 API は変更しないため patch バンプ） |
| 0.33.0 | `svg-path` feature（イシュー #2519、origin/main）。origin/main 側は独立に 0.31.0 から 0.32.0 へ到達しており、本 PR（#2518、codex-review 第 6 ラウンド是正）の上記 0.32.0 と同一版数へ再度衝突した。#638 条項に従いさらに +1 して 0.33.0 とする。base main 取り込み時（PR #2572、magnetic feature・0.32.2 到達）、本 PR 側の到達値 0.33.0 が main の到達値 0.32.2 を上回るため、そのまま維持する（さらなる衝突バンプ不要） |
| （merge） | base main 再取り込み時（イシュー #2518 codex-review 追加ラウンド是正、`view-transition-preset` feature 追加）: main 側はさらにイシュー #2516（`view-transition-preset` feature）で 0.32.2 → 0.32.3 へ独立にバンプしていた。本 PR 側の到達値 0.33.0 は main の到達値 0.32.3 をすでに上回っており同一版数の衝突には該当しないため、本 PR の到達値 0.33.0 をそのまま維持する（さらなる衝突バンプ不要） |
| 0.34.0 | `ViewTransitionPreset` へ 8 バリアント追加（イシュー #2537。既存 exhaustive match 利用者への破壊的変更のため minor バンプ） |
| 0.35.0 | `text-animation` feature（イシュー #2532、typewriter/scramble 配線）。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.11.0 → 0.12.0 へ追随した。本 PR（#2532）と origin/main（#2537、`view-transition-preset` の破壊的バリアント追加）が同じ merge base（0.33.0）から独立に 0.34.0 へ到達したため、#638 条項に従いさらに +1 して 0.35.0 とする |
| （0.36.0、PR #2582 ブランチ側） | `ticker` feature（イシュー #2540、marquee の JS 駆動拡張）。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.12.0 → 0.13.0 へ追随した。本 PR（#2540）と origin/main（#2532、`text-animation` feature）が同じ merge base（0.34.0）から独立に 0.35.0 へ到達したため、#638 条項に従いさらに +1 して 0.36.0 とする |
| 0.36.0 | `cursor` feature（イシュー #2542、カスタムカーソル配線）。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.12.0 → 0.13.0 へ追随した |
| 0.37.0 | `presence` feature（イシュー #2544、keyed list 削除行の退場ゴースト配線）。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.13.0 → 0.14.0 へ追随した |
| 0.36.0 | `count-up` feature（イシュー #2539）。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.12.0 → 0.13.0 へ追随した。本 PR（#2539）と origin/main（#2532 到達の 0.35.0）が同じ merge base（0.34.0）から独立に 0.35.0 へ到達したため、#638 条項に従いさらに +1 して 0.36.0 とする |
| 0.36.1 | PR #2580 レビュー是正: `count_up.rs` の自己書き込み検知を `fandhe-frontend-animation` の `self_write_count` へ追随させた（内部実装のみ、公開 API 不変）ため patch バンプ。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.13.0 → 0.14.0 へ追随した |
| 0.40.0 | PR #2582 で本ブランチ（#2540、`ticker` feature）を origin/main（#2541/#2542 の `carousel-motion`/`cursor` feature、独立到達値 0.39.0）へ統合し 0.40.0 とする |
| 0.40.1 | PR #2582 レビュー指摘対応: `ticker::wiring::resolve_ticker_targets` で入れ子 ticker の祖先すべてへ hover/focus 一時停止を及ぼす修正（公開 API 不変のため patch バンプ）。origin/main も独立に 0.40.1（`fandhe-frontend-animation` 0.16.1 追随）へ到達 |
| 0.40.2 | PR #2582 で本ブランチ（0.40.1）を origin/main（#2544 の `presence` feature、独立到達値 0.40.1）へ統合。同一版数の衝突のため #638 条項に従い +1 して 0.40.2 とする |
| 0.40.2 | `count-up` feature の統合（イシュー #2539、PR #2580。本 PR は独立に 0.36.1 まで到達していたが、origin/main が `carousel-motion`/`presence` 等で 0.40.1 まで進んでいたため、main の到達値に本 PR の patch 分を +1 して 0.40.2 とする。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.17.0 へ追随した） |
| 0.40.3 | PR #2582 で origin/main（#2536 の `shared_layout`〔`layout-animation` feature 配下、feature 追加なし〕統合で 0.40.2 到達）を再取り込み。本 PR 側も 0.40.2 のため同一版数の衝突として #638 条項に従い +1 して 0.40.3 とする。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.16.3 へ追随した |
| 0.40.3 | 版数衝突の再バンプ（PR #2580 の main 再取り込み。main 側が #2536 shared_layout の統合で 0.40.2 へ到達し本 PR と同版になったため +1。feature 追加なし） |
| 0.41.0 | `Runtime::dispatch_action` 追加（イシュー #3751、PR #3756）。DOM イベント以外から action を dispatch する公開 API で、feature gating はない（§13） |
| 0.42.0 | 汎用 keydown 配線の属性解釈とキー絞り込みの純粋ロジック追加（イシュー #3753、PR #3757）。内部ロジックのみで、利用者向けの挙動はこの版ではまだ配線されない |
| 0.43.0 | `action-keydown` feature（イシュー #3754）。汎用 keydown 配線を `Runtime::mount`/`hydrate` に追加 |
| 0.44.0 | `data-keydown-ignore-repeat` 追加（自動リピート抑止、イシュー #3763、PR #3772） |
| 0.45.0 | keydown action の payload を `data-payload` 優先に変更（イシュー #3764） |
| 0.46.0 | overlay・sidebar・command が消費する keydown では汎用 keydown 配線が action を見送る（排他、イシュー #3768。これまで両方発火していた組み合わせが部品優先の片方のみになる） |
| 0.40.4 | PR #2582 で origin/main（#2539 の `count-up` feature 統合で 0.40.3 到達）を再取り込み。本 PR 側も 0.40.3 のため同一版数の衝突として #638 条項に従い +1 して 0.40.4 とする。あわせて `fandhe-frontend-animation` の依存 version 要求を 0.17.1 へ追随した |
| 0.49.26 | opt-in feature `owned-dom`（既定 off、イシュー #4377）。`default` 配列・配線群別 feature・dist-server の最小構成は変えない |
| 0.50.0 | `owned-dom` を `default` に追加（イシュー #4400）。`default-features = false` で使う場合は `features = ["owned-dom"]` を明示する。dist-server の最小構成は変えない |
| 0.50.1 | `OwnedRuntime` に配線の受け口（`shared_component`・`refresher`・`retain`）を追加（イシュー #4413）。公開 API の追加のみ |
| 0.50.3 | `OwnedRuntime`・`Refresher` に `apply_with_view_transition`（`view-transitions`）と `apply_with_view_transition_named`（`view-transition-preset`）を追加（イシュー #4421）。公開 API の追加のみ |
| 0.50.4 | `OwnedRuntime` の `mount`・`hydrate` の配線を共通の並びへまとめる（イシュー #4414）。公開 API・挙動の変更なし |
| 0.51.0 | `OwnedRuntime` が feature `drag-gesture` の配線（`wire_drag_gesture`）と一覧の更新後の付け直しを持つ（イシュー #4430）。既定 on の挙動の追加 |
| 0.52.0 | `OwnedRuntime` が旧 `Runtime` の配線を自動で行う（イシュー #4415・#4417・#4418・#4419・#4420）。headless のクリック・readonly click guard・keynav（#4417）、avatar・clipboard と root だけで DOM を触る配線群（#4415）、timer・number-input・pin-input・command（#4418。`OwnedView::read_back`〔既定 `None`〕を追加）、signature-pad・questionnaire・message-scroller・data-table（#4419）、angle-slider・splitter・carousel-motion・action-keydown（#4420）。同じ配線（`wire_headless_component`・`wire_*_component`・`wire_*_events`）を自分で呼んでいた場合は外す（残すと同じルートへ二重登録され、dispatch が 2 回走って toggle が打ち消し合う） |
| 0.54.0 | `OwnedRuntime` が feature `layout-animation` の一覧の FLIP と shared-layout を動かす（イシュー #4426）。既定 on の挙動の追加 |
| 0.57.0 | `entry` の `mount`・`hydrate` が `OwnedRuntime` で動く（イシュー #4435）。`hydrate` は `data-hydrate-*` を復元し、骨格が無ければ作る（`owned_app_state::hydrate_app_state` を追加）。`wasm-bindgen-exports` が `owned-dom` を含意する |

**0.19.0 以降へアップグレードし `default-features = false` を使っている
場合**、上記の配線・MAPPING_TABLE 行・keynav 分岐が既定では失われます。
従来どおりの挙動を維持するには、`Cargo.toml` の依存指定へ `default` 配列
と同じ 59 件を明示してください（`entry` 機能を使わないアプリは
`wasm-bindgen-exports` を省略できます）。

```toml
[dependencies.fandhe-frontend-wasm-full]
version = "0.52.0"
default-features = false
features = [
  "wasm-bindgen-exports",
  "owned-dom",
  "keynav",
  "focus-visible",
  "avatar",
  "clipboard",
  "timer",
  "angle-slider",
  "splitter",
  "signature-pad",
  "number-input",
  "pin-input",
  "command",
  "sidebar",
  "chart",
  "chart-range",
  "questionnaire",
  "message-scroller",
  "data-table",
  "in-view",
  "gesture",
  "scroll-driver",
  "drag-gesture",
  "confetti",
  "svg-path",
  "hold-to-confirm",
  "add-to-basket",
  "magnetic",
  "ticker",
  "carousel-motion",
  "text-animation",
  "cursor",
  "count-up",
  "action-keydown",
  "position",
  "stagger",
  "animation-driver",
  "view-transitions",
  "view-transition-name",
  "view-transition-preset",
  "animate",
  "layout-animation",
  "presence",
  "accordion",
  "calendar",
  "collapsible",
  "combobox",
  "dialog",
  "listbox",
  "menu",
  "menubar",
  "navigation-menu",
  "popover",
  "radio-group",
  "select",
  "tabs",
  "toggle-group",
  "tooltip",
  "tree-view",
]
```

### `wire_signature_pad_component` を `Runtime` 経由せず直接呼ぶ利用者への注意

`headless_signature_pad::wire_signature_pad_component` を自前のマウント
処理から直接呼んでいる利用者（`Runtime::wire_headless` 経由ではない構成）
は、既定の `signature-pad` feature 有効化だけでは救済されません。上記の
`features = [...]` 一覧に加えて、`headless::wire_headless_component` を
同じ `root`/`component` へ明示的に呼び出してください
（`Runtime::wire_headless` の実装と同型の呼び出しで足ります）。

## 8. dist-server 最小構成

`fandhe-frontend-dist-server`（配布 WASM）は「最小インタラクティブ
コンポーネント」として次の 8 feature のみを有効にして配布します
（イシュー #2329、単一定義は `crates/dist-server/src/wasm_dist_features.rs`
の `WASM_DIST_FEATURES`）。

```
wasm-bindgen-exports, owned-dom, collapsible, dialog, popover, tooltip, position, action-keydown
```

判断根拠:

- REQ-11 が定義するワークロード（カウンター・フォーム入力・動的リスト
  更新相当）は常時配線の `events::wire_events` と束縛点更新のみで成立し、
  scope feature を 1 つも要求しません（理論下限は `wasm-bindgen-exports`
  のみ）。
- 「button / input / dialog 系」に、クリック操作のみで機能が完結する
  disclosure / overlay 部品（collapsible / dialog / popover / tooltip）を
  加えます。これら 4 scope は `keynav.rs` に cfg 分岐を持たず、`keynav`
  off でも WAI-ARIA 上のキーボード操作が欠けません。
- `keynav`/`focus-visible` は REQ-11 の実測でサイズへの影響が大きい
  支配的なレバーのため除外します。他の scope feature（accordion /
  calendar / combobox / listbox / menu / menubar / navigation-menu /
  radio-group / select / tabs / toggle-group / tree-view）は keynav の
  match arm を持つため、「click 行だけを配布してキーボード操作を欠いた
  部品」を出荷しないよう除外します。
- `owned-dom` は入口（`mount`・`hydrate`）が使う `OwnedRuntime` で、`wasm-bindgen-exports` が含意します。配布構成が新しいランタイムであることを読めるよう明示します（イシュー #4435）。
- `position` は popover / tooltip の表示位置決めに必要なため含めます。
- `action-keydown` は追加依存を持たない汎用 keydown 配線で、gzip 実測の
  増分が小さく上限余裕を十分に残すため含めます（イシュー #3765、
  `wasm-full-architecture.md` §41.4）。
- `action-keydown` 以外の配線群別 feature（avatar / clipboard / timer / angle-slider / splitter /
  signature-pad / number-input / pin-input / command / sidebar / chart / chart-range /
  questionnaire / message-scroller / data-table / in-view / gesture）は対象外です。

実測（ローカル、wasm-opt 適用済み）: `bundle-size: total_gzip_bytes=124556/200000
files=2 result=PASS`（上限余裕 75,444 B）。CI は wasm-opt 未導入のため
構成が異なりますが、実測比較（[wasm-opt 導入評価](https://github.com/Fandhe-AI/fandhe-frontend/blob/main/docs/ci/wasm-opt-adoption-evaluation.md)
「#1972 の結論」節）から CI 側の値はむしろ小さくなる方向であり、上記
余裕を侵食する懸念はありません。

### 最小構成に含まれない部品を使う場合

配布 WASM の最小構成に含まれない部品（accordion / menu / select 等）を
利用したい場合の選択肢は 2 つです。

1. `fandhe-frontend-wasm-full` を自アプリの直接依存として追加し、上記
   §7 の要領で必要な feature を選ぶ（`examples/interactive-view-transitions`
   参照）。
2. `fandhe-frontend-dist-server` を fork/vendor し、
   `crates/dist-server/src/wasm_dist_features.rs` の `WASM_DIST_FEATURES`
   を変更する（`crates/wasm-full/tests/bundle_size.rs` の実測値を必ず
   併せて確認する）。

## 9. 検証方法

`-p fandhe-frontend-wasm-full` を単体で指定し、対象 target を明示して
`cargo check` してください。

```bash
cargo check -p fandhe-frontend-wasm-full \
  --no-default-features \
  --features wasm-bindgen-exports,owned-dom,collapsible,dialog,popover,tooltip,position,action-keydown \
  --target wasm32-unknown-unknown --locked
```

`--workspace` を付けて `--no-default-features`/`--features` を指定した
場合、Cargo の解決対象がワークスペース全体に広がるため、意図した
縮小構成の検証にはなりません。縮小構成の検証は必ず `-p
fandhe-frontend-wasm-full` 単体で行ってください。

## 10. 関連ドキュメント

- [コンポーネント記述ガイド](./component-authoring.md)
- [`examples/interactive-view-transitions/README.md`](../../examples/interactive-view-transitions/README.md)
- [`examples/dist-server-docker/README.md`](../../examples/dist-server-docker/README.md)
- [wasm-full feature gating 評価](https://github.com/Fandhe-AI/fandhe-frontend/blob/main/docs/design/wasm-full-feature-gating-evaluation.md)
- [wasm-full アーキテクチャ設計](https://github.com/Fandhe-AI/fandhe-frontend/blob/main/docs/design/wasm-full-architecture.md)

## 11. 新規 feature 追加チェックリスト（イシュー #2395）

Phase 4 以降（イシュー #2396 以降、`fandhe-frontend-animation` 由来の
feature を含む）で `fandhe-frontend-wasm-full` へ feature を追加する際の
定型チェックリストです。feature 集合の記述は複数箇所へ分散しており、
更新漏れが起きやすいため、追加時は以下を順に確認してください。

### 11.1 共通チェックリスト（配線群別 feature・scope feature 共通）

1. `crates/wasm-full/Cargo.toml` の `[features]` へ `<name> = []` を追加
   し、`default` 配列にも追加する（配線群か scope かで見出しコメントの
   表を選ぶ）。
2. `crates/wasm-full/src/lib.rs` クレート doc の該当対応表（配線群別
   feature 表／scope feature 対応表）と、直前の件数記述（「配線群別
   feature n 件 + scope feature n 件」等）を更新する。
3. `CLAUDE.md` の `crates/wasm-full/` 行（「配線群別 feature n 件 + scope
   feature n 件」）の件数を更新する。
4. 既存 CI ジョブ（配線群 feature なら `wasm-full-feature-matrix-wiring`、
   scope feature なら `wasm-full-feature-matrix-scope`）へ、既存 feature
   と同型の `name:`/`run:` 1 行を追加する。**新規ジョブは作らない**
   （ruleset PUT が必要になるため、`.claude/rules/ci.md` の「wasm-full の
   feature matrix ジョブ」節参照）。
5. 本ガイド（§3 or §4 の対応表、§7 の `default-features = false` 移行
   手順の feature 列挙・版数表）へ反映する。
6. `cargo test -p fandhe-frontend-wasm-full --test bundle_size` を実行し、
   `bundle-size:` 1 行サマリの実測値を PR 本文に記録する
   （`.claude/rules/ci.md` 既定要件）。
7. `crates/dist-server/src/wasm_dist_features.rs` の `WASM_DIST_FEATURES`
   （8 feature の最小インタラクティブ構成）へ新規 feature を**追加しな
   い**ことを確認する（既定は非追加。追加が必要な場合は同ファイル冒頭
   コメントへ判断根拠を追記する重い変更になる）。

### 11.2 3 層構成（`fandhe-frontend-animation` 由来 feature、#2417）固有の追加項目

- `fandhe-frontend-animation` を `crates/wasm-full/Cargo.toml` の
  optional 依存として追加し、新設 feature が `dep:fandhe-frontend-animation`
  で有効化する形にする。
- `wasm-full` 側にアニメーション演算ロジックを書かない。
  `fandhe-animation`/`fandhe-frontend-animation` が計算した結果を
  DOM/Web Animations API へ配線する呼び出しのみを `wasm-full` に置く
  （`docs/design/animation-core-architecture.md` の層責務を踏襲）。

### 11.3 検証チェックリスト

- ローカルで以下を実行し、単体構成が成立することを CI 追加前に確認する。

  ```bash
  cargo check -p fandhe-frontend-wasm-full \
    --no-default-features \
    --features wasm-bindgen-exports,<new-feature> \
    --target wasm32-unknown-unknown --locked
  ```

- scope feature の場合は `crates/wasm-full/tests/feature_gating_contract.rs`
  （`MAPPING_TABLE`/`keynav` の `cfg` ゲート・`default` 配列列挙の一貫性を
  機械検証）を実行する。既存テストが追加漏れを検知するため、新規テスト
  作成は不要。
- CI ジョブへの 1 行追加は `crates/xtask/tests/workflow_wasm_full_feature_matrix.rs`
  （ci.yml の `run:` 行から抽出した feature 集合と `Cargo.toml`
  `[features]` の過不足なき一致を検証）を実行する。追加漏れ・記載ミスは
  fail-closed に検知される。
- 新規 CI ジョブを作らない方針は ruleset の `required_status_checks`
  個別列挙契約（`.claude/rules/ci.md`「`ci-complete` 集約ジョブと ruleset
  必須チェック」節）に追随更新（マニフェスト更新＋ruleset PUT）を要する
  運用コストが根拠であり、既存 2 ジョブへの行追加で完結することを確認
  する。

## 12. keyed list の更新の挙動と注意点（イシュー #3755）

keyed list（`keyed_list()` が返す `data-bind-list` 付きのコンテナ）の更新には、
利用者がつまずきやすい挙動が 2 つあります。どちらも意図した仕様です。

### 12.1 親要素の属性は `view()` に書く

keyed list の field が dirty になる更新のたびに、親要素の属性は `view()` が返す
属性列へ同期されます。`view()` に無い属性は削除されます。JS などで後から付けた
`aria-live`・class・`data-*`、layout FLIP の opt-in 属性 `data-fandhe-flip-auto`
（§3）も対象です。

- 要素そのものは置き換わらず、ノードの同一性は保たれます。例外は親要素のタグが
  変わる更新と、構造フォールバック（root 配下の作り直し）です。
- `view()` も出している属性の値を外部で書き換えた場合の戻り方は属性の種別で
  異なります。イベントハンドラ・URL・`srcset` の各属性は毎回検証して書き戻すため、
  次の dirty 更新で `view()` の値へ戻ります。それ以外（class・`aria-live` など）は
  直前の更新で読み戻した値と新しい `view()` の値が同じなら書き込みを省略するため、
  外部の値は次の dirty 更新では残ります。その更新で外部の値がキャッシュへ読み戻される
  ので、さらにその次の dirty 更新で `view()` の値へ戻ります（`view()` の値が変わった
  更新では、その更新で上書きされます）。
  外部書き換えの復元には頼らず、値は `view()` 側で管理してください。
- 他の field だけが変わる更新では、この親要素の同期は走りません。
- 子アイテム（`data-key` 要素）も、内容が変わった更新で同じ同期を受けます。
- 理由は、SSR hydrate 由来のドリフトを確実に収束させることと、イベントハンドラ・
  URL・`srcset` を毎回検証して書き戻す REQ-1 の自己修復を保つことです。

親要素に必要な属性は、後から付けずに `view()` 側で渡してください。

```rust
// 悪い例: view() の外（JS など）で付けた属性は次の更新で消える
// element.setAttribute("aria-live", "polite");

// 良い例: view() の attrs に含める
let list = keyed_list("ul", vec![("aria-live", "polite")], "log", items);
```

### 12.2 項目数の上限と超過時の挙動

項目数は 65,536 件（`MAX_KEYED_LIST_ITEMS`）、キー文字列の合計は 4,194,304 バイト
（`MAX_KEYED_LIST_KEY_BYTES`）までです。超えると `keyed_list()` が
`KeyedListError::TooManyItems` または `KeyedListError::KeyBytesExceeded` の `Err`
を返します。上限は SSR / SSG / CSR の全ターゲットに一律で掛かります。
`OwnedRuntime` の `Region::List` にも同じ上限が掛かり、超えると `Err` を返して DOM を変えません。
旧 `Runtime` は、4,096 件（キー合計 262,144 バイト）を超える一覧を keyed の差分更新ではなく
root 配下の全体の再描画で反映します。ノード同一性とフォーカスの保持を失います。

`Component::view` は `Result` を返せないため、`Err` の扱いはアプリ側の責務です。

- `expect()` / `unwrap()` すると wasm が panic し、インスタンスが停止します。
  以後のイベントは処理されません。
- `data-bind-list` を持たないプレーンな `ul` へフォールバックすると、表示は
  壊れません。ただし keyed 差分更新が使えず、更新のたびに root 配下を作り直す
  ため、ノード同一性とフォーカスの保持を失います。参照例は
  `fandhe-frontend-interactive` の `AppState` です。

### 12.3 推奨

- 上限に近づく前にページングする。
- 長いログは末尾 N 件だけを keyed list にし、古い分は捨てるか、非 keyed の静的な
  節へ移す。
- 1 つのリストに詰め込まず、field 名の異なる複数の keyed list に分ける
  （上限はリストごとに掛かります）。
- `Err` は必ず明示的に扱い、フォールバック表示（件数超過の案内など）を `view()`
  で返す。ログへキー値や項目の中身を出さない。

上限は HashDoS 対策の防御です。現在の値（65,536 件）からさらに引き上げたり、
`keyed_list()` を迂回したりしないでください。現在の値の根拠は
`MAX_KEYED_LIST_ITEMS` の rustdoc にあります。

## 13. 外部からの action 起動（`Runtime::dispatch_action`）

`Runtime::dispatch_action` は、DOM イベント（`data-action` 経路）以外から
`Component` の action を dispatch する公開 API です（0.41.0 で追加、イシュー
#3751）。タイマーのコールバック、`postMessage`、`storage` イベントなど、
DOM 要素のクリックやキー入力ではない入力を `Component` へ届ける用途を想定
しています。`postMessage` など外部由来の入力を渡す場合、送信元 origin の
検証は呼び出し側の責務です。

```rust
pub fn dispatch_action(&self, name: &str, payload: &str) -> DispatchOutcome
```

### 13.1 引数と動作

- `name`: action 名です。`Component` 側で解釈されます。
- `payload`: `data-payload` と同じく信頼できない入力として扱われ、
  `Component::decode_action` へ渡されます。DOM への反映は既存の既定エスケープ
  済みの経路だけを通り、エスケープを迂回する経路は作られません。
- action が受理されると `Component::update` が呼ばれ、`data-action` 経路と
  同じ差分更新（束縛点・keyed list）が当たります。束縛点または keyed list と
  して宣言されたフィールドの更新では、フォーカス・IME・入力途中の値・要素の
  参照が保たれます。
- 束縛点にも keyed list にも対応しないフィールドを更新する action では、
  構造フォールバックにより `root` 配下が全置換され、これらは保たれません。
  要素の保持が必要なら、更新対象のフィールドを束縛点または keyed list として
  宣言してください。

### 13.2 戻り値（`DispatchOutcome`）

| variant | 意味 |
|---|---|
| `Dispatched` | action が受理され `Component::update` が呼ばれた。dirty field が空で DOM 更新がなくても、この値になります |
| `UnknownAction` | 未知の action または不正な payload。状態も DOM も変更されない（安全側の no-op） |
| `Reentrant` | `Component` の借用が取れなかった（再入）。状態も DOM も変更されない |

`DispatchOutcome` は `fandhe_frontend_wasm_full::DispatchOutcome` として公開
されます。

### 13.3 再入時の扱い

`Runtime::component()` が返す借用を保持している間、`Component::update` の実行中、
配線コールバックの内部、`Runtime::rerender` の実行中に呼ぶと、`Reentrant` を
返して何もしません（panic はしません）。action は保留もキューイングもされず
捨てられます。反映したい場合は、呼び出し側が `setTimeout` などでコールバック
の外へ逃がしてください。

### 13.4 feature gating

`dispatch_action` を有効化する Cargo feature はありません。`Runtime` は wasm32
ターゲットでのみ定義されるため、本メソッドも wasm32 専用であり、native からは
呼べません。

### 13.5 使用例

`Runtime` を保持する `thread_local!` から、タイマーのコールバックで呼ぶ例です。

```rust
let tick = Closure::<dyn FnMut()>::new(|| {
    RUNTIME.with(|r| {
        if let Some(rt) = r.borrow().as_ref() {
            // Reentrant なら何もしない。必要なら次のタイマーで再試行する。
            let _ = rt.dispatch_action("tick", "");
        }
    });
});
```

## 14. PinInput の入力配線（`pin-input` feature、イシュー #3834）

`pin-input` feature は PinInput の桁 input への入力・貼り付け・Backspace/Delete/矢印キー・IME 確定入力と、
状態機械が決めた桁へのフォーカス移動を配線します（#3834・#3835）。

### 14.1 設計の原則

入力の受理・拒否と `focused` の位置は状態機械（`PinInput`）だけが決めます。DOM 層は
kind の判定・文字種の事前判定・大文字そろえ・ライブ `value` からの受理の推定を一切行わず、
状態機械へ dispatch した後の状態（各桁の値と `focused`）を読み戻して DOM へ反映するだけです。

### 14.2 ホストが実装する読み戻し（`BindingSource` の予約 field）

状態の読み戻しは `Runtime` が `C` へ既に要求している `BindingSource` の予約 field で行います。
`bound_value` から `fandhe_frontend_wasm_full::pin_input::parse_field` で field 名を解釈し、
`bound_value_for` へ委譲してください。

```rust
impl BindingSource for MyHost {
    fn bound_value(&self, field: &str) -> Option<BoundValue> {
        let (ordinal, field) = pin_input::parse_field(field)?;
        // ordinal は配線 root 配下の PinInput Root の文書順（0 起点）。
        (ordinal == 0).then(|| pin_input::bound_value_for(&self.pin, field))
    }
}
```

実装しない（`None` を返す）場合は fail-closed になり、状態機械への dispatch は行われますが、
DOM の値の反映とフォーカス移動は行われません（見た目はアプリの再描画に委ねます）。

**予約 field の実装は事実上必須です。** 未実装だと拒否された文字が DOM の桁に残り、表示と状態がずれます。
あわせて次を守ってください。

- 桁 input の `value` を JS から直接読まない（拒否された文字を含みうる）。
- フォーム送信値は `hidden_input`（状態機械の値）を使う。
- `pin-input.` は予約接頭辞です。アプリ独自の field 名に使わず、`pin-input.<n>.digit.<i>` を表示用の
  束縛（`data-bind-*`）に使わないでください（OTP が DOM へ露出します）。

### 14.3 `data-action-input` を持つ桁（アプリ所有の経路）

桁（または配線 root 内の祖先）に `data-action-input` を付けた場合、`input` の dispatch は
アプリの action が担い、配線は何も dispatch しません（汎用の `"focus"` も送りません）。
アプリの契約は次のとおりです。

- action 名で桁を識別します（桁ごとに別名を付け、`update` で `Focus(i)` → `Input(c)` を順に適用する等）。
- 桁の選択（クリック・Tab）の同期もアプリの責務です。
- 予約 field を実装していれば、アプリの dispatch 後に値とフォーカスが読み戻しで反映されます。
- 汎用経路（`data-action-input` なし）は 1 つの配線 root につき PinInput 1 つが前提です
  （汎用の `"focus"`/`"input"` はインスタンス ID を持たないため）。同一 root に複数の PinInput を
  置く場合は、各桁へインスタンスと桁を識別する `data-action-input` を付け、`bound_value` を
  `parse_field` が返す ordinal（PinInput Root の文書順）ごとに答えてください。

詳細な契約と設計判断は `crates/wasm-full/src/pin_input.rs` のモジュール doc を正とします。

### 14.4 本配線が触れない入力と挙動の注意

- keydown の Backspace/Delete/ArrowLeft/ArrowRight は `preventDefault` したうえで `backspace`/`delete`/
  `prev`/`next` を dispatch します（修飾キー付き・変換中は何もしません）。`paste` は `clipboardData` の
  テキストを無加工で `paste` へ渡し、2 文字以上の `input`（autofill）も同じです。区切り除去・大文字そろえは
  状態機械の入力補助で、DOM 層は加工しません。256 文字を超えるテキストは dispatch しません。
- 0 文字の `input`（モバイルの削除等）は `inputType` が後方削除系なら `backspace`、それ以外は `delete` です。
  IME 確定入力は `compositionend` で受けます。
- `data-action-input` を持つ桁では keydown・paste・`compositionend` も dispatch しません。キー操作を
  アプリで扱うときは `data-action-keydown` を使います。
- DOM の値の書き込みは、1 文字入力・削除では操作のあった桁 1 つ、貼り付け・autofill では全桁です。
- 配線は 1 root につき 1 回です。入れ子の配線 root では内側だけが反映します。
- 1 イベントで `"focus"` と本体アクションの 2 回 dispatch するため、`on_update` も 2 回走ります。

## 15. feature `owned-dom`（既定 on、イシュー #4377/#4400）

所有権モデルの CSR ランタイム（`fandhe_frontend_wasm_full::owned_dom`）の feature です。0.50.0 から `default` 配列に含まれます。
`default-features = false` の利用者は明示して有効にします。dist-server の最小構成（`WASM_DIST_FEATURES`）には含みません
（配布 WASM のエントリは `Runtime` の `AppState` で、`owned_dom` に wasm-bindgen のエクスポートが無く、加えても配布物は変わらないため）。
従来の `Runtime` は配線群の基盤として引き続き常に使えます（設計は `docs/design/csr-dom-ownership-model.md`）。
移行の手順は [CSR ランタイム移行ガイド](./csr-runtime-migration.md) を参照してください。

```toml
[dependencies.fandhe-frontend-wasm-full]
version = "0.52.0"
# default-features = false の場合のみ明示する
features = ["owned-dom"]
```

### 15.1 使い方

- `OwnedView`（`Component` を拡張する trait）を状態型に実装し、`REGIONS` に領域を宣言します。
  `Region::Single` は要素 id のコンテナ直下にテンプレートを 1 つ、`Region::List` はコンテナの子を keyed 一覧として持ちます。
- `OwnedRuntime::mount(root_id, component)` は CSR、`OwnedRuntime::hydrate(root_id, component)` は SSR 出力の採用です。
  状態の復元は呼び出し側が `hydration::restore_state` で行います。
- イベントは既存の `events::wire_events`（`data-action`・`data-action-input`・`data-action-change` のルート委譲）を使います。配線は `mount`・`hydrate` 共通の 1 か所で行い、両経路へ同じ並びで 1 回だけ入ります。
  `dispatch_action` は `Result<DispatchOutcome, JsValue>` を返します。`Ok` の中身の意味は `Runtime::dispatch_action` と同じです。
  `Err` は状態の更新後に DOM 更新のどこかが失敗したことを表します（一覧のキー重複など）。その場合も他の領域の更新は行います。
- headless 部品のクリックは `headless::wire_headless_component` が配線し、反映は `on_update` 経由の `apply` です。状態に応じて変わる属性（`data-state`・`aria-expanded` など）はテンプレートの束縛点にしてください。束縛点でない属性は更新されません。自分で `wire_headless_component` を呼ぶと二重配線になります。
- 更新は依存追跡を持たず、毎回すべての束縛点を前回値と比べ、変わったものだけ書きます。
- 配線の受け口:
  - `shared_component()` は状態を `Rc<RefCell<C>>` で返します。既存の `wire_*_component` へそのまま渡せます。ただし下の自動配線に含まれるもの（`wire_headless_component` など）へ渡すと二重配線になります。
  - `refresher()` は clone できる反映の入口です。`apply(&C)` は配線が状態の借用を握ったまま呼び、`refresh()` は借用を解放した後に呼び、`dispatch(name, payload)` は action を dispatch して反映します。
    何も書かず `Ok(false)` を返すのは、`apply` では反映中の再入のとき、`refresh` では反映中の再入か状態が可変借用中のときです。`apply` は状態の借用を取らないので、状態が可変借用中でも反映します。いずれも panic はしません。
    `on_update()` は既存配線の `on_update` 引数へ渡せるコールバックです。値を返さず、反映の失敗は捨てます。
  - `retain(value)` は配線が持つ値（`AnimationLoop` など）を `OwnedRuntime` と同じ寿命で保持します。`OwnedRuntime` を drop すると解放されます。
  - `apply_with_view_transition()`（feature `view-transitions`）と `apply_with_view_transition_named(preset)`（feature `view-transition-preset`）は、`OwnedRuntime` と `Refresher` の両方にあります。状態を変えて借用を解放した後に呼びます。状態はコールバックの実行時に読み、差分反映なので既存ノードは作り直されません。非対応のブラウザでは同期で反映します。状態が可変借用中か反映中なら DOM は変えず、失敗は捨てます。
  - 反映の書き込みは既定エスケープと `BoundValue` を経由し、新しい書き込み経路はありません。
  - layout-animation（feature `layout-animation`）: 一覧の FLIP は List 領域のコンテナに `data-fandhe-flip-auto` を付けると働きます（mount 時に 1 回だけ読みます）。shared-layout は領域の雛形が `data-fandhe-layout-id`（静的でも束縛でも）を持つと働き、領域のコンテナの子孫だけが対象です。
    JS の遷移が動くのは、旧い要素が DOM から外れ、新しい要素が同じ id を持つ構成（行の入れ替えなど）です。`apply_with_view_transition*` が UA に実際に委ねられたときは JS の FLIP と shared-layout を動かさず、`view-transition-name` を付けます。同期のフォールバックでは JS の FLIP と shared-layout が動きます。
- 自動配線: `mount`・`hydrate` は共通の `wire()` で、有効な feature の配線を `Cargo.toml` の `default` 配列の順に 1 回ずつ入れます（action-keydown だけは最後）。反映は `Refresher` が担います。配線の一覧は 15.3 にあります。
  - 同じ配線（`wire_headless_component`・`wire_*_component`・`wire_*_events`）を手で呼んでいる場合は外してください。残すと dispatch が 2 回走ります。
  - 配線が自分で DOM へ書く属性は雛形の束縛点にしないでください。束縛点は前回書いた値と比べるだけで DOM を読まないため、表示が古いまま残ります。該当するのは timer・number-input・pin-input・command の `data-state`・`hidden`・`data-selected`・桁の `value`、questionnaire・message-scroller・data-table の `data-step`・`aria-sort`・`data-sort`・`data-stuck`、carousel のインライン `style` と dragging 属性などです。headless のクリック配線は DOM を書かないため、逆に状態で変わる属性を束縛点にします（上記）。
  - timer は `OwnedRuntime` の root 要素自身を Timer Root（`data-scope="timer" data-part="root"`）にしたときだけ働きます。
  - pin-input の桁の値とフォーカスは、`OwnedView::read_back` が返す予約 field（`pin-input.<n>.focused`・`pin-input.<n>.digit.<i>`、`pin_input::parse_field`・`bound_value_for` へ委譲）から書き戻します。既定の `None` は DOM を書きません。値は OTP を含むため、表示用の束縛には使いません。
  - action-keydown は最後に登録し、部品専用の keydown が `preventDefault` したキーを譲ります。overlay・sidebar・command が消費する keydown では汎用の action を出さず、この排他は `Runtime` と同じです。
  - angle-slider と splitter の値を DOM に出すには、`OwnedView` の束縛点に `aria-valuenow` などを持たせます。
  - signature-pad: ポインタ入力を受けて `add-stroke` を反映します。ClearTrigger は headless のクリック配線が dispatch します。線（svg）は `template!` が svg を持てないため `OwnedRuntime` では描画しません（制限）。
  - questionnaire・message-scroller・data-table: 部品の通知（`questionnaire:*`・`message-scroller:load-more`・`data-table:*`）を `dispatch` で反映します。message-scroller と data-table は、配線の時点で DOM に存在するインスタンスだけが対象です。

### 15.2 SSR との契約

- SSR は `fandhe_frontend_core::render_template` の出力そのものとし、領域のコンテナ直下に空白を挟まず置きます。
- 領域の入れ子・コンテナ id の重複・ルート外のコンテナは `Err`（DOM に触れる前に拒否）です。
- 行の中の子一覧は `Region::NestedList { container, row, child }` で 1 段だけ持てます。`row` は `rows` の置き場を
  1 つ持ち、`child` は置き場を持ちません（`Template::nest_check` が不合格なら `mount`/`hydrate` は `Err`）。
  子の値は `OwnedView::child_row_count` / `child_row_key` / `child_row_value` で返します。SSR は
  `HtmlWriter::template_nested` で書きます。
- 子一覧は親のキー列・各子のキー列・総行数（`MAX_KEYED_LIST_ITEMS`）・総キーバイト数を DOM に触れる前に検証し、
  落ちたら領域は DOM を変えず `Err` です。子一覧へのアニメーションのフックは対象外です。
- hydrate は部分木全体の等価（`isEqualNode`）を 1 回だけ検証して採用します。SSR の後に属性・子要素・テキストが
  差し込まれていた、値が違う、件数が違う、値に CR が含まれる、のいずれでも領域を作り直します（fail-closed）。

### 15.2a 参照コンポーネント `AppState`

- `fandhe_frontend_wasm_full::owned_app_state` が `impl OwnedView for AppState` を持ちます。雛形・値の対応・SSR は `fandhe-frontend-interactive` の `owned_*` と `AppState::write_owned_for_hydration` です。
- CSR は `mount_app_state(root_id, state)`（wasm32）が骨格（`#interactive-root` と 2 つのコンテナ）を作ってから `OwnedRuntime::mount` します。骨格は定数名の `set_attribute` だけで作り、HTML は解釈しません。
- SSR の出力は `write_owned_for_hydration` の形（ルートに `data-hydrate-*`、配下に `#interactive-controls` と `#interactive-items`）を前提に hydrate します。旧い形からのフォールバックは `entry.rs` の切り替え（#4435）で扱います。
- `input` の `value` 束縛は属性に加えて live value にも反映します（`TemplateInstance::set` / `clear`）。

### 15.3 従来の `Runtime` 経路との違い

- `Runtime` が持つ keyed 照合・自己修復・読み戻し・`MutationObserver` の監視は、`OwnedRuntime` にはありません。外部スクリプトや拡張機能による DOM 改変の検知を失います。
- `Runtime::rerender` に当たる作り直しの API は持ちません（理由は `docs/design/csr-dom-ownership-model.md` の追補 #4421）。
- layout-animation は、入れ子の FLIP（外側のリストがサブツリーの動きを持つ方式）を持ちません（領域は入れ子にできません）。opt-in 属性の付け外しは mount 後に反映せず、shared-layout は root 全体ではなく領域の雛形が作る要素だけを対象にします。
- `OwnedRuntime` の反映は毎回全領域を通るため、FLIP の領域と `style` を束縛する `layout_id` の領域は、反映のたびにキー列と全束縛点の値を読み、前回の成功した反映の値と比べます（値の複製を 1 組保持します）。同じなら行の計測と進行中の FLIP・shared の停止を省くので、別の領域だけが頻繁に変わる構成でも FLIP は再始動せず収束します。代わりに、別の領域の行の増減で押し下げられただけの一覧は FLIP しません（`Runtime` も dirty field に関係する一覧だけを対象にしていました）。
- `OwnedRuntime` が既定で配線するのは次のとおりです（並びは `Runtime` と同じ。配線の受け口と自動配線の注意は 15.1）。常時: `events::wire_events`・readonly click guard・headless のクリック（`headless::wire_headless_component`）。各 feature が有効なとき: keynav・focus-visible・avatar・clipboard・timer・angle-slider・splitter・signature-pad・number-input・pin-input・command・sidebar・chart・chart-range・questionnaire・message-scroller・data-table・in-view・gesture・scroll-driver・drag-gesture・confetti・svg-path・hold-to-confirm・add-to-basket・magnetic・ticker・carousel-motion・text-animation・cursor・count-up・position・action-keydown（最後）。position の配線時と headless のクリック dispatch 後の再配置は、headless のクリック配線（`headless::wire_headless_component`）が担います（position は個別の配線を持ちません）。avatar・clipboard は dispatch 後に領域も反映します。手で同じ配線を足している場合は二重になるので外してください。
- drag-gesture の付け直しは List 領域だけが対象です。行の挿入は先行して `touch-action: none` を付け、雛形が `style`・`data-fandhe-drag-axis`・`data-fandhe-drag` を束縛するときは更新後に全行のスタイル・軸・`data-fandhe-dragging` を復元します。Single 領域の雛形が束縛を持つ場合、`style` の値が変わっても復元せず、`data-fandhe-drag-axis` の値が変わっても既存の要素の軸を更新せず、`data-fandhe-drag` を後から付けても `touch-action: none` を先に付けません（pointerdown のときに付けます）。
- `OwnedRuntime` は外部が付けた属性（`on*`・危険な URL・不正な `srcset` を含む）を除去も検知もしません。フレームワークが書く値は既定エスケープ・`BoundValue`・危険な URL の検証を通ります。代わりの対策は、CSP（`script-src` に `'unsafe-inline'` を含めず、インラインのイベントハンドラと `javascript:` URL の実行を禁じる）と、自身の DOM 操作で信頼できない値を `on*`・URL 属性へ書かないことです。決定記録は `docs/design/csr-dom-ownership-model.md` の追補 #4432・#4437 と `docs/policy/attribute-output-policy.md` §1 にあります。旧 `Runtime` は従来どおりです。
