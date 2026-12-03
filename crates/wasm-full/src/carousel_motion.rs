//! carousel の Motion+ Carousel 相当拡張（ドラッグ + spring スナップ）配線層（feature `carousel-motion`）。
//!
//! 進行度 → 着地 index の計算・spring の rAF 実行・DOM 書き込みは
//! [`fandhe_frontend_animation::carousel::CarouselTrack`] の責務
//! （`docs/design/motion-reference-adoption-policy.md` §6）。本モジュールは opt-in 属性
//! （[`CAROUSEL_DRAG_ATTR`]）を持つ carousel の配線を担う。リスナーは `pointerdown` が `root`、
//! `pointermove` が `window` のみ、`pointerup`/`pointercancel`/`lostpointercapture` が `root` と `window`
//! の両方、`click` が `root` の capture。`item-group`/先頭 `item` の解決と px 計測、`"goto"` dispatch も担う。
//!
//! - 契約: [`CAROUSEL_DRAG_ATTR`]/[`CAROUSEL_DRAGGING_STATE_ATTR`] は `fandhe_frontend_pre_styled_ui::carousel_motion`
//!   の同名定数の写し（型共有不可。ドリフトは `crates/pre-styled-ui/tests/motion_carousel_css.rs` が検知）。
//! - 保持: settle 前の `CarouselTrack` drop で spring が止まるため、root ごとの [`TrackSlot`] を [`TrackRegistry`] に
//!   保持して次の pointerdown まで残す（settle 完了コールバックは tick 内の自己 drop を避け slot に触れない）。
//!   探索は [`slot_for`]/[`find_active_slot`] の線形で、件数が増えたら `js_sys::WeakMap` を検討する。
//! - dispatch: 移動量が [`CLICK_GUARD_PX`] を超えた release でだけ `"goto"` を即実行する（着地 index は spring
//!   開始前に確定。無移動のタップは `on_tap_release`）。spring は見た目のみで、next/prev/indicator の
//!   click で slot を `None` にして打ち切る。アクション名は [`CAROUSEL_GOTO_ACTION_ATTR`]、無ければ `"goto"`。
//! - capture: [`CLICK_GUARD_PX`] 超の最初の `pointermove` まで遅延する。capture が失われると dragging 属性が
//!   残り次の pointerdown が `drag.borrow().is_some()` で拒否され続けるため、`lostpointercapture` で回収する。
//! - 入れ子: `carousel_root` と `item_group_el` の最も近い carousel root が違えば no-op。

/// opt-in（著者が SSR 出力に静的に付与）: root へ付与するとドラッグ +
/// spring スナップを有効化するマーカー属性。値は `""`（非 loop）または
/// `"loop"`（末尾からの折り返し）のみを意味を持ち、それ以外は `""` 扱い
/// （[`parse_loop_opt_in`] 参照）。
pub const CAROUSEL_DRAG_ATTR: &str = "data-fandhe-carousel-drag";

/// 状態属性: ドラッグ中〜spring 収束完了まで carousel root へ付与される。
pub const CAROUSEL_DRAGGING_STATE_ATTR: &str = "data-fandhe-carousel-dragging";

/// opt-in（著者が SSR 出力に静的に付与、任意）: ドラッグ確定時に dispatch
/// する `"goto"` の代わりに使うアクション名（複数 carousel の判別用、
/// モジュール doc の dispatch 項目参照）。未指定・空文字列は既定の `"goto"` を使う
/// （後方互換）。`crate::events::ACTION_INPUT_ATTR`/`ACTION_CHANGE_ATTR`
/// と同じ「著者がアクション名を明示指定する属性」契約であり、値の
/// 妥当性検証は行わない（`fandhe_frontend_interactive::Component::
/// decode_action` 側の責務、本クレートの不変条件 4「未知のアクション名は
/// no-op」を前提とする）。
pub const CAROUSEL_GOTO_ACTION_ATTR: &str = "data-action-carousel-goto";

/// [`CAROUSEL_DRAG_ATTR`] の属性値から loop モードを決める。属性が存在
/// しない（`None`）場合のみ opt-in 自体が無効（呼び出し側は属性の有無を
/// 別途 `closest()` で判定する）。値が `"loop"` なら `true`、それ以外
/// （`""` を含む）はすべて `false` 扱い（不正な opt-in 値は `""` 扱い、
/// 実装計画 §2.3 のセキュリティ方針）。
#[must_use]
pub fn parse_loop_opt_in(attr_value: Option<&str>) -> Option<bool> {
    attr_value.map(|value| value == "loop")
}

/// `item-group` の `data-orientation` 属性値から、ドラッグ軸が縦方向
/// （`client_y` を使う）かどうかを決める。`"vertical"` のみ縦方向、それ
/// 以外（未設定含む）は横方向。
#[must_use]
pub fn is_vertical_orientation(orientation: Option<&str>) -> bool {
    orientation == Some("vertical")
}

#[cfg(target_arch = "wasm32")]
mod wiring {
    use std::cell::RefCell;
    use std::rc::Rc;

