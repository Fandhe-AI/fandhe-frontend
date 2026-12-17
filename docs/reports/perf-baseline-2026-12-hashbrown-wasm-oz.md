# 性能の再ベースライン（2026-12）: hashbrown の単相化と -Oz の計測（§30〜§31）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) から分けた節を原文のまま収めている。節番号は元の通し番号のままで、他の節の所在は同ファイルの索引で引く。

## 30. hashbrown の単相化の内訳と、値型・hasher を揃える案の payload（#4358）

§26.4 と §29.9 は「hashbrown の単相化」を未検証の案として残していた。本節は CSR ベンチの wasm で hashbrown 由来の関数がどれだけあるかを twiggy で型ごとに測り、マップの値型・hasher を揃える案を固定 BASE へのパッチとして作って payload の差を出した結果である。結論は、**測った 8 案のすべてが判定ルールの 2 条件を満たし、組み合わせた `all` は合計 gzip で 2,195 B 小さくなった**。ただし製品コードは変えていない。製品化は #4359 で、時間の正式計測は #4360 で行う。§1〜§29 の数値は書き換えていない。

### 30.1 判定ルール（計測前に固定）

案を「基準を満たす」とする条件は次の 2 つである。両方を満たしたものだけを #4359 の製品化候補とする。

1. 合計 gzip（glue・bootstrap・wasm の gzip の和）が現行より 200 B 以上小さい
2. fail-closed の照合・自己修復・既定エスケープの経路を変えない（パッチの差分で確認する）

### 30.2 計測条件

- BASE は `a680713d92adf61856f4895109602db5a5955e46`（`origin/main`）である。`crates/core`・`crates/wasm-client`・`bench/csr/fandhe` は §29 の計測コミット `7444fb32` から差分が無い
- 機種は `Mac16,6`（Mac mini ではない）、macOS 27.2.1、rustc 1.100.1、node v24.13.0、wasm-bindgen-cli 0.2.127（`Cargo.lock` と一致）、wasm-opt 116（pin どおり）、twiggy 0.8.0 である。wasm-bindgen-cli と wasm-opt は一時ディレクトリへ `cargo install --locked --root` で入れ、twiggy は PATH 上のものを使った。リポジトリの依存は変えていない
- 手順は `bash bench/hashbrown-mono/spike.sh build`（通常ビルドの `build.sh` をそのまま使う）と `node bench/payload/measure.mjs --framework fandhe`（zlib level 9）である。全 variant を同じ展開先パスでビルドした。同じ構成を 2 回ビルドして wasm の sha256 が一致することを確かめた
- twiggy 用の成果物は、通常ビルドとは別に `wasm-bindgen --keep-debug` → `wasm-opt -Os -g` で名前を残して作った（`spike.sh analyze`）。136,554 B で、payload の値には使っていない
- base の合計 gzip は 46,343 B で、§29.5 の 46,069 B より 274 B 大きい。同じ内容を worktree のパスで通常ビルドすると 46,155 B になる。ビルドパスで約 190 B 動くため（§28.5 と同じ現象）、**以下の差はすべて同じパスでビルドした base との相対値**で読む

### 30.3 twiggy の内訳（base）

