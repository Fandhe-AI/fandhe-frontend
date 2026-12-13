// payload 計測の圧縮サイズ算出（副作用なしの純関数）。
//
// gzip は zlib level 9、Brotli は dist-server の事前圧縮（crates/dist-server/build.rs）
// と同じ quality 11・lgwin 22。実装が異なる（Node は libbrotli、dist-server は Rust の
// brotli クレート）ためバイト数の完全一致は保証しない。
import { brotliCompressSync, constants, gzipSync } from "node:zlib";

export const GZIP_OPTIONS = { level: 9 };
export const BROTLI_OPTIONS = {
  params: {
    [constants.BROTLI_PARAM_QUALITY]: 11,
    [constants.BROTLI_PARAM_LGWIN]: 22,
  },
};

// キー順は file, raw, gzip, brotli（既存キーの順序を保ち brotli を末尾へ追加）。
export function measureBuffer(file, buf) {
  return {
    file,
    raw: buf.length,
    gzip: gzipSync(buf, GZIP_OPTIONS).length,
    brotli: brotliCompressSync(buf, BROTLI_OPTIONS).length,
  };
}

export function summarizeFiles(fileStats) {
  const sum = (key) => fileStats.reduce((acc, f) => acc + f[key], 0);
  return {
    total_raw: sum("raw"),
    total_gzip: sum("gzip"),
    total_brotli: sum("brotli"),
  };
}
