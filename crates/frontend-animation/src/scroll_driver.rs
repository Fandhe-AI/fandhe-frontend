//! scroll ドライバ（`animation-timeline: view()` の機能検出 + 非対応時の
//! `scroll`/`resize` + rAF による progress 計算フォールバック）。
//!
//! # 背景
//!
//! CSS `animation-timeline: view()` による scroll-driven reveal
//! （`fandhe-frontend-pre-styled-ui` の `SlotRecipe::scroll_reveal`）の非対応
//! ブラウザ向け JS フォールバックを担う。本モジュールは「進入率（0.0〜1.0）
//! の計算」「DOM 計測（`getBoundingClientRect`/`innerHeight`）」「rAF ループ
//! 補助」のみを提供する。機能検出結果に応じた配線対象の選択・イベント
//! リスナー登録は `fandhe-frontend-wasm-full` の責務である
//! （`crates/wasm-full/src/scroll_driver.rs`、3 層構成、
//! `docs/design/motion-reference-adoption-policy.md` §6）。
//!
//! # 進捗 custom property の契約
//!
//! [`SCROLL_PROGRESS_PROPERTY`] へ書き込む値は要素のビューポート進入率
//! （0.0〜1.0）である。`crates/pre-styled-ui/` 側でこの変数を読む
//! `@supports not (animation-timeline: view())` フォールバック CSS の追加は
//! スコープ外（別クレート・別 publish チェーンを要するため）。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

// wasm32 以外では `update_element_progress` が `Target::write` を呼ばない
// no-op 分岐のみコンパイルされるため（`raf_driver.rs` の
// `#[cfg(target_arch = "wasm32")] use wasm_bindgen::JsCast;` と同型）、
// この import も同じ cfg でガードする（未使用 import の警告を避ける）。
#[cfg(target_arch = "wasm32")]
use fandhe_animation::target::Target;
// `find_scroll_container` の `dyn_into::<web_sys::HtmlElement>()` に必要
// （同上の理由で wasm32 限定 import）。
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

use crate::dom_target::DomTarget;
use crate::raf_driver::AnimationLoop;

/// scroll-driven reveal の進捗を書き込む CSS カスタムプロパティ名。
///
/// `crates/pre-styled-ui/src/recipe.rs` の `SlotRecipe::scroll_reveal` が
/// 参照する `--fandhe-motion-scroll-reveal-distance`（距離のみ）とは別の
/// 変数であり、本モジュールが新規に定義する進捗専用の契約である。
pub const SCROLL_PROGRESS_PROPERTY: &str = "--fandhe-motion-scroll-progress";

/// `compute_progress` の純粋な進捗計算（DOM 非依存、native `cargo test` で
/// 検証可能）。
///
/// `animation-range: entry 0% entry 100%` を単純化した定義:
/// `progress = clamp01((viewport_height - rect_top) / rect_height)`。
///
/// - `rect_top == viewport_height`（要素の上端がビューポート下端に到達した
///   瞬間）で `progress == 0.0`
/// - `rect_top == viewport_height - rect_height`（要素の下端がビューポート
///   下端に到達した瞬間、要素高さぶん進入した状態）で `progress == 1.0`
/// - `rect_height <= 0.0`（高さ 0 の要素、またはゼロ割り回避）は既に
///   「入り終わっている」とみなし `1.0` を返す（パニックしない）
///
/// 要素がビューポートより高い場合の CSS `animation-range` 仕様準拠の
/// 厳密な entry/exit 重複域計算は扱わない既知の単純化である。
#[must_use]
pub fn compute_progress(rect_top: f64, rect_height: f64, viewport_height: f64) -> f64 {
    compute_progress_for_range(rect_top, rect_height, viewport_height, ProgressRange::Entry)
}

/// [`compute_progress`]/[`compute_progress_for_range`] が計算する進捗の
/// 区間。
///
/// CSS Scroll-driven Animations の `view-timeline-range`（`entry`/`cover`/
/// `contain`）の命名意図に対応する（本モジュールは `entry`/`exit` を
/// 単純化して 1 本の進捗値として扱うため、`exit`/`entry-crossing`/
/// `exit-crossing` は持たない）。
///
/// `crates/wasm-full/src/scroll_driver.rs` の
/// `data-fandhe-scroll-progress` 属性値（`""`/`"entry"`/`"cover"`/
/// `"contain"`）が本 enum へ厳格一致で変換される（未知値は `Entry`
/// へ fail-closed、REQ-1/A03 の「動的文字列をセレクタ・プロパティ名へ
/// 混ぜない」不変条件をこの変換層で満たす）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgressRange {
    /// 要素が侵入し始め（上端がビューポート下端に到達）～自身の高さぶん
    /// 侵入完了（下端がビューポート下端に到達）で 0→1（既存 `compute_
    /// progress` の定義、`fandhe-frontend-pre-styled-ui` の
    /// `SlotRecipe::scroll_reveal` が対応するネイティブ範囲
    /// `animation-range: entry 0% entry 100%`）。
    #[default]
    Entry,
    /// 要素がビューポートへ入り始めてから完全に出終わるまでの全期間で
    /// 0→1（`SlotRecipe::parallax` が対応するネイティブ範囲
    /// `animation-range: cover 0% cover 100%`）。
    Cover,
    /// 要素がビューポートに完全に収まっている期間で 0→1
    /// （`SlotRecipe::sticky_progress` が対応するネイティブ範囲
    /// `animation-range: contain 0% contain 100%`）。
    Contain,
}

