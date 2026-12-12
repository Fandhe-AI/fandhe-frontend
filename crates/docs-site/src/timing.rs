//! docs サイトビルドの工程別時間計測（オプトイン）。
//!
//! - 有効化: [`crate::build::build_site_timed`] を呼ぶ（バイナリは環境変数
//!   `FANDHE_DOCS_SITE_TIMINGS=1`）。通常の `build_site*` は計測せず、生成物は不変。
//! - 出力: [`BuildTimings::to_json_line`] の平坦な JSON 1 行（数値と固定文字列のみ）。
//! - 契約: ハイライトの時間は `highlight_ms` へ排他的に集計する（他工程から差し引く）。
//!   `render_only_ms_est` は書き出し後の計測専用パスによる推定値で、total には含めない。
//! - 前提: `generate_pages` は並列だが他工程は逐次。ハイライト積算は thread-local で `PageTree` 工程に属する。

use std::cell::Cell;
use std::time::{Duration, Instant};

/// 計測する工程。
#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Setup,
    ReadSources,
    Markdown,
    PageTree,
    SearchIndex,
    Stylesheets,
    Linkcheck,
    GeneratePages,
    AssetsWrite,
}

/// 工程別の計測結果（ms 単位は JSON 出力時に変換する）。
#[derive(Clone, Debug, Default)]
pub struct BuildTimings {
    pub pages: usize,
    pub redirects: usize,
    pub assets: usize,
    pub setup: Duration,
    pub read_sources: Duration,
    pub markdown: Duration,
    pub highlight: Duration,
    pub page_tree: Duration,
    pub search_index: Duration,
    pub stylesheets: Duration,
    pub linkcheck: Duration,
    pub generate_pages: Duration,
    pub assets_write: Duration,
    pub total: Duration,
    pub render_only_est: Duration,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

impl BuildTimings {
    fn phases_sum(&self) -> Duration {
        self.setup
            + self.read_sources
            + self.markdown
            + self.highlight
            + self.page_tree
            + self.search_index
            + self.stylesheets
            + self.linkcheck
            + self.generate_pages
            + self.assets_write
    }

    /// 工程の合計と `total` の残差（0 未満は 0）。
    pub fn other(&self) -> Duration {
        self.total.saturating_sub(self.phases_sum())
    }

    /// `generate_pages` のうち描画以外（書き出し）の推定値。
    ///
    /// `generate_pages` は並列実行で `render_only_est` は逐次の推定のため、差は 0 へ飽和し得る。
    /// 前後比較には `generate_pages` と `total` を使う。
    pub fn write_est(&self) -> Duration {
        self.generate_pages.saturating_sub(self.render_only_est)
    }

    /// `generate_pages` が `total` に占める割合。
    pub fn render_write_share(&self) -> f64 {
        if self.total.is_zero() {
            0.0
        } else {
            self.generate_pages.as_secs_f64() / self.total.as_secs_f64()
        }
    }

