# dist-server のアセットキャッシュ方針と移行（0.4 / 0.6 系）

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

## ETag と 304 応答（0.6 系、イシュー #4208）

status 200 の応答（ページ・論理 URL とハッシュ付きのアセット）はすべて強い ETag を持つ。`GET` / `HEAD` で `If-None-Match` が一致すれば
`304 Not Modified`（本文なし）を返す。404・405 には付けない。

- 形式は `"<FNV-1a 64bit の 16 桁小文字 16 進>-<本文長の小文字 16 進>"`。本文だけから決まり、パス・更新時刻などは含めない。
  FNV-1a は暗号学的ハッシュではないため、利用者データを含むページで敵対的な衝突を懸念する場合は ETag 方針を別途検討する。
- 埋め込みアセットは build 時に確定した値で、論理 URL とハッシュ付き URL は同じ値になる。開発モードのアセットは毎回読んだ内容から計算し、即時反映（REQ-10）を保つ。
- SSR ページにも付ける。本文がパスから決定的に生成され、`no-cache` の再検証で転送量を省けるため。ETag は描画後に決まるので、304 でも描画時間は減らない。
- `If-None-Match` は複数ヘッダ行・カンマ区切り（引用符内のカンマは分割しない）を許し、`*` は一致、`W/` は外した弱比較。引用符のない要素や空要素は無視する。`If-Modified-Since` は扱わない。
- 304 は `ETag` と `Cache-Control` を 200 と同じ値で返し、`Content-Type` と本文は付けない。
- 圧縮した表現の ETag と `Vary` は事前圧縮（#4209）の範囲。

## 0.3 系からの移行

- 0.3 系はページ・本番アセットに `Cache-Control` を付けなかった。0.4 からはページと論理 URL に `no-cache` が付く。
- CDN・リバースプロキシで `Cache-Control` を上書きしている場合、ハッシュ付き URL だけを長期キャッシュ対象にする。
- `assets::EMBEDDED_ASSETS` の要素は `(論理 URL, Option<ハッシュ付き URL>, 内容)` の 3 要素になった。直接参照している場合は追随する。
- 0.6 からは `EMBEDDED_ASSETS` が `(論理 URL, Option<ハッシュ付き URL>, ETag, 内容)` の 4 要素、`routes::RouteResponse` が公開フィールド `etag` を持つ。直接参照・構造体リテラルで組み立てている場合は追随する。
- 開発モードの `no-store` は変わらない。ハッシュ付き URL は開発モードでは 404 になる。

## 確認

```bash
curl -sI http://127.0.0.1:3100/static/view-transitions.<hash16>.js   # immutable
curl -sI http://127.0.0.1:3100/                                      # no-cache
curl -sI http://127.0.0.1:3100/static/view-transitions.js            # no-cache
curl -sI -H 'If-None-Match: <ETag>' http://127.0.0.1:3100/        # 304（<ETag> は上の ETag ヘッダの値）
```
