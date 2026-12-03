//! Button（イシュー #830 で icon-only 修飾 variant を追加）の golden CSS
//! テスト。
//!
//! `crates/pre-styled-ui/src/button.rs` は単一 recipe styled 部品として
//! `crates/pre-styled-ui/tests/*_css.rs`（`image_icon_css.rs`・
//! `download_trigger_css.rs` 等）と同型の「CSS 全文をバイト単位で固定する」
//! golden テストを従来持っていなかった。イシュー #830 で icon-only 修飾
//! variant（非公開 `ButtonIcon` 軸）・compound variant 3 件を追加した機会に
//! `button::css()` の golden を新設し、以後の宣言変更（既存 variant の
//! 誤った書き換え・compound variant の意図しない追加削除）を機械的に検知
//! できるようにする（イシュー #830 受け入れ条件 2「golden CSS 再固定」）。

use fandhe_frontend_pre_styled_ui::button;

/// `button::css()` の期待値（バイト完全一致）。
///
/// 出力順は `SlotRecipe::css`（`crates/pre-styled-ui/src/recipe.rs`）の契約どおり「base → variants
/// （登録順: size → variant → color-palette → icon-only）→ compound variants（登録順: icon-only×size の
/// xs〜xl）→ states（登録順: focus-visible → data-disabled。hover のみ `@media (hover: hover)` へ
/// 集約され常に末尾）」。
///
/// - size variant は `--fandhe-size-control-*` トークンを参照し、icon-only は 5 段の均等 padding
///   compound variant を `padding: 0` へ簡約している（`button.rs` モジュール冒頭 rustdoc
///   「size スケール・icon-only・loading」節）。
/// - size variant の `height` は、固定高さがラベル折り返し・フォント拡大であふれるのを避けるため
///   `min-height`。icon-only（子ノードが常にアイコン 1 個で折り返し要因を持たない）のみ
///   `icon×size` の compound variant で確定 `height` を持ち正方形を維持する
///   （`button.rs::recipe()` rustdoc 参照）。
const EXPECTED_CSS: &str = r#"[data-scope="button"][data-part="root"] {
  display: inline-flex;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  border-radius: var(--fandhe-radius-md);
  font-family: var(--fandhe-font-font-body);
  cursor: pointer;
  text-decoration: none;
}

[data-scope="button"][data-part="root"] {
  transition-property: background, border-color, color, box-shadow;
  transition-duration: var(--fandhe-motion-duration-fast);
  transition-timing-function: var(--fandhe-motion-easing-standard);
}

[data-scope="button"][data-part="root"].fd-button--size-xs {
  min-height: var(--fandhe-size-control-height-xs, 2rem);
  padding: 0 var(--fandhe-size-control-padding-x-xs, 0.625rem);
  font-size: var(--fandhe-size-control-font-size-xs, var(--fandhe-font-font-size-xs));
}

[data-scope="button"][data-part="root"].fd-button--size-sm {
  min-height: var(--fandhe-size-control-height-sm, 2.25rem);
  padding: 0 var(--fandhe-size-control-padding-x-sm, 0.75rem);
  font-size: var(--fandhe-size-control-font-size-sm, var(--fandhe-font-font-size-sm));
}

[data-scope="button"][data-part="root"].fd-button--size-md {
  min-height: var(--fandhe-size-control-height-md, 2.5rem);
  padding: 0 var(--fandhe-size-control-padding-x-md, 1rem);
  font-size: var(--fandhe-size-control-font-size-md, var(--fandhe-font-font-size-md));
}

[data-scope="button"][data-part="root"].fd-button--size-lg {
  min-height: var(--fandhe-size-control-height-lg, 2.75rem);
  padding: 0 var(--fandhe-size-control-padding-x-lg, 1.25rem);
  font-size: var(--fandhe-size-control-font-size-lg, var(--fandhe-font-font-size-lg));
}

