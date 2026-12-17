//! Toast の stack 表示（積層・hover 展開、opt-in、イシュー #2543）。
//!
//! `docs/design/motion-reference-adoption-policy.md` §9（参照は可・転写は
//! 禁止）に従い、Motion+ の toast stack 相当の意匠から着想した見た目を
//! CSS のみで独自に再実装する（コード・スクリーンショットの転写はしない）。
//!
//! # 何をするか
//!
//! [`STACK_ATTR`] を `crate::toast::group` の呼び出し側 `attrs` へ渡すと、
//! 通知が「後ろのカードほど縮小・オフセット」で積層表示になり、
//! `:hover`/`:focus-within` で通常の縦並び表示へ展開する
//! （[`TOAST_STACK_CSS`] 参照）。`crate::toast::group`/`crate::toast::root`
//! 本体・`crate::toast::stylesheet` は一切変更しない、既存部品への opt-in
//! 装飾層（`crate::button_motion`/`crate::forms_motion` と同型）。
//!
//! # DOM 順の契約（重要）
//!
//! CSS は兄弟の総数を知れないため「末尾を前面にする」計算はできない。
//! **積層の前面（index 0）は group の最初の子 root**という前提で
//! [`TOAST_STACK_CSS`] を書いているため、呼び出し側は新しい通知ほど
//! **先頭**に来る順で root を並べること
//! （[`fandhe_frontend_headless_ui::toast::Toaster::push`] は末尾追加の
//! ため、`entries.iter().rev()` で渡す）。
//!
//! # 自動配線の入口が [`stack_group`] である理由
//!
//! 積層オフセット・z-index は各 root の `--fandhe-motion-stagger-index`
//! （[`crate::recipe::STAGGER_INDEX_VAR`]）から算出する。動的な追加・削除
//! でこの値を書き戻すのは `fandhe-frontend-wasm-full` の stagger 書き戻しで、
//! 一覧コンテナに [`STAGGER_AUTO_FIRST_ATTR`] が付いているときだけ動く。
//! 移動の FLIP は [`FLIP_AUTO_ATTR`] を見て動く。`pre-styled-ui` は `wasm-full`
//! に依存しないため、両属性はリテラル値の写しで持つ（ドリフトは
//! `crates/pre-styled-ui/tests/motion_toast_css.rs` が検知する）。
//! [`stack_group`] は `crate::toast::group` へこの 3 属性と初期 index を足す
//! 薄い合成関数で、headless の group 属性生成・variant class 付与を再実装しない。
//!
//! 静的（SSR のみ・`Toaster` 非使用）な呼び出し側は
//! `toast::group(placement, label, vec![(STACK_ATTR, "")], roots)` と各
//! root の `attrs` へ `("style", &recipe::stagger_index_style(i))` を足す
//! だけで足り、専用ヘルパは設けない（stagger/FLIP の自動追従は動的更新
//! 時のみ意味を持つため）。
//!
//! # `to_css()` 本体を変更しない理由
//!
//! [`crate::motion`] モジュール doc・[`crate::button_motion`] モジュール
//! doc と同じ契約: [`crate::theme::Theme::to_css`] 本体・走査ループは
//! 一切変更せず、[`Theme::to_css_with_toast_motion`](crate::theme::Theme::to_css_with_toast_motion) を別 impl ブロックと
//! して追加し、`to_css()` の出力へ [`TOAST_STACK_CSS`] を追記するだけの
//! opt-in メソッドにする（pure append）。
//!
//! # styled 部品の公開 CSS 関数を持たない
//!
//! [`crate::button_motion`] モジュール doc と同じ理由により、本モジュール
//! は空引数の CSS 取得関数（`crate::toast` が持つのと同名の 2 関数）を
//! 持たない（`crates/pre-styled-ui/src/stylesheet.rs` の文字列走査が
//! 「styled 部品」と誤認し `motion` feature off でビルド不能になるのを
//! 避けるため。doc コメント中にもそのシグネチャ文字列を書かない）。
//!
//! # 既知の制約
//!
//! 展開は `display` の切替（grid → flex）を伴うため、積層状態と展開状態の
//! 間に位置の補間（アニメーション）はない（`transform`/`opacity` の戻り
//! 遷移のみが滑らかに動く）。通知の高さが不揃いでも破綻しない
//! `grid-area` 重ね合わせ方式を優先した結果であり、位置補間が必要になった
//! 時点で JS 計測を要する `fandhe-frontend-animation` 側の課題とする
//! （実装計画 §7.2）。
//!
//! 積層時の縮小・オフセットは独立プロパティ（`translate`/`scale`）では
//! なく単一の `transform` プロパティで表現する。
//! `crates/frontend-animation/src/flip.rs` の
//! `has_independent_transform_property` は要素自身・祖先が `translate`/
//! `scale`/`rotate` のいずれかを持つ場合、実際に適用中の変形を
//! `transform` プロパティ読み取りだけでは捕捉できないため契約絞り込み
//! として layout FLIP の再生自体を省略する（`OriginalStyle::unsupported`/
//! `ancestor_linear_matrix` が `None` を返す経路）。積層時の toast root は
//! 常に非 0 の `translate`/`scale` を持ちうるため、独立プロパティでは
//! [`FLIP_AUTO_ATTR`] を付与していても挿入・削除・並べ替え時の FLIP
//! アニメーションが常に省略され、自動配線契約と矛盾する。
//!
//! # reduced-motion（WCAG 2.3.3）
//!
//! [`TOAST_STACK_CSS`] の `transition-duration`/`transition-timing-function`
//! は [`crate::theme::Theme::to_css`] が `prefers-reduced-motion: reduce`
//! 下で自動的に `0ms` へ縮退させるテーマトークン
//! （`--fandhe-motion-duration-normal`）を参照するため、本ファイルは
//! 個別の `@media (prefers-reduced-motion: reduce)` ブロックを持たない
//! （[`crate::forms_motion`] の underline-grow と同じ判断）。無限反復の
//! `@keyframes`・scroll-driven なアニメーションは使わない。

