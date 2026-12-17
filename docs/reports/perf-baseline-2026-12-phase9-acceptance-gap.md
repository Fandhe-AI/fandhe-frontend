# 性能の再ベースライン（2026-12）: Phase 9 後の受入基準との差（§32.6〜§32.10）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

### 32.6 SSR と docs-site

fandhe の SSR と docs-site（5 ラン中央値、前 → 後）である。差は表示桁に丸める前の値（SSR は 4 桁、docs-site は生データの 3 桁）から出した。

| 系列 | 前（§29.6） | 後 | 差 | 後の 5 ランの範囲 |
|------|-------------|----|----|--------------------|
| SSR rows1k 描画のみ | 0.0983 ms | 0.0956 ms | −2.7% | 0.0939〜0.1053 |
| SSR rows1k 木構築込み | 0.1728 ms | 0.1703 ms | −1.4% | 0.1635〜0.1860 |
| SSR rows10k 描画のみ | 0.9537 ms | 0.9431 ms | −1.1% | 0.9230〜0.9585 |
| SSR rows10k 木構築込み | 1.6786 ms | 1.6731 ms | −0.3% | 1.6333〜1.7378 |
| SSR writer_rows1k | 0.1410 ms | 0.1445 ms | +2.5% | 0.1380〜0.1542 |
| SSR writer_fmt_rows1k | 0.1021 ms | 0.1006 ms | −1.5% | 0.0966〜0.1101 |
| docs-site total | 392.3 ms | 395.3 ms | +0.8% | 393.6〜401.4 |
| docs-site page_tree | 164.6 ms | 166.1 ms | +0.9% | 164.0〜168.0 |
| docs-site generate_pages | 56.6 ms | 56.3 ms | −0.5% | 53.7〜58.2 |
| docs-site search_index | 48.4 ms | 48.4 ms | +0.1% | 47.5〜48.5 |
| docs-site linkcheck | 47.8 ms | 49.9 ms | +4.3% | 48.7〜50.7 |

- #4363 が変えた `has_duplicate_keys_with`・`FxStrSet`・`AchievedNodes`・`KeyFlagSet` が SSR の描画経路に効くかを確かめた。`crates/xtask/src/bench_ssr.rs` は `keyed` を参照せず、`has_duplicate_keys*` の呼び出し元は `crates/core/src/keyed.rs` の keyed 差分の経路（`diff` 系）に限られる。bench-ssr のワークロードは、この経路を通らない。したがって SSR の −2.7% 等は、変更の効果ではなく環境の揺れと読む（範囲も前後で重なる）。docs-site（`generate_pages` 等）がこの経路を通るかは、確かめていない（未検証）
- 比較対象の SSR rows1k の変化は、JS 勢が +0.5〜+3.6%（lit +0.5、react +1.2、preact +1.3、svelte +1.6、vue +2.3、vanilla +2.3、solid +3.6）で、fandhe の −2.7% と逆向きである。ワークロードが変更箇所を通らない以上、fandhe の差は揺れの範囲と読む
- Rust 勢は、ラウンド 1 と 5 で 2〜2.5 倍遅く出た（ラウンド 1 は leptos 0.342、askama 0.314、hypertext 0.241、maud 0.228、sailfish 0.195 ms。ラウンド 5 も同程度）。§12.8・§19.6・§27.6・§29.6 と同じ傾向である（fandhe も 0.105 ms と +10% 程度で出た）。ただしラウンド 1 は、Rust 勢の直前に `mds_stores` が 336〜451%、`mdworker_shared` が 50% 前後で出ていた時間と重なる（§32.1）。ラウンド 1 の外れは、索引処理の影響を含んでいる可能性があり、切り分けていない。ラウンド 5 の Rust 勢の直前には CPU 10% 以上のプロセスが記録されておらず、索引処理だけでは外れを説明できない。ラウンド 3 の `networkserviceproxy`（30〜64%）の重なりでは外れは出ていない。5 ランの下側中央値は外れ値の影響を受け、leptos は 0.1777 → 0.1638 ms（−7.8%）、sailfish は 0.1010 → 0.0975 ms（−3.5%）、maud は 0.1073 → 0.1039 ms（−3.2%）などに動いた。外れ値の無いラウンド 2〜4 の範囲は、fandhe 0.0939〜0.0956、hypertext 0.0908〜0.0969、sailfish 0.0933〜0.0975、maud 0.1004〜0.1039、leptos 0.1456〜0.1638 ms である。Rust 勢どうしの順位は外れ値に左右されるため、SSR の順位は受入基準には使わない
- rows1k の描画のみの 5 ラン中央値は fandhe 0.0956、hypertext 0.0969、sailfish 0.0975 ms の順で、fandhe が先頭に見える。しかし差は 0.001 ms 台で、外れ値の無いラウンド 2〜4 では hypertext・sailfish の範囲が fandhe の範囲に重なり、下限は hypertext のほうが小さい。コードの改善ではなく、順位の変動と読む
- docs-site total は 5 ランが 393.6〜401.4 ms にまとまった。前はラウンド 2 が 430.7 ms で外れていたが、今回は外れが出ていない。5 ランの範囲は前 390.1〜430.7 ms、後 393.6〜401.4 ms で重なる。linkcheck の +4.3% も範囲（前 47.6〜49.0、後 48.7〜50.7）が一部重なり、揺れとして読む

