# 性能の再ベースライン（2026-12）

## 分割先の索引

本レポートは 30 KB の予算（`.claude/rules/context-budget.md`）に収めるため、節ごとに主題別のファイルへ分けている。節番号は分割前の通し番号のまま変えておらず、本文中の § 参照はこの索引で所在のファイルを引く。

| 節 | 主題 | ファイル |
|---|---|---|
| §1・§2・§4・§5・§7 | 概要・計測環境と手順・公平性の注記・過去の値との関係・再現手順 | 本ファイル |
| §3 導入〜§3.8 | 初期の計測結果（SSR・CSR・境界呼び出し・payload・docs-site） | [`perf-baseline-2026-12-initial-results.md`](perf-baseline-2026-12-initial-results.md) |
| §3.9〜§3.11 | create・clear の内訳、エスケープ集合、lto と panic | [`perf-baseline-2026-12-create-escape-lto.md`](perf-baseline-2026-12-create-escape-lto.md) |
| §3.12〜§3.15 | Node 借用化・直書きライター・高速版エスケープ・要素 API | [`perf-baseline-2026-12-borrow-writer-escape.md`](perf-baseline-2026-12-borrow-writer-escape.md) |
| §6 | Phase 2 への示唆 | [`perf-baseline-2026-12-phase2-implications.md`](perf-baseline-2026-12-phase2-implications.md) |
| §8 | Phase 2/3 マージ後の再計測 | [`perf-baseline-2026-12-phase2-3-remeasure.md`](perf-baseline-2026-12-phase2-3-remeasure.md) |
| §9〜§11 | 直書きが木構築込みに出ない理由と keyed 更新の削減 | [`perf-baseline-2026-12-writer-keyed.md`](perf-baseline-2026-12-writer-keyed.md) |
| §12〜§13 | Phase 4 マージ後の再計測と create の詰め直し | [`perf-baseline-2026-12-phase4-remeasure.md`](perf-baseline-2026-12-phase4-remeasure.md) |
| §14〜§18 | Phase 5 マージ後の再計測と keyed・glue の削減 | [`perf-baseline-2026-12-phase5-remeasure.md`](perf-baseline-2026-12-phase5-remeasure.md) |
| §19〜§22 | Phase 6 マージ後の再計測と create の呼び出しまとめ・文字列 intern | [`perf-baseline-2026-12-phase6-remeasure.md`](perf-baseline-2026-12-phase6-remeasure.md) |
| §23〜§26 | glue の読み込み・wasm-bindgen 0.2.130・preload・fmt 呼び出し元 | [`perf-baseline-2026-12-glue-loader-preload.md`](perf-baseline-2026-12-glue-loader-preload.md) |
| §27 | Phase 7 マージ後の再計測 | [`perf-baseline-2026-12-phase7-remeasure.md`](perf-baseline-2026-12-phase7-remeasure.md) |
| §28 | talc と create の 1 回呼び出し化 | [`perf-baseline-2026-12-talc-create-batch.md`](perf-baseline-2026-12-talc-create-batch.md) |
| §29 | Phase 8 後の再計測と受入基準に届かない理由 | [`perf-baseline-2026-12-phase8-remeasure.md`](perf-baseline-2026-12-phase8-remeasure.md) |
| §30〜§31 | hashbrown の単相化と -Oz の計測 | [`perf-baseline-2026-12-hashbrown-wasm-oz.md`](perf-baseline-2026-12-hashbrown-wasm-oz.md) |
| §32 導入〜§32.5 | Phase 9 後の再計測（計測結果） | [`perf-baseline-2026-12-phase9-remeasure.md`](perf-baseline-2026-12-phase9-remeasure.md) |
| §32.6〜§32.10 | Phase 9 後の受入基準との差 | [`perf-baseline-2026-12-phase9-acceptance-gap.md`](perf-baseline-2026-12-phase9-acceptance-gap.md) |
| §33 | CSR の段階別時間 | [`perf-baseline-2026-12-csr-stage-timing.md`](perf-baseline-2026-12-csr-stage-timing.md) |
| §34〜§35 | DOM 所有権モデルのスパイクと新 CSR ランタイムへの移行 | [`perf-baseline-2026-12-owned-dom-runtime.md`](perf-baseline-2026-12-owned-dom-runtime.md) |
| §36〜§37 | 新 CSR ランタイムの create の工程別計測と削減 | [`perf-baseline-2026-12-owned-create-tuning.md`](perf-baseline-2026-12-owned-create-tuning.md) |
| §38〜§40 | create を詰めた新 CSR ランタイムの計測・旧経路の扱い・フック費用 | [`perf-baseline-2026-12-owned-runtime-adoption.md`](perf-baseline-2026-12-owned-runtime-adoption.md) |
| §41 | 旧経路を削除した後の配布サイズと CSR | [`perf-baseline-2026-12-legacy-removal.md`](perf-baseline-2026-12-legacy-removal.md) |
| §42 | create_op・update_op を上限から下げる余地（#4485） | [`perf-baseline-2026-12-create-update-headroom.md`](perf-baseline-2026-12-create-update-headroom.md) |
| §43 | bench の fandhe wasm の増分の切り分け（#4484。#4518 の追記を含む） | [`bench-wasm-size-growth-4484.md`](bench-wasm-size-growth-4484.md) |
| §44 | 他フレームワークとの同一セッション再計測と受入基準の再判定（#4512） | [`perf-baseline-2026-12-cross-framework-remeasure.md`](perf-baseline-2026-12-cross-framework-remeasure.md) |
| §45 | clear の差が揺れかの確認と #4181 の clear の再判定（#4515） | [`perf-baseline-2026-12-clear-jitter.md`](perf-baseline-2026-12-clear-jitter.md) |
| §46 | headless-wiring のゲート化と bench の削減量（#4519） | [`perf-baseline-2026-12-headless-wiring-gate.md`](perf-baseline-2026-12-headless-wiring-gate.md) |
| §47 | 配布サイズ削減後の payload の再判定（#4520） | [`perf-baseline-2026-12-payload-rejudge.md`](perf-baseline-2026-12-payload-rejudge.md) |
| §48 | clear_op の fandhe と vanilla の差の内訳（#4531） | [`perf-baseline-2026-12-clear-op-breakdown.md`](perf-baseline-2026-12-clear-op-breakdown.md) |
| §49 | clear_op の解放を減らす実装（#4532） | [`perf-baseline-2026-12-clear-op-breakdown.md`](perf-baseline-2026-12-clear-op-breakdown.md) |
| §50 | create_op の fandhe と vanilla の差の内訳（#4530） | [`perf-baseline-2026-12-create-op-breakdown.md`](perf-baseline-2026-12-create-op-breakdown.md) |
| §51 | create の確保・再確保を減らす実装（#4533） | [`perf-baseline-2026-12-create-op-breakdown.md`](perf-baseline-2026-12-create-op-breakdown.md) |
| §52 導入〜§52.6 | 削減後の main での create・clear の再判定と #4181 全体の判定（#4534） | [`perf-baseline-2026-12-create-clear-rejudge.md`](perf-baseline-2026-12-create-clear-rejudge.md) |
| §52.7〜§52.9 | 同・残る差・限界・再現手順 | [`perf-baseline-2026-12-create-clear-rejudge-limits.md`](perf-baseline-2026-12-create-clear-rejudge-limits.md) |
| §53 | create_op の段ごとの時間と layout の差の原因（#4554） | [`perf-baseline-2026-12-create-stage-layout.md`](perf-baseline-2026-12-create-stage-layout.md) |
| §54 | update の fandhe と lit の差を複数セッションの対で検定する（#4553） | [`perf-baseline-2026-12-update-jitter.md`](perf-baseline-2026-12-update-jitter.md) |
| §55 | create で残る再確保を容量の見積もりで減らす実装（#4559） | [`perf-baseline-2026-12-create-op-breakdown.md`](perf-baseline-2026-12-create-op-breakdown.md) |
| §56 | 行の複製方法（cloneNode と createElement ほか）の比較（#4557） | [`perf-baseline-2026-12-create-clone-method.md`](perf-baseline-2026-12-create-clone-method.md) |
| §57 | update の Rust のみの部分の内訳（#4556。計測は未実施） | [`perf-baseline-2026-12-update-op-breakdown.md`](perf-baseline-2026-12-update-op-breakdown.md) |
| §58 | #4544 の後の clear の段ごとの再測定と textContent の差の原因（#4555。時間は未測定、解放件数のみ） | [`perf-baseline-2026-12-clear-stage-remeasure.md`](perf-baseline-2026-12-clear-stage-remeasure.md) |
| §59 導入〜§59.6 | Phase 18 の削減後の main での create・update・clear・payload の再判定と #4181 全体の判定（#4560） | [`perf-baseline-2026-12-phase18-rejudge.md`](perf-baseline-2026-12-phase18-rejudge.md) |
| §59.7〜§59.9 | 同・残る差・環境と再現手順・限界 | [`perf-baseline-2026-12-phase18-rejudge-limits.md`](perf-baseline-2026-12-phase18-rejudge-limits.md) |
| §60 | create_op の段分解（§53）を今の main で 3 セッション測って確定させる（#4572） | [`perf-baseline-2026-12-create-stage-confirm.md`](perf-baseline-2026-12-create-stage-confirm.md) |
| §61 | #4564・#4565 の効果を細かい計測で判定し、効果の無い変更を戻す（#4574） | [`perf-baseline-2026-12-create-revert-check.md`](perf-baseline-2026-12-create-revert-check.md) |
| §62 | clear の `textContent` の差の原因（#4576。fandhe 側の行ノードの参照が効くが、vanilla では再現せず、機構は未検証） | [`perf-baseline-2026-12-clear-text-content-cause.md`](perf-baseline-2026-12-clear-text-content-cause.md) |
| §63 | create の行の生成を 1 回の境界呼び出しにまとめる案を今の main で試作して測る（#4575。create は大きく速いが update が遅くなり不採用） | [`perf-baseline-2026-12-create-rows-batch.md`](perf-baseline-2026-12-create-rows-batch.md) |
| §64 | create の後の layout の差を style・layout・GC・その他に分ける（#4573。layout 57%・GC 44% に帰属） | [`perf-baseline-2026-12-create-layout-cause.md`](perf-baseline-2026-12-create-layout-cause.md) |
| §65 | create の行の一括生成を、既存行の経路を変えない形で作り直して測る（#4582。create_op −0.416 ms・create −0.438 ms で update・clear に悪化なく、判定は採用。製品化は承認済み） | [`perf-baseline-2026-12-create-rows-split.md`](perf-baseline-2026-12-create-rows-split.md) |
| §66 導入〜§66.6 | Phase 19 の後の main での create・update・clear・payload の再判定と #4181 全体の判定（#4577。create 6.3 対 vanilla 5.8 ms と clear は不合格、update は合格（同率）、payload 39,544 B は合格（増加あり）。#4181 は未達） | [`perf-baseline-2026-12-phase19-rejudge.md`](perf-baseline-2026-12-phase19-rejudge.md) |
| §66.7〜§66.9 | 同・残る差・環境と再現手順・限界 | [`perf-baseline-2026-12-phase19-rejudge-limits.md`](perf-baseline-2026-12-phase19-rejudge-limits.md) |