- 関数名に `hashbrown` を含むものは 21 件で、shallow size の合計は **12,165 B** である。解析用成果物 136,554 B の 8.9% にあたる。解析用成果物には function names の 36,358 B が含まれるため、コード部分に対する割合はこれより高い
- `SipHash`・`RandomState`・`registry`（`HANDLES`）由来の関数は 1 件も残っていない。wasm32 では `RandomState` を使っておらず、`registry.rs` の `HashMap` はベンチから呼ばれずにリンクされていなかった。テスト専用の `HashMap`/`HashSet` も wasm には入らない
- 型ごとの内訳は次のとおりである（shallow size、`assets/hashbrown-mono-4358/hashbrown-fns-base.txt` が全件）

  | 値型（キー型・値型） | 持ち主 | 主な関数 | 合計 B |
  |----------------------|--------|----------|--------|
  | `String` → `Node` | wasm-client `achieved_nodes` | `insert` 2,030、`drop_inner_table` 246 | 2,276 |
  | `String` → `()` | wasm-client の `failed_inserts`・`stale_update_keys`・`NestedFieldSet` | `reserve_rehash` 1,459、`extend` 482、`insert` 455、`contains_key` 240、`drop_inner_table` 238 | 2,874 |
  | `u64` → `()` | core の重複キー検査（`has_duplicate_keys_with`） | `insert` 1,865、`with_capacity_and_hasher` 176、`Drop` 50 | 2,091 |
  | `u64` → `(&str, usize)` | core の `FxStrMap<usize>` | `rustc_entry` 1,768 | 1,768 |
  | `u64` → `&str` | core の `FxStrSet` | `rustc_entry` 1,755、`insert_no_grow` 257、`drop_inner_table` 50 | 2,062 |
  | 上記以外 | `FxStrMap<VecDeque>`・`FxStrMap<&Node>`・`ItemIndex`・共通部 | `insert_no_grow` 267、`get_mut` 249、`drop_inner_table` 239、`new_uninitialized` 164 など | 1,094 |

- 限界は次のとおりである。twiggy の値は**下限**である。`apply_keyed_list_core` へ展開された hashbrown のコードは関数として残らず、帰属できない。ItemIndex の `&str` → `usize` も同様に `ItemIndex::get`（2,573 B）へ展開されている。本当の根拠は、次節の variant 間の payload 差とする

### 30.4 案

型ごとの重複を減らすため、実際に wasm にあった型だけを対象にした。

| variant | 内容 | 意味の保存で守る点 |
|---------|------|--------------------|
| `m1` | `compose_achieved_children` の旧側の索引を `String` → `usize` から `&str` → `usize` にし、`ItemIndex` と共有させる | 後勝ち（`insert`） |
| `m2` | `achieved_nodes` を `String` → `Node` から「`Vec<Option<Node>>` + `String` → `usize`」にする | 後勝ち、取り出し後は再び `None` |
| `m3` | `failed_inserts`・`stale_update_keys` を `String` → `()` から `String` → `usize`（値は常に 0）にする | `contains` の意味だけを使う。公開型 `NestedFieldSet` は変えない |
| `m23` | `m2` と `m3`。`String` のキー表を 1 つの値型にそろえる | 上記の和 |
| `m123` | `m1` を足した組み合わせ。`m23` が揃えた `String` → `usize` と `m1` の `&str` → `usize` が割れるため、不利になる見込みを測る目的 | 上記の和 |
| `c1` | core の `FxStrSet` を `FxStrMap<usize>` の薄いラッパにして、`u64` → `&str` の内側表をなくす | 一次ハッシュ衝突の fail-closed（`Err`）をそのまま返す |
| `c2` | `c1` に加えて、`has_duplicate_keys_with` の `HashSet<u64, S>` を `FxStrMap<usize, S>` にする | 衝突（`Err`）は重複の疑いとして `true`（従来の `u64` 一致と同じ結果）。厳密な検出は後段の `FxStrMap`/`FxStrSet` が行う |
| `all` | `m23` と `c2` | 上記の和 |

作らなかった案: テスト専用マップの統一は wasm では 0 B になる。`registry.rs` の統一は、リンクされていないため同様に 0 B である。

### 30.5 payload

| variant | wasm raw | wasm gzip | wasm Brotli | 合計 gzip | 合計 Brotli | base 比 gzip | base 比 Brotli |
|---------|---------:|----------:|------------:|----------:|------------:|-------------:|---------------:|
| base | 100,017 | 43,173 | 35,220 | 46,343 | 37,985 | 0 | 0 |
| m1 | 98,747 | 42,517 | 34,892 | 45,687 | 37,657 | -656 | -328 |
| m2 | 98,355 | 42,169 | 34,555 | 45,339 | 37,320 | -1,004 | -665 |
| m3 | 100,100 | 42,944 | 35,062 | 46,114 | 37,827 | -229 | -158 |
| m23 | 98,329 | 42,215 | 34,568 | 45,385 | 37,333 | -958 | -652 |
| m123 | 99,110 | 42,417 | 34,757 | 45,587 | 37,522 | -756 | -463 |
| c1 | 97,915 | 42,354 | 34,763 | 45,524 | 37,528 | -819 | -457 |
| c2 | 96,735 | 41,854 | 34,445 | 45,024 | 37,210 | -1,319 | -775 |
| all | 95,003 | 40,978 | 33,827 | 44,148 | 36,592 | -2,195 | -1,393 |

