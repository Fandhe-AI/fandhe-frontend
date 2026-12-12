//! dist-server 経由の SSR を HTTP 込みで計測する `xtask bench-ssr-http`（イシュー #4228）。
//!
//! - dist-server（feature `bench-route`）を専用 target-dir でビルドし、ランごとに子プロセスで起動する。
//!   xtask へ hyper/tokio を入れないため（外部依存ゼロ方針）、リンクはしない。
//! - クライアントは std のみ（keep-alive・nodelay）。conn1 は 1 接続の逐次、conn4 は 4 スレッド並行。
//! - 描画占有率 = 同じランで測った `bench_ssr` の p50 ÷ conn1 の p50。
//! - 検証（fail-closed）: 応答本文が自プロセスの `render(page(1000))` とバイト一致し、
//!   `bench_ssr::verify` が通ること。loopback 以外の listen アドレスは中止する。
//! - 終了コード: 0=正常 / 1=検証失敗・環境エラー / 2=引数不備・debug ビルド。
//!   ばらつき（spread）超過は警告のみで終了コードに影響しない。定義は `bench/PROTOCOL.md` §11。

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use fandhe_frontend_core::render;

use crate::bench_ssr;
use crate::check_dep_versions;

/// ワークロード定義と出力スキーマの fingerprint。変更時はインクリメントする。
const WORKLOAD_SCHEMA_VERSION: u32 = 1;
const DEFAULT_RUNS: usize = 5;
const MIN_RUNS: usize = 5;
const MAX_RUNS: usize = 51;
const REQUEST_PATH: &str = "/__bench/ssr-rows-1k";
const CONN1_WARMUP: usize = 500;
const CONN1_ITERS: usize = 5_000;
const CONN4_THREADS: usize = 4;
const CONN4_WARMUP: usize = 200;
const CONN4_ITERS: usize = 2_500;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const LISTEN_TIMEOUT: Duration = Duration::from_secs(30);
const SPREAD_LIMIT_PCT: f64 = 30.0;
const NAGLE_SUSPECT_MS: f64 = 20.0;

/// 引数を解釈して `--runs` の値を返す。範囲は 5..=51。
fn parse_args(args: &[String]) -> Result<usize, String> {
    let mut runs: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--runs" => {
                if runs.is_some() {
                    return Err("`--runs` specified more than once".into());
                }
                let v = args.get(i + 1).ok_or("`--runs` requires a value")?;
                let n: usize = v.parse().map_err(|_| "`--runs` must be an integer")?;
                if !(MIN_RUNS..=MAX_RUNS).contains(&n) {
                    return Err(format!("`--runs` must be in {MIN_RUNS}..={MAX_RUNS}"));
                }
                runs = Some(n);
                i += 2;
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(runs.unwrap_or(DEFAULT_RUNS))
}

/// stderr の `listening on <addr>` 行から loopback のアドレスだけを受理する。
fn parse_listening_addr(line: &str) -> Result<SocketAddr, &'static str> {
    let rest = line
        .split_once("listening on ")
        .ok_or("not a listening line")?
        .1
        .trim();
    let addr: SocketAddr = rest.parse().map_err(|_| "malformed listening address")?;
    if addr.ip().is_loopback() {
        Ok(addr)
    } else {
        Err("listening address is not loopback")
    }
}

