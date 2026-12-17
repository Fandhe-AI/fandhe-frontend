# 性能の再ベースライン（2026-12）: 直書きが木構築込みに出ない理由と keyed 更新の削減（§9〜§11）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 9. 直書きの速さが木構築込みに出ない理由（#4279）

直書き系列（`writer_fmt`）は木構築込み（`with_tree`）より短いのに、#4267 のあとも `with_tree` は 0.1804 → 0.1812 ms のまま動かなかった（§8.2・§8.3）。その理由を、コードの読解と診断ベンチで調べた。結論は先に示す。

- `with_tree` は「利用者が Node API でページを書いた場合」の値で、#4267 が速くした経路を通らない
- `writer` と `writer_fmt` の差は、行ごとの文字列確保（`to_string`・`format!`）が主因と読める
- 製品経路はこの issue では直さない。後続案を §9.6 に書いた（起票は承認待ちで、起票していない）

### 9.1 3 系列と各計測が測る経路

| 系列・計測 | 実体 | 通る製品 API |
|---|---|---|
| `with_tree_rows*` | `crates/xtask/src/bench_ssr.rs` の `page(rows)`（`el`/`tr`/`td`/`text` で Node 木を構築）→ `core::render()`。木の drop は計測の外 | core の Node 構築 API と `render()`（`HtmlWriter::with_capacity(estimated_html_len)` + `HtmlWriter::node`） |
| `rows*`（描画のみ） | 上の `render()` だけ | core `render()` |
| `writer_rows*` | `writer_page(rows, false)`。行ごとに `i.to_string()` と `format!` で String を 2 件確保し、`HtmlWriter::text` で書く。容量は `rows*128+256`。確保と解放はタイマーの中 | core `HtmlWriter` の要素 API（`element`/`text`） |
| `writer_fmt_rows*` | `writer_page(rows, true)`。`text_display` と `text_fmt(format_args!(..))` で書き、行ごとの確保はない | core `HtmlWriter`（`EscapingSink` が断片ごとにエスケープする） |
| `bench-ssr-http` | `page`/`row` を複製して `render(&page(1000))`。配信経路込み | Node 構築 API と `render()`。`Document`・`page_shell`・`respond_with` は通らない |
| docs-site のビルド時間（§8.7） | 実サイトの SSG | `generate_pages*` と `Document`。#4267 の効果が出るのはここ |

3 系列も `bench-ssr-http` も、`fandhe-frontend-app`（`Document`・`page_shell`・`list_page`）と `fandhe-frontend-server`（`respond_with`・SSG）を呼ばない。

### 9.2 #4267 が木構築込みに出ない理由

- #4267 が core に足したのは opt-in API（要素 API の `element_ext`・`text_display`・`text_fmt`、`write_bind_text`、keyed の writer 版）である。`render()` → `HtmlWriter::node` → `write_node` の経路は #4265 の時点で既に載っており、#4267 はこの経路を通らない `element_ext` 側に足したため、`with_tree` の経路は #4267 の前後で変わらない
- #4267 の製品側の変更は、どちらも `with_tree` の外にある
  - opt-in の新 API: `Document::shell` + `Document::render_body`、`generate_pages_with_writer`、`write_bind_text`、keyed の writer 版
  - 既存経路の載せ替え: `Document::render` の本文の複製と最終コピーの除去、SSG の `format!` によるコピーの除去（出力は不変）
- 製品の SSR 経路（`respond_with_profile` → `list_page`/`detail_page` → `page_shell_with` → `Document::render`）は、今も Node 木を構築する。理由は 2 つある
  - REQ-7: `crates/core/tests/no_branching_across_modes.rs` が、`crates/server/src/ssr.rs` から `fandhe_frontend_app::list_page` を参照することを要求する。ページ関数は CSR と共有する Node 版である
  - `page_shell` の `hydrate.js` 自動判定（`has_hydration_targets`）が、本文の Node 木を走査する

結論: #4267 の速さが出るのは、利用者が opt-in API で書いたときと、SSG・`Document::render` の載せ替えを通るときである。Node API で書いたページの `with_tree` は動かない。

### 9.3 木構築込みの内訳（診断ベンチ）

