//! SSR 性能ベンチの常設コマンド `cargo run -p xtask -- bench-ssr`（イシュー #1317。呼び出し元は `run_bench_ssr`）。
//!
//! - ワークロード（固定・CLI から差し替え不可。before/after 比較の前提を保つ）: `html > body > (header > h1) +
//!   (table#bench-table > tbody > tr×N) + (footer > p "generated N rows")`、各行 `td(連番) + td(ラベル)`。
//!   ラベル `Row <i> & "quoted" 'single' <script>alert(1)</script>` はエスケープ対象 5 文字を全て含み、既定エスケープ
//!   （REQ-1）を経由する [`fandhe_frontend_core::text`] のみで出力する（`format!` 直組みは `coding-rust.md` で禁止）。乱数なし。
//! - 計測: rows=1,000 はウォームアップ 20 + 計測 100 回、rows=10,000 は 2 + 10 回。1 反復で 2 系列を同時に得る。
//!   描画のみ（`rows*`）は [`fandhe_frontend_core::render`] の HTML 文字列化だけ、木構築込み（`with_tree_rows*`）は
//!   `page(rows)` の木構築と `render()` を [`std::time::Instant`] でミリ秒計測する。木と HTML の drop は
//!   どちらの系列にも含めない（`bench/PROTOCOL.md` §6）。`rows` と `render()` の戻り値に
//!   [`std::hint::black_box`] を通す（`bench_binding_update` と同じ対策）。
//! - 出力（stdout・JSON 1 行）: `framework` / `version`（core の実バージョン。[`resolve_core_version`] が
//!   `cargo metadata --no-deps` のみで解決しネットワークに触れない）/ `mode`（常に `"ssr"`）/
//!   `workload_schema_version`（[`WORKLOAD_SCHEMA_VERSION`]）/ `rows1k`・`rows10k`（描画のみ）/
//!   `with_tree_rows1k`・`with_tree_rows10k`（木構築込み。各系列とも `iters`/`mean_ms`/`p50_ms`/`p95_ms`/`min_ms`）/ `html_bytes_1k` / `escape_ok` / `row_count_ok` / `notes`（`profile=debug`
//!   か `profile=release`、`cfg!(debug_assertions)` で判定）。
//! - 検証（fail-closed）: `escape_ok`（1k 出力に生の `<script>alert(1)</script>` が無い）か `row_count_ok`（`<tr` が 1,000 件）が
//!   `false` なら JSON 行を出力したうえで終了コード 1（緩和手段なし）。終了コードは性能数値に依存せず CI 閾値ゲート化もしない。
//! - 回帰比較（report-only）: 任意の `--baseline <FILE>`（[`compare`] へ渡す）で
//!   `bench-ssr-compare: metric=<name> baseline=<b> current=<c> delta_pct=<±x.xx>` の行群を追加出力する。
//!   比較前に [`validate_baseline_workload`] が `framework`/`mode`/`notes`/`workload_schema_version`/各系列の `iters` の
//!   完全一致を要求し（`version` のみ版間比較を許容）、不一致は [`BenchSsrError::InvalidBaseline`] で拒否する。

use std::fmt;
use std::hint::black_box;
use std::time::Instant;

use fandhe_frontend_core::{
    el, footer, h1, header, p, render, table, tbody, td, text, tr, HtmlWriter,
};

use crate::check_dep_versions;
use crate::json::{parse, Json, JsonError};

/// rows=1,000 側のウォームアップ回数（計測に含めない）。
pub(crate) const ROWS_1K: usize = 1_000;
pub(crate) const ROWS_1K_WARMUP: usize = 20;
pub(crate) const ROWS_1K_ITERS: usize = 100;

/// rows=10,000 側のウォームアップ回数（計測に含めない）。
const ROWS_10K: usize = 10_000;
const ROWS_10K_WARMUP: usize = 2;
const ROWS_10K_ITERS: usize = 10;

/// XSS 回帰検知用の意図的なペイロード。必ず [`fandhe_frontend_core::text`]
/// （既定エスケープ経由）でのみ出力する。生の `<script>` タグとして
/// レンダリング結果に出現したら [`verify`] が `escape_ok=false` を返す。
const XSS_MARKER: &str = "<script>alert(1)</script>";

/// ワークロード定義（[`page`]/[`row`] の DOM 構造・ラベル内容・エスケープ
/// 対象文字・行数定数 [`ROWS_1K`]/[`ROWS_10K`]）と出力スキーマ
/// （[`Report::to_json_line`] のキー集合）を束ねた fingerprint。
///
/// `validate_baseline_workload` が `framework`/`mode`/`notes`/各 `iters` の個別フィールド一致に
/// 加えてこの値の完全一致を要求することで、行数・DOM 構造・ラベル内容・エスケープ対象文字集合・
/// 出力スキーマのいずれかを変更した際に、「異なるワークロードなのに `version` 以外の既存
/// フィールドが偶然一致する」ケースを機械的に遮断する。
///
/// **本モジュールのワークロード定義・出力スキーマを変更する PR は、
/// 変更内容が計測値の意味に影響しうる限り必ずこの値をインクリメントする**
/// （行数定数・[`page`]/[`row`] の DOM 構造・ラベルのフォーマット文字列・
/// [`verify`] が検証するエスケープ対象文字集合・[`Report`] のフィールド
/// 追加/削除/意味変更のいずれか）。インクリメントし忘れると、異なる
/// ワークロード間の比較が `InvalidBaseline` で拒否されず「同一ワーク
/// ロードの回帰比較」として誤って report-only 出力されてしまう。
const WORKLOAD_SCHEMA_VERSION: u32 = 3;

/// 本モジュール専用のエラー型。`cargo metadata` の失敗・baseline JSON の
/// 不正入力を fail-closed に扱う（security.md A08: 非信頼入力の防御的処理）。
#[derive(Debug)]
pub enum BenchSsrError {
    /// 実行環境起因の失敗（`cargo metadata` 失敗等）。
    Environment(String),
    /// `--baseline` ファイルの読み取り・パース・スキーマ検証失敗。
    InvalidBaseline(String),
}

impl fmt::Display for BenchSsrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BenchSsrError::Environment(msg) => write!(f, "environment error: {msg}"),
            BenchSsrError::InvalidBaseline(msg) => write!(f, "invalid baseline: {msg}"),
        }
    }
}

