/**
 * `fandhe_frontend_app::page_shell` が対話部品のあるページへ出す
 * `<script type="module" src="/static/hydrate.js">` の実体（イシュー #4260）。
 *
 * `page_shell` のルートは `layout()` が出す `#app-root` で、wasm-full の
 * `entry::start_router("app-root")` が遷移と遷移後の再配線を担う。
 * `#app-root` が無いページでは WASM の取得・初期化も行わず何もしない。
 *
 * import 元は dist-server が配信する同一オリジンパスに固定し、外部 CDN を参照しない。
 *
 * セキュリティ不変条件: `innerHTML` / `document.write` / `eval` / HTML 文字列組み立てを
 * 一切行わない。DOM 更新の XSS 安全性は Rust 側の既定エスケープ（REQ-1）に閉じる。
 *
 * LOC ルーブリック: 実効行数 10 行以内（REQ-8 / REQ-11、`xtask check-loc`）。
 * `static/hydrate.js` と `crates/app/src/hydrate.js` はバイト一致させる（ドリフトテストが固定）。
 */
import init, { start_router } from "/static/wasm/fandhe_frontend_wasm_full.js";
if (document.getElementById("app-root")) {
  await init();
  start_router("app-root");
}
