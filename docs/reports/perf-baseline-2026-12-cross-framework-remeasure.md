# 性能の再ベースライン（2026-12）: 他フレームワークとの同一セッション再計測（§44）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§44 だけを収める。他の節の所在は同ファイルの索引で引く。

## 44. 今の main と他フレームワークの同一セッション再計測と受入基準の再判定（#4512）

本節は、#4181 の受入基準 4 項目を、Phase 10〜14 を入れた後の main と比較対象を Mac mini の同じセッションで測り直して再判定する。最後に他フレームワークと同じセッションで比べたのは §32（`5d754984`、2026-12-14）で、4 項目とも不合格だった。その後に新 CSR ランタイムの既定化と旧経路の削除（§35・§41）、C2（§42）が入った。製品コードは変えない。§1〜§43 の数値は書き換えない。

### 44.1 判定ルール（計測前に固定）

本項は計測を始める前のコミットで確定した。計測値を見た後に変えない。変える必要が出た場合は、変えたことと理由を本項の末尾に別記する。

- 判定に使う系列は、CSR の `create_ms`・`update_ms`・`clear_ms`（total）と、payload の gzip 合計（bootstrap 込み）だけである。`*_op_ms`・Brotli・SSR は報告するが判定には使わない
- 代表値は、5 ランの `p50_ms` の下側中央値（`floor(0.5*(N-1))` 番目、0.1 ms 刻み）とする。範囲は 5 ランの `p50_ms` の最小〜最大、p95 は `p95_ms` の中央値、`mean_ms` の中央値も併記する（PROTOCOL §7・§2.2 と同じ）
- 1 位は、CSR 7 種（`ALL_FRAMEWORKS`）の中で代表値が最小のものとする。fandhe-thin は payload 専用の参考構成（PROTOCOL §2.3）で、順位に入れない
- CSR の各項目は、次のどちらかなら合格とする
  - fandhe の代表値が 1 位の値と一致する（複数の FW が 1 位で並ぶ場合を含む）
  - 代表値が 1 位と同じ値で、かつラン別の範囲が重なる。重なりは `max(fandhe の最小, 1 位の最小) ≤ min(fandhe の最大, 1 位の最大)` で判定する
  - 代表値が 1 位より大きければ、範囲が重なっていても不合格とする
- 既知の異常値は §32.3 と同じ扱いにする。ある FW の clear・clear_op の代表値が、他の 6 種の代表値の中央値の 10 倍を超える場合は、異常値として順位と 1 位の決定から外して記録する
- payload は、gzip 合計が Rust/WASM 勢（leptos・fandhe）の中で最小なら合格とする。同値も合格とする。fandhe-thin は同じアプリではないので比較相手に入れない（§32.5 と同じ）
- 次のどれかに当たるランは無効とする
  - 終了コードが 0 でない
  - `rows_ok` か `escape_ok` が偽
  - fandhe の `version` が `0.12.3` でない、または `wasm_full_version` が `0.58.4` でない（計測時の版が違えば、その版に読み替えて記録する）

  無効ランは、同じラウンド・同じ系列で 1 回だけやり直す。2 回続けて無効なら中止し、部分的な値で結論を書かない
- 組を捨てる基準は、値を見ずに `quiet.log` だけで決める。CSR のランの直前の記録に次のどちらかがあれば、その組を捨てる
  - 索引処理（`mds_stores`・`mdworker_shared`・`mds`）の CPU% の合計が 300% 以上
  - 他の利用者の重いプロセス（cargo・rustc・node・chrome 系）が CPU 10% 以上

  捨てた場合は再ビルドせずに 2 組目を回す。2 組目も当たる場合は、当たったランの数が少ない組を採り、判定を「条件付き」と明記する
- SSR は参考値で、受入基準には使わない

本項のルールは計測後も変えていない。

別記（文言は変えない）: CSR の合格条件の 2 つ目（代表値が 1 位と同じ値で、かつ範囲が重なる）は 1 つ目（代表値が 1 位の値と一致）に含まれ、判定には効かない。範囲の重なりは判定に使っていない。

### 44.2 計測条件

