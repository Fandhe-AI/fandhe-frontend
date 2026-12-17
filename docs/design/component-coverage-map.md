# ark-ui / chakra-ui / Radix / shadcn/ui 全コンポーネント対応表

**本文書のステータス**: 確定（イシュー #734、親 #733/#726）。正はコミット
`ab53c6b` 時点の `.agents/skills/ark-ui|chakra-ui/references/` 一覧
（ark-ui 90 件 / chakra-ui 269 件 / 計 359 件）。以後この文書を
Phase 3〜6（#736/#748/#757/#766 配下、#737〜#747・#749〜#756・#758〜#765・
#767〜#776 の 37 issue 相当）実装の正とする。保留・意図的非採用の評価軸・
再評価トリガーはイシュー #735 で `docs/policy/intentional-non-adoption.md`
§3.22〜§3.24（新規非採用確定）・§7（保留項目の記録）に確定記録済み。
§3 の実装済み mod 件数・§5 の区分は、2026-07-25 時点でイシュー #934 が
全件再実測し、それ以前の PR ごとの差分追記による蓄積ドリフト（headless-ui
38/pre-styled-ui 46 という過小計上）を是正済み。
イシュー #937（親 #925、トラッキング #924）で ark-ui / chakra-ui の 2 参照軸へ
**Radix UI を第 3 の参照軸**として追加した。Radix 側の一次記録は
`docs/design/radix-primitives-inventory.md`（Radix Primitives、`radix-ui/website`
commit `bb42408` pin・取得日 2026-07-25）と `docs/design/radix-themes-survey.md`
（Radix Themes、取得日 2026-07-25）であり、区分判定（実装済み/実装対象/保留/
意図的非採用/参照対象外/対象外）は両書がいずれも #937 へ委ねた事実に基づき
本書 §5 で確定した。
イシュー #1676（親 #1669、Phase 13）で参考サイト再突合の判定を §11 に記録し、
§5 の code-block / prose / checkbox-card / radio-card 行と Part E（toc）を
更新した。
イシュー #2004（親 #2002、トラッキング #2001）で ark-ui / chakra-ui / Radix
UI の 3 参照軸へ **shadcn/ui を第 4 の参照軸**として追加した。
位置づけの決定記録は `docs/design/shadcn-reference-adoption-policy.md`
（イシュー #2003 で作成）が担う。#2004 時点の位置づけは「補完参照」だったが、
2026-09-07 のユーザー判断（#2153、同文書 §8）で chakra-ui / Radix Themes /
shadcn-ui の 3 者主基準の 1 つへ改訂された（競合は部品ごと判断、golden 純
追加原則・headless-ui の ark-ui 一次参照は不変）。
shadcn/ui 側の一次記録は `docs/design/shadcn-inventory.md`（`shadcn-ui/ui`
commit `5c7072d` pin・取得日 2026-09-07）であり、区分判定（実装済み/
実装対象/保留/意図的非採用/参照対象外/対象外）は本書 §5・§12 で確定した。
会話系 4 部品（message/bubble/attachment/marker）・questionnaire・
message-scroller・data-table の判定根拠の詳細は #2006 が §12 へ転記する
（本書 §7 参照）。
イシュー #2097（親 #2096、Phase 7）で Phase 1〜3（#2008/#2025/#2042、
46 issue、49 部品）・Phase 5（#2076、Charts 10 issue）の shadcn/ui 突合判定を
§12.4/§12.5 へ転記し、Phase 4〜8 完了を受けて §12.1〜§12.3 の陳腐化記述
（配線・詳細突合の「別途」「予定」表記）を実装済みへ更新した。

## 1. 背景

親ツリー #726（Phase 2 親: #733）は、ark-ui / chakra-ui の全コンポーネント
網羅を「コミット `ab53c6b` の `.agents/skills/ark-ui|chakra-ui/references/`
一覧」を正として進める。本書新設以前は、実装済み・実装対象・保留・意図的
非採用の別を機械確認可能な形で一覧化した恒久文書がなく、Phase 3〜6 の実装
が参照すべき正が issue 本文（#726 のサマリー）にしか存在しなかった。

本書は references 配下 md **全件**（README・guides 等の非コンポーネント
文書を含む）を 1 行ずつ列挙した対応表であり、以後の Phase 3〜6 実装・
将来の追加検討はこの文書を参照する。

## 2. 区分の定義

| 区分 | 意味 |
|------|------|
| 実装済み | `fandhe-frontend-headless-ui` / `fandhe-frontend-pre-styled-ui` に mod として実装済み |
| 実装対象 | Phase 3〜6（#736/#748/#757/#766 配下）または Phase 8（#932/#959 配下、イシュー #937 で新規判定した Radix 差分）のいずれかの issue で実装予定。根拠・対応 issue 列に issue 番号を記載 |
| 保留 | 実装するか否かを本書時点では確定しない。既存（ark-ui/chakra-ui 由来）の保留は `docs/policy/intentional-non-adoption.md` §7（イシュー #735）に評価軸・再評価トリガーが記録済み。イシュー #937 で新規に判定した Radix 由来の保留は本書 §9 に再評価トリガーを記す（`intentional-non-adoption.md` §7 への転記は #959 の判断に委ねる）。Phase 13（#1669/#1676）で新規判定した保留は本書 §11 と `intentional-non-adoption.md` §7 の該当行を参照。shadcn/ui 突合（#2001 系）で新規判定した保留は本書 §12.2 と `intentional-non-adoption.md` §7 の該当行を参照（文言の正は §12.2） |
| 意図的非採用 | 既に非採用と確定済み（layout プリミティブ = #716/#724、高度入力系・JS ランタイム固有 utilities・装飾系の一部・chakra `Theme` = #735（同書 §3.22〜§3.24）で確定済み、**アプリケーションロジックを内包する UI 部品（Radix `Form`）= 2026-07-25 のユーザー判断（同書 §3.25 規則 1）で確定済み**等）。再導入提案には `docs/policy/intentional-non-adoption.md` の評価軸充足確認が必須 |
| 参照対象外 | イシュー #937 で新設。Radix 側に存在するが本リポジトリの参照軸に含めない部品。対象は Radix Themes の layout プリミティブ（Box/Flex/Grid/Container/Section）と Theme provider コンポーネントの計 6 件のみ。根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6。既存の意図的非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない |
| 対象外 | README・guides・overview・get-started・concepts 等、UI コンポーネントを指さない非コンポーネント文書。加えてイシュー #735 で商用テンプレート集（chakra-ui Pro blocks）・styling / theming 概念文書を本区分へ追加確定した。shadcn/ui Blocks（dashboard / sidebar / login / signup）も同じ「既存部品の合成例／商用テンプレート集」の扱いで本区分に含み、coverage-map へ新規行として追加しない（詳細・掲載可否の決定は `docs/design/docs-site-blocks-section.md`、イシュー #2007） |

### 2.1 UI 部品の責務境界（ユーザー判断 2026-07-25、`intentional-non-adoption.md` §3.25）

区分判定にあたっては、上表の各区分に加えて次の 2 規則を適用する。詳細・
評価軸・再評価トリガーは `docs/policy/intentional-non-adoption.md` §3.25、
実装時の厳守事項は `.claude/rules/coding-rust.md` を参照する。

- **規則 1（非採用）**: UI コンポーネント層が担うのは anatomy（構造）・
  アクセシビリティ（WAI-ARIA・キーボード操作）・表示状態（`data-*`）まで。
  バリデーション・送信処理・データ整形・永続化といったアプリケーション
  ロジックを内包する部品は、参照軸に存在しても実装しない。確定対象は
  Radix Primitives `Form` の 1 件（§5 Part D・§9 の該当行を参照）。
- **規則 2（層の割り当て）**: 参照元が primitives 層へ持ち込んでいる装飾・
  アニメーション・レイアウト計測の関心（Radix の `data-motion`、viewport
  測定等）は `fandhe-frontend-headless-ui` へ持ち込まず、必要なら上層の
  `fandhe-frontend-pre-styled-ui` の責務として設計する。部品を実装対象から
  外す規則ではなく層の割り当てを定める規則であり、適用対象は Radix
  Primitives `Navigation Menu`（§5 Part D・§9 の該当行を参照）。

「保留」区分のうち ark-ui/chakra-ui 由来の評価軸・再評価トリガーの詳細記録は
イシュー #735 で `docs/policy/intentional-non-adoption.md` §7 に確定済みで
あり、本書の「根拠・対応 issue」列からは同節への参照を行う。Radix 由来の
新規保留は本書 §9 を参照する。

## 3. 実装済み部品と lib.rs の突合手順

本節の数値は下記コマンドの出力そのものであり、PR ごとの差分追記による
更新を禁止する（イシュー #934。差分追記の蓄積が headless-ui 38 /
pre-styled-ui 46 という大幅ドリフトを生んだ）。数値を更新する場合は
必ず下記コマンドを再実行し、その出力をそのまま転記すること。

**基準日**: 2026-07-25 時点の実測（イシュー #934 で全件再実測）。

**除外集合の定義と根拠**: 除外基準は「ノード（`fandhe_frontend_core::Node`）
を返さない・anatomy を持たない非描画の基盤 mod」。

- headless-ui: `anatomy` / `aria` / `data_attrs` / `positioning` / `state` /
  `format` / `color` / `date`（`date` は `crates/headless-ui/src/date.rs`
  の module doc が「HTML を一切組み立てない」と明記する非描画の純計算
  モジュールであり、`format` / `color` と同一カテゴリのため同基準で除外）
- pre-styled-ui: `css` / `recipe` / `stylesheet` / `theme`
- 注記: `qr_encode`（headless-ui）・`class_attr`（pre-styled-ui）は
  `mod`（非 `pub`）宣言のため `^pub mod` 突合の対象外であり、除外パターンへ
  書く必要がない
- 注記: `charts` は名前空間 mod だが §5 に `charts/installation.md` /
  `charts/use-chart.md` の 2 行が割り当て済みのため計上に含める（この方針の
  恒久化は §7 参照）

**突合コマンド**（`^pub mod (...);$` の完全一致でアンカーする。部分一致の
`grep -vE 'css|recipe|stylesheet|theme'` は `color` / `date` を alternation
へ足した瞬間に `color_picker` / `date_input` / `date_picker` を巻き込んで
消してしまうため使わない）:

```bash
grep -E '^pub mod ' crates/headless-ui/src/lib.rs \
  | grep -vE '^pub mod (anatomy|aria|data_attrs|positioning|state|format|color|date);$' | wc -l
# => 59
grep -E '^pub mod ' crates/pre-styled-ui/src/lib.rs \
  | grep -vE '^pub mod (css|recipe|stylesheet|theme);$' | wc -l
# => 105
grep -cE '^pub mod ' crates/pre-styled-ui/src/charts/mod.rs
# => 13
```

- headless-ui **59**:
  accordion / action_bar / angle_slider / avatar / breadcrumb / calendar /
  carousel / checkbox / clipboard / collapsible / color_picker / combobox /
  date_input / date_picker / dialog / download_trigger / drawer / editable /
  field / fieldset / file_upload / floating_panel / hover_card /
  image_cropper / json_tree_view / link / link_overlay / listbox / menu /
  nav_list / number_input / pagination / password_input / pin_input /
  popover / progress / qr_code / radio_group / rating_group / scroll_area /
  segment_group / select / signature_pad / skip_nav / slider / splitter /
  steps / switch / tabs / tags_input / timer / toast / toggle /
  toggle_group / toggle_tip / tooltip / tour / tree_view / visually_hidden
- pre-styled-ui **110**（`grep -E '^pub mod ' crates/pre-styled-ui/src/lib.rs
  | grep -vE '^pub mod (css|recipe|stylesheet|theme);$' | wc -l` の実測。
  下記列挙リストは #1685 で `field`、#1686 で `fieldset`、#2063 で
  `input_group`、#2060 で `button_group`、#2080 で `radial_chart` を
  追加したのみで、それ以外の未列挙モジュール（callout / checkbox_group /
  command / item / menubar / navigation_menu / quote / strong / tab_nav /
  toolbar 等）の棚卸しは本イシューのスコープ外として PR 本文・親 #1671
  コメントに記録する）:
  accordion / action_bar / alert / angle_slider / area_chart / avatar /
  badge / blockquote / breadcrumb / button / button_group / calendar / card / carousel /
  charts / checkbox / checkbox_card / clipboard / code / collapsible /
  color_picker /
  color_swatch / combobox / data_list / date_input / date_picker / dialog /
  donut_chart / download_trigger / drawer / editable / em / empty_state /
  field / fieldset / file_upload / floating_panel / heading / highlight / hover_card / icon /
  image / image_cropper / input / input_group / json_tree_view / kbd / line_chart / link /
  link_overlay / list / listbox / mark / marquee / menu / native_select /
  nav_list / number_input / pagination / password_input / pie_chart /
  pin_input / popover / progress / qr_code / radial_chart / radio_card / radio_group /
  rating_group / scroll_area / segment_group / select / separator /
  signature_pad / skeleton / skip_nav / slider / sparkline / spinner /
  splitter / stat / status / steps / switch / table / tabs / tag /
  tags_input / text / textarea / timeline / timer / toast / toggle /
  toggle_group / toggle_tip / tooltip / tour / tree_view / visually_hidden
- `charts/` 配下 **13**:
  axis / bar_chart / bar_list / bar_segment / data / grid / legend / pie /
  radar_chart / scale / scatter_chart / svg / tooltip

## 4. 抜けの機械確認手順

references 側の md 全件が本書に列挙されていることは、以下の diff が空
であることで確認する（完全性の判定条件。件数は 359 件）。

```bash
diff <(grep -oE '\.agents/skills/(ark-ui|chakra-ui)/references/[A-Za-z0-9/._-]+\.md' \
         docs/design/component-coverage-map.md | sort -u) \
     <(find .agents/skills/ark-ui/references .agents/skills/chakra-ui/references \
         -name '*.md' | sort)
```

references 側が将来更新された場合（`.agents/skills/ark-ui` /
`.agents/skills/chakra-ui` の再取得によるコンポーネント追加・削除）は、
本表の改訂 issue を起票して追随する。本書は将来更新を CI で自動検知しない
（§7 参照）。

### 4.2 mod 側の計上漏れ確認手順（イシュー #934）

§3 で実測した全 mod が §5 の表（Part A / Part B / Part C / Part D）の fandhe
列に行として存在することは、以下の出力が空であることで確認する（§4 が
references → 本書の方向の完全性を検査するのに対し、本手順は
lib.rs → 本書の逆方向を検査する）。

```bash
tmp=$(mktemp -d)
awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
  | awk -F'|' 'NF>=12 { print $8; print $9 }' \
  | tr -c 'a-z0-9_' '\n' | sort -u > "$tmp/cols"
{ grep -E '^pub mod ' crates/headless-ui/src/lib.rs \
    | grep -vE '^pub mod (anatomy|aria|data_attrs|positioning|state|format|color|date);$'
  grep -E '^pub mod ' crates/pre-styled-ui/src/lib.rs \
    | grep -vE '^pub mod (css|recipe|stylesheet|theme);$'
  grep -E '^pub mod ' crates/pre-styled-ui/src/charts/mod.rs
} | sed 's/^pub mod //; s/;$//' | sort -u | comm -23 - "$tmp/cols"
rm -rf "$tmp"
```

- `NF>=12` は先頭・末尾の空フィールドを含む 10 列テーブル行（イシュー #937
  で Radix Primitives 名 / Radix Themes 名の 2 列、イシュー #2004 で
  shadcn/ui 名の 1 列を追加した後の構成）を選ぶ条件。`$8`/`$9`（イシュー
  #2004 で shadcn/ui 名列挿入に伴い旧 `$7`/`$8` からシフト）が fandhe
  headless-ui / pre-styled-ui 列に対応する。Part D・Part E（§5 末尾、
  イシュー #1676 で追加）・Part F（イシュー #2004 で追加）も同じ 10 列
  構成にすることで、この 1 本のコマンドで Part A〜F を一括検査できる
- `tr -c 'a-z0-9_'` により `` `charts::axis` `` のような表記は `charts` と
  `axis` に分解され、両方が計上済みとして拾われる
- 未検証・未信頼の値を一切補間しない: `$tmp` は `mktemp -d` の結果のみを
  参照しダブルクォートで囲む。`eval`・バッククォート実行・ネットワーク
  アクセスは含まない。`rm -rf "$tmp"` は `mktemp -d` が返す一時ディレクトリ
  に限定され、リポジトリ内パスを削除しうる形にはしない

### 4.3 Radix Primitives 側の完全性（イシュー #937）

`docs/design/radix-primitives-inventory.md` に pin 済みの mdx 一覧（43 件）
と、本書 §5 の Radix Primitives 列に列挙した slug 集合の差分が空であること
で確認する。ネットワーク照会を一切行わない（pin 済みローカル文書との突合
であり、Radix 側の更新検知は同書 §8/§9 の責務）。

```bash
diff <(awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
         | awk -F'|' 'NF>=12 { print $5 }' | grep -oE '`[a-z0-9-]+`' | tr -d '`' | sort -u) \
     <(grep -oE 'data/primitives/docs/[a-z-]+/[a-z0-9-]+\.mdx' \
         docs/design/radix-primitives-inventory.md \
         | sed 's|.*/||; s|\.mdx$||' | sort -u)
```

期待: 空（43 slug が過不足なく一致）。`$5` はイシュー #2004 の shadcn/ui 名列
挿入位置（旧 `$6` の直後）より前のため列番号は変更なし（`NF` 条件のみ
10 列構成に合わせて更新）。

### 4.4 Radix Themes 側の完全性（イシュー #937）

`docs/design/radix-themes-survey.md` §3 に列挙したコンポーネント slug
（56 件、`/themes/docs/components/*`）と、本書 §5 の Radix Themes 列に
列挙した slug 集合の差分が空であることで確認する。ネットワーク照会は
行わない（同上）。`/themes/docs/theme/*` の 9 ページ（トークン解説ページ）
はコンポーネントではないため本突合の対象外とする（トークン体系の対比は
`radix-themes-survey.md` §5 が担う）。

```bash
diff <(awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
         | awk -F'|' 'NF>=12 { print $6 }' | grep -oE '`[a-z0-9-]+`' | tr -d '`' | sort -u) \
     <(grep -oE '/themes/docs/components/[a-z0-9-]+' docs/design/radix-themes-survey.md \
         | sed 's|.*/||' | sort -u)
```

期待: 空（56 slug が過不足なく一致）。`$6` はイシュー #2004 の shadcn/ui 名列
挿入位置より前のため列番号は変更なし（`NF` 条件のみ 10 列構成に合わせて
更新）。

### 4.5 表記規約の自己検査（イシュー #937・#2004）

§2.2 の表記規約（非 `—` セルは「表示名 + バッククォート付き slug」を
必ず 1 個だけ含む）が守られていることを、Radix Primitives 列・Radix Themes
列・shadcn/ui 列（イシュー #2004 で追加）それぞれについて検査する。規約
違反（バッククォートなしの記入・複数 slug の記入漏れ）があると §4.3/§4.4/
§4.6 の完全性 diff がセルを拾えず偽 PASS になるため、以下の 2 条件を独立に
確認する。

**shadcn/ui 列のアンカー付き slug 表記（イシュー #2004 で追加した拡張）**:
shadcn/ui は 1 ページに複数トピックが同居するページ（`chart`・`typography`
等）を持つため、shadcn/ui 列に限り `` `slug#anchor` ``（例:
`` Typography (`typography#blockquote`) ``）の形式を許容する。この拡張は
複数デモ・複数見出しが同一 URL に同居する shadcn/ui 特有の構造に対応する
ためのものであり、Radix Primitives 列・Radix Themes 列には適用しない
（両列は 1 ページ = 1 コンポーネントの構成を保つ）。`chart` は v4 で単一
ページに統合され個別チャート種別の見出し（アンカー）を持たないため
アンカーなしで扱う（`docs/design/shadcn-inventory.md` §2 参照）。