/// [`compute_progress`] の範囲拡張版（DOM 非依存、native `cargo test` で
/// 検証可能）。`compute_progress` は `ProgressRange::Entry` 固定のラッパ。
///
/// 座標系は `compute_progress` と同じ: `rect_top` はビューポート上端からの
/// 相対位置（下方向が正）、`rect_height`/`viewport_height` は非負を想定する。
///
/// # `Cover`
///
/// 0% は要素上端がビューポート下端に到達した瞬間（`Entry` 0% と同一）、
/// 100% は要素下端がビューポート上端に到達した瞬間。
/// `progress = (viewport_height - rect_top) / (viewport_height + rect_height)`。
/// 分母が 0 以下（両方の高さが 0）は「既に通過済み」として `1.0` を返す。
///
/// # `Contain`
///
/// `rect_height <= viewport_height` で定義: 0% は要素が初めて完全に収まった
/// 瞬間（`Entry` 100% と同一）、100% は要素上端がビューポート上端に到達する瞬間。
/// `progress = (viewport_height - rect_height - rect_top) / (viewport_height - rect_height)`。
/// `rect_height >= viewport_height` では CSS 仕様上 `contain` 区間が退化する
/// ため、`Cover` と同じ計算へフォールバックする既知の単純化を採る（進捗が
/// 一定値に張り付くより、スクロールに連動し続ける方が実用的）。
#[must_use]
pub fn compute_progress_for_range(
    rect_top: f64,
    rect_height: f64,
    viewport_height: f64,
    range: ProgressRange,
) -> f64 {
    match range {
        ProgressRange::Entry => {
            if rect_height <= 0.0 {
                return 1.0;
            }
            ((viewport_height - rect_top) / rect_height).clamp(0.0, 1.0)
        }
        ProgressRange::Cover => {
            let denom = viewport_height + rect_height;
            if denom <= 0.0 {
                return 1.0;
            }
            ((viewport_height - rect_top) / denom).clamp(0.0, 1.0)
        }
        ProgressRange::Contain => {
            let denom = viewport_height - rect_height;
            if denom <= 0.0 {
                // 要素がビューポート以上に高い: `contain` 区間が退化する
                // ため `Cover` の計算へフォールバックする（doc 参照）。
                return compute_progress_for_range(
                    rect_top,
                    rect_height,
                    viewport_height,
                    ProgressRange::Cover,
                );
            }
            ((denom - rect_top) / denom).clamp(0.0, 1.0)
        }
    }
}

/// 実行環境の判定結果（機能検出・`prefers-reduced-motion`）。
///
/// `wire_scroll_driver_with_env`（`crates/wasm-full/src/scroll_driver.rs`）が
/// テストからこの値を直接注入できるよう、[`Env::detect`] とは別に
/// [`Env::new`]（素のコンストラクタ）を公開する。headless Chrome は
/// `animation-timeline: view()` を既にネイティブ対応するため、フォール
/// バック経路の検証にはこの注入口が必須である。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Env {
    /// `CSS.supports("animation-timeline", "view()")` の結果（ネイティブ
    /// CSS 駆動に委譲できるかどうか）。
    pub scroll_timeline_supported: bool,
    /// `prefers-reduced-motion: reduce` の判定結果。
    pub reduced_motion: bool,
}

impl Env {
    /// テスト・明示指定用の素のコンストラクタ。
    #[must_use]
    pub fn new(scroll_timeline_supported: bool, reduced_motion: bool) -> Self {
        Self {
            scroll_timeline_supported,
            reduced_motion,
        }
    }

    /// 実ブラウザ環境から [`Env`] を検出する。
    ///
    /// `CSS.supports`/`matchMedia` の呼び出し自体が失敗する（API 不在・
    /// 例外）場合は、いずれも安全側（JS フォールバックを起動する・
    /// アニメーションを動かさない）へ fail-closed に倒す
    /// （security.md A05「不適切なセキュリティ設定」対応）。
    ///
    /// wasm32 以外のターゲット（native/SSR）では JS ホストが存在せず
    /// `web_sys::window()` 等の呼び出し自体が panic するため、`RafDriver::new`
    /// と同じ方針で JS 呼び出しを `cfg(target_arch = "wasm32")` でガードし、
    /// native では常に安全側デフォルト（非対応・reduced-motion）を返す。
    #[must_use]
    pub fn detect() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            let scroll_timeline_supported =
                web_sys::css::supports_with_value("animation-timeline", "view()").unwrap_or(false);
            let reduced_motion = web_sys::window()
                .and_then(|window| {
                    window
                        .match_media("(prefers-reduced-motion: reduce)")
                        .ok()
                        .flatten()
                })
                .map(|list| list.matches())
                .unwrap_or(true);
            Self {
                scroll_timeline_supported,
                reduced_motion,
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self {
                scroll_timeline_supported: false,
                reduced_motion: true,
            }
        }
    }
}

/// `element` の祖先を遡り、最も近いスクロールコンテナ（`overflow-y` の
/// 計算値が `visible`/`clip` 以外の要素）を返す。判定は計算値のみで行い、
/// 実際にスクロール可能か（`scrollHeight > clientHeight`）は問わない
/// （[`is_scroll_container`] 参照）。
///
/// ネイティブ `animation-timeline: view()` は近傍スクロールポートを基準に
/// するため、JS フォールバック（[`update_element_progress`]）も近傍コンテナを
/// 解決する（`crates/wasm-full/src/scroll_driver.rs` の doc コメント
/// 「ネストしたスクロールコンテナの双方を捕捉できる」との契約）。
///
/// `<html>`（`document.document_element()`）に到達したらページ全体スクロール
/// とみなし `None` を返す（表示領域は viewport と一致する。ネスト扱いして
/// `documentElement.getBoundingClientRect()`〔文書全体の高さ〕を基準にすると
/// 進捗が常に 1.0 付近へ張り付く）。
///
/// `<body>` は overflow-propagation
/// （<https://www.w3.org/TR/css-overflow-3/#overflow-propagation>）に従い
/// **条件付きで**除外する。`<html>` の `overflow-y` 計算値が `visible` のとき
/// だけ `<body>` の overflow は viewport へ伝播し、`body.getBoundingClientRect()`
/// はページスクロールに追従して固定されない領域になるため除外する。
/// `html { overflow: hidden }` 等で `visible` 以外なら伝播せず `<body>` 自身が
/// スクロールコンテナになり得る（例: `html { overflow: hidden }
/// body { height: 300px; overflow-y: auto }`）。無条件に除外すると実際の
/// スクロール領域を見逃して `window.innerHeight` 基準の誤った進捗を書くため、
/// 通常の候補として [`is_scroll_container`] で判定する。取得失敗時は
/// fail-closed に「伝播している」とみなし `<body>` を除外する。
#[cfg(target_arch = "wasm32")]
fn find_scroll_container(element: &web_sys::Element) -> Option<web_sys::Element> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let root = document.document_element();
    let body: Option<web_sys::Element> = document.body().map(JsCast::unchecked_into);

    // overflow-propagation: `<html>` の `overflow-y` 計算値が `visible`
    // （既定）でなければ、`<body>` から viewport への伝播は起こらない。
    let root_overflow_propagates = root
        .as_ref()
        .and_then(|root_el| window.get_computed_style(root_el).ok().flatten())
        .map(|style| {
            let overflow_y = style.get_property_value("overflow-y").unwrap_or_default();
            matches!(overflow_y.as_str(), "visible" | "")
        })
        .unwrap_or(true);

    let mut current = element.parent_element();
    while let Some(candidate) = current {
        if root.as_ref() == Some(&candidate) {
            return None;
        }
        let is_body = body.as_ref() == Some(&candidate);
        if is_body && root_overflow_propagates {
            return None;
        }
        if is_scroll_container(&window, &candidate) {
            return Some(candidate);
        }
        current = candidate.parent_element();
    }
    None
}

