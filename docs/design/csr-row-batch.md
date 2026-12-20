# ADR-4: 連続する新規行を、固定機能の JS 関数 1 つで一括して作る

- 位置付け: 世界最速化ツリー #4181 / Phase 19 #4571 / 本 issue #4582
- 決定日: 2026-12-20
- 状態: 採用（オーナー承認済み。#4582 の決定事項）
- 関連: ADR-3 [`csr-dom-ownership-model.md`](csr-dom-ownership-model.md) §2、[`unsafe-boundary.md`](../policy/unsafe-boundary.md)、[`opt-in-thin-js-glue.md`](opt-in-thin-js-glue.md)、計測 [§65](../reports/perf-baseline-2026-12-create-rows-split.md)

## 1. 文脈

CSR の create は、行ごとに `cloneNode`・走査・`nodeValue` の書き込みで WASM と JS の境界を何度も越えます。ADR-3 §2 は「JS 命令列インタプリタ」を、WASM-3 の予算（グルー JS 10 行）と、Rust の既定エスケープの保証が JS に及ばないことを理由に採らないとし、採る場合は別の ADR が要るとしました。

§65 の計測では、新規行だけを 1 回の JS 呼び出しで作ると、create（op + layout）が中央値で 0.438 ms 短くなり（15 対すべて）、update・clear に悪化はありませんでした。既存行も同じ仕組みへ通した §63 の試作は、update が遅くなったため採っていません。

## 2. 決定

- 2 件以上続く新規行で、行の雛形の束縛がすべて `Text`・置き場なしの場合だけ、`fw_build_rows`（`crates/wasm-client/src/row_batch.rs` の `inline_js`）で一括して作ります。それ以外の行、既存行の更新、ハイドレーションで引き継いだ行は、今までの経路のまま変えません。ハイドレーションで引き継げず作り直す行は、新規行として扱います
- `fw_build_rows` は汎用の命令列を実行しません。できるのは、検証済みの雛形の複製、あらかじめ計算した道順の走査、`Text` の `nodeValue` への書き込み、fragment への追加だけです。命令の種類を増やすこと、属性・URL・HTML を書く機能を足すことは、この ADR の範囲に含みません
- 利用者向けの設定や API は増やしません

## 3. 安全性の保証の変化

| 項目 | 変わること・変わらないこと |
|---|---|
| 値の検証 | 変わらない。JS へ渡す文字列は `Binding::checked` を通った `BoundValue` からだけ記録し、`Text` 以外の束縛は Rust が拒否する |
| 書き込み | 新規行のテキストの最後の書き込みを、`web-sys` の呼び出しではなく JS が行う。**この 1 か所は Rust の型検査の外にある** |
| XSS | `nodeValue` は文字列を HTML として解釈しない。JS に `innerHTML`・`setAttribute`・`eval` などの入口は無い |
| 失敗時 | 雛形の形・道順・長さ・個数が合わなければ例外にし、一覧を空へ戻す（今までと同じ fail-closed） |
| 自作 `unsafe` | 0 件のまま。`extern` ブロックの展開だけが `unsafe` を含む（`nav.rs` と同じ区分） |

型検査が届かない分は、契約テスト（`crates/wasm-client/tests/template_runtime_boundary.rs`）で補います。JS 本体と `extern` ブロックを全行の完全一致で固定し、DOM への書き込みを許可リストで限ります。JS の入口が全クレートで 1 か所だけであることは `crates/xtask/tests/inline_js_single_entry.rs` が固定します。一括の経路を通る XSS のブラウザテストは CI で常に実行します。

## 4. 仕様の読み方

| 仕様 | 読み方 |
|---|---|
| WASM-2（DOM 操作が `unsafe` を使わず safe Rust の範囲に収まる） | 検査の対象は自作コードの `unsafe` の有無とする。自作コードは 0 件なので満たす |
| WASM-3（アプリ側 JS グルーの実効行数が 10 行以内） | 数えるのはアプリが書く・持つグルーだけとする。フレームワークが `inline_js` で持つ JS は数えない。`xtask check-loc` の対象と上限は変えない |

仕様の文面は変えていません。文面へ反映する場合は fandhe-frontend-spec で行います。

## 5. 結果

- 配布物に `snippets/<crate>-<hash>/inline0.js` が 1 つ増えます。glue が同じ場所から相対パスで読むので、**wasm-bindgen の出力は `snippets/` を含めて丸ごと配信する**必要があります。欠けるとモジュールの読み込みに失敗し、CSR もハイドレーションも始まりません。`.js` と `.wasm` だけを配置している構成は直す必要があるため、wasm-client 0.15.0・wasm-full 0.62.0 のマイナー版で入れます
- 同一オリジンの外部スクリプトなので、CSP の `script-src 'self'` のまま動きます。インラインスクリプトやハッシュの追加は要りません
- 合計 gzip は計測用のアプリで約 3.6 KB 増えます（35,860 B → 39,466 B。leptos は 41,572 B）【実測】
- 一括の対象にならない雛形（属性・URL の束縛を含む行など）では速くならず、サイズだけが増えます

## 6. 見直す条件

- 一括の経路を通して、値が文字以外として解釈される不具合が見つかった場合。このときは一括をやめ、1 行ずつの経路へ戻します
- create の差が再計測で確認できなくなった場合、または payload が Rust/WASM 勢で最小でなくなった場合
- 対象を属性や URL へ広げる場合、既存行の更新へ広げる場合は、別の ADR と計測が要ります
