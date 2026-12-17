# 性能の再ベースライン（2026-12）: Phase 5 マージ後の再計測と keyed・glue の削減（§14〜§18）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 14. Phase 5 マージ後の再計測（#4181）

本節は Phase 5 のマージ後に、§2 と同じ手順で再計測した結果である。前は §12 の計測コミット `86ae6254`、後は今回の計測コミット `dd979a4b` である。前の時間と counters は §12 の計測値（生データは `assets/perf-rebaseline-2026-12c/`）を使い、今回 `86ae6254` を作り直したのは payload の照合（§14.5）だけである。§1〜§13 の数値は書き換えていない。

### 14.1 計測条件

- 計測コミットは後が `dd979a4b`、前が `86ae6254` である。前は §12 の計測コミットと同じ `86ae6254` である
- 計測機は Mac mini（§2 の条件）である。計測日は 2026-12-13 である
- 手順とスクリプトは §12 と同じである。5 ラン中央値を採った
- 前後のあいだに入った変更は次の 3 件である
  - #4289（`17a4c798`、issue #4286）: create の束縛点をプロトタイプ上で 1 回解決して `cloneNode` する。keyed_apply のキー複製を減らす
  - #4290（`dd979a4b`、issue #4285）: payload の削減（`child_list_watch.rs`）
  - #4291（`20b2f967`、issue #4287）: テストと設計文書のみ
- 版表記は fandhe CSR が 0.10.1 → 0.10.3 である
- 環境は §12 と同じである。rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80、AC 電源である
- 計測前の 1 分 load average は、最小 1.43・中央値 1.86・最大 3.74 だった。静かさの待ち直しは 1 回（180 秒）だった。失敗と中断はなかった
- 出力の検査（`escape_ok`・`row_count_ok`・`rows_ok`・`writer_identical_ok`・`deterministic`・`stage_sum_matches`）は、すべて true だった
- 再現性を確かめた。前の `86ae6254` を作り直すと payload は 48,865 B で、wasm の sha256 は §12 の計測で作った成果物と一致した。後の `dd979a4b` も作り直して sha256 が一致した。sha256 の照合結果は `payload-bisect-sha.log` に残した

### 14.2 スコアボード

§12.2 と同じ 8 指標の表である。差は前から後への変化率である。

| # | 指標 | 前（`86ae6254`） | 後（`dd979a4b`） | 差 | 注 |
|---|------|------------------|------------------|----|----|
| 1 | SSR 描画のみ（rows1k） | 0.1010 ms | 0.0981 ms | −2.9% | 揺れの範囲（§14.6） |
| 2 | SSR 木構築込み（rows1k） | 0.1791 ms | 0.1693 ms | −5.5% | 揺れの範囲（§14.6） |
| 3 | SSG（docs-site 622 ページ、total） | 399.4 ms | 395.3 ms | −1.0% | 揺れの範囲（§14.6） |
| 4 | ナビゲーション遅延 | 未計測 | 未計測 | — | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 7.9 ms | 7.2 ms | −8.9% | 改善（§14.3） |
| 6 | CSR update（total） | 2.2 ms | 2.1 ms | −4.5% | 悪化なし。0.1 ms は表示の最小刻み 1 段（§14.3） |
| 7 | CSR clear（total） | 0.7 ms | 0.7 ms | ±0 | §14.3 |
| 8 | payload（gzip） | 48,865 B | 48,813 B | −52 B（−0.11%） | 内訳は §14.5 |

### 14.3 CSR

fandhe の 5 ラン中央値（ms）である。前は §12.4 の値（`86ae6254`、生データは `assets/perf-rebaseline-2026-12c/`）で、後は今回の計測の値である。

| 系列 | 前 | 後 | 注 |
|------|----|----|----|
| create | 7.9 | 7.2 | 5 ランの範囲は前 7.7〜8.1、後 7.2〜7.3 で重ならない |
| create_op | 2.2 | 1.8 | 5 ランの範囲は前 2.1〜2.3、後 1.8〜1.9 で重ならない |
| update | 2.2 | 2.1 | 0.1 ms 刻みの差 |
| update_op | 0.6 | 0.6 | ±0 |
| clear | 0.7 | 0.7 | ±0 |
| clear_op | 0.7 | 0.7 | ±0 |

