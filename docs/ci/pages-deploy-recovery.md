# Pages デプロイ失敗時の確認と復旧手順（イシュー #3914）

## 1. 対象と前提

- 対象: `.github/workflows/docs-site.yml`。`build` ジョブで docs サイトを生成して `pages-dist` を artifact として上げ、`deploy` ジョブが Fandhe-AI/actions の `pages-deploy.yml`（reusable workflow）を呼び出して GitHub Pages へ配信します。
- Pages の Source は `GitHub Actions`（`build_type: workflow`）であることが前提です。この設定がない場合、`build` は成功し `deploy` のみが失敗します（経緯は `docs-site.yml` 冒頭コメントを参照）。
- 起動契機は 2 つです。
  - `main` への push のうち、`docs-site.yml` の `paths` フィルタに一致する変更。フィルタに一致しない push では起動しません。
  - `workflow_dispatch`（手動起動）。
- 同時実行は `concurrency.group: docs-site-pages`、`cancel-in-progress: false` です。実行中のデプロイは中断されず、後続の run は待機します。待機できるのは最新の 1 件だけで、それより古い待機中の run はキャンセルされます。

## 2. 背景: Pages 成果物名の変更

`Fandhe-AI/actions` の #226（マージコミット `4105e5073`、2026-11-23）で、Pages 成果物名が `<artifact-name>-pages-<run_id>-<run_attempt>` へ変わりました。

- 以前は成果物名が固定の `github-pages` でした。前回の実行で Pages 成果物のアップロードまで成功していると、再実行時に同名の成果物が重複して失敗していました。
- 現在は run ごと・attempt ごとに名前が一意になるため、再実行しても重複では失敗しません。
- 確認状況: run 45155465098 の attempt 2 で確認しました。ただし、この確認は成功した run の `Deploy` ジョブを再実行して行ったものです。実際に失敗した run を再実行して確かめた結果ではありません。

## 3. 復旧手段の選び方

以降のコマンドは同じシェルで実行します。`RUN_ID` の値は失敗した run の ID に置き換えます。

```bash
R=Fandhe-AI/fandhe-frontend
RUN_ID=123456789

# Pages の Source
gh api "repos/$R/pages" --jq .build_type

# 対象の run
gh api "repos/$R/actions/runs/$RUN_ID" --jq '{path, head_branch, status, conclusion, head_sha}'
RUN_SHA=$(gh api "repos/$R/actions/runs/$RUN_ID" --jq .head_sha)

# main の先端コミット
gh api "repos/$R/git/ref/heads/main" --jq .object.sha

# 失敗したジョブ
gh run view "$RUN_ID" -R "$R" --json jobs --jq '.jobs[] | select(.conclusion == "failure") | .name'

# 復旧前の配信（§4 で後退の確認に使う）
DEPLOYED_BEFORE=$(gh api "repos/$R/deployments?environment=github-pages&per_page=1" --jq '.[0].sha')

# 未完了の docs-site の run を全ページから取得する（`<id> <status> <head_sha>`。取得に失敗すると非 0 で終わる）
active_runs() {
  gh api --paginate "repos/$R/actions/workflows/docs-site.yml/runs?per_page=100" \
    --jq '.workflow_runs[] | select(.status != "completed") | "\(.id) \(.status) \(.head_sha)"'
}

# エラーが出ないことと、未完了の run の有無を確認する
active_runs

# run が使った pages-deploy.yml の版（成果物名の一意化を含むか）
PAGES_SHA=$(gh api "repos/$R/actions/runs/$RUN_ID" --jq '.referenced_workflows[]
  | select(.path | startswith("Fandhe-AI/actions/.github/workflows/pages-deploy.yml")) | .sha')
gh api "repos/Fandhe-AI/actions/compare/4105e5073177a78bdfeee49480fd4ac870d65ba3...$PAGES_SHA" --jq .status
```

結果を次のとおり判断します。

