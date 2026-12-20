// 起動コード。build.sh が __WASM_GLUE__ を実ファイル名へ置換し、esbuild で minify して配置する。
// index.html（data-boot="mount"）は空の一覧へ mount、hydrated.html（"hydrate"）は SSR 済みの 1,000 行を引き継ぐ。
// どちらも #side は hydrate する。window.__bench.adopted() は、起動前に取ったノードが今も DOM にあること
// （引き継ぎで作り直されていないこと）を呼ぶたびに比べ直す（計測の前提の確認用）。
import init, { bench_create, bench_update, bench_clear, bench_reset, bench_mount, bench_hydrate, side_hydrate } from "./__WASM_GLUE__";

const hydrating = document.body.dataset.boot === "hydrate";
const body = document.getElementById("bench-body");
const before = [...body.children];
const side = [...document.querySelectorAll("#side li, #side a, #side p")];

await init();
if (hydrating) bench_hydrate();
else bench_mount();
side_hydrate();

const same = (nodes, now) => nodes.length === now.length && nodes.every((n, i) => n === now[i]);
const sideNow = () => [...document.querySelectorAll("#side li, #side a, #side p")];

window.__bench = {
  create: () => bench_create(),
  update: () => bench_update(),
  clear: () => bench_clear(),
  reset: () => bench_reset(),
  adopted: () => ({ main: hydrating && before.length > 0 && same(before, [...body.children]), side: same(side, sideNow()) }),
};

for (const id of ["create", "update", "clear"]) document.getElementById(id).addEventListener("click", () => window.__bench[id]());
