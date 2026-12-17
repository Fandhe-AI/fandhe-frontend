# wasm 向けアロケータ差し替え（dlmalloc → 軽量アロケータ）の導入評価

## 背景・トレーサビリティ

- ルート: #1371（CSR 性能・wasm payload 改善トラッキング）
- 親: #1386（Phase 4: wasm payload 削減）
- 本イシュー: #1389（アロケータ差し替えの導入評価。実装・依存追加はしない）

`#1371` 本文の twiggy 実測で、dlmalloc（wasm32-unknown-unknown の既定アロケータ）
が CSR wasm payload raw の約 9.4%（約 8.0KB）を占めることが判明していた。
本イシューは軽量アロケータ（lol_alloc / talc）への差し替えでこの領域を削減
できるかを評価する。`wee_alloc` は unmaintained（後述）のため候補から除外
する。

先行 2 件（`docs/ci/wasm-opt-adoption-evaluation.md` の #1387・#1388）と同じ
計測手順・判定基準（プロファイル/内訳分析の実測、create/update/clear の
op_ms ±5% 目安）を踏襲する。**成果物は本評価文書のみであり、依存クレート
追加・アロケータ差し替え実装は一切コミットしない**（依存追加はユーザー
承認事項、REQ-3・`.claude/rules/coding-rust.md`）。

## 候補

| 候補 | 最新バージョン | 最終リリース | 保守状況 |
|---|---|---|---|
| lol_alloc | 0.4.1 | 2024-02-24 | 最終リリースから約 2 年半、以降の更新なし |
| talc | 5.0.4 | 2026-06-18 | 直近まで継続的にリリース（v5 系がメジャー刷新済み） |
| wee_alloc | （除外） | - | RUSTSEC-2022-0054（`informational = "unmaintained"`）。メモリリーク既知問題あり、maintainer 自身が「wasm32 既定アロケータへの切替を推奨」と明記 |

（バージョン・リリース日は crates.io sparse index を本評価実施時
〔2026-08-24〕に直接照会して確認した実測値。`version-bump-guard` と同じ
`https://index.crates.io` 照会方式）

## 計測環境

- 計測対象: `bench/csr/fandhe/`（bench 専用の独立ワークスペース、glue
  クレート `fandhe-bench-csr-wasm`）
- ツール: `cargo build --target wasm32-unknown-unknown --release` →
  `wasm-bindgen --target web`（0.2.127）→ `wasm-opt -Os`（116、`build.sh`
  の既定パイプラインをそのまま使用）
- payload 計測: `bench/payload/measure.mjs --framework fandhe`（raw / gzip -9、
  1 回実行で決定的）
- 実行時間計測: `bench/csr/run_csr.mjs --framework fandhe`（create/update/clear
  の `op_ms`、システム chromium 151.0.7922.108、`--no-sandbox`）を各構成
  5 回実行し mean を比較（#1387/#1388 と同一手順）
- 内訳分析: `wasm-opt -Os -g` で name section 付き変種を生成し
  `twiggy top -n 3000` で dlmalloc 名前空間の shallow bytes を合算
- 依存グラフ: `cargo metadata` / `cargo tree`
- advisories: プリビルト cargo-deny 0.19.8（`tools/ci/ensure-gate-tools.sh`
  の pin と同一バージョン）+ ルート `deny.toml` で `cargo deny check advisories`
  を実行（RustSec advisory-db への到達性あり、正常応答を確認）
- すべて一時変更（`bench/csr/fandhe/Cargo.toml` / `Cargo.lock` / `src/lib.rs`
  への `#[global_allocator]` 一時追加）として計測し、計測ごとに
  `git checkout -- bench/csr/fandhe` で復元した（本 PR には一切含まれない。
  `git status` で作業ツリーがクリーンであることを最終確認済み）

## dlmalloc の内訳（ベースライン、twiggy）

`wasm-opt -Os -g` 変種（named wasm、121,513B）の twiggy top 3000 件から
`dlmalloc[...]::` 名前空間の shallow bytes を合算すると **7,029B（named wasm
比 5.8%）** だった。`malloc` 単体で 4,626B（3.81%）と最大の単一シンボル。
`#1371` 本文の実測（raw wasm 比 9.4%・約 8.0KB）とはビルド条件（プロファイル・
最適化フラグの版数差）が異なるためオーダーは一致するが数値は完全一致しない。
いずれにせよ dlmalloc が payload の無視できない割合を占めることは本評価でも
再確認できた。

## payload 実測（`bench/payload/measure.mjs --framework fandhe`）

| 構成 | wasm raw | wasm gzip | 合計 raw | 合計 gzip | wasm gzip 差分 |
|---|---:|---:|---:|---:|---:|
| dlmalloc（現状、ベースライン） | 98,680 B | 41,348 B | 107,046 B | 44,353 B | - |
| lol_alloc 0.4.1（`AssumeSingleThreaded<FreeListAllocator>`） | 91,227 B | 38,215 B | 99,593 B | 41,220 B | **-3,133 B（-7.6%）** |
| talc 5.0.4（`talc::wasm::WasmDynamicTalc`） | 92,477 B | 38,779 B | 100,843 B | 41,784 B | **-2,569 B（-6.2%）** |

いずれも判定基準（追加削減 5% 以上）を上回る payload 削減を確認した。ただし
`wasm-opt-adoption-evaluation.md` の wasm-opt 導入時（追加 16.0% 減）と比較
すると削減幅は小さい。

## CSR 実行時間実測（`bench/csr/run_csr.mjs --framework fandhe`、5 回 mean）

| 経路 | dlmalloc（baseline） | lol_alloc | talc |
|---|---:|---:|---:|
| create_op_ms | 3.247 ms | 3.205 ms（-1.3%） | 3.383 ms（**+4.2%**） |
| update_op_ms | 1.937 ms | 2.025 ms（**+4.5%**） | 2.070 ms（**+6.9%、誤差範囲超過**） |
| clear_op_ms | 1.281 ms | 1.188 ms（-7.2%） | 1.278 ms（-0.2%） |

