### 差の再現（G）

fandhe-base − vanilla-base: 0.062 [0.046, 0.070] ms、正 15 / 負 0 / n 15、p = 0.0001。再現した。

### 段の帰属（S）

| 区間 | fandhe ms 中央値 [範囲] |
|---|---|
| entry | 0.002 [0.001, 0.002] |
| lookup | 0.000 [0.000, 0.001] |
| state_drop | 0.013 [0.013, 0.014] |
| apply_entry | 0.000 [0.000, 0.000] |
| keys | 0.000 [0.000, 0.000] |
| validate | 0.000 [0.000, 0.000] |
| take | 0.000 [0.000, 0.000] |
| reconcile_pre | 0.000 [0.000, 0.000] |
| text_content | 0.491 [0.474, 0.499] |
| reconcile_post | 0.000 [0.000, 0.000] |
| slots_prep | 0.000 [0.000, 0.001] |
| row_drop | 0.021 [0.020, 0.024] |
| commit_keys | 0.000 [0.000, 0.000] |
| keys_drop | 0.000 [0.000, 0.000] |
| tail | 0.000 [0.000, 0.000] |
| exit | 0.001 [0.001, 0.002] |

| 区間 | vanilla ms 中央値 [範囲] |
|---|---|
| entry | 0.001 [0.000, 0.001] |
| state | 0.001 [0.000, 0.001] |
| query | 0.001 [0.000, 0.001] |
| frag | 0.003 [0.002, 0.003] |
| text_content | 0.462 [0.456, 0.475] |
| append | 0.000 [0.000, 0.001] |
| exit | 0.001 [0.000, 0.001] |

- text_content の差（fandhe − vanilla）: 0.029 [0.012, 0.041] ms
- fandhe だけの段 − vanilla の text 以外の段: 0.034 [0.032, 0.036] ms
- マーク構成どうしの op 差との残差: 0.000 [-0.000, 0.000] ms（|残差| ≤ 0.010 なら説明済み）

### text_content の差の階段（T）

| 段 | 内容 | text_content の差 ms 中央値 [範囲] | 正/負 | p | 判定 |
|---|---|---|---|---|---|
| vanilla-shape − vanilla-timed | 外枠を fandhe にそろえる | -0.001 [-0.009, 0.011] | 6/9 | 0.6072 | 差なし |
| vanilla-clone − vanilla-shape | 雛形の複製・走査・nodeValue で組み立てる | -0.001 [-0.007, 0.013] | 6/9 | 0.6072 | 差なし |
| vanilla-like − vanilla-clone | tr とテキスト 2 個の参照を保持する | 0.002 [-0.010, 0.008] | 11/4 | 0.1185 | 差なし |
| fandhe-timed − vanilla-like | 残差（fandhe − vanilla-like） | 0.027 [0.007, 0.035] | 15/0 | 0.0001 | 差あり |

結論（境界を除く最初の「差あり」）: resid

### text_content の差の原因

前提（G が再現し、fandhe-timed − vanilla-timed が差あり）: 成立

| 検定 | text_content の差 ms 中央値 [範囲] | 正/負 | p（Holm 補正後） | 判定 |
|---|---|---|---|---|
| P1: fandhe-timed − fandhe-norefs | 0.013 [-0.015, 0.035] | 14/1 | 0.0020 | 差あり |
| P2: vanilla-extable − vanilla-clone | 0.001 [-0.004, 0.005] | 10/5 | 0.3018 | 差なし |

| 補助（補正なし。単独では原因と断定しない） | text_content の差 ms 中央値 [範囲] | 正/負 | p | 判定 |
|---|---|---|---|---|
| 残り: fandhe-norefs − vanilla-clone | 0.017 [-0.008, 0.027] | 10/5 | 0.3018 | 差なし |
| 内訳: fandhe-timed − fandhe-sharedref | 0.014 [-0.000, 0.051] | 14/1 | 0.0010 | 差あり |
| 持ち方: vanilla-map − vanilla-clone | 0.002 [-0.003, 0.014] | 12/3 | 0.0352 | 差なし |
| 持ち方: vanilla-weakref − vanilla-clone | 0.004 [-0.006, 0.008] | 11/4 | 0.1185 | 差なし |
| 持ち方: vanilla-extable − vanilla-clone | 0.001 [-0.004, 0.005] | 10/5 | 0.3018 | 差なし |
| ページ骨格: vanilla-page − vanilla-extable | -0.000 [-0.013, 0.014] | 7/8 | 1.0000 | 差なし |
| 呼ぶ側: fandhe-timed − fandhe-jsset | -0.003 [-0.014, 0.009] | 4/11 | 0.1185 | 差なし |

説明できた割合（÷ fandhe-timed − vanilla-timed、ラウンドごとの中央値 [範囲]。要因どうしは重なりうるので足し合わせない）: 参照を外す 0.49 [-1.27, 2.00]、vanilla に同じ持ち方 0.05 [-0.21, 0.29]。

境界（set_textContent の内側の時間で説明できる割合。ラウンドごとの中央値 [範囲]、0.8 以上で外す）: 0.38 [-1.09, 2.15]、n 15。境界・glue は原因から外せない（寄与は未検証）

結論: fandhe 側の参照が効くが、vanilla の模擬では再現しない。機構は未検証

### clear 全体の対の差（op）

vanilla-like − vanilla-base: 0.003 [-0.003, 0.010] ms、p = 0.1185。
fandhe-base − vanilla-like: 0.058 [0.045, 0.068] ms、p = 0.0001。

