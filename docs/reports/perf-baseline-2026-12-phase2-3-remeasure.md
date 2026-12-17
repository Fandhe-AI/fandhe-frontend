# 性能の再ベースライン（2026-12）: Phase 2/3 マージ後の再計測（§8）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 8. Phase 2/3 マージ後の再計測（#4181）

本節は Phase 2/3 のマージ後に、§2 と同じ手順で再計測した結果である。§1〜§7 の数値は再ベースラインの記録として残し、書き換えていない。前後の比較は §8.2 以降の表で行う。

### 8.1 計測条件

- 計測コミットは `6c55b0410ecf197f9bff66674dc3e01057351653` である。前回（§2.1）は `8708ec3c26fa7ac4f4c36e1163d708109128d4c5` だった
- 計測日時は 2026-12-12 の 20:06〜20:13 である。前回は同日午前に行った
- 環境は §2.1 と同じ機種・OS・電源・rustc・Node.js・Chrome・wasm-bindgen-cli・wasm-opt を使った。差分は次のとおり
  - 版表記は fandhe CSR 0.6.7 → 0.9.4、xtask 0.4.6 → 0.5.3 である
  - fandhe の配布 wasm の sha256 は `b41a95313c5895cb1795c57660f02ec4c1f929a9c1152707f21928e78962794c` である（前回は `2f79b5ba…`）。leptos は `a119b6e8…`、fandhe-thin は `de660f86…` である。counters 用ビルドの前後で 3 種とも sha256 が一致した
  - ブラウザのプロファイルの置き場所を作業ディレクトリ配下の tmp/ にした。Chrome のプロファイルの位置だけが前回と異なる
- 静かさの判定は、1 分平均 load average の閾値 3 未満を前回と同じ基準にした。各ランの直前の値は、ラン 1 が 2.46〜2.93、ラン 2 が 2.33〜2.48、ラン 3 が 2.22〜2.33、ラン 4 が 1.96〜2.22、ラン 5 が 1.88〜2.04 である。全ランが閾値を下回った
- 計測前に約 2.5 分待機した。数えたランでのやり直しは 1 回で、ラン 1 の hypertext の直前に load average が 3.54 になったため 180 秒待機した。待機の合計は約 5.5 分である。ABORT・FAIL・rc≠0 は 0 件だった
- 計測ドライバー（zsh）は次のとおり変えた。変更はコピー側だけで、リポジトリには入れていない（§7）
  - 静かさの判定を変えた。前回は系列ごとに 3 回待っても下がらなければ負荷下で計測していた。今回は待機の合計が 30 分に達したら中止する
  - `build_all.sh` に `bench/csr/leptos/build.sh` と `bench/csr/fandhe-thin/build.sh` を追加した。現行の `measure.mjs` は既定で 9 種の dist を必要とするためである
  - `measure.zsh` に `run_counters.mjs --stages` のランを追加した
- 集計規則は §2.2 と同じである。ハーネスを変えたため、前回値との差は製品の変化だけでなく計測条件の変化を含む。該当する箇所は各節で注記する

### 8.2 スコアボード

§1.1 の 8 指標の前後比較である。差は前から今への変化率である。

| # | 指標 | 前（§1.1、`8708ec3c`） | 今（`6c55b041`） | 差 | 注 |
|---|------|------------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.1076 ms | 0.1067 ms | −0.8% | 変化なし（§8.3） |
| 2 | SSR 木構築込み（rows1k） | 0.1804 ms | 0.1812 ms | +0.4% | 変化なし（§8.3） |
| 3 | SSG（docs-site 622 ページ、total） | 6744 ms | 414 ms | −93.9% | 内訳は §8.7 |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 8.0 ms | 8.1 ms | +1.2% | 変化なし（§8.4） |
| 6 | CSR update（total） | 3.1 ms | 2.5 ms | −19.4% | §8.4・§8.5 |
| 7 | CSR clear（total） | 0.9 ms | 0.7 ms | −22% | §8.4・§8.5 |
| 8 | payload（gzip） | 44,524 B | 48,779 B | +9.6% | 悪化。原因は未調査（§8.6） |

