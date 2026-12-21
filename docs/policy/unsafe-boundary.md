# unsafe 境界ポリシーと使用箇所一覧

## 1. 目的とトレーサビリティ

本ドキュメントは REQ-2（メモリ安全なコアランタイム）の受け入れ基準（`docs/spec/archive/04-requirements.pre-behavior.md`）が要求する
「`unsafe` を使用するコード（WASM バインディング層・FFI 依存クレート）が、コアクレートから分離された箇所に限定され、
ドキュメント上で明示されること」を満たすための成果物です。TASK-2.2（親 Issue: TASK-2.2 系列）の一部として、
TASK-2.2a（コード側の unsafe 使用箇所の洗い出し・WASM/FFI 境界への分離）と対をなし、
本ドキュメント（TASK-2.2b）が一覧・ポリシーの明文化を担当します。

PoC-2 の脅威モデルの結論は次のとおりです。コア（`fandhe-frontend-core` / `fandhe-frontend-interactive`）を safe Rust に収める限り、
ネイティブアドオン相当の攻撃面（任意メモリアクセス・バッファオーバーフロー等）はコア自体には持ち込まれません。
ただし、WASM バインディング層（`wasm-bindgen` 等）や FFI 依存クレートの内部実装に含まれる `unsafe` は、
本フレームワークの実装方針だけでは解消できない残存リスクとして扱います（第 4 節参照）。

## 2. unsafe 許容ポリシー（クレート別マトリクス）

