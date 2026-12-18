# CSR clear: #4544 の後の段ごとの再測定と textContent の差の原因（§57、#4555）

関連: §48（段ごとの内訳、`perf-baseline-2026-12-clear-op-breakdown.md`）、§49（前回値の集約）、§52（15 対の再判定）、§53（create の段ごと、手法の先行例）。
§1〜§56 の数値と判定は書き換えない。生データは `assets/clear-stage-remeasure-4555/`、道具は `bench/clear-stage-timing/`。

## 57.1 判定規則（計測より前に固定）

§48.1 を継承し、変えた点だけを書く。値を見る前に決めたもので、計測後は変えない。

- BASE: `5b417a4b5003a7ab256120d3e10412417b9487e5`（`bench/clear-stage-timing/spike.sh` の `BASE`）。
- 構成（1 ラウンド 9 ラン、各 `--reps 100`、1 ラン 1 プロセス、ラウンド k で k−1 回転）: `fandhe-base`（plain）・`fandhe-timed`（marks・full）・`vanilla-base`（plain）・`vanilla-timed`・`vanilla-shape-timed`・`vanilla-clone-timed`・`vanilla-like-timed`（以上 marks）・`vanilla-like`（plain）。内容は `bench/clear-stage-timing/README.md`。
- セッション: 5 ラウンドで 1 セッション、3 セッションを目標、試行は最大 5 回。2 セッション（n=10）で符号検定の正 9 以上を有意とする。0 の対を除いた n が 10 に満たない比較は判定しない（undecided）。2 セッションに届かなければ時間の結論は書かず「未完・未検証」とし、手元機へは切り替えない。静かさは `bench/quiet/` の規則（CPU しきい値込み）、待ちの上限は 4 時間。
- 無効ラン: §48.1 の条件（`rows_ok`・`escape_ok`、反復 100、版数の印、恒等式 1%、full の `unclassified` 0、sha の不一致）を継承する。
- (G) 差の再現・(S) 段の帰属: §48.1 と同じ。
- (T) `textContent` の差の原因: マーク構成の `text_content` 区間の対の差に符号検定を当て、有意かつ中央値 0.005 ms 以上を「差あり」とする。次の順で見て、最初に当たったものを結論にする。(1) 境界: full で `set_textContent` の import の中の時間が差の 8 割以上を説明しなければ、wasm→JS の境界・glue の費用（上限）。(2) 外枠 `vanilla-shape-timed − vanilla-timed`。(3) 組み立て方 `vanilla-clone-timed − vanilla-shape-timed`。(4) 保持ハンドル `vanilla-like-timed − vanilla-clone-timed`。(5) 残差 `fandhe-timed − vanilla-like-timed`（なお差ありなら「原因は未検証」とし仮説を書く）。説明できた量と残差を併記する。
- (C) 候補の見込み: マークの区間の中央値は「上限の目安」とし、判定は「上限のみ（未検証）」。plain 構成で測れたものだけ §48.1 の (C) のしきい値で判定する。
- 安全面（数値より優先）: §48.1・§53.1 を継承する。既定エスケープ・`BoundValue`・URL スキーム検証・属性 sink の再検証・型確認・前回値の保持・キー検証・fail-closed のどれかを弱める案は不採用。解放を窓の外へ移す案・プール化・Phase 17 までに採らなかった案は候補に数えない。
- 解放件数は決定的な値で、時間の規則とは独立に手元機で採ってよい（時間は採らない）。

## 57.2 実施状況（先に結論）

| 受け入れ条件 | 状況 |
|---|---|
| (a) 段ごとの時間と解放件数 | 解放件数は採れた（§57.4）。**段ごとの時間は未測定**。共有計測機への接続手段がこの実行環境になく、規則により手元機へも切り替えていない |
| (b) `textContent` の差の原因、または未検証の範囲 | **原因は未検証**。差を絞る構成（外枠・組み立て・保持）は作り、DOM の形が fandhe と一致することまで確かめた（§57.5）。時間の対の差が未測定 |
| (c) `crates/*` と配布物を変えていない | 満たす。変更は `bench/clear-stage-timing/`・`docs/reports/` のみ |

- clear の解放は #4544 で 5,003 → 4,004 件になった（予想どおり）。うち `keys_drop` は 2 件まで減り、残りは `state_drop` 2,001 と `row_drop` 2,001（§57.4）。
- 道具は今の main に作り直し、`spike.sh check`・全構成のビルド・全 9 ランの手元スモークが `validate-run.mjs` を通る（数値は報告に使わない）。計測機で `bash bench/clear-stage-timing/session.sh <出力>` を回せば、時間の (G)(S)(T) が出る。

## 57.3 計測条件（手元の確認）

BASE 5b417a4b5（fandhe-frontend-wasm-client 0.14.3）。pin の wasm-bindgen 0.2.127 を別ディレクトリへ入れて使い、wasm-opt は未使用（`BENCH_SKIP_WASM_OPT=1`）。環境は `assets/clear-stage-remeasure-4555/env.txt`。時間の計測条件（静かさ・セッション・sha 照合）は採れていないので書かない。