/// HTTP/1.1 応答 1 件を読み、本文を `body` へ置く。上限超過・非 200・chunked・close は拒否。
fn read_response<R: BufRead>(r: &mut R, body: &mut Vec<u8>) -> Result<(), &'static str> {
    let mut line = String::new();
    let mut header_bytes = 0usize;
    let mut content_length: Option<usize> = None;
    let mut first = true;
    loop {
        line.clear();
        // 読み取り自体を残り許容量 + 1 に制限し、改行なしの巨大ヘッダでも上限超の確保をしない。
        let limit = (MAX_HEADER_BYTES - header_bytes + 1) as u64;
        let n = r
            .by_ref()
            .take(limit)
            .read_line(&mut line)
            .map_err(|_| "read error")?;
        if n == 0 {
            return Err("connection closed");
        }
        header_bytes += n;
        if header_bytes > MAX_HEADER_BYTES {
            return Err("headers too large");
        }
        let l = line.trim_end_matches(['\r', '\n']);
        if first {
            if !l.starts_with("HTTP/1.1 200") {
                return Err("unexpected status");
            }
            first = false;
            continue;
        }
        if l.is_empty() {
            break;
        }
        let Some((name, value)) = l.split_once(':') else {
            return Err("malformed header");
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => {
                content_length = Some(value.parse().map_err(|_| "bad content-length")?);
            }
            "transfer-encoding" => return Err("transfer-encoding not supported"),
            "connection" if value.eq_ignore_ascii_case("close") => {
                return Err("server closed keep-alive");
            }
            _ => {}
        }
    }
    let len = content_length.ok_or("missing content-length")?;
    if len > MAX_BODY_BYTES {
        return Err("body too large");
    }
    body.clear();
    body.resize(len, 0);
    r.read_exact(body).map_err(|_| "short body")?;
    Ok(())
}

fn connect(addr: SocketAddr) -> Result<(TcpStream, BufReader<TcpStream>), &'static str> {
    let s = TcpStream::connect_timeout(&addr, IO_TIMEOUT).map_err(|_| "connect failed")?;
    s.set_nodelay(true).map_err(|_| "set_nodelay failed")?;
    s.set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|_| "set timeout failed")?;
    s.set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|_| "set timeout failed")?;
    let reader = BufReader::new(s.try_clone().map_err(|_| "clone failed")?);
    Ok((s, reader))
}

fn request_bytes() -> Vec<u8> {
    format!("GET {REQUEST_PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").into_bytes()
}

/// 1 接続の計測結果: レイテンシ（ms）と、比較時間を除いた計測区間の秒数。
struct ConnResult {
    latencies_ms: Vec<f64>,
    active_secs: f64,
}

/// keep-alive の 1 接続で `warmup` 回 + `iters` 回を逐次送る。
/// 本文比較はタイマー停止後に行い、その時間は `active_secs` から除く。
fn run_conn(
    addr: SocketAddr,
    warmup: usize,
    iters: usize,
    expected: &[u8],
    barrier: &Barrier,
) -> Result<ConnResult, &'static str> {
    // ウォームアップの失敗でも barrier を必ず通す（他スレッドを待たせ続けない）。
    let warm = connect(addr).and_then(|(mut stream, mut reader)| {
        let req = request_bytes();
        let mut body = Vec::with_capacity(expected.len());
        for _ in 0..warmup {
            stream.write_all(&req).map_err(|_| "write failed")?;
            read_response(&mut reader, &mut body)?;
            if body != expected {
                return Err("body mismatch");
            }
        }
        Ok((stream, reader, req, body))
    });
    barrier.wait();
    let (mut stream, mut reader, req, mut body) = warm?;
    let mut latencies_ms = Vec::with_capacity(iters);
    let mut compare = Duration::ZERO;
    let begin = Instant::now();
    for _ in 0..iters {
        let t0 = Instant::now();
        stream.write_all(&req).map_err(|_| "write failed")?;
        read_response(&mut reader, &mut body)?;
        let t1 = Instant::now();
        latencies_ms.push((t1 - t0).as_secs_f64() * 1000.0);
        let c0 = Instant::now();
        if body != expected {
            return Err("body mismatch");
        }
        compare += c0.elapsed();
    }
    let active_secs = begin.elapsed().saturating_sub(compare).as_secs_f64();
    Ok(ConnResult {
        latencies_ms,
        active_secs,
    })
}

/// 1 シナリオの 1 ラン分の指標。
#[derive(Debug, Clone, PartialEq)]
struct ScenarioRun {
    requests: usize,
    req_per_s: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    min_ms: f64,
    max_ms: f64,
    mean_ms: f64,
}