- **Pages の Source:** `build_type` が `workflow` でない場合や Pages が未設定の場合は、再実行でも新しい run でも同じ失敗になります。先に Settings → Pages で Source を `GitHub Actions` に設定します。
- **対象の run:** `path` が `.github/workflows/docs-site.yml`、`head_branch` が `main`、`status` が `completed`、`conclusion` が `failure` であることを確認します。違う場合は再実行しません。
- **失敗したジョブ:** `build: docs site (SSG + linkcheck)` が失敗している場合、`pages-dist` は作られていません。`gh run view "$RUN_ID" -R "$R" --log-failed` で原因を確認します。コードや設定が原因なら、修正を `main` へ入れます。一時的な失敗と判断できる場合だけ §3.2 で新しい run を起こします。`Deploy to GitHub Pages` だけが失敗している場合は、次の項目へ進みます。
- **待機中・実行中の run:** §3.1 の再実行は、未完了の run がある間は行いません。古い run を再実行すると、新しい run を待機枠から押し出し、古いコミットが最後に配信されることがあります。§3.2 の扱いは同節に記載します。
- **`pages-deploy.yml` の版:** 比較結果が `identical` または `ahead` なら一意化を含みます。失敗ジョブだけの再実行は、reusable workflow を初回と同じコミットで使います。`behind` や `diverged` の場合、または版を確認できない場合は、再実行しても同じ衝突で失敗し得るので §3.2 へ進みます。

### 3.1 すべての条件を満たし、SHA が一致する場合: 失敗したジョブだけ再実行する

§3.3 で `pages-dist` が残っていることを確認してから実行します。次のコマンドは、直前にもう一度 `main` の先端と実行中の run を確認し、条件を満たすときだけ再実行します。

```bash
HEAD_NOW=$(gh api "repos/$R/git/ref/heads/main" --jq .object.sha) \
  && test "$HEAD_NOW" = "$RUN_SHA" \
  && ACTIVE=$(active_runs) \
  && test -z "$ACTIVE" \
  && gh run rerun "$RUN_ID" --failed -R "$R"
```

何も実行されずに終わった場合は、§3 の確認からやり直します。

### 3.2 SHA が一致しない場合や §3.1 の条件を満たさない場合: 新しい run を起こす

`main` が失敗した run の後に進んでいる場合は、`gh run rerun` を使いません。再実行は失敗した run の古いコミットを配信するため、新しい内容で公開されていたサイトが古い内容へ戻ります（巻き戻り）。`main` の現在の先端から新しい run を起こします。`--ref main` 以外では起動しません。

```bash
RUN_ID=
if ! MAIN_SHA=$(gh api "repos/$R/git/ref/heads/main" --jq .object.sha) || [ -z "$MAIN_SHA" ] \
  || ! ACTIVE=$(active_runs); then
  echo 'could not check main or active runs' >&2
elif printf '%s\n' "$ACTIVE" | grep -q " $MAIN_SHA\$"; then
  echo 'a run for the current main is already active' >&2
elif OUT=$(gh workflow run docs-site.yml -R "$R" --ref main 2>&1); then
  printf '%s\n' "$OUT"
  RUN_ID=$(printf '%s\n' "$OUT" | grep -oE 'actions/runs/[0-9]+' | tail -1 | cut -d/ -f3)
  echo "RUN_ID=$RUN_ID"
else
  printf '%s\n' "$OUT" >&2
  echo 'workflow dispatch failed' >&2
fi
```

`could not check main or active runs` と表示された場合は起動していません。照会できるようになってからやり直します。

`a run for the current main is already active` と表示された場合も起動していません。`main` の先端の run が未完了なので、その完了を待ち、結果で復旧の要否を判断します。

未完了の run が古いコミットのものだけの場合は起動します。新しい run が待機枠に入るので、古い待機中の run は置き換えられます。実行中の古い run は完了まで動きますが、その後に新しい run が `main` の先端を配信します。

起動に失敗した場合、権限不足などの明確な拒否なら、原因を解消してから起動し直します。接続エラーなど応答を確認できなかった場合は、run が作られていることがあります。`gh run list -R "$R" --workflow docs-site.yml --event workflow_dispatch --limit 5` で確認してから起動し直します。

起動に成功した場合、`RUN_ID` は `gh workflow run` が返す run の URL から取得します。空の場合は、一覧の最新の run を推測で採用しません。同じ `main` に別の担当者の起動があると取り違えるためです。Actions の画面で自分の起動した run を特定できるまで、§4 の確認を保留します。

