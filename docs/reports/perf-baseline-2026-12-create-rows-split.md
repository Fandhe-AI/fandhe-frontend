# 性能の再ベースライン（2026-12）: create の行の一括生成を、既存行の経路を変えない形で作り直して測る（§65）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§65 を収める。

## 65. create の行の一括生成を、既存行の経路を変えない形で作り直して測る（#4582）

**状態: 計測済み（2026-12-20、3 セッション・n=15）。判定は adopt（採用）。計測の後、オーナーが製品化を承認した（#4582 の決定事項）。製品への組み込みは別の PR で行い、この報告では製品コード（`crates/`・`templates/`・`examples/`）を変えていない。** 結果は 65.6、確認していない範囲は 65.7。

### 65.1 目的と背景

- §63 の試作は create を 0.446 ms 縮めたが、update_op が 0.011 ms 遅くなり不採用になった（規則 3）。既存行の書き込みも `RowValues`（列挙型）を通していたことが有力な原因だが、切り分けていない（§63.5）
- 既存行の経路を今の main のまま残し、連続する新規行だけを一括で作る形へ作り直し、同じ規則で採否を決める
- update がまだ遅い場合に備え、一括のコードが wasm に入るだけで実行されない構成（inert）を同時に測り、原因を分ける
- 参考値として、create の layout（`layout_ms`）だけの差も出す。§64 で、create の後の layout の差が layout と GC に帰属したため、行の一括生成が op の外も減らすかを見る。**この値は採用・不採用に使わない**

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
- `update_batched` と `RowRecord` は `wasm-full` だけが使うため、`#[doc(hidden)]` にする
- 一括の対象は §63 と同じで、束縛がすべて `Text`・置き場なしの雛形の、2 件以上続く新規行だけ。`record` が集めた値を 1 本の文字列と終端の列にし、固定機能の JS 関数 1 つを呼ぶ。1 回に渡す文字列は約 1 MiB までで、超えたら行の区切りで分ける
- 記録した文字列をそのまま行の前回値に使う（§63 は JS の後で書き直していた）。記録と変換は DOM に依存しない `row_record.rs` に分け、ネイティブの単体テストを付けた

**安全面**（§63.2 の制約を保つ）

- 値は `Binding::checked` を通った `BoundValue` からだけ記録する。Text 以外の束縛は記録の段階で `Err`。記録の中身は非公開で、crate 内の他のモジュールからも直接は書けない
- JS の書き込みは `nodeValue` だけで、HTML の入口・`setAttribute`・`eval` は使わない
- JS は 1 行ごとに、走査手順をちょうど使い切ったことを確かめる。過不足があれば例外にする
- 値の終端がサロゲートペアの途中を指すことは、JS では確かめない。値ごとに文字を読む費用がかかるためである。終端は Rust が文字列全体の長さを足して作るので途中を指すことはなく、単体テストで往復を確かめている。仮に途中を指しても、分かれた文字がテキストとして入るだけである
- 契約テスト（`template_runtime_boundary.rs`）は、既存の公開面の行リストに crate 内の関数 3 行（`batch_plan`・`proto`・`batch_instances`）を足した。どれも実行時の文字列を受けない。新しく公開する型は `RowRecord` だけ
- 同じテスト（`template_runtime_boundary.rs`）が固定している範囲は次のとおり
  - JS 本体: `inline_js` の中身を、前後の空白と空行を除いた全行で完全一致（`row_batch_js_is_exactly_the_reviewed_body`）
  - 公開面: `row_batch.rs`・`row_record.rs` の `pub`・`pub(`・`impl` で始まる宣言（複数行は署名全体）と、`lib.rs` の `pub use`・`pub mod`・`pub extern` の一覧
  - 書き込み先: `row_batch.rs`・`row_record.rs` のうち、`.set_`・`Reflect::`・`_ns(`・`js_sys`・`html`・`attribute`・`contextual_fragment`・`fw_build_rows(`・`.push_str(`・`append_prev(` のどれかを含む行の一覧。書き込みの全部を数えるものではない
  - 入口の数: wasm-client の `src` 全体で `inline_js` と `extern "C"` がそれぞれ `row_batch.rs` に 1 回だけであること、`module = `・`raw_module`・`js_namespace`・`js_sys` が無いこと
  - **固定していないもの**: `row_batch.rs` の Rust 側の `extern "C"` ブロック。`#[wasm_bindgen(catch)]` と `fw_build_rows` の引数・戻り値の型は照合しておらず、固定されているのは宣言の先頭行 `fn fw_build_rows(` だけである。`js_name` などで既存の JS 関数を指す宣言をブロックへ足しても、上の単語の絞り込みに当たらない可能性がある（テストの条件からの読みで、試していない）。ブロック全体の完全一致での固定は**製品化の条件**とする
