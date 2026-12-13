#4319 intern スパイクの生データ。
BASE: e9b27268652f2ab34ac28439f177c6337fcef5aa
パッチ sha256 (bench/intern/):
3a6c339a21fc4ef41db3ea56ed6a3db7c1f751e074622979c0ebdcdf38825d42  feat.patch
79a90e6e21512698538cf841a1d4216900b7247371b7c4ffeb636f6c5c14a65e  intern-calls.patch
ツール: wasm-bindgen-cli 0.2.127 / wasm-opt 116 (pin 版を一時 root へ導入)
wasm sha256:
base c60258c1d94ea695b2c1d59eebdefdf02dc60a521d3846dce30b960cfda53781
feat 08a184c85fdd3e143fc0df18efe193a1ae560cb69f52e8d884b5bf7566e9db43
intern 226e6a3eb8c8c9b9e7c6d94fbd1550a393c2a8aff9b1c4a474df18808dc17fdf
intern-nofeat ea479b9dd9da422ca13aecd3c8a27b4ff14d1eb92f7366726009fdce95f3d362
時間計測は未実施（loadavg 10〜14 で PROTOCOL の静かさ条件 < 3 を満たせない）。