/// `el` が CSS の意味での「スクロールコンテナ」かどうかを判定する
/// （[`find_scroll_container`] の走査述語）。
///
/// `overflow-y` の計算値が `visible`/`clip`（スクロールポートを生成しない値）
/// 以外であればコンテナとみなす（CSS Overflow Module Level 3 の定義
/// <https://www.w3.org/TR/css-overflow-3/#scroll-container>）。
///
/// **意図的に `scrollHeight > clientHeight`（実際に溢れているか）は問わない**。
/// `animation-timeline: view()` の「近傍スクロールコンテナ」（view-notation
/// <https://drafts.csswg.org/scroll-animations-1/#view-notation>）は overflow
/// 特性のみで決まる。溢れを条件にすると、内容が収まっている
/// `overflow: hidden`/`auto`/`scroll` の祖先を読み飛ばして外側のコンテナや
/// `window` 基準で計算し、ネイティブ経路〔相対位置が変わらず進捗一定〕と乖離
/// する（例: 高さ 300px の `overflow: hidden` 内に高さ 100px の対象要素）。
///
/// スクロール範囲が無いコンテナが基準でも進捗は相対位置のみから決まり一定値
/// （典型的には `1.0` 付近）に留まる。「範囲が無いタイムラインは進行しない」
/// ネイティブ挙動の近似として妥当なので、除外する分岐は置かない。
#[cfg(target_arch = "wasm32")]
fn is_scroll_container(window: &web_sys::Window, el: &web_sys::Element) -> bool {
    let Ok(Some(style)) = window.get_computed_style(el) else {
        return false;
    };
    let overflow_y = style.get_property_value("overflow-y").unwrap_or_default();
    !matches!(overflow_y.as_str(), "visible" | "clip" | "")
}

