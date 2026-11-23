# Pages デプロイ失敗時の確認と復旧手順（イシュー #3914）

## 1. 前提

- 対象は `.github/workflows/docs-site.yml` です。`build` ジョブが docs サイトを生成し、`deploy` ジョブが `Fandhe-AI/actions` の `pages-deploy.yml` で GitHub Pages へ配信します。
- Pages の Source は `GitHub Actions`（`build_type: workflow`）です。
- 同時実行は `concurrency.group: docs-site-pages`、`cancel-in-progress: false` です。実行中の配信は中断されず、待機できる run は最新の 1 件だけです。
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
- `build` が失敗している場合は、ログで原因を確認します。コードや設定が原因なら、修正を `main` へ入れます。
- `deploy` だけが失敗している場合は、§3 へ進みます。

## 3. 復旧

先に Actions の画面で `docs-site` の待機中・実行中の run を確認します。`main` の先端の run が動いている場合は、その完了を待ちます。

基本の手段は、`main` の先端から新しい run を起こすことです。

```bash
gh workflow run docs-site.yml -R "$R" --ref main
```

失敗した run のコミットが `main` の先端と同じで、#226 以降の `pages-deploy.yml` で動いた run であれば、失敗したジョブだけを再実行することもできます。

```bash
gh run rerun "$RUN_ID" --failed -R "$R"
```

`main` が進んでいる場合は再実行しません。再実行は失敗した run の古いコミットを配信するため、公開中のサイトが巻き戻ります。どちらを使うか判断できない場合は、新しい run を起こします。

## 4. 配信の確認

Pages は `build_type: workflow` のため、`pages/builds/latest` は使えません。run とデプロイの記録、公開 URL で確認します。新しい run を起こした場合は、`RUN_ID` をその run の ID に置き換えます。

```bash
gh run view "$RUN_ID" -R "$R" --json conclusion,headSha

DEPLOYMENT_ID=$(gh api "repos/$R/deployments?environment=github-pages&per_page=1" --jq '.[0].id')
gh api "repos/$R/deployments/$DEPLOYMENT_ID" --jq .sha
gh api "repos/$R/deployments/$DEPLOYMENT_ID/statuses?per_page=1" --jq '.[0].state'

curl -sS -o /dev/null -w '%{http_code}\n' "$(gh api "repos/$R/pages" --jq .html_url)"
```

- run の `conclusion` が `success` であること。
- デプロイの SHA が run の `headSha` と一致し、状態が `success` であること。別の run が後から配信している場合は一致しないので、Actions の画面でその run を確認します。
- 公開 URL が `200` を返すこと。CDN のキャッシュで旧版が返ることがあるので、復旧対象の変更を含むページがある場合は本文も確認します。

## 5. 限界

- この手順は、同時に動く run との競合を機械的に判定しません。どの run を起こすかは、担当者が Actions の画面を見て判断します。
- #226 の再実行は、成功した run の `Deploy` ジョブ（run 45155465098 の attempt 2）で確認しました。実際に失敗した run の再実行は確認していません。