fn scenario_from(results: Vec<ConnResult>) -> ScenarioRun {
    let wall = results.iter().map(|r| r.active_secs).fold(0.0, f64::max);
    let mut all: Vec<f64> = results.into_iter().flat_map(|r| r.latencies_ms).collect();
    all.sort_by(f64::total_cmp);
    let n = all.len();
    ScenarioRun {
        requests: n,
        req_per_s: if wall > 0.0 { n as f64 / wall } else { 0.0 },
        p50_ms: bench_ssr::percentile(&all, 0.50),
        p95_ms: bench_ssr::percentile(&all, 0.95),
        p99_ms: bench_ssr::percentile(&all, 0.99),
        min_ms: all.first().copied().unwrap_or(0.0),
        max_ms: all.last().copied().unwrap_or(0.0),
        mean_ms: if n == 0 {
            0.0
        } else {
            all.iter().sum::<f64>() / n as f64
        },
    }
}

/// `threads` 本の接続を並行に走らせて 1 シナリオとして集計する。
fn run_scenario(
    addr: SocketAddr,
    threads: usize,
    warmup: usize,
    iters: usize,
    expected: &Arc<Vec<u8>>,
) -> Result<ScenarioRun, &'static str> {
    let barrier = Arc::new(Barrier::new(threads));
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (b, e) = (Arc::clone(&barrier), Arc::clone(expected));
            std::thread::spawn(move || run_conn(addr, warmup, iters, &e, &b))
        })
        .collect();
    let mut results = Vec::with_capacity(threads);
    let mut err = None;
    for h in handles {
        match h.join() {
            Ok(Ok(r)) => results.push(r),
            Ok(Err(e)) => err = Some(e),
            Err(_) => err = Some("client thread panicked"),
        }
    }
    match err {
        Some(e) => Err(e),
        None => Ok(scenario_from(results)),
    }
}

/// 値列の下側中央値（`floor(0.5*(n-1))` 番目）。空は 0.0。
fn lower_median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    bench_ssr::percentile(&v, 0.5)
}

/// (max-min)/中央値*100。中央値が 0 なら 0.0。
fn spread_pct(values: &[f64]) -> f64 {
    let med = lower_median(values);
    if med == 0.0 || values.is_empty() {
        return 0.0;
    }
    let max = values.iter().copied().fold(f64::MIN, f64::max);
    let min = values.iter().copied().fold(f64::MAX, f64::min);
    (max - min) / med * 100.0
}

/// 子プロセスの kill + wait を Drop で保証するガード。
struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// dist-server を起動し、listening アドレス（loopback 検証済み）を返す。
fn spawn_server(binary: &Path) -> Result<(ChildGuard, SocketAddr), String> {
    let mut child = Command::new(binary)
        .env("FANDHE_FRONTEND_BIND_ADDR", "127.0.0.1:0")
        .env_remove("PORT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "failed to spawn dist-server".to_string())?;
    let stderr = child.stderr.take();
    let guard = ChildGuard(child);
    let stderr = stderr.ok_or("no stderr pipe")?;
    let (tx, rx) = mpsc::channel();
    // 読み取り後も排出を続け、パイプ詰まりでサーバーが止まるのを防ぐ。
    std::thread::spawn(move || {
        let mut sent = false;
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if !sent && line.contains("listening on ") {
                let _ = tx.send(line);
                sent = true;
            }
        }
    });
    let line = rx
        .recv_timeout(LISTEN_TIMEOUT)
        .map_err(|_| "dist-server did not report a listening address".to_string())?;
    let addr = parse_listening_addr(&line).map_err(|e| e.to_string())?;
    Ok((guard, addr))
}

