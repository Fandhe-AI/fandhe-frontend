//! CSR ベンチマーク（`bench/PROTOCOL.md` §2.2 が正）向けの fandhe-frontend wasm アプリ。
//! `run_csr.mjs` が呼ぶ `window.__bench.{create,update,clear}` を提供する（束縛は `bootstrap.js`）。
//!
//! # ワークロード定義
//!
//! - create: 1,000 行を生成する。行 i（0 始まり）= `{id: i, label: "Row {i} & \"quoted\" 'single' <script>alert(1)</script>"}`
//! - update: `i % 10 == 0` の行の label 末尾へ ` !!!` を追記して再描画する（100 行更新）
//! - clear: 全行削除する
//!
//! label は既定エスケープ対象の 5 文字（`& < > " '`）を含み、テキストとしてのみ出力する。
//! `owned-api` は `template!` のテキスト束縛、`legacy-api` は [`fandhe_frontend_core::text`]
//! を用いる。`raw_html()` は使わない（`.claude/rules/coding-rust.md` REQ-1）。
//!
//! # 2 構成（#4378）
//!
//! - `owned-api`（既定）: `OwnedRuntime`（`template!` + 所有権モデル）。action 経由の `dispatch_action` で更新する
//! - `legacy-api`: 旧 `apply_keyed_list` 経路。比較用。旧経路を製品から外すときに撤去する
//!
//! どちらか一方だけを有効にする。
//!
//! 自作コードは safe Rust のみ（例外は feature `alloc-counter`〔既定 off、PROTOCOL §10〕限定の `alloc_counter`）で
//! `#![deny(unsafe_code)]` を採用する（`#[wasm_bindgen]` 展開コードが含むため `forbid` 不採用。`docs/policy/unsafe-boundary.md` 第 2 節）。

#![deny(unsafe_code)]

#[cfg(all(feature = "legacy-api", feature = "owned-api"))]
compile_error!("features `legacy-api` and `owned-api` are mutually exclusive");
#[cfg(not(any(feature = "legacy-api", feature = "owned-api")))]
compile_error!("enable exactly one of `legacy-api` / `owned-api`");

#[cfg(feature = "legacy-api")]
mod legacy;
#[cfg(feature = "owned-api")]
mod owned;

/// `bench/PROTOCOL.md` §2.2 のラベル生成規則（SSR ベンチ・xtask
/// `bench_ssr` と同一文言）。既定エスケープ対象の 5 文字
/// （`& < > " '`）と `<script>` タグを意図的に含み、既定エスケープ経路
/// （テキストノード）でのみ出力されることを検証可能にする。
fn build_label(id: u32) -> String {
    const HEAD: &str = "Row ";
    const TAIL: &str = " & \"quoted\" 'single' <script>alert(1)</script>";
    let (digits, start) = decimal_digits(id);
    let digits = digits.get(start..).unwrap_or_default();
    // update の ` !!!` 追記（4 バイト）で再確保が起きないよう余白を持たせる。
    let mut label = String::with_capacity(HEAD.len() + digits.len() + TAIL.len() + 4);
    label.push_str(HEAD);
    push_digits(&mut label, digits);
    label.push_str(TAIL);
    label
}

/// `id` の 10 進表現を末尾詰めの桁配列と開始位置で返す。`core::fmt` 機構
/// （`Display for u32`・`Formatter::pad`）を wasm へリンクさせないための手書き変換。
fn decimal_digits(id: u32) -> ([u8; 10], usize) {
    let mut digits = [b'0'; 10];
    let mut n = id;
    let mut start = digits.len();
    loop {
        start -= 1;
        if let Some(d) = digits.get_mut(start) {
            *d = b'0' + (n % 10) as u8;
        }
        n /= 10;
        if n == 0 {
            break;
        }
    }
    (digits, start)
}

fn push_digits(out: &mut String, digits: &[u8]) {
    for d in digits {
        out.push(char::from(*d));
    }
}

fn u32_string(id: u32) -> String {
    let (digits, start) = decimal_digits(id);
    let digits = digits.get(start..).unwrap_or_default();
    let mut s = String::with_capacity(digits.len());
    push_digits(&mut s, digits);
    s
}

#[cfg(feature = "alloc-counter")]
#[allow(unsafe_code)]
mod alloc_counter;

#[cfg(all(feature = "alloc-counter", feature = "legacy-api"))]
mod stage_counter;
