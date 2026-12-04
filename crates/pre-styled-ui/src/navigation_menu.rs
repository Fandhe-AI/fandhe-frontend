//! styled Navigation Menu（headless ラッパー）。
//!
//! `fandhe_frontend_headless_ui::navigation_menu` の Root / List / Item / Trigger / ItemIndicator /
//! Content / Link 7 anatomy パーツと
//! [`fandhe_frontend_headless_ui::navigation_menu::NavigationMenu`]
//! （[`fandhe_frontend_headless_ui::state::SingleSelect`] を埋め込んだ
//! 「高々 1 個の Trigger だけが開く」状態機械）をそのまま再エクスポートし、
//! [`stylesheet`] で既定 CSS を追加提供する（[`crate::menubar`] と同型の
//! 薄い委譲）。
//!
//! # レイアウト（トリガー行の重なり・縦ずれ回帰の予防）
//!
//! `item` に `position: relative` を、`content` に `position: absolute;
//! top: 100%; left: 0;` を宣言する（[`crate::menu`] の `positioner`
//! （`absolute; top: 100%`）と同型）。
//!
//! `list` の `align-items` は **`center` ではなく `flex-start` を既定にする**。
//! トリガーの高さが揃っている通常表示では `center` と視覚的に同一だが、showcase で `content` をフロー内へ
//! 中和したとき（`crates/docs-site/src/showcase.rs` の `SHOWCASE_LAYOUT_CSS` が
//! `[data-scope="navigation-menu"][data-part="content"] { position: static;
//! }` で中和する）に 1 項目だけ縦に伸びて他項目が縦ずれする回帰を、
//! `flex-start` により構造的に発生させない（`center` のままだと、伸びた 1 項目の
//! 高さぶん flexbox が全項目を中央合わせし直し、隣接する未展開項目が上下にずれる）。
//!
//! # focus-visible リング
//!
//! `trigger` はネイティブなフォーカス可能要素（`<button>`）であり、
//! キーボード操作時のみのフォーカスリングを
//! [`crate::recipe::StateCondition::FocusVisible`] 経由で登録する
//! （[`crate::menubar`]/[`crate::toolbar`] と同じ判断）。`link` はネイティブ
//! `<a>` であり同様にフォーカス可能だが、強調は `data-current`（アクティブ
//! リンク）側で表現し、`:focus-visible` は `trigger` のみに登録する
//! （headless 層が `link` へ独自の highlight 状態を持たないため）。
//!
//! # 担当パートの是正（外枠パート `list`/`item`/`trigger`/`link`）
//!
//! 内部パート（`content`）と開閉トランジションは次の「担当パートの是正」節。
//! `trigger` は `border-radius: var(--fandhe-radius-sm)`、disabled は
//! [`crate::recipe::disabled_declarations`]、focus は
//! [`crate::recipe::focus_ring_declarations`]（`FocusRingColor::Token`。`ColorPalette` 軸を
//! 持たないため menu 1/3 等と同じ選択）、transition は
//! [`crate::recipe::transition_declarations`]（`background, color`、`MotionDuration::Fast`）。
//! `link` は `border-radius: var(--fandhe-radius-sm)` と同じ transition。`item` の
//! `data-disabled` は `disabled_declarations`。
//!
//! - **`trigger`**: hover 背景は [`crate::recipe::hover_bg_muted`] +
//!   [`crate::recipe::StateCondition::HoverExcept`]`("data-state", "open")` +
//!   [`crate::recipe::hover_surface_declarations`]。`Hover`（無条件）ではなく
//!   `HoverExcept` を使う理由は `color_picker` と同型: open 状態の
//!   `--fandhe-color-accent-subtle` 背景〔selector specificity
//!   (0,4,0) の hover 規則が末尾の `@media (hover: hover)` ブロックへ
//!   集約されるため必ず勝つ〕を hover の muted 背景で洗い流さないため。
//! - **`link`**: hover 背景は [`crate::recipe::hover_bg_muted`] +
//!   [`crate::recipe::StateCondition::HoverExceptAttr`]`("data-current")` +
//!   [`crate::recipe::hover_surface_declarations`]。`data-current` は値なしの
//!   存在属性のため `HoverExceptAttr` を使い、accent 背景 + accent-fg 文字色の
//!   現在地リンクへ muted 背景が重なってコントラストが崩れるのを防ぐ。
//! - **`item`**: 非インタラクティブな `<li>` ラッパーのため hover・
//!   transition は付与しない。
//! - **`list` は是正対象なし（意図的な非対応）**: gap/margin/padding は
//!   既にトークン経由・リセット済みで、`align-items: flex-start` は
//!   モジュール冒頭 rustdoc「レイアウト」節の縦ずれ回帰予防の固定値の
//!   ため変更しない。表示専用の `<ul>` レイアウトコンテナであり hover 対象
//!   でもない。
//! - **indicator パートは実装しない（意図的な非対応、当時）**: この時点の
//!   headless anatomy は root/list/item/trigger/content/link の 6 パーツのみで、
//!   Indicator はスコープ外として明示的に非実装だった（7 パーツ目の
//!   `item-indicator` の CSS は下記「shadcn/ui 突合（イシュー #2035）」節）。
//!   本モジュールは再エクスポート + stylesheet のみの薄い委譲（規約 B-1）で
//!   あり、pre-styled-ui 単独ではパートを追加できない。
//! - **`:active`（押下）擬似クラスは追加しない（意図的な非対応）**:
//!   [`crate::recipe::StateCondition`] に `:active` に相当する variant が
//!   存在せず、新設は 2h 粒度・recipe 契約変更の双方に対して過大である
//!   ため見送った。「active」は headless 層が実際に出す
//!   `data-current`（アクティブリンク）で表現する。
//!
//! # 担当パートの是正（内部パート `content` と `data-state` 開閉トランジション）
//!
//! ## スコープ解釈の注記
//!
//! headless anatomy は root/list/item/trigger/content/link の 6 パーツのみで、
//! viewport / positioner / arrow / indicator は存在しない（モジュール冒頭 rustdoc
//! 「indicator パートは実装しない」節参照）。pre-styled-ui 単独では
//! 薄い委譲（規約 B-1）であるため単独でパート追加はできない。
//! イシュータイトルの「viewport 等」は、[`crate::menu`] 2/3・
//! [`crate::menubar`] の「スコープ解釈の注記」先例に倣い、唯一の
//! 内部・オーバーレイパートである `content` へ読み替える。
//!
//! ## 是正内容
//!
//! - **`content`**: `border-radius` の生リテラル（`0.375rem`）は
//!   `var(--fandhe-radius-md)`、`box-shadow` の生リテラル
//!   （`0 4px 6px rgba(0, 0, 0, 0.15)`）は `var(--fandhe-shadow-md)`
//!   （[`crate::menu`] の `content`・[`crate::menubar`] の
//!   `content`/`sub-content` と同型）。ライトの影は `0.1` へわずかに薄くなり、ダークは専用の影値
//!   （`0 4px 6px rgba(0, 0, 0, 0.3)`）がトークン再定義で自動成立する
//!   意匠変更（menubar と同型の判断）。
//!
//! ## 開閉トランジションの実現
//!
//! [`crate::recipe::SlotRecipe::presence_transition`] を `content` へ適用する。
//! `@starting-style` + `transition-behavior: allow-discrete` は headless 層の
//! `hidden` 同一フレーム即時付け外し契約と両立する（headless 層は変更しない）。
//!
//! **navigation-menu は enter/exit の両方向が実際に描画される**:
//! dialog・[`crate::menu`]・[`crate::menubar`]・select/combobox は
//! `content` の祖先に `positioner` パートを持ち、`positioner[hidden]` が
//! 即座に `display: none` になるため「開く演出（enter）のみ有効、閉じる演出
//! （exit）は描画されない」制約付きの実現に留まる。navigation-menu の
//! headless anatomy（root/list/item/trigger/item-indicator/content/link/
//! indicator の 8 パーツ）には祖先 `positioner` が存在せず、`hidden` は
//! `content` 自身にのみ付くため、enter/exit の両方向が視覚的に成立する初例である。
//! `content` の位置ジオメトリ（モジュール冒頭 rustdoc「レイアウト」節）は、
//! positioning scheme に依存しない CSS Transitions・`@starting-style` のため変更不要。
//!
//! ## 意図的に合わせなかった点
//!
//! - **`prefers-reduced-motion` は新規対応不要**: [`crate::recipe`] の
//!   motion トークン（[`crate::recipe::transition_declarations`] 等）
//!   経由の transition はすべて `Theme::to_css` の一括 `0ms` 上書きで
//!   既に自動成立している。`presence_transition` も同じ機構を経由する。
//! - **`content` の `position`/`top`/`left`/`z-index`/`min-width` は現状
//!   維持**: `position: absolute; top: 100%; left: 0;` はモジュール冒頭
//!   rustdoc「レイアウト」節の位置ジオメトリ契約であり変更しない。
//!   `z-index: 10` はトークンが theme に無いため現状維持
//!   （[`crate::menu`] 1/3・[`crate::menubar`] と同判断）。
//!   `min-width: 10rem` は navigation-menu が `--fandhe-reference-width`
//!   契約（[`crate::menu`] の `content` が使う
//!   `var(--fandhe-reference-width, 10rem)`）を持たないため、意匠を
//!   変えない生値のまま維持する（[`crate::menubar`] の
//!   `content`/`sub-content` と同判断）。
//! - **indicator / viewport / positioner / arrow パートは追加しない**:
//!   headless anatomy に存在せず、追加は headless 層の変更（ユーザー承認事項）を
//!   伴うため本イシューの範囲外とする。
//!
//! # 本イシューのスコープ外
//!
//! headless 層（`crates/headless-ui/src/navigation_menu.rs`）のモジュール
//! doc「スコープ外」節をそのまま継承する（`data-motion`・viewport 寸法
//! 測定、Indicator（スライドバー）/Viewport/Sub\* パーツ、キーボード操作の
//! 実 DOM 配線）。`NavigationMenuProps::orientation`（`data-orientation`）は
//! headless 層に実装済みであり、本モジュールは
//! `pub use ...navigation_menu::*` により無変更で追随する。
//!
//! # shadcn/ui 突合（イシュー #2035）
//!
//! 実機（<https://ui.shadcn.com/docs/components/base/navigation-menu>、Base UI
//! 版）と突き合わせた結果。
//!
//! - **`item-indicator`（トリガー横の開閉シェブロン）**:
//!   [`crate::accordion::item_indicator`] を precedent とする
//!   （`display: inline-block` + `data-state="open"` での
//!   `transform: rotate(180deg)`）。**[`crate::select`]/[`crate::menubar`]
//!   の `margin-left: auto` パターンは採らない**: それらの `item-indicator`
//!   は `hidden` 存在属性による表示制御（チェックマーク）だが、
//!   navigation-menu の `item_indicator` はヘッドレス層で `state:
//!   OpenState` を受け取るトリガー付随のシェブロンであり意味論が異なる
//!   （`display` を明示しても `hidden` 制御と衝突しない）ため。
//! - **`trigger`/`link` の `gap: var(--fandhe-space-2)`**: shadcn の
//!   アイコン付きトリガー/リンク合成例（アイコン + ラベルの間隔）向け。
//!   値は shadcn の実測ピクセル値ではなく [`crate::menu`] の item 系パートが
//!   確立した既存トークン運用に合わせる（適用原則: 色味・角丸・影・spacing
//!   等トークン値の差は shadcn の実測値そのものを追わず既存体系を優先
//!   する）。**`link` は `display: flex` + `align-items: center` も
//!   あわせて設定する**: `link` は元々 `display: block` であり `gap` は
//!   block コンテナには効かないため、`trigger`（既存の
//!   `display: inline-flex`）と同じく flex コンテナ化してはじめて実効する。
//!   **この `display` 変更は既存利用者の観測可能な破壊的変更であり（`link`
//!   内に段落として並べたタイトル・説明文が縦積みから横並びへ変わる）、
//!   `docs/ci/style-refresh-version-bump-operation.md` §3.3 に従い minor
//!   バンプ（0.126.1 → 0.127.0）で反映した。**
//!
//! ### 移行方法（0.127.0 の `link` display 変更）
//!
//! `link` 内に複数の子要素（タイトル + 説明文等）を並べて縦積み
//! レイアウトへ依存していた場合、`link` 直下は単一の wrapper 要素
//! （例: `div`。子孫セレクタを持たない `SlotRecipe` の制約上、
//! [`crate::text`](mod@crate::text) のような独立した styled 部品を組み合わせてもよい）に
//! まとめ、その wrapper 内で縦積みを組み直すことで従来の見た目を維持
//! できる（wrapper 自体は `link` の唯一の子要素になるため、`link` が
//! `flex` コンテナ化していても表示上の差は生じない）。
//!
//! ## 意図的に合わせなかった点（イシュー #2035）
//!
//! - **ルートレベルの `NavigationMenuIndicator`（viewport スライド
//!   ポインタ）は追加しない**: shadcn の Composition ツリーには
//!   `NavigationMenu` 直下に `NavigationMenuIndicator`（viewport 寸法計測を
//!   伴うスライド式ポインタ）が存在するが、headless-ui の `item_indicator`
//!   （トリガー内シェブロン）とは全く別の anatomy であり headless-ui には
//!   実装されていない。`docs/policy/intentional-non-adoption.md` §3.25
//!   規則 2（装飾・アニメーション・レイアウト計測は headless 層へ持ち込ま
//!   ない）により意図的に非採用。追加するには headless-ui 側の新規
//!   anatomy 変更（ユーザー承認事項）が必要なため本イシューの範囲外。
//!   この非採用は、headless-ui 側に新設された `indicator` パートへ本モジュールが
//!   CSS 変数契約付きの着装を追加したため解消済み（下記「shadcn/ui 突合（イシュー
//!   #2187）」節）。
//! - **`link` 内のタイトル + 説明文の個別スタイリング（新規 anatomy
//!   パート）は追加しない**: shadcn の "Components" トリガーパネルは
//!   2 列グリッド + 各リンクが太字タイトル + 淡色説明文を持つが、
//!   `SlotRecipe` は子孫セレクタを持たない設計（イシュー #708 で不採用
//!   確定）であり、`link` 内部を個別スタイルする新規パートは headless-ui
//!   側の変更を要する。代わりに [`crate::text`](mod@crate::text) を `link` の
//!   子ノードとして併用する合成パターンで、`content` の CSS を一切変更せず
//!   呼び出し側の Examples/Demo コードで再現できる。
//! - **`:active`（押下）擬似クラスは追加しない**: 「担当パートの是正（外枠パート `list`/`item`/`trigger`/`link`）」節の判断を継承する。
//!
//! # shadcn/ui 突合（イシュー #2187）
//!
//! headless-ui 側が新設したルートレベルの `indicator` パートへ、本モジュールが
//! CSS 変数契約付きの着装を追加する。
//!
//! **参照競合の判定**: navigation-menu の indicator は shadcn-ui / Radix の
//! 値（Trigger 直下でスライドする小さなポインタ）を採る。理由:
//! chakra-ui には対応物が無く、shadcn/Radix が唯一の視覚参照であるため。
//! 色・寸法は既存トークン運用（`--fandhe-color-border`・
//! `--fandhe-radius-sm`・`--fandhe-space-1`）に合わせる。
//!
//! **CSS 変数契約**: `--fandhe-navigation-menu-indicator-x`/`-width`
//! （horizontal）・`-y`/`-height`（vertical）の 4 変数を実測値の書き込み先
//! として宣言する。書き込みは `fandhe-frontend-wasm-full` の責務（イシュー
//! #2208/#2209 系と同じ機構の後続、本イシューの範囲外）であり、本モジュール
//! は既定 `0px` フォールバックのみを CSS 側に持つ。書き込みが無い間は
//! `width`/`height` が 0 のため不可視（[`crate::tabs`](mod@crate::tabs) のルートレベル
//! `indicator` が「幅 0 の dead CSS になり配線時に二重線になる」ため装飾を
//! 追加しないと判断したのとは異なり、navigation-menu の `trigger` は下線を
//! 持たないため二重線の問題が生じない。両モジュールの判断は食い違って
//! いない）。
//!
//! **`data-state="closed"` は `opacity: 0` でも隠す**: headless 層の
//! `hidden` 存在属性（指す対象が無いときの fail-safe）に加えた二重の
//! 非破綻保証。`pointer-events: none` とあわせ、JS 無効時・座標未配線時の
//! いずれでもクリックを奪わず表示も破綻しない。

