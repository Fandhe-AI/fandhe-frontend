//! styled Avatar。`fandhe_frontend_headless_ui::avatar` の Root/Image/Fallback と `Avatar` 状態機械を薄く再利用し [`stylesheet`] で既定 CSS を提供する。
//! variant クラス名は `&'static str` enum から決定的に生成して動的合成せず、呼び出し側 `class` は除去して単一にする。配色は `--fandhe-*` のみ。
//! `size` は chakra（24/32/40/48/56px）に揃え、表示専用のため hover は付けない。
//!
//! # `Avatar` 型を再エクスポートしない理由
//! styled `root` が headless の `root` と衝突するため必要な識別子だけ再エクスポートする。`Avatar::root` は variant クラスを付けず誤用でレイアウトが崩れる
//! （外部型のメソッドだけは隠せないため型ごと外す）。状態管理が要る側は直接 import し、描画は styled [`root`]/[`image`]/[`fallback`] で組む。
//!
//! # `image`/`fallback` の base 規則が `display` を宣言しない理由
//! headless は非表示側に `hidden` を付け UA の `[hidden]`（(0,1,0)）に依存する。base の `display` は `[data-scope][data-part]`（(0,2,0)）が勝って壊すため、
//! `display: none` は [`SlotRecipe::state`] の `[data-state="hidden"]`（(0,3,0)）でのみ登録する。
//!
//! # イシュー #2044 の shadcn/ui 突合（badge / group の補完）
//! `Avatar.Group` は #1554 時点ではスコープ外で、pre-styled-only の [`group`]/[`badge`] を純追加した（`with_badge`/`stacked` は opt-in で既定出力は不変）。`data-scope`/`data-part` 以外の
//! `data-*` は出さず、shadcn の `data-slot` 等は持ち込まない。`examples/headless-pre-styled-ui` は crates.io 依存のため `root` の変更に未追随。
//!
//! # イシュー #3130（badge 配置・group 重なり順・大サイズ）
//! [`AvatarBadgePlacement`]（既定 `BottomEnd`）と [`AvatarGroupStacking`]（`FirstOnTop` は静的クラス [`AvatarStackOrder`]、厳格 CSP 対応）を純追加した。
//! 56px 超は `size` の doc 参照。画像 `load`/`error` の wasm グルーは headless 層の記載済みスコープ外を継承する。

use crate::class_attr::drop_class_attr;
use crate::css::decl;
use crate::recipe::{
    palette_scale_declarations, ColorPalette, Size, SlotRecipe, StateCondition, VariantValue,
};
// `Avatar` 状態機械はあえて再エクスポートしない（本モジュール冒頭の rustdoc
// 「`Avatar` 型を再エクスポートしない理由」参照）。状態管理・hydration が
// 必要な呼び出し側は `fandhe_frontend_headless_ui::avatar::Avatar` を直接 import する。
pub use fandhe_frontend_headless_ui::avatar::{fallback, image, AvatarAction, ImageStatus};
use fandhe_frontend_headless_ui::fandhe_frontend_core::Node;
// イシュー #2044: pre-styled-only `group`/`badge` パート（[`group`]/[`badge`]
// 関数）が headless の `Anatomy::part` を直接呼び出すために必要
// （[`crate::dialog::footer`] と同型のパターン）。
use fandhe_frontend_headless_ui::{anatomy, Anatomy};

/// `data-scope="avatar"` を固定した本モジュール独自パート（`group`/`badge`）
/// 用の anatomy（イシュー #2044）。headless-ui 側の `avatar::ANATOMY`
/// （`crates/headless-ui/src/avatar.rs`）とは別のインスタンスだが `scope`
/// 文字列は同一値であり、出力される `data-scope` 属性値は一致する
/// （[`crate::dialog::ANATOMY`] と同型）。
const ANATOMY: Anatomy = anatomy("avatar");

/// [`SlotRecipe::new`] に渡す slot 一覧。先頭 3 件（`root`/`image`/
/// `fallback`）は `crates/headless-ui/src/avatar.rs` の `ANATOMY.part(...)`
/// 呼び出しと同期させる契約（ずれると [`stylesheet`] が一部パーツの CSS を
/// 出力しない fail-closed 側の不具合として現れるため、変更時は両ファイルを
/// 合わせて確認する）。イシュー #2044 で pre-styled-only 2 パート
/// （`group`/`badge`。headless-ui の anatomy には存在せず、本モジュールだけ
/// が出力する）を末尾へ追加し、計 5 件になった（[`crate::dialog`] の
/// `footer`/`body` と同型）。
const SLOTS: &[&str] = &["root", "image", "fallback", "group", "badge"];

/// Avatar の外形（chakra-ui Avatar の `shape` variant を最小構成へ縮約）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarShape {
    /// 円形（既定）。
    #[default]
    Circle,
    /// 角丸四角形。
    Rounded,
    /// 直角四角形。
    Square,
}

impl VariantValue for AvatarShape {
    fn axis(self) -> &'static str {
        "shape"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Rounded => "rounded",
            Self::Square => "square",
        }
    }
}

/// Avatar の見た目 variant（[`crate::badge::BadgeVariant`]/
/// [`crate::kbd::KbdVariant`] と同名の 3 値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarVariant {
    /// 淡色背景（既定。灰色フラットな外観から乖離させない）。
    #[default]
    Subtle,
    /// 濃色背景 + コントラスト文字色。
    Solid,
    /// 背景なし + 枠線。
    Outline,
}

impl VariantValue for AvatarVariant {
    fn axis(self) -> &'static str {
        "variant"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Solid => "solid",
            Self::Outline => "outline",
        }
    }
}

/// `stacked` 修飾 variant（axis `"stack"` / value `"stacked"`）。イシュー
/// #2044 で追加。[`AvatarProps::stacked`] が `true` のときのみ [`root`] の
/// `selection` へ渡す非公開 enum で、呼び出し側の公開 API
/// （[`AvatarProps`]）には axis/value 文字列を露出しない
/// （`crate::button::ButtonIcon` と同型のパターン）。`default_variant` を
/// 登録しないため、`stacked: false`（既定）の class 出力・golden CSS は
/// 不変のまま保たれる（純追加原則）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AvatarStack {
    /// [`crate::avatar::group`] 内で重なり表示する root。
    Stacked,
}

impl VariantValue for AvatarStack {
    fn axis(self) -> &'static str {
        "stack"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Stacked => "stacked",
        }
    }
}

/// `with_badge` 修飾 variant（axis `"overlay"` / value `"badge"`）。イシュー
/// #2044 で追加。[`AvatarProps::with_badge`] が `true` のときのみ [`root`] の
/// `selection` へ渡す非公開 enum（[`AvatarStack`] と同型）。`default_variant`
/// を登録しないため、`with_badge: false`（既定）の class 出力・golden CSS は
/// 不変のまま保たれる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AvatarBadgeOverlay {
    /// [`crate::avatar::badge`] を子に持つ root（`overflow: visible` を要求）。
    Badge,
}

impl VariantValue for AvatarBadgeOverlay {
    fn axis(self) -> &'static str {
        "overlay"
    }

    fn value(self) -> &'static str {
        match self {
            Self::Badge => "badge",
        }
    }
}

/// [`badge`] の配置。既定は右下（`BottomEnd`）で、`TopEnd` を選ぶと状態
/// ドットが右上へ移る（Tailwind UI の「stacked top to bottom」等、badge が
/// 右上に来るレイアウトに対応するため）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarBadgePlacement {
    /// 右下（既定）。
    #[default]
    BottomEnd,
    /// 右上。
    TopEnd,
}

impl VariantValue for AvatarBadgePlacement {
    fn axis(self) -> &'static str {
        "placement"
    }

    fn value(self) -> &'static str {
        match self {
            Self::BottomEnd => "bottom-end",
            Self::TopEnd => "top-end",
        }
    }
}