新しい節は本ファイルへ足さず、新しい分割先ファイルを作って本索引へ 1 行足す（既存の分割先へ足すのは 30,000 B を超えない場合に限る）。

## 1. 概要

- 本レポートは issue #4193 の成果物である。Phase 1 で整えた計測ツールで 5 ランの再計測を行い、ADR-1（`docs/design/perf-scoreboard.md`）のスコアボードの各指標の現在値を記録する。T1-1（ノード木を作らない SSR）を前倒しするかの判断材料も併せて示す。判断そのものは行わない
- 計測は 2026-12-12、計測コミット `8708ec3c26fa7ac4f4c36e1163d708109128d4c5`、Mac mini（Apple M4）で行った。js-framework-benchmark（JFB）はユーザー判断で今回は省いた
- SSR 木構築込み（ADR-1 の主指標）は、fandhe 0.1804 ms（rows1k）に対し leptos 0.1525 ms、svelte 0.1793 ms、solid 0.2248 ms である。fandhe は 1 位ではなく、leptos が約 15% 短い。JS 勢に対する 2 倍の目標は届いていない
- 以前の「SSR は solid の約 3.6 倍速い」は、fandhe だけ木構築を計測外にした非対称な比較だった。木構築を含めた同条件では solid 比 1.25 倍である
- CSR は create が 7 種中で最も遅く（8.0 ms）、update は 3.1 ms で react・preact（1.8 ms）、lit（1.6 ms）の約 1.7〜1.9 倍かかる。update では DOM 呼び出し 4608 回のうち 4508 回が読み出しである
- docs-site のビルドは 6744 ms のうち `page_tree` が 6420 ms（95.2%）で、ページ生成（`generate_pages`）は 145 ms（2.1%）にとどまる
- Phase 2/3 マージ後の再計測は §8 を参照する
- Phase 4 マージ後の再計測は §12 を参照する
- Phase 5 マージ後の再計測は §14 を参照する
- Phase 6 マージ後の再計測は §19 を参照する
- Phase 7 マージ後の再計測は §27 を参照する
- talc と create の 1 回呼び出し化の Mac mini 計測は §28 を参照する
- Phase 8 後の再計測と、受入基準に届かない理由は §29 を参照する
- hashbrown の単相化の内訳と、値型・hasher を揃える案の payload は §30 を参照する
- Phase 9 後の再計測と、受入基準に届かない理由の更新は §32 を参照する