- glue（2,966 B）と bootstrap（204 B）の gzip はどの variant でも同じである
- 加算にならない組が多い。`m2` 単独（-1,004）は `m23`（-958）より小さく、`m123`（-756）は `m23` より大きい。`m1` を足すと `String` → `usize` と `&str` → `usize` が別の型になって共有が割れるためと推定するが、型単位の確認は `m123` を twiggy で解析していないため行っていない
- `m3` 単独は -229 B で、関数の入れ替わり（`String` → `()` の `contains_key` が `String` → `usize` に変わっただけ）では説明がつかず、wasm-opt のインライン判断の差を含むと見る。判定ルールの閾値 200 B をわずかに上回る値であり、ビルドパスで約 190 B 動く（§30.2）ため、**単独の採否の根拠にしない**
- `all` の hashbrown 関数は 14 件・shallow size 7,662 B で、base の 12,165 B から 4,503 B 減った（`m2` は 12,053 B、`c2` は 8,012 B）。残るのは公開型 `NestedFieldSet`（`String` → `()`）の `reserve_rehash` 1,459 B・`extend` 482 B・`insert` 455 B と、`FxStrMap<VecDeque>` などである
- §29.5 の leptos 41,609 B との差は、`all` を §29.5 の fandhe 46,069 B へ単純に当てはめると約 2.3 KB 残る見込みである（ビルドパス差があるため目安）。受入基準の「Rust/WASM 勢で最小」には届かない

### 30.6 CSR（ローカル、参考値）

`m2`・`c2`・`all` を base と交互に 3 ランずつ測った（`node bench/csr/run_csr.mjs --framework fandhe`、Chrome 158、`rows_ok`・`escape_ok` はすべて true）。**計測機の 1 分 load average は各ラン直前で 8.8〜10.3 と静かでなく（基準は 3 未満）、時間の差は「未検証」とする**。参考として p50 の範囲（ms）を示す。

| variant | create | update | clear | create_op | update_op |
|---------|--------|--------|-------|-----------|-----------|
| base | 7.1〜7.3 | 2.3〜2.5 | 0.7〜0.8 | 1.4 | 0.6 |
| m2 | 7.0〜7.5 | 2.3〜2.6 | 0.7〜0.9 | 1.4 | 0.6〜0.7 |
| c2 | 6.9〜7.3 | 2.3〜2.6 | 0.7〜0.9 | 1.3〜1.4 | 0.6〜0.7 |
| all | 7.2〜7.4 | 2.3〜2.6 | 0.7 | 1.3〜1.4 | 0.6〜0.7 |

悪化の兆候は見えないが、ばらつきの範囲に収まるという以上のことは言えない。正式な計測は #4360 で Mac mini で行う。

### 30.7 判定

| variant | 条件 1（200 B 以上小さい） | 条件 2（経路を変えない） | 判定 |
|---------|----------------------------|--------------------------|------|
| m1 | 満たす（-656） | 満たす | 基準を満たす |
| m2 | 満たす（-1,004） | 満たす | 基準を満たす |
| m3 | 満たす（-229、閾値に近く参考） | 満たす | 基準を満たす（単独では採らない） |
| m23 | 満たす（-958） | 満たす | 基準を満たす |
| m123 | 満たす（-756） | 満たす | 基準を満たす（`m23` より劣る） |
| c1 | 満たす（-819） | 満たす | 基準を満たす |
| c2 | 満たす（-1,319） | 満たす（要注意点あり） | 基準を満たす |
| all | 満たす（-2,195） | 満たす | **基準を満たす。#4359 の第一候補** |