/// [`group_with`] の重なり順。既定は DOM 順（`LastOnTop`、後ろの要素ほど
/// 手前）で、`FirstOnTop` を選ぶと先頭の [`root`] が最前面に来る
/// （shadcn/ui・chakra-ui v3 `AvatarGroup` の `stacking` prop 相当）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarGroupStacking {
    /// DOM 順のまま（既定）。
    #[default]
    LastOnTop,
    /// 先頭の子が最前面（固定の重なり順クラス [`AvatarStackOrder`] を
    /// 付与する。[`group_with`] 参照）。
    FirstOnTop,
}

impl VariantValue for AvatarGroupStacking {
    fn axis(self) -> &'static str {
        "stacking"
    }

    fn value(self) -> &'static str {
        match self {
            Self::LastOnTop => "last-on-top",
            Self::FirstOnTop => "first-on-top",
        }
    }
}

/// [`group_with`]（`FirstOnTop`）が子へ付与する重なり順クラスの variant 軸。
///
/// inline `style="z-index: ..."` は `style-src-attr` を許可しない厳格 CSP 環境で
/// 無効化され、後続 Avatar が常に前面に残ってしまうため使わない。本 variant 軸は
/// `1`（最後尾）〜[`MAX_STACK_ORDER`]（最前面側の上限）の固定位置ごとに
/// `z-index` を宣言した静的クラスとして [`stylesheet`] へ出力され、
/// [`with_stack_order_class`] がそれを子へ付与する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AvatarStackOrder(u8);

/// [`AvatarStackOrder`] が固定クラスとして持つ重なり順の上限（1 始まり）。
/// group 内の Avatar 枚数がこれを超える構成は稀であり、超えた分は
/// 装飾上のつぶれ（上位側が並んで最前面）として許容する実用上の妥協
/// （[`group_with`] rustdoc 参照）。
const MAX_STACK_ORDER: u8 = 12;

/// [`group_with`]（`FirstOnTop`）が「先頭ほど前面」を全件で保証できる子の
/// 上限件数（12）。
///
/// 重なり順は固定 `z-index` クラス（`pos1`〜`pos12`）で表すため、隣接する
/// 子の全組で前後関係を保つには子の数だけ異なる値が要る。この件数を超える
/// group では、先頭 `GROUP_FIRST_ON_TOP_MAX_CHILDREN - 1`（11）件だけが
/// 一意な降順値を得て、12 件目以降は `pos1` へ合流し DOM 順（後ろほど前面）
/// で描画される。13 件以上を並べる場合は、表示件数をこの値以下に絞って
/// 残りを「+N」表記にする等、呼び出し側で件数を制限すること。
pub const GROUP_FIRST_ON_TOP_MAX_CHILDREN: usize = MAX_STACK_ORDER as usize;

impl AvatarStackOrder {
    /// `position`（1 始まり、大きいほど前面）を `1..=MAX_STACK_ORDER` へ
    /// クランプして構築する。
    fn clamped(position: usize) -> Self {
        let bounded = position.clamp(1, MAX_STACK_ORDER as usize);
        Self(bounded as u8)
    }
}

impl VariantValue for AvatarStackOrder {
    fn axis(self) -> &'static str {
        "stack-order"
    }

    fn value(self) -> &'static str {
        z_index_literal(self.0).1
    }
}

/// `position`（`1..=MAX_STACK_ORDER` に収まっている前提）に対応する
/// `(z-index の 10 進表記, variant 値名)` を返す。両方とも `decl`/
/// [`VariantValue::value`] が要求する `&'static str` のみで構築する
/// （`crates/pre-styled-ui/src/css.rs` の「動的文字列を受け付けない」
/// 不変条件に合わせ、`format!`/`to_string` によるリーク回避の決定的な
/// 列挙表）。範囲外の値は `1`/`"pos1"` へフォールバックする（fail-closed）。
const fn z_index_literal(position: u8) -> (&'static str, &'static str) {
    match position {
        1 => ("1", "pos1"),
        2 => ("2", "pos2"),
        3 => ("3", "pos3"),
        4 => ("4", "pos4"),
        5 => ("5", "pos5"),
        6 => ("6", "pos6"),
        7 => ("7", "pos7"),
        8 => ("8", "pos8"),
        9 => ("9", "pos9"),
        10 => ("10", "pos10"),
        11 => ("11", "pos11"),
        12 => ("12", "pos12"),
        _ => ("1", "pos1"),
    }
}

/// [`group_with`] の設定。
#[derive(Debug, Clone, Copy, Default)]
pub struct AvatarGroupProps {
    /// 重なり順（既定 `LastOnTop`）。
    pub stacking: AvatarGroupStacking,
}

/// [`root`] の設定（`size`/`shape`/`variant`/`palette` の 4 軸と、
/// `stacked`/`with_badge`。[`crate::kbd::KbdProps`] と同型）。`stacked`/
/// `with_badge` は既定 `false` で、`AvatarProps::default()` の `class` 属性・
/// golden CSS は変わらない。
#[derive(Debug, Clone, Copy)]
pub struct AvatarProps {
    /// サイズ variant（既定 `Md`）。56px 超は 5 段方針の範囲外のため、[`root`] の
    /// `attrs` の `style`（`width`/`height`/`font-size`）で上書きする。`style-src-attr`
    /// を許可しない厳格 CSP では利用者側のスタイルシートで外側から上書きすること。
    pub size: Size,
    /// 外形（既定 `Circle`）。
    pub shape: AvatarShape,
    /// 見た目 variant（既定 `Subtle`）。
    pub variant: AvatarVariant,
    /// colorPalette 軸（既定 `Neutral`。chakra Avatar の既定 colorPalette
    /// `gray` に合わせる）。
    pub palette: ColorPalette,
    /// [`group`] 内で重なり表示するか（既定 `false`、イシュー #2044）。
    /// `true` のとき負のマージンと `box-shadow` によるリングを付与する。
    pub stacked: bool,
    /// [`badge`] を子に持つか（既定 `false`、イシュー #2044）。`true` のとき
    /// のみ `overflow: visible` を解除し、右下に絶対配置された badge が
    /// 円のクリップで欠けないようにする。
    pub with_badge: bool,
}

impl Default for AvatarProps {
    fn default() -> Self {
        AvatarProps {
            size: Size::Md,
            shape: AvatarShape::Circle,
            variant: AvatarVariant::Subtle,
            palette: ColorPalette::Neutral,
            stacked: false,
            with_badge: false,
        }
    }
}

/// [`badge`] の設定（イシュー #2044、[`crate::kbd::KbdProps`] と同型）。
#[derive(Debug, Clone, Copy)]
pub struct AvatarBadgeProps {
    /// サイズ（既定 `Md` = 12px。shadcn の 8/10/12px を Xs/Sm/Md へ写像し、
    /// Lg/Xl は既存 space スケール段へ外挿する）。
    pub size: Size,
    /// colorPalette 軸（既定 `Accent`。shadcn `bg-primary` に合わせる）。
    pub palette: ColorPalette,
    /// 配置（既定 `BottomEnd`）。
    pub placement: AvatarBadgePlacement,
}

impl Default for AvatarBadgeProps {
    fn default() -> Self {
        AvatarBadgeProps {
            size: Size::Md,
            palette: ColorPalette::Accent,
            placement: AvatarBadgePlacement::BottomEnd,
        }
    }
}