use crate::fandhe_frontend_core::Node;
use crate::recipe::stagger_index_style;
use crate::toast::ToastPlacement;

/// opt-in（呼び出し側が group の `attrs` へ渡す、値は空文字列）: 積層
/// 表示を有効化するマーカー属性。
pub const STACK_ATTR: &str = "data-fandhe-toast-stack";

/// `fandhe_frontend_wasm_full::stagger_index::STAGGER_AUTO_FIRST_ATTR` の
/// リテラルの写し（モジュール冒頭「自動配線の入口が `stack_group`
/// である理由」節参照）。
pub const STAGGER_AUTO_FIRST_ATTR: &str = "data-fandhe-stagger-auto-first";

/// `fandhe_frontend_wasm_full::layout_flip::FLIP_AUTO_ATTR` のリテラルの
/// 写し（同上）。
pub const FLIP_AUTO_ATTR: &str = "data-fandhe-flip-auto";

/// 積層表示の CSS 全文（末尾改行付き）。[`STACK_ATTR`] が付与された
/// group とその直下の root にのみ作用し、opt-in していない toast へは
/// 一切影響しない（すべてのセレクタが `[data-fandhe-toast-stack]` の
/// 子孫スコープに閉じている）。
///
/// # 前面 3 枚までを可視にする理由
///
/// `:nth-child(n+4)` の root を `opacity: 0` にするが、`display: none` に
/// はしない（`aria-live` region 内の DOM は維持し通知の読み上げ・
/// フォーカス到達性を損なわない、モジュール冒頭「既知の制約」節と対を
/// なす設計判断）。
pub const TOAST_STACK_CSS: &str = concat!(
    // group: 全 root を同一グリッドセルへ重ねる（積層時のみ）。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack] {\n",
    "  display: grid;\n",
    "  grid-template-areas: \"stack\";\n",
    "  --fandhe-toast-stack-offset: var(--fandhe-space-3);\n",
    "  --fandhe-toast-stack-scale-step: 0.05;\n",
    "}\n",
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack][data-placement^=\"bottom\"] {\n",
    "  align-items: end;\n",
    "}\n",
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack][data-placement^=\"top\"] {\n",
    "  align-items: start;\n",
    "}\n",
    // root: 積層時のみ index に応じて縮小・オフセット（既定 bottom 系:
    // 前面ほど手前 = translate 上方向、index が大きいほど奥へ小さく）。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack] > [data-scope=\"toast\"][data-part=\"root\"] {\n",
    "  grid-area: stack;\n",
    "  --fandhe-toast-stack-index: var(--fandhe-motion-stagger-index, 0);\n",
    "  z-index: calc(100 - var(--fandhe-toast-stack-index));\n",
    "  transform: translateY(calc(var(--fandhe-toast-stack-index) * -1 * var(--fandhe-toast-stack-offset))) scale(calc(1 - var(--fandhe-toast-stack-index) * var(--fandhe-toast-stack-scale-step)));\n",
    "  transform-origin: center bottom;\n",
    "  transition-property: transform, opacity;\n",
    "  transition-duration: var(--fandhe-motion-duration-normal);\n",
    "  transition-timing-function: var(--fandhe-motion-easing-standard);\n",
    "}\n",
    // top 系は translateY の符号・origin を反転する。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack][data-placement^=\"top\"] > [data-scope=\"toast\"][data-part=\"root\"] {\n",
    "  transform: translateY(calc(var(--fandhe-toast-stack-index) * var(--fandhe-toast-stack-offset))) scale(calc(1 - var(--fandhe-toast-stack-index) * var(--fandhe-toast-stack-scale-step)));\n",
    "  transform-origin: center top;\n",
    "}\n",
    // 前面 3 枚のみ可視（4 枚目以降は透明化、DOM・読み上げは維持）。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack] > [data-scope=\"toast\"][data-part=\"root\"]:nth-child(n+4) {\n",
    "  opacity: 0;\n",
    "  pointer-events: none;\n",
    "}\n",
    // hover/focus-within で展開（display を戻す）。base の group は
    // `crate::toast::stylesheet` で `pointer-events: none`（カード間の
    // 隙間はクリックスルーさせる設計）だが、展開中はカード間の隙間に
    // カーソルが入ると group 自身がヒットテスト対象から外れ :hover が
    // 途切れて積層状態へ戻ってしまうため、展開中のみ group へ
    // `pointer-events: auto` を明示する。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack]:is(:hover, :focus-within) {\n",
    "  display: flex;\n",
    "  pointer-events: auto;\n",
    "}\n",
    // base（`crate::toast::stylesheet`）は「末尾追加・最古が先頭」の通常
    // キュー前提で bottom 系=column・top 系=column-reverse を宣言するが、
    // 本モジュールは「新しい通知が先頭（DOM 最初の子）」契約（モジュール
    // 冒頭「DOM 順の契約」節）のため展開時は逆にする必要がある: bottom 系
    // は先頭（最新）を端（下端）に近づけるため column-reverse、top 系は
    // 先頭（最新）を端（上端）に近づけるため column で上書きする。
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack][data-placement^=\"bottom\"]:is(:hover, :focus-within) {\n",
    "  flex-direction: column-reverse;\n",
    "}\n",
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack][data-placement^=\"top\"]:is(:hover, :focus-within) {\n",
    "  flex-direction: column;\n",
    "}\n",
    "[data-scope=\"toast\"][data-part=\"group\"][data-fandhe-toast-stack]:is(:hover, :focus-within) > [data-scope=\"toast\"][data-part=\"root\"] {\n",
    "  transform: none;\n",
    "  opacity: 1;\n",
    "  pointer-events: auto;\n",
    "}\n",
);

