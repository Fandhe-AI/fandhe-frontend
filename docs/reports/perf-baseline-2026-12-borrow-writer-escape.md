# 性能の再ベースライン（2026-12）: Node 借用化・直書きライター・高速版エスケープ・要素 API（§3.12〜§3.15）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

### 3.12 Node の属性・テキストを借用化した場合の木構築（#4235）

木構築込み（0.1804 ms）と描画のみ（0.1076 ms）の差は約 0.07 ms で、主因は文字列の割り当てと推測されていた。Node の内部表現を `Cow` で借用できる形にした場合に、木構築の時間と割り当て数がどれだけ変わるかをプロトタイプで測った。プロトタイプは `bench/node-borrow/`（独立ワークスペース、`publish = false`、外部依存なし）にあり、製品コード（`crates/*`）と既定エスケープ（REQ-1）は変えていない。

プロトタイプの形は次のとおり。

- `GNode<S>` は core の `Node` と同じ形（`Element { tag, attrs, children }` / `Text` / `RawHtml`）で、文字列型だけを `S` に抜いた。`S = String` が所有版（`owned_copy`、写しの忠実性の対照）、`S = Cow<'a, str>` が借用版（`proto`）である。同じ描画・構築コードを両方で使うため、差は文字列の持ち方と容量指定だけになる
- `proto` は属性名・値・テキストを `Cow::Borrowed` で持てる。`'static` で使えば静的リテラルだけを借用し、寿命 `'a` 付きで使えば呼び出し側のデータも借用する。属性 `Vec` は後で足す要素数ぶんの容量を先に確保する
- 描画は core の `render_into` を origin/main `ecff7be5` 時点（#4244 の検証巻き上げと #4249 のエスケープ変更を含む）で写した。エスケープ・URL 検証は core の公開関数をそのまま呼び、非エスケープの出力点は `RawHtml` の腕だけである。`keyed_list` も写し、検証順序・上限・出力は core と同じにした。重複検出だけは core 非公開の `FxStrMap` の代わりに std の `HashSet` を使う

系列は次のとおり（xtask `bench-ssr` と同じワークロードと反復回数。同一プロセス・同一反復で系列の順番を巡回させた。木・HTML の drop は計測外）。

| 系列 | 中身 |
|------|------|
| `*_tree` | 木構築だけ（`core` / `owned` / `proto`）。撤退基準の分母 |
| `*_render` | 構築済みの木の描画だけ |
| `*_with_tree` | 構築 + 描画（bench-ssr の木構築込みに対応） |
| `rowdata_only` | ラベル・id 文字列の生成だけ（Node の表現では縮められない下限） |
| `data_core_tree` / `data_proto_tree` | 借用データ版。行データを計測窓の外で先に作り、core は `clone()`、proto は `Cow::Borrowed` で渡す（診断系列） |
| CSR 形 | `bench/csr/fandhe` の `build_tbody_node` と同じ構造（1,000 行の `tr > td + td` を `keyed_list` で包む）。`core` / `owned` / `proto_static`（静的リテラルと容量だけ借用、ラベルは複製）/ `proto_borrowed`（ラベルも行データから借用） |

- 環境: macOS 27.2.1（arm64）、rustc 1.100.1、コミット `ecff7be5`。**他のワークフローと並列で実行した**。計測開始時の load average（1・5・15 分）は 12.71・11.45・9.76 で、静かな状態ではない。したがって比だけを正式な値とし、絶対値は参考にとどめる。計測固定機（Mac mini）での再計測は要対応とする
- 集計規則は §2.2 と同じ（p50 は 5 ランの下側中央値、範囲は最小〜最大、比はランごとに求めた値の中央値）

#### SSR 規定ワークロード（p50、ms）