- 計測コミットは `9f95680c87e7a8065499e56ca0f5cc30d850545c` で、計測時点の origin/main の HEAD である。ルールの確定は計測の前で、ルールのコミット（`0b72b68fc`）の時刻は 2026-12-17 16:50（+0900）、ビルド開始は 17:07:57、計測は 17:16:25〜17:19:45 である
- 比較の前回は §32 の `5d754984`（2026-12-14）である。その後の製品の主な変更は次のとおりである（要約。詳細は各節）
  - 新 CSR ランタイム（`OwnedRuntime`）の採用・既定化と旧経路の削除（§34〜§41）
  - 外部が付けた属性の除去の撤去（#4469）
  - C2（判定で採った場合の `find_slot` への添字渡し、§42、#4508）
  - 版は wasm-client 0.12.3、wasm-full 0.58.4。bench の fandhe は owned API（下の `meta.json` の項を参照）
- 計測機は Mac mini（§2 の条件）である。環境は §32 と同じで、Apple M4・10 コア・16 GiB、macOS 27.0.1、rustc / cargo 1.100.0、node v24.21.0・npm 11.11.1、wasm-bindgen 0.2.127、wasm-opt 116（PATH 先頭、pin）、Chrome 155.0.8059.80、AC 電源、低電力モード無効である。変わった環境項目は無い
- 各 FW の版は lockfile のままで §32 と同じである（lit 3.3.3、preact 10.29.8、react 19.2.8、svelte 5.56.10、vue 3.5.43、leptos 0.8.23）。fandhe は wasm-client 0.12.3 / wasm-full 0.58.4、fandhe-thin は wasm-thin 0.4.6 である。vanilla は版なしである
- wasm の sha256 は、fandhe が `587c231f6dcc585bb81d5749516d041be611dbacf48ee18e31aabc2803a5dac9`（§32 は `23d6bba9…`）、leptos が `fdfb7813828c0624808edd9270421f3e2ce078bb0cde80a91ad8bac157a04323`（§32 と一致）、fandhe-thin が `659ec8868ba4b9523888618ddb355f061d86252bcc13ae5e82fd5bd325a974d5` である
- ビルドは §32 と同じ作業ディレクトリ・同じパスで行った（ビルドパスで gzip が約 190 B 動くため。§28.5・§30.2）。ビルドは約 27 秒だった。先頭で `(cd bench/ssr && npm ci --ignore-scripts)` と `(cd bench/csr && npm ci --ignore-scripts)` を回した（REQ-12）
- §32 との手順の差は次のとおりである
  - docs-site のビルドと計測、counters 用ビルド（`BENCH_ALLOC_COUNTER=1`）と counters の計測を外した。本節の範囲外である
  - fandhe-thin の CSR（`run_csr.mjs --framework fandhe-thin`）を各ラウンドの CSR の直後に足した。参考値である
  - 出力ディレクトリの名前の末尾を `.noindex` にして、索引処理を避けた
  - 静かさの確認は、他の利用者でなく自分の ssh の監視プロセスを数えないよう、`sshd` を除外した
- 計測は 1 組だけで、捨てていない。ビルド前の確認は 5 回待ち直し、累計 900 秒待った。待ち直しの理由は、1 回目が `mediaanalysisd` 113.2% と索引処理（`mds_stores` 24.6%、`mdworker_shared` 22.9%・13.1%）、2 回目が他の利用者のプロセス（15.3%）、3・4 回目が 1 分 load average 4.07・4.60 の山、5 回目がシステムのデーモン `airportd` 11.0% である（`quiet-gate.log`）。ビルドの後に 420 秒置いてから確認し、待ち直しは 0 回だった。計測中の待ち直しは 0 回で、無効ランは 0 件、やり直しは 0 回である
- 各ラン直前の 1 分 load average は 1.57〜2.37 だった。CSR 7 種のランの直前（`quiet.log` の `csr-run_csr` run=1〜5）は、索引処理が上位 7 プロセスに入らず（入ったのは run=1 の `mdworker_shared` 1.2% だけ）、他の利用者の重いプロセスも無く、§44.1 の組を捨てる基準には当たらなかった。fandhe-thin のランの直前（`csr-thin`）は、run=4 を除く 4 ランで `fseventsd` 21〜27%、`mds` 7〜10%、`mds_stores` 7〜9% が出た（直前の CSR の dist 読み出しへの反応と考えられるが確かめていない）。fandhe-thin は参考値で、組を捨てる基準の対象外である。詳細は `quiet.log`
- `meta.json` は assets に保存していない。生データで確かめられるのは CSR の `version` だけで、`csr-run1〜5.jsonl` の fandhe は 5 ランとも `0.12.3` である。`api`・`wasm_full_version`・`wasm_opt` は生データに無く、計測コミットの `bench/csr/fandhe/build.sh` と manifest から導いた値である。`api` は `owned` だけを受け付けて固定で書く、`wasm_full_version` は `crates/wasm-full/Cargo.toml` の 0.58.4 を書く、`wasm_opt` は 116 以外なら停止する（`env-and-sha.txt` の wasm-opt は 116）。§44.1 の無効ランの基準のうち `wasm_full_version` の照合は、この導出によるもので、保存した記録で照合したものではない
- 全ランで終了コードは 0、`rows_ok`・`escape_ok`（SSR は `row_count_ok`・`escape_ok`）は真だった。既定エスケープの回帰は無い