/// [`update_element_progress_for_range`] が計測直前に呼ぶ、フィードバック
/// ループ除去のための計測ヘルパ。
///
/// # 背景（フィードバックループ）
///
/// `SlotRecipe::parallax`/`SlotRecipe::sticky_progress` のフォールバック CSS
/// （`@supports not (animation-timeline: view())`）は、[`SCROLL_PROGRESS_PROPERTY`]
/// の進捗を読んで**同じ要素**へ `translate`（parallax）/`scale`（sticky_progress）
/// を適用する。効果適用後の座標をそのまま計測すると、同じスクロール位置でも
/// 進捗値がフレームごとにずれ続ける（[`compute_progress_for_range`] が前提と
/// する「スクロール位置に対する線形補間」契約に反する）。`position: sticky`
/// （呼び出し側マークアップの責務）もピン留め中は `getBoundingClientRect().top`
/// が一定値に張り付き、`contain` 進捗が進まない。
///
/// # 是正方法
///
/// 計測直前に `translate`/`scale` を `none` へ、算出済みスタイルが
/// `position: sticky` の場合に限り `position` を `static` へ一時上書きして
/// から `getBoundingClientRect()` を呼び、直後に元の値へ戻す。`fixed`/
/// `absolute` 等 `sticky` 以外は変更しない（無関係な計測結果を変えないため）。
/// これにより計測結果は常に「本モジュール自身の効果適用前・ピン留め前」の、
/// スクロール位置と連続的に対応する位置を表す。
///
/// 一時上書きは [`CssStyleDeclaration::set_property_with_priority`] で優先度
/// `"important"` を明示して書く。スタイルシート側が `!important`（例:
/// `position: sticky !important`）を宣言していると通常優先度のインライン
/// 上書きは効かず、変形・ピン留め後の座標を計測して `contain` 進捗が常に 0
/// に固定される。元の宣言の優先度は変えない（下記「インラインスタイルの優先度」節）。
///
/// # `transition` 併用時の是正
///
/// `transition`（例: `transition: translate 200ms`）が `translate`/`scale`/
/// `position` と併用されていると、一時上書きしても遷移が有効なままでは
/// `getBoundingClientRect()` が遷移の途中値（直前フレームの変形が残った値）
/// を返し得る。そのため上書きする**前**に遷移を同期的に無効化してから計測する。
///
/// **無効化は `transition-duration`/`transition-delay` を `0s` へ一時上書き
/// する方式であり、`transition-property: none` は使わない。** CSS Transitions
/// （<https://www.w3.org/TR/css-transitions-1/#starting>）の規則は次の 3 点:
/// (1) 遷移の開始には `transition-property` に対象プロパティが含まれ、かつ
/// 有効時間（duration + delay）が正であることを要する。(2) 実行中の遷移は、
/// after-change スタイルの `transition-property` から対象が外れるとキャンセル
/// される。(3) 実行中の遷移は、after-change の終端値が変化するとキャンセル・
/// 再始動される（終端値が変わらなければ何もしない）。
/// `transition-property: none` は規則(2)により、計測対象の
/// `translate`/`scale` だけでなく `opacity`/`background-color` 等**要素上の
/// 他の全プロパティ**の実行中の遷移までキャンセルする（フェード中の要素を
/// スクロールすると `opacity` が終端値へ飛び、復元後も再開しない）。有効時間を
/// `0s` にする方式（規則(1)）は `transition-property` のリストに触れず、他
/// プロパティの遷移状態を保持する。`transition-delay` も `0s` にするのは、
/// duration だけでは delay が正のまま有効時間が正で、復元後に計測値 `none`
/// から復元値への遷移が delay 分 `none` の見た目で止まって見えるため。
///
/// **`translate`/`scale`/`position` の復元と `transition-duration`/
/// `transition-delay` の復元の間には、`getComputedStyle` によるスタイルの
/// 強制フラッシュを挟む。** 挟まずに同一の同期実行内で両方を復元すると、
/// 変更が 1 回の変更イベントへ束ねられ、before-change（計測時の `none`）から
/// after-change（復元後の値）への変化が、復元済みの正の有効時間で評価される
/// （`translate: -100px; transition: translate 200ms` の要素で復元のたびに
/// 原点 `none` から遷移が開始する）。復元順序を「変形 → フラッシュ → 有効
/// 時間」にすると、フラッシュ時点の変化は有効時間 `0s` のまま評価され（規則(1)
/// 不成立）、後続の有効時間復元では値自体が変化しない（規則(1)(3) 不成立）。
///
/// `element` が `HtmlElement`（インラインスタイル設定可能）でない場合（SVG 等）は
/// 素の `getBoundingClientRect()` へフォールバックする（fail-open: 計測結果が
/// 変形の影響を受け得るが panic はしない）。戻り値の `bool` は計測直前の算出
/// 済みスタイルが `position: sticky` だったかどうかで、
/// [`update_element_progress_for_range`] が [`ProgressRange::Contain`] の
/// ピン留め区間考慮計算へ分岐するために使う。
///
/// # インラインスタイルの優先度（`!important`）保存・復元
///
/// 一時上書き前に [`CssStyleDeclaration::get_property_priority`] で各
/// プロパティの優先度（`""` または `"important"`）も保存し、復元時は
/// [`CssStyleDeclaration::set_property_with_priority`] で渡す。単純な
/// `set_property`（優先度は常に空文字列扱い）で復元すると、元のインライン宣言の
/// `!important` が失われ、競合するスタイルシート側の重要宣言がある環境で
/// 表示・配置が恒久的に変化する。`transition-duration`/`transition-delay` も
/// 同様に保存・復元する（`style="transition-duration: 200ms"` のような
/// longhand 宣言を持つ要素でも、計測の一時上書きが恒久的な変更を残さない）。
#[cfg(target_arch = "wasm32")]
fn measure_untransformed_rect(element: &web_sys::Element) -> (web_sys::DomRect, bool) {
    let Some(html) = element.dyn_ref::<web_sys::HtmlElement>() else {
        return (element.get_bounding_client_rect(), false);
    };
    let style = html.style();

    // `transition-duration`/`transition-delay` を `!important` で `0s`
    // へ一時上書きする。`transition-property: none` は要素上の**全
    // プロパティ**の遷移をキャンセルするため使わない。有効時間を `0s` に
    // する方式なら、計測に無関係なプロパティの遷移状態を保ったまま、以降で
    // 上書きする `translate`/`scale`/`position` の遷移のみを同期的に止める
    // （関数 doc の CSS Transitions 開始・キャンセル規則 (1)(2)(3) を参照）。
    let saved_transition_duration = style.get_property_value("transition-duration").ok();
    let saved_transition_duration_priority = style.get_property_priority("transition-duration");
    let _ = style.set_property_with_priority("transition-duration", "0s", "important");
    let saved_transition_delay = style.get_property_value("transition-delay").ok();
    let saved_transition_delay_priority = style.get_property_priority("transition-delay");
    let _ = style.set_property_with_priority("transition-delay", "0s", "important");

    // 一時上書きは `!important` で行う。スタイルシート側に
    // `translate`/`scale`/`position` の `!important` 宣言があると、通常
    // 優先度の上書きでは効かず（`!important` はインラインスタイルより優先
    // される CSS の仕様）、変形・ピン留め後の座標を計測してしまう
    // （`position: sticky !important` 環境で `contain` 進捗が常に 0 に固定）。
    // 復元側は保存済みの元の優先度（`saved_*_priority`）で書き戻すため、
    // 元の宣言の優先度は変えない。
    let saved_translate = style.get_property_value("translate").ok();
    let saved_translate_priority = style.get_property_priority("translate");
    let _ = style.set_property_with_priority("translate", "none", "important");
    let saved_scale = style.get_property_value("scale").ok();
    let saved_scale_priority = style.get_property_priority("scale");
    let _ = style.set_property_with_priority("scale", "none", "important");

    let window = web_sys::window();
    let is_sticky = window
        .as_ref()
        .and_then(|window| window.get_computed_style(element).ok().flatten())
        .and_then(|computed| computed.get_property_value("position").ok())
        .map(|value| value == "sticky")
        .unwrap_or(false);
    let saved_position = if is_sticky {
        let prev = style.get_property_value("position").ok();
        let prev_priority = style.get_property_priority("position");
        let _ = style.set_property_with_priority("position", "static", "important");
        Some((prev, prev_priority))
    } else {
        None
    };

    let rect = element.get_bounding_client_rect();

    // 復元順序 1/2: `translate`/`scale`/`position` を先に元へ戻す。この
    // 時点ではまだ `transition-duration`/`transition-delay` が `0s` の
    // ままなので、値としての変化自体は遷移の開始条件（有効時間が正）を
    // 満たさない。
    restore_inline_property(
        &style,
        "translate",
        saved_translate.as_deref(),
        &saved_translate_priority,
    );
    restore_inline_property(
        &style,
        "scale",
        saved_scale.as_deref(),
        &saved_scale_priority,
    );
    if let Some((prev, prev_priority)) = saved_position {
        restore_inline_property(&style, "position", prev.as_deref(), &prev_priority);
    }

    // 強制フラッシュ: 上記の変形復元と以降の有効時間の復元を同一の
    // スタイル変化イベントへ束ねさせないため、`getComputedStyle` で
    // プロパティ値を読み、ここで一度スタイル再計算を確定させる
    // （レイアウトは不要なため `getBoundingClientRect()` は使わない）。
    // 直前の変形復元は「有効時間 `0s` のままの変化」、以降の有効時間復元は
    // 「値が変化しない変化」として確定し、いずれも遷移の開始条件を満たさない。
    if let Some(window) = window.as_ref() {
        if let Ok(Some(computed)) = window.get_computed_style(element) {
            let _ = computed.get_property_value("translate");
        }
    }

    // 復元順序 3/3: 変形の復元がフラッシュで確定した後に、最後へ
    // `transition-duration`/`transition-delay` を元へ戻す。
    restore_inline_property(
        &style,
        "transition-duration",
        saved_transition_duration.as_deref(),
        &saved_transition_duration_priority,
    );
    restore_inline_property(
        &style,
        "transition-delay",
        saved_transition_delay.as_deref(),
        &saved_transition_delay_priority,
    );

    (rect, is_sticky)
}

