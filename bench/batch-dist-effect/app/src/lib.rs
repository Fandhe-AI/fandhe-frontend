//! 行の一括生成（ADR-4）の効果を、配布物に近い wasm で確かめる計測専用アプリ（`bench/batch-dist-effect`）。
//!
//! `bench/csr/fandhe` は一覧の更新箇所が 1 か所だけで、wasm-full の配線もハイドレーションの入口も持たない。
//! 本アプリは次の点だけが違い、計測する一覧（[`main_view`]）の DOM の形と操作は `bench/csr/fandhe` と同じである。
//!
//! - 一覧の更新箇所が 2 種類ある（[`main_view`] の `Bench` と [`side_view`] の `Side`）。`OwnedRuntime` は型ごとに
//!   単相化されるため、型を分けると一括の経路を呼ぶ側が 2 つになる
//! - `OwnedRuntime::wire`（イベントのルート委譲ほか）が両方の型で実際に呼ばれる
//! - `hydrate` の入口が実際に呼ばれる（`Side` は起動のたびに、`Bench` は `hydrated.html` で）
//!
//! 公開名は `bench_` / `side_` で始める（wasm-full の `wasm-bindgen-exports` が `mount` / `hydrate` を公開するため）。
//! 値はすべて `BoundValue` 経由でテキスト・属性へ書き、HTML 文字列の組み立てと `raw_html()` は使わない（REQ-1）。

#![deny(unsafe_code)]

mod main_view;
mod side_view;

/// `bench/PROTOCOL.md` §2.2 のラベル生成規則（`bench/csr/fandhe` と同一文言）。
/// 既定エスケープ対象の 5 文字（`& < > " '`）と `<script>` タグを含み、テキストノードでだけ出力されることを検証できる。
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

/// `id` の 10 進表現を末尾詰めの桁配列と開始位置で返す。`core::fmt` を wasm へリンクさせないための手書き変換。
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