各構成 `rows_ok` / `escape_ok` は全 5 回 PASS（既定エスケープの代理検証も
問題なし）。update 経路（keyed diff の HashMap/Vec 確保・解放が最も密な
経路、`crates/core/src/keyed.rs` の `insert_or_move_pass` 等）が両候補とも
他経路より悪化幅が大きく、事前の予想（「断片化・確保速度の実挙動」評価軸）
どおりの結果だった。

- **talc**: update_op_ms が +6.9% と ±5% 目安を明確に超過。`WasmDynamicTalc`
  （`WasmGrowAndClaim` ソース）は OOM のたびに新規ヒープを確保する設計
  （crate doc: 「常に新規ヒープを作る。前ヒープを extend しない設計のため
  fragmentation は増えるが wasm module サイズは小さくなる」）であり、
  keyed diff の頻繁な確保・解放パターンとの相性が payload 削減の効果を
  相殺している可能性がある。
- **lol_alloc**: update_op_ms +4.5% は ±5% 目安の範囲内。ただし
  `FreeListAllocator` は O(free list 長) の確保・解放特性を持つ設計であり、
  本評価で使用したワークロード（100 行）より大きい一覧では悪化が顕在化
  する可能性がある（本評価では未検証）。

## 依存グラフ影響

`bench/csr/fandhe/` は独立ワークスペース（`[workspace] members = ["."]`）
であり、root ワークスペース（`members = ["crates/*"]`、標準サーバー構成の
依存上限計測対象）には一切波及しない。参考として一時追加時の推移的依存は
以下のとおり（いずれも `build.rs` なし、`cargo metadata` で確認）。

| 候補 | 追加パッケージ | 内訳 |
|---|---|---|
| lol_alloc 0.4.1 | 4 件 | `lol_alloc` → `spin` → `lock_api` → `scopeguard` |
| talc 5.0.4 | 4 件 | `talc` → `allocator-api2` / `lock_api` → `scopeguard` |

いずれも既存の `bench/csr/fandhe/` 依存総数 28 件（一時追加後）に収まり、
「標準サーバー構成（root workspace、REQ-3 の 60 件/深さ 6 上限）へは wasm
限定依存が波及しない」ことを確認した。

## cargo-deny advisories 照合

一時追加状態のワークスペースでプリビルト cargo-deny（0.19.8、
`tools/ci/ensure-gate-tools.sh` と同一 pin）+ ルート `deny.toml` を用いて
`cargo deny check advisories` を実行した。lol_alloc / talc いずれの構成も
`advisories ok`（違反 0 件）だった。wee_alloc は候補調査段階で
RUSTSEC-2022-0054（unmaintained・メモリリーク既知問題）が確認できたため、
本節の一時導入検証の対象からそもそも除外している。

## unsafe 境界の評価（採用時の適用範囲設計に直結する差異）

`bench/csr/fandhe/src/lib.rs` は `#![deny(unsafe_code)]`（`crates/wasm-client`
と同方針、`#[wasm_bindgen]` 展開コードが内部 `unsafe` を含むため `forbid`
ではなく `deny`）を既に採用している。この lint 下で両候補を実装した結果、
**利用側コードでの unsafe 必要性に明確な差**が出た。

- **lol_alloc**: `AssumeSingleThreaded::new(...)` の呼び出しに
  `unsafe { ... }` ブロックが必須（`AssumeSingleThreaded` は非 `Sync` な
  `FreeListAllocator` を「実際には単一スレッドでしか使わない」という
  利用者の保証のもとで `Sync` とみなすラッパのため、構造的に unsafe を
  要求する設計）。`#![deny(unsafe_code)]` のまま素朴に実装するとコンパイル
  エラーになり、`#[allow(unsafe_code)]` によるローカルなオプトアウトが
  必要だった（本評価で実際に発生・回避を確認済み）。
- **talc**: `talc::wasm::new_wasm_dynamic_allocator()`（`WasmDynamicTalc`
  を返す `pub const fn`）は関数シグネチャ自体が `unsafe` ではなく、内部の
  `unsafe` 実装（`Claim`・`TalcSyncCell` 等）はすべて talc クレート内に
  完全にカプセル化されている。`#![deny(unsafe_code)]` を変更せず、
  利用側コードに `unsafe` を一切書かずにコンパイルが通ることを確認した
  （`#[allow(unsafe_code)]` 等のオプトアウトなし）。

この差は「Step 6 の適用範囲設計」に直結する: talc の `WasmDynamicTalc` 経路
は `crates/wasm-client` が CI `forbid-unsafe` ジョブ（`#![deny(unsafe_code)]`
+ 自作 unsafe 0 件の機械強制）で守っている契約と構造的に両立するが、
lol_alloc は現行 CI 契約と衝突するため、案 B（`crates/wasm-client` の
opt-in feature としての組み込み）は lol_alloc では成立せず、案 A（leaf
glue クレート限定・`#[allow(unsafe_code)]` の局所オプトアウト前提）でしか
採用できない。

## 適用範囲の設計比較（採用時、本イシューでは実装しない）

- **案 A: leaf glue クレート側にのみ配置**（`bench/csr/fandhe` /
  `templates/app/wasm` / `examples/interactive-view-transitions/wasm`）。
  いずれも独立ワークスペースのため root 依存グラフ・dist-server 配布
  バイナリへ構造的に波及しない（本評価で実測確認済み）。lol_alloc 採用時は
  `templates/app` が生成するユーザープロジェクトへ `#[allow(unsafe_code)]`
  を配ることになる点が案 A でも残るデメリット。talc（`WasmDynamicTalc`）
  採用時はこの懸念がない。
- **案 B: `crates/wasm-client` の opt-in feature**（`#[cfg(all(target_arch =
  "wasm32", feature = "..."))]`）。root workspace へ依存が入るため
  check-deps・`docs/policy/unsafe-boundary.md`・CI `forbid-unsafe` ジョブとの
  整合が必要。talc の `WasmDynamicTalc` は unsafe を要求しないため理論上
  成立し得るが、lol_alloc は成立しない（前節参照）。
