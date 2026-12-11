// JFB keyed 用の起動処理。build.sh が __WASM_GLUE__ を置換して minify する。
// 操作は JFB の実クリックが委譲リスナーを通って起きるため、公開する関数は mount のみ。
import init, { mount } from "./__WASM_GLUE__";

await init();
mount("main");
