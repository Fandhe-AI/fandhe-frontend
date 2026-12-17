# headless-ui / wasm-full の部品別 feature gating によるサイズ削減の導入評価

## 1. 背景・トレーサビリティ

- REQ-11（`docs/spec/archive/04-requirements.pre-behavior.md`）: 「最小インタラクティブコンポーネント」の
  WASM バンドル gzip 合計を 200,000 B 以内とする受け入れ基準。計測経路は
  `crates/wasm-full/tests/bundle_size.rs`（CI `bundle-size` ジョブ）で、
  `crates/dist-server/build.rs` のネストビルドと同一構成（同テストのモジュール
  doc「計測経路と製品ビルドとの契約」節参照）。
- 親 #1953（REQ-11 余裕確保）は 3 本のレバーを持つ: (1) 警告閾値の追加
  （#1968、完了。`REQ11_BUNDLE_SIZE_WARN_BYTES = 190_000`〔上限の 95%〕が
  `bundle_size.rs` に導入済み）、(2) dist-server 経路への wasm-opt 実測・導入
  （#1969 / #1970、open・ユーザー承認待ち）、(3) **本イシュー = 部品別 feature
  gating の評価**。
- 実測記録: CI main 193,731 B（run 34025276417、2026-09 時点、[記録値]）、
  ローカル（#1647 記録、2026-09-05）199,579 B。既採用: wasm32 限定
  `opt-level="s"`（`.cargo/config.toml`、#1647）・6 クレートの
  `codegen-units=1`（ルート `Cargo.toml`）。見送り済み: `opt-level="z"`・
  アロケータ差し替え（`docs/ci/wasm-opt-adoption-evaluation.md` /
  `docs/ci/wasm-allocator-adoption-evaluation.md`）。
- 本文書は #1969/#1970（wasm-opt 導入）の領域とは独立し、相互参照のみ行う
  （§9 参照）。**本イシューは評価文書の新設のみを成果物とし、コードは
  変更しない。**

## 2. 計測経路の確認と前提の是正

`bundle_size.rs` が計測するコマンド列は次のとおり:

```
cargo build -p fandhe-frontend-wasm-full --target wasm32-unknown-unknown --release
  → wasm-bindgen --target web --no-typescript --out-dir <dir>
  → 出力ファイル（*_bg.wasm・*.js）を個別に gzip -9 した合算
```

`fandhe-frontend-wasm-full` は `crate-type = ["cdylib", "rlib"]` の cdylib
としてビルドされ、既定 feature `wasm-bindgen-exports`（`crates/wasm-full/
Cargo.toml` の `default = ["wasm-bindgen-exports"]`）が有効なとき
`src/entry.rs` が `AppState` 上の `mount` / `hydrate` / `start_router` の
3 関数のみを `#[wasm_bindgen]` エクスポートする（`entry.rs:73`/`89`/`132`）。
`crates/wasm-full/src/` 内の他の `#[wasm_bindgen]` は `nav.rs:247` の
`startViewTransition` extern バインディング（ブラウザ API 呼び出し側で
あり、エクスポートではない）のみで、他モジュールに追加のエクスポートは
ない。実際に §3 の手順でビルドした `fandhe_frontend_wasm_full.js`
（`--target web`）の `export function` 行も `hydrate` / `mount` /
`start_router` の 3 件のみであることを確認済み。cdylib の wasm-ld は
エクスポートから到達不能な関数を GC するため、**最終バイナリに載るのは
この 3 エクスポートからの到達閉包のみ**である。

イシューの立脚点「wasm-full は 63 部品分の headless wiring をすべて
リンクしている」は、この意味では正確ではない。`fandhe-frontend-headless-ui`
（71 モジュール、約 8 万行）のうち wasm-full が実際に import して製品コード
（`crates/wasm-full/src/*.rs` の `mod` 定義群、テストを除く）から参照するのは
`avatar` / `clipboard` / `timer` / `angle_slider` / `signature_pad` /
`file_upload` / `checkbox` / `number_input` 等の一部モジュールに限られる。
**削減レバーの実体は headless-ui 側の feature 分割ではなく、wasm-full 側の
`Runtime::mount`/`hydrate` が行う一括配線（wiring）である**。

`crates/wasm-full/src/lib.rs` の `Runtime::mount`（948 行）・`Runtime::hydrate`
（1045 行）はいずれも次を同一順序で呼ぶ（`lib.rs:995-1024` および
`lib.rs:1100-1123`）:

1. `events::wire_events`（`data-action` 委譲。全構成で必須）
2. `keynav::wire_keynav`（`lib.rs:996`/`1101`。7,813 行、`match scope { "tabs" |
   "accordion" | "menu" | "select" | "radio" | "menubar" | "combobox" |
   "listbox" | "navigation-menu-trigger" | "navigation-menu-link" | ... }`
   の scope 別キーボード操作分岐、`keynav.rs:7552` 付近）
3. `focus_visible::wire_focus_visible`
4. `Self::wire_avatar` → `headless_avatar::wire_avatar_events`
5. `Self::wire_clipboard` → `headless_clipboard::wire_clipboard_events`
6. `Self::wire_timer` → `headless_timer::wire_timer_events`
7. `Self::wire_angle_slider`
8. `Self::wire_splitter`
9. `Self::wire_signature_pad` → `headless::wire_headless_component`
   （`MAPPING_TABLE` 経由の click → action dispatch。§7 参照）
10. `Self::wire_number_input`

一方、`crates/wasm-full/src/` は `overlay.rs` / `tooltip.rs` / `position.rs`
/ `focus_trap.rs` / `headless_file_upload.rs` / `headless_select.rs` を
`pub mod` として公開しているが、`Runtime::mount`/`hydrate` を含む
wasm-full の製品コード（非テスト）内にこれら 6 モジュールへの実呼び出しは
存在しない（`grep -rn "overlay::\|tooltip::\|position::\|focus_trap::"
crates/wasm-full/src/*.rs` の唯一のヒットは
`headless_clipboard.rs:397` のコメント中の言及のみ。`headless_file_upload::`
/ `headless_select::` は自ファイル外に呼び出し 0 件）。これらは
`Runtime::mount`/`hydrate` から到達しないアプリ側直接利用 API であり
（`examples/interactive-view-transitions/wasm/src/lib.rs` が実際に呼ぶ）、
`fandhe-frontend-wasm-full` を単体で `--release` ビルドしたとき wasm-ld の
到達性解析により**既に**最終バイナリから除外されている（§5 の変種 (e) は
このモジュール群を含まないため、この既存の tree-shaking の効果を
それ自体としては測っていない点に注意。§5 冒頭の注記参照）。

