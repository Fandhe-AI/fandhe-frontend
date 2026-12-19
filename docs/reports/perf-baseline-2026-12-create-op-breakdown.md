# 性能の再ベースライン（2026-12）: create_op の内訳（§50）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§50 を収める。他の節の所在は同ファイルの索引で引く。新しいファイルにした理由は、既存の置き場（§48・§49 の `perf-baseline-2026-12-clear-op-breakdown.md`、`perf-baseline-2026-12-create-update-headroom.md`、索引）がどれも 30 KB の予算に収まらず、主題（create）も clear とは別だからである。

## 50. CSR の create_op の fandhe と vanilla の差の内訳（#4530）

§44（Mac mini、p50）は CSR の create を fandhe 7.0 ms・vanilla 5.9 ms（差 1.1 ms）とし、そのうち create_op が 1.4 ms と 0.6 ms（差 0.8 ms）、残る約 0.3 ms は op の外（layout）にあるとした。後者は 0.1 ms 刻みに量子化された p50 どうしの差で、確かめていない。§42 は fandhe 単体の create を工程別に測ったが、BASE `56fd52123` が古く、その後 `wasm-client`・`wasm-full` は #4542 を含めて大きく変わった。本節は、現在の main で create_op を段ごとに分ける道具・判定規則・決定的なデータを揃え、削減候補を #4533 が選べる形に整理する。製品コード（`crates/*`）・配布物・計測基準アプリは変えない。§1〜§49 の数値は書き換えない。

### 50.0 実施状況（先に結論）

- **時間の計測は未実施（未検証）**。共有計測機（Mac mini）で 3 セッションを回す手順は 1 セッションだけで数時間かかり、この作業の実行枠では完了できない。手元機の数値は負荷が高く、規則（§50.1）どおりの静かさを満たせないため、時間の結論には使わない。このため、受け入れ条件 1 の「create_op の段ごとの時間」と「op の外の差の原因」のうち時間に依る部分、条件 2 の「見込める時間」は未達で、再実行（§50.9）に委ねる
- **道具は完成し、全構成が BASE にパッチを当ててビルドでき、手元の短い試行（5〜100 反復）で全構成が動いた**。fandhe-timed の full で `unclassified` は 0 件、マークの恒等式は 1% 以内、`rows_ok`・`escape_ok` は真だった。数値は採用しない
- **決定的な事実（§50.4）**:
  - create 1 回の DOM 呼び出しは fandhe が 10,002 回・vanilla が 8,003 回。1 行あたり fandhe は `cloneNode` 1・`firstChild` 3・`nextSibling` 1・`nodeType` 2・`nodeValue` 書き込み 2・`appendChild` 1 の 10 回、vanilla は `createElement` 3・`textContent` 書き込み 2・`appendChild` 3 の 8 回
  - fandhe は create 1 回で確保 8,007・再確保 2,008（行あたり確保 8・再確保 2）・約 735 KB
  - 行の DOM の形（種別ごとの数・コメント無し・属性無し・td ごとのテキスト 1 個）は fandhe と vanilla で同じ。違うのは表の外枠だけ（§50.6）
- 削減候補は、仕事の量（回数）から安全機構への影響を先に判定し、時間は「未検証」と書く（§50.7）

### 50.1 判定規則（計測値を見る前に固定する）