### 8.3 SSR

- 同じ版・同じコードの JS 勢でも、SSR の p50 は前回と比べて +0〜3% 動いた。この幅を雑音の目安とする
- 木構築込みの比は、fandhe を 1 としたとき leptos 0.84、svelte 1.01、solid 1.26 であり、前回（§3.1 の 0.85・0.99・1.25）とほぼ同じである

rows1k と rows10k の p50 中央値（ms）の前後比較である。

| framework | rows1k 前 | rows1k 今 | rows10k 前 | rows10k 今 |
|-----------|-----------|-----------|------------|------------|
| fandhe 描画のみ | 0.1076 | 0.1067 | 0.9923 | 0.9940 |
| **fandhe 木構築込み** | **0.1804** | **0.1812** | **1.733** | **1.748** |
| leptos（解放込みの上界） | 0.1525 | 0.1515 | 1.447 | 1.482 |
| svelte | 0.1793 | 0.1836 | 1.857 | 1.895 |
| solid | 0.2248 | 0.2279 | 2.560 | 2.617 |
| sailfish（木なし） | 0.0954 | 0.1015 | 0.9040 | 0.9235 |
| hypertext（木なし） | 0.0955 | 0.0963 | 0.8557 | 0.8697 |
| maud（木なし） | 0.1043 | 0.1023 | 0.9522 | 0.9551 |

- 今回の範囲は、fandhe 描画のみが 0.1004〜0.1104 ms、fandhe 木構築込みが 0.1738〜0.1895 ms、leptos が 0.1480〜0.1596 ms である。sailfish は 0.0946〜0.2394 ms、hypertext は 0.0920〜0.1865 ms、maud は 0.0995〜0.2510 ms である
- sailfish の rows1k の +6.4% と askama の +4.8% は、5 ラン中 2 ランが外れ値になり、下側中央値が外れていないランの最遅値に当たったことによる。外れ値は §8.8 を参照する
- ハーネス変更の注意: xtask の計測は反復ごとに 3 系列を回転する形に変わった。そのため rows1k と木構築込みの前後差は、製品の変化だけを比べたものではない

新しい系列（`writer` 系列、`workload_schema_version` 3）の今回値は次のとおりである。

| 系列 | rows1k p50 | rows10k p50 |
|------|------------|-------------|
| `writer_rows1k` / `writer_rows10k` | 0.1498 ms | 1.434 ms |
| `writer_fmt_rows1k` / `writer_fmt_rows10k` | 0.1065 ms | 1.016 ms |

- `writer` は行データの生成から書き出しまで含むため、比較相手は木構築込み（`with_tree`）である
- `writer_fmt` は木構築込みより約 41% 短く、sailfish・hypertext とほぼ同水準である
- `writer_identical_ok` は全ランで true だった

### 8.4 CSR

各系列の p50 中央値（ms）を「前→今」で示す。

| framework | create | update | clear | create_op | update_op | clear_op |
|-----------|--------|--------|-------|-----------|-----------|----------|
| vanilla | 6.0→6.1 | 7.0→7.1 | 0.5→0.5 | 0.6→0.6 | 1.2→1.2 | 0.5→0.5 |
| react | 7.0→7.2 | 1.8→1.9 | 0.9→0.9 | 1.6→1.6 | 0.3→0.3 | 0.9→0.9 |
| preact | 6.4→6.6 | 1.8→1.9 | 0.6→0.6 | 1.0→1.0 | 0.3→0.3 | 0.6→0.6 |
| vue | 6.5→6.7 | 2.2→2.3 | 0.7→0.7 | 1.1→1.1 | 0.7→0.7 | 0.7→0.7 |
| svelte | 7.9→8.0 | 2.3→2.3 | 0.8→0.8 | 2.4→2.5 | 0.7→0.7 | 0.8→0.8 |
| lit（clear は異常値） | 7.5→7.5 | 1.6→1.6 | 808.8→807.4 | 1.5→1.5 | 0.1→0.1 | 808.5→807.1 |
| **fandhe** | **8.0→8.1** | **3.1→2.5** | **0.9→0.7** | **2.3→2.2** | **1.6→0.9** | **0.9→0.6** |

