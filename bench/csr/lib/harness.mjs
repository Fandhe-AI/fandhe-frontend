// bench/csr 共通ハーネス部品（run_csr.mjs・run_counters.mjs が import する）。
// 配信・chromium 解決・統計・状態リセット・検証の実装の正はここ（挙動は run_csr.mjs から移設したもの）。
import { createServer } from "node:http";
import { execSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { dirname, extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));
export const DIST = join(ROOT, "dist");

// join(DIST, name) の第 2 層防御（許可リスト照合が主、これは多層防御）:
// resolve 結果が DIST 配下でなければ即エラーにする。この dir は
// startStaticServer の配信 root になるため、ここを通らない値で dist 外の
// ディレクトリが chromium（--no-sandbox）へ配信されることを構築点でも
// 遮断する（.claude/rules/security.md A01。startStaticServer 側の境界検証
// は root からの脱出のみを防ぎ、root 自体の妥当性はここが担う）。
export function frameworkDistDir(name) {
  const distRoot = resolve(DIST);
  const dir = resolve(distRoot, name);
  if (!dir.startsWith(distRoot + sep)) {
    throw new Error(`refusing to serve a directory outside dist root: ${dir}`);
  }
  return dir;
}

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
};

// --- chromium 実行パスの解決 ------------------------------------------------

export function commandExists(cmd) {
  try {
    execSync(`command -v ${cmd}`, { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

export function resolveChromiumPath() {
  const envPath = process.env.BENCH_CHROMIUM;
  if (envPath) {
    // 明示指定が不正なら既知パスへ silent fallback せずエラー停止する
    // （fallback すると「指定したつもりの chromium」と別バイナリで計測した
    // 結果が区別なく混ざる。fail-closed）。
    if (!existsSync(envPath)) {
      throw new Error(`BENCH_CHROMIUM=${envPath} not found`);
    }
    return envPath;
  }
  if (existsSync("/usr/bin/chromium-browser")) return "/usr/bin/chromium-browser";
  if (existsSync("/snap/bin/chromium")) return "/snap/bin/chromium";
  if (commandExists("google-chrome")) return "google-chrome";
  throw new Error(
    "chromium executable not found (checked BENCH_CHROMIUM env, /usr/bin/chromium-browser, /snap/bin/chromium, google-chrome)",
  );
}

// --- 静的ファイル配信（外部アクセスなし・127.0.0.1 バインドのみ） -----------

export function startStaticServer(rootDir) {
  // symlink 境界検証（後述）の基準も realpath で揃えるため、root 自体を
  // 先に realpath 化しておく（dist が symlink 経由で参照されていても
  // 正しく配下判定できるようにする）。
  const root = realpathSync(resolve(rootDir));
  const server = createServer((req, res) => {
    // 不正なパーセントエンコーディングは decodeURIComponent が throw する。
    // 未捕捉のままハンドラ外へ逃すとサーバごと落ちるため 400 に落とす。
    let urlPath;
    try {
      urlPath = decodeURIComponent(req.url.split("?")[0]);
    } catch {
      res.writeHead(400);
      res.end();
      return;
    }
    if (urlPath === "/") urlPath = "/index.html";
    const filePath = resolve(join(root, urlPath));
    // パストラバーサル防止: 解決後のパスが配信ルートそのもの、または
    // 「ルート + セパレータ」で始まることを確認する（素の startsWith だと
    // 兄弟ディレクトリ名がルート名を接頭辞に持つ場合に境界外を許すため）。
    if (filePath !== root && !filePath.startsWith(root + sep)) {
      res.writeHead(403);
      res.end();
      return;
    }
    try {
      // symlink 経由の境界外配信防止: パス文字列上は root 配下でも、
      // dist 内に境界外を指す symlink が紛れ込んでいれば realpath は
      // 外へ出る。realpath（実体パス）でも root（realpath 済み）配下で
      // あることを検証する（.claude/rules/security.md A01）。
      const realPath = realpathSync(filePath);
      if (realPath !== root && !realPath.startsWith(root + sep)) {
        res.writeHead(403);
        res.end();
        return;
      }
      const body = readFileSync(realPath);
      const type = MIME[extname(filePath)] ?? "application/octet-stream";
      res.writeHead(200, { "Content-Type": type });
      res.end(body);
    } catch {
      res.writeHead(404);
      res.end();
    }
  });
  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => resolve(server));
  });
}

// --- 統計（xtask bench_ssr::percentile と同一アルゴリズム） -----------------

export function percentile(sortedMs, p) {
  if (sortedMs.length === 0) return 0;
  const idx = Math.floor(p * (sortedMs.length - 1));
  return sortedMs[idx] ?? sortedMs[sortedMs.length - 1];
}

export function statsFromDurations(durationsMs) {
  const sorted = [...durationsMs].sort((a, b) => a - b);
  const iters = sorted.length;
  const sum = sorted.reduce((a, b) => a + b, 0);
  return {
    iters,
    mean_ms: iters === 0 ? 0 : sum / iters,
    p50_ms: percentile(sorted, 0.5),
    p95_ms: percentile(sorted, 0.95),
    min_ms: iters === 0 ? 0 : sorted[0],
  };
}

// 検証（validate）専用: 操作 + ダブル rAF 待ち（描画完了の近似）。
// 計測経路（__benchMeasure）からは意図的に外している（上記モジュール
// コメント参照）。
export async function doubleRaf(page) {
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
  );
}

