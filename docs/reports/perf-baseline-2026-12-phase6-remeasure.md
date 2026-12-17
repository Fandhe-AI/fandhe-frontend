# 性能の再ベースライン（2026-12）: Phase 6 マージ後の再計測と create の呼び出しまとめ・文字列 intern（§19〜§22）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 19. Phase 6 マージ後の再計測（#4181）

本節は Phase 6 のマージ後に、§14 と同じ手順で再計測した結果である。前は §14 の計測コミット `dd979a4b`、後は今回の計測コミット `0e4eaba6` である。前の時間と counters は §14 の値（生データは `assets/perf-rebaseline-2026-12d/`）を使い、`dd979a4b` を作り直したのは payload の照合（§19.5）だけである。§1〜§18 の数値は書き換えていない。§16.2 と §17.2 で未検証として残した項目は、本節の計測で検証した（§19.4）。

### 19.1 計測条件

- 計測コミットは後が `0e4eaba6`、前が `dd979a4b` である
- 計測機は Mac mini（§2 の条件）である。計測日は 2026-12-13 である
- 手順とスクリプトは §14 と同じである。SSR と docs-site はラウンド 1〜5 の 5 ラン中央値を採り、CSR はラウンド 1〜4・6 の 5 回の中央値を採った（後述）
- 前後のあいだに入った変更は次の 6 件である
  - #4304（`db73cfb0`、issue #4302）: 計測のみ
  - #4305（`57bca907`、issue #4297）: create の最終全行照合を childList レコード数の一致で省く（§16）
  - #4308（`e4d131ee`、issue #4303）: `apply_ops_with_items` に `#[inline(never)]` を付ける（§15.7）
  - #4306（`18f18196`、issue #4299）: core の `has_duplicate_keys` を集合による重複判定へ置き換える
  - #4309（`b469aac3`、issue #4298）: keyed 挿入経路のキー複製とテンプレート値 Vec をなくす（§17）
  - #4307（`0e4eaba6`、issue #4300）: glue JS から型判定用の import と `console.warn` を除き、型判定を `nodeType` による再検査へ置き換える（§18）
- 版表記は fandhe CSR が wasm-client 0.10.3 → 0.11.1 である
- 環境は §14 と同じである。rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80、AC 電源である
- 計測は 3 組行った。1 組目は Spotlight の索引処理（自分のビルドが契機）と重なったため途中で止め、不採用とした。3 組目の回し直しは、全ラウンドで他の利用（rustc のビルド等）と重なり、全 FW が 10〜20% 遅く出たため不採用とした。2 組目を採用する
- 採用した 2 組目のラウンド 5 は、他の利用（rustc のビルド等）と重なった。このため CSR が全 FW で最大値になり、docs-site は 540.7 ms になった。CSR のラウンド 5 は他プロセスとの重なりで参考扱いとし、同日に CSR だけのラウンド 6 を追加で取った。CSR はラウンド 1〜4・6 の 5 回の中央値である。SSR と docs-site はラウンド 1〜5 の 5 ラン中央値のままである。ラウンド 5 の生データ（`csr-run5.jsonl` 等）は参考として残した
- ラウンド 6 は、同じ計測コミット `0e4eaba6` の同じ成果物で `bench/csr/run_csr.mjs` を 1 回実行した。fandhe の wasm の sha256 は `payload-bisect-sha.log` の `0e4eaba6` の行と一致する。開始前に、1 分 load average が 3 未満で CPU 20% 以上の他プロセスが無い状態を 30 秒おきに 3 回続けて確かめた。計測中は `top` を約 3 秒おきに採り、自分以外に CPU 15% 以上のプロセスが出ないことを確かめた。1 回目の試行は索引処理等と重なったため不採用とし、2 回目（開始時の load average 1.14）を採用した。計測中に `top` を回した点は、ラウンド 1〜5 と条件が違う
- ラウンド 6 は静かさの条件を満たしたが、各 FW の大半の系列でラウンド 1〜4 より遅く、5 回中の最大値になった。create はラウンド 1〜4 の中央値より 8〜16% 遅い（fandhe 7.8 ms、vanilla 6.6 ms 等）。原因は特定していない。CSR の中央値は、ラウンド 1〜5 の 5 回で採っても全系列で同じになる
- 採用組の実測ラン直前の 1 分 load average は 1.26〜2.60（中央値 2.19）だった。静かさの待ち直しは、ラウンド 5 の前に 3 回（各 180 秒）行った
- 出力の検査（`escape_ok`・`row_count_ok`・`rows_ok`・`writer_identical_ok`・`deterministic`・`stage_sum_matches`）は、すべて true だった。false は 0 件である
- 再現性を確かめた。`dd979a4b` を作り直した wasm の sha256 は 12d の成果物と一致した。照合結果は `payload-bisect-sha.log` に残した
- 生データは [`docs/reports/assets/perf-rebaseline-2026-12e/`](assets/perf-rebaseline-2026-12e/) に置いた。このディレクトリには #4304・#4308 が先に置いた別ファイル 8 個（`*-4303-*`、`candidates.log`、`twiggy-*`）がある。本節の生データは 12d と同名の 20 ファイル（`ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`、`payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`、`payload-bisect.log`、`payload-bisect-sha.log`）と、CSR のラウンド 6 の `csr-run6.jsonl` の計 21 ファイルである。`csr-run6.jsonl` は、他のラウンドと同じく `notes` から Chrome 実行ファイルの絶対パスを除いた。`payload-bisect.log` は 12d と形式が少し違う。`raw=` を足し、先頭に `dd979a4b`、末尾にベンチアプリの src を戻した行がある

