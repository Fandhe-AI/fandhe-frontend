# 旧 CSR 経路の内部ロジック削除記録（#4517）

新 CSR ランタイム（`OwnedRuntime`）へ移った後も残っていた旧経路のロジックを洗い出し、読み手の無いものを削除した記録。対象は「旧 `Runtime`・旧 keyed 照合・`BindingTable` だけが読み手だったもの」と「`OwnedRuntime` が呼ばない公開関数」。

## 1. 削除したもの

| 対象 | 使われていたか | 処置 |
|---|---|---|
| core `keyed::{diff_keys, diff_keyed_items, KeyedOp}`・`keyed/template.rs`、`fx_hash::FxStrSet`・`get_mut`・`get_or_insert_with`・テスト用 `build_counter` | 呼び出し無し | 削除（`keyed_list`・上限定数・`KeyedListError` は残す） |
| wasm-full `stagger_index::sync_stagger_index`（`data-key` 走査版） | 呼び出し無し | 削除（`sync_stagger_index_rows` を残す） |
| wasm-full `list_presence::{capture_before, play_exit_after, strip_selector, STRIPPED_ATTRS}` | 呼び出し無し | 削除（`PRESENCE_AUTO_ATTR` だけ残す） |
| wasm-full `shared_layout::{capture_before, play_after, play_after_excluding}`・`collect` | 呼び出し無し | 削除（`*_in` 版と `stop_within` は使用中） |
| wasm-full `render_component_html`・`dispatch_and_render_headless` | テストだけ | 削除。テストはローカル関数 `render(&view())` へ移した |
| frontend-animation `presence::snapshot_rows` | テストだけ | 削除。テストは `snapshot_keyed_rows` を使うローカル関数へ移した |
| xtask `bench-binding-update`・`bench-state-update` と付随テスト | どのワークフローにも未接続 | 削除。xtask の interactive・headless-ui 依存も外した |

## 2. 保持したもの（読み手が残る）

| 対象 | 理由 |
|---|---|
| wasm-client `BindingTable`・`BindingSource`・`BindingSpec` | wasm-full `headless_select`（値テキスト同期）と `pin_input` の `mount` 境界（`BindingSource` 境界）が使う。置き換えには両部品の公開 API 変更が要る |
| interactive `DirtyTracked`・`AppState.dirty` | headless-ui の `state.rs`・`signature_pad.rs`・`sidebar.rs` と wasm-full の `headless_timer` テストが使う。`BindingTable` の削除と同時に外す |
| core `bind.rs`・`keyed_list`・`BIND_*_ATTR`・`KEY_ATTR` | interactive `AppState::view`、headless-ui、pre-styled-ui、wasm-full `message_scroller`（`data-bind-list` で会話リストを特定）、templates が使う |
| `render_for_hydration` | examples・pre-styled-ui の doc が参照 |
| 履歴の記録・固定 BASE 用の bench スパイク | 現行コードに依存しない再現手順 |

## 3. 後続（別 PR）で消す候補

1. `headless_select` と `pin_input` を `BindingSource` なしにしてから、wasm-client の `binding_dom.rs`・`binding.rs`（`BoundValue` は別モジュールへ移す）を削除する。
2. `DirtyTracked`・`AppState.dirty`・headless-ui の `dirty` field を削除する。
3. `bind.rs`・`keyed_list` の束縛マーカーを外し、`message_scroller` の会話リスト特定を明示の opt-in 属性へ置き換える。
4. 構造フォールバック前提の防御ロジック（`sidebar.rs` の再付与、`command.rs`・`splitter.rs` ほかの detach 後の再解決）を一件ずつ判定する。
5. `.github/workflows/ci.yml` のコメント中の旧 API 名（`layout_flip::capture_before` ほか）。CI 構成は本 PR で変えていない。
6. `wasm-full/Cargo.toml` 内の旧経路を現行として書いたコメント。

## 4. XSS 回帰テストの対応

| 旧テスト | 処置 |
|---|---|
| `wasm-full/tests/dom_update.rs` の XSS 2 件 | 同ファイルに残し、ローカルの `render(&view())` を通す。`runtime_headless.rs` の XSS 1 件は同ファイルへ移した |
| `wasm-full/tests/xss_escape_wasm.rs` | `render_component_html` をローカル関数にして全件維持 |
| core `xss_escape.rs`・`writer_equivalence.rs` | 変更なし（`keyed_list`・`bind_*` を残したため） |

`docs/spec/` で要る変更: なし（旧 API の記述は確認していない）。