- いずれの案でも `#[global_allocator]` は wasm32 限定 cfg・独立ワークスペース
  隔離により配布サーバーバイナリ（`crates/dist-server`）へ波及しないことを
  不変条件とする（本評価では dist-server 側の変更は一切行っていない）。

## 採否判定

**現時点では両候補とも見送りを推奨する**。

- **talc**: 保守状況・unsafe 境界の両面で最も有望（安全な wasm 専用 API・
  直近まで活発なリリース）だが、**update_op_ms が +6.9% と判定基準（±5%
  目安）を明確に超過**したため、`docs/ci/wasm-opt-adoption-evaluation.md`
  の #1387 節と同じ「payload 削減は確認できたが実行時間の悪化を理由に
  不採用」という判断を踏襲する。
- **lol_alloc**: payload 削減（-7.6%）・op_ms（update +4.5%、辛うじて
  ±5% 目安の範囲内）の両方は判定基準を満たすが、(1) 利用側コードに
  `unsafe` を要求し `#![deny(unsafe_code)]` との衝突を local
  `#[allow(unsafe_code)]` でしか回避できない、(2) 最終リリースが
  2024-02-24 で 2 年半以上更新がなく `wee_alloc` と同様の unmaintained
  リスクを将来抱える懸念がある、(3) `FreeListAllocator` の O(free list 長)
  特性は本評価のワークロード（100 行）でしか検証しておらず、より大きい
  一覧規模での悪化再現性が未検証、の 3 点を理由に、数値基準を満たすのみ
  では採用を推奨しない。

いずれも「別イシューでユーザー承認を得たうえでの採用」に進める根拠が
現時点では不足していると判断する。

**追記（イシュー #1412、2026-08-24）**: 上記時点では未確定だった talc の
系統 1・系統 2 の優先順位について、ユーザー判断により**系統 2
（`WasmArenaTalc`、固定 arena）は不採用を確定、系統 1（`WasmDynamicTalc`、
unsafe 不要）は見送りを継続**した。「両候補とも見送り」という結論自体は
維持される。判断の詳細・理由は下記「ユーザー判断（イシュー #1412、
2026-08-24）」節を参照。

**追記（イシュー #4348/#4350、2026-12-14）**: Mac mini での再計測でも系統 1 は
基準を満たさず、talc を製品へ入れない決定が下された。「両候補とも見送り」は
継続する。詳細は末尾「ユーザー判断（イシュー #4348、2026-12-14 JST）と記録
（イシュー #4350）」小節を参照。

## 再評価トリガー

- talc: `WasmGrowAndClaim` 以外のヒープ管理ソース（例: 固定サイズ
  arena を `Claim::array` で事前確保する構成）や `WasmBinning` 以外の
  binning 設定で update_op_ms の悪化が ±5% 目安に収まることが実測で
  確認できた場合 → **2026-08-24 時点で条件付き充足**（下記「再評価トリガー
  充足判定（イシュー #1408、2026-08-24）」節参照。固定サイズ arena 構成
  〔`WasmArenaTalc`〕は update_op_ms +3.42%〔marginal、baseline とレンジ
  重複あり〕と目安内に収まる一方、`WasmGrowAndClaim`〔`WasmDynamicTalc`、
  #1389 と同一構成〕は現行ベースラインへの再測定でも +6.19% と依然
  超過し、判定基準を満たす構成は lol_alloc と同型の unsafe 要件を新たに
  獲得する tradeoff を伴う。実装 issue 化はユーザー承認事項のため本
  イシューでは提案のみ行う）。**#1412（2026-08-24）でユーザー判断により
  下記へ更新**: 上記の条件付き充足判定・「別イシューで比較検討」という
  保留は解消済み（「ユーザー判断（イシュー #1412、2026-08-24）」節
  参照）。**現行のトリガーは次のとおり**: update 経路の更なる改善または
  talc 側の性能改善により、系統 1（`WasmDynamicTalc`、unsafe 不要）の
  update_op_ms 悪化が ±5% 目安内へ収まる実測が得られた場合に再評価する。
  unsafe（利用側 `#[allow(unsafe_code)]`）を要求する構成（`WasmArenaTalc`
  等の系統 2）は #1412 のユーザー判断により再評価対象から除外する。
  **#4348（2026-12-14 JST）のユーザー判断により次へ更新**: #4318 と #4347
  の計測で、系統 1 の talc-claim は `mean_ms` では ±5% 目安内に収まったが、
  主指標の p50 では update_op が 1 段（+20%）超過した。再評価するのは、標準
  計測機（Mac mini）で追加ランを取り、update_op の差が p50 の刻み（0.1 ms）の
  揺れかどうかを確かめられた場合とする。系統 2 の除外（#1412）は維持する
- lol_alloc: 保守が再開され（新規リリース・issue 対応の実績）
  unmaintained リスクが解消した場合、または `#![deny(unsafe_code)]` を
  維持したまま unsafe を要求しない代替 API が提供された場合 →
  **2026-08-24 時点で非充足**（下記判定節参照）
- Vue 水準（gzip 約 22KB）到達を明確な目標とする場合で、かつ他の
  payload 削減余地（`docs/ci/wasm-opt-adoption-evaluation.md` の
  「コード側削減の見送り」節で先送りした内訳分析）を先に消化してもなお
  不足する場合
- 候補クレートのメンテ状況・stable での代替手段（例: nightly
  `panic_immediate_abort` の stable 化に伴うアロケータ側最適化の登場）に
  大きな変化があった場合

## 再評価トリガー充足判定（イシュー #1408、2026-08-24）

親 #1405（wasm payload 残レバー一覧）配下。上記の talc・lol_alloc 再評価
トリガーが現時点で充足しているかを実測・照会で判定した記録。**成果物は
本評価文書の追記のみであり、依存クレート追加・アロケータ差し替え実装は
一切コミットしない**（先行 2 件・本文書冒頭と同じ方針）。

### (c) talc: `WasmGrowAndClaim` 以外のヒープ管理ソースでの再実測

計測環境・手順は本文書「計測環境」節と同一（`bench/csr/fandhe/` への
一時追加、計測後 `git checkout -- bench/csr/fandhe` で復元）。本判定は
**2 系統**を実測した:

