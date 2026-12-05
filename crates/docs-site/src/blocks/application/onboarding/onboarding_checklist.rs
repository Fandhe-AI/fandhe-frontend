//! `onboarding-checklist` block（Application / Onboarding）。見出し + 達成率バーの下に開始タスクのチェックリストを合成する。
//! 主参照 R0173（集約差分なし）。部品 7 種（`progress`/`steps`/`checkbox`/`button`/`heading`/`text`/`visually-hidden`）は
//! [`BLOCK`] の `parts` と一致させる契約。`steps::root(Orientation::Vertical)` で 5 タスクを縦積みし、完了タスクは
//! チェック済み checkbox + 取り消し線ラベルのみ、未完了タスクは説明文 + 実行ボタンも持つ。
//! `steps::trigger`（無 JS で dead control。完了印は checkbox が担う）・`indicator`（checkbox と二重表現）・
//! `separator`（item 間の接続線に意味がない）は置かない。`progress`/`steps`/`checkbox`/`button` は `drop_class_attr` のため
//! CSS フックは `data-blocks-onboarding-checklist-*`、素の `<div>` ラッパーは `class`。`<form>` は出さず、実行ボタンは `type="button"`。
//! 実行ボタンの可視テキストは全て「開始する」のため、`visually_hidden::root` でタスク名を補って区別する。
//! `@container`（`.blocks-onboarding-checklist-stack` が `container-type: inline-size`）で、`32rem` 未満のとき `-task-body` を列方向にする。
//!
//! # checkbox をネイティブ `disabled` にする理由
//!
//! 有効な隠し `<input>` は無 JS でもラベルクリックで `checked` が切り替わるが、`control`/`indicator` の `data-state` は SSR 時の
//! `checked` で固定され追従しない。全 checkbox へ `disabled: true` を共有して状態の不変を保証し、`disabled_declarations()`（`opacity: 0.5` + `cursor: not-allowed`）は [`LAYOUT_CSS`] で中和する。
//!
//! # 「先頭の未完了タスクだけ展開」を部品の意味論で表現
//!
//! `Steps::new(TASKS.len(), DONE, Orientation::Vertical)` の `step` を最初の未完了タスクの index（[`DONE`]）に固定する。
//! `steps::content` は `== step` のときだけ `open`、他は `closed` + `hidden`（`steps.rs` の既定契約）。完了タスク（`index < DONE`）は `content` を持たない。ダミーは外部 URL・`data:` URI を使わず、文言は独自の架空で実在の人物・企業・PII を含まない。

use crate::blocks::{Block, BlockCategory, LayoutCss, Part};

// blocks-code:begin
use fandhe_frontend_core::{div, text, Node};
use fandhe_frontend_pre_styled_ui::button::{self, ButtonProps};
use fandhe_frontend_pre_styled_ui::checkbox::{self, CheckboxProps, CheckedState};
use fandhe_frontend_pre_styled_ui::fandhe_frontend_headless_ui::progress::Progress;
use fandhe_frontend_pre_styled_ui::fandhe_frontend_headless_ui::steps::Steps;
use fandhe_frontend_pre_styled_ui::heading::{heading, HeadingLevel, HeadingProps};
use fandhe_frontend_pre_styled_ui::progress::{self, ProgressProps};
use fandhe_frontend_pre_styled_ui::steps;
use fandhe_frontend_pre_styled_ui::text::{self as styled_text, TextProps, TextSize, TextVariant};
use fandhe_frontend_pre_styled_ui::visually_hidden;
use fandhe_frontend_pre_styled_ui::{ColorPalette, Orientation, Size};

/// 開始タスク一覧（タイトル・説明）。すべて架空の文言。
const TASKS: [(&str, &str); 5] = [
    (
        "プロフィールを設定する",
        "顔写真と自己紹介を登録すると、チームに自分を知ってもらえます。",
    ),
    (
        "チームメンバーを招待する",
        "メールアドレスを入力して、一緒に作業するメンバーを招待します。",
    ),
    (
        "最初のプロジェクトを作成する",
        "名前と説明を入力して、最初のプロジェクトを作ります。",
    ),
    (
        "通知先を接続する",
        "チャットツールと連携して、更新情報を受け取れるようにします。",
    ),
    (
        "モバイルアプリをインストールする",
        "外出先でも進捗を確認できるよう、モバイルアプリを設定します。",
    ),
];

/// 完了済みタスク件数（先頭 `DONE` 件が完了・`DONE` 件目が「次にやること」
/// として展開表示される）。
const DONE: usize = 2;