// 検証用: 操作 + ダブル rAF 待ち（描画完了の近似、validate() 専用）。
export async function callBench(page, op) {
  await page.evaluate((o) => window.__bench[o](), op);
  await doubleRaf(page);
}

// 計測ループ内の未計測な状態リセット用: __bench[op]() の完了を待ち、
// __benchMeasure と同じく offsetHeight で強制 layout flush する
// （rAF は挟まない）。この flush を省略すると、未計測の before 手順で
// 生じた pending な style/layout 再計算が後続の計測対象 op の
// offsetHeight 読み出し時にまとめて実行されてしまい、before 側のコストが
// 計測値へ混入する（実測で lit の clear が異常値化する形で顕在化した）。
export async function settleOp(page, op) {
  await page.evaluate(async (o) => {
    await window.__bench[o]();
    void document.getElementById("bench-table").offsetHeight;
  }, op);
}

// ウォームアップ: create→clear を rounds 回、未計測で往復する
// （JIT ウォームアップ・初回描画コストの計測混入を避ける）。
export async function warmup(page, rounds) {
  for (let i = 0; i < rounds; i += 1) {
    await settleOp(page, "create");
    await settleOp(page, "clear");
  }
}

// --- 検証（fail-closed） -----------------------------------------------------

export async function validate(page) {
  await callBench(page, "clear");
  const scriptCountBaseline = await page.evaluate(() => document.scripts.length);

  await callBench(page, "create");
  const rowCountAfterCreate = await page.evaluate(
    () => document.querySelectorAll("#bench-table tbody tr").length,
  );
  const sampleLabel = await page.evaluate(() => {
    const trs = document.querySelectorAll("#bench-table tbody tr");
    const target = trs[500] ?? trs[0];
    return target ? target.children[1]?.textContent ?? null : null;
  });
  const scriptCountAfterCreate = await page.evaluate(() => document.scripts.length);
  // label 文字列（`<script>alert(1)</script>` 等のタグ様文字列を含む）が
  // innerHTML 経由で要素として注入されていないことを確認する。innerHTML
  // 経由で挿入された <script> は仕様上実行されないため「実行されたか」を
  // 検知する手段（例: window.__xssExecuted のようなフラグ）はどのワーク
  // ロードもそもそも設定せず常に無意味な true になる。代わりに「要素として注入されていない＝テキストとして
  // 保持されている」ことを直接検証する。
  const injectedElementFound = await page.evaluate(
    () => document.querySelector("#bench-table script, #bench-table img, #bench-table svg") !== null,
  );

  await callBench(page, "update");
  const updatedCount = await page.evaluate(() => {
    const trs = document.querySelectorAll("#bench-table tbody tr");
    let count = 0;
    for (const tr of trs) {
      const label = tr.children[1]?.textContent ?? "";
      if (label.endsWith(" !!!")) count += 1;
    }
    return count;
  });

  await callBench(page, "clear");
  const rowCountAfterClear = await page.evaluate(
    () => document.querySelectorAll("#bench-table tbody tr").length,
  );

  const rowsOk = rowCountAfterCreate === 1000 && updatedCount === 100 && rowCountAfterClear === 0;
  const escapeOk =
    typeof sampleLabel === "string" &&
    sampleLabel.includes("<script>alert(1)</script>") &&
    scriptCountAfterCreate === scriptCountBaseline &&
    !injectedElementFound;

  return { rowsOk, escapeOk };
}

