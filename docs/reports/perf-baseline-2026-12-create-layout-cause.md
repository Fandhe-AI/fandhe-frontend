# 性能の再ベースライン（2026-12）: create の後の layout の差を style・layout・GC・その他に分ける（§64）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§64 を収める。他の節の所在は同ファイルの索引で引く。§1〜§63 の数値と判定は書き換えない。

## 64. create の後の layout の差の切り分け（#4573）

### 64.1 判定規則（計測値を見る前に固定する）

§60 は `layout_ms` の差を 0.215 [0.145, 0.288] ms（正 15 / 負 0）と再現し、表の外枠・ページ骨格・組み立て方では説明できず `unexplained` と判定した。本節はその差が style 再計算・layout・GC・その他のどれに属するかを分ける。op 側の段分解（§60）はやり直さない。ここに書いた規則は、最初の計測の開始より前のコミットで固定し、計測後に変えない。

- **引き継ぐもの**: BASE `a0e174ce75f28e77f83f51f2190abda030edbd7f`、静かさ（`bench/quiet/`）、セッションの間隔 20 分以上、試行は通算 5 回まで、待ちの上限 4 時間と 1 回だけの起動し直し。3 セッション（n=15）を採り、有効なセッションが 2 つなら n=10 で判定し、2 未満なら「未完・未検証」とする。手元機へは切り替えない
- **変えるもの**: §53.1 と `layout-probe` の「CDP の時間は判定に使わない」は、本節に限り下の (G1)(G2) を満たすことを条件に置き換える。`layout-probe.mjs --mode metrics`（既定）は従来どおり判定に使わない
- **構成**: 1 ラウンド 11 ラン。plain（`run.mjs`）4 構成（fandhe-base・vanilla-base・vanilla-page・vanilla-clone。vanilla-page は表の外枠とページ骨格〔`lang`・ボタン・`div#status` なし〕まで fandhe とそろえた構成）、trace（`layout-probe.mjs --mode trace`）4 構成、relayout（`--mode relayout`）3 構成（fandhe-base・vanilla-page・vanilla-clone）。各ランは 100 反復・1 ラン 1 プロセス。順はラウンド k で k−1 回転させる。trace の vanilla-clone と、plain の vanilla-page・vanilla-clone は参考値で、判定には使わない（`agg/` に残すだけで、判定の出力にも載せない）
- **trace の縮約**（`trace-attr.mjs`）: 反復ごとに `performance.mark` で op の窓（a〜b）と layout の窓（b〜c）を切る。mark と同じ pid・tid の `ph:"X"` だけを使い、窓で切り取った区間の**排他時間**に分ける
  1. GC = `V8.GC*`・`MajorGC`・`MinorGC`・`CppGC.*`・`BlinkGC.*` の区間の和集合
  2. style = `UpdateLayoutTree` の和集合から GC との重なりを引く（trace 上の名前は `RecalcStyle` ではない）
  3. layout = `Layout` の和集合から GC・style との重なりを引く
  4. その他 = 窓の長さ − (1+2+3)
  - 他スレッドの GC 時間は、スレッドごとの和集合の合計（入れ子を二重に数えない）。参考値で、判定に使わない。trace 本体は保存せず、縮約した数値だけを残す
  - イベント名は Chrome のバージョンで変わりうるので、計測機で `--names` を 1 回回して確かめる（時間は見ない）。`--names` は無効ランの理由の件数も出し、0 件であることを計測の条件にする
