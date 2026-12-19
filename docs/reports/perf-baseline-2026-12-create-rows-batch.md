# 性能の再ベースライン（2026-12）: create の行の生成を 1 回の境界呼び出しにまとめる案（§63）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§63 を収める。

## 63. create の行の生成を 1 回の境界呼び出しにまとめる案を今の main で試作して測る（#4575）

### 63.1 目的と背景

- create は vanilla より対の差で約 0.97 ms 遅く（§59）、`create_op` の差の約 92% は行の実体化にある（§60）。境界呼び出しが op 差に占める割合は 29〜88% で、過半かどうかは未検証（§60.5・§60.7）
- 旧案（§28）は create_op を 1.4 → 1.0 ms に縮めたが、当時の基準に届かず製品化しなかった。旧パッチの対象 `keyed_dom.rs` は今の main に無いため、今の経路（`TemplateList::update` → `insert_new_run` → `instantiate` → `set_at`）で作り直す
- 計測前に固定した規則（§63.3）で採否を決める。採用なら同じ PR で製品化し、不採用なら製品コードを変えず理由を残す

### 63.2 試作（`bench/create-batch/rows.patch`）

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

### 63.3 判定規則（計測値を見る前に固定する）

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
| 5 | 安全面: 63.2 の制約（HTML 入口を増やさない・fail-closed・型確認を省かない）と、JS が固定機能の関数 1 つに収まること。数値より優先する |

1〜5 をすべて満たすときだけ採用する。1 だけ満たして 2 を満たさない場合は不採用（op の外へ移しただけの可能性を排除できないため）。main からの payload の増分、create の layout、確保・DOM 呼び出しの件数は記録項目で、合否に使わない。

### 63.4 結果（計測コミット `8eb44e5e5`、3 セッション・n=15）

計測は 2026-12-20、`rows-session.sh` の 1 回の起動で、試行 3 回・すべて有効（無効ラン 0、ビルドの sha256 はセッションの前後で一致）。生データは [`assets/create-rows-batch-4575/`](assets/create-rows-batch-4575/)（`judge.md` は、計測後に payload と安全面の入力を付けて判定し直した出力。`rows-session.sh` の自動出力は、この 2 つが未入力なので undecided になる）。ビルド直後の決定的な確認（`rows-precheck.sh`）では、main と batch の create 後の DOM の形が同じで、batch の短いランの `rows_ok`・`escape_ok` は真だった。

| 比較（差 d = main − batch、正なら batch が速い） | 中央値 [範囲] ms | 正/負 | p | 規則 |
|---|---|---|---|---|
| create_op | 0.417 [0.386, 0.435] | 15/0 | 0.0001 | 1: 合格（≥ 0.014） |
| create（op + layout） | 0.446 [0.361, 0.521] | 15/0 | 0.0001 | 2: 合格（≥ 0.05、セッション中央値 0.431・0.425・0.450 はすべて正） |
| A/A create_op（main-aa − main） | -0.008 [-0.038, 0.024] | 6/9 | 0.6072 | 規則 0 に当たらない |
| A/A create（main-aa − main） | -0.016 [-0.076, 0.049] | 6/9 | 0.6072 | 同上 |

| 非退行（batch − main、正なら batch が遅い） | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | 規則 3 |
|---|---|---|---|---|---|
| update | 0.011 [0.007, 0.018] | 0.0001 | 0.005 [-0.009, 0.043] | 0.3018 | 不合格（op が有意かつ ≥ 0.005） |
| clear | -0.011 [-0.023, 0.014] | 0.0074 | -0.011 [-0.024, 0.011] | 0.0074 | 合格（速い側） |

ランの中央値（ms）: create_op は main 1.326・batch 0.912、create（op + layout）は main 6.833・batch 6.388、update_op は main 0.112・batch 0.122。