- **構成と区間**: 1 ラウンドは 11 ラン（plain 8・marks 2・full 1）。plain は fandhe-base・vanilla-base・vanilla-clone・fandhe の増幅 5（clonex8・resolvex8・writex8・callx8・allocx8）、marks は fandhe-timed・vanilla-timed、full は fandhe-timed。構成の順はラウンド k で k−1 回転させる。各ランは `--reps 100`・1 ラン 1 プロセス。fandhe の区間は 12（`entry` `lookup` `action` `apply_pre` `keys` `validate` `reconcile_pre` `rows_build` `insert` `post` `tail` `exit`）、vanilla は 7（`entry` `gen` `query` `build` `text_content` `append` `exit`）。行ループの内側にはマークを置かない
- **セッションと静かさ**: 静かさを確かめた後の 5 ラウンドを 1 セッション（55 ラン）とし、3 セッションを採る。セッション間は 20 分以上空け、試行は最大 5 回。2 セッションしか採れなければ n=10 で判定し、2 未満なら時間の結論を書かず「未完・未検証」とする。静かさ = 1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 3 回続くこと。ラン直前は最大 120 秒待ち、セッション前は 30 秒おきに 10 回確認する。待ちの上限は 4 時間で、超えても手元機へ切り替えず「未検証」とする
- **無効ラン**（同じラウンドで 1 回だけやり直し、2 回続いたらそのセッションを中止）: 終了コードが 0 でない／`rows_ok`・`escape_ok` が偽／反復数が 100 でない／版数の印が構成と合わない／marks の区間合計が op 平均から 1% を超えてずれる／full の create に `unclassified` の呼び出しがある／wasm または bundle の sha256 が最初のビルドと違う（セッションを中止）
- **(G) 差の再現**: create_op_ms と create の layout_ms それぞれで、`fandhe-base − vanilla-base` に両側の正確な符号検定をかける（p < 0.05。n=15 は正 12 以上、n=10 は正 9 以上）。op は有意でないか中央値が 0.100 ms 未満なら「再現しない」とし、帰属の結論を書かない。layout は有意でないか中央値が 0.050 ms 未満なら「op の外の差は再現しない（§44 の 0.3 ms は p50 の量子化による）」と書く
- **(S) 段の帰属**: marks と full から fandhe の段（状態の生成・行の実体化・挿入・固定費）と vanilla の段（gen・build・append・固定費）を対応表で突き合わせる。マーク構成どうしの op 差との残差が 0.040 ms 以下（op 差 0.8 ms の 5%）なら「説明済み」、超えたら「未検証の残差」として大きさを書く
- **(V) 組み立て方と境界の分離**: `vanilla-clone − vanilla-base`（複製と走査の費用）と `fandhe-base − vanilla-clone`（wasm の境界・Rust の管理・フレームワーク）の両方を符号検定にかける。layout も同じ対で見る
- **(L) op の外**: dom-shape の比較（決定的）・layout_ms の対の差・layout-probe の RecalcStyle / Layout の回数と時間の差（補助）を並べ、結論を次のいずれかにする。形が違いかつ vanilla-shape の layout 差が有意なら「形の差に帰属」、形が同じで vanilla-clone との layout 差が有意なら「組み立て方に帰属」、それ以外は「原因は未検証」とし仮説（挿入の仕方・style の無効化・GC の時機など）を書く
- **(C) 候補の見込み**: 増幅の傾き `(x8 − base) / 7` が 1 op あたりの当該段の費用。中央値が create_op の 1%（0.014 ms）以上で範囲の下端が 0 より大きければ「見込みあり（上限の目安）」、それ以外は「見込みなし（数値を記録）」。マークだけで見積もる候補は「上限のみ（未検証）」
- **安全面（数値より優先）**: 既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証（`is_attr_write_rejected`）・`checked`・型確認（`typed`）・前回値の保持・キー検証・fail-closed のどれかを弱める案は「不採用」。仕事を窓の外へ移すだけの案は削減に数えない。アプリ側（bench の状態生成）は「対象外」

### 50.2 計測条件

- BASE は `4cf722c34eec3b346b4f892b6a39b1c9de7da2b8`（main の `4cf722c34`。wasm-client 0.13.1・wasm-full 0.60.2）。再実行の直前に `git diff <BASE> origin/main --stat -- crates/wasm-client/src crates/wasm-full/src crates/core/src bench/csr` を確かめ、差があれば BASE を上げてパッチを当て直すか、差の中身を本節へ書く
- wasm-bindgen-cli は `bench/csr/fandhe` の Cargo.lock に合わせて 0.2.127、wasm-opt は pin の 116 を使う。再実行では `BENCH_SKIP_WASM_OPT` を使わない。wasm・bundle の sha256 は `build-sha.txt` に残し、各試行の前後で照合する
- 既存の `bench/owned-stage-timing/`（BASE `56fd52123`）は #4495・#4502 の再現用として残し、変えない。必要な増幅は新しい `bench/create-stage-timing/` へ移植した
- 決定的なデータの採取環境は `assets/create-op-breakdown-4530/env.txt`

