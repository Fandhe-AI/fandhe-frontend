# ADR-4: 連続する新規行を、固定機能の JS 関数 1 つで一括して作る

- 位置付け: 世界最速化ツリー #4181 / Phase 19 #4571 / 本 issue #4582。§2 の行の複製・記録・受け渡しは #4594 で改めた（決定の範囲と安全性の保証は変えない）
- 決定日: 2026-12-20
- 状態: 採用（オーナー承認済み。#4582 の決定事項）
- 関連: ADR-3 [`csr-dom-ownership-model.md`](csr-dom-ownership-model.md) §2、[`unsafe-boundary.md`](../policy/unsafe-boundary.md)、[`opt-in-thin-js-glue.md`](opt-in-thin-js-glue.md)、計測 [§65](../reports/perf-baseline-2026-12-create-rows-split.md)

## 1. 文脈

CSR の create は、行ごとに `cloneNode`・走査・`nodeValue` の書き込みで WASM と JS の境界を何度も越えます。ADR-3 §2 は「JS 命令列インタプリタ」を、WASM-3 の予算（グルー JS 10 行）と、Rust の既定エスケープの保証が JS に及ばないことを理由に採らないとし、採る場合は別の ADR が要るとしました。

§65 の計測では、新規行だけを 1 回の JS 呼び出しで作ると、create（op + layout）が中央値で 0.438 ms 短くなり（15 対すべて）、update・clear に悪化はありませんでした。既存行も同じ仕組みへ通した §63 の試作は、update が遅くなったため採っていません。

## 2. 決定