impl std::error::Error for BenchSsrError {}

/// 1 rows 設定の統計サマリ。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub iters: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub min_ms: f64,
}

/// `bench-ssr` の実行結果全体。[`to_json_line`](Self::to_json_line) が
/// 呼び出し元 stdout へ出力する契約形式へ整形する。
#[derive(Debug, Clone)]
pub struct Report {
    pub version: String,
    pub rows1k: Stats,
    pub rows10k: Stats,
    /// 木構築込み（`page(rows)` + `render`）の系列。Node 勢と並べる主指標。
    pub with_tree_rows1k: Stats,
    pub with_tree_rows10k: Stats,
    /// core の `HtmlWriter` 要素 API で行データの生成から書き出す系列（行ごとに `String` を割り当てる）。
    pub writer_rows1k: Stats,
    pub writer_rows10k: Stats,
    /// 行ごとの割り当てなし（`text_display` / `text_fmt`）の系列。
    pub writer_fmt_rows1k: Stats,
    pub writer_fmt_rows10k: Stats,
    pub html_bytes_1k: usize,
    pub escape_ok: bool,
    pub row_count_ok: bool,
    /// writer 系列 2 つの出力が `render(&page(rows))` とバイト一致したか。
    pub writer_identical_ok: bool,
    pub notes: String,
}

impl Report {
    /// 呼び出し元（`run_bench_ssr`）が終了コードを決める判定を、テスト可能な
    /// 純粋関数として切り出したもの。`escape_ok` かつ `row_count_ok` の
    /// 両方が真のときのみ `true`（fail-closed: どちらか一方でも偽なら偽）。
    #[must_use]
    pub fn self_check_ok(&self) -> bool {
        self.escape_ok && self.row_count_ok && self.writer_identical_ok
    }

    /// JSON 1 行へ整形する。文字列フィールド（`version`/`notes`）は
    /// [`json_escape`] で最小限のエスケープ（`"` `\` 制御文字）を通す
    /// （xtask 外部依存ゼロ方針のため `serde_json` は使わず内製）。
    #[must_use]
    pub fn to_json_line(&self) -> String {
        format!(
            "{{\"framework\":\"fandhe-frontend\",\"version\":\"{version}\",\"mode\":\"ssr\",\
             \"workload_schema_version\":{workload_schema_version},\
             \"rows1k\":{rows1k},\"rows10k\":{rows10k},\
             \"with_tree_rows1k\":{with_tree_rows1k},\"with_tree_rows10k\":{with_tree_rows10k},\
             \"writer_rows1k\":{writer_rows1k},\"writer_rows10k\":{writer_rows10k},\
             \"writer_fmt_rows1k\":{writer_fmt_rows1k},\"writer_fmt_rows10k\":{writer_fmt_rows10k},\
             \"html_bytes_1k\":{html_bytes_1k},\
             \"escape_ok\":{escape_ok},\"row_count_ok\":{row_count_ok},\
             \"writer_identical_ok\":{writer_identical_ok},\"notes\":\"{notes}\"}}",
            version = json_escape(&self.version),
            workload_schema_version = WORKLOAD_SCHEMA_VERSION,
            rows1k = stats_to_json(&self.rows1k),
            rows10k = stats_to_json(&self.rows10k),
            with_tree_rows1k = stats_to_json(&self.with_tree_rows1k),
            with_tree_rows10k = stats_to_json(&self.with_tree_rows10k),
            writer_rows1k = stats_to_json(&self.writer_rows1k),
            writer_rows10k = stats_to_json(&self.writer_rows10k),
            writer_fmt_rows1k = stats_to_json(&self.writer_fmt_rows1k),
            writer_fmt_rows10k = stats_to_json(&self.writer_fmt_rows10k),
            html_bytes_1k = self.html_bytes_1k,
            escape_ok = self.escape_ok,
            row_count_ok = self.row_count_ok,
            writer_identical_ok = self.writer_identical_ok,
            notes = json_escape(&self.notes),
        )
    }
}

fn stats_to_json(s: &Stats) -> String {
    format!(
        "{{\"iters\":{iters},\"mean_ms\":{mean_ms:.4},\"p50_ms\":{p50_ms:.4},\"p95_ms\":{p95_ms:.4},\"min_ms\":{min_ms:.4}}}",
        iters = s.iters,
        mean_ms = s.mean_ms,
        p50_ms = s.p50_ms,
        p95_ms = s.p95_ms,
        min_ms = s.min_ms,
    )
}

/// 最小限の JSON 文字列エスケープ（`"` / `\` / 制御文字）。
///
/// `version`（`cargo metadata` 由来）・`notes`（本モジュール内で組み立てる
/// 固定文字列）はいずれも本質的にエスケープ対象文字を含まない想定だが、
/// 将来のバージョン文字列変化・notes 拡張に備えて防御的に適用する
/// （security.md A08 と同じ判断軸）。
pub(crate) fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// 1 行分（`tr`）のノードを組み立てる。ラベルは既定エスケープ対象 5 文字
/// （`&` `<` `>` `"` `'`）すべてを含む意図的な XSS ペイロード混入文字列
/// （`'single'` はシングルクォートのみが未エスケープになる回帰を [`verify`] が
/// 検知するため）。必ず [`text`]（既定エスケープ経由）で出力する（`coding-rust.md`:
/// HTML 文字列の直接組み立て禁止の厳守）。
fn row(i: usize) -> fandhe_frontend_core::Node {
    let label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
    tr(
        vec![],
        vec![
            td(vec![], vec![text(i.to_string())]),
            td(vec![], vec![text(label)]),
        ],
    )
}

/// ワークロード全体（`html > body > header + table + footer`）を組み立てる。
///
/// `fandhe_frontend_core::tags` は `html`/`body` タグの専用ヘルパを持たない
/// ため、汎用 [`el`] を使う。
pub(crate) fn page(rows: usize) -> fandhe_frontend_core::Node {
    let body = el(
        "body",
        vec![],
        vec![
            header(vec![], vec![h1(vec![], vec![text("Benchmark")])]),
            table(
                vec![("id", "bench-table")],
                vec![tbody(vec![], (0..rows).map(row).collect())],
            ),
            footer(
                vec![],
                vec![p(vec![], vec![text(format!("generated {rows} rows"))])],
            ),
        ],
    );
    el("html", vec![], vec![body])
}

