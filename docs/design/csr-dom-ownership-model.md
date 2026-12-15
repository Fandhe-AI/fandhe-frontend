# ADR-3: CSR の描画モデルを「DOM 所有権 + コンパイル時テンプレート + 前回値比較」へ転換する

- 位置付け: 世界最速化ツリー #4181 / Phase 10 #4365（CSR 描画モデル刷新）/ 本 issue #4369
- 決定日: 2026-12-14
- 状態: 採用。製品化は #4368 の判定（事前に固定した基準）に従う。本 ADR は方針を決めるもので、コードは変えない
- 関連: ADR-1 [`perf-scoreboard.md`](perf-scoreboard.md)、ADR-2 [`perf-gates.md`](perf-gates.md)、[`intentional-non-adoption.md`](../policy/intentional-non-adoption.md) §3.1・§3.4・§3.27、[`dom-binding-update-design.md`](dom-binding-update-design.md)、[`perf-baseline-2026-12.md`](../reports/perf-baseline-2026-12.md) §29.8、#4366〜#4368・#4371〜#4381

## 根拠の等級の表記

ADR-1 と同じ表記です。等級を付けられない数値は書きません。

| 表記 | 意味 |
|---|---|
| 【実測】 | 本リポジトリでの計測 |
| 【実測・外部】 | 第三者の公開計測値 |
| 【コード読解】 | コードを読んで判断したもの |
| 【推測】 | 根拠の薄い見込み |

## 1. 文脈

perf レポート §29.8 は、CSR の受入基準に届かない 4 つの差（create_op・update_op・clear・payload）を挙げています。本 ADR に関わる事実は次のとおりです。

- 更新のたびに Node 木を作り、ライブ DOM と照合しています。【コード読解】
- create は既に、実行時に Node 木から行の雛形を導出し、`cloneNode(true)` で複製しています（`keyed_dom.rs` の `create_items_from_template`、#1385・§13.2）。§29.8 の create の内訳の大半は、この複製（`cloneNode` 999 回）・fragment への追加・テキスト書き込みです。数えた DOM 呼び出しは vanilla より少なく、op 段が遅い理由の候補は WASM-JS 境界を越える費用ですが、未検証です。【実測、§29.8】
- 外部変更からの自己修復のために DOM を読み出しています。update の計測で 2,213 回です。【実測、§29.8】
- fail-closed の照合・自己修復・キャッシュを含む `apply_keyed_list_core` 系が、wasm 側で約 24 KB（raw）を占めます。まれな経路は `match` の中に散っていて、分離しても総量は減りません。【実測、§29.8】

§29.8 は update の差を「行単位の dirty 追跡（signal 相当）を持たないため」と説明し、§3.4 の非採用に結び付けています。本 ADR は、束縛点ごとの前回値比較でこの差に答えます。これは signal ではありません（非採用台帳 §3.27）。読み出し 800 回の削減だけでは total が動かなかったため（§27.3）、読み出しを減らすだけでは足りず、描画モデルの転換が要ると判断します。【実測】

## 2. 検討した案

| 案 | 効果の見込み | 制約の層（ADR-1 §3.4）との関係 | 採否 | 理由 |
|---|---|---|---|---|
| コンパイル時テンプレート（`<template>` の複製） | 既存の実行時テンプレート複製（#1385）との差は、雛形をコンパイル時に固定することで、Rust 側の Node 木構築・雛形の導出・照合を省く点。数値は #4366・#4367 で測る【推測】 | REQ-1 は静的部分を開発者のリテラルに限れば保てる（§5） | 採用 | Rust 側の木構築・雛形導出・照合の経路が、create・update の op 段と payload の一部を占めると見込む。§29.8 は create の差の候補を境界の費用とし、時間の内訳は未計測のため、主因とは言えない【推測】 |
| DOM 所有権（読み戻し・照合・自己修復・MutationObserver を既定で使わない。危険属性の書き戻しは既定で残す、§3.1） | DOM 読み出しと照合経路の削減。数値は #4366 で測る【推測】 | REQ-1 の保証範囲を「フレームワークが書く値」と明確にする（§5） | 採用 | 読み出し 2,213 回と約 24 KB の経路の源。危険属性の除去のために残す読み出しの割合は未計測【推測】 |
| 前回キー列の差分（先頭・末尾・全消去・同順更新・swap・remove の高速経路 + LIS） | update・clear の op 段の削減【推測】 | keyed に限定する点は §3.1 と同じ | 採用 | 構造変化を専用の 1 経路に閉じる |
| JS 命令列インタプリタ | 未検証 | WASM-3（グルー JS 10 行）の予算を超え、別 ADR が要る。PoC-2 は JS グルーの範囲に Rust の既定エスケープ保証が及ばないとする | 採らない | 近い案の create 1 回呼び出し化は §28.7 の基準に届かなかった（製品化せず、#4349）【実測】 |
| JS String Builtins | 未検証 | 本体は wasm-bindgen 0.2.128 を pin している（ベンチの計測は 0.2.127）。上流追従は §24 の方針に従う | 見送り | ブラウザ・wasm-bindgen の対応状況は本リポジトリに記録が無く、未検証。再評価は、wasm-bindgen が対応し、かつ静かな環境で境界呼び出しの減少を示せたとき |

## 3. 決定

### 3.1 DOM 所有権

フレームワークが作った DOM は、フレームワークだけが変える前提にします。

- 既定では、ライブ DOM の読み戻し・照合・自己修復・MutationObserver による外部変更の検知を行いません。
- 例外として、現行の `sync_attrs` が行う危険属性（イベントハンドラ属性・URL 属性・`srcset`）の自己修復は既定で残します。束縛した URL 属性・`srcset` は前回値と同じでも同値スキップせず、更新のたびに検証して書き戻します。行要素と親要素（リスト要素自身。現行は `sync_parent_attrs` 経由で同じ `sync_attrs` を通ります）に外部が付けた危険属性は、更新のたびに除去します。後者は行要素・親要素の属性の列挙（読み出し）を伴い、その費用は未計測です（#4366 で測ります）。危険属性以外の外部付与属性の除去は、opt-in に移します。ただし外部が付けた危険属性の除去は既定から外す決定です（保証範囲の縮小。#4437 のマージ時に発効し、それまでは現行どおり除去します。追補 #4432「REQ-1 の保証範囲の変更」）。
- これらは opt-in の feature に移します。旧経路は feature で残します（範囲は #4379・#4381 で決めます）。
- 行の同一性は、ライブ DOM の `data-key` ではなく、フレームワークが持つハンドル表で決めます。