## 57.4 決定的なカウンタ（clear の解放）

`BENCH_ALLOC_COUNTER=1` のビルドに `run_counters.mjs` を当てた clear の件数（中央値、5 回、決定的）。create の確保件数で取り違えがないことも `run_counters.mjs` が確かめている。

| 版 | コミット | clear の解放 | DOM 呼び出し | create の確保 / 再確保 |
|---|---|---|---|---|
| wasm-client 0.13.1 | `ea08d808e`（#4542 後・#4544 前） | 5,003 | 1（`textContent:set`） | 8,007 / 2,008 |
| 0.14.0 | `a68854c83`（#4546） | 4,004 | 1 | 7,008 / 2,008 |
| 0.14.3（今の main） | `5b417a4b5` | 4,004 | 1 | 5,008 / 11 |

- §48.3 の 6,003 → §49.3 の 5,003（実測）→ §50.3 の見込み約 4,004 が、実測 4,004 で確かめられた。#4544 の寄与は −999 件。#4559・#4565 など後続は clear の解放を変えない（create の再確保が 2,008 → 11）。
- vanilla の clear の DOM 呼び出しは 3（`createDocumentFragment`・`textContent:set`・`appendChild`）、fandhe は 1。
- 区間別（`clear-marks.patch` を当てたカウンタ付きの一時ビルドで、各マーク時点の解放件数を読んだ。時間は採っていない）:

| 区間 | 解放件数 | 内容 |
|---|---|---|
| `state_drop` | 2,001 | アプリ側の状態（対象外） |
| `row_drop` | 2,001 | 1,000 行 × 2 + 行 Vec |
| `keys_drop` | 2 | `KeyList` の解放（#4544 前の見積もりは 1,001 件で、差 999 が #4544 の寄与と一致） |
| それ以外 | 0 | |

## 57.5 DOM の形

create の後（clear の直前）の `#bench-table` の形（`dom-shape.mjs`）。`fandhe-base` と `vanilla-like`（外枠・組み立て・保持を fandhe にそろえた構成）は完全に一致し、`vanilla-base` は外枠が違う。

| 項目 | fandhe-base / vanilla-like | vanilla-base |
|---|---|---|
| テキストノード | 2,002 | 2,000 |
| 空白だけのテキスト | 2 | 0 |
| `tbody` の `id` | あり | なし |

行（`tr` 1 + `td` 2 + テキスト 2）は同じ。差は外枠だけで、これが (T) の「外枠」の段になる。

## 57.6 結果（時間）

未測定。(G) 差の再現、(S) 段の帰属（fandhe 16 区間・vanilla 7 区間）、(T) 階段はいずれも「未完・未検証」。参考値として載せる数値もない。§52 の clear（15 対、+0.062 ms）と §48 の値（`text_content` の差 0.028 ms、同期の解放約 0.044 ms〔`row_drop` 0.025・`state_drop` 0.013・`keys_drop` 0.006〕。BASE `9b12ae44c`）が最新の時間の根拠のまま残る。

## 57.7 削減候補

| 候補 | 見込み時間 | 判定 | 安全機構への影響 | 備考 |
|---|---|---|---|---|
| `row_drop`（2,001 件） | §48 の 0.025 ms（旧 BASE、上限）。今の時間は未測定 | 上限のみ（未検証） | 前回値の保持に触れずに減らす案だけ対象 | 行ごとの確保の集約が候補。解放を窓の外へ移す案は数えない |
| `keys_drop` | §48 の 0.006 ms から、1,001 → 2 件で大半が消えたと見込む（未測定） | 実装済み（#4544）。時間は未検証 | なし | 残りは 2 件 |
| `state_drop`（2,001 件） | §48 の 0.013 ms（旧 BASE） | 対象外 | アプリ側 | フレームワークの候補ではない |
| 固定費 | 未測定 | 未検証 | | |
| `textContent` の差 | §48 の 0.028 ms（旧 BASE、原因未検証） | 未検証 | | 原因別の候補は (T) の時間が出るまで決められない |

## 57.8 限界と再現手順

- 時間は未測定。手元機・共有計測機の切り替えは規則で禁じており、接続手段もこの環境にない。
- 区間別の解放件数は、マーク入り・カウンタ付きの一時ビルド（`spike.sh` の外）で採った。時間には使わない。
- paint は対象外。1 台の計測機・時計の刻み約 5 µs・マークの負荷（JS 呼び出し数 µs）は §48 と同じ。
- 再現: `bench/clear-stage-timing/README.md`。時間は `bash bench/clear-stage-timing/session.sh <出力>`（共有計測機、他の利用者のプロセスは止めない）。カウンタは `BENCH_ALLOC_COUNTER=1 bash bench/csr/fandhe/build.sh` と `node bench/csr/run_counters.mjs --framework fandhe|vanilla`。
- 起票が要りそうな後続: 計測機での 3 セッションの実施（(G)(S)(T) の確定）。起票しない（ユーザーの承認待ち）。