- 他 6 フレームワーク（lit・preact・react・svelte・vanilla・vue）の create total の変化は −2.8%〜+1.7% で、create_op は全て ±0% だった。fandhe の create の改善は揺れを超えると判断する
- この改善は 2 commit をまとめて比べた結果である。create の時間は commit ごとに切り分けて測っていない。DOM 読み出しの減り方（§14.4）が #4289 の変更内容と一致するため、#4289 の効果と見る

### 14.4 DOM 呼び出し数と割り当て数（counters）

- create の DOM 読み出しは 7,009 → 2,019 に減った。内訳は `firstChild` 3,996 → 4、`nextSibling` 999 → 1 である。`getAttribute` 1,001 と `nextElementSibling` 1,000 は変わらない
- create の書き込みは 3 回増えた。`CharacterData.data:set` が 1,998 → 2,000、`setAttribute` が 1,000 → 1,001 である。プロトタイプへの書き込み分である
- create の割り当ては allocs 17,046 → 15,047、deallocs 7,044 → 5,045、bytes 971,298 → 949,558 である。段階別では apply の段だけが変わった（allocs 8,036 → 6,037、読み出し 7,008 → 2,018）
- update の読み出し 2,513、割り当て 12,337 は前後で同じである
- 他 6 フレームワークの counters は §12 の生データ（`assets/perf-rebaseline-2026-12c/counters.jsonl`）と完全に一致した
- §13.3 で「未検証」とした計測（`run_counters.mjs` による前後計測と Mac mini での時間比較）は、本節で実施した。§13.1 で扱った「create が新しい経路を通っているか」は、読み出しが 2,019 回まで減ったことで、実測の上でも通っていると確かめられた

### 14.5 payload（gzip、commit ごと）

| commit | bootstrap | glue JS | wasm | 合計 |
|--------|-----------|---------|------|------|
| `86ae6254` | 204 | 3,446 | 45,215 | 48,865 |
| `17a4c798` | 204 | 3,446 | 45,529 | 49,179（+314） |
| `dd979a4b` | 204 | 3,168 | 45,441 | 48,813（前の commit 比 −366） |

- 正味は −52 B（gzip）である。`17a4c798` 比では JS −278 B、wasm −88 B である。raw は 114,366 → 114,450 B（+84 B）である
- fandhe-thin は 16,895 B で変わらない
- §12.6 の計測コミット `6c55b041`（48,779 B）比では、今回の 48,813 B は +34 B である。§12.6.1 で #4283 の増分は `04ee8a4d` → `86ae6254` の +1,718 B と切り分けており、今回の −52 B はそのうち一部を戻したものである。`04ee8a4d`（47,147 B）は `86ae6254` の親ではない（親は `2b48bb61`）ため、回収率は算出しない
- §12.6.2 の候補試験の −546 B は、機種（`Mac16,6`）と wasm-opt（129）が異なる別環境の相対差である。本節の −52 B とは比べられない

### 14.6 SSR と docs-site

今回の 2 commit は SSR のコードに触れていない。

fandhe の SSR と docs-site（5 ラン中央値、前 → 後）は次のとおりである。

| 系列 | 前 | 後 | 差 |
|------|----|----|----|
| SSR rows1k 描画のみ | 0.1010 ms | 0.0981 ms | −2.9% |
| SSR rows1k 木構築込み | 0.1791 ms | 0.1693 ms | −5.5% |
| SSR rows10k 描画のみ | 0.9673 ms | 0.9318 ms | −3.7% |
| SSR rows10k 木構築込み | 1.747 ms | 1.681 ms | −3.8% |
| SSR writer_rows1k | 0.1431 ms | 0.1424 ms | −0.5% |
| SSR writer_fmt_rows1k | 0.1018 ms | 0.1079 ms | +6.0% |
| leptos rows1k | 0.1540 ms | 0.1579 ms | +2.5% |
| docs-site total | 399.4 ms | 395.3 ms | −1.0% |
| docs-site page_tree | 166.7 ms | 165.3 ms | −0.8% |
| docs-site generate_pages | 56.0 ms | 56.7 ms | +1.3% |
| docs-site search_index | 49.2 ms | 48.5 ms | −1.4% |
| docs-site linkcheck | 49.5 ms | 48.1 ms | −2.8% |

- 変更のない比較対象は動いた。Rust 系列の sailfish は rows1k +33.5%・rows10k +29.2%、dioxus は rows1k +8.8% だった。fandhe の SSR の差は揺れと判断する。ラン 1 と 5 が全体に遅かったが、load average では説明できない
- `writer_fmt_rows1k` の +6.0% も同じく揺れの範囲と判断する

