# bench の fandhe wasm の増分の切り分け（イシュー #4484）

`bench/csr/fandhe` の `fandhe_bench_bg.wasm` が §38.5 の計測コミット `e7923bdb`（gzip 約 29.0 KB）から BASE `d0b5c45fb`（gzip 51,176 B）へ増えた原因を、コミット単位・関数単位で切り分け、削れる分を削った記録である。`perf-baseline-2026-12.md` §41.5 の増分（gzip +22 KB）が対象。生データは `assets/bench-wasm-growth-4484/`。

## 1. 計測条件

- 環境は手元のローカル機（Mac mini ではない）。絶対値は §38・§41 と比べられない。判断には同じ環境で取った値どうしの相対差だけを使う
- ツールは一時ディレクトリへ `--locked` で導入した wasm-bindgen-cli 0.2.127（bench の lock と一致）と wasm-opt 116（pin と一致）。環境の詳細は `assets/bench-wasm-growth-4484/env.txt`
- ビルドは各コミットを `git archive` で別ディレクトリへ展開し、`bash bench/csr/fandhe/build.sh`（既定の構成）で行った。gzip は zlib level 9（`bench/payload/lib/sizes.mjs` と同じ）
- 再現: `e7923bdb` は gzip 29,017 B、BASE は 51,176 B で、増分 +22 KB を同じ環境で再現できた（§38.5・§41.5 の 28,888 B・51,038 B との差は gzip 実装の違い）

## 2. 判断規則

- 採る候補は、動作と公開 API を変えず、既存テストを弱めず、合計 gzip を 300 B 以上減らすもの
- 行わないこと: §5 の常時配線（`wire_headless_component`・`wire_readonly_click_guard`）の feature ゲート化、`WASM_DIST_FEATURES`・`default` の変更、ハイドレーション・入れ子の一覧・フックの機能の除外、既定エスケープ・`BoundValue`・URL スキーム検証の弱体化。これらは契約・配布構成の変更（REQ-11）にあたりユーザー判断が要る

## 3. コミットごとの増分

`e7923bdb..BASE` の `core`・`interactive`・`wasm-client`・`wasm-full`・`bench/csr/fandhe` を変えた 21 コミット（`7030b11f`〜`1d2c32d9`）を順にビルドした。`payload-bisect.log` は、この 21 行の前に `e7923bdb`、後ろに `d0b5c45f`（BASE）と `after`（変更後）の行を置いている。`after` は `d56f6f30` と同じ `tabs_indicator.rs` を持つ version バンプ前の作業ツリーのビルドである。表には、始点 `e7923bdb` と BASE の行に加えて、直前との差が 0.5 KB を超えたコミット（`71f52726`・`095e565b`・`6107111a`・`d7b8a351`）と、#4462 の直前の値を示す `89ea1fe4` だけを載せる。「直前との差」は `payload-bisect.log` で 1 行上のコミットとの差（表にない行を含む）。

| コミット | PR | wasm gzip | 直前との差 | glue gzip |
|---|---|---|---|---|
| e7923bdb | §38.5 | 29,017 | - | 3,439 |
| 89ea1fe4 | #4461 | 29,191 | +44 | 3,439 |
| 71f52726 | #4462 | 42,936 | +13,745 | 3,940 |
| 095e565b | #4465 | 43,626 | +690 | 3,959 |
| 6107111a | #4467 | 52,037 | +8,445 | 3,959 |
| d7b8a351 | #4469 | 51,214 | -823 | 3,840 |
| BASE d0b5c45f | #4486 | 51,176 | 0 | 3,840 |

- BASE 行は `d0b5c45f` のビルド。対象パスを最後に変えたのは `1d2c32d9`（#4479、51,176 B）で、そこから `d0b5c45f` までは対象パスを変えていない
- 増分（+22,159 B）のほぼ全量（約 100%）は #4462（`OwnedRuntime` の配線を旧 `Runtime` と揃える、+13,745 B）と #4467（入れ子の一覧、+8,445 B）の 2 つで、合計 +22,190 B。残りのコミットは合計 -31 B で、1 つずつは ±1 KB 未満
- glue の +401 B は #4462（+501 B）の追加 import、#4465（+19 B）、#4469（-119 B）による

## 4. 関数単位の内訳

`twiggy diff`（`twiggy-diff-e7923bdb-base.txt`）で、wasm-opt 後の主な増分は次のとおり（raw、名前セクション除く）。

