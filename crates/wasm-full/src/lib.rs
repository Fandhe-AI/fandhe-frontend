//! `fandhe-frontend-wasm-full`: WASM 完全方式のクライアントランタイム。
//!
//! REQ-11（`docs/spec/archive/04-requirements.pre-behavior.md`）が既定とする「クライアントの
//! イベント処理・DOM 更新を Rust + WASM の safe な範囲に収める」方式の
//! 実装クレート。
//!
//! 本クレートは [`events`]（イベント委譲配線）・
//! [`dom::render_component_html`]（DOM 非依存の描画純粋関数）・[`hydration`]
//! （`data-hydrate-*` 属性からの状態復元、`docs/api/hydration-state-format.md`
//! 第 5 節）に加え、`OwnedRuntime`（`mount`/`hydrate` の公開 API・テンプレートの実体化と
//! `BoundValue` の直接書き込みによる DOM 更新・イベント配線・ハイドレーション関数群の統合、
//! `docs/design/wasm-full-architecture.md` 第 3.2 節の公開 API 凍結表）と
//! [`dispatch_and_render_headless`]（DOM 非依存のヘッドレス補助 API）を提供する。
//!
//! `OwnedRuntime` 自体・`mount`/`hydrate` は `web_sys::Element` を扱うため
//! `#[cfg(target_arch = "wasm32")]` でゲートし、native の
//! `cargo test --workspace` には持ち込まない（`events.rs`/`hydration.rs`/
//! `dom.rs` と同じ 2 層構成方針）。[`dispatch_and_render_headless`] は
//! DOM 非依存のためゲートせず、native から直接呼べる。
//!
//! 具象 `Component` 実装（例: `fandhe_frontend_interactive::AppState`）に対して
//! `#[wasm_bindgen]` エクスポートを薄く書き出すアプリ側エントリポイントの
//! 参照実装は `entry` モジュールが提供する
//! （`docs/design/wasm-full-architecture.md` 第 3.3 節、`#[wasm_bindgen]` はジェネリクスを
//! エクスポートできないため `OwnedRuntime<C>` はここで具象化しない）。
//!
//! [`csr`] モジュールは `fandhe_frontend_app::Loader` 経由の
//! CSR データ解決（`fandhe_frontend_app::Item` 系ページ）を担う別系統の 2 層構成
//! （DOM 非依存の純粋層）であり、`OwnedRuntime`/`entry`/[`hydration`]
//! （`fandhe_frontend_interactive::Component`/`AppState` 系の初期表示・イベント処理）
//! とは独立に、クライアント側で新規データ解決が必要になった場合の入口を
//! 提供する。初期表示（ハイドレーション）では呼ばない
//! （`docs/design/loader-trait-design.md` §4・§7.3、`csr` モジュール doc 参照）。
//!
//! [`headless`] モジュールは headless-ui（`fandhe-frontend-headless-ui`）の
//! `data-scope`/`data-part`（anatomy セレクタ）クリックを
//! `fandhe_frontend_interactive::dispatch` の文字列アクションへ写像する、
//! [`events`] とは独立した配線基盤を提供する。headless-ui のマークアップは
//! `data-action` を持たないため `events::wire_events` の対象外であり、
//! 本モジュールが (`data-scope`, `data-part`) の静的マッピング表を持つ別系統
//! の配線層として補う。
//!
//! [`nav`] モジュールはクライアント側ルーティング
//! （history API 連携・URL 同期・遷移時 loader 配線）を担う。[`csr`] の
//! loader 解決層を再利用しつつ、`data-nav` クリック委譲・`popstate` 連携・
//! DOM サブツリー差し替え（`fandhe_frontend_wasm_client::build_dom_node` 経由、
//! `set_inner_html` 不使用）という独自の配線層を持つ。`OwnedRuntime`/`entry`
//! の状態管理（`fandhe_frontend_interactive::Component`）とは独立した別系統であり、
//! 遷移後のインタラクティブ要素再配線は本クレートのスコープ外（#374 計画
//! §8 参照）。
//!
//! [`overlay`] モジュールは `fandhe-frontend-headless-ui`
//! の Dialog/Popover/Menu/Tooltip 共通の閉鎖制御（Escape キー・外側
//! インタラクション）を担う。`events`/`nav` と同じ 2 層構成
//! （DOM 非依存の純粋ロジック層 + `#[cfg(target_arch = "wasm32")]` 配線層）を
//! 踏襲し、実際の `"close"` dispatch・再描画は呼び出し側（#580 統合層）の
//! 責務として通知（コールバック）のみを提供する。
//!
//! [`position`] モジュールは `fandhe-frontend-headless-ui`
//! の `positioning`（`compute_position`/`css_vars_style`、純粋関数）へ実 DOM
//! 計測値（anchor 矩形・floating/viewport 寸法）を注入し、Popover/Tooltip/
//! Menu/Select の `positioner`/`arrow` へ算出済み `style`/`data-side`/
//! `data-align` を反映する。`events`/`overlay` と同じ 2 層構成を踏襲し、
//! scroll/resize イベント契機の離散的な再計算（`autoUpdate` 相当の連続監視は
//! 非採用、`docs/design/anchor-positioning-design.md` §4.3）を提供する。
//! `headless::wire_headless_component` は配線時・dispatch 成功後の 2 箇所で
//! `position::reposition_within` を自動的に呼び、thread_local 単一の
//! `PositionController` を遅延生成する
//! （`docs/design/wasm-full-architecture.md` §34）ため、利用者が
//! `PositionController` を明示的に組み立てなくても popover/tooltip/menu の
//! 実座標が反映される。この自動呼び出しは feature `"position"`（既定 on）
//! でゲートする。`position` モジュール自体・公開 API はゲート対象外
//! （下記「配線群別 feature」対応表参照）。
//!
//! [`tooltip`] モジュールは Tooltip の
//! `openDelay`/`closeDelay`/`interactive`（表示・非表示遅延タイマーと
//! content 内ポインタ移動時の維持）を担う。`overlay` と同じ 2 層構成を
//! 踏襲するが、`pointerenter`/`pointerleave` がバブリングしないため
//! document への委譲登録ではなく trigger/content 要素への直接登録を行う点が
//! 異なる。`overlay` の `OverlayKind::Tooltip` は本モジュールと競合しない
//! よう `close_on_interact_outside = false`（スタック非参加）を既定として
//! いる（`overlay.rs` 冒頭 doc 参照）。実際の `"open"`/`"close"` dispatch・
//! 再描画は呼び出し側（#580 統合層）の責務として通知のみを提供する。
//!
//! [`headless_avatar`] モジュールは
//! `fandhe-frontend-headless-ui` の Avatar（`avatar` モジュール）が公開する
//! `data-scope="avatar"`/`data-part="image"/"fallback"` 契約に対し、実 DOM の
//! `img` 要素の `load`/`error` イベント検知グルーを提供する。`load`/`error`
//! はバブリングしないため、`events`/`keynav`/`overlay` の委譲（バブリング
//! フェーズ）とは異なり **capture フェーズ**でルート要素へ委譲する
//! （同モジュール doc 参照）。
//!
//! [`focus_trap`] モジュールは Dialog の
//! `aria-modal="true"` 時のフォーカストラップ（Tab 循環・初期フォーカス）と、
//! 閉鎖時のトリガーへのフォーカス復帰を担う。[`overlay`] と同じ 2 層構成
//! （DOM 非依存の純粋ロジック層 + `#[cfg(target_arch = "wasm32")]` 配線層）を
//! 踏襲し、`"close"` dispatch・再描画・DOM の open/close 属性更新は行わない
//! （`FocusTrapController::push_trap`/`FocusTrapController::pop_trap`
//! （`#[cfg(target_arch = "wasm32")]` のみ公開）を Dialog の open/close
//! タイミングで呼ぶのは #580 統合層の責務）。
//!
//! [`focus_visible`] モジュールは Switch/RadioGroup/
//! Checkbox の hidden-input パターン（実フォーカスが visually-hidden な
//! ネイティブ `<input>` にあり、視覚上のパーツと分離している構成）で
//! フォーカスリングを CSS だけで伝播できない問題を補う。`keynav`/`events`
//! と同じ 2 層構成を踏襲し、hidden-input の focusin/focusout と
//! `:focus-visible` 判定に基づき `fandhe-frontend-headless-ui` が契約する
//! `data-focus-visible` 存在属性を境界パーツへ付け外しするのみで、
//! `dispatch`・状態機械へは一切波及しない。
//!
//! [`splitter`] モジュールは
//! `fandhe-frontend-headless-ui` の Splitter（`splitter` モジュール）が
//! Root/Panel/ResizeTrigger の anatomy と dispatch 契約
//! （`SplitterAction::{Increment, Decrement, SetToMin, SetToMax}`）までを
//! 提供する一方、矢印キーによるリサイズの実 DOM 配線を担う。方向
//! （ArrowLeft/ArrowRight の増減
//! 方向）を符号化できない `crate::headless::MAPPING_TABLE` へは乗せられない
//! ため、`crate::angle_slider` と同型の独立配線モジュールとして切り出す
//! （`splitter` モジュール doc 参照）。
//!
//! [`command`] モジュールは `fandhe-frontend-headless-ui`
//! の Command（`command` モジュール）が SSR マークアップ・
//! 絞り込み純粋関数・状態機械までを提供する一方、実 DOM 上の入力絞り込み
//! 反映・矢印キーによる行選択・Enter による実行フック・Cmd/Ctrl+K での
//! dialog 開閉の配線を担う（詳細は
//! `command` モジュール doc 参照）。
//!
//! [`keynav`] モジュールは
//! Tabs/Accordion/Menu/Select/RadioGroup/Listbox/Menubar に加え Calendar
//! （`fandhe-frontend-headless-ui` `calendar` モジュール）の gridcell 間
//! フォーカス移動を提供する（`keynav` モジュール doc §Calendar 参照）。
//!
//! [`content_height`] モジュールは
//! collapsible / accordion（`fandhe-frontend-headless-ui` の disclosure 系）
//! の content 要素が closed のとき `hidden` を持つ契約
//! （`height: auto` への CSS トランジションを成立させられない制約）を
//! 変えないまま、実測高さを CSS カスタムプロパティ
//! `--fandhe-content-height` へ書き込む部品非依存の共通ヘルパーを提供する。
//! `chart`/`sidebar` と同じ 2 層構成を踏襲し、対象パーツは
//! `(data-scope, data-part)` の静的表のみで宣言する。
//! `headless::wire_headless_component` から dispatch 成功後の再描画に
//! 続けて自動的に呼ばれ、headless-ui 側の変更は伴わない
//! （`content_height` モジュール doc 参照）。
//!
//! [`message_scroller`] モジュールは
//! Message Scroller（`fandhe-frontend-headless-ui` `message_scroller`
//! モジュール）の最下部追従（stick-to-bottom）・新着検知・履歴読み込み
//! 時のスクロール位置維持を配線する。`questionnaire`/`sidebar` と同じ
//! 2 層構成を踏襲し、`OwnedRuntime::mount`/`hydrate` の双方から
//! `Self::wire_questionnaire` の直後で配線する（`message_scroller`
//! モジュール doc 参照）。
//!
//! [`data_table`] モジュールは DataTable
//! （`fandhe-frontend-headless-ui` `data_table` モジュール）のソート
//! トリガー・列表示切替・select-all `indeterminate`・ページング操作の
//! DOM 配線を担う。`message_scroller`/`questionnaire` と同じ 2 層構成を
//! 踏襲し、`OwnedRuntime::mount`/`hydrate` の双方から
//! `Self::wire_message_scroller` の直後で配線する（`data_table` モジュール
//! doc 参照）。
//!
//! [`in_view`] モジュールはアプリ側マークアップ
//! が opt-in した任意要素のビューポート進入/離脱を `IntersectionObserver`
//! で検知し `data-in-view` 属性の付け外しで反映する。
//! `docs/design/motion-reference-adoption-policy.md` §4 の「群 B: 小さな
//! DOM 配線」分類に従い `fandhe-frontend-animation` の `Driver`/`Target`
//! 連携は持たない。`OwnedRuntime::mount`/`hydrate` の双方から
//! `Self::wire_data_table` の直後で配線する（`in_view` モジュール doc
//! 参照）。
//!
//! 本クレートの自作コードは safe Rust のみとし、`unsafe` は `wasm-bindgen` /
//! `web-sys` の FFI 境界（依存クレート内部・自動生成コード）に限定する
//! （`docs/policy/unsafe-boundary.md` 第 2 節）。自作コードでの新規 `unsafe` 追加を
//! ビルド時に検出するため `#![deny(unsafe_code)]` を採用する
//! （`#[wasm_bindgen]` 展開コードが内部で `unsafe` を含むため `forbid` は不採用。
//! `wasm-client` と同方針）。この `deny` 属性はソース側の `#[allow(unsafe_code)]`
//! で上書き可能なため、属性の実在・`unsafe` トークン不在・`allow` 上書き不在の
//! 3 点を `core/tests/unsafe_boundary.rs`（`DENY_UNSAFE_FFI_MEMBERS`）が
//! CI（`.github/workflows/ci.yml` の `forbid-unsafe` ジョブ）で機械的に強制し、
//! アプリロジック層への forbid(unsafe_code) 相当の CI 強制を実現する。
//!
//! # 配線群別 feature（イシュー #2326）
//!
//! `OwnedRuntime::mount`/`hydrate` が呼ぶ配線（`wire_*`）は、配線
//! 1 件 = feature 1 件（既定 on）へ分割されている。目的は REQ-11 gzip 上限
//! （200,000 B）に対する余地確保
//! （`docs/design/wasm-full-feature-gating-evaluation.md` §6 (ii)）であり、
//! 既定はすべて on のため既定構成の挙動・`bundle_size` 実測値は本変更で
//! 変わらない。
//!
//! 対応表（`mount`/`hydrate` の呼び出し順 = `Cargo.toml` の `default` 配列の順）:
//!
//! | 配線 | feature |
//! |---|---|
//! | `events::wire_events` | ゲートしない（`data-action` 委譲、全構成必須） |
//! | `keynav::wire_readonly_click_guard` | `headless-wiring`（readonly RadioGroup の click capture 保護） |
//! | `headless::wire_headless_component` | `headless-wiring`（`headless::MAPPING_TABLE` 全行のクリック dispatch、content_height・tabs_indicator の同期） |
//! | `keynav::wire_keynav` | `keynav` |
//! | `focus_visible::wire_focus_visible` | `focus-visible` |
//! | `OwnedRuntime::wire_avatar` | `avatar` |
//! | `OwnedRuntime::wire_clipboard` | `clipboard` |
//! | `OwnedRuntime::wire_timer` | `timer` |
//! | `OwnedRuntime::wire_angle_slider` | `angle-slider` |
//! | `OwnedRuntime::wire_splitter` | `splitter` |
//! | `OwnedRuntime::wire_signature_pad` | `signature-pad` |
//! | `OwnedRuntime::wire_number_input` | `number-input` |
//! | `OwnedRuntime::wire_pin_input` | `pin-input` |
//! | `OwnedRuntime::wire_command` | `command` |
//! | `sidebar::wire_sidebar_events` | `sidebar` |
//! | `chart::wire_chart_events` | `chart` |
//! | `chart_range::wire_chart_range_events` | `chart-range` |
//! | `OwnedRuntime::wire_questionnaire` | `questionnaire` |
//! | `OwnedRuntime::wire_message_scroller` | `message-scroller` |
//! | `OwnedRuntime::wire_data_table` | `data-table` |
//! | `in_view::wire_in_view` | `in-view` |
//! | `gesture::wire_gesture` | `gesture` |
//! | `scroll_driver::wire_scroll_driver` | `scroll-driver` |
//! | `drag_gesture::wire_drag_gesture` | `drag-gesture` |
//! | `confetti::wire_confetti` | `confetti` |
//! | `svg_path::wire_svg_path` | `svg-path` |
//! | `hold_to_confirm::wire_hold_to_confirm` | `hold-to-confirm` |
//! | `add_to_basket::wire_add_to_basket` | `add-to-basket` |
//! | `magnetic::wire_magnetic` | `magnetic` |
//! | `ticker::wire_ticker` | `ticker` |
//! | `OwnedRuntime::wire_carousel_motion` | `carousel-motion` |
//! | `OwnedRuntime::wire_text_animation` | `text-animation` |
//! | `cursor::wire_cursor` | `cursor` |
//! | `count_up::wire_count_up` | `count-up` |
//! | `OwnedRuntime::wire_keydown` | `action-keydown` |
//!
//! [`overlay`]/[`tooltip`]/[`position`]/[`focus_trap`]/[`headless_file_upload`]/
//! [`headless_select`] は `OwnedRuntime` を経由しないアプリ側直接利用 API のため
//! gating 対象外（feature を持たない）。ただし [`position`] のみ例外があり、
//! `headless::wire_headless_component` 内の自動 positioning 呼び出し
//! （`ensure_global_controller`・`reposition_within` 2 箇所）は feature
//! `"position"`（既定 on）でゲートする
//! （`docs/design/wasm-full-architecture.md` §34.2）。`OwnedRuntime::mount`/
//! `hydrate` の呼び出しではない（`wire_headless_component` は上記対応表の
//! `headless::wire_headless_component` からゲートなしで呼ばれる）ため本対応表には
//! 含めないが、`position` モジュール自体・`pub use` は引き続きゲート対象外
//! のまま、この自動呼び出しのみを off にできる。
//!
//! [`stagger_index`] モジュールも `position` と同型の
//! 別枠 feature を持つ。`Refresher::apply` 内、keyed list の
//! 構造変化（`Insert`/`Move`）を DOM へ反映した直後の
//! `stagger_index::sync_stagger_index` 呼び出しのみを feature
//! `"stagger"`（既定 on）でゲートし、`stagger_index` モジュール自体・
//! `stagger_index_value` 公開関数はゲート対象外のまま維持する。本呼び出し
//! も `OwnedRuntime::mount`/`hydrate` の配線群呼び出しではない（`dirty` 更新
//! 経路から呼ばれる）ため上記対応表には含めない。`OwnedRuntime` は一覧の
//! 後段のフックから `stagger_index::sync_stagger_index_rows` を呼び、同じ
//! feature でゲートする。
//!
//! [`animation_driver`] モジュールも `position`/
//! `stagger` と同型の別枠 feature を持つ。`"animation-driver"`（既定 on）は
//! `dep:fandhe-frontend-animation` を有効化し [`animation_driver`] モジュール
//! （`fandhe-frontend-animation` の rAF Driver・DOM Target の薄い再公開）を
//! 公開するだけで、`OwnedRuntime::mount`/`hydrate` からの新規呼び出しは伴わない
//! （上記対応表には含めない）。
//!
//! [`view_transition`] モジュールも `position`/`stagger` と
//! 同型の別枠 feature を持つ。`OwnedRuntime::apply_with_view_transition`
//! （任意の状態更新を `document.startViewTransition()` でラップする新規公開
//! API）のみを feature `"view-transitions"`（既定 on）でゲートし、
//! `view_transition` モジュール自体・`view_transition::with_view_transition`
//! （[`nav`] モジュールの router 経由 View Transitions が
//! 使う共有実装）はゲート対象外のまま維持する。`nav.rs` 側の呼び出しは
//! feature に関わらず無条件で動作し続ける（新規公開 API と既存配線の
//! 責務分離）。本 API も `OwnedRuntime::mount`/
//! `hydrate` の配線群呼び出しではない（アプリ側から能動的に呼ぶ公開
//! メソッド）ため上記対応表には含めない。
//!
//! [`view_transition_name`] モジュールも別枠 feature
//! `"view-transition-name"`（既定 on）を持つが、`position`/`stagger` とは
//! ゲート対象が異なる: `OwnedRuntime` 内部の呼び出し箇所ではなく、
//! `view_transition_name::set_view_transition_name`（`OwnedRuntime` を経由
//! しないアプリ直接利用 API）自体の存在をゲートする（`entry` モジュール
//! と同型のパターン）。keyed list の `Insert`/`Move`/`Remove` に伴う
//! 自動書き戻しは持たない（値が呼び出し側の業務キー由来で DOM 順位置と
//! 無関係なため）。
//!
//! [`list_presence`] モジュールも [`stagger_index`] と
//! 同型の別枠 feature を持つ。`Refresher::apply` 内、keyed
//! list の構造変化コミットの前後（Before スナップショット・Remove 後の
//! ゴースト挿入）のみを feature `"presence"`（既定 on）でゲートし、
//! `list_presence` モジュール自体はゲート対象外のまま維持する。本呼び
//! 出しも `OwnedRuntime::mount`/`hydrate` の配線群呼び出しではない（`dirty`
//! 更新経路から呼ばれる）ため上記対応表には含めない。
//! `OwnedRuntime` は一覧の後段のフックから同じ feature で presence を呼ぶ。
//!
//! feature `"animate"`（既定 on）は上記いずれとも異なる
//! 特殊枠である: optional 依存 `fandhe-frontend-animation`
//! （`element.animate()` WAAPI 薄いラッパ）を
//! 有効化するだけで、対応する `wire_*` 呼び出し自体が本クレートに存在
//! しない（`data-*` 属性からの自動トリガー配線は後続 Phase 4 issue の
//! 責務）。したがって上記対応表のいずれにも含めず、
//! `position`/`stagger`/`animation-driver`/`view-transitions`/
//! `view-transition-name` と同じ「別枠 feature」として扱う。
//! optional 依存を有効化するだけ
//! では推移的依存はアプリ側の名前解決に公開されないため、本クレートは
//! `"animate"` feature
//! 有効時のみ `pub use fandhe_frontend_animation;` で crate 自体を
//! 再エクスポートする。アプリは自前で `fandhe-frontend-animation` に
//! 依存を追加しなくても
//! `fandhe_frontend_wasm_full::fandhe_frontend_animation::animate::{animate, ...}`
//! で呼び出せる。
//!
//! ## `default-features = false` 利用者の契約
//!
//! `default-features = false` を使う利用者は、上記対応表の配線群別
//! feature（32 件）に対応する配線と、別枠 feature（`position`・`stagger`・
//! `animation-driver`・`view-transitions`・`view-transition-name`・
//! `view-transition-preset`・`animate`・`layout-animation`・`presence`）
//! が有効にする機能を失う。従来どおりにするには、`Cargo.toml` の `default`
//! 配列（正）にある feature を明示する。利用者向けの列挙と移行手順は
//! `docs/guides/wasm-full-features.md` §7（`entry` のエクスポートが不要なら
//! `wasm-bindgen-exports` は省略可）。
//!
//! ## `wire_signature_pad_component` を `OwnedRuntime` 経由せず直接呼ぶ利用者への移行手順
//!
//! `headless_signature_pad::wire_signature_pad_component` が配線するのは
//! SignaturePad のポインタ座標収集のみで、ClearTrigger のクリック配線は
//! `OwnedRuntime` が `headless-wiring`（`signature-pad` が含意）で
//! 配線する `headless::wire_headless_component` が担う。
//! `OwnedRuntime::mount`/`hydrate` を使う利用者は自動配線されるため影響しないが、`OwnedRuntime` を経由せず
//! `wire_signature_pad_component` を直接呼ぶ利用者（自前のマウント処理を
//! 組み立てているアプリ）は、既定 feature 構成であっても ClearTrigger の
//! クリック配線を得られない。上記 `default-features = false` 節の feature
//! 列挙を明示しても補われない。
//!
//! 従来どおり ClearTrigger のクリックを配線するには、
//! `wire_signature_pad_component` の呼び出しに加えて
//! `headless::wire_headless_component` を同じ `root`/`component` へ
//! 明示的に呼ぶこと
//! （`on_update` は SignaturePad 側と同じ束縛点更新ロジックを渡してよい）。
//!
//! ## `headless-wiring`
//!
//! feature `headless-wiring`（既定 on）が `OwnedRuntime` の headless クリック配線
//! （`headless::wire_headless_component`。content_height・tabs_indicator の同期を含む）と
//! readonly RadioGroup の click guard の配線をゲートする。scope feature 15 件
//! （`listbox` を除く）と配線群別 feature `sidebar`・`signature-pad`・`pin-input` の
//! 計 18 件が含意する。`default-features = false` でこれらを選ばない構成では
//! 配線されず、`position` の自動再配置も働かない。
//! `events::wire_events` だけが feature に関わらず常時配線される。
//!
//! ## `keynav` off 時の注意
//!
//! readonly RadioGroup の click capture 保護は
//! `keynav::wire_readonly_click_guard` へ分離済みで、`keynav` の
//! 有効/無効に関わらず `headless-wiring` で登録される
//! （`docs/design/wasm-full-headless-wiring-gate.md`）。`keynav` を off にした場合に失われるのはキーボード操作
//! （Arrow/Home/End/typeahead 等）のみである。
//!
//! ## 新規配線を追加する場合の規約
//!
//! 新しい `wire_*` を `mount`/`hydrate` へ追加するときは次の手順に従う
//! （`Cargo.toml` の `[features]` 直前コメントにも同内容を記載）:
//!
//! 1. `Cargo.toml` の `[features]` へ同名 feature（`= []`）を追加し
//!    `default` へ列挙する。
//! 2. `mount`/`hydrate` 双方の呼び出し文と対応する private `fn wire_*`
//!    定義（存在する場合）へ `#[cfg(feature = "...")]` を付ける。
//! 3. 本節の対応表と `Cargo.toml` のコメントを更新する。
//! 4. `--no-default-features --features wasm-bindgen-exports` / 既定 /
//!    `--all-features` の 3 構成で `cargo check --target
//!    wasm32-unknown-unknown` と `cargo clippy --all-targets` を確認する。
//!
//! 呼び出し列の順序・表の順序・`default` 配列の順序を揃えること。
//!
//! # scope feature（イシュー #2327）
//!
//! 上記の配線群別 feature（`wire_*` 呼び出し単位）とは独立の第 2 軸
//! として、`headless::MAPPING_TABLE`（33 行、行を持つ scope は 18）の各行と
//! `keynav::wire_keynav` 内部の `match scope` 分岐（13 arm）を、
//! 部品（scope）単位の feature 16 件（既定 on）で cfg ゲートしている。
//! 配線群別 feature は「その配線を呼ぶか否か」を切り替えるのに対し、
//! scope feature は「`keynav::wire_keynav` 自体は呼ぶが、特定 scope の
//! クリック dispatch・キーボード操作だけを個別に外せる」ための粒度
//! である。両軸は独立: 「クリックだけ使いキーボード操作は不要」=
//! 当該 scope feature のみ、「キーボード操作も使う」= `keynav` +
//! 当該 scope feature。
//!
//! 対応表（feature 名 = MAPPING_TABLE の `scope` 文字列。keynav の arm
//! リテラルが scope 文字列と異なる場合のみ併記する）:
//!
//! | feature | MAPPING_TABLE 行数 | keynav の match arm |
//! |---|---|---|
//! | `accordion` | 1 | `"accordion"` |
//! | `calendar` | 3 | `"calendar"` |
//! | `collapsible` | 1 | なし |
//! | `combobox` | 3 | `"combobox"` |
//! | `dialog` | 2 | なし |
//! | `listbox` | 0（keynav 専用） | `"listbox"` |
//! | `menu` | 4 | `"menu"` |
//! | `menubar` | 3 | `"menubar"` |
//! | `navigation-menu` | 1 | `"navigation-menu-trigger"`・`"navigation-menu-link"` |
//! | `popover` | 2 | なし |
//! | `radio-group` | 1 | `"radio"`・`change` リスナー（[`keynav`] の `handle_radio_change`） |
//! | `select` | 3 | `"select"` |
//! | `tabs` | 1 | `"tabs"`・bubble click の `handle_trigger_click` |
//! | `toggle-group` | 1 | `"toggle-group"` |
//! | `tooltip` | 1 | なし |
//! | `tree-view` | 2 | `"tree-view"`・`initialize_tree_roving_tabindex`・capture/bubble の tree 復元 |
//!
//! （配線群別 feature の `sidebar`・`signature-pad`・`pin-input` は、
//! それぞれの MAPPING_TABLE 行〔2 行／1 行／1 行〕も同名 feature でゲート
//! する。上表の 16 件とは別なので上表には含めない。）
//!
//! `tooltip`/`select`/`menu` 等の feature 名は MAPPING_TABLE 行・keynav
//! 分岐のみを gate し、[`tooltip`]/[`headless_select`]/[`overlay`]/
//! [`position`]/[`focus_trap`] モジュール（`OwnedRuntime` を経由しないアプリ
//! 直接利用 API）は引き続き gating 対象外である（上記配線群別 feature の
//! 節と同じ境界）。
//!
//! readonly RadioGroup の click capture 保護（`keynav::wire_readonly_click_guard`）
//! は `keynav` に依存せず `headless-wiring`（`headless-wiring` 節の 18 件が含意）で配線される
//! （`keynav::wire_keynav` から分離済みで、`radio-group` を off にしても `headless-wiring` が
//! 有効な限り保護は失われない。
//! `crates/wasm-full/tests/keynav_browser.rs` の
//! `radio_group_readonly_click_is_suppressed_by_readonly_click_guard_without_wire_keynav`
//! が実測で固定する）。
//!
//! ## `default-features = false` 利用者の契約（scope feature）
//!
//! `default-features = false` を使う利用者は、上表の 16 feature が gate
//! する MAPPING_TABLE 行・keynav 分岐を失う。従来どおりにするには、
//! 上表の 16 feature に加え、配線群別 feature（`sidebar`・`signature-pad`・
//! `pin-input` を含む）を明示する。
//!
//! ## 新規 MAPPING_TABLE 行・keynav match arm を追加する場合の規約
//!
//! `Cargo.toml` の `[features]` 直前コメントの規約 (a')〜(d') と同内容:
//! 対象 scope の feature が既存であればそれを、無ければ同名 feature を
//! 新設して `default` へ列挙し（(a')）、`headless::MAPPING_TABLE` の行・
//! `keynav::wire_keynav` の arm へ `#[cfg(feature = "...")]` を付け
//! （(b')）、本節・`Cargo.toml` のコメント・
//! `docs/design/wasm-full-architecture.md` §12/§33 を更新し（(c')）、
//! `crates/wasm-full/tests/feature_gating_contract.rs` が新しい対応を
//! 機械検知することを確認する（(d')）。