- 2 件以上続く新規行で、行の雛形の束縛がすべて `Text`・置き場なしで、雛形のどこにも `<form>` がない場合だけ、`fw_build_rows`（`crates/wasm-client/src/row_batch.rs` の `inline_js`）で一括して作ります。それ以外の行、既存行の更新、ハイドレーションで引き継いだ行は、今までの経路のまま変えません。ハイドレーションで引き継げず作り直す行は、新規行として扱います
- `fw_build_rows` は汎用の命令列を実行しません。できるのは、検証済みの雛形の複製、あらかじめ計算した道順の走査、`Text` の `nodeValue` への書き込み、fragment への追加だけです。命令の種類を増やすこと、属性・URL・HTML を書く機能を足すことは、この ADR の範囲に含みません
- 行の複製は、雛形の行 1 つを入れた fragment を自分自身へ複製して追加する倍々の複製で増やします（端数は 1 行ずつ足します）。呼び出しは行数に比例せず、行数の対数に比例します。複製は雛形と同じ文書の上で行うので、カスタム要素の生成も画像の読み込みも始まりません。値を書いた後に、行を 1 つの fragment として移します。`<form>` を含む雛形（根でも内側でも）は、中の部品の `name`・`id` が `form` の `ownerDocument`・`nextSibling` などを隠し、複製とたどりが別の node に着くので、対象に含めず 1 行ずつの経路に残します。判定は雛形の HTML に `<form>`・`<form ` を含むかで、雛形ごとに 1 回です（`<` は本文・属性値でエスケープされるので、タグの開始だけに当たります）。1 行ずつの経路・ハイドレーション・一覧の照合は、`form` を含む雛形に限り、`Node.prototype`・`Element.prototype` の getter・メソッド（`firstChild`・`nextSibling`・`tagName`・`isSameNode`・`isEqualNode`・`remove`。置き場が `form` のときは `insertBefore`・`appendChild`・`replaceChild` も）を対象を receiver にして呼びます（`crates/wasm-client/src/form_safe.rs`。wasm-bindgen の `final`）。部品の名前が `firstChild`・`nextSibling`・`tagName`・`remove` などを隠しても正しい node に着き、走査は失敗しません（文書のメソッド `createTreeWalker` に頼らないので、ページに `<form name="createTreeWalker">` があっても同じです）。空の `textarea`・`title` へ空の Text を補う判定も、`form` の有無にかかわらず行います。`form` を含まない雛形の走査・除去・照合は変えません。wasm-full の祖先の探索は `crates/wasm-full/src/form_safe.rs` の `parent_element` を通します。`Node.prototype` の `parentElement` getter を対象を receiver にして呼ぶ（wasm-bindgen の `final`）ので、部品が `parentElement`・`contains` を隠しても、部品が 2 つ（`RadioNodeList`）でも、`form=` つきの `fieldset` があっても、`Element.parentElement` と同じ親が返ります（切り離された木・`shadow root` 直下・文書直下は `None`）。`form` を越えても探索は続きます。無効・読み取り専用・境界の判定が祖先方向に辿る要素（利用者の `form` を含みうる）への `getAttribute`・`hasAttribute`・`tagName`・`matches` も、同じ `form_safe.rs` の `get_attribute`・`has_attribute`・`tag_name`・`matches` を通します（`Element.prototype` の関数・getter を対象を receiver にして呼ぶ、wasm-bindgen の `final`）。読み取り専用の抑止を行うリスナーの範囲確認は `contains`（`Node.prototype`）も同じ `form_safe.rs` を通します。部品の `name`・`id` がこれらを隠しても（部品が 2 つの `RadioNodeList` でも）、判定は例外で途中終了せず、読み取り専用などの抑止は効きます。要素の同一性は `isSameNode` ではなく `==` で比べます。対象は `events.rs` の `foreign_action_boundary_between`・`holder_instance_is_readonly`、`keynav.rs` の `radio_group_readonly_click_outcome`、`dom.rs` の `closest_matching`・`has_disabled_ancestor`、`headless.rs` の `to_part_ref`、`number_input.rs`・`pin_input.rs`・`sidebar.rs`・`data_table.rs`・`questionnaire.rs`・`message_scroller.rs`・`chart_range.rs`・`angle_slider.rs`・`command.rs` の祖先の探索です。上に挙げたもの以外の `form` 自身のメソッド（`cloneNode`・`setAttribute` など）を部品の名前が隠した場合は、誤った node へは書かず、例外で失敗します。
- 制限: 上の例外は、状態まで保つものではありません。一覧の更新中に起きると、古い行が DOM に残り、その一覧は以後更新できません。`form` を含む雛形の行の除去・同一性の照合は `prototype` 経由なので、部品の名前（`remove`・`isSameNode` など）に左右されません。一覧の置き場が `form` の場合（利用者が渡す置き場と、`template!("form"[rows])` のような雛形の `rows` の両方）も、置き場へ呼ぶ `insertBefore`（行の挿入・移動）、置き場の `firstChild` の読み取り（ハイドレーションでの採用）、`rows` の期待木への `appendChild`、空の Text を補う `replaceChild` を、`Node.prototype` のメソッドを対象を receiver にして呼びます（`form_safe.rs`）。空の Text を `textarea`・`title` へ足す `appendChild` は、親が `form` ではないので通常の呼び出しのままです。置き場が `form` かは、一覧の作成時と採用時に 1 回だけ、`Element.prototype` の `tagName` getter で判定します（部品の名前に左右されません）。`form` でない置き場の更新・全消去は今までの呼び出しのままです。増えるのは、一覧の作成・採用ごとの `tagName` getter の呼び出し 1 回（入れ子の子一覧では親の行ごと）と、行の挿入・移動の呼び出しごとの保存済みの真偽値の分岐 1 つだけで、行を作る処理（create・一括作成・値の書き込み）には分岐も呼び出しも足しません。置き場の `textContent` の設定（全消去・失敗時の復旧）は、WebIDL の `[[Set]]` が名前付きプロパティを無視するので、`prototype` 経由にしなくても組み込みの setter に届きます（実ブラウザのテストで固定）。残る制限は 2 つです。(1) 上に挙げたもの以外の `form` 自身のメソッドを部品の名前が隠した場合は、誤った node へは書かず、例外で失敗します。(2) 一覧の外の `replace_subtree`（`slot` の親が `form` で、部品の名前が `replaceChild` を隠す場合）と `build_dom_node`（`create_element("form")` へ子を足すとき、部品の名前が `appendChild` を隠す場合）は、今までどおり `Err`・`None` で止まります（DOM は変えません）
- 制限: wasm-full の祖先の探索のうち、`form_safe.rs` を通さない `form` 自身のメソッド・プロパティ（`closest`・`contains`・`scrollHeight` など）は、部品の `name`・`id` が隠すと例外で失敗します（誤った node へは書きません）。読み取り専用の抑止を行うリスナー（`keynav.rs` の `wire_keynav` の click・change・keydown リスナーと `wire_readonly_click_guard`）は、判定より前の範囲確認（配線の root への `contains`）と、判定で読む `getAttribute`・`hasAttribute`・`tagName`・`matches` を `form_safe.rs` 経由に替えてあり、配線の root 自体が `form` でも抑止は外れません（fail-open にならない）。それ以外の配線（`wire_events` の action 解決、無効の判定など）で例外になると、その操作は実行されません（操作側の失敗で、抑止が外れる向きではありません）。信頼できない値を、`form` の中の部品の `name`・`id` に使わないでください
- 行の道順は、複製した行を `nextSibling` で順にたどって求めます。各行の根は `Element`、書き込み先は `Text`（`nodeType` が 3）であることを行ごとに確かめ、行数の過不足は最後に確かめます
- 値は、行の記録（`RunRec`）が JS へ渡す形（全行を連結した文字列と各値の終端）へ直接書きます。順不同・書き直しの値だけ、行の中を詰め直します。行ごとの前回値は、記録した文字列から切り出します
- JS が返す根と `Text` は、prototype のない object に添字で並べて返し、Rust が `length` と添字で 1 つずつ受け取ります（`Vec<Node>` への一括変換は 1 ノードごとに表への登録を JS 側で行うためです。前提は [`unsafe-boundary.md`](../policy/unsafe-boundary.md)）
- 空の一覧へ作る場合は、作った行の `Vec` をそのまま一覧にします。行の実体の子一覧は `Box` にして、子一覧を持たない行を小さくします。キー検証は、「長さ → バイト列」の順で厳密に増加するキー列だけ 1 回の走査で合格にし、それ以外は今までの整列で検証します（空キー・重複の結果と順序は同じ）
- 利用者向けの設定や API は増やしません

