//! CSR ベンチマーク（`bench/PROTOCOL.md` §2.2 が正）向けの fandhe-frontend wasm アプリ。
//! `run_csr.mjs` が呼ぶ `window.__bench.{create,update,clear}` を提供する（束縛は `bootstrap.js`）。
//!
//! # ワークロード定義
//!
//! - create: 1,000 行を生成する。行 i（0 始まり）= `{id: i, label: "Row {i} & \"quoted\" 'single' <script>alert(1)</script>"}`
//! - update: `i % 10 == 0` の行の label 末尾へ ` !!!` を追記して再描画する（100 行更新）
//! - clear: 全行削除する
//!
//! label は既定エスケープ対象の 5 文字（`& < > " '`）を含み、[`fandhe_frontend_core::text`]
//! でのみ出力する。`raw_html()` は使わない（`.claude/rules/coding-rust.md` REQ-1）。
//!
//! # DOM 適用経路の選定理由
//!
//! `Runtime<C>` は JS から直接 `update()` を起動できないため、通常運用と同一の適用アルゴリズムを
//! `rows` 1 field 分だけ呼ぶ。キャッシュ無しは `apply_keyed_list`、有りは
//! `apply_keyed_list_with_previous`、`ResyncRequired` は破棄して次回前者へ戻る。
//!
//! 自作コードは safe Rust のみ（例外は feature `alloc-counter`〔既定 off、PROTOCOL §10〕限定の `alloc_counter`）で
//! `#![deny(unsafe_code)]` を採用する（`#[wasm_bindgen]` 展開コードが含むため `forbid` 不採用。`docs/policy/unsafe-boundary.md` 第 2 節）。

#![deny(unsafe_code)]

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
struct BenchState {
    /// (id, label) の順序付きリスト。`id` の文字列表現を keyed list の
    /// キーとして使う（`bench/PROTOCOL.md` §2.2「キー付きリスト描画を持つ
    /// フレームワークは id をキーに使う」）。
    rows: Vec<(u32, String)>,
    /// 直前に DOM へ反映済みの tbody ノード（[`Runtime::keyed_list_cache`]
    /// 相当、単一 field 分）。`None` は「まだ 1 度も適用していない」
    /// （初期状態の空 tbody と一致する）ことを表す。
    previous: Option<Node>,
    /// 適用間で持ち越す children ハンドルキャッシュ（`Achieved` のときだけ温まる）。
    dom_state: KeyedDomState,
}

thread_local! {
    static STATE: std::cell::RefCell<BenchState> = const {
        std::cell::RefCell::new(BenchState {
            rows: Vec::new(),
            previous: None,
            dom_state: KeyedDomState::new(),
        })
    };
}

/// `bench/PROTOCOL.md` §2.2 のラベル生成規則（SSR ベンチ・xtask
/// `bench_ssr` と同一文言）。既定エスケープ対象の 5 文字
/// （`& < > " '`）と `<script>` タグを意図的に含み、既定エスケープ経路
/// （テキストノード）でのみ出力されることを検証可能にする。
fn build_label(id: u32) -> String {
    const HEAD: &str = "Row ";
    const TAIL: &str = " & \"quoted\" 'single' <script>alert(1)</script>";
    let (digits, start) = decimal_digits(id);
    let digits = digits.get(start..).unwrap_or_default();
    // update の ` !!!` 追記（4 バイト）で再確保が起きないよう余白を持たせる。
    let mut label = String::with_capacity(HEAD.len() + digits.len() + TAIL.len() + 4);
    label.push_str(HEAD);
    push_digits(&mut label, digits);
    label.push_str(TAIL);
    label
}

/// `id` の 10 進表現を末尾詰めの桁配列と開始位置で返す。`core::fmt` 機構
/// （`Display for u32`・`Formatter::pad`）を wasm へリンクさせないための手書き変換。
fn decimal_digits(id: u32) -> ([u8; 10], usize) {
    let mut digits = [b'0'; 10];
    let mut n = id;
    let mut start = digits.len();
    loop {
        start -= 1;
        if let Some(d) = digits.get_mut(start) {
            *d = b'0' + (n % 10) as u8;
        }
        n /= 10;
        if n == 0 {
            break;
        }
    }
    (digits, start)
}

fn push_digits(out: &mut String, digits: &[u8]) {
    for d in digits {
        out.push(char::from(*d));
    }
}

fn u32_string(id: u32) -> String {
    let (digits, start) = decimal_digits(id);
    let digits = digits.get(start..).unwrap_or_default();
    let mut s = String::with_capacity(digits.len());
    push_digits(&mut s, digits);
    s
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
fn build_tbody_node(rows: &[(u32, String)]) -> Result<Node, JsValue> {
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

#[wasm_bindgen::prelude::wasm_bindgen]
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
fn tbody_element() -> Result<web_sys::Element, JsValue> {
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

#[cfg(feature = "alloc-counter")]
#[allow(unsafe_code)]
mod alloc_counter;

#[cfg(feature = "alloc-counter")]
mod stage_counter;