### 44.3 CSR

7 種の CSR（ms）である。各セルは代表値（5 ランの `p50_ms` の範囲）で、後ろに p95・`mean` の中央値を付ける。

| 系列 | vanilla | react | preact | vue | svelte | lit | fandhe |
|------|---------|-------|--------|-----|--------|-----|--------|
| create | 5.9（5.8〜6.0） | 7.1（6.8〜7.1） | 6.5（6.3〜6.6） | 6.4（6.2〜6.5） | 7.9（7.7〜8.0） | 7.5（7.3〜7.6） | 7.0（6.9〜7.0） |
| update | 6.8（6.7〜7.1） | 1.8（1.8〜1.9） | 1.8（1.8〜1.9） | 2.2（2.2〜2.3） | 2.2（2.2〜2.3） | 1.6（1.6〜1.7） | 1.6（1.6〜1.7） |
| clear | 0.5（0.5〜0.5） | 0.9（0.9〜0.9） | 0.6（0.6〜0.6） | 0.8（0.7〜0.8） | 0.8（0.7〜0.8） | 796.6（異常値） | 0.6（0.5〜0.6） |
| create_op | 0.6（0.6〜0.6） | 1.6（1.6〜1.6） | 1.0（1.0〜1.0） | 1.0（1.0〜1.0） | 2.4（2.4〜2.5） | 1.5（1.5〜1.5） | 1.4（1.4〜1.5） |
| update_op | 1.2（1.1〜1.2） | 0.3（0.3〜0.3） | 0.3（0.3〜0.3） | 0.7（0.6〜0.7） | 0.7（0.7〜0.7） | 0.1（0.1〜0.1） | 0.1（0.1〜0.1） |
| clear_op | 0.5（0.5〜0.5） | 0.9（0.9〜0.9） | 0.6（0.6〜0.6） | 0.7（0.7〜0.8） | 0.7（0.7〜0.8） | 796.3（異常値） | 0.5（0.5〜0.6） |

fandhe の p95 と `mean`（中央値）は次のとおりである。ラン別の `p50_ms` は括弧内で、他 FW の全値は `aggregate.txt` にある。

| 系列 | 代表値 | p95 | mean | ラン別 p50 |
|------|--------|-----|------|-----------|
| create | 7.0 | 8.1 | 7.18 | 6.9・7.0・7.0・7.0・7.0 |
| update | 1.6 | 1.9 | 1.68 | 1.6・1.7・1.6・1.7・1.6 |
| clear | 0.6 | 0.6 | 0.55 | 0.5・0.6・0.6・0.5・0.6 |
| create_op | 1.4 | 1.6 | 1.45 | 1.4・1.4・1.4・1.4・1.5 |
| update_op | 0.1 | 0.2 | 0.12 | 0.1 が 5 回 |
| clear_op | 0.5 | 0.6 | 0.54 | 0.5・0.6・0.5・0.5・0.6 |

