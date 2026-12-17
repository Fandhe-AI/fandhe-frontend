# 性能の再ベースライン（2026-12）: Phase 4 マージ後の再計測と create の詰め直し（§12〜§13）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 12. Phase 4 マージ後の再計測（#4181）

本節は Phase 4 のマージ後に、§2 と同じ手順で再計測した結果である。前は §8 の計測（計測コミット `6c55b041`）、後は今回の計測コミット `86ae6254` である。§1〜§11 の数値は書き換えていない。

### 12.1 計測条件

- 計測コミットは `86ae6254` である。前は §8 の `6c55b041` である
- 計測機は Mac mini（§2 の条件）である。計測日は 2026-12-12 である
- 手順とスクリプトは §8 と同じである。他ユーザーのジョブはなく、静かさの待ち直しは 0 回だった
- 静かさの判定は、1 分平均 load average の閾値 3 未満を基準にした。各ランの 1 分 load は 1.77〜2.32 だった
- 集計規則は §2.2 と同じである。前後のあいだに入った変更は wasm-client・wasm-full・cli の変更である。PR #4280（issue #4277）、#4282、#4283（issue #4278）の 3 件を含む。#4281（`2b48bb61`）は crates/ を変えていない
- 版表記は fandhe CSR が 0.9.4 → 0.10.1 である（xtask は 0.5.3 のまま）
- 前後の差は製品の変化と計測の揺れの両方を含む。揺れの幅は §12.3 で扱う

### 12.2 スコアボード

§1.1 の 8 指標の前後比較である。差は前から後への変化率である。

| # | 指標 | 前（`6c55b041`） | 後（`86ae6254`） | 差 | 注 |
|---|------|------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.1067 ms | 0.1010 ms | −5.3% | 揺れの範囲（§12.3） |
| 2 | SSR 木構築込み（rows1k） | 0.1812 ms | 0.1791 ms | −1.2% | 揺れの範囲（§12.3） |
| 3 | SSG（docs-site 622 ページ、total） | 414.2 ms | 399.4 ms | −3.6% | 内訳は §12.7 |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 8.1 ms | 7.9 ms | −2.5% | §12.4 |
| 6 | CSR update（total） | 2.5 ms | 2.2 ms | −12.0% | §12.4・§12.5 |
| 7 | CSR clear（total） | 0.7 ms | 0.7 ms | ±0 | §12.4 |
| 8 | payload（gzip） | 48,779 B | 48,865 B | +86 B（+0.18%） | 内訳は §12.6・§12.6.1 |

残課題は Phase 5（#4284）として起票済みである。#4285（payload。#4283 の増分を削る）、#4286（CSR create の詰め直し）、#4287（keyed 適用中の同期的な外部変更のテスト。#4283 の事後セキュリティ監査 MEDIUM の対応）である。

### 12.3 SSR

rows1k と rows10k の p50 中央値（ms）の前後比較である。5 ラン中央値である。

| framework | rows1k 前 | rows1k 後 | rows10k 前 | rows10k 後 |
|-----------|-----------|-----------|------------|------------|
| **fandhe 描画のみ** | 0.1067 | 0.1010 | 0.9940 | 0.9673 |
| **fandhe 木構築込み** | 0.1812 | 0.1791 | 1.748 | 1.747 |
| leptos（解放込みの上界） | 0.1515 | 0.1540 | 1.482 | 1.452 |
| svelte | 0.1836 | 0.1818 | 1.895 | 1.841 |
| solid | 0.2279 | 0.2249 | 2.617 | 2.535 |
| sailfish（木なし） | 0.1015 | 0.0949 | 0.9235 | 0.8904 |
| hypertext（木なし） | 0.0963 | 0.0940 | 0.8697 | 0.8412 |
| maud（木なし） | 0.1023 | 0.1030 | 0.9551 | 0.9350 |

- 木構築込みの比は、fandhe を 1 としたとき leptos 0.86 である（前は 0.84）。svelte は 1.02、solid は 1.26 である
- 再ビルドしていない比較対象（svelte・solid・sailfish・hypertext・maud）の rows1k は −6.5%〜+0.7% の範囲で動いた。leptos は +1.7% である。fandhe の SSR 経路は、前後のあいだに変わっていない。したがって、fandhe の SSR の短縮（−5.3%・−1.2%）は製品の変化ではなく計測の揺れと考えられる。この回の揺れの幅は 2〜7% 程度である
- 外れ値は主に Rust 系列のラン 1 に集まっている。詳細は §12.8 である
- writer 系列（`workload_schema_version` 3）は fandhe の行だけにある。rows1k の中央値は次のとおりである