/// 見出し + 達成率テキスト + 達成率バーの見出し行。
fn header(progress: &Progress) -> Node {
    div(
        vec![("class", "blocks-onboarding-checklist-header")],
        vec![
            heading(
                HeadingLevel::H3,
                &HeadingProps::default(),
                vec![],
                vec![text("はじめの設定")],
            ),
            styled_text::text(
                &TextProps {
                    variant: TextVariant::Muted,
                    size: TextSize::Sm,
                    ..TextProps::default()
                },
                vec![],
                vec![text(format!(
                    "{} 件中 {} 件が完了しました",
                    TASKS.len(),
                    DONE
                ))],
            ),
            progress::root(
                progress,
                &ProgressProps::default(),
                Some(&format!("{} 件中 {} 件完了", TASKS.len(), DONE)),
                // `aria-labelledby` の自動配線は headless/styled いずれの層
                // の責務でもない（`fandhe_frontend_pre_styled_ui::progress`
                // rustdoc「イシュー #2049」節参照）ため呼び出し側で明示する。
                vec![("aria-label", "設定の達成率")],
                vec![progress.track(vec![], vec![progress::range(progress, vec![])])],
            ),
        ],
    )
}

/// タスクの完了印（checkbox）。ネイティブ `disabled` で状態を固定する
/// 理由はモジュール冒頭「checkbox をネイティブ `disabled` にする理由」節
/// 参照。
fn task_mark(index: usize, title: &'static str, complete: bool) -> Node {
    let props = CheckboxProps {
        checked: if complete {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        },
        disabled: true,
        ..CheckboxProps::default()
    };
    let name = format!("task-{}", index + 1);
    checkbox::root(
        Size::Md,
        ColorPalette::Accent,
        &props,
        vec![("data-blocks-onboarding-checklist-task", "")],
        vec![
            checkbox::hidden_input(&props, &name, "on", vec![]),
            checkbox::control(
                &props,
                vec![],
                vec![checkbox::indicator(&props, vec![], vec![])],
            ),
            checkbox::label(&props, vec![], vec![text(title)]),
        ],
    )
}

/// 未完了タスクの説明 + 実行ボタン（`steps::content`。current
/// のみ `open`、他は `hidden`。モジュール冒頭
/// 「『先頭の未完了タスクだけ展開』を部品の意味論で表現」節参照）。実行ボタンの可視テキストは全タスク共通のため、
/// `visually_hidden::root` でタスク名を不可視テキストとして補う。
fn task_body(steps: &Steps, index: usize, title: &'static str, description: &'static str) -> Node {
    steps::content(
        steps,
        index,
        vec![("class", "blocks-onboarding-checklist-task-body")],
        vec![
            styled_text::text(
                &TextProps {
                    size: TextSize::Sm,
                    ..TextProps::default()
                },
                vec![],
                vec![text(description)],
            ),
            button::button(
                &ButtonProps {
                    size: Size::Sm,
                    // 静的デモ（無 JS）では押しても何も起きないため、checkbox
                    // と同様にネイティブ `disabled` で操作不能であることを
                    // 構造的に表現する（Codex #2979 指摘の是正。`steps::trigger`
                    // を避けた理由と同型）。checkbox と異なり見た目の減衰
                    // （既定 `disabled_declarations()`）はあえて中和しない。
                    disabled: true,
                    ..ButtonProps::default()
                },
                vec![],
                vec![
                    text("開始する"),
                    visually_hidden::root(vec![], vec![text(format!("（{title}）"))]),
                ],
            ),
        ],
    )
}

/// タスク 1 件分（checkbox + 未完了時のみ本文）。
fn task_item(steps: &Steps, index: usize, title: &'static str, description: &'static str) -> Node {
    let complete = index < DONE;
    let mut children = vec![task_mark(index, title, complete)];
    if !complete {
        children.push(task_body(steps, index, title, description));
    }
    steps::item(steps, index, vec![], children)
}

/// `onboarding-checklist` の Demo 本体。呼び出しごとに同一の `Node` を
/// 返す純関数。
pub fn demo() -> Node {
    let steps_state = Steps::new(TASKS.len(), DONE, Orientation::Vertical);
    let progress_state = Progress::new(
        0.0,
        TASKS.len() as f64,
        Some(DONE as f64),
        Orientation::Horizontal,
    );

    let items: Vec<Node> = TASKS
        .iter()
        .enumerate()
        .map(|(index, (title, description))| task_item(&steps_state, index, title, description))
        .collect();

    let steps_root = steps::root(
        Size::Md,
        ColorPalette::Accent,
        &steps_state,
        vec![("data-blocks-onboarding-checklist-steps", "")],
        vec![steps::list(&steps_state, vec![], items)],
    );

    div(
        vec![("class", "blocks-onboarding-checklist-stack")],
        vec![header(&progress_state), steps_root],
    )
}
// blocks-code:end