`bench/direct-writer` に診断 bin `ssr_path_diag` を足した。xtask の writer 系列を製品の `fandhe_frontend_core::HtmlWriter` で再現し（`xw`・`xw_fmt` は `writer_page` の複製）、1 点だけ条件を変えた変種を同じ反復で巡回計測する。5 ラン、p50 は 5 ランの下側中央値、比はランごとの p50 比の中央値である。出力は全ランで `render(&page(rows))` とバイト一致し、エスケープ済みラベルの完全一致と `<tr` の件数も保たれた（`verify` が全 5 ランで真）。

rows1k の p50（ms、参考値）と比（`codegen-units = 1` の既定ビルド）は次のとおりである。

| 系列 | p50 (ms) | 備考 |
|---|---:|---|
| `with_tree` | 0.199 | `tree_only` + `render_only` |
| `tree_only` | 0.0755 | `with_tree` の 38% |
| `render_only` | 0.1231 | 先行走査込み |
| `render_fixed_cap` | 0.115 | 先行走査なし、固定容量。`render_only / render_fixed_cap` = 1.07 |
| `estimate_only` | 0.0067 | `render_only` の 5.4% |
| `xw`（writer 相当） | 0.1924 | |
| `xw_fmt`（writer_fmt 相当） | 0.1264 | |

- 描画のみの 7% が先行走査の差で、`estimated_html_len` 単体は 5.4% だった。先行走査は主因ではない
- `with_tree` の 38% は Node の構築である。木の経路は、1 行あたり 5 件の確保（動的な文字列 2 件と children の `Vec` 3 件、§3.12）と、クレートをまたぐ非 inline 呼び出し（`el`・タグヘルパは `#[inline]` を持たない）を負う
- `xw_fmt` は `render_only` とほぼ同じ速さである。木を作らなければ、描画は同等に速い

### 9.4 `writer` と `writer_fmt` の差の原因

判定規則は測定の前に決めた。`xw_reuse`（String 2 件を再利用し、確保をなくした変種）が `xw_fmt` に近ければ H1（確保）が主因、`xw` に近ければ H2（書式化の二重処理）が主因とする。

| 仮説 | 判定に使った比（rows1k） | 値 | 判定 |
|---|---|---:|---|
| H1: 行ごとの確保・解放（`to_string`・`format!`） | `xw / xw_reuse` | 1.48 | 支持。確保をなくすと `xw` の差の大半が消える |
| H2: 書式化の二重処理 | `xw_reuse / xw_fmt` | 1.03 | 差は 3% で小さい。主因ではない |
| H3: 行データの解放の位置 | `xw / xw_predata` | 2.02 | 判定不能。`xw_predata` は確保と書式化の両方を計測の外へ出すため、解放の位置だけを分離できていない |
| H4: 容量（固定式か `new()` か） | `xw / xw_nocap` | 0.99 | 不支持。容量の差は出ない |
| H5: codegen-units（xtask は既定、プロトタイプは 1） | diag を `codegen-units = 16` で再計測。`xw / xw_fmt` が 1.52 → 1.57、`with_tree / xw_fmt` が 1.57 → 1.64 | — | 不支持。比はほとんど動かない。xtask 自体を `codegen-units = 1` にしても `with_tree / writer_fmt` は 1.92 → 1.93 のまま |
| H6: ライターの実装差（プロトタイプの複製か製品か） | 診断は製品の `HtmlWriter` | — | 本計測では確認していない |

- `xw_reuse` は書式化を行うが確保をしないため、H1 が差の主因と読める。ただし 3% の差は H2 が小さく残ることも示す
- 同じ負荷下で xtask をそのまま実行した値は、`with_tree / writer` 1.17、`with_tree / writer_fmt` 1.92、`writer / writer_fmt` 1.62 だった（5 ラン、既定ビルド）。§3.15 の値（1.19・1.92）と一致する
- 診断では `with_tree / xw` 1.03、`with_tree / xw_fmt` 1.57 で、xtask より小さい。差は `tree_only` の大きさにある。xtask の `with_tree`（0.268 ms）と `rows1k`（0.140 ms）から引いた木構築は約 0.128 ms で、診断の 0.0755 ms より大きい。ライターの側（`xw_fmt` は xtask 0.143、診断 0.126）はほぼ同じである
- xtask と診断で `page()` の複製が同じなのに木構築の時間が違う原因は、本計測では切り分けていない。`§3.13` のプロトタイプの比（1.33・1.52）と §3.15 の比（1.19・1.92）のずれも、この木構築の差で説明できる可能性があるが、確認はしていない
- §6.12 の説明（要素検査とエスケープ走査が支配的）は、`writer_fmt` と `render_only` が同等という本節の結果と矛盾しない。ただし `writer` と `writer_fmt` の差は、検査・走査ではなく確保で説明できる

