# Pages デプロイ失敗時の確認と復旧手順（イシュー #3914）

## 1. 前提

- 対象は `.github/workflows/docs-site.yml` です。`build` ジョブが docs サイトを生成し、`deploy` ジョブが `Fandhe-AI/actions` の `pages-deploy.yml` で GitHub Pages へ配信します。
- Pages の Source は `GitHub Actions`（`build_type: workflow`）です。
- 同時実行は `concurrency.group: docs-site-pages-${{ github.ref_protected }}-${{ github.ref }}`（保護状態と ref ごとの別グループ。`main` は `docs-site-pages-true-refs/heads/main`、`Main` のような未保護の ref は別グループです。残る例外は大文字小文字だけが違い保護状態も同じ ref で、現在の ruleset は `main` だけを保護しています）、`cancel-in-progress: false` です。実行中の配信は中断されず、待機できる run は最新の 1 件だけです。
- `Fandhe-AI/actions` の #226 で Pages 成果物名が run と attempt ごとに一意になり、再実行しても成果物名の重複では失敗しなくなりました。

以降のコマンドは同じシェルで実行します。

## 2. 失敗の確認

```bash
R=Fandhe-AI/fandhe-frontend
RUN_ID=123456789 # 失敗した run の ID

gh api "repos/$R/pages" --jq .build_type
gh run view "$RUN_ID" -R "$R" --json headBranch,headSha,jobs \
  --jq '.headBranch, .headSha, (.jobs[] | "\(.name): \(.conclusion)")'
gh run view "$RUN_ID" -R "$R" --log-failed
```

- `build_type` が `workflow` でない場合は、Settings → Pages で Source を `GitHub Actions` に設定します。
- `build` が失敗している場合は、ログで原因を確認します。コードや設定が原因なら、修正を `main` へ入れます。修正のコミットで `docs-site` の run が起動しない場合（`paths` フィルタの対象外）は、§3 の手順で新しい run を起こします。
- `deploy` だけが失敗している場合は、§3 へ進みます。

## 3. 復旧

先に Actions の画面で `docs-site` の待機中・実行中の run を確認します。`main` の先端の run が動いている場合は、その完了を待ちます。

基本の手段は、`main` の先端から新しい run を起こすことです。

```bash
gh workflow run docs-site.yml -R "$R" --ref main
```

`docs-site.yml` の `build` ジョブは、先頭のガードステップで `main` 以外の ref からの実行を build の前に失敗させます（#3927）。これは誤操作防止と多層防御で、配信の境界は環境 `github-pages` の `branch:main` 制限です。手動実行は指定した ref 側のワークフローファイルを使うため、拒否されるのはガードを含む版に限ります。`--ref main` を指定します。

失敗した run のコミットが `main` の先端と同じで、#226 以降の `pages-deploy.yml` で動いた run であれば、失敗したジョブだけを再実行することもできます。

```bash
gh run rerun "$RUN_ID" --failed -R "$R"
```

`main` が進んでいる場合は再実行しません。再実行は失敗した run の古いコミットを配信するため、公開中のサイトが巻き戻ります。どちらを使うか判断できない場合は、新しい run を起こします。

## 4. 配信の確認

Pages は `build_type: workflow` のため、`pages/builds/latest` は使えません。対象 run のジョブの結果と公開 URL で確認します。新しい run を起こした場合は、`RUN_ID` をその run の ID に置き換えます。

```bash
gh run view "$RUN_ID" -R "$R" --json conclusion,headSha,jobs \
  --jq '.conclusion, .headSha, (.jobs[] | "\(.name): \(.conclusion)")'

curl -sS -o /dev/null -w '%{http_code}\n' "$(gh api "repos/$R/pages" --jq .html_url)"
```

- run の `conclusion` と、`Deploy to GitHub Pages / Deploy to GitHub Pages` ジョブの結果が `success` で、`headSha` が復旧対象のコミットであること。
- 公開 URL が `200` を返すこと。CDN のキャッシュで旧版が返ることがあるので、復旧対象の変更を含むページがある場合は本文も確認します。

## 5. 限界

- この手順は、同時に動く run との競合を機械的に判定しません。どの run を起こすかは、担当者が Actions の画面を見て判断します。
- #226 の再実行は、成功した run の `Deploy` ジョブ（run 45155465098 の attempt 2）で確認しました。実際に失敗した run の再実行は確認していません。