| クレート | 方針 | 根拠 |
|---------|------|------|
| `core`（fandhe-frontend-core） | `unsafe` を全面禁止 | `#![forbid(unsafe_code)]` を `crates/core/src/lib.rs` に設定済み。REQ-2 受け入れ基準の中核 |
| `interactive`（fandhe-frontend-interactive） | `unsafe` を全面禁止 | `#![forbid(unsafe_code)]` を `crates/interactive/src/lib.rs` に設定済み（TASK-11.1a 設計・TASK-11.1b で実装）。REQ-2 受け入れ基準を `core` と同様に満たす |
| `animation`（fandhe-animation） | `unsafe` を全面禁止 | `#![forbid(unsafe_code)]` を `crates/animation/src/lib.rs` に設定済み（イシュー #2371）。外部依存ゼロのため FFI 境界を持たず、`crates/core/tests/unsafe_boundary.rs` の safe 域（`UNSAFE_ALLOWED_MEMBERS`/`DENY_UNSAFE_FFI_MEMBERS` いずれにも非該当）として `forbid-unsafe` ジョブが自動検証する（イシュー #2372） |
| `wireframe-ui`（fandhe-frontend-wireframe-ui） | `unsafe` を全面禁止 | `#![forbid(unsafe_code)]` を `crates/wireframe-ui/src/lib.rs` に設定済み（イシュー #2603）。依存は `fandhe-frontend-core` への path 依存のみで外部依存ゼロのため FFI 境界を持たず、`crates/core/tests/unsafe_boundary.rs` の safe 域（`UNSAFE_ALLOWED_MEMBERS`/`DENY_UNSAFE_FFI_MEMBERS` いずれにも非該当）として `forbid-unsafe` ジョブが自動検証する（イシュー #2604） |
| `frontend-animation`（fandhe-frontend-animation） | フレームワーク自作コードは safe Rust（`crates/frontend-animation/src/` に自作 `unsafe` ブロック 0 件）。`#![deny(unsafe_code)]` を `crates/frontend-animation/src/lib.rs` に設定済み（`#[wasm_bindgen]` 展開コードが内部で `unsafe` を含むため `forbid` は不採用、`wasm-client`/`wasm-full` と同方針、イシュー #2417）。`unsafe` は `wasm-bindgen`/`web-sys` の FFI 依存クレート内部・自動生成グルーコードに限定して許容。**CI 強制済み**: `crates/core/tests/unsafe_boundary.rs` の `DENY_UNSAFE_FFI_MEMBERS` に登録され、`.github/workflows/ci.yml` の `forbid-unsafe` ジョブが (a) `#![deny(unsafe_code)]` 属性の実在、(b) `crates/frontend-animation/src/` 配下の自作 `unsafe` トークン 0 件、(c) `allow(unsafe_code)` による deny 上書きが 0 件、の 3 点を機械検証する | rAF Driver（`raf_driver::RafDriver`/`AnimationLoop`）・DOM Target（`dom_target::DomTarget`）を実装済み（イシュー #2403/#2517）。`AnimationLoop` の rAF コールバック自己参照は `wasm-client/src/timer.rs` と同じ `Rc<RefCell<..>>` 方式で解決し `unsafe` を要しない。`animate`（`element.animate()` WAAPI 薄いラッパ、イシュー #2398）も安定版 wasm-bindgen のみで完結する duck-typing extern バインディング（`wasm-full/src/nav.rs`「判断10」と同方針）で実装済み。confetti（`canvas_target::CanvasTarget`・`confetti::fire`、canvas 2D 描画・`AnimationLoop` 駆動によるパーティクル発火、イシュー #2533）も追加済み。`fire()` が返す `AnimationLoop` ハンドルの所有権は呼び出し側（`wasm-full` の click ハンドラ）が `Rc<RefCell<HashMap<..>>>` で保持・差し替える設計であり、`step` クロージャ自身が自己の保持スロットを書き換えて drop する構造（use-after-free の温床）は採らない（`confetti.rs` モジュール doc「`AnimationLoop` の所有権契約」節参照）。pointer capture ベースの汎用ドラッグ演算（`drag::DragController`、軸制約・範囲クランプ・離脱速度推定 + spring 復帰）・`reduced_motion::prefers_reduced_motion` も安定版 wasm-bindgen/web-sys のみで完結し自作 `unsafe` ブロック 0 件（イシュー #2535）。`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/frontend-animation/src/` の結果は 0 件（confetti/drag 追加後も継続確認済み）。layout FLIP（`flip.rs`、イシュー #2518）も座標計測・rAF 再生・DOM 適用のすべてを安定版 wasm-bindgen/web-sys のみで完結させ `unsafe` を追加していない（grep 結果は追加後も 0 件のまま）。text_animation（`text_animation::typewriter_frame`/`scramble_frame`/`play_typewriter`/`play_scramble`、イシュー #2532）も `AnimationLoop`/`RafDriver`（#2403/#2517）をそのまま消費し `unsafe` を追加していない（`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/frontend-animation/src/` は本モジュール追加後も 0 件のまま確認済み）。presence（`presence::insert_exit_ghost`/`remove_when_settled`、keyed list 削除行の退場ゴースト配置・実測 CSS アニメーション時間経過後のタイマー除去、イシュー #2544）も `Closure::once_into_js`（`confetti.rs`/`layout_flip.rs` と同型の 1 回呼び出し後自己解放パターン）で `setTimeout` コールバックを組み立てるのみで `unsafe` 追加なし（`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/frontend-animation/src/` は本モジュール追加後も 0 件のまま確認済み）。共有レイアウト遷移（`shared_layout.rs`、イシュー #2536）も `flip.rs` の計測・再生ロジックを再利用するのみで新規の DOM/FFI 呼び出しを追加せず、`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/frontend-animation/src/` の結果は追加後も 0 件のまま。SVG path 等の残りの実装は Phase 4 の後続 issue で追加する |
| `app` / `server`（fandhe-frontend-app / fandhe-frontend-server） | 原則 `unsafe` 禁止（safe Rust で実装） | 未作成クレート。SSR/SSG/ルーティングはアプリケーション層であり、FFI 境界を持たない前提。作成時に `forbid(unsafe_code)` の要否を判断し本表へ追記する |
| `wasm-client`（fandhe-frontend-wasm-client。TASK-6.2b/#48 で作成済み） | フレームワーク自作コードは safe Rust（`crates/wasm-client/src/` に自作 `unsafe` ブロック 0 件）。`#![deny(unsafe_code)]` を `crates/wasm-client/src/lib.rs` に設定済み（`#[wasm_bindgen]` 展開コードが内部で `unsafe` を含むため `forbid` は不採用）。`unsafe` は `wasm-bindgen`/`web-sys` の FFI 依存クレート内部・自動生成グルーコードに限定して許容。`#[wasm_bindgen(inline_js = ...)]` 付きの `extern "C"` ブロックを 1 つだけ持つ（`crates/wasm-client/src/row_batch.rs` の `fw_build_rows`、イシュー #4582。下の「許容 FFI 境界（wasm-client）」節）が、自作 `unsafe` はない | `hydrate()`（`wiring` モジュール）はクロージャの寿命管理に `closure.forget()` ではなく `thread_local!` レジストリ（`crates/wasm-client/src/registry.rs`）を用いる方式を採り、`unsafe` ブロックを要しない。`docs/api/hydration-api.md` 第 4 節・判断 6 の設計どおり |
| `wasm-full`（fandhe-frontend-wasm-full。TASK-11.2b/#75 で作成済み、`OwnedRuntime` と `entry` の `mount()`/`hydrate()` が CSR を担う。旧 `Runtime` は 0.58.0 で削除） | フレームワーク自作コードは safe Rust（`crates/wasm-full/src/` に自作 `unsafe` ブロック 0 件）。`#![deny(unsafe_code)]` を `crates/wasm-full/src/lib.rs` に設定済み（`#[wasm_bindgen]` 展開コードが内部で `unsafe` を含むため `forbid` は不採用、`wasm-client` と同方針）。`unsafe` は `wasm-bindgen`/`web-sys` の FFI 依存クレート内部・自動生成グルーコードに限定して許容。**CI 強制済み（#155、REQ-11 受け入れ基準 2）**: `crates/core/tests/unsafe_boundary.rs` の `DENY_UNSAFE_FFI_MEMBERS` に登録され、`.github/workflows/ci.yml` の `forbid-unsafe` ジョブが PR・main への push のたびに (a) `#![deny(unsafe_code)]` 属性の実在、(b) `crates/wasm-full/src/` 配下の自作 `unsafe` トークン 0 件、(c) `allow(unsafe_code)` による deny 上書きが 0 件、の 3 点を機械検証する（forbid(unsafe_code) 相当の強制） | イベント委譲配線（`crates/wasm-full/src/events.rs`）は `wasm_bindgen::closure::Closure::forget`（safe API）でリスナーを保持する方式を採り、`unsafe` ブロックを要しない。`OwnedRuntime::mount`/`OwnedRuntime::hydrate`（`crates/wasm-full/src/owned_dom.rs`）・アプリ側エントリポイント参照実装（`crates/wasm-full/src/entry.rs`、`thread_local!` + `RefCell` で状態保持）も同様に自作 `unsafe` ブロックを要しない。pointer capture ベースの汎用ドラッグ配線（`crates/wasm-full/src/drag_gesture.rs`、`sidebar.rs` と同型の `thread_local! { RefCell<Vec<(Element, Rc<..>)>> }` 要素レジストリ）も自作 `unsafe` ブロック 0 件（イシュー #2535） |
| `wasm-thin`（fandhe-frontend-wasm-thin。TASK-11.3a/#79 で作成済み） | フレームワーク自作コードは safe Rust（`crates/wasm-thin/src/` に自作 `unsafe` ブロック 0 件）。`unsafe` は `wasm-bindgen` の FFI 依存クレート内部・自動生成グルーコードに限定して許容。`web-sys` には依存しない（DOM 操作・イベント配線は JS グルー側の責務であり、WASM 側は文字列 in・文字列 out の純粋計算に限定する設計、REQ-11） | 汎用層 `ThinRuntime<C: Component>`（`crates/wasm-thin/src/lib.rs`）は `wasm-bindgen`/`web-sys` 非依存の純粋 Rust。境界層 `demo` モジュールの `#[wasm_bindgen]` エクスポート（`thread_local!` + `RefCell` で状態保持）も自作 `unsafe` ブロックを要しない。`RUSTFLAGS='-F unsafe_code' cargo check --workspace`／`cargo check -p fandhe-frontend-wasm-thin --target wasm32-unknown-unknown` のいずれも自作コード側の `#![forbid(unsafe_code)]` 相当の制約下で通過することを確認済み（`#![forbid(unsafe_code)]` の明示設定自体は wasm-bindgen 生成コードとの整合を将来 CI 強制時に判断、`wasm-full` と同方針・#155 参照） |