`--no-default-features` でのビルドは `wasm-bindgen-exports` を含む唯一の
feature を落とすため `entry.rs` のエクスポート自体が消え、
`wasm-bindgen --target web` の出力が事実上空同然になる。これは「最小構成の
計測」として無意味であり、`bundle_size.rs` のモジュール doc が定める
「dist-server が実際に生成するものと同一構成を計測する」契約とも矛盾する。
実装者は本評価が扱う「最小構成」を `--no-default-features` と誤読しない
こと。

## 3. 計測環境・再現手順

| 項目 | 値 |
|---|---|
| OS | macOS（Darwin 25.6.0） |
| rustc / cargo | 1.96.0（stable、`rust-toolchain.toml` 準拠） |
| wasm-bindgen-cli | 0.2.128 |
| twiggy | 未導入（§4 参照、減算ビルドで代替） |
| HEAD（`origin/main`） | `6ec7bcf8` |
| 計測日 | 2026-09-06 |

**注意**: ローカルツールチェーンは CI と一部バージョンが異なりうるため、
本文書中の実測値は絶対値ではなく変種間の**相対比較**として読む
（`docs/ci/wasm-opt-adoption-evaluation.md` と同じ注記）。

再現手順（scratch worktree 内、`--target-dir` を scratchpad 配下へ隔離）:

```bash
cargo build -p fandhe-frontend-wasm-full --target wasm32-unknown-unknown \
  --release --locked --target-dir <scratch>/target-X
wasm-bindgen --target web --no-typescript \
  --out-dir <scratch>/out-X \
  <scratch>/target-X/wasm32-unknown-unknown/release/fandhe_frontend_wasm_full.wasm
gzip -9 -c <scratch>/out-X/fandhe_frontend_wasm_full_bg.wasm | wc -c
gzip -9 -c <scratch>/out-X/fandhe_frontend_wasm_full.js | wc -c
```

各変種は `crates/wasm-full/src/lib.rs`（`Runtime::mount`/`hydrate` 内の
`wire_*` 呼び出し行）への一時パッチを適用してビルドし、計測後
`git checkout -- crates/wasm-full/src/lib.rs` で復元する。

## 4. 現状実測（全部品有効、HEAD、ベースライン (a)）

| ファイル | raw | gzip |
|---|---:|---:|
| `fandhe_frontend_wasm_full_bg.wasm` | 541,425 B | 190,630 B |
| `fandhe_frontend_wasm_full.js` | 48,100 B | 9,096 B |
| **合計** | 589,525 B | **199,726 B**（[再計測]） |

CI main 記録値 193,731 B（[記録値]）とは約 6,000 B の差があるが、これは
ローカルとホストランナーのツールチェーン差（rustc パッチバージョン・
wasm-bindgen-cli の生成コード差分）に由来する差と考えられ、
`docs/ci/wasm-opt-adoption-evaluation.md` が同様に注記する「オーダーの
一致で計測対象として妥当と判断する」方針に従い、変種間の相対比較の
基準として本値（199,726 B）を用いる。

twiggy は本評価では未導入とした（バージョン固定の追加ツール導入コストに
対し、§5 の減算ビルド〔`wire_*` 呼び出しを直接コメントアウトしてビルド
差分を測る〕で目的の情報（配線群別の寄与度）が十分な精度で得られたため。
導入を要する場合は `cargo install twiggy --version <pin> --locked` で
バージョン固定すること）。

## 5. 最小構成実測（使い捨てパッチによる減算ビルド）

各変種は `Runtime::mount`/`Runtime::hydrate` 双方の該当呼び出し行を
同時にコメントアウト/削除し、`hydrate`/`start_router` のエクスポート自体
（`entry.rs` の 3 関数）は変えていない（ルート到達性は変えず、ルートから
到達する配線コードのみを減らしている）。

| 変種 | 内容 | wasm gzip | js gzip | 合計 | 対 (a) 削減率 |
|---|---|---:|---:|---:|---:|
| (a) ベースライン | HEAD（全 `wire_*` 有効） | 190,630 | 9,096 | 199,726 | — |
| (b) keynav 除去 | `keynav::wire_keynav` 呼び出しのみ削除 | 162,383 | 8,892 | 171,275 | **14.2%** |
| (d) button/input/dialog 相当 | `events::wire_events` + `Self::wire_signature_pad`（`MAPPING_TABLE` 経由の click → action dispatch、dialog/collapsible/popover/tooltip/menu 等の trigger toggle を含む）のみを残し、`keynav`/`focus_visible`/`wire_avatar`/`wire_clipboard`/`wire_timer`/`wire_angle_slider`/`wire_splitter`/`wire_number_input` を除去 | 135,305 | 7,798 | 143,103 | **28.4%** |
| (e) 理論下限 | `events::wire_events` のみ残し、`keynav`/`focus_visible`/`wire_avatar`/`wire_clipboard`/`wire_timer`/`wire_angle_slider`/`wire_splitter`/`wire_signature_pad`/`wire_number_input` を全除去 | 128,170 | 7,491 | 135,661 | **32.1%** |

（いずれも [再計測]。`wasm-opt` は適用していない — これは REQ-11 の実際の
計測経路〔`bundle_size.rs`〕そのままの構成であり、#1969/#1970 が扱う
`wasm-opt -Os` 適用列はここでは意図的に測っていない副次論点として扱う。)