### 3.2 コンパイル時テンプレートと `macro_rules!`

テンプレートの記述は `macro_rules!` で作り、外部依存は足しません（core の外部依存ゼロを守ります）。proc-macro が必要と分かった場合は、実装を止めて承認を待ちます。

### 3.3 束縛点の前回値比較と前回キー列の差分

持つのは、束縛点ごとの前回値・前回のキー列・ハンドル表だけです。依存グラフ・購読・自動追跡・木の差分は持ちません。signal・仮想 DOM とは別物である理由は非採用台帳 §3.27 に記録します。

### 3.4 REQ-1

保証範囲と静的テンプレートの扱いは §5 に書きます。

### 3.5 ハイドレーション

SSR の DOM を 1 回だけ検証して採用します。検証に失敗したら作り直します（fail-closed、#4377）。

SSR は `render_template` / `HtmlWriter::template` が `Template::html()` と同じ要素・子の並びで書きます（#4372）。`data-bind-*` 等の印は付けず、束縛点は `Binding::path()` で見つけます。パスがずれる 2 箇所だけを固定リテラルで補います。

- 空のテキスト束縛（空文字・値なし・NUL だけ）は空コメント `<!---->` を書き、後続の兄弟の添字を保ちます。CSR のハイドレーションは、テキスト束縛のパスにコメントがあれば空の Text ノードに置き換えます。親が `textarea` / `title` のときは空文字・値なしだけが対象で何も書かず、CSR は Text が無ければ作ります（RCDATA では NUL が U+FFFD になり Text が作られます）。
- `pre` / `textarea` / `listing` の先頭のテキスト束縛が `\n` か `\r` で始まるとき（CR は前処理で LF になるため。`pre` / `listing` では先頭の NUL を除いて判定）は、パーサが落とす先頭の LF の分だけ `\n` を 1 つ足します。

値中の CR・NUL はパーサが変換するため Text の内容が値と一致しないことがあります（子の位置は上の補正で保ちます）。#4377 の検証で不一致なら作り直します。

## 4. 脅威差分表

既定から外したときに失うものを、コードの棚卸しから作りました。PoC-2（`docs/spec/03-poc/security-threat-model/README.md`）の面は (a) メモリ安全、(b) サプライチェーン、(c) XSS 等の出力安全、(d) AI 生成コード検証です。

PoC-2 には、DOM clobbering・ブラウザ拡張・第三者スクリプトによる DOM 改変・MutationObserver の記述はありません。表の評価は、PoC-2 の (c) と「JS の範囲では通常の JS の脅威モデルが適用される」という境界の結論に結び付けた、本 ADR の判断です。

| # | 仕組み（現行） | 今防いでいるもの | 既定から外すと失うもの | PoC-2 の面 | 性質 | 残す対策 | opt-in feature | 等級 |
|---|---|---|---|---|---|---|---|---|
| 1 | `keyed_dom.rs` `KeyedListDom::sync_attrs`: イベントハンドラ属性・URL 属性・`srcset` を同値スキップせず毎 tick 検証して書き戻す | 外部が `javascript:` や `on*` を直接書いた値を同じ tick で戻す | 束縛した値の検証・書き戻しは失わない（既定で維持する。§3.1 の例外）。行要素に外部が付けた危険属性の除去は #4437 で既定から外す（追補 #4432 参照）。危険属性以外の外部付与属性の除去は opt-in に移す | (c) | 安全性（REQ-1） | 束縛した URL 属性・`srcset` を同値スキップせず毎回検証して書き戻す（#4374）。行要素に外部が付けた危険属性の除去は #4437 のマージまで維持する（以後は既定から除外、追補 #4432 参照）。CSP の推奨（ガイドは #4380） | 危険属性以外の除去を選べる | 【コード読解】 |
| 2 | `apply_keyed_list`: 親要素の属性を `new_list_node` に同期し（`sync_parent_attrs` 経由で `sync_attrs` を通る）、外部付与の属性を除去 | 外部付与の属性・hydrate 由来のドリフトの収束。親要素に外部が付けた危険属性の除去 | 危険属性以外の外部付与属性の除去とドリフト収束。親要素に外部が付けた危険属性の除去も #4437 で既定から外す（追補 #4432 参照）。それまでは既定で維持する（§3.1 の例外、行 1 と同じ） | (c) | 表示の完全性（危険属性の除去の部分は #4437 のマージまで安全性〔REQ-1〕として既定で維持） | 親要素に外部が付けた危険属性の除去は #4437 のマージまで既定で維持する（以後は既定から除外、追補 #4432 参照）。ハイドレーション時の 1 回の検証（#4377） | 危険属性以外の除去を選べる | 【コード読解】 |
| 3 | `child_list_watch.rs`: MutationObserver でコンテナ直下の `childList` と subtree の `data-key` 属性を監視（#4278） | 外部による行の追加・削除・並べ替え・キー書き換えの検知 | 以後の更新が表示と食い違う。ハンドルが切り離されたノードを指し続けうる | (c) | 表示の完全性 | 行の同一性はハンドル表で持つ | 検知を選べる | 【コード読解】 |
| 4 | テキストの外部改変（翻訳拡張などがテキストノードを置き換える） | 現行も subtree の `characterData` は監視していない | 同値スキップにより、置き換えられたノードが更新されないことがある | (c) | 可用性・表示の完全性 | 無し（現行も検知していない） | 無し | 【推測】 |
| 5 | 同値スキップ（前回値と同じなら書かない） | 現行も `class` 等は前回値キャッシュと比べてスキップする | 外部が変えた値は、新しい値が前回値と同じ間は戻らない（URL 属性・`srcset` を除く。行 1） | (c) | 表示の完全性 | 束縛した URL 属性・`srcset` は同値スキップしない | 旧挙動を選べる | 【コード読解】 |
| 6 | DOM clobbering・行の取り違え: 現行はライブ DOM を `data-key` で読む | 現行の fail-closed（キー重複の検知）が防ぐ範囲は未検証 | 失わない。ハンドル表で行を同定し DOM を引かないため、差し込まれた要素を行として扱う余地が減る（改善側） | (c) | 安全性 | ハンドル表。キー重複の fail-closed は維持する（#4375） | - | 【推測】 |
| 7 | ハイドレーションの不一致（SSR とのずれ、`raw_html` のオプトイン経由の混入） | 照合で収束させる | 照合による収束 | (c) | 表示の完全性 | 1 回の検証と作り直しで fail-closed にする（#4377）。同等かどうかは #4377 で確かめる | 旧挙動を選べる | 【推測】 |