### 50.3 計測の道具

`bench/create-stage-timing/`（README に手順）。`spike.sh` が BASE を一時ディレクトリへ展開して構成ごとにパッチを当て、同じパスでビルドする。`bench/stage-timing/run.mjs` の `PROFILES` に `create`・`vanilla-create` を足した（既存プロファイルの挙動は不変）。`session.sh` が §50.1 の静かさの確認・ビルド・セッション・無効ランの判定・集計までを回す。

| 構成 | 内容 | 測るもの |
|---|---|---|
| fandhe-timed / vanilla-timed | 区間マーク（fandhe 11 個。行ループの外だけ） | 段ごとの時間。full で import 分類（clone / resolve / write / insert）の時間と回数 |
| fandhe-clonex8 | 1 行あたり `cloneNode` を 7 回余分に行い捨てる | 複製の費用 |
| fandhe-resolvex8 | 1 行あたり `resolve_all`（走査 + 型確認）を 7 回余分に行う | 束縛点の解決の費用 |
| fandhe-writex8 | 束縛ごとに切り離した使い捨ての Text へ `set_node_value` を 7 回余分に行う（2 値を交互。文字列の受け渡し込み） | 書き込みと文字列の受け渡しの費用 |
| fandhe-callx8 | 束縛ごとに引数なしの no-op import と `&str` を渡す no-op import を 7 回ずつ余分に呼ぶ | 境界の固定費と文字列の受け渡し |
| fandhe-allocx8 | 行ごとに Slot の Vec・prev_buf 相当の確保と解放を 7 回余分に行う | 確保の上限の目安（再確保は含まない） |
| vanilla-clone | `<tr>` 雛形の `cloneNode` + `firstChild`/`nextSibling` の走査 + `nodeType` 確認 + `nodeValue` 書き込みを JS で行う（`innerHTML` 不使用） | 組み立て方（複製と走査）の費用、layout が組み立て方に依るか |

増幅パッチは安全判定とライブ DOM の最終状態を変えず、エスケープ・検証・型確認を外さない。未実装は `bookkeep-x8`（`find_slot_at`・`needs_write`・前回値の更新・`checked` の 7 回余分）と、形の差が見つかったとき用の `vanilla-shape`（§50.6）。前者は行ごとの管理の候補を「上限のみ（未検証）」にとどめる理由である。

### 50.4 決定的なカウンタと DOM の形（BASE `4cf722c34`）

`BENCH_ALLOC_COUNTER=1 BENCH_SKIP_WASM_OPT=1` の fandhe と vanilla を `bench/csr/run_counters.mjs` で採った（生データは `assets/create-op-breakdown-4530/counters-*.json`、5 反復すべて同値）。

| create 1 回 | fandhe | vanilla |
|---|---|---|
| DOM 呼び出しの合計 | 10,002 | 8,003 |
| `cloneNode` / `createElement` | 1,000 | 3,000 |
| `firstChild` 取得 | 3,000 | – |
| `nextSibling` 取得 | 1,000 | – |
| `nodeType` 取得 | 2,000 | – |
| `nodeValue` 書き込み / `textContent` 書き込み | 2,000 | 2,001 |
| `appendChild` | 1,000 | 3,001 |
| `insertBefore` / `createDocumentFragment` | 1 / 1 | – / 1 |
| 確保・解放・再確保（Rust） | 8,007・3,004・2,008 | – |
| 確保バイト（Rust） | 734,978 | – |

- fandhe の full の import 回数（1 op あたり）は clone 1,000・resolve 7,000・write 2,000・insert 1,002 （手元の短い試行。`unclassified` は 0）。clone・write・insert はカウンタの DOM 呼び出しと一致する（insert 1,002 = `appendChild` 1,000 + `insertBefore` 1 + `createDocumentFragment` 1）。resolve はカウンタの走査系 6,000（`firstChild` 3,000 + `nextSibling` 1,000 + `nodeType` 2,000）より 1,000 回（行あたり 1 回）多い。resolve 分類には DOM 呼び出しに数えない型確認の import（`instanceof_Element` 等）も入るため、差はそれと読めるが、どの import かの特定は未検証
- 行ごとの走査 `firstChild` 3 + `nextSibling` 1 は、`tr > td > text` が 2 組ある雛形で 2 つの束縛点へ着く最短の手順で、ここから回数は減らせない
- 再確保 2,008（行あたり 2）は `prev_buf` の伸長が主因と読めるが、内訳の特定は未検証