### 1.1 スコアボードの現在値

| # | 指標 | 現在値（fandhe） | ADR-1 の目標に対する位置 |
|---|------|------------------|--------------------------|
| 1 | SSR 描画のみ（rows1k） | 0.1076 ms | JS 勢では最速（solid 比 2.09 倍）。木を持たない Rust テンプレート勢の sailfish 0.0954 ms・hypertext 0.0955 ms に届かない。maud 0.1043 ms は仮置きの「同率」基準（§3.5）の範囲内 |
| 2 | SSR 木構築込み（rows1k） | 0.1804 ms | leptos 0.1525 ms に負ける。JS 勢では svelte 0.1793 ms と仮置き基準で同率、solid 比 1.25 倍。「JS 勢全員に 2 倍以上」は未達 |
| 3 | SSG 時間 | docs-site ビルド 6744 ms（622 ページ） | 自己比の基準値。内訳は `page_tree` が支配的 |
| 4 | ナビゲーション遅延 | 未計測 | 本ハーネスの範囲外（PROTOCOL §6） |
| 5 | CSR create（total） | 8.0 ms | 自前ハーネス 7 種で最も遅い |
| 6 | CSR update（total） | 3.1 ms | vanilla（7.0 ms）を除き最も遅い |
| 7 | CSR clear（total） | 0.9 ms | react と同値。vanilla 0.5 ms が最速（lit は異常値で参考扱い） |
| 8 | payload | 44,524 B（gzip、wasm 41,519 B を含む） | JS の preact 5,022 B の約 8.9 倍。Rust/WASM 勢のうち leptos の同一 CSR アプリとは §3.7.1 で比べた（leptos より大きい）。それ以外の Rust/WASM 勢は未計測（JFB を省いたため） |