/// opt-in API。[`crate::theme::Theme::to_css`] の出力へ
/// [`TOAST_STACK_CSS`] を追記して返す（pure append、
/// [`crate::theme::Theme::to_css_with_button_motion`] と同型）。
impl crate::theme::Theme {
    /// [`crate::theme::Theme::to_css`] の出力に積層表示用 CSS
    /// （[`TOAST_STACK_CSS`]）を追記して返す。
    #[must_use]
    pub fn to_css_with_toast_motion(&self) -> String {
        let mut out = self.to_css();
        out.push_str(TOAST_STACK_CSS);
        out
    }
}

/// stack 対応 group を組み立てる（モジュール冒頭「自動配線の入口が
/// `stack_group` である理由」節参照）。
///
/// `items` は DOM 順（先頭 = 最新）。各 root へ初期の `--fandhe-motion-stagger-index` を書き、
/// 初回描画から積層が効くようにする。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::toast::{self, ToastPlacement, ToastStatus};
/// use fandhe_frontend_pre_styled_ui::toast_motion::stack_group;
///
/// let root = toast::root(ToastStatus::Info, vec![], vec![]);
/// let node = stack_group(ToastPlacement::BottomEnd, "Notifications", vec![], vec![root]);
/// let html = render(&node);
/// assert!(html.contains("data-fandhe-toast-stack"));
/// assert!(html.contains("data-fandhe-flip-auto"));
/// ```
#[must_use]
pub fn stack_group<'a>(
    placement: ToastPlacement,
    label: &'a str,
    attrs: Vec<(&'a str, &'a str)>,
    items: Vec<Node>,
) -> Node {
    let items: Vec<Node> = items
        .into_iter()
        .enumerate()
        .map(|(index, node)| with_stagger_index_style(node, index))
        .collect();
    let mut merged = attrs;
    merged.push((STACK_ATTR, ""));
    merged.push((STAGGER_AUTO_FIRST_ATTR, ""));
    merged.push((FLIP_AUTO_ATTR, ""));
    crate::toast::group(placement, label, merged, items)
}