### 3.3 入力成果物 `pages-dist` が期限切れの場合

`deploy` の再実行には `build` で上げた `pages-dist` が必要です。再実行の前に、成果物が残っていることを確認します。

```bash
gh api "repos/$R/actions/runs/$RUN_ID/artifacts" \
  --jq '.artifacts[] | select(.name == "pages-dist") | "\(.name) expired=\(.expired)"'
```

`expired=true` と表示された場合、または何も表示されない場合は再実行できません。SHA の一致にかかわらず、§3.2 のとおり新しい run を起こします。

## 4. 配信の確認

再実行または新しい run の完了後に、次の 4 点をすべて確認します。

1. run の結論とジョブの状態

   ```bash
   gh run view "$RUN_ID" -R "$R" --json conclusion,headSha,jobs
   ```

   `conclusion` が `success` で、`build` と `deploy` のジョブがいずれも成功していることを確認します。`deploy` だけを再実行した場合も、再実行しなかった `build` は前の attempt の結果のまま一覧に含まれます（run 45155465098 の attempt 2 で確認）。

2. 最新のデプロイのコミット

   ```bash
   # 最新のデプロイ
   DEPLOYMENT_ID=$(gh api "repos/$R/deployments?environment=github-pages&per_page=1" --jq '.[0].id')
   DEPLOYED_SHA=$(gh api "repos/$R/deployments/$DEPLOYMENT_ID" --jq .sha)
   echo "$DEPLOYED_SHA"

   # 復旧前の配信からの変化
   gh api "repos/$R/compare/$DEPLOYED_BEFORE...$DEPLOYED_SHA" --jq .status

   # 配信後に main へ入った変更
   MAIN_SHA=$(gh api "repos/$R/git/ref/heads/main" --jq .object.sha)
   gh api "repos/$R/compare/$DEPLOYED_SHA...$MAIN_SHA" --jq '.files[].filename'
   ```

   `DEPLOYED_SHA` が手順 1 の `headSha` と一致し、復旧前の配信からの変化が `identical` または `ahead` であることを確認します。そうでない場合は、別の run が配信したか、配信が巻き戻っています。未完了の run を確認し、なければ §3.2 で新しい run を起こします。

   追加の配信が必要かは、最後のコマンドの結果で判断します。何も表示されなければ不要です。ファイルが表示され、`docs-site.yml` の `paths` に一致するものがある場合は、先端の run が未完了でないことを確認して §3.2 で新しい run を起こします。一致するものがなければ不要です。一覧は 300 件までなので、300 件表示された場合は一致するものがあるとみなします。

3. デプロイの状態

   ```bash
   gh api "repos/$R/deployments/$DEPLOYMENT_ID/statuses?per_page=1" --jq '.[0].state'
   ```

   `success` を返すことを確認します。

4. 公開 URL の応答

   ```bash
   PAGES_URL=$(gh api "repos/$R/pages" --jq .html_url)
   curl -sS -o /dev/null -w '%{http_code}\n' "$PAGES_URL"
   ```

   `200` を返すことを確認します。CDN のキャッシュで旧版が返ることがあるので、復旧対象の変更を含むページがある場合は、その本文が更新されていることも確認します。

`pages/builds/latest` は `build_type: workflow` の場合に使えないため、配信の確認には使いません。

## 5. 限界と未確認事項

- 初回に成果物が見つからない一時的な失敗（`actions/deploy-pages#451`）は、本文書の対応（成果物名の一意化）では防げません。この失敗が起きた場合は、§3 の手順で再実行または新しい run の起動を検討します。
- 実際に失敗した run を `gh run rerun --failed` で再実行して成功することは、本文書作成時点では確認していません（§2 の確認範囲を参照）。
- §3.1 の確認から再実行までのわずかな間に `main` が進むと、古いコミットが配信されることがあります。この場合は §4 の手順 2 で検知し、§3.2 で新しい run を起こします。
- 成果物の保持期間の値は本文書に記載していません。期限切れは §3.3 の `expired` で判定します。