/// この styled Avatar の既定 CSS を組み立てる（内部ヘルパ、[`stylesheet`]
/// のみが呼ぶ）。
fn recipe() -> SlotRecipe {
    let mut recipe = SlotRecipe::new("avatar", SLOTS)
        .base(
            "root",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("justify-content", "center"),
                decl("position", "relative"),
                decl("box-sizing", "border-box"),
                decl("overflow", "hidden"),
                decl("flex-shrink", "0"),
                decl("user-select", "none"),
            ],
        )
        .base(
            "image",
            vec![
                decl("width", "100%"),
                decl("height", "100%"),
                decl("object-fit", "cover"),
                decl("border-radius", "inherit"),
            ],
        )
        .base(
            "fallback",
            vec![
                decl("font-weight", "var(--fandhe-font-font-weight-medium)"),
                decl("line-height", "1"),
                decl("text-transform", "uppercase"),
            ],
        )
        // headless 層の `hidden` 存在属性（UA 既定 `[hidden] { display: none }`）
        // による JS なし SSR の表示制御を、`data-state="hidden"` 一致時の
        // 明示的な `display: none` で多層防御する（本モジュール冒頭の rustdoc
        // 「`image`/`fallback` の base 規則が `display` を宣言しない理由」参照）。
        .state(
            "image",
            StateCondition::AttrEq("data-state", "hidden"),
            vec![decl("display", "none")],
        )
        .state(
            "fallback",
            StateCondition::AttrEq("data-state", "hidden"),
            vec![decl("display", "none")],
        )
        // イシュー #1554: chakra `xs/sm/md/lg/xl`（24/32/40/48/56px）と Radix
        // Themes `size="1"`〜`"4"`（24/32/40/48px）が一致する段へ是正
        // （旧 #1681 の機械的外挿は Md = 48px で両参照サイトより 1 段大きかった）。
        // font-size は「1 段下のトークン」（chakra 実測のイニシャル/円比 ≒ 35%）。
        .variant(
            Size::Xs,
            "root",
            vec![
                decl("width", "1.5rem"),
                decl("height", "1.5rem"),
                decl("font-size", "var(--fandhe-font-font-size-xs)"),
            ],
        )
        .variant(
            Size::Sm,
            "root",
            vec![
                decl("width", "2rem"),
                decl("height", "2rem"),
                decl("font-size", "var(--fandhe-font-font-size-xs)"),
            ],
        )
        .variant(
            Size::Md,
            "root",
            vec![
                decl("width", "2.5rem"),
                decl("height", "2.5rem"),
                decl("font-size", "var(--fandhe-font-font-size-sm)"),
            ],
        )
        .variant(
            Size::Lg,
            "root",
            vec![
                decl("width", "3rem"),
                decl("height", "3rem"),
                decl("font-size", "var(--fandhe-font-font-size-md)"),
            ],
        )
        .variant(
            Size::Xl,
            "root",
            vec![
                decl("width", "3.5rem"),
                decl("height", "3.5rem"),
                decl("font-size", "var(--fandhe-font-font-size-lg)"),
            ],
        )
        .default_variant(Size::Md)
        .variant(
            AvatarShape::Circle,
            "root",
            vec![decl("border-radius", "var(--fandhe-radius-full)")],
        )
        .variant(
            AvatarShape::Rounded,
            "root",
            vec![decl("border-radius", "var(--fandhe-radius-lg)")],
        )
        .variant(
            AvatarShape::Square,
            "root",
            vec![decl("border-radius", "0")],
        )
        .default_variant(AvatarShape::Circle)
        // イシュー #1554: variant/palette 軸を新設。Subtle は Neutral の
        // `-subtle`（#f7f7f7 相当、白背景との区別がつかない）ではなく
        // `-muted` を使う（chakra のスクショが示す灰色円と一致させるため）。
        .variant(
            AvatarVariant::Subtle,
            "root",
            vec![
                decl("background", "var(--fandhe-palette-muted)"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
            ],
        )
        .variant(
            AvatarVariant::Solid,
            "root",
            vec![
                decl("background", "var(--fandhe-palette)"),
                decl("color", "var(--fandhe-palette-fg)"),
            ],
        )
        .variant(
            AvatarVariant::Outline,
            "root",
            vec![
                decl("background", "var(--fandhe-color-bg)"),
                decl("color", "var(--fandhe-palette-fg-subtle)"),
                decl("border", "1px solid var(--fandhe-palette-muted)"),
            ],
        )
        .default_variant(AvatarVariant::Subtle)
        .default_variant(ColorPalette::Neutral);

    for palette in [
        ColorPalette::Accent,
        ColorPalette::Info,
        ColorPalette::Success,
        ColorPalette::Warning,
        ColorPalette::Danger,
        ColorPalette::Neutral,
    ] {
        recipe = recipe.variant(palette, "root", palette_scale_declarations(palette));
    }

    // group/badge の補完。既存登録の後ろに追加するのみで、上記の
    // base/variant/default_variant は変更しない
    // （`AvatarProps::default()` の `class` 属性は不変のまま）。
    recipe = recipe
        // `group`: shadcn `-space-x-2` 相当の重なり間隔。先頭子の負マージン
        // （下記 `AvatarStack::Stacked`）は本 `padding-left` が打ち消す。
        .base(
            "group",
            vec![
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("padding-left", "var(--fandhe-space-2)"),
            ],
        )
        // `stacked`（[`AvatarStack::Stacked`]）: group 内で重なり表示する
        // root。`box-shadow` は自要素の描画のためリングは root の
        // `overflow: hidden`（既定）にクリップされない。
        .variant(
            AvatarStack::Stacked,
            "root",
            vec![
                decl("margin-left", "calc(-1 * var(--fandhe-space-2))"),
                decl("box-shadow", "0 0 0 2px var(--fandhe-color-bg)"),
            ],
        )
        // `with_badge`（[`AvatarBadgeOverlay::Badge`]）: badge を子に持つ
        // root のみ `overflow: hidden`（既定）を解除する。`isolation:
        // isolate` は badge の `z-index: 1`（下記 `badge` base）による
        // 重ね順をこの root 配下に閉じ込めるための stacking context
        // 生成である。root は既定で `position: relative` のみを持ち
        // `z-index` を持たないため stacking context を作らず、
        // `AvatarStack::Group` 内で `stacked` と `with_badge` を併用すると
        // 先行 Avatar の badge が後続 Avatar の画像より手前に描画され、
        // 所属する Avatar の重なり順から逸脱する。
        .variant(
            AvatarBadgeOverlay::Badge,
            "root",
            vec![decl("overflow", "visible"), decl("isolation", "isolate")],
        )
        // `badge` base: 右下の絶対配置ドット。`color`/`background` は
        // [`AvatarBadgeProps::palette`] の palette variant（下記）が
        // `--fandhe-palette`/`--fandhe-palette-fg` を供給する前提。
        .base(
            "badge",
            vec![
                decl("position", "absolute"),
                decl("right", "0"),
                decl("bottom", "0"),
                // root からの局所的な重ね順（`--fandhe-z-index-*` の
                // ページ全体スケールは持たない小さな整数値。
                // `color_picker.rs`/`segment_group.rs` 等の局所 z-index と
                // 同じ慣例）。
                decl("z-index", "1"),
                decl("display", "inline-flex"),
                decl("align-items", "center"),
                decl("justify-content", "center"),
                decl("border-radius", "var(--fandhe-radius-full)"),
                decl("background", "var(--fandhe-palette)"),
                decl("color", "var(--fandhe-palette-fg)"),
                decl("box-shadow", "0 0 0 2px var(--fandhe-color-bg)"),
                decl("user-select", "none"),
            ],
        )
        // badge size 5 段（shadcn 8/10/12px を Xs/Sm/Md へ写像、Lg/Xl は
        // 既存 space スケール段へ外挿。`--fandhe-space-3-5` が存在しない
        // ための判断）。root の `size` 軸と
        // 同じ (axis, value) を別 slot（`badge`）へ再登録するだけであり、
        // `default_variant(Size::Md)`（root 用、既存登録済み）はそのまま
        // badge にも適用される。
        .variant(
            Size::Xs,
            "badge",
            vec![
                decl("width", "var(--fandhe-space-2)"),
                decl("height", "var(--fandhe-space-2)"),
            ],
        )
        .variant(
            Size::Sm,
            "badge",
            vec![
                decl("width", "var(--fandhe-space-2-5)"),
                decl("height", "var(--fandhe-space-2-5)"),
            ],
        )
        .variant(
            Size::Md,
            "badge",
            vec![
                decl("width", "var(--fandhe-space-3)"),
                decl("height", "var(--fandhe-space-3)"),
            ],
        )
        .variant(
            Size::Lg,
            "badge",
            vec![
                decl("width", "var(--fandhe-space-4)"),
                decl("height", "var(--fandhe-space-4)"),
            ],
        )
        .variant(
            Size::Xl,
            "badge",
            vec![
                decl("width", "var(--fandhe-space-5)"),
                decl("height", "var(--fandhe-space-5)"),
            ],
        );

    for palette in [
        ColorPalette::Accent,
        ColorPalette::Info,
        ColorPalette::Success,
        ColorPalette::Warning,
        ColorPalette::Danger,
        ColorPalette::Neutral,
    ] {
        // badge は root の子要素のため root の `--fandhe-palette*` custom
        // property が継承される（既定 Neutral のまま灰色ドットになる）のを
        // 避けるため、badge slot 自身にも palette variant を登録する。
        recipe = recipe.variant(palette, "badge", palette_scale_declarations(palette));
    }

    // badge 配置・group 重なり順（純追加。上記の badge
    // palette 登録より後に置くことで golden CSS 内の挿入位置を
    // 「badge ... color-palette-neutral」ブロックの直後・
    // 「image [data-state="hidden"]」ブロックの直前に固定する）。
    recipe = recipe
        // badge 配置（`default_variant` は登録しない。登録すると root の
        // `variant_classes` が `fd-avatar--placement-bottom-end` を補完し、
        // 既定の root class 出力〔golden 前提〕が変わってしまう）。
        .variant(
            AvatarBadgePlacement::TopEnd,
            "badge",
            vec![decl("top", "0"), decl("bottom", "auto")],
        )
        // group 重なり順（`default_variant` を登録しない理由は上記と同じ）。
        // `isolation: isolate` は [`group_with`] が `FirstOnTop` のときに
        // 付与する子の重なり順クラス（[`AvatarStackOrder`]）の `z-index` を
        // この group 配下の stacking context に閉じ込める（ページ側の固定
        // ヘッダー等と干渉させないため）。
        .variant(
            AvatarGroupStacking::FirstOnTop,
            "group",
            vec![decl("isolation", "isolate")],
        );

    // `FirstOnTop` の重なり順を固定クラスで表現する。inline
    // `style="z-index: ..."` は `style-src-attr` を許可しない
    // 厳格 CSP 環境で無効化され、後続 Avatar が常に前面に残って
    // しまうため使わない。[`AvatarStackOrder`]
    // （`1..=MAX_STACK_ORDER` の固定 1-indexed 位置）ごとに `z-index` を
    // 固定した静的クラスを登録し、[`with_stack_order_class`] がそれを
    // 子の既存 `class` 属性へ追記する。
    for position in 1..=MAX_STACK_ORDER {
        recipe = recipe.variant(
            AvatarStackOrder::clamped(position as usize),
            "root",
            vec![decl("z-index", z_index_literal(position).0)],
        );
    }
    recipe
}