## 2. 計測環境と手順

### 2.1 環境

| 項目 | 値 |
|------|-----|
| 計測日 | 2026-12-12 |
| 機種 | Mac mini（`Mac16,10`、Apple M4、10 コア、メモリ 16 GiB） |
| OS | macOS 27.0.1（26A434）、Darwin 27.0.0 |
| 電源 | AC 電源、低電力モード無効 |
| コミット | `8708ec3c26fa7ac4f4c36e1163d708109128d4c5` |
| rustc / cargo | 1.100.0 / 1.100.0 |
| Node.js / npm | v24.21.0 / 11.11.1 |
| ブラウザ | Google Chrome 155.0.8059.80（`BENCH_CHROMIUM` で指定） |
| wasm-bindgen-cli | 0.2.127 |
| wasm-opt | version 116（PATH 先頭のものを使用。別に version 133 が入っているが未使用） |
| ビルドプロファイル | release |
| 計測した fandhe の配布 wasm | sha256 `2f79b5ba97251c47035a0c150b5aa0796ce41d0202ee23b11c049303f8885cf4` |

### 2.2 手順と集計規則

- 手順の正は `bench/PROTOCOL.md` §7。SSR・CSR・docs-site を 5 ラン、全フレームワークをラン単位で交互に計測した（ラン 1 で全種、ラン 2 で全種、…）。Rust 勢はラン番号ごとにメンバー順を回転した
- ラン内の反復回数・ウォームアップは PROTOCOL §2 の定義のまま変えていない
- 集計規則（SSR・CSR）は次のとおり。いずれも各ランの要約統計から集計する
  - 中央値: 5 ラン分の `p50_ms` の下側中央値（ソート済み配列の `floor(0.5*(N-1))` 番目）
  - p95: 5 ラン分の `p95_ms` の中央値
  - 範囲: 5 ラン分の `p50_ms` の最小〜最大
