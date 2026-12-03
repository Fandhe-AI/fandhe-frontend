//! `fw`（`cli/src/main.rs`）に対する改修シナリオ回帰テスト。統合テストターゲット `scenarios` のエントリ。
//!
//! # 契約
//!
//! PoC-7（`docs/spec/03-poc/ai-self-maintenance/scenarios/*/{impact,gate}*.json`）の代表的改修シナリオ
//! 3 件（バグ修正・UI 改善・機能追加）を、実バイナリの `fw`（実ツールチェーン起動込み）で
//! `impact` → 変更適用 → `gate` の流れとして再現する。設計は `docs/design/scenario-regression-design.md`
//! を単一の情報源とする。
//!
//! 本ファイルのベースライン smoke test 2 件は前提健全性を確認する対照群で、落ちる場合はシナリオ側の失敗を
//! 環境要因と区別できない。シナリオ固有の回帰テストは `cli/tests/scenarios/{bugfix_escape,scenario2_*,
//! scenario3_*}.rs` が担う。配下のテストの削除・弱体化（`#[ignore]` 付与等）は行わない。
//!
//! # 環境差の吸収（cargo-deny の有無）
//!
//! `cli/tests/negative_cases.rs` と同方針。CI は `cargo-deny` をインストールしないため `policy` チェックは
//! 「起動失敗 → failed（fail-closed）」となる。[`common::cargo_deny_available`] で判定し、どちらの環境でも
//! 弱体化なしで取れる最強のアサーションを常時実行する（スキップ・`#[ignore]` は行わない）。

mod bugfix_escape;
mod common;
mod scenario2_ui;

use common::{cargo_deny_available, check_passed, run_fw, write_scenario_project};

/// ベースライン（無改変）フィクスチャが `fw structure` を終了コード 0 で
/// 通過することを確認する対照群
/// （`cli/tests/structure_integration.rs` の smoke test パターンを流用）。
///
/// このテストが落ちる場合、`common::write_scenario_project` が生成する
/// `structure.toml` 自体が壊れており、シナリオ 1〜3（#145〜#147）の
/// フィクスチャ拡張の土台が成立していないことを意味する。
#[test]
fn baseline_fixture_passes_fw_structure() {
    let project = write_scenario_project("baseline-structure", common::baseline_main_rs());
    let (code, stdout, stderr) = run_fw("structure", &[], &project);

    assert_eq!(
        code, 0,
        "ベースラインフィクスチャで fw structure が失敗した（対照群が壊れている）: \
         stdout={stdout} stderr={stderr}"
    );
    for key in [
        "\"directories\"",
        "\"routes\"",
        "\"component_boundary\"",
        "\"dependencies\"",
    ] {
        assert!(
            stdout.contains(key),
            "fw structure の出力に `{key}` 要素が含まれるはず（REQ-13 受け入れ基準 1）: stdout={stdout}"
        );
    }
}

/// ベースライン（無改変）フィクスチャが `fw gate` のコア 5 チェック
/// （`type_check`/`default_escape_check`/`url_validation_check`/`lint`/`test`）
/// すべてを通過することを確認する対照群
/// （`negative_cases.rs::baseline_fixture_passes_core_checks`
/// と同一方針）。後続のシナリオ回帰テストが「注入した欠陥」・「適用した
/// 改修」に起因して BLOCKED/PASS になっていることを保証する基盤であり、
/// このテストが落ちる場合はシナリオ側の失敗を環境要因と区別できない。
///
/// `policy` チェックのみ、cargo-deny の導入有無で環境ごとに挙動が変わる
/// （ファイル冒頭ドキュメント参照）。導入済み環境では PASS + 終了コード 0
/// まで検証し、未導入環境では「policy だけが failed で BLOCKED」という
/// fail-closed 契約自体を検証する。
#[test]
fn baseline_fixture_passes_gate_core_checks() {
    let project = write_scenario_project("baseline-gate", common::baseline_main_rs());
    let (code, stdout, stderr) = run_fw("gate", &[], &project);

    assert_eq!(
        check_passed(&stdout, "type_check"),
        Some(true),
        "ベースラインで type_check が失敗した（対照群が壊れている）: stdout={stdout} stderr={stderr}"
    );
    assert_eq!(
        check_passed(&stdout, "default_escape_check"),
        Some(true),
        "ベースラインで default_escape_check が失敗した: stdout={stdout}"
    );
    assert_eq!(
        check_passed(&stdout, "url_validation_check"),
        Some(true),
        "ベースラインで url_validation_check が失敗した（イシュー #401）: stdout={stdout}"
    );
    assert_eq!(
        check_passed(&stdout, "lint"),
        Some(true),
        "ベースラインで lint が失敗した: stdout={stdout}"
    );
    assert_eq!(
        check_passed(&stdout, "test"),
        Some(true),
        "ベースラインで test が失敗した: stdout={stdout}"
    );

    if cargo_deny_available() {
        assert_eq!(
            code, 0,
            "cargo-deny 導入環境ではベースラインは PASS するはず: stdout={stdout}"
        );
        assert!(
            stdout.contains("\"gate_result\":\"PASS\""),
            "stdout={stdout}"
        );
        assert_eq!(
            check_passed(&stdout, "policy"),
            Some(true),
            "stdout={stdout}"
        );
    } else {
        // cargo-deny 未導入環境（本リポジトリ CI 相当）では policy のみ
        // fail-closed で failed になり、他の 4 チェックは通過したまま
        // 全体として BLOCKED になる、という fail-closed 契約を確認する。
        assert_eq!(
            code, 1,
            "cargo-deny 未導入環境では policy の fail-closed により BLOCKED (終了コード 1) のはず: stdout={stdout}"
        );
        assert!(
            stdout.contains("\"gate_result\":\"BLOCKED\""),
            "stdout={stdout}"
        );
        assert_eq!(
            check_passed(&stdout, "policy"),
            Some(false),
            "stdout={stdout}"
        );
    }
}

// #147（TASK-13.4d, シナリオ 3「機能追加」）が追加する回帰テストモジュール。
mod scenario3_feature;