### 14.7 まとめ

- Phase 5 の目的のうち、CSR create の詰め直し（#4286）は揺れを超える改善を確認した。payload（#4285）は #4289 による +314 B を #4290 が打ち消し、正味 −52 B となった。update・clear の悪化はない
- 残りの見送り事項は §13.4 のとおりである
- 生データは [`docs/reports/assets/perf-rebaseline-2026-12d/`](assets/perf-rebaseline-2026-12d/) に置いた。`ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`、`payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`、`payload-bisect.log`、`payload-bisect-sha.log` の 20 ファイルである

## 15. apply_keyed_list_core のサイズ内訳と分離案（#4302）

CSR bench の wasm で `apply_keyed_list_core`（`crates/wasm-client/src/keyed_dom.rs`）が占める量を測り、まれにしか通らない処理を別関数へ分離する案の効果を見積もった。実装は #4303 が担当する。

### 15.1 計測条件

- 計測コミット: `b7ae831f`（CSR bench のビルド入力（`wasm-client`・`core` 等と `bench/`）は §14 の計測コミット `dd979a4b` 以降変わっていない）
- 機種 `Mac16,6`、rustc 1.100.1、wasm-bindgen-cli 0.2.127（lock と一致）、wasm-opt 116（pin どおり）。ツールは一時ディレクトリへ `--locked` で導入し、リポジトリの依存・`~/.cargo/bin` は変えていない
- 手順は `bench/csr/fandhe/build.sh` そのまま。payload は `node bench/payload/measure.mjs --framework fandhe`（zlib level 9）で測った
- 基準は wasm raw 105,052 B・gzip 45,546 B・合計 gzip 48,918 B で、§14.5 の 45,441 B（wasm gzip）より +105 B 大きい。機種や rustc の差と推定する。以下の候補は同じ環境で取った基準との相対差だけを見る
- 関数単位の内訳は、build.sh と別に `wasm-bindgen --keep-debug` → `wasm-opt -Os -g` で名前を残した解析用の成果物（143,818 B）を作って `twiggy` で測った。payload の値は常に通常のビルドから取っている

### 15.2 関数単位の内訳

- `apply_keyed_list_core` は 1 関数で 24,044 B（解析用成果物の shallow size、親 issue #4301 の約 23.9 KB とほぼ同じ規模。親 issue は「全体の約 23%」とするが、本計測の 16.7 % は解析用成果物の全体〔function names 39 KB を含む〕を分母とするため、割合は一致しない）。最適化後に名前が残る関数はこの 1 つだけで、`apply_ops_with_items`・`sync_parent_attrs`・`compose_achieved_children`・`replace_list_element_for_tag_change`・`keyed_children_cache::{adopt, reopen_if_changed, verify_final, finish}` はすべてこの本体へ展開済みである
- 呼び出し元は `apply_and_commit` の 1 経路だけで、`apply_keyed_list` と `apply_keyed_list_with_previous` の両方への重複展開は起きていない。`#[inline(never)]` を core に付けても結果は完全に同じだった（候補 E7）
- 本体から外れて残る関連関数は `diff_children_core`（3,025 B）、`sync_attrs`（2,816 B）、`ItemIndex::get`（2,785 B）、`build_dom_node_with_namespace`（1,290 B）、`replace_item_children`（976 B）、`insert_before_batch`（671 B）、`narrow_fallback`（134 B）である。`narrow_fallback` は呼び出しが 5 箇所あるが関数は 1 つで、重複していない
- dominators では `apply_and_commit` が 74,349 B（51.7 %）、そのうち `apply_keyed_list_core` 配下が 69,950 B（48.6 %）を保持する
- 単相化は製品の wasm では 1 つの `WebSysKeyedDom` だけで、型ごとの重複はない。`KeyedHashSet<String>`・`KeyedHashMap<String, Node>` の挿入・再ハッシュは小さな関数が数件ずつ残るだけである（`HashMap<String, (), …>` が 456 B など）

要点は、24 KB の大半が `apply_ops_with_items`（Insert / Move / Update / Remove の 1 つの大きな `match`）の本体で、まれな経路は独立した塊ではなく、その `match` の中に散っていることである。

### 15.3 経路ごとの見積もりと候補試験

各行は build.sh 相当で再ビルドした値（wasm の raw / gzip と合計 gzip）である。基準は 105,052 / 45,546 / 48,918。差は基準との差。