- docs-site は 1 ランに 1 回のビルドで、値は 5 ランの値そのものの中央値と 4 番目の値（`floor(0.95*(N-1))` 番目）。ビルド前にウォームアップを 1 回行い、記録しない
- payload は成果物のバイト数で決定的なため、ビルド 1 回の値である（PROTOCOL §7）
- 境界カウンタ（§3.6）は `alloc-counter` feature 付きの別ビルドで測り、時間は出力しない。5 回の反復で全値が一致した（`deterministic: true`）
- 全フレームワークで出力の検証（`rows_ok`・`escape_ok`）は通っている

### 2.3 静かさの基準

- 各ランの直前の 1 分間 load average を `quiet.log` に記録し、閾値は 3 とした。閾値を超えたら待機してやり直す規則である
- 記録した値はラン 1 が 1.46〜1.67、ラン 2 が 1.64〜1.79、ラン 3 が 1.82〜2.39、ラン 4 が 2.25〜2.53、ラン 5 が 2.53〜2.93 で、全ランが閾値 3 を下回った。数えたランでのやり直しは 0 回である。ウォームアップの前に 1 回だけ待機した（load 4.53、180 秒）
- load はラン 1 から 5 へ向けて上がっている。計測自身の負荷が 1 分平均に入っている可能性があるが、切り分けていない
- 計測担当の報告では、計測と無関係な常駐プロセス（仮想マシン）があった。P コア・E コアへの配置は制御していない。この影響は §4.5 の外れ値のランと関係する可能性があるが、検証していない

### 2.4 PROTOCOL との差

| 項目 | PROTOCOL の記述 | 今回の実施 |
|------|----------------|-----------|
| ブラウザ | chromium | macOS の Google Chrome 155 を `BENCH_CHROMIUM` で指定 |
| `bench/csr/fandhe/build.sh` の `mktemp --suffix` | GNU の `mktemp` を前提 | macOS の `mktemp` では動かないため、PATH 上のラッパーで代替 |
| §7 の手順例 | bash の連想配列を使う | macOS 標準の bash 3.2 では連想配列が使えないため、zsh のドライバーで代替。ラン数・交互計測・メンバー順の回転・集計規則は同じ |
| JFB（§9） | 再ベースラインの対象 | ユーザー判断で省いた |

計測ドライバー（zsh）はリポジトリに入れていない（§7）。

## 4. 公平性の注記

### 4.1 Rust テンプレート勢の比較は非対称である

