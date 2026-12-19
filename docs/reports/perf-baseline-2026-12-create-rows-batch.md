# 性能の再ベースライン（2026-12）: create の行の生成を 1 回の境界呼び出しにまとめる案（§62）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§62 を収める。

## 62. create の行の生成を 1 回の境界呼び出しにまとめる案を今の main で試作して測る（#4575）

### 62.1 目的と背景

- create は vanilla より対の差で約 0.97 ms 遅く（§59）、`create_op` の差の約 92% は行の実体化にある（§60）。境界呼び出しが op 差に占める割合は 29〜88% で、過半かどうかは未検証（§60.5・§60.7）
- 旧案（§28）は create_op を 1.4 → 1.0 ms に縮めたが、当時の基準に届かず製品化しなかった。旧パッチの対象 `keyed_dom.rs` は今の main に無いため、今の経路（`TemplateList::update` → `insert_new_run` → `instantiate` → `set_at`）で作り直す
- 計測前に固定した規則（§62.3）で採否を決める。採用なら同じ PR で製品化し、不採用なら製品コードを変えず理由を残す

### 62.2 試作（`bench/create-batch/rows.patch`）

固定 BASE は `96bb3cf1104f6f6ce4bf09667b17363d0b184130`（`crates/` は計測開始時の `origin/main` と同じ）。`crates/wasm-client/src`・`crates/wasm-full/src` だけの差分で、版と lock は含めない。

- 入口は追加 API `TemplateList::update_values`（`fill` は `RowValues` を受ける）。`update` の意味は変えず、`reconcile`・検証・fail-closed は共有する。`owned_dom.rs` は単一の一覧（`State::List`）だけを `update_values` へ替える。入れ子一覧は従来の `update`
- 一括経路は、雛形の束縛が 1 個以上ですべて `Text`、置き場が無く、連続する新規行が 2 件以上のときだけ。外れたら従来の行単位の経路。属性・URL 束縛を含む雛形は従来経路のままなので、`is_attr_write_rejected`・URL の毎回書き込み・`sync_input_value` には触れない（効果がテキストだけの行に限られるのが限界）
- 処理は 5 段。(1) 区間の全行で `fill` を呼び、検証済み `BoundValue` の値を記録する（DOM には触れない）、(2) 値を 1 本の文字列へ連結し終端を UTF-16 単位の `u32` で積む（値を書かない束縛は番兵 `u32::MAX`）、(3) JS を 1 回呼ぶ（連結が約 1 MiB を超えたら行の区切りで分割）、(4) 返ったノード数が「行数 ×（1 + 束縛数）」と一致することを確かめ、JS の成功後にだけ `TemplateInstance` を組み立てる、(5) 従来どおり `insert_before` を 1 回呼ぶ
- JS は固定機能の関数 1 つ（`inline_js`。命令列を解釈しない）。行ごとに `cloneNode(true)` → 根が `Element` か確認 → 平坦化した走査手順で束縛まで歩く → `nodeType === 3` を確認 → `nodeValue` へ書く → fragment へ追加。範囲外・型違い・長さ不一致は固定文言で throw し、Rust 側は `Err` として既存の fail-closed（コンテナを空にして一覧を空へ戻す）へ流す。`innerHTML` 等の HTML 入口・`setAttribute`・`eval` は使わず、モジュール変数も持たない
- `prev_buf` は行ごとのまま、型確認・前回値・キー検証は外さない。`js-sys` は足さない
- `inline_js` は `snippets/<crate>-<hash>/inline0.js` という別ファイルになり、配布物が増える。payload の計測は再帰で数える（`bench/create-batch/rows-sizes.mjs`）

| 構成 | 中身 |
|---|---|
| `main` | BASE のまま |
| `main-aa` | `main` の成果物の複製（版数の印だけ違う A/A の対照） |
| `batch` | `rows.patch` を当てる |

`rows-spike.sh` の `verify_applied` は `row_batch.rs` の有無を構成ごとに両方向で確かめ、`minify_snippets` は `batch` だけに `snippets/` があることを確かめて、他の JS と同じ esbuild で minify する。

### 62.3 判定規則（計測値を見る前に固定する）

この節の規則は最初の計測の開始より前のコミットで固定し、計測後に変えない。

**計測の単位**

- 1 ランは `node bench/stage-timing/run.mjs --profile create --mode plain --reps 300`（約 5 µs 刻み。§61 と同じ）。§59 の `run_csr.mjs` は約 0.1 ms 刻みなので使わず、対の符号検定の方式だけを引き継ぐ。`create` は反復ごとの `op_ms + layout_ms` の平均、`create_op` は `op_ms` の平均。update・clear も同じランから採る
- 1 ラウンドは 3 構成を 1 回ずつ、1 セッションは 5 ラウンド。回転は「採れたセッション数 × 5 + ラウンド − 1」を 3 で割った余り（15 ラウンドで各構成が各位置に 5 回ずつ来る）
- 有効な 3 セッション（n=15）を採る。試行は最大 5 回、間隔は 21 分以上、静かさは `bench/quiet/`、待ちの上限は 4 時間
- 無効ラン: 終了コード非 0、`rows_ok`・`escape_ok` が真でない、反復数の不一致、版数の印の不一致、ビルドの sha256（`snippets/` の JS を含む）の不一致

**判定**（d = main − batch。正なら batch が速い。両側の正確な符号検定。実装は `rows-judge.mjs`、全分岐は `rows-judge.test.mjs`）

| # | 条件 |
|---|---|
| 0 | n < 10、または A/A（`main-aa − main`）が有意かつ中央値の絶対値が閾値以上（create_op 0.014 ms、create 0.05 ms）なら「判定なし（未検証）」とし、製品は変えない |
| 1 | create_op: p < 0.05 かつ中央値 ≥ 0.014 ms |
| 2 | create（op + layout）: p < 0.05、中央値 ≥ 0.05 ms、かつ各セッションの中央値がすべて正 |
| 3 | 非退行: update・clear について、op が有意かつ 0.005 ms 以上、または total が有意かつ 0.05 ms 以上遅くならない |
| 4 | payload: `snippets/` を含む合計 gzip が leptos の 41,572 B（§59.5）未満 |
| 5 | 安全面: 62.2 の制約（HTML 入口を増やさない・fail-closed・型確認を省かない）と、JS が固定機能の関数 1 つに収まること。数値より優先する |

1〜5 をすべて満たすときだけ採用する。1 だけ満たして 2 を満たさない場合は不採用（op の外へ移しただけの可能性を排除できないため）。main からの payload の増分、create の layout、確保・DOM 呼び出しの件数は記録項目で、合否に使わない。