/// dist-server を専用 target-dir へ release ビルドし、バイナリのパスを返す。
fn build_server(workspace_root: &str) -> Result<PathBuf, String> {
    let target = Path::new(workspace_root)
        .join("target")
        .join("bench-ssr-http");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let status = Command::new(cargo)
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "fandhe-frontend-dist-server",
            "--features",
            "bench-route",
            "--target-dir",
        ])
        .arg(&target)
        .env("FANDHE_FRONTEND_WASM_BUILD", "0")
        .status()
        .map_err(|_| "failed to run cargo build".to_string())?;
    if !status.success() {
        return Err("cargo build of dist-server failed".into());
    }
    Ok(target
        .join("release")
        .join(format!("dist-server{}", std::env::consts::EXE_SUFFIX)))
}

/// 1 ラン分（描画計測 → 起動 → 検証 → conn1 → conn4 → 停止）の結果。
struct RunResult {
    with_tree_p50_ms: f64,
    render_only_p50_ms: f64,
    conn1: ScenarioRun,
    conn4: ScenarioRun,
    html_bytes: usize,
    body_ok: bool,
    escape_ok: bool,
    row_count_ok: bool,
}

impl RunResult {
    fn share_with_tree(&self) -> f64 {
        ratio(self.with_tree_p50_ms, self.conn1.p50_ms)
    }
    fn share_render_only(&self) -> f64 {
        ratio(self.render_only_p50_ms, self.conn1.p50_ms)
    }
    fn validated(&self) -> bool {
        self.body_ok && self.escape_ok && self.row_count_ok
    }
}

fn ratio(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        0.0
    } else {
        a / b
    }
}

fn run_once(binary: &Path, expected: &Arc<Vec<u8>>) -> Result<RunResult, String> {
    let series = bench_ssr::measure_rows(
        bench_ssr::ROWS_1K,
        bench_ssr::ROWS_1K_WARMUP,
        bench_ssr::ROWS_1K_ITERS,
    )
    .series;
    let (_guard, addr) = spawn_server(binary)?;

    // 検証用リクエスト（計測外）。
    let (mut stream, mut reader) = connect(addr).map_err(str::to_string)?;
    stream
        .write_all(&request_bytes())
        .map_err(|_| "write failed".to_string())?;
    let mut body = Vec::new();
    read_response(&mut reader, &mut body).map_err(str::to_string)?;
    drop((stream, reader));
    let body_ok = body == **expected;
    let text = String::from_utf8_lossy(&body);
    let (escape_ok, row_count_ok) = bench_ssr::verify(&text, bench_ssr::ROWS_1K);
    if !body_ok {
        // 以降の計測は本文一致が前提のため、不一致なら計測せず検証失敗として返す。
        return Ok(RunResult {
            with_tree_p50_ms: series.with_tree.p50_ms,
            render_only_p50_ms: series.render_only.p50_ms,
            conn1: scenario_from(vec![]),
            conn4: scenario_from(vec![]),
            html_bytes: expected.len(),
            body_ok,
            escape_ok,
            row_count_ok,
        });
    }

    let conn1 =
        run_scenario(addr, 1, CONN1_WARMUP, CONN1_ITERS, expected).map_err(str::to_string)?;
    let conn4 = run_scenario(addr, CONN4_THREADS, CONN4_WARMUP, CONN4_ITERS, expected)
        .map_err(str::to_string)?;
    Ok(RunResult {
        with_tree_p50_ms: series.with_tree.p50_ms,
        render_only_p50_ms: series.render_only.p50_ms,
        conn1,
        conn4,
        html_bytes: expected.len(),
        body_ok,
        escape_ok,
        row_count_ok,
    })
}

fn scenario_json(s: &ScenarioRun) -> String {
    format!(
        "{{\"requests\":{},\"req_per_s\":{:.2},\"p50_ms\":{:.4},\"p95_ms\":{:.4},\"p99_ms\":{:.4},\"min_ms\":{:.4},\"max_ms\":{:.4},\"mean_ms\":{:.4}}}",
        s.requests, s.req_per_s, s.p50_ms, s.p95_ms, s.p99_ms, s.min_ms, s.max_ms, s.mean_ms
    )
}