- lit の clear・clear_op（796.6・796.3 ms）は、他 6 種の中央値の 10 倍を超えるため、§44.1 の規則で異常値として順位から外した（§32.3 の 818 ms と同じ種類）
- 順位（代表値、小さい順）
  - create: vanilla 5.9、vue 6.4、preact 6.5、fandhe 7.0、react 7.1、lit 7.5、svelte 7.9。4 位
  - update: lit・fandhe 1.6（同率 1 位）、react・preact 1.8、vue・svelte 2.2、vanilla 6.8
  - clear: vanilla 0.5、preact・fandhe 0.6（同率 2 位）、vue・svelte 0.8、react 0.9
  - create_op: vanilla 0.6、preact・vue 1.0、fandhe 1.4、lit 1.5、react 1.6、svelte 2.4。4 位
  - update_op: lit・fandhe 0.1（同率 1 位）、react・preact 0.3、vue・svelte 0.7、vanilla 1.2
  - clear_op: vanilla・fandhe 0.5（同率 1 位）、preact 0.6、vue・svelte 0.7、react 0.9
- fandhe-thin は参考で、順位に入れない。値は create 6.7（6.6〜6.7）、update 7.7（7.5〜7.7）、clear 0.5（0.5〜0.5）、create_op 1.3、update_op 1.9、clear_op 0.5 ms である。update が大きいのは、同じ行の更新を DOM の読み出しを含む単純な経路で行うためと考えられるが確かめていない（未検証）
- §32.3 との差（参考。別セッションの値）。fandhe は create 6.8 → 7.0、update 2.2 → 1.6、clear 0.7 → 0.6、create_op 1.4 → 1.4、update_op 0.6 → 0.1、clear_op 0.7 → 0.5 ms である。他 FW は create が全体に +0.1 ms 動き（vanilla は 5.9 で同じ）、update・clear は概ね同じである（vanilla の update が 6.7 → 6.8、vue の clear が 0.7 → 0.8）。fandhe の update・update_op・clear・clear_op の改善は、範囲が重ならず他 FW が同じ向きに動いていない。create の +0.2 ms は他 FW の +0.1 ms より大きいが、create_op は同じで、理由は確かめていない（未検証）

### 44.4 payload

9 種の gzip・Brotli の合計（B、bootstrap 込み）である。

| FW | gzip | Brotli | 備考 |
|----|------|--------|------|
| vanilla | 570 | 485 | |
| preact | 5,022 | 4,573 | |
| lit | 7,423 | 6,706 | |
| svelte | 21,966 | 19,752 | |
| vue | 25,566 | 23,209 | |
| react | 60,773 | 52,279 | |
| leptos | 41,609 | 34,788 | Rust/WASM。bootstrap 213、glue 3,832、wasm 37,564（gzip） |
| fandhe | 47,738 | 39,829 | Rust/WASM。bootstrap 204、glue 3,841、wasm 43,693（gzip） |
| fandhe-thin | 16,832 | 14,249 | 参考。bootstrap 253、glue 1,158、wasm 15,421（gzip）。同じアプリではない |

- Rust/WASM 勢で最小は leptos である。fandhe は leptos より gzip で 6,129 B、Brotli で 5,041 B 大きい。差は wasm 側（gzip +6,129 B）にあり、glue は fandhe のほうが 9 B 大きく、bootstrap は 9 B 小さい
- §32.5 との照合: JS 5 種と vanilla、leptos の gzip は §32.5 と完全に一致した（vanilla 570、preact 5,022、lit 7,423、svelte 21,966、vue 25,566、react 60,773、leptos 41,609）。leptos の wasm の sha256 も一致した。参考の fandhe-thin は一致せず、gzip が 16,829 → 16,832 B（+3 B）、wasm の gzip が 15,418 → 15,421 B、Brotli が 14,268 → 14,249 B とわずかに変わった（原因は確かめていない）。環境と比較対象のビルドは同じで、fandhe の差は製品側の変更による
- fandhe は §32.5 の 43,983 B から 47,738 B へ +3,755 B 増えた。leptos との差は 2,374 B → 6,129 B に開いた。増分は、新ランタイムの機能が bench の構成へ入ったこと（§43 の残差）と整合するが、今回は切り分けていない（未検証）。§43 の削減後の wasm gzip（43,298 B）より今回の 43,693 B は 395 B 大きく、その後の変更（C2 など）の寄与の可能性があるが、確かめていない（未検証）

### 44.5 SSR（参考）

受入基準には使わない。`rows1k`（描画のみ、ms）の 5 ランの `p50_ms` の代表値（範囲）は次のとおりである。