| 系列 | rows1k | 範囲 | rows10k | 範囲 |
|------|------|------|------|------|
| `core_tree` | 0.0658 | 0.0657〜0.0676 | 0.6631 | 0.6464〜0.6729 |
| `owned_tree` | 0.0654 | 0.0648〜0.0663 | 0.6557 | 0.6538〜0.6683 |
| `proto_tree` | 0.0612 | 0.0606〜0.0620 | 0.6177 | 0.6150〜0.6270 |
| `core_render` | 0.1076 | 0.1037〜0.1111 | 1.0916 | 1.0761〜1.1217 |
| `owned_render` | 0.1095 | 0.1074〜0.1113 | 1.1102 | 1.1084〜1.1323 |
| `proto_render` | 0.1108 | 0.1077〜0.1119 | 1.1150 | 1.1055〜1.1647 |
| `core_with_tree` | 0.1738 | 0.1715〜0.1762 | 1.7692 | 1.7527〜1.7848 |
| `owned_with_tree` | 0.1754 | 0.1727〜0.1780 | 1.7858 | 1.7516〜1.7948 |
| `proto_with_tree` | 0.1718 | 0.1689〜0.1728 | 1.7438 | 1.7180〜1.7829 |
| `rowdata_only` | 0.0372 | 0.0358〜0.0382 | 0.3728 | 0.3599〜0.3798 |

| 比（p50） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `proto_tree / owned_tree`（主結果） | 0.9327 | 0.9208〜0.9502 | 0.9406 | 0.9359〜0.9490 |
| `proto_tree / core_tree` | 0.9266 | 0.9174〜0.9346 | 0.9318 | 0.9296〜0.9626 |
| `owned_tree / core_tree`（写しの忠実性） | 0.9937 | 0.9655〜1.0063 | 0.9952 | 0.9861〜1.0144 |
| `proto_with_tree / owned_with_tree` | 0.9778 | 0.9712〜0.9843 | 0.9769 | 0.9655〜0.9956 |
| `proto_render / owned_render` | 1.0050 | 1.0031〜1.0118 | 1.0051 | 0.9937〜1.0286 |

- 木構築の短縮率 `1 − proto_tree / owned_tree` は rows1k で 6.7%（範囲 5.0〜7.9%）、rows10k で 5.9%（範囲 5.1〜6.4%）である。木構築込み全体では約 2.2〜2.3% である。描画は借用版が約 0.5% 遅い（`Cow` の分岐のぶん）
- `rowdata_only`（0.0372 ms）は `core_tree`（0.0658 ms）の約 57% を占める。ラベルの `format!` と id の `to_string()` は Node の表現を変えても残る
- 0.1804 ms − 0.1076 ms の差に対しては、木構築込みの短縮が約 2% にとどまるため、差の縮小はほぼ見込めない

#### 借用データ版（診断）と CSR 形

| 系列 | rows1k p50（ms） | 範囲 | 比 |
|------|------|------|------|
| `data_core_tree` | 0.0532 | 0.0521〜0.0539 | |
| `data_proto_tree` | 0.0243 | 0.0241〜0.0248 | `data_proto / data_core` 0.4667（範囲 0.4478〜0.4760） |

rows10k は `data_core_tree` 0.5444 ms、`data_proto_tree` 0.2505 ms で、比は 0.4596 である。

| CSR 形（1,000 行 create、p50 ms） | 値 | 範囲 | 比 |
|------|------|------|------|
| `core_tree` | 0.1141 | 0.1136〜0.1161 | |
| `owned_tree` | 0.0965 | 0.0949〜0.0993 | `owned / core` 0.8421 |
| `proto_static_tree` | 0.0873 | 0.0858〜0.0894 | `static / owned` 0.9043（範囲 0.9009〜0.9109） |
| `proto_borrowed_tree` | 0.0753 | 0.0744〜0.0771 | `borrowed / owned` 0.7796（範囲 0.7764〜0.7863） |
| `rowdata_only` | 0.0263 | 0.0254〜0.0268 | |

- CSR 形の時間は参考値である。`owned_tree` は core 本体より約 16% 速い。写しの `keyed_list` は重複検出に std の `HashSet` を使い、core は専用の `FxStrMap` を使うなど実装が違うため、core 本体との比には実装差が入る。主比較は同じ骨格どうし（`proto_*` と `owned`）である
- `update`（`i % 10 == 0` の行のラベルへ ` !!!` を追記）は create と同じ構造で、割り当て回数は create と同じである（下表）

#### 割り当て数