| 系列 | 前（rows1k） | 後（rows1k） |
|------|--------------|--------------|
| `writer_rows1k` | 0.1498 ms | 0.1431 ms |
| `writer_fmt_rows1k` | 0.1065 ms | 0.1018 ms |

- leptos の rows1k は 5 ラン中 1 ラン（ラン 1、0.3410 ms）が外れ値だった。詳細は §12.8 である

### 12.4 CSR

各系列の p50 中央値（ms）を「前→後」で示す。前は §8.4 の値（`6c55b041`）である。

| framework | create | update | clear | create_op | update_op | clear_op |
|-----------|--------|--------|-------|-----------|-----------|----------|
| vanilla | 6.1→5.9 | 7.1→6.8 | 0.5→0.5 | 0.6→0.6 | 1.2→1.2 | 0.5→0.5 |
| react | 7.2→7.1 | 1.9→1.8 | 0.9→0.9 | 1.6→1.6 | 0.3→0.3 | 0.9→0.9 |
| preact | 6.6→6.5 | 1.9→1.8 | 0.6→0.6 | 1.0→1.0 | 0.3→0.3 | 0.6→0.6 |
| vue | 6.7→6.5 | 2.3→2.2 | 0.7→0.7 | 1.1→1.0 | 0.7→0.7 | 0.7→0.7 |
| svelte | 8.0→7.9 | 2.3→2.2 | 0.8→0.8 | 2.5→2.4 | 0.7→0.7 | 0.8→0.8 |
| lit（clear は異常値） | 7.5→7.4 | 1.6→1.6 | 807.4→836.1 | 1.5→1.5 | 0.1→0.1 | 807.1→835.8 |
| **fandhe** | **8.1→7.9** | **2.5→2.2** | **0.7→0.7** | **2.2→2.2** | **0.9→0.6** | **0.6→0.7** |

fandhe の 5 ラン（ラン 1〜5）の値は次のとおりである。

| 系列 | 5 ランの値（後） | 中央値（後） |
|------|------------------|--------------|
| create | 7.7, 7.7, 8.1, 7.9, 7.9 | 7.9 |
| update | 2.1, 2.2, 2.2, 2.1, 2.3 | 2.2 |
| clear | 0.7, 0.7, 0.7, 0.7, 0.7 | 0.7 |
| create_op | 2.2, 2.2, 2.1, 2.3, 2.2 | 2.2 |
| update_op | 0.6, 0.6, 0.6, 0.6, 0.6 | 0.6 |
| clear_op | 0.7, 0.7, 0.7, 0.7, 0.7 | 0.7 |

- update は 2.5 から 2.2 ms に約 12% 短くなった。DOM 読み出しの削減（§12.5）と対応する
- update_op は 0.9 から 0.6 ms に短くなった（−33%）。5 ラン中すべてが 0.6 ms だった。#4283（PR、issue #4278）の効果を確認した
- 他フレームワークの update_op は横ばいである（vanilla 1.2、react 0.3、preact 0.3、vue 0.7、svelte 0.7、lit 0.1 ms）。fandhe だけの変化である
- create は 8.1 から 7.9 ms（−2.5%）である。vanilla −3.3%、vue −3.0%、react −1.4% と同じ揺れの範囲である。create_op は 2.2 ms のままで、割り当て数（17,046）とバイト数も前回と同じである。§10.3 で見込んだ create の読み出しの減少（7,005 から約 5,003 回）は見られない（§12.5）。#4280（issue #4277）の効果は確認できない
- clear_op は前回の 5 ラン（0.6, 0.6, 0.6, 0.7, 0.7 ms）と比べて、今回は 0.7 ms が 5 ラン（後）である。0.1 ms 刻みの差で、#4283 の監視処理による 0.1 ms 未満の悪化の可能性として記録する。確証はない
- CSR の時間は 0.1 ms 刻みである。lit の clear は異常値（約 800 ms）で、参考扱いである

### 12.5 DOM 呼び出し数と割り当て数

fandhe の値である。5 回の反復はすべて同値だった（`deterministic: true`）。

| 操作 | DOM 合計（前→後） | 内訳（後） | allocs（前→後） | bytes（前→後） |
|------|-------------------|------------|-----------------|----------------|
| create | 12,013 → 12,017 | read 7,009 / write 4,003 / create 1,005 | 17,046 → 17,046 | 971,298 → 971,298 |
| update | 4,810 → 2,613 | read 2,513 / write 100 / create 0 | 13,438 → 12,337 | 737,769 → 701,886 |
| clear | 11 → 15 | read 14 / write 1 / create 0 | 1,024 → 1,024 | 93,420 → 93,420 |

