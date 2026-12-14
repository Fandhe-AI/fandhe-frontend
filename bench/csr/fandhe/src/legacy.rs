//! 旧 API（`apply_keyed_list` 経路）の bench アプリ。出荷が続く keyed 経路の比較用で、旧経路を製品から外すときに撤去する。

use super::{build_label, u32_string};
use fandhe_frontend_core::{keyed::keyed_list, td, text, tr, Node};
use fandhe_frontend_wasm_client::{
    apply_keyed_list, apply_keyed_list_with_previous, KeyedDomState, KeyedListApplyResult,
};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::JsValue;

/// ベンチ対象の tbody 要素の DOM id（`index.html` と対応、build.sh は
/// この値を書き換えない前提の固定契約）。
const TBODY_ID: &str = "bench-body";

/// ベンチ状態: 現在の論理行データと、直前に DOM へ反映済みの keyed list
/// ノード（[`apply_keyed_list_with_previous`] の内容比較差分の基準）。
///
/// WASM はシングルスレッド実行のため `thread_local!` + `RefCell` で保持する
/// （`crates/wasm-full/src/entry.rs` の `RUNTIME` と同じ設計方針）。
pub(crate) struct BenchState {
    /// (id, label) の順序付きリスト。`id` の文字列表現を keyed list の
    /// キーとして使う（`bench/PROTOCOL.md` §2.2「キー付きリスト描画を持つ
    /// フレームワークは id をキーに使う」）。
    pub(crate) rows: Vec<(u32, String)>,
    /// 直前に DOM へ反映済みの tbody ノード（[`Runtime::keyed_list_cache`]
    /// 相当、単一 field 分）。`None` は「まだ 1 度も適用していない」
    /// （初期状態の空 tbody と一致する）ことを表す。
    pub(crate) previous: Option<Node>,
    /// 適用間で持ち越す children ハンドルキャッシュ（`Achieved` のときだけ温まる）。
    pub(crate) dom_state: KeyedDomState,
}

thread_local! {
    pub(crate) static STATE: std::cell::RefCell<BenchState> = const {
        std::cell::RefCell::new(BenchState {
            rows: Vec::new(),
            previous: None,
            dom_state: KeyedDomState::new(),
        })
    };
}

/// `rows` から tbody 全体の keyed list ノードを構築する。
///
/// 各行は `tr` = `td(id)` + `td(label)`。`label` は必ず [`text`]（既定
/// エスケープ経由のテキストノード）で包み、HTML 文字列の直接組み立ては
/// 行わない（`.claude/rules/coding-rust.md`）。
///
/// `rows` のキー（`id` の文字列表現）が空文字列・重複することはなく
/// （`id` は `u32` の一意な連番）、各アイテムは必ず `Node::Element`
/// （[`tr`]）であるため、[`keyed_list`] は本関数の呼び出し文脈では常に
/// `Ok` を返す想定である。キー生成ロジックを変更する場合はこの前提を保つ
/// こと。
///
/// # Errors
///
/// 上記不変条件が破れた場合（`keyed_list` の `KeyedListError`）、固定英語文言の
/// `Err` を返す。かつては `.expect` で表明していたが、`Result` を
/// `expect`/`unwrap` すると `KeyedListError: Debug`（derive）の整形機構
/// （`escape_debug_ext`・`Formatter::pad` 等）が wasm へリンクされ payload
/// を押し上げる（イシュー #1388 実測で約 6KB）ため、`?` 伝播へ置換した。
pub(crate) fn build_tbody_node(rows: &[(u32, String)]) -> Result<Node, JsValue> {
    let items: Vec<(String, Node)> = rows
        .iter()
        .map(|(id, label)| {
            let key = u32_string(*id);
            let row = tr(
                vec![],
                vec![
                    td(vec![], vec![text(u32_string(*id))]),
                    td(vec![], vec![text(label.clone())]),
                ],
            );
            (key, row)
        })
        .collect();
    // id 属性はノード木側にも持たせる: apply_keyed_list はリスト要素を
    // ノード木由来の新要素で置換するため、ここに id が無いと初回適用後に
    // `#bench-body` の解決が失敗する（実挙動で確認済み）。
    keyed_list("tbody", vec![("id", TBODY_ID)], "rows", items)
        .map_err(|_| JsValue::from_str("bench: keyed_list invariant violated"))
}

#[wasm_bindgen]
extern "C" {
    /// グローバルの `document`。`web_sys::window()` を経由しないため、型判定とグローバル探索の
    /// glue import が増えない。未定義なら `None`。
    #[wasm_bindgen(thread_local_v2, js_name = document)]
    static DOCUMENT: Option<web_sys::Document>;
}