| 項目 | 増分 | 由来 |
|---|---|---|
| `<f64 as Display>::fmt` と dragon 系ルーチン | +9.6 KB（変更後 -9,644 B） | `tabs_indicator::format_px` の `format!("{rounded:.2}")`。#4462 の常時配線が `sync_tabs_indicator` を経由して取り込む |
| `Inner::apply_with` と `apply_nested` | +10.5 KB・+5.7 KB（`refresh` -7.4 KB を相殺） | 新ランタイムの反映と入れ子の一覧（#4465・#4467）。機能そのもの |
| `.rodata`（`data segment ".rodata.8"`） | +7,575 B | 変更前後の `twiggy diff`（`twiggy-diff-base-after.txt`）で `format_px` 変更後にちょうど -7,575 B 消えるため、`f64` 整形（`Display`・dragon 系）が使う定数表である可能性が高い。ただし twiggy の項目名は `.rodata.8` のみで、由来のシンボルは未確定（§10）。`e7923bdb→BASE` の他の `.rodata` 系は `.rodata` +1,200 B・`.rodata.6` +1,429 B・`.rodata.5` -2,502 B 等で、テンプレート検証・MAPPING_TABLE 等の定数を含みうるが内訳は未特定 |
| `core::template::build` の検査 | +5 KB | `child_allowed`・`check_in`・`anc_conflict`（#4407 の入れ子検証。機能そのもの） |
| 常時配線（headless・readonly guard・content_height・tabs_indicator） | 合計 約 +6 KB | §5 の契約。ゲート化は行わない |

## 5. feature 集合

bench の `fandhe-frontend-wasm-full` は `default-features = false` のみで、`owned-dom` はすでに無い。配布の `WASM_DIST_FEATURES` は同じ no-default に 7 つの feature を足す構成のため、bench は配布の部分集合である。bench にしか無い feature・依存は無く、`Cargo.toml` から外せるものは無い。

## 6. 候補ごとの採否

| 候補 | 結果 | 採否 |
|---|---|---|
| `start` の `adopt` を const generic にする | gzip 51,176 → 51,216（変化なし） | 不採用。`hydrate` を呼ばない構成では `start::<true>` が単相化されず、すでに外れている |
| `format_px` の f64 整形を整数演算へ置き換える | gzip 51,176 → 43,298（-7,878 B）、raw 118,138 → 101,519 | 採用 |

`format_px` は、`(value * 100.0).round()` を整数へ落として整数部と小数 2 桁を組み立てる。出力は変えず（`{:.2}` 整形と末尾 0 除去の結果と一致することを、-5,000〜5,000 の走査テストで固定した）、非有限値は `None` のままである。

## 7. 削った後の payload と §38.5 との差

| | wasm gzip | wasm raw | glue gzip |
|---|---|---|---|
| e7923bdb | 29,017 | 64,050 | 3,439 |
| BASE | 51,176 | 118,138 | 3,840 |
| 変更後 | 43,298 | 101,519 | 3,840 |

残差は wasm gzip で +14,281 B（43,298 − 29,017）、raw で +37,469 B（101,519 − 64,050）である。gzip は圧縮後の値で関数単位に分けられないため、内訳は raw で示す。gzip の残差は raw の残差の約 38% で、以下の比率は概算である。

| 区分（raw） | 増分 | 備考 |
|---|---|---|
| 新ランタイムの反映・入れ子の一覧（`apply_with` +10.5 KB、`apply_nested` +5.7 KB、`refresh` -7.4 KB） | 約 +8.8 KB | 機能そのもの。旧ランタイムは持たなかった |
| テンプレート検証（`child_allowed`・`check_in` 等） | 約 +5 KB | 機能そのもの（#4407） |
| 常時配線（§5 の契約） | 約 +6 KB | 契約（`wasm-full-features.md` §5）を変えない限り外せない |
| 未分類 | 約 +17.7 KB | 上の 3 区分の合計（約 19.8 KB）を残差から引いた値。`.rodata` 系の残り、`wasm-client`・`core` の小さな増分、`apply_with` 以外の単相化された関数等を含み、twiggy の上位項目だけでは分けていない |

分類できた約 19.8 KB（残差の約 53%）は削れない。未分類の約 17.7 KB は個別に確かめていないため、削れないとは断定しない。ゲート化などの構成変更は、ユーザー判断が要る後続の課題として 9 章に挙げる。

## 8. CSR の非退行