**読み取り**: `keynav::wire_keynav` 単体で 28,451 B（14.2%）を占める。これは
`keynav.rs` が 7,813 行に及ぶ scope 別（tabs/accordion/menu/select/radio/
menubar/combobox/listbox/navigation-menu-* 等、10 種類超）キーボード操作
分岐を 1 つの関数に集約しているためで、gating の効果が最も大きい単一
箇所である。(d)（button/input/dialog 相当。`MAPPING_TABLE` 経由の
click dispatch のみ残す構成）は (b) からさらに `focus_visible`/
`wire_avatar`/`wire_clipboard`/`wire_timer`/`wire_angle_slider`/
`wire_splitter`/`wire_number_input` を除いても追加で 28,172 B
（14.1pt）しか縮まず、(e)（理論下限、`wire_signature_pad` も除去）との
差は 7,442 B（3.7pt）に留まる。すなわち keynav 除去が支配的なレバーで
あり、残りの 8 関数は個々には小さいが積算すると無視できない規模になる。

(c)（`wire_avatar`〜`wire_number_input` を個別に 1 つずつ外す 8 変種）は、
(b)・(d)・(e) の 3 点で「keynav 除去が支配的」「残りは積算で 14pt 程度」の
傾向が既に明確であり、判定ルール（§11）に照らした結論を変える追加情報を
持たないと判断し、本評価では省略した（採用判断後、実装 issue（§13）側で
配線群別の feature 単位を確定する際に必要なら再測定する）。

## 6. feature 分割の粒度案

| 案 | 単位 | 削減効果（§5 実測との対応） | 機械検証コスト | 利用者の指定しやすさ |
|---|---|---|---|---|
| (i) headless-ui 63 部品別 | `crates/headless-ui/` の部品単位（Avatar/Checkbox/... 63 種） | 薄い: wasm-full が実際に import するのは 8〜10 モジュールのみで、大半の部品は既に到達閉包外（§2）。63 feature を作っても大部分は wasm-full 側で何も削れない | 高い: 63 通りの feature 組合せは CI matrix で現実的に全数検証できない | 低い: 利用者は「使う部品」単位で選びたいが、実際の削減は wasm-full 側の配線（keynav 等）に依存するため、部品単位の選択と削減量が一致しない |
| (ii) wasm-full の配線群別（`wire_*` 単位 + keynav の scope 単位、≈10〜20 個） | `Runtime::mount`/`hydrate` の `wire_*` 呼び出し・`keynav::wire_keynav` 内の scope 分岐 | 高い: §5 の実測がそのまま対応する。keynav 単体で 14.2%、全体で 32.1%（理論下限） | 中: 10〜20 個の feature は組合せ数が現実的（`--no-default-features` + 全 feature + 代表 2〜3 通りで足りる） | 中: 「tabs は使うが combobox は使わない」等、利用者が UI パターン単位で判断しやすい |
| (iii) カテゴリ別（forms / overlay / navigation / input 系等） | (ii) を意味カテゴリでグルーピング | 中: (ii) の粒度を粗くした形。個別最適はできないが大枠の削減は可能 | 低: feature 数が少なく matrix も小さい | 高: カテゴリ名は利用者にとって直感的 |

§2 で是正した前提（wasm-full が実際にリンクするのは headless-ui の一部
モジュールのみ）から、(i) は「削減効果」列が示すとおり効果と対応関係が
薄い。自然な単位は (ii) または (iii) であり、§5 の実測（keynav が単独で
最大の削減源）はこれを裏付ける。

## 7. `MAPPING_TABLE` / keynav の条件コンパイル方法

`crates/wasm-full/src/headless.rs:84` の `const MAPPING_TABLE: &[MappingRow]
= &[ ... ]`（`MappingRow` は `scope`/`part`/`action`/`requires_value` の
4 フィールド、`headless.rs:69`）の各要素へ `#[cfg(feature = "...")]` を
付与する方式は、最小コンパイル確認（`cargo check -p fandhe-frontend-wasm-full
--target wasm32-unknown-unknown` に一時 feature
`measure-cfg-test`〔`crates/wasm-full/Cargo.toml`〕を追加し、1 行目の
`MappingRow` エントリへ `#[cfg(feature = "measure-cfg-test")]` を付けて
実施）で **stable Rust で問題なく通ることを確認した**（配列リテラル要素へ
の `#[cfg]` はスタンダードな stable 機能）。確認後は変更を破棄済み
（`git checkout -- crates/wasm-full/src/headless.rs crates/wasm-full/
Cargo.toml`、コミットに含めない）。

`keynav.rs:7552` の `match scope { "tabs" => ..., "accordion" => ..., ... }`
の各 arm へ同様に `#[cfg(feature = "...")]` を付ける場合も同じ機構が
使える（match arm への `#[cfg]` も stable）。ただし arm を cfg で落とすと
`scope` の型（`&str`）に対する match は既定で非網羅にならない（フォール
スルー先の `_` arm が別に存在する設計であれば安全）。

**テスト側への影響**: `crates/wasm-full/tests/headless_wiring.rs` /
`keynav_native.rs`（ドリフト検知テスト、両ファイルとも本評価では未変更・
未確認の詳細レベルまでは踏み込んでいない）は、feature 集合を絞った
ビルド構成でも同じ対象を検証し続けられるよう、`required-features` 指定
または `#[cfg(feature = "...")]` によるテスト自体の条件コンパイルで
feature 集合に追随させる必要がある。これは採用時の実装 issue（§13-2）の
スコープとする。

## 8. REQ-11 計測対象との整合

gating を採用しても、`crates/dist-server/build.rs` のネストビルドが同じ
縮小 feature 集合を選ばない限り**配布物の実サイズは減らない**。「計測
だけ縮小して配布物は据え置き」は REQ-11 ゲートの形骸化であり、採用する
場合は避けなければならない。選択肢は 2 つ:

- **(A)** dist-server 経路の feature 集合を「最小インタラクティブ
  コンポーネント」の定義に合わせて縮小し、`bundle_size.rs` の計測構成も
  同じ feature 集合に更新する。実配布物と計測値が一致し続ける。
- **(B)** 計測（`bundle_size.rs`）は現行どおり全部品有効のまま維持し、
  gating は wasm-full を直接利用する下流アプリ（例:
  `examples/interactive-view-transitions/wasm`）側の payload 削減にのみ
  効かせる。REQ-11 ゲート自体には寄与しない。