/// この styled Avatar が生成する静的 CSS 全量を返す（決定的。
/// [`crate::tooltip::stylesheet`] と同じ契約）。
#[must_use]
pub fn stylesheet() -> String {
    recipe().css()
}

/// styled root パーツを組み立てる。`size`/`shape`/`variant`/`palette` に
/// 応じたクラスを付与する唯一のパーツ（`drop_class_attr` により呼び出し側
/// の `class` は除去してから合成する）。実体は
/// [`fandhe_frontend_headless_ui::avatar::root`] へ委譲する。
///
/// イシュー #2044: `props.stacked`/`props.with_badge` が `true` のときのみ
/// `selection` へ `("stack", "stacked")`/`("overlay", "badge")` を追加する
/// （`crate::button::assemble` の `icon_only` 条件付き push と同型）。両方
/// `false`（既定）のときは選択列・`class` 出力が変更前と完全に一致する。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::avatar::{root, AvatarProps};
///
/// let node = root(&AvatarProps::default(), vec![], vec![]);
/// assert!(render(&node).contains(r#"data-scope="avatar" data-part="root""#));
/// ```
#[must_use]
pub fn root<'a>(props: &AvatarProps, attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    let recipe = recipe();
    let mut selection: Vec<(&str, &str)> = vec![
        ("size", props.size.value()),
        ("shape", props.shape.value()),
        ("variant", props.variant.value()),
        ("color-palette", props.palette.value()),
    ];
    if props.stacked {
        selection.push((AvatarStack::Stacked.axis(), AvatarStack::Stacked.value()));
    }
    if props.with_badge {
        selection.push((
            AvatarBadgeOverlay::Badge.axis(),
            AvatarBadgeOverlay::Badge.value(),
        ));
    }
    let class = recipe.variant_classes(&selection);
    let mut merged: Vec<(&str, &str)> = vec![("class", class.as_str())];
    merged.extend(drop_class_attr(attrs));
    fandhe_frontend_headless_ui::avatar::root(merged, children)
}

/// pre-styled-only `group` パート（`<div>`）を組み立てる。
/// 複数の [`root`]（`stacked: true`）を重ねて表示するためのレイアウト専用
/// パートであり、headless-ui の anatomy には存在しない。アプリケーション
/// ロジック（選択・展開などのイベント配線）は持たない。
///
/// [`fandhe_frontend_headless_ui::anatomy::Anatomy::part`] を直接呼び出す
/// （[`crate::dialog::footer`] と同型）ため、呼び出し側 `attrs` に含まれる
/// `data-scope`/`data-part` の偽装は headless 層が fail-closed に除去する。
///
/// `+N` の残数表示は独立パートを新設せず、`root(Subtle/Neutral, stacked:
/// true)` + [`fallback`]（例: `"+3"`）の組み合わせで表現する。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::avatar;
///
/// let node = avatar::group(vec![], vec![]);
/// assert!(render(&node).contains(r#"data-scope="avatar" data-part="group""#));
/// ```
#[must_use]
pub fn group<'a>(attrs: Vec<(&'a str, &'a str)>, children: Vec<Node>) -> Node {
    ANATOMY.part("group", "div", attrs, children)
}