| 候補 | ホットパスか | wasm raw 差 | 合計 gzip 差 | 採否 |
|------|--------------|-------------|--------------|------|
| E1 `apply_ops_with_items` に `#[inline(never)]` | 呼び出しは 1 回、最終 wasm では再び展開される | −660 | −305 | 候補（15.4） |
| E2 タグ変更と `ChildDiffResult::Failed` の置換ブロック（2 箇所）を `#[inline(never)]` の helper へ | まれ | −214 | −6 | 単独では採らない |
| E1 + E2 | — | −882 | −321 | 候補（15.4） |
| E2 + E3（`failed_inserts` / `stale_update_keys` の挿入を非ジェネリック helper へ） | まれ | −226 | −13 | 採らない（E3 の寄与は −7 B） |
| E1 + E2 + E3 | — | −884 | −320 | E3 は寄与なし |
| E4a `replace_list_element_for_tag_change` に `#[inline(never)]` | まれ | −11 | +11 | 採らない |
| E4b `compose_achieved_children`・`sync_parent_attrs`・`synthesize_live_placeholder_items` に `#[inline(never)]` | 通常経路 | −88 | +32 | 採らない |
| E7 `apply_keyed_list_core` に `#[inline(never)]` | — | 0 | 0 | 効果なし |

まれな経路が占める量の上限は、その経路を診断用に消したビルドで測った（採る案ではない）。

| 診断 | wasm raw 差 | 合計 gzip 差 |
|------|-------------|--------------|
| D1 `replace_list_element_for_tag_change`（親のタグ変更）を即 `ResyncRequired` にする | −581 | −227 |
| D3 Update の「旧子ノードなし」経路（`replace_item_children` + `stale_update_keys`、キャッシュミス入口で通る）を失敗扱いにする | −750 | −108 |

- D1・D3 は経路ごと消した値であり、別関数へ移しても総バイト数はこれ以上減らない（コードは残る）。タグ変更とキャッシュミスの経路そのものが、それぞれ最大でも gzip 227 B・108 B しかない
- `narrow_fallback`・`failed_inserts` の挿入・`stale_update_keys` の挿入は、まれな経路を別関数にしても合計が動かなかった（E3 −7 B、`narrow_fallback` はすでに別関数で 134 B）
- E1 の削減は、まれな経路を外へ出した効果ではない。LLVM 段階で `apply_ops_with_items` を呼び出し先として切り離すと、wasm-opt の展開判断が変わり、`insert_before_batch`（671 B）が本体へ取り込まれて消え、`HashMap<String, (), …>` の挿入（456 → 241 B）と `Vec<(String, String)>` の収集（430 → 310 B）が縮む。最終の wasm では `apply_ops_with_items` は別関数として残らず（wasm-opt が再び展開する）、呼び出しの増加は起きていない。E1 は 2 回のビルドで同じ値（45,241 B）だった
- `#[inline(never)]` の効果は wasm-opt の展開判断への副作用で決まり、符号が一定ではない。E4a・E4b は逆に悪化した

### 15.4 分離案と見込み削減量

| 案 | 内容 | 見込み（pin 環境、基準比） |
|----|------|----------------------------|
| A | `apply_ops_with_items` に `#[inline(never)]` を付ける 1 行 | wasm raw −660 B、gzip −305 B |
| B | A に、タグ変更と `Failed` の置換ブロックを 1 つの helper（`replace_updated_root`）へまとめる変更を足す | wasm raw −882 B、gzip −321 B |

- 案 B は案 A に対して gzip −16 B しか足さず、コード変更を伴うため、#4303 では案 A を先に入れて測る。案 A の gzip 削減が 300 B をわずかに超える程度なので、wasm-opt の版や rustc が変わると基準が動く（この環境の基準は §14.5 と +105 B ずれている）ことに注意する
- DOM 呼び出し数・割り当て数への影響はない見込み。最終の wasm に別関数が現れず、`match` の中身も変えないため。create / update / clear の時間と DOM 呼び出し数・割り当て数（`run_counters.mjs --stages`）は未測定で、#4303 で測る

### 15.5 判断

- **gzip 300 B 以上の削減が確認できたため、#4303 は実装する**（案 A、gzip −305 B、案 B で −321 B）。ただし削減は「まれな経路の分離」ではなく wasm-opt の展開判断の変化による副作用で、閾値を僅かに超える程度である。#4303 は案 A を適用して pin 環境で再測定し、合計 gzip の削減が 300 B 未満なら差分なしで閉じる
- まれな経路（タグ変更・キャッシュミスの旧子ノードなし経路・`narrow_fallback`・`failed_inserts` / `stale_update_keys`）を別関数へ移す案は、移しても総バイト数が減らないため採らない。経路そのものの上限は合計で gzip 約 335 B（D1 の 227 B + D3 の 108 B）に過ぎず、削るには機能の削除になる

