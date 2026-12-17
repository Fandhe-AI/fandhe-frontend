# hashbrown-mono

fandhe の CSR ベンチ wasm（`bench/csr/fandhe`）で、hashbrown の単相化（マップの値型・hasher の統一）が
payload をどれだけ減らすかを測る計測専用スパイクです。製品コード（`crates/*`）は変えません。
結果と判定は `docs/reports/perf-baseline-2026-12-hashbrown-wasm-oz.md` §30（#4358）にあります。

## 仕組み

- `spike.sh` が固定 BASE の `crates`・`bench/csr/fandhe` を一時ディレクトリへ展開し、独立した git repo にしてから
  variant ごとのパッチを `git apply` します。適用印（パッチが新設する識別子）が展開先に無ければ停止します。
- 通常ビルドは `bench/csr/fandhe/build.sh` をそのまま使います。payload の値は必ずこの成果物から取ります。
- twiggy 用の解析ビルド（`analyze`）は `wasm-bindgen --keep-debug` と `wasm-opt -Os -g` で名前を残します。
  通常ビルドより大きく、関数の内訳を見るためだけに使います。

## variant

| variant | パッチ | 内容 |
|---------|--------|------|
| base | なし | 無改変 |
| m1 | `m1.patch` | `compose_achieved_children` の旧側の索引を `&str` キーにする |
| m2 | `m2.patch` | `achieved_nodes` を `Vec<Option<Node>>` + `String` → `usize` にする |
| m3 | `m3.patch` | `failed_inserts`・`stale_update_keys` を `String` → `usize`（値は 0）にする |
| m23 | `m23.patch` | m2 と m3（累積） |
| m123 | `m123.patch` | m1・m2・m3（累積） |
| c1 | `c1.patch` | core の `FxStrSet` を `FxStrMap<usize>` の薄いラッパにする |
| c2 | `c2.patch` | c1 に加えて重複キー検査も `FxStrMap<usize>` にする（累積） |
| all | `m23.patch` + `c2.patch` | wasm-client と core の両方 |

## 使い方

```sh
# 前提: Cargo.lock 一致の wasm-bindgen-cli、wasm-opt 116、twiggy（リポジトリの依存には入れない）、
#       (cd bench/csr && npm ci --ignore-scripts) 済みの node_modules（別の場所は BENCH_NODE_MODULES）
bash bench/hashbrown-mono/spike.sh build                # 全 variant を通常ビルドし sha256 を表示
bash bench/hashbrown-mono/spike.sh analyze base         # bench/.tmp/hashbrown-mono/analyze-base.wasm
twiggy top -n 100 bench/.tmp/hashbrown-mono/analyze-base.wasm
bash bench/hashbrown-mono/spike.sh test c2              # 展開先で wasm-client と core の cargo test
bash bench/hashbrown-mono/spike.sh use all              # bench/csr/dist/fandhe を差し替え
node bench/payload/measure.mjs --framework fandhe       # payload
bash bench/hashbrown-mono/spike.sh restore              # 通常版へ戻す（build.sh を再実行）
```

`SPIKE_TMPDIR` で展開先を固定できます（配下の `work` だけを作り直します）。ビルドパスが payload に約 190 B 効くため、
variant 間の比較は同じ展開先パスでビルドしたものどうしで行います。`BENCH_ALLOC_COUNTER` は拒否します。
成果物は `bench/.tmp/hashbrown-mono/`（追跡されません）に出ます。