use crate::css::decl;
use crate::recipe::{
    disabled_declarations, focus_ring_declarations, hover_bg_muted, hover_surface_declarations,
    transition_declarations, FocusRingColor, FocusRingOffset, MotionDuration, SlotRecipe,
    StateCondition,
};

// REEXPORT-GLOB-REVIEWED: 本モジュールが定義する pub 項目は stylesheet() の
// みで styled パーツ関数を再定義しない（規約 B-1）。variant 軸も提供せず
// （規約 B-2）、CSS 到達は [data-scope]/[data-part] 属性セレクタのみに依存
// する（規約 B-3、イシュー #1062 規約参照）。
pub use fandhe_frontend_headless_ui::navigation_menu::*;
// `OpenState` は本モジュールの再エクスポート対象パーツ関数（`item`/
// `trigger`/`content`）の引数型として呼び出し側が組み立てる必要があるが、
// `navigation_menu` モジュールの glob 再エクスポートでは到達しない
// （`state` モジュール由来のため）。呼び出し側が
// `fandhe-frontend-pre-styled-ui` のみに依存して呼び出せることを保証する
// ための明示再エクスポート（[`crate::menubar`] の `Orientation`/`OpenState`
// と同型のパターン）。
pub use fandhe_frontend_headless_ui::state::OpenState;