/// `document` を返す。未定義は環境エラーとして `Err`（fail-closed）。
pub(crate) fn document() -> Result<web_sys::Document, JsValue> {
    DOCUMENT
        .with(Clone::clone)
        .ok_or_else(|| JsValue::from_str("document is unavailable"))
}

/// `TBODY_ID` の要素を解決する。要素不在は環境エラーとして `Err` を返す
/// （panic しない、`.claude/rules/coding-rust.md`）。
pub(crate) fn tbody_element() -> Result<web_sys::Element, JsValue> {
    document()?
        .get_element_by_id(TBODY_ID)
        .ok_or_else(|| JsValue::from_str("#bench-body element not found"))
}

/// `new_node` を tbody へ適用し、`STATE.previous` を達成済み状態へ更新する。
///
/// [`Runtime::commit_keyed_list_result`]（`crates/wasm-full/src/lib.rs`）と
/// 同じ契約: `Achieved` のみをキャッシュへ確定させ、`ResyncRequired` は
/// キャッシュを破棄して次回 [`apply_keyed_list`]（cache-miss フォール
/// バック、ライブ DOM 読み出し基準で自己修復する）へ委ねる。未達成状態を
/// キャッシュしないことで、diff 基準がライブ DOM の実際の内容と乖離した
/// まま固定化されるのを防ぐ。
///
/// 前回木・新木とも複製せず所有で渡し、`Achieved` のときだけ書き戻す
/// （Runtime も同じく所有で渡す）。
fn apply_and_commit(new_node: Node) -> Result<(), JsValue> {
    let element = tbody_element()?;
    let document = document()?;

    STATE.with(|cell| {
        // 借用ガードを文末で捨てるため独立した let にする。
        let previous = cell.borrow_mut().previous.take();
        let mut dom_state = std::mem::take(&mut cell.borrow_mut().dom_state);
        let result = match previous {
            Some(previous_node) => apply_keyed_list_with_previous(
                &document,
                &element,
                previous_node,
                new_node,
                &mut dom_state,
            ),
            None => apply_keyed_list(&document, &element, new_node, &mut dom_state),
        };
        // `Achieved` 以外では空のまま戻る。
        cell.borrow_mut().dom_state = dom_state;
        if let KeyedListApplyResult::Achieved { node, .. } = result {
            cell.borrow_mut().previous = Some(node);
        }
    });
    Ok(())
}

/// create: 1,000 行を新規生成して描画する（`bench/PROTOCOL.md` §2.2）。
///
/// harness 側は「create は毎回 clear 後」に呼ぶ運用（同ファイル §2.2）だが、
/// 本関数自体は現在の `rows` を無条件で 1,000 行へ置き換える（既存行が
/// 残っていても安全に上書きする、防御的実装）。
///
/// # Errors
///
/// `#bench-body` 要素が見つからない等、DOM 解決に失敗した場合、または
/// `build_tbody_node` の keyed list 不変条件違反時に `Err` を返す。
#[wasm_bindgen]
pub fn bench_create() -> Result<(), JsValue> {
    let rows: Vec<(u32, String)> = (0..1000u32).map(|id| (id, build_label(id))).collect();
    let new_node = build_tbody_node(&rows)?;
    STATE.with(|cell| cell.borrow_mut().rows = rows);
    apply_and_commit(new_node)
}

/// update: `i % 10 == 0` の行の label 末尾へ ` !!!` を追記して再描画する
/// （`bench/PROTOCOL.md` §2.2、100 行更新）。
///
/// # Errors
///
/// [`bench_create`] と同じ条件（DOM 解決失敗・keyed list 不変条件違反）で
/// `Err` を返す。
#[wasm_bindgen]
pub fn bench_update() -> Result<(), JsValue> {
    let new_node = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        for (id, label) in state.rows.iter_mut() {
            if *id % 10 == 0 {
                label.push_str(" !!!");
            }
        }
        build_tbody_node(&state.rows)
    })?;
    apply_and_commit(new_node)
}

/// clear: 全行削除する（`bench/PROTOCOL.md` §2.2）。
///
/// # Errors
///
/// [`bench_create`] と同じ条件（DOM 解決失敗・keyed list 不変条件違反）で
/// `Err` を返す。
#[wasm_bindgen]
pub fn bench_clear() -> Result<(), JsValue> {
    STATE.with(|cell| cell.borrow_mut().rows = Vec::new());
    let new_node = build_tbody_node(&[])?;
    apply_and_commit(new_node)
}