- **wasm のメモリの伸長**: `WebAssembly.instantiate*` の戻り値から `exports.memory` を控え、反復ごとに前後のページ数の差を読む（mark の外側）。vanilla は null、fandhe で取れなければ無効ラン
- **値と「差あり」**: 反復の平均をランごとに出し、ラウンド単位の対の差（fandhe − vanilla。正なら fandhe が遅い）へ両側の正確な符号検定をかける。**p < 0.05 かつ中央値の絶対値が 0.050 ms 以上を「差あり」**とする。有意だがしきい値未満は「しきい値未満」と書く
- **(G1)**: plain の `layout_ms` の差（fandhe-base − vanilla-base）が「差あり（正）」であること。しなければ帰属を書かない
- **(G2)**: trace の layout の窓の差も「差あり（正）」であること。ならなければ帰属は「未検証」で、分類ごとの時間の表は出さず、回数だけを書く。trace の差の中央値が plain の 0.5〜2 倍を外れたら、割合を「未検証」とする
- **(A) 帰属**: style・layout・GC・その他のそれぞれで、`fandhe-base − vanilla-base` と `fandhe-base − vanilla-page` の両方を判定する
  - 1 分類だけが両方の対で「差あり（正）」: その処理に帰属する
  - 2 分類以上: すべてを、窓の差に対する割合つきで挙げる。主因を 1 つに決めない
  - 両方の対で「差あり（正）」の分類がなく、割れた分類もない（fandhe が遅い側で 0.050 ms に届く分類がない）: 「単一の処理に帰属できない（分散）」とし、有意でもしきい値未満の分類を並べる
  - 2 つの対で結論が割れる: 割れた分類は「未検証」とし、結論に名前を挙げる。両方の対で「差あり（正）」の分類がほかになければ、「分散」とせず帰属全体を「未検証」とする
  - 負の「差あり」（fandhe が速い）も省かずに書く
- **(N) 回数**: `UpdateLayoutTree`・`Layout` の回数、`elementCount`、`dirtyObjects` と、layout の窓の GC の区間の数（`gc_n`。最も外側の区間を数える。sweep は細切れの断片ごとに 1 つになるので、GC サイクルの回数ではない）を構成間で比べる。前の 4 つは全対で等しいときに「同じ」とし、GC の区間の数はラウンドごとに揺れるので、(A) と同じ 2 つの対のどちらかで符号検定が p < 0.05 のときに「有意な差がある」とする（0.050 ms のしきい値は使わない）。4 つが同じで GC の区間の数に有意な差がないときだけ「処理の量は同じで、1 回の時間が違う」と書く。`totalObjects` は表に出すだけの参考値とする（vanilla-base は空の `div#status` の分だけ必ず 1 多い）
- **GC の内訳と op 側の GC（参考値）**: op の窓の GC の区間の数と、両方の窓の種別ごとのイベント数（sweep・major・minor・incremental/marking の順に最初に一致した 1 種別にだけ数える。`CppGC.IncrementalSweep` は sweep。入れ子も数える。種別どうしの件数は比べない）を、同じ 2 つの対で比べる。op の窓の GC 時間と、layout の窓と重なる他スレッドの GC 時間も同じ対で並べる。回数は窓の中で始まったものだけを数え、時間は窓で切り取る。どれも中央値・範囲・正負・p を出すが、(A) の帰属と (N) の結論には使わない。「op の内側の作業量」「op の後の GC の時機」という仮説の手がかりとして読み、因果は「未検証」とする。(G2) が不成立なら時間は出さず、回数だけを書く
- **(M) メモリの伸長**: 伸長は wasm の実行中（op の窓）にしか起きないので、layout の窓の時間へ直接は入らない。計測した反復の伸長が全ラン 0 ページなら原因から外す。0 でなければ、伸びた反復と伸びなかった反復の layout の窓を参考値として並べ（どちらかの反復が無ければ「該当なし」）、間接の影響は「未検証」とする
- **(R) 状態の切り分け**: (G1) が成り立つときだけ、relayout ランの `fandhe-base − vanilla-page` と `fandhe-base − vanilla-clone` の `relayout_ms`（同じ DOM で `display:none` → flush → 元に戻す → flush の 2 回目）で判定する
  - 最初の `layout_ms` の差が両方の対で再現し、かつ `relayout_ms` が両方「差あり（正）」: create の後に残る状態（DOM・文字列など）による
  - 最初の差が再現し、`relayout_ms` が両方「差なし」: op 直後の一時的な状態（キャッシュ・GC の進み具合など）に向く。機構そのものは未検証と書く
  - それ以外（割れる、または最初の差が再現しない）: 未検証
- **無効ラン**: `rows_ok`・`escape_ok` が真でない、版数の印が違う、反復数が 100 でない、mark が 3 × 100 個そろわない（重複・スレッド違い・順序違いを含む）、layout の窓に `UpdateLayoutTree` と `Layout` が各 1 回以上ない反復がある、layout の窓の `UpdateLayoutTree` の `elementCount` か `Layout` の `dirtyObjects`・`totalObjects` が有限数でない、trace・relayout の Chrome のメジャー版が §60 と同じ 155 でない、fandhe でメモリを読めない、分類の合計が窓の長さを超える。1 回だけやり直し、続けて無効ならセッションを捨てる
- **安全面（数値より優先）**: 既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed のどれかを弱める候補は「不採用」とする。仕事を計測窓の外へ移すだけの案（GC の時機をずらす、flush を遅らせるなど）と、Phase 17 までに採らなかった案（確保の集約・fastpath・解放の後回し・プール化・`Vec<Slot>` のインライン化など）は候補に載せない