native の計数アロケータ（feature `alloc-counter`、`System` へ委譲して回数を数える）で、1 回の構築の窓（drop を含まない）を数えた。3 回の実行で全値が一致した（`deterministic: true`）。SSR の行あたりは 1,000 行と 2,000 行の差から求めた（固定費が相殺される）。

| 工程 | 実装 | 全体の allocs | 行あたり allocs | 行あたり bytes |
|------|------|------|------|------|
| SSR 規定 rows1k 構築 | `core` | 5,014 | 5 | 424 |
| | `owned` | 5,014 | 5 | 424 |
| | `proto` | 5,010 | 5 | 424 |
| SSR 借用データ版 rows1k 構築 | `data_core` | 5,014 | 5 | 378 |
| | `data_proto` | 3,010 | 3 | 320 |
| 行データ生成 | `rowdata_only` | 2,002 | 2 | 152 |
| SSR 規定 rows1k 描画 | `core` / `owned` / `proto` | 各 1（realloc 1） | 0 | 255（累計確保バイト。alloc + realloc の new_size。出力 HTML は 118,931 B で約 119 B/行） |
| CSR 形 create 構築 | `core` | 8,009 | 約 8 | |
| | `owned` | 8,008 | 約 8 | |
| | `proto_static` | 7,004 | 約 7 | |
| | `proto_borrowed` | 6,004 | 約 6 | |

CSR 形の update 構築は create と同数（`core` 8,009、`owned` 8,008、`proto_static` 7,004、`proto_borrowed` 6,004）である。バイト数は `core` 734,564 B、`owned` 701,764 B、`proto_static` 549,590 B、`proto_borrowed` 496,700 B（64 ビット、create）である。

**発生源の内訳**（行あたり。手で数えた見込みと計数値が一致した）:

| 発生源 | SSR `core` / `owned` | SSR `proto` | CSR `core` | CSR `proto_static` | CSR `proto_borrowed` |
|------|------|------|------|------|------|
| 動的文字列（ラベルの `format!`・id の `to_string()`） | 2 | 2 | 3（key・td 用 id・`label.clone()`） | 3 | 2（ラベルは借用） |
| 静的リテラルの文字列化（`KEY_ATTR.to_string()`） | 0 | 0 | 1 | 0 | 0 |
| `Vec`（td の children ×2、tr の children） | 3 | 3 | 3 | 3 | 3 |
| 行の attrs `Vec`（`core` は `push` による成長、`proto` は容量を先に確保） | 0 | 0 | 1 | 1 | 1 |
| 合計 | 5 | 5 | 8 | 7 | 6 |

`proto` の attrs `Vec` は `with_capacity(1)` の 1 割り当てで、`core` の `push` による成長と同数になる。減るのは `KEY_ATTR.to_string()` の 1 件（`proto_static`）と、ラベルの複製の 1 件（`proto_borrowed`）である。SSR 規定ワークロードの属性は `vec![]`（割り当てなし）で静的リテラルの属性は `id="bench-table"` 1 組だけのため、`Cow` にしても減るのは 1 回の構築で 4 件（全体 5,014 → 5,010）にとどまる。children は `vec![..]` と `collect()` ですでに容量が正確である。

- CSR create の割り当て 33,053 回（§3.6、wasm 側の計数）のうち、木構築工程が占める回数は native の `core` で 8,009 回（約 24%）である。割り当ての回数は wasm32 でも変わらないが、バイト数はポインタ幅の違いで変わる（上の表は 64 ビット）
- **CSR の DOM 経路では測れない**: `wasm-client` の `apply_keyed_list*` は core の `Node` を受け取るため、プロトタイプの型を通すには製品コードの変更が要る。そこで木構築工程だけを native で数える代替とした。DOM 適用工程の割り当ては対象外である

#### バイト一致の検証と型の大きさ

