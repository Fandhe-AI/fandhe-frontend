#!/usr/bin/env node
// 関数名つきの wasm（wasm-bindgen・wasm-opt の前）の name セクションから、一覧の更新の経路が型ごとに別の関数として
// 入っているかを数える（#4593）。一覧の更新箇所が 2 つ以上あることの確認用で、時間は測らない。
//
//   node bench/batch-dist-effect/wasm-funcs.mjs <raw wasm>
//
// 出力は 1 行の JSON（パターンごと・型ごとの関数の数）。Bench と Side の両方に別の関数が無ければ終了コード 1。
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** 一覧の更新の経路を持つ関数。`OwnedRuntime<C>` は C ごとに単相化されるため、C が違えば別の関数になる。 */
export const PATTERNS = ["apply_with", "insert_new_run"];
/** 反映の経路が型ごとに入っていてほしい型（名前に含まれる印）。AppState は wasm-full の参照用エントリ。 */
export const VIEWS = { Bench: "main_view5Bench", Side: "side_view4Side", AppState: "8AppState" };

function leb(bytes, pos) {
  let result = 0;
  let shift = 0;
  for (;;) {
    const b = bytes[pos.i++];
    result |= (b & 0x7f) << shift;
    if ((b & 0x80) === 0) return result >>> 0;
    shift += 7;
  }
}

/** name セクションの関数名（添字 → 名前）。無ければ空。 */
export function functionNames(bytes) {
  const names = new Map();
  const pos = { i: 8 };
  while (pos.i < bytes.length) {
    const id = bytes[pos.i++];
    const size = leb(bytes, pos);
    const end = pos.i + size;
    if (id === 0) {
      const nameLen = leb(bytes, pos);
      const section = new TextDecoder().decode(bytes.subarray(pos.i, pos.i + nameLen));
      pos.i += nameLen;
      if (section === "name") {
        while (pos.i < end) {
          const sub = bytes[pos.i++];
          const subSize = leb(bytes, pos);
          const subEnd = pos.i + subSize;
          if (sub === 1) {
            const count = leb(bytes, pos);
            for (let k = 0; k < count; k += 1) {
              const idx = leb(bytes, pos);
              const len = leb(bytes, pos);
              names.set(idx, new TextDecoder().decode(bytes.subarray(pos.i, pos.i + len)));
              pos.i += len;
            }
          }
          pos.i = subEnd;
        }
      }
    }
    pos.i = end;
  }
  return names;
}

/** 名前から末尾のハッシュ（`17h<16 桁>E`）を除く。 */
export const stripHash = (n) => n.replace(/17h[0-9a-f]{16}E$/, "E");

/** パターンごとの関数の数と、型ごとの内訳。 */
export function count(names) {
  const patterns = {};
  for (const p of PATTERNS) {
    const hits = [...names.values()].filter((n) => n.includes(p));
    patterns[p] = { functions: hits.length, by_view: Object.fromEntries(Object.entries(VIEWS).map(([v, mark]) => [v, hits.filter((n) => n.includes(mark)).length])) };
  }
  return { total_named: names.size, patterns };
}

/** 計測する一覧（Bench）と別の型（Side）の反映・新規行の挿入が、それぞれ別の関数として入っているか。欠けた理由を返す（無ければ空）。 */
export function missing(r) {
  const out = [];
  for (const p of PATTERNS) {
    const v = r.patterns[p].by_view;
    if (v.Bench < 1) out.push(`${p} for Bench`);
    if (v.Side < 1) out.push(`${p} for Side`);
  }
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const file = process.argv[2];
  if (!file) {
    console.error("usage: wasm-funcs.mjs <raw wasm>");
    process.exitCode = 2;
  } else {
    const r = count(functionNames(readFileSync(file)));
    console.log(JSON.stringify(r));
    if (r.total_named === 0) {
      console.error("[wasm-funcs] no function names (is this the raw wasm before wasm-bindgen?)");
      process.exitCode = 1;
    } else if (missing(r).length > 0) {
      console.error(`[wasm-funcs] missing separate instantiations: ${missing(r).join(", ")}`);
      process.exitCode = 1;
    }
  }
}