1. `WasmDynamicTalc`（`talc::wasm::new_wasm_dynamic_allocator()`、#1389 が
   検証した `WasmGrowAndClaim` ソースそのもの）を、#1394/#1397/#1402 で
   update 経路のホットパスが縮小された**現行 main のベースラインに対して
   再測定**する（判別実測: op_ms 悪化が縮小したのがベースライン側の改善
   によるものか、ヒープ管理ソースの変更によるものかを切り分ける）
2. 再評価トリガーが明示する「固定サイズ arena を事前確保する構成」として
   `talc::wasm::WasmArenaTalc`（`new_wasm_arena_allocator` + 4MiB 固定
   `MaybeUninit<u8>` 配列）を実装し実測する

`new_wasm_dynamic_allocator()` は `pub const fn`（非 unsafe）だが、
`new_wasm_arena_allocator` は `unsafe fn`（呼び出し側が「渡した配列を
他のコードから変更しない」ことを保証する契約）であり、系統 2 のみ
`#[allow(unsafe_code)]` のローカルオプトアウトを要した。

#### payload 実測（ベースライン再計測、dlmalloc）

本イシュー実施時点（#1394/#1397/#1402 反映後）の main で再計測した
dlmalloc ベースラインは以下（#1389 実測値とほぼ一致、誤差はビルド条件の
版数差）:

| 構成 | wasm raw | wasm gzip | 合計 gzip |
|---|---:|---:|---:|
| dlmalloc（本イシュー再計測ベースライン） | 98,683 B | 41,341 B | 44,346 B |
| talc 5.0.4（`WasmDynamicTalc`、系統 1） | 92,480 B | 38,786 B | 41,791 B |
| talc 5.0.4（`WasmArenaTalc`、系統 2、4MiB 固定 arena） | 92,481 B | 38,766 B | 41,771 B |

両系統とも wasm gzip **約 −2,555〜−2,575 B（約 −6.2%）**で、#1389 の
`WasmDynamicTalc` 実測（−6.2%）とほぼ同水準の payload 削減を確認した
（ヒープ管理ソースの違いは payload にはほぼ影響しない）。

#### CSR 実行時間実測（`op_ms`、各系統 5 回 mean、範囲は 5 サンプルの min〜max）

| 経路 | dlmalloc（baseline、範囲） | 系統 1: `WasmDynamicTalc`（範囲） | 系統 2: `WasmArenaTalc`（範囲） |
|---|---:|---:|---:|
| create_op_ms | 3.246 ms〔3.228〜3.272〕 | 3.326 ms +2.46%〔3.284〜3.368〕 | 3.381 ms +4.14%〔3.312〜3.472〕 |
| update_op_ms | 1.965 ms〔1.936〜2.008〕 | **2.086 ms +6.19%〔2.048〜2.156〕（誤差範囲超過）** | **2.032 ms +3.42%〔1.944〜2.128〕（誤差範囲内、ただし境界に近く baseline と範囲が重なる marginal な結果）** |
| clear_op_ms | 1.290 ms〔1.208〜1.360〕 | 1.296 ms +0.50%〔1.252〜1.372〕 | 1.294 ms +0.31%〔1.252〜1.404〕 |

各系統・各構成 5 回すべて `rows_ok`/`escape_ok` PASS。

**系統 1（`WasmDynamicTalc`、#1389 と同一構成）は現行ベースラインに対して
再測定しても update_op_ms +6.19% と ±5% 目安を依然超過する**。#1389
実測（+6.9%）とほぼ同水準であり、#1394/#1397/#1402 のホットパス縮小は
この系統の判定を覆さない。

**系統 2（`WasmArenaTalc`、固定 arena）のみが +3.42% で判定基準内**に
収まった。ただし baseline の update_op_ms 範囲〔1.936, 2.008〕と系統 2 の
範囲〔1.944, 2.128〕は重なっており（系統 2 のばらつき幅は baseline の
約 2.5 倍）、n=5 の平均値差としては ±5% 目安を下回るものの、明確な分離
（#1387 の -Oz 判定・系統 1 のように前後レンジが重ならない状態）とまでは
言えない **marginal な結果**である（#1389 が lol_alloc の +4.5% を「辛うじて
±5% 目安の範囲内」と評した表現と同種の留保が必要）。

#### unsafe 境界・依存グラフの再確認

- 系統 2（`WasmArenaTalc`）の `new_wasm_arena_allocator`（`unsafe fn`）
  呼び出しには `#[allow(unsafe_code)]` のローカルオプトアウトが必要だった
  （本評価で実際に確認）。系統 1（`WasmDynamicTalc`、`pub const fn`、
  非 unsafe）とは異なり、`WasmArenaTalc` 系は「固定配列を外部から変更
  しない」という呼び出し側契約を伴うため構造的に unsafe を要求する
- **この unsafe 要件は、本文書「採否判定」節が lol_alloc を退けた理由
  (1)（「利用側コードに `unsafe` を要求し `#![deny(unsafe_code)]` との
  衝突を local `#[allow(unsafe_code)]` でしか回避できない」）と同型の
  制約である**。つまり判定基準を満たす系統 2 は、判定基準を満たさない
  lol_alloc が抱えていたのと同種の unsafe コストを新たに負っており、
  「talc は unsafe 不要」という本文書の従来の前提（下記「案 B」補正参照）
  は `WasmArenaTalc` には当てはまらない
- **「適用範囲の設計比較」節の案 B 記述の補正**: 同節は「talc の
  `WasmDynamicTalc` は unsafe を要求しないため理論上成立し得る」と
  書いているが、これは系統 1（`WasmDynamicTalc`）にのみ当てはまる。
  判定基準を満たす系統 2（`WasmArenaTalc`）は利用側 unsafe を要求する
  ため、案 B（`crates/wasm-client` の opt-in feature、CI `forbid-unsafe`
  ジョブとの整合が前提）は lol_alloc と同様に**成立しない**。系統 2 の
  採用を検討する場合は案 A（leaf glue クレート限定・`#[allow(unsafe_code)]`
  の局所オプトアウト前提）に限られる