/// [`measure_untransformed_rect`] の一時上書き復元を 1 プロパティぶん
/// 行う共通ヘルパ（`translate`/`scale`/`position`/`transition-duration`/
/// `transition-delay` の 5 箇所で同型の分岐を重複させないため）。
///
/// `value` が計測前に値を持っていれば `priority` 付きで復元し（元の
/// `!important` を保つ）、値が無かった／空文字列だった場合は
/// `remove_property` で宣言ごと取り除く（計測前に存在しなかった
/// プロパティを空文字列で新規に生やさない）。
#[cfg(target_arch = "wasm32")]
fn restore_inline_property(
    style: &web_sys::CssStyleDeclaration,
    name: &str,
    value: Option<&str>,
    priority: &str,
) {
    match value {
        Some(v) if !v.is_empty() => {
            let _ = style.set_property_with_priority(name, v, priority);
        }
        _ => {
            let _ = style.remove_property(name);
        }
    }
}

/// `element` の現在位置を計測し、[`compute_progress`] の結果を `target` へ
/// 書き込む（`fandhe-frontend-wasm-full` の scroll/resize リスナー・rAF
/// ループから毎フレーム呼ばれる想定）。
///
/// 基準とする表示領域は [`find_scroll_container`] が解決する最も近い
/// スクロールコンテナの `getBoundingClientRect()`、無ければ
/// `window.innerHeight`（ページ全体スクロール）。祖先探索は毎フレーム行うため
/// `overflow` の動的切替には追随するが、`getComputedStyle` のコストが祖先段数
/// ぶんかかる既知のトレードオフである（`in_view.rs` の `MutationObserver`
/// 非対応と同種の割り切り）。
///
/// `element` 自身の計測は [`measure_untransformed_rect`] 経由で行い、本関数が
/// 書き込んだ進捗を読んで `translate`/`scale` を適用するフォールバック CSS
/// （`SlotRecipe::parallax`/`SlotRecipe::sticky_progress`）や `position: sticky`
/// のピン留めが計測結果へ混入しないようにする。
///
/// 計測に失敗した場合（`window` 不在等）は書き込まず `None` を返す
/// （fail-closed、panic しない）。wasm32 以外では JS 呼び出しを伴わない no-op
/// として `None` を返す（`RafDriver::new`/`AnimationLoop::start` と同じ native
/// no-panic 方針）。
pub fn update_element_progress(element: &web_sys::Element, target: &mut DomTarget) -> Option<f64> {
    update_element_progress_for_range(element, target, ProgressRange::Entry)
}

/// [`update_element_progress`] の範囲拡張版。
/// `update_element_progress` はこの関数の [`ProgressRange::Entry`] 固定
/// ラッパである。
///
/// `crates/wasm-full/src/scroll_driver.rs` が `data-fandhe-scroll-progress`
/// 属性値から解決した [`ProgressRange`] を渡す（属性値 → `ProgressRange`
/// の厳格一致変換自体は wasm-full 側の責務、本関数は既に解決済みの
/// `range` を受け取るのみ）。
pub fn update_element_progress_for_range(
    element: &web_sys::Element,
    target: &mut DomTarget,
    range: ProgressRange,
) -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    {
        let (rect, is_sticky) = measure_untransformed_rect(element);
        let scroll_container = find_scroll_container(element);
        let (reference_top, reference_height) = match &scroll_container {
            Some(container) => {
                // `getBoundingClientRect()` の高さは border box（border・
                // 横スクロールバー領域を含む）であり、実際に中身が見える
                // 表示領域（padding box、CSSOM View の `clientHeight`）より
                // 大きくなり得るため、進捗が実態より早く進み完了も早まる。
                // `clientTop`（border-top 幅）・`clientHeight` を基準にする。
                // 変形（`transform`）が適用されたコンテナでは `clientHeight` 自体は変形の影響を
                // 受けないため厳密ではないが、`getBoundingClientRect()`
                // （視覚的位置、変形を反映）を起点に `clientTop` を加算する
                // ことで対象要素と同じ座標系を保ったまま表示領域を近似する
                // （既知の単純化、`compute_progress` の doc と同種の割り切り）。
                let container_rect = container.get_bounding_client_rect();
                let (client_top, client_height) = container
                    .clone()
                    .dyn_into::<web_sys::HtmlElement>()
                    .map(|html| {
                        (
                            f64::from(html.client_top()),
                            f64::from(html.client_height()),
                        )
                    })
                    .unwrap_or((0.0, container_rect.height()));
                (container_rect.top() + client_top, client_height)
            }
            None => {
                let viewport_height = web_sys::window()?.inner_height().ok()?.as_f64()?;
                (0.0, viewport_height)
            }
        };
        // `position: sticky` 要素の `Contain` 進捗はピン留め区間そのもの
        // （詳細は [`sticky_contain_pin_progress`] 参照）。ネストした
        // スクロールコンテナ配下の sticky 要素はこの単純化の対象外とし
        // （`scroll_container.is_none()` 限定）、通常の
        // `compute_progress_for_range` 計算へフォールバックする（既知の
        // 単純化、`docs/design/motion-reference-adoption-policy.md` §6 と
        // 同種の割り切り。ページ全体スクロール前提のテスト範囲を超えるため）。
        let sticky_progress =
            if is_sticky && range == ProgressRange::Contain && scroll_container.is_none() {
                sticky_contain_pin_progress(element, &rect)
            } else {
                None
            };
        let progress = match sticky_progress {
            Some(value) => value,
            None => compute_progress_for_range(
                rect.top() - reference_top,
                rect.height(),
                reference_height,
                range,
            ),
        };
        target.write(progress);
        Some(progress)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (element, target, range);
        None
    }
}