BASE と変更後を交互に 3 ラン（各 25 反復）走らせた（手順は計画の 5 ランより少ない）。p50 は create が BASE 6.2・6.3・6.4 ms、変更後 6.3・6.3・6.3 ms、update が BASE 1.7・1.7・1.8 ms、変更後 1.7・1.7・1.7 ms で、+5% 以内。`format_px` は CSR の反映経路に無い。`rows_ok`・`escape_ok` に相当する検証はハーネスの fail-closed 検証を通った。生データは `csr-p50-summary.txt`。

## 9. 後続の課題候補（未起票）

- 常時配線（headless・tabs_indicator・content_height）を feature でゲートする案（契約変更。`docs/design/wasm-full-feature-gating-evaluation.md` の再評価が要る）
- `.rodata` の主要な定数の特定と圧縮の余地の調査。§7 の未分類（約 17.7 KB raw）の内訳特定を含む

## 10. 未検証

- `.rodata.8`（+7,575 B）が `f64` 整形の定数表であることの確定（変更前後で同量が消えることからの推定）。`.rodata.6` の +5,403 B（変更前後の diff）は、`e7923bdb→BASE` では +1,429 B であり、セグメント番号の振り直しによる見かけの増減の可能性がある
- Mac mini での再測定（本記録は手元のローカル機）
- 配布 wasm（dist-server）の gzip の再測定（`format_px` を使う配線は配布にも含まれるため縮む見込み）
- ブラウザテスト（`*_browser.rs`）のローカル実行（CI の結果で確かめる）
- CSR は 3 ランのみ（5 ランではない）

## 11. 再現手順

1. `cargo install wasm-bindgen-cli --version 0.2.127 --locked --root <tmp>`、`cargo install wasm-opt --version 0.116.1 --locked --root <tmp>`、`(cd bench/csr && npm ci --ignore-scripts)`
2. 各コミットを `git archive` で展開し、PATH の先頭に `<tmp>/bin` を置いて `bash bench/csr/fandhe/build.sh`
3. `fandhe_bench_bg.wasm` と glue を zlib level 9 で gzip して測る
4. 関数単位は `wasm-bindgen --keep-debug` → `wasm-opt -Os -g` → `twiggy top` / `twiggy diff`

## 12. 未分類の内訳と削減（#4518）

§7 の未分類（約 17.7 KB raw）を、main（`9ef42c218`、#4521・#4522 反映後）の bench wasm の関数単位の内訳で突き合わせ、契約を変えない削減を 1 件入れた。生データは `assets/bench-wasm-growth-4484/` の `*-4518*`。

### 12.1 計測条件

- 手元のローカル機。wasm-bindgen 0.2.127（bench の lock と一致）、wasm-opt は Homebrew の 129（pin の 116 ではない）。絶対値は §1 と比べず、同じ展開パス・同じツールで取った前後の差だけを使う。Mac mini での判定は #4520
- 変換は `cargo build --release --locked`、`wasm-bindgen --target web --remove-name-section --remove-producers-section`、`wasm-opt -Os --strip-debug --strip-producers`。gzip は zlib level 9、Brotli は q11。関数単位は `--keep-debug` と `wasm-opt -Os -g` の後に `twiggy` で取った

### 12.2 未分類の内訳

main の wasm（raw 89,866 B、gzip 38,453 B）の大きな項目を分類する。

| 項目 | 大きさ（raw） | 区分 |
|---|---|---|
| `Inner::apply_nested` とその `DomHost` 単相化、`child_allowed`・`check_in`・`anc_conflict`・`static_url_ok` など入れ子一覧の検証と構築 | 約 17 KB | 残存・候補。bench は `Region::List` だけを使うが、`REGIONS` が実行時の値のためリンクされていた。12.3 の C1 で削除 |
| `ParsedTemplate::instantiate`・`validate_keys`・`lis_flags` の入れ子側の単相化 | 約 4 KB | C1 に伴い消えた（上と同じ保持元） |
| `.rodata.6` の入れ子の検証エラー文字列・タグ表 | 約 2.4 KB | C1 に伴い消えた |
| dlmalloc 一式 | 約 7.3 KB | 削れない（別アロケータは依存追加。`perf-baseline-2026-12-talc-create-batch.md`） |
| `(&str, usize)` の `sort_unstable` 単相化（quicksort・smallsort・ipnsort） | 約 4.9 KB | 残存・不採用。キー照合のホットパスで、CSR の非退行を満たす置換を測っていない |
| `is_safe_url`・`is_safe_srcset` | 約 3 KB | 削れない（REQ-1。URL スキーム検証） |
| `wire_readonly_click_guard` | 約 1.5 KB | 削れない（readonly の防御。#4521 の設計で常時配線） |
| `wire_events`・`classify_interactive_boundary`・`dispatch` | 約 4 KB | 削れない（機能） |
| fmt 系（`Formatter::pad`・`usize` の `Display`・`fmt::write` など） | 約 3 KB | 残存・不採用。panic の payload も `fmt::write` を保持するため、実行時の fmt を消しても全量は減らない見込み。測っていない |
| panic の位置情報（ビルド機の絶対パスを含む） | data に含まれる | 削れない（`-Zlocation-detail` は nightly）。12.5 を参照 |