- update の読み出しは 4,710 → 2,513 に減った（−2,197）。適用の最後の全行照合（`verify_final`）を外部変更の監視で省いた効果である（§11）
- update の割り当ては 13,438 → 12,337 に減った（−1,101）
- create の読み出しは 7,005 → 7,009、clear の DOM 呼び出しは 11 → 15 に増えた。増分はすべて `MutationObserver.takeRecords` の計数分である。計数対象（`bench/csr/lib/dom-counters.mjs`）に MutationObserver が加わり、create・update・clear で 4 回ずつ数えられるようになった
- 工程別（`--stages`）の 7 行はすべて `rows_ok`・`escape_ok` が true だった。`stage_sum_matches` は fandhe の行だけ true で、他の 6 種は null である

### 12.6 payload

gzip の値（B）である。前は §8.6 の値である。

| framework | 前（gzip） | 後（gzip） | 差 | 内訳（後、raw / gzip） |
|-----------|------------|------------|----|------------------------|
| **fandhe** | 48,779 | **48,865** | +86（+0.18%） | wasm 104,231 / 45,215（前 45,726）、glue 9,714 / 3,446（前 2,849）、bootstrap 421 / 204 |
| leptos | 41,611 | 41,611 | ±0 | wasm 95,264 / 37,566 |
| fandhe-thin | 16,895 | 16,895 | ±0 | wasm 32,568 / 15,484 |

- fandhe の wasm の gzip は 511 B 減り、glue の gzip は 597 B 増えた。差し引きで +86 B である
- payload は決定的である。`6c55b041` で再ビルドした fandhe は 48,779 B を再現した（§12.6.1）

### 12.6.1 commit 別の切り分け

各 commit で fandhe だけを再ビルドして測った。生データは `payload-bisect.log` である。

| commit | PR | fandhe gzip | 差 | wasm gzip | glue gzip |
|--------|----|-------------|----|-----------|-----------|
| `6c55b041` | §8 の計測 | 48,779 | — | 45,726 | 2,849 |
| `b78eede8` | #4280 | 48,790 | +11 | 45,737 | 2,849 |
| `04ee8a4d` | #4282 | 47,147 | −1,643 | 44,094 | 2,849 |
| `86ae6254` | #4283 | 48,865 | +1,718 | 45,215 | 3,446 |

- #4280 の増分は 11 B で、ほぼ動いていない
- #4282 で wasm が 1,643 B 減った（wasm 45,737 → 44,094）
- #4283 で wasm が 1,121 B、glue が 597 B 増えた。最後の増分 +1,718 B はすべて #4283 によるものである。#4281 は crates/ を変えていないため、切り分けの対象から外した。glue の増分の内訳は §12.6.2 に記録した

### 12.6.2 #4283 の増分の内訳と削減（#4285）

計測条件は §12.6.1 と異なる。機種は Mac mini ではなく `Mac16,6`、wasm-bindgen-cli は 0.2.127（lock と一致、一時ディレクトリへ導入）、wasm-opt は pin の 116 ではなく 129 である。ビルド手順は bench/csr/fandhe/build.sh と同じ（`wasm-bindgen --target web`、`wasm-opt -Os`、esbuild minify、gzip -9）。絶対値は §12.6.1 と比べられず、下の値は同一環境での相対差だけを見る。

#### 内訳（`04ee8a4d` → `86ae6254`、同一環境）

| 区分 | 増分（gzip） |
|------|--------------|
| wasm | +975 B（43,631 → 44,606） |
| glue | +604 B（2,861 → 3,465） |
| 合計 | +1,579 B |

glue の追加要素（minify 前の差分）は次のとおり。

- `MutationObserver` の `new`・`observe`・`takeRecords`・`disconnect` の import
- `MutationObserverInit` 用の `new Object()` と setter 4 種（`childList`・`attributes`・`subtree`・`attributeFilter`）の import
- `Array.length` の import
- `Closure` の仕組み一式（`makeMutClosure`・`FinalizationRegistry` による `CLOSURE_DTORS`・`_wbg_cb_unref`・invoke adapter・cast 2 種）
- `attributeFilter` の `Box<[JsValue]>` 受け渡し（`getArrayJsValueFromWasm0` と cast）

wasm は `apply_keyed_list_core` が正味で約 850 B（opt 前）増えたのが最大で、`keyed_dom.rs` / `keyed_children_cache.rs` の `Watch` 分岐・`reopen_if_changed` に由来する。`child_list_watch` 自体の関数は小さい。