/// pre-styled-only `group` パートの拡張版。`props.stacking` が `FirstOnTop` のときだけ重なり順を制御し、
/// `LastOnTop`（既定、DOM 順）は [`group`] へそのまま委譲して出力を完全に一致させる。
///
/// `FirstOnTop` のとき:
/// - `group` 自身に `fd-avatar--stacking-first-on-top`（`isolation: isolate` で子の `z-index` を
///   この group 配下へ閉じ込める）を付与する。呼び出し側 `class` は [`drop_class_attr`] で一旦除去し、
///   `"<呼び出し側 class> fd-avatar--stacking-first-on-top"` として連結し直す（[`group`] と対称）。
/// - [`root`] の出力（`data-scope="avatar"` かつ `data-part="root"`）の子へ、先頭ほど大きい重なり順クラス
///   （[`AvatarStackOrder`]）を付与する。`n` を root の数、`effective_front = min(n, MAX_STACK_ORDER)`、
///   0 始まりの位置を `i` として、`i < effective_front` は `effective_front - i`（降順・一意）、
///   `i >= effective_front` は固定値 `1`。それ以外の子（`Node::Text` 等）は CSS 規則が効かないためそのまま出力する。
///
/// 一意な重なり順が保証されるのは `n <= MAX_STACK_ORDER`（12 件以下、[`GROUP_FIRST_ON_TOP_MAX_CHILDREN`]）に限る。
/// 超えると先頭 11 件だけが `pos12`..`pos2` を得て、12 件目以降は `pos1` に合流し DOM 順（後ろほど前面）になる
/// （固定クラスでは子の数だけ異なる `z-index` を表せないため）。inline `style="z-index: ..."`（厳格 CSP の
/// `style-src-attr` で無効）・`:nth-child(n)`（[`crate::recipe::SlotRecipe`] は子孫セレクタを生成できない）・
/// `row-reverse` + DOM 逆順（読み上げ順が崩れる、WCAG 1.3.2）は採らない。13 件以上の末尾側の順序が未規定なのは既知の限界（#3563）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarGroupProps, AvatarGroupStacking, AvatarProps};
///
/// let props = AvatarGroupProps {
///     stacking: AvatarGroupStacking::FirstOnTop,
/// };
/// let node = avatar::group_with(
///     &props,
///     vec![],
///     vec![
///         avatar::root(&AvatarProps { stacked: true, ..AvatarProps::default() }, vec![], vec![]),
///         avatar::root(&AvatarProps { stacked: true, ..AvatarProps::default() }, vec![], vec![]),
///     ],
/// );
/// let html = render(&node);
/// assert!(html.contains("fd-avatar--stacking-first-on-top"));
/// assert!(html.contains("fd-avatar--stack-order-pos2"));
/// assert!(html.contains("fd-avatar--stack-order-pos1"));
/// ```
#[must_use]
pub fn group_with<'a>(
    props: &AvatarGroupProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    if props.stacking != AvatarGroupStacking::FirstOnTop {
        return group(attrs, children);
    }
    let recipe = recipe();
    let stacking_class = recipe.variant_class(AvatarGroupStacking::FirstOnTop);
    // 呼び出し側 `class`（レイアウト・装飾用、例: グリッド配置クラス）を
    // `group`/`group_with(LastOnTop)` と対称に保持する。`drop_class_attr` は
    // 重複 `class` 属性を防ぐための除去のみを担い、値の破棄はしない。
    let caller_class = attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("class"))
        .map(|(_, v)| *v)
        .filter(|v| !v.is_empty());
    let combined_class = match caller_class {
        Some(existing) => format!("{existing} {stacking_class}"),
        None => stacking_class.clone(),
    };
    let mut merged: Vec<(&str, &str)> = vec![("class", combined_class.as_str())];
    merged.extend(drop_class_attr(attrs));
    // 採番対象は重なり順クラスの CSS 規則（`[data-scope="avatar"][data-part="root"]`）
    // が実際に効く avatar root 要素だけに限る。`Node::Text` や通常の `div`
    // まで `n`/`i` に数えると、後続の root が採番を食われて同じ `pos1` へ
    // 合流し「先頭ほど前面」が崩れる。
    let n = children.iter().filter(|c| is_avatar_root(c)).count();
    // `n` が `MAX_STACK_ORDER` を超える構成では、単純な `n - i` だと先頭側
    // （`i` が小さい＝最前面であるべき複数の子）が揃って `pos{MAX_STACK_ORDER}`
    // へクランプされ、先頭が最前面という契約が崩れる。先頭 `MAX_STACK_ORDER` 件（`i < effective_front`）には
    // `effective_front - i` で `MAX_STACK_ORDER..=1` の値を割り当てる。
    // `n <= MAX_STACK_ORDER` のときは `effective_front == n` となり、
    // 従来どおり `n - i` と同じ値になる（golden 出力・既存呼び出しは不変）。
    // `n > MAX_STACK_ORDER` のとき、`z-index` の固定値は `1..=MAX_STACK_ORDER`
    // の `MAX_STACK_ORDER` 通りしかないため、先頭側の最後の 1 件
    // （`i == effective_front - 1`、`position == 1`）は末尾側（`i >=
    // effective_front`、同じく `position == 1`）と同一値へ必然的に合流する
    // （[`group_with`] rustdoc 参照。一意な重なり順が
    // 保証されるのは実質 `MAX_STACK_ORDER - 1` 件までであり、本処理系に
    // 「先頭 `MAX_STACK_ORDER` 件が一意」という誤った前提を持ち込まない）。
    let effective_front = n.min(MAX_STACK_ORDER as usize);
    let mut i = 0;
    let children: Vec<Node> = children
        .into_iter()
        .map(|child| {
            if !is_avatar_root(&child) {
                return child;
            }
            let position = if i < effective_front {
                effective_front - i
            } else {
                1
            };
            i += 1;
            with_stack_order_class(&recipe, child, position)
        })
        .collect();
    ANATOMY.part("group", "div", merged, children)
}

/// `node` が [`root`] の出力（`data-scope="avatar"` かつ `data-part="root"`
/// を持つ要素）かを判定する。[`group_with`] の重なり順クラスの CSS 規則は
/// この組の属性セレクタにしか一致しないため、採番・付与の対象をこれに揃える。
fn is_avatar_root(node: &Node) -> bool {
    let Node::Element { attrs, .. } = node else {
        return false;
    };
    let has = |name: &str, value: &str| {
        attrs
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case(name) && v == value)
    };
    has("data-scope", "avatar") && has("data-part", "root")
}

/// `node` が [`Node::Element`] の場合、`recipe` が持つ [`AvatarStackOrder`]
/// 固定クラスを既存 `class` 属性へ追記する（`class` 属性がなければ新設）。
/// CSP の `style-src-attr` 制限を受ける inline `style="z-index: ..."`
/// ではなく、[`stylesheet`] が静的に持つクラスのみで重なり順を表現する。
/// [`Node::Element`] 以外（`Node::Text` 等）はそのまま返す。
///
/// `position` は `usize` から [`AvatarStackOrder::clamped`] で決定的に
/// 作った固定クラス名のみであり、呼び出し側からの任意文字列は混入しない。
///
/// 既存 `class` 属性の検出は（`crate::class_attr::drop_class_attr` と同様）
/// 大文字小文字を無視する。`"Class"`/`"CLASS"` 等の呼び出し側属性を見落とすと
/// 別の `class` 属性として二重挿入され、HTML として不正になる。
fn with_stack_order_class(recipe: &SlotRecipe, node: Node, position: usize) -> Node {
    let Node::Element {
        tag,
        mut attrs,
        children,
    } = node
    else {
        return node;
    };
    let class = recipe.variant_class(AvatarStackOrder::clamped(position));
    if class.is_empty() {
        return Node::Element {
            tag,
            attrs,
            children,
        };
    }
    if let Some((_, existing)) = attrs
        .iter_mut()
        .find(|(k, _)| k.eq_ignore_ascii_case("class"))
    {
        existing.push(' ');
        existing.push_str(&class);
    } else {
        attrs.push(("class".to_string(), class));
    }
    Node::Element {
        tag,
        attrs,
        children,
    }
}