/// ソート済み `durations_ms` から百分位を求める（`floor(p * (n-1))` 番目）。
/// 空スライスは 0.0 を返す（呼び出し元は `iters >= 1` を保証するため実運用では
/// 到達しないが、防御的に扱う）。
pub(crate) fn percentile(sorted_ms: &[f64], p: f64) -> f64 {
    let Some(&last) = sorted_ms.last() else {
        return 0.0;
    };
    let idx = (p * (sorted_ms.len() - 1) as f64).floor() as usize;
    sorted_ms.get(idx).copied().unwrap_or(last)
}

pub(crate) fn stats_from_durations(mut durations_ms: Vec<f64>) -> Stats {
    let iters = durations_ms.len();
    // `f64` は全順序でないため `partial_cmp` の `unwrap()` は避け、
    // NaN が混入しない前提（`Instant::elapsed` 由来なので常に非負・有限）
    // でも panic しない `total_cmp` を使う。
    durations_ms.sort_by(f64::total_cmp);
    let sum: f64 = durations_ms.iter().sum();
    let mean_ms = if iters == 0 { 0.0 } else { sum / iters as f64 };
    let min_ms = durations_ms.first().copied().unwrap_or(0.0);
    Stats {
        iters,
        mean_ms,
        p50_ms: percentile(&durations_ms, 0.50),
        p95_ms: percentile(&durations_ms, 0.95),
        min_ms,
    }
}

/// writer 系列の 1 ページ分。`direct_fmt` が真なら行ごとの割り当てなし（`text_display` / `text_fmt`）。
///
/// 出力は `render(&page(rows))` と同一。容量ヒントは行数に比例した固定式で渡す。
pub(crate) fn writer_page(rows: usize, direct_fmt: bool) -> String {
    let mut w = HtmlWriter::with_capacity(rows.saturating_mul(128).saturating_add(256));
    w.element("html", &[], |w| {
        w.element("body", &[], |w| {
            w.element("header", &[], |w| {
                w.element("h1", &[], |w| w.text("Benchmark"))
            });
            w.element("table", &[("id", "bench-table")], |w| {
                w.element("tbody", &[], |w| {
                    for i in 0..rows {
                        w.element("tr", &[], |w| {
                            if direct_fmt {
                                w.element("td", &[], |w| w.text_display(i));
                                w.element("td", &[], |w| {
                                    w.text_fmt(format_args!(
                                        "Row {i} & \"quoted\" 'single' {XSS_MARKER}"
                                    ));
                                });
                            } else {
                                let num = i.to_string();
                                let label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
                                w.element("td", &[], |w| w.text(&num));
                                w.element("td", &[], |w| w.text(&label));
                            }
                        });
                    }
                });
            });
            w.element("footer", &[], |w| {
                w.element("p", &[], |w| w.text(&format!("generated {rows} rows")));
            });
        });
    });
    w.finish()
}

/// 1 rows 設定の系列別統計サマリ。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SeriesStats {
    pub(crate) render_only: Stats,
    pub(crate) with_tree: Stats,
    pub(crate) writer: Stats,
    pub(crate) writer_fmt: Stats,
}

/// `measure_rows` の結果。`html` は木経由の最終回の出力、`writer_identical` は writer 系列
/// 2 つの全反復の出力が `html` と一致したか。
pub(crate) struct RowsMeasurement {
    pub(crate) series: SeriesStats,
    pub(crate) html: String,
    pub(crate) writer_identical: bool,
}

/// `rows` 件のワークロードを `warmup` 回のウォームアップの後 `iters` 回計測する。
///
/// 1 反復で `t0`（木構築前）・`t1`（`render` 前）・`t2`（`render` 後）を取り、
/// 描画のみは `t1..t2`、木構築込みは `t0..t2` とする。同じ反復の中で writer 系列 2 つも
/// 測り、3 つの経路の実行順は反復ごとに巡回させる（順序・キャッシュ状態の偏りを避け、
/// 同一ラン内の比を取れるようにする）。出力の drop は計測外。`black_box` を入力・出力双方に通す。
pub(crate) fn measure_rows(rows: usize, warmup: usize, iters: usize) -> RowsMeasurement {
    for _ in 0..warmup {
        let node = page(black_box(rows));
        black_box(render(&node));
        black_box(writer_page(black_box(rows), false));
        black_box(writer_page(black_box(rows), true));
    }

    let mut render_only_ms = Vec::with_capacity(iters);
    let mut with_tree_ms = Vec::with_capacity(iters);
    let mut writer_ms = Vec::with_capacity(iters);
    let mut writer_fmt_ms = Vec::with_capacity(iters);
    let mut last_html = String::new();
    let mut identical = true;
    for iter in 0..iters {
        let mut tree_html = String::new();
        let mut writer_html = String::new();
        let mut writer_fmt_html = String::new();
        for slot in 0..3 {
            match (iter + slot) % 3 {
                0 => {
                    let t0 = Instant::now();
                    let node = page(black_box(rows));
                    let t1 = Instant::now();
                    let html = render(&node);
                    let t2 = Instant::now();
                    render_only_ms.push((t2 - t1).as_secs_f64() * 1000.0);
                    with_tree_ms.push((t2 - t0).as_secs_f64() * 1000.0);
                    tree_html = black_box(html);
                    drop(black_box(node));
                }
                1 => {
                    let t0 = Instant::now();
                    let html = writer_page(black_box(rows), false);
                    let t1 = Instant::now();
                    writer_ms.push((t1 - t0).as_secs_f64() * 1000.0);
                    writer_html = black_box(html);
                }
                _ => {
                    let t0 = Instant::now();
                    let html = writer_page(black_box(rows), true);
                    let t1 = Instant::now();
                    writer_fmt_ms.push((t1 - t0).as_secs_f64() * 1000.0);
                    writer_fmt_html = black_box(html);
                }
            }
        }
        identical &= writer_html == tree_html && writer_fmt_html == tree_html;
        last_html = tree_html;
    }

    RowsMeasurement {
        series: SeriesStats {
            render_only: stats_from_durations(render_only_ms),
            with_tree: stats_from_durations(with_tree_ms),
            writer: stats_from_durations(writer_ms),
            writer_fmt: stats_from_durations(writer_fmt_ms),
        },
        html: last_html,
        writer_identical: identical,
    }
}