行 1・行 2 の危険属性の自己修復（行要素・親要素）は、現行の `sync_attrs` が REQ-1 として保証しているため、既定から外しません。ただし外部が付けた危険属性の除去は、#4437 のマージ時に既定から外します（追補 #4432「REQ-1 の保証範囲の変更」）。既定から外すのは行 2（危険属性以外）〜5・7 の表示の完全性に関わる照合と検知です。失うものは隠さず、利用者が判断できるように、既定 off の影響として移行ガイド（#4380）に書きます。

残す対策は 4 つです。

- ハンドル表による行の同一性
- ハイドレーション時の 1 回の検証
- opt-in feature（旧経路）
- フレームワークが書く値の毎回の検証と、危険属性の自己修復（束縛した URL 属性・`srcset` の毎回の書き戻しと、行要素・親要素に外部が付けた危険属性の除去。後者は #4437 のマージ時に既定から外す。追補 #4432 参照）

## 5. REQ-1 と ADR-1 §3.4 の関係

衝突点があります。`keyed_dom.rs` の `sync_attrs` の rustdoc は、ライブ値の再検証をやめることを「REQ-1 既定エスケープの弱体化」と呼びます。ADR-1 §3.4 は REQ-1 を「譲らない層」に置いています。

決定として、REQ-1 の保証範囲を次のとおり定めます。

- 保証するのは、フレームワークが書き出す値です。SSR・SSG のエスケープ、CSR で HTML を解釈しない DOM API による書き込み、URL 属性の検証が含まれます。仕様の ESC-1〜ESC-4 もこの範囲です。
- 現行の `sync_attrs` が行う危険属性の自己修復（束縛した URL 属性・`srcset` の毎回の検証と書き戻し、行要素・親要素に外部が付けた危険属性の除去）も、REQ-1 の保証として既定で維持します（§3.1 の例外）。ただし外部が付けた危険属性の除去は保証から外す決定です（#4437 のマージ時に発効。追補 #4432「REQ-1 の保証範囲の変更」）。
- それ以外の、外部主体が書き換えたライブ DOM の照合と収束（危険属性以外の外部付与属性の除去・キーの検知等）は表示の完全性に関わるもので、opt-in の feature で残します。
- この決定で「譲らない層」は弱まりません。危険属性について現行の既定保証を縮めないためです。外部が付けた危険属性の除去を外すことはこの例外で、保証範囲の縮小です（追補 #4432「REQ-1 の保証範囲の変更」）。

静的テンプレートの扱いは次のとおりです。

- 静的部分の出どころは、マクロ引数に開発者が書いたリテラルだけです。実行時の文字列を受け付ける API は作りません（#4371・#4376 の `compile_fail` で示します）。
- 動的な値は `textContent`・`nodeValue`・`setAttribute` だけで書きます。実行時に組み立てた HTML 文字列は `innerHTML` に入れません。
- 要素名・属性名は許可リストで検証し、`on*`・`<script>`・`<style>` を静的部分に書けないようにします（#4371）。
- 静的属性値も、属性値の文脈から抜け出せないようにします（`"` 等はエスケープか拒否）。静的な URL 属性・`srcset` の値は、動的な値と同じ既存の検証（`fandhe_frontend_core` の `is_url_attr`・`is_safe_url`・`is_safe_srcset`）に通します。エスケープか拒否か、検証をどの段階で行うかは #4371 で決めます。本 ADR は不変条件だけを固定します。
- `<template>` へ HTML を入れるのは、コンパイル時定数による 1 回だけです。これは新しい HTML パースの入口であり、既存の「`set_inner_html` は `mount_initial` 1 箇所」の不変条件との関係を #4371 で整理します。
- 静的テキストのリテラルに `<` 等が含まれる場合（コンパイル時のエスケープか拒否か）は #4371 で決めます。本 ADR は不変条件だけを固定します。

ADR-1 の合否条件（旧実装との出力一致の差分テスト、全経路の XSS 回帰テスト）は、後続の #4372・#4376・#4379 で満たします。

`keyed_dom.rs` の rustdoc の「REQ-1 の弱体化」という表現は、危険属性の自己修復を既定で維持するため、本 ADR と矛盾しません。旧経路を opt-in へ移す #4379・#4381 では、この自己修復を既定側に残します。このうち外部が付けた危険属性の除去は、#4437 のマージ時に既定から外します（束縛した URL 属性・`srcset` の検証と書き戻しは残す。追補 #4432 参照）。ADR-1 の本文（決定内容）は変えず、冒頭のメタ情報に関連リンクだけを足します。

## 6. 意図的非採用との関係

束縛点ごとの前回値比較は、signal（§3.4）・仮想 DOM（§3.1）とは別物です。理由と再評価トリガーは非採用台帳 §3.27 に記録します。`coding-rust.md` が求める評価軸 4 項目の評価は次のとおりです。

| 評価軸 | 評価 |
|---|---|
| 明示性 | 比較は束縛点が自分の前回値とだけ行う。暗黙の依存追跡が無い |
| 決定性 | 同じ入力と前回値から同じ書き込みが決まる。スケジューリングが無い |
| 機械検証可能性 | 書き込み回数を DOM 呼び出し計数で検証できる（ADR-2） |
| コンテキスト消費 | 状態は束縛点ごとの前回値・キー列・ハンドル表に閉じる。木の差分の理解が要らない |

## 7. 仕様との関係

`docs/spec/` は編集しません。文言の変更が要る候補は次のとおりで、#4369 へのコメントとして記録します。