### 19.2 スコアボード

§14.2 の 8 指標に、CSR の create_op と update_op を加えた表である。差は前から後への変化率である。

| # | 指標 | 前（`dd979a4b`） | 後（`0e4eaba6`） | 差 | 注 |
|---|------|------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.0981 ms | 0.1000 ms | +1.9% | 揺れの範囲（§19.6） |
| 2 | SSR 木構築込み（rows1k） | 0.1693 ms | 0.1753 ms | +3.5% | 揺れの範囲（§19.6） |
| 3 | SSG（docs-site 622 ページ、total） | 395.3 ms | 394.9 ms | −0.1% | 揺れの範囲（§19.6） |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 7.2 ms | 7.0 ms | −2.8% | 他 FW の揺れと同程度（§19.3） |
| 6 | CSR create_op | 1.8 ms | 1.5 ms | −16.7% | 改善（§19.3） |
| 7 | CSR update（total） | 2.1 ms | 2.1 ms | ±0 | §19.3 |
| 8 | CSR update_op | 0.6 ms | 0.6 ms | ±0 | §19.3 |
| 9 | CSR clear（total） | 0.7 ms | 0.7 ms | ±0 | §19.3 |
| 10 | payload（gzip） | 48,813 B | 46,244 B | −2,569 B（−5.3%） | 内訳は §19.5 |

### 19.3 CSR

fandhe の CSR の値（ms）である。前は §14.3 の 5 ラン中央値（`dd979a4b`）で、後はラウンド 1〜4・6 の 5 回の中央値である。ラウンド 5 は他プロセスとの重なりで参考扱いである（§19.1）。

| 系列 | 前 | 後 | 注 |
|------|----|----|----|
| create | 7.2 | 7.0 | 後の範囲は 6.9〜7.8、前の範囲は 7.2〜7.3 で重なる。ラウンド 1〜4 は 6.9〜7.0 で、ラウンド 6 が 7.8 である |
| create_op | 1.8 | 1.5 | 他 FW は ±0〜0.1 ms で、fandhe の変化だけが大きい。後の範囲は 1.5〜1.8 で、前の範囲 1.8〜1.9 と重なるのはラウンド 6 の 1.8 だけである |
| update | 2.1 | 2.1 | ±0 |
| update_op | 0.6 | 0.6 | ±0 |
| clear | 0.7 | 0.7 | ±0 |