- payload（規則 4）: 合計 gzip は main 35,860 B、batch 39,315 B（+3,455 B。wasm +2,686、glue +242、`snippets/…/inline0.js` +527）。leptos の 41,572 B（§59.5。`bench/csr/leptos` は `a0e174ce7` から差分なし）未満で合格。Brotli は main 30,454 B、batch 33,334 B。ファイル別の値は `sizes.md`（`build-sha.txt` と sha256 が一致する成果物に `rows-sizes.mjs` をかけた出力）
- 安全面（規則 5）: JS は固定機能の関数 1 つで、命令列を解釈せず、モジュール状態を持たない。書き込みは `nodeValue` だけ。ただし `wasm-pack test`（ブラウザのテスト）は計測機・手元のどちらでも実行していない（chromedriver 無し）ため、一括経路の実行時の検証（非 ASCII・型違い・XSS ペイロードの専用テスト）は**未検証**。ネイティブの `cargo test`（wasm-client 38 件）・`cargo clippy -D warnings`（wasm32）は通った
- 件数（`rows-spike.sh counters`、1,000 行、記録項目）: 確保は main 5,008 回・0.70 MB、batch 4,014 回・1.41 MB。DOM 呼び出しは JS 内の呼び出しも数えるため両構成とも 10,002 回で、境界呼び出しの減少の証拠にはならない。境界呼び出しの回数は、コードから数えると main は 1 行あたり約 10 回（`cloneNode`・`firstChild`×3・`nextSibling`・`nodeType`×2・`nodeValue`×2・`appendChild`）、batch は 1 チャンクあたり 1 回
- main の create の約 0.45 ms の短縮は、§59 の vanilla との差（約 0.97 ms）の約半分に相当する（vanilla は今回測っていない）

### 63.5 採否

**不採用**（判定: reject。規則 1・2・4 は合格、規則 3 が不合格）。製品コード（`crates/`・`templates/`・`examples/`）は変えない。

- create は規則 1・2 を大きく超えて合格した（create_op −0.417 ms、create −0.446 ms、15 対すべて batch が速い）。境界呼び出しの束ねは、今の main でも create に効く
- 規則 3 の update_op は +0.011 ms 遅くなった（15 対中の符号検定 p=0.0001、範囲 0.007〜0.018 ms）。update は一括経路に入らない既存の行の書き込みだけなので、遅くなる原因は、既存行も `RowValues`（列挙型）と `Filler` の分岐を通ること、`wasm_bindgen` の追加によるコードの配置の変化などが考えられる。**どれが原因かは切り分けていない（未検証）**
- 規則は計測前に固定したので、結果を見てから update の悪化を許容する読み替えはしない。update の悪化を解消した版（既存行の経路を `update` のまま変えず、新規行の一括化だけを別経路にする等）は、規則の上では別の試作であり、改めて計測する必要がある

### 63.6 契約との関係（採用しなかったため変更なし）

- 本案は `docs/design/csr-dom-ownership-model.md` §2 が不採用とする「JS 命令列インタプリタ」ではなく、固定機能の 1 関数（`cloneNode`・走査・`nodeValue` の書き込みだけ）に収めた。ただし WASM-2（DOM 操作が safe Rust の範囲に収まる）の読み方と、`inline_js` で配布物が `snippets/` の別ファイルへ増えることは、採用する場合に別途オーナーの確認が要る。今回は採用しないため、確認は求めていない
- 配布物のファイル数が増える影響（`bench/payload/measure.mjs` は再帰で数えるが、`crates/wasm-full/tests/bundle_size.rs` は再帰しない、`dist-server/build.rs` の旧 `snippets/` の掃除など）は、採用時の作業として残る

### 63.7 限界

- 一括経路はテキスト束縛だけの雛形（`bench` の `tr > td ×2`）に限る。属性・URL 束縛を含む雛形は従来経路のままで、効果は測っていない
- 文字列は 1 文字でも Latin-1 外を含むと連結全体が 2 バイト文字列になりうる。その場合の速度とメモリは測っていない（未検証）
- 計測した値は約 1,000 行の create に限る。初回ロード（glue が snippet を静的に import することによる要求の増加）は測っていない（未検証）
- 1 回のランは約 5 µs 刻みの `run.mjs --mode plain` で、他構成と交互に走らせた 15 対の符号検定。create の layout は batch でも差が出るかを分けては見ていない（total の差の約 0.03 ms が layout 側）
- `rows.patch` は `96bb3cf11` にだけ当たる。今の main の他の変更（#4573・#4576 の並行作業）に追随していない

### 63.8 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-batch/rows-spike.sh check
bash bench/create-batch/rows-session.sh <出力ディレクトリ>   # 共有計測機。静かさの確認つき
bash bench/create-batch/rows-spike.sh counters               # 計測と重ねない
node bench/create-batch/rows-sizes.mjs bench/.tmp/create-rows
node bench/create-batch/rows-judge.mjs --main main.jsonl --main-aa main-aa.jsonl --batch batch.jsonl --payload 39315:41572 --safety ok
```
