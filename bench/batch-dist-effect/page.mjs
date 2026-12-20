// 計測ページの HTML を作る（build.sh が呼ぶ）。`index.html` は空の一覧へ mount、`hydrated.html` は SSR 済みの 1,000 行を引き継ぐ。
//
//   node bench/batch-dist-effect/page.mjs <出力ディレクトリ>
//
// 値は escapeHtml だけを通して文字へ出す（&・<・>・"・' の 5 文字）。属性値も同じ関数を通す。
import { mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const ROWS = 1000;
/** `Side` の初期の件数。`app/src/side_view.rs` の `INITIAL` と同じ値。 */
export const SIDE_INITIAL = 3;

export function escapeHtml(s) {
  return s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&#39;");
}

/** `app/src/lib.rs` の `build_label` と同じ文言。 */
export const label = (id) => `Row ${id} & "quoted" 'single' <script>alert(1)</script>`;

// tbody の中のタグの間には空白を入れない（空白だけのテキストノードがあると引き継ぎの検証に落ちて作り直される）。
// `<table>` と `<tbody>` の間の空白は bench/csr/fandhe/index.html と同じ。
const bodyRows = (n) =>
  Array.from({ length: n }, (_, i) => `<tr><td>${i}</td><td>${escapeHtml(label(i))}</td></tr>`).join("");
const feed = () => Array.from({ length: SIDE_INITIAL }, (_, i) => `<li>${escapeHtml(label(i))}</li>`).join("");
const links = () =>
  Array.from({ length: SIDE_INITIAL }, (_, i) => `<a href="/docs/${i}">${escapeHtml(label(i))}</a>`).join("");

/** boot: "mount"（空の一覧）か "hydrate"（SSR 済みの行を引き継ぐ）。 */
export function renderPage(boot) {
  const rows = boot === "hydrate" ? bodyRows(ROWS) : "";
  return `<!DOCTYPE html>
<html lang="ja">
  <head>
    <meta charset="utf-8" />
    <title>fandhe-frontend dist-effect bench</title>
    <link rel="modulepreload" href="fandhe_bench.js" />
    <link rel="preload" href="fandhe_bench_bg.wasm" as="fetch" type="application/wasm" crossorigin />
  </head>
  <body data-boot="${boot}">
    <button id="create" type="button">Create 1,000 rows</button>
    <button id="update" type="button">Update every 10th row</button>
    <button id="clear" type="button">Clear</button>
    <table id="bench-table">
      <tbody id="bench-body">${rows}</tbody>
    </table>
    <section id="side"><button type="button" data-action="add">Add</button><button type="button" data-action="fill">Fill</button><button type="button" data-action="clear">Clear</button><ul id="feed">${feed()}</ul><nav id="links">${links()}</nav><div id="count"><p>${SIDE_INITIAL}</p></div></section>
    <script type="module" src="bootstrap.js"></script>
  </body>
</html>
`;
}

// 一時ディレクトリが symlink（macOS の /var → /private/var）の下にあっても入口と判定できるよう realpath で比べる。
if (realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const out = process.argv[2];
  if (!out) {
    console.error("usage: page.mjs <out-dir>");
    process.exitCode = 2;
  } else {
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, "index.html"), renderPage("mount"));
    writeFileSync(join(out, "hydrated.html"), renderPage("hydrate"));
  }
}