### 15.6 未検証事項と生データ

- create / update / clear の時間と DOM 呼び出し数・割り当て数は未測定（案 A は最終の wasm の構造を変えないため増えない見込みだが、測っていない）
- 絶対値は Mac mini ではなく `Mac16,6` で取った。基準が §14.5 から +105 B ずれており、候補の差は同一環境の相対差としてだけ読む
- 生データ（twiggy の上位 40 件・dominators・候補試験のログ）は [`docs/reports/assets/perf-rebaseline-2026-12e/`](assets/perf-rebaseline-2026-12e/) に置いた（`twiggy-top.txt`・`twiggy-dominators.txt`・`candidates.log`）

### 15.7 案 A の実装結果（#4303）

`crate::keyed_apply::apply_ops_with_items` に `#[inline(never)]` を付けて測った。基準は main `db73cfb0`、環境は `Mac16,6`・wasm-bindgen-cli 0.2.127・wasm-opt 116（pin 環境）で、同一環境・同一手順で前後を測った。

| 項目 | 前 | 後 | 差 |
|------|----|----|----|
| wasm raw | 105,052 B | 104,392 B | −660 B |
| wasm gzip | 45,544 B | 45,238 B | −306 B |
| 合計 gzip（`measure.mjs`） | 48,916 B | 48,610 B | −306 B |

- 合計 gzip の削減は 306 B で、§15.5 の閾値 300 B を超えた。ビルドは 2 回とも同一の値だった。§15.4 の見込み（raw −660 B・gzip −305 B）とほぼ一致する
- `run_counters.mjs --stages` の出力（create / update / clear の DOM 呼び出し数と割り当て数 4 項目、`stage_sum_matches`）は前後で完全に一致した（`diff` で差分なし）。DOM 呼び出し数・割り当て数は増えていない
- 時間（`run_csr.mjs`、3 ラン各 25 iteration）は p50 が create 7.7 ms 前後、update 2.4〜2.6 ms、clear 0.7〜0.8 ms で、前後の差は run 間のばらつきの範囲に収まった（update の p50 が 0.1 ms 程度高く見えるが、p95 が重なり差として断定できない。PROTOCOL §7 の 5 ラン中央値ではなく 3 ラン）
- 削減は wasm-opt の展開判断の変化による副作用で、rustc・wasm-opt の版や周辺コードの変更で符号が変わりうる。案 B は採らない（§15.4）
- 生データは `assets/perf-rebaseline-2026-12e/` の `payload-4303.log`・`counters-stages-4303-{before,after}.jsonl`・`csr-4303-{before,after}.jsonl`

## 16. create の最終全行照合の省略（#4297）

### 16.1 変更

- 原因: create は clear の後に呼ばれ、空キャッシュと監視を持ち越した `Clean` で始まる。自前の `DocumentFragment` 挿入が親に `childList` のレコードを 1 件残すため、適用後の判定が「変更あり」となり未検証へ戻って全行を照合していた（§13.1・§14.4 の約 2,000 回の DOM 読み出しと約 2,000 回の割り当て）
- 対応: 自前の挿入回数（`OwnChildList`）と観測したレコード数（`Observed`）を比べ、一致して他の観測が無いときだけ未検証へ戻さない。判定式は `observed.any() && !(!own.uncounted && !observed.delivered && observed.keys == 0 && observed.child_list == own.inserts)` のとき戻す
- 数えるのは `insert_before_batch` の成功だけ。`move_before`・`remove_child`・`clear_children`・`replace_root` と挿入の失敗は数えられない扱いにして従来どおり照合する。設計は設計書 §6.7 を参照
- 版: wasm-client 0.10.4、wasm-full 0.49.14、cli 0.5.24

### 16.2 計測

- 未検証。この環境に chromedriver が無く、ブラウザテストと `bench/csr/run_counters.mjs --stages` を実行できなかった。create の `getAttribute` / `nextElementSibling` の 1 回以下への低下と apply 段の割り当ての約 4,000 回以下への低下は、CI のブラウザテストと再計測で確認する
- native の単体テスト（件数一致・不一致・数えられない書き込み・桁あふれ・未検証キャッシュの保持）は通った