- 依存グラフ: `cargo metadata` で 28 パッケージ（#1389 の talc 実測時と
  同数、系統 1・2 とも同一）、`build.rs` なし、root workspace への波及なし
  （独立ワークスペース隔離、本文書「依存グラフ影響」節と同じ確認手順）
- `cargo deny check advisories`（プリビルト 0.19.8、系統 2 で確認）:
  `advisories ok`（違反 0 件）

#### 判定

**トリガー文言としては充足するが、条件付き**。再評価トリガーの文言
（`WasmGrowAndClaim` 以外のヒープ管理ソースで update_op_ms の悪化が ±5%
目安に収まる）は系統 2（`WasmArenaTalc`、固定 4MiB arena）でのみ満たされ、
`WasmGrowAndClaim`（系統 1 = #1389 と同一構成）は現行ベースラインでも
再度不採用水準（+6.19%）である。系統 2 の結果は次の 2 点により「クリーンな
勝利」ではなく **tradeoff を伴う結果**として扱う:

1. op_ms 判定基準を満たす構成が、同時に lol_alloc を退けた理由と同型の
   unsafe 要件を新たに獲得している（上記「unsafe 境界」節）
2. n=5 の update_op_ms は baseline とレンジが重なる marginal な差である

payload 削減（gzip 約 −6.2%）自体は #1389 の判定基準（追加削減 5% 以上）を
満たす。

以下の残存論点を含め、「別イシューでユーザー承認を得たうえで採用可否を
比較検討する」ことを本イシューの結論として提案するに留め、実装
issue 化そのものはユーザー承認事項として本 PR では起票しない
（`.claude/rules/out-of-scope-tracking.md`）:

- 系統 1（unsafe 不要・op_ms 基準未達）と系統 2（op_ms 基準内・unsafe
  必須・marginal）のどちらを優先するか自体が採用可否の中心論点であり、
  「talc は unsafe 不要」という前提だけでは決められない
- 固定 arena サイズ（本評価では 1,000 行ワークロードに対し 4MiB を選定）
  は用途依存のパラメータであり、`templates/app`/`examples/` 等の実配布
  経路へ適用する場合はワークロード特性に応じたサイズ設計・OOM 時の
  挙動（arena 超過時は `ErrOnOom` 相当でアロケーション失敗、
  `WasmGrowAndClaim` のような自動拡張がない）の検討が別途必要
- 系統 2 の marginal な op_ms 差は n=5 の限定サンプルによるものであり、
  採用検討時はより多い試行回数・複数マシンでの再現性確認が必要

### (d) lol_alloc: 保守再開の有無

crates.io sparse index（`https://index.crates.io/lo/l_/lol_alloc`、
`version-bump-guard` と同方式）を 2026-08-24 に直接照会したところ、
公開バージョンは 0.1.0〜0.4.1 の 8 件のみで、0.4.1（`pubtime`:
`2024-02-24T03:37:11Z`）より後のリリースは存在しなかった。

GitHub リポジトリ（`Craig-Macomber/lol_alloc`）を `gh api` で確認したところ:

- 最終 push: `2024-02-24T03:39:20Z`（0.4.1 リリースコミットと同時刻）
- 以降のコミット・issue・PR 活動: なし（`updated_at` は issue の
  ラベル変更等を含めても 2024-02-24 が最新）
- open issue は 1 件（#3「Faster freeing allocator」、2023-09-16 以降
  更新なし）のみで、保守再開の兆候はない

**判定: 非充足**。0.4.1 リリースから約 2 年半、コミット・リリース・
issue 対応のいずれにも活動再開は確認できず、本文書「採否判定」節が
懸念した unmaintained リスクは解消していない。unsafe を要求しない
代替 API の提供も確認できなかった。

### 総括

本イシュー（#1408）で判定した 2 件の再評価トリガーのうち、**talc（(c)）は
条件付き充足（`WasmArenaTalc` 固定 arena 構成のみ op_ms 基準内、ただし
lol_alloc と同型の unsafe 要件を新規に負い marginal な差でもある）、
lol_alloc（(d)）は非充足**という結果になった。talc は「クリーンに基準を
満たす」結果ではなく、系統 1（unsafe 不要・基準未達）と系統 2（基準内・
unsafe 必須・marginal）のどちらを優先するかという新たな tradeoff の
比較検討が必要な状態にある。この比較検討・採用可否判断は、上記「残存
論点」（系統選択・arena サイズ設計・再現性確認）を含めてユーザー承認を
得たうえで別イシューとして起票することを提案する（本 PR では起票しない）。
lol_alloc は引き続き見送りを継続する。

## ユーザー判断（イシュー #1412、2026-08-24）

上記「総括」節が提案していた「系統 1・系統 2 のどちらを優先するかの比較
検討を、別イシューとしてユーザー承認を得たうえで起票する」という保留は、
本イシュー #1412 で下された次のユーザー判断により解消した。

- **系統 2（`WasmArenaTalc`、固定 arena）は不採用を確定する**。op_ms 判定
  基準（update_op_ms +3.42%、marginal ながら ±5% 目安内）は満たすものの、
  `new_wasm_arena_allocator` が `unsafe fn` であり利用側に
  `#[allow(unsafe_code)]` のローカルオプトアウトを要求する。この unsafe
  要件は、本文書「採否判定」節が lol_alloc を退けた理由 (1)（「利用側
  コードに `unsafe` を要求し `#![deny(unsafe_code)]` との衝突を local
  `#[allow(unsafe_code)]` でしか回避できない」）と同型であり、安全性を
  優先して採用しない。
- **系統 1（`WasmDynamicTalc`、unsafe 不要）は見送りを継続する**。
  update_op_ms +6.19%（#1389 実測の +6.9% と同水準で、
  #1394/#1397/#1402 のホットパス縮小後も再現する悪化）が ±5% 目安を
  超過している。payload gzip 約 −6.2%（約 −2.56KB）の削減は初回ロード
  1 回きりの便益である一方、update_op_ms の悪化は CSR の更新操作
  ごとに払い続けるコストであり、非対称である。ツリー #1371（CSR
  op 時間短縮）が積み上げてきた成果の一部を打ち消すため、実装しない。
