# 性能の再ベースライン（2026-12）: create の行の一括生成を、既存行の経路を変えない形で作り直して測る（§65）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§65 を収める。

## 65. create の行の一括生成を、既存行の経路を変えない形で作り直して測る（#4582）

**状態: 計測は未実施。** 試作・判定規則・道具を計測の前に固定した段階で、時間の値はまだ無い。

### 65.1 目的と背景

- §63 の試作は create を 0.446 ms 縮めたが、update_op が 0.011 ms 遅くなり不採用になった（規則 3）。既存行の書き込みも `RowValues`（列挙型）を通していたことが有力な原因だが、切り分けていない（§63.5）
- 既存行の経路を今の main のまま残し、連続する新規行だけを一括で作る形へ作り直し、同じ規則で採否を決める
- update がまだ遅い場合に備え、一括のコードが wasm に入るだけで実行されない構成（inert）を同時に測り、原因を分ける

### 65.2 試作と構成

固定 BASE は `e6289ff4aaa3bbab5f331b934e64b93e2fef1392`。製品コード（`crates/`・`templates/`・`examples/`）は変えず、パッチは一時コピーにだけ当てる。

| 構成 | 中身 |
|---|---|
| `main` | BASE のまま |
| `main-aa` | `main` の成果物の複製（版数の印だけ違う A/A の対照） |
| `split` | `rows-split.patch` |
| `inert` | `rows-split.patch` に `rows-inert.patch` を重ねる。一括の入口で `black_box(false)` を見て必ず 1 行ずつの経路へ戻る |

**split の作り**

- 入口は追加 API `TemplateList::update_batched(document, keys, fill, record)`。`fill` は `&mut TemplateInstance`、`record` は記録専用の `RowRecord` を受ける。既存の `update` の意味は変えない。`owned_dom.rs` は単一の一覧（`State::List`）だけをこの入口へ替え、`fill` の中身は今の `update` に渡しているものと同じ
- 残る行・1 件だけの新規行・一括の対象外の雛形は `fill` で今までどおり `TemplateInstance` へ書く。列挙型は残していない
- 一括の対象は §63 と同じで、束縛がすべて `Text`・置き場なしの雛形の、2 件以上続く新規行だけ。`record` が集めた値を 1 本の文字列と終端の列にし、固定機能の JS 関数 1 つを呼ぶ。1 回に渡す文字列は約 1 MiB までで、超えたら行の区切りで分ける
- 記録した文字列をそのまま行の前回値に使う（§63 は JS の後で書き直していた）。記録と変換は DOM に依存しない `row_record.rs` に分け、ネイティブの単体テストを付けた

**安全面**（§63.2 の制約を保つ）

- 値は `Binding::checked` を通った `BoundValue` からだけ記録する。Text 以外の束縛は記録の段階で `Err`
- JS の書き込みは `nodeValue` だけで、HTML の入口・`setAttribute`・`eval` は使わない
- 契約テスト（`template_runtime_boundary.rs`）は、既存の公開面の行リストに crate 内の関数 3 行（`batch_plan`・`proto`・`batch_instances`）を足した。どれも実行時の文字列を受けない。新しく公開する型は `RowRecord` だけで、その公開面と JS の中の代入先も行リストで固定する
- 根が `Element` か・束縛点が Text か・長さ・個数の確認、キー検証、失敗時に一覧を空へ戻す動作は変えない

**パッチが `crates/core` に触れる理由**: `Binding::checked` と `find_slot_at` に `#[inline(always)]` を付けた。main では呼び出し元が 1 か所なので `write` に展開されているが、`record` が 2 か所目の呼び出し元になると関数呼び出しに変わり、既存行の書き込みのコードが変わるためである。検証の中身は変えていない。

### 65.3 update の経路が main と同じと言える範囲（計測前の確認）

`rows-wasm-diff.mjs` で関数ごとに比べた。比べたのは配布物そのものではなく、同じ元の wasm に `wasm-bindgen` と `wasm-opt -Os` を関数名を残して当てたものである。

| 比べたもの | 結果 |
|---|---|
| main と split | 同じ関数 185、違う関数 21。前回値の `set_prev`・`find_slot`、行の破棄などは一致 |
| `write`（束縛 1 つの書き込み） | **完全には一致しない**（847 → 837 命令）。呼び出し先と回数は同じで、違いは命令の並びとローカル変数の割り当て |
| `apply_with`（一覧の更新） | **完全には一致しない**（4,303 → 4,327 命令）。新規行の受け渡しが増えた。呼び出しの差は、更新 1 回につき 1 度の配列の破棄が別関数になったことだけ |
| split と inert | 違う関数は新規行の挿入（`insert_new_run`、2,779 → 2,790 命令）だけ |

`rows-spike.sh counters` の update の件数は main・split・inert で同じだった（確保 4 回・468,000 バイト、DOM の書き込み 100 回）。1 行の実体の大きさも変わっていない。