    /// 平坦な JSON 1 行。パス・ホスト名など入力由来の文字列は含めない。
    pub fn to_json_line(&self) -> String {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        let f = |k: &str, d: Duration| format!("\"{k}\":{:.3}", ms(d));
        let fields = [
            f("setup_ms", self.setup),
            f("read_sources_ms", self.read_sources),
            f("markdown_ms", self.markdown),
            f("highlight_ms", self.highlight),
            f("page_tree_ms", self.page_tree),
            f("search_index_ms", self.search_index),
            f("stylesheets_ms", self.stylesheets),
            f("linkcheck_ms", self.linkcheck),
            f("generate_pages_ms", self.generate_pages),
            f("assets_write_ms", self.assets_write),
            f("other_ms", self.other()),
            f("total_ms", self.total),
            f("render_only_ms_est", self.render_only_est),
            f("write_ms_est", self.write_est()),
            format!("\"render_write_share\":{:.4}", self.render_write_share()),
        ];
        format!(
            "{{\"kind\":\"docs-site-build-timings\",\"schema_version\":1,\"profile\":\"{profile}\",\"pages\":{},\"redirects\":{},\"assets\":{},{}}}",
            self.pages,
            self.redirects,
            self.assets,
            fields.join(",")
        )
    }
}

thread_local! {
    static HIGHLIGHT: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// ハイライト積算を有効にする RAII ガード（drop で元の状態へ戻す）。
pub(crate) struct HighlightScope {
    prev: Option<Duration>,
}

impl HighlightScope {
    pub(crate) fn enter() -> Self {
        Self {
            prev: HIGHLIGHT.with(|c| c.replace(Some(Duration::ZERO))),
        }
    }
}

impl Drop for HighlightScope {
    fn drop(&mut self) {
        HIGHLIGHT.with(|c| c.set(self.prev));
    }
}

/// ハイライト積算が有効か。
pub(crate) fn highlight_active() -> bool {
    HIGHLIGHT.with(|c| c.get().is_some())
}

/// 有効な間だけハイライト時間を加算する（無効時は no-op）。
pub(crate) fn highlight_add(d: Duration) {
    HIGHLIGHT.with(|c| {
        if let Some(cur) = c.get() {
            c.set(Some(cur + d));
        }
    });
}

fn highlight_total() -> Duration {
    HIGHLIGHT.with(|c| c.get().unwrap_or_default())
}

/// 工程境界で経過時間を積算するタイマー。無効時は `Instant::now()` も呼ばない。
pub(crate) struct PhaseTimer {
    inner: Option<Inner>,
}

struct Inner {
    t: BuildTimings,
    start: Instant,
    last: Instant,
    hl_seen: Duration,
}

impl PhaseTimer {
    pub(crate) fn disabled() -> Self {
        Self { inner: None }
    }

    pub(crate) fn enabled() -> Self {
        let now = Instant::now();
        Self {
            inner: Some(Inner {
                t: BuildTimings::default(),
                start: now,
                last: now,
                hl_seen: highlight_total(),
            }),
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.inner.is_some()
    }

    /// 直前の境界からの経過を `phase` へ加算する（区間内のハイライト分は除く）。
    pub(crate) fn lap(&mut self, phase: Phase) {
        let Some(i) = self.inner.as_mut() else { return };
        let now = Instant::now();
        let elapsed = now - i.last;
        let hl = highlight_total();
        let hl_delta = hl.saturating_sub(i.hl_seen).min(elapsed);
        i.last = now;
        i.hl_seen = hl;
        let own = elapsed - hl_delta;
        i.t.highlight += hl_delta;
        let slot = match phase {
            Phase::Setup => &mut i.t.setup,
            Phase::ReadSources => &mut i.t.read_sources,
            Phase::Markdown => &mut i.t.markdown,
            Phase::PageTree => &mut i.t.page_tree,
            Phase::SearchIndex => &mut i.t.search_index,
            Phase::Stylesheets => &mut i.t.stylesheets,
            Phase::Linkcheck => &mut i.t.linkcheck,
            Phase::GeneratePages => &mut i.t.generate_pages,
            Phase::AssetsWrite => &mut i.t.assets_write,
        };
        *slot += own;
    }

    /// 件数と total を確定する（計測専用パスの前に呼ぶ）。
    pub(crate) fn finish(&mut self, pages: usize, redirects: usize, assets: usize) {
        if let Some(i) = self.inner.as_mut() {
            i.t.total = i.start.elapsed();
            i.t.pages = pages;
            i.t.redirects = redirects;
            i.t.assets = assets;
        }
    }

    /// 描画のみの推定時間を記録する。書き出しはせず、結果は捨てる。
    pub(crate) fn probe_render(&mut self, docs: &[&[(String, fandhe_frontend_core::Node)]]) {
        let Some(i) = self.inner.as_mut() else { return };
        let begin = Instant::now();
        for group in docs {
            for (_, node) in group.iter() {
                let html = format!("<!DOCTYPE html>\n{}", fandhe_frontend_core::render(node));
                std::hint::black_box(html);
            }
        }
        i.t.render_only_est = begin.elapsed();
    }

    pub(crate) fn into_timings(self) -> Option<BuildTimings> {
        self.inner.map(|i| i.t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BuildTimings {
        BuildTimings {
            pages: 3,
            total: Duration::from_millis(100),
            generate_pages: Duration::from_millis(40),
            render_only_est: Duration::from_millis(50),
            setup: Duration::from_millis(70),
            ..Default::default()
        }
    }

    #[test]
    fn json_is_flat_with_all_keys() {
        let j = sample().to_json_line();
        for k in [
            "kind",
            "schema_version",
            "profile",
            "pages",
            "redirects",
            "assets",
            "setup_ms",
            "read_sources_ms",
            "markdown_ms",
            "highlight_ms",
            "page_tree_ms",
            "search_index_ms",
            "stylesheets_ms",
            "linkcheck_ms",
            "generate_pages_ms",
            "assets_write_ms",
            "other_ms",
            "total_ms",
            "render_only_ms_est",
            "write_ms_est",
            "render_write_share",
        ] {
            assert!(j.contains(&format!("\"{k}\":")), "{k}");
        }
        assert!(!j.contains('/') && !j.contains('\n'));
        assert_eq!(j.matches('{').count(), 1);
    }

    #[test]
    fn residuals_never_negative() {
        let t = sample();
        assert_eq!(t.write_est(), Duration::ZERO);
        let t2 = BuildTimings {
            total: Duration::from_millis(1),
            setup: Duration::from_millis(5),
            ..Default::default()
        };
        assert_eq!(t2.other(), Duration::ZERO);
    }

    #[test]
    fn highlight_scope_restores_state() {
        assert!(!highlight_active());
        highlight_add(Duration::from_millis(5));
        assert!(!highlight_active());
        {
            let _g = HighlightScope::enter();
            assert!(highlight_active());
            highlight_add(Duration::from_millis(5));
            assert_eq!(highlight_total(), Duration::from_millis(5));
        }
        assert!(!highlight_active());
    }

    #[test]
    fn disabled_timer_is_noop() {
        let mut t = PhaseTimer::disabled();
        t.lap(Phase::Setup);
        t.finish(1, 1, 1);
        assert!(t.into_timings().is_none());
    }
}