- ESC-4 / DOMB-1: テキスト更新を `set_text_content` に固定しています。新方式はテキストノードの `nodeValue` にも書きます。どちらも HTML を解釈せず、安全性の根拠は同じです。文言は広げる必要があります。
- DOMB の束縛点: `data-bind-*` 4 種と子の `data-key` 必須を固定しています。新方式は雛形上のパスで束縛点を解決します。ハイドレーション用の印は付けないと #4372 で決めました（§3.5）。
- DOMB の DOM 変異: 4 種別（textContent・setAttribute・classList・keyed list）に限定しています。新方式は、コンパイル時定数の `<template>` の 1 回のパースと `cloneNode`、`insertBefore` による移動、`textContent` の消去 1 回による全消去を加えます。
- DOMB-3: キー重複の fail-closed は維持するため、変更は不要の見込みです。

コメント: <https://github.com/Fandhe-AI/fandhe-frontend/issues/4369#issuecomment-7679912296>

## 8. 結果

- 後続は #4370〜#4381 が担います（テンプレートマクロ、keyed の差分、ハイドレーションの検証、既定の切り替え、移行ガイド）。
- 破壊的変更を許可します。旧経路は feature で残します（範囲は #4379・#4381）。
- 計測結果は、本 ADR の執筆時点で perf レポートに #4366・#4368 の節が無いため、未計測です（#4366・#4368 で測ります）。数値は作りません。
- 本 ADR は外部依存を足しません（proc-macro・syn は使いません）。

## 9. 確信度・見直す条件

確信度は中です。方針の根拠はコード読解と §29.8 の実測で、転換後の効果は未計測のためです。

- #4368 の判定が「不採用」なら、本 ADR を改訂します。
- #4378 の再計測が基準を満たさなければ、既定の切り替え（#4379）を行いません。
- 既定から外した照合・検知（脅威差分表の行 2〜5・7）が表示の完全性を超えて安全性に関わる事例が出たら、再評価します。

## 追補: #4371 の決定（`template!` と静的 HTML 定数・束縛点）

§5 が #4371 に委ねた 4 点を次のとおり決めました。実装は `crates/core/src/template.rs` と `template/build.rs` です。

1. **静的属性値**: 拒否せずエスケープします。`escape_html`（Strict）と同一の規則で書き出し、属性値の文脈から抜けられません。
2. **静的テキストの `<` 等**: 同じくエスケープします。
3. **URL の検証段階**
   - 静的な URL 属性・`srcset` はコンパイル時に検証し、不合格はコンパイルエラーです。コンパイル時の検証は `is_safe_url` より厳しい部分集合です（非 ASCII・制御文字・空白を含む値を拒否します）。
   - 束縛した URL 属性は、属性名から種類が自動で `UrlAttr` になります。束縛へ値を書く入口は `Binding::checked`（`is_safe_url` / `is_safe_srcset`）だけで、戻り値の `BoundValue<'b, 'v>`（検証元の `&Binding` と値を不可分に持つ。フィールド非公開、専用の子モジュールの検証以外では作れない）を受ける形にして、検証を通さない値や別の束縛向けの値を書けないようにします。CSR ランタイム（#4374）と SSR 描画（#4372）の書き込み関数は `&str` ではなく `BoundValue` だけを受け、書き込み先（パス・属性名・種別）は `BoundValue::binding()` から取ります（別の `Binding` を併用しません）。`srcdoc` は束縛できません。`style` は束縛できますが値は検証しないため、インライン CSS を許さない CSP を前提にします。
4. **`<template>` のパースと `set_inner_html` の不変条件**: core は `Template::html()` だけを提供し、DOM API は呼びません。`Template` は記述木だけを入力に取る隠し API からしか作れません（生成済み HTML を受ける口がありません）。#4374 が新しいパース入口を作るときは、受け取る型を `Template` に限り、wasm-client の不変条件へ追記します。

パス保存規則: 束縛点のパスは記述木の子インデックスと `<template>` パース後の DOM の子インデックスが一致する前提です。隣り合うテキスト・空テキスト・`table>tr`・`p>div`・暗黙に閉じる組（`rp>rp` 等）・`textarea`/`title` の子要素といったパーサ再構成・`pre` 先頭改行・静的テキストと静的属性値の CR と NUL・深さ 16 超を拒否します。`a`・`button`・`form`・`nobr`・見出しは子孫全体で同名（見出しは見出し同士）を拒否し、`p` の子孫では `p` を閉じる要素群、`li`・`dd`・`dt` の子孫では同種要素（`ul`/`ol`/`menu`/`dir`・`dl` を挟めば可）を拒否します。祖先の集合で判定するため、パーサが実際には付け替えない並び（`a>table>td>a` 等）も保守的に拒否します。`select` の子は `option`・`optgroup`、`optgroup` の子は `option`、`option` の子はテキストだけです（customizable select の対応有無で結果が変わるため）。文書全体に効く `base`・`meta`・`link` と、`script`・`style`・`iframe`・`object`・`embed`・`applet`・`portal`・`fencedframe` 等は静的テンプレートに書けません。上記以外のパーサ補正（`<template>` 文脈のドキュメントモード依存の挙動等）は既知の制限で、実パースとの一致は #4374 の wasm テストで確かめます。

## 追補: #4374 の決定（`fandhe-frontend-wasm-client` の template ランタイム）

- HTML のパース入口は `ParsedTemplate::new` の 1 か所で、入力は core の `Template::html()` だけ。実行時の文字列を受ける API は作らない。パースは雛形ごとに 1 回で、以後は `cloneNode(true)` で複製する。
- 束縛点への書き込みは `BoundValue` を受ける `TemplateInstance::set` だけ。テキストは `nodeValue`、属性は `setAttribute` で書く。DOM は読み戻さず、前回値は Rust 側が持つ。
- 同値スキップはテキストと通常の属性だけに適用する。URL 属性（`href`・`src`・`srcset` 等）は §3.1 のとおり同値でも毎回書き戻す。
- 検証不合格の URL は `TemplateInstance::clear` で属性ごと外す（SSR が不合格の URL 属性を出力しないのと同じ扱い）。
- 書き込み先の束縛点は `Binding` の値の等価で探す。見つからなければ `Err` で DOM は変えない。path の解決失敗や種別の不一致も `Err`（fail-closed）。
- 範囲外: 行要素と親要素に外部が付けた危険属性の除去（§3.1 の例外）は DOM の読み出しを伴うため本 issue では扱わない。keyed の差分は #4375、XSS 回帰の網羅は #4376、wasm-full への配線とハイドレーションは #4377。

