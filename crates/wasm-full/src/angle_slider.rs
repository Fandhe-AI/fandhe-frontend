//! AngleSlider（`fandhe-frontend-headless-ui` `angle_slider`）のポインタ座標 →
//! 角度変換・DOM 配線。anatomy と整数角度状態機械は headless 側が持つ。
//!
//! - 座標 → 角度: `docs/policy/intentional-non-adoption.md` §3.22 の懸念（暗黙性・
//!   非決定性）に対し、変換を [`angle_from_offset`]（`web-sys` 非依存、`atan2` は
//!   この関数内のみ）へ閉じ込める。入力は中心からのオフセット `(dx, dy)`（`dy` は
//!   下が正）、出力は真上を 0 度とする時計回りの角度（ark-ui 互換）。最後の座標 1 点
//!   から再計算し、イベント頻度・履歴・速度に依存しない。
//! - 配線: pointer 系は `crate::headless::MAPPING_TABLE` に乗せない（[`crate::headless_clipboard`]
//!   と同型）。`Runtime::mount`/`Runtime::hydrate` が `Runtime::wire_angle_slider` を 1 回呼ぶ。
//! - キーボード: Thumb の矢印キーは `"increment"`/`"decrement"`。Home/End・Shift+Arrow の ×10 step の
//!   keydown 配線は REQ-11（WASM 200KB gzip 上限）の予算逼迫のため未対応。
//!
//! # セキュリティ不変条件
//!
//! - `"set"` の角度文字列の `u16`・`0..=360` 検証は `AngleSlider::decode_action` に委ねる。
//! - `data-disabled` **または** `data-readonly` の Control/Thumb（祖先方向を含む）上の
//!   pointerdown/keydown は no-op（`has_noninteractive_ancestor`、fail-closed）。
//! - DOM 反映は属性の読み書きのみで HTML 文字列を組み立てない（REQ-1）。座標・角度値は
//!   `console` へ出力しない。新規 `unsafe` コードは追加しない。

/// AngleSlider の `data-scope` 属性値（`fandhe_frontend_headless_ui::angle_slider`
/// の `ANATOMY` と一致、`crates/headless-ui/src/angle_slider.rs` 参照）。
const ANGLE_SLIDER_SCOPE: &str = "angle-slider";
/// AngleSlider Control パーツの `data-part` 属性値。
const CONTROL_PART: &str = "control";
/// AngleSlider Thumb パーツの `data-part` 属性値。
const THUMB_PART: &str = "thumb";
/// AngleSlider Root パーツの `data-part` 属性値
/// （`wiring::PartKey::RootId` による再解決の基点）。
///
/// 参照元は wasm32 配線層（`wiring`）のみのため、native の非 wasm ビルド
/// では未使用と検出される（`crate::hydration::filter_hydration_attrs` と
/// 同じ理由・同じ抑制方針。ロジックが不要という意味ではない）。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const ROOT_PART: &str = "root";

/// dispatch アクション名 `"set"`（`AngleSliderAction::Set`/
/// `AngleSlider::decode_action` の対応する分岐と一致）。
pub const ACTION_SET: &str = "set";
/// dispatch アクション名 `"increment"`。
pub const ACTION_INCREMENT: &str = "increment";
/// dispatch アクション名 `"decrement"`。
pub const ACTION_DECREMENT: &str = "decrement";
// `"home"`/`"end"`（`AngleSliderAction::SetToMin`/`SetToMax`）はヘッドレス層の
// dispatch 契約としては存在するが、本モジュールの `action_for_key`/keydown
// 配線からは意図的に呼ばれない（モジュール冒頭 doc「キーボード操作」節、
// REQ-11 予算逼迫の理由を参照）。専用の定数は持たない。

/// 「中心からのオフセット座標」`(dx, dy)` を `0..=359` の整数角度（度）へ
/// 変換する純粋関数（`web-sys` 非依存、native `cargo test` で決定的に
/// 検証可能。`atan2` の使用は本関数内のみ、モジュール冒頭 doc「座標 → 角度
/// 変換の隔離」節参照）。
///
/// 画面座標系（`dy` は下方向が正）を前提に、`0` 度を真上、時計回りに
/// 増加する角度を返す（ark-ui AngleSlider 互換、モジュール冒頭 doc
/// 「座標系規約」節参照）。
///
/// - 中心点そのもの（`dx == 0.0 && dy == 0.0`）は角度が数学的に未定義の
///   ため `None`（fail-closed）。
/// - `dx`/`dy` のいずれかが非有限（`NaN`/無限大）の場合も `None`
///   （fail-closed）。
/// - 四捨五入した結果が `360.0` に到達する場合（例: `359.6` 度）は `0` 度へ
///   ラップする。
#[must_use]
pub fn angle_from_offset(dx: f64, dy: f64) -> Option<u16> {
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    let degrees = dx.atan2(-dy).to_degrees();
    // `rem_euclid` は負の角度も含めて常に `[0.0, 360.0)` へ正規化する
    // （符号付き剰余 `%` と異なり負値を返さない）。
    let normalized = degrees.rem_euclid(360.0);
    let rounded = normalized.round();
    let wrapped = if rounded >= 360.0 { 0.0 } else { rounded };
    Some(wrapped as u16)
}