/// [`crate::blocks::all_blocks`] が集約するレジストリエントリ（本カテゴリの
/// `blocks()` から連結される）。
pub const BLOCK: Block = Block {
    path: "/blocks/onboarding-checklist/",
    title: "onboarding-checklist",
    category: BlockCategory::Onboarding,
    rust_source: "crates/docs-site/src/blocks/application/onboarding/onboarding_checklist.rs",
    demo_class: "blocks-onboarding-checklist",
    parts: &[
        Part {
            label: "Progress",
            path: "/themes/progress/",
        },
        Part {
            label: "Steps",
            path: "/themes/steps/",
        },
        Part {
            label: "Checkbox",
            path: "/themes/checkbox/",
        },
        Part {
            label: "Button",
            path: "/themes/button/",
        },
        Part {
            label: "Heading",
            path: "/themes/heading/",
        },
        Part {
            label: "Text",
            path: "/themes/text/",
        },
        Part {
            label: "Visually Hidden",
            path: "/themes/visually-hidden/",
        },
    ],
    layout_css: LayoutCss::Static(LAYOUT_CSS),
    demo,
};

/// `onboarding_checklist` 固有のレイアウト規則（`crate::blocks`
/// モジュール doc「CSS の置き場」節と同型）。
///
/// - vertical な `steps::root` の既定（list 左・content 右の横並び、`steps.rs` モジュール doc「`body`」節参照）を、
///   詳細度 0,4,0 の追加属性セレクタで縦積みへ打ち消す（モジュール冒頭「『先頭の未完了タスクだけ展開』を部品の意味論で表現」節参照）。
///   vertical state は `align-items: flex-start` のままだと `list` が交差軸（幅）方向で shrink-wrap するため、
///   `flex-direction: column` に加えて `align-items: stretch` も打ち消し、`list` をチェックリスト全体の幅まで伸ばす。
/// - 完了タスクの取り消し線・checkbox の disabled 中和はモジュール冒頭「checkbox をネイティブ `disabled` にする理由」節参照。
///   取り消し線セレクタは `[data-blocks-onboarding-checklist-steps]` の祖先スコープ必須（`assets/blocks.css` は全 block ページで
///   読み込まれるため、欠くと他ページの完了 `steps` アイテムへ漏れる）。
/// - `.blocks-onboarding-checklist-task-body` の `justify-content: space-between` は `align-self: stretch` を伴わせる
///   （親 `steps::item` が `align-items: flex-start`〔column 軸〕のため、無いとコンテンツが shrink-wrap して効かない）。
const LAYOUT_CSS: &str = "\
.blocks-onboarding-checklist-stack {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-6);\n  container-type: inline-size;\n  container-name: blocks-onboarding-checklist;\n}\n\
.blocks-onboarding-checklist-header {\n  display: flex;\n  flex-direction: column;\n  gap: var(--fandhe-space-2);\n}\n\
[data-scope=\"steps\"][data-part=\"root\"][data-orientation=\"vertical\"][data-blocks-onboarding-checklist-steps] {\n  flex-direction: column;\n  align-items: stretch;\n}\n\
[data-blocks-onboarding-checklist-steps] [data-scope=\"steps\"][data-part=\"item\"] {\n  border-top: 1px solid var(--fandhe-color-border);\n  padding-block: var(--fandhe-space-3);\n}\n\
[data-blocks-onboarding-checklist-steps] [data-scope=\"steps\"][data-part=\"item\"][data-complete] [data-scope=\"checkbox\"][data-part=\"label\"] {\n  text-decoration: line-through;\n  color: var(--fandhe-color-fg-muted);\n}\n\
[data-scope=\"checkbox\"][data-part=\"root\"][data-blocks-onboarding-checklist-task][data-disabled] {\n  opacity: 1;\n  cursor: default;\n}\n\
.blocks-onboarding-checklist-task-body {\n  display: flex;\n  align-items: flex-start;\n  justify-content: space-between;\n  align-self: stretch;\n  gap: var(--fandhe-space-4);\n  padding-inline-start: calc(var(--fandhe-steps-indicator-size, 2rem) + var(--fandhe-space-2));\n}\n\
@container blocks-onboarding-checklist (max-width: 32rem) {\n  \
.blocks-onboarding-checklist-task-body {\n    flex-direction: column;\n  }\n\
}\n";