未作成のクレートについては、作成時にこの表へ実際の `forbid` 設定・依存クレートの実態を追記すること
（本ドキュメントを「計画中」のまま放置しない）。

### 許容 FFI 境界（wasm-full、#155）

`wasm-full` のアプリロジック層（自作コード、`crates/wasm-full/src/`）に対して CI が強制する
forbid(unsafe_code) 相当の制約下で、なお解消されず許容される `unsafe` の境界は
以下の 4 点に限定される。これら以外に `crates/wasm-full/src/` 自作コードで `unsafe` が
現れることは CI（`crates/core/tests/unsafe_boundary.rs` の `DENY_UNSAFE_FFI_MEMBERS` チェック）
が拒否する。

1. **依存クレート内部の `unsafe`**: `wasm-bindgen`（0.2 系）・`web-sys`（0.3 系、
   feature: `Attr` / `Document` / `Element` / `Event` / `EventTarget` /
   `History` / `HtmlInputElement` / `Location` / `MouseEvent` /
   `NamedNodeMap` / `Window` / `console`）の各クレート自体の
   実装内部に含まれる `unsafe`。これらは `crates/wasm-full/Cargo.toml` の依存であり、
   `crates/wasm-full/src/` のソーステキストには現れないため、上記 CI 走査の対象外
   （= 解消不能な残存リスクとして第 4 節で開示する）