- Rust 勢: hypertext 0.094（0.091〜0.210）、sailfish 0.099（0.093〜0.251）、fandhe 0.101（0.097〜0.106）、maud 0.103（0.100〜0.252）、askama 0.142（0.136〜0.317）、leptos 0.153（0.152〜0.337）、dioxus 0.336（0.331〜0.493）
- JS 勢: svelte 0.180、solid 0.225、preact 0.342、vue 0.441、react 0.443、vanilla 0.555、lit 0.721
- fandhe の木構築込み（`with_tree_rows1k`）は 0.177（0.168〜0.183）、writer は 0.143（0.136〜0.152）である。木構築込みを持つ他 FW は無い
- Rust 勢（fandhe 以外）はラウンド 1 だけが代表値より大きい外れ値（hypertext・sailfish・maud・askama・leptos は約 2.2〜2.5 倍、dioxus は約 1.5 倍）で、§32.6 と同じ傾向である。代表値は下側中央値なので外れ値の影響を受けないが、範囲の上端には出ている。fandhe にはこの外れ値は出なかった

### 44.6 受入基準の判定

#4181 の受入基準「CSR 全操作で 1 位か最速勢と同率、payload は Rust/WASM 勢で最小」を、§44.1 のルールで判定する。数値は §44.3・§44.4 の代表値と範囲である。

| 項目 | fandhe | 比較相手 | 差 | 判定 |
|------|--------|----------|----|------|
| CSR create | 7.0 ms（6.9〜7.0、4 位） | 1 位 vanilla 5.9 ms（5.8〜6.0） | 1 位より 1.1 ms 遅い。範囲は重ならない | 不合格 |
| CSR update | 1.6 ms（1.6〜1.7） | 1 位 lit 1.6 ms（1.6〜1.7）と同率 | 0 | 合格（1 位と一致） |
| CSR clear | 0.6 ms（0.5〜0.6、2 位タイ） | 1 位 vanilla 0.5 ms（0.5〜0.5） | 1 位より 0.1 ms 遅い。範囲は 0.5 で重なる | 不合格（代表値が 1 位より大きい） |
| payload（gzip） | 47,738 B | Rust/WASM 勢の leptos 41,609 B | leptos より 6,129 B 大きい（Brotli は 39,829 B 対 34,788 B で 5,041 B） | 不合格 |

- 4 項目のうち合格は update だけで、§32.7 の 4 項目すべて不合格から 1 項目が合格に変わった。update は代表値が lit と一致し、範囲も同じである。#4181 の受入基準は全体としては未達である
- clear は代表値の差が 0.1 ms（最小刻み）で、範囲が重なる。ルールの上は不合格だが、読みとしては最速勢に最も近い。ルールは計測前に固定したため、結果を見て変えない
- 判定は 1 組・1 セッションの値である。揺れは §44.8 に書く
- clear の再判定（3 セッション・反復 100）は [§45](perf-baseline-2026-12-clear-jitter.md) にある。§44 の数値と判定は書き換えない
- payload の再判定は [§47](perf-baseline-2026-12-payload-rejudge.md) にある。§44 の数値と判定は書き換えない
- create・update の再判定と #4181 全体の判定は [§52](perf-baseline-2026-12-create-clear-rejudge.md) にある。§44 の数値と判定は書き換えない

### 44.7 不合格の項目の差と原因の見立て

§32.8 と同じ列で書く。根拠は §32.8、§41、§42、§43 で、実測が無いものは「推定」「未検証」と明記する。候補の起票はしない。