- sailfish・maud・askama・hypertext は木・vnode を持たず、計測範囲は「行データ（ラベルの `format!` を含む）の生成 + 描画」である（PROTOCOL §6・§8.1）。木構築という独立した工程を持つ fandhe・leptos・dioxus・JS 勢と並べると、テンプレート勢に有利な側へ偏る。すなわち fandhe に不利な比較である
- 出力のバイト数が異なる。fandhe はテキスト中の `& < > " '` の 5 文字を常にエスケープし（REQ-1、ADR-1 D4）、`html_bytes_1k` は 118,931 B である。maud・hypertext・leptos・solid・svelte・preact はエスケープする文字が少なく、出力が短い（maud 108,931 B、hypertext 98,931 B、solid 95,938 B など）。差の内訳は PROTOCOL §8.2・§8.3 にある。エスケープ対象を減らせば時間も短くなる方向の差であり、fandhe に不利である。時間への寄与は §3.10 で測った。同じ骨格でエスケープ集合だけを 3 文字（属性は 4 文字）に絞ると、描画時間は約 25% 短くなった（並列ラン中の比。固定機での再計測待ち）
- sailfish・askama・fandhe の `html_bytes_1k` は 118,931 B で一致する。この 3 者はエスケープする文字集合が同じである

### 4.2 leptos は解放込みの上界である

- leptos の `to_html(self)` はビューを値渡しで消費するため、ビュー本体の解放が計測区間に含まれる（PROTOCOL §6・§8.1）。leptos の値は解放を含む上界で、leptos に不利な側へ偏る
- 診断系列 `drop_only` の p50 の中央値は rows1k・rows10k とも 0、p95 の中央値は rows10k で 0.0001 ms であり、計測の分解能以下である。この偏りは本ワークロードでは無視できる大きさで、かつ偏りは leptos に不利な方向であるため、「leptos が fandhe より約 15% 短い」という結論は偏りを差し引いても成り立つ（PROTOCOL §6 の確認項目）
- `drop_only` は描画後に内部で解放される量と一致しない近似値である

### 4.3 lit の clear

lit の clear は p50 808.8 ms（範囲 803.4〜817.3 ms）で、他の framework の約 900 倍である。過去の計測（ADR-1 §3.3 #7 の 994 ms）にも同様の記録があり、異常値として扱う。比較から外す根拠にはせず、注記にとどめる。原因は調べていない。

### 4.4 CSR の分解能は 0.1 ms である

CSR の時間は 0.1 ms 刻みである。clear の 0.5〜0.9 ms や update_op の 0.1〜0.3 ms の差は分解能に近く、比率（0.19、0.06 など）は粗い。update_op の lit 0.1 ms に対する比 0.06 は特に信頼できない。ADR-1 §3.5 の「同率」判定（中央値の差が、双方の p95 と中央値の差のうち大きい方の範囲内なら同率）も、この刻みの影響を受ける。参考として当てはめると次のとおりで、いずれも判定の基準となる値は仮置きである。

- create: fandhe 8.0 ms と vanilla 6.0 ms は差 2.0 ms で、p95 との差（0.9 と 1.3）より大きいため同率ではない
- update: fandhe 3.1 ms と lit 1.6 ms は差 1.5 ms で、p95 との差（0.6 と 0.4）より大きいため同率ではない
- clear: fandhe 0.9 ms と react 0.9 ms は同値である。vanilla 0.5 ms との差 0.4 ms は p95 との差（0.1 と 0.1）より大きい。ただし分解能に近い

### 4.5 外れ値のラン

- Rust 勢（sailfish・maud・askama・hypertext・leptos）に、p50 が中央値の 1.4〜2.6 倍になる外れ値のランが含まれる（rows1k では、たとえば sailfish の最大 0.1975 ms は中央値 0.0954 ms の約 2.1 倍、maud の最大 0.2738 ms は中央値 0.1043 ms の約 2.6 倍）。計測担当の報告ではラン 1 などにある。fandhe の p50 の最大（0.2444 ms）も中央値 0.1804 ms の約 1.35 倍である
- 中央値（5 ラン中の 3 番目）は 1 ランの外れ値の影響を受けないため、本レポートの結論は変わらない。範囲の上端を読むときは外れ値を含むことに注意する
- ラン 1 の SSR 計測の直前の `quiet.log` では、Spotlight の索引作成（`mds`・`mdworker_shared`）が CPU の上位に見える。外れ値との関係は検証していない
- JS 勢の p50 の範囲は狭い（たとえば solid 0.2217〜0.2275 ms）。svelte は p95 が p50 の約 1.9 倍（0.3335 / 0.1793）で、裾が長い