[data-scope="button"][data-part="root"].fd-button--size-xl {
  min-height: var(--fandhe-size-control-height-xl, 3rem);
  padding: 0 var(--fandhe-size-control-padding-x-xl, 1.5rem);
  font-size: var(--fandhe-size-control-font-size-xl, var(--fandhe-font-font-size-xl));
}

[data-scope="button"][data-part="root"].fd-button--variant-solid {
  background: var(--fandhe-palette);
  color: var(--fandhe-palette-fg);
  border: none;
  --fandhe-hover-bg: var(--fandhe-palette-emphasized);
}

[data-scope="button"][data-part="root"].fd-button--variant-outline {
  background: transparent;
  color: var(--fandhe-palette);
  border: 1px solid var(--fandhe-palette);
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="button"][data-part="root"].fd-button--variant-ghost {
  background: transparent;
  color: var(--fandhe-palette);
  border: none;
  --fandhe-hover-bg: var(--fandhe-color-bg-muted);
}

[data-scope="button"][data-part="root"].fd-button--variant-subtle {
  background: var(--fandhe-palette-subtle);
  color: var(--fandhe-palette-fg-subtle);
  border: none;
  --fandhe-hover-bg: var(--fandhe-palette-muted);
}

[data-scope="button"][data-part="root"].fd-button--variant-surface {
  background: var(--fandhe-palette-subtle);
  color: var(--fandhe-palette-fg-subtle);
  border: 1px solid var(--fandhe-palette-muted);
  --fandhe-hover-bg: var(--fandhe-palette-muted);
}

[data-scope="button"][data-part="root"].fd-button--variant-plain {
  background: transparent;
  color: var(--fandhe-palette-fg-subtle);
  border: none;
  --fandhe-hover-bg: transparent;
}

[data-scope="button"][data-part="root"].fd-button--variant-link {
  background: transparent;
  color: var(--fandhe-palette);
  border: none;
  --fandhe-hover-bg: transparent;
  --fandhe-hover-text-decoration: underline;
}