- 一括経路の XSS と型違いのブラウザテスト（`owned_dom_row_batch_browser.rs`）を足した
- 根が `Element` か・束縛点が Text か・長さ・個数の確認、キー検証、失敗時に一覧を空へ戻す動作は変えない

**パッチが `crates/core` に触れる理由**: `Binding::checked` と `find_slot_at` に `#[inline(always)]` を付けた。main では呼び出し元が 1 か所なので `write` に展開されているが、`record` が 2 か所目の呼び出し元になると関数呼び出しに変わり、既存行の書き込みのコードが変わるためである。検証の中身は変えていない。

### 65.3 update の経路が main と同じと言える範囲（計測前の確認）

`rows-wasm-diff.mjs` で関数ごとに比べた。比べたのは配布物そのものではなく、同じ元の wasm に `wasm-bindgen` と `wasm-opt -Os` を関数名を残して当てたものである。最初の表の値は計測の前に手元でビルドした wasm の値で、計測したビルドの値ではなかった。計測の後に、計測したビルドの関数名つきの wasm（`rows-session.sh` が残した 3 構成）で取り直した値は、この節の末尾に書く。

| 比べたもの | 結果 |
|---|---|
| main と split | 同じ関数 184、違う関数 21。前回値の `set_prev`・`find_slot`、行の破棄などは一致 |
| `write`（束縛 1 つの書き込み） | **完全には一致しない**（847 → 837 命令）。呼び出し先と回数は同じで、違いは命令の並びとローカル変数の割り当て |
| `apply_with`（一覧の更新） | **完全には一致しない**（4,306 → 4,330 命令）。新規行の受け渡しが増えた。呼び出しの差は、更新 1 回につき 1 度の配列の破棄が別関数になったことだけ |
| split と inert | 違う関数は新規行の挿入（`insert_new_run`、2,801 → 2,812 命令）だけ |

`rows-spike.sh counters` の update の件数は main・split・inert で同じだった（確保 4 回・468,000 バイト、DOM の書き込み 100 回）。1 行の実体の大きさも変わっていない。

したがって、update で通るソースの経路は main と同じだが、生成されたコードは 2 つの関数で並びが違う。この違いが時間に出るかは計測で確かめる。

**計測したビルドでの取り直し（計測の後）**: 計測したビルドの関数名つきの wasm 3 構成を `rows-wasm-diff.mjs` で比べ直し、手元のビルドの値と一致した。
- main と split: 同じ関数 184、違う関数 21。`write` は 847 → 837 命令、`apply_with` は 4,306 → 4,330 命令
- `insert_new_run`: split 2,801、inert 2,812 命令。split と inert の違いはこの関数だけ（同じ関数 211、違う関数 1）

update の 2 つの関数が main と完全には一致しないという結論は変わらない。出力は資産に含めない。計測したビルドの .wasm も置かないため、リポジトリからは再実行できない（65.8 の手順は新しいビルドを作る）。計測の後の確認で、規則 1〜5 の入力ではない。

### 65.4 判定規則（計測値を見る前に固定する）

この節の規則は最初の計測の開始より前のコミットで固定し、計測後に変えない。§63.3 と同じ規則で、対象を split に読み替える。

**計測の単位**