2. **`#[wasm_bindgen]` 属性マクロ展開の自動生成コード**: `#[wasm_bindgen]` を
   付与した関数・構造体からコンパイル時に生成される JS 境界のグルーコードは
   内部で `unsafe` を含むが、これは `crates/wasm-full/src/` のソーステキスト（マクロ
   展開前）には `unsafe` トークンとして現れないため、`#![deny(unsafe_code)]` の
   lint 対象にもならず、CI 走査（ソーステキスト走査）の対象にもならない
3. **`nav.rs` のカスタム `#[wasm_bindgen] extern "C"` ブロック（イシュー #404、
   View Transitions 連携）**: `crates/wasm-full/src/nav.rs` の `wiring` モジュールは
   `document.startViewTransition` を機能検出・呼び出しするため、`web-sys` の
   `Document::start_view_transition`（`#[cfg(web_sys_unstable_apis)]` ゲート付き、
   ワークスペース全体への `RUSTFLAGS` 汚染を招くため不採用）の代わりに独自の
   duck-typing `extern "C"` 型（`DocumentViewTransitions`）を定義し、
   `start_view_transition_prop`（getter、機能検出用）・`start_view_transition`
   （`catch` 属性付き呼び出し）の 2 メソッドを束縛する。この extern ブロックは
   上記 2 点目と同区分（`#[wasm_bindgen]` マクロ展開の自動生成コードのみが
   `unsafe` を含み、`nav.rs` のソーステキスト自体には `unsafe` トークンが
   現れない）であり、CI 走査（ソーステキスト走査）の対象にはならない
4. **`form_safe.rs` の `#[wasm_bindgen] extern "C"` ブロック（イシュー #4602）**:
   `crates/wasm-full/src/form_safe.rs` は、祖先の探索で `form` の部品の名前（`parentElement`・`getAttribute`・
   `hasAttribute`・`tagName`・`matches`・`contains`）に隠されないよう、`Node.prototype` の `parentElement` getter・`contains` と
   `Element.prototype` の `getAttribute`・`hasAttribute`・`tagName`（getter）・`matches`（`catch`）を `final` で束縛する
   （`mod proto`、`Node`・`Element` の 2 型、6 束縛。イシュー #4607 で `Element` 側の 4 つと `Node.prototype.contains` を追加）。
   上記 2 点目と同区分で、ソーステキストに `unsafe` は現れず、CI 走査の対象にもならない。
   JS ソースは持たない（`inline_js` ではなく、`wasm-client` の `inline_js` 入口は増えない）

上記 4 点はいずれも `wasm-full` の自作コード（`owned_dom`/`events`/`dom`/`entry`/
`hydration`/`nav` 各モジュール）が直接 `unsafe` ブロックを書くことを意味しない。
自作コード側の `unsafe` 使用箇所は本ドキュメント作成時点・CI 強制時点のいずれも
0 件である（第 3 節）。

### 許容 FFI 境界（wasm-client、#4582）