### 64.2 実施状況（先に結論）

- **有効なセッションを 3 つ採り（各 5 ラウンド、n=15）、規則どおりに判定した**。無効ランと採り直しは 0 件
- 差は再現した。plain の `layout_ms` は fandhe-base − vanilla-base = 0.224 [0.149, 0.291] ms（正 15 / 負 0、p = 0.0001）で (G1) が成立。trace の窓の差は 0.308 ms で (G2) も成立した（plain の 1.37 倍）
- **(A) 帰属は layout 57%・GC 44% の 2 分類**。主因は 1 つに決めない。style はしきい値未満（0.005 ms）、その他もしきい値未満（0.001 ms）
- (N) style・layout の回数と量（`elementCount`・`dirtyObjects`）は同じ。**layout の窓の GC の区間の数だけが fandhe で多い**（+12.7 区間/反復、正 15 / 負 0）。増えているのは incremental marking で、major・minor GC は増えていない
- (M) wasm のメモリの伸長は 0 ページで、原因から外れる
- (R) op 直後の一時的な状態か、create の後に残る状態かは **未検証**（relayout ランで最初の差が vanilla-page に対して再現しなかった）
- 探索（計測後の集計で、判定ではない）: GC が重なった反復は fandhe 32.8%、vanilla-base 8.0%。重ならない反復どうしの窓の差は 0.030 ms しかなく、「layout」に帰属した分も GC の重なりと一緒に出ていることと整合する。因果は未検証（64.6）
- 削減候補は 64.7。今すぐ採れる候補は無く、作り直し中の行の一括生成（#4582）で layout 側の差も参考値として見る
- 製品コード・配布物は変えていない

### 64.3 計測条件

- BASE は `a0e174ce75f28e77f83f51f2190abda030edbd7f`（§60 と同じ）。道具と判定規則は `c363af5e5` で固定し、計測後に変えていない。環境は `assets/create-layout-cause-4573/env.txt`（Apple M4・macOS 27.0.1・Chrome 155.0.8059.80）
- ビルドは 1 回（`build-sha.txt`）で、3 セッションとも前後の sha256 が一致した（`SHA_OK`）。fandhe-base の sha256 は §60 の記録と違い、理由は調べていない。vanilla の 3 構成は §60 と同じ（vanilla-page は `index.html` だけが違うので vanilla-base と同じ値になる）
- 経過は 2026-12-20 06:00〜08:21（JST）。セッションの間隔は 21 分以上（`GAP`）。共有機の負荷で待った回数は `quiet.log` の `busy` 124 行で、ほとんどが他の利用者の瞬間的な負荷だった
- 全 165 ラン（11 ラン × 5 ラウンド × 3 セッション）が終了コード 0 で、無効の理由は 0 件
- 計測の間の見張りは `events.log` と終了コードだけを読み、計測値は見ていない

### 64.4 判定の表（3 セッション・n=15）

値は 1 反復あたりの ms で、中央値 [範囲]（正/負、p）。正なら fandhe が遅い。出典は `assets/create-layout-cause-4573/agg/layout-cause.md`。

| 窓 | fandhe-base − vanilla-base | 判定 |
|---|---|---|
| plain の `layout_ms` (G1) | 0.224 [0.149, 0.291]（15/0、p=0.0001） | 差あり |
| trace の layout の窓 (G2) | 0.308 [0.257, 0.370]（15/0、p=0.0001） | 差あり。trace/plain = 1.37 |

| 分類 (A) | vanilla-base との差 | vanilla-page との差 | 帰属 |
|---|---|---|---|
| style 再計算 | 0.005 [-0.003, 0.012]（13/2、p=0.0074） | 0.003 [-0.007, 0.010]（12/3、p=0.0352） | しきい値未満 |
| layout | 0.176 [0.133, 0.230]（15/0、p=0.0001） | 0.168 [0.106, 0.225]（15/0、p=0.0001） | **帰属（57%）** |
| GC | 0.134 [0.104, 0.167]（15/0、p=0.0001） | 0.135 [0.104, 0.159]（15/0、p=0.0001） | **帰属（44%）** |
| その他 | 0.001 [-0.000, 0.002]（14/1、p=0.0010） | 0.001 [-0.001, 0.002]（14/1、p=0.0010） | しきい値未満 |