- 他 FW の create も −1.7%〜+2.9% 動いた（vanilla 6.0 → 5.9、react 6.9 → 7.1 等）。fandhe の −2.8% はこの幅と同程度で、create の改善は揺れと区別できないと判断する
- 時間は commit ごとに切り分けて測っていない。前後の 2 点の比較である
- 他 FW との順位（ラウンド 1〜4・6 の 5 回の中央値、ms）は次のとおりである
  - create: vanilla 5.9、preact 6.3、vue 6.5、fandhe 7.0、react 7.1、lit 7.4、svelte 7.9。fandhe は 5 位から 4 位になった。react との差は 0.1 ms である。vanilla との差は 1.2 → 1.1 ms、preact との差は 0.8 → 0.7 ms、vue との差は 0.8 → 0.5 ms である
  - update: lit 1.6、react 1.8、preact 1.8、fandhe 2.1、vue 2.2、svelte 2.3、vanilla 6.8。4 位のまま。lit との差 0.5 ms は不変である
  - clear: vanilla 0.5、preact 0.6、fandhe 0.7、vue 0.8、svelte 0.8、react 0.9、lit 810.6（参考、従来どおり異常値）。vue が 0.7 → 0.8 になったため、3 位タイから単独 3 位になった。fandhe の値は変わらず、vanilla との差 0.2 ms も不変である
  - create_op: vanilla 0.6、preact 1.0、vue 1.0、fandhe 1.5 = lit 1.5、react 1.6、svelte 2.5。6 位から 4 位タイになった

### 19.4 counters（fandhe、前 → 後）

| 操作 | DOM 読み出し | 割り当て（allocs） | bytes |
|------|--------------|--------------------|-------|
| create | 2,019 → 20 | 15,047 → 10,046 | 949,558 → 787,530 |
| update | 2,513 → 3,013 | 12,337 → 10,337 | 701,886 → 574,722 |
| clear | 14 → 14 | 1,024 → 24 | 93,420 → 25,122 |

- 他 6 FW の counters は 12d の生データ（§14 の値）と完全に一致した
- §16.2 の検証: create の `getAttribute` は 1,001 → 1、`nextElementSibling` は 1,000 → 0 となり、目標（1 回以下）どおりである。apply 段の割り当ては create 6,037 → 1,036 で、目標（約 4,000 回以下）を満たす
- §17.2 の検証: 目標（create 3,000 回以下、update 2,500 回以下）は、apply 段の割り当て数（create 1,036、update 4,328 → 2,328）として読むと満たす。§17.2 は数の単位を明示していないため、update の見込み 2,200〜2,300 回と値が近いことから、この読みを取った
- §17.2 の「DOM 呼び出し数の不変」は、全体としては満たしていない。update の DOM 読み出しは 2,513 → 3,013（+500）で、増分は全て `Node.nodeType:get`（400 → 900）である。create も `nodeType` が +2 増えた。`nodeType` を除く update の読み出しは 2,113 回で、前後とも同じである
- update の +500 は、#4307 の型の再検査（`nodeType` による fail-closed 判定）によると推定する。ただし commit ごとの counters は測っていない
- 時間の update は 2.1 ms のまま変わらない

### 19.5 payload（gzip、commit ごと）

| commit | glue JS | wasm | 合計（bootstrap 204 B を含む） | 直前との差 |
|--------|---------|------|-------------------------------|------------|
| `dd979a4b`（前） | 3,168 | 45,441 | 48,813 | — |
| `57bca907`（#4305） | 3,168 | 45,566 | 48,938 | +125 |
| `e4d131ee`（#4308） | 3,168 | 45,197 | 48,569 | −369 |
| `18f18196`（#4306） | 3,168 | 43,947 | 47,319 | −1,250 |
| `b469aac3`（#4309） | 3,168 | 43,797 | 47,169 | −150 |
| `0e4eaba6`（#4307、後） | 2,902 | 43,138 | 46,244 | −925 |

