//! Rust テンプレートエンジン勢の SSR ベンチ（bench/PROTOCOL.md §2.1 / §7）。
//!
//! - `--runs N`（N >= 5、既定 5）: 自身を `--single-run` の子プロセスとして N 回起動し、
//!   生 JSON 行を転送したうえでエンジンごとの集計行（`kind":"aggregate"`）を出す。
//! - `--single-run [--engine NAME]`: 1 ラン分の JSON 行をエンジンごとに 1 行出す。
//! - 検証（escape_ok / row_count_ok / structure_ok）が 1 つでも偽、または子が失敗したら終了コード 1。
//!   引数の誤りは終了コード 2。

mod engines;
mod json;
mod verify;
mod workload;

use engines::{Engine, ENGINES};
use json::Json;
use std::process::{Command, ExitCode, Stdio};
use workload::*;

const LOCK: &str = include_str!("../Cargo.lock");
const MIN_RUNS: usize = 5;

/// Cargo.lock から `name` の版を取り出す。
fn lock_version(name: &str) -> Option<String> {
    let mut lines = LOCK.lines();
    while let Some(l) = lines.next() {
        if l == format!("name = \"{name}\"") {
            let v = lines
                .next()?
                .strip_prefix("version = \"")?
                .strip_suffix('"')?;
            return Some(v.to_string());
        }
    }
    None
}

fn stats_json(s: &Stats) -> String {
    format!(
        "{{\"iters\":{},\"mean_ms\":{:.4},\"p50_ms\":{:.4},\"p95_ms\":{:.4},\"min_ms\":{:.4}}}",
        s.iters, s.mean_ms, s.p50_ms, s.p95_ms, s.min_ms
    )
}

/// 1 エンジン 1 ラン分。戻り値は (JSON 行, 検証 OK か)。
fn run_engine(e: &Engine) -> Result<(String, bool), String> {
    let version =
        lock_version(e.name).ok_or_else(|| format!("{} not found in Cargo.lock", e.name))?;
    let rows1k = measure(e, ROWS_1K, ROWS_1K_WARMUP, ROWS_1K_ITERS);
    let rows10k = measure(e, ROWS_10K, ROWS_10K_WARMUP, ROWS_10K_ITERS);
    let out1k = (e.render_rows)(&make_rows(ROWS_1K));
    let out10k = (e.render_rows)(&make_rows(ROWS_10K));
    let v1 = verify::verify(&out1k, ROWS_1K);
    let v10 = verify::verify(&out10k, ROWS_10K);
    let ok = v1.all_ok() && v10.all_ok();
    let forms: Vec<String> = v1
        .escape_forms
        .iter()
        .map(|(c, f)| {
            let key = match c {
                '&' => "amp",
                '<' => "lt",
                '>' => "gt",
                '"' => "quot",
                _ => "apos",
            };
            format!("\"{key}\":\"{}\"", json::escape(f))
        })
        .collect();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let notes = format!("profile={profile};scope=label-gen+render;drop-excluded");
    let line = format!(
        "{{\"framework\":\"{}\",\"version\":\"{}\",\"mode\":\"ssr\",\"workload_schema_version\":1,\
         \"rows1k\":{},\"rows10k\":{},\"html_bytes_1k\":{},\"escape_ok\":{},\"row_count_ok\":{},\
         \"structure_ok\":{},\"escape_forms\":{{{}}},\"notes\":\"{}\"}}",
        e.name,
        json::escape(&version),
        stats_json(&rows1k),
        stats_json(&rows10k),
        out1k.len(),
        v1.escape_ok && v10.escape_ok,
        v1.row_count_ok && v10.row_count_ok,
        v1.structure_ok && v10.structure_ok,
        forms.join(","),
        json::escape(&notes),
    );
    Ok((line, ok))
}

struct Args {
    runs: usize,
    single: bool,
    engine: Option<String>,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut a = Args {
        runs: MIN_RUNS,
        single: false,
        engine: None,
    };
    let (mut runs_seen, mut i) = (false, 0);
    while i < argv.len() {
        match argv[i].as_str() {
            "--single-run" if !a.single => a.single = true,
            "--runs" if !runs_seen => {
                runs_seen = true;
                i += 1;
                let n = argv.get(i).ok_or("--runs requires a value")?;
                a.runs = n
                    .parse()
                    .map_err(|_| format!("invalid --runs value: {n}"))?;
                if a.runs < MIN_RUNS {
                    return Err(format!("--runs must be >= {MIN_RUNS} (PROTOCOL §7)"));
                }
            }
            "--engine" if a.engine.is_none() => {
                i += 1;
                let n = argv.get(i).ok_or("--engine requires a value")?;
                if !ENGINES.iter().any(|e| e.name == n) {
                    return Err(format!("unknown engine: {n}"));
                }
                a.engine = Some(n.clone());
            }
            other => return Err(format!("unknown or duplicated argument: {other}")),
        }
        i += 1;
    }
    if a.single && runs_seen {
        return Err("--single-run and --runs are mutually exclusive".into());
    }
    Ok(a)
}

