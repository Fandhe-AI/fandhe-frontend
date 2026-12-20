//! 連続する新規行を 1 回の JS 呼び出しで作る（wasm32 配線層）。
//!
//! JS は複製・走査・Text の `nodeValue` への書き込みだけを行う固定機能の関数 1 つで、
//! 受け取る値は検証済みの `BoundValue` から記録した文字列だけ。

use crate::row_record::{chunk_len, encode, RecordError, RowRec};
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
  const nb = plan[0];
  if (!(nb > 0) || ends.length % nb !== 0 || !(proto instanceof Element)) throw new Error("rows: bad input");
  const rows = ends.length / nb;
  const out = new Array(rows * (nb + 1));
  const stack = [];
  let o = 0;
  let s = 0;
  for (let r = 0; r < rows; r++) {
    const root = proto.cloneNode(true);
    if (!(root instanceof Element)) throw new Error("rows: bad clone");
    out[o++] = root;
    stack.length = 0;
    stack.push(root);
    let p = 1;
    for (let b = 0; b < nb; b++) {
      const keep = plan[p++];
      const adv = plan[p++];
      const nd = plan[p++];
      if (stack.length > keep) stack.length = keep;
      if (adv > 0) {
        let n = stack.pop();
        for (let i = 0; i < adv; i++) {
          if (!n) throw new Error("rows: path out of range");
          n = n.nextSibling;
        }
        if (!n) throw new Error("rows: path out of range");
        stack.push(n);
      }
      for (let d = 0; d < nd; d++) {
        const idx = plan[p++];
        let n = stack[stack.length - 1];
        if (!n) throw new Error("rows: path out of range");
        n = n.firstChild;
        for (let i = 0; i < idx; i++) {
          if (!n) throw new Error("rows: path out of range");
          n = n.nextSibling;
        }
        if (!n) throw new Error("rows: path out of range");
        stack.push(n);
      }
      const t = stack[stack.length - 1];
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
    fragment.appendChild(root);
  }
  if (s !== text.length) throw new Error("rows: bad length");
  return out;
}
"#)]
extern "C" {
    #[wasm_bindgen(catch)]
    fn fw_build_rows(
        proto: &Element,
        plan: &[u32],
        text: &str,
        ends: &[u32],
        fragment: &DocumentFragment,
    ) -> Result<Vec<Node>, JsValue>;
}

/// 一括作成する新規行の値を受け取る記録。DOM には触れない。
#[doc(hidden)]
pub struct RowRecord<'a>(&'a mut RowRec);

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
    let mut recs = Vec::with_capacity(run.len());
    for i in run {
        let mut rec = RowRec::new(bindings);
        record(i, &mut RowRecord(&mut rec))?;
        recs.push(rec);
    }
    let mut out = Vec::with_capacity(recs.len());
    let mut rest = recs.into_iter();
    while rest.len() > 0 {
        let n = chunk_len(rest.as_slice(), CHUNK_BYTES);
        let (text, ends) = encode(rest.as_slice().get(..n).unwrap_or_default()).map_err(err)?;
        let nodes = fw_build_rows(template.proto(), plan, &text, &ends, fragment)?;
        template.batch_instances(nodes, rest.by_ref().take(n), &mut out)?;
    }
    Ok(out)
}