- 正味は −2,569 B（gzip、−5.3%）である。raw 合計は 114,450 → 108,690 B である
- fandhe-thin と leptos は、作り直した wasm の sha256 が 12d と一致し、値は変わらない（§19.7 の順位も同じ）
- #4307 の切り分けは次のとおりである。`0e4eaba6` にベンチアプリの src だけ `b469aac3` の版を当てて作り直すと 46,853 B になる。#4307 の −925 B は、ベンチアプリ側（`window()` から `document` の参照への置き換え）が −609 B、製品側が −316 B である。ベンチアプリ側を除いた製品側の正味は −1,960 B である
- ベンチアプリ側の −609 B は、製品のアプリが `window()` を使う場合には効かない。wasm-client 側の削減とは分けて読む

### 19.6 SSR と docs-site

fandhe の SSR と docs-site（5 ラン中央値、前 → 後）は次のとおりである。

| 系列 | 前 | 後 | 差 |
|------|----|----|----|
| SSR rows1k 描画のみ | 0.0981 ms | 0.1000 ms | +1.9% |
| SSR rows1k 木構築込み | 0.1693 ms | 0.1753 ms | +3.5% |
| SSR rows10k 描画のみ | 0.9318 ms | 0.9541 ms | +2.4% |
| SSR rows10k 木構築込み | 1.6806 ms | 1.7383 ms | +3.4% |
| SSR writer_rows1k | 0.1424 ms | 0.1444 ms | +1.4% |
| SSR writer_fmt_rows1k | 0.1079 ms | 0.1010 ms | −6.4% |
| docs-site total | 395.3 ms | 394.9 ms | −0.1% |

- 今回の変更には core の keyed 差分（#4306・#4309）が含まれる。それでも SSR の値は揺れの範囲と判断する。ラウンド 1〜4 だけなら、rows1k の描画のみは −1.2%、木構築込みは +1.8% である
- 比較対象の変化は svelte −0.3%、solid +0.7%、leptos −5.1% だった
- Rust 系列の外れ値は、ラウンド 1 と 5 で 2〜2.5 倍遅く出た（§12.8 と同じ傾向）。中央値への影響はない

### 19.7 まとめ

本計測の時点で、#4181 の受入基準「CSR 全操作で 1 位か最速勢と同率、payload は Rust/WASM 勢で最小」は満たしていない。事実は次のとおりである。

- create 7.0 ms は vanilla 5.9・preact 6.3・vue 6.5 に届かない。create の時間の大半（約 5.5 ms）は全 FW 共通のレイアウト・描画で、差は op 段（create_op 1.5 ms、vanilla 0.6、preact・vue 1.0）にある
- update 2.1 ms は lit 1.6 に届かない
- clear 0.7 ms は vanilla 0.5 に届かない（差 0.2 ms）
- payload 46,244 B は leptos 41,611 B より 4,633 B 大きい。Rust/WASM 勢で最小ではない。leptos との差は 7,202 → 4,633 B に縮んだ
- 改善は create_op（−16.7%）と payload（−5.3%）である。create（−2.8%）は他 FW の揺れと同程度で、改善とは言い切れない。update と clear は変わらない。SSR と docs-site は揺れの範囲である

### 19.8 詰めきれない要因