- fandhe の p95 は update が 3.7 → 2.8 ms、update_op が 1.0 ms である
- fandhe の update は、react・preact（1.9 ms）・lit（1.6 ms）より依然遅いが、差は約 1.3〜1.6 倍に縮んだ
- fandhe の clear は react より短いが、vanilla（0.5 ms）には届かない
- CSR の時間は 0.1 ms 刻みで、create の差 0.1〜0.2 ms は雑音の範囲である
- ハーネス変更の注意: 前回以降に #4240（ハーネスから木の複製を除去）と #4266（`bench/csr/fandhe/src` の変更）が入った。CSR の時間差の一部はハーネス変更による可能性がある

### 8.5 DOM 呼び出し数と割り当て数

fandhe の値である。5 回の反復はすべて同値だった（`deterministic: true`）。

| 操作 | DOM 合計（前→今） | 内訳（今） | allocs（前→今） | bytes（前→今） |
|------|-------------------|------------|-----------------|----------------|
| create | 10,011 → 12,013 | read 7,005 / write 4,003 / create 1,005 | 33,053 → 17,046（§3.9 の 33,048 比 −48%） | 1,565,284 → 971,298 |
| update | 4,608 → 4,810 | read 4,710 / write 100 / create 0 | 48,349 → 13,438（§3.9 の 38,341 比 −65%） | 1,972,686 → 737,769 |
| clear | 8 → 11 | — | 17,031 → 1,024（§3.9 の 9,025 比 −89%） | 589,470 → 93,420 |

- 割り当ての公平な前回値は、ハーネス変更（#4240）の後の §3.9 である。§3.6 の値は参考とする
- update の読み出しは 4,508 → 4,710 に増えた。内訳の増分は、`Element.getAttribute` が 1,001 → 1,101、`Node.parentNode:get` が 0 → 100、`Element.childElementCount:get` が 0 → 2 である
- create の読み出しも増えた。`Element.getAttribute` が 1 → 1,001、`Element.nextElementSibling:get` が 0 → 1,000 である
- clear の DOM 呼び出しは 11 回で、`Element.childElementCount:get` が 2 回、`Element.firstElementChild:get` が 1 回である
- 読み出しの増加は、§6.1.1 の見込みどおりである。適用の最後の全行照合（`verify_final`）で約 1,000 回ずつの読み出しが残り、加えて `parentNode` 約 100 回と `childElementCount` 2 回が増えた。該当するのは #4266（`53be33c6`）と #4269（`7426b51d`）である
- update_op は 1.6 → 0.9 ms に短くなったが、DOM 呼び出しは増えている。読み取りとして、短縮の主因は DOM 読み出しではなく割り当ての削減と考えられる。この点は時間のプロファイルで確かめていない
- 他の 6 フレームワークの DOM 呼び出し数は、前回と完全に一致した

工程別（`--stages`）の結果は次のとおりである。7 行すべて `stages_schema_version` 2 で、`unwrapped` は空だった。`stage_sum_matches` は fandhe の行が true で、他の 6 種は対象外（null）である。

- create の割り当ては、`rows` 1,001 ＋ `tree` 8,009 ＋ `apply` 8,036 = 17,046 回である
- `apply` の割り当ては、create が 24,038 → 8,036、update が 30,332 → 5,429、clear が 9,019 → 1,018 である
- create の `drop_temps` の解放は 8,006 → 0 である

### 8.6 payload