/// クリックターゲットが AngleSlider の Control/Thumb 要素かどうかを判定
/// する純粋関数（DOM 非依存、native `cargo test` で検証可能）。
#[must_use]
pub fn is_angle_slider_control_or_thumb(scope: Option<&str>, part: Option<&str>) -> bool {
    scope == Some(ANGLE_SLIDER_SCOPE) && matches!(part, Some(CONTROL_PART) | Some(THUMB_PART))
}

/// キー名から dispatch すべきアクション名を判定する純粋関数（DOM 非依存）。
///
/// ArrowUp/ArrowRight は時計回り増加（[`ACTION_INCREMENT`]）、ArrowDown/
/// ArrowLeft は反時計回り減少（[`ACTION_DECREMENT`]）。Home/End は
/// ヘッドレス層の dispatch 契約（`"home"`/`"end"`）としては存在するが、
/// 本関数からは意図的に対応しない（モジュール冒頭 doc「キーボード操作」
/// 節、REQ-11 予算逼迫の理由を参照）。それ以外のキーは `None`
/// （no-op、fail-closed）。
#[must_use]
pub fn action_for_key(key: &str) -> Option<&'static str> {
    match key {
        "ArrowUp" | "ArrowRight" => Some(ACTION_INCREMENT),
        "ArrowDown" | "ArrowLeft" => Some(ACTION_DECREMENT),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// 配線層: web-sys/js-sys 依存。wasm32 ターゲットでのみコンパイル対象とし、
// native の `cargo test --workspace` に本層の DOM 依存コードを混入させない
// （`events.rs`/`headless_clipboard.rs` と同じ 2 層構成方針）。
// ---------------------------------------------------------------------
#[cfg(target_arch = "wasm32")]
mod wiring {
    use super::{
        action_for_key, angle_from_offset, is_angle_slider_control_or_thumb, ACTION_SET,
        ANGLE_SLIDER_SCOPE, CONTROL_PART, ROOT_PART, THUMB_PART,
    };
    use crate::events::ActionRef;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Element, Event, KeyboardEvent, PointerEvent};

    /// `target` から `root`（含む）まで祖先方向へ辿り、`data-scope`/
    /// `data-part` が指定値と一致する最初の要素を返す
    /// （`crate::dom::closest_matching` を使う）。
    use crate::dom::closest_matching;

    /// `start` から `root` まで祖先方向を辿り、`data-disabled` **または**
    /// `data-readonly` を持つ要素が 1 つでもあれば `true` を返す（disabled/
    /// readonly な祖先を含めて no-op とする fail-closed 判定。
    /// `crate::headless.rs` の祖先 disabled 対策、および zag の
    /// `interactive = !(disabled || readOnly)` 判定と同型。イシュー #1601
    /// で `data-readonly` も見るよう拡張した旧 `has_disabled_ancestor`）。
    fn has_noninteractive_ancestor(root: &Element, start: &Element) -> bool {
        let mut current = Some(start.clone());
        while let Some(element) = current {
            if element.has_attribute("data-disabled") || element.has_attribute("data-readonly") {
                return true;
            }
            if !root.contains(Some(&element)) || element == *root {
                break;
            }
            current = element.parent_element();
        }
        false
    }

    /// AngleSlider の Control 要素を、クリック/ポインタ操作対象の要素から
    /// 祖先方向に探す（`start` 自身が Control/Thumb の場合はそこから、
    /// そうでなければ最も近い Control 祖先を返す）。
    fn resolve_control(root: &Element, start: &Element) -> Option<Element> {
        let scope = start.get_attribute("data-scope");
        let part = start.get_attribute("data-part");
        if is_angle_slider_control_or_thumb(scope.as_deref(), part.as_deref()) {
            if part.as_deref() == Some(CONTROL_PART) {
                return Some(start.clone());
            }
            return closest_matching(root, start, ANGLE_SLIDER_SCOPE, CONTROL_PART);
        }
        closest_matching(root, start, ANGLE_SLIDER_SCOPE, CONTROL_PART)
    }

    /// `control` の `getBoundingClientRect` 中心座標からのオフセットで
    /// クライアント座標 `(client_x, client_y)` の角度を求める。
    fn angle_at_client_point(control: &Element, client_x: f64, client_y: f64) -> Option<u16> {
        let rect = control.get_bounding_client_rect();
        let center_x = rect.left() + rect.width() / 2.0;
        let center_y = rect.top() + rect.height() / 2.0;
        angle_from_offset(client_x - center_x, client_y - center_y)
    }

    /// `root` 配下の AngleSlider Control 要素を列挙する CSS セレクタ。
    const CONTROL_SELECTOR: &str = "[data-scope='angle-slider'][data-part='control']";
    /// `root` 配下の AngleSlider Thumb 要素を列挙する CSS セレクタ。
    const THUMB_SELECTOR: &str = "[data-scope='angle-slider'][data-part='thumb']";

    /// 再描画（[`crate::Runtime::rerender_subtree`] による `root` 配下の丸ごと
    /// 差し替え）を挟んで「同じパーツ」を再解決するための識別子。
    ///
    /// 構造フォールバックは `state.view()` から DOM を作り直すため、要素参照も
    /// 同一性も再描画をまたいで保持できない。再解決に使えるのは `view()` が
    /// 再現する属性だけで、本 enum はその候補を安定性の高い順に並べたもの。
    ///
    /// 位置ベースの識別（文書順の添字・要素数）は使わない。出現順・個数は状態で
    /// 変わるため、ドラッグ中の挿入・削除で別の Control を指す（添字）、`id` の無い
    /// スライダー A が消えて B だけが残ると B を元の対象と誤認する（要素数）。
    /// 対象が消えたら操作を終了する契約を満たせないので、**再描画をまたぐ復元には
    /// `id` による安定識別子を必須**とし、識別できない対象は最初から追跡しない
    /// （[`part_key`] が `None` を返す）。
    #[derive(Clone)]
    enum PartKey {
        /// 対象要素自身の `id` 属性（最も安定。アプリが `id` を付けている
        /// 場合に使う）。
        OwnId(String),
        /// 対象を含む AngleSlider Root 要素の `id` 属性（anatomy 上
        /// Root 1 個につき Control/Thumb は 1 個であるため一意に定まる。
        /// 再解決時にも Root 内の該当パーツがちょうど 1 個であることを
        /// 確認する）。
        RootId(String),
    }

    /// `element`（`selector` に一致するパーツ）を再描画後に再解決するための
    /// [`PartKey`] を決める。
    ///
    /// `id` による安定識別子が得られない場合（対象自身にも、それを含む
    /// AngleSlider Root にも `id` が無い構成）は `None` を返す。呼び出し側は
    /// 追跡・フォーカス復元を一切行わず、本 PR 以前と同じ「再描画を挟むと
    /// 操作が途切れる」挙動へフォールバックする（誤った要素を掴み続ける／
    /// 別要素へフォーカスを移すより安全側、fail-closed。[`PartKey`] doc
    /// 「位置ベースの識別は使わない」参照）。この構成のアプリは Root
    /// または Control/Thumb へ `id` を付けることで追跡対象になる。
    fn part_key(root: &Element, element: &Element) -> Option<PartKey> {
        let own_id = element.id();
        if !own_id.is_empty() {
            return Some(PartKey::OwnId(own_id));
        }
        let part_root = closest_matching(root, element, ANGLE_SLIDER_SCOPE, ROOT_PART)?;
        let root_id = part_root.id();
        if root_id.is_empty() {
            return None;
        }
        Some(PartKey::RootId(root_id))
    }

    /// `root` 配下から [`PartKey`] に対応するパーツ（`selector` 一致）を
    /// 再解決する。
    ///
    /// 対象が消えている・一意に定まらない場合はいずれも `None`
    /// （fail-closed）。呼び出し側は `None` をドラッグ終了・フォーカス復元
    /// 断念のシグナルとして扱う。
    fn resolve_part(root: &Element, key: &PartKey, selector: &str) -> Option<Element> {
        /// `candidate` が `root` の子孫であり `selector` に一致することを
        /// 確認する（`get_element_by_id` は文書全体を探すため、`root` の
        /// 外の同名 `id` を誤って掴まないようにする）。
        fn verified(root: &Element, candidate: Element, selector: &str) -> Option<Element> {
            if !root.contains(Some(&candidate)) {
                return None;
            }
            if !candidate.matches(selector).unwrap_or(false) {
                return None;
            }
            Some(candidate)
        }

        /// `container` 配下の `selector` 一致要素がちょうど 1 個のとき
        /// それを返す（0 個・複数個はいずれも `None`）。
        fn sole_match(container: &Element, selector: &str) -> Option<Element> {
            let list = container.query_selector_all(selector).ok()?;
            if list.length() != 1 {
                return None;
            }
            list.get(0)?.dyn_into::<Element>().ok()
        }

        let document = root.owner_document()?;
        match key {
            PartKey::OwnId(id) => {
                let candidate = document.get_element_by_id(id)?;
                verified(root, candidate, selector)
            }
            PartKey::RootId(id) => {
                let part_root = document.get_element_by_id(id)?;
                if !root.contains(Some(&part_root)) {
                    return None;
                }
                if part_root.get_attribute("data-scope").as_deref() != Some(ANGLE_SLIDER_SCOPE)
                    || part_root.get_attribute("data-part").as_deref() != Some(ROOT_PART)
                {
                    return None;
                }
                sole_match(&part_root, selector)
            }
        }
    }

    /// 進行中のポインタドラッグを追跡する配線内部状態。
    ///
    /// pointerdown で `setPointerCapture` を設定した Control は、同じ dispatch が
    /// 誘発する構造フォールバック（[`crate::Runtime::rerender_subtree`]）で detach
    /// され得る。detach で pointer capture は失われるため、`has_pointer_capture` だけ
    /// を判定に使うと以後の pointermove がすべて拒否され、ドラッグが止まる。
    ///
    /// そこで「どの pointer が、どの Control を掴んでいるか」を [`PartKey`] で保持し、
    ///
    /// 1. pointermove では capture の有無ではなく本状態の一致でドラッグ継続を判定する
    /// 2. dispatch 後（再描画後）に再解決した Control へ `setPointerCapture` を再適用する
    ///
    /// の 2 段構えで継続させる。再解決に失敗した（Control が消えた・一意に定まらない）
    /// 場合はドラッグを終了する（[`resolve_part`] doc 参照、fail-closed）。
    struct DragState {
        /// `setPointerCapture` の対象 `pointerId`。
        pointer_id: i32,
        /// 掴んでいる Control の再解決キー。
        control_key: PartKey,
    }

    /// 進行中ドラッグの共有ハンドル（各イベント閉包が同じ状態を読み書き
    /// する）。
    type DragHandle = std::rc::Rc<std::cell::RefCell<Option<DragState>>>;

    /// dispatch（＝再描画の可能性がある）後に、追跡中の Control へ
    /// `setPointerCapture` を再適用する。
    ///
    /// 構造フォールバックで Control が差し替わった場合、新しい要素は
    /// capture を持たないため、ここで掛け直して以後の pointermove を
    /// 通常のキャプチャ経路へ戻す。合成イベント環境（`wasm_bindgen_test`）の
    /// ように「アクティブな pointer が存在しない」場合 `setPointerCapture`
    /// は `NotFoundError` を投げるが、その場合も [`DragState`] による
    /// 継続判定が効くため無視して構わない（`let _ =`）。
    ///
    /// 再解決に失敗した場合はドラッグを終了する（追跡を解除する）。
    fn reattach_pointer_capture(root: &Element, drag: &DragHandle) {
        let Ok(mut state) = drag.try_borrow_mut() else {
            return;
        };
        let Some(tracked) = state.as_ref() else {
            return;
        };
        match resolve_part(root, &tracked.control_key, CONTROL_SELECTOR) {
            Some(control) => {
                if !control.has_pointer_capture(tracked.pointer_id) {
                    let _ = control.set_pointer_capture(tracked.pointer_id);
                }
            }
            None => {
                // 掴んでいた Control が消えた／一意に定まらない。誤った
                // 要素を掴み続けないようドラッグを終了する（fail-closed）。
                *state = None;
            }
        }
    }

    /// `root` 配下の AngleSlider Control/Thumb へ pointerdown/pointermove/
    /// pointerup/pointercancel と Thumb keydown の配線を 1 回だけ登録する
    /// （マウント時 1 回契約）。
    ///
    /// pointer 系は `setPointerCapture` で、pointerdown が発生した Control へ以後の
    /// pointermove/pointerup を固定する（`root` への delegate ではないため、複数の
    /// AngleSlider が同一ページにあっても干渉しない）。[`DragState`] を配線側に保持し、
    /// dispatch 後の再描画で Control が差し替わっても [`PartKey`] で再解決して同じ
    /// ドラッグを継続する。pointerup/pointercancel は [`DragState`] の解除だけを行い、
    /// dispatch はしない。
    ///
    /// `on_action` は `"set"`/`"increment"`/`"decrement"` の dispatch 依頼を呼び出し側
    /// （`Runtime::wire_angle_slider`）へ渡す。本関数自体は状態更新・DOM 反映を
    /// 行わないが、呼び出し側が `Runtime::wire` と同じ閉包（dispatch 後の
    /// `dirty_fields()` → `Runtime::apply_update_for_dirty`）を渡すため、DOM 反映は
    /// pointer/keydown 経路でも実行される。
    ///
    /// # Errors
    ///
    /// `add_event_listener_with_callback` の失敗を伝播する。
    pub fn wire_angle_slider_events(
        root: Element,
        on_action: impl FnMut(ActionRef) + 'static,
    ) -> Result<(), JsValue> {
        let on_action = std::rc::Rc::new(std::cell::RefCell::new(on_action));
        let drag: DragHandle = std::rc::Rc::new(std::cell::RefCell::new(None));

        let pointerdown_root = root.clone();
        let pointerdown_on_action = on_action.clone();
        let pointerdown_drag = drag.clone();
        let pointerdown_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            handle_pointerdown(
                &pointerdown_root,
                &event,
                &pointerdown_on_action,
                &pointerdown_drag,
            );
        });
        root.add_event_listener_with_callback(
            "pointerdown",
            pointerdown_closure.as_ref().unchecked_ref(),
        )?;
        pointerdown_closure.forget();

        let pointermove_root = root.clone();
        let pointermove_on_action = on_action.clone();
        let pointermove_drag = drag.clone();
        let pointermove_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            handle_pointermove(
                &pointermove_root,
                &event,
                &pointermove_on_action,
                &pointermove_drag,
            );
        });
        root.add_event_listener_with_callback(
            "pointermove",
            pointermove_closure.as_ref().unchecked_ref(),
        )?;
        pointermove_closure.forget();

        // pointerup/pointercancel は同一の解除ハンドラを共有する（座標の
        // 再反映は行わず、`DragState` の解除だけを担う）。
        for event_name in ["pointerup", "pointercancel"] {
            let release_drag = drag.clone();
            let release_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                handle_pointer_release(&event, &release_drag);
            });
            root.add_event_listener_with_callback(
                event_name,
                release_closure.as_ref().unchecked_ref(),
            )?;
            release_closure.forget();
        }

        let keydown_root = root.clone();
        let keydown_on_action = on_action.clone();
        let keydown_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            handle_keydown(&keydown_root, &event, &keydown_on_action);
        });
        root.add_event_listener_with_callback("keydown", keydown_closure.as_ref().unchecked_ref())?;
        keydown_closure.forget();

        Ok(())
    }

    /// pointerdown: Control/Thumb 上でのみ反応し、以後の pointermove を同一
    /// pointer に固定する（`setPointerCapture` + [`DragState`] の記録）
    /// うえで最初の座標を反映する。
    ///
    /// dispatch は `root` 配下を丸ごと差し替える構造フォールバックを誘発
    /// し得るため、dispatch 後に [`reattach_pointer_capture`] で新しい
    /// Control へ capture を掛け直す（[`DragState`] doc 参照）。
    fn handle_pointerdown(
        root: &Element,
        event: &Event,
        on_action: &std::rc::Rc<std::cell::RefCell<impl FnMut(ActionRef) + 'static>>,
        drag: &DragHandle,
    ) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        let Some(target) = event.target() else {
            return;
        };
        let Some(target_element) = target.dyn_ref::<Element>() else {
            return;
        };

        let Some(control) = resolve_control(root, target_element) else {
            return;
        };
        if has_noninteractive_ancestor(root, &control) {
            return;
        }

        let pointer_id = pointer_event.pointer_id();
        let _ = control.set_pointer_capture(pointer_id);
        // 再解決キーが得られない場合は追跡せず（`None` を書き込み）、従来の
        // `has_pointer_capture` 判定のみへフォールバックする（fail-closed:
        // 取り違えた Control を掴み続けるより、ドラッグが止まる方を選ぶ。
        // `part_key` doc 参照）。
        if let Ok(mut state) = drag.try_borrow_mut() {
            *state = part_key(root, &control).map(|control_key| DragState {
                pointer_id,
                control_key,
            });
        }

        dispatch_angle_at_point(
            &control,
            pointer_event.client_x() as f64,
            pointer_event.client_y() as f64,
            on_action,
        );
        reattach_pointer_capture(root, drag);
    }

    /// pointermove: 進行中のドラッグ（[`DragState`]）に属する pointer からのみ、
    /// Control 中心からの角度を再計算して `"set"` を dispatch する。
    ///
    /// [`DragState`] が一致する場合は Control を [`PartKey`] から**再解決**する
    /// （再描画で差し替わっていても、capture を失ってポインタが外へ出ていても継続できる）。
    /// 再解決に失敗したらドラッグを終了する（[`resolve_part`] doc、fail-closed）。
    /// 追跡が無い pointer（キャプチャ前の hover 移動等）は `has_pointer_capture` で弾く。
    ///
    /// # stale な追跡の自己解除
    ///
    /// 追跡の解除は `root` の pointerup/pointercancel が担うが、capture を失っている間に
    /// `root` の外でボタンが離されると取り逃す。マウスの `pointerId` は安定なので放置すると
    /// 素の hover 移動が追跡経路へ入り、ボタン無しで値が動く「幽霊ドラッグ」になる。
    /// そこで追跡経路では毎回 `MouseEvent::buttons()` を確認し、`0` なら追跡を解除して
    /// no-op とする（`document` へリスナーを足さず、次の pointermove 1 件で自己修復する
    /// fail-closed 設計。回帰テストは `crates/wasm-full/tests/angle_slider_browser.rs::
    /// stale_drag_tracking_is_released_when_no_button_is_held`）。
    fn handle_pointermove(
        root: &Element,
        event: &Event,
        on_action: &std::rc::Rc<std::cell::RefCell<impl FnMut(ActionRef) + 'static>>,
        drag: &DragHandle,
    ) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        let pointer_id = pointer_event.pointer_id();

        let tracked_key = drag.try_borrow().ok().and_then(|state| {
            state
                .as_ref()
                .filter(|tracked| tracked.pointer_id == pointer_id)
                .map(|tracked| tracked.control_key.clone())
        });

        let control = match tracked_key {
            Some(control_key) => {
                if pointer_event.buttons() == 0 {
                    // capture 喪失中に `root` 外で pointerup を取り逃した
                    // stale な追跡（上記「stale な追跡の自己解除」節）。
                    // 追跡を解除して no-op とする（fail-closed）。
                    if let Ok(mut state) = drag.try_borrow_mut() {
                        *state = None;
                    }
                    return;
                }
                let Some(control) = resolve_part(root, &control_key, CONTROL_SELECTOR) else {
                    // 掴んでいた Control が消えた／一意に定まらない。
                    // ドラッグを終了する（fail-closed、`resolve_part` doc）。
                    if let Ok(mut state) = drag.try_borrow_mut() {
                        *state = None;
                    }
                    return;
                };
                control
            }
            None => {
                let Some(target) = event.target() else {
                    return;
                };
                let Some(target_element) = target.dyn_ref::<Element>() else {
                    return;
                };
                let Some(control) = resolve_control(root, target_element) else {
                    return;
                };
                if !control.has_pointer_capture(pointer_id) {
                    // このイベントは本 Control が capture 中の pointer に
                    // 由来しない（キャプチャ前の hover 移動等）。誤反応を
                    // 避け no-op とする。
                    return;
                }
                control
            }
        };

        // ドラッグ中に disabled/readonly へ遷移したケースも含め、毎回
        // 再判定する（fail-closed）。
        if has_noninteractive_ancestor(root, &control) {
            return;
        }

        dispatch_angle_at_point(
            &control,
            pointer_event.client_x() as f64,
            pointer_event.client_y() as f64,
            on_action,
        );
        reattach_pointer_capture(root, drag);
    }

    /// pointerup/pointercancel: 対応する pointer の [`DragState`] を解除する
    /// （座標の再反映は行わない）。`pointerId` が一致しないイベントでは
    /// 追跡を維持する（複数 pointer が同時に存在する場合の誤解除防止）。
    fn handle_pointer_release(event: &Event, drag: &DragHandle) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        let Ok(mut state) = drag.try_borrow_mut() else {
            return;
        };
        let matches = state
            .as_ref()
            .is_some_and(|tracked| tracked.pointer_id == pointer_event.pointer_id());
        if matches {
            *state = None;
        }
    }

    /// keydown: Thumb 上の ArrowUp/ArrowRight/ArrowDown/ArrowLeft のみ反応
    /// する（[`action_for_key`]、モジュール冒頭 doc「キーボード操作」節
    /// 参照）。Home/End は REQ-11 の gzip 予算逼迫により意図的に未配線
    /// （`home_and_end_keys_are_intentionally_not_wired_pending_req11_budget`
    /// テスト参照）。
    ///
    /// dispatch が構造フォールバックを誘発して Thumb ごと差し替えた場合は
    /// [`restore_thumb_focus`] で再描画後の Thumb へフォーカスを戻し、
    /// 連続したキー操作が途切れないようにする。
    fn handle_keydown(
        root: &Element,
        event: &Event,
        on_action: &std::rc::Rc<std::cell::RefCell<impl FnMut(ActionRef) + 'static>>,
    ) {
        let Some(keyboard_event) = event.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        let Some(target) = event.target() else {
            return;
        };
        let Some(target_element) = target.dyn_ref::<Element>() else {
            return;
        };

        let scope = target_element.get_attribute("data-scope");
        let part = target_element.get_attribute("data-part");
        if scope.as_deref() != Some(ANGLE_SLIDER_SCOPE) || part.as_deref() != Some(THUMB_PART) {
            return;
        }
        if has_noninteractive_ancestor(root, target_element) {
            return;
        }

        let Some(action) = action_for_key(&keyboard_event.key()) else {
            return;
        };

        // dispatch 前にフォーカス復元用のキーを採取する（dispatch 後は
        // 対象要素が detach され `closest_matching` による Root 探索が
        // できなくなるため）。
        let thumb_key = part_key(root, target_element);

        keyboard_event.prevent_default();
        if let Ok(mut cb) = on_action.try_borrow_mut() {
            (cb)(ActionRef {
                action: action.to_string(),
                payload: String::new(),
            });
        }

        restore_thumb_focus(root, target_element, thumb_key.as_ref());
    }

    /// keydown の dispatch 後、Thumb が構造フォールバックで detach されていた場合に
    /// 再描画後の同じ Thumb へフォーカスを戻す。
    ///
    /// keydown 配線が `Runtime::wire` の閉包を呼ぶため、束縛点にも keyed list にも対応
    /// しない dirty field を積むアプリでは矢印キー 1 回で
    /// [`crate::Runtime::rerender_subtree`] が走り、フォーカス中の Thumb ごと削除される。
    /// フォーカスが `body` へ移ると以降のキー入力が Thumb に届かない。
    ///
    /// 復元は次の両方を満たす場合に限る（fail-closed）:
    ///
    /// - dispatch 前の Thumb が実際に detach された（`is_connected()` が `false`）
    /// - [`PartKey`] から再描画後の Thumb を一意に再解決できた（[`resolve_part`] doc 参照）
    ///
    /// どちらかを満たさなければ何もしない（利用者のフォーカスを勝手に奪わず、
    /// 「解決できないから近い要素へ当てる」こともしない）。
    fn restore_thumb_focus(root: &Element, previous_thumb: &Element, thumb_key: Option<&PartKey>) {
        if previous_thumb.is_connected() {
            return;
        }
        let Some(thumb_key) = thumb_key else {
            return;
        };
        let Some(thumb) = resolve_part(root, thumb_key, THUMB_SELECTOR) else {
            return;
        };
        if let Some(focusable) = thumb.dyn_ref::<web_sys::HtmlElement>() {
            let _ = focusable.focus();
        }
    }

    /// `control` の中心とクライアント座標から角度を計算し、有効な場合のみ
    /// `"set"` を dispatch する（[`angle_from_offset`] が `None` を返す
    /// 場合は no-op、fail-closed）。
    fn dispatch_angle_at_point(
        control: &Element,
        client_x: f64,
        client_y: f64,
        on_action: &std::rc::Rc<std::cell::RefCell<impl FnMut(ActionRef) + 'static>>,
    ) {
        let Some(angle) = angle_at_client_point(control, client_x, client_y) else {
            return;
        };
        if let Ok(mut cb) = on_action.try_borrow_mut() {
            (cb)(ActionRef {
                action: ACTION_SET.to_string(),
                payload: angle.to_string(),
            });
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wiring::wire_angle_slider_events;

#[cfg(test)]
mod tests {
    use super::*;

    // --- angle_from_offset: 8 方位の網羅表 ---

    #[test]
    fn eight_compass_points_map_to_expected_degrees() {
        let cases: &[((f64, f64), u16)] = &[
            ((0.0, -1.0), 0),
            ((1.0, -1.0), 45),
            ((1.0, 0.0), 90),
            ((1.0, 1.0), 135),
            ((0.0, 1.0), 180),
            ((-1.0, 1.0), 225),
            ((-1.0, 0.0), 270),
            ((-1.0, -1.0), 315),
        ];
        for &((dx, dy), expected) in cases {
            assert_eq!(
                angle_from_offset(dx, dy),
                Some(expected),
                "dx={dx}, dy={dy}"
            );
        }
    }

    // --- 丸め境界 ---

    #[test]
    fn near_360_degrees_rounds_and_wraps_to_zero() {
        // 359.7 度付近（真上からわずかに反時計回り）を単位円上の座標で構成する。
        let theta = 359.7_f64.to_radians();
        let dx = theta.sin();
        let dy = -theta.cos();
        assert_eq!(angle_from_offset(dx, dy), Some(0));
    }

    #[test]
    fn near_zero_degrees_rounds_down_to_zero() {
        let theta = 0.3_f64.to_radians();
        let dx = theta.sin();
        let dy = -theta.cos();
        assert_eq!(angle_from_offset(dx, dy), Some(0));
    }

    #[test]
    fn exact_half_degree_boundary_rounds_up() {
        // 44.5 度は四捨五入で 45 度側へ丸まる。
        let theta = 44.5_f64.to_radians();
        let dx = theta.sin();
        let dy = -theta.cos();
        assert_eq!(angle_from_offset(dx, dy), Some(45));
    }

    // --- fail-closed: 中心点・非有限入力 ---

    #[test]
    fn center_point_is_none() {
        assert_eq!(angle_from_offset(0.0, 0.0), None);
    }

    #[test]
    fn non_finite_inputs_are_none() {
        assert_eq!(angle_from_offset(f64::NAN, 1.0), None);
        assert_eq!(angle_from_offset(1.0, f64::NAN), None);
        assert_eq!(angle_from_offset(f64::INFINITY, 1.0), None);
        assert_eq!(angle_from_offset(1.0, f64::NEG_INFINITY), None);
    }

    // --- スケール不変性: 半径が異なっても同じ方向なら同じ角度 ---

    #[test]
    fn scaling_the_offset_does_not_change_the_angle() {
        assert_eq!(angle_from_offset(10.0, -10.0), angle_from_offset(1.0, -1.0));
        assert_eq!(
            angle_from_offset(0.001, -0.001),
            angle_from_offset(1.0, -1.0)
        );
    }

    // --- is_angle_slider_control_or_thumb ---

    #[test]
    fn control_and_thumb_match_scope_and_part() {
        assert!(is_angle_slider_control_or_thumb(
            Some("angle-slider"),
            Some("control")
        ));
        assert!(is_angle_slider_control_or_thumb(
            Some("angle-slider"),
            Some("thumb")
        ));
        assert!(!is_angle_slider_control_or_thumb(
            Some("angle-slider"),
            Some("root")
        ));
        assert!(!is_angle_slider_control_or_thumb(
            Some("attacker"),
            Some("control")
        ));
        assert!(!is_angle_slider_control_or_thumb(None, None));
    }

    // --- action_for_key ---

    #[test]
    fn arrow_up_and_right_increment() {
        assert_eq!(action_for_key("ArrowUp"), Some(ACTION_INCREMENT));
        assert_eq!(action_for_key("ArrowRight"), Some(ACTION_INCREMENT));
    }

    #[test]
    fn arrow_down_and_left_decrement() {
        assert_eq!(action_for_key("ArrowDown"), Some(ACTION_DECREMENT));
        assert_eq!(action_for_key("ArrowLeft"), Some(ACTION_DECREMENT));
    }

    #[test]
    fn home_and_end_keys_are_intentionally_not_wired_pending_req11_budget() {
        // モジュール冒頭 doc「キーボード操作」節参照: ヘッドレス層は
        // "home"/"end" dispatch を受理するが、本関数（DOM keydown 配線の
        // 判定）は REQ-11（WASM バンドルサイズ）予算逼迫のため意図的に
        // 対応しない。
        assert_eq!(action_for_key("Home"), None);
        assert_eq!(action_for_key("End"), None);
    }

    #[test]
    fn unknown_key_is_none() {
        assert_eq!(action_for_key("Enter"), None);
        assert_eq!(action_for_key("a"), None);
        assert_eq!(action_for_key(""), None);
    }

    // --- ドリフト検知: headless-ui の実出力（data-scope/data-part 値）が
    // 本モジュールのリテラルと一致すること。---

    #[test]
    fn headless_ui_control_output_matches_module_literals() {
        use fandhe_frontend_headless_ui::angle_slider::{control, AngleSliderProps};

        let html = fandhe_frontend_core::render(&control(
            &AngleSliderProps::default(),
            Vec::new(),
            Vec::new(),
        ));
        assert!(html.contains(&format!(r#"data-scope="{ANGLE_SLIDER_SCOPE}""#)));
        assert!(html.contains(&format!(r#"data-part="{CONTROL_PART}""#)));
    }

    #[test]
    fn headless_ui_thumb_output_matches_module_literals() {
        use fandhe_frontend_headless_ui::angle_slider::{thumb, AngleSliderProps};

        let html = fandhe_frontend_core::render(&thumb(
            "0",
            "0deg",
            &AngleSliderProps::default(),
            Vec::new(),
            Vec::new(),
        ));
        assert!(html.contains(&format!(r#"data-scope="{ANGLE_SLIDER_SCOPE}""#)));
        assert!(html.contains(&format!(r#"data-part="{THUMB_PART}""#)));
    }

    #[test]
    fn decode_action_accepts_set_increment_decrement_and_rejects_unknown() {
        use fandhe_frontend_headless_ui::angle_slider::AngleSlider;
        use fandhe_frontend_interactive::Component;

        assert!(<AngleSlider as Component>::decode_action(ACTION_SET, "90").is_some());
        assert!(<AngleSlider as Component>::decode_action(ACTION_INCREMENT, "").is_some());
        assert!(<AngleSlider as Component>::decode_action(ACTION_DECREMENT, "").is_some());
        assert!(<AngleSlider as Component>::decode_action("no_such_action", "").is_none());
    }

    #[test]
    fn decode_action_accepts_home_end_at_headless_layer_though_unwired_here() {
        // ヘッドレス層の dispatch 契約自体は "home"/"end" を受理する
        // （本モジュールの keydown 配線が対応しないのとは独立、モジュール
        // 冒頭 doc「キーボード操作」節参照）。
        use fandhe_frontend_headless_ui::angle_slider::AngleSlider;
        use fandhe_frontend_interactive::Component;

        assert!(<AngleSlider as Component>::decode_action("home", "").is_some());
        assert!(<AngleSlider as Component>::decode_action("end", "").is_some());
    }

    // --- roundtrip: action 名 → dispatch → AngleSlider::angle_deg ---

    #[test]
    fn set_action_roundtrip_via_dispatch() {
        use fandhe_frontend_headless_ui::angle_slider::AngleSlider;

        let mut a = AngleSlider::default();
        assert_eq!(a.angle_deg(), 0);

        let angle = angle_from_offset(1.0, 0.0).unwrap();
        let dispatched =
            fandhe_frontend_interactive::dispatch(&mut a, ACTION_SET, &angle.to_string());
        assert!(dispatched);
        assert_eq!(a.angle_deg(), 90);
    }
}