したがって、update で通るソースの経路は main と同じだが、生成されたコードは 2 つの関数で並びが違う。この違いが時間に出るかは計測で確かめる。

### 65.4 判定規則（計測値を見る前に固定する）

この節の規則は最初の計測の開始より前のコミットで固定し、計測後に変えない。§63.3 と同じ規則で、対象を split に読み替える。

**計測の単位**

- 1 ランは `node bench/stage-timing/run.mjs --profile create --mode plain --reps 300`。`create` は反復ごとの `op_ms + layout_ms` の平均、`create_op` は `op_ms` の平均。update・clear も同じランから採る
- 1 ラウンドは 4 構成を 1 回ずつ、1 セッションは 5 ラウンド。有効な 3 セッション（n=15）を採る。試行は最大 5 回、間隔は 21 分以上、静かさは `bench/quiet/`、待ちの上限は 4 時間
- 回転は「採れたセッション数 × 5 + ラウンド − 1」を 4 で割った余り。15 は 4 で割り切れないため、各構成は 3 つの位置に 4 回ずつ、残る 1 つの位置に 3 回来る。3 回になるのは main が 2 番目、main-aa が 3 番目、split が 4 番目、inert が 1 番目
- 無効ラン: 終了コード非 0、`rows_ok`・`escape_ok` が真でない、反復数の不一致、版数の印の不一致、ビルドの sha256（`snippets/` の JS を含む）の不一致

**判定**（d = main − split。正なら split が速い。両側の正確な符号検定。実装は `rows-split-judge.mjs` で、採否は §63 の `rows-judge.mjs` の関数をそのまま呼ぶ）

| # | 条件 |
|---|---|
| 0 | n < 10、または A/A（`main-aa − main`）が有意かつ中央値の絶対値が閾値以上（create_op 0.014 ms、create 0.05 ms）なら「判定なし（未検証）」とし、製品は変えない |
| 1 | create_op: p < 0.05 かつ中央値 ≥ 0.014 ms |
| 2 | create（op + layout）: p < 0.05、中央値 ≥ 0.05 ms、かつ各セッションの中央値がすべて正 |
| 3 | 非退行: update・clear について、op が有意かつ 0.005 ms 以上、または total が有意かつ 0.05 ms 以上遅くならない |
| 4 | payload: `snippets/` を含む合計 gzip が leptos の 41,572 B（§59.5）未満 |
| 5 | 安全面: 65.2 の制約（HTML 入口を増やさない・fail-closed・型確認を省かない）と、JS が固定機能の関数 1 つに収まること。§63.3 に加えて、計測機の Chrome で `rows-safety.mjs` が通ること。数値より優先する |

1〜5 をすべて満たすときだけ採用と判定する。1 だけ満たして 2 を満たさない場合は不採用（op の外へ移しただけの可能性を排除できないため）。main からの payload の増分、create の layout、確保・DOM 呼び出しの件数は記録項目で、合否に使わない。

規則 4・5 の入力は `rows-session.sh` が渡す。payload は計測したビルドの合計 gzip、安全面は、ビルド直後の確認（`rows-safety.mjs` を含む）に合格したビルドだけが計測へ進むことを根拠に合格とする。制約を保つことのコードの確認は、計測の前のレビューで行う。

製品化するかは #4582 の決定事項のとおり、オーナーの判断を待つ。

**inert の扱い**: 採否に使わない。update の差の読み方だけを次のとおり先に決める。「遅い」は規則 3 と同じ基準（有意かつ op 0.005 ms 以上、または total 0.05 ms 以上）とする。

| split − main | inert − main | split − inert | 読み方 |
|---|---|---|---|
| 遅くない | 遅くない | - | 悪化なし。§63 の悪化が列挙型によるという見方と矛盾しない（証明ではない） |
| 遅い | 遅い | 遅くない | コードの追加（配置・インライン化）の影響 |
| 遅い | 遅い | 遅い | 上の影響に、一括で作った行の状態の影響が重なる |
| 遅い | 遅くない | 遅い | 一括で作った行の状態の影響 |
| 遅い | 遅くない | 遅くない | 切り分け不能 |
| 遅くない | 遅い | - | 切り分け不能 |

「一括で作った行の状態」とは、update のコードが同じでも、split の行は一括で作られるため、メモリ上の並びや JS の参照の番号の並びが main と違うことを指す。

### 65.5 計測前の確認の結果

手元の開発機（計測機ではない）で行った。