条件 2 の根拠はパッチの差分（`bench/hashbrown-mono/*.patch`）である。

- 既定エスケープ: 8 パッチの追加・削除行に `sanitize`・`escape`・`raw_html`・`unsafe` を含む行は 1 行も無い。`compose_achieved_children` の `sanitize_node_in_place`・`sanitize_node_for_achieved` の呼び出しと分岐はそのまま残る
- 自己修復（`compose_achieved_children`・`stale_update_keys`・`failed_inserts`）: `m2` の `AchievedNodes` は同一キーの再挿入を後勝ちで上書きし、`remove` は取り出し済みなら `None` を返す（元の `HashMap::insert`・`remove` と同じ）。`m3` の `KeyFlagSet` は `insert`・`contains`・`is_empty` だけを持ち、意味は元の `HashSet<String>` と同じである。`m1` の旧側の索引は `insert`（後勝ち）のままで、`stale_update_keys` に載ったキーを旧内容へ戻す分岐も変えていない
- fail-closed の照合（core）: `c1` の `FxStrSet` は、内側の `FxStrMap::get`・`insert` が返す `Err(KeyHashCollisionError)` をそのまま返す。`c2` の `has_duplicate_keys_with` は、`Err` と既存キー（`Ok(Some)`）をどちらも `true`（重複の疑い）にする。従来も `u64` が一致すれば中身を見ずに `true` だったため、結果は変わらず、厳密な検出と衝突の拒否は後段の `FxStrMap`/`FxStrSet` が行う。この点は `has_duplicate_keys_with_treats_hash_collision_as_duplicate` ほか core の既存テストが通ることで確認した
- `c2` の要注意点: `has_duplicate_keys_with` が `FxStrMap` を作るようになり、テスト専用の構築回数カウンタが増える。構築回数を固定するテスト 2 件（30.8）が落ちる。製品化するならカウンタの対象を整理する必要がある
- HashDoS: wasm32 の FxHasher の脅威モデル（劣化は当該タブの CPU 時間に閉じる）は変わらない。native の `RandomState` には触れていない

### 30.8 既存テストと XSS 回帰テストへの影響（見込みと実測）

各 variant を展開先で `cargo test --locked --no-fail-fast -p fandhe-frontend-wasm-client -p fandhe-frontend-core` して確かめた（`spike.sh test <variant>`）。ネイティブ実行のため、`wasm-bindgen-test` のブラウザ試験（`crates/wasm-client/tests/*_browser.rs` 等）は含まない。

- base・`m1`・`m2`・`m3`・`m23`・`m123`・`c1`: 555 件すべて通過した。テストの修正は要らなかった。`keyed_apply` のテストが使う `outcome.achieved_nodes.get`・`.clone`・`.insert` と、`stale_update_keys.contains`・`.insert`・`.is_empty` は、ラッパが同名のメソッドを持つため、そのまま通った
- `c2`・`all`: 553 件が通過し、2 件が失敗した。`diff_keys_builds_no_hash_tables_when_keys_unchanged` と `diff_keyed_items_builds_no_hash_tables_when_fully_unchanged` が「キー列が不変のときは `FxStrMap`/`FxStrSet` を 1 回も作らない」ことをカウンタで固定しており、`has_duplicate_keys_with` が `FxStrMap` を作るようになったためである。挙動の劣化ではなくカウンタの意味の変化で、製品化の際は重複検査の呼び出しをカウンタから除くか、期待値を更新する
- XSS 回帰テスト（`crates/core/tests/xss_escape*.rs` ほか）はパッチで触れておらず、ネイティブ実行では通過した。ブラウザ試験は未実行である

### 30.9 未検証・制約・#4359 への引き継ぎ

