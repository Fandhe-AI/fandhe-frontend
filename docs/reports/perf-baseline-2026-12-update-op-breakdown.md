# 性能の再ベースライン（2026-12）: update の Rust のみの部分の内訳（§57）

本ファイルは [`perf-baseline-2026-12.md`](perf-baseline-2026-12.md) の分割先で、§57 を収める。§53（[`perf-baseline-2026-12-create-stage-layout.md`](perf-baseline-2026-12-create-stage-layout.md)）の道具と無効ラン規則を引き継ぎ、#4502（§49）が update の最大の塊として示した「行の組み立て: Rust のみ・推定」を段に分ける。§1〜§56 の数値と判定は書き換えない。

## 57. update の Rust のみの部分を段に分ける（#4556）

### 57.1 判定規則（計測値を見る前に固定する）

この節の規則は、最初の計測の開始より前のコミットで固定し、計測後に変えない。読み方を足す必要が出たときは「別記」として、時刻と、値を見る前であることを書く。

- 対象: update 1 op の `assemble` 区間（`TemplateList::apply` の行ループ）から、同区間の wasm import 時間（DOM）を引いた残差を「Rust のみ」とする。#4502 の工程別表では plain 平均 約 0.111 ms のうち 52.7%（0.059 ms）だった。この値は #4503・#4546・#4558・#4565 より前のもので、新しい BASE で測り直す。
- 構成（`bench/update-stage-timing/`、固定 BASE `5b417a4b5`。計測専用のパッチで、製品コードは変えない）:
  - `fandhe-base`: 無改変（基準）
  - `fandhe-timed`: 粗い区間マーク（15 区間）。marks と full で使う
  - `fandhe-valuex8` / `checkedx8` / `findslotx8` / `comparex8` / `setprevx8` / `fillx8` / `movex8`: 各段の呼び出しを 7 回余分に行い捨てる
- 段の時間: `(x8 − base) / 7` の中央値と範囲（同じラウンドの対）。マークを行ループの内側に置けないのは、行あたり約 59 ns が import 1 回の約 47 ns と同じ桁で、測定の費用が対象を超えるため（§53.7）。
- full の DOM 時間は per-call 計時の偏りを持つ上限の参考値。Rust のみは区間からの推定として読む。
- 単位は 1 ラン（`--reps 100`、1 ラン 1 プロセス）の update の `op_ms` の平均。1 ラウンドは 10 ラン（plain 8・marks 1・full 1）で、ラウンドごとに回転させる。5 ラウンドを 1 セッションとし、3 セッションを目標にする。セッション間は 20 分以上空け、試行は最大 5 回、静かさの待ちの合計は 4 時間まで。
- 判定に使う対の数は n=10（2 セッション）以上。それ未満は `undecided`（参考値）とする。
- 無効ラン（`validate-run.mjs`）: 終了コードが 0 でない、`rows_ok` または `escape_ok` が偽、反復数が 100 でない、版数の印が構成と食い違う、marks の区間合計が op 平均と 1% を超えて違う、full で `unclassified` が 1 件以上、wasm の sha256 がセッションの前後で食い違う。
- 静かさは `bench/quiet/README.md` の規則で判定する。開始前は 30 秒おきに 10 回の通過、ラン直前は最大 120 秒待ち、それでも当たればそのラウンドを末尾で 1 回やり直す。他の利用者のプロセスは止めない。手元機へ切り替えない。
- 「後続で実装して測る候補」にする条件: 段の中央値が update の plain 平均の 5% 以上（約 0.0056 ms）で、範囲の下端が 0 より大きい。満たさなければ「見込み小」。
- 安全面の規則は数値より優先する。次のいずれかを弱める案は、数値にかかわらず「不採用」とする: 既定エスケープ、`BoundValue` 経由だけの書き込み、`checked` の毎回の検証、URL 属性を同値でも毎回書くこと、属性 sink の再検証、型確認、前回値の保持と `read_prev` の不一致時の fail-closed、キー検証、fail-closed。
- Phase 17 までに採らなかった案（C3 の確保集約・C4 の apply の Vec 削減など）は候補に載せず、参照だけにする。

### 57.2 実施状況（先に結論）