    use fandhe_frontend_animation::carousel::CarouselTrack;
    use web_sys::{HtmlElement, PointerEvent};

    use super::{
        is_vertical_orientation, parse_loop_opt_in, CAROUSEL_DRAGGING_STATE_ATTR,
        CAROUSEL_DRAG_ATTR, CAROUSEL_GOTO_ACTION_ATTR,
    };
    use crate::dom::set_dom_attribute_result as set_dom_attribute;
    use crate::events::ActionRef;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Element, Event, Node};

    /// `[data-fandhe-carousel-drag]` を `closest()` で辿るためのセレクタ。
    const CAROUSEL_ROOT_SELECTOR: &str = "[data-fandhe-carousel-drag]";
    /// carousel の anatomy root（opt-in 属性の有無を問わない、
    /// `crates/headless-ui/src/carousel.rs::root` が必ず出力する）を
    /// `closest()` で辿るためのセレクタ。[`handle_pointerdown`] が
    /// [`CAROUSEL_ROOT_SELECTOR`] と組み合わせて「入れ子 carousel の
    /// root/item-group 誤結合」を検知するために使う。
    const ANATOMY_ROOT_SELECTOR: &str = "[data-scope=\"carousel\"][data-part=\"root\"]";
    /// `item-group` を `closest()` で辿るためのセレクタ
    /// （`crates/headless-ui/src/carousel.rs` の ANATOMY `data-scope`/
    /// `data-part` と一致）。
    const ITEM_GROUP_SELECTOR: &str = "[data-scope=\"carousel\"][data-part=\"item-group\"]";
    /// `item-group` 配下の `item` 一覧を数える・先頭要素を計測するための
    /// セレクタ。`:scope >` で直接の子のみに限定する。anatomy 上 `item` は
    /// `item-group` の直接の子（`crates/headless-ui/src/carousel.rs` 参照）で、
    /// スコープなしの `query_selector_all` は入れ子の内側 carousel の `item` まで
    /// 数えて `slide_count`・計測対象（`first_item`）を誤るため。
    const ITEM_SELECTOR: &str = ":scope > [data-scope=\"carousel\"][data-part=\"item\"]";
    /// `next-trigger`/`prev-trigger`/`indicator` を `closest()` で判定する
    /// ためのセレクタ（モジュール doc の dispatch 項目参照）。クリックでこれら操作 UI が押された
    /// 場合、進行中の spring（旧 target への視覚的な上書き）を打ち切る。
    const NAV_TRIGGER_SELECTOR: &str = concat!(
        "[data-scope=\"carousel\"][data-part=\"next-trigger\"],",
        "[data-scope=\"carousel\"][data-part=\"prev-trigger\"],",
        "[data-scope=\"carousel\"][data-part=\"indicator\"]",
    );

    /// [`CarouselTrack`] の保持スロット（モジュール doc の保持項目参照）。
    type TrackSlot = Rc<RefCell<Option<CarouselTrack>>>;

    /// `carousel_root` が `root`（mount root）配下の [`CAROUSEL_ROOT_SELECTOR`]
    /// 一致要素の中で何番目か（文書順）を返す（[`replacement_item_group`]
    /// と対で「再描画後も同じ位置の carousel」を突き合わせるための位置
    /// ヒューリスティック）。要素の同一性ではなく位置で
    /// 突き合わせるのは、`Runtime::apply_subtree_swap` が `root` 配下を
    /// 丸ごと新規ノードへ差し替えるため旧要素と新要素の間に DOM
    /// レベルの同一性が一切残らないため（`drag_gesture.rs::
    /// resync_drag_gesture_attachments` が新規要素を「常に新規」として
    /// 状態を諦めて再 attach するのと同じ制約下にある）。
    fn position_of_carousel_root(root: &Element, carousel_root: &Element) -> Option<usize> {
        let node_list = root.query_selector_all(CAROUSEL_ROOT_SELECTOR).ok()?;
        (0..node_list.length())
            .find(|&i| {
                node_list
                    .get(i)
                    .and_then(|node| node.dyn_into::<Element>().ok())
                    .is_some_and(|el| el.is_same_node(Some(carousel_root.as_ref())))
            })
            .map(|i| i as usize)
    }

    /// [`position_of_carousel_root`] で求めた位置 `index` に対応する、
    /// 再描画後の carousel root/`item-group` の組を返す（同じ位置に
    /// carousel が無くなっていれば `None`、fail-safe）。
    fn replacement_item_group(root: &Element, index: usize) -> Option<(Element, HtmlElement)> {
        let node_list = root.query_selector_all(CAROUSEL_ROOT_SELECTOR).ok()?;
        let new_root = node_list
            .get(index.try_into().ok()?)
            .and_then(|node| node.dyn_into::<Element>().ok())?;
        let new_item_group = new_root
            .query_selector(ITEM_GROUP_SELECTOR)
            .ok()
            .flatten()
            .and_then(|el| el.dyn_into::<HtmlElement>().ok())?;
        Some((new_root, new_item_group))
    }

    /// `item_group` 配下（[`ITEM_SELECTOR`]、直接の子のみ）の枚数を返す。
    fn slide_count_of(item_group: &Element) -> usize {
        item_group
            .query_selector_all(ITEM_SELECTOR)
            .map(|list| list.length() as usize)
            .unwrap_or(0)
    }

    /// `old_carousel_root` の再描画後の置き換え先（carousel root/`item-group` の組）を解決する。
    ///
    /// `old_carousel_root` が `root`（mount root）自身の場合は特別扱いする:
    /// `Runtime::apply_subtree_swap` は `root` を保持したまま子ノードだけを差し替えるため、
    /// `root` は子孫のみを走査する `query_selector_all` では見つからず常に `is_connected()` のまま。
    /// この場合は位置ヒューリスティックを使わず、`root` 自身を新 root として `item-group` だけ再解決する。
    ///
    /// # 別 carousel との取り違えの検知
    ///
    /// [`position_of_carousel_root`]/[`replacement_item_group`] は要素の同一性ではなく
    /// **文書順の位置**だけで再描画後の carousel を突き合わせる。`"goto"` が carousel の
    /// 追加・削除・並べ替えを伴う構成（例: 一覧のフィルタ絞り込み）では同じ位置に
    /// **別の carousel** が現れ、進行中の spring を無関係な carousel へ retarget しうる。
    /// そこで次のどちらかが食い違えば `None`（spring を打ち切るフォールバック）を返す
    /// （完全な識別ではなく明白な食い違いだけを検知する fail-safe）。
    ///
    /// - 枚数: `expected_slide_count`（pointerdown 時点の計測値）と解決先 `item-group` の枚数
    /// - `aria-label`: `crates/headless-ui/src/carousel.rs::root` が WAI-ARIA に従い必ず出力する。
    ///   切断済みの `old_carousel_root` でも属性は読める。同一 `aria-label` を複数 carousel へ
    ///   付けた場合はすり抜けるが、それは著者側の不備で本関数の責務外
    fn resolve_replacement(
        root: &Element,
        old_carousel_root: &Element,
        position: Option<usize>,
        expected_slide_count: usize,
    ) -> Option<(Element, HtmlElement)> {
        let (new_root, new_item_group) = if old_carousel_root.is_same_node(Some(root.as_ref())) {
            let new_item_group = root
                .query_selector(ITEM_GROUP_SELECTOR)
                .ok()
                .flatten()
                .and_then(|el| el.dyn_into::<HtmlElement>().ok())?;
            (root.clone(), new_item_group)
        } else {
            replacement_item_group(root, position?)?
        };
        if slide_count_of(&new_item_group) != expected_slide_count {
            return None;
        }
        if old_carousel_root.get_attribute("aria-label") != new_root.get_attribute("aria-label") {
            return None;
        }
        Some((new_root, new_item_group))
    }

    /// アクティブなドラッグの付随情報（[`CarouselTrack`] 本体とは別に
    /// pointerdown〜release の間だけ保持する）。
    struct DragMeta {
        pointer_id: i32,
        carousel_root: Element,
        item_group: HtmlElement,
        slide_px: f64,
        vertical: bool,
        // 再描画後の carousel 識別（[`resolve_replacement`] doc 参照）。
        slide_count: usize,
        origin_coord: f64,
        moved: bool,
        /// `item_group.set_pointer_capture()` を実行済みかどうか
        /// （ドラッグ確定前は capture しない、モジュール doc 参照）。
        captured: bool,
    }

    type DragMetaSlot = Rc<RefCell<Option<DragMeta>>>;

    /// carousel root ごとの [`TrackSlot`]/[`DragMetaSlot`] を保持するレジストリ
    /// （複数 carousel の状態分離、モジュール doc 参照）。
    type TrackRegistry = Rc<RefCell<Vec<(Element, TrackSlot, DragMetaSlot)>>>;

    /// `registry` から `carousel_root` に対応する `(TrackSlot,
    /// DragMetaSlot)` を引く。未登録なら新規に確保して登録する
    /// （carousel root の同一性は `Node::is_same_node` で判定する）。
    ///
    /// # 切り離された root の遅延回収
    ///
    /// `Runtime::apply_subtree_swap` 等で DOM が置換されると旧 root は文書から切断される
    /// （`Element::is_connected()` が偽）が、`TrackRegistry` は強参照で保持するため、放置
    /// すると `CarouselTrack`（settle 中の `AnimationLoop` を含む）ごと残り続ける
    /// （メモリリーク・線形探索の劣化）。そこで毎回の解決前に切断済みエントリを間引く
    /// （`crates/wasm-full/src/drag_gesture.rs::controller_for_tracking_reuse` と同型の
    /// 遅延掃除）。間引かれた `TrackSlot` に他の参照が無ければ `CarouselTrack` も drop され、
    /// 進行中の `AnimationLoop` も `Drop` で停止する。
    fn slot_for(registry: &TrackRegistry, carousel_root: &Element) -> (TrackSlot, DragMetaSlot) {
        let mut entries = registry.borrow_mut();
        entries.retain(|(root, _, _)| root.is_connected());
        if let Some((_, track, drag)) = entries
            .iter()
            .find(|(root, _, _)| root.is_same_node(Some(carousel_root.as_ref())))
        {
            return (track.clone(), drag.clone());
        }
        let track: TrackSlot = Rc::new(RefCell::new(None));
        let drag: DragMetaSlot = Rc::new(RefCell::new(None));
        entries.push((carousel_root.clone(), track.clone(), drag.clone()));
        (track, drag)
    }

    /// `registry` 内で `old_root` をキーに持つエントリを `new_root` へ差し替える。
    ///
    /// [`CarouselTrack::retarget`] は書き込み先の DOM 要素を差し替えるだけで、
    /// `TrackRegistry` のキー（旧 `carousel_root`）は切断済み要素を指し続ける。
    /// 次に別の carousel が [`slot_for`] を呼ぶと旧キーが `is_connected() == false` で
    /// `retain` に間引かれ、進行中の spring を保持する [`TrackSlot`] が drop されて
    /// `AnimationLoop` が中断する。retarget と対で必ずキーも新 root へ移し、以降の
    /// `slot_for`/`find_active_slot` が同じ `TrackSlot` を引けるようにする。
    fn rekey_carousel_root(registry: &TrackRegistry, old_root: &Element, new_root: &Element) {
        let mut entries = registry.borrow_mut();
        if let Some(entry) = entries
            .iter_mut()
            .find(|(root, _, _)| root.is_same_node(Some(old_root.as_ref())))
        {
            entry.0 = new_root.clone();
        }
    }

    /// `next-trigger`/`prev-trigger`/`indicator`（[`NAV_TRIGGER_SELECTOR`]）
    /// のクリックを検知したら、その carousel root の進行中の spring
    /// （settle 未完了の [`CarouselTrack`]）を打ち切る（モジュール doc の dispatch 項目参照）。
    /// `"goto"` dispatch は release 時に既に完了済みのため、ここでの
    /// 打ち切りは純粋に見た目の競合（旧 target への上書き）を止める
    /// だけであり、状態には一切影響しない。opt-in root が見つからない・
    /// nav trigger 以外のクリックはいずれも no-op。
    fn invalidate_settle_on_nav_trigger_click(event: &Event, registry: &TrackRegistry) {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(carousel_root)) = target.closest(CAROUSEL_ROOT_SELECTOR) else {
            return;
        };
        if target
            .closest(NAV_TRIGGER_SELECTOR)
            .ok()
            .flatten()
            .is_none()
        {
            return;
        }
        let (track, _) = slot_for(registry, &carousel_root);
        let mut track_guard = track.borrow_mut();
        if let Some(mut t) = track_guard.take() {
            // settle 収束中（`is_settling()`）のみ打ち切り、確定 index を DOM へ即座に書き戻す
            // （続く dispatch が状態を変えない no-op でも、表示は確定 index と一致する）。
            // settle 完了済みの track へ無条件に `cancel_and_snap()` を呼んではならない:
            // `last_target`（settle 完了時点の着地 index）をそのまま書き戻すため、自動再生等の
            // 別経路が更新した新しい index を古い値で上書きしてしまう。
            if t.is_settling() {
                t.cancel_and_snap();
            }
            let _ = carousel_root.remove_attribute(CAROUSEL_DRAGGING_STATE_ATTR);
        }
    }

    /// ドラッグ後の合成 click を抑止するためのフラグ（5px 超の移動が
    /// あった場合のみ次の 1 回の click を capture フェーズで止める）。
    type SuppressClickFlag = Rc<std::cell::Cell<bool>>;

    /// 移動量がこれを超えたら「ドラッグ」とみなし、release 直後の click
    /// を抑止する（トリガー/インジケータの誤発火防止）。
    const CLICK_GUARD_PX: f64 = 5.0;

    /// `root` へポインタイベント 4 種・click（capture）を委譲登録する。
    ///
    /// `on_action` は release 時（移動量が `CLICK_GUARD_PX` を超えたときのみ）の `"goto"` dispatch 依頼を呼び出し側
    /// （`crate::lib::Runtime::wire_carousel_motion`）へ渡す
    /// （`angle_slider::wire_angle_slider_events` と同型）。
    ///
    /// # Errors
    ///
    /// `add_event_listener_with_callback[_and_bool]` の失敗を伝播する。
    pub fn wire_carousel_motion_events(
        root: Element,
        on_action: impl FnMut(ActionRef) + 'static,
    ) -> Result<(), JsValue> {
        let on_action = Rc::new(RefCell::new(on_action));
        let registry: TrackRegistry = Rc::new(RefCell::new(Vec::new()));
        let suppress_click: SuppressClickFlag = Rc::new(std::cell::Cell::new(false));

        let pointerdown_registry = registry.clone();
        let pointerdown_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            handle_pointerdown(&event, &pointerdown_registry);
        });
        root.add_event_listener_with_callback(
            "pointerdown",
            pointerdown_closure.as_ref().unchecked_ref(),
        )?;
        pointerdown_closure.forget();

        // `pointermove` は `root` ではなく `window` にだけ登録する。両方に同じ closure を
        // 登録すると、`root` 内の移動がバブルで 2 回呼ばれ、`CarouselTrack::on_pointer_move`
        // の 2 回目で `previous_sample`/`latest_sample` が同一座標・同一時刻になり
        // `estimate_velocity` が常に 0 を返して、フリックの速度判定が効かなくなる。
        // `window` はバブルで文書内の全イベントを受けるため、capture 確定前に `root` の外へ
        // 出たフリックも `window` だけで取りこぼさない。
        let pointermove_registry = registry.clone();
        let pointermove_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            handle_pointermove(&event, &pointermove_registry);
        });
        if let Some(window) = web_sys::window() {
            let _ = window.add_event_listener_with_callback(
                "pointermove",
                pointermove_closure.as_ref().unchecked_ref(),
            );
        }
        pointermove_closure.forget();

        // `pointerup`/`pointercancel`/`lostpointercapture` は `root` に加え `window` にも登録する
        // （`drag_gesture.rs::wire_drag_gesture` と同じ）。capture は移動閾値超過まで確定しない
        // ため、確定前に `root` の外で release されると `root` 単独の登録では取りこぼす。
        // `handle_pointer_release` は `pointer_id` 一致確認後にしか状態を取り出さないので、
        // 両方から同じイベントが届いても 2 回目は `find_active_slot` が `None` で no-op になる
        // （`release_drag` の冪等性契約と同型）。`window()` が取れない環境（native テスト等）では
        // `root` 側のみで動作する fail-safe（`let _ =` で握り潰す）。
        for event_name in ["pointerup", "pointercancel", "lostpointercapture"] {
            let release_root = root.clone();
            let release_registry = registry.clone();
            let release_on_action = on_action.clone();
            let release_suppress = suppress_click.clone();
            let release_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                handle_pointer_release(
                    &event,
                    &release_root,
                    &release_registry,
                    &release_on_action,
                    &release_suppress,
                );
            });
            root.add_event_listener_with_callback(
                event_name,
                release_closure.as_ref().unchecked_ref(),
            )?;
            if let Some(window) = web_sys::window() {
                let _ = window.add_event_listener_with_callback(
                    event_name,
                    release_closure.as_ref().unchecked_ref(),
                );
            }
            release_closure.forget();
        }

        let click_suppress = suppress_click;
        let click_registry = registry;
        let click_closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            if click_suppress.replace(false) {
                event.stop_propagation();
                event.prevent_default();
                // 抑止した click は release が偶然 nav trigger 上で起きただけで、著者が意図した
                // 操作ではない。ここで終端しないと release 時に dispatch 済みの `"goto"` の
                // spring を無関係に打ち切ってしまう。
                return;
            }
            invalidate_settle_on_nav_trigger_click(&event, &click_registry);
        });
        root.add_event_listener_with_callback_and_bool(
            "click",
            click_closure.as_ref().unchecked_ref(),
            true,
        )?;
        click_closure.forget();

        Ok(())
    }

    /// carousel root（[`CAROUSEL_ROOT_SELECTOR`]）配下・`item-group`
    /// （[`ITEM_GROUP_SELECTOR`]）を解決し、`item` 数・1 スライド分の px を
    /// 計測してドラッグセッションを開始する。opt-in root/`item-group` が
    /// 見つからない・`data-disabled` 祖先を持つ・`item` が 0 件・計測結果
    /// が非正/非有限のいずれかは no-op（fail-safe）。
    fn handle_pointerdown(event: &Event, registry: &TrackRegistry) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        // 主ボタン（`button() == 0`。タッチ/ペンの接触も 0）かつ最初の接触点
        // （`is_primary()`）のみドラッグを開始する（`drag_gesture.rs::handle_pointerdown` と同型）。
        // 右クリックのメニュー・中クリックのページ操作と競合し、`suppress_click` が無関係な
        // click まで抑止するのを避ける。
        if pointer_event.button() != 0 || !pointer_event.is_primary() {
            return;
        }
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
            return;
        };
        let Ok(Some(carousel_root)) = target.closest(CAROUSEL_ROOT_SELECTOR) else {
            return;
        };
        if carousel_root
            .closest("[data-disabled]")
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        let Ok(Some(item_group_el)) = target.closest(ITEM_GROUP_SELECTOR) else {
            return;
        };
        // `carousel_root`（opt-in 属性を持つ祖先）と `item_group_el`（最も近い item-group 祖先）
        // は独立した 2 回の `closest()` で解決する。opt-in していない carousel が opt-in 済みの
        // carousel の `item` 内に入れ子で存在すると、前者は外側、後者は内側を指す食い違いが
        // 生じる。そこで `item_group_el` の anatomy 上の最も近い carousel root
        // （opt-in 不問の [`ANATOMY_ROOT_SELECTOR`]）が `carousel_root` と一致しなければ、
        // 別の carousel に属するとみなして no-op にする。
        let Ok(Some(owning_root)) = item_group_el.closest(ANATOMY_ROOT_SELECTOR) else {
            return;
        };
        if !owning_root.is_same_node(Some(carousel_root.as_ref())) {
            return;
        }
        let Ok(item_group) = item_group_el.clone().dyn_into::<HtmlElement>() else {
            return;
        };
        let loop_ = parse_loop_opt_in(carousel_root.get_attribute(CAROUSEL_DRAG_ATTR).as_deref())
            .unwrap_or(false);
        let vertical =
            is_vertical_orientation(item_group.get_attribute("data-orientation").as_deref());

        let Ok(items) = item_group_el.query_selector_all(ITEM_SELECTOR) else {
            return;
        };
        let slide_count = items.length() as usize;
        if slide_count == 0 {
            return;
        }
        let Some(first_item) = items
            .get(0)
            .and_then(|node| node.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        // coverflow は item へ rotateY/translateZ 等の transform を適用する
        // （`crates/pre-styled-ui/src/carousel_motion.rs` 参照）ため、
        // `getBoundingClientRect()` は変形後の寸法を返し、現在スライドによって計測値がぶれる。
        // `offsetWidth`/`offsetHeight` は `transform` の影響を受けないレイアウト寸法
        // （border 込み・margin 抜き）なので、1 スライド分の基準にはこちらを使う。
        let slide_px = f64::from(if vertical {
            first_item.offset_height()
        } else {
            first_item.offset_width()
        });
        if !slide_px.is_finite() || slide_px <= 0.0 {
            return;
        }

        let (track, drag) = slot_for(registry, &carousel_root);
        // 進行中のドラッグ（別ポインタの pointerdown）がある間は新規 pointerdown を無視する。
        // 無条件に上書きすると、複数指の同時 pointerdown で操作中の指から別の指へ
        // 黙って乗っ取られる。
        if drag.borrow().is_some() {
            return;
        }

        // pointer capture はまだ行わない。移動閾値を超えた最初の `pointermove` で
        // `captured` を立てて実行する。
        let coord = if vertical {
            f64::from(pointer_event.client_y())
        } else {
            f64::from(pointer_event.client_x())
        };
        // 既存 `CarouselTrack` があれば破棄せず再利用する。毎回 `CarouselTrack::attach` で
        // 新規生成すると `last_target`（直前に確定した着地 index）が失われ、settle 未完了の
        // 状態への移動なしタップ（`handle_pointer_release` の `on_tap_release`）で
        // 確定済みの着地先を復元できなくなる。
        let mut track_guard = track.borrow_mut();
        match track_guard.as_mut() {
            Some(existing) => {
                existing.resume_pointer_down(
                    item_group.clone(),
                    slide_count,
                    loop_,
                    coord,
                    event.time_stamp(),
                );
            }
            None => {
                let mut new_track = CarouselTrack::attach(item_group.clone(), slide_count, loop_);
                new_track.on_pointer_down(coord, event.time_stamp());
                *track_guard = Some(new_track);
            }
        }
        drop(track_guard);

        let _ = set_dom_attribute(&carousel_root, CAROUSEL_DRAGGING_STATE_ATTR, "");
        *drag.borrow_mut() = Some(DragMeta {
            pointer_id: pointer_event.pointer_id(),
            carousel_root,
            item_group,
            slide_px,
            vertical,
            slide_count,
            origin_coord: coord,
            moved: false,
            captured: false,
        });
    }

    /// `registry` 内の全 carousel root を横断し、`pointer_id` に一致する
    /// アクティブな [`DragMeta`] を持つ 1 件を探す
    /// （[`TrackSlot`]/[`DragMetaSlot`] の組を返す）。
    ///
    /// # `event.target()` に頼らない理由
    ///
    /// `set_pointer_capture` の失敗やキャプチャ喪失（ブラウザ・OS 側の事情で起こりうる）後は、
    /// `pointerup`/`pointercancel` が実際にポインタ直下の要素へ配信される。carousel の部分木の
    /// 外（`<body>` 等）で release されると `closest()` は `None` を返し、settle も
    /// `data-fandhe-carousel-dragging` 属性の除去も実行されず状態が残留する。
    /// アクティブな [`DragMeta`] は `registry` が pointer_id ごとに保持するため、
    /// pointer_id で直接引けばこの問題は起きない。
    fn find_active_slot(
        registry: &TrackRegistry,
        pointer_id: i32,
    ) -> Option<(TrackSlot, DragMetaSlot)> {
        let entries = registry.borrow();
        entries.iter().find_map(|(_, track, drag)| {
            let is_match = drag
                .borrow()
                .as_ref()
                .is_some_and(|meta| meta.pointer_id == pointer_id);
            is_match.then(|| (track.clone(), drag.clone()))
        })
    }

    fn handle_pointermove(event: &Event, registry: &TrackRegistry) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        let Some((track, drag)) = find_active_slot(registry, pointer_event.pointer_id()) else {
            return;
        };
        let mut drag_guard = drag.borrow_mut();
        let Some(meta) = drag_guard.as_mut() else {
            return;
        };
        let coord = if meta.vertical {
            f64::from(pointer_event.client_y())
        } else {
            f64::from(pointer_event.client_x())
        };
        if (coord - meta.origin_coord).abs() > CLICK_GUARD_PX {
            meta.moved = true;
            // 移動閾値を超えた最初の pointermove でのみ capture する。閾値未満のタップは
            // capture されないため内部要素の click が通常どおり発火する。
            if !meta.captured {
                let _ = meta
                    .item_group
                    .set_pointer_capture(pointer_event.pointer_id());
                meta.captured = true;
            }
        }
        let slide_px = meta.slide_px;
        if let Some(t) = track.borrow_mut().as_mut() {
            t.on_pointer_move(coord, slide_px, event.time_stamp());
        };
    }

    /// pointerup/pointercancel/lostpointercapture 共通ハンドラ。`drag` の `pointer_id` が
    /// このイベントと一致する場合だけ取り出して settle を開始し、移動があった（`meta.moved`）
    /// ときだけ `"goto"` を dispatch する（無移動のタップは `on_tap_release` で確定済み index へ戻す）。
    ///
    /// - pointer_id 照合: マルチタッチで無関係な別指のイベントが先に届いても、アクティブな
    ///   [`DragMeta`] を失わないよう、`as_ref()` で照合してから `take()` する。
    /// - pointercancel: 続く合成 `click` を発火**しない**ため、`suppress_click` は
    ///   `pointerup` のときだけ設定する（cancel で立てると無関係な次の click を止める）。
    /// - lostpointercapture: タッチでは `pointerdown` した子要素が暗黙 capture を持つことがあり、
    ///   [`handle_pointermove`] の明示 capture で移管され、**喪失元の旧要素**から
    ///   バブルする。これを終了と誤認しないよう、`event.target()` が `meta.item_group` 自身と
    ///   一致する場合だけ終了処理へ進み、一致しなければドラッグを継続する。
    fn handle_pointer_release(
        event: &Event,
        root: &Element,
        registry: &TrackRegistry,
        on_action: &Rc<RefCell<impl FnMut(ActionRef) + 'static>>,
        suppress_click: &SuppressClickFlag,
    ) {
        let Some(pointer_event) = event.dyn_ref::<PointerEvent>() else {
            return;
        };
        let Some((track, drag)) = find_active_slot(registry, pointer_event.pointer_id()) else {
            return;
        };
        let mut drag_guard = drag.borrow_mut();
        if event.type_() == "lostpointercapture" {
            let Some(meta_ref) = drag_guard.as_ref() else {
                return;
            };
            let item_node: &Node = &meta_ref.item_group;
            let is_item_group = event
                .target()
                .and_then(|target| target.dyn_into::<Node>().ok())
                .is_some_and(|target| target.is_same_node(Some(item_node)));
            if !is_item_group {
                // capture 移管に伴う旧要素側の副次発火（doc 上記参照）。
                // ドラッグは継続中のため DragMeta を取り出さない。
                return;
            }
        }
        let meta = drag_guard
            .take()
            .expect("find_active_slot が Some を確認済み");
        drop(drag_guard);

        if meta.captured {
            let _ = meta
                .item_group
                .release_pointer_capture(pointer_event.pointer_id());
        }
        if event.type_() == "pointerup" {
            suppress_click.set(meta.moved);
        }

        let mut track_guard = track.borrow_mut();
        let Some(t) = track_guard.as_mut() else {
            let _ = meta
                .carousel_root
                .remove_attribute(CAROUSEL_DRAGGING_STATE_ATTR);
            return;
        };
        // 着地 index は spring 開始前に同期的に確定するため、`"goto"`
        // dispatch は settle 完了（非同期の `on_settle`）を待たず release
        // 時に即実行する（移動があったときのみ。モジュール doc の dispatch 項目参照）。spring 自体は純粋に見た目の追従用
        // （`--fandhe-carousel-index` の連続値書き込み）として引き続き
        // 走らせ、収束完了時には dragging 属性の除去のみを行う。
        //
        // dispatch するアクション名は [`super::CAROUSEL_GOTO_ACTION_ATTR`]
        // が carousel root へ指定されていればそれを使う。空文字列は未指定と同義に扱う。
        let action_name = meta
            .carousel_root
            .get_attribute(CAROUSEL_GOTO_ACTION_ATTR)
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "goto".to_string());
        let carousel_root = meta.carousel_root.clone();
        // `on_action` dispatch（同期）が `Runtime::apply_subtree_swap` を
        // 経由すると `carousel_root`/`item_group` が文書から切断され得る
        // ため、切断前の位置を控えておく。
        let carousel_position = position_of_carousel_root(root, &meta.carousel_root);
        // `CLICK_GUARD_PX` 未満の移動しかないタップは `"goto"` を dispatch せず、着地先の
        // **計算方法自体**も分ける。`pointerdown`（[`resume_pointer_down`]）が settle 未完了の
        // spring を打ち切った直後の無移動タップで通常の `t.on_release` を使うと、中断時点の
        // 途中進行度から最寄り index を再計算し、dispatch 済みの状態と表示が食い違う。
        // [`CarouselTrack::on_tap_release`] は直前に確定した着地 index へ収束し直す。
        let target = if meta.moved {
            t.on_release(event.time_stamp(), meta.slide_px, move |_index| {
                let _ = carousel_root.remove_attribute(CAROUSEL_DRAGGING_STATE_ATTR);
            })
        } else {
            t.on_tap_release(move |_index| {
                let _ = carousel_root.remove_attribute(CAROUSEL_DRAGGING_STATE_ATTR);
            })
        };
        drop(track_guard);
        if meta.moved {
            (on_action.borrow_mut())(ActionRef {
                action: action_name,
                payload: target.to_string(),
            });
        }

        // dispatch が同期的に DOM 部分木を差し替えた場合、settle 中の
        // spring が書き込んでいた要素は既に切断されている。同じ位置の
        // 新しい carousel root/`item-group` を再解決し、進行中の spring を
        // その要素へ retarget する（見つからなければ、これ以上表示に
        // 影響しない spring を打ち切ってリークを防ぐ）。`carousel_root`
        // 自身が `Runtime` の mount root と一致するケース（差し替え対象の
        // 子ノードのみが再生成され root 自身は保持される、
        // `apply_subtree_swap` doc 参照）では `carousel_root.is_connected()`
        // が常に真のまま残るため、`item_group`（実際に書き込み先となる
        // 要素）の切断も合わせて判定する。
        // ノードが切断されず（キー付き diff で属性のみ再描画される構成で）残る場合、SSR が
        // 確定済み baseline 値でインライン style を上書きし得るため、次の rAF tick を待たず
        // 現在の進行度を即座に書き戻す。切断された場合は下の retarget 経路
        // （`CarouselTrack::retarget` 内の同種フラッシュ）が担う。
        if meta.carousel_root.is_connected() && meta.item_group.is_connected() {
            if let Some(t) = track.borrow().as_ref() {
                t.flush_current_progress();
            }
        }

        if !meta.carousel_root.is_connected() || !meta.item_group.is_connected() {
            let mut track_guard = track.borrow_mut();
            if let Some(t) = track_guard.as_mut() {
                match resolve_replacement(
                    root,
                    &meta.carousel_root,
                    carousel_position,
                    meta.slide_count,
                ) {
                    Some((new_root, new_item_group)) => {
                        let attr_root = new_root.clone();
                        t.retarget(new_item_group, move |_index| {
                            let _ = attr_root.remove_attribute(CAROUSEL_DRAGGING_STATE_ATTR);
                        });
                        // `retarget` が実際に spring を再起動した（settle 未完了だった）場合のみ、
                        // 新 root にも `CAROUSEL_DRAGGING_STATE_ATTR` を引き継ぐ。旧 root にしか
                        // 無いと、`carousel_motion.rs`（pre-styled-ui）側 CSS の `transition: none`
                        // が新 root へ効かず、CSS transition と毎フレームの spring 書き込みが競合する。
                        if t.is_settling() {
                            let _ = set_dom_attribute(&new_root, CAROUSEL_DRAGGING_STATE_ATTR, "");
                        }
                        // レジストリのキーも新 root へ移す（`rekey_carousel_root`
                        // doc 参照。移さないと次の `slot_for` の遅延掃除で
                        // このエントリが切断済みキーのまま間引かれ、進行中の
                        // spring を保持する `TrackSlot` ごと drop される）。
                        rekey_carousel_root(registry, &meta.carousel_root, &new_root);
                    }
                    None => {
                        *track_guard = None;
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wiring::wire_carousel_motion_events;

#[cfg(test)]
mod tests {
    use super::{is_vertical_orientation, parse_loop_opt_in};

    #[test]
    fn parse_loop_opt_in_reads_loop_literal_only() {
        assert_eq!(parse_loop_opt_in(Some("loop")), Some(true));
        assert_eq!(parse_loop_opt_in(Some("")), Some(false));
        assert_eq!(parse_loop_opt_in(Some("bogus")), Some(false));
        assert_eq!(parse_loop_opt_in(None), None);
    }

    #[test]
    fn is_vertical_orientation_matches_literal_only() {
        assert!(is_vertical_orientation(Some("vertical")));
        assert!(!is_vertical_orientation(Some("horizontal")));
        assert!(!is_vertical_orientation(None));
    }

    #[test]
    fn attr_constants_are_stable_strings() {
        assert_eq!(super::CAROUSEL_DRAG_ATTR, "data-fandhe-carousel-drag");
        assert_eq!(
            super::CAROUSEL_DRAGGING_STATE_ATTR,
            "data-fandhe-carousel-dragging"
        );
        assert_eq!(
            super::CAROUSEL_GOTO_ACTION_ATTR,
            "data-action-carousel-goto"
        );
    }
}