### 4.6 その他

- Rust 勢のうち、CSR 側の dioxus・sycamore は未計測（leptos は payload のみ §3.7.1。CSR 実行時間は未計測）。JS 最速勢の ivi・blockdom・Vue Vapor・Inferno・Marko は JFB を省いたため未計測である（ADR-1 §3.1）
- 境界カウンタは呼び出し回数であり、時間ではない。呼び出し 1 回あたりのコストは種類で異なる（§6.1）

## 5. 過去の値との関係

### 5.1 「SSR は solid の約 3.6 倍速い」の訂正

ADR-1 §1.1 が引く旧値（`docs/reports/perf-improvement-before-after-report.md` §14.2、2026-08-24、単発の mean）は、solid 0.4135 ms に対し fandhe 0.1154 ms で、比は約 3.6 倍（0.4135 / 0.1154 ≒ 3.58）だった。この比較は fandhe だけ木構築を計測外にしており、非対称だった。

| 比較 | 条件 | 比 |
|------|------|-----|
| 旧: solid / fandhe（描画のみ） | 別機、単発の mean。fandhe だけ木構築が計測外 | 約 3.6 倍 |
| 今回: solid / fandhe 木構築込み（rows1k） | 同条件（双方とも木構築を含む） | 1.25 倍 |
| 今回: solid / fandhe 描画のみ（rows1k） | 旧と同じ非対称な組み合わせ | 2.09 倍 |

同条件の比は 1.25 倍で、旧値から見積もられる優位より小さい。非対称な組み合わせの 2.09 倍が旧値の 3.6 倍と異なる理由は、計測機・版・集計方法が異なるため切り分けられない。以後「solid より速い」と述べるときは、系列（木構築込みか描画のみか）を明示する。

### 5.2 基準の置き換え

- 以前の計測は別機（MacBook Pro M4 Max）で行っていた。PROTOCOL §8.3 にも M4 Max の 7 ラン（leptos rows1k 0.19 ms、dioxus rows1k 0.42 ms など）の値があるが、機種が異なるため本レポートの値とは直接比べない
- 以後の前後比較は、Mac mini のこの値を基準にする。比較するときは同じ機種・同じ版・同じ手順（§2）で計測し直す
- CSR の旧値（total の mean: create 12.880 / update 4.900 / clear 1.268 ms、`perf-improvement-before-after-report.md` §14.3.1）は別機・単発の mean で、今回の中央値（8.0 / 3.1 / 0.9 ms）との差は改善の実績として読まない
- payload は旧値 44,322 B に対し今回 44,524 B（+202 B）である。ビルド環境と版が異なるため、増加の原因は調べていない

## 7. 再現手順