#[cfg(test)]
mod tests {
    use super::{demo, LAYOUT_CSS};
    use fandhe_frontend_core::render;

    fn demo_html() -> String {
        render(&demo())
    }

    #[test]
    fn demo_composes_expected_parts() {
        let html = demo_html();
        for scope in [
            "data-scope=\"progress\"",
            "data-scope=\"steps\"",
            "data-scope=\"checkbox\"",
            "data-scope=\"button\"",
            "data-scope=\"heading\"",
            "data-scope=\"text\"",
        ] {
            assert!(html.contains(scope), "demo should contain {scope}");
        }
        assert_eq!(html.matches("<button").count(), 3);
        assert_eq!(
            html.matches("data-scope=\"checkbox\" data-part=\"control\" data-state=\"checked\"")
                .count(),
            2
        );
        assert_eq!(
            html.matches("data-scope=\"steps\" data-part=\"content\" data-state=\"open\"")
                .count(),
            1
        );
        assert_eq!(
            html.matches("data-scope=\"steps\" data-part=\"content\" data-state=\"closed\"")
                .count(),
            2
        );
        assert_eq!(
            html.matches("data-scope=\"steps\" data-part=\"item\"")
                .count(),
            5
        );
        assert_eq!(html.matches("data-complete").count(), 2);
    }

    #[test]
    fn no_form_submit_or_dead_links() {
        let html = demo_html();
        assert!(!html.contains("<form"));
        assert!(!html.contains("type=\"submit\""));
        assert!(!html.contains("href=\"#\""));
        assert!(!html.contains("<script"));
        assert!(!html.contains("src=\"data:"));
    }

    /// 静的デモの実行ボタンは無 JS では押しても何も起きないため、
    /// ネイティブ `disabled` で操作不能であることを構造的に表現する。
    /// 全 3 個の実行ボタンが対象。
    #[test]
    fn start_buttons_are_disabled() {
        let html = demo_html();
        let button_tags: Vec<&str> = html
            .split("<button data-scope=\"button\"")
            .skip(1)
            .collect();
        assert_eq!(button_tags.len(), 3, "expected 3 start buttons");
        for tag in button_tags {
            let end = tag.find('>').expect("button tag must close");
            let open_tag = &tag[..end];
            assert!(
                open_tag.contains(r#"disabled="""#) && open_tag.contains(r#"aria-disabled="true""#),
                "start button must be natively disabled: {open_tag}"
            );
        }
    }

    #[test]
    fn layout_css_is_safe_and_stacks_on_narrow_container() {
        assert!(!LAYOUT_CSS.contains('<'));
        assert!(LAYOUT_CSS.contains("container-type: inline-size;"));
        assert!(LAYOUT_CSS.contains("@container blocks-onboarding-checklist (max-width: 32rem)"));
    }

    /// `steps::root` vertical state の既定 `align-items: flex-start` を
    /// 打ち消さないと、`list` が交差軸（幅）方向で shrink-wrap し
    /// チェックリスト全体の幅を確保できない。
    #[test]
    fn root_stretches_list_to_full_width() {
        assert!(LAYOUT_CSS.contains(
            "[data-scope=\"steps\"][data-part=\"root\"][data-orientation=\"vertical\"]\
[data-blocks-onboarding-checklist-steps] {\n  flex-direction: column;\n  align-items: stretch;\n}"
        ));
    }

    #[test]
    fn progress_has_accessible_name_and_value_text() {
        let html = demo_html();
        assert!(html.contains("role=\"progressbar\""));
        assert!(html.contains("aria-label=\"設定の達成率\""));
        assert!(html.contains("aria-valuenow=\"2\""));
        assert!(html.contains("aria-valuemax=\"5\""));
        assert!(html.contains("aria-valuetext="));
    }

    #[test]
    fn start_buttons_are_distinguishable() {
        let html = demo_html();
        assert_eq!(html.matches("data-scope=\"visually-hidden\"").count(), 3);
        for title in [
            "最初のプロジェクトを作成する",
            "通知先を接続する",
            "モバイルアプリをインストールする",
        ] {
            assert!(
                html.contains(title),
                "missing visually-hidden task name: {title}"
            );
        }
    }
}
