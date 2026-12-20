//! 連続する新規行を 1 回の JS 呼び出しで作る（wasm32 配線層）。
//!
//! JS は複製・走査・Text の `nodeValue` への書き込みだけを行う固定機能の関数 1 つで、
//! 受け取る値は検証済みの `BoundValue` から記録した文字列だけ。

use crate::row_record::{RecordError, RunRec};
use crate::template_dom::{ParsedTemplate, TemplateInstance};
use fandhe_frontend_core::{Binding, BoundValue};
use std::ops::Range;
use wasm_bindgen::prelude::*;
use web_sys::{DocumentFragment, Element, Node};

/// 1 回の JS 呼び出しで渡す連結文字列の上限（バイト）。1 行で超える行は 1 行だけで渡す。
const CHUNK_BYTES: usize = 1 << 20;

fn err(e: RecordError) -> JsValue {
    JsValue::from_str(e.message())
}

// `ends` は Rust が文字列全体の長さを足して作るので、文字の途中を指さない（JS では値ごとの費用になるため確かめない）。
#[wasm_bindgen(inline_js = r#"
export function fw_build_rows(proto, plan, text, ends, fragment) {
  const steps = { __proto__: null };
  for (let i = 0; i < plan.length; i++) steps[i] = plan[i];
  const nb = steps[0];
  if (!(nb > 0) || ends.length % nb !== 0 || !(proto instanceof Element)) throw new Error("rows: bad input");
  const rows = ends.length / nb;
  // prototype がないので、代入は必ず自分自身の値になり、Rust からの読み出しは例外にも割り込みにもならない。
  const out = { __proto__: null, length: 0 };
  const stack = { __proto__: null };
  // 行は雛形と同じ文書（カスタム要素も画像の読み込みも動かない）で増やし、値を書いてから最後に移す。
  const box = proto.ownerDocument.createDocumentFragment();
  if (rows > 0) box.appendChild(proto.cloneNode(true));
  for (let bit = 30 - Math.clz32(rows); bit >= 0; bit--) {
    box.appendChild(box.cloneNode(true));
    if ((rows >>> bit) & 1) box.appendChild(proto.cloneNode(true));
  }
  let root = box.firstChild;
  let o = 0;
  let s = 0;
  for (let r = 0; r < rows; r++) {
    if (!(root instanceof Element)) throw new Error("rows: bad clone");
    out[o++] = root;
    stack[0] = root;
    let top = 0;
    let p = 1;
    for (let b = 0; b < nb; b++) {
      const keep = steps[p++];
      const adv = steps[p++];
      const nd = steps[p++];
      if (top >= keep) top = keep - 1;
      if (adv > 0) {
        if (top < 1) throw new Error("rows: path out of range");
        let n = stack[top];
        for (let i = 0; i < adv; i++) {
          if (!n) throw new Error("rows: path out of range");
          n = n.nextSibling;
        }
        if (!n) throw new Error("rows: path out of range");
        stack[top] = n;
      }
      for (let d = 0; d < nd; d++) {
        const idx = steps[p++];
        let n = stack[top];
        if (!n) throw new Error("rows: path out of range");
        n = n.firstChild;
        for (let i = 0; i < idx; i++) {
          if (!n) throw new Error("rows: path out of range");
          n = n.nextSibling;
        }
        if (!n) throw new Error("rows: path out of range");
        stack[++top] = n;
      }
      const t = stack[top];
      if (!t || t.nodeType !== 3) throw new Error("rows: not a text node");
      const e = ends[r * nb + b];
      if (e !== 4294967295) {
        if (e < s || e > text.length) throw new Error("rows: bad length");
        t.nodeValue = text.substring(s, e);
        s = e;
      }
      out[o++] = t;
    }
    if (p !== plan.length) throw new Error("rows: bad plan");
    root = root.nextSibling;
  }
  if (root !== null) throw new Error("rows: bad count");
  if (s !== text.length) throw new Error("rows: bad length");
  fragment.appendChild(box);
  out.length = o;
  return out;
}
"#)]
extern "C" {
    /// `fw_build_rows` の戻り値（行ごとの `[根, Text...]` を添字で並べた、prototype のない object）。
    type RowNodes;

    #[wasm_bindgen(catch, method, getter)]
    fn length(this: &RowNodes) -> Result<u32, JsValue>;

    // `Option` や `catch` を付けるとハンドルの登録が JS 側へ戻るため、`Node` のまま受ける。
    // 前提: `RowNodes` の読み出しは例外にならず、添字は `length` 未満（範囲外は `undefined` を包んだ `Node` になる）。
    #[wasm_bindgen(method, indexing_getter)]
    fn node(this: &RowNodes, index: u32) -> Node;

    #[wasm_bindgen(catch)]
    fn fw_build_rows(
        proto: &Element,
        plan: &[u32],
        text: &str,
        ends: &[u32],
        fragment: &DocumentFragment,
    ) -> Result<RowNodes, JsValue>;
}

/// 一括作成する新規行 1 行の値を受け取る記録。DOM には触れない。
#[doc(hidden)]
pub struct RowRecord<'a>(&'a mut RunRec);

impl RowRecord<'_> {
    /// 束縛点（文書順）。
    pub fn bindings(&self) -> &'static [Binding] {
        self.0.bindings()
    }

    /// [`TemplateInstance::set_at`] と同じ契約で値を記録する。
    pub fn set_at(&mut self, index: usize, value: BoundValue<'_, '_>) -> Result<bool, JsValue> {
        self.0.set_at(index, value).map_err(err)
    }

    /// [`TemplateInstance::clear`] と同じ契約で空のテキストを記録する。
    pub fn clear(&mut self, binding: &Binding) -> Result<(), JsValue> {
        self.0.clear(binding).map_err(err)
    }
}

/// `run` の値を `record` で集め、行を作って `fragment` へ順に追加する。
/// - 全行の記録が終わるまで JS を呼ばない（記録の途中の失敗では行を 1 つも作らない）
/// - 戻り値: `run` と同順の実体。JS が成功した後にだけ組み立てる
/// - エラー: 記録・JS・個数の確認の失敗（呼び出し側が一覧を空へ戻す）
pub(crate) fn build_run(
    template: &ParsedTemplate,
    plan: &[u32],
    run: Range<usize>,
    fragment: &DocumentFragment,
    record: &mut dyn FnMut(usize, &mut RowRecord<'_>) -> Result<(), JsValue>,
) -> Result<Vec<TemplateInstance>, JsValue> {
    let bindings = template.template().bindings();
    let mut out = Vec::with_capacity(run.len());
    let mut rec = RunRec::new(bindings, run.len(), CHUNK_BYTES);
    for i in run {
        record(i, &mut RowRecord(&mut rec))?;
        rec.end_row().map_err(err)?;
    }
    for chunk in rec.finish().map_err(err)? {
        let nodes = fw_build_rows(template.proto(), plan, chunk.text(), chunk.ends(), fragment)?;
        let nodes = (0..nodes.length()?).map(|i| nodes.node(i));
        template.batch_instances(nodes, chunk.rows(), &mut out)?;
    }
    Ok(out)
}