`wasm-client` は連続する新規行を 1 回の JS 呼び出しで作るため、`#[wasm_bindgen(inline_js = ...)]` 付きの
`extern "C"` ブロックを 1 つ持つ（`crates/wasm-client/src/row_batch.rs`、関数 `fw_build_rows`）。
これとは別に、`form` を含む雛形の走査で部品の名前に隠されないよう、`Node.prototype`・`Element.prototype` の
getter・メソッド（`firstChild`・`nextSibling`・`tagName`・`isSameNode`・`isEqualNode`・`remove`、置き場が `form` のときの
`insertBefore`・`appendChild`・`replaceChild`）を `final` で束縛する
`extern "C"` ブロックを持つ（`crates/wasm-client/src/form_safe.rs`、イシュー #4602・#4608）。JS ソースは持たず、
`inline_js` の入口は増えない。同じ契約テスト（`template_runtime_boundary.rs` の `row_batch_is_the_only_js_entry_of_the_crate`）が
束縛の行を固定する。
次の性質を満たす限りで許容する。`wasm-client` は `UNSAFE_ALLOWED_MEMBERS` に入っていて、`wasm-full` のような
CI の `unsafe` 走査は受けない。担保は `#![deny(unsafe_code)]` と、extern ブロック・JS 本体・JS の入口を固定する契約テスト
（`crates/wasm-client/tests/template_runtime_boundary.rs`、`crates/xtask/tests/inline_js_single_entry.rs`）による。

- **`unsafe` を増やさない**: extern ブロックの束縛は `#[wasm_bindgen]` マクロ展開の自動生成コードだけが
  `unsafe` を含み、`crates/wasm-client/src/` のソーステキストには `unsafe` トークンが現れない。
  自作 `unsafe` は 0 件のまま（`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/wasm-client/src/` は 0 件）
- **JS は固定機能の 1 関数**: 雛形の複製（1 行から倍々に増やす）・走査・Text ノードの `nodeValue` への書き込みだけを行い、
  HTML 文字列の解釈（`innerHTML` 等）・属性や URL の書き込み・`eval` 相当は持たない。受け取る値は
  検証済みの `BoundValue` から記録した文字列だけで、既定エスケープ（REQ-1）の迂回経路にならない
- **戻り値の受け取り（`length` と `node`）**: `fw_build_rows` は、行ごとの `[根, Text...]` を添字で並べた
  **prototype のない object**（`{ __proto__: null, length }`）を返す。Rust は `length`（`catch` 付き）と
  `node`（`indexing_getter`、`catch` なし・`Option` なしで `Node` を返す）の 2 つだけを宣言して 1 ノードずつ読む。
  - 前提: prototype がないので、JS 側の代入は必ず自分自身の値になり、読み出しは getter・`Proxy`・差し替えられた
    `Array.prototype` に割り込まれず、例外にならない。`node` に `catch` を付けないのはこの前提による
  - 理由: `catch` や `Option` を付けると、ハンドルの登録が 1 ノードごとに JS 側へ戻り、一括化の効果が消える。
    `Vec<Node>` を返す形も、1 ノードごとに表への登録を JS 側で行うため同じ
  - 範囲外: 添字は `length` 未満しか読まない。個数は `batch_instances` が「行数 × (束縛数 + 1)」と照合し、
    合わなければ 1 つも取らずに `Err` にして一覧を空へ戻す。各ノードの型は JS が行ごとに確かめてから入れる
  - 固定: 宣言は `row_batch_ffi_declaration_is_exactly_the_reviewed_one` が全行で、読み出し行は
    同ファイルが 1 か所で固定する（`crates/wasm-client/tests/template_runtime_boundary.rs`）
- **配布物に別ファイルが増える**: `inline_js` は `wasm-bindgen` の出力で `snippets/<crate>-<hash>/inline0.js`
  という別ファイルになり、glue がそれを相対 import する。配信・埋め込み・サイズ計測はこのファイルを含めて行う
  （`crates/dist-server/build.rs`、`crates/wasm-full/tests/bundle_size.rs`）
- **WASM-3（グルー JS 10 行）の対象外**: `xtask check-loc` が数えるのはアプリ側のグルー
  （`LOC_CHECK_TARGETS`）だけで、フレームワークが `inline_js` で持つ JS は数えない（オーナー判断、
  `docs/design/csr-row-batch.md`）

## 3. unsafe 使用箇所一覧（インベントリ）

**現時点（2026-12-20 時点）: 製品コード（各クレートの `src/`）の自作 `unsafe` 使用箇所は 0 件。テストを含むワークスペース内の自作 `unsafe` も 0 件。**