- 道具（パッチ 8 本・`spike.sh`・`validate-run.mjs`・`aggregate.mjs`・`session.sh`・自己テスト）は用意し、`spike.sh check` で全パッチが BASE に当たることと、各パッチ適用後のツリーが `cargo check --target wasm32-unknown-unknown` を通ることを確かめた。
- 時間の計測は未実施（未検証）。共有計測機（Mac mini）で §57.1 の 3 セッション（セッション間 20 分以上・静かさの待ちは最大 4 時間）を回す手順は数時間かかり、この作業の実行枠では完了できないため。手元機の数値は報告に使わない規則のため、代わりに使わない。したがって「段ごとの時間」「Rust のみの内訳」「候補の見込み」は本節に数値を載せない。数値を載せない以上、受け入れ条件のうち「段ごとの時間がレポートにある」は未達で、§57.6 の手順で計測して追記する。
- 安全面の規則だけで決まる判定（K1・K3 の不採用）は、計測を待たずに確定する。
- 製品コード（`crates/*`）と配布物（`templates/`・dist・`bench/csr`）は変えていない。

### 57.3 update 1 op の呼び出し回数（コードの数え上げ）

本ベンチの update は 1,000 行・1 行 2 束縛（id・label、いずれもテキスト）で、label が 100 行で変わる。`TemplateList::apply` の行ループと `fill`（`owned_dom.rs` の `State::List` のクロージャ）をコードで数えた値。

| 処理 | 回数 / op |
|---|---|
| 行の take・`fill`・push | 1,000 |
| `row_value`・`checked`・`find_slot_at`・`read_prev`・`needs_write` | 各 2,000 |
| DOM 書き込み（`set_node_value`）・`set_prev_from` | 各 100 |

`fill` は束縛ごとに `row_value` → `write`（`Binding::checked` → `write_op` → `set_at`）→ `find_slot_at` → `apply_slot`（`read_prev` → `needs_write`）の順で進み、値が違うときだけ DOM と `set_prev_from` に進む。`set_prev_from` は label が ` !!!` で伸びるため span の shift を伴う。

### 57.4 削減候補（見込みは計測後。安全機構への影響は先に判定）

| 候補 | 内容 | 安全機構への影響 | 判定 |
|---|---|---|---|
| K1 | 前回値と同じなら `checked` を省く（比較を検証の前へ移す） | 未検証の `&str` を受ける比較経路を増やす。`checked` の毎回の検証を弱める | 不採用 |
| K2 | `find_slot_at` の hint 確認の簡略化 | 別テンプレートの束縛の拒否は維持する | 未検証（`findslot-x8` の傾きで §57.1 により判定） |
| K3 | `read_prev` の範囲確認を省く | 不一致時の fail-closed を弱める | 不採用 |
| K4 | 行の値を一括で受け取る形（`row_value` のクロージャ経由・束縛ごとの `Cow` の費用） | `OwnedView` の API の変更を伴う | 未検証（`value-x8` の傾きで判定） |
| K5 | `write` → `write_op` → `set_at` の match の重複を除く | 変えない | 未検証（`fill-x8` の傾きと 4 段の和の差で判定） |
| K6 | `set_prev_from` の span の shift（伸びる label） | 前回値の保持は維持する | 未検証（`setprev-x8` の傾きは shift を含まない下限の参考値。shift を含む上限はこの構成では評価できない） |
| K7 | ループの骨格（take・push） | 変えない | 参照のみ（C4 と重なる） |

新しい候補の起票は、ユーザー承認を得てから行う。

### 57.5 限界

- x8 の傾きは上限の目安。`setprev-x8` は同じ長さの経路なので shift を含まず下限の目安、`move-x8` は最適化で一部が消えうる下限の目安。
- 本ベンチはテキスト束縛だけで、URL 属性の検証は走らない。
- paint・P/E コアは測らない。
- full の DOM 時間は per-call 計時の偏りを持つ上限の参考値。
- BASE は計画時点の `origin/main`（`5b417a4b5`）で固定した。計測時点の main との差は計測時に記録する。

### 57.6 再現手順と生データ

```bash
(cd bench/csr && npm ci --ignore-scripts)
bash bench/update-stage-timing/spike.sh check
bash bench/update-stage-timing/session.sh <出力ディレクトリ>   # 共有計測機。pin の wasm-bindgen / wasm-opt、BENCH_CHROMIUM
```

計測後は `docs/reports/assets/update-op-breakdown-4556/` に `raw/`・`agg/`・`env.txt`・`build-sha.txt` を置き、§57.2 と本節以降の表を更新する。現時点の同ディレクトリは未実施の旨の `README.txt` だけを持つ。
