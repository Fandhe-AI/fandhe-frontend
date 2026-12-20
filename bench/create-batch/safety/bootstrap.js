// 安全面の確認用アプリの起動（rows-spike.sh safety が bench/csr/fandhe/bootstrap.js と置き換える）。
import init, { safety_set } from "./__WASM_GLUE__";

const attr = document.createElement("tbody");
attr.id = "safety-attr";
document.getElementById("bench-table").append(attr);
await init();
window.__safetySet = safety_set;