### 32.7 受入基準に対する現状

#4181 の受入基準「CSR 全操作で 1 位か最速勢と同率、payload は Rust/WASM 勢で最小」に対する現状は、次の 4 項目いずれも満たしていない。数値は §32.3・§32.5 の 5 ラン中央値である。

| 項目 | fandhe | 比較相手 | 差 | 判定 |
|------|--------|----------|----|------|
| CSR create | 6.8 ms（4 位） | 1 位 vanilla 5.9 ms、vue 6.3、preact 6.4 | 1 位より 0.9 ms 遅い | 満たさない |
| CSR update | 2.2 ms（4 位タイ） | 1 位 lit 1.6 ms、react・preact 1.8 | 1 位より 0.6 ms 遅い | 満たさない |
| CSR clear | 0.7 ms（3 位タイ） | 1 位 vanilla 0.5 ms、preact 0.6 | 1 位より 0.2 ms 遅い | 満たさない |
| payload（gzip） | 43,983 B | Rust/WASM 勢の leptos 41,609 B | leptos より 2,374 B 大きい（前は 4,460 B）。Brotli は 36,565 B 対 34,788 B で 1,777 B | 満たさない |

- Phase 9 で動いたのは payload だけで、leptos との差は 4,460 → 2,374 B（gzip）に縮まった。CSR の 3 操作は、前後で 1 位との差が変わっていない（create −0.9 ms は同じ、update は −0.5 → −0.6 ms、clear −0.2 ms は同じ。いずれも揺れの範囲）
- create_op・update_op・clear_op の個別の差は、create_op −0.8 ms、update_op −0.5 ms、clear_op −0.2 ms である

### 32.8 受入基準に届かない理由（更新版）

§29.8 の表を、値と根拠を §32 の実測に差し替えて更新した版である。差ごとに、原因・根拠の節・方針を変えた場合の見込みを並べる。見込みは、実測は値と節を示し、実測が無いものは「推定」「未検証」と明記する。数値は本節の実測（§32.2〜§32.5）である。§29.8 自体は書き換えない。