- create の時間の大半は全 FW 共通の描画で、fandhe と他 FW の差は op 段にある（§19.7）。本節の計測は op 段の差を縮める追加の変更を含まない
- update 2.1 ms を lit 並み（1.6 ms）にするには、行単位の dirty 追跡（signal 相当）が要る。これは `docs/policy/intentional-non-adoption.md` で非採用とした設計である。加えて REQ-1 の既定エスケープ維持と、外部変更からの自己修復のための読み出し（`nodeType` の再検査を含む）が残る
- payload は、panic=abort を §3.11 で確認しており、wasm の既定として既に効いている（`.cargo/config.toml` は変えていない）。追加の効果はなかった。-Oz は §18 で手元の wasm-opt（pin 116 ではない）により試したが、pin 環境では未検証である
- 後続の候補（事実として列挙する。起票はまだしていない）: update の `nodeType` 再読み取り（+500 回）は、`child_kind` で読んだ結果を同じハンドルで再利用すれば、fail-closed を保ったまま消せる可能性がある。未検証である

## 20. #4316 create の data-key の書き込み方式（Attr.value 代入）

- 変更: `create_items_from_template` が data-key の `Attr` を 1 回だけ取得し、行ごとに `Attr.value` へ代入する。`setAttribute` の属性名文字列を行ごとに JS へ渡さない。
- 計測: 未検証（この実行環境では Mac mini での交互ラン 5 回以上を実施していない）。採否は「構造上、行ごとの文字列受け渡しが 1 本減り、悪化要因がない」ことによる暫定採用で、前後比較は Mac mini で別途行う。
- counters の注記: `Attr.value:set` と `Element.getAttributeNode` は `bench/csr/lib/dom-counters.mjs` の計数対象外のため、見かけの write 減少は数えられない API への移動を含む。実質の書き込み回数は同じ。
- 空の追加先への挿入方式（fragment と切り離しの比較）: 未検証。切り離し方式は counted read +2 / write +1、親の childList 変更、`OwnChildList` 件数の N 化と失敗時ロールバックが必要なため、fragment 方式を据え置いた。

## 21. create の行生成を 1 回の JS 呼び出しにまとめる案のスパイク（#4315）

製品コードは変えず、`create_items_from_template`（`keyed_dom.rs`）を `inline_js` の小さな JS 関数 1 回へ差し替えた版を作って、現行と比べた。本実装するかはユーザー判断である。

### 21.1 変更内容

- 束縛点パス・キー・各行の束縛点の値を、平坦化した `&[u32]` と 1 本の `&str`（行ごとに「キー → 値」、終端位置は UTF-16 単位の累積）で JS へ渡す。JS は束縛点を 1 回だけ辿り、行ごとに `.data =` と `setAttribute("data-key", …)` のあと `cloneNode(true)` する。戻り値は `Vec<JsValue>`。要素数が違う・例外・型違いは空配列を返し、Rust 側が `None`（個別生成へフォールバック）にする
- DOM への書き込みは `.data =` と `setAttribute` だけ。`innerHTML`・`outerHTML`・`insertAdjacentHTML`・`document.write`・`createContextualFragment`・`DOMParser` は使わない（snippet を grep して 0 件）。属性名は JS 内の定数で、外部から受けない
- `insert_before_batch`（fragment への 1 行ずつの追加）は変えていない。ここも JS へ移す案は本スパイクでは作っていない
- 差し替えは `bench/create-batch/create-batch.patch`。`bench/create-batch/spike.sh build` が固定 BASE（`0e4eaba6`）を `git archive` で一時ディレクトリへ展開し、パッチなし（base）とパッチあり（batch）を同じパスで順にビルドする。製品クレート・`bench/csr`・lock は変えない

### 21.2 計測条件

- 機種 `Mac16,6`（M4 Max。PROTOCOL §7 の Mac mini ではない）、Chrome 158、wasm-bindgen-cli 0.2.127・wasm-opt 116（`cargo install --locked` で一時 root へ導入。グローバル環境と lock は不変）
- base と batch を交互に 6 ラン。`rows_ok`・`escape_ok` は全ランで真
- 各ランの直前の loadavg は 28 前後で、PROTOCOL の閾値 3 を大きく超えた（`quiet.log`）。他のエージェントが並列に走っていたため待っても下がらなかった。絶対値は参考にならず、同時刻に交互で測った差だけを見る
- 集計: 6 ランの `p50` の下側中央値（範囲は最小〜最大）
- payload の絶対値は一時パスでのビルドのため、通常の `build.sh` とわずかに異なり得る。差だけを読む