`__rustc` 系の割り当て・`write`・`create` は機能で、削れない。

§7 の未分類（約 17.7 KB）からの突き合わせは次のとおり。wasm-opt の版が違う（§7 は 116、本章は 129）ため、段の値は概算である。

| 段 | raw | 根拠 |
|---|---|---|
| §7 の未分類 | 約 17.7 KB | §7。残差 +37,469 B（101,519 − 64,050）から分類済み約 19.8 KB を引いた値 |
| #4521（常時配線のゲート化）・#4522（旧経路のロジック削除）と版差で消えた分 | 約 11.7 KB | §7 の変更後 101,519 B から main の 89,866 B への差。#4521 単独で -10,501 B。残りは #4522 と wasm-opt の版差で、内訳は分けていない |
| main に残る残差 | 約 25.8 KB | 89,866 − 64,050。§7 の残差のうち未分類以外（約 19.8 KB）は機能・契約で、残りが未分類に当たる |
| C1 で消えた分 | 約 24.0 KB | 89,866 − 65,873。主因は 12.3 の `apply_nested`・`apply_with`・`child_allowed`・`check_in`・`instantiate`・`.rodata.6` |
| C1 後の残差 | 約 1.8 KB | 65,873 − 64,050。dlmalloc・`is_safe_url`・readonly guard 等は 12.2 のとおり削れず、残りは panic の位置情報・`.rodata` の小区間・fmt の残りで、twiggy の項目名だけでは分けられない |

未分類の主因は、入れ子一覧の検証・構築が `REGIONS` の実行時の値のためにリンクされていたことと推定する。`.rodata.6` の中身の帰属は文字列からの推定で、断定しない。

### 12.3 採った削減

- C1: `OwnedView::REGIONS` に `NestedList` が無いビューでは、入れ子一覧の反映・構築・検証を const で外す。`Inner::HAS_NESTED` を `REGIONS` から const 評価し、`apply_with` と `start` の NestedList の分岐をそれで守る。公開 API・既定 feature は変えず、入れ子を使うビューの検証（`nest_check`・キー検証・上限検査）は変わらない
- 同じ構成の比較（手元、bench の構成）

| | wasm raw | wasm gzip | wasm Brotli | glue gzip |
|---|---|---|---|---|
| main（`9ef42c218`） | 89,866 | 38,453 | 32,451 | 4,755 |
| C1 適用後 | 65,873 | 29,861 | 25,656 | 4,755 |
| 差 | -23,993 | -8,592 | -6,795 | 0 |

- wasm + glue の gzip は 43,208 B から 34,616 B へ（-8,592 B）、Brotli は 36,556 B から 29,761 B へ（-6,795 B）。§2 の採用基準（300 B 以上）を満たす
- 関数単位の差は `twiggy-diff-base-c1-4518.txt` に置いた。主なものは `apply_nested::{closure#0}` -6,134 B、`apply_with` -3,442 B、`child_allowed` -2,589 B、`check_in` -2,573 B、`instantiate` -2,198 B
- §2 は「入れ子の一覧の機能の除外」を行わないとした。C1 は機能を残し、使わないビューでだけ到達しない経路をリンクしない変更である

### 12.4 検証

- `cargo test -p fandhe-frontend-wasm-full -p fandhe-frontend-wasm-client`、`cargo clippy`（既定と `--no-default-features`）が通る。`bundle_size` は total_gzip_bytes=109,405（上限 200,000）
- Firefox の `wasm-bindgen-test` で `owned_dom_browser`（入れ子一覧を含む）・`owned_dom_xss_browser`・`hydration_browser`・`owned_dom_position_browser` が通る

### 12.5 未検証・後続の課題候補