/// 検証結果 `(escape_ok, row_count_ok)` を返す。
///
/// - `escape_ok`: 各行のラベル（[`row`] が組み立てる
///   `"Row {i} & \"quoted\" 'single' <script>alert(1)</script>"`）が、独立に組み立てた
///   エスケープ済みリテラル `"Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27;
///   &lt;script&gt;alert(1)&lt;/script&gt;"` と `0..expected_rows` の全行で完全一致し、かつ
///   未エスケープの生ラベルが出力中に存在しないことを検証する（既定エスケープ回帰の検知、REQ-1）。
///   - 期待値は [`fandhe_frontend_core::escape_html`] を呼ばず固定リテラルとして組み立てる。
///     検証対象と同じ関数で期待値を作ると、`escape_html` が `<` をエスケープしなくなっても
///     実際の HTML と期待値が同じ未エスケープ文字列に揃い、生の `<script>` 混入を見逃す。
///   - 完全一致にするのは、生の `XSS_MARKER` 不在のみを見る部分一致では `&`/`"` だけ、あるいは
///     開始タグと終了タグの一方だけが未エスケープという部分回帰がすり抜けるため。
///     5 対象文字のどれか 1 つでも崩れれば不一致になる。
///   - `verify` は計測ループの外（`run`）から 1 回だけ呼ばれるため、行数分のループ・
///     文字列確保のコストは許容できる。
/// - `row_count_ok`: `<tr` の出現回数が `expected_rows` と一致すること
pub(crate) fn verify(html: &str, expected_rows: usize) -> (bool, bool) {
    let escape_ok = (0..expected_rows).all(|i| {
        // 検証対象（`row`/`render`）が経由する `escape_html` を呼ばず、
        // 期待するエスケープ済み文字列を独立したリテラルとして組み立てる。
        let expected_label = format!(
            "Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;"
        );
        // 未エスケープの生ラベルが紛れ込んでいないことも併せて検証する
        // （部分的な回帰の見逃し防止）。
        let raw_label = format!("Row {i} & \"quoted\" 'single' {XSS_MARKER}");
        html.contains(&expected_label) && !html.contains(&raw_label)
    });
    let row_count_ok = html.matches("<tr").count() == expected_rows;
    (escape_ok, row_count_ok)
}

/// `cargo metadata --no-deps` のみで `fandhe-frontend-core` の実バージョンを
/// 解決する（ネットワークアクセスなし）。`check_dep_versions` モジュールの
/// 既存実装を再利用し、新規の cargo metadata 呼び出し経路を増やさない。
pub fn resolve_core_version() -> Result<String, BenchSsrError> {
    let (_workspace_root, members) = check_dep_versions::workspace_packages_from_cargo_metadata()
        .map_err(|e| {
        BenchSsrError::Environment(format!(
            "failed to resolve fandhe-frontend-core version via cargo metadata: {e}"
        ))
    })?;
    members
        .into_iter()
        .find(|m| m.name == "fandhe-frontend-core")
        .map(|m| m.version)
        .ok_or_else(|| {
            BenchSsrError::Environment(
                "fandhe-frontend-core not found in `cargo metadata --no-deps` workspace members"
                    .to_string(),
            )
        })
}

/// 全計測を実行し [`Report`] を組み立てる。
///
/// `version` は呼び出し元（`run_bench_ssr`）が [`resolve_core_version`] で
/// 解決した値を渡す（本関数自体は cargo プロセスを起動しない）。
#[must_use]
pub fn run(version: String) -> Report {
    let m1k = measure_rows(ROWS_1K, ROWS_1K_WARMUP, ROWS_1K_ITERS);
    let m10k = measure_rows(ROWS_10K, ROWS_10K_WARMUP, ROWS_10K_ITERS);
    let (series_1k, html_1k) = (m1k.series, m1k.html);
    let series_10k = m10k.series;

    let (escape_ok, row_count_ok) = verify(&html_1k, ROWS_1K);

    Report {
        version,
        rows1k: series_1k.render_only,
        rows10k: series_10k.render_only,
        with_tree_rows1k: series_1k.with_tree,
        with_tree_rows10k: series_10k.with_tree,
        writer_rows1k: series_1k.writer,
        writer_rows10k: series_10k.writer,
        writer_fmt_rows1k: series_1k.writer_fmt,
        writer_fmt_rows10k: series_10k.writer_fmt,
        html_bytes_1k: html_1k.len(),
        escape_ok,
        row_count_ok,
        writer_identical_ok: m1k.writer_identical && m10k.writer_identical,
        notes: format!(
            "profile={}",
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        ),
    }
}

/// `--baseline` で渡された過去の JSON 1 行出力と `current` を比較し、
/// `bench-ssr-compare: metric=<name> baseline=<b> current=<c> delta_pct=<±x.xx>`
/// の行群を返す（report-only、判定なし）。
///
/// パース失敗・必須キー欠落は [`BenchSsrError::InvalidBaseline`]
/// として fail-closed に扱う（非信頼入力、security.md A08）。
///
/// 数値比較の**前**に [`validate_baseline_workload`] で識別・構成フィールド
/// （`framework`/`mode`/`notes`〔ビルドプロファイル〕/`workload_schema_version`〔ワークロード定義・
/// 出力スキーマの fingerprint〕/ 各 `iters`）が `current` と一致することを検証する。
/// 異なるワークロード・ビルドプロファイル間の意味のない比較を「同一ワークロードの回帰比較」
/// として出力しないため。`version` のみバージョン差分比較を意図的に許容する例外として除外する。
pub fn compare(current: &Report, baseline_json: &str) -> Result<Vec<String>, BenchSsrError> {
    let root = parse(baseline_json).map_err(|e: JsonError| {
        BenchSsrError::InvalidBaseline(format!("failed to parse baseline JSON: {e}"))
    })?;

    validate_baseline_workload(current, &root)?;

    let mut metrics: Vec<(String, f64)> = Vec::new();
    for (name, stats) in [
        ("rows1k", &current.rows1k),
        ("rows10k", &current.rows10k),
        ("with_tree_rows1k", &current.with_tree_rows1k),
        ("with_tree_rows10k", &current.with_tree_rows10k),
        ("writer_rows1k", &current.writer_rows1k),
        ("writer_rows10k", &current.writer_rows10k),
        ("writer_fmt_rows1k", &current.writer_fmt_rows1k),
        ("writer_fmt_rows10k", &current.writer_fmt_rows10k),
    ] {
        metrics.push((format!("{name}.mean_ms"), stats.mean_ms));
        metrics.push((format!("{name}.p50_ms"), stats.p50_ms));
        metrics.push((format!("{name}.p95_ms"), stats.p95_ms));
        metrics.push((format!("{name}.min_ms"), stats.min_ms));
    }
    metrics.push(("html_bytes_1k".to_string(), current.html_bytes_1k as f64));

    let mut lines = Vec::new();
    for (metric, current_value) in metrics.iter().map(|(m, v)| (m.as_str(), *v)) {
        let baseline_value = lookup_metric(&root, metric)?;
        let delta_pct = if baseline_value == 0.0 {
            // 0 除算を避ける。基準値が 0 の場合、変化率は定義できないため
            // 0.00 として報告する（report-only であり判定に使わないため
            // 安全側に倒す実装単純化）。
            0.0
        } else {
            (current_value - baseline_value) / baseline_value * 100.0
        };
        lines.push(format!(
            "bench-ssr-compare: metric={metric} baseline={baseline_value:.4} current={current_value:.4} delta_pct={delta_pct:+.2}"
        ));
    }

    Ok(lines)
}