/// `position: sticky` 要素の [`ProgressRange::Contain`] を「ピン留め区間」
/// として計算する。
///
/// [`measure_untransformed_rect`] の非ピン留め位置は連続して動くため、
/// `Contain` の式へそのまま渡すとピン留め開始直後に即 `1.0` へクランプされる
/// （ピン留め中ずっと進捗が変化しない契約違反）。そこで CSS Position の sticky
/// 配置式（<https://www.w3.org/TR/css-position-3/#sticky-pos>）に基づき、
/// `Contain` の区間は sticky 要素ではピン留め期間そのものなので、非ピン留め
/// 位置ではなくピン留めの開始・終了をスクロールオフセットで直接計算する:
///
/// - `pin_start`: 要素の非ピン留め・文書相対な上端位置（`rect`）が `top`
///   オフセットと一致するスクロール位置
/// - `pin_end`: 包含ブロック（[`Element::parent_element`] で近似する既知の
///   単純化、下記参照）の下端から要素高さを引いた位置が `top` オフセットと
///   一致するスクロール位置
///
/// `progress = clamp01((scroll_y - pin_start) / (pin_end - pin_start))`。
/// ピン留め開始前は `scroll_y < pin_start` のため `0.0`、終了後（包含ブロック
/// 下端に押し出され通常フローへ戻る）は `1.0` にクランプされる。
///
/// # 既知の単純化
///
/// - 包含ブロックは `element.parent_element()` で近似する（厳密な包含ブロックは
///   「スクロール可能な祖先の padding box と直近のブロックコンテナ祖先」の
///   交差だが、`crates/pre-styled-ui` の `sticky_progress` の利用形は素の親要素
///   直下へピン留め要素を置く構成のみを想定するため妥当）。
/// - `window.scroll_y()`（ページ全体スクロール）のみ扱う（呼び出し元は
///   ネストしたスクロールコンテナ配下ではこの関数を呼ばない）。
/// - `top` は `px` のみ対応（`%`/`calc()` 等は `0.0` 扱いへフォールバック、
///   fail-closed に「常にどこかへ収まる」進捗を返す）。
///
/// `window`/`document` 取得失敗・包含ブロック不在・区間の退化
/// （`pin_end <= pin_start`）は `None` を返し、通常計算へフォールバックする。
#[cfg(target_arch = "wasm32")]
fn sticky_contain_pin_progress(
    element: &web_sys::Element,
    unpinned_rect: &web_sys::DomRect,
) -> Option<f64> {
    let window = web_sys::window()?;
    let scroll_y = window.scroll_y().ok()?;

    let top_offset = window
        .get_computed_style(element)
        .ok()
        .flatten()
        .and_then(|computed| computed.get_property_value("top").ok())
        .and_then(|value| parse_px_value(&value))
        .unwrap_or(0.0);

    let parent = element.parent_element()?;
    let parent_bottom_doc = parent.get_bounding_client_rect().bottom() + scroll_y;

    let rect_height = unpinned_rect.height();
    let static_top_doc = unpinned_rect.top() + scroll_y;

    let pin_start = static_top_doc - top_offset;
    let pin_end = parent_bottom_doc - rect_height - top_offset;
    let pin_total = pin_end - pin_start;

    if pin_total <= 0.0 {
        return None;
    }

    Some(((scroll_y - pin_start) / pin_total).clamp(0.0, 1.0))
}

/// `"12px"` のような CSS `<length>` の px 表現を数値へ変換する
/// （[`sticky_contain_pin_progress`] が `top` の算出値を読むために使う）。
/// `%`/`calc()`/`auto` 等 px 以外の表現は `None` を返す
/// （呼び出し元が既定値 `0.0` へフォールバックする）。
#[cfg(target_arch = "wasm32")]
fn parse_px_value(value: &str) -> Option<f64> {
    value.strip_suffix("px")?.trim().parse::<f64>().ok()
}

/// dirty-flag 方式で「scroll/resize イベント発火時のみ再計算する」rAF
/// ループを提供する（[`AnimationLoop`] を内部で再利用し、新規の rAF
/// プリミティブは増やさない）。
///
/// `mark_dirty()` を呼び出し側（`scroll`/`resize` イベントリスナー）から
/// 都度呼ぶだけで、実際の `recompute` 呼び出しは 1 フレームにつき最大 1 回
/// に抑えられる（大量のイベント発火に対する DoS 耐性、無制限コールバック
/// 蓄積の回避）。
///
/// native（非 wasm32）では [`AnimationLoop::start`] が no-op を返すため
/// `ScrollDriver` 自体も自然に no-op になる（追加の `#[cfg]` 分岐は不要）。
pub struct ScrollDriver {
    state: Rc<ScrollDriverState>,
}