- 1 ランは `node bench/stage-timing/run.mjs --profile create --mode plain --reps 300`。`create` は反復ごとの `op_ms + layout_ms` の平均、`create_op` は `op_ms` の平均。update・clear も同じランから採る
- 1 ラウンドは 4 構成を 1 回ずつ、1 セッションは 5 ラウンド。最大 5 回の試行から有効な 3 セッション（n=15）を採り、間隔は 21 分以上、静かさは `bench/quiet/`、待ちの上限は 4 時間
- 回転は「採れたセッション数 × 5 + ラウンド − 1」を 4 で割った余り。15 は 4 で割り切れないため、各構成は 3 つの位置に 4 回ずつ、残る 1 つの位置に 3 回来る。3 回になるのは main が 2 番目、main-aa が 3 番目、split が 4 番目、inert が 1 番目
- 有効なセッションが 2 つなら n=10 で判定し（§61 と同じ）、2 つ未満なら「判定なし（未検証）」とする。n=10 では、各構成が各位置に来る回数は 2 回か 3 回になる
- 4 構成は 1 回の起動で同じパスで順にビルドし、そのビルドだけを測る。ビルドの sha256 が途中で合わなくなったら、残りの試行をせずに終わる（終了コード 7）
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

**参考値の扱い**: 次の 2 つは参考表に出すだけで、採否にも inert の読み方にも使わない。

- update・clear・create の A/A（main-aa − main）。規則 0 の A/A は create_op と create だけを見る
- create の `layout_ms` の反復平均の対の差（main − split、main − inert、inert − split）。中央値・範囲・正負・両側の正確な符号検定の p を出す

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
- パッチ適用後の split・inert それぞれで、wasm-client・wasm-full の `cargo test`（1,181 件）と、ホスト・wasm32 の `cargo clippy -D warnings` が通った（`rows-spike.sh test`）。`crates/core` は `test` の対象外なので、BASE の全体を展開して split のパッチを当て、`cargo test -p fandhe-frontend-core`（274 件）が通ることを別に確かめた
- ビルド直後の確認（`rows-precheck.sh`）で、create 後の DOM の形は 3 構成で同じ、`rows_ok`・`escape_ok` は真だった
- `rows-safety.mjs` は Chrome 159 で main・split・inert とも合格した
  - 19 手順（作成・更新・追加・途中への挿入・並べ替え・値なし・全置換・消去・1,000 行・1 MiB 超・キーの重複・属性つきの雛形）で、DOM は入力から作った期待値と一致し、構成どうしで DOM・エラー・書き込み件数が同じだった。テキストだけの一覧では、同じ値の再反映で何も書かなかった
  - 日本語・絵文字・サロゲートペア・結合文字・U+FEFF（BOM）で始まる値・NUL・空文字・長い文字列・XSS ペイロードは文字として入り、要素や属性は増えず、スクリプトは動かなかった。同じペイロードを HTML として入れると検知できることも確かめた。ここで確かめた BOM は**値**の先頭で、連結した 1 本の文字列（chunk）全体が U+FEFF で始まる場合を狙った手順は無い（65.6 の安全面と 65.7）
  - 複製したノードを壊す 12 通り（Text をコメント・要素に替える、消す、根を Text に替えるなど）では、どの構成も一覧が空になり、次の更新で復旧した。一括だけの個数の不一致 2 通りも同じだった
  - JS 関数を壊れた引数で直接呼ぶ 11 通り（走査手順の不足・余りを含む）は、すべて固定文言の例外になった。値を書かない束縛の印を渡すと、その Text は雛形のままだった
  - inert で一括の関数が呼ばれた回数は 0 回だった
- 契約テストに、JS の本体への `new Function`・`setTimeout(text)`・`location = text`・空白なしの代入・`Object.assign`・`DOMParser`、2 個目の `inline_js`（同じファイルと別のファイル）、記録の中身の公開、文字列を受ける公開関数、`lib.rs` の再公開の 11 通りの変更を一時的に入れ、どれも落ちることを確かめた
- ブラウザテスト（`wasm_bindgen_test`）は、`wasm-bindgen-test-runner` を `NO_HEADLESS=1` で起動し、手元の Chrome で開いて実行した。足した `owned_dom_row_batch_browser.rs`（2 件）と、関係する既存の 9 ファイル（156 件）が通った。それ以外のブラウザテストは実行していない
- 確認の道具が不具合を見つけられることは、JS に 2 種類の誤り（空白の削除、型確認の削除）を入れて不合格になることで確かめた

合計 gzip（B）:

| 構成 | wasm | glue | bootstrap | snippet | 合計 | main との差 |
|---|---|---|---|---|---|---|
| main | 32,234 | 3,420 | 204 | - | 35,858 | - |
| split | 35,060 | 3,663 | 204 | 539 | 39,466 | +3,608 |
| inert | 35,086 | 3,663 | 204 | 539 | 39,492 | +3,634 |

split は規則 4 の上限 41,572 B より小さい。値は一時ディレクトリのパスによって数十 B 変わり、§63 の BASE の main も手元では 35,922 B で、計測機の 35,860 B と一致しなかった。判定には計測機でビルドした値を使う。

### 65.6 結果と採否

#### 計測の概要

計測は 2026-12-20、計測コミット `5ad5ed36c`、`rows-session.sh` の 1 回の起動で行った。生データは [`assets/create-rows-split-4582/`](assets/create-rows-split-4582/)。`judge.md` は `rows-session.sh` の自動出力で、資産から `rows-split-judge.mjs` をかけ直しても同じになる。

- 環境: Apple M4、macOS 27.0.1、Chrome 155.0.8059.80、rustc 1.100.0、node 24.21.0、wasm-bindgen 0.2.127、wasm-opt 116。出力に記録があるのは Chrome（各ランの `notes`）と wasm-bindgen（ビルドの出力）で、他は計測時の環境の控えによる
- 静かさ: ビルド前と各セッション前に `bench/quiet/` の確認を通した（`quiet.log` の実時間は、ビルド前とセッション 1 前が約 7 分、セッション 2・3 前が約 6 分。`QUIET_OK` の `waited=` は待ちの上限に数える累計の見積りで、最後は 1,580 秒）。各ランの直前の確認では busy が 43 回（セッション別 14・15・14）あり、約 15 秒後に確かめ直した。60 ランのどれも、直前の判定は quiet（`quiet.log`）
- セッション（`events.log`）: 1 つ目 09:11:19〜09:20:42、2 つ目 09:47:54〜09:57:33、3 つ目 10:24:44〜10:34:07。間隔は約 27 分（規則の 21 分以上）。試行 3 回がすべて有効だった
- 無効ラン 0: 60 ラン（3 セッション × 5 ラウンド × 4 構成）すべてが終了コード 0 で、有効なランの一覧（`valid.list`。絶対パスを含むため資産には置かない）も 60 件。ビルドの sha256 はセッションの前後で一致（`SHA_OK`）
- ビルド直後の確認: create 後の DOM の形は 3 構成で同じ（`precheck/shape-diff.txt`）。計測機の Chrome 155.0.8059.80 の `rows-safety.mjs` が main・split・inert とも合格した（19 手順・14 の故障・壊れた引数 11 通り）。出力は絶対パスを含む事前確認のログにだけあり、資産には置かない

#### 判定（規則 1〜5。`judge.md`）

| 比較（差 d = main − split、正なら split が速い） | 中央値 [範囲] ms | 正/負 | p | 規則 |
|---|---|---|---|---|
| create_op | 0.416 [0.394, 0.438] | 15/0 | 0.0001 | 1: 合格（≥ 0.014） |
| create（op + layout） | 0.438 [0.422, 0.501] | 15/0 | 0.0001 | 2: 合格（≥ 0.05。セッション中央値 0.453・0.427・0.438 はすべて正） |
| A/A create_op（main-aa − main） | -0.010 [-0.025, 0.007] | 3/12 | 0.0352 | 規則 0 に当たらない（閾値 0.014 未満） |
| A/A create（main-aa − main） | -0.024 [-0.047, 0.014] | 3/12 | 0.0352 | 同上（閾値 0.05 未満） |

| 非退行（split − main、正なら split が遅い） | op 中央値 [範囲] ms | op p | total 中央値 [範囲] ms | total p | 規則 3 |
|---|---|---|---|---|---|
| update | -0.001 [-0.003, 0.001] | 0.3018 | 0.002 [-0.054, 0.029] | 1.0000 | 合格 |
| clear | -0.006 [-0.013, 0.012] | 0.1185 | -0.007 [-0.014, 0.010] | 0.1185 | 合格（悪化なし） |