[data-scope="button"][data-part="root"].fd-button--color-palette-accent {
  --fandhe-palette: var(--fandhe-color-accent);
  --fandhe-palette-emphasized: var(--fandhe-color-accent-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-accent-fg);
  --fandhe-palette-subtle: var(--fandhe-color-accent-subtle);
  --fandhe-palette-muted: var(--fandhe-color-accent-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-accent-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--color-palette-info {
  --fandhe-palette: var(--fandhe-color-info);
  --fandhe-palette-emphasized: var(--fandhe-color-info-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-info-fg);
  --fandhe-palette-subtle: var(--fandhe-color-info-subtle);
  --fandhe-palette-muted: var(--fandhe-color-info-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-info-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--color-palette-success {
  --fandhe-palette: var(--fandhe-color-success);
  --fandhe-palette-emphasized: var(--fandhe-color-success-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-success-fg);
  --fandhe-palette-subtle: var(--fandhe-color-success-subtle);
  --fandhe-palette-muted: var(--fandhe-color-success-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-success-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--color-palette-warning {
  --fandhe-palette: var(--fandhe-color-warning);
  --fandhe-palette-emphasized: var(--fandhe-color-warning-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-warning-fg);
  --fandhe-palette-subtle: var(--fandhe-color-warning-subtle);
  --fandhe-palette-muted: var(--fandhe-color-warning-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-warning-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--color-palette-danger {
  --fandhe-palette: var(--fandhe-color-danger);
  --fandhe-palette-emphasized: var(--fandhe-color-danger-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-danger-fg);
  --fandhe-palette-subtle: var(--fandhe-color-danger-subtle);
  --fandhe-palette-muted: var(--fandhe-color-danger-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-danger-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--color-palette-neutral {
  --fandhe-palette: var(--fandhe-color-neutral);
  --fandhe-palette-emphasized: var(--fandhe-color-neutral-emphasized);
  --fandhe-palette-fg: var(--fandhe-color-neutral-fg);
  --fandhe-palette-subtle: var(--fandhe-color-neutral-subtle);
  --fandhe-palette-muted: var(--fandhe-color-neutral-muted);
  --fandhe-palette-fg-subtle: var(--fandhe-color-neutral-fg-subtle);
}

[data-scope="button"][data-part="root"].fd-button--icon-only {
  aspect-ratio: 1 / 1;
  padding: 0;
}

[data-scope="button"][data-part="root"].fd-button--shape-pill {
  border-radius: var(--fandhe-radius-full);
}

[data-scope="button"][data-part="root"].fd-button--shape-circle {
  border-radius: var(--fandhe-radius-full);
  aspect-ratio: 1 / 1;
  padding: 0;
}

[data-scope="button"][data-part="root"].fd-button--icon-only.fd-button--size-xs {
  height: var(--fandhe-size-control-height-xs, 2rem);
}

[data-scope="button"][data-part="root"].fd-button--icon-only.fd-button--size-sm {
  height: var(--fandhe-size-control-height-sm, 2.25rem);
}

[data-scope="button"][data-part="root"].fd-button--icon-only.fd-button--size-md {
  height: var(--fandhe-size-control-height-md, 2.5rem);
}

[data-scope="button"][data-part="root"].fd-button--icon-only.fd-button--size-lg {
  height: var(--fandhe-size-control-height-lg, 2.75rem);
}

[data-scope="button"][data-part="root"].fd-button--icon-only.fd-button--size-xl {
  height: var(--fandhe-size-control-height-xl, 3rem);
}

[data-scope="button"][data-part="root"]:focus-visible {
  outline: var(--fandhe-focus-ring-width, 2px) solid var(--fandhe-palette, var(--fandhe-color-focus-ring, var(--fandhe-color-accent)));
  outline-offset: var(--fandhe-focus-ring-offset, 2px);
}

[data-scope="button"][data-part="root"][data-disabled] {
  opacity: 0.5;
  cursor: not-allowed;
}

@media (hover: hover) {
  [data-scope="button"][data-part="root"]:hover:not([data-disabled]) {
    background: var(--fandhe-hover-bg);
    text-decoration: var(--fandhe-hover-text-decoration, none);
  }
}
"#;

#[test]
fn button_css_matches_golden_byte_for_byte() {
    assert_eq!(
        button::css(),
        EXPECTED_CSS,
        "button::css() の出力が golden と一致しない。意図した宣言変更なら \
         EXPECTED_CSS を更新すること（本ファイル冒頭 rustdoc 参照）"
    );
}

#[test]
fn button_css_is_deterministic() {
    assert_eq!(button::css(), button::css());
}

/// `css` から base ブロック（`[data-scope="button"][data-part="root"] {`
/// で始まり、宣言群を持つ最初のブロック。同一セレクタは transition-only
/// ブロック（`transition-property` 等のみを持つ 2 つ目のブロック）としても
/// 再出現するため、単純な `str::contains` では base 以外の場所へ宣言が
/// 移動していても検知できない。この関数は「セレクタ行に続く最初の
/// `{`〜`}` ブロック」を厳密に 1 つだけ切り出す）。
fn extract_button_root_base_block(css: &str) -> &str {
    const SELECTOR: &str = "[data-scope=\"button\"][data-part=\"root\"] {\n";
    let start = css
        .find(SELECTOR)
        .expect("button root セレクタが CSS 内に見つからない");
    let body_start = start + SELECTOR.len();
    let body_end = css[body_start..]
        .find("\n}")
        .expect("button root base ブロックの終端 `}` が見つからない");
    &css[body_start..body_start + body_end]
}

/// golden（バイト完全一致）とは独立に、`box-sizing: border-box` が button root の **base ブロック内**に
/// 存在することを意味的に固定する回帰テスト。
///
/// `box-sizing: border-box` の下では `border`/`padding` が `height`/`min-height` の内側に含まれるため、
/// Outline variant（`border: 1px solid`）と Solid variant（`border: none`）の外寸（描画高さ）が一致する
/// （`content-box` のままだと Outline のみ border 分〔上下合計 2px〕外寸が大きくなる。
/// `button.rs` モジュール冒頭 rustdoc「Outline / Solid の高さ一致」節参照）。
///
/// `css.contains("box-sizing: border-box;")` のような全文検索では、base ブロックから宣言が削除・
/// 別の variant/state ブロックへ移動しても、他の selector に同一文字列が残れば検知できない。
/// `extract_button_root_base_block` で base ブロックのみを切り出して assert することで、
/// base ブロックそのものからの宣言消失・移動を検知する（`radio_group.rs` の
/// `item_control_has_border_box_sizing` と同型の意図を、対象ブロック限定まで強化したもの）。
/// golden（`button_css_matches_golden_byte_for_byte`）が base ブロックの宣言順・周辺装飾を変えても、この不変条件は独立に検知できる。
#[test]
fn outline_and_solid_variants_share_total_height_via_border_box() {
    let css = button::css();
    let base_block = extract_button_root_base_block(&css);
    assert!(
        base_block.contains("box-sizing: border-box;"),
        "button root の base ブロックに box-sizing: border-box が無いと、\
         UA 既定の content-box 下で Outline variant の border 1px が \
         height の外側へ積み増され、Solid variant と描画高さがずれる \
         （イシュー #1756）。実際の base ブロック: {base_block:?}"
    );
}

/// `css` から `selector` に一致するセレクタ行（前方一致、直後に ` {` を
/// 伴う）に続く最初の `{`〜`}` ブロックを 1 つ切り出す汎用版。
///
/// `extract_button_root_base_block` は button root の base ブロック専用
/// だったが、icon-only×size compound variant・variant（outline/solid）の
/// ブロックも同様の手法で切り出す必要があるため、セレクタ文字列を引数化
/// した汎用ヘルパとして分離する。
fn extract_block_after_selector<'a>(css: &'a str, selector: &str) -> &'a str {
    let needle = format!("{selector} {{\n");
    let start = css
        .find(&needle)
        .unwrap_or_else(|| panic!("セレクタ {selector:?} が CSS 内に見つからない"));
    let body_start = start + needle.len();
    let body_end = css[body_start..]
        .find("\n}")
        .unwrap_or_else(|| panic!("セレクタ {selector:?} のブロック終端 `}}` が見つからない"));
    &css[body_start..body_start + body_end]
}

/// `box-sizing: border-box` の**存在確認のみ**では、Outline/Solid の外寸（描画高さ）一致は検証できない
/// （icon-only の `height` が `calc(... + 2px)` のように border 分を上乗せしても、base ブロックに
/// `box-sizing: border-box` さえ残れば `outline_and_solid_variants_share_total_height_via_border_box` は通る）。
///
/// `ICON_ONLY_SIZES` 表（size サフィックス × 期待するトークン名 × フォールバック値）で icon-only の
/// 5 size（xs/sm/md/lg/xl）全てを走査し、各 compound variant（`icon-only.size-*`）が期待する固定 `height` を
/// 個別に宣言していることを検証する（単一 size のみの検証にしない）。
///
/// この不変条件は次の 3 ブロックの組み合わせで固定する:
/// 1. base ブロックが `box-sizing: border-box` を宣言している（既存テスト）
/// 2. icon-only×size（全 5 段）が `height` を**固定値のみ**（`calc()` 等の border 算術を含まない）で宣言
/// 3. Outline/Solid 両 variant が異なる `border` 幅（outline: `1px solid`、solid: `none`）を宣言
///
/// (2)(3) のもとで (1) が効いていれば border 幅は `height` の内側に含まれ外寸に影響しない。
/// (1) を欠く（`content-box`）と外寸 = height + border 幅 * 2 で Outline が 2px 大きくなる。
///
/// 保証するのは確定 `height` を持つ icon-only のみで、ラベル付きボタン（`min-height`）で内容が下限を
/// 超えるケースは対象外（`crates/pre-styled-ui/src/button.rs` モジュール冒頭 rustdoc
/// 「Outline / Solid の高さ一致（イシュー #1756）」節）。
#[test]
fn icon_only_height_and_variant_borders_combine_with_border_box_for_equal_outer_height() {
    let css = button::css();

    // (1) base ブロックに box-sizing: border-box があること（既存不変条件の再確認）。
    let base_block = extract_button_root_base_block(&css);
    assert!(
        base_block.contains("box-sizing: border-box;"),
        "button root の base ブロックに box-sizing: border-box が無い: {base_block:?}"
    );

    // (2) icon-only×size ブロックが xs/sm/md/lg/xl の全 5 段について固定
    // height のみを宣言し、border 幅を織り込む算術（calc 等）を含まない
    // こと。size サフィックス・トークン名・フォールバック値の対応表。
    const ICON_ONLY_SIZES: [(&str, &str); 5] = [
        ("xs", "2rem"),
        ("sm", "2.25rem"),
        ("md", "2.5rem"),
        ("lg", "2.75rem"),
        ("xl", "3rem"),
    ];
    for (suffix, fallback) in ICON_ONLY_SIZES {
        let selector = format!(
            "[data-scope=\"button\"][data-part=\"root\"].fd-button--icon-only.fd-button--size-{suffix}"
        );
        let icon_only_block = extract_block_after_selector(&css, &selector);
        let expected_height =
            format!("height: var(--fandhe-size-control-height-{suffix}, {fallback});");
        assert!(
            icon_only_block.contains(&expected_height),
            "icon-only×size-{suffix} ブロックに期待する固定 height 宣言 \
             {expected_height:?} が無い: {icon_only_block:?}"
        );
        assert!(
            !icon_only_block.contains("calc("),
            "icon-only×size-{suffix} の height が calc() で border 幅を \
             織り込んでいる場合、box-sizing: border-box と二重に補正され \
             外寸がずれる: {icon_only_block:?}"
        );
    }

    // (3) Outline/Solid 両 variant が異なる border 幅を宣言していること
    // （この差が (1)(2) の下で外寸に影響しないことが本テストの主張）。
    let outline_block = extract_block_after_selector(
        &css,
        "[data-scope=\"button\"][data-part=\"root\"].fd-button--variant-outline",
    );
    assert!(
        outline_block.contains("border: 1px solid var(--fandhe-palette);"),
        "outline variant の border 宣言が期待値と異なる: {outline_block:?}"
    );
    let solid_block = extract_block_after_selector(
        &css,
        "[data-scope=\"button\"][data-part=\"root\"].fd-button--variant-solid",
    );
    assert!(
        solid_block.contains("border: none;"),
        "solid variant の border 宣言が期待値と異なる: {solid_block:?}"
    );
}

/// `extract_button_root_base_block` 自体の健全性を確認する回帰テスト。
///
/// base ブロックには transition-only ブロックが持つ `transition-property`
/// 宣言が含まれないこと（＝先頭の base ブロックを正しく切り出せていて、
/// 2 つ目の transition-only ブロックまで読み進めていないこと）を確認する。
#[test]
fn extract_button_root_base_block_excludes_transition_only_block() {
    let css = button::css();
    let base_block = extract_button_root_base_block(&css);
    assert!(
        !base_block.contains("transition-property"),
        "extract_button_root_base_block が transition-only ブロックまで \
         取り込んでしまっている（base ブロックの終端検出が壊れている）: \
         {base_block:?}"
    );
    assert!(
        base_block.contains("display: inline-flex;"),
        "extract_button_root_base_block が base ブロックの先頭宣言を \
         含んでいない: {base_block:?}"
    );
}