#### 試した候補と結果（同一環境の gzip 合計）

| 状態 | 合計 | 直前との差 | 採否 |
|------|------|------------|------|
| #4283 のまま | 48,071 | — | — |
| options を定数 JSON の `JSON.parse` 1 回に集約し、`attributes` の指定を省く | 47,764 | −307 | 採用 |
| `Closure` をやめ、`Array.prototype.fill` を束縛した関数で長さ 1 の sink を上書きする（当初は `push` の積み上げ、保持が無制限になるためレビューで差し替え） | 47,525 | −239 | 採用 |
| `#4282` 直後（参考） | 46,492 | — | — |

- options の JSON 化で setter 4 種・`new Object()`・配列受け渡しの import が消える。`attributeFilter` の指定は `attributes` を暗黙に有効にするため `attributes: true` を省いた。JSON 中の `data-key` と `KEY_ATTR` の一致は単体テストで固定した
- `Closure` の除去で `makeMutClosure`・`FinalizationRegistry`・adapter が glue から消える。bench の構成でこれを引き込んでいたのは `ChildListWatch` だけである
- sink の保持は常に直近 1 バッチ（`MutationRecord` と、それが参照する追加・削除ノード）に限る。`push` では適用の間の外部変更が続くと配送のたびに積み上がるため、上書きにした。`take_changed` で `null` へ戻す。未適用の間に積む配送の量は MutationObserver 自身のキューと同程度で、1 バッチ分が増えるだけである
- 差は合計で −546 B（`push` 版の測定値。`fill` へ変えた後の再測定は未実施）（#4283 の増分 1,579 B のうち 35 %）。検知の網羅性は変えていない（配送済みレコードは sink が `null` でないことで、未配送は 2 つの `takeRecords` で見る）

#### 残した増分とその理由

- 残りの +1,033 B（wasm の大半）は `keyed_dom.rs` / `keyed_children_cache.rs` 側の分岐で、update の DOM 読み出し約 2,200 回減を成り立たせる分である。#4287 が同じファイルを触るため、このイシューでは縮めていない
- observer を 1 つにまとめる案は採らなかった。同じ target への 2 回目の `observe` は options を置き換えるため、直下の `childList` と subtree の `data-key` を 1 つで覆えない。subtree の `childList` を受け入れる設計変更になり、自前更新がレコードを残して全行照合へ戻る

#### 非退行と未検証

- update の DOM 読み出し（`run_counters.mjs --stages`、alloc-counter 入りビルド）は bulk で 2,513 回。#4283 の値と同じで増えていない
- wasm-client のブラウザテスト 57 件（#4283 で追加した 4 件を含む）と native テストは通った（Chrome for Testing 159）
- **未検証**: pin 環境（Mac mini・wasm-opt 116）での payload の絶対値と、PROTOCOL §7 の create / update / clear の時間。コールバックが `Array.prototype.fill` の呼び出しに変わっただけで DOM 呼び出しは増えていないが、時間は測っていない

### 12.7 docs-site

工程別の中央値（ms）である。ページ数は 622 である。

| 工程 | 前（中央値） | 後（中央値） | 差 |
|------|--------------|--------------|----|
| `total_ms` | 414.2 | 399.4 | −3.6% |
| `page_tree_ms` | 174.4 | 166.7 | −4.4% |
| `generate_pages_ms` | 56.5 | 56.0 | −0.9% |
| `search_index_ms` | 50.4 | 49.2 | −2.4% |
| `linkcheck_ms` | 50.1 | 49.5 | −1.2% |

- 後の `total_ms` に占める `page_tree_ms` の割合は 42% である
- 5 ラン中央値の `total_ms` は 399.4 ms である。ラン 1 だけが 412.5 ms と高めだった
- 短縮は §12.3 の揺れの範囲にとどまる。原因は本計測では切り分けていない

### 12.8 出力検証と外れ値