fn notes() -> String {
    "profile=release".to_string()
}

fn run_json(version: &str, run: usize, r: &RunResult) -> String {
    format!(
        "{{\"framework\":\"fandhe-frontend\",\"version\":\"{version}\",\"mode\":\"ssr-http\",\
         \"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION},\"run\":{run},\
         \"conn1\":{conn1},\"conn4\":{conn4},\
         \"render\":{{\"with_tree_p50_ms\":{wt:.4},\"render_only_p50_ms\":{ro:.4}}},\
         \"render_share_with_tree\":{swt:.4},\"render_share_render_only\":{sro:.4},\
         \"html_bytes_1k\":{bytes},\"body_ok\":{b},\"escape_ok\":{e},\"row_count_ok\":{c},\
         \"notes\":\"{notes}\"}}",
        version = bench_ssr::json_escape(version),
        conn1 = scenario_json(&r.conn1),
        conn4 = scenario_json(&r.conn4),
        wt = r.with_tree_p50_ms,
        ro = r.render_only_p50_ms,
        swt = r.share_with_tree(),
        sro = r.share_render_only(),
        bytes = r.html_bytes,
        b = r.body_ok,
        e = r.escape_ok,
        c = r.row_count_ok,
        notes = bench_ssr::json_escape(&notes()),
    )
}

/// ラン間の集計 1 シナリオ分。
struct ScenarioSummary {
    p50_median: f64,
    p50_min: f64,
    p50_max: f64,
    p95_median: f64,
    p99_median: f64,
    rps_median: f64,
    p50_spread_pct: f64,
    rps_spread_pct: f64,
}

fn summarize(runs: &[&ScenarioRun]) -> ScenarioSummary {
    let col = |f: fn(&ScenarioRun) -> f64| runs.iter().map(|r| f(r)).collect::<Vec<_>>();
    let p50 = col(|r| r.p50_ms);
    let rps = col(|r| r.req_per_s);
    ScenarioSummary {
        p50_median: lower_median(&p50),
        p50_min: p50.iter().copied().fold(f64::MAX, f64::min),
        p50_max: p50.iter().copied().fold(f64::MIN, f64::max),
        p95_median: lower_median(&col(|r| r.p95_ms)),
        p99_median: lower_median(&col(|r| r.p99_ms)),
        rps_median: lower_median(&rps),
        p50_spread_pct: spread_pct(&p50),
        rps_spread_pct: spread_pct(&rps),
    }
}

impl ScenarioSummary {
    fn exceeds(&self) -> bool {
        self.p50_spread_pct > SPREAD_LIMIT_PCT || self.rps_spread_pct > SPREAD_LIMIT_PCT
    }
    fn json(&self) -> String {
        format!(
            "{{\"p50_median_ms\":{:.4},\"p50_min_ms\":{:.4},\"p50_max_ms\":{:.4},\"p95_median_ms\":{:.4},\"p99_median_ms\":{:.4},\"req_per_s_median\":{:.2},\"p50_spread_pct\":{:.2},\"req_per_s_spread_pct\":{:.2}}}",
            self.p50_median, self.p50_min, self.p50_max, self.p95_median, self.p99_median,
            self.rps_median, self.p50_spread_pct, self.rps_spread_pct
        )
    }
}

