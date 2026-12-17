# 旧 CSR 経路の内部ロジック削除記録（#4517）

新 CSR ランタイム（`OwnedRuntime`）へ移った後も残っていた旧経路のロジックを洗い出し、読み手の無いものを削除した記録。対象は「旧 `Runtime`・旧 keyed 照合・`BindingTable` だけが読み手だったもの」と「`OwnedRuntime` が呼ばない公開 API」。読み手が残っていたものは、新ランタイムの処理へ置き換えてから削除した。

## 1. 削除したもの

| 対象 | 使われていたか | 処置 |
|---|---|---|
| core `keyed::{diff_keys, diff_keyed_items, KeyedOp}`・`keyed/template.rs` | 呼び出し無し | 削除 |
| core `keyed::{keyed_list, write_keyed_list, KeyedItem, BIND_LIST_ATTR, KEY_ATTR}`、`fx_hash`、`HtmlWriter` の `element_ext`・`mark`・`rollback` | 下の置き換え後は呼び出し無し | 削除。上限（`MAX_KEYED_LIST_ITEMS`・`MAX_KEYED_LIST_KEY_BYTES`）と `KeyedListError` は `TemplateList` が使うので残す |
| core `bind.rs`（`bind_text`・`bind_attr`・`bind_class`・`BIND_*_ATTR`） | interactive・headless-ui・テンプレートのマーカー出力だけ | マーカーを外して削除 |
| wasm-client `binding.rs`・`binding_dom.rs`（`BindingTable`・`BindingSource`・`BindingSpec`） | wasm-full `headless_select`・`pin_input` | 置き換え後に削除。値の型 `BoundValue` は `bound_value.rs` へ移して残す |
| interactive `DirtyTracked`・`AppState.dirty`・`mark_dirty` | headless-ui の状態型・wasm-full のテスト | 削除。反映は `Refresher::apply` の前回値比較が決める |
| headless-ui の `dirty` field・`select::VALUE_TEXT_FIELD`・`signature_pad` の keyed 出力 | wasm-full `headless_select` | 削除 |
| wasm-full `wire_pin_input_component` | 呼び出し無し（`OwnedRuntime` は `wire_pin_input_events` を使う） | 削除 |
| pre-styled-ui `toast_motion::stack_group_keyed` | docs だけ | `stack_group`（`Node` を返す）へ置き換え |
| wasm-full `stagger_index::sync_stagger_index`（`data-key` 走査版） | 呼び出し無し | 削除（`sync_stagger_index_rows` を残す） |
| wasm-full `list_presence::{capture_before, play_exit_after, strip_selector, STRIPPED_ATTRS}` | 呼び出し無し | 削除（`PRESENCE_AUTO_ATTR` だけ残す） |
| wasm-full `shared_layout::{capture_before, play_after, play_after_excluding}`・`collect` | 呼び出し無し | 削除（`*_in` 版と `stop_within` は使用中） |
| wasm-full `render_component_html`・`dispatch_and_render_headless` | テストだけ | 削除。テストはローカル関数 `render(&view())` へ移した |
| frontend-animation `presence::snapshot_rows` | テストだけ | 削除。テストは `snapshot_keyed_rows` を使うローカル関数へ移した |
| xtask `bench-binding-update`・`bench-state-update` と付随テスト | どのワークフローにも未接続 | 削除 |

## 2. 置き換えたもの

| 旧経路の前提 | 置き換え先 |
|---|---|
| `headless_select` が `BindingTable` で `value-text` を書く | `value-text` パーツへ `set_text_content` で直接書く（`crates/wasm-full/src/headless_select.rs`） |
| `pin_input` の読み戻しが `BindingSource` の予約 field | `OwnedView::read_back` |
| `message_scroller` が会話リストを `data-bind-list` で見分ける（新ランタイムはこの印を出さない） | 明示の opt-in 属性 `message_scroller::LIST_ATTR`（`data-message-list`）。`crates/wasm-full/src/message_scroller.rs` |
| `templates/app` のカウンターデモ（`bind_text`・`keyed_list`） | デモを削除し、`template!` のサンプルだけ残す |

## 3. 保持したもの（旧経路ではない）

| 対象 | 理由 |
|---|---|
| detach 後の再解決・フォーカス復元（`angle_slider.rs:150`・`:311`・`:646`、`command.rs:774`・`:1067`・`:2138`、`sidebar.rs:378`・`:717`、`splitter.rs` の resize-trigger 再解決） | `OwnedRuntime` でも要素は差し替わる。`Region::List` の行の削除・再挿入と、`on_action` で DOM を置き換えるアプリがある（`keyed_list_drag_gesture_resync_browser.rs` は `OwnedRuntime` の一覧で行を差し替え、`command_browser.rs`・`sidebar_browser.rs` はアプリによる置き換えを模して detach を起こす）。コードは残し、コメントの「構造フォールバック」を実際に起きることへ書き直した |
| wasm-client `hydrate`・`mount_csr`・`build_dom_node` | REQ-6 デモと `OwnedRuntime` が使う |
| `render_for_hydration` | examples・pre-styled-ui の doc が参照 |
| 履歴の記録・固定 BASE 用の bench スパイク | 現行コードに依存しない再現手順 |
| `bench/node-borrow` の `data-bind-list`・`data-key` | 計測時点の出力を再現するため、値を bench 内の定数へ写した（core には無い） |

