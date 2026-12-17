# wasm-full: OwnedRuntime の headless 配線を feature `headless-wiring` でゲートする（イシュー #4519）

`OwnedRuntime::wire` が feature に関わらず登録していた headless クリック配線と readonly click guard を、feature `headless-wiring`（既定 on）でゲートする。親は #4516、計測の根拠は `docs/reports/bench-wasm-size-growth-4484.md` §5（約 +6 KB）。

## 1. 判断

| 項目 | 判断 |
|---|---|
| ゲートの単位 | 1 feature `headless-wiring`。`headless::wire_headless_component`（content_height・tabs_indicator の同期、`position` の再配置を含む）と `keynav::wire_readonly_click_guard` を一括でゲートする |
| ゲートする対象 | `owned_dom.rs` の `wire()` にある 2 つの呼び出し文だけ。両関数・`content_height`・`tabs_indicator` の定義とモジュールは cfg を付けない（直接利用の公開 API で、examples・`headless_select`・テストが直接呼ぶ） |
| scope feature との関係 | MAPPING_TABLE の 18 scope feature は `["headless-wiring"]` を含意する。`listbox`（keynav 専用）と `position` は含意しない |
| 配布構成 | `WASM_DIST_FEATURES` へ `headless-wiring` を明示する（8 件）。解決後の feature 集合は変わらず、配布 wasm は同一 |
| 互換用の別名・旧名 | 作らない |

単位を分けない理由は、同期処理が `wire_headless_component` の dispatch 後の処理として順序（on_update → content_height → tabs_indicator → reposition）が固定されていること、guard が click 配線より先に止める組の防御であること、feature を足すごとに CI・ガイド・dist の登録が要ることである。`keynav.rs` には `feature = "headless-wiring"` を書かない（`wasm_dist_features_contract` が dist の feature を `keynav.rs` から締め出す）。

## 2. 破壊的変更

`headless-wiring` を含意する 18 件（scope feature 15 件と `sidebar`・`signature-pad`・`pin-input`）を 1 つも選ばない `default-features = false` 構成（`wasm-bindgen-exports` だけ、bench など）では、クリック dispatch・content_height・tabs_indicator の同期・readonly guard・`position` の自動再配置が配線されなくなる。必要なら `headless-wiring` を明示する。scope feature を選ぶ利用者、既定構成、配布構成の挙動は変わらない。wasm-full は 0.58.4 から 0.59.0。

## 3. guard を外した構成で起きること

`headless-wiring` が無効で SSR が readonly RadioGroup を出力した場合は次のようになる。

- item への click でネイティブ `<input type="radio">` の checked が変わり、`data-readonly` の表示と実際の操作可否が食い違う
- 利用者が item に付けた `data-action` は `events::wire_events` が dispatch する。headless の select は配線されないので dispatch されない
- UI の整合性の問題であり信頼境界ではない。検証はサーバー側が担う点は変わらない

`radio-group` を含む任意の scope feature を有効にすれば `headless-wiring` も有効になり、保護は保たれる。

## 4. 評価文書への差分

`wasm-full-feature-gating-evaluation.md` §9・§11 条件 4 は、readonly 防御を消さないために保護を「常時有効な配線」へ分離した。本変更で条件は「`headless-wiring` が有効な構成では保護される」に変わる。`keynav` を off にしても保護が失われない点（`wire_keynav` からの分離）は維持する。既定・配布・scope feature 利用者では防御水準は後退しない。

## 5. 検証

- `feature_gating_contract`（11 件）が、2 つの呼び出しの直前行が `#[cfg(feature = "headless-wiring")]` であること、`[features]`・`default` への登録、scope feature が `["headless-wiring"]` を含意することを固定する
- CI の `wasm-full-feature-matrix-wiring` に `wasm-bindgen-exports,headless-wiring` の 1 行を足した
- XSS 回帰テスト（`owned_dom_xss_browser`・`xss_escape_wasm`）には cfg を足さず、どちらの構成でも動く
- 削減量は `docs/reports/perf-baseline-2026-12-headless-wiring-gate.md`