gzip の値（B）である。前回と今回の値は同じ機種・同じ手順で測った。

| framework | 前（gzip） | 今（gzip） | 差 | 内訳（今、raw / gzip） |
|-----------|------------|------------|----|------------------------|
| **fandhe** | 44,524 | **48,779** | +4,255（+9.6%） | wasm 105,211 / 45,726（前は 41,519）、glue 8,089 / 2,849、bootstrap 421 / 204 |
| leptos ※ | 41,111 | 41,611 | +500 | wasm 95,264 / 37,566 |
| fandhe-thin ※ | 28,575（demo 混入時） | 16,895 | −11,680 | wasm 32,568 / 15,484 |

- fandhe の増分のうち 4,207 B は wasm の gzip の増加である。glue の増加は 48 B である
- fandhe の増加の原因は未調査である。wasm の sha256 は前回と変わっている
- 同じ計測の中では、leptos が fandhe より 7,168 B（約 15%）小さい。前回の約 7% から差が広がった
- fandhe-thin は fandhe の 0.35 倍である。前回値は demo 混入時の値のため、今回の値との差は構成の変化を含む。構成の詳細は報告に明記がないため、§3.7.2 との比較は参考にとどめる
- ※ leptos と fandhe-thin の前回値は、別機種・別コミットで測った値である。同条件の比較ではない
- JS 6 種（vanilla・preact・lit・svelte・vue・react）は前回と完全に同じだった

### 8.6.1 fandhe の wasm 増分の内訳と削減（#4276）

計測は手元（wasm-bindgen 0.2.128・wasm-opt 129・`gzip -9`）で、`bench/csr/fandhe` の wasm 単体を `wasm-bindgen --target web` と `wasm-opt -Os` に通して測った。ツール版が §8.6 と違う（bench の lock は 0.2.127、pin は wasm-opt 116）ため、絶対値は §8.6 より約 400 B 小さい。比較してよいのは差だけである。

増分の内訳（計測コミット `8708ec3c` 起点、wasm 単体の gzip）:

| コミット | 差（B） | 内容 |
|----------|---------|------|
| #4254 keyed 適用の全行 clone 除去 | +1,006 | `apply_keyed_list_core` へのインライン展開 |
| #4266 children キャッシュの使い回し | +1,341 | `keyed_children_cache` の新設 |
| #4269 live DOM 読み出しとキーの線形検索の削減 | +2,016 | `ItemIndex`（std `HashMap<&str, usize>`）の構築と lookup |
| #4249・#4270 ほか | 約 +100 ずつ | 小さいため残す |

関数単位では、`apply_keyed_list_core` が +5.5 KB（raw）、`ItemIndex::get` が +3.1 KB（raw）だった。後者に SipHash 系のコードが約 7 KB（raw）リンクされていた。core は wasm32 で SipHash を外していたが、wasm-client の keyed 系マップは std 既定の `RandomState` のままだったためである。

対応: wasm-client の keyed 系マップ・集合（`ItemIndex`・`ApplyOutcome` の各集合・`collect_nested_bind_list_fields` と公開フィールド `invalidated_nested_fields`）を、wasm32-unknown-unknown でだけ軽量ハッシャ、それ以外は `RandomState` に切り替える型（`keyed_hash`）へ替えた。公開フィールドだけを std のままにすると両方の実体が残り、かえって +321 B 悪化したため、公開フィールドも含めてすべて替えている。

| | wasm raw | wasm gzip |
|---|---|---|
| 変更前（main） | 103,677 | 45,254 |
| 変更後 | 100,367 | **43,768**（−1,486） |