// 追加操作（swap / remove / select）の検証。3 つとも持つアプリだけが呼ぶ（#4367）。
// 対象位置・結果は bench/owned-dom/README.md の定義に従う。escape 観点は validate() と同じ。
export async function validateExtraOps(page) {
  const count = () => page.evaluate(() => document.querySelectorAll("#bench-table tbody tr").length);
  const idAt = (i) =>
    page.evaluate(
      (n) => document.querySelectorAll("#bench-table tbody tr")[n]?.children[0]?.textContent ?? null,
      i,
    );
  const injected = () =>
    page.evaluate(() => document.querySelector("#bench-table script, #bench-table img, #bench-table svg") !== null);

  await callBench(page, "clear");
  const scriptBaseline = await page.evaluate(() => document.scripts.length);
  let rowsOk = true;
  let escapeOk = true;
  const checkEscape = async () => {
    const label = await page.evaluate(
      () => document.querySelectorAll("#bench-table tbody tr")[500]?.children[1]?.textContent ?? null,
    );
    const scripts = await page.evaluate(() => document.scripts.length);
    if (
      typeof label !== "string" ||
      !label.includes("<script>alert(1)</script>") ||
      scripts !== scriptBaseline ||
      (await injected())
    ) {
      escapeOk = false;
    }
  };

  await callBench(page, "create");
  await callBench(page, "swap");
  if (!((await count()) === 1000 && (await idAt(1)) === "998" && (await idAt(998)) === "1")) rowsOk = false;
  await checkEscape();

  await callBench(page, "clear");
  await callBench(page, "create");
  await callBench(page, "remove");
  const ids = await page.evaluate(() =>
    [...document.querySelectorAll("#bench-table tbody tr")].map((tr) => tr.children[0]?.textContent),
  );
  if (!(ids.length === 999 && ids[1] === "2" && !ids.includes("1"))) rowsOk = false;
  await checkEscape();

  await callBench(page, "clear");
  await callBench(page, "create");
  await callBench(page, "select");
  const selected = await page.evaluate(() =>
    [...document.querySelectorAll("#bench-table tbody tr.danger")].map((tr) => tr.children[0]?.textContent),
  );
  if (!(selected.length === 1 && selected[0] === "1")) rowsOk = false;
  await checkEscape();
  await callBench(page, "create");
  const dangerAfterCreate = await page.evaluate(() => document.querySelectorAll("#bench-table tbody tr.danger").length);
  if (dangerAfterCreate !== 0) rowsOk = false;

  await callBench(page, "clear");
  if ((await count()) !== 0) rowsOk = false;
  return { rowsOk, escapeOk };
}

// meta.json を読む。不在・パース不能・version 欠落は fail-closed でエラーにする
// （どのバージョンを測ったのか結果 JSON から復元できなくなるため）。
// 割り当てカウンタ入りビルド（alloc_counter）は時間計測へ混ぜないため拒否する。
export function readMeta(distDir) {
  const metaPath = join(distDir, "meta.json");
  const hint = "rebuild (bench/csr/build.mjs, or bench/csr/fandhe/build.sh for fandhe)";
  if (!existsSync(metaPath)) {
    throw new Error(`meta.json not found: ${metaPath} — ${hint}`);
  }
  let meta;
  try {
    meta = JSON.parse(readFileSync(metaPath, "utf8"));
  } catch {
    throw new Error(`meta.json is not valid JSON: ${metaPath} — ${hint}`);
  }
  if (typeof meta.version !== "string" || meta.version === "") {
    throw new Error(`meta.json lacks the "version" field: ${metaPath} — ${hint}`);
  }
  return meta;
}

// 時間計測用の dist にカウンタ入りビルドが紛れていないことを検査する。
export function assertNoAllocCounter(meta, distDir) {
  if (meta.alloc_counter !== undefined) {
    throw new Error(
      `${distDir} is an alloc-counter build; timing runs must use a plain build (bench/PROTOCOL.md §10)`,
    );
  }
}