`core` / `interactive` / `animation` / `wireframe-ui` に `#![forbid(unsafe_code)]` が設定されているため、これらのクレート内での `unsafe` 使用は
コンパイルエラーとして機械的に禁止されています。`app` / `server` は本ドキュメント更新時点で
未作成のため、インベントリは空です。`wasm-full`（fandhe-frontend-wasm-full）は TASK-11.2b（#75）で作成済みですが、
`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/wasm-full/src/` の結果は 0 件であり、自作コード側の `unsafe`
ブロックはありません（`wasm-bindgen`/`web-sys` の FFI 依存クレート内部・自動生成コードのみが対象、第 4 節参照）。
`frontend-animation`（fandhe-frontend-animation）はイシュー #2417 で crate 雛形を追加し、
イシュー #2403/#2517 で rAF Driver・DOM Target を、イシュー #2398 で `animate`
モジュール（`element.animate()` WAAPI 薄いラッパ。安定版 wasm-bindgen のみで完結する
duck-typing extern バインディング、`wasm-full/src/nav.rs`「判断10」と同方針）を
実装済みですが、
`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/frontend-animation/src/` の結果も 0 件です。
`wasm-thin`（fandhe-frontend-wasm-thin）は TASK-11.3a（#79）で作成済みですが、
`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/wasm-thin/src/` の結果も同様に 0 件です
（`wasm-bindgen` の FFI 依存クレート内部・自動生成コードのみが対象。`web-sys` には依存しない）。
`wasm-client`（fandhe-frontend-wasm-client）は TASK-6.2b（#48）で作成済みですが、
`grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/wasm-client/src/` の結果も同様に 0 件です
（`wasm-bindgen`/`web-sys` の FFI 依存クレート内部・自動生成コードのみが対象。`crates/core/tests/unsafe_boundary.rs`
の `UNSAFE_ALLOWED_MEMBERS` に `wasm-client` が既に登録済みで、CI の `forbid-unsafe` ジョブは
本クレート追加後も `RUSTFLAGS='-F unsafe_code' cargo check --workspace` の通過を維持している）。

適用範囲（ワークスペース）の外にある `bench/csr/fandhe`（`publish = false` の独立ワークスペース）は、
feature `alloc-counter`（既定 off）有効時に限り `src/alloc_counter.rs` に `unsafe impl GlobalAlloc` を持つ
（`System` へそのまま委譲して回数を数えるだけ、各 `unsafe` に `// SAFETY:` 付き、`bench/PROTOCOL.md` §9）。
同様に `bench/node-borrow`（`publish = false` の独立ワークスペース）も、feature `alloc-counter`（既定 off）の bin `src/bin/allocs.rs` に限り
`unsafe impl GlobalAlloc` を持つ（`System` へ委譲して回数を数えるだけ、各 `unsafe` に `// SAFETY:` 付き。lib と時間計測の bin は `forbid(unsafe_code)`）。
製品クレート・既定ビルド・CI の走査範囲（`crates/`）のいずれにも含まれず、上記の 0 件の記述とは矛盾しない。

### 一覧テーブル雛形

クレートが増え `unsafe` ブロックが導入された際は、以下の形式で追記します。

| クレート | ファイル:行 | SAFETY 根拠概要 | 監査日 | 監査者 |
|---------|------------|-----------------|--------|--------|
| （例）wasm-client | `crates/wasm-client/src/dom.rs:42` | `// SAFETY:` コメントの要約を記載 | YYYY-MM-DD | reviewer/security-auditor |

### 機械確認手順

以下のコマンドで、コード実態と本ドキュメントの記載が乖離していないか確認できます。

```bash
# 実際の unsafe コードブロック（unsafe fn / unsafe impl / unsafe trait / unsafe { ... }）の網羅的検索
# （core・interactive 等、既存クレートを対象。素朴な `grep -rn "unsafe" crates/core/src/` では
# `#![forbid(unsafe_code)]` 属性行やドキュメンテーションコメント中の "unsafe" という語まで
# ヒットしてしまい、本節の「0 件」という記述と字義通りには一致しないため、
# 実コードとしての unsafe 使用箇所に絞り込んだパターンを使用する）
grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/core/src/

# forbid(unsafe_code) 属性の存在確認
grep -n "forbid(unsafe_code)" crates/core/src/lib.rs

# wasm-full（deny 域、#155）: 自作コード側の unsafe コードブロックの網羅的検索
# （0 件であること。ヒットした場合は第 2 節「許容 FFI 境界」に該当しない持ち込み）
grep -rnE '\bunsafe\s*(fn|impl|trait|\{)' crates/wasm-full/src/