/// pre-styled-only `badge` パート（`<span>`）を組み立てる。
/// [`root`]（`with_badge: true`）の右下に絶対配置される状態ドット
/// （shadcn `AvatarBadge` 相当）で、headless-ui の anatomy には存在しない。
/// `size`/`palette` に応じたクラスを付与する（`drop_class_attr` により
/// 呼び出し側の `class` は除去してから合成する）。
///
/// クラス組み立てには [`SlotRecipe::variant_classes`] を使わない
/// （`default_variant` を持つ `shape`/`variant`/`color-palette` 軸まで既定値
/// 補完されてしまい `fd-avatar--shape-circle`/`fd-avatar--variant-subtle`
/// が誤って付与されるため）。[`SlotRecipe::variant_class`] を `size`/
/// `palette` の 2 回だけ呼んで連結し、`class` をこの 2 クラスのみに限定
/// する。`placement` が既定 `BottomEnd` でないときだけ 3 つ目のクラスを足す。
///
/// 子要素（アイコン等）は任意。badge 自体は装飾であるため、アクセシブル
/// ネームが必要な場合は呼び出し側が [`root`] の `aria-label` 等で供給する
/// こと（headless 層に用意された `role`/`aria-*` の自動付与はない）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::render;
/// use fandhe_frontend_pre_styled_ui::avatar::{self, AvatarBadgeProps, AvatarBadgePlacement};
///
/// let node = avatar::badge(&AvatarBadgeProps::default(), vec![], vec![]);
/// assert!(render(&node).contains(r#"data-scope="avatar" data-part="badge""#));
///
/// // top-end へ配置を変える（stacked top to bottom の group と組み合わせる想定）。
/// let top_end = avatar::badge(
///     &AvatarBadgeProps {
///         placement: AvatarBadgePlacement::TopEnd,
///         ..AvatarBadgeProps::default()
///     },
///     vec![],
///     vec![],
/// );
/// assert!(render(&top_end).contains("fd-avatar--placement-top-end"));
/// ```
#[must_use]
pub fn badge<'a>(
    props: &AvatarBadgeProps,
    attrs: Vec<(&'a str, &'a str)>,
    children: Vec<Node>,
) -> Node {
    let recipe = recipe();
    let size_class = recipe.variant_class(props.size);
    let palette_class = recipe.variant_class(props.palette);
    let mut class = format!("{size_class} {palette_class}");
    if props.placement != AvatarBadgePlacement::BottomEnd {
        class.push(' ');
        class.push_str(&recipe.variant_class(props.placement));
    }
    let mut merged: Vec<(&str, &str)> = vec![("class", class.as_str())];
    merged.extend(drop_class_attr(attrs));
    ANATOMY.part("badge", "span", merged, children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fandhe_frontend_core::{el, render, text};
    use fandhe_frontend_interactive::{dispatch, render_for_hydration, Hydrate};

    // --- anatomy ---

    #[test]
    fn root_outputs_scope_and_part() {
        let html = render(&root(&AvatarProps::default(), vec![], vec![]));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="root""#));
    }

    #[test]
    fn caller_data_scope_and_part_spoofing_is_dropped() {
        // headless anatomy の fail-closed 偽装除去（`Anatomy::part`）を
        // styled root 経由でも継承していることの回帰。
        let html = render(&root(
            &AvatarProps::default(),
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="root""#));
        assert!(!html.contains("attacker"));
    }

    // --- data-state 連動 ---

    #[test]
    fn stylesheet_links_hidden_state_to_display_none_for_image_and_fallback() {
        let css = stylesheet();
        assert!(css.contains(
            r#"[data-scope="avatar"][data-part="image"][data-state="hidden"] {
  display: none;
}
"#
        ));
        assert!(css.contains(
            r#"[data-scope="avatar"][data-part="fallback"][data-state="hidden"] {
  display: none;
}
"#
        ));
    }

    #[test]
    fn image_and_fallback_base_rules_do_not_declare_display() {
        // `[hidden]`（詳細度 (0,1,0)）に対し `[data-scope][data-part]`
        // （詳細度 (0,2,0)）が勝ってしまう回帰を防ぐ（本モジュール冒頭の rustdoc
        // 「`image`/`fallback` の base 規則が `display` を宣言しない理由」）。
        let css = stylesheet();
        let image_base_start = css
            .find(r#"[data-scope="avatar"][data-part="image"] {"#)
            .expect("image base rule must exist");
        let image_base_end = css[image_base_start..]
            .find('}')
            .map(|i| image_base_start + i)
            .unwrap();
        assert!(!css[image_base_start..image_base_end].contains("display"));

        let fallback_base_start = css
            .find(r#"[data-scope="avatar"][data-part="fallback"] {"#)
            .expect("fallback base rule must exist");
        let fallback_base_end = css[fallback_base_start..]
            .find('}')
            .map(|i| fallback_base_start + i)
            .unwrap();
        assert!(!css[fallback_base_start..fallback_base_end].contains("display"));
    }

    #[test]
    fn ssr_and_hydration_round_trip_via_headless_avatar_state_machine() {
        // `Avatar` は本モジュールから再エクスポートしない（本モジュール冒頭の
        // rustdoc「`Avatar` 型を再エクスポートしない理由」参照）ため、
        // headless-ui から直接 import して state machine 契約のみ検証する。
        use fandhe_frontend_headless_ui::avatar::Avatar;

        let mut a = Avatar::default();
        assert_eq!(a.status(), ImageStatus::Loading);

        let ssr_html = render(&a.fallback(vec![], vec![text("NM")]));
        assert!(ssr_html.contains(r#"data-state="visible""#));

        assert!(dispatch(&mut a, "loaded", ""));
        let hydrate_html = render(&render_for_hydration(&a));
        assert!(hydrate_html.contains(r#"data-hydrate-status="loaded""#));

        let restored = Avatar::from_hydration_attrs(&a.hydration_attrs()).unwrap();
        assert_eq!(restored.status(), ImageStatus::Loaded);
    }

    // --- variant クラス ---

    #[test]
    fn default_variant_is_md_circle_subtle_neutral() {
        let html = render(&root(&AvatarProps::default(), vec![], vec![]));
        assert!(html.contains("fd-avatar--size-md"));
        assert!(html.contains("fd-avatar--shape-circle"));
        assert!(html.contains("fd-avatar--variant-subtle"));
        assert!(html.contains("fd-avatar--color-palette-neutral"));
    }

    #[test]
    fn size_enumeration_maps_to_expected_classes() {
        for (size, class) in [
            (Size::Xs, "fd-avatar--size-xs"),
            (Size::Sm, "fd-avatar--size-sm"),
            (Size::Md, "fd-avatar--size-md"),
            (Size::Lg, "fd-avatar--size-lg"),
            (Size::Xl, "fd-avatar--size-xl"),
        ] {
            let props = AvatarProps {
                size,
                ..AvatarProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(html.contains(class), "size={size:?} -> {html}");
        }
    }

    #[test]
    fn shape_enumeration_maps_to_expected_classes() {
        for (shape, class) in [
            (AvatarShape::Circle, "fd-avatar--shape-circle"),
            (AvatarShape::Rounded, "fd-avatar--shape-rounded"),
            (AvatarShape::Square, "fd-avatar--shape-square"),
        ] {
            let props = AvatarProps {
                shape,
                ..AvatarProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(html.contains(class), "shape={shape:?} -> {html}");
        }
    }

    #[test]
    fn variant_enumeration_maps_to_expected_classes() {
        for (variant, class) in [
            (AvatarVariant::Subtle, "fd-avatar--variant-subtle"),
            (AvatarVariant::Solid, "fd-avatar--variant-solid"),
            (AvatarVariant::Outline, "fd-avatar--variant-outline"),
        ] {
            let props = AvatarProps {
                variant,
                ..AvatarProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(html.contains(class), "variant={variant:?} -> {html}");
        }
    }

    #[test]
    fn palette_enumeration_maps_to_expected_classes() {
        for (palette, class) in [
            (ColorPalette::Accent, "fd-avatar--color-palette-accent"),
            (ColorPalette::Info, "fd-avatar--color-palette-info"),
            (ColorPalette::Success, "fd-avatar--color-palette-success"),
            (ColorPalette::Warning, "fd-avatar--color-palette-warning"),
            (ColorPalette::Danger, "fd-avatar--color-palette-danger"),
            (ColorPalette::Neutral, "fd-avatar--color-palette-neutral"),
        ] {
            let props = AvatarProps {
                palette,
                ..AvatarProps::default()
            };
            let html = render(&root(&props, vec![], vec![]));
            assert!(html.contains(class), "palette={palette:?} -> {html}");
        }
    }

    #[test]
    fn class_attr_is_single_and_caller_class_is_dropped() {
        let html = render(&root(
            &AvatarProps::default(),
            vec![("class", "attacker-controlled")],
            vec![],
        ));
        assert_eq!(html.matches("class=\"").count(), 1);
        assert!(!html.contains("attacker-controlled"));
    }

    #[test]
    fn stylesheet_is_deterministic_and_contains_variant_selectors_and_radius_token() {
        let a = stylesheet();
        let b = stylesheet();
        assert_eq!(a, b);
        assert!(a.contains("--size-"));
        assert!(a.contains("--shape-"));
        assert!(a.contains("--variant-"));
        assert!(a.contains("--color-palette-"));
        assert!(a.contains("var(--fandhe-radius-full)"));
    }

    #[test]
    fn stylesheet_contains_no_raw_color_literals() {
        // イシュー #1554: 配色はすべて `--fandhe-*` トークン参照経由とし、
        // 生の色リテラル（hex 等）を埋め込まない不変条件。
        let css = stylesheet();
        assert!(!css.contains('#'));
    }

    // --- エスケープ回帰 ---

    #[test]
    fn root_attrs_attribute_breakout_payload_is_escaped() {
        let html = render(&root(
            &AvatarProps::default(),
            vec![("data-x", "\" onmouseover=\"alert(1)")],
            vec![],
        ));
        assert!(!html.contains("onmouseover=\"alert(1)\""));
        assert!(html.contains("&quot;"));
    }

    #[test]
    fn fallback_children_script_payload_is_escaped() {
        let html = render(&fallback(
            ImageStatus::Loading,
            vec![],
            vec![text("<script>alert(1)</script>")],
        ));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn stylesheet_never_contains_style_breakout_sequences() {
        let css = stylesheet();
        assert!(!css.contains("</style"));
        assert!(!css.contains('<'));
    }

    // --- イシュー #2044: group / badge ---

    #[test]
    fn group_outputs_scope_and_part() {
        let html = render(&group(vec![], vec![]));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="group""#));
    }

    #[test]
    fn group_drops_caller_supplied_scope_and_part_spoofing() {
        let html = render(&group(
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="group""#));
        assert!(!html.contains("attacker"));
    }

    #[test]
    fn badge_outputs_scope_and_part() {
        let html = render(&badge(&AvatarBadgeProps::default(), vec![], vec![]));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="badge""#));
    }

    #[test]
    fn badge_drops_caller_supplied_scope_and_part_spoofing() {
        let html = render(&badge(
            &AvatarBadgeProps::default(),
            vec![("data-scope", "attacker"), ("data-part", "attacker")],
            vec![],
        ));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="badge""#));
        assert!(!html.contains("attacker"));
    }

    #[test]
    fn default_avatar_props_class_is_unchanged_by_new_fields() {
        // イシュー #2044 の `stacked`/`with_badge` フィールド追加が既存の
        // `class` 出力（golden CSS 前提）を壊さないことの回帰。
        let html = render(&root(&AvatarProps::default(), vec![], vec![]));
        let class_start = html.find("class=\"").expect("class attr must exist") + "class=\"".len();
        let class_end = html[class_start..]
            .find('"')
            .map(|i| class_start + i)
            .unwrap();
        assert_eq!(
            &html[class_start..class_end],
            "fd-avatar--size-md fd-avatar--shape-circle fd-avatar--variant-subtle fd-avatar--color-palette-neutral"
        );
    }

    #[test]
    fn stacked_true_adds_stack_class() {
        let props = AvatarProps {
            stacked: true,
            ..AvatarProps::default()
        };
        let html = render(&root(&props, vec![], vec![]));
        assert!(html.contains("fd-avatar--stack-stacked"));
    }

    #[test]
    fn with_badge_true_adds_overlay_class() {
        let props = AvatarProps {
            with_badge: true,
            ..AvatarProps::default()
        };
        let html = render(&root(&props, vec![], vec![]));
        assert!(html.contains("fd-avatar--overlay-badge"));
    }

    #[test]
    fn badge_size_enumeration_maps_to_expected_classes() {
        for (size, class) in [
            (Size::Xs, "fd-avatar--size-xs"),
            (Size::Sm, "fd-avatar--size-sm"),
            (Size::Md, "fd-avatar--size-md"),
            (Size::Lg, "fd-avatar--size-lg"),
            (Size::Xl, "fd-avatar--size-xl"),
        ] {
            let props = AvatarBadgeProps {
                size,
                ..AvatarBadgeProps::default()
            };
            let html = render(&badge(&props, vec![], vec![]));
            assert!(html.contains(class), "size={size:?} -> {html}");
        }
    }

    #[test]
    fn badge_palette_enumeration_maps_to_expected_classes() {
        for (palette, class) in [
            (ColorPalette::Accent, "fd-avatar--color-palette-accent"),
            (ColorPalette::Info, "fd-avatar--color-palette-info"),
            (ColorPalette::Success, "fd-avatar--color-palette-success"),
            (ColorPalette::Warning, "fd-avatar--color-palette-warning"),
            (ColorPalette::Danger, "fd-avatar--color-palette-danger"),
            (ColorPalette::Neutral, "fd-avatar--color-palette-neutral"),
        ] {
            let props = AvatarBadgeProps {
                palette,
                ..AvatarBadgeProps::default()
            };
            let html = render(&badge(&props, vec![], vec![]));
            assert!(html.contains(class), "palette={palette:?} -> {html}");
        }
    }

    #[test]
    fn badge_class_contains_only_size_and_palette_classes() {
        // `variant_classes` を経由しないため `fd-avatar--shape-`/
        // `fd-avatar--variant-` の既定値補完が付与されないことを固定する。
        let html = render(&badge(&AvatarBadgeProps::default(), vec![], vec![]));
        let class_start = html.find("class=\"").expect("class attr must exist") + "class=\"".len();
        let class_end = html[class_start..]
            .find('"')
            .map(|i| class_start + i)
            .unwrap();
        assert_eq!(
            &html[class_start..class_end],
            "fd-avatar--size-md fd-avatar--color-palette-accent"
        );
    }

    #[test]
    fn badge_class_attr_is_single_and_caller_class_is_dropped() {
        let html = render(&badge(
            &AvatarBadgeProps::default(),
            vec![("class", "attacker-controlled")],
            vec![],
        ));
        assert_eq!(html.matches("class=\"").count(), 1);
        assert!(!html.contains("attacker-controlled"));
    }

    #[test]
    fn stylesheet_declares_group_and_badge_rules() {
        let css = stylesheet();
        assert!(css.contains(r#"[data-scope="avatar"][data-part="group"] {"#));
        assert!(css.contains(r#"[data-scope="avatar"][data-part="badge"] {"#));
        assert!(css.contains("fd-avatar--stack-stacked"));
        assert!(css.contains("fd-avatar--overlay-badge"));
        assert!(css.contains("overflow: visible;"));
    }

    #[test]
    fn group_children_script_payload_is_escaped() {
        let html = render(&group(vec![], vec![text("<script>alert(1)</script>")]));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn badge_children_script_payload_is_escaped() {
        let html = render(&badge(
            &AvatarBadgeProps::default(),
            vec![],
            vec![text("<script>alert(1)</script>")],
        ));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    // --- badge 配置 / group 重なり順 ---

    #[test]
    fn badge_default_placement_class_is_unchanged() {
        // badge 既定の class 出力（golden CSS 前提）が `placement` フィールド
        // 追加で変わらないことの回帰。
        let html = render(&badge(&AvatarBadgeProps::default(), vec![], vec![]));
        assert!(!html.contains("fd-avatar--placement"));
    }

    #[test]
    fn badge_top_end_placement_adds_class() {
        let props = AvatarBadgeProps {
            placement: AvatarBadgePlacement::TopEnd,
            ..AvatarBadgeProps::default()
        };
        let html = render(&badge(&props, vec![], vec![]));
        assert!(html.contains("fd-avatar--placement-top-end"));
    }

    #[test]
    fn group_with_last_on_top_matches_group_byte_for_byte() {
        let via_group = render(&group(vec![], vec![text("a")]));
        let via_group_with = render(&group_with(
            &AvatarGroupProps::default(),
            vec![],
            vec![text("a")],
        ));
        assert_eq!(via_group, via_group_with);
    }

    #[test]
    fn group_with_first_on_top_adds_stacking_class_and_descending_stack_order_class() {
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![],
            vec![
                root(&AvatarProps::default(), vec![], vec![]),
                root(&AvatarProps::default(), vec![], vec![]),
                root(&AvatarProps::default(), vec![], vec![]),
            ],
        ));
        assert!(html.contains("fd-avatar--stacking-first-on-top"));
        assert!(html.contains("fd-avatar--stack-order-pos3"));
        assert!(html.contains("fd-avatar--stack-order-pos2"));
        assert!(html.contains("fd-avatar--stack-order-pos1"));
        // 厳格 CSP（`style-src-attr` 非許可）環境でも無効化されないことの
        // 回帰保証: 重なり順は inline `style="z-index: ..."` を経由しない。
        assert!(!html.contains("style=\"z-index"));
    }

    #[test]
    fn group_with_first_on_top_appends_to_existing_class() {
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![],
            vec![el(
                "div",
                vec![
                    ("data-scope", "avatar"),
                    ("data-part", "root"),
                    ("class", "existing"),
                ],
                vec![],
            )],
        ));
        assert_eq!(html.matches("class=\"").count(), 2);
        assert!(html.contains("existing fd-avatar--stack-order-pos1"));
    }

    #[test]
    fn group_with_first_on_top_merges_into_mixed_case_child_class_attr() {
        // 子要素の `class` 属性名が `"Class"` 等の大文字始まりでも、
        // `drop_class_attr` と同様に大文字小文字を無視して既存属性へ合流
        // させる。見落とすと別の `class` 属性が二重挿入され不正な HTML に
        // なる。
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![],
            vec![el(
                "div",
                vec![
                    ("data-scope", "avatar"),
                    ("data-part", "root"),
                    ("Class", "existing"),
                ],
                vec![],
            )],
        ));
        // class 系属性名の大文字小文字を無視して数えた総数が、group ラッパー
        // （`fd-avatar--stacking-first-on-top`）+ 子 1 個分の 2 個に収まる
        // こと（`group_with_first_on_top_appends_to_existing_class` の小文字
        // 版と同じ期待値）。修正前は大文字小文字区別の判定により既存
        // `Class` 属性を見落とし、別の `class` 属性が子へ追加挿入されて
        // 3 個になっていた。
        assert_eq!(
            html.to_lowercase().matches("class=\"").count(),
            2,
            "子要素へ class 属性が重複挿入されていないこと"
        );
        assert!(html.contains("existing fd-avatar--stack-order-pos1"));
    }

    #[test]
    fn group_with_first_on_top_ignores_non_element_children() {
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(&props, vec![], vec![text("plain text")]));
        assert!(!html.contains("fd-avatar--stack-order"));
        assert!(html.contains("plain text"));
    }

    #[test]
    fn group_with_first_on_top_numbers_only_avatar_root_children() {
        // テキスト 12 個の後に
        // Avatar 2 個を置いても、採番は root だけを数えるため先頭の Avatar が
        // pos2、後ろが pos1 になる（両者が pos1 へ合流しない）。
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let mut children: Vec<Node> = (0..12).map(|_| text("t")).collect();
        children.push(root(&AvatarProps::default(), vec![], vec![]));
        children.push(root(&AvatarProps::default(), vec![], vec![]));
        let html = render(&group_with(&props, vec![], children));
        let pos2 = html.find("fd-avatar--stack-order-pos2\"").unwrap();
        let pos1 = html.find("fd-avatar--stack-order-pos1\"").unwrap();
        assert!(pos2 < pos1);
        assert_eq!(html.matches("fd-avatar--stack-order-pos").count(), 2);
    }

    #[test]
    fn group_with_first_on_top_skips_non_root_elements() {
        // CSS 規則が効かない
        // 通常の `div` には重なり順クラスを付けず、採番にも数えない。
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![],
            vec![
                el("div", vec![("class", "plain")], vec![]),
                root(&AvatarProps::default(), vec![], vec![]),
            ],
        ));
        assert!(html.contains("class=\"plain\""));
        assert_eq!(html.matches("fd-avatar--stack-order-pos").count(), 1);
        assert!(html.contains("fd-avatar--stack-order-pos1\""));
    }

    #[test]
    fn stack_order_clamps_positions_beyond_max() {
        let many: Vec<Node> = (0..(MAX_STACK_ORDER as usize + 3))
            .map(|_| root(&AvatarProps::default(), vec![], vec![]))
            .collect();
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(&props, vec![], many));
        // 上限を超える位置はクランプされ、`pos{MAX_STACK_ORDER}` 止まりに
        // なる（それより大きい `pos` クラスは出現しない）。
        assert!(html.contains(&format!("fd-avatar--stack-order-pos{MAX_STACK_ORDER}")));
        assert!(!html.contains(&format!(
            "fd-avatar--stack-order-pos{}",
            MAX_STACK_ORDER as usize + 1
        )));
    }

    #[test]
    fn stack_order_keeps_front_elements_distinct_when_exceeding_max() {
        // `n - i` を無条件クランプ
        // すると先頭側（最前面であるべき複数の子）が揃って `pos{MAX_STACK_ORDER}`
        // に丸められ「先頭が最前面」契約が崩れる。本テストは
        // `MAX_STACK_ORDER + 3` 件の構成で、先頭 `MAX_STACK_ORDER - 1` 件
        // （`pos2`..`pos{MAX_STACK_ORDER}` の 11 種）がそれぞれ厳密に 1 回だけ
        // 出現し（同一 z-index への衝突なし）、残り（先頭側の最後の 1 件 +
        // 超過分、既知の限界 #3563）は末尾側 `pos1` へ
        // 合流することを固定する（[`group_with`] rustdoc 参照。
        // 一意な重なり順の保証は実質 `MAX_STACK_ORDER - 1` 件までである）。
        let n = MAX_STACK_ORDER as usize + 3;
        let many: Vec<Node> = (0..n)
            .map(|_| root(&AvatarProps::default(), vec![], vec![]))
            .collect();
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(&props, vec![], many));
        for position in 2..=(MAX_STACK_ORDER as usize) {
            let token = format!("fd-avatar--stack-order-pos{position}\"");
            assert_eq!(
                html.matches(&token).count(),
                1,
                "pos{position} は先頭側で一意であるべき（衝突回避の回帰）"
            );
        }
        // 末尾側（元の `i=11`〔pos1 本来の先頭末席〕+ 超過分 3 件）が
        // `pos1` へ合流し、合計 4 回出現する。
        assert_eq!(html.matches("fd-avatar--stack-order-pos1\"").count(), 4);
    }

    #[test]
    fn first_on_top_order_is_fully_unique_up_to_public_limit() {
        // 公開上限
        // `GROUP_FIRST_ON_TOP_MAX_CHILDREN` 件ちょうどでは全子が一意な降順値
        // （先頭 pos12 … 末尾 pos1）を得て「先頭ほど前面」が全件で成立し、
        // 上限 +1 件では 12 件目以降の 2 件が pos1 へ合流する（文書化した
        // 上限超過時の挙動）ことを固定する。
        let order = |n: usize| -> Vec<usize> {
            let many: Vec<Node> = (0..n)
                .map(|_| root(&AvatarProps::default(), vec![], vec![]))
                .collect();
            let props = AvatarGroupProps {
                stacking: AvatarGroupStacking::FirstOnTop,
            };
            let html = render(&group_with(&props, vec![], many));
            html.split("fd-avatar--stack-order-pos")
                .skip(1)
                .map(|rest| {
                    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                    digits.parse().unwrap()
                })
                .collect()
        };
        let max = GROUP_FIRST_ON_TOP_MAX_CHILDREN;
        assert_eq!(order(max), (1..=max).rev().collect::<Vec<_>>());
        let mut over: Vec<usize> = (2..=max).rev().collect();
        over.extend([1, 1]);
        assert_eq!(order(max + 1), over);
    }

    #[test]
    fn group_with_merges_caller_class_and_drops_scope_spoofing() {
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![
                ("class", "caller-layout"),
                ("data-scope", "attacker"),
                ("data-part", "attacker"),
            ],
            vec![],
        ));
        // `class` は 1 属性へ合成されるが値は破棄されない（group/
        // group_with(LastOnTop) との対称性）。
        assert_eq!(html.matches("class=\"").count(), 1);
        assert!(html.contains("caller-layout fd-avatar--stacking-first-on-top"));
        // `data-scope`/`data-part` の偽装は引き続き headless 層が除去する。
        assert!(!html.contains("attacker\""));
        assert!(html.contains(r#"data-scope="avatar""#));
        assert!(html.contains(r#"data-part="group""#));
    }

    #[test]
    fn group_with_first_on_top_children_script_payload_is_escaped() {
        let props = AvatarGroupProps {
            stacking: AvatarGroupStacking::FirstOnTop,
        };
        let html = render(&group_with(
            &props,
            vec![],
            vec![el("div", vec![], vec![text("<script>alert(1)</script>")])],
        ));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn stylesheet_declares_placement_and_stacking_rules_without_color_literals() {
        let css = stylesheet();
        assert!(css.contains("fd-avatar--placement-top-end"));
        assert!(css.contains("fd-avatar--stacking-first-on-top"));
        assert!(css.contains("fd-avatar--stack-order-pos1"));
        assert!(css.contains(&format!("fd-avatar--stack-order-pos{MAX_STACK_ORDER}")));
        assert!(!css.contains('#'));
    }
}