- 「両候補とも見送り」という本文書の結論自体は変わらない。変わったのは
  talc 系統 2 が「不採用の可能性」から「不採用の確定」になった点、
  および系統 1・系統 2 のどちらを優先するかという未決の論点が
  解消された点である。
- 再評価トリガーは本判断を反映し、系統 1（unsafe 不要構成）限定へ
  更新した（上記「再評価トリガー」節参照）。unsafe を要求する構成
  （`WasmArenaTalc` 等の系統 2）は再評価対象から除外する。

## 再評価（イシュー #4318、2026-12-13）

talc を bench の隔離環境だけで現行 main に対して測り直した記録です。製品コード・root の `Cargo.lock`・
`crates/*` は変更していません。採否は本節では決めず、ユーザーに相談します（「判定と今後」参照）。

### 背景とトレーサビリティ

- ルート #4181（世界最速化ツリー）、Phase 7 #4312、本イシュー #4318
- 「再評価トリガー」節の現行トリガー（update 経路の改善により、系統 1 の update_op_ms 悪化が ±5% 目安内へ収まる実測が得られた場合）に当たる
- 根拠となる変更: #4181 ツリーで割り当て数が減った（`docs/reports/perf-baseline-2026-12-phase6-remeasure.md` §19.4 の値。create 15,047 → 10,046 回、update 12,337 → 10,337 回、clear 1,024 → 24 回）。確保・解放の速さが update_op に響く度合いが #1408 当時より小さい可能性がある
- 対象外: lol_alloc（利用側に unsafe が要り、0.4.1 以降の保守再開もない）、wee_alloc（RUSTSEC-2022-0054）、`WasmArenaTalc` など利用側 unsafe が要る系統 2（#1412 のユーザー判断で除外済み）

### 計測条件

| 項目 | 値 |
|---|---|
| 起点コミット（BASE） | `7ad47a4e56b524dfabbcd90b5b2040f086d58700`（`bench/talc-alloc/spike.sh` の `BASE`） |
| 機種 | `Mac16,6`（Apple M4 Max）。Mac mini ではない |
| OS / toolchain | macOS 27.2.1、rustc 1.100.1、cargo 1.100.1、node v24.13.0 |
| ブラウザ | Google Chrome 158.0.8127.108 |
| wasm-bindgen-cli / wasm-opt | 0.2.127（lock と一致）/ 116（pin と一致）。どちらも `cargo install --locked --root <一時ディレクトリ>` で導入し、グローバル環境は変えていない |
| talc | 5.2.0（`=` 固定。default features） |
| ビルド | `bench/csr/fandhe/build.sh` のまま（opt-level="s"・lto・codegen-units=1・panic=abort、wasm-opt -Os、esbuild minify）。`BENCH_SKIP_WASM_OPT` は使っていない |
| ラン | 各 variant 11 ラン。`run_csr.mjs --framework fandhe` 1 プロセスを 1 ラン（PROTOCOL §7）とし、dlmalloc → talc → talc-claim の順でラン単位に交互に実行した |
| 有効ラン | `rows_ok` と `escape_ok` がともに true のラン。33 ラン全てが有効 |
| load average | 各ラン直前の 1 分値は 17.96〜23.77（`quiet.log`）。静かな環境ではない。待機しても下がらない状況だったため待たずに交互で測った。絶対値は参考で、同時刻に交互で測った差だけを読む |

variant は次の 3 つです。

- `dlmalloc`: BASE を無改変でビルドしたもの（現行）
- `talc`: `talc::wasm::WasmDynamicTalc`（`new_wasm_dynamic_allocator()`）。talc 5.2.0 では内部のヒープ管理ソースが `WasmGrowAndExtend` で、#1408 の 5.0.4 の `WasmDynamicTalc`（`WasmGrowAndClaim`）とは異なる
- `talc-claim`: `TalcSyncCell<WasmGrowAndClaim, WasmBinning>`（`TalcSyncCell::new_wasm(WasmGrowAndClaim)`）。5.0.4 の `WasmDynamicTalc` に相当する構成を、同じく safe API だけで組んだもの

どちらも利用側に unsafe は不要で、`#![deny(unsafe_code)]` のまま `#[allow(unsafe_code)]` なしでコンパイルできました（一時コピーで `cargo check --target wasm32-unknown-unknown --release --locked` と実ビルドを確認）。`#[global_allocator]` は `cfg(all(target_arch = "wasm32", not(feature = "alloc-counter")))` で囲み、割り当て数カウンタとは排他にしています。

### payload

`bench/payload/measure.mjs --framework fandhe`（gzip -9、決定的）。

| 構成 | wasm raw | wasm gzip | 合計 raw | 合計 gzip | wasm gzip 差分 | 合計 gzip 差分 |
|---|---:|---:|---:|---:|---:|---:|
| dlmalloc（現行） | 100,613 B | 43,366 B | 109,306 B | 46,512 B | - | - |
| talc 5.2.0 `WasmDynamicTalc`（`WasmGrowAndExtend`） | 94,074 B | 40,761 B | 102,767 B | 43,907 B | -2,605 B（-6.0%） | -2,605 B（-5.6%） |
| talc 5.2.0 `WasmGrowAndClaim` | 93,894 B | 40,682 B | 102,587 B | 43,828 B | -2,684 B（-6.2%） | -2,684 B（-5.8%） |

glue JS（raw 8,272 B / gzip 2,942 B）と bootstrap（raw 421 B / gzip 204 B）は 3 構成で同一です。#1389 の差分（-2,569 B、-6.2%）とほぼ同じ規模で、wasm の絶対値は #1389 当時より大きくなっています（現行の機能量の違い）。wasm の sha256 は `docs/ci/assets/wasm-allocator-4318/wasm-sha256.txt` に置きました。

### CSR 実行時間

`run_csr.mjs --framework fandhe`。表は 11 ラン分の `mean_ms` の平均（ラン間の最小〜最大）と、dlmalloc に対する差です。#1389・#1408 の「5 回 mean」と連続させるため、これを主指標にしています。