/// [`ScrollDriver`] の共有可変状態（`mark_dirty`/rAF ステップ双方から
/// `Rc` 経由で参照される）。
struct ScrollDriverState {
    recompute: RefCell<Box<dyn FnMut()>>,
    dirty: Cell<bool>,
    /// rAF ループが現在フレーム要求中かどうか（常時 `true` を返すと
    /// `dirty == false` でも rAF ループが恒久稼働してしまう）。`false` になった後は
    /// `mark_dirty` が新しい [`AnimationLoop`] を起動して再開する。
    running: Cell<bool>,
    loop_: RefCell<Option<AnimationLoop>>,
}

impl ScrollDriver {
    /// `recompute` を dirty なフレームのみ呼ぶループを開始する。
    ///
    /// 開始直後の 1 フレーム目は無条件に `recompute` を呼ぶ（初期スクロール
    /// 位置に対応する進捗を、最初の `scroll`/`resize` イベントを待たずに
    /// 反映するため）。
    ///
    /// 1 フレーム連続で dirty が立っていなければループを停止し（アイドル
    /// 化）、以後は `mark_dirty()` が新しい rAF ループを起動して再開する
    /// （scroll/resize が起きていない間は無限に `requestAnimationFrame`
    /// を消費しない）。
    pub fn start(recompute: impl FnMut() + 'static) -> Self {
        let state = Rc::new(ScrollDriverState {
            recompute: RefCell::new(Box::new(recompute)),
            dirty: Cell::new(true),
            running: Cell::new(true),
            loop_: RefCell::new(None),
        });
        let loop_ = Self::spawn_loop(&state);
        *state.loop_.borrow_mut() = Some(loop_);
        Self { state }
    }

    /// `state` を基準に新しい [`AnimationLoop`] を 1 本起動する
    /// （`start`・アイドルからの再開〔`mark_dirty`〕の双方から呼ばれる
    /// 共通経路）。
    fn spawn_loop(state: &Rc<ScrollDriverState>) -> AnimationLoop {
        let state_for_step = state.clone();
        AnimationLoop::start(move || {
            if state_for_step.dirty.replace(false) {
                (state_for_step.recompute.borrow_mut())();
                true
            } else {
                // 2 フレーム連続で dirty が立たなかった（今フレームで
                // 何もせず false を返すのみ）: このクロージャ自身が
                // 属する `AnimationLoop`（`state.loop_` の中身）を
                // ここで drop しない（`raf_driver.rs::AnimationLoop::stop`
                // の doc が警告する「実行中の Closure を call_mut 実行中
                // に drop すると use-after-free」を避けるため）。単に
                // `false` を返して次フレーム予約をやめるだけに留め、
                // `state.loop_` 自体のクリア・再生成は `mark_dirty`
                // （scroll/resize イベントリスナー由来の別コールスタック）
                // 側に委ねる。
                state_for_step.running.set(false);
                false
            }
        })
    }

    /// 次フレームで `recompute` が呼ばれるようフラグを立てる（`scroll`/
    /// `resize` イベントリスナーから呼ばれる）。
    ///
    /// ループが既にアイドル化している場合（`running == false`）は
    /// 新しい [`AnimationLoop`] を起動して再開する。ここで古い（既に
    /// 停止済みの） `AnimationLoop` を新しいものへ差し替える `drop` が
    /// 発生するが、この呼び出しはイベントリスナーのコールスタックであり
    /// rAF コールバック自身の `call_mut` 実行中ではないため、`drop`
    /// （`AnimationLoop::stop` 経由の `Closure` 解放）は安全である。
    pub fn mark_dirty(&self) {
        self.state.dirty.set(true);
        if !self.state.running.replace(true) {
            let loop_ = Self::spawn_loop(&self.state);
            *self.state.loop_.borrow_mut() = Some(loop_);
        }
    }

    /// ループを明示停止する（[`ScrollDriver`] の `Drop` 実装からも呼ばれるが、
    /// 要素の動的除去等に伴う早期停止用に公開する）。
    ///
    /// `state.loop_` から [`AnimationLoop`] を `take` して局所変数へ移し
    /// てから明示的に `stop()` を呼ぶ（`take` 自体で `RefCell` 内は
    /// `None` になる）。これにより rAF コールバックが保持する
    /// `state_for_step: Rc<ScrollDriverState>`（`spawn_loop` 参照）を含む
    /// `Closure` が解放され、`state → loop_ → AnimationLoop → Closure →
    /// state` の強参照循環が断ち切られる。循環が残ったままだと
    /// [`ScrollDriver`] 自体を drop しても `state` の参照カウントが 0 に
    /// ならず `AnimationLoop::drop` に到達せず、`recompute` に捕捉された
    /// DOM・状態はもちろん rAF ループ自体も動き続ける
    /// （`raf_driver::AnimationLoop` の `Drop` 実装参照）。
    pub fn stop(&self) {
        self.state.running.set(false);
        if let Some(loop_) = self.state.loop_.borrow_mut().take() {
            loop_.stop();
        }
    }
}

