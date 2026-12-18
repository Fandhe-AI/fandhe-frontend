# bench/quiet

計測前の「静かさ」判定。プロセス名の一覧に頼らず、CPU 使用率と load で判定する（#4552）。Node 組み込みのみで依存はない。

## 判定規則

5 秒おきに 3 標本を取り、次のどれかに当たれば静かでない。

| 規則 | 条件 |
|---|---|
| `sustained` | 除外対象以外の同じ pid が、連続 2 標本で CPU 10% 以上 |
| `spike` | 除外対象以外のプロセスが、1 標本でも CPU 20% 以上 |
| `load` | 1 標本でも 1 分 load average が 3 以上 |
| `error` | `ps` の失敗・出力の解析不能・load を取れない（静かと見なさない） |

- 「続く」を選んだ理由: 確定済み §48 の quiet.log（1098 標本）を再生すると、旧規則で静かだった 314 標本のうち、単発 10% では 59 件（約 19%）が当たり、2 標本続きでは最大 24 件（約 8%）に収まる。launchd・cfprefsd 等の平常時の 10〜19% で gate が通らなくなるのを避ける。§52 の記録では、一覧にない実行ファイルが 10% 以上だった 22 行のうち 19 行が前の行から続いており、本規則で当たりにできる。
- 除外対象は名前でなく系譜で決める: 判定プロセス自身・その子孫（`ps`）・直接の親（ドライバーのシェル）。それより上の祖先（端末・tmux・エージェント CLI 等）は数える。pid 0・1 は親でも含めない（前のランの終わった子が launchd へ付け替えられても数える）。名前で除くのは互換のための sshd / sshd-session だけで、名前による包含の一覧は持たない。
- 他の利用者のプロセスは止めない（kill / pkill / killall を使わない）。

## 使い方

```
node bench/quiet/check.mjs --label "t2 r3 fandhe-base-plain" --log <quiet.log のパス>
```

- 任意: `--cpu-pct 10 --sustain 2 --spike-pct 20 --max-load1 3 --samples 3 --interval 5`（正の数のみ、`--samples` と `--sustain` は正の整数のみ。使った値は毎行ログに出る）
- 終了コード: 0 = 静か、1 = 当たり、2 = エラー（引数不正を含む）。標準出力は verdict だけ。
- ドライバーの約束（`session.sh` が実装、リポジトリ外のドライバーも同じ CLI を呼ぶことを推奨）: ラン直前は最大 120 秒待ち、なお当たればそのラウンドを捨てて末尾で 1 回やり直す。開始前は 30 秒おきに 10 回の通過を求める。待ちの合計は 4 時間までで、超えたら events.log に `UNVERIFIED` を書いて終える。

## ログ書式

1 回の確認につき 1 行。時刻はローカル時刻（`events.log` の `date '+%F %T'` と同じ書式）。

```
2026-01-01 00:00:00 t2 r3 fandhe-base-plain verdict=busy rule=cpu>=10%x2,spike>=20%,load1<3 samples=3 load1=[1.2,1.2,1.3] hits=[sustained other-uid 87.6@s1-2]
```

hit は「規則・同じ uid か他か・CPU%・標本番号」だけで、プロセス名・pid・利用者名・ホスト名・絶対パスは書かない。`label` はラン番号などの識別子で、許可文字（英数字と `._:#@+=-` と空白）以外は `_` に置き換える。

## テストと再現

```
node bench/quiet/judge.test.mjs && node bench/quiet/check.test.mjs
```

`check.test.mjs` は busy ループの兄弟プロセスを起こして検出（exit 1・`sustained`・CPU 10% 以上・名前などが記録にない）を確かめる（カンマ小数のロケール `de_DE.UTF-8` での実行も含む。約 20 秒、CI 非常設）。`ps` はロケールを `LC_ALL=C` に固定して呼ぶ。手動の再現は、別端末で `yes > /dev/null` を起こし、`node bench/quiet/check.mjs --label smoke --log "$(mktemp)"` が exit 1 と `sustained` になることを見てから、自分で起こした `yes` を止める。