| 差（§32 の値） | 原因 | 根拠の節 | 方針を変えた場合の見込み |
|----------------|------|----------|--------------------------|
| create 6.8 ms 対 vanilla 5.9 ms（−0.9）、create_op 1.4 ms 対 0.6 ms（−0.8） | §29.8 から変わらない。create total の大半は全 FW 共通の layout・描画（約 5〜6 ms）で、fandhe の差は op 段にある。数えた DOM 呼び出しは fandhe 4,031 回で、vanilla の 8,003 回より少ない。呼び出しが少ないのに op 段が遅い理由の候補は、各呼び出しが WASM-JS 境界を越える費用だが、時間の内訳を測っておらず未検証である。Phase 9 の変更は create の時間に効かなかった | §3.9、§13.2、§20、§28.4、§29.8、§32.3、§32.4 | create の 1 回呼び出し化は create_op を 1.4 → 1.0 ms に縮めた（実測、§28.4）。preact・vue と同率になるが、vanilla の 0.6 ms には届かない。create total は 6.9 → 6.6 ms で範囲が重なり、改善とは言えない（§28.7）。payload は gzip +573 B。製品化していない（#4349）。残る 0.4 ms の op の差の原因は未検証 |
| update 2.2 ms 対 lit 1.6 ms（−0.6）、update_op 0.6 ms 対 0.1 ms（−0.5） | §29.8 から変わらない。行単位の dirty 追跡（signal 相当）を持たず、全行を照合する。非採用の設計である（`docs/policy/intentional-non-adoption.md` §3.4）。加えて、外部変更からの自己修復のための DOM 読み出し（2,213 回、§32.4）と、REQ-1 の既定エスケープの維持が残る。Phase 9 の値型統一で update の `apply` 段の確保量は +33,776 B 増えたが、update の時間は揺れの範囲だった | §6.1、§19.8、§27.3、§29.8、§32.3、§32.4 | 推定の上限: update_op の差 0.5 ms を全部消しても total は約 1.7 ms で、lit の 1.6 ms と同率かどうかの境目である（推定・未検証）。読み出しを 800 回減らしても total は動かなかった（§27.3）ため、読み出しの削減だけでは届かない見込みである。signal 相当の導入は、§3.4 の再評価トリガー（単一状態機械の全再評価コストが性能受入基準を超えることの実測）を満たすかの判断が要る |
| clear 0.7 ms 対 vanilla 0.5 ms（−0.2） | §29.8 から変わらない。原因は特定していない。候補は旧木の drop（dealloc 10,026 回）と、DOM 読み出し 14 回（vanilla は 0 回）である。どちらも未検証 | §3.9、§6.9、§28.4、§29.8、§32.4 | talc-claim では clear の `mean_ms` が −5.4% だった（実測、§28.4）が、talc は入れないと決めた（#4348）。それ以外は未検証 |
| payload 43,983 B 対 leptos 41,609 B（+2,374 B、gzip）、Brotli 36,565 B 対 34,788 B（+1,777 B） | 差は wasm 側にある（+3,250 B）。glue JS は fandhe のほうが小さい（−867 B）。hashbrown の値型統一（#4363）は gzip −2,086 B・Brotli −1,284 B と実測で効き、見込み（−2,195 B・−1,393 B、§30.5）の 95%・92% だった。それでも差は残る。`apply_keyed_list_core` 系は fail-closed の照合・自己修復・キャッシュの経路を含み、まれな経路は `match` の中に散っている。allocator は dlmalloc である | §3.7.1、§8.6.1、§12.6.2、§15.2、§26、§28.5、§30.5、§32.5 | 次の 3 案がある。(1) `-Oz`: pin の wasm-opt 116 で `-Os` に対し gzip +53 B（+0.12%）で、基準を満たさず不採用にした（実測、§31.6）。(2) `NestedFieldSet`（`String` → `()`）の値型統一: twiggy の shallow size で約 2.4 KB（raw、§30.5）あるが、公開型の変更を伴い未着手である（§30.9）。gzip では raw より小さくなる見込みで、差の 2,374 B を単独で埋めるには足りない可能性が高い（推定・未検証）。(3) talc-claim: 実測で gzip −2,764 B（§28.5）。単純に引くと 41,219 B で leptos を下回る計算になるが、ビルドパス差と加算の成否は未検証で、talc は入れないと決めた（#4348）。intern・0.2.130・自前ローダーは効果が無いか増える（§22〜§24）。自己修復の経路を削れば減るが、その場合は fail-closed をやめることになる（未検証）。fandhe-thin は leptos より小さいが、同じアプリではない参考構成で、受入基準の比較相手ではない |

