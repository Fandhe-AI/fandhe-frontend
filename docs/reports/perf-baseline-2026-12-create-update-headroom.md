# create_op・update_op の余地（§42、#4485）

## 状態

- 本ファイルは #4485 の途中成果で、Mac mini での判定計測は未実施（未検証）。受入基準（p50 が 0.1 ms 刻みで 1 段下がる）を満たしたとは主張しない。
- `bench/owned-stage-timing/` の BASE は `207b79f7` に固定されており、`stage-marks.patch`・`no-strip.patch` は現在の main に当たらない（`git apply --check` で確認）。`no-checked.patch`・`checked-x8.patch` は当たる。工程別の取り直しには道具の更新が先に要る。

## 判定ルール（計測前に固定）

| 系列 | 上限 | 合格 |
|---|---|---|
| create_op_ms | 1.400 | 5 ランの p50 の下側中央値が 1.300 以下 |
| update_op_ms | 0.200 | 同 0.100 以下 |

- 他の系列は #4443 の値の +5% 以内（create_ms 7.100 / update_ms 1.600 / clear_ms 0.600 / clear_op_ms 0.500）。
- 全ランで `rows_ok`・`escape_ok` が真。
- 量子化から逆算した mean の目標は update_op が 0.140 以下、create_op が 1.330 以下。

## 実装した削減

- `TemplateList::update` が、新しいキー列を検証済みの現在のキー列と要素ごとに完全比較し、一致するときだけ `validate_keys` とキー列の再確保を省く。
  - 一致しなければ従来どおり検証する。fail-closed 後は `keys` が空なので非空の列とは一致せず、検証と再構築が走る。
  - 書き込みの入口（`BoundValue`）・型確認・属性 sink の再検証には触れていない。
- 寄与の大きさは未測定。update の `validate_keys` は #4397 の計測で update の約 17% だったが、現在値は取り直していない。

## 採らなかった候補

- `find_slot` の添字渡し・`instantiate` の確保集約・`apply` の Vec 削減は、工程別の数字で寄与を確かめてから判断する（未実施のため未実装）。
- 安全機構（`checked`・型確認・前回値の保持・`unchecked_into` への置換）を弱める案は採らない。

## 未検証・後続

- Mac mini での 5 ラン交互計測、工程別の表、下げられない場合の理由の記録。
- 後続の起票は未起票。起票は承認を得てから行う。