/// `node` が `Node::Element` の場合、`style` 属性へ
/// [`stagger_index_style`]`(index)` を書き込む（既存 `style` 属性があれば
/// `; ` で連結して既存宣言を保持する）。`Node::Element` 以外
/// （呼び出し側の誤用でテキストノード等を渡した場合）はそのまま返す
/// （[`stack_group`] は積層 index を持てないだけで安全に失敗する）。
fn with_stagger_index_style(node: Node, index: usize) -> Node {
    let Node::Element {
        tag,
        mut attrs,
        children,
    } = node
    else {
        return node;
    };
    let addition = stagger_index_style(index);
    if let Some((_, existing)) = attrs.iter_mut().find(|(k, _)| k == "style") {
        existing.push_str("; ");
        existing.push_str(&addition);
    } else {
        attrs.push(("style".to_string(), addition));
    }
    Node::Element {
        tag,
        attrs,
        children,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast::{root, ToastStatus};
    use fandhe_frontend_core::render;

    #[test]
    fn stack_attr_is_transparent_through_group() {
        let html = render(&crate::toast::group(
            ToastPlacement::BottomEnd,
            "Notifications",
            vec![(STACK_ATTR, "")],
            vec![],
        ));
        assert!(html.contains(STACK_ATTR));
    }

    #[test]
    fn expanded_group_gets_pointer_events_auto_and_direction_override() {
        // group 自身への pointer-events: auto（指摘 1）。
        assert!(TOAST_STACK_CSS.contains(
            "[data-fandhe-toast-stack]:is(:hover, :focus-within) {\n  display: flex;\n  pointer-events: auto;\n}"
        ));
        // bottom/top 系の flex-direction 反転（指摘 2）。
        assert!(TOAST_STACK_CSS.contains(
            "[data-placement^=\"bottom\"]:is(:hover, :focus-within) {\n  flex-direction: column-reverse;\n}"
        ));
        assert!(TOAST_STACK_CSS.contains(
            "[data-placement^=\"top\"]:is(:hover, :focus-within) {\n  flex-direction: column;\n}"
        ));
    }

    #[test]
    fn stack_group_outputs_opt_in_attrs_without_list_markers() {
        let items = vec![
            root(ToastStatus::Info, vec![], vec![]),
            root(ToastStatus::Success, vec![], vec![]),
        ];
        let html = render(&stack_group(
            ToastPlacement::BottomEnd,
            "Notifications",
            vec![],
            items,
        ));
        assert!(html.contains(r#"data-scope="toast""#));
        assert!(html.contains(r#"data-part="group""#));
        assert!(html.contains("fd-toast--placement-bottom-end"));
        assert!(html.contains(STACK_ATTR));
        assert!(html.contains(STAGGER_AUTO_FIRST_ATTR));
        assert!(html.contains(FLIP_AUTO_ATTR));
        assert!(!html.contains("data-bind-list"));
        assert!(!html.contains("data-key"));
    }

    #[test]
    fn stack_group_sets_initial_stagger_index_per_root() {
        let items = vec![
            root(ToastStatus::Info, vec![], vec![]),
            root(ToastStatus::Success, vec![], vec![]),
        ];
        let html = render(&stack_group(
            ToastPlacement::BottomEnd,
            "Notifications",
            vec![],
            items,
        ));
        // DOM 順の契約（モジュール冒頭参照）どおり、先頭が index 0、次が index 1。
        assert!(html.contains(&format!("{}: 0", crate::recipe::STAGGER_INDEX_VAR)));
        assert!(html.contains(&format!("{}: 1", crate::recipe::STAGGER_INDEX_VAR)));
    }

    #[test]
    fn to_css_with_toast_motion_is_pure_append() {
        let theme = crate::theme::Theme::default();
        let base = theme.to_css();
        let with_motion = theme.to_css_with_toast_motion();
        assert_eq!(with_motion, format!("{base}{TOAST_STACK_CSS}"));
    }
}