//! # CSR ランタイム
//!
//! 所有権モデルの CSR ランタイム [`owned_dom::OwnedRuntime`] を常に提供する。
//! 詳細は `docs/guides/wasm-full-features.md` §15。
#![deny(unsafe_code)]

#[cfg(feature = "add-to-basket")]
pub mod add_to_basket;
pub mod angle_slider;
#[cfg(feature = "animation-driver")]
pub mod animation_driver;
#[cfg(feature = "carousel-motion")]
pub mod carousel_motion;
pub mod chart;
pub mod chart_range;
pub mod command;
#[cfg(feature = "confetti")]
pub mod confetti;
pub mod content_height;
#[cfg(feature = "count-up")]
pub mod count_up;
pub mod csr;
#[cfg(feature = "cursor")]
pub mod cursor;
pub mod data_table;
#[cfg(feature = "drag-gesture")]
pub mod drag_gesture;
pub mod events;
pub mod focus_trap;
pub mod focus_visible;
pub mod gesture;
pub mod headless;
pub mod headless_avatar;
pub mod headless_clipboard;
pub mod headless_file_upload;
pub mod headless_select;
pub mod headless_signature_pad;
pub mod headless_timer;
#[cfg(feature = "hold-to-confirm")]
pub mod hold_to_confirm;
pub mod hydration;
pub mod in_view;
#[cfg(feature = "action-keydown")]
pub(crate) mod keydown_claim;
pub mod keynav;
#[cfg(feature = "layout-animation")]
pub mod layout_flip;
#[cfg(feature = "presence")]
pub mod list_presence;
#[cfg(feature = "magnetic")]
pub mod magnetic;
pub mod message_scroller;
pub mod nav;
pub mod number_input;
pub mod overlay;
pub mod owned_app_state;
pub mod owned_dom;
#[cfg(any(
    feature = "layout-animation",
    feature = "presence",
    feature = "stagger",
    feature = "drag-gesture"
))]
pub(crate) mod owned_list_hooks;
#[cfg(feature = "pin-input")]
pub mod pin_input;
pub mod position;
pub mod questionnaire;
#[cfg(feature = "scroll-driver")]
pub mod scroll_driver;
#[cfg(feature = "layout-animation")]
pub mod shared_layout;
pub mod sidebar;
pub mod splitter;
pub mod stagger_index;
#[cfg(feature = "svg-path")]
pub mod svg_path;
pub mod tabs_indicator;
#[cfg(feature = "text-animation")]
pub mod text_animation;
#[cfg(feature = "ticker")]
pub mod ticker;
pub mod tooltip;
pub mod view_transition;
pub mod view_transition_name;
pub mod view_transition_preset;