- 計測機は Mac mini ではなく、CSR の時間は高負荷下の参考値である（#4360 で正式計測する）
- twiggy の値は下限で、展開済みのコードは帰属できない。根拠は variant 間の payload 差である
- ビルドパスで合計 gzip が約 190 B 動く。判定は同じパスの base との相対値で行った。`m3` 単独のように閾値に近い差は採否の根拠にしていない
- ブラウザ試験（`wasm-bindgen-test`）は実行していない。製品化では CI の対象試験で確かめる
- #4359 の候補は `all`（`m23` + `c2`）である。`m23` は wasm-client、`c2` は core の変更で、どちらも公開済みクレートの `src/` を変えるため semver バンプが要る。`NestedFieldSet`（`String` → `()`、約 2.4 KB）はさらに揃える余地があるが、公開型の変更を伴うため本スパイクでは扱っていない
- 節番号の注記: 兄弟の #4356 も perf レポートへ節を追記するため、マージ順によって節番号と追記位置が衝突する可能性がある

### 30.10 再現手順と生データ

- 手順は `bench/hashbrown-mono/README.md` と `spike.sh` のヘッダーにある。`bash bench/hashbrown-mono/spike.sh build`（全 variant を通常ビルド）、`analyze <variant>`（twiggy 用）、`test <variant>`（展開先でテスト）、`use <variant>`（`bench/csr/dist/fandhe` の差し替え）、`restore`（通常版へ復帰）である
- 生データは `docs/reports/assets/hashbrown-mono-4358/` にある
  - `payload-<variant>.txt`: `measure.mjs` の出力
  - `hashbrown-fns-<base|m2|c2|all>.txt`: hashbrown 関数の一覧（shallow size 降順、ハッシュ接尾辞を除去）
  - `twiggy-top-base.txt`・`twiggy-dominators-base.txt`・`twiggy-monos-base.txt`: twiggy の出力（上位のみ）
  - `csr-<base|m2|c2|all>.jsonl`: CSR の 3 ラン（`notes` を除去）、`quiet.log`: ラン前後の load average
  - `env-and-sha.txt`: 環境と wasm の sha256（2 回のビルドで一致）

## 31. -Oz を pin の wasm-opt 116 で Mac mini 計測（#4356）

§18 は pin ではない手元の wasm-opt で `-Oz` を試しただけで、pin（116）・標準計測機（Mac mini）では未検証だった（§19.8、§29.9）。本節は fandhe の CSR ベンチ wasm を、現行の `-Os` と `-Oz` の 2 構成で作り、payload と CSR 時間を比べた結果である。製品コード（`crates/*`）・`templates/` は変えていない。変えたのは `bench/wasm-oz/`（スパイク）だけである。§1〜§30 の数値は書き換えていない。

### 31.1 計測条件

- 計測コミット（BASE）は `a680713d`（`a680713d92adf61856f4895109602db5a5955e46`）。計測日は 2026-12-14 04:22〜05:17（+0900）
- 計測機は Mac mini（§2 の条件）。M4・10 コア・16 GB、macOS 27.0.1、AC 電源、低電力モード無効、rustc 1.100.0、node v24.21.0、wasm-bindgen 0.2.127、wasm-opt 116、Chrome 155.0.8059.80（`assets/wasm-oz-4356/env.txt`）
- 現行の最適化レベルは `-Os`。`bench/csr/fandhe/build.sh` は `wasm-opt -Os --strip-debug --strip-producers`、`templates/app/tools/wasm/build.sh` も `wasm-opt -Os`（soft-skip）で、どちらも `-Os` である
- 構成は 2 つ。いずれも BASE を同じ展開パスでビルドした
  - `os`: パッチなし（`-Os`）
  - `oz`: `oz.patch`（`bench/csr/fandhe/build.sh` の `wasm-opt -Os` を `-Oz` にする 1 行。sha256 は `233b45be4d47710dba20be8e35d9e41c34ee33549482f96edbf7e30aee4de060`）