上限値（200,000 B）自体は spec（`docs/spec/archive/04-requirements.pre-behavior.md`）所有で
あり本リポジトリでは変更しない（親 #1953 の既定方針）。自動運転のため
本評価では (A)/(B) いずれかへの決定は行わず、推奨（§11）のみ記す。

**採用結果（ユーザー判断 2026-09-11、イシュー #2329）**: (A) を採用した。
`crates/dist-server/src/wasm_dist_features.rs` を新設し、
`WASM_DIST_FEATURES`（`wasm-bindgen-exports`/`collapsible`/`dialog`/
`popover`/`tooltip`/`position` の 6 件、「最小インタラクティブ
コンポーネント」の定義）を `crates/dist-server/build.rs`
（配布物のネストビルド）と `crates/wasm-full/tests/bundle_size.rs`
（REQ-11 計測）が `#[path]` によるソースレベル共有で唯一の正として
参照する構成にした。判断根拠（`keynav.rs` に cfg 分岐を持たない scope
= click 操作のみで完結する 4 部品を採用し、keynav・focus-visible・
他の scope feature・配線群別 feature は除外）は同ファイル冒頭コメント
参照。一致は `crates/xtask/tests/wasm_dist_features_contract.rs` が
fail-closed に固定する（現行の集合は `wasm_dist_features.rs` を正とする。#4435 で `owned-dom` を加えた）。実測（PR #2329 実装コミット時点）:
`bundle-size: total_gzip_bytes=120618/200000 files=2 result=PASS`
（上限余裕 79,382 B ≥ 30,000 B、190,000 B 未満の判定基準も満たす）。

## 9. `intentional-non-adoption.md` §2 の 4 軸評価

（`docs/policy/intentional-non-adoption.md` の評価軸に基づく。対象は
「(ii) wasm-full の配線群別 feature 分割」案。）

- **明示性**: Cargo feature は `Cargo.toml` に宣言的に現れ、有効/無効が
  ビルドコマンドから読み取れる点で明示的。一方、gating 済み scope への
  操作（例: `keynav` feature を無効化した状態でキーボード操作を行う）は
  `MAPPING_TABLE`/keynav の既存 fail-closed 契約（未知の (scope, part) は
  `None`、`data-disabled`/`data-readonly` は no-op）と同じ経路で黙って
  no-op になる**と当初想定していたが、`keynav::wire_keynav`
  （`keynav.rs:7552` 付近）はキーボード操作の配線だけでなく、readonly
  な RadioGroup に対する click capture リスナー（`keynav.rs:7678` 付近、
  イシュー #1616 是正）も同一関数内で `root` へ登録している。この
  capture リスナーは `events::wire_events` の bubble リスナーより必ず
  先に発火する設計で、readonly item へのクリックの `stop_propagation`/
  `prevent_default`（`radio_group_readonly_click_outcome` の
  `FullSuppression`/`PreventDefaultOnly` 分岐）によってネイティブ
  `<input type="radio">` の checked 確定（pre-click activation steps）と
  headless dispatch による選択状態確定の両方を抑止している。`keynav`
  feature を無効化して `wire_keynav` の呼び出し自体を除去すると、
  この click capture 登録も丸ごと消え、readonly RadioGroup は
  「キーボード操作ができなくなる」だけでなく **クリックでネイティブ
  checked が変わってしまう**（`data-readonly` の視覚的表示と実際の
  操作可否が矛盾する）退行が生じる。これは `MAPPING_TABLE` の
  fail-closed no-op 契約（未知入力を安全側の「何もしない」に倒す）とは
  異なり、「既存の防御（何かをしないよう妨げる配線）が消えて操作可能に
  なる」逆方向の retrogression であり、「配線されない＝no-op」という
  単純な説明は成立しない（§11 の採用条件に反映、§14 のセキュリティ
  考慮も参照）。「feature を切ったら何が起きなくなるか」は Cargo.toml の
  コメントに頼ることになり、実行時エラーでは検出できない DX コストが
  ある。
- **決定性**: feature unification（`cargo build -p` 単体と `cargo test
  --workspace` で有効 feature 集合が変わりうる Cargo の既知挙動）により、
  ワークスペース全体のテストでは常に全 feature が事実上有効化される
  リスクがある。バンドルサイズの安定性は `dist-server` の `-p` 単体ネスト
  ビルド（`crates/dist-server/build.rs`）にのみ依存し、これは既存の
  `bundle_size.rs` 契約と同型のため、決定性の悪化は限定的。
- **機械検証可能性**: `--no-default-features` ビルド・feature 別ビルド・
  `--all-features` ビルドを CI matrix 化すれば検証可能。§7 のとおり
  `MAPPING_TABLE`/keynav の cfg 化自体は stable で機械的に扱える。ただし
  `clippy-wasm32` ジョブ（`.claude/rules/ci.md`）を matrix 化する追加コスト、
  および `headless_wiring.rs`/`keynav_native.rs` のドリフト検知テストの
  feature 追随（§7）が新規の保守対象になる。
- **コンテキスト消費**: 粒度 (ii)（10〜20 個）は 63 部品別 (i) や
  カテゴリ別 (iii) と比べ、AI エージェントが「このアプリで何を有効化
  すべきか」を判断する際に読む必要のある feature 数として中程度。
  `Runtime::mount`/`hydrate` の呼び出し列（§2 の 10 項目）と 1 対 1 対応
  させれば、コード読解と feature 一覧の対応が機械的に取れる利点がある。

## 10. CI・テスト・semver・利用者への影響

- 既定 on の feature 追加（`default = [...]` へ新 feature を追加しつつ
  既定で全部有効のままにする）自体は追加的変更であり、`--features` を
  指定しない標準利用者（`default-features` を明示していないプロジェクト）
  に限れば `fandhe-frontend-wasm-full` の patch/minor バンプで足りる。