### 9.5 製品経路の方針

この issue では製品経路を直さない。理由は次のとおりである。

- 固定機（Mac mini）で測れない。「直した」と言うには 0.1812 ms を 5 ランの中央値で下回る必要があり、本計測は並列ラン中の Apple M4 Max（load average 14〜30）で、比しか正式な値にできない
- `with_tree` は構造上、Node の構築と `render()` の和である。動くのは Node の構築が安くなったときだけで、§3.12 の借用化でも約 2%、§3.11 の thin LTO でも約 5〜6% である
- 系列の定義（`page()`・`writer_page`・`WORKLOAD_SCHEMA_VERSION`）を変えることは、スコアボードと ADR-1 の判断であり、この issue の範囲外である
- `crates/*` の `src/` を変えると semver バンプの連鎖が起きる

### 9.6 後続 issue の案（起票は承認待ち。起票していない）

- 案 A（主案）: ページ関数の writer 版と、SSR 応答の writer 化
  - 変更範囲: app の `list_page`/`detail_page` に writer 版（または Node 版と writer 版の両方）を足す。server の `respond_with_profile` を writer 版で書く。dist-server も合わせる
  - 範囲を決める要因は 2 つある。REQ-7 の静的検証（`no_branching_across_modes.rs` が `ssr.rs` からの `list_page` 参照を要求する。必要なら fandhe-frontend-spec 側の REQ-7 の解釈の変更が要る）と、`page_shell` の `hydrate.js` 自動判定（writer では木を走査できないため、`script_module` を明示するか、`HtmlWriter` が `data-*` 属性を書いたかを記録する仕組みが要る）
  - 見込み: 本文の描画が `writer_fmt` 相当になる。診断では `xw_fmt` が `with_tree` の約 63%（`with_tree / xw_fmt` 1.57）、xtask では約 52%（1.92）で、本文の描画で 4〜5 割の短縮が見込める。ページ全体は本文以外の費用が加わるため、短縮率は下がる
  - 計測: `bench-ssr-http` に writer 版のルートを足す（応答本文のバイト比較の契約の見直しが要る）
  - semver: app・server・dist-server（必要なら core）のバンプが要る
- 案 B: Node 構築の小さな改善。`el` とタグヘルパへの `#[inline]` と、`estimated_html_len` の先行走査の扱い
  - 見込みの上限は小さい。先行走査は描画のみの約 5〜7% で、木構築の確保は §3.12 の借用化の効果（約 2%）の範囲である
  - `with_tree` が 0.1812 ms を下回るかは、Mac mini での計測が要る。core のバンプが連鎖する
- 案 C（要判断）: スコアボードの定義。`with_tree` は Node API の指標として残し、推奨形（`writer_fmt` 相当）を別の指標として並べるかを、ADR-1 の判断として扱う。`page()` を差し替えて数値を良く見せることはしない
- 案 D: `xtask` と診断で `tree_only` が約 1.7 倍違う原因の切り分け。計測条件（割り当ての状態・`page()` の複製の差）を揃えてから、案 B の見込みを見直す。H5（codegen-units）は不支持だったため、`codegen-units` の統一は案に含めない

### 9.7 計測条件・検証・再現・生データ

- 機種: Apple M4 Max、macOS 27.2.1、rustc 1.100.1、基準コミット 3910d922。固定機の Mac mini では未検証である
- 並列ラン中の開発機で測った。各ラン直前の 1 分平均の load average は、診断が 17.0〜29.8、codegen-units 16 の診断が 14.0〜22.6、xtask が 16.9 だった。絶対値は参考にとどめ、比だけを根拠にした
- 検証: 診断は全 5 ラン（2 条件）で `verify` が真だった。xtask は全 5 ラン（2 条件）で `escape_ok`・`row_count_ok`・`writer_identical_ok` が真だった。診断の関数は、rows 0・1・2・1000・10000 で `render(&page(rows))` とのバイト一致を `bench/direct-writer/tests/byte_identity.rs` が固定し、`xss_writer.rs` が生の `<script>` の不在とエスケープ済みラベルを固定する
- 再現
  - 診断: `cargo run --release --locked --manifest-path bench/direct-writer/Cargo.toml --bin ssr_path_diag`
  - codegen-units 16: 上の環境変数 `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16` を付けて、別の `CARGO_TARGET_DIR` へ実行する
  - xtask: `cargo run -p xtask --release --locked -- bench-ssr`（codegen-units 1 の比較は `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` を付け、別の `CARGO_TARGET_DIR` を使う）
