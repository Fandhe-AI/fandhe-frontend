# wasm-full: OwnedRuntime の headless 配線を feature `headless-wiring` でゲートする（イシュー #4519）

`OwnedRuntime::wire` が feature に関わらず登録していた headless クリック配線を、feature `headless-wiring`（既定 on）でゲートする。readonly RadioGroup の click guard はゲートせず、常時配線のまま残す。親は #4516、計測の根拠は `docs/reports/bench-wasm-size-growth-4484.md` §5（約 +6 KB）。

## 1. 判断

| 項目 | 判断 |
|---|---|
| ゲートの単位 | 1 feature `headless-wiring`。`headless::wire_headless_component`（content_height・tabs_indicator の同期、`position` の再配置を含む）をゲートする |
| ゲートしない配線 | `events::wire_events` と `keynav::wire_readonly_click_guard`。guard は §3 のとおり常時配線のまま |
| ゲートする対象 | `owned_dom.rs` の `wire()` にある `wire_headless_component` の呼び出し文だけ。両関数・`content_height`・`tabs_indicator` の定義とモジュールは cfg を付けない（直接利用の公開 API で、examples・`headless_select`・テストが直接呼ぶ） |
| scope feature との関係 | scope feature 15 件（`listbox` を除く）と配線群別 feature `sidebar`・`signature-pad`・`pin-input` の計 18 件が `["headless-wiring"]` を含意する。`listbox`（keynav 専用）と `position` は含意しない |
| 配布構成 | `WASM_DIST_FEATURES` へ `headless-wiring` を明示する（8 件）。解決後の feature 集合は変わらず、配布 wasm は同一 |
| 互換用の別名・旧名 | 作らない |

単位を分けない理由は、同期処理が `wire_headless_component` の dispatch 後の処理として順序（on_update → content_height → tabs_indicator → reposition）が固定されていること、feature を足すごとに CI・ガイド・dist の登録が要ることである。`keynav.rs` には `feature = "headless-wiring"` を書かない（`wasm_dist_features_contract` が dist の feature を `keynav.rs` から締め出す）。

## 2. 破壊的変更

`headless-wiring` を含意する 18 件を 1 つも選ばない `default-features = false` 構成（`wasm-bindgen-exports` だけ、bench など）では、クリック dispatch・content_height・tabs_indicator の同期・`position` の自動再配置が配線されなくなる。必要なら `headless-wiring` を明示する。scope feature を選ぶ利用者、既定構成、配布構成の挙動は変わらない。wasm-full は 0.58.4 から 0.59.0。

## 3. readonly click guard を常時配線に残す理由

`wasm-full-feature-gating-evaluation.md` §9・§11 条件 4 は、readonly RadioGroup の click 保護を、どの feature 構成でも失われない常時配線として確保している。guard を `headless-wiring` でゲートすると、縮小構成で SSR が出力した readonly item の checked がクリックで変わり、既存の防御が後退する。このため guard は feature に関わらず登録する。

- 縮小構成でも、readonly item への click はネイティブ `<input type="radio">` の checked 確定と `wire_events` の `data-action` dispatch の両方が抑止される
- `wire_headless_component` が無い構成では headless の select はもともと配線されないが、guard はそれと独立に働く
- 契約は `feature_gating_contract` の `owned_runtime_wire_calls_are_cfg_gated`（guard の呼び出しが `wire_events` の直後で cfg なし）と、`owned_dom_browser` の `readonly_radio_click_is_prevented_in_every_feature_configuration`（cfg なしの実ブラウザテスト）が固定する

## 4. 評価文書との関係

`wasm-full-feature-gating-evaluation.md` §11 条件 4（readonly 防御を常時配線で守る）は変わらない。本変更で feature に依存するようになったのは headless クリック配線とその付随処理だけである。

## 5. 検証

- `feature_gating_contract` が、`wire_headless_component` の呼び出しの直前行が `#[cfg(feature = "headless-wiring")]` であること、guard の呼び出しが cfg なしであること、`[features]`・`default` への登録、scope feature が `["headless-wiring"]` を含意することを固定する
- CI の `wasm-full-feature-matrix-wiring` に `wasm-bindgen-exports,headless-wiring` の 1 行を足した
- XSS 回帰テスト（`owned_dom_xss_browser`・`xss_escape_wasm`・`owned_dom_headless_browser` の `xss_payload_stays_literal_in_attribute_and_text_bindings`）には cfg を足さず、どちらの構成でも動く。同ファイルは配線依存の確認だけを `headless-wiring` でゲートする
- 削減量は `docs/reports/perf-baseline-2026-12-headless-wiring-gate.md`