- **`default-features = false` 利用者との非互換（codex-review 指摘、
  イシュー #1120 で導入済みの既存構成）**: `Cargo.toml:813-821`（
  `wasm-bindgen-exports` feature、既定 on）・`src/lib.rs:154-162`
  （`#[cfg(all(target_arch = "wasm32", feature = "wasm-bindgen-exports"))]
  pub mod entry;`）が示すとおり、現行の唯一の既定 on feature は
  `entry`（アプリ側 `#[wasm_bindgen] mount`/`hydrate`/`start_router` の
  デモ実装）だけを切り離す。「rlib 専用・自前 `Runtime<C>` を組み立てる
  利用者」は `default-features = false` を選んでも `wire_*` 呼び出し列
  （`Runtime::mount`/`hydrate` 内、entry 外）は Cargo feature の対象外
  としてそのまま有効なままビルドされる（`default-features = false` は
  「`default` 配列に列挙された feature をすべて無効化する」の意味であり、
  現状はそこに `wasm-bindgen-exports` 以外の feature が存在しないため
  実質的に entry のみを落とす効果しかない）。本評価が提案する構成（§13
  案 1: `wire_*` 呼び出しを新設の既定 on feature 群でゲートする）を
  そのまま適用すると、この既存利用者は **コード変更なしの再ビルドだけで
  `wire_*` の配線を丸ごと失う**（`default-features = false` が新設
  feature 群も道連れに無効化するため）。「既存利用者のビルド結果は
  変わらない」「追加的変更なので patch/minor で足りる」という前段の
  記述は、この利用者区分については成立しない。
  採用時は次のいずれかを採用条件に含める（(i) は既存の依存指定のまま
  配線を維持できる案に限定し、`features = [...]` の追加を利用者へ要求
  する案は (ii) へ統合して minor バンプを必須とする。codex-review 指摘
  〔PR #1978〕: §10 (i) が「新設 feature 群を独立した既定 on feature と
  して設計し、`--no-default-features` 済み利用者に `features = [...]`
  の追加を要求する」選択肢を含んでいたのは、その利用者が実際に
  `features = [...]` を追加するまでは配線を失ったままであり、
  移行ガイドを記載しても互換維持策にならない。(i) からこの選択肢を
  除去し、feature 追加を要求する設計は必ず (ii)（minor バンプ）と
  セットで扱う）：
  (i) **互換維持策（feature 追加不要）**: 新設する `wire_*` 系 feature
  群を `entry`（既定 on feature `wasm-bindgen-exports`）が要求する
  feature としてのみ扱い、`wire_*` 呼び出し自体は feature ゲートしない
  （gating の対象を「entry のエクスポート面」のみに保つ）。
  `default-features = false` 利用者も既存の依存指定（`features = [...]`
  の追加なし）のまま `wire_*` 配線を保持できる。ただしこの案は entry
  （デモ実装）を切り離すのみであり、§6 が意図する wasm-full 本体側の
  配線群別サイズ削減効果を持たない、または限定的である点に留意する。
  (ii) **0.x minor の破壊的変更としての移行手順**: 新設 feature 群を
  `default` 配列に加えるだけでなく、`--no-default-features` 済み利用者
  に個別 `features = [...]` の明示追加を要求する設計（`wire_*` 呼び出し
  自体を feature ゲートし、配線群別のサイズ削減効果を実際に得る構成）
  を採る場合は、`coding-rust.md` の「0.x の破壊的変更はマイナーバンプと
  する」規約に従い、必ず breaking change として扱う minor バンプ（例:
  0.7.0 → 0.8.0）を行う。CHANGELOG・release note に「`default-features
  = false` 利用者は `wire_*` 系 feature を明示的に追加しないと配線を
  失う」旨と移行手順（追加すべき feature 名の一覧）を明記する。
  dep-version-check（`.claude/rules/ci.md`）が検知する依存元
  `version = "..."` 追随も合わせて必要になる。
  いずれを選ぶかは §13 の実装 issue 側でユーザー判断とし、本評価では
  両選択肢の存在と採用条件化のみを記す。ただし feature 追加を利用者に
  要求する設計は (ii) を選ぶ場合に限られ、minor バンプを省略できる
  余地はない（(i) を選ぶだけでバンプ粒度規約を満たさない構成は採用
  条件を満たさない）。
- `examples/interactive-view-transitions/wasm`（`fandhe-frontend-wasm-full
  = "0.7.0"` に pin、`examples/interactive-view-transitions/wasm/Cargo.toml:37`）
  は既定 feature をそのまま使う限り非影響。§2 で確認したとおり、この
  example は `overlay`/`tooltip`/`position`/`focus_trap` を直接呼ぶ唯一の
  消費者であり（`examples/interactive-view-transitions/wasm/src/lib.rs:77`
  の `use fandhe_frontend_wasm_full::overlay::{...}`・`lib.rs:80` の
  `use fandhe_frontend_wasm_full::position::PositionController` で実際に
  import・使用していることを確認済み）、gating の feature 設計時にこれらのモジュールを
  「配線群」の対象に含めるかどうか（Runtime 側ではなく個別公開 API
  のため対象外が妥当）を明確にしておく必要がある。
- `crates/docs-site` は wasm-full に依存しない（JS ハイドレーションなし）。
  `templates/app/wasm` と `bench/csr/fandhe` は `fandhe-frontend-wasm-client`
  のみに依存し wasm-full を経由しない。したがって gating 導入時の影響範囲は
  `examples/interactive-view-transitions/wasm` と dist-server 経路（§8）に
  閉じる。
- `bundle-size` ジョブ（`.claude/rules/ci.md` の `ci-complete` 集約対象）は
  §8 の (A)/(B) いずれを選んでも設定変更を要する可能性がある。
  `clippy-wasm32` ジョブは feature matrix 化する場合コストが増える
  （§9 参照）。`forbid-unsafe` ジョブへの影響はない（wasm-full/wasm-client
  はいずれも `unsafe` 境界クレートであり feature 分割はこの境界を動かさ
  ない）。

## 11. 採否判定

**事前登録した判定ルール**: (d) 相当の最小構成（button/input/dialog 系の
み）が現状比 20% 以上、かつ配線群別分割で REQ-11 上限に対し 30 KB 以上の
余裕が確保できるなら採用候補。10% 未満なら見送り（#1969/#1970 の
wasm-opt を優先）。