# wasm-full: deny(unsafe_code) 属性の存在確認・allow による上書きが無いことの確認
grep -n "deny(unsafe_code)" crates/wasm-full/src/lib.rs
grep -rn "allow(unsafe_code)" crates/wasm-full/src/ || echo "allow(unsafe_code) による上書きなし"
```

TASK-2.1（`forbid` の CI 強制）により、`.github/workflows/ci.yml` の `forbid-unsafe` ジョブが
PR・main への push のたびに上記と同等の検証を自動実行します（`cargo test -p fandhe-frontend-core --test
unsafe_boundary` の実行に加え、`RUSTFLAGS='-F unsafe_code' cargo check --workspace` による
ビルド時 lint 強制、`cargo test --workspace` による XSS 回帰テストの実行を含みます）。
`cargo test -p fandhe-frontend-core --test unsafe_boundary` には TASK-2.1 時点の safe 域チェックに加え、
#155 で追加した `wasm-full`（deny 域）向けの `ffi_deny_crates_*` テストも含まれ、上記
wasm-full 用コマンドと同等の検証を PR・main への push のたびに自動実行します。
本ドキュメントの手動一覧は、CI による機械検証を補完するものであり、置き換えるものではありません。

## 4. FFI 依存クレートの残存リスク

将来導入予定の `wasm-bindgen` / `js-sys` / `web-sys` などの FFI 依存クレートは、内部実装に `unsafe` を含みます。
これらのクレート自体、および `build.rs`・手続きマクロに由来する任意コード実行リスクは、
本フレームワークの実装方針（コアを safe Rust に収める・`forbid(unsafe_code)` を設定する）だけでは解消されません。

`docs/spec/archive/04-requirements.pre-behavior.md` の制約に従い、本ドキュメントは「Rust だから完全にメモリ安全である」という
一般化した安全性主張を行いません。メモリ安全性の保証範囲は `core` / `interactive`（`forbid(unsafe_code)` を
設定したクレート）に限定され、WASM バインディング層・FFI 依存クレートは残存リスクとして利用者に開示されるべき
対象です。

依存クレートの追加時は `.claude/rules/coding-rust.md` および `.claude/rules/security.md` に従い、
`cargo metadata` による影響確認・依存グラフ上限（60 件以内・深さ 6 以内）の遵守・ユーザー承認を必須とします。

## 5. 更新・運用ルール

`unsafe` を新規に書く必要が生じた場合は、以下のフローに従います。

1. **境界の限定**: `unsafe` は WASM バインディング層・FFI 境界に該当するクレート（`wasm-client` / `wasm-full` /
   `frontend-animation` 等）に限定する。`core` / `interactive` / `animation` / `wireframe-ui` への追加は `#![forbid(unsafe_code)]` によりビルド自体が失敗するため、
   構造的に不可能である。
2. **SAFETY コメント必須**: `.claude/rules/code-comment-style.md` に従い、`unsafe` ブロックには安全性の根拠を
   `// SAFETY:` コメントとして必ず記載する。
3. **本ドキュメントへの追記**: 第 3 節の一覧テーブルに、ファイル・行・SAFETY 根拠概要・監査日・監査者を追記する。
4. **レビュー必須**: security-auditor によるレビューを経ること（`.claude/rules/security.md` の PR 前必須チェック）。
5. **CI 強制との関係**: TASK-2.1 で導入した `.github/workflows/ci.yml` の `forbid-unsafe` ジョブが、
   `core` / `interactive`（forbid 域）への `unsafe` 混入を PR・main への push のたびに自動的に検出する。
   #155 でこれを拡張し、`wasm-full`（deny 域）のアプリロジック層（自作コード）への `unsafe` 追加・
   `allow(unsafe_code)` による deny 上書き・`deny` 属性の削除も同じジョブが自動検出する
   （`crates/core/tests/unsafe_boundary.rs` の `DENY_UNSAFE_FFI_MEMBERS`）。
   本ドキュメントの一覧は、CI が対象としない `wasm-client` / `wasm-thin`（`UNSAFE_ALLOWED_MEMBERS`、
   スコープ外・#155 参照）等の許容領域における人手の追跡台帳として機能する。