/// baseline JSON が `current` と「同一ワークロード」であることを検証する
/// （[`compare`] が数値比較を行う前の必須スキーマ検証）。
///
/// `to_json_line`（[`Report::to_json_line`]）が出力する `framework`（常に
/// `"fandhe-frontend"`）・`mode`（常に `"ssr"`）に加え、[`Report`] が保持する
/// `notes`（ビルドプロファイル `profile=debug`/`profile=release`）・
/// `rows*.iters`/`with_tree_rows*.iters`（本モジュール内で固定される計測回数）・
/// `workload_schema_version`（[`WORKLOAD_SCHEMA_VERSION`]。行数・DOM 構造・
/// ラベル内容・エスケープ対象文字集合・出力スキーマの fingerprint で、個別フィールドの
/// 一致検証では検知できないワークロード変更を遮断する）の完全一致を要求する。
/// **`version` のみ例外**とし検証対象に含めない（`fandhe-frontend-core` のバージョン間比較を
/// 意図的に許容するため、モジュール冒頭の設計判断どおり）。1 つでも不一致・欠落・型不一致が
/// あれば [`BenchSsrError::InvalidBaseline`] として fail-closed に拒否する（debug baseline と
/// release current のような異なるビルドプロファイル間の比較を通さない）。
fn validate_baseline_workload(current: &Report, root: &Json) -> Result<(), BenchSsrError> {
    lookup_str_exact(root, "framework", "fandhe-frontend")?;
    lookup_str_exact(root, "mode", "ssr")?;
    lookup_str_exact(root, "notes", &current.notes)?;
    // ワークロード定義（DOM 構造・ラベル内容・エスケープ対象文字集合・
    // 出力スキーマ）の fingerprint。個別フィールドの一致検証だけでは
    // 検知できない「異なるワークロードなのに他フィールドが偶然一致する」
    // ケースを遮断する（[`WORKLOAD_SCHEMA_VERSION`] rustdoc 参照）。
    lookup_usize_exact(
        root,
        "workload_schema_version",
        WORKLOAD_SCHEMA_VERSION as usize,
    )?;
    lookup_usize_exact(root, "rows1k.iters", current.rows1k.iters)?;
    lookup_usize_exact(root, "rows10k.iters", current.rows10k.iters)?;
    lookup_usize_exact(
        root,
        "with_tree_rows1k.iters",
        current.with_tree_rows1k.iters,
    )?;
    lookup_usize_exact(
        root,
        "with_tree_rows10k.iters",
        current.with_tree_rows10k.iters,
    )?;
    lookup_usize_exact(root, "writer_rows1k.iters", current.writer_rows1k.iters)?;
    lookup_usize_exact(root, "writer_rows10k.iters", current.writer_rows10k.iters)?;
    lookup_usize_exact(
        root,
        "writer_fmt_rows1k.iters",
        current.writer_fmt_rows1k.iters,
    )?;
    lookup_usize_exact(
        root,
        "writer_fmt_rows10k.iters",
        current.writer_fmt_rows10k.iters,
    )?;
    Ok(())
}

/// `root` から `dotted_path` の文字列値を引き、`expected` と完全一致するか
/// 検証する。欠落・型不一致・不一致はすべて
/// [`BenchSsrError::InvalidBaseline`] とする（[`validate_baseline_workload`]
/// 専用のヘルパ）。
fn lookup_str_exact(root: &Json, dotted_path: &str, expected: &str) -> Result<(), BenchSsrError> {
    let value = lookup_json(root, dotted_path)?;
    match value.as_str() {
        Some(s) if s == expected => Ok(()),
        Some(s) => Err(BenchSsrError::InvalidBaseline(format!(
            "baseline JSON value at `{dotted_path}` (`{s}`) does not match current (`{expected}`); refusing to compare incompatible workloads"
        ))),
        None => Err(BenchSsrError::InvalidBaseline(format!(
            "baseline JSON value at `{dotted_path}` is not a string"
        ))),
    }
}

/// `root` から `dotted_path` の数値値を引き、`expected`（`usize`）と
/// 完全一致するか検証する（[`validate_baseline_workload`] 専用のヘルパ）。
fn lookup_usize_exact(
    root: &Json,
    dotted_path: &str,
    expected: usize,
) -> Result<(), BenchSsrError> {
    let value = lookup_json(root, dotted_path)?;
    match value {
        Json::Number(n) if *n == expected as f64 => Ok(()),
        Json::Number(n) => Err(BenchSsrError::InvalidBaseline(format!(
            "baseline JSON value at `{dotted_path}` (`{n}`) does not match current (`{expected}`); refusing to compare incompatible workloads"
        ))),
        _ => Err(BenchSsrError::InvalidBaseline(format!(
            "baseline JSON value at `{dotted_path}` is not a number"
        ))),
    }
}

