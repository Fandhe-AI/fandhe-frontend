# 性能の再ベースライン（2026-12）: create の後の GC の重なりの原因の確保の特定（§68 段階 2）の確保の棚卸し

[`perf-baseline-2026-12-create-marking-stage2.md`](perf-baseline-2026-12-create-marking-stage2.md)（§68.10 以降）の 68.11 を、文書の大きさの上限のために分けたもの。規則そのものは本体が正である。

## 68.11 確保の棚卸し（実物のビルドで数えた）

ビルドした fandhe-base・vanilla-base（`ab1e135bd`）のページで、DOM と境界の呼び出しを手元（Chrome 159）で数えた。構成を選ぶ手がかりとしてだけ使い、判定の根拠にしない。数え方は、`Node.prototype` の getter・setter・メソッドと `WebAssembly.Table`・`TextDecoder` を包んで、create 1 回あたりの呼び出し回数を出した（1,000 行、行あたり td 2 つ・Text 2 つ）。外部メモリ・V8 ヒープの量そのものは測っていない。

| K | 確保するもの | 1 create あたり | いつまで生きるか | 確かめた方法 |
|---|---|---|---|---|
| K1 | 行の根の参照（externref 表のスロット）と、根の wrapper | スロット 1,000 | list が行を持つ間（clear まで） | `Table.prototype.set` 3,000 回のうち根の分。glue は `__externref_table_alloc` + `table.set`（`__wbindgen_externrefs`）で、heap への登録（`addHeapObject`）は使っていない |
| K3 | 行ごとの Text の参照（同じ表のスロット） | スロット 2,000 | 同上 | 同上（Text の分） |
| K2 | 境界を越える文字列 | `text` 1 本（復号 55,780 B）、`ends`・`plan`・`text` の view 3 つ。JS 側で `substring` 2,000 回 | op の中だけ（`nodeValue` へ書いた後は不要） | `TextDecoder.decode` 1 回・`subarray` 3 回・`substring` 2,000 回・`nodeValue` 書き込み 2,000 回 |
| K4 | wasm メモリの伸長 | 0 ページ（30 ページのまま） | - | 手元の census と段階 1（全反復 0 ページ） |
| K5 | JS の返す配列（`out`） | 1 個（3,000 要素） | glue が表へ登録し終えるまで（一時） | `fw_build_rows` のコードと glue の `F(out)` |
| K6（新規） | JS の走査で作られる wrapper | td 2,000（`firstChild` 1,000・`nextSibling` 1,000）、Text 2,000（`firstChild` 2,000）、根 1,000（`cloneNode` の戻り） | JS が node を参照する間（表に載らない wrapper が実際に残るかは未確認） | `firstChild` 3,000 回・`nextSibling` 1,000 回・`cloneNode` 1,000 回（`nodeType` の確認 2,000 回） |

- **vanilla-base との差**: DOM の node は両方 5,000 個（Text は `nodeValue`／`textContent` で書く 2,000 個）。vanilla は wrapper が tr・td の 3,000 個（`createElement` 3,000 回）で、Text の wrapper は作らない（`textContent` は node を返さない）。fandhe は 5,000 個で、**差は Text の wrapper 2,000 個**。fandhe が外部に持つ表のスロットは 3,000 で、vanilla には無い。vanilla は行データ（オブジェクト 1,000 個・文字列約 2,000 個）を JS のヒープに持つが、fandhe は wasm メモリに持つ
- **K6 を足した理由**: K1・K3 の「参照」は、表のスロットと wrapper の両方を含む。wrapper は、JS が `firstChild` などで node に触れた時点で作られ、表に登録しなくても残る。K1〜K5 だけだと、表のスロットの寄与と wrapper の寄与を分けられない。段階 1 の値を見た後に、`fw_build_rows` と glue を読んで足した。Text の wrapper は、td を `textContent` で書けば作らずに済む（68.12 の `fandhe-nowrap`）
- **K1〜K6 に無いが目立つ確保**: `__externref_table_alloc` の wasm 呼び出し 3,000 回（K1・K3 のスロットの登録に含める）、表の長さ 5,124（warmup で伸び済み）、`cloneNode` 1,000 回（vanilla の `createElement` 3,000 回の相当）、`appendChild`（fandhe 1,000 回・vanilla 3,001 回）。これらは構成にしない（K1〜K6 に含めるか、DOM の量が同じ）
- **K4 を対象外にする**: 段階 1 の全反復（trace 1,500 反復）と、手元の census（warmup・create・clear を通じて 30 ページのまま）で伸長は起きていない。伸長は wasm の実行中（op の窓）にしか起きず、起きないものを外す構成は作れない。vanilla へ「足す」構成は fandhe が create でしない操作を足すことになり、候補にならない。事前に伸ばしておく構成は、仕事を計測窓の外へ移すだけなので候補に数えない（§68.5）。段階 2 の全ランで伸長を読み、1 ページでも出たら K4 を「未検証」へ戻す