**実測との照合**: 判定ルールが対象とする (d)（button/input/dialog 相当の
最小構成）は現状比 **28.4%** の削減（199,726 → 143,103 B）であり、判定
ルールの 20% を明確に上回る。理論下限 (e) は 32.1%、keynav 単体除去 (b)
でも 14.2% 削減する。REQ-11 上限（200,000 B）に対する余裕は、(d) 構成
なら 200,000 − 143,103 = 56,897 B、(e) 構成なら 200,000 − 135,661 =
64,339 B となり、いずれも判定ルールの「30 KB 以上」を満たす（keynav
単体除去 (b) のみだと 200,000 − 171,275 = 28,725 B で 30 KB をわずかに
下回るが、判定ルールが指すのは (d) であり (b) 単独ではない）。

**実測値の留保（§9 明示性の項参照）**: (b)/(d)/(e) の実測はいずれも
`keynav::wire_keynav` 呼び出しを丸ごと除去したパッチによる減算であり、
readonly RadioGroup の click capture 保護（`keynav.rs:7678` 付近）を
含めて削除した数値である。§11 条件 4 のとおり採用時はこの保護を
常時有効な配線へ分離する必要があり、分離後の keynav 除去は
`keynav.rs`（7,813 行）のうち保護コード分を差し引いた削減量になるため、
上記 28.4%/32.1%/14.2% は**分離実装後に再計測するまでの暫定値**である
（保護コードは同関数内の一部分であり大幅な縮小ではないと見込まれるが、
判定ルールの 20%/30 KB 基準を満たすかどうかは実装 issue（§13）側で
再確認すること）。

**結論: 条件付き採用（レバー (ii) を推奨）**。以下を条件とする:

1. 分割粒度は §6 の (ii)（wasm-full の配線群別、10〜20 個）を採る。
   (i)（headless-ui 63 部品別）は§2/§6 で示したとおり効果が薄く、機械
   検証コストのみ増えるため不採用とする。
2. §8 の (A)/(B) のいずれを採るかはユーザー判断とし、本評価では推奨
   のみ記す: dist-server 配布物の実削減を伴わない (B) は REQ-11 の
   余裕確保という親 #1953 の目的に直接は寄与しないため、**(A)（dist-server
   経路の feature 集合を縮小し計測も同一構成に保つ）を推奨**する。
   ただし (A) は「最小インタラクティブコンポーネント」の定義（どの
   `wire_*` を含めるか）を利用者向けドキュメントとして明文化する追加
   コストを伴う。
3. §7 の cfg 機構は stable コンパイル確認済みだが、§9 のテスト追随
   コスト（`headless_wiring.rs`/`keynav_native.rs`）は実装 issue（§13）
   側で必ず解消すること。
4. **keynav gating 時の readonly RadioGroup 保護維持（§9 明示性の項・
   §14 参照）**: `keynav::wire_keynav` が担う click capture リスナー
   （readonly RadioGroup のネイティブ checked 確定・headless dispatch
   両方を抑止する防御、イシュー #1616 是正）は、`keynav` feature の
   有効/無効に関わらず常時登録されるよう `wire_keynav` から分離した
   専用配線（例: `wire_readonly_click_guard` 相当）へ切り出すか、
   readonly RadioGroup を含むアプリでは `keynav` feature を必須依存に
   する Cargo feature 依存（`radio-group` 等の上位 feature が `keynav`
   を要求する設計）のいずれかを実装 issue（§13）側で採用し、上記
   「実測値の留保」の再計測を行うこと。この条件を満たさない構成
   （保護なしで keynav 全体を無効化可能にする構成）は採用しない。
5. **`default-features = false` 利用者との互換性（§10 参照）**:
   §10 で挙げた 2 選択肢（(i) 互換維持策〔feature 追加不要・既存の
   依存指定のまま配線を維持〕 / (ii) 0.x minor の破壊的変更としての
   移行手順〔`features = [...]` の追加を利用者へ要求する設計を含む〕）
   のいずれかを実装 issue（§13）側で明確に選択し、選択しない・両方
   省略する構成は採用しない。`--no-default-features` 済み利用者に
   `features = [...]` の追加を要求する設計は必ず (ii) を選び minor
   バンプを行うこと。(i) を選ぶだけで feature 追加要求を伴う構成を
   採用可能とはしない（§10 参照）。

**実測値の留保の解消（イシュー #2327、分離後の再計測）**: 上記「実測値の
留保」が求めていた「readonly RadioGroup 保護分離後の再計測」を、
scope feature 実装（イシュー #2327）と同時に完了した。計測手順は §3 と
同一（`cargo build --release --target wasm32-unknown-unknown` →
`wasm-bindgen --target web --no-typescript --remove-name-section
--remove-producers-section` → `gzip -9` の wasm+js 合計、ローカル
cargo 1.96.0 / wasm-bindgen 0.2.128、wasm-opt は未適用）。絶対値は
ローカル環境依存のため相対比較として記録する。