// `wasm-bindgen-exports` feature（既定 on）でエクスポート面を
// 切り離せるようにする。`entry` はアプリ側の薄い `#[wasm_bindgen]`
// エクスポート参照実装であり、rlib 経由で本クレートに依存するだけの
// 利用者（自前の OwnedRuntime<C> 組み立て・独自エントリポイントを持つアプリ）が
// `default-features = false` を選べば、自アプリの `#[wasm_bindgen]`
// エクスポートとの名前衝突・バンドル肥大を避けられる
// （`Cargo.toml` の `[features]` doc・`wasm-client/Cargo.toml` の同型 feature
// 参照）。
#[cfg(all(target_arch = "wasm32", feature = "wasm-bindgen-exports"))]
pub mod entry;

// `fandhe-frontend-animation` は本クレートの optional 依存にすぎず、
// `animate` feature を有効化しただけではアプリ側の名前解決に公開されない
// （アプリが `fandhe-frontend-animation` を自前で直接依存させない限り
// `fandhe_frontend_animation::...` を書けない）。本クレート経由の利用パス
// （docs/lib.rs 上部の対応表コメントが前提とする経路）を実際に機能させる
// ため、`animate` feature 有効時のみ crate 自体を再エクスポートする。
#[cfg(feature = "animate")]
pub use fandhe_frontend_animation;