## 17. keyed 挿入経路のキー複製とテンプレート値 Vec の削減（#4298）

### 17.1 変更

- core: `KeyedOp` を入力のキーを借用する `KeyedOp<'a>`（`&'a str`）にし、`diff_keys` / `diff_keyed_items` を `K: AsRef<str>`・`N: Borrow<Node>` の総称にした。内部の `remove_pass` / `insert_or_move_pass` と中間区間・全域パスのキー複製をやめ、呼び出しごとに 1 回の `Vec<&str>` に置き換えた。`keyed::template::text_value_at` を追加（`Vec` を作らない束縛点の取得）
- wasm-client: 行のキーを `Node` の `data-key` から借用する（`node_key` / `item_views`）。`list_items_from_children` の行ごとの `String` 複製（新旧 2 回）、Insert 区間の `run_keys` / `inserted_keys` の複製、`create_items_from_template` の行ごとの `Vec<&str>` をなくした。所有するのは children キャッシュに入るキーと失敗・Update の記録だけ。`compose_achieved_children` は `Vec<Node>` を受け、キーは `data-key` から読む
- 版: core 0.6.0（破壊的）、wasm-client 0.11.0（`keyed_diff::KeyedOp` が変わるため）、wasm-full 0.49.17・cli 0.5.27（patch バンプ）。他の依存元は依存指定の追随に伴い app 0.4.0・interactive 0.3.0・server 0.5.0・headless-ui 0.74.0・pre-styled-ui 0.246.0・frontend-animation 0.18.0・wasm-thin 0.4.0・wireframe-ui 0.53.0・dist-server 0.9.2 へバンプ

### 17.2 計測

- 未検証。この環境に chromedriver が無く、`bench/csr/run_counters.mjs --stages` とブラウザテストを実行できなかった。create 3,000 回以下・update 2,500 回以下、DOM 呼び出し数の不変は CI のブラウザテストと再計測で確認する
- native の単体テスト（core 233 件・wasm-client 174 件）と wasm32 の clippy は通った
- update の見込みは約 2,200〜2,300 回で余裕が小さい。届かなければ次の候補は Update arm の `filtered_attrs` / `filtered_old_attrs` の複製と `achieved_nodes` のキー複製

## 18. glue の型判定 import と console.warn の削減（#4300）

glue JS から型判定用の import と `console.warn` の import を除いた。変更は次のとおり。

- `keyed_dom.rs` の `dyn_into` / `dyn_ref`（`instanceof` を使う）を、`nodeType` による型の再検査と `unchecked_*` の組み合わせへ置き換えた。型が合わなければ従来どおり `false`・`None`・空文字列を返して再同期へ倒す（fail-closed）。再検査のぶん `nodeType` の読み出しが増える
- `console::warn_1` の 3 箇所を `debug_assertions` ビルドのみにした。失敗は戻り値（`None`・`Err`・`false`・`ResyncRequired`）で呼び出し元へ伝わっており、警告は診断にすぎない。文言は固定のまま
- `child_list_watch.rs` の `Reflect::get(.., "fill")` を `Array.prototype.fill` の `extern static` に置き換えた（`Reflect.get` と `is_function` の import が消える）
- ベンチアプリ（`bench/csr/fandhe`）の `web_sys::window()` を `document` の `extern static` に置き換えた。`static_accessor_{GLOBAL,GLOBAL_THIS,SELF,WINDOW}`・`instanceof_Window` が消える。製品のアプリが `window()` を使う場合には効かないため、wasm-client 側の削減とは分けて読む

ローカルの wasm-bindgen-cli 0.2.127（lock と一致）と、pin（116）ではない手元の wasm-opt（`-Oz`）で測った、glue（未 minify）と wasm の gzip バイト数。絶対値は pin 環境では未検証で、前後の差だけを見る。

| 項目 | 前 | 後 | 差 |
|------|----|----|----|
| glue（未 minify、gzip） | 4,641 B | 4,330 B | −311 B |
| wasm（gzip） | 45,099 B | 44,339 B | −760 B |

残る glue の `instanceof` と `warn` は wasm-bindgen の初期化関数の定型文である。import は `static_accessor_DOCUMENT` と `static_accessor_ARRAY_FILL` の 2 つの単純な参照だけが新たに入る。pin 環境での `measure.mjs` と `run_counters.mjs --stages` の値は、全件完了後の再計測で取る（未検証）。