- `proto`・`owned` の SSR 出力（rows1k・rows10k、規定と借用データ版）と、CSR 形 4 実装の出力（create・update 後）は、core の `render` とバイト単位で一致した（全ランの `verify` が true。`bench/node-borrow/tests/equivalence.rs` でも固定）。生の `<script>alert(1)</script>` は出ず、`<tr` の件数は行数と一致する。HTML は rows1k で 118,931 B である
- `crates/core/tests/xss_escape.rs` 系のペイロード 12 件を本文と二重引用符の属性値に入れ、写しの描画が `core::render` と完全に一致することを `tests/xss_corpus.rs` で確認した。属性名・タグ名・URL・イベントハンドラ属性の除外も同様に一致する
- `size_of`: core の `Node` は 64 B、`GNode<Cow<str>>` も 64 B、`GNode<String>` も 64 B で、`Cow` にしても型の大きさは変わらない（`Cow<str>` は `String` と同じ 24 B）
- 生データは `assets/perf-baseline-2026-12/node-borrow-4235-run1〜5.jsonl`（時間）と `node-borrow-4235-allocs.jsonl`（割り当て）。再現は §7 を参照

### 3.13 直書きライター型のプロトタイプ（#4233）

T1-1（ノード木を作らず直接書き出す方式）で木構築込みがどこまで縮むかを、実装前に測った。プロトタイプは `bench/direct-writer/`（独立ワークスペース、`publish = false`、外部依存なし）にあり、製品コード（`crates/*`）と既定エスケープ（REQ-1）は変えていない。

`HtmlWriter` は生のマークアップを受け取る公開 API を持たない。テキスト・`Display`・`fmt::Arguments`・属性値は書き込まれる断片ごとに `escape_html_into` を通り、タグ名と属性名は `&'static str` に限る（実行時の `String` は型で拒否され、`compile_fail` doctest で固定している）。実行時の検査（タグ名の分類、属性名のホワイトリスト、イベントハンドラ属性の除外、URL・srcset の判定、void 要素）は core の `render_into` と同じものを省いていない。省いた検査は無い。`Node::RawHtml` を出すのは `HtmlWriter::node` の内部だけで、core のオプトイン境界の写しである。

| 系列 | タイマー内の範囲 |
|------|------------------|
| `with_tree` | `page(rows)` → `render`（xtask `measure_rows` と同じ。木構築込み） |
| `render_only` | 上の `render` のみ |
| `writer`（主） | 行データ（`i.to_string()` とラベルの `format!`）の生成 + ライターでの書き出し。`String::new()` から伸ばす（木が無く容量を見積もれない。ライターに不利な条件） |
| `writer_fmt`（補） | 行ごとの割り当てなし。`text_display(i)` とラベルの `text_fmt(format_args!(..))` を直接書く。ライター型の上限側の値 |
| `writer_node`（補） | 構築済みの木を `HtmlWriter::node` で書き出す（描画のみに相当）。容量は core と同じ見積もり |

木・行データ・出力の drop はすべてタイマー停止後で、入力と出力は `black_box` を通す。5 系列を同一プロセス・同一反復で、反復ごとに順番を巡回させた（ウォームアップ込み）。ワークロード・反復回数は `xtask bench-ssr` と同じ（rows1k は 20 + 100、rows10k は 2 + 10）。`writer` と `writer_fmt` が `with_tree` より得ているのは「木そのものの費用」に加え、`writer_fmt` では行ごとの `String` 割り当てである。`writer` は木構築込みと同じ割り当て条件に揃えてあり、sailfish・hypertext の計測範囲（行データ生成 + 描画）とも対応する。

- 環境: Darwin 27.2.0（arm64、Apple M4 Max）、rustc 1.100.1、コミット `ecff7be5`（core 0.5.0）。**他のワークフローと並列で実行した**。ランごとの 1 分間 load average は 9.29・9.96・9.17・9.20・9.61 で、静かな状態ではない。したがって比だけを正式な値とし、絶対値は参考にとどめる。固定機（Mac mini）での再計測は要対応とする
- 5 ランで、各ランに `direct-writer`・sailfish・hypertext を 1 周ずつ、ラン番号ごとに順番を回転させて計測した。sailfish・hypertext との比は同じラン内の別プロセスの p50 どうしで求めた
- 集計規則は §2.2 と同じ（p50 は 5 ランの下側中央値、範囲は最小〜最大、p95 は中央値、比はランごとに求めた値の中央値）