/// 下側中央値（`floor(0.5*(n-1))` 番目）。
fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    percentile(v, 0.5)
}

fn aggregate(runs: &[Json], key: &str) -> Option<String> {
    if runs.is_empty() {
        return None;
    }
    let get = |k: &str| -> Option<Vec<f64>> {
        runs.iter().map(|r| r.get(key)?.get(k)?.as_f64()).collect()
    };
    let (mut p50, mut p95) = (get("p50_ms")?, get("p95_ms")?);
    let (lo, hi) = (
        p50.iter().copied().fold(f64::INFINITY, f64::min),
        p50.iter().copied().fold(0.0, f64::max),
    );
    Some(format!(
        "\"{key}\":{{\"median_p50_ms\":{:.4},\"median_p95_ms\":{:.4},\"p50_min_ms\":{lo:.4},\"p50_max_ms\":{hi:.4}}}",
        median(&mut p50),
        median(&mut p95)
    ))
}

fn parent(runs: usize) -> ExitCode {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cannot resolve current exe: {e}");
            return ExitCode::from(1);
        }
    };
    let n = ENGINES.len();
    let mut per_engine: Vec<Vec<Json>> = vec![Vec::new(); n];
    let mut ok = true;
    for k in 0..runs {
        for j in 0..n {
            let idx = (j + k) % n; // ラン番号ごとに順序を回転
            let out = Command::new(&exe)
                .args(["--single-run", "--engine", ENGINES[idx].name])
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .output();
            let out = match out {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("failed to spawn child: {e}");
                    return ExitCode::from(1);
                }
            };
            ok &= out.status.success();
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                println!("{line}");
                match json::parse(line) {
                    Ok(v) => {
                        ok &= ["escape_ok", "row_count_ok", "structure_ok"]
                            .iter()
                            .all(|f| v.get(f).and_then(Json::as_bool) == Some(true));
                        per_engine[idx].push(v);
                    }
                    Err(e) => {
                        eprintln!("unparsable child output: {e}");
                        ok = false;
                    }
                }
            }
        }
    }
    for (e, rs) in ENGINES.iter().zip(&per_engine) {
        let (Some(a), Some(b)) = (aggregate(rs, "rows1k"), aggregate(rs, "rows10k")) else {
            eprintln!("cannot aggregate {}", e.name);
            ok = false;
            continue;
        };
        if rs.len() != runs {
            eprintln!("{}: expected {runs} runs, got {}", e.name, rs.len());
            ok = false;
        }
        println!(
            "{{\"framework\":\"{}\",\"kind\":\"aggregate\",\"runs\":{},{a},{b}}}",
            e.name,
            rs.len()
        );
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn single(engine: Option<String>) -> ExitCode {
    let mut ok = true;
    for e in ENGINES
        .iter()
        .filter(|e| engine.as_deref().is_none_or(|n| n == e.name))
    {
        match run_engine(e) {
            Ok((line, good)) => {
                println!("{line}");
                ok &= good;
            }
            Err(msg) => {
                eprintln!("{msg}");
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&argv) {
        Ok(a) if a.single => single(a.engine),
        Ok(a) if a.engine.is_some() => {
            eprintln!("--engine requires --single-run");
            ExitCode::from(2)
        }
        Ok(a) => parent(a.runs),
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Result<Args, String> {
        parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn cli_contract() {
        assert!(args(&[]).is_ok());
        assert!(args(&["--runs", "4"]).is_err());
        assert!(args(&["--runs"]).is_err());
        assert!(args(&["--engine"]).is_err());
        assert!(args(&["--engine", "../x"]).is_err());
        assert!(args(&["--bogus"]).is_err());
        assert!(args(&["--single-run", "--single-run"]).is_err());
        assert!(args(&["--single-run", "--runs", "5"]).is_err());
        assert!(args(&["--single-run", "--engine", "maud"]).is_ok());
    }

    #[test]
    fn aggregate_of_no_runs_is_none() {
        assert!(aggregate(&[], "rows1k").is_none());
    }

    #[test]
    fn versions_come_from_lock() {
        for e in ENGINES {
            assert!(lock_version(e.name).is_some(), "{}", e.name);
        }
        assert!(lock_version("no-such-crate").is_none());
    }

    #[test]
    fn engines_are_valid_on_small_input() {
        for e in ENGINES {
            let v = verify::verify(&(e.render_rows)(&make_rows(3)), 3);
            assert!(v.all_ok(), "{}: {v:?}", e.name);
        }
    }

    #[test]
    fn median_is_lower() {
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.0);
    }
}