fn summary_json(version: &str, runs: &[RunResult]) -> (String, bool, f64) {
    let c1: Vec<&ScenarioRun> = runs.iter().map(|r| &r.conn1).collect();
    let c4: Vec<&ScenarioRun> = runs.iter().map(|r| &r.conn4).collect();
    let (s1, s4) = (summarize(&c1), summarize(&c4));
    let exceeds = s1.exceeds() || s4.exceeds();
    let share_wt = lower_median(
        &runs
            .iter()
            .map(RunResult::share_with_tree)
            .collect::<Vec<_>>(),
    );
    let share_ro = lower_median(
        &runs
            .iter()
            .map(RunResult::share_render_only)
            .collect::<Vec<_>>(),
    );
    let line = format!(
        "{{\"framework\":\"fandhe-frontend\",\"version\":\"{version}\",\"mode\":\"ssr-http-summary\",\
         \"workload_schema_version\":{WORKLOAD_SCHEMA_VERSION},\"runs\":{n},\
         \"conn1\":{c1},\"conn4\":{c4},\
         \"render_share_with_tree_median\":{share_wt:.4},\"render_share_render_only_median\":{share_ro:.4},\
         \"spread_exceeds_30pct\":{exceeds},\"notes\":\"{notes}\"}}",
        version = bench_ssr::json_escape(version),
        n = runs.len(),
        c1 = s1.json(),
        c4 = s4.json(),
        notes = bench_ssr::json_escape(&notes()),
    );
    (line, exceeds, s1.p50_median)
}

