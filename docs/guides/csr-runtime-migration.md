# CSR ランタイム移行ガイド

> 0.58.0 で旧 `Runtime` を削除し、feature `owned-dom` を廃止しました。`OwnedRuntime` は常に有効です。`features` に `owned-dom` を書いていた場合は外してください。以下は 0.50.0 時点の移行手順です。

`fandhe-frontend-wasm-full` 0.50.0 で、所有権モデルの CSR ランタイム（`fandhe_frontend_wasm_full::owned_dom`、feature `owned-dom`）が既定で有効になりました。
本ガイドは、従来の経路を使い続ける方法と、新しいテンプレート記述（`template!` / `OwnedView`）への書き換え手順をまとめます。
feature の一覧は [wasm-full feature 選択ガイド](./wasm-full-features.md) を、設計の根拠は [CSR の DOM 所有権モデル](https://github.com/Fandhe-AI/fandhe-frontend/blob/main/docs/design/csr-dom-ownership-model.md) を参照してください。

## 1. 何が変わったか

- `owned-dom` が `default` に加わりました。変更は加算のみで、既存の公開 API は変わりません。
- 従来の `Runtime`・`AppState`、wasm-client の `hydrate`・`mount_csr` と、配線群の feature はそのまま常に使えます。
- dist-server の最小構成（`WASM_DIST_FEATURES`）は変わりません。

## 2. 従来の経路を使い続ける

- 既定の feature で使っている場合は、変更は不要です。バイナリに `owned_dom` が加わるだけで、従来の経路の挙動は変わりません。
- `default-features = false` で feature を明示している場合も、`owned-dom` を足さなければ従来どおりです。
- `fw new --template app` が生成する CSR glue（`wasm/`）は、現時点では wasm-client の `hydrate`・`mount_csr` を使う従来の経路のままです。
  新しいテンプレート記述のサンプルは SSR 側（`src/main.rs` の `owned-demo.html`）に置いています。
- `examples/interactive-view-transitions` は wasm-full の `Runtime` の配線（keynav・layout-animation 等）に依存しており、既定の切り替えの影響を受けないため変更していません。

## 3. 新しいテンプレート記述へ書き換える

### 3.1 SSR

行や領域の形を `template!` の定数で宣言し、`HtmlWriter::template` で値を埋めます。
値は `Binding::checked` が返す `BoundValue` だけで渡します。テキストと属性値はエスケープされ、URL 属性も再検査されます。
領域のコンテナの直下には空白を挟まず出力します（hydrate の契約）。

```rust
use fandhe_frontend_core::{template, HtmlWriter, Template};

const ROW: Template = template!("li" [ text ]);

fn render_list(titles: &[String]) -> Result<String, fandhe_frontend_core::TemplateValueError> {
    let mut w = HtmlWriter::new();
    let mut result = Ok(());
    w.element("ul", &[("id", "items")], |w| {
        for t in titles {
            let b = ROW.bindings();
            if let Err(e) = w.template(&ROW, &[b[0].checked(t)]) {
                result = Err(e);
                return;
            }
        }
    });
    result.map(|()| w.finish())
}
```

### 3.2 クライアント

状態型に `Component` と `OwnedView` を実装し、`OwnedRuntime::mount`（CSR）または `OwnedRuntime::hydrate`（SSR 出力の採用）を、自前の `#[wasm_bindgen]` 関数から呼びます。
`owned_dom` は wasm-bindgen のエクスポートを持ちません。
領域のコンテナはルート要素の内側（ルート自身を含む）になければ拒否されます。§3.1 の出力は `id="app"` のルート要素で包んで配置するか、ルート id にコンテナ自身の id（`"items"`）を渡します。

```rust
use fandhe_frontend_core::{template, Node, Template};
use fandhe_frontend_interactive::Component;
use fandhe_frontend_wasm_full::owned_dom::{OwnedRuntime, OwnedView, Region};
use std::borrow::Cow;

const ROW: Template = template!("li" [ text ]);

struct Item {
    id: u64,
    title: String,
}

struct Items {
    rows: Vec<Item>,
}

impl Component for Items {
    type Action = ();
    fn update(&mut self, _action: ()) {}
    fn view(&self) -> Node {
        fandhe_frontend_core::text("")
    }
    fn decode_action(_name: &str, _payload: &str) -> Option<()> {
        None
    }
}

impl OwnedView for Items {
    const REGIONS: &'static [Region] = &[Region::List { container: "items", row: ROW }];

    fn value(&self, _region: usize, _binding: usize) -> Option<Cow<'_, str>> {
        None
    }
    fn row_count(&self, _region: usize) -> usize {
        self.rows.len()
    }
    // キーは行を一意に識別する安定値にする（行番号は並べ替え・途中削除で全行の書き換えになる）。
    fn row_key(&self, _region: usize, row: usize) -> Cow<'_, str> {
        Cow::Owned(self.rows.get(row).map_or_else(String::new, |r| r.id.to_string()))
    }
    fn row_value(&self, _region: usize, row: usize, _binding: usize) -> Option<Cow<'_, str>> {
        self.rows.get(row).map(|r| Cow::Borrowed(r.title.as_str()))
    }
}

// mount / hydrate の戻り値（OwnedRuntime<Items>）は呼び出し側が保持する。
fn start(rows: Vec<Item>) -> Result<OwnedRuntime<Items>, wasm_bindgen::JsValue> {
    OwnedRuntime::hydrate("app", Items { rows })
}
```

- イベントは `events::wire_events` による `data-action` のルート委譲です。更新は `dispatch_action` で行います。
- 更新は依存追跡を持たず、毎回すべての束縛点を前回値と比べ、変わったものだけ書きます。

### 3.3 Cargo

既定の feature ならそのままです。`default-features = false` の場合は `features = ["owned-dom"]` を明示します。
wasm-client の `wasm-bindgen-exports` と wasm-full の既定のエクスポートは同名のシンボルを持つため、両方を同じ wasm へ入れないでください。

## 4. 移行前に確認すること

詳細は [wasm-full feature 選択ガイド](./wasm-full-features.md) の「`OwnedRuntime`（常に有効）」を参照してください。

- `Runtime` の keyed 照合・自己修復・読み戻し・`MutationObserver` の監視は、`OwnedRuntime` にはありません。外部スクリプトや拡張機能による DOM 改変の検知を失います。
- `OwnedRuntime` は `events::wire_events`・readonly click guard・headless のクリックを常時、keynav・avatar・clipboard・timer・number-input・pin-input・command・signature-pad・questionnaire・message-scroller・data-table・angle-slider・splitter・carousel-motion・drag-gesture・action-keydown と、root だけで DOM を触る配線群（focus-visible・sidebar・chart・count-up・position など）を各 feature が有効なときに既定で配線します（一覧は [wasm-full feature 選択ガイド](./wasm-full-features.md) 15.3）。position の配線時と headless のクリック dispatch 後の再配置は、headless のクリック配線（`headless::wire_headless_component`）が担います。avatar・clipboard は dispatch 後に領域も反映します。drag-gesture の付け直しは List 領域だけが対象です。Single 領域の雛形が束縛を持つ場合、`style` の値が変わっても復元せず、`data-fandhe-drag-axis` の値が変わっても既存の要素の軸を更新せず、`data-fandhe-drag` を後から付けても `touch-action: none` を先に付けません（pointerdown のときに付けます）。`wire_headless_component` など同じ配線を自分で呼んでいたコードは削除してください（二重配線になります）。
- 領域の入れ子・コンテナ id の重複・ルート外のコンテナは拒否されます。
- hydrate は SSR 出力と状態が等価でなければ領域を作り直します（fail-closed）。
- 外部が付けた危険属性（`on*`・危険な URL・不正な `srcset`）の除去は、`OwnedRuntime` では行いません（旧 `Runtime` は従来どおり）。代わりに CSP でインラインのイベントハンドラと `javascript:` URL の実行を禁じてください（`docs/policy/attribute-output-policy.md` §1）。