- SSR は #4181 の受入基準に含まれていないため、この表には入れない。事実は §32.6 のとおりで、変更の影響は無く、順位は外れ値に左右される。leptos との前後は判断しない
- 4 つの差のうち、Phase 9 で縮んだのは payload だけである。CSR の 3 操作は、1 つの変更では消せない。create_op は 1 回呼び出し化で preact・vue 並みまで縮むが、vanilla との差は残る。update は signal 相当の導入が要り、clear は原因が未特定である。payload は hashbrown の統一で半分近く縮んだが、残る 2,374 B は単独の案では埋まる見込みが立っていない

### 32.9 採用しなかった案と後続案（更新）

§29.9 の表から、状態が変わった行を更新した版である。変わらない行は §29.9 のとおりで、ここには再掲しない。

| 案 | 状態 | 理由 | 根拠 |
|----|------|------|------|
| `-Oz` の pin 環境（wasm-opt 116）での検証 | 検証済み・不採用（#4357） | gzip +53 B（+0.12%）で、現行より小さくない。Brotli −22 B・raw −250 B で、差は 0.3% 未満 | §31.6 |
| hashbrown の単相化 | 製品化済み（#4363） | 合計 gzip −2,086 B・Brotli −1,284 B（実測）。見込みの 95%・92%。CSR の時間は揺れの範囲。update の `apply` 段の確保量が +33,776 B、create の `apply` 段が +49,152 B | §30.5、§32.3〜§32.5 |
| `NestedFieldSet` の値型統一 | 未起票・承認待ち | 公開型（`String` → `()`）の変更を伴う。shallow size は約 2.4 KB（raw）で、gzip での効果は未検証 | §30.9 |

- #4281 の案 A〜D は、起票していない（承認待ち）まま変わらない。SSR の指標に効く案で、CSR と payload の受入基準には効かない
- 親 #4181 配下では Phase 10（#4365）が並行して進んでいる。本節にはその結果を含まない
- 起票が要る事項は、承認が出るまで起票しない。#4181 を close するかは、本節を判断材料としてユーザーが決める

### 32.10 再現手順・生データ

- 生データ: [`docs/reports/assets/perf-rebaseline-2026-12h/`](assets/perf-rebaseline-2026-12h/)
  - `ssr-run1〜5.jsonl`、`csr-run1〜5.jsonl`、`docs-site-run1〜5.jsonl`、`payload.jsonl`、`counters.jsonl`、`counters-stages.jsonl`（12g と同名）
  - `quiet.log`: 採用した 2 組目の各ラン直前・直後の 1 分 load average と、CPU 10% 以上のプロセスのコマンド名・CPU%、ビルド前後の静かさの確認の記録、待ち直しの記録、ラン開始・完了のイベント
  - `quiet-set1.log`: 不採用とした 1 組目の同じ記録
  - `env-and-sha.txt`: 環境と、wasm の sha256 の照合結果（§29 の値を含む）
  - `quiet*.log` にはユーザー名・PID・パスを入れていない。`csr-*`・`counters*` は `notes` から Chrome 実行ファイルのパスを除いた
- 手順: `(cd bench/csr && npm ci --ignore-scripts)` のあと `bench/csr/fandhe/build.sh`・`node bench/csr/build.mjs`・`BENCH_ALLOC_COUNTER=1` の別ビルドで成果物を作り、`bench/PROTOCOL.md` §7 のとおり、ラウンドごとに全フレームワークを交互に回す。SSR は `cargo run -p xtask --release --locked -- bench-ssr`・`node bench/ssr/run_ssr.mjs`・`bench/ssr-rust` の 6 メンバー、CSR は `node bench/csr/run_csr.mjs`、docs-site は `FANDHE_DOCS_SITE_TIMINGS=1 target/release/docs-site --out <dir>`、payload は `node bench/payload/measure.mjs`、counters は `node bench/csr/run_counters.mjs [--stages]` である
- 計測ドライバー（zsh）・集計スクリプト・静かさの確認スクリプトは、§2.4・§27・§29 と同じくリポジトリへ入れていない（Mac mini の作業ディレクトリにある）