- パッチは BASE に当たり、4 構成がビルドできた。split・inert とも wasm の import に `fw_build_rows` が残る（`rows-spike.sh` がビルドのたびに両方向で確かめる）
- パッチ適用後の split・inert それぞれで、wasm-client・wasm-full の `cargo test`（1,179 件）と、ホスト・wasm32 の `cargo clippy -D warnings` が通った（`rows-spike.sh test`）。`crates/core` は `test` の対象外なので、BASE の全体を展開して split のパッチを当て、`cargo test -p fandhe-frontend-core`（274 件）が通ることを別に確かめた
- ビルド直後の確認（`rows-precheck.sh`）で、create 後の DOM の形は 3 構成で同じ、`rows_ok`・`escape_ok` は真だった
- `rows-safety.mjs` は Chrome 159 で main・split・inert とも合格した
  - 19 手順（作成・更新・追加・途中への挿入・並べ替え・値なし・全置換・消去・1,000 行・1 MiB 超・キーの重複・属性つきの雛形）で、DOM は入力から作った期待値と一致し、構成どうしで DOM・エラー・書き込み件数が同じだった。テキストだけの一覧では、同じ値の再反映で何も書かなかった
  - 日本語・絵文字・サロゲートペア・結合文字・先頭の BOM・NUL・空文字・長い文字列・XSS ペイロードは文字として入り、要素や属性は増えず、スクリプトは動かなかった。同じペイロードを HTML として入れると検知できることも確かめた
  - 複製したノードを壊す 12 通り（Text をコメント・要素に替える、消す、根を Text に替えるなど）では、どの構成も一覧が空になり、次の更新で復旧した。一括だけの個数の不一致 2 通りも同じだった
  - JS 関数を壊れた引数で直接呼ぶ 9 通りは、すべて固定文言の例外になった。値を書かない束縛の印を渡すと、その Text は雛形のままだった
  - inert で一括の関数が呼ばれた回数は 0 回だった
- 確認の道具が不具合を見つけられることは、JS に 2 種類の誤り（空白の削除、型確認の削除）を入れて不合格になることで確かめた

合計 gzip（B）:

| 構成 | wasm | glue | bootstrap | snippet | 合計 | main との差 |
|---|---|---|---|---|---|---|
| main | 32,234 | 3,420 | 204 | - | 35,858 | - |
| split | 35,025 | 3,663 | 204 | 527 | 39,419 | +3,561 |
| inert | 35,044 | 3,663 | 204 | 527 | 39,438 | +3,580 |

split は規則 4 の上限 41,572 B より小さい。値は一時ディレクトリのパスによって数十 B 変わり、§63 の BASE の main も手元では 35,922 B で、計測機の 35,860 B と一致しなかった。判定には計測機でビルドした値を使う。

### 65.6 結果と採否

未計測。計測の後にここへ書く。

### 65.7 限界

- 一括の対象はテキスト束縛だけの雛形に限る。属性・URL の束縛を含む雛形は今の経路のままで、効果は無い
- 65.3 のとおり、update で通る 2 つの関数の命令列は main と完全には一致しない
- bench のアプリでは一覧の更新が 1 か所だけで、`#[inline(always)]` の効果はこの条件で確かめた。配布用の wasm（配線やハイドレーションを含む）で同じになるかは未検証
- 採用する場合は `crates/core` にも `#[inline(always)]` が要り、core の版上げを伴う
- 一括の経路の型の確認は JS の中だけで行い、Rust は個数だけを確かめる（§63 と同じ作り）
- `rows-safety.mjs` は専用のアプリで確かめる。計測に使う wasm そのものではないが、パッチ・lock・ビルド手順は同じ
- `wasm-pack test`（ブラウザのテスト）は実行していない
- 文字列に Latin-1 以外の文字を含む場合の速度とメモリは測らない（§63.7 と同じ）
- パッチは固定 BASE にだけ当たる

### 65.8 再現手順

前提は `bench/create-batch/README.md` を参照する。`build`・`counters`・`safety` は `bench/csr/fandhe/Cargo.lock` と同じ版の wasm-bindgen、`test` はルートの `Cargo.lock` と同じ版の wasm-bindgen が要る。

```bash
(cd bench/csr && npm ci --ignore-scripts)
export ROWS_SET=split
bash bench/create-batch/rows-spike.sh check
bash bench/create-batch/rows-spike.sh test
bash bench/create-batch/rows-session.sh <出力ディレクトリ>   # 共有計測機。ビルド・事前確認・安全面の確認・3 セッション・判定まで行う
bash bench/create-batch/rows-spike.sh counters               # 計測と重ねない
node bench/create-batch/rows-sizes.mjs bench/.tmp/create-rows-split --configs main,split,inert
node bench/create-batch/rows-wasm-diff.mjs bench/.tmp/create-rows-split-raw/main.wasm bench/.tmp/create-rows-split-raw/split.wasm
```

安全面の確認だけを行う場合は次のとおり。

```bash
ROWS_SET=split bash bench/create-batch/rows-spike.sh safety
BENCH_CHROMIUM=<Chrome の実行ファイル> node bench/create-batch/rows-safety.mjs bench/.tmp/create-rows-split-safety
```