```bash
# (1) 非 — セル数とバッククォート slug 数が列ごとに一致すること
for col in 5 6 7; do
  awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
    | awk -F'|' -v c="$col" 'NF>=12 { v=$c; gsub(/^ +| +$/,"",v); if (v!="—" && v!~/^-+$/ && v!~/^Radix /&& v!~/^shadcn/) print v }' \
    > "/tmp/shadcn-col-$col-nonblank.$$"
  non_blank=$(wc -l < "/tmp/shadcn-col-$col-nonblank.$$")
  slug_count=$(grep -oE '`[a-z0-9-]+(#[a-z0-9-]+)?`' "/tmp/shadcn-col-$col-nonblank.$$" | wc -l)
  rm -f "/tmp/shadcn-col-$col-nonblank.$$"
  echo "col=$col non_blank=$non_blank slug_count=$slug_count"
done

# (2) slug の重複がないこと（列内で 1 slug = 1 行。Radix Primitives /
#     Radix Themes / shadcn/ui は別名前空間のため列をまたぐ同一 slug
#     （例: 3 列に存在しうる `dialog`）は重複とみなさない。§2.2 の
#     「抽出は必ず列スコープで行う」規約どおり、重複検査も列ごとに
#     独立させる）
for col in 5 6 7; do
  awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
    | awk -F'|' -v c="$col" 'NF>=12 { print $c }' | grep -oE '`[a-z0-9-]+(#[a-z0-9-]+)?`' | tr -d '`' \
    | sort | uniq -d
done
```

期待: (1) 列ごとに `non_blank == slug_count`（1 セル 1 slug）、(2) 列ごとの
出力が空（列内重複なし）。`awk` の範囲指定は §4.2〜§4.4・§4.6 と同じ
`/^## 5\./,/^## 6\./` に固定し、§9 の Phase 8 引き渡し表の slug が完全性
diff へ混入しないようにする（§9 は `## 5.` 〜 `## 6.` の範囲外）。

### 4.6 shadcn/ui 側の完全性（イシュー #2004）

`docs/design/shadcn-inventory.md` §4 に pin 済みのコンポーネント一覧
（65 件）と、本書 §5 の shadcn/ui 列に列挙した slug 集合の差分が空である
ことで確認する。ネットワーク照会は行わない（pin 済みローカル文書との
突合であり、shadcn/ui 側の更新検知は同書の責務。§4.3/§4.4 と同方針）。
アンカー付き slug（`` `slug#anchor` ``）は `#...` サフィックスを除去して
から比較する（§4.5 の表記規約拡張参照。1 ページに複数トピックが同居する
shadcn/ui 特有の構造のため、slug 単位の突合ではアンカーを無視する）。

```bash
diff <(awk '/^## 5\./,/^## 6\./' docs/design/component-coverage-map.md \
         | awk -F'|' 'NF>=12 { print $7 }' | grep -oE '`[a-z0-9-]+(#[a-z0-9-]+)?`' \
         | tr -d '`' | sed 's/#.*$//' | sort -u) \
     <(grep -oE '^\| `[a-z0-9-]+` \|' docs/design/shadcn-inventory.md \
         | tr -d '|`' | sed 's/^ *//; s/ *$//' | sort -u)
```

期待: 空（65 slug が過不足なく一致）。

- `NF>=12` は §4.2 と同じ 10 列構成の判定条件。`$7` は Radix Themes 名
  （`$6`）の直後に挿入した shadcn/ui 名列
- 抽出正規表現 `` `[a-z0-9-]+(#[a-z0-9-]+)?` `` は §4.5 と同じくアンカー
  付き slug（`typography#blockquote` 等）を許容する。`sed 's/#.*$//'` で
  アンカーを除去してから比較するため、`typography` が複数行に分散していて
  もこの完全性 diff では `typography` 1 件として突合される（重複禁止は
  §4.5 のアンカー込み比較が別途保証する）
- 未検証・未信頼の値を一切補間しない: 本コマンドは `docs/design/` 配下の
  ローカル文書 2 件の突合のみで完結し、`eval`・バッククォート実行・
  ネットワークアクセスを一切含まない

## 5. 表本体

参照ファイルパス単位で 1 md = 1 行。Part A（ark-ui）/ Part B（chakra-ui）
をディレクトリ節ごとに分割して掲載する。イシュー #937 で Part D
（Radix にのみ存在する部品）を新設し、全 Part を 9 列で統一した。イシュー
#1676 で Part E（参照一覧 pin 以降に参考サイト側で追加された部品、対応 md
なし）を新設した。

- **参照ファイル**: `.agents/skills/.../xxx.md` のフルパス（機械突合のキー）。
  Part D は対応 md を持たないため `—（対応 md なし）` を記載する
- **ark-ui 名 / chakra-ui 名**: 対応する相手側コンポーネント名。片側のみ・
  相手側に対応がない場合は `—`
- **Radix Primitives 名 / Radix Themes 名**: イシュー #937 で追加。対応する
  Radix 側コンポーネント名を「表示名 + バッククォート付き slug」の形式
  （例: `` Alert Dialog (`alert-dialog`) ``）で記載する。1 slug は列内で
  1 行にのみ出現し（重複禁止）、Primitives と Themes は別名前空間のため
  同名 slug（`dialog` 等）が両列に独立して現れうる。抽出は必ず列スコープ
  （$5/$6）で行う（§4.3〜§4.5 参照）。対応がない場合は `—`
- **fandhe headless-ui / fandhe pre-styled-ui**: 対応する mod 名。未実装は
  `—`。イシュー #937 でバッククォート表記を全行で統一した（#934 の
  積み残し）
- **区分**: §2 の 6 区分
- **根拠・対応 issue**: 実装対象は issue 番号、保留・意図的非採用は根拠概要
  （詳細はイシュー #735 で確定した `docs/policy/intentional-non-adoption.md`
  §3.22〜§3.24・§7、または既存記録 #716/#724）。意図的非採用の等価概念・
  代替は本書 §8 の対応表（イシュー #855）を参照。イシュー #937 で新規判定
  した実装対象・保留の根拠・再評価トリガーは本書 §9 を参照

### Part A: ark-ui（`.agents/skills/ark-ui/references/`、90 件）

#### `.agents/skills/ark-ui/references/collections/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/collections/async-list.md` | AsyncListCollection | — | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/collections/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/collections/list-collection.md` | ListCollection | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/collections/list-selection.md` | ListSelection | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/collections/tree-collection.md` | TreeCollection | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/collections/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/collections/menu.md` | Menu | Menu | Dropdown Menu (`dropdown-menu`) | Dropdown Menu (`dropdown-menu`) | Dropdown Menu (`dropdown-menu`) | `menu` | `menu` | 実装済み | headless+styled 実装済み。#1651 で参考サイト（ark-ui Menu / Radix Primitives Dropdown Menu / chakra-ui Menu）と突合済み。是正: `item-text`/`item-indicator` の 2 パーツ追加（16 → 18）・呼び出し側 `attrs` の予約キー除去。意図的差分: Portal / `data-placement` / `data-orientation` / ItemCommand / asChild 非採用、キーボードは trigger 常駐の仮想フォーカス設計（#583）。#2033 で shadcn/ui（dropdown-menu / context-menu）と突合し pre-styled 側の欠落を補完: `item-text`/`item-indicator`（#1651 で headless anatomy へ追加済みだったが pre-styled 側の再エクスポート・CSS 着装が漏れていた）を是正、`item` へ `data-danger`（destructive 項目）・`data-inset` の 2 状態属性を追加（いずれも headless 非変更、`item()` の自由 `attrs` 経由）、ショートカット表示は新規 anatomy パートを追加せず既存 `kbd` 部品との合成パターンで対応。#2203 で `data-danger` × `data-highlighted` の背景色合成を実装: `StateCondition::AttrAll`（値なし存在属性同士の AND）を `recipe.rs` へ追加し、`item` へ `[data-danger][data-highlighted]` 専用規則（danger-subtle 背景 + danger-fg-subtle 文字色、検証済みコントラストペアを流用）を純追加。意図的非対応: `data-danger` の素のポインタ hover（`data-highlighted` なし）時の背景色変更（既存 hover 規則の書き換えが golden の純追加原則に反するため見送り継続） |
| `.agents/skills/ark-ui/references/components/collections/select.md` | Select | Select | Select (`select`) | Select (`select`) | Select (`select`) | `select` | `select` | 実装済み | headless+styled 実装済み。#1619 で参照突合（`SelectProps` 共有 disabled/readonly/invalid/required の一律付与、trigger の data-placeholder-shown、item の root disabled 伝播と data-selected、item-text 3 状態属性、item-group-label の role="presentation"、item-indicator の aria-hidden。data-state="checked"/"unchecked" 語彙は combobox/listbox とのクレート横断整合を優先し非追随）。#2019 で shadcn/ui と突合済み: `content` の max-height/overflow-y（既定 16rem、`size` variant 別スケール、listbox #1502 と同型）のスクロール対応、`trigger` の data-invalid/data-readonly 消費（chakra-ui/Radix Themes 基準の既存視覚言語 `input.rs`/`date_input.rs` を踏襲、native-select #2017 と同型の 3 者競合判断）を追加。size sm/default・グループ見出し（item-group-label）・disabled item・リーディングアイコン付き項目は既存対応（構造的に対応可能）で差分なし。Separator/ScrollUpButton/ScrollDownButton は #2186 で 3 パーツを追加（15 → 18 anatomy、Themes 側も着装済み。可視性判定・押下スクロールの配線は wasm-full 別イシュー）。Align Item（item-aligned）は #2207 で評価済み・保留（推奨見送り、`docs/design/select-item-aligned-positioning-evaluation.md`）。#2206 で highlight 項目のスクロール追随（wasm-full keynav）を長いリストの browser テストで固定した |
| `.agents/skills/ark-ui/references/components/collections/combobox.md` | Combobox | Combobox | — | — | Combobox (`combobox`) | `combobox` | `combobox` | 実装済み | headless+styled 実装済み（#749、PR #793）。#1605 で参照突合（`ComboboxProps` 共有 disabled/readonly/invalid/required の一律付与、item の data-state="checked"/"unchecked" 語彙は select/listbox とのクレート横断整合を優先し非追随）。#2012 で shadcn/ui と突合済み（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/collections/listbox.md` | Listbox | Listbox | — | — | — | `listbox` | `listbox` | 実装済み | headless+styled 実装済み（#750。#1611 で参照突合: ListboxProps 共有・data-selected/data-orientation・item-text 状態属性を是正。Input/Empty パーツ・extended mode・select-all・data-empty/data-layout は見送り）。#2206 で highlight 項目のスクロール追随（wasm-full keynav）を長いリストの browser テストで固定した |
| `.agents/skills/ark-ui/references/components/collections/pagination.md` | Pagination | Pagination | — | — | Pagination (`pagination`) | `pagination` | `pagination` | 実装済み | headless+styled 実装済み（#751、PR #796、#716 保留の解除。#1655 で first/last trigger・data-index を追加し ark-ui と突合済み）。#2036 で shadcn/ui と突合済み: prev/next のアイコン+テキスト表示は既存 children API（単一テキストノード）で合成可能・active ページの solid fill は #1532/#1420 基準を優先し意図的に非追随・ellipsis/size 段階は既存対応で差分なし・rows-per-page+Select 合成パターンは docs サイト Examples を新設して実演した（recipe/CSS 出力に変更なし） |
| `.agents/skills/ark-ui/references/components/collections/steps.md` | Steps | Steps | — | — | — | `steps` | `steps` | 実装済み | headless+styled 実装済み（#752、#716 保留の解除。#1665 で参照突合済み） |
| `.agents/skills/ark-ui/references/components/collections/tree-view.md` | TreeView | TreeView | — | — | — | `tree_view` | `tree_view` | 実装済み | headless+styled 実装済み（#753、#748/#520）。#1667 で ark-ui docs / zag.js `tree-view.connect.ts` と参照突合済み（`data-branch`/`data-value`/`data-depth`/`data-selected`/`data-disabled`/`data-state` 等の追加。checkbox モード・複数選択・lazy loading・rename は非採用。矢印キー等の DOM 配線は `fandhe-frontend-wasm-full` `keynav.rs` #1072） |
| `.agents/skills/ark-ui/references/components/collections/carousel.md` | Carousel | Carousel | — | — | Carousel (`carousel`) | `carousel` | `carousel` | 実装済み | headless+styled 実装済み（#754）。zag.js との参照突合済み（#1660、data-orientation 全パーツ拡張・data-index/data-inview 追加・First/Last dispatch 追加）。autoplay（play/pause/aria-live 切替/delay）・progress-text/autoplay-trigger パーツ・aria-hidden/aria-controls は初期実装スコープ外（`crates/headless-ui/src/carousel.rs` module doc 参照）。#2028 で shadcn/ui と突合済み（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/collections/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/date-time/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/date-time/date-input.md` | DateInput | — | — | — | — | `date_input` | `date_input` | 実装済み | headless+styled 実装済み（#834、#735 保留のうち DateInput 分のみ解除。DatePicker（#835）・Timer（#836）も別途保留解除済み（下記行参照）。calendar は独立部品として実装済み）。#1626 で ark-ui Data Attributes / キーボード操作と突合済み（Radix 軸該当なし） |
| `.agents/skills/ark-ui/references/components/date-time/date-picker.md` | DatePicker | DatePicker | — | — | Date Picker (`date-picker`) | `date_picker` | `date_picker` | 実装済み | headless+styled 実装済み（#835、親トラッキング #832。`docs/policy/intentional-non-adoption.md` §7（#735）の保留解除。DateInput（#834）との連携は行わず ISO 8601 値のネイティブ `<input>` のみで完結）。#1627 で参照突合（`DatePickerProps` 一律付与・`for_`・`aria-invalid`。View 系パーツ・`data-view` は意図的非追随）。#2013 で shadcn/ui と突合し、headless-ui 0.41.0（#1627）以降出力済みだった `data-invalid` の CSS 未消費ギャップを是正（`input`/`trigger` の枠線色）。`data-readonly` は当初 `input` へ `cursor: default` を追加したが、ネイティブ `<input>` の I-beam カーソルを隠す指摘（PR #2177）を受けて削除し、視覚宣言なしとした。range 選択・presets・自然言語入力・date+time 合成は状態機械拡張または §3.25 規則 1（アプリケーションロジック）該当のためスコープ外と判断。#2195 で `control`/`clear-trigger` の `data-disabled` 消費（Forms 家族横断の opacity 単一階層規則、`control` は cursor のみ・`clear-trigger` は `disabled_declarations()`）を実装し、`label` の `data-required` は Themes で CSS 消費しないと確定した（`docs/design/pre-styled-ui-forms-disabled-required-matrix.md` が正） |
| `.agents/skills/ark-ui/references/components/date-time/timer.md` | Timer | Timer | — | — | — | `timer` | `timer` | 実装済み | headless+styled+wasm 配線実装済み（#836）。tick を外部から明示的に注入する決定的状態機械（時計 API 非依存）として実装し、`docs/policy/intentional-non-adoption.md` §7 の保留を解除した。イシュー #1632 で zag.js `timer.connect.ts` と突合済み（Radix 軸該当なし） |
| `.agents/skills/ark-ui/references/components/date-time/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/disclosure/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/disclosure/accordion.md` | Accordion | Accordion | Accordion (`accordion`) | — | Accordion (`accordion`) | `accordion` | `accordion` | 実装済み | headless+styled 実装済み。#1636 で参照突合済み（`data-orientation` 全パーツ・item-trigger の `aria-disabled`・item-indicator の `aria-hidden`・item-indicator/item-content の `data-disabled` を追加。Radix `Header` パーツ・`data-focus`・`--height`/`--width` は意図的に非採用）。#2026 で shadcn/ui と突合済み（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/disclosure/collapsible.md` | Collapsible | Collapsible | Collapsible (`collapsible`) | — | Collapsible (`collapsible`) | `collapsible` | `collapsible` | 実装済み | headless+styled 実装済み（#1682 recipe / #1683 Themes ページ）。#1637 で参照突合済み（content/indicator へ data-disabled 追加、data-collapsible・サイズ計測系は非採用）。#2029 で shadcn/ui（Base UI）と突合済み（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/disclosure/tabs.md` | Tabs | Tabs | Tabs (`tabs`) | Tabs (`tabs`) | Tabs (`tabs`) | `tabs` | `tabs` | 実装済み | headless+styled 実装済み。#1656 で参照突合済み（是正なし。Demo を 3 タブ + disabled へ拡張）。#2039 で shadcn/ui 突合を再実施し、欠落していた Enclosed（セグメント/ピル型）variant を `TabsVariant::Enclosed` として補完。#2194 で headless-ui + wasm-full の a11y 挙動を Radix と突合（dialog は右クリック外側 pointerdown の非閉鎖を実装、tabs は是正なし） |
| `.agents/skills/ark-ui/references/components/disclosure/toggle.md` | Toggle | — | Toggle (`toggle`) | — | Toggle (`toggle`) | `toggle` | `toggle` | 実装済み | headless+styled 実装済み（#746、PR #791）。#2023 で shadcn/ui と突合し `ToggleVariant`（Outline/Ghost、shadcn の `variant: "default"/"outline"` に対応）を新設。size 5 段・palette 軸・影の非採用は #1512 の判断を維持 |
| `.agents/skills/ark-ui/references/components/disclosure/toggle-group.md` | ToggleGroup | — | Toggle Group (`toggle-group`) | — | Toggle Group (`toggle-group`) | `toggle_group` | `toggle_group` | 実装済み | headless+styled 実装済み（#746、PR #791）。#1630 で参照突合: item に data-orientation・root disabled 伝播・roving tabindex opt-in・attrs 偽装除去を追加、data-focus / orientation 既定値常時出力 / deselectable=false は意図的差分。#2024 で shadcn/ui と突合済み: `ToggleGroupVariant`（Outline/Ghost、`crate::toggle::ToggleVariant` に命名を揃える）を新設。shadcn の `spacing`（連結/分離セグメント）軸は既存の常時連結セグメント表現と対応するため追加しない（両軸直交・1 軸に絞る判断） |
| `.agents/skills/ark-ui/references/components/disclosure/scroll-area.md` | ScrollArea | ScrollArea | Scroll Area (`scroll-area`) | Scroll Area (`scroll-area`) | Scroll Area (`scroll-area`) | `scroll_area` | `scroll_area` | 実装済み | headless+styled 実装済み（#825、保留解除。JS によるスクロール位置追従・thumb drag は本イシューのスコープ外。#1584 でスタイルを参考サイト基準へ調整（thumb 色トークン化・hover 強調・フォーカスリング canonical 化・custom property 公開）。#1662 で headless 側を参考サイトと突合（anatomy/data-* 増減なし、予約キー除去追加）。#2054 で shadcn/ui と突合済み（横スクロール `data-orientation="horizontal"`・端フェード `data-fade` を opt-in で補完、`scroll-fade` utility を吸収）） |
| `.agents/skills/ark-ui/references/components/disclosure/splitter.md` | Splitter | Splitter | — | — | Resizable (`resizable`) | `splitter` | `splitter` | 実装済み | headless+styled 実装済み（#826、#735 保留の解除。#1664 で ark-ui docs/zag.js/WAI-ARIA APG と参照突合済み: panel の data-index/data-id、resize-trigger の隣接 2 パネル aria-controls/data-id、SplitterAction::IncrementLarge/DecrementLarge、drop_reserved を追加。data-focus/data-dragging・Enter collapse/expand・F6・非反転 aria-orientation は意図的非追随）。#2038 で shadcn/ui `resizable` と突合済み（`withHandle`/nested 合成は既存 API で再現可、判定は §12.4） |
| `.agents/skills/ark-ui/references/components/disclosure/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/display/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/display/avatar.md` | Avatar | Avatar | Avatar (`avatar`) | Avatar (`avatar`) | Avatar (`avatar`) | `avatar` | `avatar` | 実装済み | headless+styled 実装済み（#731 MutationObserver 対応込み）。#1659 で参照突合済み（anatomy/data-state/ARIA とも一致し是正なし。Demo の壊れた画像参照を実アセットへ是正）。#2044 で shadcn/ui と突合し pre-styled 側の欠落を補完: `AvatarBadge`（右下の状態ドット）と `AvatarGroup`（重なり表示 + `+N`）の 2 合成パターンを pre-styled-only `badge`/`group` パートとして追加（headless-ui 非変更）。`+N` は独立パートを新設せず `root(stacked: true) + fallback` の組み合わせで表現 |
| `.agents/skills/ark-ui/references/components/display/progress-linear.md` | Progress (linear) | Progress | Progress (`progress`) | Progress (`progress`) | Progress (`progress`) | `progress` | `progress` | 実装済み | headless+styled（root/range）実装済み。#1564 で linear（Track/Range）styled CSS・`ProgressVariant`/`ColorPalette` 軸を新設し pre-styled ラッパー未実装状態を解消。#1633 で参照突合済み（label の data-orientation・value_text の aria-live を是正）。#2049 で shadcn/ui と突合し `ProgressVariant::Plain`（枠線なし中立トラック）を純追加。track 高さ・RTL・value 自動整形は意図的非採用 |
| `.agents/skills/ark-ui/references/components/display/progress-circular.md` | Progress (circular) | ProgressCircle | — | — | — | `progress` | `progress` | 実装済み | #763（既存 progress mod を circular 対応へ拡張。headless は #600 で実装済み、pre-styled ラッパーを #763 で追加）。#1688 で親 #1673 の前提食い違い（linear のみという誤認）を訂正し、参照元（chakra-ui のみが circular を持つ）との突合で indeterminate の弧表現を是正。#1689 で Themes ページ（`/themes/progress/`、単一ページのまま）の Demo・原稿を circular indeterminate 弧表現へ追随 |
| `.agents/skills/ark-ui/references/components/display/clipboard.md` | Clipboard | Clipboard | — | — | — | `clipboard` | `clipboard` | 実装済み | headless+styled+wasm 配線 実装済み（#773、PR #816） |
| `.agents/skills/ark-ui/references/components/display/qr-code.md` | QrCode | QrCode | — | — | — | `qr_code` | `qr_code` | 実装済み | headless+styled 実装済み（#774）。#1634 で参照突合済み（frame の xmlns・role 条件付与を是正） |
| `.agents/skills/ark-ui/references/components/display/marquee.md` | Marquee | Marquee | — | — | — | — | `marquee` | 実装済み（再導入） | #831 で `docs/policy/intentional-non-adoption.md` §3.24 の再評価トリガー 1（CSS のみ・`prefers-reduced-motion` 対応の決定的設計案）を充足し再導入（CSS のみ・JS ゼロ）。headless-ui は変更なし、pre-styled-ui 層のみで新規 anatomy を定義 |
| `.agents/skills/ark-ui/references/components/display/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/form/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/form/checkbox.md` | Checkbox | Checkbox | Checkbox (`checkbox`) | Checkbox (`checkbox`) | Checkbox (`checkbox`) | `checkbox` | `checkbox` | 実装済み | headless+styled 実装済み（#730）。#2011 で shadcn/ui と突合済み: indeterminate（既存の対応で差分なし）・card 相当（`checkbox_card` が既存で充足、責務は分離のまま）を確認し、label+description 合成は docs サイト Examples を新設して実演した。aria-invalid 時のラベル色は #2159 で `field`（#2147）と整合させ shadcn-ui の値を採用（`label[data-invalid]` の文字色を danger 化、既存 CSS ブロックへの純追加） |
| `.agents/skills/ark-ui/references/components/form/field.md` | Field | Field | Label (`label`) | — | Label (`label`) | `field` | `field` | 実装済み | headless+styled 実装済み（#1684 recipe / #1685 Themes ページ）。root/label/helper-text/error-text/required-indicator の 5 slot + `orientation` 軸。#2184 で error_text へ shadcn/ui `FieldError` の `role="alert"` を純追加（`aria-live="polite"` は維持）。#2185 で group/content/title/separator（内部 separator-line/separator-content）の 6 slot を純追加（shadcn/ui FieldGroup/FieldContent/FieldTitle/FieldSeparator 相当）。#2014 で shadcn/ui と突合済み（判定は §12.4）。#2160 で helper-text へ horizontal/responsive 時の `text-wrap: balance`（shadcn/ui `FieldDescription` の `group-has-[[data-orientation=horizontal]]/field` 相当）を純追加 |
| `.agents/skills/ark-ui/references/components/form/fieldset.md` | Fieldset | Fieldset | — | — | — | `fieldset` | `fieldset` | 実装済み | headless+styled 実装済み（#1686 recipe / #1687 Themes ページ）。root/legend/helper-text/error-text の 4 slot + `size` 軸。legend の `legend`/`label` 2 段見出しサイズは shadcn/ui `FieldLegend` と突合済み（#2214） |
| `.agents/skills/ark-ui/references/components/form/radio-group.md` | RadioGroup | Radio | Radio Group (`radio-group`) | Radio Group (`radio-group`) | Radio Group (`radio-group`) | `radio_group` | `radio_group` | 実装済み | headless+styled 実装済み。イシュー #1616 で ark-ui / Radix Primitives と突合し、`RadioGroupProps`（disabled/readonly/invalid/required）・`aria-hidden`（item-control）・`aria-invalid`/`required`（item-hidden-input）を是正。#2018 で shadcn/ui と突合済み: size/palette/orientation/disabled/invalid はいずれも既存対応で差分なし（invalid は docs Demo が未実演だったため追加）、card 相当（`radio_card` が既存で充足、責務は分離のまま）・label+description 合成（呼び出し側合成、docs サイト Examples を新設して実演）を確認し、`data-invalid` 時のラベル色非変更は本項冒頭の 3 者参照競合判定（chakra-ui / Radix Themes を採用）に基づく独自判断として意図的に維持（`field`/`checkbox` は #2147/#2159 でそれぞれ shadcn-ui の値へ追随済みだが、radio_group は対象外。recipe/CSS 出力に変更なし） |
| `.agents/skills/ark-ui/references/components/form/switch.md` | Switch | Switch | Switch (`switch`) | Switch (`switch`) | Switch (`switch`) | `switch` | `switch` | 実装済み | headless+styled 実装済み。イシュー #1622 で ark-ui / Radix Primitives と突合し、`SwitchProps`（disabled/readonly/invalid/required）・全パーツ `data-disabled`/`data-invalid`/`data-required`/`data-readonly`・`aria-invalid`（hidden-input）を是正。#2021 で shadcn/ui と突合済み: size（xs〜xl 5 段は既存対応で据え置き）・`data-readonly`/`data-required`（視覚差なしの既存判断を踏襲し意図的に非追随）は既存対応で差分なし、`data-invalid` 時に `control` slot が未消費だった非対称を `outline` 外側リングで是正し（`border` 新設は寸法相互不変条件への影響を避けて回避。当初 `box-shadow` で実装したが PR #2169 のレビュー指摘〔`forced-colors: active` で消える〕を受け `outline` へ是正）、label+description 合成は docs サイト Examples を新設して実演した（専用複合コンポーネント新設はスコープ外） |
| `.agents/skills/ark-ui/references/components/form/number-input.md` | NumberInput | NumberInput | — | — | — | `number_input` | `number_input` | 実装済み | headless+styled 実装済み（#738、PR #785。#1613 参照突合済み: ValueText 追加、Scrubber 非採用） |
| `.agents/skills/ark-ui/references/components/form/pin-input.md` | PinInput | PinInput | One-Time Password Field (`one-time-password-field`) | — | Input OTP (`input-otp`) | `pin_input` | `pin_input` | 実装済み | headless+styled 実装済み（#739、PR #784。#1615 で ark-ui/Radix と突合し是正）。#2016 で shadcn/ui `Input OTP` と突合済み（`separator` パート純追加、判定は §12.4） |
| `.agents/skills/ark-ui/references/components/form/password-input.md` | PasswordInput | PasswordInput | Password Toggle Field (`password-toggle-field`) | — | — | `password_input` | `password_input` | 実装済み | headless+styled 実装済み（#740。#1614 で参照突合: readonly・パーツ別 data-*・autocapitalize/spellcheck 追加、aria-pressed/tab 順序は意図的差分） |
| `.agents/skills/ark-ui/references/components/form/slider.md` | Slider | Slider | Slider (`slider`) | Slider (`slider`) | Slider (`slider`) | `slider` | `slider` | 実装済み | headless+styled 実装済み（#741）。#2020 で shadcn/ui と突合: 参照スクショはいずれも複数 thumb（range slider）のバリエーションだが、#2188 で複数 thumb 対応を評価済み（`docs/design/slider-range-thumbs-evaluation.md`）。#741 の見送りはスコープ先送りであり `intentional-non-adoption.md` の非採用項目ではない。採否はユーザー判断待ち（同 policy §7 保留行参照）。突合作業中に判明した Themes 側追随ギャップ（headless anatomy は #1904 で追加済みだった marker-group/marker が未スタイルのまま）を解消し、styled `marker`/`marker_group` を新設 |
| `.agents/skills/ark-ui/references/components/form/rating-group.md` | RatingGroup | Rating | — | — | — | `rating_group` | `rating_group` | 実装済み | headless+styled 実装済み（#742）。イシュー #1617 で `RatingGroupProps` 新設・control/label `data-*` 追加。当初案の roving tabindex 先行公開は DOM 配線未実装のため撤回し、`item` は tabindex 非出力（codex-review 指摘対応） |
| `.agents/skills/ark-ui/references/components/form/segment-group.md` | SegmentGroup | SegmentedControl | — | Segmented Control (`segmented-control`) | — | `segment_group` | `segment_group` | 実装済み | headless+styled 実装済み（#743、参照突合 #1618） |
| `.agents/skills/ark-ui/references/components/form/tags-input.md` | TagsInput | TagsInput | — | — | — | `tags_input` | `tags_input` | 実装済み | headless+styled 実装済み（#744）。#1623 で ark-ui/chakra と突合し是正（`role="listbox"`/`role="option"` 撤去・`TagsInputProps`/`TagItem` 新設・highlight 系 dispatch 追加） |
| `.agents/skills/ark-ui/references/components/form/editable.md` | Editable | Editable | — | — | — | `editable` | `editable` | 実装済み | headless+styled 実装済み（#745）。#1606 で anatomy/data-*/キーボード操作を参照突合済み |
| `.agents/skills/ark-ui/references/components/form/angle-slider.md` | AngleSlider | AngleSlider | — | — | — | `angle_slider` | `angle_slider` | 実装済み（再導入） | #842 で `docs/policy/intentional-non-adoption.md` §3.22 の再評価トリガー 1（決定的自動テスト基盤の確立・具体的ユースケースを伴う利用要望）を充足し再導入。座標→角度変換（`atan2`）を wasm-full 層の単一純粋関数へ隔離、headless 層は整数角度状態機械のみ。#1601 で参照突合し MarkerGroup/Marker パーツ・data-invalid/data-readonly・role="presentation"・Home/End dispatch 契約を追加（Themes 側は marker を意図的に非スタイル。wasm-full の Home/End DOM keydown 配線は REQ-11 バンドルサイズ予算逼迫のため見送り、Arrow キーのみ配線） |
| `.agents/skills/ark-ui/references/components/form/color-picker.md` | ColorPicker | ColorPicker | — | — | — | `color_picker` | `color_picker` | 実装済み | headless+styled 実装済み（#839、親 #837）。canvas 非依存（CSS グラデーション + 導出整数割合）で `docs/policy/intentional-non-adoption.md` §7 再評価トリガー充足、保留解除。#1604 で参照突合（`ColorPickerProps` 共有・`data-channel`/`data-orientation`・`increment`/`decrement` dispatch 契約を是正。パート名改名・ValueSwatch・DOM 配線は見送り） |
| `.agents/skills/ark-ui/references/components/form/file-upload.md` | FileUpload | FileUpload | — | — | — | `file_upload` | `file_upload` | 実装済み | headless+styled+wasm 実装済み（#840、`docs/policy/intentional-non-adoption.md` §7 保留解除。ItemPreview/ItemPreviewImage はスコープ外。#1609 で参照突合済み） |
| `.agents/skills/ark-ui/references/components/form/image-cropper.md` | ImageCropper | — | — | — | — | `image_cropper` | `image_cropper` | 実装済み | headless+styled 実装済み（#844、再導入）。crop 矩形（整数）のみを扱う決定的状態機械として §4 手続きに従い再導入（`docs/policy/intentional-non-adoption.md` §3.22 参照）。canvas による実画像切り出し・pointer ドラッグ配線は対象外（後続 issue）。イシュー #1610 で参照実装（ark-ui/zag.js `image-cropper` machine）と突合: `ImageCropperProps`（`data-disabled`/`data-dragging`）追加、`data-handle-position` → `data-position` 改名、キーボード操作の受け口を `handle` から `selection`（focusable な `role="slider"` 2D slider モデル）へ移動、`handle` は `role="presentation"` + `aria-hidden` の非 focusable へ変更、`grid` に `GridAxis` 経由の `data-axis` を追加、`action_for_key` でキー → アクション対応表を純粋関数として固定（DOM keydown 配線は wasm-full 側の後続責務のまま）。zoom / rotation / flip / cropShape circle は引き続き対象外 |
| `.agents/skills/ark-ui/references/components/form/signature-pad.md` | SignaturePad | — | — | — | — | `signature_pad` | `signature_pad` | 実装済み | canvas を使わない決定的 SVG path 方式で再導入（#843）。headless+styled+wasm 配線済み。非採用の再導入手続きは `docs/policy/intentional-non-adoption.md` §3.22 追補（#735/#843）参照。canvas 方式・残り部品（AngleSlider/RichTextEditor）の非採用判断は不変。参照突合 #1620 |
| `.agents/skills/ark-ui/references/components/form/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/components/overlays/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/components/overlays/dialog.md` | Dialog | Dialog | Dialog (`dialog`) | Dialog (`dialog`) | Dialog (`dialog`) | `dialog` | `dialog` | 実装済み | headless+styled 実装済み。#1638 で ark-ui（zag `dialog.connect.ts`）/Radix Primitives と突合し是正（content `tabindex="-1"` 固定付与、キーボード操作の文書化）。Alert Dialog は #1690 で pre-styled-only `footer` パートを追加し `DialogRole::Alertdialog` との組み合わせで表現（独立部品化しない）。#1691 で `/themes/dialog/` の Demo（footer）と Examples（alert dialog）に掲示。#2194 で headless-ui + wasm-full の a11y 挙動を Radix と突合（dialog は右クリック外側 pointerdown の非閉鎖を実装、tabs は是正なし）。#2030 で shadcn/ui（Base UI）と突合し `body`（スクロール可能コンテンツ）パートを純追加（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/overlays/popover.md` | Popover | Popover | Popover (`popover`) | Popover (`popover`) | Popover (`popover`) | `popover` | `popover` | 実装済み | headless+styled 実装済み。#1642 で突合し是正（content `tabindex="-1"` 固定付与、キーボード操作の文書化。パート・data-* 増減なし）。#2037 で shadcn/ui と突合済み（Basic/Align は既存 API で再現可、判定は §12.4） |
| `.agents/skills/ark-ui/references/components/overlays/tooltip.md` | Tooltip | Tooltip | Tooltip (`tooltip`) | Tooltip (`tooltip`) | Tooltip (`tooltip`) | `tooltip` | `tooltip` | 実装済み | headless+styled 実装済み。#1645 で突合済み、是正なし。data-expanded/data-placement は意図的差分、パート・data-* 増減なし。#2041 で shadcn/ui と突合し `side` 4 方向の静的 `data-side` フォールバックを追加（判定は §12.4） |
| `.agents/skills/ark-ui/references/components/overlays/drawer.md` | Drawer | Drawer | — | — | Sheet (`sheet`) | `drawer` | `drawer` | 実装済み | headless+styled 実装済み（#758、dialog の状態機械を再利用。#1639 で参照突合済み、tabindex="-1" 追加、パート・data-* 増減なし。#2031 で shadcn/ui `Sheet`/`Drawer`（vaul）と突合完了: placement/size/close ボタンは既存実装で充足、grabber（drag handle）は headless-ui #1639 の既存判断 + `SlotRecipe` の疑似要素 API 不在により非採用継続（#2201 で API 追加済み、drawer への適用は未着手）、footer 相当の合成パターンは Examples 節に追加） |
| `.agents/skills/ark-ui/references/components/overlays/hover-card.md` | HoverCard | HoverCard | Hover Card (`hover-card`) | Hover Card (`hover-card`) | Hover Card (`hover-card`) | `hover_card` | `hover_card` | 実装済み | headless+styled 実装済み（#1641 で Zag.js/ark-ui/Radix Primitives と突合済み、是正なし。data-side/data-align は positioner へ透過〔意図的差分〕、パート・data-* 増減なし）。#2032 で shadcn/ui と突合済み（合成パターンは既存 API で再現可・コード変更なし、判定は §12.4） |
| `.agents/skills/ark-ui/references/components/overlays/toast.md` | Toast | Toast | Toast (`toast`) | — | Toast (`toast`) | `toast` | `toast` | 実装済み | headless+styled 実装済み（#760、キュー状態機械は `Disclosure`/`SingleSelect` に収まらないため `Component`/`Hydrate` 直接実装。#1643 で Zag.js/ark-ui/Radix Primitives と突合済み、是正 4 点（root `data-state`/`tabindex`、group `tabindex`、group ラベル既定値）、パート増減なし・`data-*` 1 件増（`data-state`）） |
| `.agents/skills/ark-ui/references/components/overlays/floating-panel.md` | FloatingPanel | FloatingPanel | — | — | — | `floating_panel` | `floating_panel` | 実装済み | headless+styled 実装済み（イシュー #827、`docs/policy/intentional-non-adoption.md` §7 の保留区分から解除。#1640 で ark-ui（zag）と突合し、header/control への data-stage 付与・body への Stage::Minimized 時 hidden 付与を是正） |
| `.agents/skills/ark-ui/references/components/overlays/tour.md` | Tour | Tour | — | — | — | `tour` | `tour` | 実装済み | headless+styled 実装済み（#841、#735 保留の解除）。決定的な状態機械・SSR 出力のみが対象で、対象要素の実座標追従・スクロール/リサイズ再計算・target セレクタの実解決は `fandhe-frontend-wasm-full` の後続イシューのスコープ。イシュー #1666 で ark-ui/zag.js と突合し `control` パーツ・`content` の `tabindex`/`data-step`・`action_trigger` の `data-type`/`disabled` を追加（13 anatomy パーツへ） |
| `.agents/skills/ark-ui/references/components/overlays/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/guides/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/guides/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/animation.md` | Animation | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/component-state.md` | ComponentState | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/composition.md` | Composition | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/forms.md` | Forms | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/ref.md` | Ref | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/guides/styling.md` | Styling | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/overview/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/overview/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/about.md` | About | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/changelog.md` | Changelog | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/framework-differences.md` | FrameworkDifferences | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/getting-started.md` | GettingStarted | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/llms-txt.md` | LlmsTxt | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/ark-ui/references/overview/mcp-server.md` | McpServer | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/ark-ui/references/utilities/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/ark-ui/references/utilities/highlight.md` | Highlight | Highlight | — | — | — | — | `highlight` | 実装済み | #775。pre-styled 静的部品 実装済み |
| `.agents/skills/ark-ui/references/utilities/client-only.md` | ClientOnly | ClientOnly | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/download-trigger.md` | DownloadTrigger | DownloadTrigger | — | — | — | `download_trigger` | `download_trigger` | 実装済み | #828。保留（#735 §7「JS ランタイム固有 utilities のうち静的実装可能なもの」）を利用要望 issue（#828）の起票により解除。`a[download]` 属性による静的部品として実装（`Blob`/`data`/`mimeType` は JS 前提のため対応しない）。#1628 で参照突合済み: anatomy/`data-*`/ARIA の是正なし。`a` 要素採用に伴う Space 非起動・`asChild` 非対応は意図的差分 |
| `.agents/skills/ark-ui/references/utilities/environment.md` | Environment | EnvironmentProvider | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/focus-trap.md` | FocusTrap | — | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/format-byte.md` | FormatByte | FormatByte | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_byte`（Intl 非依存の決定的純関数） |
| `.agents/skills/ark-ui/references/utilities/format-number.md` | FormatNumber | FormatNumber | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_number`（Intl 非依存の決定的純関数） |
| `.agents/skills/ark-ui/references/utilities/format-relative-time.md` | FormatRelativeTime | — | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_relative_time`（基準時刻は呼び出し側注入、現在時刻 API 非依存） |
| `.agents/skills/ark-ui/references/utilities/format-time.md` | FormatTime | — | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_time`（決定的純関数） |
| `.agents/skills/ark-ui/references/utilities/frame.md` | Frame | — | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/json-tree-view.md` | JsonTreeView | — | — | — | — | `json_tree_view` | `json_tree_view` | 実装済み | **保留解除**（イシュー #829、`tree_view`（#753）の派生として実装。headless `crates/headless-ui/src/json_tree_view.rs` + styled `crates/pre-styled-ui/src/json_tree_view.rs`。`docs/policy/intentional-non-adoption.md` §7 の解除記録参照）。**#1661 で参照突合済み**（`colon` パーツ新設・`key`/`colon`/`value` を `branch-text`/`item-text` の内側へ入れ子化・`data-kind` 語彙を `"bool"` から `"boolean"` へ変更〔破壊的変更〕） |
| `.agents/skills/ark-ui/references/utilities/locale.md` | Locale | LocaleProvider | — | — | — | — | — | 実装済み（Rust 最適化形） | イシュー #854。`Locale` 値型（`crates/headless-ui/src/format.rs` の `format` mod、en/ja）として実装。`LocaleProvider` の Context/Provider 機構は非採用のまま（`docs/policy/intentional-non-adoption.md` §3.23 参照） |
| `.agents/skills/ark-ui/references/utilities/presence.md` | Presence | Presence | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/swap.md` | Swap | — | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/ark-ui/references/utilities/README.md` | README | — | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

### Part B: chakra-ui（`.agents/skills/chakra-ui/references/`、269 件）

#### `.agents/skills/chakra-ui/references/blocks/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/blocks/README.md` | — | README | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/blocks/ai.md` | — | Ai | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/app-headers.md` | — | AppHeaders | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/app-integrations.md` | — | AppIntegrations | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/app-navbars.md` | — | AppNavbars | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/authentication.md` | — | Authentication | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/banners.md` | — | Banners | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/blogs.md` | — | Blogs | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/cards.md` | — | Cards | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/careers.md` | — | Careers | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/charts.md` | — | Charts | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/contacts.md` | — | Contacts | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/cta.md` | — | Cta | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/dividers.md` | — | Dividers | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-changelog.md` | — | DocsChangelog | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-code-block.md` | — | DocsCodeBlock | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-example-preview.md` | — | DocsExamplePreview | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-header.md` | — | DocsHeader | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-navbar.md` | — | DocsNavbar | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-pagination.md` | — | DocsPagination | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-parameter-field.md` | — | DocsParameterField | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-sidebar.md` | — | DocsSidebar | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-step.md` | — | DocsStep | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/docs-toc.md` | — | DocsToc | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/faqs.md` | — | Faqs | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/features.md` | — | Features | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/feeds.md` | — | Feeds | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/footers.md` | — | Footers | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/help-center.md` | — | HelpCenter | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/heroes.md` | — | Heroes | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/layouts.md` | — | Layouts | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/logos.md` | — | Logos | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/marketing-headers.md` | — | MarketingHeaders | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/marketing-navbars.md` | — | MarketingNavbars | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/notifications.md` | — | Notifications | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/onboarding.md` | — | Onboarding | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/org-switcher.md` | — | OrgSwitcher | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/pricing.md` | — | Pricing | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/product-categories.md` | — | ProductCategories | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/product-grid.md` | — | ProductGrid | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/product-reviews.md` | — | ProductReviews | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/profiles.md` | — | Profiles | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/property-panels.md` | — | PropertyPanels | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/settings.md` | — | Settings | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/sharing.md` | — | Sharing | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/shopping-carts.md` | — | ShoppingCarts | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/sidebars.md` | — | Sidebars | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/stats.md` | — | Stats | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/store-signup-offers.md` | — | StoreSignupOffers | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/teams.md` | — | Teams | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/testimonials.md` | — | Testimonials | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |
| `.agents/skills/chakra-ui/references/blocks/webhooks.md` | — | Webhooks | — | — | — | — | — | 対象外 | （#735、chakra-ui Pro の商用テンプレート集。§2 の対象外定義拡張） |

#### `.agents/skills/chakra-ui/references/charts/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/charts/README.md` | — | README | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/charts/area-chart.md` | — | AreaChart | — | — | — | — | `area_chart` | 実装済み | 保留解除。#848（軸/グリッド/凡例/ツールチップ/積み上げは #847 以降のスコープ） |
| `.agents/skills/chakra-ui/references/charts/axes.md` | — | Axes | — | — | — | — | `charts::axis`（`y_axis`/`x_axis_linear`/`x_axis_categories`） | 実装済み | #847、詳細は `docs/design/charts-foundation-design.md` |
| `.agents/skills/chakra-ui/references/charts/bar-chart.md` | — | BarChart | — | — | — | — | `charts::bar_chart` | 実装済み | headless-ui 非経由（styled 直下で新規 anatomy `bar-chart` を定義）。#849（親 Phase #845、charts 基盤 #846 の上に実装）。`docs/policy/intentional-non-adoption.md` §7 の保留を解除。軸線・グリッド・凡例・ツールチップは #847 のスコープ |
| `.agents/skills/chakra-ui/references/charts/bar-list.md` | — | BarList | — | — | — | — | `charts::bar_list` | 実装済み | headless-ui 非経由（styled 直下で新規 anatomy `bar-list` を定義）。#849（親 Phase #845）。`docs/policy/intentional-non-adoption.md` §7 の保留を解除 |
| `.agents/skills/chakra-ui/references/charts/bar-segment.md` | — | BarSegment | — | — | — | — | `charts::bar_segment` | 実装済み | headless-ui 非経由（styled 直下で新規 anatomy `bar-segment` を定義）。#849（親 Phase #845）。`docs/policy/intentional-non-adoption.md` §7 の保留を解除 |
| `.agents/skills/chakra-ui/references/charts/cartesian-grid.md` | — | CartesianGrid | — | — | — | — | `charts::grid`（`cartesian_grid`） | 実装済み | #847、詳細は `docs/design/charts-foundation-design.md` |
| `.agents/skills/chakra-ui/references/charts/donut-chart.md` | — | DonutChart | — | — | — | — | `donut_chart` | 実装済み | 保留解除。#850、charts 基盤（#846）を用いたドーナツグラフ、詳細は `crates/pre-styled-ui/src/donut_chart.rs` rustdoc |
| `.agents/skills/chakra-ui/references/charts/installation.md` | — | Installation | — | — | — | — | `charts`（外部依存追加なし、`fandhe-frontend-pre-styled-ui` のみで完結） | 実装済み | 保留解除（基盤のみ）。#846、詳細は `docs/design/charts-foundation-design.md` |
| `.agents/skills/chakra-ui/references/charts/legend.md` | — | Legend | — | — | — | — | `charts::legend`（`legend`） | 実装済み | #847、詳細は `docs/design/charts-foundation-design.md` |
| `.agents/skills/chakra-ui/references/charts/line-chart.md` | — | LineChart | — | — | — | — | `line_chart` | 実装済み | 保留解除。#848（軸/グリッド/凡例/ツールチップ/積み上げは #847 以降のスコープ） |
| `.agents/skills/chakra-ui/references/charts/pie-chart.md` | — | PieChart | — | — | — | — | `pie_chart` | 実装済み | 保留解除。#850、charts 基盤（#846）を用いた円グラフ、詳細は `crates/pre-styled-ui/src/pie_chart.rs` rustdoc |
| `.agents/skills/chakra-ui/references/charts/radar-chart.md` | — | RadarChart | — | — | — | — | `charts::radar_chart` | 実装済み | headless-ui 非経由（styled 直下で新規 anatomy）。#851（親 Phase #845、charts 基盤 #846 の上に実装）。保留解除 |
| `.agents/skills/chakra-ui/references/charts/scatter-chart.md` | — | ScatterChart | — | — | — | — | `charts::scatter_chart` | 実装済み | headless-ui 非経由（styled 直下で新規 anatomy）。#851（親 Phase #845、charts 基盤 #846 の上に実装）。保留解除 |
| `.agents/skills/chakra-ui/references/charts/sparkline.md` | — | Sparkline | — | — | — | — | `sparkline` | 実装済み | 保留解除。#848（単一系列専用。複数系列は LineChart/AreaChart を使用） |
| `.agents/skills/chakra-ui/references/charts/tooltip.md` | — | Tooltip | — | — | — | — | `charts::tooltip`（`datum`/`datum_label`。汎用 headless Tooltip（`tooltip` モジュール）とは別物） | 実装済み | #847、詳細は `docs/design/charts-foundation-design.md` |
| `.agents/skills/chakra-ui/references/charts/use-chart.md` | — | UseChart | — | — | Chart (`chart`) | — | `charts`（`ChartData`/`LinearScale`/SVG ヘルパー） | 実装済み | 保留解除（基盤のみ）。#846、詳細は `docs/design/charts-foundation-design.md` |

#### `.agents/skills/chakra-ui/references/components/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/README.md` | — | README | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/chakra-ui/references/components/buttons/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/buttons/button.md` | — | Button | — | Button (`button`) | Button (`button`) | — | `button` | 実装済み | pre-styled 静的部品 実装済み。#2009 で shadcn/ui と突合済み: 背景・輪郭なし + hover 時下線の `ButtonVariant::Link` を追加（既存 6 variant は純追加で不変）。icon size 語彙・loading・状態（`data-state`）・a11y・ダーク対応・トークン整合は既存軸で充足済みのため合わせず、button-group 合成は Phase 4（#2058）へ切り出し |
| `.agents/skills/chakra-ui/references/components/buttons/download-trigger.md` | DownloadTrigger | DownloadTrigger | — | — | — | `download_trigger` | `download_trigger` | 実装済み | #828。保留（#735 §7「JS ランタイム固有 utilities のうち静的実装可能なもの」）を利用要望 issue（#828）の起票により解除。`a[download]` 属性による静的部品として実装（`Blob`/`data`/`mimeType` は JS 前提のため対応しない）。#1628 で参照突合済み: anatomy/`data-*`/ARIA の是正なし。`a` 要素採用に伴う Space 非起動・`asChild` 非対応は意図的差分 |
| `.agents/skills/chakra-ui/references/components/buttons/close-button.md` | — | CloseButton | — | — | — | — | `button`（`close_button`） | 実装済み | #830。保留（Button バリエーション、#735 §7）を `Button` variant 拡張要望 issue（#830）の起票により解除。独立部品ではなく `button` recipe の icon-only 修飾 variant として実装（`data-scope="button"` を共有）。#1674 で参照サイト（chakra `_icon` / Radix IconButton）と突合し、アイコン寸法写像 `icon_size_for` を追加。close_button 既定 Solid は意図的差分 |
| `.agents/skills/chakra-ui/references/components/buttons/icon-button.md` | — | IconButton | — | Icon Button (`icon-button`) | — | — | `button`（`icon_button`） | 実装済み | #830。close-button と同一の解除・実装判断（同上）。#1674 で参照サイト（chakra `_icon` / Radix IconButton）と突合し、アイコン寸法写像 `icon_size_for` を追加。close_button 既定 Solid は意図的差分 |

#### `.agents/skills/chakra-ui/references/components/collections/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/collections/select.md` | Select | Select | — | — | — | `select` | `select` | 実装済み | headless+styled 実装済み。#1619 で参照突合（`SelectProps` 共有 disabled/readonly/invalid/required の一律付与、trigger の data-placeholder-shown、item の root disabled 伝播と data-selected、item-text 3 状態属性、item-group-label の role="presentation"、item-indicator の aria-hidden。data-state="checked"/"unchecked" 語彙は combobox/listbox とのクレート横断整合を優先し非追随）。#2019 で shadcn/ui と突合済み: `content` の max-height/overflow-y（既定 16rem、`size` variant 別スケール、listbox #1502 と同型）のスクロール対応、`trigger` の data-invalid/data-readonly 消費（chakra-ui/Radix Themes 基準の既存視覚言語 `input.rs`/`date_input.rs` を踏襲、native-select #2017 と同型の 3 者競合判断）を追加。size sm/default・グループ見出し（item-group-label）・disabled item・リーディングアイコン付き項目は既存対応（構造的に対応可能）で差分なし。Separator/ScrollUpButton/ScrollDownButton は #2186 で 3 パーツを追加（15 → 18 anatomy、Themes 側も着装済み。可視性判定・押下スクロールの配線は wasm-full 別イシュー）。Align Item（item-aligned）は #2207 で評価済み・保留（推奨見送り、`docs/design/select-item-aligned-positioning-evaluation.md`） |
| `.agents/skills/chakra-ui/references/components/collections/combobox.md` | Combobox | Combobox | — | — | — | `combobox` | `combobox` | 実装済み | headless+styled 実装済み（#749、PR #793）。#1605 で参照突合（`ComboboxProps` 共有 disabled/readonly/invalid/required の一律付与、item の data-state="checked"/"unchecked" 語彙は select/listbox とのクレート横断整合を優先し非追随） |
| `.agents/skills/chakra-ui/references/components/collections/listbox.md` | Listbox | Listbox | — | — | — | `listbox` | `listbox` | 実装済み | headless+styled 実装済み（#750。#1611 で参照突合: ListboxProps 共有・data-selected/data-orientation・item-text 状態属性を是正。Input/Empty パーツ・extended mode・select-all・data-empty/data-layout は見送り） |
| `.agents/skills/chakra-ui/references/components/collections/tree-view.md` | TreeView | TreeView | — | — | — | `tree_view` | `tree_view` | 実装済み | headless+styled 実装済み（#1667 で ark-ui docs / zag.js と参照突合済み。詳細は ark-ui 側の行を参照） |

#### `.agents/skills/chakra-ui/references/components/concepts/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/concepts/animation.md` | — | Animation | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/components/concepts/color-mode.md` | — | ColorMode | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/components/concepts/composition.md` | — | Composition | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/components/concepts/overview.md` | — | Overview | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/components/concepts/server-components.md` | — | ServerComponents | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/components/concepts/testing.md` | — | Testing | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/chakra-ui/references/components/data-display/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/data-display/avatar.md` | Avatar | Avatar | — | — | — | `avatar` | `avatar` | 実装済み | headless+styled 実装済み |
| `.agents/skills/chakra-ui/references/components/data-display/badge.md` | — | Badge | — | Badge (`badge`) | Badge (`badge`) | — | `badge` | 実装済み | pre-styled 静的部品 実装済み。#2045 で shadcn/ui と突合済み: 背景・輪郭なしの `BadgeVariant::Plain` を追加、`<a>` として組み立てる専用コンストラクタ `badge::link` を追加（既存 4 variant は純追加で不変）。角丸 pill・`data-icon` 属性・子孫 svg 寸法強制・size 軸・`aria-invalid`・RTL は既存軸・既定設計を維持するため合わせず、`<a>` 時の hover 表現は複合状態機構 #2203 へ切り出し |
| `.agents/skills/chakra-ui/references/components/data-display/card.md` | — | Card | — | Card (`card`) | Card (`card`) | — | `card` | 実装済み | pre-styled 静的部品 実装済み。#2046 で shadcn/ui と突合: `action`（header 右上スロット）・`cover`（cover image 枠）・`data-bordered`（区切り線 opt-in）を純追加、size sm 相当は既存 5 段 size 軸で包含済みと判断し変更なし |
| `.agents/skills/chakra-ui/references/components/data-display/table.md` | — | Table | — | Table (`table`) | Table (`table`) | — | `table` | 実装済み | pre-styled 静的部品 実装済み（#767。`stickyHeader` は #1571、`ScrollArea` 連携は #1572 で `table::scroll_area` パーツとして実装済み。`interactive` は #2052（shadcn/ui 突合）で実装済み、`showColumnBorder`/`ColumnGroup` はスコープ外） |
| `.agents/skills/chakra-ui/references/components/data-display/data-list.md` | — | DataList | — | Data List (`data-list`) | — | — | `data_list` | 実装済み | pre-styled 静的部品 実装済み（#767。`variant`（subtle/bold）/`size` variant は #1559 で追加済み） |
| `.agents/skills/chakra-ui/references/components/data-display/tag.md` | — | Tag | — | — | — | — | `tag` | 実装済み | pre-styled 静的部品 実装済み（#768） |
| `.agents/skills/chakra-ui/references/components/data-display/stat.md` | — | Stat | — | — | — | — | `stat` | 実装済み | pre-styled 静的部品 実装済み（#769。headless-ui は変更なし。スタイル調整 #1568 済み） |
| `.agents/skills/chakra-ui/references/components/data-display/timeline.md` | — | Timeline | — | — | — | — | `timeline` | 実装済み | pre-styled 静的部品 実装済み（#769。headless-ui は変更なし） |
| `.agents/skills/chakra-ui/references/components/data-display/image.md` | — | Image | — | — | — | — | `image` | 実装済み | #770。状態機械なし静的部品、pre-styled 層のみに実装（headless-ui は変更なし）。fit（object-fit）/aspect-ratio の 2 軸 variant、alt 必須引数 |
| `.agents/skills/chakra-ui/references/components/data-display/icon.md` | — | Icon | — | — | — | — | `icon` | 実装済み | #770。状態機械なし静的部品、pre-styled 層のみに実装（headless-ui は変更なし）。size variant のみ、SVG 本体は呼び出し側がノード木 API で構築 |
| `.agents/skills/chakra-ui/references/components/data-display/clipboard.md` | Clipboard | Clipboard | — | — | — | `clipboard` | `clipboard` | 実装済み | headless+styled+wasm 配線 実装済み（#773、PR #816） |
| `.agents/skills/chakra-ui/references/components/data-display/qr-code.md` | QrCode | QrCode | — | — | — | `qr_code` | `qr_code` | 実装済み | headless+styled 実装済み（#774）。#1634 で参照突合済み（frame の xmlns・role 条件付与を是正） |
| `.agents/skills/chakra-ui/references/components/data-display/marquee.md` | Marquee | Marquee | — | — | — | — | `marquee` | 実装済み（再導入） | #831 で `docs/policy/intentional-non-adoption.md` §3.24 の再評価トリガー 1（CSS のみ・`prefers-reduced-motion` 対応の決定的設計案）を充足し再導入（CSS のみ・JS ゼロ）。headless-ui は変更なし、pre-styled-ui 層のみで新規 anatomy を定義 |

#### `.agents/skills/chakra-ui/references/components/date-time/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/date-time/date-picker.md` | DatePicker | DatePicker | — | — | — | `date_picker` | `date_picker` | 実装済み | headless+styled 実装済み（#835、親トラッキング #832。`docs/policy/intentional-non-adoption.md` §7（#735）の保留解除）。#1627 で参照突合（`DatePickerProps` 一律付与・`for_`・`aria-invalid`。View 系パーツ・`data-view` は意図的非追随） |
| `.agents/skills/chakra-ui/references/components/date-time/calendar.md` | — | Calendar | — | — | Calendar (`calendar`) | `calendar` | `calendar` | 実装済み | headless+styled 実装済み（#835、親トラッキング #832。`docs/policy/intentional-non-adoption.md` §7（#735）の保留解除）。#2010 で shadcn/ui と突合済み（判定は §12.4） |

#### `.agents/skills/chakra-ui/references/components/disclosure/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/disclosure/accordion.md` | Accordion | Accordion | — | — | — | `accordion` | `accordion` | 実装済み | headless+styled 実装済み（#1636 で ark-ui/Radix 参照突合済み、詳細は上記 ark-ui 行参照） |
| `.agents/skills/chakra-ui/references/components/disclosure/collapsible.md` | Collapsible | Collapsible | — | — | — | `collapsible` | `collapsible` | 実装済み | headless+styled 実装済み（#1682 recipe / #1683 Themes ページ）。#1637 で参照突合済み（content/indicator へ data-disabled 追加、data-collapsible・サイズ計測系は非採用） |
| `.agents/skills/chakra-ui/references/components/disclosure/tabs.md` | Tabs | Tabs | — | — | — | `tabs` | `tabs` | 実装済み | headless+styled 実装済み。#1656 で参照突合済み（是正なし。Demo を 3 タブ + disabled へ拡張）。#2194 で headless-ui + wasm-full の a11y 挙動を Radix と突合（dialog は右クリック外側 pointerdown の非閉鎖を実装、tabs は是正なし） |
| `.agents/skills/chakra-ui/references/components/disclosure/pagination.md` | Pagination | Pagination | — | — | — | `pagination` | `pagination` | 実装済み | headless+styled 実装済み（#751、PR #796、#716 保留の解除。#1655 で first/last trigger・data-index を追加し ark-ui と突合済み） |
| `.agents/skills/chakra-ui/references/components/disclosure/steps.md` | Steps | Steps | — | — | — | `steps` | `steps` | 実装済み | headless+styled 実装済み（#752、#716 保留の解除。#1665 で参照突合済み） |
| `.agents/skills/chakra-ui/references/components/disclosure/carousel.md` | Carousel | Carousel | — | — | — | `carousel` | `carousel` | 実装済み | headless+styled 実装済み（#754）。zag.js との参照突合済み（#1660、data-orientation 全パーツ拡張・data-index/data-inview 追加・First/Last dispatch 追加）。autoplay（play/pause/aria-live 切替/delay）・progress-text/autoplay-trigger パーツ・aria-hidden/aria-controls は初期実装スコープ外（`crates/headless-ui/src/carousel.rs` module doc 参照） |
| `.agents/skills/chakra-ui/references/components/disclosure/breadcrumb.md` | — | Breadcrumb | — | — | Breadcrumb (`breadcrumb`) | `breadcrumb` | `breadcrumb` | 実装済み | #755（#716 追加候補の消化）。headless+styled 実装済み。#1648 参照突合（差分なし、予約キー除去追加）。#2182: shadcn `BreadcrumbPage` の role/aria-disabled は不採用。#2027 で shadcn/ui と突合済み（`list` の `overflow-wrap` 追随、判定は §12.4） |

#### `.agents/skills/chakra-ui/references/components/feedback/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/feedback/progress.md` | Progress (linear) | Progress | — | — | — | `progress` | `progress` | 実装済み | headless+styled（root/range）実装済み。#1564 で linear（Track/Range）styled CSS・`ProgressVariant`/`ColorPalette` 軸を新設し pre-styled ラッパー未実装状態を解消。#2049 で shadcn/ui と突合し `ProgressVariant::Plain`（枠線なし中立トラック）を純追加。track 高さ・RTL・value 自動整形は意図的非採用 |
| `.agents/skills/chakra-ui/references/components/feedback/alert.md` | — | Alert | — | — | Alert (`alert`) | — | `alert` | 実装済み | pre-styled 静的部品 実装済み。#2043 で shadcn/ui と突合し `action` パートを純追加（判定は §12.4） |
| `.agents/skills/chakra-ui/references/components/feedback/spinner.md` | — | Spinner | — | Spinner (`spinner`) | Spinner (`spinner`) | — | `spinner` | 実装済み | pre-styled 静的部品 実装済み。#1567 でスタイルを参考サイト基準へ調整（半円弧・トラック透明既定・size 5 段を chakra 一致・reduced-motion 停止）。#2051 で shadcn/ui と突合（欠落 variant/state なし。`spinner_decorative` を公開 API 化、Button/Badge/Empty state 合成例を Examples へ追加） |
| `.agents/skills/chakra-ui/references/components/feedback/toast.md` | Toast | Toast | — | — | — | `toast` | `toast` | 実装済み | headless+styled 実装済み（#760。#1643 で chakra-ui v3 Toast とも突合済み、`Indicator` パート・`loading` type は見送り） |
| `.agents/skills/chakra-ui/references/components/feedback/progress-circle.md` | Progress (circular) | ProgressCircle | — | — | — | `progress` | `progress` | 実装済み | #763（既存 progress mod を circular 対応へ拡張。headless は #600 で実装済み、pre-styled ラッパーを #763 で追加）。#1688 で唯一の circular 参照元として突合し、indeterminate の弧表現を追加是正（size の px 換算値・value-text 中央配置・`circular-progress` keyframes は意図的に不採用）。#1689 で Themes ページ（`/themes/progress/`、単一ページのまま）の Demo・原稿を circular indeterminate 弧表現へ追随 |
| `.agents/skills/chakra-ui/references/components/feedback/skeleton.md` | — | Skeleton | — | Skeleton (`skeleton`) | Skeleton (`skeleton`) | — | `skeleton` | 実装済み | #764。pre-styled 静的部品 実装済み。#1566 でスタイルを参考サイト基準へ調整（`bg-emphasized` 背景・`animation` 軸追加）。#2050 で shadcn/ui と突合（欠落 variant/state なし。shimmer は text 向け utility のため不採用、Card/Text/Form/Table 合成例を Examples へ追加） |
| `.agents/skills/chakra-ui/references/components/feedback/status.md` | — | Status | — | — | — | — | `status` | 実装済み | pre-styled 静的部品 実装済み（#765） |
| `.agents/skills/chakra-ui/references/components/feedback/empty-state.md` | — | EmptyState | — | — | Empty (`empty`) | — | `empty_state` | 実装済み | pre-styled 静的部品 実装済み（#765）。#2047 で shadcn/ui `Empty` と突合済み（Outline/Subtle/Boxed の 3 バリアントを純追加、判定は §12.4） |

#### `.agents/skills/chakra-ui/references/components/forms/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/forms/checkbox.md` | Checkbox | Checkbox | — | — | — | `checkbox` | `checkbox` | 実装済み | headless+styled 実装済み（#730） |
| `.agents/skills/chakra-ui/references/components/forms/field.md` | Field | Field | — | — | Field (`field`) | `field` | `field` | 実装済み | headless+styled 実装済み（#1684 recipe / #1685 Themes ページ）。root/label/helper-text/error-text/required-indicator の 5 slot + `orientation` 軸。#2184 で error_text へ shadcn/ui `FieldError` の `role="alert"` を純追加（`aria-live="polite"` は維持）。#2185 で group/content/title/separator（内部 separator-line/separator-content）の 6 slot を純追加（shadcn/ui FieldGroup/FieldContent/FieldTitle/FieldSeparator 相当）。#2160 で helper-text へ horizontal/responsive 時の `text-wrap: balance`（shadcn/ui `FieldDescription` の `group-has-[[data-orientation=horizontal]]/field` 相当）を純追加 |
| `.agents/skills/chakra-ui/references/components/forms/fieldset.md` | Fieldset | Fieldset | — | — | — | `fieldset` | `fieldset` | 実装済み | headless+styled 実装済み（#1686 recipe / #1687 Themes ページ）。root/legend/helper-text/error-text の 4 slot + `size` 軸。legend の `legend`/`label` 2 段見出しサイズは shadcn/ui `FieldLegend` と突合済み（#2214） |
| `.agents/skills/chakra-ui/references/components/forms/radio.md` | RadioGroup | Radio | — | — | — | `radio_group` | `radio_group` | 実装済み | headless+styled 実装済み。イシュー #1616 で ark-ui / Radix Primitives と突合し是正済み（詳細は上記 radio-group 行参照） |
| `.agents/skills/chakra-ui/references/components/forms/switch.md` | Switch | Switch | — | — | — | `switch` | `switch` | 実装済み | headless+styled 実装済み。イシュー #1622 で ark-ui / Radix Primitives と突合し是正済み（詳細は上記 switch 行参照） |
| `.agents/skills/chakra-ui/references/components/forms/input.md` | — | Input | — | Text Field (`text-field`) | Input (`input`) | — | `input` | 実装済み | pre-styled 静的部品として実装済み（#737） |
| `.agents/skills/chakra-ui/references/components/forms/textarea.md` | — | Textarea | — | Text Area (`text-area`) | Textarea (`textarea`) | — | `textarea` | 実装済み | pre-styled 静的部品として実装済み（#737）。#2022 で shadcn/ui と突合済み: 自動高さ調整（`field-sizing: content`）は #1511 の `data-autoresize` 状態規則で既に対応済み、disabled の背景色変化・`aria-invalid` の box-shadow リングはいずれも既存の視覚言語判断（opacity ベース disabled・outline 限定フォーカスリング）を優先し意図的に非追随（`input` #2015/#2149 と同型判断）、size/variant は既存 5 段・3 variant で差分なし、label+helper_text 合成・Invalid/Disabled Demo は docs サイト Examples/Demo を新設して実演した（recipe/CSS 出力に変更なし） |
| `.agents/skills/chakra-ui/references/components/forms/native-select.md` | — | NativeSelect | — | — | Native Select (`native-select`) | — | `native_select` | 実装済み | pre-styled 静的部品として実装済み（#737）。#2017 で shadcn/ui と突合済み: size sm/default・disabled はいずれも既存対応で差分なし、aria-invalid の box-shadow リング・chevron アイコンのラッパー表現は既存の視覚言語判断を踏襲し意図的に非追随、optgroup は既存 API のまま描画可能なため Demo へ追加（コード変更なし）、option/optgroup の system color 指定は #2204 で「recipe() 外側への生 CSS 追記」（field.rs/status.rs と同型）を採用し実装済み（背景色は --fandhe-color-bg トークン優先＋Canvas フォールバック、color は select の継承に委ね非明示。Windows/Linux 実機のポップアップ描画は未検証のまま再評価トリガーとして残す）、label+helper_text 合成は docs サイト Examples を新設して実演した（recipe/CSS 出力に変更なし） |
| `.agents/skills/chakra-ui/references/components/forms/number-input.md` | NumberInput | NumberInput | — | — | — | `number_input` | `number_input` | 実装済み | headless+styled 実装済み（#738、PR #785。#1613 参照突合済み: ValueText 追加、Scrubber 非採用） |
| `.agents/skills/chakra-ui/references/components/forms/pin-input.md` | PinInput | PinInput | — | — | — | `pin_input` | `pin_input` | 実装済み | headless+styled 実装済み（#739、PR #784。#1615 で ark-ui/Radix と突合し是正） |
| `.agents/skills/chakra-ui/references/components/forms/password-input.md` | PasswordInput | PasswordInput | — | — | — | `password_input` | `password_input` | 実装済み | headless+styled 実装済み（#740。#1614 で参照突合: readonly・パーツ別 data-*・autocapitalize/spellcheck 追加、aria-pressed/tab 順序は意図的差分） |
| `.agents/skills/chakra-ui/references/components/forms/slider.md` | Slider | Slider | — | — | — | `slider` | `slider` | 実装済み | headless+styled 実装済み（#741）。#2020 で shadcn/ui と突合: 参照スクショはいずれも複数 thumb（range slider）のバリエーションだが、#2188 で複数 thumb 対応を評価済み（`docs/design/slider-range-thumbs-evaluation.md`）。#741 の見送りはスコープ先送りであり `intentional-non-adoption.md` の非採用項目ではない。採否はユーザー判断待ち（同 policy §7 保留行参照）。突合作業中に判明した Themes 側追随ギャップ（headless anatomy は #1904 で追加済みだった marker-group/marker が未スタイルのまま）を解消し、styled `marker`/`marker_group` を新設 |
| `.agents/skills/chakra-ui/references/components/forms/rating.md` | RatingGroup | Rating | — | — | — | `rating_group` | `rating_group` | 実装済み | headless+styled 実装済み（#742）。イシュー #1617 で `RatingGroupProps` 新設・control/label `data-*` 追加。当初案の roving tabindex 先行公開は DOM 配線未実装のため撤回し、`item` は tabindex 非出力（codex-review 指摘対応） |
| `.agents/skills/chakra-ui/references/components/forms/segmented-control.md` | SegmentGroup | SegmentedControl | — | — | — | `segment_group` | `segment_group` | 実装済み | headless+styled 実装済み（#743、参照突合 #1618） |
| `.agents/skills/chakra-ui/references/components/forms/tags-input.md` | TagsInput | TagsInput | — | — | — | `tags_input` | `tags_input` | 実装済み | headless+styled 実装済み（#744）。#1623 で ark-ui/chakra と突合し是正（`role="listbox"`/`role="option"` 撤去・`TagsInputProps`/`TagItem` 新設・highlight 系 dispatch 追加） |
| `.agents/skills/chakra-ui/references/components/forms/editable.md` | Editable | Editable | — | — | — | `editable` | `editable` | 実装済み | headless+styled 実装済み（#745）。#1606 で anatomy/data-*/キーボード操作を参照突合済み |
| `.agents/skills/chakra-ui/references/components/forms/checkbox-card.md` | — | CheckboxCard | — | Checkbox Cards (`checkbox-cards`) | — | — | `checkbox_card` | 実装済み | pre-styled styled バリエーション実装済み（#747。headless-ui は変更なし、状態機械は headless Checkbox を再利用）。Radix Themes `Checkbox Cards` は複数選択の**カード群**（group 版）であり、本行の `checkbox_card` は単体版。group 版は #1676 で保留（既存 `checkbox_group`（両層、#997）+ `checkbox_card` の合成で表現できない要件が特定されるか利用要望が出た時点で再評価。§11 参照） |
| `.agents/skills/chakra-ui/references/components/forms/radio-card.md` | — | RadioCard | — | Radio Cards (`radio-cards`) | — | — | `radio_card` | 実装済み | pre-styled styled バリエーション実装済み（#747。headless-ui は変更なし、状態機械は headless RadioGroup を再利用）。`radio_card::root` は `role="radiogroup"` のグループコンテナとして複数 item を受け取り単一選択を実現しており（`crates/pre-styled-ui/src/radio_card.rs`）、Radix Themes `Radio Cards`（単一選択の**カード群**、`docs/design/radix-themes-survey.md`）の group 版仕様を既に満たす。旧記述（本行 `radio_card` は単体版・group 版は保留）は誤りのため訂正（#1676）。#2213 で shadcn/ui のカード選択パターン（選択時にカード面も塗る）に倣い `item` checked 背景（`--fandhe-palette-subtle`）を追加、参照競合の判定は shadcn 採用（chakra-ui/Radix Themes の枠線のみ既定 variant には追随しない） |
| `.agents/skills/chakra-ui/references/components/forms/color-picker.md` | ColorPicker | ColorPicker | — | — | — | `color_picker` | `color_picker` | 実装済み | headless+styled 実装済み（#839、親 #837）。canvas 非依存（CSS グラデーション + 導出整数割合）で `docs/policy/intentional-non-adoption.md` §7 再評価トリガー充足、保留解除。#1604 で参照突合（`ColorPickerProps` 共有・`data-channel`/`data-orientation`・`increment`/`decrement` dispatch 契約を是正。パート名改名・ValueSwatch・DOM 配線は見送り） |
| `.agents/skills/chakra-ui/references/components/forms/color-swatch.md` | — | ColorSwatch | — | — | — | — | `color_swatch` | 実装済み | pre-styled 静的部品として実装済み（#838。headless-ui には対応する anatomy を新設しない。色変換コアは `fandhe-frontend-headless-ui::color`、親 #837） |
| `.agents/skills/chakra-ui/references/components/forms/file-upload.md` | FileUpload | FileUpload | — | — | — | `file_upload` | `file_upload` | 実装済み | headless+styled+wasm 実装済み（#840、`docs/policy/intentional-non-adoption.md` §7 保留解除。ItemPreview/ItemPreviewImage はスコープ外。#1609 で参照突合済み） |

#### `.agents/skills/chakra-ui/references/components/i18n/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/i18n/format-byte.md` | FormatByte | FormatByte | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_byte`（Intl 非依存の決定的純関数） |
| `.agents/skills/chakra-ui/references/components/i18n/format-number.md` | FormatNumber | FormatNumber | — | — | — | `format` | — | 実装済み | #853。`docs/policy/intentional-non-adoption.md` §3.23 の非採用から区分変更。`fandhe-frontend-headless-ui::format::format_number`（Intl 非依存の決定的純関数） |
| `.agents/skills/chakra-ui/references/components/i18n/locale-provider.md` | Locale | LocaleProvider | — | — | — | — | — | 実装済み（Rust 最適化形） | イシュー #854。`Locale` 値型（`format` mod、en/ja）として実装。`LocaleProvider` の Context/Provider 機構・グローバル既定ロケールは意図的に非採用のまま（`docs/policy/intentional-non-adoption.md` §3.23 参照） |

#### `.agents/skills/chakra-ui/references/components/layout/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/layout/separator.md` | — | Separator | Separator (`separator`) | Separator (`separator`) | Separator (`separator`) | — | `separator` | 実装済み | #772。pre-styled 静的部品 実装済み。#1585 でスタイルを参考サイト基準へ調整（`dotted` variant 追加・`--fandhe-separator-thickness` custom property 化）。#2053 で shadcn/ui と突合済み: variant/size/状態/vertical/RTL は差分なし（shadcn は軸なし単一意匠、本側が上位互換）。ラベル付き合成（`group`/`label`、chakra-ui の HStack + Text 合成相当）を pre-styled-only パートとして補完。参照競合: 罫線の実装方式（shadcn `bg-border`+`h-px` に対し本側は `border-*-width` を維持、純追加原則により chakra-ui の値を採る） |
| `.agents/skills/chakra-ui/references/components/layout/scroll-area.md` | ScrollArea | ScrollArea | — | — | — | `scroll_area` | `scroll_area` | 実装済み | headless+styled 実装済み（#825、保留解除。JS によるスクロール位置追従・thumb drag は本イシューのスコープ外。#1584 でスタイルを参考サイト基準へ調整（thumb 色トークン化・hover 強調・フォーカスリング canonical 化・custom property 公開）。#1662 で headless 側を参考サイトと突合（anatomy/data-* 増減なし、予約キー除去追加）。#2054 で shadcn/ui と突合済み（横スクロール `data-orientation="horizontal"`・端フェード `data-fade` を opt-in で補完、`scroll-fade` utility を吸収）） |
| `.agents/skills/chakra-ui/references/components/layout/splitter.md` | Splitter | Splitter | — | — | — | `splitter` | `splitter` | 実装済み | headless+styled 実装済み（#826、#735 保留の解除。#1664 で ark-ui docs/zag.js/WAI-ARIA APG と参照突合済み: panel の data-index/data-id、resize-trigger の隣接 2 パネル aria-controls/data-id、SplitterAction::IncrementLarge/DecrementLarge、drop_reserved を追加。data-focus/data-dragging・Enter collapse/expand・F6・非反転 aria-orientation は意図的非追随） |
| `.agents/skills/chakra-ui/references/components/layout/absolute-center.md` | — | AbsoluteCenter | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/aspect-ratio.md` | — | AspectRatio | Aspect Ratio (`aspect-ratio`) | Aspect Ratio (`aspect-ratio`) | Aspect Ratio (`aspect-ratio`) | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/bleed.md` | — | Bleed | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/box.md` | — | Box | — | Box (`box`) | — | — | — | 参照対象外 | #716/#724 で非採用確定済み（layout プリミティブ）。（#937）Radix Themes 側にも同一概念が存在するが、layout プリミティブ / Theme provider は本リポジトリの参照軸に含めない「参照対象外」（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。既存の非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない。 |
| `.agents/skills/chakra-ui/references/components/layout/center.md` | — | Center | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/container.md` | — | Container | — | Container (`container`) | — | — | — | 参照対象外 | #716/#724 で非採用確定済み（layout プリミティブ）。（#937）Radix Themes 側にも同一概念が存在するが、layout プリミティブ / Theme provider は本リポジトリの参照軸に含めない「参照対象外」（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。既存の非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない。 |
| `.agents/skills/chakra-ui/references/components/layout/flex.md` | — | Flex | — | Flex (`flex`) | — | — | — | 参照対象外 | #716/#724 で非採用確定済み（layout プリミティブ）。（#937）Radix Themes 側にも同一概念が存在するが、layout プリミティブ / Theme provider は本リポジトリの参照軸に含めない「参照対象外」（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。既存の非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない。 |
| `.agents/skills/chakra-ui/references/components/layout/float.md` | — | Float | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/grid.md` | — | Grid | — | Grid (`grid`) | — | — | — | 参照対象外 | #716/#724 で非採用確定済み（layout プリミティブ）。（#937）Radix Themes 側にも同一概念が存在するが、layout プリミティブ / Theme provider は本リポジトリの参照軸に含めない「参照対象外」（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。既存の非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない。 |
| `.agents/skills/chakra-ui/references/components/layout/group.md` | — | Group | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/simple-grid.md` | — | SimpleGrid | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/stack.md` | — | Stack | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |
| `.agents/skills/chakra-ui/references/components/layout/wrap.md` | — | Wrap | — | — | — | — | — | 意図的非採用 | #716/#724 で非採用確定済み（layout プリミティブ） |

#### `.agents/skills/chakra-ui/references/components/overlays/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/overlays/dialog.md` | Dialog | Dialog | Alert Dialog (`alert-dialog`) | Alert Dialog (`alert-dialog`) | Alert Dialog (`alert-dialog`) | `dialog` | `dialog` | 実装済み | headless+styled 実装済み。#1638 で突合し是正（content `tabindex="-1"` 固定付与、キーボード操作の文書化）。Alert Dialog は #1690 で pre-styled-only `footer` パートを追加し `DialogRole::Alertdialog` との組み合わせで表現（独立部品化しない）。#1691 で `/themes/dialog/` の Demo（footer）と Examples（alert dialog）に掲示。#2194 で headless-ui + wasm-full の a11y 挙動を Radix と突合（dialog は右クリック外側 pointerdown の非閉鎖を実装、tabs は是正なし） |
| `.agents/skills/chakra-ui/references/components/overlays/menu.md` | Menu | Menu | Context Menu (`context-menu`) | Context Menu (`context-menu`) | Context Menu (`context-menu`) | `menu` | `menu` | 実装済み | headless+styled 実装済み |
| `.agents/skills/chakra-ui/references/components/overlays/popover.md` | Popover | Popover | — | — | — | `popover` | `popover` | 実装済み | headless+styled 実装済み。#1642 で突合し是正（content `tabindex="-1"` 固定付与、キーボード操作の文書化。パート・data-* 増減なし） |
| `.agents/skills/chakra-ui/references/components/overlays/tooltip.md` | Tooltip | Tooltip | — | — | — | `tooltip` | `tooltip` | 実装済み | headless+styled 実装済み。#1645 で突合済み、是正なし。data-expanded/data-placement は意図的差分、パート・data-* 増減なし |
| `.agents/skills/chakra-ui/references/components/overlays/drawer.md` | Drawer | Drawer | — | — | Drawer (`drawer`) | `drawer` | `drawer` | 実装済み | headless+styled 実装済み（#758、dialog の状態機械を再利用。#1639 で参照突合済み、tabindex="-1" 追加、パート・data-* 増減なし） |
| `.agents/skills/chakra-ui/references/components/overlays/hover-card.md` | HoverCard | HoverCard | — | — | — | `hover_card` | `hover_card` | 実装済み | headless+styled 実装済み（#1641 で chakra-ui 基盤の Zag.js/Radix Primitives と突合済み、是正なし。data-side/data-align は positioner へ透過〔意図的差分〕、パート・data-* 増減なし） |
| `.agents/skills/chakra-ui/references/components/overlays/toggle-tip.md` | — | ToggleTip | — | — | — | `toggle_tip` | `toggle_tip` | 実装済み | headless+styled 実装済み（#761、PR #804）。#1644 で chakra-ui ToggleTip（Ark Popover 基盤）と突合済み、是正なし。パート・data-* 増減なし。ark-ui に該当部品なし（`ark-ui.com/docs/components/toggle-tip` は 404） |
| `.agents/skills/chakra-ui/references/components/overlays/action-bar.md` | — | ActionBar | — | — | — | `action_bar` | `action_bar` | 実装済み | headless+styled 実装済み（#762）。イシュー #1647 で参考基準（chakra-ui のみ、実体は Ark Popover の再利用）との突合を実施し、`content` の `role` を `"toolbar"` から `"dialog"`（非モーダル）へ是正・`data-expanded`/`tabindex="-1"`/close-trigger 既定 `aria-label` を追加した（破壊的変更）。`data-placement` 等の配置バリエーションはスタイル層の責務としてスコープ外のまま |
| `.agents/skills/chakra-ui/references/components/overlays/overlay-manager.md` | — | OverlayManager | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/overlays/floating-panel.md` | FloatingPanel | FloatingPanel | — | — | — | `floating_panel` | `floating_panel` | 実装済み | headless+styled 実装済み（イシュー #827、`docs/policy/intentional-non-adoption.md` §7 の保留区分から解除。#1640 で ark-ui（zag）と突合し、header/control への data-stage 付与・body への Stage::Minimized 時 hidden 付与を是正） |

#### `.agents/skills/chakra-ui/references/components/typography/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/typography/link.md` | — | Link | — | Link (`link`) | — | `link` | `link` | 実装済み | headless+styled 実装済み（#756、PR #801、#716 最優先候補の消化）。#1649 で参考サイトと突合済み・差分なし（意図的差分: `external` の不可分付与、`asChild`/装飾 prop は Themes 責務） |
| `.agents/skills/chakra-ui/references/components/typography/link-overlay.md` | — | LinkOverlay | — | — | — | `link_overlay` | `link_overlay` | 実装済み | headless+styled 実装済み（#756、PR #801、#716 最優先候補の消化）。#1650 で参考サイト（chakra-ui LinkBox/LinkOverlay のみ。ark-ui は該当ページ 404、Radix Primitives/Themes に対応部品なし）と突合済み。anatomy/`data-*`/ARIA 差分なし、`overlay` の `href` 予約キー除去を是正 |
| `.agents/skills/chakra-ui/references/components/typography/kbd.md` | — | Kbd | — | Kbd (`kbd`) | Kbd (`kbd`) | — | `kbd` | 実装済み | pre-styled 静的部品 実装済み（#768）。#1436 で chakra-ui / Radix Themes と突合し variant（raised/subtle/outline）3 種・size 5 段・colorPalette 6 値を新設。#2048 で shadcn/ui と突合し `group`（`KbdGroup` 相当、複数 kbd の横並び組み合わせ表示）を pre-styled-only パートとして補完。参照競合: フォント（mono 維持）・寸法（padding + font-size 5 段進行則を維持）は chakra-ui / Radix Themes 側の値を採用 |
| `.agents/skills/chakra-ui/references/components/typography/code.md` | — | Code | — | Code (`code`) | Typography (`typography#inline-code`) | — | `code` | 実装済み | pre-styled 静的部品 実装済み（#768）。#2056 で shadcn/ui と突合済み・差分なし（意図的差分: インライン code の `font-semibold` は chakra-ui の通常ウェイトを維持） |
| `.agents/skills/chakra-ui/references/components/typography/heading.md` | — | Heading | — | Heading (`heading`) | Typography (`typography#h1`) | — | `heading` | 実装済み | #771。#2056 で shadcn/ui と突合済み: `HeadingWeight`（normal/medium/semibold(既定)/bold）と `data-bordered` opt-in 状態（h2 下罫線相当）を純追加。letter-spacing・レイアウトユーティリティは既存基準（chakra-ui / Radix Themes）を維持 |
| `.agents/skills/chakra-ui/references/components/typography/text.md` | — | Text | — | Text (`text`) | Typography (`typography#p`) | — | `text` | 実装済み | #771。#2055 で shadcn/ui と突合済み: `TextVariant::Muted` を純追加（既存 2 軸は不変）、lead/large/small/muted は既存軸との合成で再現。`p` の行間・段落間余白・`leading-none` は既存 golden 維持のため合わせず |
| `.agents/skills/chakra-ui/references/components/typography/em.md` | — | Em | — | Em (`em`) | — | — | `em` | 実装済み | #771 |
| `.agents/skills/chakra-ui/references/components/typography/mark.md` | — | Mark | — | — | — | — | `mark` | 実装済み | #771 |
| `.agents/skills/chakra-ui/references/components/typography/blockquote.md` | — | Blockquote | — | Blockquote (`blockquote`) | Typography (`typography#blockquote`) | — | `blockquote` | 実装済み | #771。#2056 で shadcn/ui と突合済み・差分なし（意図的差分: 罫線幅・余白は #1431 の chakra-ui 基準を維持、italic 装飾は非採用） |
| `.agents/skills/chakra-ui/references/components/typography/list.md` | — | List | — | — | Typography (`typography#list`) | — | `list` | 実装済み | #771。#2056 で shadcn/ui と突合済み・差分なし（意図的差分: item 間隔は #1438 の chakra-ui 基準を維持、ネストリスト合成例を Demo に追加） |
| `.agents/skills/chakra-ui/references/components/typography/highlight.md` | Highlight | Highlight | — | — | — | — | `highlight` | 実装済み | #775。pre-styled 静的部品 実装済み |
| `.agents/skills/chakra-ui/references/components/typography/rich-text-editor.md` | — | RichTextEditor | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.22（#735）で非採用確定（高度入力系、canvas/ポインタ座標/contenteditable 依存）。等価概念は本書 §8 参照 |
| `.agents/skills/chakra-ui/references/components/typography/code-block.md` | — | CodeBlock | — | — | — | — | — | 保留 | #1676 で保留へ変更。chakra CodeBlock は Shiki/Highlight.js アダプタ前提のシンタックスハイライト部品で、ハイライト処理はアプリロジック寄り（`intentional-non-adoption.md` §3.25 規則 1 に触れる可能性）。docs サイト側には外部依存ゼロの `crates/docs-site/src/highlight.rs` が既にある。再評価トリガー: (a) `highlight.rs` を `pre-styled-ui` へ一般化する要否が設計検討で明示的に評価された場合、または (b) ハイライト処理を含まない構造のみ（Root/Header/Content/Code/CopyTrigger の anatomy + 既存 `code`/`clipboard` の合成）で成立する要件が特定された場合。`intentional-non-adoption.md` §7 参照 |
| `.agents/skills/chakra-ui/references/components/typography/prose.md` | — | Prose | — | — | — | — | — | 保留 | #1676 で保留へ変更。Prose は生 HTML 断片（`dangerouslySetInnerHTML`）へ型階層をカスケード適用する部品であり、REQ-1（既定エスケープ。エスケープ迂回は `raw_html()` 明示オプトインのみ）との関係整理が先行課題。役割分担（要素単位オプトインの `heading`/`text`/… vs `site.css` の `.docs-content` カスケード）は #771 の `crates/pre-styled-ui/src/text.rs` rustdoc のとおり不変。再評価トリガー: 信頼済みノード木（`raw_html()` を経由しない Markdown → ノード木変換等）に対する型階層カスケードとして REQ-1 を弱めずに設計できることが示された場合、かつ `site.css` との重複適用・詳細度衝突の扱いが設計文書化された場合 |

#### `.agents/skills/chakra-ui/references/components/utilities/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/components/utilities/visually-hidden.md` | — | VisuallyHidden | Visually Hidden (`visually-hidden`) | Visually Hidden (`visually-hidden`) | — | `visually_hidden` | `visually_hidden` | 実装済み | #776。**#1668 で参照突合済み**（Radix Primitives・Radix Themes・chakra-ui の 3 参照サイトと anatomy（1 パーツ）・data-*（非付与）・role/aria-*（非付与）・キーボード操作（なし）とも一致し是正なし。ark-ui は該当ページ 404）。asChild/as・視覚的に隠した input パートは意図的に非採用（checkbox/switch/radio_group/select の hidden input 系パーツが担う） |
| `.agents/skills/chakra-ui/references/components/utilities/skip-nav.md` | — | SkipNav | — | — | — | `skip_nav` | `skip_nav` | 実装済み | #776（#1586 でスタイルを参考サイト基準へ調整: 実トークン化・canonical フォーカスリング・z-index トークン・hover 追加。#1663 で headless-ui 側を参照突合済み、増減なし。Ark UI は 404 で該当部品なし） |
| `.agents/skills/chakra-ui/references/components/utilities/client-only.md` | ClientOnly | ClientOnly | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/environment-provider.md` | Environment | EnvironmentProvider | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/presence.md` | Presence | Presence | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/checkmark.md` | — | Checkmark | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/radiomark.md` | — | Radiomark | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/for.md` | — | For | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/portal.md` | — | Portal | Portal (`portal`) | Portal (`portal`) | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/show.md` | — | Show | — | — | — | — | — | 意図的非採用 | `docs/policy/intentional-non-adoption.md` §3.23（#735）で非採用確定（JS ランタイム固有 utilities、該当概念なし。等価概念は本書 §8 参照） |
| `.agents/skills/chakra-ui/references/components/utilities/theme.md` | — | Theme | — | Theme (`theme`) | — | — | — | 参照対象外 | `docs/policy/intentional-non-adoption.md` §3.24（#735）で非採用確定（既存 theme mod と役割重複）。等価概念は本書 §8 参照。（#937）Radix Themes 側にも同一概念が存在するが、layout プリミティブ / Theme provider は本リポジトリの参照軸に含めない「参照対象外」（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。既存の非採用決定（同 issue）を Radix 軸の文脈で再掲するものであり、新規の非採用判定ではない。 |

#### `.agents/skills/chakra-ui/references/get-started/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/get-started/README.md` | — | README | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/ai-llms.md` | — | AiLlms | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/ai-mcp-server.md` | — | AiMcpServer | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/ai-rules.md` | — | AiRules | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/ai-skills.md` | — | AiSkills | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/changelog.md` | — | Changelog | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/cli.md` | — | Cli | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/contributing.md` | — | Contributing | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/env-iframe.md` | — | EnvIframe | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/env-shadow-dom.md` | — | EnvShadowDom | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/figma.md` | — | Figma | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-next-app.md` | — | FrameworkNextApp | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-next-pages.md` | — | FrameworkNextPages | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-remix.md` | — | FrameworkRemix | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-storybook.md` | — | FrameworkStorybook | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-tanstack-router.md` | — | FrameworkTanstackRouter | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/framework-vite.md` | — | FrameworkVite | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/installation.md` | — | Installation | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/migration.md` | — | Migration | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |
| `.agents/skills/chakra-ui/references/get-started/playground.md` | — | Playground | — | — | — | — | — | 対象外 | 対象外（非コンポーネント文書） |

#### `.agents/skills/chakra-ui/references/styling/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/styling/README.md` | — | Readme | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/styling/compositions/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/styling/compositions/animation-styles.md` | — | AnimationStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/compositions/focus-ring.md` | — | FocusRing | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/compositions/layer-styles.md` | — | LayerStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/compositions/text-styles.md` | — | TextStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/styling/concepts/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/styling/concepts/cascade-layers.md` | — | CascadeLayers | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/chakra-factory.md` | — | ChakraFactory | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/color-opacity-modifier.md` | — | ColorOpacityModifier | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/conditional-styles.md` | — | ConditionalStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/css-variables.md` | — | CssVariables | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/dark-mode.md` | — | DarkMode | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/overview.md` | — | Overview | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/responsive-design.md` | — | ResponsiveDesign | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/concepts/virtual-color.md` | — | VirtualColor | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/styling/style-props/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/styling/style-props/background.md` | — | Background | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/border.md` | — | Border | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/display.md` | — | Display | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/effects.md` | — | Effects | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/filters.md` | — | Filters | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/flex-and-grid.md` | — | FlexAndGrid | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/interactivity.md` | — | Interactivity | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/layout.md` | — | Layout | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/list.md` | — | List | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/sizing.md` | — | Sizing | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/spacing.md` | — | Spacing | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/svg.md` | — | Svg | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/tables.md` | — | Tables | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/transforms.md` | — | Transforms | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/transitions.md` | — | Transitions | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/styling/style-props/typography.md` | — | Typography | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/theming/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/theming/README.md` | — | Readme | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/theming/compositions/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/theming/compositions/layer-styles.md` | — | LayerStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/compositions/text-styles.md` | — | TextStyles | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/theming/concepts/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/theming/concepts/overview.md` | — | Overview | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/concepts/recipes.md` | — | Recipes | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/concepts/semantic-tokens.md` | — | SemanticTokens | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/concepts/slot-recipes.md` | — | SlotRecipes | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/concepts/tokens.md` | — | Tokens | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/theming/customization/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/theming/customization/animations.md` | — | Animations | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/breakpoints.md` | — | Breakpoints | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/colors.md` | — | Colors | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/conditions.md` | — | Conditions | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/css-variables.md` | — | CssVariables | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/global-css.md` | — | GlobalCss | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/overview.md` | — | Overview | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/recipes.md` | — | Recipes | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/sizes.md` | — | Sizes | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/spacing.md` | — | Spacing | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/customization/utilities.md` | — | Utilities | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

#### `.agents/skills/chakra-ui/references/theming/design-tokens/`

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| `.agents/skills/chakra-ui/references/theming/design-tokens/animations.md` | — | Animations | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/aspect-ratios.md` | — | AspectRatios | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/breakpoints.md` | — | Breakpoints | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/colors.md` | — | Colors | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/cursors.md` | — | Cursors | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/radii.md` | — | Radii | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/shadows.md` | — | Shadows | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/sizes.md` | — | Sizes | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/spacing.md` | — | Spacing | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/typography.md` | — | Typography | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |
| `.agents/skills/chakra-ui/references/theming/design-tokens/z-index.md` | — | ZIndex | — | — | — | — | — | 対象外 | （#735、概念文書。fandhe は theme/recipe/StyleSheet（`crates/pre-styled-ui`）で対応） |

### Part C: fandhe 独自 mod・charts 基盤（ark-ui / chakra-ui に対応 md なし）

§4 の完全性 diff（references 側 359 件の突合）の対象外である。本 Part の
セルには `.agents/skills/…` のパスを一切書かない（書くと §4 の抽出正規表現
（`\.agents/skills/(ark-ui|chakra-ui)/references/[A-Za-z0-9/._-]+\.md`）が
実在しないパス文字列を拾ってしまい、diff が非空になって §4 が壊れる）。

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| —（対応 md なし） | — | — | — | — | — | `nav_list` | `nav_list` | 実装済み | fandhe 独自。#756 → PR #801 で Link / LinkOverlay と同時に実装した文書ナビ用リスト（Root / Heading / List / Item / Link の 5 anatomy）。#1653 で参考サイト（chakra-ui `List`。真の対応物は Themes 層 `list` #771）と突合済み、anatomy / `data-*` / ARIA の増減なし |
| —（対応 md なし） | — | — | — | — | — | — | `charts::data` | 実装済み | charts 基盤。#846。`ChartData` / `Series` モデルと集計 API（ノードを生成しない純計算） |
| —（対応 md なし） | — | — | — | — | — | — | `charts::scale` | 実装済み | charts 基盤。#846。線形スケール・1-2-5 nice tick 算出（ノードを生成しない純計算） |
| —（対応 md なし） | — | — | — | — | — | — | `charts::svg` | 実装済み | charts 基盤。#846。SVG ノード木生成ヘルパー |
| —（対応 md なし） | — | — | — | — | — | — | `charts::pie` | 実装済み | charts 基盤。#850 → PR #881。`pie_chart` / `donut_chart` が使う円弧ジオメトリ（`d` 属性文字列を返す純関数） |

※ `charts::data` / `scale` / `svg` は既に `charts/use-chart.md` 行（Part B
「charts」節）の本文中で散文的に触れられているが、mod 名としては計上されて
いなかったため本 Part で行として明示する（重複計上ではなく、mod 側キーでの
計上）。

### Part D: Radix にのみ存在する部品（ark-ui / chakra-ui に対応 md なし）

イシュー #937 で新設。§4 の完全性 diff（references 側 359 件の突合）の対象外
である。本 Part のセルには `.agents/skills/…` のパスを一切書かない（Part C
と同じ理由。書くと §4 の抽出正規表現が実在しないパス文字列を拾ってしまい、
diff が非空になって §4 が壊れる）。「実装対象」区分の根拠・対応 issue 列は
`#959 で確定、仮 ID 8-x（Step B で採番、§9.1 参照）`（Phase 8、本書 §9/§9.1
参照）を、「保留」区分は `#959 で判定継続。intentional-non-adoption.md §7 へ
転記済み（#959）`（`docs/policy/intentional-non-adoption.md` §7 参照）を指す。

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| —（対応 md なし） | — | — | Form (`form`) | — | — | `field`/`fieldset`（構造部分は充足） | — | 意図的非採用 | **2026-07-25 のユーザー判断により保留を解除し意図的非採用へ確定**。根拠: `docs/policy/intentional-non-adoption.md` §3.25 規則 1（アプリケーションロジックを内包する UI 部品は採用しない）。Radix Form の本体はブラウザ Constraint Validation API を用いたバリデーション実行・カスタム検証・エラーメッセージ対応付け・送信ハンドリングであり、UI 層の責務（anatomy・アクセシビリティ・表示状態）を超える。UI 構造に相当する部分（フィールドとラベル・説明・エラー表示の結び付け、`data-invalid` による無効状態の表現）は `crates/headless-ui/src/field.rs` / `fieldset.rs` が既に担っており、利用者はバリデーションを通常の Rust コードで書いてその結果を `field` の状態として渡す。再評価トリガーは §3.25 規則 1 を参照。`intentional-non-adoption.md` §7 へ転記済み（#959） |
| —（対応 md なし） | — | — | Menubar (`menubar`) | — | Menubar (`menubar`) | `menubar` | `menubar` | 実装済み | 複数 Menu を水平（または垂直）に並べる専用 anatomy（Root/Menu/Trigger/Positioner/Content/Arrow/ArrowTip/Item/ItemText/ItemIndicator/ItemGroup/ItemGroupLabel/Separator/SubTrigger/SubContent/CheckboxItem/RadioItemGroup/RadioItem、18 パーツ）と、roving tabindex + 開いている Menu を跨いだ左右移動の状態機械 `Menubar` を実装。`menu` の anatomy はそのまま再利用せず、状態機械・値語彙（`OpenState`/`aria`/`data_attrs`/`checked_data_state`）のみを再利用する。#959 で確定、仮 ID 8-2、実装は #992。イシュー #1652 で Radix Primitives Menubar と参照突合し 11 → 18 パーツへ拡充。#2034 で shadcn/ui と突合し `item-text`/`item-indicator`/`checkbox-item`/`radio-item-group`/`radio-item` の CSS 未着装を是正（判定は §12.4） |
| —（対応 md なし） | — | — | Navigation Menu (`navigation-menu`) | — | Navigation Menu (`navigation-menu`) | `navigation_menu` | `navigation_menu` | 実装済み | **2026-07-25 のユーザー判断により `docs/policy/intentional-non-adoption.md` §3.25 規則 2 を適用**: viewport 測定・`data-motion` は装飾・アニメーション関心のため headless-ui へ持ち込まず、必要なら pre-styled-ui 側の責務として設計する（本イシュー #993 では pre-styled-ui 側にも未実装だったが、shadcn/ui 突合〔イシュー #2035〕で `item-indicator`〔開閉シェブロン〕への SLOTS/CSS 付与を完了した）。**イシュー #2187 のユーザー判断で規則 2 の適用範囲を再確認**: ルートレベルの `NavigationMenuIndicator`（viewport スライドポインタ）は恒久除外ではなく、構造 + `data-state` を headless-ui、着装を pre-styled-ui、実座標の計測を wasm-full へ配置する 3 層分離で解消した（Viewport/ViewportPositioner/Arrow/Sub は引き続き非採用）。headless-ui は Root/List/Item/Trigger/ItemIndicator/Content/Link/Indicator の anatomy とアクティブリンクの `aria-current` までを実装した（[`crate::state::SingleSelect`] を埋め込んだ「高々 1 個の Trigger だけが開く」状態機械 `NavigationMenu`）。イシュー #1654 で `NavigationMenuProps::orientation`（`data-orientation`）・`data-value`（item/content）・`item_indicator` パートを、イシュー #2187 でルートレベル `indicator` パートを追加した（viewport 寸法測定・`data-motion` は引き続き非採用）。`role` は一切付与しない（`root` は素の `nav` の暗黙 role に依拠）。`nav_list`（イシュー #756）は role を持たない文書ナビ専用部品であり、Navigation Menu のディスクロージャ（Trigger/Content の開閉）・アクティブリンク追跡・`data-motion` とは意味論・機能ともに別物（`crates/headless-ui/src/nav_list.rs` module doc 参照）。#959 で確定、仮 ID 8-3、実装は #993 |
| —（対応 md なし） | — | — | Toolbar (`toolbar`) | — | — | `toolbar` | `toolbar` | 実装済み | ボタン・セパレータ・ToggleGroup を横方向グループ化する専用 anatomy（Root/Button/Link/Separator/ToggleGroup/ToggleItem）と roving tabindex 状態機械 `Toolbar` を実装。#959 で確定、仮 ID 8-1、実装は #991。#1657 で参照突合済み（`button`/`link`/`separator`/`toggle-group`/`toggle-item` へ `data-orientation` を追加、呼び出し側予約キーなりすまし除去を `drop_reserved` へ統一。矢印キー実 DOM 配線は wasm-full 未実装のまま） |
| —（対応 md なし） | — | — | Direction Provider (`direction-provider`) | — | Direction (`direction`) | — | — | 保留 | RTL/LTR を動的注入する provider 機構は `docs/policy/intentional-non-adoption.md` §3.23 の JS ランタイム固有 utilities に類するが、同節に個別記録がない。再評価トリガー: provider 機構全般の非採用可否が §3.23/§3.24 へ確定記録された場合、または `dir` 属性の明示的引数渡しで代替可能と判断された場合。#959 で判定継続。`intentional-non-adoption.md` §7 へ転記済み（#959） |
| —（対応 md なし） | — | — | Accessible Icon (`accessible-icon`) | Accessible Icon (`accessible-icon`) | — | `role`/`aria_label`（`crates/headless-ui/src/aria.rs`、いずれも `pub`）+ `visually_hidden`（代替経路、検証済み） | `icon`（`IconProps::label`、代替済み、検証済み）/ `visually_hidden`（代替経路、検証済み） | 保留 | **イシュー #1066 で検証完了（2026-07-26）**。層別の結論: (1) Themes/pre-styled 層は `icon` 単体で完全代替する。`crates/pre-styled-ui/src/icon.rs` の `icon()` は `IconProps.label` の `Some`/`None` で `role="img"`+`aria-label` と `aria-hidden="true"` を分岐済みで、`label_some_switches_to_role_img_and_aria_label`/`default_props_render_md_size_decorative`（`crates/pre-styled-ui/src/icon.rs` 内テスト）で固定されている。利用者向け原稿 `site/themes/icon.md` にも既に明記済み。(2) Primitives/headless 層は `icon` パート自体を持たないが、`crates/headless-ui/src/aria.rs` の `pub fn role`/`pub fn aria_label`（`icon.rs` 自身が同じヘルパを利用）を SVG へ組み合わせる、または `crates/headless-ui/src/visually_hidden.rs`（`root` は `aria-hidden` を一切出力しない不変条件、`root_does_not_emit_aria_hidden_by_default` で固定）でテキストノードを併記すれば代替でき、専用部品の新設は不要。(3) 機構差: Radix はビジュアリーヒドゥンな**テキストコンテンツ**でアクセシブルネームを与えるが、fandhe の `icon` は `aria-label` で与える。アクセシブルネーム計算上は等価だが同一手段ではなく、実テキストノードが必要な場合は `visually_hidden::root` が該当する。結論: 代替可能・実装不要。再評価トリガー: 充足済み（検証完了 2026-07-26、イシュー #1066）。意図的非採用への区分移行はユーザー判断待ち（区分列は本 PR では変更しない） |
| —（対応 md なし） | — | — | Slot (`slot`) | Slot (`slot`) | — | — | — | 保留 | asChild/Slot 相当の要素種別差し替え・子要素への props マージという仕組み自体が現時点の `fandhe-frontend-headless-ui` には存在しない（`docs/design/radix-primitives-inventory.md` §7.2）。再導入の提案はここでは書かない（`.claude/rules/coding-rust.md`）。再評価トリガー: 要素差し替え機構の要否が別途の設計検討で明示的に再評価された場合。#959 で判定継続。`intentional-non-adoption.md` §7 へ転記済み（#959） |
| —（対応 md なし） | — | — | Accessibility (`accessibility`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、overview） |
| —（対応 md なし） | — | — | Getting Started (`getting-started`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、overview） |
| —（対応 md なし） | — | — | Introduction (`introduction`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、overview） |
| —（対応 md なし） | — | — | Releases (`releases`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、overview） |
| —（対応 md なし） | — | — | Animation (`animation`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、guides） |
| —（対応 md なし） | — | — | Composition (`composition`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、guides。合成パターン（asChild/Slot）の事実記録は本書 §5 Part D の Slot 行・`docs/design/radix-primitives-inventory.md` §7 参照） |
| —（対応 md なし） | — | — | Server-Side Rendering (`server-side-rendering`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、guides） |
| —（対応 md なし） | — | — | Styling (`styling`) | — | — | — | — | 対象外 | 対象外（非コンポーネント文書、guides） |
| —（対応 md なし） | — | — | — | Callout (`callout`) | — | fandhe pre-styled-ui = `callout` | — | 実装済み | 既存 `alert` の anatomy を参考に root/icon/text の 3 パーツで新設（イシュー #994）。`alert` と異なり `role="alert"` を付与しない静的部品。仮 ID 8-4 |
| [checkbox-group](../../site/themes/checkbox-group.md) | — | — | — | Checkbox Group (`checkbox-group`) | — | — | — | 実装済み | イシュー #997 で実装済み。headless-ui（`checkbox_group` mod、Root/Label/Item/ItemControl/ItemIndicator/ItemText の 6 パーツ + `state::MultiSelect` を埋め込んだ複数選択状態機械）と pre-styled-ui（`checkbox_group` mod、`size`/`color-palette` variant）の両層で新設。単一選択版 `radio_group` と対称の構造。ネイティブ `<input type="checkbox">` は自前パーツを持たず既存 `checkbox::hidden_input` の入れ子再利用で賄う（`checkbox`/`checkbox_card` の重複実装を回避）。#959 で確定、仮 ID 8-7。イシュー #1603 で ark-ui `Checkbox.Group`/Radix Themes `CheckboxGroup` と突合し、`CheckboxGroupProps`（disabled/readonly/invalid）導入による `data-invalid`/`data-readonly` 出力・`role="group"` からの `aria-orientation` 除去（WAI-ARIA 1.2 で非対象）を是正した |
| —（対応 md なし） | — | — | — | Inset (`inset`) | — | — | — | 保留 | layout 系ユーティリティに近いが、#716/#724 の layout プリミティブ 5 件（Box/Flex/Grid/Container/Section）には含まれない（`docs/design/radix-themes-survey.md` §3.1 注記・§6 が明記）。参照対象外リストに含めない一次記録に従い「保留」とする。再評価トリガー: layout 系ユーティリティ全般の参照方針が別途確定した場合。#959 で判定継続。`intentional-non-adoption.md` §7 へ転記済み（#959） |
| [quote](../../site/themes/quote.md) | — | — | — | Quote (`quote`) | — | — | — | 実装済み | イシュー #995 で実装済み。既存 `blockquote` と役割が近い静的テキスト部品として新設（#959 で確定、仮 ID 8-5） |
| —（対応 md なし） | — | — | — | Radio (`radio`) | — | — | — | 保留 | 既存 `radio_group` はグループ前提の anatomy。グループ化しない単独 Radio ボタンの anatomy 差分は未検証。再評価トリガー: 単独 Radio の要否・anatomy 差分の検証完了時。#959 で判定継続。`intentional-non-adoption.md` §7 へ転記済み（#959） |
| —（対応 md なし） | — | — | — | Reset (`reset`) | — | — | — | 保留 | ブラウザ既定スタイルのリセット専用コンポーネント。**イシュー #1066 で検証完了（2026-07-26）**。実測結果: `crates/pre-styled-ui/src/theme.rs::Theme::to_css` の出力は `:root { … }`/`:root[data-theme="light"]`/`@media (prefers-color-scheme: dark)`/`:root[data-theme="dark"]` の 4 ブロックのみで要素セレクタへのリセット宣言を一切出力しない。`crates/pre-styled-ui/src/stylesheet.rs` の `StyleSheet` は検証済み CSS のみを保持する配布ヘルパ（`push_css`/`push_recipe`/`push_theme`）でありリセット内容自体は持たない。`crates/pre-styled-ui/src` 全体で全称セレクタ（`"*"`）の使用は 0 件、`box-sizing`/`margin: 0` は各 recipe の `base` として `[data-scope="…"][data-part="…"]` にスコープされて分散している。グローバルリセットの実在箇所は `crates/docs-site/src/site_theme.rs:202-213`（docs サイト骨格側）であり UI コンポーネント層ではない。結論: 既存 `stylesheet`/`theme` mod との**重複はない**。ただし重複がないことは採用理由にならず、Radix `Reset` は `<Reset>{child}</Reset>` 形式の asChild（Slot 依存）型ラッパーであり、実装可否は Slot 行（本書 §5 Part D / §9 の Slot 行）の保留に従属するため**保留を維持**する。再評価トリガー: 充足済み（検証完了 2026-07-26、イシュー #1066）。結論: 保留維持・実装 issue 起票なし。Slot 行の再評価時に同時再判定する |
| [strong](../../site/themes/strong.md) | — | — | — | Strong (`strong`) | — | — | — | 実装済み | イシュー #995 で実装済み。既存 `em`（強調）と役割が対称な静的テキスト部品として新設（#959 で確定、仮 ID 8-5） |
| —（対応 md なし） | — | — | — | Tab Nav (`tab-nav`) | — | — | `tab_nav` | 実装済み | `tabs` の見た目を持つナビゲーションリンク集合として新規 anatomy（Root/Link）を pre-styled-ui 単独で定義（headless-ui は変更なし、`checkbox_card`/`radio_card` と同型の判断）。`role="tablist"`/`role="tab"` を一切出力せず `aria-current="page"` で現在地を示す。#959 で確定、仮 ID 8-6、実装は #996 |
| —（対応 md なし） | — | — | — | Section (`section`) | — | — | — | 参照対象外 | layout プリミティブ（根拠: #716/#724/#735、`docs/policy/intentional-non-adoption.md` §3.24、`docs/design/radix-themes-survey.md` §6）。Box/Flex/Grid/Container と同方針。既存の非採用決定を Radix 軸の文脈で再掲するものであり新規判定ではない |

### Part E: 参照一覧 pin 以降に参考サイト側で追加された部品（イシュー #1676、対応 md なし）

イシュー #1676（親 #1669、Phase 13）で新設。§4 の完全性 diff（references 側
359 件の突合、pin `ab53c6b` 時点の一覧が正）の対象外である。本 Part の
セルには `.agents/skills/…` のパスを一切書かない（Part C・Part D と同じ
理由。書くと §4 の抽出正規表現が実在しないパス文字列を拾ってしまい、diff が
非空になって §4 が壊れる）。

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| —（対応 md なし） | Toc | — | — | — | — | — | — | 保留 | Ark UI が pin（`ab53c6b`）以降に追加した部品（Root/Content/Nav/Title/List/Item/Link/Indicator。スクロール位置に応じて可視見出しを追跡・強調）。docs サイト側には `crates/docs-site/src/layout.rs::toc_inline()`（素の `<details>` 目次）と `src/script.rs` の IntersectionObserver スクロールスパイが既に存在する。スクロール追跡は実行時関心（`intentional-non-adoption.md` §3.25 規則 2 の系）であり headless 層には置かない。再評価トリガー: (a) docs サイト外の利用要望が出た場合、または (b) 静的 anatomy（Root/Nav/List/Item/Link/Indicator + `aria-current`/`data-active`）のみで成立する設計が示され、追跡配線を `wasm-full` 側へ隔離できると確認された場合。参照一覧の再 pin は §7 の改訂 issue で行う |

### Part F: shadcn/ui にのみ存在する部品（ark-ui / chakra-ui / Radix に対応 md なし）

イシュー #2004（親 #2002、トラッキング #2001）で新設。§4 の完全性 diff（references
側 359 件の突合）・§4.3/§4.4（Radix 完全性）の対象外である。本 Part のセルには
`.agents/skills/…` のパスを一切書かない（Part C・D・E と同じ理由。書くと §4 の
抽出正規表現が実在しないパス文字列を拾ってしまい、diff が非空になって §4 が
壊れる）。区分「実装対象」の判定根拠は #2006（会話系 4 部品・questionnaire・
message-scroller・data-table）または各対応 issue（button-group 等）に確定
済みであり、本 Part は骨組み（区分・対応 issue）のみを記載する（判定根拠の
詳細記述は #2006 のスコープ、本書 §7 参照）。

| 参照ファイル | ark-ui 名 | chakra-ui 名 | Radix Primitives 名 | Radix Themes 名 | shadcn/ui 名 | fandhe headless-ui | fandhe pre-styled-ui | 区分 | 根拠・対応 issue |
|---|---|---|---|---|---|---|---|---|---|
| —（対応 md なし） | — | — | — | — | Button Group (`button-group`) | `button_group` | `button_group` | 実装済み | headless+styled 実装済み（#2059 anatomy / #2060 recipe・Themes ページ）。root/separator/text の 3 slot + `data-orientation`、軸なし |
| —（対応 md なし） | — | — | — | — | Input Group (`input-group`) | `input_group` | `input_group` | 実装済み | headless+styled 実装済み（#2062 anatomy / #2063 recipe・Themes ページ）。root/addon/text/button の 4 slot + `data-align` 4 値、軸なし |
| —（対応 md なし） | — | — | — | — | Item (`item`) | `item` | `item` | 実装済み | headless+styled 実装済み（#2065 anatomy / #2066 recipe・Themes ページ）。root/media/content/title/description/actions/header/footer/group/separator の 10 slot、`data-variant`/`data-size` を AttrEq 参照 |
| —（対応 md なし） | — | — | — | — | Command (`command`) | `command` | `command` | 実装済み | headless+styled 実装済み（#2068 anatomy / #2070 recipe・Themes ページ）。root/input/list/empty/group/group-heading/item/shortcut/separator/dialog の 10 slot、`data-selected`/`data-empty`/`hidden` を参照。wasm-full の入力絞り込み・矢印キー選択・Enter 実行・dialog 開閉配線 #2069（PR #2237）も実装済み |
| —（対応 md なし） | — | — | — | — | Sidebar (`sidebar`) | `sidebar` | `sidebar` | 実装済み | headless+styled 実装済み（#2072 anatomy / #2073 recipe / #2074 wasm-full 配線 / #2075 Themes ページ）。22 slot、`data-state`/`data-collapsible`/`data-variant`/`data-side`/`data-mobile` を属性セレクタ参照 |
| —（対応 md なし） | — | — | — | — | Message (`message`) | `message` | `message` | 実装済み | headless+styled 実装済み（#2105 anatomy / #2106 recipe・Themes ページ）。root/avatar/header/content/footer/group の 6 slot、`data-role`/`data-align`/`data-loading`/`data-error` を AttrEq/Attr 参照 |
| —（対応 md なし） | — | — | — | — | Bubble (`bubble`) | `bubble` | `bubble` | 実装済み | headless+styled 実装済み（#2108 anatomy / #2109 recipe・Themes ページ）。root/content/reactions/reaction/collapse-trigger/collapse-content の 6 slot、`data-variant`/`data-align`/`data-group-position`/`data-selected`/`data-state` を AttrEq/Attr/AttrEqAll 参照 |
| —（対応 md なし） | — | — | — | — | Attachment (`attachment`) | `attachment` | `attachment` | 実装済み | headless+styled 実装済み（#2111 anatomy / #2112 recipe・Themes ページ）。root/media/content/name/meta/progress/actions/action の 8 slot、`data-variant`/`data-state`/`data-disabled` を AttrEq/Attr 参照 |
| —（対応 md なし） | — | — | — | — | Marker (`marker`) | `marker` | `marker` | 実装済み | headless+styled 実装済み（#2114 anatomy / #2115 recipe・Themes ページ）。root/icon/content の 3 slot、`data-variant`/`data-tone` を AttrEq 参照 |
| —（対応 md なし） | — | — | — | — | Questionnaire (`questionnaire`) | `questionnaire` | `questionnaire` | 実装済み | headless+styled 実装済み（#2117 anatomy / #2118 wasm-full 配線 / #2119 recipe・Themes ページ）。root/progress/question/prompt/description/options/freeform/actions/back/next/skip の 11 slot、`data-state`/`data-answered`/`data-skipped`/`data-invalid`/`data-disabled`/`data-complete` を AttrEq/Attr 参照。回答の保持・検証・分岐はアプリ責務（§3.25 規則 1） |
| —（対応 md なし） | — | — | — | — | Message Scroller (`message-scroller`) | `message_scroller` | `message_scroller` | 実装済み | headless+styled 実装済み（#2121 anatomy / #2123 recipe・Themes ページ）。root/viewport/content/anchor/jump-to-latest/load-more の 6 slot、`data-stuck`/`data-has-new`/`data-visible`/`data-loading`/`data-disabled`/`hidden` を AttrEq/Attr 参照。計測配線は #2122 |
| —（対応 md なし） | — | — | — | — | Data Table (`data-table`) | `data_table` | `data_table` | 実装済み | headless+styled 実装済み（#2125 anatomy / #2127 recipe・Themes ページ）。root/toolbar/column-header/sort-trigger/select-all/select-row/footer/selection-count の 8 slot、`data-loading`/`data-empty`/`data-sort`/`data-state`/`data-hidden` を Attr/AttrEq 参照。並べ替え・絞り込み・ページ取得のロジックは §3.25 規則 1 により非採用。wasm-full の DOM 配線は #2126 |
| —（対応 md なし） | — | — | — | — | Sonner (`sonner`) | — | `toast`（スタック表示・Toaster 相当） | 実装済み | shadcn/ui v4 は旧来の `toast`（トースト単発表示）と新しい `sonner`（スタック表示ライブラリ）の両ページを別コンポーネントとして掲載する。fandhe の既存 `toast`（ark-ui `overlays/toast.md` 行。同行の shadcn 列は Toast の slug を記入済み）がスタック表示までを含めて対応する。#2040（PR #2176）で突合済み: 純追加できるバリアント・状態なし（判定は §12.3） |
| —（対応 md なし） | — | — | — | — | Radial Chart (`charts/radial`) | — | `radial_chart` | 実装済み | styled 層のみ（headless anatomy なし、pie/donut と同判断）。#2078（#2079 SVG ジオメトリ・recipe / #2080 Themes ページ）。shadcn/ui Charts Library の simple/label/grid/text/shape/stacked 相当 |

`aspect-ratio`（Part B `layout/aspect-ratio.md` 行、意図的非採用）・`direction`
（Part D Direction Provider 行、保留）・`form`（v4 に独立コンポーネントとして
存在しない。`docs/design/shadcn-inventory.md` §2/§5 参照）・`typeset`（v4 に
存在しない。同書参照）は既存行への値追記または非該当のため、本 Part には
新規行を作らない。`chart`（Part B `charts/use-chart.md` 行）は v4 の
`chart.mdx` が単一ページに統合する area/bar/line/pie/radar の各チャート
種別デモを包含する（個別ページ・個別アンカーを持たない構成、
`shadcn-inventory.md` §2 参照）。このうち Radar 種別は Part B
`charts/radar-chart.md` 行（`charts::radar_chart`、実装済み）として既に
独立行を持つ。Radial Chart は Radar とは別種のチャートであるため個別判定を
維持しつつ、ユーザー判断（2026-09-07、#2153 の shadcn 3 者主基準化）と
#2078 配下の実装（#2079 / #2080）を受けて本 Part へ行を追加した。

## 6. `site/nav.toml` 掲載要否の判断

**掲載しない**（安全側の判断）。

- `site/nav.toml` の現行掲載対象は利用者向け文書（`docs/guides/` /
  `docs/api/` / `examples/*/README.md` / `site/`）のみであり、
  `docs/design/` 配下の設計文書は既存 23 件すべて非掲載。本書は開発内部の
  実装トラッキング文書（issue 番号・実装状況を含む）であり、既存方針に
  整合する
- 非掲載のため docs-site の linkcheck（`crates/docs-site/src/linkcheck.rs`
  内蔵、`build_site()` から呼ばれる）の対象にならない

## 7. スコープ外事項（放置しない）

- **機械確認の CI 常時実行化**: 本書 §4 の diff コマンド・§4.2 の mod 側
  計上漏れ確認コマンド（イシュー #934 で追加）・§4.3〜§4.5 の Radix 完全性
  diff・表記規約自己検査（イシュー #937 で追加）をいずれも CI ジョブ /
  テストとして自動実行する仕組みは本イシューのスコープ外。`crates/xtask`
  への `check-coverage-map` サブコマンド追加等でこれらを機械検知したい
  場合は別 issue の起票を提案する（`.claude/rules/out-of-scope-tracking.md`
  に従い、ユーザー承認の上で #726 配下へ）
- **`mod qr_encode` / `mod class_attr` の可視性見直し**: 両 mod は
  `mod`（非 `pub`）宣言のため §3 の突合コマンドの対象外だが、`crates/**`
  の変更を伴うため本書のみを対象とする本イシュー（doc-only）のスコープ外
- **保留・意図的非採用の評価軸・再評価トリガーの詳細記録**: イシュー #735 で
  `docs/policy/intentional-non-adoption.md` §3.22〜§3.24（新規非採用確定）・
  §7（保留項目の記録）に確定記録済み（完了）。イシュー #937 で新規判定した
  Radix 由来の保留 7 件（Form / Direction Provider / Accessible Icon / Slot /
  Inset / Radio / Reset）は #959 の Step A で同節へ転記済み（完了）
- **Radix 側の更新追随**: `radix-primitives-inventory.md` / 本書の pin
  （`radix-ui/website` commit `bb42408`）以降の Radix 側の新規コンポーネント
  追加・anatomy 変更の追随は、本書の改訂 issue を起票して行う。CI による
  自動検知は行わない（既存 §4 と同方針）
- **Phase 8（#932/#959）の子 issue 起票・番号採番**: 本書 §9/§9.1 は
  実行可能な完全な roster（タイトル・依存順・対象クレート・非目標）を
  提供するのみであり、実際の `gh issue create`・sub_issues 紐付け・本書
  §5 Part D/§9.1 への実採番値の反映は #959 の Step B（Step A の PR マージ後）
  のスコープ
- **Phase 8（#932/#959）の子 issue 分割**: 本書 §9 は引き渡し表を提供する
  のみであり、実際の子 issue 起票・実装は #959 のスコープ
- **参照一覧（`.agents/skills/ark-ui`）の再取得・再 pin による `toc` md の
  取り込み**: イシュー #1676 で判明した Ark UI の pin 以降の追加部品
  （本書 §5 Part E）は改訂 issue で行う（§4 の完全性 diff の正は引き続き
  `ab53c6b`）
- **Accessible Icon / Slot / Reset の保留 → 意図的非採用への区分移行**:
  引き続きユーザー判断事項（イシュー #1676 では変更しない）
- **shadcn/ui 側の更新追随**: `shadcn-inventory.md` / 本書の pin
  （`shadcn-ui/ui` commit `5c7072d`）以降の shadcn/ui 側の新規コンポーネント
  追加・構成変更の追随は、本書の改訂 issue を起票して行う。CI による自動
  検知は行わない（Radix 側と同じ既存 §4 系の方針、イシュー #2004）
- **§12.1 の 7 行（会話系部品 message/bubble/attachment/marker・
  questionnaire・message-scroller・data-table）の判定根拠詳細記述**: 完了
  （イシュー #2006）。§12.1 表直後の解説段落へ判定根拠を転記・拡充し、
  `docs/policy/intentional-non-adoption.md` §3.25 へ規則 1・規則 2 それぞれの
  適用例として追記済み
- **blocks の取り込み**: shadcn/ui の Blocks（dashboard/sidebar/login/signup
  等の複合ページテンプレート）は `component-coverage-map.md` の行モデル
  （部品 1 件 = mod 1 件）の対象外であり、置き場所の判断は #2007 のスコープ
  （イシュー #2004）
- **§12.4/§12.5 の転記**: 完了（イシュー #2097）。保留の `intentional-non-
  adoption.md` §7 への転記・§8 再評価トリガー集計・#2077 タイトル訂正・
  ルート本文最終化は #2158、`shadcn-inventory.md` §4「区分ヒント」列の更新
  は本イシューの範囲外、rustdoc の「補完参照」表記更新は #2161 のスコープ

## 8. JS ランタイム固有 utilities の Rust 等価概念対応表（イシュー #855）

§3.23 の 24 行（JS ランタイム固有 utilities）+ RichTextEditor（§3.22）+
chakra `Theme`（§3.24）について、利用者が「chakra-ui / ark-ui の X は
fandhe では何か」を引くための対応表。非採用判断そのものの一次記録は
引き続き `docs/policy/intentional-non-adoption.md` §3.22〜§3.24 であり、
本節はそこから導かれる等価概念・代替実装のみを利用者向けに集約する。

| JS 側コンポーネント | 対応する参照ファイル（本書 §5） | fandhe / Rust での等価概念・代替 | 参照先 | 備考（設計上の理由） |
|---|---|---|---|---|
| Portal | chakra `components/utilities/portal.md` | ノード木上の明示的配置（overlay 基盤が担当） | `crates/wasm-full/src/overlay.rs` | オーバーレイのスタック管理・配置はノード木 API 上で明示的に組み立てる。第 2 の描画経路（ランタイム的な要素の移設）は導入しない |
| Show | chakra `components/utilities/show.md` | `Option` + Rust の `if` によるノード木条件構築 | `docs/api/component-api.md` | 条件付きレンダリングは通常の Rust 制御構文でノード木を組み立てる。専用コンポーネント API は設けない |
| For | chakra `components/utilities/for.md` | Rust イテレータ + `TemplateList` | `crates/wasm-client/src/template_keyed.rs` | リストレンダリングは `OwnedRuntime` の `Region::List`（`TemplateList`）で差分更新する。JS 側の宣言的ヘルパーに相当する専用 API は設けない |
| Presence | ark `utilities/presence.md`, chakra `components/utilities/presence.md` | `data-state` 属性 + CSS transition（View Transitions 連携） | `docs/guides/view-transitions.md` | マウント/アンマウントのアニメーションは `data-state` 属性と CSS/View Transitions で表現し、ランタイム機構は持ち込まない |
| ClientOnly | ark `utilities/client-only.md`, chakra `components/utilities/client-only.md` | 等価概念なし | `docs/policy/intentional-non-adoption.md` §3.23 | SSR/CSR 単一描画モデル（ノード木を唯一の描画経路とする設計）のため、実行環境で分岐するランタイム機構自体が存在しない |
| Environment(Provider) | ark `utilities/environment.md`, chakra `components/utilities/environment-provider.md` | 等価概念なし | `docs/policy/intentional-non-adoption.md` §3.23 | 同上（実行環境分岐の機構がない） |
| Frame | ark `utilities/frame.md` | 等価概念なし | `docs/policy/intentional-non-adoption.md` §3.23 | iframe 内レンダリングの専用機構は持たない |
| Swap | ark `utilities/swap.md` | 等価概念なし | `docs/policy/intentional-non-adoption.md` §3.23 | 要素差し替えのランタイム機構は持たない |
| AsyncListCollection | ark `collections/async-list.md` | 等価概念なし | `docs/policy/intentional-non-adoption.md` §3.23 | 非同期コレクション処理は UI コンポーネント層の責務外。専用ランタイムは持たない |
| FocusTrap | ark `utilities/focus-trap.md` | 実装済み | `crates/wasm-full/src/focus_trap.rs` | フォーカストラップは既存実装で代替済み。汎用 utilities API としての新設は不要 |
| OverlayManager | chakra `components/overlays/overlay-manager.md` | 実装済み | `crates/wasm-full/src/overlay.rs` | オーバーレイのスタック管理は既存実装で代替済み |
| FormatByte / FormatNumber / FormatRelativeTime / FormatTime | ark `utilities/format-*.md`, chakra `components/i18n/format-byte.md` / `format-number.md` | 利用者側の通常の Rust 関数で整形 | `docs/policy/intentional-non-adoption.md` §3.23 | 数値・日時整形は UI コンポーネント層の責務外。国際化ライブラリは持ち込まない |
| Locale(Provider) | ark `utilities/locale.md`, chakra `components/i18n/locale-provider.md` | `Locale` 値型（`headless-ui::format::Locale`）を引数渡し | `crates/headless-ui/src/format.rs` | イシュー #854。en/ja の 2 種を各 `Format*Options::locale` フィールド経由で明示的に渡す値型として実装。`LocaleProvider` の Context/Provider 機構・グローバル既定ロケールは非採用のまま（`docs/policy/intentional-non-adoption.md` §3.23） |
| Checkmark | chakra `components/utilities/checkmark.md` | `checkbox` の状態機械に吸収済み | `crates/headless-ui/src/checkbox.rs` | チェック表示は `checkbox` mod の一部として実装済み。装飾専用の独立 API は設けない |
| Radiomark | chakra `components/utilities/radiomark.md` | `radio_group` の状態機械に吸収済み | `crates/headless-ui/src/radio_group.rs` | ラジオ表示は `radio_group` mod の一部として実装済み |
| Theme（chakra） | chakra `components/utilities/theme.md` | `crates/pre-styled-ui` の `theme` / `recipe` / `stylesheet` mod | `crates/pre-styled-ui/src/theme.rs` / `recipe.rs` / `stylesheet.rs` | テーマ管理は既存 3 mod を唯一の入口として維持する（§3.24） |
| RichTextEditor | chakra `components/typography/rich-text-editor.md` | 非採用維持（等価概念なし） | `docs/policy/intentional-non-adoption.md` §3.22 | REQ-1（既定エスケープ）と本質衝突（`contenteditable` 由来 HTML がエスケープ経路外から持ち込まれる）。EditContext API 等の構造化編集 API 成熟時に再評価（§3.22 の再評価トリガー 2） |

上記表は §3.23 の 24 行（L124, L245, L247〜L253, L255〜L257, L456〜L458,
L493, L521〜L528）+ RichTextEditor（L511, §3.22）+ chakra `Theme`（L529,
§3.24）をすべてカバーする。行番号は本書の現行版時点のものであり、将来の
行挿入でずれうる（一次キーは参照ファイルパス）。

## 9. Phase 8（Radix 差分の部品実装）への引き渡し（イシュー #937 → #959）

本節は #959（Phase 8 子 issue 分割、親 #932、トラッキング #924）の唯一の
入力である。§5 Part D のうち区分「実装対象」「保留」の行のみを列挙する
（「対象外」「実装済み」「参照対象外」は Phase 8 の対象外のため載せない）。
保留行には再評価トリガーを必ず記す（§2 の保留定義の改訂に対応）。

| Radix 名 (slug) | 層 | §5 の該当行 | 区分 | 判定根拠 / 保留の再評価トリガー | Phase 8 issue |
|---|---|---|---|---|---|
| Menubar (`menubar`) | Primitives → headless-ui | Part D | 実装済み | 複数 Menu の水平配置・roving tabindex・開いている Menu を跨いだ左右移動の専用 anatomy を実装（18 パーツ、#1652 で参照突合済み）。`menu` の状態機械・値語彙のみ再利用 | #992 |
| Navigation Menu (`navigation-menu`) | Primitives → headless-ui | Part D | 実装済み | `nav_list` は role なし・ディスクロージャ非対応（対称項目参照）。**2026-07-25 のユーザー判断により `intentional-non-adoption.md` §3.25 規則 2 を適用**: viewport 測定・`data-motion` は装飾関心のため headless-ui へ置かず、実装しない（pre-styled-ui 側は本イシュー #993 では未実装だったが、shadcn/ui 突合〔イシュー #2035〕で `item-indicator` への CSS 付与を完了した）。**イシュー #2187**: ルートレベルの `NavigationMenuIndicator` は構造 + `data-state` を headless-ui、着装を pre-styled-ui、実座標の計測を wasm-full へ配置する 3 層分離で解消（恒久除外ではなく層の割り当てを変えた実例）。headless-ui は Root/List/Item/Trigger/ItemIndicator/Content/Link/Indicator の anatomy とアクティブリンクの `aria-current` までを実装した（`orientation`/`data-value`/`item_indicator` はイシュー #1654、ルートレベル `indicator` はイシュー #2187 で追加） | #993 |
| Toolbar (`toolbar`) | Primitives → headless-ui | Part D | 実装済み | ボタン・セパレータ・ToggleGroup の横方向グループ化 anatomy を実装 | #991（#1657 で参照突合済み） |
| Callout (`callout`) | Themes → pre-styled-ui | Part D | 実装済み | root/icon/text の 3 パーツで新設。`alert` と異なり `role="alert"` を付与しない静的部品 | #994 |
| Checkbox Group (`checkbox-group`) | Themes → pre-styled-ui | Part D | 実装済み | headless-ui（複数選択状態機械 `state::MultiSelect` を埋め込んだ `checkbox_group::CheckboxGroup`）+ pre-styled-ui（`size`/`color-palette` variant）の両層で実装。ネイティブ input は既存 `checkbox::hidden_input` を再利用（重複実装なし）。#1603 で `CheckboxGroupProps` 導入・`aria-orientation` 除去を追加 | #997, #1603 |
| Quote (`quote`) | Themes → pre-styled-ui | Part D | 実装済み | 既存 `blockquote` と役割が近い静的部品として実装（インライン `<q>`、`blockquote` はブロック引用） | #995 |
| Strong (`strong`) | Themes → pre-styled-ui | Part D | 実装済み | 既存 `em`（強調）と役割対称の静的部品として実装（`font-weight: bold` で `em` と区別） | #995 |
| Tab Nav (`tab-nav`) | Themes → pre-styled-ui | Part D | 実装済み | `tabs` の見た目を持つナビゲーションリンク集合として pre-styled-ui 単独で新規 anatomy（Root/Link）を実装。`role` は一切出力しない | #996 |
| Form (`form`) | Primitives → headless-ui | Part D | 意図的非採用 | 2026-07-25 のユーザー判断で保留解除・非採用確定。バリデーション・送信はアプリケーションロジックであり UI 層の責務外（`intentional-non-adoption.md` §3.25 規則 1）。構造部分は `field`/`fieldset` が充足 | —（実装しない） |
| Direction Provider (`direction-provider`) | Primitives（utility） | Part D | 保留 | JS ランタイム固有 utilities に類するが個別記録なし。再評価トリガー: provider 機構全般の非採用可否が §3.23/§3.24 へ確定記録された場合、または `dir` 属性引数渡しで代替可能と判断された場合 | —（#959 で判定継続） |
| Accessible Icon (`accessible-icon`) | Primitives（utility）+ Themes（utility） | Part D | 保留 | イシュー #1066 で検証完了（2026-07-26）。Themes 層は `icon`（`IconProps::label`）単体で完全代替、Primitives 層は `role`/`aria_label`（`crates/headless-ui/src/aria.rs`）+ `visually_hidden` の組み合わせで代替可能（詳細は §5 Part D 該当行参照）。結論: 代替可能・実装不要 | —（実装しない: 既存部品で代替可能。区分確定はユーザー判断待ち） |
| Slot (`slot`) | Primitives（utility）+ Themes（utility） | Part D | 保留 | asChild/Slot 相当の要素差し替え・props マージ機構が現時点で存在しない（再導入提案はしない）。再評価トリガー: 要素差し替え機構の要否が別途の設計検討で明示的に再評価された場合 | —（#959 で判定継続） |
| Inset (`inset`) | Themes → pre-styled-ui | Part D | 保留 | layout 系ユーティリティに近いが layout プリミティブ 5 件には含まれない（`radix-themes-survey.md` §3.1/§6）。再評価トリガー: layout 系ユーティリティ全般の参照方針が別途確定した場合 | —（#959 で判定継続） |
| Radio (`radio`) | Themes → pre-styled-ui | Part D | 保留 | 既存 `radio_group` はグループ前提。単独 Radio の anatomy 差分未検証。再評価トリガー: 単独 Radio の要否・anatomy 差分の検証完了時 | —（#959 で判定継続） |
| Reset (`reset`) | Themes → pre-styled-ui | Part D | 保留 | イシュー #1066 で検証完了（2026-07-26）。`stylesheet`/`theme` mod のリセット範囲は実測でゼロ（要素セレクタへのリセット出力なし）で重複はないが、Radix `Reset` は Slot 依存の asChild 型のため実装可否は Slot 行の保留に従属（詳細は §5 Part D 該当行参照）。結論: 保留維持 | —（Slot 行の保留に従属。実装 issue 起票なし） |

「Phase 8 issue」列の初期値はすべて `—（#959 で採番）`／`—（#959 で判定継続）`
であり、#959 が子 issue を採番した時点で本節を更新して埋める。うち
Accessible Icon / Reset はイシュー #1066 で検証完了し判定継続を終了した
（前者は代替可能・実装不要、後者は保留維持。詳細は上表・§5 Part D 参照）。

### 9.1 Phase 8 子 issue roster（#959 確定）

実装対象 8 行のうち Quote/Strong は対称の静的テキスト部品として 1 issue に
統合し、**7 issue** へ分割する（roster 確定は Step A、実採番・sub_issues
紐付けは Step B）。層は §9 の「層」列（`Primitives → headless-ui` /
`Themes → pre-styled-ui`）を額面どおり採用し、headless-ui のみ・
pre-styled-ui のみで完結させる（両層セット実装にはしない）。実行順は
`parallel: 1` の直列実行を前提に dependsOn で固定する。

| 実行順 | 仮 ID | タイトル案 | 対象クレート | 層 | dependsOn | version バンプ対象（イシュー #638/#657） | 明示的非目標 |
|---|---|---|---|---|---|---|---|
| 1 | 8-1 | `feat(headless-ui): Toolbar — ボタン/セパレータ/ToggleGroup の横方向グループ化 anatomy を新設する` | headless-ui | Primitives → headless-ui | — | headless-ui + pre-styled-ui + wasm-full（`check-dep-versions --fix` で req 追随） | roving tabindex 等 `crates/wasm-full/` 側の DOM 配線 |
| 2 | 8-2 | `feat(headless-ui): Menubar — menu anatomy 再利用による水平メニューバーを新設する` | headless-ui | Primitives → headless-ui | 8-1 | headless-ui + pre-styled-ui + wasm-full | 同上 |
| 3 | 8-3 | `feat(headless-ui): Navigation Menu — viewport/アクティブリンク追跡付きナビゲーションメニューを新設する`（実装イシュー #993 のタイトルは「構造とアクティブリンク（装飾関心は pre-styled 層へ）」。「viewport」は本注記のとおり§3.25 規則 2 により非目標へ確定したため実装イシューのタイトルからは落とした。後続イシュー #1654 で `orientation`/`data-value`/`item_indicator` を、イシュー #2187 でルートレベル `indicator`（構造 + `data-state` のみ）を追加実装済み） | headless-ui | Primitives → headless-ui | 8-2 | headless-ui + pre-styled-ui + wasm-full（実績: headless-ui + pre-styled-ui〔イシュー #2187 でルートレベル indicator の CSS 変数契約を追加〕。wasm-full はバージョン追随のみで実 DOM 配線は未着手） | viewport 実配置（実座標の計測、#2208/#2209 系の後続）・アクティブリンク動的同期・`data-motion` 遷移駆動・Viewport/ViewportPositioner/Arrow/Sub パーツ（`intentional-non-adoption.md` §3.25 規則 2 により headless-ui 層から恒久的に除外。ルートレベル Indicator 自体はイシュー #2187 で解消済みのため本行の対象外。pre-styled-ui 側で必要になった場合も本表の非目標指定はそのまま有効） |
| 4 | 8-4 | `feat(pre-styled-ui): Callout — alert anatomy を参考にした注意喚起部品を新設する`（実装イシュー #994 のタイトルは「Callout — 補足情報の強調表示部品」） | pre-styled-ui | Themes → pre-styled-ui | #943, 8-3 | pre-styled-ui のみ | — |
| 5 | 8-5 | `feat(pre-styled-ui): Quote / Strong — em 対称の静的テキスト部品 2 件を新設する`（実装イシュー #995 で実装済み） | pre-styled-ui | Themes → pre-styled-ui | #943, 8-4 | pre-styled-ui のみ | — |
| 6 | 8-6 | `feat(pre-styled-ui): Tab Nav — tabs の見た目を持つナビゲーションリンク集合を新設する` | pre-styled-ui | Themes → pre-styled-ui | #943, 8-5 | pre-styled-ui のみ | — |
| 7 | 8-7 | `feat(headless-ui): Checkbox Group — 複数選択グループの anatomy と状態機械`（実装イシュー #997。実績: 単体 `checkbox`/`checkbox_card` の複数選択グループ anatomy が既存クレートに存在しなかったため headless-ui + pre-styled-ui の両層で実装） | headless-ui + pre-styled-ui | Themes → pre-styled-ui | #943, 8-6 | headless-ui + pre-styled-ui（`check-dep-versions --fix` で req 追随。wasm-full は Cargo.toml の依存 version 追随のみでバンプ対象、実 DOM 配線は未着手） | 矢印キー/Space の実 DOM 配線・全選択/一部選択の集約 API・Field 連携（`crates/headless-ui/src/checkbox_group.rs` rustdoc「out-of-scope」節参照） |

**Phase 3（#943/#944）との依存関係（重要な発見）**: #932/#924 は「Phase 8
は Phase 2〜7 と完全に独立」と記すが、pre-styled-ui へ新規 mod を追加する
8-4〜8-7（計 5 mod: Callout/Checkbox Group/Quote/Strong/Tab Nav）は
`docs/design/docs-site-component-pages.md` §3 の部品ページ台帳（99 行）
の対象であり独立ではない。各 issue は成果物へ「台帳 1 行追加 + §3 総ページ数の
更新（99 → 104）+ `site/themes/<kebab>.md`（イシュー #1017 で
`site/components/<kebab>.md` から移行） + `site/nav.toml` 登録 +
`site/themes.md`（イシュー #1018 で `site/components-pre-styled-ui.md` から
改称・移設）索引への 1 行追加」を含める。`nav::validate_sources`
が `page.source` の実在を検査するため、`nav.toml` 登録と原稿投入は同一 PR で
行う。#944 がページ数の機械アサーションを導入済みの場合は同アサーションも
更新する。`crates/docs-site/tests/site_css_contract.rs` は対象外（同ファイルの
module doc によりサイト骨格 `docs-*` class のみが契約対象、pre-styled-ui
部品の class は管轄外）。

**Phase 6（#953/#954）との関係**: 新規 mod は `docs/api/pre-styled-ui-api.md`
§2「実装状況」表（headless-ui は `docs/api/headless-ui-api.md`）へ追記する。
#953/#954 との衝突は**加法マージ（両方のエントリを残す）**で解決する。

**headless-ui 3 件（8-1〜8-3）の DOM 配線はスコープ外**: SSR anatomy +
決定的状態機械のみへ閉じる（先例: `scroll_area` #825、`carousel` #754、
`image_cropper` #844）。roving tabindex のキーボードハンドリング・viewport
実配置・アクティブリンク動的同期・`data-motion` 遷移駆動は `crates/wasm-full/`
側の後続対応とし、`.claude/rules/out-of-scope-tracking.md` に従い follow-up
issue の起票をユーザーへ提案する旨を各 issue 本文へ記載する。

**触らないもの**: `examples/headless-pre-styled-ui` と
`crates/cli/embedded-examples/` の crates.io version pin
（`example_publish_copy_drift` がバイト一致を強制するため、`.claude/rules/ci.md`
#609 節参照）。

各実装 issue（8-1〜8-7）に必ず含める完了条件テンプレート（#959 Step B の
issue 本文へそのまま転記する）:

```
- [ ] `crates/<layer>/src/<mod>.rs` を新設し `crates/<layer>/src/lib.rs` へ `pub mod` 追加
- [ ] `#![forbid(unsafe_code)]` 維持・外部依存ゼロ維持（headless-ui は core/interactive、
      pre-styled-ui は headless-ui のみ）・HTML 文字列の直接組み立て禁止・`raw_html()` 不使用
- [ ] anatomy / a11y テスト（headless-ui: `crates/headless-ui/tests/<mod>.rs`）
      または CSS 契約テスト（pre-styled-ui: `crates/pre-styled-ui/tests/<mod>_css.rs`）を追加
- [ ] XSS 回帰: テキスト補間経路のアサーションを既存
      `crates/pre-styled-ui/tests/xss_escape.rs` / `xss_escape_styled.rs`
      （headless-ui は `crates/headless-ui/tests/xss_escape.rs`）へ追加する。
      既存アサーションの削除・弱体化・`#[ignore]` 化は禁止
- [ ] version バンプ: 上表「version バンプ対象」列のクレート名を列挙 ＋
      `cargo run -p xtask -- check-dep-versions --fix`
- [ ] docs: `docs/design/component-coverage-map.md` 該当行を「実装済み」へ更新
- [ ] docs（pre-styled-ui のみ）: `docs/design/docs-site-component-pages.md` §3 台帳へ 1 行 +
      総ページ数更新 / `site/themes/<kebab>.md`（イシュー #1017 で
      `site/components/<kebab>.md` から移行） / `site/nav.toml` /
      `site/themes.md`（イシュー #1018 で `site/components-pre-styled-ui.md`
      から改称・移設）索引 / `docs/api/pre-styled-ui-api.md` §2
- [ ] docs（headless-ui のみ）: `docs/api/headless-ui-api.md` へ項目追加 +
      **改訂（2026-07-26、イシュー #1021、適用 #1031）**: headless-ui 部品も
      イシュー #1021 以降は `/primitives/<kebab>/` + `site/primitives/<kebab>.md`
      + `site/nav.toml`（Primitives セクション）登録・原稿レジストリ
      （`crates/docs-site/src/primitive_specs/`）登録が必要（旧「docs ページ
      台帳は pre-styled-ui mod をキーとするため `/components/<kebab>/` は
      作らない」は #1021 で実態が変わったため撤回する。Primitives 台帳の正は
      `crates/docs-site/src/primitives_catalog.rs`、登録の正は `site/nav.toml`）
- [ ] 非目標（wasm-full の DOM 配線 / examples の crates.io pin 変更）に手を出していない
- [ ] `#943`/`#944`/`#953`/`#954` と衝突した場合は加法マージ（両方のエントリを残す）
```

Step B（issue 起票、#959 の実装計画の Step A/Step B 分割参照）の PR 本文には
本節（§9.1）を全文転記し、「マージ = 起票承認」の旨を明記する。

## 10. docs サイト掲載先の対応（イシュー #1031）

**導出規約**:

| 実装列 | docs サイト掲載先 | 件数 |
|---|---|---|
| headless-ui mod（本書 §5 の「headless-ui」列） | `/primitives/<kebab>/`（原稿 `site/primitives/<kebab>.md`） | 63 |
| pre-styled-ui mod（本書 §5 の「pre-styled-ui」列） | `/themes/<kebab>/`（原稿 `site/themes/<kebab>.md`） | 107 |

`<kebab>` は mod 名の `_` → `-` 置換で機械導出する。

**本書は対応表の正であり、掲載先 URL の台帳は持たない**。掲載先の一次情報は
`site/nav.toml`（登録の正）と `docs/design/docs-site-primitives-themes-split.md`
§2/§3/§6（2 層分割・URL 体系・Primitives 台帳判別規約の正）であり、本節は
両者への導線のみを提供する。

**再実測コマンド**（§3/`docs-site-primitives-themes-split.md` §6 の慣例に
倣い、コマンドをそのまま埋める）:

```bash
ls site/primitives/*.md | wc -l   # => 63
ls site/themes/*.md    | wc -l    # => 107
# Primitives 台帳の判別規則（docs-site-primitives-themes-split.md §6）
grep -l 'anatomy(' crates/headless-ui/src/*.rs | grep -v '/anatomy.rs' | wc -l   # => 63
```

掲載先の網羅性の機械検証は `crates/docs-site/tests/primitives_catalog.rs`
（台帳と基盤リストの排他網羅）と `crates/docs-site/tests/site_nav.rs`
（ページ数期待値）が担い、**本書は件数を二重管理しない**。

**注意**: headless-ui のみ実装済みで pre-styled-ui ラッパー未実装の部品は
（存在すれば）`/primitives/` にのみ掲載され `/themes/` には現れない
（機械検証は `crates/docs-site/tests/wrap_state.rs` の
`HEADLESS_UNWRAPPED` 台帳。`progress`(linear) は #1564、`collapsible` は
イシュー #1682/#1683、`field` はイシュー #1684/#1685、`fieldset` は
イシュー #1686/#1687 でそれぞれラッパー実装・Themes ページ登録済みで
あり、本書執筆時点で `HEADLESS_UNWRAPPED` は空である）。逆に pre-styled-ui
独自部品（`marquee` 等）は `/themes/` にのみ現れる。掲載先は層ごとに
独立であり、本書の「実装済み」区分と 1:1 ではない。

## 11. 参考サイトにあり Themes に無い部品の判定表（イシュー #1669 → #1676）

親イシュー #1669（Phase 13「追加部品（参考サイトにあり Themes に無いもの）」）
で参考サイト（ark-ui / chakra-ui / Radix Themes）を再突合し、
`fandhe-frontend-pre-styled-ui`（Themes 層）に未実装の部品を洗い出した
判定結果を、イシュー #1676 で本節へ恒久記録する。区分の意味は §2 のとおり。
「§5 該当行」は本書 §5（Part A〜E）の対応行を示す。`intentional-non-adoption.md`
との重複記録を避けるため**再評価トリガーの正は本節とし、同文書 §7 は本節の
文言を転記する**（片方だけ更新される二重管理を防ぐ）。

### 11.1 追加推奨（他 issue で対応・実装確定済み）

| 参考サイト名 (slug) | §5 該当行 | 実装 issue | 現状 |
|---|---|---|---|
| Collapsible (`collapsible`) | Part A `disclosure/collapsible.md` / Part B `disclosure/collapsible.md` | #1682（headless-ui）/ #1683（pre-styled-ui） | 実装済み（`/themes/` 登録済み） |
| Field (`field`)（Radix Themes 名は Label (`label`)） | Part A `form/field.md` / Part B `forms/field.md` | #1684（headless-ui）/ #1685（pre-styled-ui） | 実装済み（`/themes/` 登録済み） |
| Fieldset (`fieldset`) | Part A `form/fieldset.md` / Part B `forms/fieldset.md` | #1686（headless-ui）/ #1687（pre-styled-ui） | 実装済み（`/themes/` 登録済み） |
| Progress（circular） (`progress`) | Part A `display/progress-circular.md` / Part B `feedback/progress-circle.md`（`progress` mod、linear のみ既存だった） | #1688（headless-ui 拡張）/ #1689（Themes ページ・Demo・nav 登録） | 実装済み（`site/themes/progress.md` が circular に言及、`crates/docs-site/src/showcase.rs` の `circle_demo` が円形 Demo を提供、`site/nav.toml` にもページ登録済み。#1689 は issue 上は open のままだが記述対象の作業は完了済み） |
| Icon Button・Close Button (`icon-button`) | `intentional-non-adoption.md` §7「Button バリエーション」群（§5 に対応 md 行なし） | #830 | 実装済み（`crates/pre-styled-ui/src/button.rs` の `icon_button`/`close_button`） |
| Alert Dialog (`alert-dialog`) | Part B `overlays/dialog.md`（既存 `dialog` の variant として整理） | #1690（headless-ui）/ #1691（pre-styled-ui） | 実装済み |
| Radio Cards の group 版 (`radio-cards`, Radix Themes) | Part B `forms/radio-card.md` | #747 | 実装済み（`radio_card::root` が `role="radiogroup"` のグループコンテナとして複数 item・単一選択を提供済み。当初 §11.2 で「単体版・group 版は保留」と誤記していたが実装は既に group 版仕様を満たしていたため §11.1 へ訂正、#1676） |

### 11.2 保留（再評価トリガーを本節に記録）

| 参考サイト名 (slug) | §5 該当行 | 保留理由 | 再評価トリガー |
|---|---|---|---|
| Code Block (`code-block`, chakra) | Part B `typography/code-block.md` | Shiki/Highlight.js アダプタ前提のシンタックスハイライト部品で、ハイライト処理はアプリロジック寄り（`intentional-non-adoption.md` §3.25 規則 1 に触れる可能性）。docs サイト側には外部依存ゼロの `crates/docs-site/src/highlight.rs` が既にある | (a) `highlight.rs` を `pre-styled-ui` へ一般化する要否が設計検討で明示的に評価された場合、または (b) ハイライト処理を含まない構造のみ（Root/Header/Content/Code/CopyTrigger の anatomy + 既存 `code`/`clipboard` の合成）で成立する要件が特定された場合 |
| Prose (`prose`, chakra) | Part B `typography/prose.md` | 生 HTML 断片へ型階層をカスケード適用する部品であり、REQ-1（既定エスケープ、迂回は `raw_html()` 明示オプトインのみ）との関係整理が先行課題。役割分担（要素単位オプトインの `heading`/`text`/… vs `site.css` の `.docs-content` カスケード）は #771 の `crates/pre-styled-ui/src/text.rs` rustdoc のとおり不変 | 信頼済みノード木（`raw_html()` を経由しない Markdown → ノード木変換等）に対する型階層カスケードとして REQ-1 を弱めずに設計できることが示された場合、かつ `site.css` との重複適用・詳細度衝突の扱いが設計文書化された場合 |
| Toc (`toc`, ark-ui) | Part E（対応 md なし） | Ark UI が参照一覧 pin（`ab53c6b`）以降に追加した部品（スクロール位置に応じて可視見出しを追跡・強調）。docs サイト側には `layout.rs::toc_inline()` の静的目次と `script.rs` の IntersectionObserver スクロールスパイが既に存在し、スクロール追跡は実行時関心（`intentional-non-adoption.md` §3.25 規則 2 の系）のため headless 層には置かない | (a) docs サイト外の利用要望が出た場合、または (b) 静的 anatomy（Root/Nav/List/Item/Link/Indicator + `aria-current`/`data-active`）のみで成立する設計が示され、追跡配線を `wasm-full` 側へ隔離できると確認された場合 |
| Checkbox Cards の group 版 (`checkbox-cards`, Radix Themes) | Part B `forms/checkbox-card.md` | 本行の `checkbox_card` は単体版（`<label>` の item ラッパーのみで group コンテナを持たない）。Radix Themes 版は複数選択の**カード群** | 既存 `checkbox_group`（両層）+ `checkbox_card` の合成で表現できない要件が特定されるか、利用要望が出た時点で再評価（`radio_card` は `root()` が既に `role="radiogroup"` のグループコンテナとして group 版仕様を満たすため §11.1 実装済みへ移動済み、#1676） |

### 11.3 追加不要（既存記録で充足済み・意図的非採用・参照対象外）

| 参考サイト名（区分） | §5・関連節の該当箇所 |
|---|---|
| layout 群（Box/Flex/Grid/Container/Section 等） | Part B `layout/box.md`・`layout/flex.md`・`layout/grid.md`・`layout/container.md`、Part D `Section` 行（いずれも参照対象外、`intentional-non-adoption.md` §3.24） |
| Form (`form`) | Part D（意図的非採用、§3.25 規則 1） |
| Context Menu・Dropdown Menu | Part B `overlays/menu.md`（Context Menu 対応）・Part A `collections/menu.md`（Dropdown Menu 対応）（いずれも `menu` として実装済み） |
| Text Field・Text Area・Radio（chakra 単体）・Segmented Control・Rating | Part B `forms/input.md`（Text Field）・`forms/textarea.md`（Text Area）・`forms/radio.md`（chakra 単体 Radio、`radio_group` として実装済み）・`forms/rating.md`、Part A `form/segment-group.md`（Segmented Control）・`form/rating-group.md`（いずれも実装済み） |
| Label (`label`) | Part A `form/field.md` 行（Radix Themes 名が Label。`field` の anatomy で充足） |
| One Time Password Field・Password Toggle Field | Part A `form/pin-input.md`（One-Time Password Field、`pin_input`）・`form/password-input.md`（Password Toggle Field、`password_input`）、いずれも実装済み |
| Checkmark・Radiomark | Part B `utilities/checkmark.md`・`utilities/radiomark.md`（意図的非採用）、§8・`intentional-non-adoption.md` §3.23 |
| Accessible Icon (`accessible-icon`) | Part D（**保留維持・区分不変**。イシュー #1066 で代替可能・実装不要と検証済み、意図的非採用への区分移行はユーザー判断待ち） |
| Portal (`portal`) | Part B `utilities/portal.md`（意図的非採用） |
| Reset (`reset`) | Part D（**保留維持・区分不変**。Slot 行の保留に従属） |
| Slot (`slot`) | Part D（**保留維持・区分不変**） |
| Theme (Radix provider) | Part B `utilities/theme.md`（参照対象外） |
| Radio（Radix Themes 単体版、`radio`） | Part D（**保留維持**。既存 `radio_group` はグループ前提であり、これとは別枠。本表上段の chakra `Radio`（`forms/radio.md`、充足済み）と混同しないこと） |

再評価トリガー充足時の手続きは `intentional-non-adoption.md` §4・§7 と同様、
通常の feature issue を起票して本節・§5 の該当行・`intentional-non-adoption.md`
§7 を実装確定後に更新する。

## 12. shadcn/ui にあり本リポジトリに無い部品の判定表（イシュー #2001 → #2004）

親トラッキング #2001（Phase 0「参照軸整備」）でイシュー #2004 が shadcn/ui
（第 4 参照軸。#2004 時点は補完参照、2026-09-07 に #2153 で主基準の 1 つへ改訂、
`docs/design/shadcn-reference-adoption-policy.md` §8 参照）を突合し、`fandhe-frontend-headless-ui` / `fandhe-frontend-pre-styled-ui`
に未実装の部品を洗い出した判定結果を本節へ記録する。区分の意味は §2 の
とおり。「§5 該当行」は本書 §5（Part A〜F）の対応行を示す。7 部品
（attachment/bubble/message/marker/message-scroller/questionnaire/
data-table）の判定根拠の詳細記述はイシュー #2006 が本節へ転記・拡充した
（12.1 表直後の解説段落を参照。§7 参照）。

イシュー #2097 で §12.4（Phase 1〜3、既存 46 issue・49 部品の shadcn/ui 突合判定）・
§12.5（Phase 5、Charts 10 issue の突合判定）を新設した。本節と
`docs/policy/intentional-non-adoption.md` §7 の二重管理回避: 保留の再評価
トリガーの文言の正は本節 §12.2 とし、同書 §7 は §12.2 の文言を転記する
（既存部品の保留は §12.2 が正、新規部品の保留は同書 §7 が正という従来の
役割分担は変わらない）。

### 12.1 追加推奨（実装確定済み）

| shadcn/ui 名 (slug) | §5 該当行 | 実装 issue | 現状 |
|---|---|---|---|
| Button Group (`button-group`) | Part F | #2058 | 実装済み（#2059 / #2060） |
| Input Group (`input-group`) | Part F | #2061 | 実装済み（#2062 / #2063） |
| Item (`item`) | Part F | #2064 | 実装済み（#2065 / #2066） |
| Command (`command`) | Part F | #2067 | 実装済み（#2068 / #2070。wasm-full 配線 #2069〔PR #2237〕も実装済み） |
| Sidebar (`sidebar`) | Part F | #2071 | 実装済み（#2072 / #2073 / #2074 / #2075） |
| Message (`message`) | Part F | #2104 | 実装済み（#2105 / #2106） |
| Bubble (`bubble`) | Part F | #2107 | 実装済み（#2108 / #2109） |
| Attachment (`attachment`) | Part F | #2110 | 実装済み（#2111 / #2112） |
| Marker (`marker`) | Part F | #2113 | 実装済み（#2114 / #2115） |
| Questionnaire (`questionnaire`) | Part F | #2116 | 実装済み（#2117 / #2118 / #2119） |
| Message Scroller (`message-scroller`) | Part F | #2120 | 実装済み（#2121 / #2123。配線 #2122（PR #2312）も実装済み） |
| Data Table (`data-table`) | Part F | #2124 | 実装済み（#2125 / #2127。データ整形・並べ替えロジックは §3.25 規則 1 により非対象、ユーザー判断 2026-09-07。wasm-full の DOM 配線 #2126（PR #2352）も実装済み） |
| Radial Chart (`radial-chart`) | Part F | #2078 | 実装済み（#2079 / #2080） |

**7 部品の判定根拠（イシュー #2006、`intentional-non-adoption.md` §3.25
適用例）**: 上表の 7 行はいずれも実装確定済みだが、それぞれ §3.25 の
どちらの規則がどう効いているかを以下に確定記録する。詳細は各実装 issue
本文（「責務境界」節・「会話系 4 部品の共通方針」節）を正とし、本節は
要約のみを転記する（二重管理を避けるため、実装イシューの記述と本節の
要約が食い違った場合は実装イシュー側を正とする）。

- **Data Table（`data-table`、#2124、規則 1 適用）**: TanStack Table 由来の
  ソート・フィルタ・ページング・行選択保持は「アプリケーションロジック」
  として非対象。`headless-ui::data_table` が扱うのは `aria-sort` 付き
  ヘッダーとソートトリガー（方向はイベント通知のみ、比較・安定ソートは
  非対象）・選択チェックボックス列の表示（選択結果の保持は非対象）・
  列表示切替の `data-hidden`（列定義・列順の永続化は非対象）・`pagination`
  再利用のページング footer（ページサイズに応じたデータ取得は非対象）・
  `empty-state`/`skeleton` 再利用の空状態/読み込み中表示までである。
  headless-ui 層は #2125 で実装済み（`<table>`/`<thead>`/`<tbody>`/`<tr>`
  は生成せず、`column_attrs`/`column_header_attrs`/`row_attrs` の属性
  ヘルパで pre-styled `table::*` へパススルーする設計）。pre-styled-ui
  recipe・golden・Themes ページは #2127 で実装済み（本表の区分も
  「実装済み」へ更新済み）。
- **Message / Bubble / Attachment / Marker（会話系 4 部品、#2104 / #2107 /
  #2110 / #2113、規則 1 適用）**: 4 部品は AI チャット UI の**表示**部品群
  であり、ストリーミング表示・送信・履歴取得・必須回答判定等のアプリ
  ケーションロジックは内包しない（表示状態のみ `data-*` で受ける）。
  Message は発言者・整列・グルーピングの anatomy（`data-role` /
  `data-align` / `data-loading` / `data-error`）を持つが、応答待ち・送信
  失敗の**判定**（再送処理を含む）はアプリ側の責務。Attachment はファイル
  名・サイズを「整形済み文字列として受け取る」（§3.23 の数値整形非採用の
  系）。4 部品は語彙分裂を避けるため、最初に着手する issue が
  `crates/pre-styled-ui/tests/data_attr_vocabulary.rs` へ共通語彙
  （`data-role`/`data-align` 等）を登録し、後続がそれに従う運用とする。
- **Questionnaire（`questionnaire`、#2116、規則 1 適用）**: 質問カード・
  進捗・ナビゲーション（前へ/次へ/スキップ）の anatomy のみを扱う。
  `data-disabled`（next ボタン、未回答かつ必須のとき）の**必須判定自体は
  アプリ側が行い、結果（真偽）だけを部品へ渡す**。
- **Message Scroller（`message-scroller`、#2120、規則 2 適用）**: 最下部
  追従（stick-to-bottom）・新着自動スクロール・履歴読み込み時のスクロール
  位置維持は**レイアウト計測を伴う実行時関心**であり、Navigation Menu の
  viewport 測定と同型の判別（規則 2）により `wasm-full` 側へ置く。
  `headless-ui::message_scroller` は `data-stuck=bottom|free` /
  `data-has-new` / `data-visible` / `data-loading` の anatomy と表示状態
  のみを持ち、スクロール位置の計測・復元コードを一切含まない。

**Radar Chart と Radial Chart は別種であり、個別に判定する**（codex-review
指摘、#2136）。Radar（レーダーチャート）は Part B `charts/radar-chart.md`
行が指す `charts::radar_chart`（`crates/pre-styled-ui/src/charts/mod.rs`
`pub mod radar_chart;`、CSS も `stylesheet.rs` へ登録済み）として既に
**実装済み**であり、#851（親 Phase #845、charts 基盤 #846 の上に実装）で
保留解除済みである。「radar 種別は未実装」という記述は実装事実（同モジュール
の公開状況、Part B 行の区分）と矛盾するため誤りであり、本節はこれを訂正
する。

Radial（Radial Chart、ドーナツ状の放射状チャート。shadcn/ui 公式 Charts
Library `https://ui.shadcn.com/charts/radial` 参照）は Radar とは異なる
チャート種別であり、Radar が実装済みであることを根拠に「対応済み」とは
判定しない。独立に判定すると、起票時点の計画は shadcn/ui v3 のページ構成
（`chart#radial` 等の個別アンカー）を前提に「Phase 5、#2078」として追加
推奨を見込んでいたが、実装時点で一次ソース（`shadcn-ui/ui` commit
`5c7072d`）を確認したところ、v4 の `chart.mdx`（`docs/components` スコープ、
`shadcn-inventory.md` §2 参照）は area/bar/line/pie/radar/tooltip の各節を
持つのみで Radial 用の節・アンカーを持たない構成へ変更されていた。ui.shadcn.com
の `/charts/radial` は `docs/components/chart.mdx` とは別系統の Charts
Library（registry ベースのショーケースページ群）に属し、`shadcn-inventory.md`
§2 が定義する調査スコープ（`apps/v4/content/docs/components/*.mdx`）の外に
ある（Blocks の対象外判断と同種の理由）。起票時点はこの調査スコープ判断を
理由に Radial Chart 専用の新規行・新規 issue 起票を見送っていたが、
ユーザー判断（2026-09-07、#2153 の shadcn 3 者主基準化）を受けて #2078
（親トラッキング）で実装対象へ改めて確定し、#2079（SVG ジオメトリ・
`data-scope="radial-chart"` の新規 anatomy・recipe）・#2080（Themes ページ・
Demo・nav 登録）で実装済みとなった（headless 側に対応 anatomy を持たない
点は pie_chart/donut_chart と同判断、Part F 参照）。radar チャート自体は
上記のとおり実装済みであり、既存 Part B `charts/radar-chart.md` 行の記録で
完結する（追加対応は不要）。

### 12.2 保留

現時点の一次ソース突合（`docs/design/shadcn-inventory.md`）では新規の保留
判定が必要な部品は見つからなかった。既存 Part D の保留 7 件（Form /
Direction Provider / Accessible Icon / Slot / Inset / Radio / Reset）との
重複はなく、本節は新規追加なしとする。

既存部品 `slider` の variant（複数 thumb）は部品単位の判定対象外であり、#2188 で `intentional-non-adoption.md` §7 へ保留行として個別記録した。

**既存部品の variant / 実行時補助として新規記録した保留**: 新規部品の判定
対象外だが、shadcn/ui との突合過程で見送った既存部品の拡張点を以下に記録
する。文言の正は本節であり、`intentional-non-adoption.md` §7 は本節の
文言をそのまま転記する（§12 冒頭の二重管理回避の関係）。

| 対象・保留理由 | 対象部品 | 再評価トリガー | §7 該当行 |
|---|---|---|---|
| slider 複数 thumb（range slider、#2188）。評価完了・採否ユーザー判断待ち。推奨は条件付き採用（既存 `Slider` を変更しない純追加案 `RangeSlider`） | `slider`（headless-ui / pre-styled-ui 両層） | `docs/design/slider-range-thumbs-evaluation.md` の「再評価トリガー」節（利用要望 issue の起票 / 参照 3 者のいずれかが range を既定 UI から外す / wasm-full の REQ-11 予算が配線追加を許容する水準へ回復、のいずれか） | 「slider の複数 thumb（range slider、イシュー #2188）」行 |
| Dialog の shadcn/Radix 突合で見送った実行時補助（#2194）。D9 focusin 引き戻し / D10 背景 `aria-hidden`・`inert` 化 / D11 body スクロールロック・`pointer-events: none` / D14 `wire_headless_component` での `push_trap`/`push_overlay` 自動統合、の 4 点を保留 | `dialog`（headless-ui + wasm-full `overlay.rs`/`focus_trap.rs`） | (a) 横断 a11y 自動検証導入時。(b) 利用要望 issue の起票。(c) D14 は `on_update` 契約を変えずに open/close 遷移を検出できる設計が示された場合。(d) D11 は pre-styled-ui 側で `body` 状態トークンの設計が確定した場合 | 「Dialog の shadcn/Radix 突合で見送った実行時補助（イシュー #2194）」行 |
| select の Align Item（item-aligned 位置決め、#2207）。評価完了・採否ユーザー判断待ち。推奨は見送り（保留）。chakra-ui（ark-ui/zag.js）が非対応で、現行 wasm-full には on-open 再計算フックが無く単純な契約拡張では実現できない | `select`（wasm-full `position.rs` + pre-styled-ui `select.rs`） | `docs/design/select-item-aligned-positioning-evaluation.md` §8（利用要望 issue の起票 / `Runtime` への on-open 再計算フック導入 / wasm-full の REQ-11 予算の回復実測 / chakra-ui が同等モードを既定へ加える、のいずれか） | 「select の Align Item（item-aligned 位置決め、イシュー #2207）」行 |

### 12.3 追加不要（既存記録で充足済み・意図的非採用・対象外）

| shadcn/ui 名（区分） | §5・関連節の該当箇所 |
|---|---|
| Aspect Ratio (`aspect-ratio`) | Part B `layout/aspect-ratio.md`（既存の意図的非採用、#716/#724。§5 の shadcn 列に値を追記済み） |
| Form | v4 に独立コンポーネントとして存在しない（`react-hook-form`/`tanstack-form` 統合ガイドへ置換済み）。Radix Primitives `Form` 行（Part D、意図的非採用確定済み）には対応する shadcn ページが実在しないため値を記入しない。`docs/design/shadcn-inventory.md` §2/§5 参照 |
| Direction (`direction`) | Part D Direction Provider 行（保留）。§5 の shadcn 列に値を追記済み |
| Typeset | v4 に存在しない（`typography.mdx` の見出しにも該当なし）。計画段階の誤情報として `docs/design/shadcn-inventory.md` §5 で訂正済み |
| Context Menu・Dropdown Menu | 既存 `menu`（Part A `collections/menu.md`・Part B `overlays/menu.md`）で充足済み。§5 の shadcn 列に値を追記済み |
| Sheet (`sheet`) | 既存 `drawer`（Part A `overlays/drawer.md`）で充足。#2031 で詳細突合完了（grabber は非採用継続、Examples 節に footer 相当パターンを追加）。§5 の shadcn 列に値を追記済み |
| Resizable (`resizable`) | 既存 `splitter`（Part A `disclosure/splitter.md`）で充足。#2038 で shadcn/ui `resizable` と詳細突合済み: `withHandle`/nested 合成パターンは既存 API（`resize_trigger_indicator`/`panel` の children 合成）のみで再現可能なため Demo/Examples へ追加、resize-trigger-indicator の見た目は chakra-ui/Radix Themes 側（既存 pill）を維持（参照競合判定）。§5 の shadcn 列に値を追記済み。`ResizableHandle` の `::after` ヒットエリア拡張は #2038 時点で `SlotRecipe` の制約により見送ったが、#2201 の `SlotRecipe::pseudo_element` 追加を受けて #2202 で採用した |
| Input OTP (`input-otp`) | 既存 `pin_input`（Part A `form/pin-input.md`）で充足。#2016（PR #2151）で突合済み: `separator` パートを純追加。§5 の shadcn 列に値を追記済み |
| Empty (`empty`) | 既存 `empty_state`（Part B `feedback/empty-state.md`）で充足。#2047 で shadcn/ui `empty` と詳細突合済み: root の variant 軸に Outline（破線枠）・Subtle（淡色単色背景）、indicator の variant 軸に Boxed（bg-muted の角丸タイル）を純追加。EmptyHeader 相当の slot 新設・description 内 `<a>` の下線・max-w-sm/text-balance は既存判断（#1560/#708）を維持し合わせず。§5 の shadcn 列に値を追記済み |
| Label (`label`) | 既存 `field`（Part A `form/field.md`）で充足（Radix Themes 名も Label）。#2014（PR #2147）で突合済み。見送り分の FieldGroup/FieldContent/FieldTitle・テキスト付き separator・`role="alert"` は Phase 8 #2183（#2184/#2185）で実装済み、`orientation="responsive"` は #2199 で実装済み |
| Sonner (`sonner`) | 既存 `toast`（Part A `overlays/toast.md`）で充足。#2040（PR #2176）で突合済み: 純追加できるバリアント・状態なし（`recipe()`/`css()` 無変更、判定は rustdoc に記録）。§5 Part F に注記行あり |
| Typography (`typography`) | 既存 `heading`/`text`/`blockquote`/`list`/`code` 等の複数 mod に分散対応（Part B typography 節）。個別バリアント（Lead/Large/Small/Muted）は #2055 で `text` の `TextVariant`（plain/muted）追加により、既存軸（size/weight/variant）の合成として対応済み |
| Blocks（dashboard/sidebar/login/signup 等） | `component-coverage-map.md` の行モデル（部品 1 件 = mod 1 件）の対象外。置き場所は #2007 が別途判断する |
| Utils（`scroll-fade` / `shimmer`） | 独立部品としての新規判定は行わない。`scroll-fade` は Phase 3（#2054 `scroll-area` の突合）、`shimmer` は Phase 3（#2050 `skeleton` の突合）へ既に吸収されており、本イシュー（#2006）の範囲では新規判定なしと確定する（イシュー #2001 の Phase 0 見立て表の記述をそのまま確定区分として転記）。**#2054 で採否確定**: `scroll-fade` は `crate::scroll_area` の `viewport[data-fade]` opt-in として吸収済み（`@property` 非採用のため custom property 補間は離散、`docs/design/pre-styled-ui-data-attr-vocabulary.md` §2.2 参照）。 |

### 12.4 Phase 1〜3（既存 46 issue・49 部品）の shadcn/ui 突合判定

Phase 1（#2008、Forms 16 部品）・Phase 2（#2025、Overlays/Disclosure/
Navigation 16 部品）・Phase 3（#2042、Feedback/Typography/Data Display
14 issue・17 部品）の全 46 issue はいずれも実装 PR がマージ済みで完了している。
各行の要約は実装 PR・当該 `crates/pre-styled-ui/src/*.rs` rustdoc（「shadcn/ui
突合」節）を正として転記した（両者が食い違う場合は実装側を正とする、
§12 冒頭参照）。Phase 3 の Typography 4 部品（heading/blockquote/code/
list）は同一スクリーンショット・同一イシュー（#2056）で横断突合された
ため、issue 番号が重複する（下表末尾 4 行）。

| 部品（mod） | 突合 issue（PR） | 純追加・合わせた | 合わせなかった（意図的差分） | 保留・再検討・後続 issue | 参照競合の判定 |
|---|---|---|---|---|---|
| button (`crate::button`) | #2009（PR #2141） | `ButtonVariant::Link`（shadcn `link` variant 相当、下線 hover のみのボタン風リンク）を 7 値目として新設 | `crate::link`（`<a>` 用ナビゲーション部品）とは統合しない（意味論が異なる） | — | 競合なし（純追加） |
| calendar (`crate::calendar`) | #2010（PR #2140） | `selected` と `outside-month` が両方成立する日の CSS 優先順位バグを是正（`selected` 規則を `outside-month` より後に登録） | — | — | 競合なし（不具合是正） |
| checkbox (`crate::checkbox`) | #2011（PR #2143） | なし（`recipe()`/CSS 出力の変更不要と確認） | card 風合成（既に `checkbox_card` が充足）・`data-invalid` 時のラベル文字色変更（`crate::field` の判断を踏襲し枠線色のみ danger 化） | 再検討中（#2159、ユーザー判断待ち。`field`〔#2147〕の判断との整合を再評価） | chakra-ui / Radix Themes の値を採る（invalid はコントロール枠線色 + `error-text` で伝える） |
| combobox (`crate::combobox`) | #2012（PR #2145） | #1467/#1468（PR #1744/#1745）で先行実装済みの分を shadcn 突合として再確認 | — | — | 競合なし |
| date-picker (`crate::date_picker`) | #2013（PR #2177） | `input`/`trigger` の `data-invalid` 枠線色 CSS 未消費ギャップを是正 | `data-readonly` の `cursor: default`（ネイティブ I-beam カーソルを隠すため PR レビュー指摘で削除）。range 選択・presets・自然言語入力・date+time 合成は状態機械拡張または §3.25 規則 1 該当のためスコープ外 | #2195 で `control`/`clear-trigger` の `data-disabled` 消費を実装済み | — |
| field (`crate::field`) | #2014（PR #2147） | error_text へ `role="alert"`（`aria-live="polite"` は維持） | — | group/content/title/separator の 6 slot（shadcn `FieldGroup`/`FieldContent`/`FieldTitle`/`FieldSeparator` 相当）は Phase 8 #2183（#2184/#2185）で実装済み。`orientation="responsive"` は #2199 で実装済み。helper-text の `text-wrap: balance`（horizontal 時）は再検討中（#2160、ユーザー判断待ち） | — |
| input (`crate::input`) | #2015（PR #2149） | なし | file input のボタン装飾（`::file-selector-button` 疑似要素は `StateCondition` の対象外）・`aria-invalid` の box-shadow リング（フォーカスリング規約 #1424 により `outline` 統一を維持） | — | 意図的非採用（recipe 基盤の擬似要素対応・box-shadow リングいずれも規約により不採用） |
| pin-input (`crate::pin_input`) | #2016（PR #2151） | `separator`（pre-styled-only パート）を純追加 | セル間枠線共有の merge 表現・`InputOTPGroup` 相当の専用グループパートは非採用（既存個別ボックスデザインを維持） | — | chakra-ui 基準の個別ボックス + `gap` を維持 |
| native-select (`crate::native_select`) | #2017（PR #2154） | なし（`recipe()`/CSS 出力の変更不要と確認） | `aria-invalid` の box-shadow リング（フォーカスリング規約 #1424 により不採用） | — | 意図的非採用 |
| radio-group (`crate::radio_group`) | #2018（PR #2163） | なし（`recipe()`/CSS 出力の変更不要と確認、docs Demo に invalid 実演行を追加） | `data-invalid` 時のラベル/`item-text` 文字色（`item-control` の枠線色のみ danger 化、`crate::checkbox`/`crate::field` と同判断） | — | chakra-ui / Radix Themes の値を採る |
| select (`crate::select`) | #2019（PR #2165） | `content` へ `max-height` + `overflow-y: auto`（`--fandhe-select-content-max-height` の size variant、`crate::listbox` と同スケール） | ビューポート由来の可変高さ（Radix `--radix-select-content-available-height` 相当）は wasm-full positioning 契約側の責務のため固定 rem スケールを採用 | Align Item（item-aligned 位置決め）は #2207 で評価完了・見送り（保留、§12.2 参照） | 実装方針の記録（3 者競合ではない） |
| slider (`crate::slider`) | #2020（PR #2167） | styled `marker_group`/`marker`（headless anatomy #1904 に Themes 層が未追随だったギャップを解消） | 複数 thumb（range slider）は headless-ui #741 以来の構造的制約により非採用のまま据え置き | 複数 thumb は #2188 で保留行として個別記録（§12.2 参照） | — |
| switch (`crate::switch`) | #2021（PR #2169） | chakra-ui / Radix Themes 基準の既存調整（#1508/#1509）では拾えなかった欠落を補完（checkbox #2011 と同型の判断軸） | — | — | — |
| textarea (`crate::textarea`) | #2022（PR #2171） | なし | 自動高さ調整は #1511 の `[data-autoresize]` で対応済み。disabled の背景色変化・`aria-invalid` の box-shadow リングは規約により非採用 | — | 既存 disabled 視覚言語（opacity ベース）・フォーカスリング規約（#1424）を維持 |
| toggle (`crate::toggle`) | #2023（PR #2174） | `ToggleVariant::Ghost`（shadcn `"default"` 相当の背景・輪郭なし）を新設、`Outline`（既定）は変更なし | shadcn の variant 名（`"default"`/`"outline"`）は持ち込まず既存語彙（`ButtonVariant::Ghost`）に統一 | — | 名称は既存語彙を優先（shadcn 固有語彙の非直輸入） |
| toggle-group (`crate::toggle_group`) | #2024（PR #2175） | `ToggleGroupVariant`（`crate::toggle::ToggleVariant` と同一語彙）を新設 | `spacing`（連結/分離セグメント）軸は追加しない（API 破壊的変更の最小化、`crate::listbox` #1483 と同判断） | — | — |
| accordion (`crate::accordion`) | #2026（PR #2179） | なし（`multiple`/項目単位 `disabled`/トリガーへの icon・description 合成は既存 API で再現可、docs Demo/Examples を拡充） | コンテナ枠なし（shadcn は border-bottom 区切りのみ）・open 時のトリガー文字色不変は非採用（#1515/#1425 の既存判断を維持） | — | chakra `enclosed` 相当の既定・interaction visual language（#1425）を維持 |
| breadcrumb (`crate::breadcrumb`) | #2027（PR #2142） | `list`/`item`/`link`/`current-link` へ `overflow-wrap: break-word` + `min-width: 0`（長いラベルの折り返し是正） | responsive drawer への折り畳み退避は非採用（§3.25 規則 2、JS ビューポート計測を要するため）。省略記号+dropdown 合成・custom separator は既存 API で再現可（コード変更不要） | `current-link` の `role="link"`/`aria-disabled="true"` は headless-ui 側 #2182 で不採用確定 | — |
| carousel (`crate::carousel`) | #2028（PR #2144） | `--fandhe-carousel-item-basis`（複数スライド同時表示、shadcn Sizes 例相当）を新設 | Spacing（スライド間余白）・Plugins（autoplay）・Options/API/RTL は既存判断（#1518）を維持しスコープ外 | — | — |
| collapsible (`crate::collapsible`) | #2029（PR #2146） | — | — | — | headless+styled 実装済み（#1682/#1683）の追加確認、是正なし |
| dialog (`crate::dialog`) | #2030（PR #2148） | `body`（レイアウト専用の pre-styled-only パート、スクロール可能コンテンツ用の 10 番目の part）を新設 | `content`/`positioner` 自体への `overflow: auto`/`max-height` 追加は非採用（挙動変更のため、#1692 の既存判断を維持） | — | — |
| drawer (`crate::drawer`) | #2031（PR #2150） | `close_trigger_with_variant(CloseTriggerVariant::Text, ...)`（平文ボタン、shadcn Custom Close Button 相当）を #2193 で追加 | placement（4 方向）・size（5 段階）・close ボタンはいずれも既存の superset のため追加不要 | — | 既存 `DrawerPlacement`/`Size` が shadcn 側を包含（追加不要） |
| hover-card (`crate::hover_card`) | #2032（PR #2152） | なし（Basic/Sides の合成パターンは既存 API・`data-side`/`data-align` で再現可、docs Examples を拡充） | — | — | #1641 の既存判断（実座標追従は wasm-full 側）を維持 |
| menu (`crate::menu`) | #2033（PR #2180） | `item-text`/`item-indicator` の CSS 未着装（#1651 で headless anatomy に追加済みだったが Themes 側が未反映だった構造的見落とし）を是正、`data-danger`/`data-inset` 状態を追加 | — | — | 既存 variant の CSS 出力を変えない純追加として正当化（主基準化後も §2 の golden 影響方針に適合） |
| menubar (`crate::menubar`) | #2034（PR #2164） | `item-text`/`item-indicator`/`checkbox-item`/`radio-item-group`/`radio-item` の 5 パーツへ CSS を追いつかせる（#1924/#1528 の未回収債務の解消） | `radio-item-group` は `crate::menu` と同じ「規則なし」を維持 | — | `crate::menu`/`crate::select` を precedent とした意匠統一 |
| navigation-menu (`crate::navigation_menu`) | #2035（PR #2166） | `item-indicator`（トリガー横シェブロン、#1654 の未回収債務を解消）・`trigger`/`link` への `gap` を追加 | `crate::select`/`crate::menubar` の `margin-left: auto` パターンは採らない（意味論が異なるため） | ルートレベル `indicator`（トリガー追従の小さなポインタ）は #2187 で追加実装済み | `crate::accordion::item_indicator` を precedent とする |
| pagination (`crate::pagination`) | #2036（PR #2168） | なし（prev/next のアイコン+テキスト表示は children 自由設計で既存 API のまま再現可、docs Examples を拡充） | — | — | 純追加原則により `recipe` 変更は不要と判断 |
| popover (`crate::popover`) | #2037（PR #2170） | なし（Basic/Align/With Form は既存 anatomy の組み合わせで再現済みと確認） | — | — | `data-side`/`data-align` は dropdown 型オーバーレイ共通の既存方針を維持 |
| splitter (`crate::splitter`) | #2038（PR #2172） | `ResizableHandle` の `::after` ヒットエリア拡張を #2202 で採用（`SlotRecipe::pseudo_element` 導入後） | `withHandle`/nested 合成パターンは既存 API（`resize_trigger_indicator`/`panel` children）で再現可、CSS 変更なし | resize-trigger-indicator の見た目は chakra-ui/Radix Themes 側（既存 pill）を維持 | 参照競合: 見た目は chakra-ui/Radix Themes を採る |
| tabs (`crate::tabs`) | #2039（PR #2173） | `TabsVariant::Enclosed`（セグメント/ピル型スタイル、shadcn 既定 variant 相当）を新設、CSS は `var()` 化しつつ `Line`（既定）の computed style は不変に保つ | 命名は chakra-ui の recipe variant 値（`line`/`enclosed`）を採用（shadcn 固有語彙は非直輸入） | — | ルートレベル `indicator` パーツの装飾は #2211 で解消済み |
| toast (`crate::toast`) | #2040（PR #2176） | なし（純追加できる正当なバリアント・状態は見つからず、`tests/toast_css.rs` golden は無変更） | `status` の `loading` 値は headless-ui 側の enum 拡張を要するため対象外。状態配色は無彩色方式を採らず chakra-ui/Radix Themes 側（#1544 確定値）を維持 | — | chakra-ui/Radix Themes の淡色面 tint を維持 |
| tooltip (`crate::tooltip`) | #2041（PR #2178） | `data-side="bottom"/"left"/"right"` の静的フォールバック（`crate::tour` と同型）を `recipe` へ追加 | `root` への `width`/`display` 追加は非採用（既存 tooltip 全件のレイアウトに影響するため） | left/right の実測位置追従は #2210 で wasm-full ハイドレーション下に解消 | — |
| alert (`crate::alert`) | #2043（PR #2221） | `action` パート（shadcn `AlertAction` 相当、header 右上のアクションスロット）を純追加 | description の弱め文字色（`text-muted-foreground`）・title `line-clamp-1` は非採用（既存 golden 維持・`role="alert"` の本文欠落回避） | — | 既存 4 variant は `default`/`destructive` を包含済みと判定 |
| avatar (`crate::avatar`) | #2044（PR #2222） | pre-styled-only `group`（重なり表示 + `+N`）・`badge`（右下状態ドット）の 2 パートを純追加 | root 既定の `overflow: hidden` は `with_badge` が `false` のとき不変（純追加原則） | — | `crate::dialog::footer`/`crate::dialog::body` と同型のパート追加パターン |
| badge (`crate::badge`) | #2045（PR #2225） | `BadgeVariant::Plain`（shadcn `ghost` 相当）を新設、`link`（`<a>` 用専用コンストラクタ）を追加 | 角丸 pill 形状は非採用（chakra-ui/Radix Themes の値を維持、純追加原則）。`<a>` 時の hover 変化・`data-icon`・size 軸は対象外 | 複合状態機構（variant×hover の複合条件）は #2203 が追跡中 | pill 形状は chakra-ui/Radix Themes の値（角丸 sm）を採る |
| card (`crate::card`) | #2046（PR #2227） | `action`（header 右上スロット）・`cover`（cover image 枠）・`data-bordered` opt-in 状態の 3 点を純追加 | root の `overflow: hidden`・edge-to-edge content・footer の `bg-muted/50` は非採用（既存 golden・Card 内オーバーレイの切り取り回帰を避けるため） | — | header/footer 区切り線は既定で chakra-ui/Radix Themes の値（区切りなし）、`data-bordered` opt-in 時のみ shadcn の値を採る |
| empty-state (`crate::empty_state`) | #2047（PR #2229） | root の Outline（破線枠）・Subtle（淡色単色背景）、indicator の Boxed（bg-muted 角丸タイル）の 3 variant を純追加 | EmptyHeader 相当の slot 新設・description 内 `<a>` の下線・`max-w-sm`/`text-balance` は既存判断（#1560/#708）を維持し非追随 | — | — |
| kbd (`crate::kbd`) | #2048（PR #2230） | `group`（shadcn `KbdGroup` 相当の pre-styled-only パート）を純追加 | `pointer-events-none select-none` の root base 追加は非採用（純追加原則により既存 golden をバイト同一に保つため） | — | — |
| progress (`crate::progress`) | #2049（PR #2231） | `ProgressVariant::Plain`（中立 `bg-muted`・枠線なしの平坦トラック）を純追加 | track の高さ（size 段階）は chakra-ui/Radix Themes の値（#1678/#1564/#1681 の既存等差進行）を維持 | — | 見た目は shadcn-ui、寸法は chakra-ui/Radix Themes という部位ごとの参照競合判定 |
| skeleton (`crate::skeleton`) | #2050（PR #2233） | なし（既存 `SkeletonVariant`×`SkeletonAnimation` が shadcn の単一 `div` 表現を包含する上位集合と確認、docs Examples 4 例を追加） | — | — | 競合なし |
| spinner (`crate::spinner`) | #2051（PR #2235） | なし（既存 5 段 size が shadcn の 4 段を包含。`currentColor` 追随は既存 `ColorPalette`/`style` 属性で再現可、docs に案内追記） | — | — | 競合なし |
| table (`crate::table`) | #2052（PR #2238） | `footer` の `bg-muted/50` 背景・`border-top`、caption サイズ（`text-sm`）・`mt-4`、`whitespace-nowrap`、select 列余白調整を補完 | 無条件 hover（shadcn の全行 hover）・選択行の shadcn 配色（`muted`）・セル整列の `text-right` ユーティリティクラス方式は非採用（既存視覚言語・`data-*` 属性方式を維持） | — | 無条件 hover は既存 golden の視覚変更になるため chakra-ui/Radix Themes 側を維持 |
| separator (`crate::separator`) | #2053（PR #2239） | なし | 罫線の実装方式（`bg-border`+`h-px` の背景方式）は非採用、既存 `border-*-width` 方式（chakra-ui）を維持 | — | `dashed`/`dotted` variant が `border-style` 前提のため背景方式は非追随 |
| scroll-area (`crate::scroll_area`) | #2054（PR #2240） | 横スクロール（`viewport[data-orientation="horizontal"]`）・端フェード（`viewport[data-fade]`、shadcn `utils/scroll-fade` 相当）の 2 点を `data-*` opt-in として純追加 | — | — | `crate::table::row`/`crate::card` の `data-*` opt-in（役割 B 亜種）と同型 |
| text (`crate::text`) | #2055（PR #2242） | `TextVariant::Muted`（前景色の muted 化）を純追加 | `p` の行間・段落間余白は既存値（chakra-ui/Radix Themes 基準）を維持。`lead`/`large`/`small`/`muted` のプリセット名は持ち込まない | — | 行間・余白は既存 golden を維持、muted 前景色のみ shadcn-ui の構成を採用 |
| heading (`crate::heading`) | #2056（PR #2244） | `HeadingWeight::Bold`（700、shadcn extrabold=800 を切り下げて opt-in）・`data-bordered`（h2 下罫線、`crate::card` と同型）の 2 点を純追加 | h1 既定ウェイトは chakra-ui/Radix Themes の値（`semibold`）を維持 | 700 超のウェイト要求は複数部品で出た時点で再評価（トークン新設） | — |
| blockquote (`crate::blockquote`) | #2056（PR #2244） | なし（CSS 出力変更なし） | italic 装飾（shadcn 単独の値）は非採用（位置引数 API への bool 追加が破壊的変更になるため） | 複数部品で `font-style` 軸の要求が出た時点で再評価 | 罫線幅・余白は chakra-ui の値（#1431 の既存 golden）を維持 |
| code (`crate::code`) | #2056（PR #2244） | なし（CSS 出力変更なし） | フォントウェイト（`font-semibold`）は非採用 | — | chakra-ui の値（本文継承・通常ウェイト）を維持 |
| list (`crate::list`) | #2056（PR #2244） | なし（CSS 出力変更なし。チェックリスト表現は既存 API の合成で再現可、docs Demo を追加） | item 間隔は既存値（chakra-ui、#1438）を維持 | — | chakra-ui の値を維持 |

### 12.5 Phase 5（Charts）の shadcn/ui 突合判定

Phase 5（#2076、10 issue）は shadcn/ui Charts（`https://ui.shadcn.com/charts/`）
との突合と、マウス追従ツールチップ・hover 強調・期間切替・凡例トグルの
wasm-full 配線を扱う。#2078（Radial Chart 追加）は §12.1 に既載のため
本節では参照のみとする。

| 部品（mod） | 突合 issue（PR） | 純追加・合わせた | 合わせなかった（意図的差分） | 保留・再検討・後続 issue | 参照競合の判定 |
|---|---|---|---|---|---|
| charts の系列設定（`crate::charts::data::Series`） | #2077（PR #2246） | `Series::with_icon`（`ChartConfig.icon` 相当）を純追加。`--fandhe-color-chart-*` の段階数・意味論色は変更不要と確定 | — | — | 既存トークン段階数で充足済みと判定 |
| radial-chart (`crate::radial_chart`) | #2078（#2079/#2080、既載） | — | — | — | §12.1 参照（本節では重複記載しない） |
| area-chart (`crate::area_chart`) | #2081（PR #2254） | `AreaCurve`（Natural/Linear/Step）・`AreaStack`（Normal/Expand）・`AreaFill::Gradient`・`show_grid`/`show_x_axis`/`show_y_axis` を純追加 | マウス追従ツールチップ・hover 強調・期間切替・凡例トグル（`chart-area-interactive`）は対象外 | 実行時インタラクションは #2128/#2132 系（wasm-full 配線）へ引き継ぎ | — |
| bar-chart (`crate::charts::bar_chart`) | #2082（PR #2255） | `corner_radius`・`BarLabel`（Outside/Inside）・`color_by_category`・`BarStack`・`active_index`（`data-active`）・`highlight_negative` を純追加 | `chart-bar-interactive` は対象外 | 同上（#2128/#2132） | — |
| line-chart (`crate::line_chart`) | #2083（PR #2256） | `Curve`（Natural/Linear/Step）・`LineDots`（Filled/Hollow）・`color_by_category`・`LineLabel`（Value/Category）を純追加 | `chart-line-interactive`（期間切替・凡例トグル）は対象外 | #2132（期間切替・凡例トグル）へ引き継ぎ | — |
| pie-chart (`crate::pie_chart`) | #2084（PR #2257） | 静的バリアント（内訳ラベル・donut 化等）を純追加 | 実行時インタラクションは対象外 | #2128/#2132 系へ引き継ぎ | — |
| radar-chart (`crate::charts::radar_chart`) | #2085（PR #2258） | `dots`・`RadarFill::None`・`RadarAxisLabel::ValueAndCategory`・`RadarGridRings::Outer`・`RadarGridFill::Series`・`RadarGrid`（None/Circle）・`radius_axis`（新 part `radius-label`）の 7 軸相当を純追加（既定値は本イシュー以前とバイト同一） | — | — | — |
| charts/tooltip・legend (`crate::charts::tooltip`/`crate::charts::legend`) | #2086（PR #2259） | tooltip: `datum_label_lines`・`heading`/`footer` の明示化・`TooltipIndicator`（Line/None、#2131）を純追加。legend: `hide_marker`・`LegendAlign::Center`・`LegendMarker::Square` を opt-in で純追加 | legend の中央揃え既定化・`verticalAlign` は非採用（既存 `flex-start` 既定・ノード合成順序に委ねる方針を維持）。tooltip の icon 合成は対象外（#2129 のスコープ） | 凡例の系列トグル SSR 構造（`[data-hidden]`）は #2133 で追加、`tooltip-item` 自体の `data-hidden` 出力は #2134（wasm-full）へ引き継ぎ | 水平揃え・マーカー形状は chakra-ui の値を既定に据え置く（golden 純追加原則） |
| charts のマウス追従ツールチップ・hover 強調（wasm-full 配線） | #2128（sub #2129/#2130/#2131） | マウス追従ツールチップ・hover 強調を `fandhe-frontend-wasm-full` へ配線（静的 SSR 構造は #2081〜#2086 側で準備済み） | — | — | — |
| charts の期間切替・凡例系列トグル（wasm-full 配線） | #2132（sub #2133〜#2134） | 期間切替（range selector）・凡例の系列トグルを `fandhe-frontend-wasm-full` へ配線 | — | — | — |

再評価トリガー充足時の手続きは §9・§11 と同様、通常の feature issue を
起票して本節・§5 の該当行を実装確定後に更新する。**Phase 6 Blocks**
（#2087〜#2095）は §2「対象外」区分（`docs/design/docs-site-blocks-section.md`）
のため本節へ行を持たない。**`shadcn-inventory.md` §4「区分ヒント」列**は
非確定の手掛かりであり、本イシュー（#2097）では更新しない。**#2159**
（checkbox invalid ラベル色の再検討）・**#2160**（field helper-text の
`text-wrap: balance` 再検討）は open の再検討項目であり、本節では確定
区分を与えない（§12.4 該当行に「再検討中（ユーザー判断待ち）」と記す）。