/// headless `navigation_menu` anatomy の `data-part` 一覧
/// （`crates/headless-ui/src/navigation_menu.rs` の `ANATOMY.part(...)`
/// 呼び出しと同期させる契約。ずれると [`stylesheet`] が一部パーツの CSS を
/// 出力しない fail-closed 側の不具合として現れるため、変更時は両ファイルを
/// 合わせて確認する）。
const SLOTS: &[&str] = &[
    "root",
    "list",
    "item",
    "trigger",
    "item-indicator",
    "content",
    "link",
    "indicator",
];

/// この styled Navigation Menu の既定 CSS を組み立てる（内部ヘルパ、
/// [`stylesheet`] のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    SlotRecipe::new("navigation-menu", SLOTS)
        .base(
            "root",
            vec![
                decl("display", "flex"),
                decl("align-items", "center"),
                // イシュー #2187: ルートレベル indicator（絶対配置）の基準点。
                decl("position", "relative"),
            ],
        )
        .base(
            "list",
            vec![
                decl("display", "flex"),
                // §モジュール冒頭 rustdoc「レイアウト」節参照: showcase の
                // content 中和時の縦ずれ回帰を構造的に防ぐため center ではなく
                // flex-start を既定にする。
                decl("align-items", "flex-start"),
                decl("gap", "var(--fandhe-space-1)"),
                decl("list-style", "none"),
                decl("margin", "0"),
                decl("padding", "0"),
            ],
        )
        .base("item", vec![decl("position", "relative")])
        .base(
            "trigger",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("cursor", "pointer"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("background", "transparent"),
                decl("border", "none"),
                decl("border-radius", "var(--fandhe-radius-sm)"),
                decl("padding", "var(--fandhe-space-1) var(--fandhe-space-3)"),
                hover_bg_muted(),
            ],
        )
        // `base` は同一 slot への複数回登録が許され出力順で連結される
        // （menu 1/3 #1525 と同型のパターン）。
        .base(
            "trigger",
            transition_declarations("background, color", MotionDuration::Fast),
        )
        // イシュー #2035: アイコン付きトリガー合成（アイコン + ラベルの
        // 間隔）向けの余白。既存宣言は変更しない純追加（値は shadcn の
        // 実測値ではなく crate::menu の item 系パートが確立した既存
        // トークン運用に合わせる、モジュール冒頭 rustdoc「shadcn/ui 突合」
        // 節参照）。
        .base("trigger", vec![decl("gap", "var(--fandhe-space-2)")])
        // イシュー #2035: headless 層が #1654 で新設した item-indicator
        // （トリガー横の開閉シェブロン）へ CSS を追いつかせる。
        // crate::accordion::item_indicator を precedent とする
        // （select/menubar の margin-left: auto パターンは意味論が異なる
        // ため不採用、モジュール冒頭 rustdoc 参照）。
        .base(
            "item-indicator",
            vec![
                decl("display", "inline-block"),
                decl("color", "var(--fandhe-color-fg-muted)"),
            ],
        )
        .base(
            "item-indicator",
            transition_declarations("transform", MotionDuration::Normal),
        )
        .base(
            "content",
            vec![
                decl("position", "absolute"),
                decl("top", "100%"),
                decl("left", "0"),
                decl("z-index", "10"),
                decl("margin-top", "var(--fandhe-space-1)"),
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("border", "1px solid var(--fandhe-color-border)"),
                decl("border-radius", "var(--fandhe-radius-md)"),
                decl("box-shadow", "var(--fandhe-shadow-md)"),
                decl("padding", "var(--fandhe-space-2)"),
                decl("min-width", "10rem"),
            ],
        )
        // イシュー #2392（依存 #2383）: content の presence（enter/exit）。
        // navigation-menu には祖先 positioner が存在しないため、
        // 兄弟イシュー（dialog/menu/menubar/select 等）と異なり
        // enter/exit の両方向が実際に描画される（モジュール冒頭 rustdoc
        // 「開閉トランジションの実現」節参照）。
        .presence_transition("content", MotionDuration::Normal)
        .base(
            "link",
            vec![
                // `gap` は block コンテナには効かずアイコン+ラベル間隔の
                // 意図を満たさないため、[`crate::menu`] の item 系
                // パート（`display: flex` + `align-items: center` + `gap`
                // パターン）に合わせ、`display`/`align-items` を flex 化する。
                decl("display", "flex"),
                decl("align-items", "center"),
                decl("color", "var(--fandhe-color-fg)"),
                decl("text-decoration", "none"),
                decl("padding", "var(--fandhe-space-2) var(--fandhe-space-3)"),
                decl("border-radius", "var(--fandhe-radius-sm)"),
                hover_bg_muted(),
            ],
        )
        .base(
            "link",
            transition_declarations("background, color", MotionDuration::Fast),
        )
        // イシュー #2035: アイコン付きリンク合成向けの余白（trigger と同じ
        // 判断・同じトークン値）。`display: flex` 化により実効する。
        .base("link", vec![decl("gap", "var(--fandhe-space-2)")])
        // イシュー #2187: ルートレベル indicator（開いている trigger の下で
        // スライドするポインタ）。座標（`x`/`width`）は
        // `fandhe-frontend-wasm-full` が `--fandhe-navigation-menu-indicator-*`
        // custom property を実測して書き込む契約であり（イシュー
        // #2208/#2209 系と同じ機構、本イシューの範囲外）、本モジュールは
        // 既定 `0px` フォールバックを持つ CSS 変数参照のみを宣言する
        // （書き込みが無い間は幅 0 で不可視、`pointer-events: none` で
        // クリックを奪わない）。`z-index: 11` は `content`（`10`）より
        // 上に置くための固定値（トークン化不要）。
        .base(
            "indicator",
            vec![
                decl("position", "absolute"),
                decl("top", "100%"),
                decl("left", "0"),
                decl("height", "var(--fandhe-space-1)"),
                decl(
                    "width",
                    "var(--fandhe-navigation-menu-indicator-width, 0px)",
                ),
                decl(
                    "transform",
                    "translateX(var(--fandhe-navigation-menu-indicator-x, 0px))",
                ),
                decl("background", "var(--fandhe-color-border)"),
                decl("border-radius", "var(--fandhe-radius-sm)"),
                decl("pointer-events", "none"),
                decl("z-index", "11"),
            ],
        )
        .base(
            "indicator",
            // horizontal/vertical 両 orientation の可変プロパティ（`width`/`height`）
            // をあらかじめ揃えて宣言する。各 orientation では該当しない側は
            // 固定値のままのためトランジション対象に含めても無害であり、
            // `.state` 側で orientation ごとに transition-property を
            // 出し分ける必要をなくす（縦方向の
            // `--fandhe-navigation-menu-indicator-height` 書き込みも
            // イージングされる）。
            transition_declarations("transform, width, height", MotionDuration::Fast),
        )
        // イシュー #2187: vertical orientation では上下方向にスライドする
        // 縦バーへ切り替える（`top`/`left` を起点、`height`/`width` を
        // 入れ替え、`translateX` の代わりに `translateY`）。
        .state(
            "indicator",
            StateCondition::AttrEq("data-orientation", "vertical"),
            vec![
                decl("top", "0"),
                decl("left", "0"),
                decl(
                    "height",
                    "var(--fandhe-navigation-menu-indicator-height, 0px)",
                ),
                decl("width", "var(--fandhe-space-1)"),
                decl(
                    "transform",
                    "translateY(var(--fandhe-navigation-menu-indicator-y, 0px))",
                ),
            ],
        )
        // イシュー #2187: 指す対象が無い closed 状態は `hidden` 存在属性
        // （headless 層の fail-safe）に加えて opacity でも二重に隠す
        // （幅 0px フォールバックとあわせた 3 重の非破綻保証、
        // headless 層 `indicator` rustdoc 参照）。
        .state(
            "indicator",
            StateCondition::AttrEq("data-state", "closed"),
            vec![decl("opacity", "0")],
        )
        // 開いている trigger を視覚的に強調する。
        .state(
            "trigger",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("background", "var(--fandhe-color-accent-subtle)")],
        )
        // イシュー #2035: 開いている trigger のシェブロンを 180° 回転する
        // （crate::accordion::item_indicator と同型）。
        .state(
            "item-indicator",
            StateCondition::AttrEq("data-state", "open"),
            vec![decl("transform", "rotate(180deg)")],
        )
        // アクティブリンク（現在地）を視覚的に強調する。
        .state(
            "link",
            StateCondition::Attr("data-current"),
            vec![
                decl("background", "var(--fandhe-color-accent)"),
                decl("color", "var(--fandhe-color-accent-fg)"),
            ],
        )
        // headless 層の navigation_menu trigger はネイティブ `disabled` 属性を
        // 付与する設計（[`crate::accordion`] の item_trigger と同型）であり、
        // disabled 項目もフォーカス順序に残す [`crate::menubar`]/[`crate::toolbar`]
        // （aria-disabled のみでネイティブ disabled を付与しない設計）とは逆に
        // フォーカス順序から除外される。ここでは視覚的にのみ操作不能を示す。
        .state(
            "trigger",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        .state(
            "item",
            StateCondition::Attr("data-disabled"),
            disabled_declarations(),
        )
        // trigger はキーボード操作時のみのフォーカスリング。
        .state(
            "trigger",
            StateCondition::FocusVisible,
            focus_ring_declarations(FocusRingColor::Token, FocusRingOffset::Outside),
        )
        // イシュー #1700: trigger の hover 実適用。素の `Hover` ではなく
        // `HoverExcept("data-state", "open")` を使う理由はモジュール冒頭
        // rustdoc「担当パートの是正」節参照（open 状態の accent-subtle
        // 背景を hover の muted 背景で洗い流さないため）。
        .state(
            "trigger",
            StateCondition::HoverExcept("data-state", "open"),
            hover_surface_declarations(),
        )
        // イシュー #1700: link の hover 実適用。`data-current` は値なしの
        // 存在属性のため `HoverExceptAttr` を使う（モジュール冒頭 rustdoc
        // 「担当パートの是正」節参照）。
        .state(
            "link",
            StateCondition::HoverExceptAttr("data-current"),
            hover_surface_declarations(),
        )
}