impl Drop for ScrollDriver {
    /// [`ScrollDriver`] が破棄されたタイミングで rAF ループを停止し、
    /// `state` の強参照循環を断ち切る（`stop()` の doc 参照）。利用者が
    /// 明示的に `stop()` を呼ばずに [`ScrollDriver`] を単に drop した
    /// 場合（例: 要素の動的除去に伴うハンドル破棄）でも「Drop でも
    /// 停止する」契約（モジュール doc・`stop()` doc）を満たす。
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod compute_progress_tests {
    use super::compute_progress;

    #[test]
    fn below_viewport_is_zero() {
        // 要素の上端がビューポート下端よりさらに下（未進入）。
        assert_eq!(compute_progress(2000.0, 100.0, 800.0), 0.0);
    }

    #[test]
    fn top_at_viewport_bottom_is_zero() {
        assert_eq!(compute_progress(800.0, 100.0, 800.0), 0.0);
    }

    #[test]
    fn fully_entered_is_one() {
        // rect_top == viewport_height - rect_height で要素高さぶん進入完了。
        assert_eq!(compute_progress(700.0, 100.0, 800.0), 1.0);
    }

    #[test]
    fn past_full_entry_clamped_to_one() {
        assert_eq!(compute_progress(0.0, 100.0, 800.0), 1.0);
    }

    #[test]
    fn halfway_is_half() {
        assert_eq!(compute_progress(750.0, 100.0, 800.0), 0.5);
    }

    #[test]
    fn zero_height_is_one() {
        assert_eq!(compute_progress(500.0, 0.0, 800.0), 1.0);
    }

    #[test]
    fn negative_height_is_one_and_does_not_panic() {
        assert_eq!(compute_progress(500.0, -10.0, 800.0), 1.0);
    }
}

/// [`ProgressRange::Cover`]/[`ProgressRange::Contain`] の端点・中間値・
/// 退化ケースを固定する。`compute_progress_tests` の
/// 既存 7 件（`Entry` 経路）は無改変のまま green を保つ回帰ガードとして
/// 別モジュールに分離する。
#[cfg(test)]
mod compute_progress_for_range_tests {
    use super::{compute_progress, compute_progress_for_range, ProgressRange};

    #[test]
    fn entry_range_matches_compute_progress_wrapper() {
        // `compute_progress` は `ProgressRange::Entry` の薄いラッパである
        // ことを直接確認する（リファクタの回帰ガード）。
        for (rect_top, rect_height, viewport_height) in [
            (2000.0, 100.0, 800.0),
            (700.0, 100.0, 800.0),
            (500.0, 0.0, 800.0),
        ] {
            assert_eq!(
                compute_progress(rect_top, rect_height, viewport_height),
                compute_progress_for_range(
                    rect_top,
                    rect_height,
                    viewport_height,
                    ProgressRange::Entry
                )
            );
        }
    }

    #[test]
    fn cover_starts_at_zero_when_top_edge_reaches_viewport_bottom() {
        // cover 0% は entry 0% と同一（要素上端がビューポート下端に到達）。
        assert_eq!(
            compute_progress_for_range(800.0, 100.0, 800.0, ProgressRange::Cover),
            0.0
        );
    }

    #[test]
    fn cover_ends_at_one_when_bottom_edge_reaches_viewport_top() {
        // cover 100% は要素下端がビューポート上端に到達した瞬間:
        // rect_top == -rect_height。
        assert_eq!(
            compute_progress_for_range(-100.0, 100.0, 800.0, ProgressRange::Cover),
            1.0
        );
    }

    #[test]
    fn cover_halfway_through_full_traverse() {
        // 対称性: rect_top == (viewport_height - rect_height) / 2 で 0.5。
        assert_eq!(
            compute_progress_for_range(350.0, 100.0, 800.0, ProgressRange::Cover),
            0.5
        );
    }

    #[test]
    fn cover_clamps_past_full_traverse_to_one() {
        assert_eq!(
            compute_progress_for_range(-500.0, 100.0, 800.0, ProgressRange::Cover),
            1.0
        );
    }

    #[test]
    fn cover_zero_size_both_dimensions_is_one_and_does_not_panic() {
        assert_eq!(
            compute_progress_for_range(0.0, 0.0, 0.0, ProgressRange::Cover),
            1.0
        );
    }

    #[test]
    fn contain_starts_at_zero_when_fully_entered() {
        // contain 0% は entry 100% と同一。
        assert_eq!(
            compute_progress_for_range(700.0, 100.0, 800.0, ProgressRange::Contain),
            0.0
        );
    }

    #[test]
    fn contain_ends_at_one_when_top_edge_reaches_viewport_top() {
        assert_eq!(
            compute_progress_for_range(0.0, 100.0, 800.0, ProgressRange::Contain),
            1.0
        );
    }

    #[test]
    fn contain_halfway_through_containment() {
        assert_eq!(
            compute_progress_for_range(350.0, 100.0, 800.0, ProgressRange::Contain),
            0.5
        );
    }

    #[test]
    fn contain_falls_back_to_cover_when_element_taller_than_viewport() {
        // rect_height >= viewport_height: contain 区間が退化するため
        // Cover と同じ値になる（doc の既知の単純化）。
        let rect_top = 100.0;
        let rect_height = 900.0;
        let viewport_height = 800.0;
        assert_eq!(
            compute_progress_for_range(
                rect_top,
                rect_height,
                viewport_height,
                ProgressRange::Contain
            ),
            compute_progress_for_range(
                rect_top,
                rect_height,
                viewport_height,
                ProgressRange::Cover
            )
        );
    }

    #[test]
    fn contain_equal_heights_falls_back_to_cover_without_panicking() {
        // rect_height == viewport_height（denom == 0）も退化ケースとして
        // panic せず Cover へフォールバックする。
        let value = compute_progress_for_range(100.0, 800.0, 800.0, ProgressRange::Contain);
        assert!((0.0..=1.0).contains(&value));
    }

    #[test]
    fn progress_range_default_is_entry() {
        assert_eq!(ProgressRange::default(), ProgressRange::Entry);
    }
}

/// native（非 wasm32）実行時に `Env::detect`/`update_element_progress`/
/// `ScrollDriver::start` が panic せず安全側の値・no-op を返すことを固定
/// する回帰テスト（`raf_driver::native_no_panic_tests` と同型）。
#[cfg(all(test, not(target_arch = "wasm32")))]
mod native_no_panic_tests {
    use super::{Env, ScrollDriver};

    #[test]
    fn env_detect_returns_safe_defaults_on_native() {
        let env = Env::detect();
        assert!(!env.scroll_timeline_supported);
        assert!(env.reduced_motion);
    }

    #[test]
    fn scroll_driver_start_is_noop_on_native() {
        let driver = ScrollDriver::start(|| {});
        driver.mark_dirty();
        driver.stop();
    }
}