### 21.3 時間

| 系列 | base | batch | 差 | 比 |
|------|------|-------|----|----|
| create_op p50 | 1.60 ms（1.50〜1.60） | 1.10 ms（1.10〜1.30） | −0.50 ms | −31% |
| create_op p95 | 1.80 ms | 1.20 ms | −0.60 ms | −33% |
| create（total）p50 | 7.80 ms（7.60〜8.50） | 7.20 ms（7.10〜8.60） | −0.60 ms | −8% |
| create（total）p95 | 8.90 ms | 8.30 ms | −0.60 ms | −7% |
| update（total）p50 | 2.70 ms | 2.60 ms | −0.10 ms | 非退行 |
| clear（total）p50 | 0.80 ms | 0.80 ms | 0 | 非退行 |

total の差は create_op の差とほぼ同じで、layout flush（約 6 ms）は変わらない。total の範囲は重なるため、高負荷下の total の差は有意とまでは言えない。create_op の差は全ランで一貫していた。

### 21.4 payload（gzip）

| 項目 | base | batch | 差 |
|------|------|-------|----|
| glue（`fandhe_bench.js`） | 2,902 B | 3,103 B | +201 B |
| wasm | 43,236 B | 43,307 B | +71 B |
| snippet（`inline0.js`。minify 後 615 B） | なし | 383 B | +383 B |
| 合計 | 46,342 B | 46,997 B | +655 B |

JS の追加は glue の import 分と snippet を合わせて約 584 B（gzip）、wasm は +71 B。

### 21.5 未検証・制約

- Mac mini（PROTOCOL §7）での交互 5 ランは未実施。人手の要対応
- 非 ASCII の UTF-16 オフセットはベンチのラベルが ASCII のみのため検証していない。本実装するなら browser テストが要る
- `run_counters.mjs --stages` は chromedriver の有無を確かめておらず未実施。JS 内の DOM 呼び出しも数えるため、境界回数の削減を示す指標にはならない
- 兄弟 issue #4316（`data-key` の書き込み・挿入方式）が同じ関数を触るため、マージ順でパッチがずれ得る
- Mac mini での交互 5 ランは §28 で実施した。§21 時点のパッチと BASE は git 履歴と `assets/create-batch-spike-4315/` にあり、現行のパッチは §28 のものである

### 21.6 再現手順・生データ

- `bash bench/create-batch/spike.sh build` → `spike.sh use base|batch` → `node bench/csr/run_csr.mjs --framework fandhe` と `node bench/payload/measure.mjs --framework fandhe`。計測後は `bench/csr/fandhe/build.sh` で通常版へ戻す
- 生データ: `docs/reports/assets/create-batch-spike-4315/`（`csr-*.jsonl`・`payload-*.txt`・`quiet.log`）
- 現行のパッチと BASE での再計測は §28 を参照する

## 22. #4319 wasm-bindgen の文字列 intern の損益

- 結論: 不採用。payload が採用基準（gzip 合計 +1% 以下）を超え、時間側で相殺できる受け渡しが CSR ベンチに無い。`crates/*` は変えていない。

### 22.1 採用基準（計測前に固定）

- 時間: `create_op` か `update_op` の p50 が 0.1 ms 以上改善し、両版の範囲が重ならない。ほかの系列は範囲を超えて悪化しない
- payload: gzip 合計（glue + wasm + bootstrap）の増分が 1%（約 460 B）以下
- 時間の差が揺れと区別できない、または静かさの条件（1 分 loadavg < 3）を満たせないときは不採用とする

### 22.2 計測条件