## 3. 安全性の保証の変化

| 項目 | 変わること・変わらないこと |
|---|---|
| 値の検証 | 変わらない。JS へ渡す文字列は `Binding::checked` を通った `BoundValue` からだけ記録し、`Text` 以外の束縛は Rust が拒否する |
| 書き込み | 新規行のテキストの最後の書き込みを、`web-sys` の呼び出しではなく JS が行う。**この 1 か所は Rust の型検査の外にある** |
| XSS | `nodeValue` は文字列を HTML として解釈しない。JS に `innerHTML`・`setAttribute`・`eval` などの入口は無い |
| 失敗時 | 雛形の形・道順・長さ・個数が合わなければ例外にし、一覧を空へ戻す（今までと同じ fail-closed） |
| 自作 `unsafe` | 0 件のまま。`extern` ブロックの展開だけが `unsafe` を含む（`nav.rs` と同じ区分） |

型検査が届かない分は、契約テスト（`crates/wasm-client/tests/template_runtime_boundary.rs`）で補います。JS 本体と `extern` ブロックを全行の完全一致で固定し、DOM への書き込みを許可リストで限ります。JS の入口が全クレートで 1 か所だけであることは `crates/xtask/tests/inline_js_single_entry.rs` が固定します。一括の経路を通る XSS のブラウザテストは CI で常に実行します。

## 4. 仕様の読み方

| 仕様 | 読み方 |
|---|---|
| WASM-2（DOM 操作が `unsafe` を使わず safe Rust の範囲に収まる） | 検査の対象は自作コードの `unsafe` の有無とする。自作コードは 0 件なので満たす |
| WASM-3（アプリ側 JS グルーの実効行数が 10 行以内） | 数えるのはアプリが書く・持つグルーだけとする。フレームワークが `inline_js` で持つ JS は数えない。`xtask check-loc` の対象と上限は変えない |

仕様の文面は変えていません。文面へ反映する場合は fandhe-frontend-spec で行います。

## 5. 結果

- 配布物に `snippets/<crate>-<hash>/inline0.js` が 1 つ増えます。glue が同じ場所から相対パスで読むので、**wasm-bindgen の出力は `snippets/` を含めて丸ごと配信する**必要があります。欠けるとモジュールの読み込みに失敗し、CSR もハイドレーションも始まりません。`.js` と `.wasm` だけを配置している構成は直す必要があるため、wasm-client 0.15.0・wasm-full 0.62.0 のマイナー版で入れます
- 同一オリジンの外部スクリプトなので、CSP の `script-src 'self'` のまま動きます。インラインスクリプトやハッシュの追加は要りません
- 合計 gzip は計測用のアプリで約 3.6 KB 増えます（35,860 B → 39,466 B。leptos は 41,572 B）【実測】。#4594 の改訂では、別の計測（配布に近い構成。改訂前の基準は 39,544 B）で 41,013 B に増えます（leptos の 41,572 B 未満）【実測】
- 一括の対象にならない雛形（属性・URL の束縛を含む行など）では速くならず、サイズだけが増えます

## 6. 見直す条件

- 一括の経路を通して、値が文字以外として解釈される不具合が見つかった場合。このときは一括をやめ、1 行ずつの経路へ戻します
- create の差が再計測で確認できなくなった場合、または payload が Rust/WASM 勢で最小でなくなった場合
- 対象を属性や URL へ広げる場合、既存行の更新へ広げる場合は、別の ADR と計測が要ります
