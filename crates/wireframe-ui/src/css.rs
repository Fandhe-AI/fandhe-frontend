//! 全部品 CSS の集約出力。
//!
//! pre-styled-ui `Theme::to_css`（`crates/pre-styled-ui/src/theme.rs`）と
//! 同型の役割を、wireframe-ui では [`wireframe_css`] 関数が担う。

/// 各部品モジュールが自分の `pub const <PART>_CSS: &str` を登録するスライス（登録順 = 出力順）。
/// 部品は自分の CSS 定数をここへ 1 要素追記する以外の場所で CSS を出力してはならない
/// （`docs/design/wireframe-ui-architecture.md` §10 の追記契約）。
///
/// **例外（`size::SCALE` から動的に導出する生成 CSS）**: [`crate::size::css`]（`Size` 5 段の
/// スコープ付きカスタムプロパティ）と [`crate::frame::frame_padding_css`]（Frame の padding 5 段）は、
/// 値が実行時に走査する `size::SCALE` から導出されるため `const` 化できない。この 2 つに限り
/// [`wireframe_css`] が `PARTS` を経由せず個別に連結する。新規の非 `const` CSS 生成関数は
/// 「`size::SCALE` 等の共有値表から動的に導出する必要がある」ことを条件とし、`const` 化が面倒という
/// 理由での逸脱は許容しない。
///
/// **未反映の残課題**: 同文書 §10.4 の追記契約本文はこの例外を明文化していない。同文書側の追随は
/// docs-writer への別途委譲が必要。
pub const PARTS: &[&str] = &[
    crate::icon::ICON_GLYPH_CSS,
    crate::annotation::ANNOTATION_CSS,
    crate::grid::GRID_CSS,
    crate::divider::DIVIDER_CSS,
    crate::stack::STACK_CSS,
    crate::link::LINK_CSS,
    crate::rich_text::RICH_TEXT_CSS,
    crate::button::BUTTON_CSS,
    crate::select::SELECT_CSS,
    crate::radio::RADIO_CSS,
    crate::switch::SWITCH_CSS,
    crate::checkbox::CHECKBOX_CSS,
    crate::paragraph::PARAGRAPH_CSS,
    crate::textarea::TEXTAREA_CSS,
    crate::slider::SLIDER_CSS,
    crate::frame::FRAME_CSS,
    crate::tag::TAG_CSS,
    crate::input::INPUT_CSS,
    crate::question::QUESTION_CSS,
    crate::ratings::RATINGS_CSS,
    crate::calendar::CALENDAR_CSS,
    crate::file_drop::FILE_DROP_CSS,
    crate::text::TEXT_CSS,
    crate::tabs::TABS_CSS,
    crate::stepper::STEPPER_CSS,
    crate::nav_item::NAV_ITEM_CSS,
    crate::accordion::ACCORDION_CSS,
    crate::pagination::PAGINATION_CSS,
    crate::cursor::CURSOR_CSS,
    crate::menu::MENU_CSS,
    crate::breadcrumbs::BREADCRUMBS_CSS,
    crate::tooltip::TOOLTIP_CSS,
    crate::toast::TOAST_CSS,
    crate::alert::ALERT_CSS,
    crate::progress::PROGRESS_CSS,
    crate::spinner::SPINNER_CSS,
    crate::modal::MODAL_CSS,
    crate::avatar::AVATAR_CSS,
    crate::counter::COUNTER_CSS,
    crate::emoji::EMOJI_CSS,
    crate::stat::STAT_CSS,
    crate::card_basic::CARD_BASIC_CSS,
    crate::list::LIST_CSS,
    crate::image::IMAGE_CSS,
    crate::chart::CHART_CSS,
    crate::table::TABLE_CSS,
    crate::map::MAP_CSS,
    crate::media::MEDIA_CSS,
    crate::icon::ICON_CSS,
    crate::brand::BRAND_CSS,
];

static CSS: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// 全部品 CSS を 1 つの `&'static str` として返す（イシューでの呼称
/// `WIREFRAME_CSS` に対応する、唯一の入口関数）。
///
/// 出力順は `:root` トークン（[`crate::tokens::css`]）→ `Size` 5 段の
/// スコープ付きカスタムプロパティ（[`crate::size::css`]）→ [`PARTS`]
/// 登録順 → Frame の padding 5 段（[`crate::frame::frame_padding_css`]）、
/// の順で連結する。内容は `OnceLock` により初回呼び出し時にのみ構築され、
/// 以降は同一の `&'static str` 実体を返す。
///
/// Frame の padding は [`crate::size::css`] と同じく [`PARTS`] を経由しない
/// （[`crate::frame::FRAME_CSS`] は `const` のため `size::SCALE` から動的に導出する padding 値を
/// 持てず、`crate::frame::frame_padding_css` が別途生成する。padding 値の複製を避ける設計）。
pub fn wireframe_css() -> &'static str {
    CSS.get_or_init(|| {
        let mut out = String::new();
        out.push_str(&crate::tokens::css());
        out.push('\n');
        out.push_str(&crate::size::css());
        for part in PARTS {
            out.push('\n');
            out.push_str(part);
        }
        out.push('\n');
        out.push_str(&crate::frame::frame_padding_css());
        out
    })
}