- SSR は全 5 ラン・各 14 行で `escape_ok`・`row_count_ok` がすべて true だった。`writer_identical_ok` は fandhe-frontend の行にだけあり、全ランで true だった
- CSR は全 5 ラン・各 7 行で `rows_ok`・`escape_ok` がすべて true だった
- counters と counters-stages は全 7 行ずつで `rows_ok`・`escape_ok` が true だった。`deterministic` は両ファイルの全行で true だった（行内の各操作にも同じ値がある）
- `stage_sum_matches` は counters-stages の 7 行すべてにある。fandhe の行は true が 4 箇所、他の 6 行は null である。false はない
- 生データ全体の真偽値は、`escape_ok` が 119 行、`row_count_ok` が 70 行、`rows_ok` が 49 行、`writer_identical_ok` が 5 行で、すべて true だった。false は 0 件である
- 外れ値は次のとおりである
  - 外れ値はラン 1 の Rust 系列に集まっていた。rows1k の比較は、sailfish が 0.2507 ms（ラン 2〜5 は 0.0927〜0.0979 ms）、maud が 0.2796 ms（同 0.1020〜0.1035 ms）、hypertext が 0.2125 ms（同 0.0909〜0.0943 ms）、leptos が 0.3410 ms（同 0.1497〜0.1552 ms）である。JS 勢（solid・svelte）と fandhe のラン 1 は、ほかのランと同じ範囲だった（fandhe の rows1k は 0.1076 ms で、ラン 2〜5 は 0.0981〜0.1042 ms だった）
  - 原因は未確認である。計測機の一時的な状態の可能性がある。中央値は外れ値の影響を受けないため、比較の結論は変わらない。前回（§8.8）の「leptos の範囲は狭い」という記述とは異なる点として記録する
  - fandhe の木構築込み（rows1k）は、ラン 1 が 0.1886 ms で、ほかの 4 ラン（0.1704〜0.1792 ms）より高めだった

### 12.9 生データの添付

- 生データ 19 ファイルを [`docs/reports/assets/perf-rebaseline-2026-12c/`](assets/perf-rebaseline-2026-12c/) に置いている
  - `ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`（JSON の行のみ）
  - `payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`
  - `payload-bisect.log`（§12.6.1 の commit 別の切り分け）
- 置いたファイルについて、ユーザー名・計測機の接続名・ホームディレクトリの絶対パス（`/Users/` を含む語）を grep で確かめ、0 件だった

## 13. CSR create の詰め直し（#4286）

### 13.1 #4280 で create が動かなかった理由

- ベンチの create は clear の直後に呼ばれる。clear は `Achieved` で終わり、空の children キャッシュと `ChildListWatch` を持ち越すため、create は #4280 が直した `adopt` の経路を通る。経路を通っていないという仮説は当たっていない
- 効果を打ち消したのは #4283（`86ae6254`）で入った適用後の `take_changed` である。自分の 1,000 行の挿入（`DocumentFragment` の `insert_before` が親に積む childList レコード 1 件）を外部変更として拾い、`reopen_if_changed` が未検証へ戻す。その結果 `verify_final` の `scan()` が全行を照合する（`firstElementChild` 1 回、`getAttribute(data-key)` 1,000 回、`nextElementSibling` 1,000 回、行ごとの `String`）
- #4280（`b78eede8`）には `reopen_if_changed` / `take_changed` が無く、計測した `86ae6254` には両方が入っていた。#4280 単独の効果は一度も観測されていない

### 13.2 本変更

- 束縛点の走査を省く（`keyed_dom.rs`）: 束縛点をプロトタイプ上で 1 回だけ解決して `CharacterData` のハンドルで保持する。値と `data-key` をプロトタイプへ書いてから `cloneNode(true)` で複製する。行ごとの `firstChild` / `nextSibling` の走査（999 行 × 5 回前後）が無くなり、書き込みは `set_data` / `set_attribute` のままで `innerHTML` は使わない
- キー複製を減らす（`keyed_apply.rs`）: 挿入区間の `run_nodes` を `&str` の借用にし、`inserted_keys`（全キーの複製）はテンプレート経路では作らない。トレイトの `create_items_from_template` は `&[(&str, &Node)]` を受ける。1 行あたり `String` の割り当てが 2 回減る見込み
- version: wasm-client 0.10.2 / wasm-full 0.49.12 / cli 0.5.21

### 13.3 計測状況

- native テスト（166 件）、clippy（native・wasm32）、`check-dep-versions`、`check-bench-locks.sh` は通過した
- この環境では wasm-bindgen-cli が bench の lock（0.2.127）と一致せず（0.2.128）、chromedriver も無いため、`run_counters.mjs` による DOM 呼び出し数・割り当て数の前後計測と browser テストは未実施（未検証）。上記の減少量は計画時の算出であり実測値ではない
- Mac mini（PROTOCOL §7）での create_op・total の時間比較は未実施（要対応・人手）

### 13.4 見送り

- 自前の childList レコード数を差し引いて create の最後の全行照合を省く案（読み出し約 2,000 回・割り当て約 1,000 回の削減見込み）は、browser テストで件数の仕様を確かめられない環境のため入れていない。適用中の同期的な外部変更の検知（#4287）と両立する設計が必要で、別途対応する