## 追補: #4375 の決定（`fandhe-frontend-wasm-client` の keyed 一覧更新）

- 差分は前回のキー列と行ハンドル（`TemplateInstance`）の表だけで決める。コンテナ・接続済みの行・その子孫に対する読み出し API（`firstChild`・`nextSibling`・`childNodes`・`textContent`・`getAttribute`・`querySelector*` 等）と MutationObserver を一覧更新の経路で使わない。例外は新規行の実体化（`ParsedTemplate::instantiate`）が複製直後の未接続ノードを辿ることだけ。
- キーは文字列。件数・総バイト数の上限、空キー、重複は core の `keyed_list` と同じ順序・同じ `KeyedListError` で拒否する（`KeyHashCollision` は返らない）。重複判定は整列済み `Vec` で行い、`HashMap` を使わない。検証は DOM に触れる前に行い、不合格なら DOM も状態も変えない。
- 高速経路は、空から N 件・先頭/末尾/中間への連続挿入・全消去（`textContent` の消去 1 回）・同順（構造の操作 0 回）・swap（移動 2 回）・remove・前回のキーが 1 つも残らない全置換。それ以外は最長増加部分列で動かさない行を決め、残りを `insertBefore` で動かす。
- 新規行は連続区間ごとに 1 回で挿入する。高速経路では新規行全体が 1 つの `DocumentFragment` になり、一般の場合は挿入位置が分かれるため区間ごとになる。長さ 1 の区間は fragment を作らず直接挿入する。
- 検証後に DOM 操作や `fill` が失敗したら、読み戻して直せないためコンテナを `textContent` の消去で空にし、キー列と行の表も空へ戻す（fail-closed）。次の `update` は空から作り直す。
- 行の値は `TemplateInstance::set(BoundValue)` だけで書く。`&str` を DOM へ直接書く口は作らない。
- 範囲外: 行要素・親要素に外部が付けた危険属性の除去（属性の読み出しを伴う。既定経路を切り替える #4377/#4379 の前に担当を決める）、wasm-full への配線（#4377）、XSS 回帰の網羅（#4376）。

## 追補: #4377 の決定（`owned-dom` feature による wasm-full への配線）

- wasm-full に opt-in の feature `owned-dom`（既定 off）を足し、`owned_dom::OwnedRuntime`（mount・hydrate）で配線する。`default`・`WASM_DIST_FEATURES`・既存の `Runtime` は変えない。
- イベントは既存の `events::wire_events` をルートへ 1 回だけ呼ぶ。更新は全束縛点を前回値と比べ、一覧は前回のキー列と差分を取る。
- ハイドレーションは `ParsedTemplate::adopt` で行う。期待する木を未接続で作って値を書き、SSR の根と `isEqualNode` で比べる（束縛点だけでなく部分木全体の等価）。比べる前に、core のハイドレーション契約が定める 2 種の補正（テキスト束縛の空コメントを空の Text へ置換、`textarea`/`title` の空の Text 追加）だけ SSR 側へ当てる。不一致なら `Ok(None)` で、領域を作り直す。一覧は `TemplateList::from_adopted` が件数と子の並びを 1 回だけ読み出して確かめ、1 行でも不一致なら一覧全体を作り直す。
- `TemplateInstance::clear` は冪等にした。属性は前回値が無ければ DOM を呼ばず、テキストは前回値が空なら書かない。URL 属性は §3.1 の自己修復のため毎回外す。
- §3.1 の例外（外部が付けた危険属性の除去）は wasm-full が担う。更新の最後に、一覧のコンテナ・各行のルート・Single のルートの `on*`・危険な URL・不正な `srcset` を外す。それ以外の外部付与属性の照合・`MutationObserver` は持たない（既定経路側の範囲は #4379・#4381 で決める）。読み出しの費用は #4378 の計測に含める。
- 制限: 領域の入れ子は不可（core の SSR がテンプレート内へ行を差し込めない）。値中の CR・NUL は作り直しになる。

## 追補: #4400 の決定

- `owned-dom` を wasm-full の `default` に加えた（加算のみ。`--no-default-features` / `--all-features` とも成立）。
- 従来の `Runtime` の keyed 照合・自己修復・読み戻し・ChildListWatch は feature で切り離さない。既定 on の配線（layout-animation・stagger・drag-gesture・presence）が keyed 経路上にあり、`OwnedRuntime` は `events::wire_events` 以外を配線せず、`AppState` は `OwnedView` を持たないため。切り離しには配線の移設か keyed 差分への置換が要る。
- 受け入れ条件からの逸脱: #4400 の決定事項「自己修復・読み戻し・MutationObserver は既定から外し opt-in にする」は本 issue では満たさない（`Runtime` 側の照合・自己修復・読み戻し・ChildListWatch は既定 on のまま）。追跡先は起票候補（未起票、起票にはユーザー承認が要る）「`Runtime` の keyed 照合・自己修復・読み戻し・ChildListWatch を opt-in feature へ切り離す（既定 on の配線の移設を含む）」とする。#4402 で旧経路を削除する際もこの点を確認すること。
- §3.1 の例外（危険属性の除去）は既定で維持する。
- dist-server の最小構成には加えない（`owned_dom` に wasm-bindgen エクスポートが無く配布物が変わらない）。

## 追補: #4402 の決定