- 手順の正は `bench/PROTOCOL.md` である。複数回計測と環境記録は §7、SSR の計測範囲と出力差は §8、境界呼び出し数・割り当て数カウンタは §10（実行は §10.1）、指標定義は §6 を参照する
- SSR・CSR・Rust 勢は §7 の手順例のとおり、5 ラン、全フレームワークをラン単位で交互に計測する。payload は `node bench/payload/measure.mjs` を使う
- docs-site のビルド時間は、環境変数 `FANDHE_DOCS_SITE_TIMINGS=1` を付けて release の `docs-site` を `--out` 付きで実行する。ウォームアップを 1 回行い、5 ラン計測する
- macOS で再現する場合は、§2.4 の差（`mktemp --suffix` の代替、bash 3.2 での連想配列の代替）に注意する
- 今回の計測ドライバー（zsh）と集計スクリプトはリポジトリに入れていない。集計規則は §2.2 のとおりで、PROTOCOL §7 と同一である
- 生データ（PROTOCOL §7 の「全ランの生 JSON 行」）は [`docs/reports/assets/perf-baseline-2026-12/`](assets/perf-baseline-2026-12/) に添付している（ssr-run1〜5.jsonl・csr-run1〜5.jsonl・docs-site-run1〜5.jsonl・payload.jsonl・counters.jsonl の 17 ファイル、計 92,914 バイト）。工程別の生データ（#4229）は counters-stages.jsonl に添付している（`notes` の Chrome 実行ファイルの絶対パスは同じ方法で除去した。`stages_schema_version` 1 の出力のため、version 2 で足した `unwrapped` は含まない。包めなかった対象は同じハーネスの counters.jsonl の `unwrapped` で確かめられる）。docs-site-run*.jsonl は元の出力のうち JSON の行だけを残した。除去したのは、csr-run*.jsonl と counters.jsonl の `notes` キーに含まれていた Chrome 実行ファイルの絶対パスで、`/Applications/Google Chrome.app/Contents/MacOS/` を空文字へ置き換えた（`jq` でキーを指定して置換し、他の値は変えていない）。ホスト名・ユーザー名・メールアドレスを含む値は元から無い。quiet.log・events.log・env.txt・実行ログは利用者名やプロセス名を含むため添付しない
- #4234 の計測は `cargo run --release --locked --manifest-path bench/escape-narrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じである。XSS コーパスの判定表は `--xss-table` で出せる。添付は `escape-narrow-4234-run1〜5.jsonl` の 5 ファイルで、上の 17 ファイルとは別である。絶対パス・ホスト名・利用者名は含まない
- #4204 の計測は §3.11 の手順で行い、`xtask bench-ssr` の JSON 1 行に案を示す `lto` キーを足して `ssr-lto-4204-run1〜5.jsonl` に保存した（他の添付とは別。絶対パス・ホスト名・利用者名は含まない）。wasm の比較は `CARGO_ENCODED_RUSTFLAGS` で `-Copt-level=s` と `-Cpanic=abort` を渡して行った
- #4233 の計測は `cargo run --release --locked --manifest-path bench/direct-writer/Cargo.toml` を 5 回実行し、各ランで `bench-ssr-sailfish`・`bench-ssr-hypertext`（`bench/ssr-rust/`）も同じ形で実行した。ラン番号ごとに 3 者の順番を回転させ、標準出力の JSON 1 行を保存した。集計規則は §2.2 と同じで、sailfish・hypertext との比は同じラン内の p50 どうしで求める。添付は `direct-writer-4233-run1〜5.jsonl` の 5 ファイル（各 3 行）で、他の添付とは別である。絶対パス・ホスト名・利用者名を含む値が無いことを `grep` で確認した（除去・置換は無い）
- 添付データから集計値を再計算できる。fandhe の SSR rows1k の `p50_ms` は 5 ラン分が 0.1035・0.1031・0.1076・0.1460・0.1111 で、中央値は 0.1076、範囲は 0.1031〜0.1460 となり、§3.1 の表と一致する
- #4235 の時間計測は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を保存した。割り当て数は `cargo run --release --locked --manifest-path bench/node-borrow/Cargo.toml --features alloc-counter --bin allocs`（時間は出さない、同一プロセスで 3 回繰り返し一致を `deterministic` に出す）である。添付は `node-borrow-4235-run1〜5.jsonl` と `node-borrow-4235-allocs.jsonl` の 6 ファイルで、絶対パス・ホスト名・利用者名は含まない
- #4255 の計測は `cargo run --release --locked --manifest-path bench/escape-narrow/Cargo.toml` を 5 回実行し、標準出力の JSON 1 行を `escape-profile-4255-run1〜5.jsonl` に保存した。`ratio_p50.core_minimal_over_core` が主結果で、絶対パス・ホスト名・利用者名は含まない
