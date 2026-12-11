# bench/wasm-opt-pin.sh — wasm-opt（binaryen）の要求バージョン pin の唯一の定義。
# csr/fandhe/build.sh と jfb/fandhe/build.sh が source する。更新手順は PROTOCOL.md §5。
# `wasm-opt --version` の第 3 フィールド（例: "wasm-opt version 116 (version_116)" の "116"）と完全一致を要求する。
WASM_OPT_EXPECTED_VERSION="116"