割合は vanilla-base の対の、分類ごとの中央値 ÷ 窓の差の中央値なので、足して 100% にはならない。

| 回数・量 (N) | 結果 |
|---|---|
| `UpdateLayoutTree`・`Layout` の回数、`elementCount`、`dirtyObjects` | 2 つの対とも同じ |
| layout の窓の GC の区間の数 | vanilla-base +12.69 [10.01, 16.88]、vanilla-page +12.87 [10.14, 15.11]（どちらも 15/0、p=0.0001） |
| `totalObjects`（参考値） | vanilla-base は −1（空の `div#status` の分）、vanilla-page は同じ |

| relayout ラン (R) | vanilla-page との差 | vanilla-clone との差 |
|---|---|---|
| 最初の `layout_ms` | -0.005 [-0.073, 0.050]（7/8、p=1.0000） | 0.057 [0.019, 0.105]（15/0、p=0.0001） |
| `relayout_ms` | -0.001 [-0.068, 0.114]（7/8、p=1.0000） | 0.023 [-0.042, 0.131]（10/5、p=0.3018） |

- (R) は、最初の差が両方の対で再現する条件を満たさないので未検証。vanilla-page との差が再現しなかった理由も未検証（relayout ランは plain と測定の道具も反復の中身も違うので、どちらによるかは分けられない）

### 64.5 GC の内訳（参考値）

- layout の窓で増えているのは incremental marking のイベント（+38.3/反復、15/0）。major・minor GC は両構成とも差 0、sweep の差は +0.9 で、対によって有意かどうかが割れる
- op の窓には GC の差がない（区間の数・時間とも中央値の差 0）。marking は op の中ではなく、op の直後の layout の窓に現れている
- layout の窓と重なる他スレッドの GC 時間も fandhe が長い（+0.794 ms [0.630, 0.937]、15/0）。主スレッドの窓の時間には直接は入らない

### 64.6 探索: GC が重なった反復と重ならなかった反復

**計測値を見た後に足した集計で、64.1 の規則に無い。帰属の根拠には使わず、次の調査の手がかりとしてだけ読む。** 道具は `layout-overlap.mjs`、出力は `agg/gc-overlap.md`。時間は全反復をまとめた平均 ms。

| 構成 | GC が重なった反復 | 重なりなし: 窓 / layout | 重なりあり: 窓 / layout / GC |
|---|---|---|---|
| fandhe-base | 492/1500（32.8%） | 5.178 / 4.094 | 6.331 / 4.710 / 0.530 |
| vanilla-base | 120/1500（8.0%） | 5.148 / 4.069 | 6.324 / 4.690 / 0.535 |
| vanilla-page | 116/1500（7.7%） | 5.155 / 4.077 | 6.388 / 4.731 / 0.538 |
| vanilla-clone | 272/1500（18.1%） | 5.153 / 4.071 | 6.103 / 4.544 / 0.480 |

- GC が重なった反復では、vanilla でも `Layout` の排他時間そのものが約 0.6 ms 長い。重なった反復どうし、重ならない反復どうしで比べると、fandhe と vanilla-base はほぼ同じになる（差は 0.007 ms と 0.030 ms）
- vanilla-base との窓の差 0.314 ms のうち、重なりの割合の差だけで 0.292 ms になる。**差の大半は「1 回の layout が遅い」ことではなく「marking が重なる反復が多い」ことと整合する**
- 因果は未検証。`Layout` が長い反復ほど GC と重なりやすいという逆向きの選び方の偏りも、この集計では除けない。marking の最中に `Layout` が長くなる理由（書き込みの記録の費用か、時機の偶然か）も、fandhe で marking が多い理由（JS の包み・文字列・行の node の参照など、どの確保によるか）も確かめていない。vanilla-clone（参考値）でも割合が 18.1% に上がっており、wasm だけの性質ではない可能性がある

### 64.7 削減候補

