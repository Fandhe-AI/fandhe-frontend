# エスケープ範囲のオプトイン（EscapeProfile）

## 状態

採用（イシュー #4255）。計測は `docs/reports/perf-baseline-2026-12-create-escape-lto.md` §3.10、`docs/reports/perf-baseline-2026-12-borrow-writer-escape.md` §3.14、`docs/reports/perf-baseline-2026-12-phase2-implications.md` §6.6・§6.11。

## 背景

エスケープ対象を絞った版は、同じ骨格で描画時間が約 25% 短く、出力が約 16.8% 小さい（§3.10）。
既定の厳格なエスケープ（REQ-1）は変えずに、呼び出しごとの明示指定でだけ使えるようにする。

## 決定

- `fandhe_frontend_core::EscapeProfile`（`Strict` が既定、`Minimal` がオプトイン）と
  `render_with(&Node, EscapeProfile)` を追加する。`render()` は Strict のまま。
- Minimal は本文で `& < >`、二重引用符で囲んだ属性値で `& " < >` だけを置換する（`'` は通す）。
- URL 属性・srcset・`on*`・属性名・タグ名の検証と `raw_html` の扱いは両プロファイルで同一コードを共有する。
- 選べる入口は core `render_with`、app `Document::render_with` / `page_shell_with`、
  server `respond_with_profile` / `generate_with_profile` / `generate_pages_with_profile`。
  既存の入口は Strict を渡す薄い委譲で、出力はバイト単位で変わらない。
- CSR（wasm-client / wasm-full）・dist-server・docs-site は Strict のまま変えない。

## 文脈ごとの型の分離

- 書き込み先を `TextSink`（本文）と `DqAttrSink`（二重引用符の属性値）に分け、Minimal の関数は各型だけを受け取る。
- `DqAttrSink` を作るのは `push_dq_attr_value` だけで、開き引用符・値・閉じ引用符を 1 箇所で書く。
  本文用の規則を属性値に使うと型エラーになる。
- 文脈別のエスケープは非公開の `EscapeCtx`（`StrictCtx` / `MinimalCtx`）が持ち、Minimal 用の関数は公開しない。
- `render_with` は先頭でプロファイルを 1 回だけ判定し、単相化した経路へ分ける。ノードごとの実行時分岐は置かない。

## 安全の前提

- 属性値は常に二重引用符で囲む（レンダラが保証）。`'` を残してよいのは本文と二重引用符の属性値だけ。
- 単一引用符・引用符なしの属性値、JS・CSS 文脈、出力を別の文脈へ埋め込む用途には使えない。
- `Node::Text` 単体の出力は `"` を通すため、二重引用符を含むどの属性値文脈にも流用できない。
- `<script>` / `<style>` 内の `Node::Text` も Minimal は `<` を置換するため、`</script>` で抜けられない。

## 不採用の案

- Cargo feature: feature unification で依存元全体に効き、既定が暗黙に変わる。
- グローバル設定: 既定が暗黙に変わり、呼び出し箇所から読めない。
- Minimal 用エスケープ関数の公開: 利用者が文脈を誤用できる。
- ノードごとの実行時分岐: Strict の退行と、使わない WASM 配布物のサイズ増を招く。

## 結果と制約

- XSS 回帰は両プロファイルで `crates/core/tests/xss_escape_profile.rs`、`crates/server/tests/escape_profile_xss.rs` が固定する。
- 再評価のトリガー: CSR や docs-site へ Minimal を広げる要望が出たとき、または Minimal の前提を外れる出力経路が追加されたとき。