/// この styled Navigation Menu が生成する静的 CSS 全量を返す（決定的。
/// [`crate::menubar::stylesheet`] と同じ契約）。
#[must_use]
pub fn stylesheet() -> String {
    recipe().css()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::render;

    #[test]
    fn stylesheet_is_deterministic_and_targets_data_scope_selectors() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        for part in SLOTS {
            let needle = format!(r#"[data-scope="navigation-menu"][data-part="{part}"]"#);
            assert!(a.contains(&needle), "missing selector for part={part}");
        }
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let css = stylesheet();
        assert!(!css.contains("</style"));
        assert!(!css.contains('<'));
    }

    #[test]
    fn trigger_open_state_is_visually_distinct() {
        let css = stylesheet();
        assert!(css
            .contains(r#"[data-scope="navigation-menu"][data-part="trigger"][data-state="open"]"#));
    }

    #[test]
    fn current_link_is_visually_distinct() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="navigation-menu"][data-part="link"][data-current]"#));
    }

    #[test]
    fn list_align_items_is_flex_start_not_center() {
        // モジュール冒頭 rustdoc「レイアウト」節参照: showcase の content
        // 中和時の縦ずれ回帰の予防策を固定する回帰テスト。
        let css = stylesheet();
        assert!(css.contains(
            "[data-scope=\"navigation-menu\"][data-part=\"list\"] {\n  display: flex;\n  align-items: flex-start;\n  "
        ));
        // root（トリガー行そのものの縦中央揃え、通常表示のみに関わる）は
        // center のままでよい。回帰対象は list（ドロップダウン展開時に
        // 縦ずれを起こしうるコンテナ）のみであるため、list パーツの
        // セレクタブロックに絞って center が使われていないことを確認する。
        assert!(!css.contains(
            "[data-scope=\"navigation-menu\"][data-part=\"list\"] {\n  display: flex;\n  align-items: center;\n"
        ));
    }

    #[test]
    fn trigger_declares_focus_visible_ring_but_link_does_not() {
        let css = stylesheet();
        assert!(
            css.contains(r#"[data-scope="navigation-menu"][data-part="trigger"]:focus-visible {"#)
        );
        assert!(
            !css.contains(r#"[data-scope="navigation-menu"][data-part="link"]:focus-visible {"#)
        );
        // イシュー #1700: focus_ring_declarations(FocusRingColor::Token, ...)
        // 経由のトークン参照形へ置換したことの確認（menu 1/3 #1525 と同型）。
        assert!(css.contains(
            "outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-color-focus-ring, var(--fandhe-color-accent));"
        ));
    }

    #[test]
    fn trigger_and_link_declare_hover_feedback_excluding_active_state() {
        // イシュー #1700: trigger/link に hover フィードバックを追加した
        // ことの確認。open trigger（data-state="open"）と現在地リンク
        // （data-current）は accent 背景を維持するため hover から除外
        // される（モジュール冒頭 rustdoc「担当パートの是正」節参照）。
        let css = stylesheet();
        assert!(css.contains(
            r#"[data-scope="navigation-menu"][data-part="trigger"]:hover:not([data-disabled]):not([data-state="open"])"#
        ));
        assert!(css.contains(
            r#"[data-scope="navigation-menu"][data-part="link"]:hover:not([data-disabled]):not([data-current])"#
        ));
    }

    #[test]
    fn list_and_item_do_not_declare_hover_feedback() {
        // list（表示専用の <ul>）と item（<li> ラッパー）は非インタラクティブ
        // のため hover 規則を持たない（#1425 の判定基準）。
        let css = stylesheet();
        assert!(!css.contains(r#"[data-scope="navigation-menu"][data-part="list"]:hover"#));
        assert!(!css.contains(r#"[data-scope="navigation-menu"][data-part="item"]:hover"#));
    }

    #[test]
    fn trigger_and_link_border_radius_is_tokenized() {
        // イシュー #1700: 生リテラル `0.25rem` を `var(--fandhe-radius-sm)`
        // へトークン化した（値は同一、外観不変）。
        let css = stylesheet();
        assert!(css.contains("border-radius: var(--fandhe-radius-sm);"));
        assert!(!css.contains("border-radius: 0.25rem;"));
    }

    #[test]
    fn trigger_and_link_declare_state_transition() {
        // イシュー #1700: transition_declarations("background, color",
        // MotionDuration::Fast) による状態遷移を trigger/link へ追加した
        // （longhand 3 プロパティで構成、recipe.rs の
        // transition_declarations rustdoc 参照）。
        let css = stylesheet();
        assert!(css.contains("transition-property: background, color;"));
        assert!(css.contains("transition-duration: var(--fandhe-motion-duration-fast);"));
        assert!(css.contains("transition-timing-function: var(--fandhe-motion-easing-standard);"));
    }

    #[test]
    fn trigger_and_item_disabled_declarations_use_canonical_helper() {
        // イシュー #1700: 直書き宣言を disabled_declarations() へ置換
        // （出力バイト同一）。
        let css = stylesheet();
        let trigger_disabled = css
            .split(r#"[data-scope="navigation-menu"][data-part="trigger"][data-disabled] {"#)
            .nth(1)
            .and_then(|s| s.split('}').next())
            .expect("trigger data-disabled block must exist");
        let item_disabled = css
            .split(r#"[data-scope="navigation-menu"][data-part="item"][data-disabled] {"#)
            .nth(1)
            .and_then(|s| s.split('}').next())
            .expect("item data-disabled block must exist");
        assert_eq!(trigger_disabled, item_disabled);
        assert!(trigger_disabled.contains("opacity"));
        assert!(trigger_disabled.contains("cursor"));
    }

    #[test]
    fn item_indicator_has_transformable_display() {
        // イシュー #2035: item-indicator が transform 可能な display を
        // 持つことの固定（crate::accordion と同型の precedent 確認）。
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="navigation-menu"][data-part="item-indicator"] {"#));
        assert!(css.contains("display: inline-block;"));
    }

    #[test]
    fn item_indicator_rotates_when_trigger_open() {
        let css = stylesheet();
        assert!(css.contains(
            r#"[data-scope="navigation-menu"][data-part="item-indicator"][data-state="open"] {"#
        ));
        assert!(css.contains("transform: rotate(180deg);"));
    }

    #[test]
    fn trigger_and_link_declare_icon_gap() {
        // イシュー #2035: アイコン付きトリガー/リンク合成向けの間隔。
        // `.base()` は同一 slot への複数回登録が独立した規則ブロックとして
        // 出力される（`SlotRecipe::css` 実装）ため、trigger/link 双方に 1 件
        // ずつ `gap` 専用ブロックが追加されたことを出現回数で確認する。
        let css = stylesheet();
        assert_eq!(css.matches("gap: var(--fandhe-space-2);").count(), 2);
        assert!(css.contains(
            "[data-scope=\"navigation-menu\"][data-part=\"trigger\"] {\n  gap: var(--fandhe-space-2);\n}"
        ));
        assert!(css.contains(
            "[data-scope=\"navigation-menu\"][data-part=\"link\"] {\n  gap: var(--fandhe-space-2);\n}"
        ));
    }

    #[test]
    fn link_uses_flex_display_so_icon_gap_is_effective() {
        // `link` の `gap` は block コンテナには効かないため、`display: flex` +
        // `align-items: center` を伴っていることを固定する
        // （trigger の既存 `display: inline-flex` と同じ狙い）。
        let css = stylesheet();
        let link_base = css
            .split(r#"[data-scope="navigation-menu"][data-part="link"] {"#)
            .nth(1)
            .and_then(|s| s.split('}').next())
            .expect("link base block must exist");
        assert!(link_base.contains("display: flex;"));
        assert!(link_base.contains("align-items: center;"));
        assert!(!css.contains(
            "[data-scope=\"navigation-menu\"][data-part=\"link\"] {\n  display: block;\n"
        ));
    }

    #[test]
    fn content_declares_presence_transition() {
        // イシュー #2392（依存 #2383）: content の presence（enter/exit）
        // 適用の固定。`content` は geometry 用の base ブロックと presence
        // 用の base ブロックの 2 個を持つ（`.base()` の同一 slot 複数回
        // 登録、モジュール上部コメント参照）ため、ブロック単位の切り出しは
        // 行わず出力全体に対する部分文字列確認とする（base の定常状態・
        // `[hidden]` state・`@starting-style` の 3 点）。
        let css = stylesheet();
        assert!(css.contains("opacity: 1;"));
        assert!(css.contains("transition-property: opacity, transform, display;"));
        assert!(css.contains("transition-duration: var(--fandhe-motion-duration-normal);"));
        assert!(css.contains("transition-behavior: allow-discrete;"));

        assert!(css.contains(r#"[data-scope="navigation-menu"][data-part="content"][hidden] {"#));
        assert!(css.contains("opacity: 0;"));
        assert!(css.contains("transform: scale(0.95);"));

        assert!(css.contains("@starting-style {"));
        let starting_style = css
            .split("@starting-style {")
            .nth(1)
            .expect("@starting-style block must exist");
        assert!(starting_style.contains(r#"[data-scope="navigation-menu"][data-part="content"] {"#));
    }

    #[test]
    fn reexported_root_renders_with_headless_anatomy_attrs() {
        let html = render(&root(
            &NavigationMenuProps::default(),
            "Main",
            vec![],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="navigation-menu""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(!html.contains("role="));
    }

    #[test]
    fn ssr_and_hydration_round_trip_via_reexported_state_machine() {
        use fandhe_frontend_interactive::{dispatch, render_for_hydration, Hydrate};

        let mut m = NavigationMenu::default();
        assert_eq!(m.open_value(), None);

        let ssr_html = render(&m.trigger("products", false, None, None, vec![], vec![]));
        assert!(ssr_html.contains(r#"aria-expanded="false""#));

        assert!(dispatch(&mut m, "select", "products"));
        assert_eq!(m.open_value(), Some("products"));

        let hydrate_html = render(&render_for_hydration(&m));
        assert!(hydrate_html.contains("data-hydrate-selected="));

        let restored = NavigationMenu::from_hydration_attrs(&m.hydration_attrs()).unwrap();
        assert_eq!(restored, m);
    }
}
