# dist-server のアセットキャッシュ方針と移行（0.4 系）

`fandhe-frontend-dist-server` 0.4 から、本番（Embedded）モードの静的アセットへ内容ハッシュ付き URL を用意し、
経路ごとに `Cache-Control` を付ける。方針の唯一の定義場所は `crates/dist-server/src/routes.rs` の `cache_policy`（イシュー #4207）。

## 経路ごとの方針

| 経路 | 本番（Embedded） | 開発（DevFilesystem） |
|---|---|---|
| ハッシュ付きアセット | `public, max-age=31536000, immutable` | 該当なし（404） |
| 論理 URL のアセット（`/static/...`） | `no-cache` | `no-store`（即時反映、REQ-10） |
| SSR ページ（200 / 404 / 500 の HTML） | `no-cache` | `no-cache` |
| フォールバック 404（text/plain） | `no-cache` | `no-cache` |

ページ HTML は `public` を付けず、共有キャッシュでの長期保持を避ける。

## ハッシュ付き URL

- 形式は `/static/<stem>.<hash16>.<ext>`（最後の拡張子の直前に挿入）。例: `/static/view-transitions.0123456789abcdef.js`。
- `hash16` は内容バイト列の FNV-1a 64bit を小文字 16 進 16 桁にしたもので、`build.rs` がビルド時に確定する。
- `[A-Za-z0-9._/-]` 以外を含むパスにはハッシュ付き URL を作らない（論理 URL のみ配信）。

## HTML からの参照

dist-server の SSR ページは、`src="..."` / `href="..."` の値が論理 URL と完全一致するときだけ、
ハッシュ付き URL へ自動で書き換える（クエリ・フラグメント付き、`data-src` 等は対象外）。
開発モードでは書き換えない。

自前で HTML を組む場合は `assets::hashed_url` で URL を得る。

```rust
use fandhe_frontend_dist_server::assets::hashed_url;

let src = hashed_url("/static/view-transitions.js").unwrap_or("/static/view-transitions.js");
// `Document::script_module(src)` などへ渡す
```

アセット内部の固定名参照（`wasm-full-init.js` の import、wasm-bindgen glue が読む `_bg.wasm`）は論理 URL のままで、
`no-cache` の再検証で配信される。内容中の参照のハッシュ化は対象外。

## 0.3 系からの移行

- 0.3 系はページ・本番アセットに `Cache-Control` を付けなかった。0.4 からはページと論理 URL に `no-cache` が付く。
- CDN・リバースプロキシで `Cache-Control` を上書きしている場合、ハッシュ付き URL だけを長期キャッシュ対象にする。
- `assets::EMBEDDED_ASSETS` の要素は `(論理 URL, Option<ハッシュ付き URL>, 内容)` の 3 要素になった。直接参照している場合は追随する。
- 開発モードの `no-store` は変わらない。ハッシュ付き URL は開発モードでは 404 になる。

## 確認

```bash
curl -sI http://127.0.0.1:3100/static/view-transitions.<hash16>.js   # immutable
curl -sI http://127.0.0.1:3100/                                      # no-cache
curl -sI http://127.0.0.1:3100/static/view-transitions.js            # no-cache
```