| 差（本節の値） | 原因 | 根拠の節 | 方針を変えた場合の見込み |
|----------------|------|----------|--------------------------|
| create 7.0 ms 対 vanilla 5.9 ms（−1.1）、create_op 1.4 ms 対 0.6 ms（−0.8） | create total の大半は全 FW 共通の layout・描画（約 5〜6 ms）で、fandhe の差は op 段にある。create_op の 1 行あたりの時間の大半は、テンプレートの複製・束縛点の解決・DOM への書き込みで、安全機構（型確認・`BoundValue`・属性 sink の再検証）の内側にある。C2 を入れても create_op は p50 1.4 ms のまま（§42）。create total が §32 の 6.8 から 7.0 に動いた理由は未検証 | §32.8、§36〜§37、§42 | 安全機構を弱める案は採らない（§42）。C3（create 2.6%）・C4（1% 前後）は寄与が小さく不採用にした。残る削減案は未起票。create_op の上限（1.4）は満たすが、vanilla の 0.6 ms には届かない（推定） |
| clear 0.6 ms 対 vanilla 0.5 ms（−0.1）、clear_op 0.5 ms で同率 | 差は計測の最小刻み 0.1 ms で、範囲は重なる。clear_op は vanilla と同じ 0.5 ms なので、差は op 以外（layout・描画）か揺れにある。原因は特定していない（未検証） | §32.8、§41、§44.3 | 反復数を増やすか別セッションで再計測すれば、差が揺れかどうかを確かめられる（未検証）。製品の変更は要らない可能性がある |
| payload 47,738 B 対 leptos 41,609 B（+6,129 B、gzip）、Brotli 39,829 B 対 34,788 B（+5,041 B） | 差は wasm 側にある。bench の fandhe の wasm は、新ランタイムの機能（反映・入れ子の一覧・テンプレート検証・常時配線）を含み、これらは契約上外せない部分が多い。§43 の分類は約 53% を機能・契約として削れないとし、残りは未分類である | §32.8、§41.7、§43 | §43 は削った後の wasm gzip を 43,298 B とした。§43 の削減後の値（43,298 B）でも leptos の wasm（37,564 B）との差は約 5,700 B ある（推定）。ゲート化などの構成変更はユーザー判断が要る（§43 の後続課題）。`-Oz` は不採用（§31.6） |

- update は合格したため、原因の見立てを書かない
- 4 つの差のうち、本節で合格に変わったのは update だけで、payload は §32 より差が開いた。create は単独の案では届かず、clear は揺れの範囲にある

### 44.8 限界

- 共有機である。計測中は他の利用者の重いプロセスは無かったが、ビルド前の確認では他の利用者のプロセスで 1 回、索引処理・負荷の山・システムのデーモンで 4 回待った。バックグラウンドの索引処理は完全には除けない。計測中は ssh で接続しなかった
- fandhe-thin のランの直前に `fseventsd` が 21〜27% 出た。fandhe-thin は参考で判定に使わないが、その直前の CSR のラン（判定に使う）の直前は静かだった
- ビルドパスは §32 と同じで、パスによる gzip の差は入っていない。計測コミットは worktree のブランチでなく origin/main である
- 1 ラン内の反復数は 25 回、ランは 5 回、組は 1 つである。範囲が重なる系列（update の fandhe と lit、clear の fandhe と vanilla）は、代表値の 0.1 ms の差を判定に使うため、別セッションで逆になる可能性がある
- fandhe-thin は payload 専用の参考構成で、順位・判定には入れていない
- paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない。docs-site・counters・JFB は測っていない

### 44.9 再現手順・生データ

- 生データは `assets/perf-rebaseline-2026-12i/` にある。`csr-run1〜5.jsonl`（7 種）、`csr-thin-run1〜5.jsonl`（参考）、`ssr-run1〜5.jsonl`、`payload.jsonl`、`env-and-sha.txt`、`quiet.log`、`quiet-gate.log`、`run-events.log`、`aggregate.txt`、`README.txt`
- 手順は PROTOCOL §3・§7 のとおりで、`bench/csr`・`bench/ssr` で `npm ci --ignore-scripts`、`bash bench/csr/fandhe/build.sh`・`node bench/csr/build.mjs`・`bash bench/csr/leptos/build.sh`・`bash bench/csr/fandhe-thin/build.sh` の後に、`node bench/csr/run_csr.mjs`・`node bench/csr/run_csr.mjs --framework fandhe-thin`・`node bench/payload/measure.mjs`・`node bench/ssr/run_ssr.mjs` と `cargo run -p xtask --release --locked -- bench-ssr`、Rust 6 種の `cargo run --release --locked --manifest-path bench/ssr-rust/Cargo.toml -p bench-ssr-<name>` を、ラウンド 1〜5 で回した
- 計測ドライバー（ビルド・静かさの確認・ラウンドの順序・書き出し）はリポジトリに入れていない（§32.10 と同じ）。ラウンド内の順序は、SSR（xtask → node → Rust 6 種を回転）→ CSR → fandhe-thin の CSR で、payload はラウンドの後に 1 回である
