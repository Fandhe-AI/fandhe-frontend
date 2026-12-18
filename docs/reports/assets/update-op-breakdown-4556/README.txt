update-op-breakdown-4556 (#4556, §57)

状態: 計測は未実施（未検証）。
共有計測機（Mac mini）で 3 セッションを回す手順は数時間かかり、この作業の実行枠では完了できない。
手元機の数値は報告に使わない規則のため、
本ディレクトリに時間の生データ（raw/・agg/）は無い。

含むもの: 本ファイルのみ。
計測の再現手順は docs/reports/perf-baseline-2026-12-update-op-breakdown.md §57.6 を参照。
計測後は raw/（ランごとの JSONL・events.log・quiet.log・valid.list）、agg/（構成別 JSONL・aggregate.md）、
env.txt、build-sha.txt をここへ置く。