- 変更後の wasm には `sip`・`RandomState` の符号が残っていない
- 同じ差を §8.6 の値へ当てると fandhe の合計は約 47.3 KB になり、§8.6 の 48,779 B を下回る（実測は `make bench-cross` 相当の再計測で更新する）
- 残る約 2.5 KB は #4254・#4266・#4269 による update 3.1 から 2.5 ms、clear 0.9 から 0.7 ms、割り当て数の減少（create −48%・update −65%・clear −89%、§8.4・§8.5）と引き換えの増分として残す
- 未検証: 静かな環境での 5 ラン以上の CSR 時間（PROTOCOL §7）と割り当て数の再計測。ハッシャの差し替えで走査順・DOM 呼び出し数・割り当て数は変わらない設計だが、数値では確認していない
- スコープ外: `registry.rs`・`timer.rs` の std `HashMap` は keyed とは別用途で、このベンチではリンクされないため変えていない

### 8.7 docs-site

工程別の中央値（ms）である。括弧内は 4 番目の値である。ページ数は 622 である。

| 工程 | 前（中央値） | 今（中央値） | 差 |
|------|--------------|--------------|----|
| `total_ms` | 6744.44（6761.59） | 414.20（414.75） | −93.9% |
| `page_tree_ms` | 6419.90 | 174.40（174.77） | −97.3% |
| `generate_pages_ms` | 144.70 | 56.54 | −60.9% |
| `search_index_ms` | 50.0 | 50.4 | — |
| `linkcheck_ms` | 49.4 | 50.1 | — |

- 今回の `total_ms` に占める `page_tree_ms` の割合は 42% である。前回の 95% から下がった
- `page_tree_ms` の大幅な減少の原因は、本計測では切り分けていない
- #4239 で `generate_pages` が並列化された。そのため `write_ms_est` は 0 に張り付き、`write_ms_est` と `render_only_ms_est` は前回と比較できない

### 8.8 出力検証と外れ値

- SSR は全 5 ラン・各 14 行で `escape_ok`・`row_count_ok` がすべて true だった。`writer_identical_ok` は fandhe-frontend の行にだけあり、全ランで true だった（SSR の出力に `rows_ok` は無い）
- CSR は全 5 ラン・各 7 行で `rows_ok`・`escape_ok` がすべて true だった
- counters と counters-stages は全種で `rows_ok`・`escape_ok` が true で、`unwrapped` は 0 件だった
- 外れ値は次のとおりである。前回 §4.5 と同じ型で、中央値の 2〜2.5 倍になるランが出た
  - sailfish・maud・askama は、ラン 1 とラン 5 が中央値の 2〜2.5 倍になった
  - hypertext はラン 1 だけに出た
  - dioxus はラン 5 だけに出た
- ラン 1 の sailfish の直前は、計測と無関係な別プロセス（CPU 約 520%）と Spotlight の索引作成（約 180%）が上位だった。1 分平均の load average は 2.46 で、急な負荷を捉えきれていなかったと考えられる
- ラン 5 の直前（load average 1.9）は目立つプロセスがなく、原因は不明である
- fandhe・leptos・JS 勢の範囲は狭く、結論は変わらない

### 8.9 生データの添付

- 生データ 18 ファイルを [`docs/reports/assets/perf-rebaseline-2026-12b/`](assets/perf-rebaseline-2026-12b/) に添付した。合計は 133,058 B である
  - `ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`（JSON の行のみ）
  - `payload.jsonl`（1,520 B）、`counters.jsonl`（15,776 B）、`counters-stages.jsonl`（36,968 B）
- `csr-run*.jsonl`・`counters.jsonl`・`counters-stages.jsonl` の `notes` キーに含まれていた Chrome 実行ファイルの絶対パス（`/Applications/Google Chrome.app/Contents/MacOS/`）を空文字へ置き換えた。`jq` でキーを指定して置換し、`notes` 以外の値が変わっていないことを diff で確認した
- `docs-site-run*.jsonl` は、元の出力のうち JSON の行だけを残した
- `quiet.log`・`events.log`・`env.txt` は添付しない。利用者名やプロセス名を含むためである
- 添付後に、ユーザー名・計測機の接続名・ホームディレクトリの絶対パスを含む語が 0 件であることを grep で確かめた