mod dom;

// integration test（`tests/dom_update.rs`・`tests/runtime_headless.rs`）から
// 呼べるよう再エクスポートする。`dom` モジュール自体は crate 内部実装
// （`docs/design/wasm-full-architecture.md` 第 3.1 節の「内部」区分）のため非 pub の
// ままとし、公開面はこの再エクスポートのみに絞る。
pub use dom::render_component_html;

use fandhe_frontend_interactive::Component;

/// DOM 非依存のヘッドレス補助 API（`docs/design/wasm-full-architecture.md` 第 3.2 節の
/// 公開 API 凍結表）。
///
/// `fandhe_frontend_interactive::dispatch` で状態を更新し、`component.view()`（描画前の
/// `fandhe_frontend_core::Node` 木）を返すのみで、`fandhe_frontend_core::render()`・DOM のいずれも
/// 経由しない。native の単体テスト・Node 計測（TASK-11.5/11.6）が
/// wasm32 ターゲット・実 DOM を介さずに「dispatch 後の状態」を検証できるように
/// するためのヘルパーであり、`OwnedRuntime::mount`/`hydrate` の
/// 内部実装（テンプレートの実体化と `BoundValue` 経由の書き込みのみで DOM を更新する）とは
/// 別経路である。
///
/// 未知のアクション名（`fandhe_frontend_interactive::dispatch` が `false` を返す場合）でも
/// 状態は変更されず、その時点の `component.view()` を返す（安全側 no-op、
/// 不変条件 4）。
///
/// DOM・`web-sys` に一切依存しないため、native の
/// `cargo test --workspace`（`tests/runtime_headless.rs`）から wasm32
/// ターゲット・実 DOM を介さずそのまま呼べる（ゲートしない）。
pub fn dispatch_and_render_headless<C: Component>(
    component: &mut C,
    name: &str,
    payload: &str,
) -> fandhe_frontend_core::Node {
    fandhe_frontend_interactive::dispatch(component, name, payload);
    component.view()
}

/// `OwnedRuntime::dispatch_action` の結果。DOM 非依存のため
/// native からも参照できる（ゲートしない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchOutcome {
    /// action が受理され `update` が呼ばれた（dirty が空で DOM 更新がなくてもこれ）。
    Dispatched,
    /// 未知 action または不正 payload。状態も DOM も変更しない。
    UnknownAction,
    /// `component` の借用が取れず（再入）、状態も DOM も変更しなかった。
    Reentrant,
}