## 4. XSS 回帰テストの対応

| 旧テスト | 処置 |
|---|---|
| `wasm-full/tests/dom_update.rs` の XSS 2 件 | 同ファイルに残し、ローカルの `render(&view())` を通す。`runtime_headless.rs` の XSS 1 件は同ファイルへ移した |
| `wasm-full/tests/xss_escape_wasm.rs` | `render_component_html` をローカル関数にして全件維持 |
| core `xss_escape.rs` の `bind_points`（束縛値・属性・field 名のエスケープ） | 束縛の入口は `template!` に移った。同じ性質は `core/tests/template_ssr_xss.rs` の `text_binding_never_emits_markup`・`attribute_binding_cannot_break_out_of_quotes` が確かめる。`existing_node_construction_output_is_unaffected` は残した |
| core `xss_escape.rs` の `keyed_list_xss`（キー・行テキスト・親属性） | 行は `template!` の子一覧になった。`template_ssr_xss.rs` の `nested_child_rows_are_escaped_and_urls_checked` と `static_parts_are_escaped_like_html` が確かめる。キーは DOM に出なくなったので、キーのエスケープは対象が無い |
| core `writer_equivalence.rs` | `element` と `element_ext` の等価性だけを見ていた。`element_ext` の削除で対象が無い |
| wasm-client `binding_browser.rs` | テキストの非解釈は `template_runtime_xss_browser.rs` の `text_binding_payloads_never_become_elements`、危険 URL・`srcset` は `dangerous_urls_are_rejected_by_checked_without_dom_change` と `xss_escape_template_list_insert_update_reorder_keeps_payload_inert`、`on*` 属性は `event_handler_attrs_are_never_present`（`on*` の束縛は `template!` がコンパイル時に拒否）。改ざんしたマーカーの検証は、マーカー自体が無くなったので対象が無い |
| wasm-client `binding_logic.rs` | `BindingTable` の走査ロジックだけを見ていた。削除で対象が無い |

## 5. wasm のサイズ

base は `git merge-base HEAD main`（`f08d6ed32`）を `git archive` で展開した木、head はこのブランチ。同じスクリプトで別の `--target-dir` にビルドした。

- 手順: `cargo build -p fandhe-frontend-wasm-full --target wasm32-unknown-unknown --release`（dist は `WASM_DIST_FEATURES` と同じ `--no-default-features --features wasm-bindgen-exports,collapsible,dialog,popover,tooltip,position,action-keydown`）→ `wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section` → `gzip -9`。参考として `wasm-opt -Os --strip-producers` 後の値も測った
- 道具: rustc 1.100.1、wasm-bindgen 0.2.128、wasm-opt version 129、twiggy 0.8.0（macOS、2026-12-17）

| 構成 | base raw | head raw | base gzip | head gzip | 差（gzip） |
|---|---|---|---|---|---|
| dist（配布物と同じ。wasm-opt なし） | 275,521 | 275,410 | 110,297 | 110,275 | -22 |
| 既定 feature（wasm-opt なし） | 834,703 | 834,687 | 302,803 | 302,658 | -145 |
| dist（wasm-opt -Os） | 248,976 | 248,410 | 112,353 | 112,184 | -169 |
| 既定 feature（wasm-opt -Os） | 757,167 | 756,330 | 313,764 | 312,950 | -814 |

差が小さいのは、削除した旧経路の大半が base の時点で既に配布 wasm から除かれていたため（読み手が無く、リンク時に落ちていた）。

### 旧経路由来の関数の確認

name section を残して `wasm-bindgen --keep-debug` で出した wasm を `twiggy top -n 100000` で一覧し、`binding`・`keyed_list`・`fx_hash`・`dirty`・`bind_text`・`write_keyed` を検索した。

- base（既定 feature）: `interactive::AppState::mark_dirty` が残っていた
- head: 旧経路の関数は 0 件。当たるのは新ランタイムの `core::template::Binding`・`wasm_client::template_dom` と、別物の `frontend_animation::scroll_driver::ScrollDriver::mark_dirty` だけ
- `keyed_list`・`fx_hash`・`BindingTable`・`binding_dom` は base・head とも 0 件

`docs/spec/` で要る変更: 確認していない。