- 旧 keyed 照合経路（`apply_keyed_list_core` 系・`keyed_apply`・`keyed_dom`・`child_list_watch`）は削除しない。#4400 の追補どおり既定 on の配線（layout-animation・stagger・drag-gesture・presence）が keyed 経路上にあり、`OwnedRuntime` は `events::wire_events` しか配線せず、`AppState` も `OwnedView` を持たないため。
- `Runtime` の `apply_keyed_list` / `apply_keyed_list_with_previous` 呼び出しは feature ゲートを持たず、dist-server の配布 WASM と `bench/jfb/fandhe` もこの経路を通る。wasm-client の keyed 系公開 API は製品コードから使われており、`docs/guides/csr-runtime-migration.md` §1・§2 は `Runtime`・`AppState`・`hydrate`・`mount_csr` を常に使えると約束している。
- 撤去の前提条件: 既定 on の配線群を `OwnedRuntime` へ移すこと、`AppState` と dist-server の配布エントリを `OwnedView` に対応させること、移行の手引き §1・§2 の約束を改訂すること。追跡先は起票候補（未起票、起票にはユーザー承認が要る）「`Runtime` の配線を `OwnedRuntime` へ移し、旧 keyed 照合経路を削除する」。#4400 の起票候補と統合して扱える。
- bench の `fandhe-legacy`（`legacy-api`・`legacy.rs`・`stage_counter.rs`）は、出荷が続く keyed 経路を同一ハーネスで測る唯一の構成のため残す。撤去は旧経路を製品から外すときに行う。
- 配布サイズの差分は `docs/reports/perf-baseline-2026-12.md` §39 に記録した。

## 追補: #4421 の決定

- View Transition 付きの反映は、`with_view_transition` のコールバック内で `refresh_shared()`（差分反映）を呼ぶ形にした。`view()` の木から作り直す経路は持たないため、旧 `view_transition_swap` は移植しない。状態はコールバックの実行時に読む。
- 公開位置は `Refresher` と `OwnedRuntime`（委譲）。feature ゲートは旧 API と同じ（`view-transitions` / `view-transition-preset`）。
- `rerender` は作らない。領域とテンプレートはコンパイル時定数で、出力はすべて束縛点と一覧から導かれ、`refresh()` が毎回すべてを前回値と比べるため、構造フォールバックが要らない。DOM の作り直しが要るのは外部が DOM を書き換えた後の修復だけで、これは自己修復を持たない方針（外部の DOM 操作に関与しない）に反する。構造が変わる画面は `Region::List` か領域ごとの値で表す。
- layout-animation・shared-layout との連携（`assign_transition_names`、`is_real_vt` による FLIP の切り替え）は #4426 で扱う。

## 追補: #4432 の決定（`AppState` を新しいランタイムへ載せるときの SSR 側の契約差）

### 位置付け・前提

- Phase 12（#4411）で旧 `Runtime` と旧 keyed 照合経路を削除するには、参照コンポーネント `AppState`（`crates/interactive/src/lib.rs`）を `OwnedRuntime`（`crates/wasm-full/src/owned_dom.rs`）で描画・ハイドレーションできる必要がある。本追補は SSR 側の契約差と方式を決める記録で、コードは変えない。実装は #4433・#4434・#4435・#4441・#4442 が担う。
- 本方式は外部が付けた属性の除去（`strip_dangerous_attrs`）に頼らない。ハイドレーション時の 1 回だけの検証と作り直しは、フレームワーク自身の SSR 出力を採用できるかの判定であり、外部変更の自己修復ではない。

### REQ-1 の保証範囲の変更（契約変更）

- 決定: 行要素・親要素に外部が付けた危険属性の除去（`strip_dangerous_attrs`）を既定から外す（ユーザー判断 2026-12-15。除去は利用者が意図して付けた属性まで消してしまうため）。これは §3.1 の例外・§4 行 1・行 2・§5 の 2 項目めが既定で維持するとした項目を保証から外す、**保証範囲の縮小**である。§5 の「譲らない層は弱まらない」は、この項目については成り立たない。`coding-rust.md` の「既定エスケープを弱めない」に対する明示の例外として扱う。
- 発効の時期: 決定は確定しているが、発効するのは除去のコードを消す #4437 のマージ時である。それまでは現行どおり除去する（本追補はコードを変えない）。`docs/guides/wasm-full-features.md` §15.3 など現行の挙動を書いた利用者向けガイドの書き換えと、除去のコード・除去を確かめるテストの削除は #4437 が行う。
- 縮小後の REQ-1 の保証は「フレームワークが書く値」に限る。外部主体（利用者のスクリプト・拡張機能等）がハイドレーション後のライブ DOM へ直接付けた `on*` 属性や `javascript:` URL を、フレームワークは除去も検知もしない（ハイドレーション時の 1 回の検証を除く）。
- 縮小を受け入れる根拠（脅威モデル）:
  - ハイドレーション後のライブ DOM へ属性を書けるのは、同じページでスクリプトを実行できる主体か拡張機能である（PoC-2 の面 (c)、§4 の表）。この主体は除去の対象外の要素や `innerHTML` で同じことができ、除去が及ぶのは行要素・親要素（`OwnedRuntime` では一覧のコンテナ・各行のルート・Single のルートの 3 種）だけだった。除去はこの主体を封じ込めていない。
  - 信頼できない入力がフレームワーク経由で危険な属性になる経路は、下の機構が書き込みの時点で塞ぐ。除去を外しても、この経路は増えない。
  - ハイドレーション前に SSR の出力へ差し込まれた属性・子要素は、ハイドレーション時の部分木の等価検証（`isEqualNode`）で不一致となり、領域を作り直す（`docs/guides/wasm-full-features.md` §15.2）。
- 更新経路でフレームワークが危険な属性を書かないことは、次の機構で担保する（いずれも既存で、弱めない）:
  - 雛形の静的部分: `template!` が `on*` 属性・危険な URL・不正な `srcset` の静的値をコンパイル時に拒否する（`crates/core/src/template.rs`）。束縛点の属性名も雛形のリテラルで固定され、実行時に属性名は増えない。
  - 束縛点への書き込み: `BoundValue` の検証に加え、属性 sink の直前で属性名による判定（`on*`・危険な URL・不正な `srcset` の拒否、`crates/wasm-client/src/template_dom.rs` の `is_attr_write_rejected`）を通る。束縛した URL 属性・`srcset` の検証は縮小の対象外で、既定で維持する。
  - テキストと SSR: 既定エスケープ（REQ-1）と `HtmlWriter` の Strict エスケープ。ハイドレーションは部分木の等価を検証し、一致しなければ作り直す。