- Mac mini での判定（#4520）。CSR の create・update の p50 の A/B は取っていない。反映経路の分岐が const で決まるだけなので、入れ子を使わないビューの実行経路は変わらないが、未検証
- 実行時の fmt の除去と `(&str, usize)` の整列の置換は、採否を測っていない。後続で単独 300 B 以上の削減を測ってから判断する
- 配布 wasm とビルド機の絶対パス: panic の位置情報に `crates/wasm-full/src/...` や rustc・cargo registry のパスが入り、パスの長さで payload が機械ごとに変わる。ユーザー名を含むパスが配布物に入りうる。#4527 で扱い、13 章に記録した
- wasm-opt は 129 での測定。pin の 116 での再測定は CI・#4520 に委ねる

## 13. ビルド機の絶対パスの除去（#4527）

### 13.1 変更

- 配布物（`dist-server/build.rs` のネストビルド）・`bundle_size` 計測・bench の 4 構成・`fw new --template app` の `tools/wasm/build.sh` に、cargo の `--config` 経由で `--remap-path-prefix` を渡す。`RUSTFLAGS` は使わない（`.cargo/config.toml` の `opt-level=s` が無視されるため）
- remap の対象は、ホーム・cargo home・rust-src（std の `/rustc/<commit-hash>` と同じ形へそろえる）・リポジトリまたはプロジェクトの root・target dir。一般的なものを先、具体的なものを後に並べる（rustc は最後に一致したものを使う）
- 最終 `_bg.wasm` に同じ位置のパスが残っていれば fail-closed で停止する。配布物は `build.rs`、`bundle_size` は assert、bench とテンプレートは build.sh が検査する。値は出さずラベルだけを報告する
- `-Zlocation-detail` による位置情報そのものの削除は nightly 専用のため対象外

### 13.2 計測

条件: 配布構成と同じ feature、`cargo build --release --locked` → `wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section` → `wasm-opt -Os --strip-debug --strip-producers`（wasm-opt 129）。前後とも同じツールで、remap の有無だけを変えた。

| 状態 | raw | gzip -9 | Brotli q11 | ホーム配下の絶対パス | `toolchains` |
|---|---|---|---|---|---|
| 変更前 | 218,305 B | 100,662 B | 85,193 B | 1 行 | 1 行 |
| 変更後 | 218,081 B | 100,576 B | 85,092 B | 0 | 0 |

- 差は raw -224 B、gzip -86 B、Brotli -101 B。§2 の採用基準（300 B 以上）は満たさない。採用理由は、ユーザー名を含むパスが配布物に入る情報露出の除去と、payload がビルド機のパス長に依存しなくなる再現性である
- `registry/src` は `/cargo/registry/src/...` の形で 1 件残る。ホームを含まない
- `bundle_size` の gzip 合計は 109,332 B（上限 200,000 B 内）
- bench 構成（独立 workspace の path 依存）と `fw new --template app` の生成物でも、ホーム配下の絶対パスと `toolchains` が 0 件になることを確かめた

### 13.3 CSR の非退行

- 反映経路・公開 API・既定エスケープ・URL 検証は変えていない。変わるのは rodata のパス文字列（panic の位置情報）だけである
- 既存の native テスト（`dist-server`、`wasm-full` の `bundle_size`）は通る

### 13.4 未検証・後続の課題候補

- Mac mini での CSR の p50 の A/B（未検証）。ブラウザテスト（`wasm-bindgen-test`）はこの環境では実行していない
- bench の `build.sh` 4 本の通し実行は、この環境の wasm-bindgen-cli が `Cargo.lock` と不一致で esbuild も未導入のため行っていない。remap と検査の部分は helper を単独で実行して確かめた（変更前は検査が停止し、変更後は通る。`RUSTFLAGS` 設定時は停止する）
- `examples/interactive-view-transitions/tools/wasm/build.sh` と同梱コピー、`crates/xtask/src/wasm_node_smoke.rs`、`bench/owned-dom` は #4535 では対象外とし、[#4536](https://github.com/Fandhe-AI/fandhe-frontend/issues/4536) で同じ remap と残留検査を当てた。example の `_bg.wasm` と xtask の nodejs 用 wasm は、ホームとリポジトリの絶対パスが 0 件になったことを確かめた。`bench/owned-dom/build.sh` の通し実行は wasm-bindgen-cli が lock と不一致で esbuild も未導入のため行っておらず（未検証）、cargo 成果物への remap と検査だけを確かめた