### 50.5 create_op の段ごとの時間

**未検証**（§50.0）。再実行で `aggregate.mjs` が、§50.1 の (G)(S)(V)(C) の表を出す。本節の記述は、その表を貼ることで埋める。fandhe の `rows_build` 区間が行ループ全体（`instantiate` + 値の書き込み + fragment への追加）で、vanilla の `build` 区間に対応する。

### 50.6 op の外の差

- **layout_ms の差と RecalcStyle / Layout は未検証**（時間の計測が無い）
- **形（決定的）**: `dom-shape.mjs` で create 後の `#bench-table` を比べた（`dom-shape-*.json`）。行の形は fandhe と vanilla（無改変・vanilla-clone とも）で同じで、`tr` は子要素 2 個、`td` は子テキスト 1 個、行の要素に属性は無く、コメントも無い。表の外枠だけが違う。fandhe は `tbody` に `id` があり、`table` 直下に空白だけのテキストが 2 個ある。vanilla はどちらも無い
- 空白だけのテキストは `table` 直下で、レンダリングされる箱を作らない。このため形が layout 差を生む可能性は低いが、確かめていない。vanilla-shape（vanilla を fandhe の外枠に揃える構成）は未作成
- vanilla-clone は vanilla-base と同じ形で、組み立て方だけを fandhe に揃えている。再実行で vanilla-clone と vanilla-base の layout 差が有意なら「組み立て方に帰属」、無ければ形でも組み立て方でもなく「原因は未検証」とする。仮説は、挿入前の fragment の構造・style の無効化の範囲・GC の時機

### 50.7 削減候補

時間は未検証のため、見込みは回数で示し、時間は再実行の増幅の傾きで埋める。安全機構への影響は、実装（`crates/wasm-client/src/template_dom.rs`・`template_list.rs`、`crates/wasm-full/src/owned_dom.rs`）を読んで判定した。

| 候補 | 見込み時間 | 判定 | 安全機構への影響 | 備考 |
|---|---|---|---|---|
| 複製の仕方（`cloneNode` と `createElement` の比較） | 未検証（vanilla-clone − vanilla-base と clonex8） | 時間の判定待ち | なし（雛形は固定、書き込みは `BoundValue` 経由のまま） | fandhe 1,000 回の clone に対し vanilla は createElement 3,000 回 |
| 確保と再確保（Slot の Vec・prev_buf の伸長の見直し） | 未検証（allocx8 は再確保を含まないので上限のみ） | 時間の判定待ち | なし（前回値は保持したまま、容量の見積もりだけを変える） | 行あたり確保 8・再確保 2。再確保は #4542 で 1,008 から 2,008 へ増えた |
| 行ごとの管理（`find_slot_at`・`needs_write`・前回値のバッファ） | 上限のみ（未検証。bookkeep-x8 未実装） | 時間の判定待ち | 前回値の保持と再検証を外す形は不採用。呼び出しの重複の除去だけなら影響なし | 束縛 2 個 × 1,000 行 |
| 境界の呼び出しの回数（走査の `firstChild`/`nextSibling`・`nodeType`・`instanceof`） | 未検証（resolvex8・callx8） | 走査は削減不可（最短）。`nodeType` の確認を省く案は不採用 | 型確認（`typed`）の省略は fail-closed を弱める | 走査 4 回と確認 2 回は行ごと固定 |
| 文字列の受け渡し（UTF-8 から UTF-16 への変換） | 未検証（writex8・callx8 の差） | 時間の判定待ち | なし（`nodeValue` への書き込みは既定エスケープ相当のまま） | 書き込み 2,000 回。`BoundValue` を迂回する直接書き込みは不採用 |
| fragment への追加と挿入 | 未検証（マークの `insert` 区間） | 挿入は 1 回で削減余地は小さい見込み（上限のみ） | なし | `appendChild` 1,000 回は fandhe が vanilla の 1/3 |
| 状態の生成（アプリ側の `u32_string`・`build_label`） | – | 対象外 | – | アプリ側。フレームワークの候補ではない |
| op の外の差 | 未検証 | 原因は未検証 | – | §50.6 |