- 生データは [`docs/reports/assets/perf-baseline-2026-12/`](assets/perf-baseline-2026-12/) に添付した（JSON の行のみ）
  - `ssr-path-4279-run1〜5.jsonl`、`ssr-path-4279-cgu16-run1〜5.jsonl`、`ssr-path-4279-xtask-default-run1〜5.jsonl`、`ssr-path-4279-xtask-cgu1-run1〜5.jsonl`
  - 添付前に、ユーザー名・ホームディレクトリの絶対パスを含む語が 0 件であることを grep で確かめた

## 10. #4277 CSR create の持ち越し検証の省略

### 10.1 原因

- clear の後の create は、空のキャッシュを持ち越して「未検証」のまま適用に入る。連続 Insert の区間は照合を呼ばないため、未検証が立ったまま `verify_final` に達し、挿入した 1,000 行を全件走査していた
- この走査が §8.5 で増えた `getAttribute`（約 1,000 回）と `nextElementSibling`（約 1,000 回）に一致する。初回の create は未検証にならないので走査は起きない

### 10.2 変更

- `keyed_children_cache::adopt` が、持ち越しの生存エントリが 0 件で子要素も 0 個のとき、検証済みとして返す
- 子要素が 1 個以上ある場合と、エントリが 1 件以上ある場合は従来どおりである。並べ替えの検出は弱めていない
- native テストで、走査 0 回、子要素ありの破棄、tombstone のみの引き継ぎを固定した

### 10.3 計測

- 時間と DOM 回数の再計測は未検証である。計測時の負荷（1 分平均 load average 約 14）が基準の 3 を超え、`bench/csr` の依存も未導入だったため、受け入れ条件の create total < 8.1 ms は確認していない
- 期待値は、create の read が 7,005 回から約 5,003 回に戻ること（`getAttribute` 約 1 回、`nextElementSibling` 0 回）である。静かな環境での `run_counters.mjs --stages` と PROTOCOL §7 の 5 ラン計測が必要である
- 束縛点走査の接頭辞共有とキー複製の削減は、内訳の計測が無いため見送った

## 11. keyed update の全行照合の削減（#4278）

§8.5 で残った `verify_final` の読み出しを、`MutationObserver` による外部変更の監視で省いた（設計は `docs/design/keyed-item-minimal-update-design.md` §6.7）。

### 11.1 計測条件

- 前: main（`3910d922`）、後: 本変更。同じ機械・同じ Chrome 158 で、5 ラン交互に計測した。fandhe の配布 wasm は wasm-opt なし（`BENCH_SKIP_WASM_OPT=1`。環境の wasm-opt が 129 で、ハーネスの pin 116 と異なるため）。
  そのため絶対値は §8 と比較できず、前後の比較だけが有効である
- 機械は Mac mini ではない。Mac mini での値は未計測である
- bundle-size テスト（`bundle_size.rs`）はこの環境では main でも失敗したため、payload の前後は未検証である

### 11.2 DOM 呼び出し数（fandhe、`run_counters.mjs`、5 反復で同値）

| 操作 | read（前→後） | write | 備考 |
|------|---------------|-------|------|
| create | 7,005 → 7,009 | 4,003 → 4,003 | `MutationObserver.takeRecords` 等が数回増えた |
| update | 4,710 → 2,513 | 100 → 100 | 約 2,200 回減った |
| clear | 10 → 14 | 1 → 1 | 同上 |

- 対象に `MutationObserver` の `takeRecords`（read）・`observe`/`disconnect`（write）を追加した。他のフレームワークは使わないため値は変わらない

### 11.3 時間（ms、p50 の 5 ラン中央値、p95 の範囲）

| 操作 | 前 | 後 |
|------|----|----|
| create | 8.2 | 8.3 |
| update | 2.8 | 2.5 |
| clear | 0.7 | 0.8 |

- update の p95 は前 3.1〜3.6、後 2.8〜3.2 である
- update は約 0.3 ms（約 10%）短くなった。目標の 1.9 ms（react・preact 並み）には届いていない。create と clear は 0.1 ms 刻みの雑音の範囲である
- 残りの update の読み出し（約 2,500 回）は、行ごとの `Update` の差分検証（`tagName`・`attributes`・`CharacterData.data` 等）で、本変更の対象外である