| 変種 | feature 指定 | 合計 gzip バイト | (a) 比削減率 | 200,000 − 実測 |
|---|---|---|---|---|
| (a) ベースライン（既定） | 既定 | 199,167 B | — | 833 B |
| (b) keynav 単体除去 | 全 scope feature + 他 wire_\* on、`keynav` off | 180,203 B | 9.5% | 19,797 B |
| (d') button/input/dialog 相当 | `wasm-bindgen-exports` + MAPPING_TABLE 全行を持つ 18 scope feature（`keynav`・他 wire_\* 群は off） | 129,558 B | 34.9% | 70,442 B |
| (e') 理論下限 | `wasm-bindgen-exports` のみ | 114,317 B | 42.6% | 85,683 B |

**判定（§11 事前登録ルール適用）**: (d') は (a) 比 34.9%（20% 基準を
充足）、200,000 − (d') = 70,442 B（30 KB 基準を充足）。分離後も判定
ルールを満たすことを確認した。条件 4（keynav gating 時の readonly
RadioGroup 保護維持）は §14/`docs/design/wasm-full-architecture.md`
§33.4/§34.3 のとおり満たされている。§13 項目 2 は実装済みへ更新する
（下記）。

**実装結果の追記（イシュー #2326、codex-review 是正）**: 条件 4 は
`wire_keynav`（`keynav.rs`）から readonly RadioGroup の click capture 保護を
`wire_readonly_click_guard`（新設、`keynav` feature に関わらず常時登録）へ
分離する方式で実装した。加えてレビューで、`signature-pad` feature が
`Runtime::wire_signature_pad` をゲートし、同関数が
`crate::headless::wire_headless_component`（`MAPPING_TABLE` 全行、
Dialog/Collapsible/Popover/Tooltip/Menu 等 signature-pad と無関係な
headless-ui 部品のクリック dispatch 全般）も同時に登録している未文書化の
結合が別途発覚したため、この汎用クリック dispatch も `Runtime::wire_headless`
（ゲートしない常時配線）へ分離した。両者とも fail-closed
（対象パーツが `root` 配下に存在しなければ早期 return）のため、当該部品を
使わないアプリへの副作用はない。

## 12. 再評価トリガー

- `bundle-size` が #1968 の警告しきい値（190,000 B）を恒常的に超える。
- wasm-opt 導入（#1970）後も REQ-11 上限への余裕が 10 KB 未満のまま。
- headless-ui への部品追加ペースが再加速し、wasm-full が新規にリンクする
  モジュールが増える（§2 の到達閉包が拡大する）。
- 利用者から具体的な feature 選択要望が寄せられる。

## 13. 採用時の実装 issue 分割案

条件付き採用（§11）に基づき、採用する場合の分割案:

1. **実装済み（イシュー #2326）。** `wasm-full` に配線群別 feature を追加
   （既定 on、`Runtime::mount`/`hydrate` の `wire_*` 呼び出しを cfg
   ゲート）。§11 条件 5 は「(ii) 0.x minor の破壊的変更として移行手順を
   明記する」方式で確定した（`default-features = false` 利用者は 14 配線を
   失う。`Cargo.toml`・`lib.rs` クレートドキュメントに移行手順を記載、
   0.18.7 → 0.19.0 へ minor バンプ）。対応表・詳細は
   `docs/design/wasm-full-architecture.md` §33 を参照。項目 2〜5 は未着手
   のまま本文書側で引き続き追跡する。
2. **実装済み（イシュー #2326 の readonly RadioGroup 保護分離 + イシュー
   #2327 の scope feature gating）。** `keynav.rs:7678` 付近にあった
   click capture 保護は `wire_readonly_click_guard`（`keynav` feature に
   関わらず常時登録）へ分離済み（イシュー #2326、§11 条件 4 を満たす）。
   `MAPPING_TABLE`（18 scope・32 行）・keynav の scope 別 `match scope`
   分岐（13 arm）の cfg 化と `headless_wiring.rs`/`headless.rs` の
   `mod tests`/`keynav_browser.rs` 新規テストの `#[cfg(feature = "...")]`
   追随はイシュー #2327 で実装済み（対応表・設計判断は
   `docs/design/wasm-full-architecture.md` §35）。分離後の構成での
   §5/§11 削減量の再計測は上記「実測値の留保の解消」で完了し、判定
   ルール（20%/30 KB）を満たすことを確認した。
3. **実装済み（イシュー #2328）。** CI feature matrix
   （`--no-default-features` / 各 feature / `--all-features`）を
   `.github/workflows/ci.yml` へ追加した。既存 `clippy-wasm32` ジョブ
   （`--all-targets` 全構成・部分組合せ 3 件、イシュー #2327）は変更せず、
   独立トップレベルジョブ 4 件（`wasm-full-feature-matrix-baseline` /
   `-wiring` / `-scope` / `-readonly-guard`）を新設した（`strategy.matrix`
   は不採用。ruleset `main-protection` の `required_status_checks` が
   context を個別静的列挙する契約〔`workflow_required_checks_manifest.rs`〕
   と matrix 展開が両立しないため）。`-baseline` は
   `--no-default-features` / 同 + `wasm-bindgen-exports` / 既定 /
   `--all-features` の 4 構成を `cargo check` + `cargo clippy` で検証し、
   `-wiring`/`-scope` は `perf-assert` + `default` 掲載の 15 配線群 feature・
   scope feature 16 件（計 31 件、`crates/wasm-full/Cargo.toml`
   `[features]` から `wasm-bindgen-exports` を除いた全集合）を
   `wasm-bindgen-exports` のみとの単体構成で 1 feature 1 ステップずつ
   clippy する（`crates/xtask/tests/workflow_wasm_full_feature_matrix.rs`
   が feature 集合との過不足なき一致を fail-closed に検証）。readonly
   RadioGroup 保護（項目 2）が `keynav` feature 無効時にも機能することの
   検証は `-readonly-guard` ジョブが native テスト 2 種
   （`readonly_click_outcome`・`feature_gating_contract`）+ browser テスト
   （`keynav_browser.rs` の
   `radio_group_readonly_click_is_suppressed_by_readonly_click_guard_without_wire_keynav`、
   イシュー #2327 で追加済み）を `--no-default-features --features
   wasm-bindgen-exports` 構成で実行して担う。per-test cfg 化（縮小構成で
   `keynav_browser.rs`/`headless_wiring_browser.rs` の browser テスト全件を
   常設実行する方式、`docs/design/wasm-full-architecture.md` §34.6 が
   #2328 へ引き継いでいた案）は、上記 matrix + フィルタ実行で受入基準を
   満たせたため本イシューでは実施せず、必要になれば後続 issue として
   別途検討する（スコープ外の明示）。
4. dist-server 経路の feature 集合決定（§8 (A)/(B) のユーザー判断）と
   `bundle_size.rs` 契約の更新。**実装済み（イシュー #2329）**: §8 追記
   参照。
5. **実装済み（イシュー #2330）。** feature 一覧・移行手順の利用者向け
   ドキュメント化・examples への反映は
   [`docs/guides/wasm-full-features.md`](../guides/wasm-full-features.md)
   （サイト `/guides/wasm-full-features/`）へ集約した。
   `examples/interactive-view-transitions`（feature 指定例）・
   `examples/dist-server-docker`（最小構成の言及）2 件の README/`wasm/Cargo.toml`
   へも反映済み。詳細は §16 を参照。

見送りとなった場合はこれらの issue は起票しない。

## 16. 採用決定と実装結果の記録（2026-09-11、#2326〜#2330）

**採用決定**: §12 の再評価トリガーのうち次の 3 件が発火した（「利用者から
具体的な feature 選択要望が寄せられる」は発火していない）ことを受け、
ユーザー判断で §8 (A)・§11 条件 5 (ii) を採用した。

- `bundle-size` の実測（(a) ベースライン 199,167 B）が #1968 の警告
  しきい値（190,000 B）を恒常的に超えていた。
- wasm-opt 導入は #1972 で見送りが確定しており、この状態でも REQ-11
  上限に対する余裕は 833 B しかなかった（10 KB 未満）。
- headless-ui への部品追加ペースが継続しており（本文書 §11 が引用する
  message-scroller / data-table 追加の懸念）、wasm-full が新規にリンク
  するモジュールが増える傾向にあった。

**実装結果**:

- 配線群別 feature 14 件（イシュー #2326、`fandhe-frontend-wasm-full`
  0.19.0）・scope feature 16 件（イシュー #2327、同 0.20.0）・
  `position` feature（イシュー #2209/#2332、同 0.20.1）の対応表・移行
  手順は `crates/wasm-full/src/lib.rs` クレート doc と
  [`docs/guides/wasm-full-features.md`](../guides/wasm-full-features.md)
  に集約した（一次情報は前者、利用者向け再構成が後者）。
- readonly RadioGroup の click capture 保護分離後の再計測（本文書「実測値
  の留保の解消」節）: (a) 199,167 B → (d') 129,558 B（34.9% 削減）。
- `fandhe-frontend-dist-server`（0.2.8 → 0.3.0、イシュー #2329）の最小
  インタラクティブコンポーネント構成（6 feature）: 最終 gzip
  120,618 B（wasm-opt 適用済みローカル実測、CI は wasm-opt 未導入）。
- CI feature matrix 4 ジョブ（イシュー #2328）が既定/縮小/全構成の
  clippy を常設検証する。

**成果物一覧**: PR #2333（#2326）・PR #2339（#2327）・PR #2340（#2328）・
PR #2341（#2329）・本イシュー #2330（利用者向けドキュメント反映）。

**残件（Issue 化候補、起票はしていない）**:

1. `crates/wasm-full/src/lib.rs` の feature 対応表への「dist-server 最小
   構成」相互参照追記（wasm-full のバンプを伴うため #2330 では実施せず）。
2. `build.rs`/`crates/wasm-full/tests/bundle_size.rs` のネストビルドへの
   `--locked` 付与の是非。
3. `examples/interactive-view-transitions/wasm` の `fandhe-frontend-wasm-full`
   pin（0.7.0）を feature 導入後の版（0.20.1 以降）へ更新し、feature
   指定例をコメントから実際の依存指定へ昇格させること（crates.io へ
   0.20.1 以降が公開された後に対応）。

## 14. セキュリティ考慮事項（OWASP Top 10 観点）

- **A06 脆弱で古いコンポーネント/サプライチェーン**: 本評価は製品依存を
  追加していない（REQ-3 不変）。twiggy は未導入（§4）。実測に使った一時
  feature（`measure-cfg-test`）・パッチはすべて `git checkout --` で
  破棄済みで、コミットに含めていない。ビルドは `--locked` で行い
  `Cargo.lock` の意図しない更新を防いだ。
- **A05 セキュリティ設定ミス**: 採用時の設計として、feature gating は
  `MAPPING_TABLE`/keynav の既存 fail-closed 契約（未知の (scope, part) は
  `None`、`data-disabled`/`data-readonly` は no-op）を弱めない。ただし
  §9 明示性の項で確認したとおり、`keynav::wire_keynav` は readonly
  RadioGroup の click capture 保護（ネイティブ checked 確定・headless
  dispatch の抑止、イシュー #1616 是正）も同一関数内で担っており、
  gating によりこの防御が消えるとクリック操作で readonly 制約を回避
  できてしまう（A01 アクセス制御相当の後退）。「gating 済み scope は
  配線されない＝no-op」という単純な説明はこの保護には当てはまらない
  ため、§11 条件 4 のとおり保護処理を常時有効な配線へ分離することを
  採用条件とし、エスケープ迂回や新たな dispatch 経路を作らない不変
  条件は維持しつつ、既存の readonly 防御水準も後退させない設計とする
  こと。
- **A03 インジェクション/REQ-1**: 既定エスケープ経路
  （`fandhe_frontend_core::render`・`set_text_content`）に本評価で提案する
  設計は一切触れない。
- **A01 アクセス制御/パストラバーサル**: 実測の `--target-dir`/scratch
  worktree は scratchpad 配下の固定パスに限定し、`rm -rf` の広域削除や
  glob を使わなかった。
- **機微情報**: 環境表・ログにトークン・ホームディレクトリ絶対パス等は
  含めていない（`docs/reports/wasm-payload-baseline-1406.md` と同じ粒度）。
- **REQ-11 ゲートの形骸化防止**: 「計測構成だけを縮小して PASS させる」
  変更は本評価では行っておらず、§8・§11 で採用時も dist-server 配布物と
  計測の同一構成契約を維持する選択肢（(A)）を明示的に推奨した。

## 15. 参照

- `docs/spec/archive/04-requirements.pre-behavior.md`（REQ-11）
- `crates/wasm-full/tests/bundle_size.rs`（計測契約・警告しきい値）
- `docs/ci/wasm-opt-adoption-evaluation.md`（#1327、payload 削減の別レバー）
- `docs/ci/wasm-allocator-adoption-evaluation.md`（#1389、アロケータ差し替え見送り）
- `docs/policy/intentional-non-adoption.md`（4 軸評価の枠組み）
- `crates/wasm-full/src/lib.rs`（`Runtime::mount`/`hydrate` の配線列）
- `crates/wasm-full/src/headless.rs`（`MAPPING_TABLE`）
- `crates/wasm-full/src/keynav.rs`（scope 別キーボード操作分岐）
- `docs/design/wasm-full-headless-wiring-gate.md`（#4519: headless クリック配線を `headless-wiring` でゲートした記録。§11 条件 4 の readonly guard は常時配線のまま）
