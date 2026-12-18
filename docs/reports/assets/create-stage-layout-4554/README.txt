#4554 の計測の生データ（§53）。計測機のホスト名・利用者名・絶対パスは含めない。
- counters-fandhe.json / counters-vanilla.json: 決定的なカウンタ（BASE 41fc0aff3）
- dom-shape-*.json: create 後の #bench-table の形
- raw/: 採れた 1 セッション（attempt 2）の全 65 ランの JSONL、events.log、quiet.log、build-sha.txt
- agg/: 構成別に (ラウンド順で) 連結した JSONL と aggregate.md（n=5。参考値）
- env.txt: 計測機の環境
有効なセッションは 1 つだけ（規則の最小は 2）。時間の結論には使わない。layout-probe は静かな状態を得られず未実施。