- BASE は `e9b27268`（#4325・#4327 を含む）。`bench/intern/spike.sh` が `git archive` の展開先へパッチを当ててビルドする。製品コードは不変
- 版は 4 つ。`base`（パッチなし）、`feat`（`enable-interning` のみ）、`intern`（feat + `intern()` 呼び出し）、`intern-nofeat`（呼び出しのみ・feature なし）
- `intern()` は名前だけに当てる（タグ名・名前空間 URI・属性名・`data-key`）。テキスト・属性値・キー値には当てない（キャッシュは無制限で解放されないため）
- ツールは pin 版（wasm-bindgen-cli 0.2.127、wasm-opt 116）を一時 root へ導入した

### 22.3 受け渡し回数（`BENCH_ALLOC_COUNTER=1`、base）

| 操作 | DOM 呼び出し合計 | 値の受け渡し（intern 不可） | 定数名の受け渡し（intern 可） |
|------|-----------------|---------------------------|----------------------------|
| create 1,000 行 | 4,031 | `CharacterData.data:set` 2,000 | `createElementNS` 3（名前空間とタグ名の 2 文字列で 6 回）、`setAttribute` 1（属性名）、`getAttribute` 1（`KEY_ATTR`）、`getElementById` 1（`TBODY_ID`）で計 9 回 |
| update 100 行 | 2,313 | `CharacterData.data:set` 100 | `getAttribute` 1（`KEY_ATTR`）、`getElementById` 1（`TBODY_ID`）で計 2 回（`Attr.name:get` 101 と `data:get` 200 は JS→Rust で効果なし） |
| clear | 15 | 0 | `getAttribute` 1（`KEY_ATTR`）、`getElementById` 1（`TBODY_ID`）で計 2 回 |

- create で Rust→JS へ渡る定数名は 9 回前後で、DOM 呼び出し合計の 0.3% 未満である。update は 2 回で、0.1% 未満である
- 一方 `enable-interning` を有効にすると、intern していない `&str` を含む JS へ渡す全文字列に HashMap 探索が付く。create では約 2,000 回の値に探索だけが増える
- JFB（各要素が `class` を持つ）の `sync_attrs` は名前を渡すため効き得るが、本節では未計測である

### 22.4 payload（gzip、B）

| 版 | glue | wasm | 合計 | base 比 |
|----|------|------|------|---------|
| base | 2,966 | 43,303 | 46,473 | - |
| feat | 2,997 | 44,709 | 47,910 | +1,437（+3.1%） |
| intern | 2,997 | 45,754 | 48,955 | +2,482（+5.3%） |
| intern-nofeat | 2,966 | 43,318 | 46,488 | +15（+0.03%） |

- feature 無効時の `intern()` 呼び出しは no-op だが、wasm の sha256 は base と一致しない（コード配置の差）。gzip 差は +15 B で、実質ゼロコストと読める
- `intern` 版は leptos との差（§19.7 の 4,633 B）を約 2.5 KB 広げる

### 22.5 時間

- 未検証。計測時の loadavg は 10〜14 で、PROTOCOL の静かさ条件（< 3）を満たせなかった。基準に従い、時間の改善は立証できないものとして扱う
- 上記 22.3 のとおり、create・update で削れる定数名の受け渡しがほぼ無いため、改善が出る見込みも小さい

### 22.6 判定

- payload 基準（+1% 以下）を `feat` で +3.1%、`intern` で +5.3% と超えた。時間側の改善は立証できず、受け渡しの構造上も見込めない。不採用

### 22.7 制約・再現

- 計測機は PROTOCOL §7 の Mac mini ではない。counters と payload は決定的なので環境差の影響は小さいが、時間は未検証
- 再現: `bash bench/intern/spike.sh build` → `spike.sh use <版>` → `node bench/payload/measure.mjs --framework fandhe`
- 生データ: `docs/reports/assets/intern-spike-4319/`