- rustc 側の opt-level（`.cargo/config.toml` の `"s"`）は変えていない。変えたのは wasm-opt のレベルだけである。`docs/ci/wasm-opt-adoption-evaluation.md` の #1387・#1408 は rustc の `opt-level="z"` と `-Oz` を同時に変え、`mean_ms` で比べ、pin 以外の条件だった。本計測は wasm-opt のみ・pin 116・Mac mini・p50 の下側中央値・5 ラウンド交互で、条件が異なる
- wasm の sha256 は `os` が `6f54c8ae…`、`oz` が `4b0f54ed…` で異なり、glue（`202e5207…`）と bootstrap（`be57e340…`）は一致した（`wasm-sha256.txt`）。wasm-opt が wasm だけを変えていることの確認になる
- ラウンド k の構成順は (os, oz) を k−1 回転した並びで、奇数ラウンドが os→oz、偶数ラウンドが oz→os。1 ランは `run_csr.mjs --framework fandhe` の 1 プロセス（各系列 25 反復）。各ランで version が `+spike-<構成>` であること、`rows_ok`・`escape_ok` が真であることを確かめた。無効ランは 0 件、やり直しは発生していない（`run-events.log`）。`escape_ok` は `-Oz` でも真で、XSS 回帰検証は通る
- payload（gzip・Brotli）は構成ごとに 1 回測った

### 31.2 判定ルール（計測前に固定）

- 集計: 5 ランの `p50_ms` の下側中央値（PROTOCOL §7）。範囲は 5 ランの `p50_ms` の最小〜最大、p95 は 5 ランの `p95_ms` の中央値。各ランの `mean_ms` の中央値を併記する。p50 は 0.1 ms 刻みのため、update_op のように 0.5 ms 前後の系列では 1 段が約 20% になる
- `-Oz` は、(a) 合計 gzip が現行より小さく、かつ (b) create・update・clear の total と create_op・update_op・clear_op の 6 系列の p50 中央値がどれも現行比 +5% を超えないとき「基準を満たす」
- `mean_ms` 中央値でも同じ判定を出し、p50 と食い違うときは両方を書く。採否は p50 で決める

### 31.3 静かさ

- 開始前・ビルド前・各ラウンドの前・各ランの前に、1 分 load average が 3 未満で CPU 20% 以上のプロセスが無い状態が 30 秒おきに 3 回続くまで待った。他の利用者の索引処理（`mds_stores`・`mds`・`fseventsd` 等）が断続的に動き、待ちは 12 回（各 180 秒）、累計 36 分だった。待ちの間の最大 load average は 6.61。他の利用者のプロセスには触れていない
- 待ちを抜けた後の各ラン直前（`check=3/3` の行）の 1 分 load average は 1.08〜1.82（10 ラン）。各ラン直後は 1.08〜5.51（ラウンド 1 の os の直後だけ 5.51、ほかは 1.82 以下）
- 値は `quiet.log` を正とする。閾値を超えたプロセスのコマンド名と CPU% だけを残し、ユーザー名・PID・パスは記録していない

### 31.4 CSR

fandhe の CSR（ms）。p50 は 5 ランの中央値（範囲）、差は現行（`-Os`）比。

| 系列 | 構成 | p50 中央値（範囲） | p95 中央値 | `mean_ms` 中央値 | p50 差 | `mean_ms` 差 |
|------|------|--------------------|-----------|------------------|--------|--------------|
| create | os | 6.7（6.6〜6.8） | 7.1 | 6.732 | — | — |
| create | oz | 6.6（6.6〜6.7） | 7.6 | 6.748 | −1.5% | +0.2% |
| update | os | 2.1（2.1〜2.2） | 2.4 | 2.152 | — | — |
| update | oz | 2.1（2.0〜2.1） | 2.3 | 2.108 | ±0% | −2.0% |
| clear | os | 0.7（0.7〜0.8） | 0.8 | 0.700 | — | — |
| clear | oz | 0.7（0.7〜0.7） | 0.8 | 0.700 | ±0% | ±0% |
| create_op | os | 1.4（1.3〜1.4） | 1.6 | 1.376 | — | — |
| create_op | oz | 1.4（1.3〜1.4） | 1.6 | 1.380 | ±0% | +0.3% |
| update_op | os | 0.6（0.5〜0.6） | 0.7 | 0.572 | — | — |
| update_op | oz | 0.5（0.5〜0.6） | 0.7 | 0.556 | −16.7% | −2.8% |
| clear_op | os | 0.7（0.6〜0.7） | 0.8 | 0.696 | — | — |
| clear_op | oz | 0.7（0.6〜0.7） | 0.8 | 0.680 | ±0% | −2.3% |