| 系列 | rows1k p50（ms） | 範囲 | rows1k p95 | rows10k p50（ms） | 範囲 | rows10k p95 |
|------|------|------|------|------|------|------|
| `with_tree` | 0.1757 | 0.1707〜0.1795 | 0.1857 | 1.7576 | 1.7437〜1.7725 | 1.8563 |
| `render_only` | 0.1090 | 0.1072〜0.1133 | 0.1157 | 1.0798 | 1.0516〜1.0867 | 1.1209 |
| `writer` | 0.1323 | 0.1283〜0.1411 | 0.1420 | 1.3361 | 1.3061〜1.3553 | 1.4261 |
| `writer_fmt` | 0.1154 | 0.1115〜0.1218 | 0.1229 | 1.1372 | 1.1176〜1.1482 | 1.1936 |
| `writer_node` | 0.1115 | 0.1082〜0.1180 | 0.1240 | 1.0925 | 1.0778〜1.1249 | 1.1597 |
| sailfish | 0.1072 | 0.1014〜0.1172 | 0.1138 | 1.0937 | 1.0906〜1.1093 | 1.1694 |
| hypertext | 0.0994 | 0.0940〜0.1015 | 0.1067 | 0.9930 | 0.9310〜1.0661 | 1.0865 |

| 比（p50、1 より大きいと分子が遅い） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `with_tree / writer`（主結果、高速化倍率） | 1.331 | 1.272〜1.341 | 1.327 | 1.291〜1.335 |
| `with_tree / writer_fmt`（補） | 1.516 | 1.474〜1.532 | 1.539 | 1.531〜1.586 |
| `writer / render_only` | 1.212 | 1.196〜1.246 | 1.238 | 1.226〜1.271 |
| `writer_node / render_only`（補） | 1.023 | 1.010〜1.042 | 1.025 | 1.003〜1.052 |
| `writer / sailfish` | 1.272 | 1.141〜1.302 | 1.213 | 1.194〜1.224 |
| `writer / hypertext` | 1.325 | 1.271〜1.501 | 1.348 | 1.254〜1.421 |
| `writer_fmt / sailfish` | 1.121 | 1.011〜1.125 | 1.031 | 1.024〜1.049 |
| `writer_fmt / hypertext` | 1.155 | 1.124〜1.296 | 1.138 | 1.077〜1.229 |
| `with_tree / sailfish`（参考） | 1.656 | 1.519〜1.707 | 1.594 | 1.578〜1.623 |
| `with_tree / hypertext`（参考） | 1.758 | 1.704〜1.910 | 1.785 | 1.649〜1.891 |

- 木構築の占有率 `1 − render_only / with_tree` は rows1k で 37.8%（範囲 36.9〜38.8%）、rows10k で 38.7%（範囲 37.9〜40.7%）で、§6.2 の「約 4 割」と整合する
- **受け入れ条件 (a)**: 木構築込み 0.1804 ms（§3.1）に主結果の倍率 1.331 を当てると、`writer` は約 0.1355 ms、`writer_fmt`（1.516）は約 0.1190 ms と推定される。Mac mini の sailfish 0.0954 ms・hypertext 0.0955 ms との差は、`writer` で約 +0.040 ms（約 1.42 倍）、`writer_fmt` で約 +0.024 ms（約 1.25 倍）である。並列ラン中の比からの推定であり、固定機での再計測を待つ。同じラン内の直接比では `writer` は sailfish の 1.27 倍・hypertext の 1.33 倍、`writer_fmt` は 1.12 倍・1.16 倍遅い。木構築込み（1.66 倍・1.76 倍）からは縮むが、追いつかない
- 非対称の注記: エスケープ集合とバイト数が異なる。hypertext の出力は 98,931 B で、`writer` 系列は fandhe の 118,931 B（sailfish と同じ）である（§4.1・§3.10）。hypertext との比は、エスケープ集合の差を含む
- `writer_node / render_only` は 1.02 倍で、構築済みの木を `HtmlWriter::node` 経由で書き出しても描画のみとほぼ同じ速さである（差は 1〜5%）。`Node` をライターへ流す単一の出力経路にしても、描画のみは遅くならない
- **受け入れ条件 (b)**: 全 5 ラン・両行数で `verify` が真だった。`writer`・`writer_fmt`・`writer_node` の出力は `fandhe_frontend_core::render(&page(rows))` とバイト単位で一致し（rows 0・1・2・1000・10000 は `tests/byte_identity.rs` でも固定）、独立に組み立てた固定リテラル `Row {i} &amp; &quot;quoted&quot; &#x27;single&#x27; &lt;script&gt;alert(1)&lt;/script&gt;` が全行にあり、生のラベルは無く、`<tr` の件数が行数と一致し、`html_bytes` は rows1k が 118,931 B、rows10k が 1,207,932 B だった
- 生データは `assets/perf-baseline-2026-12/direct-writer-4233-run1〜5.jsonl`（各ラン 3 行）。再現は §7 を参照