型確認（`typed`）・前回値の保持・`checked`・属性 sink の再検証を外すことでしか得られない分は「不採用」。仕事を窓の外へ移すだけの案も採らない。

### 50.8 限界

- 時間が無い。本節は道具・判定規則・決定的なデータまでである
- 増幅 x8 は JIT・キャッシュ・GC の状態が本番と違い、傾きは上限の目安。`write-x8` は 2 値の交互書き込み、`call-x8` は本体の空の import、`alloc-x8` は再確保を含まない
- マークの 1 区間は時計の刻み（約 5 µs）の影響を受ける。行内の段はマークで測らない（1 行約 1.4 µs）
- paint と P/E コアの配置は測らない（`bench/PROTOCOL.md` §2.2）

### 50.9 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
for t in bench/create-stage-timing/*.test.mjs; do node "$t"; done
# 共有計測機（使用中でないことを uptime・ps で確かめてから）。BENCH_CHROMIUM と pin の wasm-bindgen / wasm-opt を設定済みであること
bash bench/create-stage-timing/session.sh <出力ディレクトリ>
node bench/create-stage-timing/dom-shape.mjs bench/.tmp/create-stage-timing/fandhe-base
node bench/create-stage-timing/layout-probe.mjs bench/.tmp/create-stage-timing/fandhe-base --reps 30   # セッションの後、静かな状態で別に
```

出力が揃ったら §50.5 に `agg/aggregate.md` を、§50.6 に layout-probe の差を、§50.7 の「見込み時間」に増幅の傾きを書き、`assets/create-op-breakdown-4530/` へ JSONL・`events.log`・`quiet.log`（他の利用者のプロセス名を含まないこと）・`build-sha.txt` を置く。

### 50.10 生データ

`assets/create-op-breakdown-4530/`: `counters-fandhe.json`・`counters-vanilla.json`・`dom-shape-fandhe-base.json`・`dom-shape-vanilla-base.json`・`dom-shape-vanilla-clone.json`・`env.txt`・`README.txt`。

### 50.11 計測の経過

共有計測機での 3 セッションは未実施。手元機で全 11 構成のビルド・短い試行（無効ランの判定を含む）・集計の通しを確認した。判定規則は計測値を見る前に §50.1 へ書き、変更していない。

## 51. create の確保・再確保を減らす実装（#4533）

wasm-client 0.14.1（内部実装のみ。公開 API は不変）で、束縛点の解決が行ごとに作る中間データを減らした。

### 51.1 採った変更

| 変更 | 内容 | 見込み（行あたり） |
|---|---|---|
| 走査の出力を `Slot` へ直接書く | `walk_visit` が各束縛のノードを訪問関数へ渡し、`resolve_all` が `Vec<Slot>` を直接作る。ノードの `Vec` と `SlotTarget` の `Vec` の 2 本をなくす | 確保 2 減 |
| 走査スタックの容量を先に確保 | plan から最大の深さを求めて `Vec::with_capacity` する | 再確保 1 減 |

数値は §50 の BASE（`4cf722c34`）のカウンタ（行あたり確保 8・再確保 2）と、コードを読んだ推定に基づく見込みで、**実測していない**。

### 51.2 採らなかった変更

- `typed()` の `nodeType` 確認の省略、`dyn_into::<Element>` から `unchecked_into` への置き換え、`BoundValue` の迂回、`is_attr_write_rejected` の省略、URL 属性の毎回の書き込みの省略、前回値の保持の省略: 安全機構を弱めるため採らない（§50.7）。
- 前回値バッファの容量の目安の記録: 差分が小さく収まらないため見送った。再確保 1 が残る。
- 外部クレート（smallvec 等）の追加: 承認が要るため採らない。

### 51.3 安全性

書き込みの経路（`BoundValue` → `set_at`・`apply_slot`）、型確認、属性ガード、`TemplateList` の検証後の失敗でコンテナを空に戻す動作は変えていない。変わるのは、走査と型確認が交互に行われる順序だけで、どちらの失敗でも `Err` になり DOM には触れない（fail-closed）。

### 51.4 検証の範囲

- 実施: `cargo fmt`・ネイティブと wasm32 の clippy（`-D warnings`）・`cargo test -p fandhe-frontend-wasm-client`・テンプレートの同梱コピーの乖離テスト。
- **未検証**: 削減前後のカウンタ、create・create_op の時間（手元機は静かさの規則を満たさない）、ブラウザテスト。Mac mini での判定は #4534。
- 限界: `bench/create-stage-timing/*.patch` は固定 BASE にだけ当たり、新しい main では当たらない可能性がある。

## 55. create で残る再確保を容量の見積もりで減らす実装（#4559）

### 55.1 変更

- 残る再確保（§53.4 で行あたり 1 回）は、新規行の `prev_buf` が最初の束縛（id、1〜3 バイト）の大きさだけ確保され、次の束縛（label、約 53 バイト）の `push_str` で伸びるものと読める。この見立ては実測で確かめていない（55.4）。
- `TemplateList::update` の間だけ `DomHost` が `prev_hint` を持つ。`create` は行を作った後、値を書く前に `reserve_prev(prev_hint)` で先に確保し、書いた後に `prev_capacity_hint` で更新する。見積もりが 0 なら直前の行の実績を採り、見積もりの 2 倍を超える実績は外れ値として入れず、半分未満の実績では実績まで下げ、その間なら大きい方を採る（`PREV_RESERVE_CAP` = 4096 で頭打ち）。
- `instantiate`・`apply_slot`・前回値の内容と範囲・`needs_write` は変えない。変わるのは `String` の容量だけである。

### 55.2 安全性

- 既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・fail-closed は不変。
- 見積もりは上限 4096 バイトで、外れ値（見積もりの 2 倍を超える実績）は見積もりに入れない。1 行の巨大な値が後続の行の確保を膨らませるのは、その行が先頭のときの直後 1 行（最大 4096 バイト）だけで、その次の行から実績相当へ戻る（`outlier_row_does_not_inflate_following_rows`・`row_after_outlier_keeps_capacity_near_actual`）。確保の失敗は無視して従来の伸長に戻る。

### 55.3 判定規則（計測前に固定）

- (D) create の `reallocs` が減り、`allocs`・DOM 呼び出しが同じで、update・clear に退行がない。
- (T) 各ラウンドの `create_op_ms` の mean の差（before − after）を両側の正確な符号検定にかける。n ≥ 10 のときだけ判定し、p < 0.05 かつ中央値 0.005 ms 以上で有意とする。
- 安全面が不変で、(T) が退行有意でなければ採る。n < 10 なら (T) は未検証とし、(D) と安全面だけで暫定的に決める。

> #4565 の効果の判定と撤去は §61（`perf-baseline-2026-12-create-revert-check.md`）。

### 55.4 結果と限界

- 決定的な確認（ネイティブ単体テスト）: bench と同じ形の 2 値（3 バイトと 53 バイト）を、見積もり 56 バイトで先に確保した `String` へ書いても `capacity()` が変わらない（`hinted_capacity_avoids_growth_for_bench_shaped_row`）。
- **カウンタ（受け入れ条件 a）は未計測**: この環境には playwright-core・Chromium・wasm-bindgen-cli 0.2.127 が無い（手元は 0.2.128）ため、`run_counters.mjs` を走らせていない。予測は create の `reallocs` が 1,008 から約 11 へ減ること。計測は Mac mini で行う必要がある。
- **Mac mini の対の差（受け入れ条件 b）は未検証**。採否は (D) の実測が揃うまで暫定である。
- 手順 1 の使い捨て実験（`String::with_capacity(128)`）も未実施のため、見立ては未確認。