- 各ランの値は `assets/wasm-oz-4356/aggregate.txt` にある
- update_op の p50 差 −16.7% は 0.6 → 0.5 ms の 1 段である。`mean_ms` では −2.8% にとどまる。差はどの系列も範囲の内側に収まり、`-Oz` が CSR 時間を変える証拠は 5 ランからは得られない

### 31.5 payload

gzip / Brotli の bytes。合計は bootstrap（gzip 204 / Brotli 150）を含む。

| 構成 | glue JS | wasm | 合計 gzip | 合計 Brotli | 合計 raw |
|------|---------|------|-----------|-------------|----------|
| os | 2,966 / 2,615 | 42,899 / 35,042 | 46,069 | 37,807 | 108,310 |
| oz | 2,966 / 2,615 | 42,952 / 35,020 | 46,122 | 37,785 | 108,060 |
| 差（oz − os） | ±0 | +53（+0.12%）/ −22（−0.06%） | +53（+0.12%） | −22（−0.06%） | −250（−0.23%） |

`os` の wasm の gzip（42,899）は §27 の `99870b6e` の値と一致したが、Brotli は §27 の 35,084 に対して 35,042 で 42 B 異なる。同じバイト列なら Brotli のサイズも一致するため、`os` の wasm は §27 の wasm とバイト単位では同一でない可能性が高い（§28.5 の注にある一時パスでのビルド差と同じ種類の差と考えられる）。gzip の一致は同一性の証拠にならない。

### 31.6 判定

- 条件 (a): 合計 gzip は +53 B（+0.12%）で、現行より小さくない。**満たさない**。Brotli は −22 B（−0.06%）、raw は −250 B で、どちらも差は 0.3% 未満である
- 条件 (b): p50 は 6 系列が −16.7〜±0% で、どれも +5% を超えない。**満たす**。`mean_ms` でも −2.8〜+0.3% で、p50 と結論は一致する
- 結論は p50 で決める。(a) を満たさないため、次のとおりとする

**-Oz: 基準を満たさない**

後続の #4357 は、この行を読んで採否を反映する。

### 31.7 未検証・制約

- counters（DOM 呼び出し数・割り当て要求数）は測っていない。wasm-opt はこれらを変えない前提だが、未検証である
- 初期化時間（`run_load.mjs`）・メモリ使用量は未計測
- 通常の `bench/csr/fandhe/build.sh` の成果物との sha256 照合は行っていない。`os` の wasm の gzip は §27 の値と一致したが、Brotli は 42 B 異なる（35,042 と 35,084）ため、gzip の一致は同一性の証拠にならない
- 各構成 5 ランで、range は 0.1 ms 刻みの量子化に近い（update_op の 1 段が約 20%）
- `-Oz` は rustc の opt-level を `"s"` のまま、wasm-opt だけを変えた構成である。`opt-level="z"` との組み合わせは測っていない

### 31.8 再現手順・生データ

- 生データは [`docs/reports/assets/wasm-oz-4356/`](assets/wasm-oz-4356/)（`csr-<os|oz>.jsonl`・`payload-<os|oz>.jsonl`・`quiet.log`・`run-events.log`・`env.txt`・`wasm-sha256.txt`・`aggregate.txt`）。`csr-*` は従来どおり `notes` から Chrome 実行ファイルのパスを除いた
- 手順: `(cd bench/csr && npm ci --ignore-scripts)` のあと、`SPIKE_TMPDIR=<専用ディレクトリ>` を指定して `bash bench/wasm-oz/spike.sh build`。構成の切り替えは `spike.sh use <os|oz>`、計測は `node bench/csr/run_csr.mjs --framework fandhe`・`node bench/payload/measure.mjs --framework fandhe`
- 計測ドライバーと集計スクリプトは §2.4・§27 と同じくリポジトリへ入れていない