/// `bench-ssr-http` のエントリ。
pub fn run_cli(args: &[String]) -> ExitCode {
    let runs = match parse_args(args) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("xtask bench-ssr-http: {e}");
            return ExitCode::from(2);
        }
    };
    if cfg!(debug_assertions) {
        eprintln!(
            "xtask bench-ssr-http: refusing to run a debug build; use `cargo run -p xtask --release -- bench-ssr-http`"
        );
        return ExitCode::from(2);
    }
    match run_all(runs) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("xtask bench-ssr-http: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_all(runs: usize) -> Result<ExitCode, String> {
    let (root, members) = check_dep_versions::workspace_packages_from_cargo_metadata()
        .map_err(|_| "failed to resolve workspace via cargo metadata".to_string())?;
    let version = members
        .iter()
        .find(|m| m.name == "fandhe-frontend-dist-server")
        .map(|m| m.version.clone())
        .ok_or("dist-server not found in workspace")?;
    let binary = build_server(&root)?;
    let expected = Arc::new(render(&bench_ssr::page(bench_ssr::ROWS_1K)).into_bytes());

    let mut results = Vec::with_capacity(runs);
    for run in 1..=runs {
        let r = run_once(&binary, &expected)?;
        println!("{}", run_json(&version, run, &r));
        let ok = r.validated();
        results.push(r);
        if !ok {
            eprintln!("xtask bench-ssr-http: validation failed (body/escape/row count)");
            return Ok(ExitCode::FAILURE);
        }
    }
    let (line, exceeds, conn1_p50) = summary_json(&version, &results);
    println!("{line}");
    if exceeds {
        eprintln!(
            "xtask bench-ssr-http: warning: run-to-run spread exceeds 30%; increase --runs or fix conditions, and keep as a record only"
        );
    }
    if conn1_p50 >= NAGLE_SUSPECT_MS {
        eprintln!("xtask bench-ssr-http: warning: nagle_suspect=true (conn1 p50 >= 20 ms)");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::TcpListener;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn resp(headers: &str, body: &str) -> Vec<u8> {
        format!("HTTP/1.1 200 OK\r\n{headers}\r\n{body}").into_bytes()
    }

    fn parse(bytes: Vec<u8>) -> Result<Vec<u8>, &'static str> {
        let mut body = Vec::new();
        read_response(&mut Cursor::new(bytes), &mut body).map(|_| body)
    }

    #[test]
    fn args_accept_range_and_reject_bad_input() {
        assert_eq!(parse_args(&[]), Ok(5));
        assert_eq!(parse_args(&s(&["--runs", "51"])), Ok(51));
        for bad in [
            s(&["--runs", "4"]),
            s(&["--runs", "52"]),
            s(&["--runs", "abc"]),
            s(&["--runs"]),
            s(&["--runs", "5", "--runs", "6"]),
            s(&["--foo"]),
        ] {
            assert!(parse_args(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn listening_addr_requires_loopback() {
        let ok = parse_listening_addr("fandhe-frontend-dist-server: listening on 127.0.0.1:4000");
        assert_eq!(ok.unwrap().port(), 4000);
        assert!(parse_listening_addr("x: listening on [::1]:80").is_ok());
        for bad in [
            "listening on 0.0.0.0:80",
            "listening on 8.8.8.8:80",
            "listening on nope",
            "hello",
        ] {
            assert!(parse_listening_addr(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn response_parser_accepts_valid_and_rejects_unsafe() {
        assert_eq!(parse(resp("Content-Length: 2\r\n", "ok")).unwrap(), b"ok");
        assert!(parse(resp("", "ok")).is_err());
        assert!(parse(resp("Transfer-Encoding: chunked\r\n", "")).is_err());
        assert!(parse(resp("Content-Length: 2\r\nConnection: close\r\n", "ok")).is_err());
        assert!(parse(resp("Content-Length: 99999999\r\n", "")).is_err());
        assert!(parse(resp("Content-Length: 5\r\n", "ok")).is_err());
        assert!(parse(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()).is_err());
        let big = format!(
            "X-Pad: {}\r\nContent-Length: 0\r\n",
            "a".repeat(MAX_HEADER_BYTES)
        );
        assert!(parse(resp(&big, "")).is_err());
    }

    #[test]
    fn stats_helpers() {
        assert_eq!(lower_median(&[3.0, 1.0, 2.0, 4.0, 5.0]), 3.0);
        assert_eq!(lower_median(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), 3.0);
        // ちょうど 30% は超過ではない。
        assert!((spread_pct(&[85.0, 100.0, 115.0]) - 30.0).abs() < 1e-9);
        assert!(spread_pct(&[84.0, 100.0, 115.0]) > SPREAD_LIMIT_PCT);
        let lat: Vec<f64> = (1..=100).map(f64::from).collect();
        let run = scenario_from(vec![ConnResult {
            latencies_ms: lat,
            active_secs: 1.0,
        }]);
        assert_eq!(run.p99_ms, 99.0);
        assert_eq!(run.requests, 100);
        assert_eq!(run.req_per_s, 100.0);
    }

    fn fake_server(body: &'static [u8], limit: usize) -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            while let Ok((mut c, _)) = l.accept() {
                std::thread::spawn(move || {
                    let mut r = BufReader::new(c.try_clone().unwrap());
                    for _ in 0..limit {
                        let mut line = String::new();
                        loop {
                            line.clear();
                            if r.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if line == "\r\n" {
                                break;
                            }
                        }
                        let head =
                            format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                        if c.write_all(head.as_bytes()).is_err() || c.write_all(body).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        addr
    }

    #[test]
    fn client_collects_samples_and_detects_mismatch() {
        let addr = fake_server(b"hello", 10_000);
        let expected = Arc::new(b"hello".to_vec());
        let run = run_scenario(addr, 2, 3, 20, &expected).unwrap();
        assert_eq!(run.requests, 40);
        let wrong = Arc::new(b"HELLO".to_vec());
        assert_eq!(
            run_scenario(addr, 1, 1, 1, &wrong).unwrap_err(),
            "body mismatch"
        );
    }

    #[test]
    fn warmup_failure_in_one_thread_does_not_deadlock() {
        // limit=2: ウォームアップ 3 回目で接続が閉じられ全スレッドが失敗する。
        let addr = fake_server(b"hello", 2);
        let expected = Arc::new(b"hello".to_vec());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(run_scenario(addr, 4, 5, 5, &expected));
        });
        let r = rx.recv_timeout(Duration::from_secs(30)).expect("deadlock");
        assert!(r.is_err());
        // 一部スレッドだけ失敗（不一致サーバーへ別本文を期待）でも戻る。
        let wrong = Arc::new(b"HELLO".to_vec());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(run_scenario(addr, 4, 1, 1, &wrong));
        });
        assert!(rx
            .recv_timeout(Duration::from_secs(30))
            .expect("deadlock")
            .is_err());
    }
}