/// `root`（baseline JSON のトップレベルオブジェクト）から `"rows1k.iters"`
/// のようなドット区切りパスで値を引く。キー欠落は
/// [`BenchSsrError::InvalidBaseline`] とする（[`lookup_metric`] とパス解決
/// ロジックを共有するが、戻り値が数値以外もありうるため型を分けている）。
fn lookup_json<'a>(root: &'a Json, dotted_path: &str) -> Result<&'a Json, BenchSsrError> {
    let mut current = root;
    for key in dotted_path.split('.') {
        current = current.get(key).ok_or_else(|| {
            BenchSsrError::InvalidBaseline(format!(
                "baseline JSON is missing key `{key}` (path `{dotted_path}`)"
            ))
        })?;
    }
    Ok(current)
}

/// `root`（baseline JSON のトップレベルオブジェクト）から `"rows1k.mean_ms"`
/// のようなドット区切りパスで数値を引く。キー欠落・型不一致は
/// [`BenchSsrError::InvalidBaseline`] とする。
fn lookup_metric(root: &Json, dotted_path: &str) -> Result<f64, BenchSsrError> {
    match lookup_json(root, dotted_path)? {
        Json::Number(n) => Ok(*n),
        _ => Err(BenchSsrError::InvalidBaseline(format!(
            "baseline JSON value at `{dotted_path}` is not a number"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ST: Stats = Stats {
        iters: 1,
        mean_ms: 1.0,
        p50_ms: 1.0,
        p95_ms: 1.0,
        min_ms: 1.0,
    };

    #[test]
    fn percentile_matches_known_vectors() {
        // n=5, 0-indexed: [10,20,30,40,50]
        let sorted = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        // p50: floor(0.50*4)=2 -> 30.0
        assert_eq!(percentile(&sorted, 0.50), 30.0);
        // p95: floor(0.95*4)=3 -> 40.0
        assert_eq!(percentile(&sorted, 0.95), 40.0);
        // p0: floor(0*4)=0 -> 10.0
        assert_eq!(percentile(&sorted, 0.0), 10.0);
    }

    #[test]
    fn percentile_of_empty_slice_is_zero() {
        assert_eq!(percentile(&[], 0.50), 0.0);
    }

    #[test]
    fn stats_from_durations_computes_mean_min_and_percentiles() {
        let durations = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let stats = stats_from_durations(durations);
        assert_eq!(stats.iters, 5);
        assert_eq!(stats.mean_ms, 30.0);
        assert_eq!(stats.min_ms, 10.0);
        assert_eq!(stats.p50_ms, 30.0);
        assert_eq!(stats.p95_ms, 40.0);
    }

    #[test]
    fn verify_detects_escaped_payload_as_ok() {
        // text() 経由でエスケープ済みの HTML（実際の render() 出力を模す）。
        let html = "<tr><td>0</td><td>Row 0 &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;</td></tr>";
        let (escape_ok, row_count_ok) = verify(html, 1);
        assert!(escape_ok, "エスケープ済み出力は escape_ok=true のはず");
        assert!(row_count_ok, "<tr 1 件と rows=1 が一致するはず");
    }

    #[test]
    fn verify_detects_unescaped_payload_as_not_ok() {
        let html =
            "<tr><td>0</td><td>Row 0 & \"quoted\" 'single' <script>alert(1)</script></td></tr>";
        let (escape_ok, _row_count_ok) = verify(html, 1);
        assert!(
            !escape_ok,
            "生の <script>alert(1)</script> 混入は escape_ok=false のはず"
        );
    }

    #[test]
    fn verify_detects_partial_ampersand_and_quote_escape_regression_as_not_ok() {
        // `<` `>` は正しくエスケープされているが `&`/`"` のみ未エスケープに
        // 壊れたケース（生の XSS_MARKER 不在のみを見る実装だと escape_ok=true と
        // 誤判定する部分回帰）。
        let html = "<tr><td>0</td><td>Row 0 & \"quoted\" &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;</td></tr>";
        let (escape_ok, _row_count_ok) = verify(html, 1);
        assert!(
            !escape_ok,
            "& / \" のみ未エスケープの部分回帰は escape_ok=false のはず"
        );
    }

    #[test]
    fn verify_detects_one_sided_tag_escape_regression_as_not_ok() {
        // 開始タグ `<script>` のみ未エスケープで終了タグ `</script>` は
        // エスケープ済みという非対称な部分回帰。
        let html = "<tr><td>0</td><td>Row 0 &amp; &quot;quoted&quot; &#x27;single&#x27; <script>alert(1)&lt;/script&gt;</td></tr>";
        let (escape_ok, _row_count_ok) = verify(html, 1);
        assert!(
            !escape_ok,
            "開始タグのみ未エスケープの部分回帰は escape_ok=false のはず"
        );
    }

    #[test]
    fn verify_detects_single_quote_only_escape_regression_as_not_ok() {
        // `&`/`<`/`>`/`"` は正しくエスケープされているが `'` のみ
        // `&#x27;` へ変換されず未エスケープのまま残るケース
        // （シングルクォートのみの回帰を escape_ok=true で見逃さない）。
        let html = "<tr><td>0</td><td>Row 0 &amp; &quot;quoted&quot; 'single' &lt;script&gt;alert(1)&lt;/script&gt;</td></tr>";
        let (escape_ok, _row_count_ok) = verify(html, 1);
        assert!(
            !escape_ok,
            "' のみ未エスケープの部分回帰は escape_ok=false のはず"
        );
    }

    #[test]
    fn verify_detects_row_count_mismatch() {
        let html = "<tr></tr><tr></tr>";
        let (_escape_ok, row_count_ok) = verify(html, 3);
        assert!(!row_count_ok, "<tr 2 件と rows=3 の不一致を検知するはず");
    }

    #[test]
    fn page_renders_expected_row_count_and_escapes_payload() {
        let html = render(&page(5));
        let (escape_ok, row_count_ok) = verify(&html, 5);
        assert!(escape_ok);
        assert!(row_count_ok);
        assert!(html.starts_with("<html><body>"));
        assert!(html.contains("generated 5 rows"));
        assert!(html.contains(r#"id="bench-table""#));
    }

    #[test]
    fn report_to_json_line_round_trips_through_json_parse_with_expected_keys() {
        let report = Report {
            version: "0.2.0".to_string(),
            rows1k: Stats {
                iters: 100,
                mean_ms: 1.2345,
                p50_ms: 1.1,
                p95_ms: 1.9,
                min_ms: 0.9,
            },
            rows10k: Stats {
                iters: 10,
                mean_ms: 12.345,
                p50_ms: 11.1,
                p95_ms: 19.9,
                min_ms: 9.9,
            },
            with_tree_rows1k: Stats {
                iters: 100,
                mean_ms: 2.5,
                p50_ms: 2.4,
                p95_ms: 3.0,
                min_ms: 2.0,
            },
            with_tree_rows10k: Stats {
                iters: 10,
                mean_ms: 25.0,
                p50_ms: 24.0,
                p95_ms: 30.0,
                min_ms: 20.0,
            },
            writer_rows1k: ST,
            writer_rows10k: ST,
            writer_fmt_rows1k: ST,
            writer_fmt_rows10k: ST,
            html_bytes_1k: 123_456,
            escape_ok: true,
            row_count_ok: true,
            writer_identical_ok: true,
            notes: "profile=debug".to_string(),
        };
        let line = report.to_json_line();
        let parsed = parse(&line).expect("to_json_line の出力は有効な JSON のはず");

        assert_eq!(
            parsed.get("framework").and_then(Json::as_str),
            Some("fandhe-frontend")
        );
        assert_eq!(parsed.get("version").and_then(Json::as_str), Some("0.2.0"));
        assert_eq!(parsed.get("mode").and_then(Json::as_str), Some("ssr"));
        assert!(matches!(
            parsed.get("workload_schema_version"),
            Some(Json::Number(n)) if *n == WORKLOAD_SCHEMA_VERSION as f64
        ));
        assert!(matches!(
            parsed.get("rows1k").and_then(|v| v.get("iters")),
            Some(Json::Number(n)) if *n == 100.0
        ));
        assert!(matches!(
            parsed.get("rows10k").and_then(|v| v.get("mean_ms")),
            Some(Json::Number(_))
        ));
        assert!(matches!(
            parsed.get("with_tree_rows1k").and_then(|v| v.get("iters")),
            Some(Json::Number(n)) if *n == 100.0
        ));
        assert!(matches!(
            parsed
                .get("with_tree_rows10k")
                .and_then(|v| v.get("p95_ms")),
            Some(Json::Number(_))
        ));
        assert!(matches!(
            parsed.get("html_bytes_1k"),
            Some(Json::Number(n)) if *n == 123_456.0
        ));
        assert!(matches!(parsed.get("escape_ok"), Some(Json::Bool(true))));
        assert!(matches!(parsed.get("row_count_ok"), Some(Json::Bool(true))));
        assert_eq!(
            parsed.get("notes").and_then(Json::as_str),
            Some("profile=debug")
        );
    }

    #[test]
    fn json_escape_handles_quotes_backslashes_and_control_chars() {
        assert_eq!(json_escape(r#"a"b\c"#), r#"a\"b\\c"#);
        assert_eq!(json_escape("a\nb"), "a\\nb");
    }

    fn sample_report() -> Report {
        Report {
            version: "0.2.0".to_string(),
            rows1k: Stats {
                iters: 100,
                mean_ms: 10.0,
                p50_ms: 9.0,
                p95_ms: 15.0,
                min_ms: 8.0,
            },
            rows10k: Stats {
                iters: 10,
                mean_ms: 100.0,
                p50_ms: 90.0,
                p95_ms: 150.0,
                min_ms: 80.0,
            },
            with_tree_rows1k: Stats {
                iters: 100,
                mean_ms: 20.0,
                p50_ms: 18.0,
                p95_ms: 30.0,
                min_ms: 16.0,
            },
            with_tree_rows10k: Stats {
                iters: 10,
                mean_ms: 200.0,
                p50_ms: 180.0,
                p95_ms: 300.0,
                min_ms: 160.0,
            },
            writer_rows1k: ST,
            writer_rows10k: ST,
            writer_fmt_rows1k: ST,
            writer_fmt_rows10k: ST,
            html_bytes_1k: 1000,
            escape_ok: true,
            row_count_ok: true,
            writer_identical_ok: true,
            notes: "profile=release".to_string(),
        }
    }

    #[test]
    fn compare_reports_all_thirty_three_metrics_with_delta() {
        let current = sample_report();
        let baseline = current.to_json_line();
        let lines =
            compare(&current, &baseline).expect("baseline は自分自身の出力なので成功するはず");
        assert_eq!(lines.len(), 33);
        for line in &lines {
            assert!(line.starts_with("bench-ssr-compare: metric="));
            assert!(line.contains("delta_pct=+0.00") || line.contains("delta_pct=-0.00"));
        }
    }

    #[test]
    fn compare_includes_with_tree_metrics() {
        let current = sample_report();
        let lines = compare(&current, &current.to_json_line()).expect("成功するはず");
        for metric in ["with_tree_rows1k.p50_ms", "with_tree_rows10k.p95_ms"] {
            assert!(
                lines
                    .iter()
                    .any(|l| l.contains(&format!("metric={metric} "))),
                "{metric} の行があるはず: {lines:?}"
            );
        }
    }

    #[test]
    fn compare_rejects_mismatched_with_tree_iters() {
        let current = sample_report();
        let mut baseline_report = sample_report();
        baseline_report.with_tree_rows1k.iters = 50;
        let err = compare(&current, &baseline_report.to_json_line())
            .expect_err("with_tree_rows1k.iters 不一致は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_includes_writer_metrics_and_rejects_writer_iters_mismatch() {
        let current = sample_report();
        let lines = compare(&current, &current.to_json_line()).expect("成功するはず");
        for metric in ["writer_rows1k.mean_ms", "writer_fmt_rows10k.min_ms"] {
            assert!(
                lines
                    .iter()
                    .any(|l| l.contains(&format!("metric={metric} "))),
                "{metric} の行があるはず: {lines:?}"
            );
        }
        let mut baseline_report = sample_report();
        baseline_report.writer_fmt_rows10k.iters = 50;
        let err = compare(&current, &baseline_report.to_json_line())
            .expect_err("writer_fmt_rows10k.iters 不一致は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_v1_baseline_without_with_tree_keys() {
        let current = sample_report();
        let baseline = r#"{"framework":"fandhe-frontend","version":"0.2.0","mode":"ssr","workload_schema_version":1,"rows1k":{"iters":100,"mean_ms":1.0,"p50_ms":1.0,"p95_ms":1.0,"min_ms":1.0},"rows10k":{"iters":10,"mean_ms":1.0,"p50_ms":1.0,"p95_ms":1.0,"min_ms":1.0},"html_bytes_1k":1000,"escape_ok":true,"row_count_ok":true,"notes":"profile=release"}"#;
        let err = compare(&current, baseline).expect_err("v1 baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn measure_rows_reports_both_series_with_same_iters() {
        let m = measure_rows(5, 0, 3);
        let (series, html) = (m.series, m.html);
        assert!(m.writer_identical);
        assert_eq!(series.writer.iters, 3);
        assert_eq!(series.writer_fmt.iters, 3);
        assert_eq!(series.render_only.iters, 3);
        assert_eq!(series.with_tree.iters, 3);
        // 同一反復内で t2-t0 >= t2-t1 のため、合計は木構築込みが描画のみ以上になる。
        assert!(series.with_tree.mean_ms >= series.render_only.mean_ms);
        assert_eq!(verify(&html, 5), (true, true));
    }

    #[test]
    fn compare_computes_nonzero_delta_pct() {
        let mut current = sample_report();
        current.rows1k.mean_ms = 11.0;
        let mut baseline_report = sample_report();
        baseline_report.rows1k.mean_ms = 10.0;
        let baseline = baseline_report.to_json_line();
        let lines = compare(&current, &baseline).expect("パース成功するはず");
        let mean_line = lines
            .iter()
            .find(|l| l.contains("metric=rows1k.mean_ms"))
            .expect("rows1k.mean_ms の行があるはず");
        assert!(
            mean_line.contains("delta_pct=+10.00"),
            "10.0 -> 11.0 は +10.00% のはず: {mean_line}"
        );
    }

    #[test]
    fn compare_rejects_invalid_json_baseline() {
        let current = sample_report();
        let err = compare(&current, "not json").expect_err("不正 JSON は失敗するはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_baseline_missing_required_key() {
        let current = sample_report();
        let err = compare(&current, "{}").expect_err("必須キー欠落は失敗するはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_allows_version_mismatch() {
        // `version` はバージョン間比較を意図的に許容する唯一の例外
        // （モジュール冒頭の設計判断・`validate_baseline_workload` 参照）。
        let current = sample_report();
        let mut baseline_report = sample_report();
        baseline_report.version = "0.1.0".to_string();
        let baseline = baseline_report.to_json_line();
        let lines =
            compare(&current, &baseline).expect("version のみの不一致は許容され成功するはず");
        assert_eq!(lines.len(), 33);
    }

    #[test]
    fn compare_rejects_mismatched_build_profile() {
        // debug baseline と release current のような異なるビルドプロファイル間比較を
        // 拒否する（`notes` フィールド）。
        let current = sample_report(); // notes = "profile=release"
        let mut baseline_report = sample_report();
        baseline_report.notes = "profile=debug".to_string();
        let baseline = baseline_report.to_json_line();
        let err = compare(&current, &baseline)
            .expect_err("異なるビルドプロファイルの baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_mismatched_framework() {
        let current = sample_report();
        let baseline = current.to_json_line().replace(
            "\"framework\":\"fandhe-frontend\"",
            "\"framework\":\"other\"",
        );
        let err =
            compare(&current, &baseline).expect_err("framework 不一致の baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_mismatched_mode() {
        let current = sample_report();
        let baseline = current
            .to_json_line()
            .replace("\"mode\":\"ssr\"", "\"mode\":\"csr\"");
        let err =
            compare(&current, &baseline).expect_err("mode 不一致の baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_mismatched_workload_schema_version() {
        // 行数・DOM 構造・ラベル内容・エスケープ対象などのワークロード変更は
        // `framework`/`mode`/`notes`/`iters` だけでは検知できないため、独立した
        // fingerprint フィールドで不一致を検知できることを確認する。
        let current = sample_report();
        let baseline = current.to_json_line().replace(
            &format!("\"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION}"),
            "\"workload_schema_version\":999999",
        );
        let err = compare(&current, &baseline)
            .expect_err("workload_schema_version 不一致の baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_baseline_missing_workload_schema_version() {
        // 旧バージョン（本フィールド導入前）の baseline JSON はキー欠落と
        // なり、`{}` 同様に fail-closed で拒否されるはず（古い baseline との
        // 意図しない比較を防ぐ）。
        let current = sample_report();
        let baseline = current.to_json_line().replace(
            &format!(",\"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION}"),
            "",
        );
        let err = compare(&current, &baseline)
            .expect_err("workload_schema_version 欠落の baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    #[test]
    fn compare_rejects_mismatched_iters() {
        // 同一ワークロード保証の一部（計測回数が異なれば統計的性質が
        // 異なり、単純な数値比較は意味を持たない）。
        let current = sample_report(); // rows1k.iters = 100
        let mut baseline_report = sample_report();
        baseline_report.rows1k.iters = 50;
        let baseline = baseline_report.to_json_line();
        let err = compare(&current, &baseline)
            .expect_err("rows1k.iters 不一致の baseline は拒否されるはず");
        assert!(matches!(err, BenchSsrError::InvalidBaseline(_)));
    }

    // `run_bench_ssr`（xtask/src/main.rs）の終了コード分岐は
    // `Report::self_check_ok()` の戻り値のみを見て決まる。CLI 契約テスト
    // （`tests/cli_bench_ssr.rs`）は現実の render() 出力が常に PASS になる
    // ため「false のとき終了コード非 0」という fail-closed 分岐そのものは
    // 通過できない（`if` を反転させても既存テストは全て通ってしまう）。
    // ここで合成 Report を使い、判定関数自体を直接検証する。
    #[test]
    fn self_check_ok_is_true_only_when_both_checks_pass() {
        let mut report = sample_report();
        assert!(report.self_check_ok());

        report.escape_ok = false;
        assert!(!report.self_check_ok());

        report.escape_ok = true;
        report.row_count_ok = false;
        assert!(!report.self_check_ok());

        report.escape_ok = false;
        report.row_count_ok = false;
        assert!(!report.self_check_ok());

        let mut report = sample_report();
        report.writer_identical_ok = false;
        assert!(!report.self_check_ok());
    }
}