- ランの中央値（ms。資産の jsonl の反復平均の 15 ランの中央値）: create_op は main 1.331・split 0.916、create は main 6.847・split 6.407、update_op は main 0.113・split 0.112
- 規則 4（payload）: 合計 gzip は split 39,466 B で、leptos の 41,572 B（§59.5）未満。main は 35,860 B なので増分は +3,606 B（wasm +2,825、glue +242、`snippets/…/inline0.js` +539）。Brotli は main 30,454 B、split 33,596 B。ファイル別は `sizes.md`。65.5 の表の値は手元のビルドのもので、判定に使っていない
- 規則 5（安全面）: 計測機の Chrome での `rows-safety.mjs` の合格（上記）と 65.2 の制約が根拠。契約テストの範囲は 65.2 のとおりで、Rust 側の `extern "C"` ブロックは固定していない（製品化の条件）
- 判定: **adopt**（規則 0 に当たらず、1〜5 をすべて満たす）

**BOM の確認範囲**: `batch:` の手順（`safety/cases.mjs`）・単体テスト・ブラウザテストに、chunk 全体が U+FEFF で始まるものは無い。唯一の例外は故障の復旧（`safety/page.mjs` の `__fault`）で、`appended` の 2 つ目（`shift` 5、先頭の値が `VALUES[5]` = `"\uFEFFBOM"`）を空の一覧へ流し直す場面である。`rows-safety.mjs` が確かめるのは復旧後の DOM が期待値と一致することだけで、この復旧が一括の経路を通り chunk が U+FEFF で始まることは、コードを読んだ上での推定である（`__fault` は復旧時に一括の行数を確かめない）。専用の手順ではない。glue は `TextDecoder` を `ignoreBOM: true` で作る（wasm-bindgen 0.2.127 のソースを読んだ限り。実行して確かめていない）。

#### 参考値（採否に使わない）

- create の layout（`layout_ms`）: main − split の中央値 0.027 ms [-0.001, 0.078]、正 14・負 1、p=0.0010。split は layout も短い向きで、op の差（0.416 ms）の約 6%。main − inert は 0.025 ms [-0.069, 0.054]（p=0.3018）、inert − split は 0.012 ms [-0.024, 0.097]（p=0.3018）で、どちらも有意でない。有意なのは main − split だけで差も小さく、layout の短縮が一括の実行によるとは言い切れない
- inert − main（create）は op 0.006 ms（p=0.3018）、total -0.005 ms（p=0.6072）。コードが入っただけでは create は変わらず、速くなるのは split だけ
- A/A（main-aa − main）は create_op・create とも有意（p=0.0352、15 対中 12 対が負（main-aa が速い向き））だが、中央値の絶対値（0.010 ms・0.024 ms）が閾値（0.014 ms・0.05 ms）未満なので規則 0 に当たらない。原因が回転の位置の偏り（15 は 4 で割り切れず、位置が 1 つ余る）かどうかは切り分けていない。同じ大きさの偏りが main − split に入っていたとしても、判定の差（0.416・0.438 ms）の約 2%・5% で、規則 1・2 の判定は変わらない
- update の inert − main は op -0.001 ms で p=0.0352（有意だが差は 0.001 ms、速い向き）。clear の split − inert は -0.007 ms で p=0.0010（split が速い向き）。基準は遅い側だけなので、どちらも悪化ではない。update・clear の A/A は有意でない

**inert の読み方**（65.4 の表、先に決めた読み方のまま）: split − main も inert − main も update は「遅くない」。表の「遅くない／遅くない」の行に当たり、悪化なし。§63 の悪化が列挙型によるという見方と矛盾しない（証明ではない）。

#### 採否

**判定は採用（adopt）。製品化はオーナーが 2026-12-20 に承認した**（配布物に JS が 1 つ増えること、WASM-2・WASM-3 の読み方、ADR の変更を含む。#4582 の決定事項）。

- §63 は create を 0.446 ms 縮めたが update_op が 0.011 ms 遅く不採用だった。既存行の経路を main のまま残し、連続する新規行だけを一括にした今回は、create_op を 0.416 ms、create を 0.438 ms 縮め、update・clear に悪化は無かった（update_op -0.001 ms）。§63 の悪化が列挙型によるという見方と矛盾しないが、原因の証明ではない
- 採用する場合に要る作業は 65.7 と §63.6（WASM-2 の読み方、`snippets/` の別ファイル化の影響、`bundle_size.rs`・`dist-server/build.rs` など）にある