### 3.14 高速版エスケープの製品経路での計測（#4255）

§3.10 の絞り込み版を `EscapeProfile::Minimal`（`render_with`）として製品に入れ、本物の関数で測り直した。`bench/escape-narrow/` に系列 `core_minimal`（`fandhe_frontend_core::render_with(node, EscapeProfile::Minimal)`）を足し、4 系列を同一プロセス・同一反復で巡回計測した（全順列 24 通り）。

- 環境: macOS 27.2（arm64）、rustc 1.100.1。**他のワークフローと並列で実行した**（開始時の 1 分間 load average は 14.92）。比だけを正式な値とし、絶対値は参考にとどめる
- 集計規則は §2.2 と同じ（比は 5 ランそれぞれの p50 比の中央値）

| 比（p50） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|------|------|------|------|------|
| `core_minimal / core_render` | 0.7647 | 0.7525〜0.7790 | 0.7618 | 0.7399〜0.8044 |

- 短縮率 `1 − core_minimal / core_render` は rows1k で 23.5%、rows10k で 23.8%。全ランが 10% を上回る
- 出力は rows1k で 118,931 B（`core_render`、変更前と同じ）、`core_minimal` は 98,931 B で §3.10 の `narrow` とバイト単位で一致する（verify の `minimal_eq_narrow`）
- Strict の非退行: 同じラン内の `strict_copy / core_render` は 1.0484（§3.10 の 1.0491 と同水準）。`core_render` の出力は 118,931 B のまま
- 生データは `assets/perf-baseline-2026-12/escape-profile-4255-run1〜5.jsonl`。再現は §7 を参照

### 3.15 要素 API の適用（#4259）

`HtmlWriter`（#4258）の要素 API を使う書き方を `bench-ssr`（workload_schema_version 3）の系列として足し、木構築込みと同じラン・同じ反復の中で測った。1 反復で 3 経路（木構築込み・`writer`・`writer_fmt`）を巡回順で実行する。`writer` は行ごとに `String`（番号とラベル）を割り当ててから `text` で書く。`writer_fmt` は `text_display` / `text_fmt` で割り当てなしに書く。容量は行数に比例した固定式（`rows * 128 + 256`）で渡した。

| 指標（`with_tree` の p50 ÷ 系列の p50、5 ラン） | rows1k 中央値 | rows1k 範囲 | rows10k 中央値 | rows10k 範囲 |
|---|---|---|---|---|
| `with_tree / writer` | 1.19 | 1.18〜1.21 | 1.18 | 1.15〜1.22 |
| `with_tree / writer_fmt` | 1.92 | 1.89〜1.96 | 1.92 | 1.81〜2.00 |

- 計測時の load average は約 12（並列ラン中）。絶対値は使わず比だけを正式な値とする。固定機での再計測は未実施
- 全 5 ラン・両行数で `escape_ok`・`row_count_ok`・`writer_identical_ok`（`writer`・`writer_fmt` の出力が `render(&page(rows))` とバイト一致）が真だった
- 生データは `assets/perf-baseline-2026-12/writer-api-4259-run1〜5.jsonl`（各ラン 1 行）
- `workload_schema_version` を 2 から 3 に上げたため、旧版の baseline JSON は `--baseline` で拒否される

