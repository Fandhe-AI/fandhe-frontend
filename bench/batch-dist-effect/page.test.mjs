// page.mjs の純関数テスト（素の node 実行）。SSR の HTML が既定エスケープを通り、引き継ぎを妨げる空白を持たないこと。
import assert from "node:assert/strict";
import { ROWS, SIDE_INITIAL, escapeHtml, label, renderPage } from "./page.mjs";

assert.equal(escapeHtml(`&<>"'`), "&amp;&lt;&gt;&quot;&#39;");
assert.equal(escapeHtml("plain"), "plain");

const hydrate = renderPage("hydrate");
const mount = renderPage("mount");
assert.match(hydrate, /data-boot="hydrate"/);
assert.match(mount, /data-boot="mount"/);
assert.equal(hydrate.match(/<tr>/g).length, ROWS);
assert.equal(mount.match(/<tr>/g), null, "mount の一覧は空");
assert.match(mount, /<table id="bench-table">\n      <tbody id="bench-body"><\/tbody>\n    <\/table>/, "bench/csr/fandhe/index.html と同じ形");
assert.equal(hydrate.match(/<li>/g).length, SIDE_INITIAL);
assert.equal(hydrate.match(/<a href="\/docs\/\d+">/g).length, SIDE_INITIAL);

// ラベルは文字として出る: 生の <script> が HTML に現れない。
assert.ok(!hydrate.includes("<script>alert"), "label must be escaped");
assert.ok(hydrate.includes(escapeHtml(label(7))));
// tbody の中・#side の中のタグの間に空白を入れない（空白のテキストノードがあると引き継ぎの検証に落ちて作り直される）。
assert.doesNotMatch(hydrate, /<tbody[^>]*>\s+<tr>/);
assert.doesNotMatch(hydrate, /<\/tr>\s+<tr>/);
assert.doesNotMatch(hydrate, /<ul id="feed">\s/);
assert.doesNotMatch(hydrate, /<\/li>\s+<li>/);
// 外部のスクリプトは bootstrap.js だけ。インライン <script> は無い。
assert.equal(hydrate.match(/<script/g).length, 1 + 0, "label の script は出ない");
assert.match(hydrate, /<script type="module" src="bootstrap.js"><\/script>/);
console.log("page.test.mjs ok");