- 移行時の影響: #4437 のマージ後は、外部のスクリプトや拡張機能が行要素・親要素に付けた `on*` 属性・危険な URL・不正な `srcset` が残る。利用者が意図して付けた属性（`data-*` 以外の独自属性を含む）も消されなくなる。この自動除去に依存していた利用者は、CSP（`script-src` に `'unsafe-inline'` を含めず、インラインのイベントハンドラと `javascript:` URL の実行を禁じる）と、自身の DOM 操作で信頼できない値を `on*` 属性・URL 属性へ書かないことで代える。
- `docs/policy/attribute-output-policy.md` はフレームワークが書き出す値の検証（URL スキーム・`on*` 属性）だけを定めており、外部が付けた属性の除去は元から保証に含めていない。同書には適用範囲の注記と本節への参照を足す。
- 既定エスケープ（REQ-1）、`BoundValue` 経由の書き込み、フレームワークが書く URL・属性値の検証は弱めない。

### 現状（契約差）

【コード読解】origin/main 9918eebc1 時点。

- 呼び出し元:
  - server・app・dist-server のソースに `render_for_hydration` の呼び出し元は無い。app の `data-hydrate`（いいねボタン）と `wire_hydrate` は `Hydrate` trait とは別系統。dist-server が配るのは `entry.rs` の `mount` / `hydrate`（`Runtime<AppState>`）を含む wasm と `static/wasm-full-init.js` だけで、`AppState` の SSR は配っていない。
  - `examples/interactive-view-transitions/src/main.rs` の `write_ssr_html` は `render_for_hydration(state)` を他の `Node` と合成して `page_shell` へ渡す。同梱コピー `crates/cli/embedded-examples/interactive-view-transitions/` はバイト一致をドリフトテストが固定する。
  - headless-ui・pre-styled-ui の `render_for_hydration` は各部品自身の `Hydrate` 実装向けで `AppState` ではないため影響しない。wasm-thin と xtask の bench は `AppState::view()` を使い続ける。wasm-full のテスト約 20 ファイルが `Runtime<AppState>` と `view()` の印に依存する。
- 契約差:
  1. 出力の型: `render_for_hydration` は `Node` を返し合成できた。テンプレートの SSR（`HtmlWriter::template` / `render_template`）は `String` で、`Node` 木へは `raw_html` 無しに入れられない。受け皿は `Document::render_body`（`crates/app/src/document.rs`）で、`w.node` と `w.template` を混ぜて書ける。
  2. 印: 旧 SSR は `data-bind-text`・`data-bind-attr`・`data-bind-list`・各行の `data-key` を出した。新 SSR は印を出さず、束縛点はパスで見つける。行のキーは DOM に無く Rust 側の `row_key` が持つ。
  3. 領域の骨格: `OwnedRuntime` はコンテナを `get_element_by_id`（`resolve_containers`）で探し、無ければ `mount` でも `Err`。旧 `Runtime::mount` は空の `div` に view 全体を描けた。コンテナ id は `&'static str` なので 1 ページに置ける `AppState` は 1 つ（旧 view も固定 id で同じ制約）。
  4. 領域の数と形: `Region::Single` のコンテナは子を 1 つだけ持てる（`adopt_single`）。カウンターとフォームは 1 つの雛形の根の下へまとめ、一覧は `Region::List` の別コンテナにする。領域の入れ子は拒否される。
  5. 状態の復元: `OwnedRuntime::hydrate` は状態を受け取るだけで `data-hydrate-*` を読まない。旧 `Runtime::hydrate` は `read_hydration_attrs` → `restore_state` を内部で行い、`Err` なら初期状態で再描画した。
  6. `input` の live value: `TemplateInstance::set`（`crates/wasm-client/src/template_dom.rs`）は属性束縛を `set_attribute` でしか書かない。旧 `binding_dom.rs` は `set_value` も呼んでいた。新経路では、入力後に `draft` を空にしても表示が消えない。
  7. 入れ子: `AppState` に入れ子の field は無い。旧経路の入れ子 keyed list はテスト用の `NestedListState`（`crates/wasm-full/tests/keyed_nested_cache_invalidation_browser.rs`）でだけ確かめられ、製品コードに入れ子の keyed list は無い。`OwnedRuntime` は領域の入れ子を拒否し、core の SSR は雛形の中へ行を差し込めない（#4377 の制限）。
  8. orphan rule: `OwnedView` / `Region` は wasm-full、`AppState` は interactive にあり、interactive は wasm-full に依存できない。`impl OwnedView for AppState` は wasm-full に置くしかない（wasm-client の `impl BindingSource for AppState` と同じ形）。

### 検討した案と決定

#### SSR の形

| 案 | 内容 | 採否と理由 |
|---|---|---|
| a | interactive に `HtmlWriter` へ書く SSR 関数を足す（仮称 `AppState::write_owned_for_hydration`、`Result<(), TemplateValueError>`） | 採用。既定エスケープと `BoundValue` の経路だけで書け、`raw_html` も core の変更も要らない |
| b | `Node` の view を残し、テンプレートの SSR とのバイト一致をテストで縛る | 不採用。雛形の出力を入れる口が無く、同じ画面を 2 通りに書いて手で揃え続けることになる |
| c | core の `Node` に雛形用 variant を足す | 不採用。公開 enum の破壊的変更で `render` の全経路へ波及し、本 issue の範囲を超える |

決定:
- ルート要素・2 つのコンテナ・雛形を `HtmlWriter::element` と `w.template` で書く。`data-hydrate-*` の属性名は `&'static str` の定数にし、#4433 でその属性列が `Hydrate::hydration_attrs()` と一致することをテストで固定する。
- `page_shell(Node)` を使う呼び出し元は `Document::render_body` へ移る。エラーは panic せず `Result` で返し、メッセージに状態値を含めない。

#### DOM の形（名前は #4433 で確定）

- ルート要素（例 `id="interactive-root"`）は `data-testid` と `data-hydrate-*` を持つ。領域のコンテナではないので `isEqualNode` の対象外。
- `Region::Single` のコンテナ直下に、旧 view のカウンター区画とフォーム区画をまとめた雛形の根を 1 つ置く。`Region::List` のコンテナ（`ul`）の子に行の雛形（`li`、`text` 束縛、`data-action="remove_item"` と `data-payload` 束縛のボタン）を並べる。
- `data-testid`・`data-action` の値は旧 view と同じにする。`data-bind-*`・`data-key` は出さない。`input` は `id="draft-input"` を保ち `value` を束縛する。

#### 置き場所