| 系列 | dlmalloc | talc（`WasmGrowAndExtend`） | talc-claim（`WasmGrowAndClaim`） |
|---|---:|---:|---:|
| create_op_ms | 1.470（1.364〜1.548） | 1.531（1.480〜1.708）**+4.16%** | 1.516（1.452〜1.628）**+3.14%** |
| update_op_ms | 0.690（0.656〜0.736） | 0.722（0.680〜0.752）**+4.64%** | 0.720（0.676〜0.800）**+4.38%** |
| clear_op_ms | 0.738（0.684〜0.860） | 0.708（0.660〜0.736）-4.09% | 0.708（0.660〜0.772）-3.99% |
| create_ms（total） | 7.665（7.336〜8.100） | 7.815（7.432〜9.332）+1.95% | 7.692（7.484〜8.284）+0.35% |
| update_ms（total） | 2.559（2.388〜2.744） | 2.620（2.404〜2.864）+2.37% | 2.591（2.464〜2.884）+1.24% |
| clear_ms（total） | 0.761（0.708〜0.876） | 0.724（0.676〜0.764）-4.87% | 0.731（0.676〜0.792）-4.01% |

PROTOCOL §7 の指標（各ランの p50 の下側中央値、p95 の中央値）では、op 系列の p50 は create_op が 1.4 / 1.4 / 1.5 ms、update_op が 0.7 / 0.7 / 0.7 ms、clear_op が 0.7 / 0.7 / 0.7 ms で、p95 は全 variant で同値です。update_op の p50 は timer 分解能（約 0.1 ms）に量子化され、約 ±5% の差は p50 では判別できません。全系列の集計は `docs/ci/assets/wasm-allocator-4318/aggregate.txt`、生データは `csr-<variant>.jsonl`（1 行 1 ラン、run1〜run11 の順）です。

参考として #1408 の値（5 回 mean、別環境）は update_op_ms が系統 1 で +6.19%（#1389 の実測は +6.9%）でした。本再評価の update_op_ms は +4.64%（talc）と +4.38%（talc-claim）です。

### 依存・advisories・unsafe の確認

- bench ワークスペース（一時コピー）: パッケージ数は 24 から 28 へ増えた。追加は `talc` 5.2.0 / `allocator-api2` 0.4.0 / `lock_api` 0.4.14 / `scopeguard` 1.2.0 の 4 件で、いずれも `build.rs`（`custom-build` ターゲット）を持たない。wasm32 の normal 依存で見ると（ルート自身を含む行数で）23 から 27 行（`docs/ci/assets/wasm-allocator-4318/deps.txt`）。`wasm-bindgen` など既存の版は lock 差分に現れない
- `cargo deny check advisories`（root の `deny.toml`）: bench lock と root lock のどちらも `advisories ok`。cargo-deny は手元の 0.19.4 で実行した（CI の pin は 0.19.8 で、版は一致していない）
- unsafe: talc 版でも `#![deny(unsafe_code)]` を保ち、`#[allow(unsafe_code)]` は追加していない。利用側の unsafe は 0 件
- 実リポジトリの `Cargo.lock`・`crates/`・`bench/csr/` は変更していない（`git diff origin/main -- Cargo.lock crates/ bench/csr/` が空）

### 製品へ入れる場合の設計案（提案のみ）

#4348 で不採用と決まった。将来の再評価に備えて記録として残す。

依存の追加はユーザー承認事項（`.claude/rules/coding-rust.md` REQ-3）で、本節は採用を決めるものではありません。

**案 A: leaf glue クレートへ置く**

- 置き場所: `bench/csr/fandhe`、`templates/app/wasm`、`examples/interactive-view-transitions/wasm` など、独立ワークスペースの cdylib（`#[global_allocator]` は最終成果物を作る側が持つのが Rust の通常の作法）
- root の依存グラフには波及しない（root の標準サーバー構成の件数・深さは不変）
- `templates/app` へ入れると `fw new --template app` の生成物の既定が変わる。テンプレートの Cargo.lock・golden・`crates/cli/templates/` の同梱コピーも更新が要る
- 利用者が自分の glue に足す形（ガイド掲載のみ）なら、フレームワーク側の依存追加なしで済む

**案 B: `crates/wasm-client`（または `wasm-full`）の opt-in feature**

- 形: `[target.'cfg(target_arch = "wasm32")'.dependencies] talc = { version = "=5.2.0", optional = true }` と feature（例: `talc-allocator = ["dep:talc"]`、既定 off）。`#[global_allocator]` は `cfg(all(target_arch = "wasm32", feature = "talc-allocator"))` で囲む
- 依存グラフ（root ワークスペースの使い捨てコピーで実測）:
  - `xtask check-deps --package fandhe-frontend-dist-server`（標準サーバー構成）: 現状・変更後とも 23 件 / 深さ 6（上限 60 / 6）。wasm32 限定の optional 依存は host の解決に入らず、増分は 0
  - wasm32 での `fandhe-frontend-wasm-client` の normal 依存: feature off で 21 件 / 深さ 5、`--features=talc-allocator` で 25 件 / 深さ 5。増分は 4 件で、深さは増えない
  - `check-deps` は host の triple で測るため、`fandhe-frontend-wasm-client` の host 計測は feature の有無にかかわらず 21 件 / 深さ 9 で、既存の値（CI の `check-deps` 対象外）から変わらない
  - 上記コピーの root `Cargo.lock` には talc 系 4 件が追加される（実リポジトリには反映していない）
- unsafe 境界（`docs/policy/unsafe-boundary.md`）: 自作の unsafe は 0 件のまま保てる。CI `forbid-unsafe` は `crates/wasm-client/src/` の自作 `unsafe` トークンと `allow(unsafe_code)` を走査するため、系統 1 の safe API だけを使えば通る見込み（未実行）
- `crates/dist-server/src/wasm_dist_features.rs`: 配布 WASM は `wasm-full` の feature 集合で決まる。取り込むなら `wasm-full` 側に feature を転送し、`WASM_DIST_FEATURES` と `bundle_size.rs` の実測を更新する別イシューが要る
- `version-bump-guard`: 公開済みの `wasm-client`（および転送する `wasm-full`）の `Cargo.toml` を変えるため semver バンプが必要。`structure.toml` では `wasm-client` の `depends_on` に外部依存は書かれておらず、変更は不要の見込み（未検証）
- `fandhe-frontend-wasm-thin` との関係: thin は最小構成のため、同じ feature を足すかは別判断

