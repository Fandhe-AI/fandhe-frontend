# 常時配線を feature でゲートした後の bench の wasm（イシュー #4519）

## 45. headless-wiring のゲート化と bench の削減量

設計は `docs/design/wasm-full-headless-wiring-gate.md`。`bench/csr/fandhe` は `default-features = false` で scope feature を選ばないため、新しい feature `headless-wiring` が外れ、`OwnedRuntime::wire` の headless クリック配線と readonly click guard が wasm から消える。

### 45.1 計測条件

- 環境は手元のローカル機（Mac mini ではない）。Mac mini での判定は #4520。絶対値は §38・§41・§44 と比べず、同じ環境で取った前後の相対差だけを使う
- 前は origin/main、後は本変更。どちらも `bench/csr/fandhe` を `--release --locked` でビルドし、wasm-bindgen-cli 0.2.127（bench の lock と一致）で後処理し、`wasm-opt -Os --strip-debug --strip-producers` を適用した
- wasm-opt は手元の version 129 で、bench の pin（116）とは異なる。pin の版で `build.sh` を通した値ではない。gzip は zlib level 9、Brotli は quality 11

### 45.2 結果

| 項目 | 前 | 後 | 差 |
|---|---|---|---|
| wasm raw | 100,659 B | 87,494 B | -13,165 B |
| wasm gzip | 42,944 B | 37,411 B | -5,533 B |
| glue gzip | 5,215 B | 4,668 B | -547 B |
| wasm + glue gzip | 48,159 B | 42,079 B | -6,080 B |
| wasm + glue Brotli | 40,572 B | 35,594 B | -4,978 B |

bootstrap・index.html は含めない（変更なし）。glue も縮むのは、消えた関数が使っていた web-sys の import が外れるため。

### 45.3 配布構成

`cargo test -p fandhe-frontend-wasm-full --test bundle_size` の `bundle-size:` は前 `total_gzip_bytes=121110/200000`、後 `121108/200000`（-2 B。同じ feature 集合へ解決される）。

### 45.4 未検証

- twiggy の関数名単位の確認。`--remove-name-section` で名前が無く、`twiggy diff` はセクション単位の差だけを出した。`wire_headless_component`・`sync_content_height`・`sync_tabs_indicator`・guard の closure が消えたことは、サイズ差と呼び出しのゲートからの推定
- browser テスト（wasm-pack、headless Chrome）。手元に chromedriver が無く、CI で確認する
- pin の wasm-opt（116）での再計測、bench ハーネス（CSR 実行）の fail-closed 検証
