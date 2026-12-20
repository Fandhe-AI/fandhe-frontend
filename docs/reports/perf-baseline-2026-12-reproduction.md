# 性能の再ベースライン（2026-12）: 再現手順（§7）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§7 を収める。他の節の所在は同ファイルの索引で引く。

## 7. 再現手順

- 手順の正は `bench/PROTOCOL.md` である。複数回計測と環境記録は §7、SSR の計測範囲と出力差は §8、境界呼び出し数・割り当て数カウンタは §10（実行は §10.1）、指標定義は §6 を参照する
- SSR・CSR・Rust 勢は §7 の手順例のとおり、5 ラン、全フレームワークをラン単位で交互に計測する。payload は `node bench/payload/measure.mjs` を使う
- docs-site のビルド時間は、環境変数 `FANDHE_DOCS_SITE_TIMINGS=1` を付けて release の `docs-site` を `--out` 付きで実行する。ウォームアップを 1 回行い、5 ラン計測する
- macOS で再現する場合は、§2.4 の差（`mktemp --suffix` の代替、bash 3.2 での連想配列の代替）に注意する
- 今回の計測ドライバー（zsh）と集計スクリプトはリポジトリに入れていない。集計規則は §2.2 のとおりで、PROTOCOL §7 と同一である
- 生データ（PROTOCOL §7 の「全ランの生 JSON 行」）は [`docs/reports/assets/perf-baseline-2026-12/`](assets/perf-baseline-2026-12/) に添付している（ssr-run1〜5.jsonl・csr-run1〜5.jsonl・docs-site-run1〜5.jsonl・payload.jsonl・counters.jsonl の 17 ファイル、計 92,914 バイト）。工程別の生データ（#4229）は counters-stages.jsonl に添付している（`notes` の Chrome 実行ファイルの絶対パスは同じ方法で除去した。`stages_schema_version` 1 の出力のため、version 2 で足した `unwrapped` は含まない。包めなかった対象は同じハーネスの counters.jsonl の `unwrapped` で確かめられる）。docs-site-run*.jsonl は元の出力のうち JSON の行だけを残した。除去したのは、csr-run*.jsonl と counters.jsonl の `notes` キーに含まれていた Chrome 実行ファイルの絶対パスで、`/Applications/Google Chrome.app/Contents/MacOS/` を空文字へ置き換えた（`jq` でキーを指定して置換し、他の値は変えていない）。ホスト名・ユーザー名・メールアドレスを含む値は元から無い。quiet.log・events.log・env.txt・実行ログは利用者名やプロセス名を含むため添付しない
- #4234 の計測は `cargo run --release --locked --manifest-path bench/escape-narrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じである。XSS コーパスの判定表は `--xss-table` で出せる。添付は `escape-narrow-4234-run1〜5.jsonl` の 5 ファイルで、上の 17 ファイルとは別である。絶対パス・ホスト名・利用者名は含まない
- #4204 の計測は §3.11 の手順で行い、`xtask bench-ssr` の JSON 1 行に案を示す `lto` キーを足して `ssr-lto-4204-run1〜5.jsonl` に保存した（他の添付とは別。絶対パス・ホスト名・利用者名は含まない）。wasm の比較は `CARGO_ENCODED_RUSTFLAGS` で `-Copt-level=s` と `-Cpanic=abort` を渡して行った
- #4233 の計測は `cargo run --release --locked --manifest-path bench/direct-writer/Cargo.toml` を 5 回実行し、各ランで `bench-ssr-sailfish`・`bench-ssr-hypertext`（`bench/ssr-rust/`）も同じ形で実行した。ラン番号ごとに 3 者の順番を回転させ、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じで、sailfish・hypertext との比は同じラン内の p50 どうしで求める。添付は `direct-writer-4233-run1〜5.jsonl` の 5 ファイル（各 3 行）で、他の添付とは別である。絶対パス・ホスト名・利用者名を含む値が無いことを `grep` で確認した（除去・置換は無い）
- 添付データから集計値を再計算できる。fandhe の SSR rows1k の `p50_ms` は 5 ラン分が 0.1035・0.1031・0.1076・0.1460・0.1111 で、中央値は 0.1076、範囲は 0.1031〜0.1460 となり、§3.1 の表と一致する
- #4235 の時間計測は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。割り当て数は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml --features alloc-counter --bin allocs`（時間は出さない、同一プロセスで 3 回繰り返し一致を `deterministic` に出す）である。添付は `node-borrow-4235-run1〜5.jsonl` と `node-borrow-4235-allocs.jsonl` の 6 ファイルで、絶対パス・ホスト名・利用者名は含まない
- #4255 の計測は `cargo run --release --locked --manifest-path bench/escape-narrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を `escape-profile-4255-run1〜5.jsonl` に保存した。`ratio_p50.core_minimal_over_core` が主結果で、絶対パス・ホスト名・利用者名は含まない