**両案に共通する不変条件**: `#[global_allocator]` は wasm32 限定で、ネイティブの dist-server バイナリへ波及させない。`alloc-counter` とは排他にする。

### 判定と今後

- payload: 既存の判定基準（追加削減 5% 以上）に対し、wasm gzip は -6.0%（talc）と -6.2%（talc-claim）。合計 gzip では -5.6% と -5.8%
- update_op_ms: 数値としては +4.64% と +4.38% で、±5% 目安内に収まった。ただし目安までの余裕は 0.4 ポイント程度で、dlmalloc と talc のラン間レンジは重なっている（0.656〜0.736 と 0.680〜0.752）。load average が 18〜24 の環境で、update_op の p50 が量子化で判別不能なため、marginal な結果として扱う（#1408 の系統 2 と同種の留保）
- create_op_ms は +4.16% / +3.14%、clear_op_ms は約 -4% だった
- 割り当て数の減少と update_op の悪化幅の縮小（+6.19% から +4.6%）の因果は、本計測では切り分けていない
- 採用の可否は本節では決めない。製品への採用（依存追加）は、本結果を見たうえでユーザーに改めて相談する
  → 2026-12-14（JST）に #4348 で「入れない」と決まった（末尾「ユーザー判断」小節）
- 現行トリガーの扱い: 「update_op_ms 悪化が ±5% 目安内へ収まる実測」は、本計測では数値上は満たしたが marginal である。トリガーの文言更新・本文の改訂はユーザー判断後に行う（既存のトリガー節は変更していない）
  → #4348 の判断を受けて、#4350 で「再評価トリガー」節に追記した

### 未検証・制約

- Mac mini（PROTOCOL §7 の標準環境）での 5 ラン計測は `docs/reports/perf-baseline-2026-12-talc-create-batch.md` §28 で実施済み（基準・talc・talc-claim・create-batch の交互 5 ラウンド）。結果は talc が基準を満たさず、talc-claim は p50 と `mean_ms` で判定が食い違う
- 計測は load average 18〜24 の環境で行った。静かな環境での再計測は未実施
- twiggy によるシンボル内訳（dlmalloc 関数群と talc の合計比較）は未実施
- `cargo-deny` は手元の 0.19.4 で実行した（CI の pin は 0.19.8）
- メモリ使用量（断片化・ピーク）は測っていない
- 100 行ワークロード以外（大きい一覧）での挙動は未計測

### 再現手順と生データ

1. 前提: wasm-bindgen-cli 0.2.127 と wasm-opt 116 を PATH に置く（`cargo install --locked --root <一時ディレクトリ>`）。`bench/csr` で `npm ci --ignore-scripts` を済ませる
2. `bash bench/talc-alloc/spike.sh build`: BASE を一時ディレクトリへ展開し、3 variant を同じパスでビルドして `bench/.tmp/talc-alloc/` へ置く（追跡外）
3. `bash bench/talc-alloc/spike.sh use <dlmalloc|talc|talc-claim>` で `bench/csr/dist/fandhe` を差し替え、`node bench/payload/measure.mjs --framework fandhe` と `node bench/csr/run_csr.mjs --framework fandhe` を実行する（chromium は `BENCH_CHROMIUM` で指定）
4. 復帰: `bash bench/csr/fandhe/build.sh` で通常版へ戻す
5. パッチは `bench/talc-alloc/talc.patch`（Cargo.toml・Cargo.lock・`src/lib.rs`）と、その上に重ねる `talc-claim.patch`
6. 生データ: `docs/ci/assets/wasm-allocator-4318/`（`csr-<variant>.jsonl`、`payload-<variant>.txt`、`quiet.log`、`env.txt`、`deps.txt`、`wasm-sha256.txt`、`aggregate.txt`）

### ユーザー判断（イシュー #4348、2026-12-14 JST）と記録（イシュー #4350）

Mac mini の計測（`docs/reports/perf-baseline-2026-12-talc-create-batch.md` §28、#4347）を受けて、#4348 で次の判断が下された。

- **talc を global allocator として製品へは入れない**（#4348 の選択肢 3）。案 A（leaf glue クレート）・案 B（`crates/wasm-client` の opt-in feature）のどちらも実装せず、依存クレートは追加しない（REQ-3）
- 根拠は §28.5・§28.7 の数値
  - talc（`WasmDynamicTalc`）: 合計 gzip は −2,698 B（−5.8%）。一方 p50 は create +8.7%・update +9.1%・create_op +7.1%・update_op +20.0% で、`mean_ms` も create +9.7%・update +14.5%・create_op +12.8%・update_op +14.8% と +5% を超える。p50 と `mean_ms` の結論は一致する
  - talc-claim（`WasmGrowAndClaim`）: 合計 gzip は −2,764 B（−6.0%）。計測前に固定した主指標（5 ラン p50 の下側中央値）では update_op が +20.0%（0.5 → 0.6 ms の 1 段）で基準を満たさない。`mean_ms` では 6 系列とも +5% 以内（−5.4〜+3.1%）
  - p50 と `mean_ms` の判定が食い違う場合も、後から指標を選び直さず、事前に固定した p50 の判定を採った
  - 依存を増やさないことも判断材料に含めた
- 本イシュー（#4350）は文書の記録のみ。`Cargo.toml`・`Cargo.lock`・`crates/`・`templates/`・`bench/` は変更しない。`bench/talc-alloc/`（`spike.sh`・`talc.patch`・`talc-claim.patch`）は再現手段として残す
- 文書全体の「見送り」と、#1412 で決めた系統 2（`WasmArenaTalc` など、利用側に unsafe が要る構成）の除外は維持する。再評価トリガーは「再評価トリガー」節の更新文のとおり
