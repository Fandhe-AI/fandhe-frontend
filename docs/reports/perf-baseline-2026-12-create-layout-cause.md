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

- **計測は未実施。帰属の結論はない（未完・未検証）**。本変更は計測の道具と判定規則の固定までで、共有計測機での 3 セッションは別途行う。数値・帰属・削減候補は計測後にこの節へ書き足す
- **#4573 の受け入れ条件のうち「規則どおりの判定による帰属」と「削減候補の表」は未達**。本変更では #4573 を閉じない
- 道具は手元機で、vanilla-base に対する trace・relayout・`--names` が最後まで通ることだけを確かめた（反復数を減らした煙試験。数値は証拠に使わない）。計測機（Chrome 155）でも、ビルドと、fandhe-base・vanilla-base での `--names`（無効の理由 0 件）、fandhe-base の wasm メモリの読み取りを計測の前に確かめた
- 判定ロジックは合成データの自己テスト（`layout-cause.test.mjs`・`trace-attr.test.mjs`）で、(A) の各場合（割れた分類だけのときを含む）・(G1)(G2) の不成立・(R) の 3 通り・n < 10・(M)・GC の参考値・無効ランの条件を確かめた
- 製品コード・配布物は変えていない

### 64.3 削減候補

計測前のため、候補は載せない。計測後は次の方針で書く。

| 帰属した処理 | 検討すること |
|---|---|
| GC | op の中で作る JS 側の一時物（文字列・node の包み）を減らせるか。境界呼び出しをまとめる #4575 との重なりを書く |
| style・layout | 対象の数が同じなら、行の形やクラスの変更では減らない。(R) の結果から、残る状態に手を入れる余地があるかを書く |
| その他・分散・未検証 | 候補なしとし、その理由と次に要る計測を書く |

列は「候補・対応する処理・見込み時間・判定・安全機構への影響」とし、根拠のない見込みは書かない。(R) で「残る状態による」と出た場合の、文字列の出自（`TextDecoder` 由来か JS 由来か）を変える構成は、次の計測の提案としてのみ書く。

### 64.4 限界

- trace を取ること自体が負荷を足す。(G2) で plain との再現と 0.5〜2 倍の範囲を条件にして抑える
- `Layout` の窓の中の GC は入れ子で現れるため、名前ごとの時間を足さず、排他時間（64.1）で数える
- Chrome 155（計測機）と手元の版でイベント名が違いうる。計測機で計測の開始前に `--names` で確かめ（済み）、名前・量の引数の欠落は無効ランにする

### 64.5 再現手順

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/create-stage-timing/spike.sh check
for t in bench/create-stage-timing/*.test.mjs; do node "$t" || exit 1; done
# 計測機（BENCH_CHROMIUM、pin の wasm-bindgen / wasm-opt が要る）
SPIKE_ONLY="fandhe-base vanilla-base vanilla-page vanilla-clone" bash bench/create-stage-timing/spike.sh build
node bench/create-stage-timing/layout-probe.mjs bench/.tmp/create-stage-timing/fandhe-base --mode trace --reps 3 --names   # 名前の確認（時間は見ない）
SESSION_SET=layout-cause bash bench/create-stage-timing/session.sh <出力ディレクトリ>
```

### 64.6 生データ

未計測のため無い。計測後に `docs/reports/assets/create-layout-cause-4573/` へ、縮約済みの `agg/`・`env.txt`・`build-sha.txt`・`events.log`・`quiet.log` を置く（trace 本体と `raw/` は置かない）。

### 64.7 計測の経過

- 規則と道具を固定した。計測の開始前
- 計測の開始前に、割れた分類・(G2) 不成立・全反復の伸長の扱いと参考値のランを規則に明記し、判定の道具を合わせた
- 計測の開始前に、layout の窓の GC 回数を (N) に加え、op の窓の GC 回数・時間、種別ごとの数、他スレッドの GC 時間を参考値として出す規則を足し、判定の道具を合わせた。bash 3.2 で `session.sh` のビルド対象が誤って決まる不具合も直した
- 計測の開始前に、他スレッドの GC 時間の数え方（スレッドごとの和集合）、GC の種別の排他、量の引数の欠落を無効ランにする条件、GC の区間の数の意味を規則に明記し、道具を合わせた
- 計測の開始前に、比較相手を vanilla-shape から vanilla-page へ替え（`lang` の差だけで layout の時間が変わる環境があるため）、`totalObjects` を参考値に下げ、Chrome の版が違うランを無効にする条件を足した