| 候補 | 対応する処理 | 見込み時間 | 判定 | 安全機構への影響 |
|---|---|---|---|---|
| 行の生成をまとめ、境界の呼び出しと JS 側の一時物を減らす（#4575 の作り直し、#4582） | GC（と、重なった layout） | 未検証。§63 の試作では create 全体 −0.446 ms のうち op の外は約 −0.03 ms（中央値どうしの引き算で、検定していない）だったので、layout の差を埋める見込みは小さい | #4582 で測る。layout 側の差を参考値として出す | 値の検証（`BoundValue`・属性 sink・URL スキーム・キー）は Rust 側に残す形に限る。詳細は #4582 の報告に書く |
| 行ごとに持つ node の参照を減らし、更新のときに引き直す（§62.6） | GC | 未検証。参照が marking を増やす証拠を採っていない | 実装しない（§62.6 の判断のまま） | 更新のたびに種類と位置の確認をやり直し、違えば fail-closed で止める必要がある |

- style・layout は対象の数が同じなので、行の形やクラスを変えても減らない
- GC の時機をずらす・flush を遅らせる案は、仕事を計測窓の外へ移すだけなので載せない（64.1）
- fandhe で marking が増える原因を確保の種類ごとに外して比べる計測が、次の候補を出すのに要る。起票はしていない

### 64.8 限界

- trace を取ること自体が負荷を足す。trace の窓の差は plain の 1.37 倍で、(G2) の範囲（0.5〜2 倍）には入るが、割合（57%・44%）は trace 下の値である
- `Layout` の窓の中の GC は入れ子で現れるため、名前ごとの時間を足さず、排他時間（64.1）で数える。GC の区間の間に `Layout` が遅くなる分は layout に入るので、帰属の「layout」は「GC と無関係」を意味しない（64.6）
- 回数の差は「GC の区間の数」で、GC サイクルの回数ではない
- 結果は Chrome 155・この計測機・100 反復を続けて回す条件のもの。marking の時機はヒープの状態に左右されるので、1 回だけの create に同じ差が出るとは限らない

### 64.9 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
for t in bench/create-stage-timing/*.test.mjs; do node "$t" || exit 1; done
# 計測機（BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt が要る）
SPIKE_ONLY="fandhe-base vanilla-base vanilla-page vanilla-clone" bash bench/create-stage-timing/spike.sh build
node bench/create-stage-timing/layout-probe.mjs bench/.tmp/create-stage-timing/fandhe-base --mode trace --reps 3 --names   # 名前の確認（時間は見ない）
SESSION_SET=layout-cause bash bench/create-stage-timing/session.sh <出力ディレクトリ>
node bench/create-stage-timing/layout-overlap.mjs <出力ディレクトリ>/agg   # 64.6 の探索用の集計
```

### 64.10 生データ

`docs/reports/assets/create-layout-cause-4573/` に、縮約済みの `agg/`・`env.txt`・`build-sha.txt`・`events.log`・`quiet.log` を置く（trace 本体と `raw/` は置かない）。

### 64.11 計測の経過

- 規則と道具を固定した。計測の開始前
- 計測の開始前に、割れた分類・(G2) 不成立・全反復の伸長の扱いと参考値のランを規則に明記し、判定の道具を合わせた
- 計測の開始前に、layout の窓の GC 回数を (N) に加え、op の窓の GC 回数・時間、種別ごとの数、他スレッドの GC 時間を参考値として出す規則を足し、判定の道具を合わせた。bash 3.2 で `session.sh` のビルド対象が誤って決まる不具合も直した
- 計測の開始前に、他スレッドの GC 時間の数え方（スレッドごとの和集合）、GC の種別の排他、量の引数の欠落を無効ランにする条件、GC の区間の数の意味を規則に明記し、道具を合わせた
- 計測の開始前に、比較相手を vanilla-shape から vanilla-page へ替え（`lang` の差だけで layout の時間が変わる環境があるため）、`totalObjects` を参考値に下げ、Chrome の版が違うランを無効にする条件を足した
- 計測の開始前に、`--names`（fandhe-base・vanilla-base で無効の理由 0 件）と fandhe-base の wasm メモリの読み取りを計測機で確かめた
- 3 セッションを採り、規則どおりに判定した。判定の表は別に書いた集計でも同じ値になることを確かめた
- 計測後に、探索用の集計（64.6、`layout-overlap.mjs`）を足した。判定規則と判定の道具は変えていない