- interactive: 雛形の `pub const`、コンテナ id とルート id の定数、値の対応（Single の束縛点の値・行数・行のキー・行の束縛点の値）、SSR 関数。
- wasm-full: `impl OwnedView for AppState` のみ（orphan rule）。`REGIONS` は interactive の定数を参照し、各メソッドは委譲するだけにする。雛形・値の対応・コンテナ id の定義は interactive の 1 か所になる。

#### 既存経路との共存

- #4433 は加算のみ。`Component::view()`、`render_for_hydration`、`Hydrate`、`DirtyTracked`、`BindingSource` 実装、`Runtime<AppState>` を使う既存テストは残す（旧 `Runtime` は #4438 まで残る。wasm-thin と bench は今後も `view()` を使う）。
- `view()` と雛形は構造が違うのでバイト一致は縛らない。代わりに両方が出す `data-action` 名と `data-testid` の集合の一致を native テストで固定する。

#### CSR の骨格（コンテナを誰が作るか）

| 案 | 内容 | 採否と理由 |
|---|---|---|
| a | wasm-full の `AppState` 用 glue が、コンテナが無いときにルートの子を空にし、`createElement`・`setAttribute`（名前も値も定数。HTML のパース無し）で骨格を作ってから `mount` する | 採用。`OwnedRuntime` の公開 API を変えず、利用者の入力が骨格へ入る経路が無い |
| b | `OwnedRuntime::mount` が無いコンテナを自動で作る | 不採用。`Region` にタグ名・属性の情報が無く API を広げる |
| c | ホスト HTML に骨格を書くよう利用者へ求める | 不採用。`mount("app")` の 1 行 glue が壊れる |

SSR の骨格と CSR の骨格の一致は、「同じ状態で `mount` した DOM と SSR を `hydrate` した DOM が `isEqualNode` で等しい」ブラウザテスト（#4433）で縛る。

#### 状態の復元とハイドレーション状態の形式

- 流れ（`entry.rs` の切り替えは #4435）: ルートの `read_hydration_attrs` → `restore_state::<AppState>`。`Ok` なら `OwnedRuntime::hydrate` に復元した状態を渡し、検証に通らない領域は作り直す。`Err`、またはコンテナが無く `hydrate` が `Err` の場合（旧 SSR の形など）は骨格を作り直して `mount` する（状態は復元できていればそれ、できなければ `AppState::new()`）。復元付き hydrate を `OwnedRuntime` 側へ足すかは #4435 が判断する（既定は呼び出し側。wasm-full-features §15.1 と一致）。
- **形式は変えない**。属性名規約 `data-hydrate-<field>`・codec（`encode_list` / `decode_list`）・置き場所（ルート要素）・フィールド集合（`counter` / `draft` / `items` / `item-ids`）は同じで、`docs/api/hydration-state-format.md` は変更不要。
- 形式の外で変わる点: 行のキーを運ぶのは `data-hydrate-item-ids` だけになる（旧経路は `data-key` も運んだ）。`item-ids` が不正なときは従来どおり `0..n` で振り直し、行の `data-payload` が SSR と一致しなくなるので一覧を作り直す（fail-closed）。同書 §8.1 の出力経路の記述は #4442 で改訂する（新経路も `HtmlWriter::element` の Strict エスケープを通る）。
- `data-hydrate-*` は改ざんされうる入力として扱う。復元は `Result` で行い、復元した値も書き込み時に `BoundValue` の検証を通る。

#### `input` の live value

- 既定案: `TemplateInstance::set` で `input` の `value` 属性束縛を、属性に加えて live value プロパティにも書く。前回値と違うときだけ書き、DOM は読み戻さない。IME 変換中の挙動は #4433 のブラウザテストで確かめる。実装は wasm-client の版上げを伴う。
- 不採用: `AppState` 専用の反映後フック。他の `OwnedView` 利用者に同じ不具合が残る。

#### 入れ子（#4434 が届けるもの）

| 案 | 内容 | 採否と理由 |
|---|---|---|
| A | 非対応のまま制限を文書化し旧テストを削除する | 不採用。旧経路で動いていた機能を利用者の判断なしに落とす |
| B | 1 段だけ、List 領域の行の雛形が子一覧の置き場を 1 つ持てるようにする | 採用。子一覧は親の行の実体が所有し、「DOM は持ち主だけが書く」を崩さない |
| C | 親子を複合キーで 1 つの一覧へ平らにする | 不採用。入れ子の `ul` が無くなり意味構造が変わる |
| D | 領域の入れ子を許す | 不採用。部分木の等価検証と所有の境界が重なる |

案 B の要点（実装は #4434）:
- core: `template!` に子一覧の置き場の記法を足す（印は SSR にも DOM にも出さない）。SSR は置き場の位置で子の行を `w.template` で書く口を持つ。深さは 1 で、子の行に置き場があれば拒否する。
- wasm-client: 行の実体が置き場の要素を返し、行ごとに `TemplateList` を持つ。wasm-full: `Region` と `OwnedView` に子一覧の定義を足す（破壊的変更のため minor で版上げ）。
- ハイドレーションは子の行を含む部分木全体の等価を 1 回だけ検証し、不一致なら一覧全体を作り直す。子一覧ごとに `keyed_list` と同じ上限をかけ、総行数の上限も #4434 で決める（DoS 対策）。子一覧へのアニメーションのフックは当面範囲外。
- `AppState` に入れ子の field は足さない（形式に入れ子の符号化が要り、REQ-11 のワークロードも変わるため）。#4434 の受け入れ条件の「入れ子の field を持つ `AppState`」は「`OwnedView` を実装した状態型」と読み、`NestedListState` 相当のテスト用状態型で確かめる。

### 後続 issue への引き継ぎ

| issue | 内容 |
|---|---|
| #4433 | SSR 関数・雛形・`impl OwnedView for AppState`・CSR の骨格・`input` の live value の実装と、SSR → hydrate で作り直しが起きないことのブラウザテスト |
| #4434 | 入れ子（案 B）の実装 |
| #4435 | 状態の復元の流れでの `entry.rs` の切り替えと `static/wasm-full-init.js` のルート id |
| #4441 | example と同梱コピーを `Document::render_body` と新しい SSR 関数へ移す（layout-animation・stagger は #4426・#4427 の完了が前提） |
| #4442 | `hydration-state-format.md` §8.1 と移行ガイド §1・§2 の改訂 |
