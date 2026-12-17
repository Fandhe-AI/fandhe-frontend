# 性能の再ベースライン（2026-12）: CSR の段階別時間（§33）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 33. CSR の create/update/clear を段階別に分けた時間（#4366）

決定記録 `docs/design/csr-dom-ownership-model.md` は「毎回の Node 木構築と、ライブ DOM との照合が性能の天井」という見立てを推測のまま置き、木構築・照合の割合、DOM 読み出しの費用、属性列挙の費用を未計測としていた。本節は fandhe の CSR ベンチ wasm を計測専用ビルドで区間に分け、create・update・clear の op 時間を段階別に測った結果である。製品コード（`crates/*`）・`templates/` は変えていない。変えたのは `bench/stage-timing/`（スパイク）、`bench/PROTOCOL.md` §10.7、`CLAUDE.md` の 1 行だけである。§1〜§32 の数値は書き換えていない。採否の判定は #4368 の範囲で、本節では書かない。

### 33.1 計測条件

- 計測コミット（BASE）は `5d754984`（`5d754984c92350894d207cee4d0f4e8a17e1c8e4`、§32 と同じ）。BASE から `crates/`・`bench/csr/fandhe`・`Cargo.lock`・`Cargo.toml`・`.cargo`・`rust-toolchain.toml` は変わっていない（計画時に確認）。計測日は 2026-12-14 07:54〜09:30（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/csr-stage-timing-4366/env.txt`）
- 構成は 5 つ。いずれも BASE を同じ展開パスでビルドした
  - `plain`: パッチなし（base）を新ランナー `run.mjs --mode plain` で測る。計測の負荷の基準
  - `marks`: `stage-timing.patch`（計測時の sha256 `af854511c477770e…`）を当てたビルドを `--mode marks` で測る。区間マークだけを記録する。計測後にパッチの `lib.rs` の挿入位置だけを直した（`keyed_apply_result` の doc コメントが `stage_mark` に付いていた）。現在のパッチの sha256 は異なる。変わったのは doc コメントの付け先だけで、作り直した wasm との照合はしていない
  - `full`: `marks` と同じビルドを `--mode full` で測る。区間マークに加え、wasm の全 import を包んで区間 × 分類の時間と回数を取る
  - `csrbase`: base を従来の `run_csr.mjs --framework fandhe` で測る。§32 と同じ条件の参照値
  - `vanilla`: `run_csr.mjs --framework vanilla`。create_op の比較対象で、同じセッションの値
- wasm の sha256 は base が `6bcc2b6d…`、timed が `37b52616…`。glue は base と timed で異なり（timed のみ `__fwStage` を呼ぶ）、bootstrap は一致した（`wasm-sha256.txt`）
- 1 ランは `run.mjs` が 100 反復（ウォームアップは create→clear の 5 往復）、`run_csr.mjs` が 25 反復。5 ラウンドで、ラウンド k の構成順は (plain, marks, full, csrbase, vanilla) を k−1 回転した並び。各ランで version の `+spike-<構成>`、`rows_ok`・`escape_ok` が真であること、`run.mjs` では `crossOriginIsolated` が真であることを確かめた。無効ランは 0 件で、やり直しは発生していない（`run-events.log`）。`escape_ok` は全ランで真で、XSS 回帰の検証は通る

### 33.2 方法

- 区間は次の 14 個。計測ビルドの `stage_mark::mark(id)` が JS の `__fwStage.mark` を呼び、ランナーが直前の区間へ経過時間を足す。反復ごとに区間の合計は `op_ms` に一致する（構成上の恒等式で、検証には使わない）

| 区間 | 範囲 |
|---|---|
| `entry` | JS の t0 から Rust の最初のマークまで |
| `rows` | 行データの生成（create）・追記（update）・旧行の破棄（clear） |
| `tree` | `build_tbody_node`（Node 木の構築） |
| `store_rows` | create の行データの保存 |
| `lookup` | tbody・document の解決、前回木の取り出し |
| `prep_old` | 旧子の `keyed_children` |
| `prep_new` | 新子の `keyed_children`・`item_views`・cache adopt・`old_views` |
| `ops` | `apply_ops_with_items`（照合と DOM 操作が行ごとに交互に起きる。clear の `textContent = ""` もここ） |
| `parent_attrs` | `sync_parent_attrs` |
| `cache` | `reopen_if_changed`・`verify_final`・`finish` |
| `old_drop` | 旧木の drop（`stale_update_keys` が空の経路のみ。本ベンチの 3 操作は全てこの経路） |
| `compose` | `compose_achieved_children`（新しい各行の `sanitize_node_in_place` を含む。照合側に入れる） |
| `commit` | 戻り値の受け取りと `previous` の確定 |
| `exit` | 最後のマークから JS の t1 まで |

- `old_drop` は `compose_achieved_children` の先頭で `drop(old_nodes)` を行う分岐に分けた。この分岐は元から `old_nodes` を使わないため、変わるのは drop の時点だけで挙動は同じである。update が捨てるのは旧 1,000 行の木、clear が捨てるのも旧 1,000 行の木である
- `full` は import 名（`__wbg_<名前>_<hash>`）から hash を除いた名前で分類する（`classify.mjs`）。分類は `dom_write` / `dom_read`（うち `attr_enum`）/ `boundary_internal` / `observer`（MutationObserver 呼び出し）/ `unclassified` の 6 つで、計画の 5 分類に `observer` を足した。`length`・`get`・`item` は配列・NodeList・NamedNodeMap で同名のため区別できず `dom_read` に入る。このため `attr_enum`（属性列挙）は下限である。未分類の import は 0 件だった
- 分解能: 計測ページは COOP `same-origin`・COEP `require-corp` を付けて `crossOriginIsolated === true` にし、`performance.now()` の正の差分の最小は 0.005 ms だった（`run_csr.mjs` の約 0.1 ms 刻みとは異なる）。per-call の計時は 5 µs 刻みの量子化を受けるため、反復の平均だけを使い、個々の値は出さない
- 較正（`full` の各ランが冒頭で測り、`full.jsonl` に記録）: ラッパー 1 回あたり、素の呼び出し 2.0 ns に対し包みで 143.9 ns（ラッパー自身が記録する時間は 69.5 ns）。`document.createTextNode` を 10⁴ 回まとめて測った値に対する per-call 合計の比は 2.62、ラッパーが記録する分を差し引いた補正後でも 1.34 だった。±10% を超えるため、**DOM 読み書きの時間は参考値**として扱う（回数が少ない clear の `textContent` 1 回は、固定オーバーヘッドの影響が小さい）
- 照合（Rust のみ）は推定である。「`marks` の区間時間 − `full` の DOM 時間（ラッパー記録分を回数分差し引いた補正値）」で出す。補正値はなお偏り比 1.34 分だけ過大の可能性があるため、DOM 時間を偏り比で割った場合の照合を上限側の参考値として併記する。この割り戻しは小さい呼び出しが多数あることを前提にするため、呼び出し 1 回の clear には当てはまらない
- 表は、ラウンド k の `marks` と `full` の対から行の値を作り、5 ラウンドの中央値（下側）と範囲で示す。割合は `marks` の op 平均に対する値である

### 33.3 静かさ

- 開始前・ビルド前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。他の利用者の索引処理（`mds`・`mds_stores`・`fseventsd` 等）が断続的に動き、待ちは 22 回（各 180 秒）、累計 66 分だった。待ちの間の最大 load average は 6.05。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前の 1 分 load average は 0.93〜1.87。各ラン直後は 0.93〜4.60
- 値は `quiet.log` を正とする。閾値を超えたプロセスのコマンド名と CPU% だけを残し、ユーザー名・PID・パスは記録していない。一般的なシステムプロセス以外の名前は `other` に置き換えた

### 33.4 段階別の表

#### create（op 平均 1.364 ms）

| 段階 | 平均 ms（中央値） | 範囲 | op に占める割合 | 呼び出し回数 |
|---|---|---|---|---|
| 行データ（生成） | 0.014 | 0.014〜0.015 | 1.0% | — |
| Node 木の構築 | 0.091 | 0.090〜0.092 | 6.7% | — |
| 照合（Rust のみ・推定） | 0.128 | 0.069〜0.159 | 9.3%（上限側の参考 0.365 ms） | — |
| DOM 読み出し | 0.018 | 0.017〜0.018 | 1.3% | 24 |
| 　うち属性列挙（下限） | 0.005 | 0.004〜0.006 | 0.3% | 3 |
| DOM 書き込み | 1.113 | 1.104〜1.160 | 81.6% | 5,011 |
| 境界の内部処理 | 0.001 | 0.000〜0.001 | 0.0% | 5 |
| MutationObserver 呼び出し | 0.001 | 0.001〜0.001 | 0.1% | 4 |
| 旧木の drop | 0.000 | 0.000〜0.000 | 0.0% | — |
| その他（入口・出口・束縛点解決・commit） | 0.004 | 0.003〜0.004 | 0.3% | — |
| 合計 | 1.364 | 1.353〜1.390 | 100.0% | — |

#### update（op 平均 0.528 ms）

| 段階 | 平均 ms（中央値） | 範囲 | op に占める割合 | 呼び出し回数 |
|---|---|---|---|---|
| 行データ（追記） | 0.002 | 0.001〜0.002 | 0.3% | — |
| Node 木の構築 | 0.110 | 0.110〜0.113 | 20.9% | — |
| 照合（Rust のみ・推定） | 0.174 | 0.167〜0.179 | 32.9%（上限側の参考 0.210 ms） | — |
| DOM 読み出し | 0.115 | 0.106〜0.118 | 21.7% | 2,616 |
| 　うち属性列挙（下限） | 0.009 | 0.008〜0.011 | 1.8% | 402 |
| DOM 書き込み | 0.029 | 0.027〜0.030 | 5.5% | 100 |
| 境界の内部処理 | 0.000 | 0.000〜0.001 | 0.1% | 5 |
| MutationObserver 呼び出し | 0.001 | 0.000〜0.001 | 0.1% | 4 |
| 旧木の drop（旧 1,000 行の木） | 0.097 | 0.096〜0.098 | 18.4% | — |
| その他（入口・出口・束縛点解決・commit） | 0.003 | 0.003〜0.005 | 0.6% | — |
| 合計 | 0.528 | 0.525〜0.536 | 100.0% | — |

#### clear（op 平均 0.695 ms）

| 段階 | 平均 ms（中央値） | 範囲 | op に占める割合 | 呼び出し回数 |
|---|---|---|---|---|
| 行データ（旧行の破棄） | 0.012 | 0.011〜0.012 | 1.7% | — |
| Node 木の構築（空の tbody） | 0.001 | 0.001〜0.001 | 0.1% | — |
| 照合（Rust のみ・推定） | 0.036 | 0.006〜0.049 | 5.2% | — |
| DOM 読み出し | 0.021 | 0.018〜0.021 | 3.0% | 17 |
| 　うち属性列挙（下限） | 0.001 | 0.001〜0.001 | 0.1% | 2 |
| `textContent` の消去（DOM 書き込み） | 0.543 | 0.526〜0.550 | 78.1% | 1 |
| 境界の内部処理 | 0.001 | 0.000〜0.001 | 0.1% | 5 |
| MutationObserver 呼び出し | 0.001 | 0.001〜0.001 | 0.2% | 4 |
| 旧木の drop（旧 1,000 行の木） | 0.065 | 0.064〜0.066 | 9.3% | — |
| その他（入口・出口・束縛点解決・commit） | 0.019 | 0.019〜0.022 | 2.7% | — |
| 合計 | 0.695 | 0.666〜0.705 | 100.0% | — |

- 照合の「範囲」は `marks` と `full` の対ごとの値の幅で、補正の不確かさ（33.2 の偏り比）は含まない。create の照合は補正済みが 0.128 ms、偏り比で割ると 0.365 ms で、補正前の値は負になる（DOM 時間が過大）。照合は推定値であり、単独の数値として引用しない
- 呼び出し回数は wasm から JS への import の呼び出し数で、§32.4 の counters（create 書き込み 3,006・読み出し 20、update 読み出し 2,213・書き込み 100、clear 読み出し 14・書き込み 1）とは数え方が異なる。create の書き込み 5,011 回の内訳は、別実行で名前別に数えた参考値として `appendChild` 1,004・`set_data` 2,000・`set_value` 1,000・`cloneNode` 999 などである。この内訳は生データ（`full.jsonl` は分類別の合計と未分類名だけを持つ）にも 33.8 の再現手順にも含まれず、追試できない。counters の 3,006 との差は未照合（counters は受け手の区分〔§10.6〕で分類する）。update・clear の読み出し・書き込みは近い値で、読み出し回数の差（2,616 と 2,213）は `length`・`get` 等の import 単位の呼び出しを含むためと考えられるが、突き合わせていない（未検証）

### 33.5 計測の負荷と整合

| 操作 | plain 平均 | marks 平均 | full 平均 | plain p50 | marks p50 | full p50 | `run_csr` base `*_op_ms` の p50 / 平均 |
|---|---|---|---|---|---|---|---|
| create | 1.353 | 1.364 | 2.152 | 1.340 | 1.380 | 2.140 | 1.40 / 1.368 |
| update | 0.531 | 0.528 | 0.936 | 0.515 | 0.515 | 0.905 | 0.60 / 0.576 |
| clear | 0.692 | 0.695 | 0.692 | 0.690 | 0.695 | 0.680 | 0.70 / 0.696 |

- 区間マークの負荷（marks − plain の平均）は create +0.011 ms（+0.8%）・update −0.003 ms・clear +0.003 ms で、いずれも範囲の内側にある。`full` の負荷は create +0.80 ms・update +0.41 ms（import 5,011 回・2,616 回の包みによる）で、clear は呼び出し 1 回のため +0.00 ms である
- `run_csr` の base（`op` の p50 は create 1.4・update 0.6・clear 0.7 ms）は §32.3 と同じ値で、ランナーの plain（5 µs 刻み）の平均とほぼ一致する。分解能の違いは平均では見えない。update の平均が 0.576（`run_csr`）と 0.531（plain）で 8% 異なるのは、反復数（25 と 100）と before の扱いの差の範囲と考えられるが、原因は調べていない
- 同じセッションの vanilla は create_op 0.61 ms（p50 0.6）・update_op 1.24 ms・clear_op 0.48 ms。fandhe の create_op は 1.37 ms で、差は 0.76 ms である

### 33.6 所見

(a) create_op が vanilla より遅い理由

- fandhe の create_op 1.37 ms のうち、Rust 側の木構築（0.09 ms）・照合（0.13〜0.37 ms、推定）・行データ（0.01 ms）を足しても 0.2〜0.5 ms で、vanilla の create_op 全体（0.61 ms）を下回る。差の 0.76 ms を Rust 側の木構築・照合だけで説明することはできない
- DOM 書き込みの時間は 1.11 ms（補正済み、偏り比で割った参考値は約 0.83 ms）で、op の 6〜8 割を占める。回数は 5,011 回で、`set_data` 2,000・`appendChild` 1,004・`set_value` 1,000・`cloneNode` 999 が大半である（33.4 の注記のとおり、生データに無く追試できない参考値）。DOM 書き込みの時間だけで vanilla の create_op 全体（0.61 ms）を超える
- 以上から、create の差は「DOM 書き込みの回数と種類」に由来する割合が大きいと言える。vanilla が同じ 1,000 行を何回の DOM 呼び出しで作っているかは本節では測っておらず、vanilla の DOM 時間の内訳との比較は未実施である。したがって「差の 0.76 ms のうち何 ms が DOM 呼び出し回数の差か」は【推測】にとどまる

(b) ADR の未計測点への答え

- 木構築・照合が op に占める割合: create は 16〜33%（木構築 6.7% + 照合 9.3〜26.8%）、update は 54〜61%（木構築 20.9% + 照合 32.9〜39.8%）、clear は約 5%（木構築 0.1% + 照合 5.2%。clear は呼び出しが 1 回の `textContent` のため上限側の参考値は当てはまらない）。照合の幅は 33.2 の推定の幅である。update は旧木の drop 18.4%、clear は 9.3% が別に加わる
- DOM 読み出しの費用: update が 0.115 ms（21.7%、2,616 回、補正済みで 1 回あたり約 44 ns）、create は 0.018 ms（1.3%）、clear は 0.021 ms（3.0%）。読み出しが大きいのは update だけである
- `sync_attrs` の属性列挙の費用（下限）: update 0.009 ms（1.8%、402 回）、create 0.005 ms（0.3%）、clear 0.001 ms（0.1%）。いずれも op の 2% 未満で、`length`・`get`・`item` の同名 import を含まない下限である

(c) 刷新の見立て（木構築と照合が天井）を支持するか

- update では支持される。木構築・照合・旧木の drop を合わせると 72〜79%（0.38〜0.42 ms）で、DOM 書き込みは 5.5% にとどまる。DOM 読み出し（21.7%）は照合の一部として行われるため、「ライブ DOM との照合」を含めると 9 割を超える
- create では支持されない。op の 8 割は DOM 書き込みで、木構築・照合は 2〜3 割以下である（上限側の見積りでも 33%）
- clear では支持されない。op の 78% は `textContent = ""` の 1 回で、これはブラウザ内の 1,000 行の破棄にかかる時間である。木構築・照合は約 5%、旧木の drop は 9.3%
- したがって、見立ては update に限って成り立つ。op の絶対値でみると update は 0.53 ms で、§32 の total（create 6.7・update 2.1・clear 0.7 ms）では、同じセッションの create_layout_ms（p50 5.2 ms、全フレームワーク共通の床）が支配的である。この内訳は採否の判定には使わない（#4368）

### 33.7 未検証・制約

- DOM 読み書きの時間は、per-call 計時の偏り（補正後 1.34 倍）のため参考値である。照合は推定で、補正済みと偏り比による上限側の 2 値を併記した
- `stale_update_keys` が空でない経路（保持行の更新に失敗した場合）は測っていない。その経路では `compose_achieved_children` の処理全体と旧木の drop が `cache` 区間に含まれる（今回の 3 操作はいずれも空の経路を通るので計測値には影響しない）
- paint を含まない（PROTOCOL §2.2）。P/E コアへの配置は制御していない
- 計測ビルドの区間マークは JS 呼び出しを伴い、`marks` の負荷は create +0.8%（範囲内）だった。`full` の import の包みは create で +0.80 ms と大きく、op の時間そのものの測定には使えない
- create の DOM 書き込み 5,011 回と §32.4 の 3,006 回の差、update の読み出し 2,616 回と 2,213 回の差は未照合である
- vanilla の DOM 時間の内訳は測っていない（prototype の包みによる計時は範囲外）。CPU プロファイラによる交差検証も未実施である
- 照合の推定は、`createTextNode` の較正で得た偏り比を DOM 呼び出し全般へ当てはめている。個々の import ごとの偏りは測っていない

### 33.8 再現手順・生データ

- 生データは [`docs/reports/assets/csr-stage-timing-4366/`](assets/csr-stage-timing-4366/)（`plain.jsonl`・`marks.jsonl`・`full.jsonl`・`csrbase.jsonl`・`vanilla.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`aggregate.txt`）。`csrbase`・`vanilla` は従来どおり `notes` から Chrome 実行ファイルのパスを除いた。ランナーの JSONL は区間 × 分類を反復の合計（`ct_sum`・`cn_sum`）、区間の時間を反復ごとに持つ
- 手順は `bench/stage-timing/README.md` と `bench/PROTOCOL.md` §10.7。`(cd bench/csr && npm ci --ignore-scripts)` のあと `bash bench/stage-timing/spike.sh build`、`node bench/stage-timing/run.mjs --mode plain|marks|full --dist bench/.tmp/stage-timing/fandhe-<base|timed> --reps 100 --out <jsonl>`、`node bench/stage-timing/aggregate.mjs --plain … --marks … --full …`。`csrbase` は `spike.sh use base` のあと `node bench/csr/run_csr.mjs --framework fandhe`、vanilla は `node bench/csr/build.mjs` のあと `--framework vanilla`
- 計測ドライバー（5 ラウンド・静かさの確認）は §2.4・§27 と同じくリポジトリへ入れていない（Mac mini の作業ディレクトリにある）

