//! `demo` feature 有効時の境界層（`#[wasm_bindgen]` エクスポート）の回帰テスト（#4256）。
//! `cargo test -p fandhe-frontend-wasm-thin --features demo` で実行する。

use fandhe_frontend_wasm_thin::demo;

/// demo 境界層のスモークテスト: `initial_html`/`apply`/`hydrate_from_attrs`
/// の連続呼び出しで状態が一貫すること（`#[wasm_bindgen]` エクスポートは
/// native 上でも通常の Rust 関数として呼び出せる）。
#[test]
fn demo_boundary_layer_smoke() {
    // カウンター値はイシュー #345 で束縛点（`<span data-bind-text="counter">`）
    // に分離出力されるため「カウント: N」は連続部分文字列にならない
    // （`interactive/src/lib.rs` の `render_with_root_attrs` 参照）。
    let initial = demo::initial_html();
    assert!(initial.contains(r#"data-bind-text="counter">0</span>"#));

    let after_increment = demo::apply("increment", "");
    assert!(after_increment.contains(r#"data-bind-text="counter">1</span>"#));

    // 不正な attrs（names/values の長さ不一致）は false を返し panic しない。
    let ok = demo::hydrate_from_attrs(vec!["only-one".to_string()], Vec::new());
    assert!(!ok);

    // XSS 回帰: demo 経路でも script タグはエスケープされる。
    demo::apply("set_draft", "<script>alert(1)</script>");
    let after_add = demo::apply("add_item", "");
    assert!(!after_add.contains("<script>alert"));
    assert!(after_add.contains("&lt;script&gt;alert"));
}
