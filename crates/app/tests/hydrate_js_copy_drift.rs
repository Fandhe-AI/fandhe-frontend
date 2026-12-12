//! 同梱コピー `crates/app/src/hydrate.js` と配信正本 `static/hydrate.js` の乖離検知。

use fandhe_frontend_app::{APP_ROOT_ID, HYDRATE_JS};

#[test]
fn bundled_copy_matches_workspace_static() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/hydrate.js");
    let canonical = std::fs::read_to_string(path).expect("static/hydrate.js が読めること");
    assert_eq!(
        HYDRATE_JS, canonical,
        "crates/app/src/hydrate.js と static/hydrate.js が乖離"
    );
}

#[test]
fn glue_targets_layout_root() {
    assert!(HYDRATE_JS.contains(&format!("start_router(\"{APP_ROOT_ID}\")")));
}