### 65.7 限界

- 一括の対象はテキスト束縛だけの雛形に限る。属性・URL の束縛を含む雛形は今の経路のままで、効果は無い
- 65.3 のとおり、update で通る 2 つの関数の命令列は main と完全には一致しない
- 生成コードはビルド先のパスでも変わる（手元では、同じパッチでもパスが違うと split・inert の wasm の sha256 が変わった）。65.3 の最初の表の命令数は手元のビルドの値だが、計測したビルドの関数名つきの wasm で取り直した値は一致した（65.3 の末尾）。別のパスでビルドし直した配布物で同じになるかは確かめていない
- **chunk 全体が U+FEFF で始まる場合は、専用の手順で確かめていない（未検証）**。値の先頭の BOM は確かめた（65.5）。chunk の先頭が BOM になるのは故障の復旧の確認の中だけ（65.6）。製品化の前に、先頭の値が BOM の新規行を一括で作る手順を足す
- 契約テストは `row_batch.rs` の Rust 側の `extern "C"` ブロックを固定していない（65.2）。完全一致での固定は製品化の条件
- A/A は create で有意（p=0.0352）。閾値未満で規則 0 に当たらないが、原因は切り分けていない（65.6）
- 製品化すると配布物に JS が 1 つ増える（`snippets/…/inline0.js`、gzip 539 B）。WASM-2・WASM-3 の読み方と ADR の変更は承認済みで、製品化の PR で記録する（§63.6）
- 判定は 1 回のビルドに対する結論で、ビルドし直したときに同じ差になるかは測らない
- bench のアプリでは一覧の更新が 1 か所だけで、`#[inline(always)]` の効果はこの条件で確かめた。配布用の wasm（配線やハイドレーションを含む）で同じになるかは未検証
- 採用する場合は `crates/core` にも `#[inline(always)]` が要り、core の版上げを伴う
- 一括の経路の型の確認は JS の中だけで行い、Rust は個数だけを確かめる（§63 と同じ作り）
- `rows-safety.mjs` は専用のアプリで確かめる。計測に使う wasm そのものではないが、パッチ・lock・ビルド手順は同じ
- ブラウザのテストは手元で一部だけを実行した（65.5）。`wasm-pack test` による全件の実行はしていない
- 文字列に Latin-1 以外の文字を含む場合の速度とメモリは測らない（§63.7 と同じ）
- パッチは固定 BASE にだけ当たる

### 65.8 再現手順

前提は `bench/create-batch/README.md` を参照する。`build`・`counters`・`safety` は `bench/csr/fandhe/Cargo.lock` と同じ版の wasm-bindgen、`test` はルートの `Cargo.lock` と同じ版の wasm-bindgen が要る。`rows-session.sh` の終了コードはスクリプトの冒頭を参照する。

```bash
(cd bench/csr && npm ci --ignore-scripts)
export ROWS_SET=split
bash bench/create-batch/rows-spike.sh check
bash bench/create-batch/rows-spike.sh test
bash bench/create-batch/rows-session.sh <出力ディレクトリ>   # 共有計測機。ビルド・事前確認・安全面の確認・3 セッション・判定まで行う
bash bench/create-batch/rows-spike.sh counters               # 計測と重ねない
node bench/create-batch/rows-sizes.mjs bench/.tmp/create-rows-split --configs main,split,inert
node bench/create-batch/rows-wasm-diff.mjs <出力ディレクトリ>/raw-wasm/main.wasm <出力ディレクトリ>/raw-wasm/split.wasm
```

資産から判定を再現する場合は次のとおり（`judge.md` と同じ出力になる）。

```bash
A=docs/reports/assets/create-rows-split-4582
node bench/create-batch/rows-split-judge.mjs --main $A/main.jsonl --main-aa $A/main-aa.jsonl --split $A/split.jsonl --inert $A/inert.jsonl --payload 39466:41572 --safety ok
```

安全面の確認だけを行う場合は次のとおり。

```bash
ROWS_SET=split bash bench/create-batch/rows-spike.sh safety
BENCH_CHROMIUM=<Chrome の実行ファイル> node bench/create-batch/rows-safety.mjs bench/.tmp/create-rows-split-safety
```
