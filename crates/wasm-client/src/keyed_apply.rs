//! keyed list の DOM 適用: op 適用アルゴリズム本体（DOM 非依存）。
//!
//! [`crate::keyed_diff`] が計画した [`crate::keyed_diff::KeyedOp`] 列を
//! 対象コンテナへどう適用するかの走査アルゴリズムを、[`KeyedListDom`]
//! トレイト越しに抽象化して切り出したモジュール。native（`cargo test`、
//! wasm32 ゲートに阻まれない）から DOM 操作の回数（= コスト）を決定的に
//! 固定できる。`keyed_dom.rs`（`#[cfg(target_arch = "wasm32")]` ゲート配下）
//! はこのアルゴリズムを web-sys で実装するだけの薄いアダプタであり、
//! `binding`/`binding_dom`・`keyed_diff`/`keyed_dom` と同じ
//! 「純粋層 + wasm32 配線層」の 2 層構成方針に従う。
//!
//! # 呼び出し文脈
//!
//! - 本番経路: [`crate::keyed_dom::apply_keyed_list`]（wasm32 のみ）が
//!   `web-sys` アダプタを実装して [`apply_ops`] を呼ぶ。
//! - 検証経路（本モジュール `#[cfg(test)]`）: `Vec` ベースのモック
//!   `CountingDom` を注入し、走査アルゴリズムが呼ぶ DOM 操作の回数を
//!   native で数える。「CSR create （1,000 行）で挿入位置解決の sibling 走査が
//!   累積 O(n²) になる」問題を、実ブラウザ計測（不安定・低速）ではなく
//!   `cargo test` レベルで決定的に再発検知する。挿入位置解決は
//!   [`KeyedListDom::child_at`]（ブラウザの `HTMLCollection::item(index)` の
//!   計算量保証に依存しない実装が必須、同メソッド doc 参照。`web-sys` 実装
//!   [`crate::keyed_dom::WebSysKeyedDom`] は独自のハンドル `Vec` キャッシュへの
//!   添字アクセスで解決する）で行い、O(n) 相当になる。ただし `CountingDom` は
//!   `Vec::get` で `child_at` を実装しており素朴にも O(1) であるため、
//!   コスト固定テストは「呼び出し回数」の退行（sibling 走査の再混入等）は
//!   検知するが、`web-sys` 実装側の `HTMLCollection::item()` 依存の再混入
//!   自体は検知しない。この観点は `web-sys` 実装が実 DOM を問い合わせない
//!   `Vec` キャッシュのみで完結する設計であること
//!   （[`crate::keyed_dom::WebSysKeyedDom`] doc 参照）そのものが担保する。
//!
//! # セキュリティ不変条件の引き継ぎ
//!
//! [`KeyedListDom::create_item`] が `None` を返した場合（`web-sys` 実装では
//! `Node::RawHtml` を含む部分木の構築失敗、[`crate::keyed_dom`] モジュール
//! doc 不変条件 4 参照）、当該 `Insert` 1 件は丸ごと未適用のまま skip する
//! （個別ノード単位ではなくアイテム単位の fail-closed skip、イシュー
//! #1121 由来の契約を本モジュールへ引き継ぐ）。`Remove`/`Move` で対象キーの
//! 既存ハンドルが見つからない場合も同様に当該 1 件のみ skip し、他の
//! 正当な操作の適用は妨げない。
//!
//! # Update op の DOM 適用
//!
//! [`KeyedOp::Update`]（同一キーで内容だけが変わった保持アイテム、
//! `fandhe_frontend_core::keyed::diff_keyed_items` が発行）は
//! [`apply_ops_with_items`] のみが処理する（[`apply_ops`] は
//! `diff_keys`（キー列のみの比較）を使うため `Update` を発行し得ず、
//! 呼び出し元が `apply_ops` を使う限り本セクションの対象外）。
//! 適用方針は `docs/design/keyed-update-op-design.md` §3.2 の「浅い
//! in-place 更新」を、ロールバック粒度を単純化した形で実装する:
//!
//! 1. 属性は [`KeyedListDom::sync_attrs`] へ新しい属性集合（予約属性
//!    `data-key` を除く）をまるごと渡し、アダプタ側が現在値との差分
//!    （追加・変更・削除）を計算して適用する。
//! 2. 子ノード列は [`KeyedListDom::replace_item_children`] へ新しい
//!    `Node` 列を渡す。アダプタは新しい子ノード列を**先に構築**し、構築が
//!    全て成功した場合にのみ既存の子を除去して置き換える（`RawHtml`
//!    混入等の構築失敗時はライブ DOM を一切変更しない）。
//!
//! 設計書 §6 不変条件 6 が要求する「属性書き込み k 件目・子ノード
//! 着脱 i/j 件目の失敗ごとの逆順ロールバック」は実装しない（`setAttribute`/
//! `appendChild`/`removeChild` は不正な引数（本経路では既に URL・
//! イベントハンドラ属性検証を通過済みの値のみ渡す）に対して通常
//! `Err`/例外を投げない DOM 標準 API であり、実務上のロールバック対象が
//! ほぼ発生しない一方、全ステップ分の逆順ロールバック機構は実装・検証
//! コストに見合わないため）。子ノード構築失敗
//! （`replace_item_children` が `false` を返すケース）のみを
//! fail-closed の対象とし、この場合はライブ DOM を変更しない
//! （`false` を返す前に必ずコミット前の構築を完了させる契約、
//! [`KeyedListDom::replace_item_children`] doc 参照）。呼び出し元
//! （[`crate::keyed_dom::apply_keyed_list_with_previous`]）はこの skip を
//! 「達成 Node」の合成時に旧内容のまま据え置くことで表現し、次回の
//! diff 基準を実際の DOM 内容と一致させ続ける（再同期の収束、設計書
//! §4.2a）。
//!
//! # 属性検証拒否と「達成 Node」の整合
//!
//! `sync_attrs`（in-place 更新）・`build_dom_node_with_namespace`（新規
//! 構築、`create_item`/`replace_item_children`/`replace_root` が経由）は
//! いずれも URL スキーム・イベントハンドラ・`srcset` の検証を通過しない
//! 属性の書き込みを skip する（不変条件 1〜4 の維持）。この skip は
//! `new_attrs`/`new_children` の一部だけを反映しない「部分達成」であり、
//! 「達成 Node」（＝次回 diff 基準としてキャッシュされる内容）の合成が
//! 検証前の望ましい view（`new_by_key`）をそのまま使うと、拒否された
//! 属性値がキャッシュへ紛れ込み、実 DOM と恒久的に乖離する（危険 URL
//! 属性を拒否した回のキャッシュに危険値が残り、同じ view の再適用が差分
//! なしと判定されて DOM は旧値のまま固定される）。
//!
//! [`compose_achieved_children`]/[`sanitize_node_for_achieved`] は、この
//! 検証拒否を「達成 Node」の合成へも一貫して反映する。検証述語
//! （`is_event_handler_attr`/`is_url_attr`+`is_safe_url`/`srcset`）は
//! `(属性名, 属性値)` のみから決定的に判定できる純粋関数であり、実際の
//! `web-sys` 呼び込みを介さず同じ判定を再現できるため、
//! `build_dom_node_with_namespace`（新規構築経路）のシグネチャ自体は変更
//! しない（呼び出し元が「達成 Node」合成時に同一ロジックを再計算するだけ
//! で十分）。決定的な拒否のため [`KeyedListApplyResult::ResyncRequired`]
//! （`crate::keyed_dom` 参照）は使わない: 同じ危険値を持つ view が再適用
//! されても毎回同じ属性が同じ理由で拒否されるだけで、無限再同期には
//! ならない。
//!
//! # `sync_attrs` の実行時失敗と「達成 Node」の整合
//!
//! 上記の検証拒否（`is_event_handler_attr` 等、値のみから決定できる
//! ポリシー判断）とは別に、`setAttribute`/`removeAttribute` 自体が実行時に
//! 失敗しうる（`Node::Element` はタグ名と異なり属性名を構築時に検証
//! しないため、空白等を含む不正な属性名では `InvalidCharacterError` 相当の
//! `Err` を返しうる）。この `Result` を破棄して無条件に「新属性へ更新済み」
//! として扱うと、子ノードは新内容へ更新できても属性だけが旧値のまま実 DOM に
//! 残る場合に、`compose_achieved_children` が新属性を達成済みとして
//! キャッシュしてしまい、以降差分が出ず DOM が目標状態へ収束しなくなる。
//! この失敗は `(属性名, 属性値)` だけからは決定できず（ブラウザの属性名
//! 検証規則に依存する実行時の事実）、呼び出し元で再計算できない。そのため
//! [`KeyedListDom::sync_attrs`] の契約は「実際に達成できた属性の状態
//! （呼び出し後にライブ DOM が実際に持つ、予約属性 `data-key` を除く
//! 属性集合）を返す」とする。
//!
//! # 読み戻しの決定的正規化
//!
//! `sync_attrs` の読み戻しを `child.attributes()`（`NamedNodeMap`）の全列挙で
//! 実装すると、生の列挙順（新規属性は末尾追加）・属性名の小文字化により、
//! 全操作成功の正常系ですら `diff_keyed_items`（順序・大小文字に敏感な
//! `PartialEq`）が次回 view と不一致と判定し、`Update`
//! （`replace_item_children` を含む）が毎 tick 再発火して子ノードが再マウント
//! され続ける。[`crate::keyed_dom::WebSysKeyedDom::sync_attrs`] は戻り値の
//! **合成**を `new_attrs`/`old_attrs`（呼び出し元 [`apply_ops_with_items`]/
//! `sync_parent_attrs` が渡す vdom 側の表記）にある属性名の
//! `child.get_attribute(name)` 個別照会だけで行う（手順は
//! [`KeyedListDom::sync_attrs`] doc「決定的な正規化契約」参照）。
//! 全操作成功時は戻り値が `new_attrs` とバイト等価になり、失敗時のみ実際の
//! DOM 状態が反映される。[`ApplyOutcome::achieved_nodes`] がこの戻り値を
//! 反映した「達成 Node」全体をキーごとに保持し、[`compose_achieved_children`]
//! は in-place 更新（`sync_attrs` 経由）のキーについてこの実測値をそのまま
//! 使う（読み戻し値がポリシー拒否も実行時失敗も織り込み済みのため、
//! `sanitize_node_for_achieved` によるポリシー再計算は不要）。
//!
//! # 削除判定とライブ属性ドリフト
//!
//! **削除**（`remove_attribute` を呼ぶかどうかの判定）は `old_attrs`
//! （キャッシュされた直前の内容）だけを基準にしてはならない。SSR hydrate
//! 直後はサーバー側 HTML の属性がライブ DOM 上に存在する一方 `old_attrs`
//! には含まれない構成があり得（hydrate 由来のライブ属性ドリフト）、
//! `new_attrs` にも無いその属性が Update を何度適用しても除去されない。
//! [`crate::keyed_dom::WebSysKeyedDom::sync_attrs`] は削除**判定**にのみ
//! `child.attributes()`（`NamedNodeMap` 全列挙）を使い、値の取得・戻り値への
//! 格納は引き続き `get_attribute` の個別照会を経由する
//! （[`KeyedListDom::sync_attrs`] doc「削除判定の基準」参照）。
//!
//! 新規構築経路（`build_dom_node_with_namespace` が経由する `create_item`/
//! `replace_item_children` の新規子孫・タグ変更を伴う `replace_root`）は
//! 対象外: `set_attribute` の実行時失敗は `.ok()?` で要素構築全体を
//! `None` にする既存の fail-closed 契約（本モジュール doc「セキュリティ
//! 不変条件の引き継ぎ」参照）にそのまま含まれ、当該 op 自体が丸ごと
//! 未達成（`Insert` の `failed_inserts`・`replace_root` の失敗・
//! per-child diff の narrow fallback 失敗による段2 エスカレーション先
//! `replace_root` の失敗による `resync_required`・cache-miss forced 経路
//! （`old_children_for_diff` が `None`）専用の `replace_item_children`
//! 失敗による `stale_update_keys`）として扱われるため、達成 Node が
//! 「構築されなかった要素の属性」を含んでしまう余地が構造的に存在しない。
//!
//! # cache-miss フォールバックの達成契約
//!
//! [`crate::keyed_dom::apply_keyed_list`]（`fandhe-frontend-wasm-full` の
//! `Runtime` が「直前に反映済みの `Node`」キャッシュを持たない field へ
//! 使う cache-miss フォールバック経路）は、本モジュールの
//! [`apply_ops_with_items`]/[`compose_achieved_children`]/[`sync_parent_attrs`]
//! （with-previous 経路と共通の実装）へ処理を委譲し、戻り値は
//! [`crate::keyed_dom::KeyedListApplyResult`] である。キー列のみの
//! [`apply_ops`]（構造 op のみ実行し `Update`/属性同期を発行しない）の
//! `bool` を根拠に望ましい view 全体を確定させると、既存アイテムの内容・
//! 親要素のタグ/属性が未同期のまま「達成済み」として残り、恒久的に収束
//! しない。
//!
//! cache-miss 経路には本物の「直前に反映済みの `Node`」が無いため、
//! `old_items` として **ライブ DOM から読み出した現在のキー列**に
//! `Node::Text(String::new())` プレースホルダを割り当てたものを渡す
//! （`crate::keyed_dom::apply_keyed_list` 実装コメント参照）。
//! `new_items` はいずれも `keyed_list()` 契約により `Node::Element`
//! （`KeyedListError::NonElementItem` で保証済み）であり、`Node::Text` と
//! `Node::Element` は異なる enum variant のため `#[derive(PartialEq)]` の
//! 比較は常に不一致になる。したがって [`diff_keyed_items`] の第 3 パス
//! （内容比較付き `Update` 発行）は保持キー（新旧両方に存在するキー）
//! すべてに対して **必ず** `Update` を発行する（プレースホルダの中身に
//! 依存しない構造的な保証）。
//!
//! この強制 `Update` が [`apply_ops_with_items`] の既存ロジックへそのまま
//! 流れることで、cache-miss 経路でも with-previous 経路と同じ「実際に
//! DOM へ反映できた内容だけを達成 Node として確定する」保証が成立する。
//! ただし `old_tag_matches`（in-place 同期 vs `replace_root` の分岐）は
//! プレースホルダの `tag` に依存できない（プレースホルダ自身のタグは
//! 無意味な値のため、これを使うと保持キーが常に `replace_root`
//! （ノード同一性を破壊する全置換）へ落ちてしまい、`Move` のみで内容が
//! 変わらない典型ケースでもフォーカス・入力途中の値の保持という既存の
//! 設計不変条件を壊す）。この分岐は [`KeyedListDom::tag_name`]
//! （ライブ問い合わせ）を基準にすることでプレースホルダの精度に依存せず
//! 正しく判定できる（同メソッド doc 参照）。

use crate::keyed_diff::{diff_keyed_items, KeyedOp};
use crate::keyed_hash::{KeyedHashMap, KeyedHashSet, NestedFieldSet};
use std::borrow::Borrow;
// `diff_keys`（キー列のみの構造 diff）は `apply_ops`（`#[cfg(test)]`、
// 「本番非到達」doc 参照）専用の依存であるため import 自体も
// `#[cfg(test)]` にする（本番ビルドでの未使用 import 警告を避ける）。
#[cfg(test)]
use crate::keyed_diff::diff_keys;
use fandhe_frontend_core::keyed::template::ItemTemplate;
use fandhe_frontend_core::Node;

/// keyed list コンテナに対する DOM 操作を抽象化するトレイト。
///
/// メソッドは [`crate::keyed_dom`] が呼んでいた `web-sys` API と 1:1 対応
/// させてある（`first_element_child` / `next_element_sibling` /
/// `get_attribute(KEY_ATTR)` / ノード構築 / `insert_before` / `remove_child`）。
/// これにより「呼び出し回数」の意味が実 DOM 呼び出し回数と一致し、
/// [`apply_ops`] のコストテストが実ブラウザでの操作コストの代理指標として
/// 妥当になる。
pub(crate) trait KeyedListDom {
    /// 既存の子要素を指すハンドル（`web-sys` 実装では `web_sys::Element`）。
    type Handle: Clone;
    /// 新規構築した挿入用ノード（`web-sys` 実装では `web_sys::Node`）。
    type NewNode;

    /// コンテナの最初の子要素を返す（`Element::first_element_child`）。
    fn first_element_child(&mut self) -> Option<Self::Handle>;

    /// `child` の次の兄弟要素を返す（`Element::next_element_sibling`）。
    fn next_element_sibling(&mut self, child: &Self::Handle) -> Option<Self::Handle>;

    /// `child` の `data-key` 属性値を返す（`Element::get_attribute`）。
    fn item_key(&mut self, child: &Self::Handle) -> Option<String>;

    /// `index` 番目（0-origin）の子要素を返す（`insert_before`/`move_before`
    /// の参照ノード決定に使う。`index` が子要素数以上なら `None` = 末尾。
    ///
    /// **実装は「ブラウザの `HTMLCollection::item(index)` の計算量に依存
    /// しない」真の O(1)（あるいは全呼び出し合計で O(n)）を満たさなければ
    /// ならない**（`HTMLCollection` は
    /// live collection であり、`item(index)` が O(1) であることは WHATWG
    /// 仕様上保証されない。実装ごとに index アクセスのたびインデックスを
    /// 再構築するキャッシュ無効化戦略を取る可能性があり、単に「本トレイト
    /// メソッドの呼び出し回数が O(n)」であることは、その内部で実 DOM 側が
    /// 二乗コストになることを排除しない）。`web-sys` 実装
    /// （[`crate::keyed_dom::WebSysKeyedDom`]）は `first_element_child`/
    /// `next_element_sibling`（ブラウザが隣接ポインタで実装する、真に
    /// O(1) が保証された操作）による 1 度きりの sibling 走査で構築した
    /// `Vec` インデックスへの添字アクセスに解決することでこの契約を満たす
    /// （`index` 回の sibling 走査や `HtmlCollection::item(index)` 単体
    /// 呼び出しでは満たせない）。
    fn child_at(&mut self, index: usize) -> Option<Self::Handle>;

    /// `key` に対応する新規ノードを構築する。構築失敗（`RawHtml` 混入等）
    /// は `None`（呼び出し元は当該 `Insert` 1 件を丸ごと skip する、
    /// 本モジュール doc「セキュリティ不変条件の引き継ぎ」参照）。
    fn create_item(&mut self, key: &str) -> Option<Self::NewNode>;

    /// `items`（`start_index` から連続する新規ノード列、この順序のまま）を
    /// `reference`（`None` なら末尾）の直前へ**1 回の DOM 境界操作相当**で
    /// 挿入する（連続 Insert 区間 1 件あたり 1 回の JS 境界呼び出し）。
    ///
    /// # 契約
    ///
    /// - `items` は「新しい並びで `start_index` から連続する」新規ノード列
    ///   （[`apply_ops`] の連続 Insert 区間検出ロジック参照。区間中に
    ///   `create_item` が `None` を返した項目は含まれず、空なら呼ばない）。
    /// - 実装は全件を `reference` の直前へ**この順序のまま**挿入する
    ///   （`web-sys` 実装は `DocumentFragment` へ `append_child` して
    ///   `insert_before` を 1 回呼ぶ、
    ///   [`crate::keyed_dom::WebSysKeyedDom::insert_before_batch`] 参照）。
    /// - **既存ノードを `items` に混ぜてはならない**（fragment 経由で既存
    ///   ノードを移動すると現在の親から除去されフォーカス・入力途中の値が
    ///   失われるため。既存ノードの移動は [`KeyedListDom::move_before`] の
    ///   責務）。
    /// - `start_index`/各 `key` は、[`KeyedListDom::child_at`] の O(1) 契約を
    ///   満たす実装独自の索引（`web-sys` 実装ではハンドル `Vec`）の追随
    ///   更新に使う（[`Self::child_at`] doc 参照）。
    ///
    /// # 戻り値
    ///
    /// 実 DOM への `insert_before` が失敗した場合は `false` を返し、
    /// 呼び出し元（[`apply_ops`]/[`apply_ops_with_items`]）は当該区間を
    /// 未達成スロットとして扱う（`create_item` 失敗や `Move` 対象キー未検出
    /// と同じ「未達成 op」の枠組み、[`apply_ops`] doc「未達成スロットの
    /// index 補正」参照）。実装は失敗時に**内部の索引キャッシュを更新して
    /// はならない**（実 DOM へ反映されていないノードをキャッシュ上だけ
    /// 「挿入済み」とすると、以後の差分基準が実 DOM と恒久的に乖離する。
    /// `replace_root`/`replace_item_children` と同じ「キャッシュ更新は
    /// 完全成功時のみ」契約）。
    fn insert_before_batch(
        &mut self,
        start_index: usize,
        items: Vec<(String, Self::NewNode)>,
        reference: Option<&Self::Handle>,
    ) -> bool;

    /// 既存の `child`（キー `key`）を `reference`（`None` なら末尾）の直前
    /// の「新しい並びでの位置」`index` へ移動する（`Element::insert_before`
    /// の Move 用途。既存ノード参照を保持したまま移動することがフォーカス・
    /// 入力途中の値の保持に直結する、`keyed_diff` モジュール doc §5.3
    /// 参照）。`index`/`key` の用途は [`Self::insert_before`] と同じ。
    ///
    /// # 戻り値
    ///
    /// 実 DOM への `insert_before` が失敗した場合は `false` を返す。
    /// `move_before` は単一の `insert_before` 呼び出しのみで構成され、
    /// 失敗時は仕様上 DOM を一切変更しない（既存ノードの親子関係・兄弟順は
    /// 呼び出し前のまま）ため [`Self::insert_before_batch`]/
    /// [`crate::keyed_apply::RootReplaceDom`] のような多段ロールバックは
    /// 不要。実装は失敗時に内部の索引キャッシュ（並び順）を更新しては
    /// ならない（[`Self::insert_before_batch`] doc と同じ理由）。
    fn move_before(
        &mut self,
        index: usize,
        key: &str,
        child: &Self::Handle,
        reference: Option<&Self::Handle>,
    ) -> bool;

    /// `child`（キー `key`）をコンテナから取り除く（`Element::remove_child`）。
    ///
    /// # 戻り値
    ///
    /// 実 DOM への `remove_child` が失敗した場合は `false` を返す（`child`
    /// は実 DOM 上に残ったまま）。`remove_child` は単一 DOM 呼び出しのみで
    /// 構成され、失敗時は仕様上 DOM を一切変更しないためロールバックは
    /// 不要。
    ///
    /// # `key` 引数とキャッシュ追随更新
    ///
    /// 成功時、実装は内部の索引キャッシュから `key` 一致エントリを実 DOM
    /// への再問い合わせなしに特定して除去すること（`move_before` が `key`
    /// を受けて純 Vec 操作でキャッシュ追随更新するのと同じ、
    /// [`crate::keyed_dom::WebSysKeyedDom::move_before`] 参照）。キャッシュを
    /// 丸ごと無効化する実装は、[`Self::find_by_key`] が `Remove`/`Move`/
    /// `Update` の対象解決を共通で担う（同メソッド doc 参照）ため「Remove
    /// 件数 × リスト長」の再構築コストが積み上がり、全削除ワークロードで
    /// O(N²) になる。失敗時は DOM 無変更のためキャッシュも無変更のまま
    /// `false` を返す（キャッシュ上だけ「削除済み」として扱うと、以後の
    /// 差分基準が実 DOM と恒久的に乖離するため）。
    fn remove_child(&mut self, key: &str, child: &Self::Handle) -> bool;

    /// `child` の現在のタグ名を ASCII 小文字化して返す（`Element::tagName`
    /// 相当）。
    ///
    /// [`KeyedOp::Update`] のタグ一致判定（[`apply_ops_with_items`] 内
    /// `old_tag_matches`）はこのライブ問い合わせを基準とする（キャッシュ
    /// された旧 `Node` の `tag` フィールドを信用しない）。理由は本モジュール
    /// 冒頭 doc「cache-miss フォールバックの達成契約」参照: cache-miss
    /// フォールバック（[`crate::keyed_dom::apply_keyed_list`]）は本物の
    /// 直前内容を持たないため、`old_items` に「内容比較を強制的に不一致に
    /// する」プレースホルダを渡す（`Update` を必ず発行させるため）。この
    /// プレースホルダの `tag` フィールドはタグ一致判定の根拠として使えない
    /// （プレースホルダ自身のタグは無意味な値のため）。ライブタグへ問い
    /// 合わせることで、フォールバック経路でも「実際にタグが一致する
    /// 保持キーは in-place 更新（`sync_attrs`/`replace_item_children`、
    /// ノード同一性を維持）、タグが実際に異なる保持キーのみ `replace_root`
    /// （新規構築して差し替え）」という正しい枝分かれを、`old_items` の
    /// 精度に依存せず実現できる。with-previous 経路（`old_items` が本物の
    /// 直前内容を持つ）でも、キャッシュのドリフト（何らかの理由で
    /// キャッシュされた `tag` が実 DOM と食い違う場合）に対する自己修復
    /// として機能する。
    fn tag_name(&mut self, child: &Self::Handle) -> String;

    /// `child` の属性を `old_attrs`（直前に反映済みの、`reserved_attr` を
    /// 除く属性集合）から `new_attrs`（同じく `reserved_attr` を除く新しい
    /// 属性集合）へ同期する（[`KeyedOp::Update`] 適用の一部）。
    /// `reserved_attr` は呼び出し元の文脈で改変させない予約属性名
    /// （子アイテムなら `data-key`、`crate::keyed_apply::sync_parent_attrs`
    /// 経由の親要素なら `data-bind-list`）で、`old_attrs`/`new_attrs` には
    /// 呼び出し元が既に含めない契約（多層防御として実装側でも明示的に
    /// 除外する）。URL スキーム・イベントハンドラ属性の検証は
    /// [`crate::build_dom_node`] と同一の述語を `web-sys`
    /// アダプタが共有して行う（本トレイトのモジュール doc 参照）。
    ///
    /// # 削除判定の基準
    ///
    /// 削除対象は `old_attrs`（キャッシュされた直前の内容）だけを基準に
    /// してはならない。SSR hydrate 直後はサーバー側 HTML に含まれる属性が
    /// ライブ DOM 上に存在する一方、クライアント側の `old_attrs`
    /// キャッシュ（`keyed_list_cache` の初期シード）にはその属性が
    /// 含まれない構成があり得る（hydrate 由来のライブ属性ドリフト）。
    /// `old_attrs` のみを削除判定に使うと、`new_attrs` にも存在しないその
    /// 属性が Update を何度適用しても永遠に除去されない。実装は
    /// **ライブ要素の実属性列挙**（`Element::attributes()`/`NamedNodeMap`）
    /// を削除候補の決定に使い、`reserved_attr` と `new_attrs` に存在する
    /// 名前を除いた全ての実属性を削除対象とすること（`old_attrs` は削除
    /// 判定には使わない。以下「決定的な正規化契約」の順序決定にのみ使う）。
    ///
    /// 属性名の一致判定は ASCII 大文字小文字を区別しない
    /// （`str::eq_ignore_ascii_case`）で行う: HTML 文書の属性名はライブ DOM
    /// 上で小文字化されて列挙されるため、`new_attrs` が大文字を含む表記
    /// （例: `"Class"`）だと単純な `==` 比較では常に不一致となり、既存
    /// 属性が誤って削除候補になってしまう（destructive: 削除後の再設定が
    /// ポリシー拒否で skip されると属性が消失したままになる）。
    ///
    /// # 戻り値
    ///
    /// 呼び出し後にライブ DOM が実際に持つ、`reserved_attr` を除く属性
    /// 集合を返す。ポリシー拒否（検証不通過で書き込みを skip）・実行時
    /// 失敗（`setAttribute`/`removeAttribute` の `Err`、不正な属性名等）の
    /// いずれによる未達成も、この戻り値には「実際に DOM に残っている
    /// 状態」として正確に反映されていること（本トレイトのモジュール doc
    /// 「`sync_attrs` の実行時失敗と「達成 Node」の整合」参照）。
    ///
    /// **決定的な正規化契約**: 戻り値の**合成**自体は `child.attributes()`
    /// （`NamedNodeMap`）の生の列挙順・大小文字表記を使わず、個別照会
    /// （`get_attribute`）のみに基づく（削除**判定**にライブ列挙を使うことと
    /// 矛盾しない: 列挙は「削除すべき名前の集合」を決めるためだけに使い、
    /// 値の取得・戻り値への格納は必ず `get_attribute` を経由する）。
    /// `NamedNodeMap` は (a) 新規追加した属性を末尾へ追加するため
    /// `new_attrs` の順序と一致する保証がなく、(b) HTML 文書の属性名は
    /// 小文字化されるため `new_attrs` が大文字を含む表記だと一致しない。
    /// そのまま返すと、全書き込み成功の正常系ですら次回 `diff_keyed_items`
    /// （順序・大小文字に敏感な `PartialEq`）が不一致と判定し、`Update` が
    /// 毎 tick 再発火して子ノードが再マウントされ続ける。実装は次の手順で
    /// 決定的に合成すること:
    ///
    /// 1. `new_attrs` の順序で各エントリ `(name, value)` について
    ///    `child.get_attribute(name)`（個別照会）を呼ぶ。実値が `value` と
    ///    一致すれば `(name, value)`（`new_attrs` 側の表記のまま）を採用
    ///    し、異なれば `(name, 実値)` を採用する。実値が存在しない
    ///    （未追加・削除済み）場合はこのエントリを戻り値から除外する。
    /// 2. 削除候補（ライブ列挙から `reserved_attr`・`new_attrs` 側の名前を
    ///    除いたもの）のうち、`child.get_attribute(name)` が値を返す場合
    ///    （削除が実行時に失敗し DOM に残存している場合）は実値を末尾へ
    ///    追加する。順序は `old_attrs` に同名エントリがあるものを
    ///    `old_attrs` の順序で先に並べ（全操作成功時は削除候補が空になり
    ///    この節は素通りするため、正常系の順序・バイト等価性は変わらない）、
    ///    `old_attrs` に無いもの（hydrate 由来のライブ専用属性）は残りを
    ///    ライブ列挙順で末尾に追加する。
    ///
    /// この手順により、全操作が成功した正常系では戻り値が `new_attrs` と
    /// 完全にバイト等価（順序・大小文字とも）になり、失敗系（ポリシー
    /// 拒否・実行時失敗）・hydrate ドリフト系（削除成功時は単に戻り値に
    /// 現れない）でのみ実際の DOM 状態が反映される。
    ///
    /// # 同値属性のスキップ許容
    ///
    /// 実装は `new_attrs` の各エントリについて、`old_attrs` に
    /// 名前（ASCII 大小文字非区別）・値（バイト厳密）とも一致するエントリ
    /// が存在する場合、`set_attribute` 相当の物理書き込みを省略してよい
    /// （wasm→JS 境界呼び出しの削減。判定述語は
    /// [`crate::keyed_apply::attr_value_unchanged`]）。省略は「書き込みを
    /// 一切行わない」判定に限られ、削除判定・URL スキーム/イベント
    /// ハンドラ検証・読み戻しによる決定的正規化のいずれの契約も変えない
    /// （書き込まないため検証バイパスにはならない）。この省略があっても
    /// 上記の戻り値契約（正常系でのバイト等価性・失敗時の実 DOM 反映）は
    /// 不変のまま成立しなければならない。**イベントハンドラ属性・URL
    /// 属性・`srcset` の 3 カテゴリはこのスキップ許容の対象外**とする:
    /// `old_attrs` キャッシュは直前 tick の読み戻し値でしかなく、外部
    /// コードによる直接 `setAttribute` 等でライブ DOM の現在値がキャッシュ・
    /// 新 view の値と無関係にドリフトし得る。これら 3 カテゴリで同値判定
    /// のみを根拠にスキップすると、危険なライブ値（`javascript:` スキーム
    /// 等）が検証・修復されないまま少なくとも次 tick まで残存する（REQ-1
    /// 既定エスケープの弱体化）。実装は毎 tick これら 3 カテゴリを検証・
    /// 書き込み経路へ通し、安全な場合は安全値を書き戻して同一 tick で
    /// 自己修復する。
    fn sync_attrs(
        &mut self,
        child: &Self::Handle,
        reserved_attr: &str,
        old_attrs: &[(String, String)],
        new_attrs: &[(String, String)],
    ) -> Vec<(String, String)>;

    /// `child` の子ノード列を `new_children`（`fandhe_frontend_core::Node`
    /// 列）へ差し替える（[`KeyedOp::Update`] 適用の一部）。
    ///
    /// 実装は新しい子ノード列を**先に構築**し、`RawHtml` 混入等で構築に
    /// 失敗した場合はライブ DOM を一切変更せず `false` を返す
    /// （本モジュール doc「Update op の DOM 適用」参照）。構築が全て
    /// 成功した場合のみ既存の子を除去し新しい子を追加して `true` を返す。
    fn replace_item_children(&mut self, child: &Self::Handle, new_children: &[Node]) -> bool;

    /// `key` に対応する既存要素の「現在位置（0-origin）とハンドル」を解決
    /// する（[`KeyedOp::Remove`]/[`KeyedOp::Move`]/[`KeyedOp::Update`] 共通の
    /// 対象解決）。
    ///
    /// 毎回 `first_element_child`/`next_element_sibling`/`item_key` で
    /// sibling 走査して解決すると、「op 件数 × リスト長」に比例する実 DOM
    /// 呼び出しとなり、全削除ワークロードで O(N²) になる。本メソッドで
    /// `Remove`/`Move`/`Update` のいずれも [`Self::child_at`] と同じ索引・
    /// 線形走査で解決し、O(n) 相当の契約を一貫して満たす。
    ///
    /// 実装は [`Self::child_at`] と同様に初回呼び出しでのみ実 DOM を走査し、
    /// 以降は実 DOM 呼び出しを伴わない索引・線形走査で解決すること
    /// （`web-sys` 実装 [`crate::keyed_dom::WebSysKeyedDom`] は `child_at` と
    /// 同じ `children` キャッシュを共有する）。戻り値の位置は呼び出し元
    /// （[`apply_ops_with_items`]）が [`Self::move_before`] の「既に正位置」
    /// 判定（`pos == adjusted` のときのみ `move_before` 呼び出し自体を省略
    /// する。`pos < adjusted` は目標順への不到達を示す不変条件違反として
    /// `resync_required` を立てる）
    /// に使う。
    fn find_by_key(&mut self, key: &str) -> Option<(usize, Self::Handle)>;

    /// [`Self::find_by_key`] の走査開始位置の手がかり付き版（`from` は直前に
    /// 解決した位置の次）。キーが一意である前提で `find_by_key` と等価
    /// （実 DOM 側に同じキーが重複している場合は `from` 以降の出現を返し
    /// うる）。既定は委譲のみ。
    fn find_by_key_from(&mut self, key: &str, _from: usize) -> Option<(usize, Self::Handle)> {
        self.find_by_key(key)
    }

    /// `old`（キー `key` の既存要素）を `new`（[`Self::create_item`] が
    /// 構築済みの新規ノード）へ置き換える（[`KeyedOp::Update`] のうち
    /// **ルート要素のタグ自体が変わる**ケース専用）。
    ///
    /// [`Self::sync_attrs`]/[`Self::replace_item_children`]（「浅い
    /// in-place 更新」）はルート要素自体の DOM ノード同一性維持を前提と
    /// するが、タグ自体が変わる場合は `Element.tagName` が不変（DOM 標準
    /// 仕様）のためノード同一性を維持したままの更新が原理的に不可能
    /// （`setAttribute` でタグ名は変更できない）。この場合は `Insert` と
    /// 同様に新規ノードを構築してから `old` の位置へ差し替える（`old` を
    /// 直前の参照点として使うため index 解決は不要）。
    ///
    /// # 戻り値と部分失敗時の契約
    ///
    /// 実装は `new` を `old` の直前へ挿入したうえで `old` を取り除くこと
    /// （順序を保ったまま置き換える、2 回の web-sys 呼び出し）。いずれも
    /// 失敗しうる呼び出しであり、`Result` を検査せず盲目的に進めると
    /// 「挿入失敗後も旧要素だけ削除してしまい当該キーが消滅する」「挿入
    /// 成功後の削除失敗で同一キー要素が重複する」といった部分適用が
    /// 起こりうる（`docs/design/keyed-update-op-design.md` §6 不変条件 6
    /// と同じ構造的原子性の要求、[`crate::keyed_dom::exchange_children`]
    /// と同じ流儀）:
    ///
    /// - `new` の挿入自体が失敗した場合: ライブ DOM には何も変更されて
    ///   いない（DOM 標準上 `insertBefore` 失敗時は no-op）ため、`old` に
    ///   一切触れず `false` を返す。
    /// - `new` の挿入は成功したが `old` の除去が失敗した場合: 挿入した
    ///   `new` を取り除いて挿入前の状態へロールバックしてから `false` を
    ///   返す。ロールバック自体（`new` の除去）が失敗する残余リスクは
    ///   固定英語文言の警告ログで示し（設計書 §6 不変条件 6「残る有限の
    ///   リスク」）、`unwrap()`/`panic!` は使わずベストエフォートで処理を
    ///   継続する。
    /// - 完全に成功した場合のみ `true` を返す。
    ///
    /// `children` キャッシュ等の索引更新は完全成功時（`true` を返す場合）
    /// のみ行うこと。呼び出し元（[`apply_ops_with_items`]）は `false` の
    /// 場合 `resync_required` を立て、次回はライブ DOM を直接読み出す
    /// 構造フォールバックへ委ねる。
    fn replace_root(&mut self, old: &Self::Handle, key: &str, new: Self::NewNode) -> bool;

    /// コンテナの全子ノードを 1 回の DOM 境界操作相当で取り除く。
    ///
    /// # 用途
    ///
    /// [`apply_ops_with_items`] は「全キー削除（保持キー 0 件）」を検出した
    /// 場合、[`diff_keyed_items`] が発行する `Remove` op を 1 件ずつ
    /// [`Self::remove_child`] で処理する代わりに本メソッドを 1 回だけ呼ぶ
    /// （1,000 行全削除で web-sys/JS 境界呼び出しが O(N) になる問題を O(1)
    /// 相当にする）。`web-sys`
    /// 実装（[`crate::keyed_dom::WebSysKeyedDom`]）は `Node::textContent`
    /// への `None` 代入 1 回で実装する（lit / vue / js-framework-benchmark
    /// 上位実装と同型の定石）。
    ///
    /// # 契約
    ///
    /// - コンテナ直下の**全子ノード**（`data-key` を持たない迷子ノード・
    ///   テキストノードを含む）を除去する。コンテナ直下は keyed アイテムの
    ///   みという既存契約下では、目標状態（空リスト）への安全側の収束で
    ///   ある（`Remove` を 1 件ずつ適用した場合と異なり keyed アイテム以外
    ///   も一掃するが、これは意図的な単純化であり劣化ではない）。
    /// - 戻り値 `false` は削除が完全には終わらなかったことを示す（部分
    ///   削除で中断した可能性がある）。この場合呼び出し元は
    ///   `resync_required` を立てて構造フォールバックへ委ね、内部索引
    ///   キャッシュ（`web-sys` 実装の `children`）を「空」として確定しては
    ///   ならない（[`Self::remove_child`]・[`Self::insert_before_batch`]
    ///   と同じ「キャッシュ更新は完全成功時のみ」契約）。
    /// - **既定実装は設けない**: [`Self::first_element_child`]/
    ///   [`Self::remove_child`] は要素のみを走査する API であり、これらだけを
    ///   使う per-item フォールバックをトレイトの既定実装として提供すると、
    ///   要素間のテキストノードや要素を持たないテキストのみのコンテナを
    ///   削除し損ねたまま `true` を返してしまい、上記「全子ノード」契約に
    ///   反する（本番実装 [`crate::keyed_dom::WebSysKeyedDom`] は
    ///   `textContent` 代入でこの問題を構造的に回避しているため直ちには
    ///   顕在化しないが、将来本メソッドをオーバーライドせずに
    ///   `KeyedListDom` を実装した場合に達成済みと誤認される潜在バグになる）。
    ///   per-item フォールバックを選ぶ実装は、要素以外のノードも別途除去
    ///   してから `true` を返すこと（native テストのモック `DefaultClearDom`
    ///   はこの「per-item フォールバックでも全ノード除去を満たす」実装例を
    ///   示す）。
    fn clear_children(&mut self) -> bool;

    /// 連続 Insert 区間（同型テンプレート成立時）を一括構築する。
    ///
    /// `items[0]` を [`Self::create_item`] 相当の手段で detached 構築した
    /// うえでプロトタイプとし、`items[1..]` は `cloneNode(true)` 相当の
    /// 複製 1 回 + `template.text_paths()`（`fandhe_frontend_core::keyed::
    /// template`）が示す束縛点への Text 値書き込み・ルートの `data-key`
    /// 更新のみで構築することを想定する（`innerHTML`/`insertAdjacentHTML`
    /// は使わない、`web-sys` 実装 [`crate::keyed_dom::WebSysKeyedDom`]
    /// doc「行プロトタイプ clone 経路」参照）。
    ///
    /// # 契約
    ///
    /// - `items` は `derive_item_template` が同型と判定した `(key, &Node)`
    ///   列（呼び出し元 [`apply_ops_with_items`] が解決済み）。長さ 2 以上
    ///   のみを渡す契約（区間長 1 では呼ばない、[`apply_ops_with_items`]
    ///   の呼び出し箇所参照）。
    /// - 戻り値 `Some` の場合、`items` と同順・同数の `(key, Self::NewNode)`
    ///   列を返す。途中で構築・複製・束縛点書き込みのいずれかが失敗した
    ///   場合は部分結果を返さず必ず `None` にする（区間全体を呼び出し元が
    ///   [`Self::create_item`] による個別生成へフォールバックする、
    ///   `None` = 本経路を使えない/途中で失敗した）。
    /// - `None` を返す場合、実 DOM への副作用は一切残さないこと（本メソッド
    ///   が構築するノードはすべて detached のまま破棄可能でなければ
    ///   ならない。呼び出し元は `None` を「実 DOM は無傷」の前提で個別
    ///   生成へフォールバックする）。
    ///
    /// # 既定実装（安全側の `None`）
    ///
    /// 既定実装は常に `None`（＝本経路非対応）を返す。[`Self::clear_children`]
    /// と異なり、既定 `None` は「呼び出し元が個別生成へフォールバックする」
    /// fail-safe な方向であるため、既存の native モック（`CountingDom` 等）
    /// はこのメソッドを実装しなくても既存の意味論のまま通る。`web-sys`
    /// 実装（[`crate::keyed_dom::WebSysKeyedDom`]）の実装忘れは browser
    /// テストの境界呼び出しカウンタ（`crates/wasm-client/src/keyed_dom.rs`
    /// のテスト参照）が検知する。
    fn create_items_from_template(
        &mut self,
        template: &ItemTemplate,
        items: &[(&str, &Node)],
    ) -> Option<Vec<(String, Self::NewNode)>> {
        let _ = (template, items);
        None
    }
}

/// `(属性名, 属性値)` 列（`diff_children` 内の型複雑度
/// 抑制用エイリアス）。
type AttrList = Vec<(String, String)>;

/// [`ChildNodeDom::child_kind`] の戻り値（設計 §3.2a）。
///
/// keyed list アイテムの子孫を「達成 Node キャッシュが表現できる種別
/// （`Node::Text`/`Node::Element`）」と一致するかどうかで分類する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChildNodeKind {
    /// テキストノード（`Node::Text` に対応）。
    Text,
    /// 要素ノード（`Node::Element` に対応）。
    Element,
    /// hydrate 後に残存するコメントノード・外部コード挿入の CDATA・
    /// processing instruction 等、`Text`/`Element` のいずれにも該当しない
    /// 種別。誤って `Text`/`Element` へ分類してはならない
    /// （[`ChildNodeDom::child_kind`] doc 参照）。
    Other,
}

/// keyed list アイテムの子孫（Text ノード・任意深さの Element ノード）へ
/// 到達するための走査手段を抽象化するトレイト（設計
/// §3.2a、`KeyedOp::Update` 適用の最小差分化）。
///
/// [`KeyedListDom`] はキー付きアイテムの**ルート要素**を解決した後に呼ぶ
/// API 群（`sync_attrs`/`replace_item_children`/`tag_name` はいずれも
/// `&Self::Handle` を取る汎用 Element ハンドル API）であり、子孫の Text
/// ノード・任意深さの Element ノードへ実際に到達する走査手段そのものは
/// 持たない。本トレイトはその走査手段のみを追加する別トレイト
/// （既存 `KeyedListDom` のメソッド・シグネチャは 1 つも変更しない）。
///
/// per-child diff（[`diff_children`]）は、この列挙結果への**位置
/// （インデックス）アクセスのみ**を使う（探索を行わない不変条件を
/// ハンドル取得層でも保つ）。
pub(crate) trait ChildNodeDom: KeyedListDom {
    /// DOM 上の子ノード 1 個（Text または Element のいずれか）を指す
    /// ハンドル型（`web-sys` 実装では `web_sys::Node`）。
    type ChildHandle: Clone;

    /// 子ノード列への live な参照（`web-sys` 実装では `NodeList`）。
    /// スナップショットではなく、読み出しのたびに現在の DOM を反映すること。
    type ChildList;

    /// `parent`（アイテムルートでも、per-child diff で降りた任意深さの
    /// Element でも同じ [`KeyedListDom::Handle`] を再利用する）直下の
    /// 子ノード列への live 参照を得る（`Node::childNodes` 相当、1 スコープ 1 回）。
    fn child_list(&mut self, parent: &Self::Handle) -> Self::ChildList;

    /// live 参照の現在の長さ（書き込み単位ごとに読み直す）。
    fn child_list_len(&mut self, list: &Self::ChildList) -> usize;

    /// live 参照の `index` 番目のノード（書き込み単位ごとに読み直す）。
    fn child_list_item(
        &mut self,
        list: &Self::ChildList,
        index: usize,
    ) -> Option<Self::ChildHandle>;

    /// `node` の種別を判定する（`Node::nodeType` 相当。[`check_child`] からのみ
    /// 呼ぶ）。`Text`/`Element` のいずれにも該当しないノードは `Other` を返す
    /// こと（誤分類・`unreachable!()`/`panic!()` のいずれも禁止、
    /// [`ChildNodeKind`] doc 参照）。
    fn child_kind(&mut self, node: &Self::ChildHandle) -> ChildNodeKind;

    /// `node.kind()` が `Element` の場合のみ `Some` を返し、
    /// [`KeyedListDom::Handle`]（`sync_attrs`/`replace_item_children`/
    /// `tag_name`/[`Self::child_list`] への再入力）として使えるハンドルへ
    /// 変換する。種別は検証済みの値を使い、`nodeType` を読み直さない。
    fn as_element(&mut self, node: &CheckedChild<Self::ChildHandle>) -> Option<Self::Handle>;

    /// `node.kind()` が `Text` の場合の `CharacterData.data` への代入
    /// （`set_data` 本体）。Text 以外、または失敗した場合は `false`。
    fn set_text_data(&mut self, node: &CheckedChild<Self::ChildHandle>, value: &str) -> bool;

    /// `node.kind()` が `Text` の場合の `CharacterData.data` の読み取り
    /// 専用参照（ライブ観測とキャッシュ前提の整合チェック専用、
    /// [`diff_children`] doc 参照。適用計画の分岐条件には使わない）。
    /// Text 以外は空文字列。
    fn text_data(&mut self, node: &CheckedChild<Self::ChildHandle>) -> String;
}

/// [`check_child`] で種別を 1 回だけ読んだ子ハンドル。`nodeType` は生成後に
/// 変わらないため、同じハンドルの種別はこの値を持ち回り読み直さない。
/// 構築経路は [`check_child`] のみ。
pub(crate) struct CheckedChild<H> {
    handle: H,
    kind: ChildNodeKind,
}

impl<H> CheckedChild<H> {
    /// 検証済みのハンドル。
    pub(crate) fn handle(&self) -> &H {
        &self.handle
    }

    /// 検証済みの種別。
    pub(crate) fn kind(&self) -> ChildNodeKind {
        self.kind
    }
}

/// `node` の種別を [`ChildNodeDom::child_kind`] で 1 回だけ読み、
/// [`CheckedChild`] にして返す。
pub(crate) fn check_child<D: ChildNodeDom>(
    dom: &mut D,
    node: D::ChildHandle,
) -> CheckedChild<D::ChildHandle> {
    let kind = dom.child_kind(&node);
    CheckedChild { handle: node, kind }
}

/// [`diff_children`] の 1 スコープ（アイテムルートまたは子孫 Element）への
/// 適用結果（設計 §3.2/§6）。
pub(crate) enum ChildDiffResult {
    /// 全単位が同値スキップまたは書き込み成功。達成子ノード列を返す。
    Ok(Vec<Node>),
    /// (A) narrow fallback（[`KeyedListDom::replace_item_children`]）自体の
    /// 実行時失敗、または (B) 書き込み失敗（`set_text_data` が `false`）、
    /// または子孫がネストした binding ルート（`data-bind-list`）の値が
    /// 新旧で相違するケース（`docs/design/keyed-item-minimal-update-design.md`
    /// §3.2 規則 3）。呼び出し元（`apply_ops_with_items`）はこれを受けて
    /// 設計書 §6.2 段1→段2 のエスカレーション契約に従い、タグが一致して
    /// いても `create_item` + `replace_root` によるアイテム丸ごとの
    /// 差し替え（段2）へ直行する（`stale_update_keys` への据え置きは
    /// per-child diff 駆動の経路の終端としては使われない、§6.2
    /// 末尾参照）。
    Failed,
}

/// `old_children`（達成 Node キャッシュ由来の旧子ノード列）と
/// `new_children`（新しい view の子ノード列）を位置対応で比較し、
/// Text の `set_data` 直接代入・Element の `sync_attrs` による最小差分
/// 更新を試みる
/// （`docs/design/keyed-item-minimal-update-design.md` §3.2/§3.2a/§6）。
///
/// # 適用規則（設計書 §3.2）
///
/// 1. 子数が一致し、かつ各位置の新旧ノードが同種（Text↔Text または
///    Element↔Element かつ同タグ）である場合のみ per-child 規則を適用
///    する。1 箇所でも崩れていれば、このスコープ（`scope`）へ narrow
///    （子ノード列のみを対象とする） detached 構築 + 交換フォールバック
///    （[`KeyedListDom::replace_item_children`]）を試みる。
/// 2. Text↔Text は値が同値なら `set_text_data` を省くが、`live_check_text` による
///    ライブ検証は常に行う。検証に失敗したら narrow fallback へ委ねる。値が不一致なら検証後に
///    `set_text_data` を 1 回呼ぶ。
/// 3. Element↔同タグ Element は `sync_attrs`（既存の属性検証規則を再利用、
///    規則を複製しない）を呼んだうえで、同じ規則を子ノード列へ再帰
///    適用する。属性が同値でも `sync_attrs` は呼ぶ（ライブ側の余分な危険属性の除去）。
///    `sync_attrs` の戻り値が「ポリシー拒否を除いた期待
///    achieved 集合」（[`attrs_write_achieved`]、設計書 §3.2「(B) 書き込み
///    失敗」）と一致しない場合、この Element 自身への narrow fallback は
///    試みず（Element 自身の子ノード列交換では属性に触れられないため）、
///    子ノード列への再帰を開始せず直ちに [`ChildDiffResult::Failed`] を
///    返す。この判定はアイテム**ルート**要素自身の属性同期
///    （`apply_ops_with_items` が本関数呼び出し前に別途行う既存の
///    `sync_attrs` 呼び出し）には適用されない（本関数 `diff_children` が
///    扱うのは常に「ある要素の**子ノード列**」であり、ルート要素自身は
///    呼び出し元の対象。ルート属性書き込み失敗時の挙動は既存の
///    `compose_achieved_children` 契約のまま、スコープ境界の明記）。
///
/// # ライブ観測とキャッシュ前提の整合チェック（設計書 §3.2a）
///
/// 各書き込み単位（`set_text_data`・`sync_attrs`）を実際に開始する
/// **直前**に、live な子リスト（[`ChildNodeDom::child_list`]、スコープごと
/// 1 回取得）の長さと対象位置を読み直し、対象スコープの
/// 子数・対象位置の種別・タグ（Element）・Text 値がキャッシュ前提と一致
/// することを検証する（stale ハンドル対策。種別はハンドルごとに 1 回だけ読む）。乖離があればこのスコープを
/// narrow fallback へフォールバックする。同値の Text も実テキストまで検証する
/// （Element は同値でも `sync_attrs` を通す、設計書 §6.6）。
///
/// # ネストした binding ルートの扱い（設計書 §3.2 規則 3）
///
/// 子孫が `data-bind-list`（[`fandhe_frontend_core::keyed::BIND_LIST_ATTR`]）
/// を持つ Element（ネスト keyed list のルート）である場合、旧新の値が
/// 一致する限り `data-bind-list` を予約属性として扱い `sync_attrs` の
/// 比較・書き換え対象から除外する。旧新の値が相違する場合は binding
/// identity の構造変更であり、`ChildDiffResult::Failed` を返す（narrow
/// fallback では対象 Element 自身の属性を変更できないため、単なる属性値
/// 更新としては扱えない。呼び出し元はこれを受けてアイテム丸ごとの
/// 差し替え、設計書 §6.2 段2 へ直行する）。
///
/// # `nested_fields` への記録
///
/// narrow fallback が成功したスコープでは、破棄される旧部分木・新規構築
/// される新部分木の**両方**に含まれる別 field の keyed list マーカー
/// （[`collect_nested_bind_list_fields`]）をこの集合へ追加する（新側のみ
/// だと、旧側にのみ存在した field〔ネスト keyed list 自体が削除された等〕
/// の `Runtime::keyed_list_cache` エントリが破棄済み DOM を指したまま
/// 残置される）。
///
/// per-child 規則のみで完結したスコープ（既存 DOM ノードの参照が保持され
/// たまま値のみが変わる）でも、`is_bind_root` な Element（ネスト keyed
/// list のルート、`data-bind-list` の旧新値が一致するため per-child 規則を
/// 適用したもの）を経由して子孫のライブ DOM が実際に書き換わった場合は、
/// その field 自身をこの集合へ追加する（[`diff_children_core`] 内
/// `is_bind_root` 分岐参照）。「実際に書き換わった」の判定は次の 2 signal の
/// OR とする（[`diff_children_core`] doc「存在理由」参照）:
/// 1. `old_kids != new_kids`〔`Node` の構造的 `PartialEq`〕— 旧新の
///    `Node` 表現上、内容が実際に変わった場合。
/// 2. 子孫のどこかで narrow fallback（子ノード列丸ごと破棄・再構築）が
///    発火した場合 — `old_kids == new_kids`（`Node` 表現上は同一）でも、
///    ライブ DOM が外部要因で乖離しており `live_check_text`/
///    `live_check_element` が narrow fallback へ倒れることがあるため、
///    値比較だけでは検知できない。
///
/// この書き換えは当該 field 自身の `Runtime::keyed_list_cache` を経由
/// しない直接 DOM 操作であるため、次回その field を更新する際のキャッシュ
/// 基準がライブ DOM と乖離する。一方、上記いずれの signal も発生しない
/// （内容が完全に同一かつライブ DOM も乖離していない）場合は per-child
/// 規則がこのスコープ配下で 1 件も書き込みを行わない（設計書 §6.3.2
/// 規則 2）ため追加しない（`dom_mutated`〔下記〕は旧新が同一でも
/// 全 Element で `sync_attrs` が試行されて立つため、「内容が変わったか」の
/// 判定には使えない）。
///
/// # `dom_mutated` への記録
///
/// ライブ DOM への書き込み操作（`set_text_data`/`sync_attrs`/
/// `replace_item_children`）を**試行した時点**（成功不問）で `true` に
/// する（`ApplyOutcome::dom_mutated` doc 参照。読み出し専用の
/// `child_list`/`child_list_len`/`child_list_item`/`child_kind`/`as_element`/
/// `text_data`/`tag_name` は
/// 含めない）。
pub(crate) fn diff_children<D: ChildNodeDom>(
    dom: &mut D,
    scope: &D::Handle,
    old_children: &[Node],
    new_children: &[Node],
    dom_mutated: &mut bool,
    nested_fields: &mut NestedFieldSet,
) -> ChildDiffResult {
    // 呼び出し元は「narrow fallback がどこかで発火したか」を知る必要が
    // ないため使い捨てのローカル値を渡す（`diff_children_core` doc
    // 参照）。この情報が必要な唯一の呼び出し元（`is_bind_root` 分岐、
    // 上記本関数内の再帰呼び出し）は `diff_children_core` を直接呼ぶ。
    let mut discarded_rebuilt_via_narrow_fallback = false;
    diff_children_core(
        dom,
        scope,
        old_children,
        new_children,
        dom_mutated,
        nested_fields,
        &mut discarded_rebuilt_via_narrow_fallback,
    )
}

/// [`diff_children`] の実装本体。`rebuilt_via_narrow_fallback` は
/// `scope` 配下（このスコープ自身とその子孫全体、再帰の末端まで含む）で
/// [`narrow_fallback`] が 1 回でも発火したかを呼び出し元へ伝える追加の
/// out パラメータで、[`narrow_fallback`] 呼び出し・自己再帰呼び出しの
/// いずれでも常に「そのまま」（値を握り潰さず）伝播する。
///
/// # 存在理由
///
/// ネスト binding ルート（`is_bind_root`）が per-child 規則のみで完結
/// したかどうかの判定に `old_kids != new_kids`（`Node` の構造的
/// `PartialEq`）だけを使うと、旧新の `Node` 表現上は同一でもライブ DOM
/// が外部要因で乖離しているケース（`live_check_text`/`live_check_element`
/// が不一致を検出し `narrow_fallback` へ倒れるケース）を見逃す:
/// `narrow_fallback` は対象スコープの子ノード列を丸ごと破棄・再構築する
/// ため、配下の別 field の `Runtime::keyed_list_cache` エントリは無効化が
/// 必要なのに値比較だけでは検知できない。`dom_mutated` は使えない:
/// 旧新が同一でも全 Element で `sync_attrs` が試行されて `true` に
/// なるため、「内容が実際に変わったか」を判別できない。narrow fallback は構造不一致・ライブ観測
/// 不一致でのみ発火する疎な signal であり、ゲート条件として安全に使える。
#[allow(clippy::too_many_arguments)]
fn diff_children_core<D: ChildNodeDom>(
    dom: &mut D,
    scope: &D::Handle,
    old_children: &[Node],
    new_children: &[Node],
    dom_mutated: &mut bool,
    nested_fields: &mut NestedFieldSet,
    rebuilt_via_narrow_fallback: &mut bool,
) -> ChildDiffResult {
    if !same_shape(old_children, new_children) {
        return narrow_fallback(
            dom,
            scope,
            old_children,
            new_children,
            dom_mutated,
            nested_fields,
            rebuilt_via_narrow_fallback,
        );
    }

    let expected_len = old_children.len();
    // 最初の書き込み単位で遅延取得し、以降は live 参照として使い回す。
    let mut list: Option<D::ChildList> = None;
    let mut achieved = Vec::with_capacity(new_children.len());
    for (i, (old_child, new_child)) in old_children.iter().zip(new_children.iter()).enumerate() {
        match (old_child, new_child) {
            (Node::Text(old_text), Node::Text(new_text)) => {
                if old_text == new_text {
                    // 同値でも `live_check_text` でライブ DOM（期待長・Text・
                    // 実テキストが `old_text` と一致）を検証し、乖離は
                    // narrow fallback で修復する。一致なら書き込みは不要。
                    let Some(_handle) =
                        live_check_text(dom, &mut list, scope, expected_len, i, old_text)
                    else {
                        return narrow_fallback(
                            dom,
                            scope,
                            old_children,
                            new_children,
                            dom_mutated,
                            nested_fields,
                            rebuilt_via_narrow_fallback,
                        );
                    };
                    achieved.push(Node::Text(new_text.clone()));
                    continue;
                }
                let Some(handle) =
                    live_check_text(dom, &mut list, scope, expected_len, i, old_text)
                else {
                    return narrow_fallback(
                        dom,
                        scope,
                        old_children,
                        new_children,
                        dom_mutated,
                        nested_fields,
                        rebuilt_via_narrow_fallback,
                    );
                };
                *dom_mutated = true;
                if !dom.set_text_data(&handle, new_text) {
                    return ChildDiffResult::Failed;
                }
                achieved.push(Node::Text(new_text.clone()));
            }
            (
                Node::Element {
                    tag: old_tag,
                    attrs: old_attrs,
                    children: old_kids,
                },
                Node::Element {
                    tag: new_tag,
                    attrs: new_attrs,
                    children: new_kids,
                },
            ) => {
                let Some(elem_handle) =
                    live_check_element(dom, &mut list, scope, expected_len, i, old_tag)
                else {
                    return narrow_fallback(
                        dom,
                        scope,
                        old_children,
                        new_children,
                        dom_mutated,
                        nested_fields,
                        rebuilt_via_narrow_fallback,
                    );
                };

                let old_bind = attr_value(old_attrs, fandhe_frontend_core::keyed::BIND_LIST_ATTR);
                let new_bind = attr_value(new_attrs, fandhe_frontend_core::keyed::BIND_LIST_ATTR);
                let is_bind_root = old_bind.is_some() || new_bind.is_some();
                if is_bind_root && old_bind != new_bind {
                    // binding identity の構造変更（設計書 §3.2 規則 3）:
                    // narrow fallback は対象 Element 自身の属性を変更
                    // できないため単なる属性値更新としては扱えず、
                    // アイテム全体を旧内容のまま据え置く。旧 field 名は
                    // 呼び出し元（`apply_ops_with_items`）が
                    // `stale_update_keys` 経由で旧内容をそのまま保持する
                    // ため、ここで別途無効化対象へ記録する必要はない
                    // （旧内容自体が変化していないため）。
                    return ChildDiffResult::Failed;
                }
                let reserved_attr: &str = if is_bind_root {
                    fandhe_frontend_core::keyed::BIND_LIST_ATTR
                } else {
                    ""
                };
                let (filtered_old, filtered_new): (AttrList, AttrList) = if is_bind_root {
                    (
                        filter_out(old_attrs, fandhe_frontend_core::keyed::BIND_LIST_ATTR),
                        filter_out(new_attrs, fandhe_frontend_core::keyed::BIND_LIST_ATTR),
                    )
                } else {
                    (old_attrs.clone(), new_attrs.clone())
                };

                // 同値でも `sync_attrs` を省かない。ライブ側にだけ足された
                // 危険属性（onclick・`javascript:` URL 等）はキャッシュに
                // 無く、属性列挙を通さないと除去できない。
                *dom_mutated = true;
                let synced =
                    dom.sync_attrs(&elem_handle, reserved_attr, &filtered_old, &filtered_new);

                // 設計書 §3.2「(B) 書き込み失敗」: `sync_attrs` の戻り値が
                // 「ポリシー拒否を除いた期待 achieved 集合」と一致しない
                // 場合、この Element 自身への narrow fallback は試みず
                // （その子ノード列交換では属性に触れられないため、
                // P0-1 対応）、直ちにアイテム全体を段 2（item 丸ごと
                // 差し替え）へ進める。子ノード列の diff（以降の
                // `diff_children` 再帰）はこの時点で開始しない。
                if !attrs_write_achieved(&filtered_new, &synced) {
                    return ChildDiffResult::Failed;
                }

                // is_bind_root の場合のみ、この Element の子孫（＝この
                // field のキーリストアイテム列）専用の `local_rebuilt` を
                // 用意し、`diff_children_core` へ直接渡す（`diff_children`
                // 公開ラッパーは使い捨てのローカル値しか公開しないため、
                // ここでは意図的にラッパーを経由しない）。narrow fallback
                // がこの子孫のどこか 1 箇所でも発火すれば、再帰を通じて
                // `local_rebuilt` が `true` になる（`diff_children_core`
                // doc「存在理由」参照）。
                let mut local_rebuilt = false;
                let child_achieved = match diff_children_core(
                    dom,
                    &elem_handle,
                    old_kids,
                    new_kids,
                    dom_mutated,
                    nested_fields,
                    &mut local_rebuilt,
                ) {
                    ChildDiffResult::Ok(v) => v,
                    ChildDiffResult::Failed => return ChildDiffResult::Failed,
                };
                // この Element 自身が narrow fallback の対象ではなくても
                // （`same_shape` は保たれているためここには到達している）、
                // その子孫でだけ narrow fallback が発火した可能性がある
                // ため、呼び出し元（この関数自身の `rebuilt_via_narrow_
                // fallback` 引数、さらに上位へ連鎖）へも伝播する。
                *rebuilt_via_narrow_fallback |= local_rebuilt;

                if is_bind_root && (old_kids != new_kids || local_rebuilt) {
                    // per-child 規則のみでネスト binding ルートの子孫を直接
                    // 走査・書き込みした場合の記録。上のチェックで
                    // `new_bind == old_bind` が保証されるため、ライブ DOM への
                    // 書き込みが `Runtime::keyed_list_cache` のこのネスト
                    // field 分を迂回した事実だけを記録すればよい（narrow
                    // fallback 経由の記録〔`nested_fields` doc 参照〕とは別の
                    // 経路）。
                    //
                    // ゲート条件は 2 つの signal の OR
                    // （[`diff_children_core`] doc「存在理由」参照）:
                    // (1) `old_kids != new_kids`（`Node` の構造的
                    // `PartialEq`）— 内容が実際に変わった場合。設計書 §6.3.2
                    // 規則 2（narrow fallback に至らなかった `set_text_data`／
                    // `sync_attrs` は既存 DOM ノードを再生成しない）の一般則を
                    // 適用する（`invalidated_nested_fields` へ何も追加しない）。
                    // `dom_mutated` は全 Element の `sync_attrs` で同値でも立つため、
                    // 内容変化の判別には使えない。
                    // (2) `local_rebuilt`（上記）— `old_kids == new_kids`
                    // でもライブ DOM の乖離（`live_check_text`/
                    // `live_check_element` の不一致）で narrow fallback へ
                    // 倒れた場合。値比較では検知できないが DOM ノードは
                    // 再構築されているため無効化が必要。
                    if let Some(v) = new_bind {
                        nested_fields.insert(v.to_string());
                    }
                }

                let mut result_attrs = synced;
                if is_bind_root {
                    if let Some(v) = new_bind {
                        result_attrs.push((
                            fandhe_frontend_core::keyed::BIND_LIST_ATTR.to_string(),
                            v.to_string(),
                        ));
                    }
                }
                achieved.push(Node::Element {
                    tag: new_tag,
                    attrs: result_attrs,
                    children: child_achieved,
                });
            }
            _ => {
                // `same_shape` は変わっていないはずだが、防御的に narrow
                // fallback へ倒す（到達しない想定）。
                return narrow_fallback(
                    dom,
                    scope,
                    old_children,
                    new_children,
                    dom_mutated,
                    nested_fields,
                    rebuilt_via_narrow_fallback,
                );
            }
        }
    }
    ChildDiffResult::Ok(achieved)
}

/// `old_children`/`new_children` が per-child 規則を適用できる形状か
/// （設計書 §3.2 規則 1、達成 Node キャッシュ由来の Rust 側値比較のみ）を
/// 判定する。web-sys 境界への問い合わせは一切発生しない。
fn same_shape(old_children: &[Node], new_children: &[Node]) -> bool {
    if old_children.len() != new_children.len() {
        return false;
    }
    old_children
        .iter()
        .zip(new_children.iter())
        .all(|(o, n)| match (o, n) {
            (Node::Text(_), Node::Text(_)) => true,
            (Node::Element { tag: ot, .. }, Node::Element { tag: nt, .. }) => ot == nt,
            _ => false,
        })
}

fn attr_value<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

fn filter_out(attrs: &[(String, String)], name: &str) -> Vec<(String, String)> {
    attrs.iter().filter(|(n, _)| n != name).cloned().collect()
}

/// 書き込み単位の直前に、live な子リストから `index` 番目を読み直して
/// 子数一致と種別検証済みハンドルを返す（設計書 §3.2a、stale ハンドル対策）。
/// リストはスコープごとに 1 回だけ取得し、長さと要素は毎回読み直す。
fn live_child<D: ChildNodeDom>(
    dom: &mut D,
    list: &mut Option<D::ChildList>,
    scope: &D::Handle,
    expected_len: usize,
    index: usize,
) -> Option<CheckedChild<D::ChildHandle>> {
    let list = list.get_or_insert_with(|| dom.child_list(scope));
    if dom.child_list_len(list) != expected_len {
        return None;
    }
    let node = dom.child_list_item(list, index)?;
    Some(check_child(dom, node))
}

/// 書き込み単位（Text の `set_text_data`）の直前に呼ぶライブ観測とキャッシュ
/// 前提の整合チェック（設計書 §3.2a）。検証済みの子ハンドルを返す。
fn live_check_text<D: ChildNodeDom>(
    dom: &mut D,
    list: &mut Option<D::ChildList>,
    scope: &D::Handle,
    expected_len: usize,
    index: usize,
    old_text: &str,
) -> Option<CheckedChild<D::ChildHandle>> {
    let checked = live_child(dom, list, scope, expected_len, index)?;
    if checked.kind() != ChildNodeKind::Text {
        return None;
    }
    if dom.text_data(&checked) != old_text {
        return None;
    }
    Some(checked)
}

/// [`live_check_text`] の Element 版。`as_element` 変換とライブタグ名の
/// 一致まで検証する（設計書 §3.2a 規則 3・4）。
fn live_check_element<D: ChildNodeDom>(
    dom: &mut D,
    list: &mut Option<D::ChildList>,
    scope: &D::Handle,
    expected_len: usize,
    index: usize,
    old_tag: &str,
) -> Option<D::Handle> {
    let checked = live_child(dom, list, scope, expected_len, index)?;
    if checked.kind() != ChildNodeKind::Element {
        return None;
    }
    let elem = dom.as_element(&checked)?;
    if !dom.tag_name(&elem).eq_ignore_ascii_case(old_tag) {
        return None;
    }
    Some(elem)
}

/// (A) 前提不一致・構造変更時の narrow fallback（設計書 §3.2/§6.2 段 1）:
/// `scope` の子ノード列のみを対象に detached 構築 + 交換
/// （[`KeyedListDom::replace_item_children`]）を試みる。`scope` 自身の
/// 識別子・属性には一切触れない。
///
/// `old_children` は交換前にライブ DOM が表していた（と `diff_children` が
/// 前提としていた）子ノード列。交換成功時、`new_children` だけでなく
/// `old_children` の子孫に含まれる別 field の keyed list マーカーも
/// `nested_fields` へ記録する: `replace_item_children` は `scope` の子ノード列を
/// 丸ごと破棄・再構築するため、旧子ノード列の子孫にのみ存在していた
/// field（新側には対応するマーカーが無い、例えばネスト keyed list 自体が
/// 削除された場合）の `Runtime::keyed_list_cache` エントリも破棄済み DOM
/// を指したまま残置されてしまう。
fn narrow_fallback<D: ChildNodeDom>(
    dom: &mut D,
    scope: &D::Handle,
    old_children: &[Node],
    new_children: &[Node],
    dom_mutated: &mut bool,
    nested_fields: &mut NestedFieldSet,
    rebuilt_via_narrow_fallback: &mut bool,
) -> ChildDiffResult {
    *dom_mutated = true;
    // narrow fallback（`scope` の子ノード列を丸ごと破棄・再構築する経路）
    // が発火した事実そのものを呼び出し元へ伝える
    // （[`diff_children_core`] doc「存在理由」参照）。
    // 成否を問わず「この scope への narrow fallback を試みた」時点で立てる
    // （`*dom_mutated = true` と同じ「試行基準」）。失敗時（`replace_item_
    // children` が `false` を返す）は `ChildDiffResult::Failed` が呼び出し
    // 元チェーン全体へそのまま伝播し、この値を消費する `is_bind_root`
    // ゲート（`diff_children_core` 内）まで到達しないため実害はない。
    *rebuilt_via_narrow_fallback = true;
    if dom.replace_item_children(scope, new_children) {
        for child in new_children {
            collect_nested_bind_list_fields_into(child, nested_fields);
        }
        for child in old_children {
            collect_nested_bind_list_fields_into(child, nested_fields);
        }
        ChildDiffResult::Ok(
            new_children
                .iter()
                .map(sanitize_node_for_achieved)
                .collect(),
        )
    } else {
        ChildDiffResult::Failed
    }
}

/// [`KeyedListDom::replace_item_children`]（子ノード列交換）のコミット
/// フェーズの下位 DOM 操作を抽象化するトレイト。
///
/// [`KeyedListDom`] と同じ「純粋層 + wasm32 配線層」の 2 層構成方針
/// （本モジュール doc 参照）をもう一段適用したもの: `replace_item_children`
/// の部分失敗時ロールバック（`docs/design/keyed-update-op-design.md` §6
/// 不変条件 6「子ノード交換」）は個々の `remove_child`/`insert_before`
/// 呼び出しの成否を判定しながら分岐する非自明なアルゴリズムであり、
/// native `cargo test` から到達できない `web-sys` 実装（`crate::keyed_dom::WebSysKeyedDom`）
/// 内に直接書くと「n 回目の呼び出しだけ失敗する」ケースを決定的に注入
/// できない。本トレイトへ抽象化し、走査本体を [`exchange_children`] へ
/// 切り出すことで、`#[cfg(test)]` のモック実装から任意の呼び出し回数目を
/// 失敗させて復元手順の回帰を固定できる。
pub(crate) trait ChildExchangeDom {
    /// 交換対象のノード（`web-sys` 実装では `web_sys::Node`）。
    type Node: Clone + PartialEq;

    /// 現在のライブ子ノード列を、一切変更せず出現順のまま読み出す
    /// （ロールバックの復元先として保持するための事前読み取り。副作用を
    /// 持たない）。
    fn current_children(&mut self) -> Vec<Self::Node>;

    /// `node` を親から取り除く。失敗した場合 `false`
    /// （`Node::removeChild`相当、失敗しうる `web_sys` 呼び出し）。
    fn remove_child(&mut self, node: &Self::Node) -> bool;

    /// `node` を `reference`（`None` なら末尾）の直前へ挿入する。失敗した
    /// 場合 `false`（`Node::insertBefore` 相当。`reference` が `None` の
    /// 呼び出しは `appendChild` と等価、DOM 標準仕様）。
    fn insert_before(&mut self, node: &Self::Node, reference: Option<&Self::Node>) -> bool;

    /// ロールバック手順自体（`remove_child`/`insert_before` の逆操作）が
    /// 失敗した場合に呼ばれる（設計書 §6 不変条件 6「残る有限のリスク」）。
    /// 既定は no-op（native モックはログ出力不要）。`web-sys` 実装は固定
    /// 英語文言の警告ログ（不変条件 7）を debug ビルドでのみ出す。
    fn on_rollback_failed(&mut self) {}
}

/// [`ChildExchangeDom`] を介して `dom` の現在の子ノード列を `built`
/// （構築済みの新しい子ノード列）へ交換する
/// （`docs/design/keyed-update-op-design.md` §6 不変条件 6「子ノード交換」
/// の構造的原子性の実装本体）。
///
/// 呼び出し元（[`KeyedListDom::replace_item_children`]）は「新しい子ノード
/// 列を detached な状態で先に構築し、構築が全件成功した場合にのみ本関数を
/// 呼ぶ」契約を満たすこと（構築フェーズの失敗は本関数の対象外）。
/// 本関数はコミットフェーズ（ライブ DOM への `remove_child`/
/// `insert_before` の実適用）のみを担う:
///
/// 1. 旧子ノード列を（一切変更せず）読み出す。
/// 2. 旧子ノードを先頭から順に取り外す。`i` 件目で失敗した場合、既に
///    取り外し済みの `0..i` 件を、まだ付いたままの `i` 件目（取り外しに
///    失敗したノード自身、ルート要素に残っている未取り外し suffix の
///    先頭）の直前へ元の順序で再度取り付け、`false` を返す
///    （`append_child`〔末尾追加〕では suffix の後ろへ回り込み元の順序が
///    壊れるため使わない）。
/// 3. 旧子ノードの取り外しをすべて終えた後、新子ノード（`built`）を先頭
///    から順に取り付ける。`j` 件目で失敗した場合、既に取り付け済みの
///    `0..j` 件を取り除き、保持しておいた旧子ノード列を元の順序で再度
///    取り付け、`false` を返す。
/// 4. 全件成功した場合のみ `true` を返す。
///
/// ロールバック自体（`insert_before`/`remove_child` の逆操作）が失敗する
/// 残余リスクは [`ChildExchangeDom::on_rollback_failed`] を経由して
/// `web-sys` 実装が警告ログを出す（設計書 §6 不変条件 6「残る有限の
/// リスク」、本関数自体は `unwrap()`/`panic!` を使わずベストエフォートで
/// 処理を継続する）。
pub(crate) fn exchange_children<D: ChildExchangeDom>(dom: &mut D, built: &[D::Node]) -> bool {
    let old_children = dom.current_children();

    for (i, old_child) in old_children.iter().enumerate() {
        if !dom.remove_child(old_child) {
            for removed in old_children.iter().take(i) {
                if !dom.insert_before(removed, Some(old_child)) {
                    dom.on_rollback_failed();
                }
            }
            return false;
        }
    }

    for (j, node) in built.iter().enumerate() {
        if !dom.insert_before(node, None) {
            for appended in built.iter().take(j) {
                if !dom.remove_child(appended) {
                    dom.on_rollback_failed();
                }
            }
            for old in &old_children {
                if !dom.insert_before(old, None) {
                    dom.on_rollback_failed();
                }
            }
            return false;
        }
    }
    true
}

/// [`KeyedListDom::replace_root`] のコミット手順を DOM 非依存に表現する
/// トレイト（[`ChildExchangeDom`] と同じ理由・同じ「純粋層 + wasm32 配線
/// 層」方針）。
///
/// `replace_root` の実 DOM 実装（`crate::keyed_dom::WebSysKeyedDom`）は
/// `insert_before`/`remove_child` という 2 つの独立した失敗しうる web-sys
/// 呼び出しから成るため、native テストから「挿入だけ失敗」「削除だけ
/// 失敗」をそれぞれ決定的に注入できるよう本トレイトへ抽象化する。
pub(crate) trait RootReplaceDom {
    /// 交換対象のノード（`web-sys` 実装では `web_sys::Node`）。
    type Node: Clone;

    /// `new` を `old` の直前へ挿入する。失敗した場合 `false`
    /// （`Node::insertBefore` 相当）。
    fn insert_before(&mut self, new: &Self::Node, old: &Self::Node) -> bool;

    /// `node` を親から取り除く。失敗した場合 `false`
    /// （`Node::removeChild` 相当）。
    fn remove(&mut self, node: &Self::Node) -> bool;

    /// ロールバック手順自体（挿入済み `new` の除去）が失敗した場合に
    /// 呼ばれる（設計書 §6 不変条件 6「残る有限のリスク」と同種）。既定は
    /// no-op（native モックはログ出力不要）。`web-sys` 実装は固定英語
    /// 文言の警告ログ（不変条件 7）を debug ビルドでのみ出す。
    fn on_rollback_failed(&mut self) {}
}

/// [`RootReplaceDom`] を介して `old` を `new` へ置き換える
/// （[`KeyedListDom::replace_root`] doc「戻り値と部分失敗時の契約」の
/// 実装本体）。
///
/// 1. `new` を `old` の直前へ挿入する。失敗した場合、ライブ DOM には
///    何も変更が加わっていない（DOM 標準上 `insertBefore` 失敗時は
///    no-op）ため `old` には一切触れず `false` を返す（`old` を誤って
///    削除してしまうと当該キーが DOM 上から消滅するため）。
/// 2. `old` を取り除く。失敗した場合（挿入は成功済みのため同一キー要素の
///    重複を防ぐ必要がある）、挿入した `new` を取り除いて挿入前の状態へ
///    ロールバックしてから `false` を返す。ロールバック自体が失敗する
///    残余リスクは [`RootReplaceDom::on_rollback_failed`] 経由で警告する。
/// 3. 両方成功した場合のみ `true` を返す。
pub(crate) fn replace_root_node<D: RootReplaceDom>(
    dom: &mut D,
    old: &D::Node,
    new: &D::Node,
) -> bool {
    if !dom.insert_before(new, old) {
        return false;
    }
    if !dom.remove(old) {
        if !dom.remove(new) {
            dom.on_rollback_failed();
        }
        return false;
    }
    true
}

/// コンテナ直下の子から現在の `data-key` 列を読み出す
/// （[`crate::keyed_dom::dom_item_keys`] の等価移植）。
fn dom_item_keys<D: KeyedListDom>(dom: &mut D) -> Vec<String> {
    let mut keys = Vec::new();
    let mut maybe_child = dom.first_element_child();
    while let Some(child) = maybe_child {
        if let Some(key) = dom.item_key(&child) {
            keys.push(key);
        }
        maybe_child = dom.next_element_sibling(&child);
    }
    keys
}

/// [`crate::keyed_dom::apply_keyed_list`]（cache-miss フォールバック）
/// 専用: ライブ DOM の現在のキー列（[`dom_item_keys`]）を読み出し、各
/// キーへ「内容比較を必ず不一致にするプレースホルダ」
/// （`Node::Text(String::new())`）を割り当てた `old_items` を合成する
/// （本モジュール冒頭 doc「cache-miss フォールバックの達成契約」参照）。
///
/// `new_items`（呼び出し元 [`apply_ops_with_items`] へ渡す方）は
/// `keyed_list()` 契約により必ず `Node::Element` であるため、
/// `Node::Text` プレースホルダとの [`fandhe_frontend_core::Node`] の
/// `PartialEq` 比較は enum variant が異なり常に不一致になる（構造的な
/// 保証。プレースホルダの中身に依存しない）。これにより
/// [`diff_keyed_items`] の第 3 パスは保持キー（新旧両方に存在するキー）
/// すべてに対して必ず [`KeyedOp::Update`] を発行する。
///
/// 唯一の呼び出し元は [`crate::keyed_dom::apply_keyed_list`]
/// （`#[cfg(target_arch = "wasm32")]` 配下）のため、host（非 wasm32）
/// ビルドでは未使用となる。他の wasm32 専用ヘルパーと同じ
/// `#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]`
/// （`fandhe-frontend-wasm-full` の `headless_timer.rs` 等に前例あり）で
/// host 側の dead-code 警告のみを抑止する（wasm32 ビルドではこの属性は
/// 無効になるため、本当に本番非到達（`apply_ops`/`apply_ops_list`）と
/// 混同しない）。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn synthesize_live_placeholder_items<D: KeyedListDom>(
    dom: &mut D,
) -> Vec<(String, Node)> {
    dom_item_keys(dom)
        .into_iter()
        .map(|key| (key, Node::Text(String::new())))
        .collect()
}

/// `dom` の現在のキー列を読み出したうえで [`crate::keyed_diff::diff_keys`]
/// が計画した操作列を適用する（[`crate::keyed_dom::apply_keyed_list`] の
/// 走査アルゴリズム本体、等価移植）。
///
/// 「現在のキー列を読む」ステップ（[`dom_item_keys`]）も `dom` への実際の
/// 呼び出しを伴うため、コスト測定（本モジュール `#[cfg(test)]` の
/// `CountingDom`）の対象へ含める必要がある。現在のキー列（`dom_item_keys`）を
/// 読んでから `diff_keys` する順序をここで再現する。
///
/// `new_keys` は挿入対象の新しいキー列（`new_items` 相当の走査は
/// 呼び出し元 [`crate::keyed_dom::apply_keyed_list`] 側で `Node` 木から
/// 済ませてあり、本関数は `key` から [`KeyedListDom::create_item`] で
/// ノードを構築する）。
///
/// # 連続 Insert 区間の DocumentFragment 集約
///
/// [`crate::keyed_diff::diff_keys`] は `Remove` を必ず先頭にまとめ、続く
/// `Move`/`Insert` を昇順 `index` で並べる（`keyed_diff` モジュール doc・
/// 本モジュール doc 参照）。このため「index がちょうど 1 ずつ増加する
/// 極大の `Insert` 連続区間」は `ops` 列走査で単純な先読みにより検出できる。
///
/// この区間検出は「`Insert` 以外の op（`Remove`/`Move`、将来の `Update` 等）
/// が来たら区間を打ち切る」規則で実装する。区間内の各 `Insert` について
/// 逐次適用したときの参照ノードは**全件同一**になる: 区間開始時点で
/// `start_index` 位置にある既存ノードは、区間内の挿入が `start_index` の
/// 直前へ 1 件ずつ増えていくだけであり、そのノード自身の DOM 上の位置は
/// 都度 1 つずつ後ろへずれるが同一ノードのままだからである。したがって
/// 区間全体をまとめて `start_index` 時点の参照ノード 1 回の解決で
/// [`KeyedListDom::insert_before_batch`] へ渡しても、逐次挿入した場合と
/// 同じ DOM 結果になる。
///
/// 区間内で `create_item` が `None`（`RawHtml` 混入等の構築失敗）を返した
/// 項目は当該 1 件のみを `items` から除外する fail-closed skip を維持する
/// （本モジュール doc「セキュリティ不変条件の引き継ぎ」参照）。参照ノードは
/// 区間確定後に 1 回だけ解決するため、1 件ごとに `child_at` を呼ぶ逐次
/// 実装で起こり得る「失敗した項目の後続項目の参照ずれ」（`diff_keys` が
/// 計画した成功前提の `index` と実際の並びのずれ）は構造的に起こらない。
///
/// # 未達成スロットの index 補正
///
/// `diff_keys` が返す `index` は「全 op が成功した前提の最終並び」上の
/// 位置であり、`Insert`/`Move` のいずれかが未達成（`create_item` が
/// `None`、または移動対象キーがライブ DOM 上に見つからない）に終わると、
/// それ以降の op が参照する `index` は実際のライブ DOM 上の位置より
/// `index_offset`（それまでに未達成となったスロット数の累計）だけ大きい
/// ズレを持つ。本関数は `index_offset` を走査中に維持し、`child_at` へ
/// 渡す直前に `index.saturating_sub(index_offset)` へ補正することで、
/// 後続 op が実際のライブ DOM 上の正しい参照ノードへ解決されるようにする
/// （例: 実 DOM `[a,b]` → 新規列 `[x,b,a]` で `x` の構築が失敗する場合、
/// 補正が無いと `Move{index:1,key:b}` は `child_at(1)` = `b` 自身を参照し
/// 自己参照の no-op になり `a`/`b` の並びが永続的に収束しない。補正後は
/// `child_at(1 - 1) = child_at(0)` = `a` を正しく参照し、`b` を `a` の前へ
/// 移動して `[b,a]` へ収束する）。`Insert` 区間の `start_index`／その
/// `insert_before_batch` 呼び出しへ渡す `start_index` 引数自体も同じ補正を
/// 適用する（渡す `start_index` はトレイト実装の内部インデックスキャッシュ
/// 追随更新にも使われるため、実際のライブ DOM 上の位置と一致させる必要が
/// ある）。区間内で発生した未達成は区間確定後にまとめて `index_offset` へ
/// 加算する（区間内の他アイテムの挿入順序自体には影響しないため）。
/// 戻り値は `new_keys` が指す目標状態へ**完全に**到達できたか
/// （`true` = 全 op が計画どおり適用され、ライブ DOM は `new_keys` と
/// 一致する。`false` = `Insert` の構築失敗・`Move` 対象キー未検出等で
/// 一部が未達成のまま終わった）を表す。呼び出し元
/// （[`crate::keyed_dom::apply_keyed_list`]）はこの戻り値を、未達成状態を
/// 「達成」としてキャッシュへ再シードしないためのガードに使う。
///
/// # 本番非到達
///
/// 本関数（キー列のみの構造比較で内容比較を行わない）は本番コードから
/// 呼ばれない。cache-miss フォールバック
/// [`crate::keyed_dom::apply_keyed_list`] は本モジュール冒頭 doc
/// 「cache-miss フォールバックの達成契約」のとおり [`apply_ops_with_items`]
/// （内容比較付き）へ処理を委譲する。本関数・[`apply_ops_list`] が検証する
/// 「`diff_keys`（キー列のみの構造 diff）を素朴に逐次適用したときの参照
/// ノード解決・連続 Insert 区間のバッチ集約・部分失敗時のロールバック
/// 挙動」という純粋アルゴリズムの性質は [`apply_ops_with_items`]
/// （`diff_keyed_items` ベース）とは別経路であり非自明に保守する価値が
/// あるため関数・テストとも残し、`#[cfg(test)]` を付けて「テスト専用に
/// 保持されたアルゴリズム」であることを明示する（`allow(dead_code)` では
/// なく `#[cfg(test)]` を選ぶ理由: 本番コードパスが存在しないという事実を
/// コンパイル条件として正直に表現するため）。
#[cfg(test)]
pub(crate) fn apply_ops<D: KeyedListDom>(dom: &mut D, new_keys: &[String]) -> bool {
    let old_keys = dom_item_keys(dom);
    // `#[cfg(test)]` 専用のテストハーネスであり、キー列はテストフィクス
    // チャが与える小規模な既知データのみ（`diff_keys` が `Result` を返す
    // ため `expect` する。本番到達しない関数のためテストコードでの
    // `unwrap()` は許容される、 `.claude/rules/coding-rust.md` 参照）。
    let ops = diff_keys(&old_keys, new_keys).expect("test fixture keys stay within limits");
    apply_ops_list(dom, ops)
}

/// [`apply_ops`] の走査本体（テスト容易性のため分離）。`ops` を直接受け取る
/// ことで、`diff_keys` が実際には発行し
/// 得ない `KeyedOp::Update` を含む列（`KeyedOp` は `diff_keyed_items` とも
/// 型を共有するため型としては構築可能）を native テストから直接注入し、
/// 網羅性のみの目的で置かれた no-op 分岐が `i` を進め忘れて無限ループしない
/// ことを検証できるようにする（`#[cfg(test)]` の
/// `apply_ops_does_not_hang_when_ops_contain_an_update` 参照）。
///
/// 戻り値の意味は [`apply_ops`] と同じ（全 op が計画どおり適用できたか）。
///
/// [`apply_ops`] と同じ理由（本モジュール冒頭 doc・`apply_ops` doc「本番
/// 非到達」参照）で `#[cfg(test)]` を付ける。
#[cfg(test)]
fn apply_ops_list<D: KeyedListDom>(dom: &mut D, ops: Vec<KeyedOp>) -> bool {
    let mut i = 0;
    let mut index_offset: usize = 0;
    let mut fully_achieved = true;
    while i < ops.len() {
        match &ops[i] {
            KeyedOp::Remove { key } => {
                if let Some((_, child)) = dom.find_by_key(key) {
                    if !dom.remove_child(key, &child) {
                        // 実 DOM への `remove_child` 自体が失敗（`child` は
                        // 実 DOM 上に残存）。当該キーは目標状態（削除済み）
                        // に到達していないため未達成として扱う。
                        fully_achieved = false;
                    }
                }
                i += 1;
            }
            KeyedOp::Insert { index, .. } => {
                let start_index = *index;
                let mut expected_index = start_index;
                let mut items = Vec::new();
                let mut failed_in_run: usize = 0;
                let mut j = i;
                while let Some(KeyedOp::Insert { index, key }) = ops.get(j) {
                    if *index != expected_index {
                        // 極大の連続 Insert 区間はここで終わる（次の
                        // Insert は index が飛んでおり、区間を跨いだ
                        // 「既に一致していたため op を持たない」既存項目が
                        // 間に挟まっている）。
                        break;
                    }
                    if let Some(new_node) = dom.create_item(key) {
                        items.push((key.to_string(), new_node));
                    } else {
                        // RawHtml 混入等の構築失敗（`None`）は当該アイテム
                        // のみ `items` から除外する fail-closed skip（本
                        // 関数 doc「セキュリティ不変条件の引き継ぎ」参照）。
                        // 未達成スロットとして `index_offset` 補正の対象に
                        // 数える（本関数 doc「未達成スロットの index 補正」
                        // 参照）。
                        failed_in_run += 1;
                    }
                    // `expected_index` は診断済みの `diff_keys` 計画どおり
                    // 進める（失敗の有無に関わらず区間検出の基準は変えな
                    // い。区間検出自体は「計画上の」index で行い、実際の
                    // ライブ DOM 参照だけを補正する）。
                    expected_index += 1;
                    j += 1;
                }
                if !items.is_empty() {
                    let adjusted_start = start_index.saturating_sub(index_offset);
                    let reference = dom.child_at(adjusted_start);
                    let batch_len = items.len();
                    if !dom.insert_before_batch(adjusted_start, items, reference.as_ref()) {
                        // 実 DOM への挿入自体が失敗（`insert_before_batch`
                        // 契約により DOM・内部キャッシュとも無変更のまま）。
                        // 区間内の全アイテムが未達成スロットになるため
                        // `failed_in_run` へ合算する。
                        failed_in_run += batch_len;
                    }
                }
                if failed_in_run > 0 {
                    fully_achieved = false;
                }
                index_offset += failed_in_run;
                i = j;
            }
            KeyedOp::Move { index, key } => {
                if let Some((_pos, existing)) = dom.find_by_key(key) {
                    let adjusted = index.saturating_sub(index_offset);
                    let reference = dom.child_at(adjusted);
                    if !dom.move_before(adjusted, key, &existing, reference.as_ref()) {
                        // 実 DOM への移動自体が失敗（`move_before` 契約により
                        // DOM・内部キャッシュとも無変更のまま、`existing` は
                        // 移動前の位置に残る）。目標スロットは埋まらないため
                        // `Move` 対象キー未検出時と同じ扱いにする。
                        fully_achieved = false;
                    }
                } else {
                    // 移動対象キーがライブ DOM 上に見つからない（改ざん等の
                    // 異常系）。この場合も対象キーの目標スロットは
                    // 埋まらないため、`Insert` の構築失敗と同様に未達成
                    // スロットとして `index_offset` へ数える（本関数 doc
                    // 参照）。
                    index_offset += 1;
                    fully_achieved = false;
                }
                i += 1;
            }
            KeyedOp::Update { .. } => {
                // `diff_keys`（本関数が使う純粋なキー列比較）は内容比較を
                // 行わないため `KeyedOp::Update` を発行し得ない
                // （`fandhe_frontend_core::keyed::diff_keys` の実装参照）。
                // `KeyedOp` は `diff_keyed_items` とも型を共有するため
                // 網羅性のためのみに存在する到達しない分岐(no-op)。
                // Update を実際に処理する経路は [`apply_ops_with_items`]。
                // `i` は他の arm と同様に必ず進める（進めないと `ops` に `Update` が
                // 混入した場合に `while i < ops.len()` が無限ループする）。
                i += 1;
            }
        }
    }
    fully_achieved
}

/// `node`（1 アイテムの新規構築先または丸ごと差し替え先の部分木）の
/// 子孫に別の keyed list マーカー（`data-bind-list`）が現れる field 名を
/// すべて集める（ネストした keyed list の field 間キャッシュ無効化用）。
///
/// # 用途
///
/// `apply_ops_with_items`/`replace_list_element_for_tag_change` は
/// アイテム・親要素の部分木を**丸ごと新規構築**する経路（`Insert`・
/// タグ変更を伴う `Update`〔`replace_root`〕・内容変更の `Update`
/// 〔`replace_item_children`〕・親タグ変更）を持つ。これらはいずれも
/// 対象 field（例: `groups`）の view を丸ごと DOM 反映するため、その
/// 部分木の子孫に別の field（例: `groups` の各アイテム内にネストした
/// `children`）の keyed list マーカーが含まれていれば、そのライブ DOM も
/// 同時に新しい状態へ更新される。しかし `Runtime::keyed_list_cache` は
/// field ごとに独立したエントリのため、ネストした field 側のキャッシュは
/// この副作用を知らないまま古い内容を指し続ける。呼び出し元
/// （`Runtime::apply_update_for_dirty`）はこの集合に含まれる field を
/// `keyed_list_cache` から remove し、次回は cache-miss フォールバック
/// （ライブ DOM 読み出し基準、常に正しい）で自己修復させる。
///
/// [`collect_keyed_list_nodes`]（`crate::keyed_dom`、wasm32 専用）と同種の
/// 走査だが、本関数は field 名の集合のみを返す DOM 非依存の純粋関数
/// （native `cargo test` から到達可能）である。
pub(crate) fn collect_nested_bind_list_fields(node: &Node) -> NestedFieldSet {
    let mut out = NestedFieldSet::default();
    collect_nested_bind_list_fields_into(node, &mut out);
    out
}

fn collect_nested_bind_list_fields_into(node: &Node, out: &mut NestedFieldSet) {
    let Node::Element {
        attrs, children, ..
    } = node
    else {
        return;
    };
    if let Some((_, field)) = attrs
        .iter()
        .find(|(k, _)| k == fandhe_frontend_core::keyed::BIND_LIST_ATTR)
    {
        out.insert(field.clone());
    }
    for child in children {
        collect_nested_bind_list_fields_into(child, out);
    }
}

/// [`apply_ops`] の適用結果（`KeyedOp::Update` を含む op 列を処理した
/// [`apply_ops_with_items`] のみが返す）。
///
/// [`crate::keyed_dom::apply_keyed_list_with_previous`] がこの結果から
/// 「達成 Node」（実 DOM が実際に表す内容、設計書 §4.2/§4.2a）を合成する
/// ための追跡情報を保持する。
#[derive(Debug, Default)]
pub(crate) struct ApplyOutcome {
    /// 適用後にライブ DOM 上へ実際に存在するキー列（新しい並び順）。
    /// 検証用の導出値で、本番経路は保持しない（`new_items` のキー列から
    /// [`Self::failed_inserts`] を除いた列と等価）。
    #[cfg(test)]
    pub(crate) final_keys: Vec<String>,
    /// `Insert` の構築に失敗して未反映のまま skip されたキーの集合
    /// （通常は空）。[`compose_achieved_children`] が新アイテム列から除外する。
    ///
    /// [`Self::resync_required`] が `true` の場合、これを使って合成した列は
    /// 「達成 Node」としてキャッシュへ確定させてはならない
    /// （[`Self::resync_required`] doc 参照）。
    pub(crate) failed_inserts: KeyFlagSet,
    /// `Update` の子ノード構築に失敗し、旧内容のまま据え置かれたキーの
    /// 集合（「達成 Node」合成時にこの集合のキーは新内容ではなく旧内容を
    /// 使う）。ノード参照・位置は保たれたまま内容だけが据え置かれるため
    /// `final_keys`/「達成 Node」で正しく表現でき、
    /// [`Self::resync_required`] の対象にはしない。この集合を実際に埋めるのは
    /// **cache-miss forced 経路**（`old_children_for_diff` が `None`、
    /// forced に `replace_item_children` を呼ぶ経路）のみである。
    /// per-child diff 駆動の経路（`old_children_for_diff` が `Some`）では
    /// narrow fallback（[`ChildDiffResult::Failed`]）失敗時は設計書 §6.2
    /// 段2 のアイテム丸ごと差し替えへ直行するため、この集合の終端として
    /// 使われない（§6.2 末尾参照）。
    pub(crate) stale_update_keys: KeyFlagSet,
    /// op 列中に 1 件でも「計画どおりに適用できなかった」もの（`Insert` の
    /// `create_item` 失敗、`Move`/`Update` の対象キーがライブ DOM 上に
    /// 見つからない、`Update` の新ノードが `Node::Element` でない）が
    /// あった場合に `true`。
    ///
    /// これらは「op が実行されなかった」ケースであり、その対象キーが
    /// 最終的にライブ DOM 上のどの位置・状態にあるかを `final_keys`
    /// だけから正確に再構成できる保証がない（`apply_ops` 側の
    /// `index_offset` 補正は「以降の op の参照ノード解決」を実際のライブ
    /// DOM に一致させる目的の補正であり、未達成キー自身の最終位置の
    /// 網羅的な追跡までは行わない）。呼び出し元はこのフラグが立った回の
    /// 適用結果を「達成 Node」としてキャッシュへ確定させず、次回は
    /// ライブ DOM を直接読み出す構造フォールバック
    /// （[`crate::keyed_dom::apply_keyed_list`]）へ委ねること
    /// （`KeyedListApplyResult::ResyncRequired` doc 参照）。
    pub(crate) resync_required: bool,
    /// in-place 更新（[`diff_children`] 経由の per-child diff、または
    /// cache-miss フォールバックの forced `replace_item_children` +
    /// `sync_attrs`）が成功したキーについて、実際にライブ DOM が表す
    /// 「達成 Node」全体（タグ・属性・子ノード列）を保持する（per-child
    /// diff が任意深さで得る実測値をそのまま格納する）。
    /// `stale_update_keys` に記録されたキー・タグ変更を伴う `replace_root`・
    /// `Insert` 等はここに含まれない。[`compose_achieved_children`] は
    /// このキーの有無で「in-place 更新の実測値を使う」か「新規構築の
    /// ポリシー再計算〔[`sanitize_node_for_achieved`]〕を使う」かを分岐する。
    pub(crate) achieved_nodes: AchievedNodes,
    /// この適用試行でライブ DOM への書き込み操作
    /// （`insertBefore`/`removeChild`/`appendChild`/`replace`/
    /// `set_text_data`/`setAttribute`/`removeAttribute`/`clear_children`
    /// 等の web-sys 境界呼び出し）を**最初に試行した時点**で `true` になる
    /// 実測フラグ（設計 §6.1「`dom_mutated` 判定」）。
    /// 判定基準は「試行」であって「成功」ではない: 書き込み呼び出しを
    /// 一度でも発行すれば、その呼び出しが失敗しても `true` とする。
    /// detached 構築・読み出し専用の観測（`child_kind`/`tag_name`/
    /// `text_data`/`get_attribute` 等）は含めない。呼び出し元
    /// （`fandhe-frontend-wasm-full` の即時再同期・クリア終端契約）が
    /// 「ライブ DOM が Update 開始前の旧 view のまま無傷かどうか」を
    /// 判定するために使う。
    pub(crate) dom_mutated: bool,
    /// [`collect_nested_bind_list_fields`] doc 参照: 本関数が丸ごと新規構築
    /// した部分木（`Insert`・タグ変更を
    /// 伴う `Update`〔`replace_root`〕・内容変更の `Update`
    /// 〔`replace_item_children`〕のうち実際に成功したもの）の子孫に現れた
    /// 別 field の keyed list マーカー名の集合。構築が失敗した op（対象
    /// 部分木は旧内容のまま据え置かれ、ネストした field のライブ DOM も
    /// 変化していない）は含めない。
    pub(crate) invalidated_nested_fields: NestedFieldSet,
}

/// in-place 更新の「達成 Node」表。値を添字へ寄せ、`String` キー表の値型を `usize` に統一する。
/// 同一キーの再挿入は後勝ち、取り出し済みのキーは再び `None` を返す。
#[derive(Debug, Default, Clone)]
pub(crate) struct AchievedNodes {
    slots: Vec<Option<Node>>,
    index: KeyedHashMap<String, usize>,
}

impl AchievedNodes {
    pub(crate) fn insert(&mut self, key: String, node: Node) {
        let hit = self.index.get(&key).copied();
        if let Some(slot) = hit.and_then(|i| self.slots.get_mut(i)) {
            *slot = Some(node);
        } else {
            self.index.insert(key, self.slots.len());
            self.slots.push(Some(node));
        }
    }
    pub(crate) fn remove(&mut self, key: &str) -> Option<Node> {
        let i = *self.index.get(key)?;
        self.slots.get_mut(i)?.take()
    }
    #[cfg(test)]
    pub(crate) fn get(&self, key: &str) -> Option<&Node> {
        let i = *self.index.get(key)?;
        self.slots.get(i)?.as_ref()
    }
}

/// キー集合（値は常に 0）。値型を `usize` に揃え、他の `String` キー表とハッシュ表の単相化を共有する。
#[derive(Debug, Default, Clone)]
pub(crate) struct KeyFlagSet(KeyedHashMap<String, usize>);

impl KeyFlagSet {
    pub(crate) fn insert(&mut self, key: String) -> bool {
        self.0.insert(key, 0).is_none()
    }
    pub(crate) fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// キー → `&Node` の検索（`apply_ops_with_items` 内、1 回の適用で使い捨て）。
///
/// 位置の手がかりが当たれば O(1)、外れたときだけ `HashMap` を 1 度構築して
/// 引く。キーは `keyed_list` が一意を保証する前提で `iter().find` と等価。
/// 重複キー時は手がかりが当たればその位置、外れた場合のみ最初の出現を返す。構築は
/// `diff_keyed_items` の件数・キー長上限を通った入力に限られる。
struct ItemIndex<'a, K, N> {
    items: &'a [(K, N)],
    map: Option<KeyedHashMap<&'a str, usize>>,
}

impl<'a, K: AsRef<str>, N: Borrow<Node>> ItemIndex<'a, K, N> {
    fn new(items: &'a [(K, N)]) -> Self {
        Self { items, map: None }
    }

    fn get(&mut self, key: &str, hint: Option<usize>) -> Option<&'a Node> {
        let items = self.items;
        if let Some((k, n)) = hint.and_then(|h| items.get(h)) {
            if k.as_ref() == key {
                return Some(n.borrow());
            }
        }
        let map = self.map.get_or_insert_with(|| {
            let mut m = KeyedHashMap::with_capacity_and_hasher(items.len(), Default::default());
            for (i, (k, _)) in items.iter().enumerate() {
                m.entry(k.as_ref()).or_insert(i);
            }
            m
        });
        let i = *map.get(key)?;
        items.get(i).map(|(_, n)| n.borrow())
    }
}

/// 旧 keyed 経路で差分照合する項目数の上限。超えたら照合せず、一覧全体を作り直す。
///
/// 旧経路の探索は線形走査へ落ち得るため、core の上限より低い値に留める（削除は #4439）。
const LEGACY_MAX_ITEMS: usize = 4_096;

/// 旧 keyed 経路で差分照合するキー合計バイト数の上限（[`LEGACY_MAX_ITEMS`] × 64）。
const LEGACY_MAX_KEY_BYTES: usize = LEGACY_MAX_ITEMS * 64;

/// 項目数とキー合計バイト数が上限内かを返す。合計は飽和加算で求める。
fn within_limits<K: AsRef<str>, N>(items: &[(K, N)], max_items: usize, max_bytes: usize) -> bool {
    items.len() <= max_items
        && items
            .iter()
            .map(|(k, _)| k.as_ref().len())
            .fold(0usize, usize::saturating_add)
            <= max_bytes
}

/// 旧 keyed 経路の上限内かを返す。
fn within_legacy_limits<K: AsRef<str>, N>(items: &[(K, N)]) -> bool {
    within_limits(items, LEGACY_MAX_ITEMS, LEGACY_MAX_KEY_BYTES)
}

/// core の上限（`fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS` ほか）内かを返す。
fn within_core_limits<K: AsRef<str>, N>(items: &[(K, N)]) -> bool {
    within_limits(
        items,
        fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS,
        fandhe_frontend_core::keyed::MAX_KEYED_LIST_KEY_BYTES,
    )
}

/// `old_items`/`new_items`（`(キー, Node)` 列）から
/// [`fandhe_frontend_core::keyed::diff_keyed_items`] で内容比較付き op 列
/// （`Update` を含む）を計画し、`dom` へ適用する。
///
/// [`apply_ops`] と異なり「dom から現在のキー列を読む」のではなく
/// `old_items` を diff の入力として使う（呼び出し元がキー列だけでなく
/// 直前に反映した `Node` 内容を保持している前提。
/// [`crate::keyed_dom::apply_keyed_list_with_previous`] doc 参照）。
/// `Remove`/`Insert`/`Move` の適用アルゴリズムは [`apply_ops`] と同一。
/// wasm のサイズ削減のため展開させない（効果は wasm-opt の展開判断に依存する）。
#[inline(never)]
pub(crate) fn apply_ops_with_items<'a, D: ChildNodeDom, K: AsRef<str>, N: Borrow<Node>>(
    dom: &mut D,
    old_items: &'a [(K, N)],
    new_items: &'a [(K, N)],
) -> ApplyOutcome {
    // 全キー削除の一括 clear 経路: `new_items` が空かつ
    // `old_items` が非空のとき、[`diff_keyed_items`] の remove_pass 仕様
    // （`new_items` が空なら全 old キーの `Remove` のみを発行し、
    // Insert/Move/Update は一切発行しない、
    // `fandhe_frontend_core::keyed::diff_keyed_items` 参照）により
    // 「ops が全件 `Remove`・保持キー 0 件」と等価である。この場合
    // `diff_keyed_items` の計算自体をスキップし、[`KeyedListDom::clear_children`]
    // （`web-sys` 実装では `textContent` クリア 1 回）で N 回の
    // `remove_child` 呼び出しを 1 回の DOM 境界操作相当へ集約する。
    // `old_items` も空（ops も空）の場合はここへ入らず、以降の通常経路が
    // 何もせず `ApplyOutcome::default()` 相当を返す（境界呼び出しゼロを
    // 維持）。
    if !old_items.is_empty() && new_items.is_empty() {
        // core の上限超過リストは入力形状によらず構造フォールバックへ送る。旧経路の上限は
        // 見ない（作り直しで 4,096 件を超えた一覧も全削除できるようにする）。
        if !within_core_limits(old_items) {
            return ApplyOutcome {
                resync_required: true,
                ..ApplyOutcome::default()
            };
        }
        // `clear_children` はコンテナ全体を一括除去するライブ DOM 書き込み
        // 操作であり、呼び出しを試行した時点で `dom_mutated` を立てる
        // （成功不問、`ApplyOutcome::dom_mutated` doc 参照）。
        let ok = dom.clear_children();
        return ApplyOutcome {
            resync_required: !ok,
            dom_mutated: true,
            ..Default::default()
        };
    }

    // core の上限超過は diff も DOM 操作も行わず `resync_required` を返す（DOM 不変）。
    if !within_core_limits(old_items) || !within_core_limits(new_items) {
        return ApplyOutcome {
            resync_required: true,
            ..ApplyOutcome::default()
        };
    }
    // 旧経路の上限を超えたら照合せず、全削除してから空の一覧への全挿入として作り直す。
    // 再同期（`apply_keyed_list`）も同じ関数を通るため、ここで収束させる必要がある。
    let rebuild = !within_legacy_limits(old_items) || !within_legacy_limits(new_items);
    let diff_old: &'a [(K, N)] = if rebuild { &[] } else { old_items };
    let Ok(ops) = diff_keyed_items(diff_old, new_items) else {
        return ApplyOutcome {
            resync_required: true,
            ..ApplyOutcome::default()
        };
    };
    // [`ApplyOutcome::dom_mutated`] doc 参照。
    let mut dom_mutated = false;
    let mut resync_required = false;
    let old_items = diff_old;
    if rebuild {
        dom_mutated = true;
        if !dom.clear_children() {
            return ApplyOutcome {
                resync_required: true,
                dom_mutated,
                ..ApplyOutcome::default()
            };
        }
    }
    let mut new_index = ItemIndex::new(new_items);
    let mut old_index = ItemIndex::new(old_items);
    // 直前に解決した `Update` 対象の次の位置（`find_by_key_from` の手がかり）。
    let mut update_from: usize = 0;
    let mut failed_inserts: KeyFlagSet = KeyFlagSet::default();
    let mut stale_update_keys: KeyFlagSet = KeyFlagSet::default();
    // in-place 更新（per-child diff・cache-miss forced 更新のいずれか）が
    // 成功したキーごとの「達成 Node」全体の記録
    // （[`ApplyOutcome::achieved_nodes`] doc 参照）。
    let mut achieved_nodes = AchievedNodes::default();
    // ライブ DOM 上の実際の位置と `diff_keyed_items` が計画した `index` との
    // 累計ズレ（[`apply_ops`] doc「未達成スロットの index 補正」と同じ目的・
    // 同じ補正規則）。
    let mut index_offset: usize = 0;
    // `resync_required` は 1 件でも op が計画どおりに適用できなかった場合に `true`
    // （[`ApplyOutcome::resync_required`] doc 参照）。
    // [`ApplyOutcome::invalidated_nested_fields`] doc 参照。
    let mut invalidated_nested_fields: NestedFieldSet = KeyedHashSet::default();

    // `ops` を 1 件ずつ消費しつつ、`Insert` の直後を先読みして極大の連続
    // 区間を検出する。`apply_ops_list`（`#[cfg(test)]`、本番非到達）の
    // index ベース走査と同じ「index がちょうど 1 ずつ増える極大区間」規則を
    // `Peekable` で表現する。この区間検出により、DocumentFragment 集約
    // （`insert_before_batch`）と行プロトタイプ clone（下記）の双方を
    // 同一区間に対して適用できる。
    let mut ops_iter = ops.into_iter().peekable();
    while let Some(op) = ops_iter.next() {
        match op {
            KeyedOp::Remove { key } => {
                // `Update` と同じくハンドルキャッシュ経由の `find_by_key` で解決する
                // （全削除ワークロードの O(N²) 解消が本体）。
                if let Some((_, child)) = dom.find_by_key(key) {
                    dom_mutated = true;
                    if !dom.remove_child(key, &child) {
                        // 実 DOM への `remove_child` 自体が失敗（`child` は
                        // 実 DOM 上に残存）。`Remove` は位置を持たない op の
                        // ため `index_offset` は変えないが、対象キーが最終的
                        // に存在しないことを前提とする `final_keys` と実 DOM
                        // が乖離するため `resync_required` を立てる。
                        resync_required = true;
                    }
                }
            }
            KeyedOp::Insert { index, key } => {
                let start_index = index;
                let mut expected_index = start_index + 1;
                let mut run_keys: Vec<&str> = vec![key];
                while let Some(KeyedOp::Insert {
                    index: next_index, ..
                }) = ops_iter.peek()
                {
                    if *next_index != expected_index {
                        // 極大の連続 Insert 区間はここで終わる（次の
                        // Insert は index が飛んでおり、区間を跨いだ
                        // 「既に一致していたため op を持たない」既存項目が
                        // 間に挟まっている、`apply_ops_list` と同じ規則）。
                        break;
                    }
                    let Some(KeyedOp::Insert { key: next_key, .. }) = ops_iter.next() else {
                        unreachable!("直前の peek で Insert であることを確認済み");
                    };
                    run_keys.push(next_key);
                    expected_index += 1;
                }

                let run_len = run_keys.len();
                let mut items: Vec<(String, D::NewNode)> = Vec::new();
                let mut used_template = false;
                // テンプレート経路成功時のみ、区間内の各キーが由来する
                // `new_items` 側の `&Node` を保持する（`used_template` が
                // 立っているときだけ非空）。挿入成功後の
                // `invalidated_nested_fields` 収集をこの列の再利用で
                // O(run_len) に抑え、`new_items` 全体への線形探索
                // （`apply_ops_with_items` 全体としては O(n²) 相当）を避ける。
                // `items`（`create_items_from_template` の戻り値）と同順・
                // 同数であることは呼び出し直後の長さ検証で確定済み。
                let mut used_template_run_nodes: Vec<(&str, &Node)> = Vec::new();

                // 区間長 2 以上のときのみ行プロトタイプ clone 経路を試みる
                // （区間長 1 は clone の利得がなく `derive_item_template` の
                // 呼び出し自体を省く、設計 §3.3）。
                if run_len >= 2 {
                    // 各 key の &Node を new_items から解決する。まず
                    // 「計画上の位置」（`diff_keyed_items` の `index` は
                    // 新しい並び＝`new_items` 上の位置と一致する契約、
                    // `fandhe_frontend_core::keyed::KeyedOp` doc 参照）で
                    // O(1) 解決し、キー不一致（重複キー等の縁辺ケース）の
                    // ときのみ従来の線形 find へフォールバックする。
                    let mut run_nodes: Vec<(&str, &Node)> = Vec::with_capacity(run_len);
                    let mut all_resolved = true;
                    for (offset, k) in run_keys.iter().enumerate() {
                        let planned_idx = start_index + offset;
                        let resolved = new_index.get(k, Some(planned_idx));
                        match resolved {
                            Some(n) => run_nodes.push((*k, n)),
                            None => {
                                all_resolved = false;
                                break;
                            }
                        }
                    }

                    if all_resolved {
                        let node_refs: Vec<&Node> = run_nodes.iter().map(|(_, n)| *n).collect();
                        if let Some(template) =
                            fandhe_frontend_core::keyed::template::derive_item_template(&node_refs)
                        {
                            if let Some(built) =
                                dom.create_items_from_template(&template, &run_nodes)
                            {
                                // `Self::create_items_from_template` doc の
                                // 契約（`Some` の場合 `items` と同順・同数を
                                // 返す）を呼び出し側でも fail-closed に検証
                                // する。
                                // 現行の唯一の実装
                                // `WebSysKeyedDom::create_items_from_template`
                                // は `?` による early return で all-or-`None`
                                // のため到達しないが、トレイト契約を守らない
                                // 実装が将来追加された場合に長さ不一致の
                                // まま `index_offset` がライブ DOM と乖離
                                // するのを防ぐ（`keyed_dom.rs` の
                                // `write_row` の長さ不一致時に書き込まない
                                // fail-safe と同様）。
                                if built.len() == run_nodes.len() {
                                    items = built;
                                    used_template = true;
                                    used_template_run_nodes = run_nodes;
                                }
                            }
                        }
                    }
                }

                let mut failed_in_run: usize = 0;
                let mut inserted_keys: Vec<&str> = Vec::new();
                if !used_template {
                    // テンプレート経路を使わない（区間長 1・非同型・
                    // 構築失敗のいずれか）。`create_item` を
                    // 1 件ずつ適用する（`apply_ops_list` と同じ fail-closed
                    // skip 規則: 構築失敗した個々のキーのみ `items` から
                    // 除外し、残りは通常どおり一括挿入する）。
                    for &k in &run_keys {
                        if let Some(new_node) = dom.create_item(k) {
                            items.push((k.to_string(), new_node));
                            inserted_keys.push(k);
                        } else {
                            failed_inserts.insert(k.to_string());
                            failed_in_run += 1;
                        }
                    }
                }

                if !items.is_empty() {
                    let adjusted_start = start_index.saturating_sub(index_offset);
                    let reference = dom.child_at(adjusted_start);
                    // テンプレート経路の成功時は `used_template_run_nodes` が同順・
                    // 同数のキーを借用で持つため、所有キー列は経路外でのみ作る。
                    let inserted_len = items.len();
                    let inserted_hint = start_index;
                    dom_mutated = true;
                    if !dom.insert_before_batch(adjusted_start, items, reference.as_ref()) {
                        // 実 DOM への挿入自体が失敗（`insert_before_batch`
                        // 契約により DOM・内部キャッシュとも無変更のまま）。
                        // 区間内で構築済みだった全アイテムを未達成スロット
                        // として扱う（`apply_ops_list` と同じ扱い）。
                        failed_in_run += inserted_len;
                        if used_template {
                            for (k, _) in &used_template_run_nodes {
                                failed_inserts.insert((*k).to_string());
                            }
                        } else {
                            for k in inserted_keys {
                                failed_inserts.insert(k.to_string());
                            }
                        }
                    } else {
                        // 新規挿入成功。この部分木の子孫に別 field の keyed
                        // list マーカーが含まれていれば、そのライブ DOM も
                        // 新規構築時点で新しい状態になっている
                        // （`ApplyOutcome::invalidated_nested_fields` doc 参照）。
                        if used_template {
                            // テンプレート経路成功時は `used_template_run_nodes`
                            // が `inserted_keys` と同順・同数（呼び出し直後の
                            // 長さ検証で確定済み）であるため、`new_items`
                            // 全体への線形探索を経ずに O(run_len) で解決
                            // できる。
                            for (_, source_node) in &used_template_run_nodes {
                                invalidated_nested_fields
                                    .extend(collect_nested_bind_list_fields(source_node));
                            }
                        } else {
                            for (offset, k) in inserted_keys.iter().enumerate() {
                                if let Some(source_node) =
                                    new_index.get(k, Some(inserted_hint + offset))
                                {
                                    invalidated_nested_fields
                                        .extend(collect_nested_bind_list_fields(source_node));
                                }
                            }
                        }
                    }
                }

                if failed_in_run > 0 {
                    resync_required = true;
                }
                index_offset += failed_in_run;
            }
            KeyedOp::Move { index, key } => {
                // `Remove`/`Update` と同じくハンドルキャッシュ経由の
                // `find_by_key` で解決する。戻り値の現在位置 `pos` は下記
                // 「既に正位置」判定にも使う。
                let Some((pos, existing)) = dom.find_by_key(key) else {
                    // 移動対象キーがライブ DOM 上に見つからない（改ざん等の
                    // 異常系）。目標スロットが埋まらないため `Insert` の
                    // 構築失敗と同様に未達成スロットとして扱う
                    // （`apply_ops` doc・[`ApplyOutcome::resync_required`]
                    // doc 参照）。
                    index_offset += 1;
                    resync_required = true;
                    continue;
                };
                let adjusted = index.saturating_sub(index_offset);
                // 「既に正位置」判定は `pos == adjusted`（参照ノードが自分
                // 自身であり `insertBefore` が no-op になるケース）のみに
                // 限定する。`pos + 1 == adjusted`（参照ノードが直後の兄弟）は
                // 「ローカルな `insertBefore` が no-op になる」ことしか保証せず
                // 「目標順（`adjusted`）へ到達している」ことを保証しないため
                // skip 対象にしない。`diff_keyed_items`（`insert_or_move_pass`、
                // core `keyed.rs`）の `Move { index, .. }` は「位置
                // 0..adjusted は既に目標順で確定済み」という不変条件の下で
                // 計算され、保たれている限り移動対象の生存順位置 `pos` は
                // 常に `adjusted` 以上になる（`pos` が `adjusted` 未満の位置は、
                // 既に確定済みの別アイテムで占有されているはずのため）。
                // `pos < adjusted` は理論上
                // 到達しない分岐で、到達した場合はライブ DOM とキャッシュ・
                // 計画上の位置が乖離している（改ざん・cache-miss
                // フォールバック由来の desync 等）。黙って skip すると
                // `final_keys` と実 DOM の並びが乖離したまま
                // `resync_required` が立たない（実例は
                // `apply_ops_with_items_move_before_desync_below_adjusted_sets_resync_required`
                // 参照）。
                //
                // そのため `pos < adjusted` を検知した時点で
                // `resync_required` を立て、**DOM・キャッシュには一切
                // 触れない**（fail-closed）。違反状態で `move_before` を呼ぶと、
                // `KeyedChildrenCache::move_to` は移動元が移動先以降にあることを
                // 前提とするため、DOM の `insertBefore` （後方参照ノードでは
                // 実際には `adjusted - 1` へ着地する）とキャッシュの並びが
                // 後続 op から乖離し、 resync が効く前に誤った操作を連鎖させる。
                // 乖離の解消は構造フォールバックへ委ねる。 `pos > adjusted` の
                // 正常系のみ `move_before` を呼ぶ（未達成 Move を成功扱いしない
                // ことを、呼び出し 1 回分のコストより優先する）。
                //
                // 参照ノードの解決（`child_at`）は持ち越したキャッシュの並びを照合し、
                // 外れていれば作り直す。`pos == adjusted` もこの照合を経てから
                // skip を判定する（件数を保つ外部の並べ替えを見逃さないため）。
                // 作り直されると `pos` も変わるため、判定は実位置で行う。
                let (pos, existing, reference) = if pos >= adjusted {
                    let reference = dom.child_at(adjusted);
                    match dom.find_by_key(key) {
                        Some((pos, existing)) => (pos, existing, reference),
                        None => {
                            index_offset += 1;
                            resync_required = true;
                            continue;
                        }
                    }
                } else {
                    (pos, existing, None)
                };
                if pos < adjusted {
                    resync_required = true;
                } else if pos != adjusted {
                    dom_mutated = true;
                    if !dom.move_before(adjusted, key, &existing, reference.as_ref()) {
                        // 実 DOM への移動自体が失敗（`move_before` 契約により
                        // DOM・内部キャッシュとも無変更のまま、`existing` は
                        // 移動前の位置に残る）。アイテム数自体は変わらないため
                        // `index_offset` は増やさないが、並び順が計画と乖離する
                        // ため `resync_required` を立てる。
                        resync_required = true;
                    }
                }
            }
            KeyedOp::Update { key } => {
                // `Remove`/`Move` と共通のハンドルキャッシュ経由で
                // `KeyedListDom::find_by_key_from` を使う（O(n²) 退行防止、
                // `find_by_key` doc・本モジュール doc「Update op の DOM
                // 適用」参照）。解決位置 `pos` は次の `update_from` と
                // `new_index` / `old_index` の手がかりに使う。
                let Some((pos, existing)) = dom.find_by_key_from(key, update_from) else {
                    // 保持キーのはずが実 DOM 上に見つからない（改ざん等の
                    // 異常系）。`Update` は構造（位置）を変えない op のため
                    // `index_offset` は増やさないが、対象キーの内容が
                    // 未反映のままである事実は `final_keys` だけからは
                    // 判別できないため `resync_required` を立てる
                    // （[`ApplyOutcome::resync_required`] doc 参照）。
                    resync_required = true;
                    continue;
                };
                update_from = pos + 1;
                let Some(new_node) = new_index.get(key, Some(pos)) else {
                    resync_required = true;
                    continue;
                };
                // 旧側は 1 回だけ解決し、無効化・属性・子の各用途で使い回す。
                // `pos` はライブ DOM 上の位置で、items 上の索引とは別物。手がかりに過ぎず、
                // 外れれば索引へ落ちる。重複キーは `keyed_list` が拒否済みで到達しない前提。
                let old_node = old_index.get(key, Some(pos));
                // 段2（item 丸ごと差し替え）で旧部分木が丸ごと破棄される
                // 際、旧部分木の子孫に含まれていた別 field の keyed list
                // マーカーも `invalidated_nested_fields` へ記録するために
                // 保持する（`replace_root` 成功後は
                // `collect_nested_bind_list_fields(new_node)` のみでは新側の
                // field しか捕捉できず、旧側だけに存在した field 名が漏れて
                // `Runtime::keyed_list_cache` に破棄済み DOM を指す stale
                // エントリが残置される）。
                let Node::Element {
                    tag: new_tag,
                    attrs: new_attrs,
                    children: new_children,
                } = new_node
                else {
                    // keyed list アイテムは keyed_list() 構築時点で
                    // Node::Element であることが保証される
                    // （KeyedListError::NonElementItem で fail-closed に
                    // 拒否済み）。到達しない想定だが安全側に skip する。
                    resync_required = true;
                    continue;
                };

                // ルート要素のタグ一致を検証する。 `diff_keyed_items`（core、
                // `docs/design/keyed-update-op-design.md` §3.1）は新旧 `Node`
                // の `PartialEq` 不一致（タグ差分を含む部分木全体の構造比較）
                // のみで `Update` を発行し、タグの一致は前提としない。一方
                // §3.2 c 案「浅い in-place 更新」はルート要素自体の DOM
                // ノード同一性維持（`sync_attrs`/`replace_item_children` は
                // いずれもタグを書き換えない）を前提とし、`Element.tagName`
                // は DOM 標準仕様上不変のためタグ変更を伴う更新はこの前提が
                // 成り立たない。タグが不一致の場合は「浅い in-place 更新」を
                // 諦め、`Insert` と同じ構築手順（[`KeyedListDom::create_item`]）
                // で新規ルート要素を構築してから [`KeyedListDom::replace_root`]
                // で旧ルート要素と差し替える（アイテム全置換、§3.2 却下案 a
                // と同じ手段だが対象はタグ変更が実際に起きたこの 1 アイテム
                // のみ）。旧タグのまま Achieved として確定されると以後の同一
                // view 再適用で差分が出ず収束しないため、この経路が必要になる。
                //
                // 判定基準はライブ DOM への問い合わせ（[`KeyedListDom::tag_name`]）
                // とする（`old_items` にキャッシュされた `tag` は使わない）。
                // 理由は [`KeyedListDom::tag_name`] doc・本モジュール冒頭 doc
                // 「cache-miss フォールバックの達成契約」参照: cache-miss
                // フォールバックの `old_items` は本物の直前内容を持たず、その
                // プレースホルダの `tag` はタグ一致判定の根拠にならない。
                // ライブ問い合わせなら with-previous・cache-miss いずれの
                // 経路でも「実際に一致する保持キーは in-place 更新（ノード
                // 同一性を維持）」という正しい枝分かれを実現できる。
                let old_tag_matches = dom.tag_name(&existing).eq_ignore_ascii_case(new_tag);
                if !old_tag_matches {
                    let Some(new_dom_node) = dom.create_item(key) else {
                        // 構築失敗（`RawHtml` 混入等）。旧ルート要素には
                        // 一切触れない fail-closed（`create_item` の既存
                        // 契約と同じ）。旧タグのまま残る事実の検出は次回
                        // 診断（`resync_required` による構造フォール
                        // バック）へ委ねる。
                        resync_required = true;
                        continue;
                    };
                    dom_mutated = true;
                    if !dom.replace_root(&existing, key, new_dom_node) {
                        // 挿入・除去いずれかが失敗し完全な置換ができな
                        // かった（`replace_root` doc「戻り値と部分失敗時の
                        // 契約」参照）。ライブ DOM は旧要素・新要素いずれか
                        // 一方（実装がベストエフォートでロールバックした
                        // 結果）または稀に両方が残る不定状態になりうるため
                        // `final_keys` だけからは判別できず、次回はライブ
                        // DOM から再構築する構造フォールバックへ委ねる。
                        resync_required = true;
                    } else {
                        // アイテム全置換成功。ルートを含む部分木全体が新規
                        // 構築されたため、子孫の別 field も新しい状態に
                        // なっている（`ApplyOutcome::invalidated_nested_fields` doc 参照）。
                        invalidated_nested_fields.extend(collect_nested_bind_list_fields(new_node));
                        // 旧ルート要素の部分木も丸ごと破棄されたため、旧側
                        // にのみ存在した別 field の keyed list マーカーも
                        // 同様に invalidate する（上記コメント参照）。
                        if let Some(old_node) = old_node {
                            invalidated_nested_fields
                                .extend(collect_nested_bind_list_fields(old_node));
                        }
                    }
                    continue;
                }

                // 子ノード構築（`replace_item_children`）を**先に**試み、成功した
                // 場合にのみ `sync_attrs` を呼ぶ。`sync_attrs` を先に呼ぶと、
                // `replace_item_children` が `RawHtml` 混入等で `false` を返して
                // 子ノードは旧内容のまま据え置かれても、属性だけは新しい値へ
                // 変更済みという「属性は新・子ノードは旧」の不整合な状態が実
                // DOM 上に残る。`stale_update_keys` 経由で「達成 Node」を合成
                // する際は `old_by_key`（属性・子ノードとも旧内容）をまるごと
                // 使う（`crate::keyed_dom::apply_keyed_list_with_previous` 参照）
                // ため、属性削除を伴う更新でこの不整合が起きると実 DOM（新属性・
                // 旧子ノード）とキャッシュ（旧属性・旧子ノード）が具体的に
                // 乖離する。子ノード構築を先に完了させてからのみ属性を同期する
                // 順序にすることで、`replace_item_children` が `false` を返した
                // 場合は本 arm がライブ DOM へ一切書き込みを行わない
                // （`sync_attrs` も呼ばない）状態を保証し、「構築失敗時は
                // ライブ DOM を一切変更しない」契約と「旧内容のまま据え置く」
                // `stale_update_keys` の意味を一致させる。
                let filtered_attrs: Vec<(String, String)> = new_attrs
                    .iter()
                    .filter(|(name, _)| name != fandhe_frontend_core::keyed::KEY_ATTR)
                    .cloned()
                    .collect();
                // `sync_attrs` の決定的正規化契約（`KeyedListDom::sync_attrs`
                // doc・モジュール冒頭 doc「読み戻しの決定的正規化」参照）が
                // 「削除に失敗して残存した旧属性は old_attrs 側の表記で
                // 末尾へ追加する」ために必要とする、直前に反映済みの
                // （`data-key` を除く）属性集合。`old_tag_matches` の判定と
                // 同じ `old_items` 引き当てを再利用する。
                let filtered_old_attrs: Vec<(String, String)> = old_node
                    .and_then(|old_node| match old_node {
                        Node::Element { attrs, .. } => Some(
                            attrs
                                .iter()
                                .filter(|(name, _)| name != fandhe_frontend_core::keyed::KEY_ATTR)
                                .cloned()
                                .collect(),
                        ),
                        _ => None,
                    })
                    .unwrap_or_default();
                // per-child diff エンジン（[`diff_children`]）は達成 Node
                // キャッシュ由来の**本物の**直前子ノード列（`old_items` の該当
                // エントリが `Node::Element` である with-previous 経路）を要求
                // する。cache-miss フォールバック（`old_items` に
                // `Node::Text(String::new())` プレースホルダを割り当てる経路、
                // モジュール冒頭 doc「cache-miss フォールバックの達成契約」
                // 参照）には本物の旧内容が無く per-child 比較の基準を持たない
                // ため、forced に `replace_item_children` を呼ぶ契約のまま
                // 据え置く（設計書 §6.2「cache-miss 経路...本書§3.2・§6のラダーの
                // 対象外」）。
                let old_children_for_diff = old_node.and_then(|old_node| match old_node {
                    Node::Element { children, .. } => Some(children.as_slice()),
                    _ => None,
                });

                if let Some(old_children) = old_children_for_diff {
                    // with-previous 経路: per-child diff エンジンで子ノード
                    // 列を最小差分更新する（テキストのみの変更は `set_data`
                    // 1 回、同値はスキップ。子ノード構築を先に完了させて
                    // からのみルート要素自身の属性を同期する順序は既存の
                    // 「子ノード → 属性」の順序契約（上記コメント参照）を
                    // 維持する）。
                    match diff_children(
                        dom,
                        &existing,
                        old_children,
                        new_children,
                        &mut dom_mutated,
                        &mut invalidated_nested_fields,
                    ) {
                        ChildDiffResult::Failed => {
                            // 設計書 §6.2 段1「(A) 前提不一致」「(B) 書き込み
                            // 失敗」: per-child diff（narrow fallback 自体の
                            // 実行時失敗・`set_text_data`/`sync_attrs` の実行時
                            // 失敗・ネスト binding ルートの値相違のいずれか）が
                            // 失敗した場合、**タグが一致していても**段2
                            // （item 丸ごと差し替え）へ直行する（§6.2「段 1 の
                            // いずれかの失敗という新しいトリガー条件」）。
                            // 段1 は子ノード数量分だけ独立に書き込むため副作用
                            // が原子的でなく、途中まで新値が反映された「新旧
                            // 混在の部分適用状態」がライブ DOM に残りうる。
                            // ここで `stale_update_keys` へ記録して `old_by_key`
                            // （完全に旧内容）を「達成 Node」として確定させると
                            // 新旧混在の部分適用状態を解消できず恒久的に
                            // キャッシュと乖離しうる（§6.2 末尾「per-child diff
                            // 駆動の経路では `stale_update_keys` は終端として
                            // 使われなくなる」契約に反する）。段2 は常に新しい
                            // `Node` から作り直すため、この部分適用状態は個別に
                            // 「戻す」処理を経ずまとめて新しい内容へ上書き
                            // される（§6.2「finding 1」「P0-1」参照）。下記は
                            // タグ不一致時（上記 `!old_tag_matches` 分岐）と
                            // 同じ `create_item` + `replace_root` 手順を再利用する。
                            let Some(new_dom_node) = dom.create_item(key) else {
                                // 構築失敗（`RawHtml` 混入等）。ライブ DOM
                                // には一切触れない fail-closed（`create_item`
                                // の既存契約と同じ）。段1 の部分適用状態が
                                // 旧タグのまま残る事実の検出は次回診断
                                // （`resync_required` による構造フォール
                                // バック）へ委ねる。
                                resync_required = true;
                                continue;
                            };
                            dom_mutated = true;
                            if !dom.replace_root(&existing, key, new_dom_node) {
                                // 挿入・除去いずれかが失敗し完全な置換が
                                // できなかった（`replace_root` doc「戻り値と
                                // 部分失敗時の契約」参照）。ライブ DOM は
                                // 不定状態になりうるため、次回はライブ DOM
                                // から再構築する構造フォールバックへ委ねる
                                // （§6.2 段3 `resync_required`）。
                                resync_required = true;
                            } else {
                                // アイテム全置換成功。ルートを含む部分木
                                // 全体が新規構築されたため、子孫の別 field
                                // も新しい状態になっている
                                // （`ApplyOutcome::invalidated_nested_fields` doc 参照）。
                                // `achieved_nodes` へは挿入しない
                                // （`compose_achieved_children` は
                                // `stale_update_keys`/`achieved_nodes` の
                                // いずれにも無いキーを新規構築経路として
                                // `sanitize_node_for_achieved(new_node)` で
                                // 扱う契約、上記タグ不一致分岐と同型）。
                                invalidated_nested_fields
                                    .extend(collect_nested_bind_list_fields(new_node));
                                // 旧ルート要素の部分木も丸ごと破棄された
                                // ため、旧側にのみ存在した別 field の keyed
                                // list マーカーも同様に invalidate する
                                // （上記タグ不一致分岐のコメント参照）。
                                if let Some(old_node) = old_node {
                                    invalidated_nested_fields
                                        .extend(collect_nested_bind_list_fields(old_node));
                                }
                            }
                        }
                        ChildDiffResult::Ok(achieved_children) => {
                            // 同値でも `sync_attrs` を省かない（ライブ側にだけ
                            // 足された危険属性を属性列挙で除去するため）。
                            dom_mutated = true;
                            let synced = dom.sync_attrs(
                                &existing,
                                fandhe_frontend_core::keyed::KEY_ATTR,
                                &filtered_old_attrs,
                                &filtered_attrs,
                            );
                            let key_attr_entry = new_attrs
                                .iter()
                                .find(|(name, _)| name == fandhe_frontend_core::keyed::KEY_ATTR)
                                .cloned();
                            let mut result_attrs = synced;
                            result_attrs.extend(key_attr_entry);
                            achieved_nodes.insert(
                                key.to_string(),
                                Node::Element {
                                    tag: new_tag,
                                    attrs: result_attrs,
                                    children: achieved_children,
                                },
                            );
                            // `collect_nested_bind_list_fields(new_node)` は
                            // ここで呼ばない。この `Ok` は per-child diff
                            // （`diff_children`）がルート要素の子ノード列すべてを
                            // 走査し終えたことを意味し、走査中に到達した
                            // ネスト binding ルートは `diff_children` 内の
                            // `is_bind_root` 分岐が `old_kids != new_kids`
                            // （内容が実際に変わった場合のみ）で個別に
                            // `nested_fields` へ記録済みである（上記
                            // `diff_children` 内コメント参照）。ここで
                            // `new_node`（アイテム全体）を丸ごと再走査すると、
                            // 内容が一切変わっていない別 field （例: ラベルのみの
                            // 更新で無関係なネスト keyed list を含むアイテム）
                            // まで無差別に invalidate してしまい、
                            // `Runtime::keyed_list_cache` から該当 field が毎回
                            // 追い出されて次回 cache-miss 全再構築へ退行する
                            // （per-child diff が最小差分化しようとした対象
                            // そのもの）。
                        }
                    }
                } else {
                    // cache-miss forced 経路: forced に
                    // `replace_item_children` を呼ぶ（ライブ DOM への書き込み
                    // 試行、成否不問で `dom_mutated` を立てる）。
                    dom_mutated = true;
                    let children_built = dom.replace_item_children(&existing, new_children);
                    if !children_built {
                        // cache-miss forced 経路（子ノード構築失敗）:
                        // ノード参照・位置を保ったまま内容が旧値のまま据え置か
                        // れる（`resync_required` の対象にしない、
                        // [`ApplyOutcome::stale_update_keys`] doc 参照）。属性
                        // 同期は行わない（上記コメント参照、ライブ DOM 全体を
                        // 旧内容のまま保つ）。
                        stale_update_keys.insert(key.to_string());
                    } else {
                        // cache-miss forced 経路（子ノード構築成功）。
                        // `sync_attrs` は `setAttribute`/`removeAttribute` 個々の
                        // 実行時失敗（不正な属性名等）をロールバック対象とは
                        // しない（本モジュール doc「Update op の DOM 適用」の
                        // 単純化根拠と同じ）が、呼び出し後にライブ DOM が実際に
                        // 持つ属性状態を戻り値として返す契約である
                        // （`KeyedListDom::sync_attrs` doc・モジュール冒頭 doc
                        // 「`sync_attrs` の実行時失敗と「達成 Node」の整合」
                        // 参照）。子ノード構築の成功を確認した後でのみ呼ぶため、
                        // 呼び出し自体は常に行われるが、「達成」の中身（新値か
                        // 旧値かの取捨）はこの戻り値が正確に表す。
                        let synced = dom.sync_attrs(
                            &existing,
                            fandhe_frontend_core::keyed::KEY_ATTR,
                            &filtered_old_attrs,
                            &filtered_attrs,
                        );
                        achieved_nodes.insert(
                            key.to_string(),
                            compose_in_place_updated_node(new_node, &synced),
                        );
                        // 子ノード構築成功。子孫がまるごと新規構築されたため、
                        // ネストした別 field も新しい状態になっている
                        // （`ApplyOutcome::invalidated_nested_fields` doc 参照）。
                        invalidated_nested_fields.extend(collect_nested_bind_list_fields(new_node));
                    }
                }
            }
        }
    }

    #[cfg(test)]
    let final_keys: Vec<String> = new_items
        .iter()
        .map(|(k, _)| k.as_ref().to_string())
        .filter(|k| !failed_inserts.contains(k))
        .collect();

    ApplyOutcome {
        #[cfg(test)]
        final_keys,
        failed_inserts,
        stale_update_keys,
        resync_required,
        achieved_nodes,
        dom_mutated,
        invalidated_nested_fields,
    }
}

/// 要素ノードの `data-key` 属性値を借用で返す（最初の一致。要素以外・属性なしは `None`）。
pub(crate) fn node_key(node: &Node) -> Option<&str> {
    let Node::Element { attrs, .. } = node else {
        return None;
    };
    attrs
        .iter()
        .find(|(k, _)| k == fandhe_frontend_core::keyed::KEY_ATTR)
        .map(|(_, key)| key.as_str())
}

/// [`crate::keyed_dom::apply_keyed_list_with_previous`] が「達成 Node」
/// （実 DOM が実際に表す内容、設計書 §4.2）の子ノード列を合成するために
/// 呼ぶ純粋関数（DOM 非依存、native `cargo test` から到達可能。モジュール
/// 冒頭 doc「属性検証拒否と「達成 Node」の整合」参照）。
///
/// [`ApplyOutcome::stale_update_keys`] のキーは旧内容をまるごと使う（子
/// ノード構築失敗〔`RawHtml` 混入等〕で据え置かれたため、属性同期
/// `sync_attrs` 自体も呼ばれておらずライブ DOM は完全に旧内容のまま）。
/// それ以外のキーは新内容を使うが、[`sanitize_node_for_achieved`] を経由
/// して「実際に DOM へ書き込まれた属性値」へ正規化する。
pub(crate) fn compose_achieved_children(
    old_nodes: Vec<Node>,
    new_nodes: Vec<Node>,
    stale_update_keys: &KeyFlagSet,
    failed_inserts: &KeyFlagSet,
    mut achieved_nodes: AchievedNodes,
) -> Vec<Node> {
    // stale のキーが無ければ旧側の索引は不要（with-previous 経路の通常ケース）。
    // 重複キーは後勝ち、取り出し済みの重複は新ノードの正規化へ退避する。
    let mut old_slots: Vec<Option<Node>> = Vec::new();
    let mut old_index: KeyedHashMap<String, usize> = KeyedHashMap::default();
    if !stale_update_keys.is_empty() {
        old_slots.reserve(old_nodes.len());
        for (i, n) in old_nodes.into_iter().enumerate() {
            old_index.insert(node_key(&n).unwrap_or_default().to_string(), i);
            old_slots.push(Some(n));
        }
    }

    let mut out = Vec::with_capacity(new_nodes.len());
    for mut node in new_nodes {
        let key = node_key(&node).unwrap_or_default();
        if !failed_inserts.is_empty() && failed_inserts.contains(key) {
            continue;
        }
        if !stale_update_keys.is_empty() && stale_update_keys.contains(key) {
            let old = old_index
                .get(key)
                .and_then(|&i| old_slots.get_mut(i)?.take());
            if let Some(old) = old {
                out.push(old);
                continue;
            }
        }
        if let Some(achieved) = achieved_nodes.remove(key) {
            // in-place 更新（per-child diff・cache-miss forced 更新のいずれか）:
            // ライブ DOM から実測した「達成 Node」全体をそのまま使う
            // （ポリシー拒否・実行時失敗とも織り込み済み、モジュール冒頭 doc
            // 「`sync_attrs` の実行時失敗と「達成 Node」の整合」参照）。
            out.push(achieved);
        } else {
            // 新規構築経路（`Insert`・タグ変更を伴う `replace_root`）および
            // 変更なしの保持行: 実測値がないためポリシー拒否のみを再計算する。
            sanitize_node_in_place(&mut node);
            out.push(node);
        }
    }
    out
}

/// keyed list の親要素（`list_element` 自身）の属性を `old_parent_attrs`
/// から `new_parent_attrs` へ同期し、「達成 Node」へ格納する属性列を合成
/// する（[`crate::keyed_dom::apply_keyed_list_with_previous`] 専用ヘルパー、
/// DOM 非依存・`D: KeyedListDom` 越しに native `cargo test` から到達可能）。
///
/// `list_handle`（`list_element` 自身のハンドル）を
/// [`KeyedListDom::sync_attrs`]（子アイテムの `Update` と同じ実 DOM
/// 読み戻し + 決定的正規化契約）へ渡すことで、「達成 Node ＝ 実 DOM の
/// 実際の状態」の不変条件を親要素にも拡張する。`list_element` のタグ・属性を
/// 同期せず `new_list_node` の `parent_attrs` をそのまま「達成 Node」へ
/// 格納すると、親属性が変わる更新で実 DOM が旧状態のままキャッシュだけ
/// 新値へ進み、以後 diff で検出できなくなる。
///
/// 予約属性 `data-bind-list`（[`fandhe_frontend_core::keyed::BIND_LIST_ATTR`]）
/// は子アイテムの `data-key` と同じ理由で同期対象から除外する（呼び出し
/// 元がこの `list_element` を解決するための識別子であり、Update 経路から
/// 改変させない多層防御）。`new_parent_attrs` 側の値を戻り値の末尾へ
/// そのまま保持する（`fandhe_frontend_core::keyed::keyed_list` が常に
/// 末尾へ付加する契約と同型、[`compose_in_place_updated_node`] の
/// `data-key` 末尾追加と同じ合成規則）。
pub(crate) fn sync_parent_attrs<D: KeyedListDom>(
    dom: &mut D,
    list_handle: &D::Handle,
    old_parent_attrs: &[(String, String)],
    new_parent_attrs: &[(String, String)],
) -> Vec<(String, String)> {
    let filtered_old: Vec<(String, String)> = old_parent_attrs
        .iter()
        .filter(|(name, _)| name != fandhe_frontend_core::keyed::BIND_LIST_ATTR)
        .cloned()
        .collect();
    let filtered_new: Vec<(String, String)> = new_parent_attrs
        .iter()
        .filter(|(name, _)| name != fandhe_frontend_core::keyed::BIND_LIST_ATTR)
        .cloned()
        .collect();
    let achieved = dom.sync_attrs(
        list_handle,
        fandhe_frontend_core::keyed::BIND_LIST_ATTR,
        &filtered_old,
        &filtered_new,
    );

    let bind_list_attr_entry = new_parent_attrs
        .iter()
        .find(|(name, _)| name == fandhe_frontend_core::keyed::BIND_LIST_ATTR)
        .cloned();
    let mut result = achieved;
    result.extend(bind_list_attr_entry);
    result
}

/// in-place 更新（`sync_attrs` 経由）が成功したキーの「達成 Node」を、
/// `sync_attrs` の実測 `achieved_attrs`（ground truth）と `new_node` の
/// 子ノードから合成する（[`compose_achieved_children`] 専用ヘルパー）。
///
/// 予約属性 `data-key` は `sync_attrs` の管理対象外（呼び出し元
/// `apply_ops_with_items` が `filtered_attrs` から除外して渡す契約、
/// [`KeyedListDom::sync_attrs`] doc 参照）のため `achieved_attrs` には
/// 含まれない。Update 経路から改変されない不変条件により `new_node` 側の
/// 値をそのまま保持する。
fn compose_in_place_updated_node(new_node: &Node, achieved_attrs: &[(String, String)]) -> Node {
    match new_node {
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let key_attr = attrs
                .iter()
                .find(|(name, _)| name == fandhe_frontend_core::keyed::KEY_ATTR)
                .cloned();
            let mut result_attrs = achieved_attrs.to_vec();
            result_attrs.extend(key_attr);
            let sanitized_children = children.iter().map(sanitize_node_for_achieved).collect();
            Node::Element {
                tag,
                attrs: result_attrs,
                children: sanitized_children,
            }
        }
        other => other.clone(),
    }
}

/// 検証を通過しない属性（危険 URL スキーム・イベントハンドラ・不正
/// `srcset`）を丸ごと除外した [`Node`] を合成する（新規構築経路専用、
/// [`compose_achieved_children`]/[`compose_in_place_updated_node`] の子孫
/// ノード再帰から呼ばれる。モジュール冒頭 doc「属性検証拒否と「達成
/// Node」の整合」参照）。新規構築（`create_item`/タグ変更を伴う
/// `replace_root`・`replace_item_children` の新規子孫）はいずれも旧値を
/// 持たないため、拒否属性は無条件で除外する（`build_dom_node_with_namespace`
/// の `set_attribute` skip と等価）。
///
/// `crate::keyed_dom::apply_keyed_list_with_previous`（親要素自身のタグが
/// 変わる更新）も、
/// `list_element` 自身を含む部分木全体を新規構築するため本関数を再利用
/// する（`pub(crate)` として公開）。
pub(crate) fn sanitize_node_for_achieved(node: &Node) -> Node {
    match node {
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let sanitized_attrs = attrs
                .iter()
                .filter(|(name, value)| !is_attr_write_rejected(name, value))
                .cloned()
                .collect();
            let sanitized_children = children.iter().map(sanitize_node_for_achieved).collect();
            Node::Element {
                tag,
                attrs: sanitized_attrs,
                children: sanitized_children,
            }
        }
        other => other.clone(),
    }
}

/// [`sanitize_node_for_achieved`] の所有・その場版（同値で、拒否属性が無ければ
/// 割り当てを行わない）。
pub(crate) fn sanitize_node_in_place(node: &mut Node) {
    if let Node::Element {
        attrs, children, ..
    } = node
    {
        attrs.retain(|(name, value)| !is_attr_write_rejected(name, value));
        for child in children {
            sanitize_node_in_place(child);
        }
    }
}

/// `view` から keyed list 部分木を所有で取り出し、sanitize 済みの `(field, Node)` 列
/// （pre-order、外側が先）を返す。各要素は `collect_keyed_list_nodes` の複製を
/// `sanitize_node_for_achieved` へ通した値と等しい。
///
/// 入れ子を含まない部分木は複製せず移動する。入れ子を含む外側は内側を含む必要が
/// あるため、その外側だけ複製する。
pub(crate) fn take_keyed_list_nodes_sanitized(mut view: Node) -> Vec<(String, Node)> {
    let mut out = Vec::new();
    take_lists_into(&mut view, &mut out);
    for (_, node) in &mut out {
        sanitize_node_in_place(node);
    }
    out
}

fn bind_list_field(node: &Node) -> Option<&String> {
    let Node::Element { attrs, .. } = node else {
        return None;
    };
    attrs
        .iter()
        .find(|(k, _)| k == fandhe_frontend_core::keyed::BIND_LIST_ATTR)
        .map(|(_, v)| v)
}

fn has_nested_list(node: &Node) -> bool {
    let Node::Element { children, .. } = node else {
        return false;
    };
    children
        .iter()
        .any(|c| bind_list_field(c).is_some() || has_nested_list(c))
}

fn take_lists_into(node: &mut Node, out: &mut Vec<(String, Node)>) {
    if let Some(field) = bind_list_field(node).cloned() {
        if has_nested_list(node) {
            out.push((field, node.clone()));
        } else {
            out.push((field, std::mem::replace(node, Node::Text(String::new()))));
            return;
        }
    }
    if let Node::Element { children, .. } = node {
        for child in children {
            take_lists_into(child, out);
        }
    }
}

/// `build_dom_node_with_namespace` の書き込み拒否判定と同一の述語
/// （イベントハンドラ属性・危険 URL スキーム・不正 `srcset`）。
/// `crate::keyed_dom::WebSysKeyedDom::sync_attrs` も同一の述語を使うが、
/// そちらは実 DOM 読み戻しにより ground truth を直接返すため、この述語を
/// 呼ばずに済む（新規構築経路専用の再計算、`is_attr_write_rejected` の
/// 呼び出し元コメント参照）。
fn is_attr_write_rejected(name: &str, value: &str) -> bool {
    fandhe_frontend_core::is_event_handler_attr(name)
        || (fandhe_frontend_core::is_url_attr(name) && !fandhe_frontend_core::is_safe_url(value))
        || (name.eq_ignore_ascii_case("srcset") && !fandhe_frontend_core::is_safe_srcset(value))
}

/// `old_attrs`（達成 Node キャッシュ由来、実 DOM 読み戻し値 = ground
/// truth）中に `name`/`value` と同値のエントリが存在するかを判定する。
/// [`crate::keyed_dom::WebSysKeyedDom::sync_attrs`] の set ループが本述語
/// を使い、値が不変の属性への `set_attribute` 呼び出し（wasm→JS 境界
/// コスト）を省略する（`KeyedListDom::sync_attrs` トレイト doc「同値属性
/// のスキップ許容」参照）。
///
/// 名前の一致判定は ASCII 大小文字を区別しない（本モジュール既存の
/// 削除判定・予約属性判定と同じ `eq_ignore_ascii_case` 規約、HTML
/// 属性名はライブ DOM 上で小文字化されて列挙されるため）。値は決定性
/// 維持のためバイト厳密比較（`==`、大小文字を区別）する。
///
/// keyed_dom は `#[cfg(target_arch = "wasm32")]` ゲート配下で native
/// テスト不能なため、判定意味論の固定は本関数の host `cargo test`
/// （`mod tests`）で行う（本モジュール既存の「述語共有」パターンの踏襲、
/// `is_attr_write_rejected` 参照）。
pub(crate) fn attr_value_unchanged(
    old_attrs: &[(String, String)],
    name: &str,
    value: &str,
) -> bool {
    old_attrs
        .iter()
        .any(|(old_name, old_value)| old_name.eq_ignore_ascii_case(name) && old_value == value)
}

/// [`KeyedListDom::sync_attrs`] の戻り値 `synced` が、設計書
/// （`docs/design/keyed-item-minimal-update-design.md` §3.2「(B) 書き込み
/// 失敗」）の定める「ポリシー拒否を除いた期待 achieved 集合」と一致する
/// かを判定する（§6.2 (B)）。
///
/// `expected_new_attrs` には `sync_attrs` 呼び出し時に実際に渡した
/// フィルタ済み属性列（`reserved_attr` を除外済みの `filtered_new`）を
/// そのまま渡すこと。`sync_attrs` はこの引数に含まれない属性（予約属性）
/// を一切書き込まないため、フィルタ前の `new_attrs` を渡すと予約属性の
/// 不在を誤って (B) と判定してしまう。
///
/// 判定は次の 2 条件のいずれかが破れた場合に (B)（`false`）とする:
/// 1. `expected_new_attrs` のうち [`is_attr_write_rejected`] が `false`
///    を返すエントリ（ポリシー拒否ではない、書き込みが期待される属性）
///    それぞれについて、`synced` に名前（ASCII 大小文字非区別）・値
///    （バイト厳密）とも一致するエントリが存在すること。
/// 2. `synced` に `expected_new_attrs` のどの名前（ASCII 大小文字
///    非区別）とも一致しないエントリ（`removeAttribute` の実行時失敗に
///    より削除できず残存した属性）が 1 件も含まれないこと。
///
/// `is_attr_write_rejected` が `true` のエントリ（危険 URL スキーム・
/// `srcset`・イベントハンドラ属性の意図的 skip）は判定 1 の対象から
/// 除外する（§3.2「ポリシー拒否のみで (B) に該当しない場合は...成功と
/// して扱う」契約。ポリシー拒否と実行時失敗を混同しない）。
fn attrs_write_achieved(
    expected_new_attrs: &[(String, String)],
    synced: &[(String, String)],
) -> bool {
    let all_expected_present = expected_new_attrs
        .iter()
        .filter(|(name, value)| !is_attr_write_rejected(name, value))
        .all(|(name, value)| {
            synced
                .iter()
                .any(|(s_name, s_value)| s_name.eq_ignore_ascii_case(name) && s_value == value)
        });
    let no_stale_residue = synced.iter().all(|(s_name, _)| {
        expected_new_attrs
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(s_name))
    });
    all_expected_present && no_stale_residue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achieved_nodes_insert_is_last_wins_and_remove_takes_once() {
        let mut t = AchievedNodes::default();
        t.insert("a".into(), Node::Text("1".into()));
        t.insert("a".into(), Node::Text("2".into()));
        assert!(matches!(t.get("a"), Some(Node::Text(s)) if s == "2"));
        assert!(matches!(t.remove("a"), Some(Node::Text(s)) if s == "2"));
        assert!(t.remove("a").is_none());
        assert!(t.remove("missing").is_none());
    }

    #[test]
    fn key_flag_set_reports_new_insert_and_membership() {
        let mut s = KeyFlagSet::default();
        assert!(s.is_empty());
        assert!(s.insert("k".into()));
        assert!(!s.insert("k".into()));
        assert!(s.contains("k"));
        assert!(!s.contains("x"));
        assert!(!s.is_empty());
    }

    /// 参照実装（複製 + `sanitize_node_for_achieved`）。
    fn reference_seed(view: &Node) -> Vec<(String, Node)> {
        fn walk(node: &Node, out: &mut Vec<(String, Node)>) {
            let Node::Element {
                attrs, children, ..
            } = node
            else {
                return;
            };
            if let Some((_, f)) = attrs
                .iter()
                .find(|(k, _)| k == fandhe_frontend_core::keyed::BIND_LIST_ATTR)
            {
                out.push((f.clone(), sanitize_node_for_achieved(node)));
            }
            for c in children {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        walk(view, &mut out);
        out
    }

    fn seed_list(field: &'static str, rows: Vec<(String, Node)>) -> Node {
        fandhe_frontend_core::keyed::keyed_list("ul", vec![("class", "l")], field, rows)
            .expect("valid keyed list")
    }

    fn seed_row(key: &str, extra: Vec<Node>, attrs: Vec<(String, String)>) -> (String, Node) {
        let mut children = vec![Node::Text(key.to_string())];
        children.extend(extra);
        (
            key.to_string(),
            Node::Element {
                tag: "li",
                attrs,
                children,
            },
        )
    }

    fn seed_wrap(children: Vec<Node>) -> Node {
        Node::Element {
            tag: "div",
            attrs: vec![],
            children,
        }
    }

    fn bad_attrs() -> Vec<(String, String)> {
        vec![
            ("onclick".to_string(), "x()".to_string()),
            ("href".to_string(), "javascript:alert(1)".to_string()),
            ("srcset".to_string(), "javascript:x 1x".to_string()),
            ("class".to_string(), "ok".to_string()),
        ]
    }

    #[test]
    fn take_keyed_list_nodes_sanitized_matches_reference() {
        let flat = seed_wrap(vec![seed_list(
            "a",
            vec![
                seed_row("1", vec![], vec![]),
                seed_row("2", vec![], bad_attrs()),
            ],
        )]);
        let multi = seed_wrap(vec![
            seed_list("a", vec![seed_row("1", vec![], bad_attrs())]),
            Node::Text("t".into()),
            Node::RawHtml("<b>".into()),
            seed_list("b", vec![seed_row("x", vec![], vec![])]),
        ]);
        let inner2 = seed_list("c", vec![seed_row("z", vec![], bad_attrs())]);
        let inner1 = seed_list("b", vec![seed_row("y", vec![inner2], bad_attrs())]);
        let nested = seed_wrap(vec![seed_list(
            "a",
            vec![seed_row("1", vec![inner1], bad_attrs())],
        )]);
        let dup = seed_wrap(vec![
            seed_list("a", vec![seed_row("1", vec![], vec![])]),
            seed_list("a", vec![seed_row("2", vec![], bad_attrs())]),
        ]);
        let root_list = seed_list("r", vec![seed_row("1", vec![], bad_attrs())]);
        let cases = vec![
            flat,
            multi,
            nested,
            dup,
            root_list,
            Node::Text("only".into()),
            Node::RawHtml("<i>".into()),
            seed_wrap(vec![]),
        ];
        for view in cases {
            let expected = reference_seed(&view);
            let got = take_keyed_list_nodes_sanitized(view.clone());
            assert_eq!(got, expected, "view: {view:?}");
            let to_map =
                |v: Vec<(String, Node)>| v.into_iter().collect::<std::collections::HashMap<_, _>>();
            assert_eq!(to_map(got), to_map(expected));
        }
    }

    /// 所有版 [`super::compose_achieved_children`] を借用入力で呼ぶテスト用アダプタ。
    fn compose_achieved_children(
        old_items: &[(String, Node)],
        new_items: &[(String, Node)],
        outcome: &ApplyOutcome,
    ) -> Vec<Node> {
        super::compose_achieved_children(
            old_items.iter().map(|(_, n)| n.clone()).collect(),
            new_items.iter().map(|(_, n)| n.clone()).collect(),
            &outcome.stale_update_keys,
            &outcome.failed_inserts,
            outcome.achieved_nodes.clone(),
        )
    }

    /// 所有版へ置き換える前の実装（`final_keys` 駆動・全行 clone）。差分テストの参照実装。
    fn legacy_compose_achieved_children(
        old_items: &[(String, Node)],
        new_items: &[(String, Node)],
        outcome: &ApplyOutcome,
    ) -> Vec<Node> {
        let old_by_key: std::collections::HashMap<&str, &Node> =
            old_items.iter().map(|(k, n)| (k.as_str(), n)).collect();
        let new_by_key: std::collections::HashMap<&str, &Node> =
            new_items.iter().map(|(k, n)| (k.as_str(), n)).collect();
        outcome
            .final_keys
            .iter()
            .filter_map(|key| {
                if outcome.stale_update_keys.contains(key) {
                    return old_by_key.get(key.as_str()).map(|n| (*n).clone());
                }
                let new_node = new_by_key.get(key.as_str())?;
                if let Some(achieved) = outcome.achieved_nodes.get(key) {
                    Some(achieved.clone())
                } else {
                    Some(sanitize_node_for_achieved(new_node))
                }
            })
            .collect()
    }

    /// `Vec<(key, value)>` を土台にした `KeyedListDom` の native モック。
    ///
    /// `value` はテスト用のダミーペイロード（既存ノード同一性の代わりに
    /// key の等価性で同一ノードかどうかを判定できれば十分なため、
    /// `Handle`/`NewNode` はともに `String`（key そのもの）で表す）。
    /// `calls` が [`apply_ops`] を通じて発生した DOM 操作呼び出し回数
    /// （メソッドごとの内訳）を数える。
    #[derive(Default)]
    struct CountingDom {
        items: Vec<String>,
        calls: CallCounts,
        /// キーごとの現在の属性集合（`sync_attrs` テスト用）。
        attrs: std::collections::HashMap<String, Vec<(String, String)>>,
        /// キーごとの現在の子ノード内容（`replace_item_children` テスト用）。
        /// `apply_ops`（`Update` を発行しない）経路では未使用のまま。
        children: std::collections::HashMap<String, Vec<Node>>,
        /// `replace_item_children` に構築失敗（`RawHtml` 混入相当）を
        /// 注入するキー集合。ロールバック契約テスト用のフック。
        fail_replace_children_for: std::collections::HashSet<String>,
        /// `replace_root` に DOM 操作失敗（`insert_before`/`remove_child`
        /// いずれかの失敗相当）を注入するキー集合。呼び出し元（`apply_ops_with_items`）
        /// 側の `resync_required` 反映テスト用のフック（`RootReplaceDom`
        /// レベルの挙動細分は `replace_root_node` 専用の
        /// `VecRootReplace` モックが担う）。
        fail_replace_root_for: std::collections::HashSet<String>,
        /// `insert_before_batch` に実 DOM 挿入失敗を注入するキー集合（バッチ
        /// 中のいずれかのキーが含まれていれば区間全体を失敗させる）。
        /// 呼び出し元（`apply_ops`/`apply_ops_with_items`）側の未達成反映テスト用の
        /// フック。
        fail_insert_before_batch_for: std::collections::HashSet<String>,
        /// `move_before` に実 DOM 移動失敗を注入するキー集合（同上）。
        fail_move_before_for: std::collections::HashSet<String>,
        /// `remove_child` に実 DOM 削除失敗を注入するキー集合（同上）。
        fail_remove_child_for: std::collections::HashSet<String>,
        /// `sync_attrs` 内の `setAttribute` 相当に実行時失敗（不正な属性名
        /// 等の `InvalidCharacterError` 相当）を注入する `(キー, 属性名)`
        /// 集合。該当エントリ
        /// では属性値の書き込みが失敗した扱いにする（現在値があればそれを
        /// 保持、無ければ追加されない）。
        fail_set_attribute_for: std::collections::HashSet<(String, String)>,
        /// `sync_attrs` 内の `removeAttribute` 相当に実行時失敗を注入する
        /// `(キー, 属性名)` 集合（同上）。該当エントリは `new_attrs` に
        /// 含まれなくなっても実 DOM 上に残存する扱いにする。
        fail_remove_attribute_for: std::collections::HashSet<(String, String)>,
        /// `tag_name` が返すキーごとのライブタグ名。未セットのキーは `"li"`
        /// を返す既定値とする（本ファイルのテストヘルパー `item`/`items_n`
        /// が構築するアイテムのタグと一致させ、タグ一致判定を変更した
        /// 既存テスト群を無改修のまま通す狙い。タグ不一致を検証する
        /// テストは新しいタグ、または本フィールドを明示的に上書きする）。
        tags: std::collections::HashMap<String, String>,
        /// `clear_children` に実 DOM クリア失敗を注入するフラグ（`false` を
        /// 返すオーバーライドの回帰テスト用）。
        fail_clear_children: bool,
        /// `create_items_from_template` を常に `None`（本経路非対応、既定
        /// 実装と同じ挙動）に固定するフラグ（イシュー #1385。テンプレート
        /// 構築失敗時の個別生成フォールバック回帰テスト用）。
        force_template_path_unavailable: bool,
    }

    #[derive(Default, Debug, Clone, Copy)]
    struct CallCounts {
        first_element_child: usize,
        next_element_sibling: usize,
        item_key: usize,
        create_item: usize,
        insert_before_batch: usize,
        move_before: usize,
        remove_child: usize,
        child_at: usize,
        sync_attrs: usize,
        replace_item_children: usize,
        find_by_key: usize,
        replace_root: usize,
        tag_name: usize,
        clear_children: usize,
        /// `create_items_from_template` の呼び出し回数（イシュー #1385。
        /// 総計 `total()` には含めない: このモックは `Some` を返す限り
        /// 内部で `create_item` 個別呼び出しを一切行わない〔行プロトタイプ
        /// clone 経路が個別ノード生成を代替する本体〕ため、`total()`
        /// （実 DOM 呼び出し合計として既存テストが固定している値）へ
        /// 混ぜると既存の 1,000 行系コスト固定テストの数値契約を変えて
        /// しまう。本フィールドは新規テストが個別に検証する）。
        create_items_from_template: usize,
    }

    impl CallCounts {
        /// 実 DOM 呼び出しに数える全メソッドの合計
        /// （`item_key` は `get_attribute` 相当で実 DOM 呼び出しを伴うため
        /// 合計に含める。`insert_before_batch` はイシュー #1320 で連続
        /// Insert 区間 1 件につき 1 回に集約されるため、旧
        /// `insert_before`（アイテム 1 件ごとに 1 回）より少ない回数になる。
        /// 1,000 行 create の上限値コメントの内訳と対応する）。
        /// `sync_attrs`/`replace_item_children`（`Update` 適用が呼ぶ）は、
        /// 既存の `apply_ops` 系コスト固定テストが `Update` を発行しない
        /// `diff_keys` のみを使うため常に 0 のままで、既存テストの数値に影響しない
        /// （`apply_ops_with_items` 系のコスト固定テストが対象）。`find_by_key` は
        /// `Remove`/`Move`/`Update` が呼び、`tag_name` は `Update` 適用が 1 件に
        /// つき 1 回呼ぶ。
        fn total(&self) -> usize {
            self.first_element_child
                + self.next_element_sibling
                + self.item_key
                + self.create_item
                + self.insert_before_batch
                + self.move_before
                + self.remove_child
                + self.child_at
                + self.sync_attrs
                + self.replace_item_children
                + self.find_by_key
                + self.replace_root
                + self.tag_name
                + self.clear_children
        }
    }

    impl KeyedListDom for CountingDom {
        type Handle = String;
        type NewNode = String;

        fn first_element_child(&mut self) -> Option<Self::Handle> {
            self.calls.first_element_child += 1;
            self.items.first().cloned()
        }

        fn next_element_sibling(&mut self, child: &Self::Handle) -> Option<Self::Handle> {
            self.calls.next_element_sibling += 1;
            let pos = self.items.iter().position(|k| k == child)?;
            self.items.get(pos + 1).cloned()
        }

        fn item_key(&mut self, child: &Self::Handle) -> Option<String> {
            self.calls.item_key += 1;
            Some(child.clone())
        }

        fn child_at(&mut self, index: usize) -> Option<Self::Handle> {
            self.calls.child_at += 1;
            self.items.get(index).cloned()
        }

        fn create_item(&mut self, key: &str) -> Option<Self::NewNode> {
            self.calls.create_item += 1;
            Some(key.to_string())
        }

        /// テストモック実装（イシュー #1385）。`force_template_path_unavailable`
        /// が立っていれば既定実装と同じ `None`（本経路非対応）を返し、
        /// 呼び出し元の個別生成フォールバックを検証できるようにする。
        /// それ以外は `items` のキー列をそのまま `(key, key)` の
        /// `(String, NewNode)` 列へ変換して常に成功させる（`Handle`/
        /// `NewNode` がいずれも `String`（key そのもの）という本モックの
        /// 単純化に合わせた最小実装。`create_item` を経由しないことが
        /// 「行プロトタイプ clone が個別ノード生成を代替する」経路の
        /// テスト上の表現）。
        fn create_items_from_template(
            &mut self,
            _template: &fandhe_frontend_core::keyed::template::ItemTemplate,
            items: &[(&str, &Node)],
        ) -> Option<Vec<(String, Self::NewNode)>> {
            self.calls.create_items_from_template += 1;
            if self.force_template_path_unavailable {
                return None;
            }
            Some(
                items
                    .iter()
                    .map(|(k, _)| (k.to_string(), k.to_string()))
                    .collect(),
            )
        }

        fn insert_before_batch(
            &mut self,
            _start_index: usize,
            items: Vec<(String, Self::NewNode)>,
            reference: Option<&Self::Handle>,
        ) -> bool {
            self.calls.insert_before_batch += 1;
            if items
                .iter()
                .any(|(key, _)| self.fail_insert_before_batch_for.contains(key))
            {
                // 実 DOM 挿入失敗を模擬: `items`/`self.items` のいずれも
                // 変更せず `false` を返す（トレイト契約「失敗時は DOM・
                // 内部キャッシュとも無変更」）。
                return false;
            }
            let start = match reference {
                Some(r) => self
                    .items
                    .iter()
                    .position(|k| k == r)
                    .unwrap_or(self.items.len()),
                None => self.items.len(),
            };
            for (pos, (_key, node)) in (start..).zip(items) {
                self.items.insert(pos, node);
            }
            true
        }

        fn move_before(
            &mut self,
            _index: usize,
            key: &str,
            child: &Self::Handle,
            reference: Option<&Self::Handle>,
        ) -> bool {
            self.calls.move_before += 1;
            if self.fail_move_before_for.contains(key) {
                // 実 DOM 移動失敗を模擬: `self.items` を一切変更せず `false`
                // を返す。
                return false;
            }
            let from = self
                .items
                .iter()
                .position(|k| k == child)
                .expect("move_before の対象は事前に find_by_key で存在確認済みのはず");
            let removed = self.items.remove(from);
            let pos = match reference {
                Some(r) => self
                    .items
                    .iter()
                    .position(|k| k == r)
                    .unwrap_or(self.items.len()),
                None => self.items.len(),
            };
            self.items.insert(pos, removed);
            true
        }

        fn remove_child(&mut self, _key: &str, child: &Self::Handle) -> bool {
            self.calls.remove_child += 1;
            if self.fail_remove_child_for.contains(child) {
                // 実 DOM 削除失敗を模擬: `self.items` を一切変更せず `false`
                // を返す。
                return false;
            }
            if let Some(pos) = self.items.iter().position(|k| k == child) {
                self.items.remove(pos);
            }
            true
        }

        /// `self.tags`（未セットなら既定値 `"li"`）を返す（`struct CountingDom`
        /// doc・`KeyedListDom::tag_name` doc 参照）。
        fn tag_name(&mut self, child: &Self::Handle) -> String {
            self.calls.tag_name += 1;
            self.tags
                .get(child)
                .cloned()
                .unwrap_or_else(|| "li".to_string())
        }

        /// 実 DOM の `sync_attrs`（`crate::keyed_dom::WebSysKeyedDom`）を
        /// 模擬する: `self.attrs` を「ライブ DOM の実属性列挙」の代理と
        /// して扱う。削除判定は `self.attrs`（`old_attrs` キャッシュでは
        /// なく）から `reserved_attr`・`new_attrs` 側の名前を除いた全件を
        /// 候補とする（hydrate 由来のライブ属性
        /// ドリフト、`old_attrs` に無いが `self.attrs` にはある属性も削除
        /// 対象になることを検証できる）。ポリシー拒否（`is_attr_write_rejected`、
        /// `web-sys` 実装と同一の述語）・実行時失敗注入
        /// （`fail_set_attribute_for`/`fail_remove_attribute_for`）の
        /// いずれでも書き込みが skip され、`self.attrs` は「実際に達成
        /// できた状態」のみを反映するよう更新する。戻り値は
        /// `KeyedListDom::sync_attrs` doc「決定的な正規化契約」と同じ手順
        /// （合成は `new_attrs`/`old_attrs` の表記基準の個別照会、削除
        /// 判定のみライブ列挙基準）で合成する。
        fn sync_attrs(
            &mut self,
            child: &Self::Handle,
            reserved_attr: &str,
            old_attrs: &[(String, String)],
            new_attrs: &[(String, String)],
        ) -> Vec<(String, String)> {
            self.calls.sync_attrs += 1;
            let mut current = self.attrs.remove(child).unwrap_or_default();

            // 削除判定: ライブ状態の代理である `current` の列挙から
            // `reserved_attr`・`new_attrs` 側の名前を除いたものを削除候補
            // とする（`old_attrs` は削除判定に使わない）。属性名の比較は大小文字を
            // 区別しない
            // （`eq_ignore_ascii_case`、`KeyedListDom::sync_attrs` doc
            // 「削除判定の基準」参照）。
            let removal_candidates: Vec<String> = current
                .iter()
                .map(|(name, _)| name.clone())
                .filter(|name| {
                    !name.eq_ignore_ascii_case(reserved_attr)
                        && !new_attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
                })
                .collect();
            for name in &removal_candidates {
                if self
                    .fail_remove_attribute_for
                    .contains(&(child.clone(), name.clone()))
                {
                    // 実行時失敗を模擬: 現在値を残したまま skip する。
                    continue;
                }
                current.retain(|(k, _)| k != name);
            }

            for (name, value) in new_attrs {
                if name.eq_ignore_ascii_case(reserved_attr) {
                    // 多層防御: 呼び出し元が既に除外済みの前提だが、万一
                    // 予約属性が紛れ込んでも書き込まない。
                    continue;
                }
                if is_attr_write_rejected(name, value) {
                    // ポリシー拒否を模擬: 現在値（旧値、または未追加なら
                    // 不在）をそのまま保持する。
                    continue;
                }
                if self
                    .fail_set_attribute_for
                    .contains(&(child.clone(), name.clone()))
                {
                    // 実行時失敗を模擬: 現在値（旧値、または未追加なら
                    // 不在）をそのまま保持する。
                    continue;
                }
                if let Some(entry) = current.iter_mut().find(|(k, _)| k == name) {
                    entry.1 = value.clone();
                } else {
                    current.push((name.clone(), value.clone()));
                }
            }

            self.attrs.insert(child.clone(), current.clone());

            // `get_attribute` 相当の個別照会（`current` への線形探索）で
            // 決定的に合成する（`KeyedListDom::sync_attrs` doc「決定的な
            // 正規化契約」の手順 1・2 と同一のロジック。手順 2 は削除判定の
            // `removal_candidates` を走査する）。
            let get = |name: &str| {
                current
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
            };
            let mut achieved: Vec<(String, String)> = Vec::with_capacity(new_attrs.len());
            for (name, value) in new_attrs {
                if name.eq_ignore_ascii_case(reserved_attr) {
                    continue;
                }
                if let Some(actual) = get(name) {
                    achieved.push((
                        name.clone(),
                        if &actual == value {
                            value.clone()
                        } else {
                            actual
                        },
                    ));
                }
            }
            // 残存（削除失敗）属性: `old_attrs` に同名エントリがあるものを
            // `old_attrs` の順序で先に並べ、それ以外（hydrate 由来のライブ
            // 専用属性）は `removal_candidates` の列挙順で末尾に追加する。
            let mut residual_order: Vec<String> = Vec::new();
            for (name, _) in old_attrs {
                if removal_candidates.contains(name) && !residual_order.contains(name) {
                    residual_order.push(name.clone());
                }
            }
            for name in &removal_candidates {
                if !residual_order.contains(name) {
                    residual_order.push(name.clone());
                }
            }
            for name in &residual_order {
                if let Some(actual) = get(name) {
                    achieved.push((name.clone(), actual));
                }
            }
            achieved
        }

        fn replace_item_children(&mut self, child: &Self::Handle, new_children: &[Node]) -> bool {
            self.calls.replace_item_children += 1;
            if self.fail_replace_children_for.contains(child) {
                // 構築失敗を模擬: ライブ側の `children` を一切変更せず
                // `false` を返す（本トレイトの fail-closed 契約、モジュール
                // doc「Update op の DOM 適用」参照）。
                return false;
            }
            self.children.insert(child.clone(), new_children.to_vec());
            true
        }

        /// `Handle`/`NewNode` がともに `String`（key そのもの）であるため、
        /// `old` を `new` へ置き換えるのは `items` 内の該当位置の値を
        /// 差し替えるだけで表現できる（`old` の位置を保ったまま `new` へ
        /// 差し替える契約、`replace_root` トレイト doc 参照）。
        /// `fail_replace_root_for` に含まれるキーは DOM 操作失敗を模擬し、
        /// `items` を一切変更せず `false` を返す（呼び出し元
        /// `apply_ops_with_items` が `resync_required` を正しく立てる
        /// ことを確認するためのフック）。
        fn replace_root(&mut self, old: &Self::Handle, key: &str, new: Self::NewNode) -> bool {
            self.calls.replace_root += 1;
            if self.fail_replace_root_for.contains(key) {
                return false;
            }
            if let Some(pos) = self.items.iter().position(|k| k == old) {
                self.items[pos] = new;
            }
            true
        }

        /// `items` への直接の線形走査（実 DOM 呼び出しに相当するものは
        /// 伴わない、本 struct が `Vec` のみで完結する native モックである
        /// ことそのものが「実 DOM を問い合わせない」契約を体現する。
        /// `web-sys` 実装 [`crate::keyed_dom::WebSysKeyedDom::find_by_key`]
        /// は初回のみ実 DOM を走査してキャッシュを構築し、以降は同様に
        /// 実 DOM 非依存の走査で解決する契約であり、本モックは「初回構築
        /// 後は実 DOM 呼び出しゼロ」という性質のみを模している）。
        fn find_by_key(&mut self, key: &str) -> Option<(usize, Self::Handle)> {
            self.calls.find_by_key += 1;
            self.items
                .iter()
                .position(|k| k.as_str() == key)
                .map(|pos| (pos, self.items[pos].clone()))
        }

        /// `web-sys` 実装（`textContent` クリア 1 回）を模擬する
        /// オーバーライド（イシュー #1373）: `first_element_child`/
        /// `remove_child` を経由せず `self.items`/`attrs`/`children` を
        /// 直接空にする（呼び出し回数を 1 回に固定するのが目的で、既定実装
        /// の per-item フォールバックとは意図的に異なる実装にする）。
        /// `fail_clear_children` セット時は何も変更せず `false` を返す
        /// （トレイト契約「失敗時は内部キャッシュを更新してはならない」の
        /// 回帰テスト用）。
        fn clear_children(&mut self) -> bool {
            self.calls.clear_children += 1;
            if self.fail_clear_children {
                return false;
            }
            self.items.clear();
            self.attrs.clear();
            self.children.clear();
            true
        }
    }

    /// [`CountingDom`] の `ChildNodeDom` 実装（イシュー #1381）。
    ///
    /// 本モックは `self.children`（キーごとの子ノード内容の代理）を
    /// `web_sys::Node` 相当の個別ハンドルへ分解する手段を持たないため、
    /// `child_list_len` は常に 0 を返す**恒常フォールバック**実装
    /// とする。これにより [`diff_children`] のライブ観測チェック
    /// （`child_list_len(list) != expected_len`）が非空の子ノード列
    /// を持つあらゆるスコープで即座に不一致となり、常に narrow fallback
    /// （[`KeyedListDom::replace_item_children`]）へ倒れる。この挙動は
    /// 本イシュー #1381 導入前の `apply_ops_with_items` が常に
    /// `replace_item_children` を呼んでいた挙動と完全に一致するため、
    /// 既存の `CountingDom` ベースのテスト群は無改修のまま通る（子ノードが
    /// 空の場合のみ `same_shape` が早期に `Ok(vec![])` を返しライブ観測を
    /// 経由しない）。per-child diff エンジン自体の単体テストは専用の
    /// `MockChildDom`（後述）が担う。
    impl ChildNodeDom for CountingDom {
        type ChildHandle = String;

        type ChildList = String;

        fn child_list(&mut self, parent: &Self::Handle) -> Self::ChildList {
            parent.clone()
        }

        fn child_list_len(&mut self, _list: &Self::ChildList) -> usize {
            0
        }

        fn child_list_item(
            &mut self,
            _list: &Self::ChildList,
            _index: usize,
        ) -> Option<Self::ChildHandle> {
            None
        }

        fn child_kind(&mut self, _node: &Self::ChildHandle) -> ChildNodeKind {
            ChildNodeKind::Other
        }

        fn as_element(&mut self, _node: &CheckedChild<Self::ChildHandle>) -> Option<Self::Handle> {
            None
        }

        fn set_text_data(&mut self, _node: &CheckedChild<Self::ChildHandle>, _value: &str) -> bool {
            false
        }

        fn text_data(&mut self, _node: &CheckedChild<Self::ChildHandle>) -> String {
            String::new()
        }
    }

    /// `clear_children` の per-item フォールバック実装（`first_element_child`/
    /// `remove_child` による走査）を検証する専用モック。「per-item
    /// フォールバックを選ぶ実装でも全ノード除去契約を満たせる」実装例の
    /// 位置づけで、[`CountingDom`] は 1 回の `set_text_content` 相当
    /// オーバーライドを持つため、per-item 走査そのものの契約は本モックでのみ
    /// 検証できる。
    #[derive(Default)]
    struct DefaultClearDom {
        items: Vec<String>,
        first_element_child_calls: usize,
        remove_child_calls: usize,
        /// `first_element_child`/`remove_child`（要素のみを走査する API）
        /// では検出できない非要素の子ノード（要素間のテキストノード等）
        /// の代理カウンタ。`clear_children` は per-item 走査に加えて本
        /// フィールドも明示的にクリアすることで、「要素だけ走査して
        /// テキストノードを残したまま `true` を返す」シナリオが
        /// 再発しないことを機械的に固定する。
        stray_text_nodes: usize,
    }

    impl KeyedListDom for DefaultClearDom {
        type Handle = String;
        type NewNode = String;

        fn first_element_child(&mut self) -> Option<Self::Handle> {
            self.first_element_child_calls += 1;
            self.items.first().cloned()
        }

        fn next_element_sibling(&mut self, child: &Self::Handle) -> Option<Self::Handle> {
            let pos = self.items.iter().position(|k| k == child)?;
            self.items.get(pos + 1).cloned()
        }

        fn item_key(&mut self, child: &Self::Handle) -> Option<String> {
            Some(child.clone())
        }

        fn child_at(&mut self, index: usize) -> Option<Self::Handle> {
            self.items.get(index).cloned()
        }

        fn create_item(&mut self, key: &str) -> Option<Self::NewNode> {
            Some(key.to_string())
        }

        fn insert_before_batch(
            &mut self,
            _start_index: usize,
            _items: Vec<(String, Self::NewNode)>,
            _reference: Option<&Self::Handle>,
        ) -> bool {
            unreachable!("本テストは全キー削除のみを exercise するため Insert 系は呼ばれない")
        }

        fn move_before(
            &mut self,
            _index: usize,
            _key: &str,
            _child: &Self::Handle,
            _reference: Option<&Self::Handle>,
        ) -> bool {
            unreachable!("本テストは全キー削除のみを exercise するため Move は呼ばれない")
        }

        fn remove_child(&mut self, _key: &str, child: &Self::Handle) -> bool {
            self.remove_child_calls += 1;
            if let Some(pos) = self.items.iter().position(|k| k == child) {
                self.items.remove(pos);
            }
            true
        }

        fn tag_name(&mut self, _child: &Self::Handle) -> String {
            "li".to_string()
        }

        fn sync_attrs(
            &mut self,
            _child: &Self::Handle,
            _reserved_attr: &str,
            _old_attrs: &[(String, String)],
            new_attrs: &[(String, String)],
        ) -> Vec<(String, String)> {
            new_attrs.to_vec()
        }

        fn replace_item_children(&mut self, _child: &Self::Handle, _new_children: &[Node]) -> bool {
            true
        }

        fn find_by_key(&mut self, key: &str) -> Option<(usize, Self::Handle)> {
            self.items
                .iter()
                .position(|k| k.as_str() == key)
                .map(|pos| (pos, self.items[pos].clone()))
        }

        fn replace_root(&mut self, _old: &Self::Handle, _key: &str, _new: Self::NewNode) -> bool {
            true
        }

        /// per-item フォールバック（`first_element_child`/`remove_child`）に
        /// 加えて `stray_text_nodes`（非要素の子ノードの代理）も明示的に
        /// クリアする。要素のみを走査する API の組み合わせだけでは
        /// 「全子ノード」契約（トレイト doc 参照）を満たせないため、
        /// per-item フォールバックを選ぶ実装はこのような追加クリアが
        /// 必須であることを示す実装例。
        fn clear_children(&mut self) -> bool {
            while let Some(child) = self.first_element_child() {
                let key = child.clone();
                if !self.remove_child(&key, &child) {
                    return false;
                }
            }
            self.stray_text_nodes = 0;
            true
        }
    }

    fn keys_n(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("k{i}")).collect()
    }

    // --- コスト固定テスト（イシュー #1318 本体、#1319 で上限を O(n) 相当へ
    // 絞り直し済み） ---
    //
    // イシュー #1319（`child_at` をブラウザの `HTMLCollection::item()` の
    // 計算量保証に依存しない O(1) 参照へ置換、`KeyedListDom::child_at` doc
    // 参照）で挿入位置解決が O(index) の sibling 走査から解放されたため、
    // 上限値は「実測値 + 小さな余裕」で O(n) 相当へ絞った。この上限を
    // 上回る場合は O(1) 化の退行（sibling 走査の再混入・定数倍の悪化）を
    // 意味する。

    /// 空 → 1,000 行の create: 1,000 件すべてが「index 0..1,000 の単一
    /// 連続 Insert 区間」として検出されるため、DOM 操作の総呼び出し回数は
    /// 実測 1,003 回（内訳: `first_element_child` 1 回（初期の
    /// `dom_item_keys` 読み。旧キー列が空のため 1 回で `None` が返り
    /// ループ本体は回らない）+ `child_at` 1 回（区間確定後の参照ノード
    /// 解決、1 回だけ）+ `create_item` 1,000 回 + `insert_before_batch`
    /// 1 回（イシュー #1320: 挿入系の JS 境界呼び出しが 1,000 回 → 1 回へ
    /// 集約される）) に対して余裕を持った上限（1,200 回）で固定する。
    /// イシュー #1319 適用後（バッチ集約前）は同条件で実測 2,001 回
    /// （`child_at`/`insert_before` が各 1,000 回）、さらに旧
    /// `nth_element_child` 実装（イシュー #1318 以前）では実測 502,501 回
    /// だった（イシュー #1318 の元コメント参照）。
    #[test]
    fn apply_ops_create_1000_rows_from_empty_stays_linear() {
        const N: usize = 1_000;
        let mut dom = CountingDom::default();
        let new_keys = keys_n(N);

        apply_ops(&mut dom, &new_keys);

        assert_eq!(
            dom.items, new_keys,
            "適用後のキー列は新しい並びと一致するはず"
        );
        let total = dom.calls.total();
        assert!(
            total <= 1_200,
            "1,000 行 create の DOM 操作総数は 1,200 回以内のはず \
             （実測: {total}、内訳: {:?}）。連続 Insert 区間の \
             DocumentFragment 集約（イシュー #1320）からの退行を検知する \
             上限",
            dom.calls
        );
        assert_eq!(
            dom.calls.insert_before_batch, 1,
            "1,000 件の連続 Insert は単一区間へ集約され、挿入系の \
             呼び出しは 1 回に収まるはず（内訳: {:?}）",
            dom.calls
        );
    }

    /// 既存 1,000 行の先頭へ 1 件挿入: 区間サイズが 1 件のため
    /// `insert_before_batch` の呼び出し回数自体は旧 `insert_before` と
    /// 変わらず 1 回のまま。実測 2,004 回（`first_element_child` 1 回、
    /// `next_element_sibling` 1,000 回（`dom_item_keys` の初期走査）、
    /// `item_key` 1,000 回、`child_at`/`create_item`/`insert_before_batch`
    /// 各 1 回）に対して 2 割強のタイトな上限（2,500 回）で固定する
    /// （create 1,000 行のようなグローバル余裕は与えない: 単発挿入で
    /// O(n²) 的な重複走査が紛れ込んだ場合に即座に検知するため）。
    #[test]
    fn apply_ops_prepend_one_to_1000_rows_stays_linear() {
        const N: usize = 1_000;
        let mut dom = CountingDom {
            items: keys_n(N),
            ..Default::default()
        };
        let old_keys = keys_n(N);
        let mut new_keys = vec!["new".to_string()];
        new_keys.extend(old_keys.iter().cloned());

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
        let total = dom.calls.total();
        assert!(
            total <= 2_500,
            "先頭 1 件挿入の DOM 操作総数は 2,500 回以内のはず（実測: {total}、\
             内訳: {:?}）",
            dom.calls
        );
        assert_eq!(dom.calls.insert_before_batch, 1);
    }

    /// 既存 1,000 行の末尾へ 1 件挿入: `child_at(index=1000)` は
    /// `Vec::get` の単一呼び出しで完結するため、全 sibling 走査が無く、
    /// 実測 2,004 回（先頭挿入と同一内訳: `first_element_child`
    /// 1 回 + `next_element_sibling` 1,000 回 + `item_key` 1,000 回 +
    /// `child_at`/`create_item`/`insert_before_batch` 各 1 回）になる。
    /// +2 割強のタイトな上限（2,500 回）で固定する。
    #[test]
    fn apply_ops_append_one_to_1000_rows_stays_linear() {
        const N: usize = 1_000;
        let mut dom = CountingDom {
            items: keys_n(N),
            ..Default::default()
        };
        let old_keys = keys_n(N);
        let mut new_keys = old_keys.clone();
        new_keys.push("new".to_string());

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
        let total = dom.calls.total();
        assert!(
            total <= 2_500,
            "末尾 1 件挿入の DOM 操作総数は 2,500 回以内のはず（実測: {total}、\
             内訳: {:?}）",
            dom.calls
        );
        assert_eq!(dom.calls.insert_before_batch, 1);
    }

    // --- 連続 Insert 区間検出そのものの回帰固定（イシュー #1320） ---

    /// 複数の独立した連続 Insert 区間（`[a,b]` → `[x,y,a,z,w,b]`）が、
    /// それぞれ別の `insert_before_batch` 呼び出しへ集約されること
    /// （区間 1: index 0,1 の `x,y`。区間 2: index 3,4 の `z,w`。既存
    /// `a`/`b` の間にある「一致済みのため op を持たない」区間で分断される
    /// ケース）。
    #[test]
    fn apply_ops_batches_each_disjoint_insert_run_separately() {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            ..Default::default()
        };
        let new_keys: Vec<String> = ["x", "y", "a", "z", "w", "b"]
            .into_iter()
            .map(String::from)
            .collect();

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
        assert_eq!(
            dom.calls.insert_before_batch, 2,
            "2 つの独立した連続 Insert 区間は別々に集約されるはず（内訳: {:?}）",
            dom.calls
        );
    }

    /// Insert 区間の途中に Move が挟まると区間が分断されること
    /// （`[a,c]` → `[x,c,a]`: index 0 で `x` の Insert、続いて index 1 で
    /// `c` の Move、index 2 で改めて `a` の Move。連続する `Insert` が
    /// 存在しないため `insert_before_batch` は毎回 1 件のバッチとして
    /// 個別に呼ばれる）。
    #[test]
    fn apply_ops_insert_run_is_split_by_interleaved_move() {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "c".to_string()],
            ..Default::default()
        };
        let new_keys: Vec<String> = ["x", "c", "a"].into_iter().map(String::from).collect();

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
        assert_eq!(
            dom.calls.insert_before_batch, 1,
            "この入力では Insert は 1 件のみのはず（内訳: {:?}）",
            dom.calls
        );
        assert!(
            dom.calls.move_before >= 1,
            "既存キーの並び替えは move_before 経由で行われるはず（内訳: {:?}）",
            dom.calls
        );
    }

    /// 区間中の一部項目で `create_item` が構築失敗（`None`）を返しても、
    /// 失敗した 1 件のみが未適用のまま skip され、成功した項目は
    /// 正しい並びで一括挿入されること（fail-closed skip の回帰固定、
    /// 本モジュール doc「セキュリティ不変条件の引き継ぎ」・[`apply_ops`]
    /// doc 参照）。
    #[derive(Default)]
    struct PoisonedCreateDom {
        inner: CountingDom,
        /// この key の `create_item` は常に `None` を返す
        /// （`web-sys` 実装での `RawHtml` 混入等の構築失敗を模す）。
        poisoned_key: String,
    }

    impl KeyedListDom for PoisonedCreateDom {
        type Handle = String;
        type NewNode = String;

        fn first_element_child(&mut self) -> Option<Self::Handle> {
            self.inner.first_element_child()
        }
        fn next_element_sibling(&mut self, child: &Self::Handle) -> Option<Self::Handle> {
            self.inner.next_element_sibling(child)
        }
        fn item_key(&mut self, child: &Self::Handle) -> Option<String> {
            self.inner.item_key(child)
        }
        fn child_at(&mut self, index: usize) -> Option<Self::Handle> {
            self.inner.child_at(index)
        }
        fn create_item(&mut self, key: &str) -> Option<Self::NewNode> {
            if key == self.poisoned_key {
                return None;
            }
            self.inner.create_item(key)
        }
        fn insert_before_batch(
            &mut self,
            start_index: usize,
            items: Vec<(String, Self::NewNode)>,
            reference: Option<&Self::Handle>,
        ) -> bool {
            self.inner
                .insert_before_batch(start_index, items, reference)
        }
        fn move_before(
            &mut self,
            index: usize,
            key: &str,
            child: &Self::Handle,
            reference: Option<&Self::Handle>,
        ) -> bool {
            self.inner.move_before(index, key, child, reference)
        }
        fn remove_child(&mut self, key: &str, child: &Self::Handle) -> bool {
            self.inner.remove_child(key, child)
        }
        fn tag_name(&mut self, child: &Self::Handle) -> String {
            self.inner.tag_name(child)
        }
        fn sync_attrs(
            &mut self,
            child: &Self::Handle,
            reserved_attr: &str,
            old_attrs: &[(String, String)],
            new_attrs: &[(String, String)],
        ) -> Vec<(String, String)> {
            self.inner
                .sync_attrs(child, reserved_attr, old_attrs, new_attrs)
        }
        fn replace_item_children(&mut self, child: &Self::Handle, new_children: &[Node]) -> bool {
            self.inner.replace_item_children(child, new_children)
        }
        fn find_by_key(&mut self, key: &str) -> Option<(usize, Self::Handle)> {
            self.inner.find_by_key(key)
        }
        fn replace_root(&mut self, old: &Self::Handle, key: &str, new: Self::NewNode) -> bool {
            self.inner.replace_root(old, key, new)
        }
        fn clear_children(&mut self) -> bool {
            self.inner.clear_children()
        }
    }

    /// [`PoisonedCreateDom`] の `ChildNodeDom` 実装（イシュー #1381）。
    /// `inner`（[`CountingDom`]）へ丸ごと委譲する（`create_item` のみを
    /// 差し替えるモックであり、per-child diff の走査手段には無関係）。
    impl ChildNodeDom for PoisonedCreateDom {
        type ChildHandle = String;

        type ChildList = String;

        fn child_list(&mut self, parent: &Self::Handle) -> Self::ChildList {
            self.inner.child_list(parent)
        }

        fn child_list_len(&mut self, list: &Self::ChildList) -> usize {
            self.inner.child_list_len(list)
        }

        fn child_list_item(
            &mut self,
            list: &Self::ChildList,
            index: usize,
        ) -> Option<Self::ChildHandle> {
            self.inner.child_list_item(list, index)
        }

        fn child_kind(&mut self, node: &Self::ChildHandle) -> ChildNodeKind {
            self.inner.child_kind(node)
        }

        fn as_element(&mut self, node: &CheckedChild<Self::ChildHandle>) -> Option<Self::Handle> {
            self.inner.as_element(node)
        }

        fn set_text_data(&mut self, node: &CheckedChild<Self::ChildHandle>, value: &str) -> bool {
            self.inner.set_text_data(node, value)
        }

        fn text_data(&mut self, node: &CheckedChild<Self::ChildHandle>) -> String {
            self.inner.text_data(node)
        }
    }

    #[test]
    fn apply_ops_skips_only_the_item_whose_create_item_fails_within_a_run() {
        let mut dom = PoisonedCreateDom {
            inner: CountingDom {
                items: vec!["a".to_string()],
                ..Default::default()
            },
            poisoned_key: "y".to_string(),
        };
        // 連続 Insert 区間 [x, y, z]（y のみ構築失敗）の直後に既存 a。
        let new_keys: Vec<String> = ["x", "y", "z", "a"].into_iter().map(String::from).collect();

        apply_ops(&mut dom, &new_keys);

        assert_eq!(
            dom.inner.items,
            vec!["x".to_string(), "z".to_string(), "a".to_string()],
            "構築失敗した y のみが未適用のまま skip され、x/z は成功して \
             正しい相対順序で挿入されるはず"
        );
        assert_eq!(
            dom.inner.calls.insert_before_batch, 1,
            "区間全体は 1 回の insert_before_batch へ集約されるはず（内訳: {:?}）",
            dom.inner.calls
        );
    }

    /// 実 DOM
    /// `[a,b]` → 新規列 `[x,b,a]` で `x` の構築が失敗するケースで、
    /// 後続の `Move{index:1,key:b}` が実 DOM 上の正しい参照ノードへ
    /// 解決され（`index_offset` 補正、[`apply_ops`] doc「未達成スロットの
    /// index 補正」参照）、1 回の適用で `[b,a]`（`x` を除いた正しい並び）へ
    /// 収束すること。さらに同じ view を再適用しても順序が変わらない
    /// （収束後は安定、繰り返し適用しても崩れない）ことも確認する。
    ///
    /// `index_offset` 補正が無いと、`Move{index:1,key:b}` が
    /// `child_at(1)` = `b` 自身を参照する自己参照の no-op になり、実 DOM は
    /// `[a,b]` のまま変化しない。
    #[test]
    fn apply_ops_converges_dom_order_when_leading_insert_construction_fails() {
        let mut dom = PoisonedCreateDom {
            inner: CountingDom {
                items: vec!["a".to_string(), "b".to_string()],
                ..Default::default()
            },
            poisoned_key: "x".to_string(),
        };
        let new_keys: Vec<String> = ["x", "b", "a"].into_iter().map(String::from).collect();

        apply_ops(&mut dom, &new_keys);

        assert_eq!(
            dom.inner.items,
            vec!["b".to_string(), "a".to_string()],
            "x の構築失敗を除いた正しい並び [b, a] へ 1 回の適用で収束するはず"
        );

        // 同じ view（x は引き続き構築失敗する）を再適用しても、既に正しい
        // 並びのため崩れない（収束後の安定性・冪等性の確認）。
        apply_ops(&mut dom, &new_keys);

        assert_eq!(
            dom.inner.items,
            vec!["b".to_string(), "a".to_string()],
            "収束後に同じ view を再適用しても並びが崩れないはず（冪等性）"
        );
    }

    /// 回帰固定: `apply_ops`
    /// （`diff_keys` のみを経由し実際には `Update` を発行し得ない経路）へ
    /// `KeyedOp::Update` を含む `ops` 列を直接注入しても `apply_ops_list`
    /// の走査がハングせず完走すること（`Update` arm が `i` を進めないと
    /// `while i < ops.len()` が無限ループする）。
    #[test]
    fn apply_ops_does_not_hang_when_ops_contain_an_update() {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            ..Default::default()
        };
        let ops = vec![
            KeyedOp::Update { key: "a" },
            KeyedOp::Move { index: 0, key: "b" },
        ];

        // 修正前はここで無限ループしテストがハングした。完走すれば修正の
        // 証跡になる（`KeyedListDom` に `Update` 用メソッドが無いため
        // 実際の内容反映は起きず、並び替えのみが反映される）。
        apply_ops_list(&mut dom, ops);

        assert_eq!(
            dom.items,
            vec!["b".to_string(), "a".to_string()],
            "Update op は no-op のまま skip され、後続の Move のみ適用されるはず"
        );
    }

    // --- 意味的一致の確認（モックとアルゴリズムが噛み合っていることの
    // 担保、上記コスト値の信頼性の裏付け） ---

    /// 削除: 対象キーのみが取り除かれ、他のキー列の順序は保たれる。
    #[test]
    fn apply_ops_removes_only_target_key() {
        let mut dom = CountingDom {
            items: keys_n(3),
            ..Default::default()
        };
        let new_keys = vec!["k0".to_string(), "k2".to_string()];

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
    }

    /// 移動: 既存キー集合のまま並びだけが変わる。
    #[test]
    fn apply_ops_reorders_existing_keys() {
        let mut dom = CountingDom {
            items: keys_n(3),
            ..Default::default()
        };
        let new_keys = vec!["k2".to_string(), "k0".to_string(), "k1".to_string()];

        apply_ops(&mut dom, &new_keys);

        assert_eq!(dom.items, new_keys);
    }

    // --- 実 DOM 操作失敗の未達成反映（`insert_before_batch`/`move_before`/
    // `remove_child` の失敗を未達成として反映する契約の回帰テスト） ---

    /// `insert_before_batch` が実 DOM 挿入失敗を返した場合、`apply_ops` は
    /// `false`（未達成）を返し、`items` キャッシュは無変更のまま
    /// （挿入されていないノードをキャッシュ上だけ「挿入済み」にしない）。
    #[test]
    fn apply_ops_returns_false_and_leaves_items_untouched_when_insert_before_batch_fails() {
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            fail_insert_before_batch_for: std::collections::HashSet::from(["b".to_string()]),
            ..Default::default()
        };
        let new_keys = vec!["a".to_string(), "b".to_string()];

        let fully_achieved = apply_ops(&mut dom, &new_keys);

        assert!(
            !fully_achieved,
            "挿入失敗があったので全体としては未達成のはず"
        );
        assert_eq!(
            dom.items,
            vec!["a".to_string()],
            "挿入失敗時は items キャッシュを一切変更してはならない"
        );
    }

    /// `move_before` が実 DOM 移動失敗を返した場合、`apply_ops` は
    /// `false`（未達成）を返し、対象キーは移動前の位置に残ったまま
    /// （移動していないのに移動済みとしてキャッシュを更新しない）。
    #[test]
    fn apply_ops_returns_false_and_leaves_order_untouched_when_move_before_fails() {
        let mut dom = CountingDom {
            items: keys_n(3),
            fail_move_before_for: std::collections::HashSet::from(["k2".to_string()]),
            ..Default::default()
        };
        let new_keys = vec!["k2".to_string(), "k0".to_string(), "k1".to_string()];

        let fully_achieved = apply_ops(&mut dom, &new_keys);

        assert!(!fully_achieved, "移動失敗があったので未達成のはず");
        assert_eq!(
            dom.items,
            keys_n(3),
            "移動失敗時は items キャッシュ（並び順）を一切変更してはならない"
        );
    }

    /// `remove_child` が実 DOM 削除失敗を返した場合、`apply_ops` は
    /// `false`（未達成）を返し、対象キーは items キャッシュに残ったまま
    /// （削除していないのに削除済みとしてキャッシュを更新しない）。
    #[test]
    fn apply_ops_returns_false_and_leaves_items_untouched_when_remove_child_fails() {
        let mut dom = CountingDom {
            items: keys_n(3),
            fail_remove_child_for: std::collections::HashSet::from(["k1".to_string()]),
            ..Default::default()
        };
        let new_keys = vec!["k0".to_string(), "k2".to_string()];

        let fully_achieved = apply_ops(&mut dom, &new_keys);

        assert!(!fully_achieved, "削除失敗があったので未達成のはず");
        assert_eq!(
            dom.items,
            keys_n(3),
            "削除失敗時は items キャッシュから対象キーを取り除いてはならない"
        );
    }

    // --- apply_ops_with_items（イシュー #1324、Update op の DOM 適用） ---

    use fandhe_frontend_core::{el, text};

    fn item(key: &str, text_value: &str) -> (String, Node) {
        (
            key.to_string(),
            el("li", vec![("data-key", key)], vec![text(text_value)]),
        )
    }

    /// テキストのみ変更の Update が発行され、`sync_attrs`/
    /// `replace_item_children` がちょうど 1 回ずつ呼ばれ、無関係な
    /// `create_item`/`insert_before_batch`/`remove_child` は発生しない
    /// （余分な DOM 操作が起きないことの確認）。
    #[test]
    fn apply_ops_with_items_updates_text_only_change_via_child_replacement() {
        let old_items = vec![item("a", "old")];
        let new_items = vec![item("a", "new")];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(outcome.final_keys, vec!["a".to_string()]);
        assert!(outcome.stale_update_keys.is_empty());
        assert!(
            !outcome.resync_required,
            "全 op が計画どおり適用できたはずなので再同期は不要のはず"
        );
        assert_eq!(
            dom.calls.sync_attrs, 1,
            "ルート属性が同値でも余分なライブ属性除去のため sync_attrs を呼ぶ"
        );
        assert_eq!(dom.calls.replace_item_children, 1);
        assert_eq!(dom.calls.create_item, 0);
        assert_eq!(dom.calls.insert_before_batch, 0);
        assert_eq!(dom.calls.remove_child, 0);
        assert_eq!(
            dom.children.get("a"),
            Some(&vec![text("new")]),
            "新しい子ノード内容が反映されているはず"
        );
        assert!(
            outcome.dom_mutated,
            "ライブ DOM への書き込み（sync_attrs/replace_item_children）を \
             試行したため true のはず（イシュー #1381、advisor 指摘の \
             回帰固定）"
        );
    }

    // --- ネストした keyed list の field 間キャッシュ無効化 ---

    /// `collect_nested_bind_list_fields` の直接単体テスト: 子孫に現れる
    /// keyed list マーカーの field 名を検出し、ルート自身のマーカーは
    /// 対象に含めない（ルートは呼び出し元が `new_list_node` の子要素から
    /// のみ走査する契約、`replace_list_element_for_tag_change` doc 参照）。
    #[test]
    fn collect_nested_bind_list_fields_finds_descendant_marker_only() {
        let nested = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid nested keyed list");
        let item_with_nested = el("li", vec![], vec![nested]);

        let found = collect_nested_bind_list_fields(&item_with_nested);
        assert_eq!(
            found,
            NestedFieldSet::from_iter(["children".to_string()]),
            "アイテムの子孫に現れた別 field のマーカーを検出するはず"
        );

        // ルート自身が keyed list マーカーを持つ場合（呼び出し元が
        // `new_list_node` 自身を渡してしまう誤用を想定した確認）は、
        // ルート自身のマーカーも子孫と同様に検出される（除外は本関数の
        // 責務ではなく呼び出し元が「子要素から走査する」ことで担保する
        // 契約であることの明示）。
        let root_itself = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "groups",
            vec![("g1".to_string(), item_with_nested)],
        )
        .expect("valid keyed list");
        let found_from_root = collect_nested_bind_list_fields(&root_itself);
        assert_eq!(
            found_from_root,
            NestedFieldSet::from_iter(["groups".to_string(), "children".to_string()]),
            "本関数自体はルート自身のマーカーも含めて検出する（除外は \
             呼び出し元の責務）"
        );
    }

    /// Insert（新規挿入）が成功すると、挿入されたアイテムの子孫に含まれる
    /// 別 field のマーカーが `invalidated_nested_fields` へ記録される
    /// （`ApplyOutcome::invalidated_nested_fields` doc 参照）。
    #[test]
    fn apply_ops_with_items_records_invalidated_nested_field_on_insert() {
        let nested = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid nested keyed list");
        let old_items: Vec<(String, Node)> = vec![];
        let new_items = vec![(
            "g1".to_string(),
            el("li", vec![("data-key", "g1")], vec![nested]),
        )];
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            outcome.invalidated_nested_fields,
            NestedFieldSet::from_iter(["children".to_string()]),
            "新規挿入されたアイテムの子孫に含まれる別 field のマーカーが \
             記録されるはず"
        );
    }

    /// 内容変更のみの Update（`replace_item_children` 経由、タグ変更なし）
    /// が成功すると、アイテムの新しい子ノード列に含まれる別 field の
    /// マーカーが `invalidated_nested_fields` へ記録される。
    #[test]
    fn apply_ops_with_items_records_invalidated_nested_field_on_content_update() {
        let nested_old = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("old")]))],
        )
        .expect("valid nested keyed list");
        let nested_new = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("new")]))],
        )
        .expect("valid nested keyed list");
        let old_items = vec![(
            "g1".to_string(),
            el("li", vec![("data-key", "g1")], vec![nested_old]),
        )];
        let new_items = vec![(
            "g1".to_string(),
            el("li", vec![("data-key", "g1")], vec![nested_new]),
        )];
        let mut dom = CountingDom {
            items: vec!["g1".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(dom.calls.replace_item_children, 1);
        assert_eq!(
            outcome.invalidated_nested_fields,
            NestedFieldSet::from_iter(["children".to_string()]),
            "内容変更の Update で再構築されたアイテムの子孫に含まれる別 \
             field のマーカーが記録されるはず"
        );
    }

    /// 回帰固定: `resync_required`
    /// が立つ**前**に成功していた op（`g1` の内容変更 Update、ネストした
    /// `children` field のマーカーを含む）で記録された
    /// `invalidated_nested_fields` は、後続の op（`g2` の Update 対象が
    /// ライブ DOM 上に見つからず `resync_required` を立てる）によって
    /// 破棄されず `ApplyOutcome` へそのまま残ることを確認する
    /// （`crate::keyed_dom::apply_keyed_list_core` はこの `ApplyOutcome`
    /// をそのまま `KeyedListApplyResult::ResyncRequired::
    /// invalidated_nested_fields` へ伝播する契約、同 doc 参照）。
    #[test]
    fn apply_ops_with_items_keeps_invalidated_nested_fields_when_later_op_triggers_resync() {
        let nested = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid nested keyed list");
        let old_items = vec![item("g1", "old"), item("g2", "old")];
        let new_items = vec![
            (
                "g1".to_string(),
                el("li", vec![("data-key", "g1")], vec![nested]),
            ),
            item("g2", "new"),
        ];
        // ライブ DOM には g1 のみ存在し、g2 は既に失われている（改ざん・
        // 取りこぼし等の異常系を模す）。
        let mut dom = CountingDom {
            items: vec!["g1".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "g2 の Update 対象がライブ DOM 上に見つからないため \
             resync_required が立つはず"
        );
        assert_eq!(
            outcome.invalidated_nested_fields,
            NestedFieldSet::from_iter(["children".to_string()]),
            "g1 の Update は g2 より先に成功しており、その時点でライブ \
             DOM は既に変化している。後続の g2 の未達成によって \
             resync_required が立っても、g1 が記録した \
             invalidated_nested_fields は破棄されてはならない"
        );
        assert_eq!(
            dom.children.get("g1").map(|c| c.len()),
            Some(1),
            "g1 の子ノード再構築（ネスト field を含む）は実際にライブ \
             DOM 上で完了しているはず"
        );
    }

    /// per-child diff の narrow fallback（`replace_item_children`）が失敗
    /// した場合、設計書 §6.2 段1 (A) の新しいトリガー条件により**タグが
    /// 一致していても**段2（`create_item` + `replace_root` によるアイテム
    /// 丸ごと差し替え）へ直行する。`CountingDom` の既定実装では
    /// `create_item`/`replace_root` はいずれも成功するため、段2 は成功し
    /// アイテム全体が新しい `Node` から作り直される。この結果ルートを
    /// 含む部分木全体が新規構築されるため、ネストした keyed list（`children`
    /// field）も新しい状態になり `invalidated_nested_fields` へ記録される
    /// （`ApplyOutcome::invalidated_nested_fields` doc・タグ不一致時の
    /// `replace_root` 分岐と同型）。
    #[test]
    fn apply_ops_with_items_escalates_to_item_replace_when_child_diff_narrow_fallback_fails() {
        let nested = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid nested keyed list");
        let old_items = vec![item("g1", "old")];
        let new_items = vec![(
            "g1".to_string(),
            el("li", vec![("data-key", "g1")], vec![nested]),
        )];
        let mut dom = CountingDom {
            items: vec!["g1".to_string()],
            fail_replace_children_for: std::collections::HashSet::from(["g1".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert!(
            outcome.stale_update_keys.is_empty(),
            "段1 (A) の narrow fallback 失敗は段2 の item 丸ごと差し替えへ \
             直行するため、per-child diff 駆動の経路で stale_update_keys が \
             終端として使われることはないはず（設計書 §6.2 末尾参照）: {:?}",
            outcome.stale_update_keys
        );
        assert_eq!(
            outcome.invalidated_nested_fields,
            NestedFieldSet::from_iter(["children".to_string()]),
            "段2 でアイテム全体が新規構築されるため、ネストした keyed list \
             field も新しい状態になっているはず: {:?}",
            outcome.invalidated_nested_fields
        );
        assert_eq!(
            dom.calls.replace_root, 1,
            "段2 のエスカレーション経路（create_item + replace_root）が \
             実際に呼ばれたことを確認する"
        );
    }

    /// 属性の追加・変更・削除が混在する差分適用: `data-key` 自体は
    /// `sync_attrs` へ渡す新属性集合から除外される
    /// （予約属性を Update 経路から改変できないようにする不変条件）。
    #[test]
    fn apply_ops_with_items_syncs_attrs_excluding_reserved_data_key() {
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "old"), ("data-removed", "x")],
                vec![text("same")],
            ),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "new"), ("data-added", "y")],
                vec![text("same")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };

        apply_ops_with_items(&mut dom, &old_items, &new_items);

        let synced = dom.attrs.get("a").expect("sync_attrs が呼ばれているはず");
        assert!(
            synced.iter().all(|(k, _)| k != "data-key"),
            "data-key は sync_attrs へ渡す集合から除外されるはず: {synced:?}"
        );
        assert!(synced.contains(&("class".to_string(), "new".to_string())));
        assert!(synced.contains(&("data-added".to_string(), "y".to_string())));
        assert!(
            !synced.iter().any(|(k, _)| k == "data-removed"),
            "new_attrs に無い旧属性は同期対象に含まれないはず: {synced:?}"
        );
    }

    // --- 属性検証拒否と「達成 Node」の整合 ---

    /// 既存属性（`href="/safe"`）を危険値（`javascript:` スキーム）へ
    /// 更新しようとした場合、`sync_attrs`（`web-sys` 実装）は書き込みを
    /// skip して実 DOM は旧値のまま据え置かれる契約
    /// （`crate::keyed_dom::WebSysKeyedDom::sync_attrs` doc 参照）。
    /// `compose_achieved_children` が合成する「達成 Node」もこの実 DOM の
    /// 実際の状態（旧値）と一致しなければならない: `new_by_key`
    /// （検証前の望ましい view）をそのまま使うと、危険値が
    /// 「達成 Node」へ紛れ込み、次回 `previous_list_node` としてキャッシュ
    /// された結果、以降同じ危険な view を再適用しても差分なしと判定され
    /// 実 DOM の乖離が解消されなくなる。
    #[test]
    fn compose_achieved_children_keeps_old_value_when_attr_update_is_rejected() {
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("href", "/safe")],
                vec![text("x")],
            ),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("href", "javascript:alert(1)")],
                vec![text("x")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            // `sync_attrs` は呼び出し後にライブ DOM を読み戻して「達成
            // 属性状態」を返す契約のため、モックにも `old_items` と同じ「更新前のライブ
            // DOM 状態」を種付けしておく必要がある（実 DOM なら
            // `href="/safe"` が既に書き込まれている状態に相当）。
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![("href".to_string(), "/safe".to_string())],
            )]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(
            outcome.stale_update_keys.is_empty(),
            "属性検証拒否は子ノード構築失敗ではないため stale_update_keys \
             の対象にはならないはず"
        );
        assert!(
            !outcome.resync_required,
            "属性検証拒否は決定的な skip であり op 自体は計画どおり適用\
             できているため resync_required の対象にはならないはず"
        );

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 1);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            attrs.contains(&("href".to_string(), "/safe".to_string())),
            "実 DOM が書き込みを skip して旧値のまま据え置く契約と一致する \
             よう、達成 Node も旧値を保持するはず: {attrs:?}"
        );
        assert!(
            !attrs.iter().any(|(_, v)| v.contains("javascript:")),
            "拒否された危険値が達成 Node へ紛れ込んではならない: {attrs:?}"
        );
    }

    /// 既存アイテムに新規属性として危険値（`src="javascript:..."`）を
    /// 追加しようとした場合、`sync_attrs` は書き込みを skip し実 DOM には
    /// 当該属性が一切追加されない（旧値も存在しない、新規追加拒否のケース）。
    /// `compose_achieved_children` の達成 Node もこの「属性が存在しない」
    /// 状態と一致しなければならない。
    #[test]
    fn compose_achieved_children_omits_attr_when_new_attr_addition_is_rejected() {
        let old_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![text("x")]),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("src", "javascript:alert(1)")],
                vec![text("x")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(outcome.stale_update_keys.is_empty());
        assert!(!outcome.resync_required);

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 1);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            !attrs.iter().any(|(k, _)| k == "src"),
            "旧値を持たない新規属性の書き込みが拒否された場合、達成 Node \
             にも当該属性を含めてはならない（実 DOM に一切追加されない \
             契約と一致させる）: {attrs:?}"
        );
    }

    /// 新規構築経路（`Insert`）でも同じ検証拒否が反映されることを確認する
    /// （`build_dom_node_with_namespace` の `set_attribute` skip と
    /// `compose_achieved_children` の整合、モジュール冒頭 doc「属性検証
    /// 拒否と「達成 Node」の整合」参照）。新規要素はそもそも旧値を持た
    /// ないため、拒否属性は無条件で除外される。
    #[test]
    fn compose_achieved_children_omits_attr_on_fresh_insert_when_validation_rejects() {
        let old_items: Vec<(String, Node)> = vec![];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("href", "javascript:alert(1)")],
                vec![text("x")],
            ),
        )];
        // `compose_achieved_children` は `ApplyOutcome` のみを入力とする
        // 純粋関数のため、実際の DOM 適用（`apply_ops_with_items`）を経由
        // せず「Insert が計画どおり完全に適用できた」場合の `ApplyOutcome`
        // を直接構築する（`final_keys` に対象キーを含み、`stale_update_keys`
        // は空・`resync_required` は `false` が「完全に適用できた」ことを
        // 表す契約、[`ApplyOutcome`] doc 参照）。
        // `achieved_nodes` を空（`Default`）のまま残すことで、`sync_attrs`
        // を経由しない新規構築経路（`compose_achieved_children` の else 腕）
        // をこのテストが正しく踏むことを示す。
        let outcome = ApplyOutcome {
            final_keys: vec!["a".to_string()],
            ..Default::default()
        };

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 1);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            !attrs.iter().any(|(k, _)| k == "href"),
            "新規構築（Insert）で検証拒否された属性は達成 Node にも含めて \
             はならない: {attrs:?}"
        );
    }

    /// 正常系の回帰固定: 全ての属性書き込みが成功した場合、
    /// `compose_achieved_children` が合成する「達成 Node」は
    /// `new_list_node`（の該当子ノード）とバイト等価（属性の順序・
    /// 大小文字とも一致）になるはず。`sync_attrs` の戻り値を
    /// `NamedNodeMap` の生の列挙順（新規属性は末尾追加）で合成すると、
    /// `new_attrs` の順序（`id`→`class`→`data-extra`）と異なる並びが
    /// 返り、全操作成功の正常系ですら `diff_keyed_items`（順序に敏感な
    /// `PartialEq`）が不一致と判定して `Update` が毎 tick 再発火する。
    /// 属性名は
    /// `fandhe_frontend_core::keyed::keyed_list` が実際に構築する形
    /// （利用者属性の後ろに予約属性 `data-key` を付加する順序）に合わせて
    /// 構築する。
    #[test]
    fn compose_achieved_children_is_byte_equal_to_new_node_when_all_writes_succeed() {
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("id", "x"), ("class", "old"), ("data-key", "a")],
                vec![text("old")],
            ),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![
                    ("id", "x"),
                    ("class", "new"),
                    ("data-extra", "y"),
                    ("data-key", "a"),
                ],
                vec![text("new")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![
                    ("id".to_string(), "x".to_string()),
                    ("class".to_string(), "old".to_string()),
                ],
            )]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(outcome.stale_update_keys.is_empty());
        assert!(!outcome.resync_required);

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(
            achieved,
            vec![new_items[0].1.clone()],
            "全書き込み成功時、達成 Node は new_list_node とバイト等価\
             （属性の順序・大小文字とも一致）であるはず: {achieved:?}"
        );
    }

    // --- 親タグ変更時の丸ごと置換:
    // `crate::keyed_dom::replace_list_element_for_tag_change`
    // が「達成 Node」合成に使う `sanitize_node_for_achieved` の native
    // 検証。実 DOM 操作（`build_dom_node_with_namespace`/`replace_root_node`
    // の wasm-only 配線）自体は `crate::keyed_dom` の wasm_bindgen_test
    // （browser、成功系・detached fail-closed 系）が担う。ロールバック
    // 契約自体は `replace_root_node_*`（本ファイル、`VecRootReplace` 汎用
    // モック）が既に native 検証済みで、`ParentNodeRootReplace` は
    // `ListElementRootReplace` と同型のコンテナ差し替えのみの薄い
    // アダプタのため、この既存 native カバレッジをそのまま継承する。 ---

    /// 新 baseline 確定の回帰固定: 全属性が検証を通過する場合、
    /// `sanitize_node_for_achieved` は親要素・子アイテムを含む部分木全体を
    /// `new_list_node` とバイト等価のまま返す（`data-bind-list` 予約属性も
    /// 含めて引き継がれる。`build_dom_node_with_namespace` は予約属性を
    /// 特別扱いせず無条件で書き込むため、実 DOM 構築結果と一致する）。
    #[test]
    fn sanitize_node_for_achieved_preserves_full_tree_including_bind_list_attr_when_nothing_rejected(
    ) {
        let items: Vec<(String, Node)> = vec![
            ("a".to_string(), el("li", vec![], vec![text("a")])),
            ("b".to_string(), el("li", vec![], vec![text("b")])),
        ];
        let new_list_node =
            fandhe_frontend_core::keyed::keyed_list("ol", vec![("class", "list")], "items", items)
                .expect("valid keyed list");

        let achieved = sanitize_node_for_achieved(&new_list_node);

        assert_eq!(
            achieved, new_list_node,
            "検証拒否属性が無い場合、達成 Node（新 baseline）は \
             new_list_node（data-bind-list・子アイテムの data-key を含む）と \
             バイト等価であるはず: {achieved:?}"
        );
        let Node::Element { attrs, .. } = &achieved else {
            panic!("要素ノードのはず");
        };
        assert!(
            attrs
                .iter()
                .any(|(k, v)| k == fandhe_frontend_core::keyed::BIND_LIST_ATTR && v == "items"),
            "予約属性 data-bind-list が新コンテナへ引き継がれているはず: \
             {attrs:?}"
        );
    }

    /// 親タグ変更に伴う丸ごと再構築でも、検証を拒否された属性（危険 URL
    /// スキーム等）は親要素・子アイテムのいずれでも達成 Node から除外
    /// されること（新規構築経路のセキュリティ不変条件が置換パスにも
    /// 及ぶことの確認）。
    #[test]
    fn sanitize_node_for_achieved_strips_rejected_attrs_from_parent_and_children_on_replace() {
        let items: Vec<(String, Node)> = vec![(
            "a".to_string(),
            el("a", vec![("href", "javascript:alert(1)")], vec![text("a")]),
        )];
        let new_list_node = fandhe_frontend_core::keyed::keyed_list(
            "ol",
            vec![("onclick", "alert(1)"), ("class", "list")],
            "items",
            items,
        )
        .expect("valid keyed list");

        let achieved = sanitize_node_for_achieved(&new_list_node);

        let Node::Element {
            attrs: parent_attrs,
            children,
            ..
        } = &achieved
        else {
            panic!("要素ノードのはず");
        };
        assert!(
            !parent_attrs.iter().any(|(k, _)| k == "onclick"),
            "親要素のイベントハンドラ属性は除外されるはず: {parent_attrs:?}"
        );
        assert!(
            parent_attrs.contains(&(
                fandhe_frontend_core::keyed::BIND_LIST_ATTR.to_string(),
                "items".to_string()
            )),
            "拒否属性のフィルタ後も予約属性 data-bind-list は残るはず: \
             {parent_attrs:?}"
        );
        let Node::Element {
            attrs: child_attrs, ..
        } = &children[0]
        else {
            panic!("要素ノードのはず");
        };
        assert!(
            !child_attrs.iter().any(|(k, _)| k == "href"),
            "子アイテムの危険 URL 属性も除外されるはず: {child_attrs:?}"
        );
    }

    /// keyed list の親要素（`list_element` 自身）の属性同期
    /// （`crate::keyed_apply::sync_parent_attrs`）の正常系: 全操作成功時、戻り値は
    /// `new_parent_attrs` とバイト等価（`data-bind-list` は末尾に保持）に
    /// なるはず。
    #[test]
    fn sync_parent_attrs_applies_new_values_and_keeps_bind_list_attr_at_tail() {
        let old_parent_attrs = vec![
            ("class".to_string(), "old".to_string()),
            (
                fandhe_frontend_core::keyed::BIND_LIST_ATTR.to_string(),
                "items".to_string(),
            ),
        ];
        let new_parent_attrs = vec![
            ("class".to_string(), "new".to_string()),
            ("id".to_string(), "list".to_string()),
            (
                fandhe_frontend_core::keyed::BIND_LIST_ATTR.to_string(),
                "items".to_string(),
            ),
        ];
        let mut dom = CountingDom {
            attrs: std::collections::HashMap::from([(
                "list".to_string(),
                vec![("class".to_string(), "old".to_string())],
            )]),
            ..Default::default()
        };

        let achieved = sync_parent_attrs(
            &mut dom,
            &"list".to_string(),
            &old_parent_attrs,
            &new_parent_attrs,
        );

        assert_eq!(
            achieved, new_parent_attrs,
            "全書き込み成功時、親要素の達成属性列は new_parent_attrs と \
             バイト等価であるはず（data-bind-list は末尾のまま）: {achieved:?}"
        );
        assert!(
            !dom.attrs
                .get("list")
                .expect("sync_attrs が呼ばれているはず")
                .iter()
                .any(|(k, _)| k == fandhe_frontend_core::keyed::BIND_LIST_ATTR),
            "予約属性 data-bind-list は sync_attrs（実 DOM 書き込み）へ \
             一切渡されないはず（同期対象から除外、多層防御）"
        );
    }

    /// `sync_parent_attrs` の実行時失敗反映: `setAttribute` の実行時失敗が
    /// 親要素の達成属性列にも正しく反映されること（子アイテムの
    /// `compose_achieved_children_keeps_old_value_when_set_attribute_fails_at_runtime`
    /// と同型の契約を親要素へも拡張する）。
    #[test]
    fn sync_parent_attrs_keeps_old_value_when_set_attribute_fails_at_runtime() {
        let old_parent_attrs = vec![("class".to_string(), "old".to_string())];
        let new_parent_attrs = vec![("class".to_string(), "new".to_string())];
        let mut dom = CountingDom {
            attrs: std::collections::HashMap::from([(
                "list".to_string(),
                vec![("class".to_string(), "old".to_string())],
            )]),
            fail_set_attribute_for: std::collections::HashSet::from([(
                "list".to_string(),
                "class".to_string(),
            )]),
            ..Default::default()
        };

        let achieved = sync_parent_attrs(
            &mut dom,
            &"list".to_string(),
            &old_parent_attrs,
            &new_parent_attrs,
        );

        assert_eq!(
            achieved,
            vec![("class".to_string(), "old".to_string())],
            "setAttribute 失敗時、達成属性列は実 DOM の実際の状態（旧値）を \
             反映するはず: {achieved:?}"
        );
    }

    // --- 削除判定のライブ属性ドリフト ---

    /// SSR hydrate 直後の想定回帰固定: ライブ DOM 上にはあるが
    /// `old_attrs`（クライアント側キャッシュ）には無い属性（hydrate 由来の
    /// ライブ属性ドリフト）が、`new_attrs` にも存在しなければ削除される
    /// こと（`old_attrs` のみを削除判定に使うと、この
    /// ケースの属性が Update を何度適用しても永遠に除去されない）。
    #[test]
    fn apply_ops_with_items_removes_live_only_attr_absent_from_old_attrs_cache() {
        // `old_attrs`（キャッシュ）は "class" のみを知っているが、
        // モックの「ライブ DOM」（`dom.attrs`）には hydrate 由来の
        // "data-ssr-only" も実際に存在する状況を再現する。
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "old")],
                vec![text("x")],
            ),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "new")],
                vec![text("x")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![
                    ("class".to_string(), "old".to_string()),
                    ("data-ssr-only".to_string(), "server-value".to_string()),
                ],
            )]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(outcome.stale_update_keys.is_empty());
        assert!(!outcome.resync_required);

        assert_eq!(
            dom.attrs.get("a"),
            Some(&vec![("class".to_string(), "new".to_string())]),
            "old_attrs キャッシュに存在しない hydrate 由来のライブ属性も、\
             new_attrs に無ければ削除されるはず（ライブ列挙基準の削除判定）: \
             {:?}",
            dom.attrs.get("a")
        );

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            !attrs.iter().any(|(k, _)| k == "data-ssr-only"),
            "削除に成功した hydrate 由来の属性は達成 Node に含まれないはず: \
             {attrs:?}"
        );
    }

    /// 予約属性（`data-key`）はライブ属性列挙による削除判定からも除外
    /// されること（`reserved_attr` ガードが `old_attrs`/`new_attrs` の
    /// 事前フィルタだけに依存しない多層防御であることの確認）。ライブ DOM
    /// 上に `data-key` が存在する状態を明示的にモックへ種付けし、
    /// `sync_attrs` 呼び出し後も残存すること・達成 Node に重複して含まれ
    /// ないこと（`compose_in_place_updated_node` が別途 1 回だけ追加する
    /// 契約）を確認する。
    #[test]
    fn apply_ops_with_items_never_removes_reserved_attr_via_live_enumeration() {
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "old")],
                vec![text("x")],
            ),
        )];
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "new")],
                vec![text("x")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            // ライブ DOM（モック）上に予約属性 `data-key` が実在する状態を
            // 明示的に種付けする（実 DOM では `data-key` は常に存在するが、
            // `sync_attrs`/`CountingDom.attrs` は他テストでは通常
            // `data-key` を含めずに管理しているため、ここで明示する）。
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![
                    ("data-key".to_string(), "a".to_string()),
                    ("class".to_string(), "old".to_string()),
                ],
            )]),
            ..Default::default()
        };

        apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            dom.attrs
                .get("a")
                .expect("sync_attrs が呼ばれているはず")
                .iter()
                .any(|(k, _)| k == "data-key"),
            "予約属性 data-key はライブ属性列挙による削除判定の対象から \
             除外され、実 DOM（モック）に残り続けるはず: {:?}",
            dom.attrs.get("a")
        );
    }

    /// `setAttribute` の実行時失敗（不正な属性名等の `InvalidCharacterError`
    /// 相当、`fail_set_attribute_for` で注入）を模した回帰固定。ポリシー拒否
    /// （危険 URL 等）とは異なり `(属性名, 属性値)` だけからは判定できない
    /// 失敗のため、`sync_attrs` の戻り値（実 DOM 読み戻し）を経由しないと
    /// 「達成 Node」へ正しく反映できないことを確認する（`Result` を無条件に
    /// 破棄し新値を達成済み扱いにすると、実 DOM（旧値のまま）とキャッシュ
    /// （新値）が乖離する）。
    #[test]
    fn compose_achieved_children_keeps_old_value_when_set_attribute_fails_at_runtime() {
        let old_items = vec![item_with_attr("a", "class", "old")];
        let new_items = vec![item_with_attr("a", "class", "new")];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![("class".to_string(), "old".to_string())],
            )]),
            fail_set_attribute_for: std::collections::HashSet::from([(
                "a".to_string(),
                "class".to_string(),
            )]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(
            outcome.stale_update_keys.is_empty(),
            "属性の実行時失敗は子ノード構築失敗ではないため stale_update_keys \
             の対象にはならないはず"
        );
        assert!(
            !outcome.resync_required,
            "op 自体（Update）は計画どおり実行された（属性 1 件の書き込みが \
             実 DOM 側で失敗しただけ）ため resync_required の対象にはならない \
             はず（本モジュール doc 「Update op の DOM 適用」参照）"
        );
        assert_eq!(
            dom.attrs.get("a"),
            Some(&vec![("class".to_string(), "old".to_string())]),
            "実 DOM（モック）は setAttribute 失敗により旧値のまま据え置かれる \
             はず"
        );

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 1);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            attrs.contains(&("class".to_string(), "old".to_string())),
            "達成 Node も実 DOM の実際の状態（旧値のまま）と一致するはず: \
             {attrs:?}"
        );
        assert!(
            !attrs.iter().any(|(_, v)| v == "new"),
            "setAttribute 失敗で書き込まれなかった新値が達成 Node へ紛れ込ん \
             ではならない: {attrs:?}"
        );
    }

    /// `removeAttribute` の実行時失敗（`fail_remove_attribute_for` で注入）を
    /// 模した回帰固定。
    /// 新しい view が当該属性を持たなくなった（`new_attrs` から消えた）にも
    /// かかわらず削除が実 DOM 側で失敗した場合、「達成 Node」は旧属性が
    /// 残存している実 DOM の実際の状態と一致しなければならない。
    #[test]
    fn compose_achieved_children_keeps_stale_attr_when_remove_attribute_fails_at_runtime() {
        let old_items = vec![item_with_attr("a", "class", "old")];
        let new_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![text("x")]),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            attrs: std::collections::HashMap::from([(
                "a".to_string(),
                vec![("class".to_string(), "old".to_string())],
            )]),
            fail_remove_attribute_for: std::collections::HashSet::from([(
                "a".to_string(),
                "class".to_string(),
            )]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);
        assert!(outcome.stale_update_keys.is_empty());
        assert!(
            !outcome.resync_required,
            "removeAttribute の単発失敗は Update op 自体の未達成ではないため \
             resync_required の対象にはならないはず"
        );
        assert_eq!(
            dom.attrs.get("a"),
            Some(&vec![("class".to_string(), "old".to_string())]),
            "実 DOM（モック）は removeAttribute 失敗により旧属性が残存する \
             はず"
        );

        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 1);
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            attrs.contains(&("class".to_string(), "old".to_string())),
            "実 DOM に残存したままの旧属性は達成 Node にも反映されなければ \
             ならない（削除できたと誤ってキャッシュしてはならない）: {attrs:?}"
        );
    }

    /// `item`（`(key, text_value)`）と同型の、単一属性付き要素を組み立てる
    /// テスト用ヘルパー（属性検証拒否・実行時失敗系のテストで使う）。
    fn item_with_attr(key: &str, attr_name: &'static str, attr_value: &str) -> (String, Node) {
        (
            key.to_string(),
            el(
                "li",
                vec![("data-key", key), (attr_name, attr_value)],
                vec![text("x")],
            ),
        )
    }

    /// per-child diff の narrow fallback 失敗（`RawHtml` 混入相当）の注入:
    /// 設計書 §6.2 段1 (A) の新しいトリガー条件により段2（`create_item` +
    /// `replace_root`）へ直行し、`CountingDom` の既定実装では両方とも
    /// 成功するためアイテムは丸ごと新しい `Node` から作り直される。この
    /// ため当該キーは `stale_update_keys` へは記録されない（段1→段2 の
    /// 合流により per-child diff 駆動の経路では `stale_update_keys` は
    /// 終端として使われなくなる、§6.2 末尾参照）。`final_keys` には
    /// 引き続き含まれる（`replace_root` 成功によりアイテムはライブ DOM 上に
    /// 新内容で残存するため）。他アイテムの適用は妨げられない（複数
    /// アイテムの Update 混在ケース）。
    #[test]
    fn apply_ops_with_items_escalates_child_build_failure_to_item_replace_without_blocking_others()
    {
        let old_items = vec![item("a", "old-a"), item("b", "old-b")];
        let new_items = vec![item("a", "new-a"), item("b", "new-b")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            fail_replace_children_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(
            outcome.final_keys,
            vec!["a".to_string(), "b".to_string()],
            "段2 で置換された a も DOM 上に残存しているため final_keys に \
             含まれ続けるはず"
        );
        assert!(
            outcome.stale_update_keys.is_empty(),
            "段1 (A) の narrow fallback 失敗は段2 の item 丸ごと差し替えへ \
             直行し stale_update_keys を終端として使わないはず: {:?}",
            outcome.stale_update_keys
        );
        assert!(
            !outcome.resync_required,
            "段2（create_item + replace_root）が成功した場合は \
             resync_required の対象にはならないはず"
        );
        assert_eq!(
            dom.calls.replace_root, 1,
            "a のみ段2 のエスカレーション経路が呼ばれたはず"
        );
        assert_eq!(
            dom.children.get("a"),
            None,
            "段2 は `create_item`（detached 構築）+ `replace_root`（ノード \
             差し替え）のみで `replace_item_children` を経由しないため、\
             `dom.children`（narrow fallback 経由の代理状態）は変更されない \
             はず"
        );
        assert_eq!(
            dom.children.get("b"),
            Some(&vec![text("new-b")]),
            "他アイテム（b）の Update 適用は妨げられないはず"
        );
    }

    /// 回帰固定: 属性削除を
    /// 伴う Update で子ノード構築（`replace_item_children`、per-child diff
    /// の narrow fallback）が失敗した場合、`sync_attrs` は一切呼ばれない
    /// ことを直接確認する（`sync_attrs` を先に呼ぶと、この場合に実 DOM は
    /// 「属性は新、子ノードは旧」という不整合な状態になる）。設計書 §6.2 段1
    /// (A) のエスカレーション（段2「item 丸ごと差し替え」への直行）後もこの
    /// 順序契約は変わらない: `ChildDiffResult::Failed` の arm は
    /// `sync_attrs` を呼ばず `create_item`/`replace_root` のみを呼ぶため、
    /// 「属性は新、子ノードは旧」という不整合状態はこの経路でも発生しない
    /// （段2 が成功すればアイテム全体が新しい `Node` から作り直され、
    /// `stale_update_keys` はもはや使われない）。
    #[test]
    fn apply_ops_with_items_leaves_attrs_untouched_when_child_build_fails_on_update() {
        let old_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "old"), ("data-removed", "x")],
                vec![text("old-a")],
            ),
        )];
        // 属性削除（data-removed）・属性変更（class）を伴う更新だが、
        // 子ノード構築は失敗する想定（RawHtml 混入相当を fail_replace_
        // children_for で模す）。
        let new_items = vec![(
            "a".to_string(),
            el(
                "li",
                vec![("data-key", "a"), ("class", "new")],
                vec![text("new-a")],
            ),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            fail_replace_children_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.stale_update_keys.is_empty(),
            "段1 (A) の narrow fallback 失敗は段2 の item 丸ごと差し替えへ \
             直行し stale_update_keys を終端として使わないはず: {:?}",
            outcome.stale_update_keys
        );
        assert_eq!(
            dom.calls.sync_attrs, 0,
            "子ノード構築が失敗した場合、sync_attrs は一切呼ばれないはず \
             （属性だけ新しい値へ変更済みという不整合状態を防ぐ。段2 の \
             `create_item` は新しい `Node` から detached に構築するため \
             `sync_attrs` を経由しない）"
        );
        assert_eq!(
            dom.attrs.get("a"),
            None,
            "属性はライブ DOM 上でも `sync_attrs` 経由では変更されていない \
             はず（段2 の `create_item`/`replace_root` は `dom.attrs`〔narrow \
             fallback 経由の代理状態〕を更新しない）"
        );
        assert_eq!(
            dom.children.get("a"),
            None,
            "子ノードも `replace_item_children` 経由では変更されないはず \
             （段2 は `create_item`/`replace_root` のみを経由する）"
        );
    }

    /// Insert・Move・Update・Remove が同時に発生する複合ケースでも
    /// `final_keys` が正しい最終順序を反映する。
    #[test]
    fn apply_ops_with_items_handles_mixed_ops() {
        let old_items = vec![item("a", "a-old"), item("b", "b"), item("c", "c")];
        // b: 削除。c: 内容変更（Update）。a: そのまま。d: 新規挿入。
        // 並びは [c, d, a]（c が先頭へ移動 + d 挿入 + a は末尾）。
        let new_items = vec![item("c", "c-new"), item("d", "d"), item("a", "a-old")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string(), "c".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(
            outcome.final_keys,
            vec!["c".to_string(), "d".to_string(), "a".to_string()]
        );
        assert!(outcome.stale_update_keys.is_empty());
        assert!(!outcome.resync_required);
        assert_eq!(
            dom.children.get("c"),
            Some(&vec![text("c-new")]),
            "c の内容変更が反映されているはず"
        );
        assert_eq!(dom.items, outcome.final_keys);
    }

    /// 回帰固定（`Update` を発行し得る [`apply_ops_with_items`] 側）:
    /// `Insert` の構築失敗が起きた
    /// 場合、[`ApplyOutcome::resync_required`] が `true` になり、呼び出し元
    /// （`apply_keyed_list_with_previous`）が「達成 Node」をキャッシュへ
    /// 確定させないこと（`KeyedListApplyResult::ResyncRequired` doc 参照）を
    /// `ApplyOutcome` レベルで保証する。DOM 自体も `index_offset` 補正
    /// （[`apply_ops`] doc 参照）により、`x` を除いた正しい並び `[b, a]` へ
    /// 収束することもあわせて確認する。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_insert_construction_fails() {
        let old_items = vec![item("a", "a"), item("b", "b")];
        let new_items = vec![item("x", "x"), item("b", "b"), item("a", "a")];
        let mut dom = PoisonedCreateDom {
            inner: CountingDom {
                items: vec!["a".to_string(), "b".to_string()],
                ..Default::default()
            },
            poisoned_key: "x".to_string(),
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "x の構築失敗を含む適用は再同期を要求するはず（未達成 op が \
             final_keys からは判別できないため）"
        );
        assert_eq!(
            dom.inner.items,
            vec!["b".to_string(), "a".to_string()],
            "index_offset 補正により、x を除いた正しい並び [b, a] へ \
             収束するはず（apply_ops と同じ補正規則）"
        );
    }

    /// 回帰固定: 同一キーでルート要素のタグが変わる `KeyedOp::Update`
    /// （`li` → `div`）は「浅い in-place 更新」（`sync_attrs`/
    /// `replace_item_children`）を経由せず、`create_item` + `replace_root`
    /// （アイテム全置換）で処理されること。`sync_attrs`/
    /// `replace_item_children` が一切呼ばれないこと（タグを書き換えられない
    /// 経路が誤って使われていないことの直接確認）・`replace_root` がちょうど
    /// 1 回呼ばれること・`stale_update_keys`/`resync_required` のいずれも
    /// 立たない（新規構築のためこの回で完全達成している）ことを確認する。
    #[test]
    fn apply_ops_with_items_replaces_root_when_update_changes_tag() {
        let old_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![text("old")]),
        )];
        let new_items = vec![(
            "a".to_string(),
            el("div", vec![("data-key", "a")], vec![text("new")]),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(
            dom.calls.replace_root, 1,
            "タグ変更は replace_root（アイテム全置換）でちょうど 1 回 \
             処理されるはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.sync_attrs, 0,
            "タグ変更を伴う Update は「浅い in-place 更新」経路 \
             （sync_attrs）を経由してはならない（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "タグ変更を伴う Update は replace_item_children も経由しては \
             ならない（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(dom.calls.create_item, 1);
        assert!(
            outcome.stale_update_keys.is_empty(),
            "新規構築による全置換のため stale 扱いにはならないはず"
        );
        assert!(
            !outcome.resync_required,
            "構築が成功した場合は完全達成のため再同期は不要のはず"
        );
        assert_eq!(outcome.final_keys, vec!["a".to_string()]);
    }

    /// 回帰固定: タグ変更を伴う Update
    /// （`replace_root` 経路）で旧ルート要素の子孫にのみ存在した別 field
    /// の keyed list マーカーが `invalidated_nested_fields` へ記録される
    /// こと。新側にはこの field が存在しないため（タグ変更に伴い当該
    /// ネスト keyed list ごと消えた想定）、旧側スキャンなしでは記録が
    /// 漏れ、`Runtime::keyed_list_cache` に破棄済み DOM を指す stale
    /// エントリが残置される。
    #[test]
    fn apply_ops_with_items_records_invalidated_nested_field_from_old_side_on_tag_change() {
        let nested_old = fandhe_frontend_core::keyed::keyed_list(
            "ul",
            vec![],
            "old_children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid nested keyed list");
        let old_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![nested_old]),
        )];
        let new_items = vec![(
            "a".to_string(),
            el("div", vec![("data-key", "a")], vec![text("new")]),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(dom.calls.replace_root, 1);
        assert_eq!(
            outcome.invalidated_nested_fields,
            NestedFieldSet::from_iter(["old_children".to_string()]),
            "旧タグの部分木にのみ存在した別 field も invalidate される \
             はず: {:?}",
            outcome.invalidated_nested_fields
        );
    }

    /// 上記のタグ変更ケースで、新しい要素の構築自体が失敗（`RawHtml`
    /// 混入相当）した場合は、旧ルート要素に一切触れず（fail-closed）
    /// `resync_required` を立てること。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_tag_change_construction_fails() {
        let old_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![text("old")]),
        )];
        let new_items = vec![(
            "a".to_string(),
            el("div", vec![("data-key", "a")], vec![text("new")]),
        )];
        let mut dom = PoisonedCreateDom {
            inner: CountingDom {
                items: vec!["a".to_string()],
                ..Default::default()
            },
            poisoned_key: "a".to_string(),
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "構築失敗時は再同期を要求するはず（旧タグのまま残る事実を \
             final_keys だけからは判別できないため）"
        );
        assert_eq!(
            dom.inner.items,
            vec!["a".to_string()],
            "構築失敗時はライブ側に一切変更が起きないはず（fail-closed）"
        );
        assert_eq!(dom.inner.calls.replace_root, 0);
    }

    // --- cache-miss フォールバックの達成契約:
    // `synthesize_live_placeholder_items`
    // が合成するプレースホルダ `old_items` を `apply_ops_with_items` へ渡す
    // 経路（`crate::keyed_dom::apply_keyed_list` の等価再現、
    // `apply_keyed_list_core` 自体は `web-sys` 依存のため native からは
    // 直接到達できない。本モジュール冒頭 doc「cache-miss フォールバックの
    // 達成契約」参照）---

    /// `synthesize_live_placeholder_items` がライブ DOM のキー列（順序含む）
    /// をそのまま反映し、各エントリの Node が `Node::Text(String::new())`
    /// プレースホルダになっていること（`Node::Element` である `new_items`
    /// との `PartialEq` が enum variant の違いにより常に不一致になる、
    /// 本関数の設計上の前提）を確認する。
    #[test]
    fn synthesize_live_placeholder_items_reads_live_keys_with_text_placeholder() {
        let mut dom = CountingDom {
            items: vec!["b".to_string(), "a".to_string()],
            ..Default::default()
        };

        let placeholders = synthesize_live_placeholder_items(&mut dom);

        assert_eq!(
            placeholders,
            vec![
                ("b".to_string(), Node::Text(String::new())),
                ("a".to_string(), Node::Text(String::new())),
            ],
            "ライブ DOM の並び順そのまま、各キーへ Text プレースホルダを \
             割り当てるはず"
        );
    }

    /// cache-miss フォールバックの中核契約: プレースホルダ `old_items` を
    /// `apply_ops_with_items` へ渡すと、内容比較なしでも保持キー全件に
    /// `Update` が強制発行され、実際に DOM 上の属性・子ノード内容が
    /// `new_items`（望ましい view）へ完全同期される（with-previous 経路と
    /// 同じ達成契約を cache-miss 経路でも満たすことの直接確認）。ライブタグ
    /// （`CountingDom::tags` 未設定 = 既定値 `"li"`）が `new_items` のタグと
    /// 一致するため in-place 更新（`sync_attrs`/`replace_item_children`）
    /// 経由になり、`replace_root` は 1 度も呼ばれない（ノード同一性を
    /// 破壊しない）ことも確認する。
    #[test]
    fn apply_ops_with_items_with_placeholder_old_items_fully_syncs_to_new_view() {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            attrs: std::collections::HashMap::from([
                (
                    "a".to_string(),
                    vec![("class".to_string(), "old-a".to_string())],
                ),
                (
                    "b".to_string(),
                    vec![("class".to_string(), "old-b".to_string())],
                ),
            ]),
            children: std::collections::HashMap::from([
                ("a".to_string(), vec![text("old-a-text")]),
                ("b".to_string(), vec![text("old-b-text")]),
            ]),
            ..Default::default()
        };
        let old_items = synthesize_live_placeholder_items(&mut dom);
        let new_items = vec![
            (
                "a".to_string(),
                el(
                    "li",
                    vec![("data-key", "a"), ("class", "new-a")],
                    vec![text("new-a-text")],
                ),
            ),
            (
                "b".to_string(),
                el(
                    "li",
                    vec![("data-key", "b"), ("class", "new-b")],
                    vec![text("new-b-text")],
                ),
            ),
        ];

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            !outcome.resync_required,
            "全 op が計画どおり適用できたはずなので再同期は不要のはず"
        );
        assert!(
            outcome.stale_update_keys.is_empty(),
            "子ノード構築失敗を注入していないため stale キーは無いはず"
        );
        assert_eq!(
            dom.calls.replace_root, 0,
            "ライブタグが一致するため replace_root は呼ばれないはず（内訳: \
             {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.sync_attrs, 2,
            "プレースホルダにより保持キー全件（2 件）へ Update が強制発行 \
             され、いずれも in-place 更新経路（sync_attrs）を通るはず"
        );
        assert_eq!(dom.calls.replace_item_children, 2);
        assert_eq!(
            dom.attrs.get("a"),
            Some(&vec![("class".to_string(), "new-a".to_string())]),
            "属性がライブ DOM 上で望ましい view の値へ実際に同期されるはず"
        );
        assert_eq!(
            dom.children.get("a"),
            Some(&vec![text("new-a-text")]),
            "子ノード内容がライブ DOM 上で望ましい view の値へ実際に同期 \
             されるはず"
        );
        assert_eq!(
            dom.attrs.get("b"),
            Some(&vec![("class".to_string(), "new-b".to_string())])
        );
        assert_eq!(dom.children.get("b"), Some(&vec![text("new-b-text")]));

        // 「達成 Node」の属性は `sync_attrs` の実測値（読み戻し・正規化済み、
        // モジュール冒頭 doc「`sync_attrs` の実行時失敗と「達成 Node」の
        // 整合」参照）を基準とするため、`new_items` へ書いた属性の記述順
        // （data-key 先頭）とは並びが異なり得る（`sync_attrs` は非予約属性
        // を new_attrs 順、予約属性 `data-key` を末尾に正規化する）。この
        // ため厳密な構造体一致ではなくタグ・子ノード内容・属性の集合一致を
        // 検証する（合成にプレースホルダが紛れ込んでいないことの確認）。
        let achieved = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(achieved.len(), 2);
        for (achieved_node, (key, new_node)) in achieved.iter().zip(new_items.iter()) {
            let Node::Element {
                tag: new_tag,
                attrs: new_attrs,
                children: new_children,
            } = new_node
            else {
                panic!("要素ノードのはず");
            };
            let Node::Element {
                tag: achieved_tag,
                attrs: achieved_attrs,
                children: achieved_children,
            } = achieved_node
            else {
                panic!("要素ノードのはず（key={key}）");
            };
            assert_eq!(achieved_tag, new_tag, "key={key}");
            assert_eq!(achieved_children, new_children, "key={key}");
            assert_eq!(
                achieved_attrs.len(),
                new_attrs.len(),
                "属性の個数は一致するはず（key={key}）: {achieved_attrs:?}"
            );
            for pair in new_attrs {
                assert!(
                    achieved_attrs.contains(pair),
                    "望ましい view の属性 {pair:?} が達成 Node に \
                     含まれているはず（key={key}）: {achieved_attrs:?}"
                );
            }
        }
    }

    /// 親要素自身の
    /// タグ置換判定と同じ理屈が子アイテムの `Update` にも適用される
    /// ことの直接確認。`CountingDom::tags` でライブタグを `new_items` の
    /// タグと異なる値へ明示的に上書きすると、プレースホルダ経由でも
    /// （プレースホルダ自体は `Node::Text` でタグを持たないにもかかわらず）
    /// `replace_root`（アイテム全置換）が選ばれ、`sync_attrs`/
    /// `replace_item_children`（タグを書き換えられない in-place 経路）は
    /// 一切呼ばれない。
    #[test]
    fn apply_ops_with_items_with_placeholder_old_items_uses_live_tag_for_replace_decision() {
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            tags: std::collections::HashMap::from([("a".to_string(), "span".to_string())]),
            ..Default::default()
        };
        let old_items = synthesize_live_placeholder_items(&mut dom);
        let new_items = vec![item("a", "new")];

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.calls.replace_root, 1,
            "ライブタグ（span）が new_items のタグ（li）と異なるため \
             replace_root（アイテム全置換）が選ばれるはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.sync_attrs, 0,
            "タグ不一致時は in-place 更新経路を通らないはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(dom.calls.replace_item_children, 0);
        assert_eq!(dom.calls.create_item, 1);
    }

    /// ノード同一性の回帰ガード: 純粋な並び替え
    /// （内容・タグとも変化なし）でも、プレースホルダ設計により `Update`
    /// は強制発行されるが、ライブタグが一致する限り `replace_root` は
    /// 一度も呼ばれない（＝要素ノード自体は破棄・再生成されず、`move_before`
    /// のみで並びが変わる）ことを確認する。フォーカス・入力途中の値の保持
    /// という既存の設計不変条件が cache-miss フォールバックでも壊れて
    /// いないことの直接確認。
    #[test]
    fn apply_ops_with_items_with_placeholder_old_items_preserves_identity_on_pure_reorder() {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            attrs: std::collections::HashMap::from([
                (
                    "a".to_string(),
                    vec![("data-key".to_string(), "a".to_string())],
                ),
                (
                    "b".to_string(),
                    vec![("data-key".to_string(), "b".to_string())],
                ),
            ]),
            children: std::collections::HashMap::from([
                ("a".to_string(), vec![text("same")]),
                ("b".to_string(), vec![text("same")]),
            ]),
            ..Default::default()
        };
        let old_items = synthesize_live_placeholder_items(&mut dom);
        // 内容は現状のライブ DOM と同一のまま、並び順だけ入れ替える。
        let new_items = vec![item("b", "same"), item("a", "same")];

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.calls.replace_root, 0,
            "純粋な並び替えではライブタグが一致し続けるため replace_root \
             （ノード破棄・再生成）は一度も呼ばれないはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.items,
            vec!["b".to_string(), "a".to_string()],
            "move_before により並びが新しい view と一致するはず"
        );
    }

    /// security-auditor P1〔可用性〕指摘対応（イシュー #1340）:
    /// `Node::RawHtml` 混入等で恒久的に子ノード構築が失敗するアイテムが
    /// 1 件でも含まれる場合、cache-miss フォールバック（プレースホルダ
    /// `old_items`）は `ResyncRequired` を返し続けキャッシュを確定させ
    /// ない（`docs/design/keyed-update-op-design.md` §6 不変条件 10 参照）。
    /// この挙動は「壊れているアイテムのせいで他アイテムの更新まで
    /// ブロックされる」ことは意味しない: 本テストは壊れていない他アイテム
    /// （`b`）がライブ DOM 上では実際に新しい内容へ書き込まれていること
    /// （op ループ自体はキーごとに逐次実行され、`resync_required` は
    /// 「達成 Node としてキャッシュへ確定させない」ためのフラグに過ぎない
    /// こと）を確認し、「無限にハングする」のではなく「毎 dirty tick
    /// ごとに境界のあるコストで再試行される」設計であることを裏付ける。
    #[test]
    fn apply_ops_with_items_with_placeholder_old_items_still_writes_healthy_items_when_one_permanently_fails(
    ) {
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            fail_replace_children_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };
        let old_items = synthesize_live_placeholder_items(&mut dom);
        let new_items = vec![
            // `a` は実運用では `RawHtml` 混入等で構築が恒久的に失敗する
            // アイテムを表す（`fail_replace_children_for` で模擬）。
            item("a", "new-a"),
            item("b", "new-b"),
        ];

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.stale_update_keys.contains("a"),
            "壊れているアイテムは stale として記録されるはず"
        );
        assert!(
            outcome.invalidated_nested_fields.is_empty(),
            "壊れているアイテムはライブ DOM が変化していないため \
             invalidated_nested_fields には影響しないはず"
        );
        assert_eq!(
            dom.children.get("b"),
            Some(&vec![text("new-b")]),
            "壊れていない他アイテム（b）は実際に新しい内容へ書き込まれて \
             いるはず（`resync_required` は境界のあるコストでの再試行を \
             示すフラグであり、他アイテムの更新までブロックしない）"
        );
    }

    // --- exchange_children（子ノード交換のコミットフェーズ部分失敗ロールバック）---

    /// `ChildExchangeDom` の native モック（`char` を子ノード識別子として
    /// 使う `Vec` ベースの実装）。`fail_remove_at`/`fail_insert_at`
    /// （0-origin の呼び出し回数目）で任意の `remove_child`/`insert_before`
    /// 呼び出しを決定的に失敗させられる（「n 回目の append_child を失敗させる
    /// テストダブル」。`insert_before` は
    /// `reference: None` の呼び出しが `append_child` 相当、トレイト doc
    /// 参照）。
    #[derive(Default)]
    struct VecChildExchange {
        children: Vec<char>,
        fail_remove_at: Option<usize>,
        fail_insert_at: Option<usize>,
        remove_calls: usize,
        insert_calls: usize,
        rollback_failed_calls: usize,
    }

    impl ChildExchangeDom for VecChildExchange {
        type Node = char;

        fn current_children(&mut self) -> Vec<char> {
            self.children.clone()
        }

        fn remove_child(&mut self, node: &char) -> bool {
            let call_index = self.remove_calls;
            self.remove_calls += 1;
            if self.fail_remove_at == Some(call_index) {
                return false;
            }
            if let Some(pos) = self.children.iter().position(|c| c == node) {
                self.children.remove(pos);
            }
            true
        }

        fn insert_before(&mut self, node: &char, reference: Option<&char>) -> bool {
            let call_index = self.insert_calls;
            self.insert_calls += 1;
            if self.fail_insert_at == Some(call_index) {
                return false;
            }
            let pos = match reference {
                Some(r) => self
                    .children
                    .iter()
                    .position(|c| c == r)
                    .unwrap_or(self.children.len()),
                None => self.children.len(),
            };
            self.children.insert(pos, *node);
            true
        }

        fn on_rollback_failed(&mut self) {
            self.rollback_failed_calls += 1;
        }
    }

    /// 旧子ノード取り外しフェーズの `i` 件目（0-origin）で `remove_child`
    /// が失敗した場合、既に取り外し済みの `0..i` 件が、まだ付いたままの
    /// `i` 件目の直前へ元の順序で再度取り付けられ、構造が Update 適用開始
    /// 前の状態へ完全に復元されること（`docs/design/keyed-update-op-design.md`
    /// §6 不変条件 6「取り外しフェーズでの失敗」の回帰固定）。
    #[test]
    fn exchange_children_restores_old_structure_when_nth_remove_fails() {
        let mut dom = VecChildExchange {
            children: vec!['a', 'b', 'c'],
            fail_remove_at: Some(1), // 2 件目（'b'）の remove_child が失敗
            ..Default::default()
        };
        let built = vec!['x', 'y'];

        let achieved = exchange_children(&mut dom, &built);

        assert!(!achieved, "部分失敗時は false（未達成）を返すはず");
        assert_eq!(
            dom.children,
            vec!['a', 'b', 'c'],
            "取り外し済み分がロールバックにより元の順序で復元され、\
             構造は Update 適用開始前と一致するはず"
        );
        assert_eq!(
            dom.rollback_failed_calls, 0,
            "ロールバック自体は成功しているはず"
        );
    }

    /// 旧子ノードの取り外しをすべて終えた後、新子ノード `j` 件目
    /// （0-origin）の `insert_before`（`append_child` 相当）が失敗した
    /// 場合、追加済み `0..j` 件を取り除き、保持しておいた旧子ノード列が
    /// 元の順序で再度取り付けられること（設計書 §6 不変条件 6「取り付け
    /// フェーズでの失敗」の回帰固定）。
    #[test]
    fn exchange_children_restores_old_structure_when_nth_append_fails() {
        let mut dom = VecChildExchange {
            children: vec!['a', 'b'],
            fail_insert_at: Some(1), // 2 件目（'y'）の insert_before が失敗
            ..Default::default()
        };
        let built = vec!['x', 'y', 'z'];

        let achieved = exchange_children(&mut dom, &built);

        assert!(!achieved, "部分失敗時は false（未達成）を返すはず");
        assert_eq!(
            dom.children,
            vec!['a', 'b'],
            "追加済み新子ノードが取り除かれ、旧子ノード列が元の順序で \
             再度取り付けられ、構造は Update 適用開始前と一致するはず"
        );
        assert_eq!(
            dom.rollback_failed_calls, 0,
            "ロールバック自体は成功しているはず"
        );
    }

    /// ロールバック手順自体（取り外し済みノードの再取り付け）が失敗する
    /// 残余リスク（設計書 §6 不変条件 6「残る有限のリスク」）が発生した
    /// 場合、`on_rollback_failed` が呼ばれ、当該アイテムの構造が不定状態
    /// （部分的にしか復元されない）になりうることを許容すること。
    #[test]
    fn exchange_children_reports_rollback_failure_without_panicking() {
        let mut dom = VecChildExchange {
            children: vec!['a', 'b', 'c'],
            fail_remove_at: Some(1), // 'b' の remove_child が失敗
            fail_insert_at: Some(0), // ロールバックの再取り付けも失敗
            ..Default::default()
        };
        let built = vec!['x'];

        let achieved = exchange_children(&mut dom, &built);

        assert!(!achieved);
        assert_eq!(
            dom.rollback_failed_calls, 1,
            "ロールバック失敗が検知され on_rollback_failed が呼ばれるはず \
             （`unwrap()`/`panic!` を使わず処理を継続する）"
        );
        assert_eq!(
            dom.children,
            vec!['b', 'c'],
            "ロールバック自体が失敗したため完全復元はできないが（残余 \
             リスクとして許容）、それ以上の破壊（例: built の混入）は \
             起きないはず"
        );
    }

    // --- replace_root_node（ルート要素置換のコミットフェーズ部分失敗ロールバック）---

    /// `RootReplaceDom` の native モック（`char` をノード識別子として使う）。
    /// `fail_insert`/`fail_remove_old`/`fail_remove_new` で
    /// `insert_before`/`remove`（`old` 対象）/`remove`（ロールバックの
    /// `new` 対象）をそれぞれ独立に決定的に失敗させられる（「insert_before /
    /// remove_child それぞれの失敗を注入するテストダブル」）。
    #[derive(Default)]
    struct VecRootReplace {
        fail_insert: bool,
        fail_remove_old: bool,
        fail_remove_new: bool,
        inserted: Vec<char>,
        removed: Vec<char>,
        rollback_failed_calls: usize,
    }

    impl RootReplaceDom for VecRootReplace {
        type Node = char;

        fn insert_before(&mut self, new: &char, _old: &char) -> bool {
            if self.fail_insert {
                return false;
            }
            self.inserted.push(*new);
            true
        }

        fn remove(&mut self, node: &char) -> bool {
            if *node == 'o' && self.fail_remove_old {
                return false;
            }
            if *node == 'n' && self.fail_remove_new {
                return false;
            }
            self.removed.push(*node);
            true
        }

        fn on_rollback_failed(&mut self) {
            self.rollback_failed_calls += 1;
        }
    }

    /// 挿入・除去のいずれも成功した場合、`true` を返し `new` の挿入・
    /// `old` の除去がちょうど 1 回ずつ行われること（正常系の裏付け）。
    #[test]
    fn replace_root_node_succeeds_when_both_operations_succeed() {
        let mut dom = VecRootReplace::default();

        let achieved = replace_root_node(&mut dom, &'o', &'n');

        assert!(achieved);
        assert_eq!(dom.inserted, vec!['n']);
        assert_eq!(dom.removed, vec!['o']);
        assert_eq!(dom.rollback_failed_calls, 0);
    }

    /// 新要素の挿入自体が失敗した場合、`old` には一切触れず（`remove` が
    /// 呼ばれない）`false` を返すこと（挿入失敗後に旧要素だけ削除してキーが
    /// 消滅する不具合の防止）。
    #[test]
    fn replace_root_node_leaves_old_untouched_when_insert_fails() {
        let mut dom = VecRootReplace {
            fail_insert: true,
            ..Default::default()
        };

        let achieved = replace_root_node(&mut dom, &'o', &'n');

        assert!(!achieved);
        assert!(
            dom.removed.is_empty(),
            "挿入が失敗した場合、old の除去を試みてはならない（キー消滅の \
             防止）"
        );
        assert_eq!(dom.rollback_failed_calls, 0);
    }

    /// 新要素の挿入は成功したが旧要素の除去が失敗した場合、挿入済みの
    /// `new` を取り除いて挿入前の状態へロールバックし `false` を返すこと
    /// （挿入成功後の削除失敗による同一キー要素の重複を防ぐ）。
    #[test]
    fn replace_root_node_rolls_back_inserted_new_when_remove_old_fails() {
        let mut dom = VecRootReplace {
            fail_remove_old: true,
            ..Default::default()
        };

        let achieved = replace_root_node(&mut dom, &'o', &'n');

        assert!(!achieved);
        assert_eq!(dom.inserted, vec!['n'], "new の挿入自体は成功しているはず");
        assert_eq!(
            dom.removed,
            vec!['n'],
            "old の除去は失敗するため、代わりに挿入済みの new がロール \
             バックで取り除かれ、old のみが残る状態へ復元されるはず \
             （old 自体は一度も除去されていないため removed には含まれ \
             ない）"
        );
        assert_eq!(dom.rollback_failed_calls, 0);
    }

    /// ロールバック手順自体（挿入済み `new` の除去）も失敗した場合、
    /// `on_rollback_failed` が呼ばれ、`unwrap()`/`panic!` を使わず処理を
    /// 継続すること（設計書 §6 不変条件 6「残る有限のリスク」と同種の
    /// 許容）。
    #[test]
    fn replace_root_node_reports_rollback_failure_without_panicking() {
        let mut dom = VecRootReplace {
            fail_remove_old: true,
            fail_remove_new: true,
            ..Default::default()
        };

        let achieved = replace_root_node(&mut dom, &'o', &'n');

        assert!(!achieved);
        assert_eq!(
            dom.rollback_failed_calls, 1,
            "ロールバック失敗が検知され on_rollback_failed が呼ばれるはず"
        );
        assert!(
            dom.removed.is_empty(),
            "old も new もいずれも除去できておらず、new が挿入されたまま \
             old と共存する不定状態が残りうる（残余リスクとして許容）"
        );
    }

    /// `apply_ops_with_items` の呼び出し元側:
    /// `KeyedListDom::replace_root` が `false`（DOM 操作
    /// 失敗、`CountingDom::fail_replace_root_for` で模擬）を返した場合、
    /// `resync_required` が立ち、`items`（ライブ側）が一切変更されない
    /// こと（`replace_root` が返す `false` を無視して無条件に「達成」と
    /// キャッシュしてしまう不具合の再発防止）。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_replace_root_fails() {
        let old_items = vec![(
            "a".to_string(),
            el("li", vec![("data-key", "a")], vec![text("old")]),
        )];
        let new_items = vec![(
            "a".to_string(),
            el("div", vec![("data-key", "a")], vec![text("new")]),
        )];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            fail_replace_root_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "replace_root が false を返した場合、キャッシュを確定させず \
             再同期を要求するはず"
        );
        assert_eq!(
            dom.items,
            vec!["a".to_string()],
            "replace_root 失敗時はライブ側（items）が一切変更されない \
             はず（CountingDom::replace_root の fail-closed 契約）"
        );
        assert_eq!(dom.calls.replace_root, 1);
    }

    /// `apply_ops_with_items` の `Insert` op で `insert_before_batch` が実
    /// DOM 挿入失敗を返した場合、`resync_required` が立ち `final_keys` から
    /// 対象キーが除外され、`items`（ライブ側）が一切変更されないこと。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_insert_before_batch_fails() {
        let old_items: Vec<(String, Node)> = vec![];
        let new_items = vec![item("a", "new")];
        let mut dom = CountingDom {
            items: vec![],
            fail_insert_before_batch_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "insert_before_batch が false を返した場合、キャッシュを確定 \
             させず再同期を要求するはず"
        );
        assert!(
            outcome.final_keys.is_empty(),
            "未達成の Insert 対象キーは final_keys から除外されるはず"
        );
        assert!(
            dom.items.is_empty(),
            "insert_before_batch 失敗時はライブ側（items）が一切変更 \
             されないはず"
        );
    }

    /// `apply_ops_with_items` の `Move` op で `move_before` が実 DOM 移動
    /// 失敗を返した場合、`resync_required` が立ち `items`（ライブ側の並び）
    /// が一切変更されないこと。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_move_before_fails() {
        let old_items = vec![item("a", "a-text"), item("b", "b-text")];
        let new_items = vec![item("b", "b-text"), item("a", "a-text")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            fail_move_before_for: std::collections::HashSet::from(["b".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "move_before が false を返した場合、再同期を要求するはず"
        );
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "b".to_string()],
            "move_before 失敗時はライブ側（並び順）が一切変更されない \
             はず"
        );
    }

    /// `apply_ops_with_items` の `Remove` op で `remove_child` が実 DOM
    /// 削除失敗を返した場合、`resync_required` が立ち `items`（ライブ側）
    /// から対象キーが取り除かれないこと。保持キー（`b`）を残す構成にしてあるのは、
    /// 全キー削除（保持キー 0 件）だと一括 clear 経路
    /// （`apply_ops_with_items_signals_resync_required_when_clear_children_fails`
    /// 参照）へ入り本来検証したい `remove_child` 個別失敗パスを通らなく
    /// なるため。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_remove_child_fails() {
        let old_items = vec![item("a", "a-text"), item("b", "b-text")];
        let new_items = vec![item("b", "b-text")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            fail_remove_child_for: std::collections::HashSet::from(["a".to_string()]),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "remove_child が false を返した場合、再同期を要求するはず"
        );
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "b".to_string()],
            "remove_child 失敗時はライブ側（items）から対象キーを取り除いて \
             はならない"
        );
    }

    // --- 全キー削除の一括 clear 経路（イシュー #1373） ---

    /// 全キー削除（1,000 件 → 0 件）は `clear_children` を 1 回だけ呼び、
    /// `remove_child`/`diff_keyed_items` 経由の per-item 走査を一切
    /// 発生させない（本イシューの目的そのもの、O(N) → O(1) の機械固定）。
    #[test]
    fn apply_ops_with_items_clears_all_keys_via_single_clear_children_call() {
        const N: usize = 1_000;
        let old_items = items_n(N, "v");
        let new_items: Vec<(String, Node)> = vec![];
        let mut dom = CountingDom {
            items: keys_n(N),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.final_keys.is_empty(),
            "全キー削除後の final_keys は空のはず"
        );
        assert!(
            !outcome.resync_required,
            "clear_children が成功したので再同期は不要のはず"
        );
        assert_eq!(
            dom.calls.clear_children, 1,
            "一括 clear 経路は clear_children をちょうど 1 回だけ呼ぶはず"
        );
        assert_eq!(
            dom.calls.remove_child, 0,
            "一括 clear 経路は remove_child を 1 件も呼ばないはず（O(1) 化\
             の目的そのもの）"
        );
        assert!(
            dom.items.is_empty(),
            "clear_children 適用後、ライブ側（items）は空のはず"
        );
    }

    /// 保持キーが 1 件でもあれば一括 clear 経路には入らない（部分 Remove は
    /// 従来どおり per-item 経路を通る）。
    #[test]
    fn apply_ops_with_items_does_not_use_clear_path_when_some_keys_are_kept() {
        let old_items = vec![item("a", "a-text"), item("b", "b-text")];
        let new_items = vec![item("b", "b-text")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "b".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(outcome.final_keys, vec!["b".to_string()]);
        assert_eq!(
            dom.calls.clear_children, 0,
            "保持キーがある部分 Remove では一括 clear 経路に入らないはず"
        );
        assert_eq!(
            dom.calls.remove_child, 1,
            "部分 Remove は従来どおり per-item の remove_child を呼ぶはず"
        );
    }

    /// `old_items`/`new_items` がともに空（保持アイテムなし）の場合は
    /// `clear_children` も呼ばない（境界呼び出しゼロを維持する既存契約）。
    #[test]
    fn apply_ops_with_items_calls_nothing_when_both_empty() {
        let old_items: Vec<(String, Node)> = vec![];
        let new_items: Vec<(String, Node)> = vec![];
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(outcome.final_keys.is_empty());
        assert!(!outcome.resync_required);
        assert_eq!(dom.calls.total(), 0, "境界呼び出しは 1 回も発生しないはず");
        assert!(
            !outcome.dom_mutated,
            "境界呼び出しが 1 回も発生しないため false のはず（イシュー #1381）"
        );
    }

    /// `clear_children` が失敗（`false`）を返した場合、`resync_required` が
    /// 立ち、内部キャッシュ（`items`）は「達成」として確定されない
    /// （`KeyedListDom::clear_children` doc「キャッシュ更新は完全成功時
    /// のみ」契約の回帰テスト）。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_clear_children_fails() {
        let old_items = vec![item("a", "a-text")];
        let new_items: Vec<(String, Node)> = vec![];
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            fail_clear_children: true,
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "clear_children が false を返した場合、再同期を要求するはず"
        );
        assert_eq!(dom.calls.clear_children, 1);
    }

    /// [`DefaultClearDom::clear_children`]（per-item フォールバック実装）は
    /// `first_element_child`/`remove_child` による走査へ収束し、最終的に
    /// 全キーを取り除く。
    #[test]
    fn clear_children_per_item_fallback_removes_all_element_children() {
        let mut dom = DefaultClearDom {
            items: vec!["a".to_string(), "b".to_string(), "c".to_string()],
            ..Default::default()
        };

        let ok = dom.clear_children();

        assert!(ok, "全件削除に成功すれば true を返すはず");
        assert!(dom.items.is_empty());
        assert_eq!(
            dom.remove_child_calls, 3,
            "per-item フォールバックは remove_child を要素数分だけ呼ぶはず"
        );
        assert_eq!(
            dom.first_element_child_calls, 4,
            "先頭要素を都度読み直す per-item 走査のはず（3 回の削除 + \
             最終確認で None を返す 1 回）"
        );
    }

    /// 回帰固定: `first_element_child`/
    /// `remove_child` は要素のみを走査する API のため、要素間のテキスト
    /// ノード等（`stray_text_nodes` が代理）は per-item 走査だけでは
    /// 検出・除去できない。`clear_children` はこれらも明示的にクリアして
    /// はじめて「全子ノード」契約（[`KeyedListDom::clear_children`] doc
    /// 参照）を満たすことを固定する。要素が 0 件（`first_element_child` が
    /// 一度も `Some` を返さない）の構成でも検証し、「要素を持たない
    /// テキストのみのコンテナ」ケースを直接カバーする。
    #[test]
    fn clear_children_per_item_fallback_also_removes_stray_text_nodes() {
        let mut dom = DefaultClearDom {
            items: vec!["a".to_string()],
            stray_text_nodes: 2,
            ..Default::default()
        };

        let ok = dom.clear_children();

        assert!(ok, "全件削除に成功すれば true を返すはず");
        assert!(dom.items.is_empty(), "要素も除去されるはず");
        assert_eq!(
            dom.stray_text_nodes, 0,
            "per-item フォールバックは要素以外の子ノード（テキストノード等）も \
             除去して初めて「全子ノード」契約を満たすはず"
        );

        let mut text_only_dom = DefaultClearDom {
            items: vec![],
            stray_text_nodes: 1,
            ..Default::default()
        };
        assert!(text_only_dom.clear_children());
        assert_eq!(
            text_only_dom.stray_text_nodes, 0,
            "要素を持たないテキストのみのコンテナでも stray_text_nodes は \
             除去されるはず（要素ゼロで per-item 走査が早期終了しても \
             テキスト除去を省略してはならない）"
        );
    }

    /// core の上限内で旧経路の上限（4,096 件）を超えたら、照合せず全削除と全挿入で作り直す。
    #[test]
    fn apply_ops_with_items_rebuilds_above_legacy_limit() {
        let old_items: Vec<(String, Node)> = vec![item("k0", "v"), item("old", "v")];
        let new_items: Vec<(String, Node)> = (0..=LEGACY_MAX_ITEMS)
            .map(|i| item(&format!("k{i}"), "v"))
            .collect();
        assert!(new_items.len() <= fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS);
        let mut dom = CountingDom {
            items: vec!["k0".to_string(), "old".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert!(outcome.dom_mutated);
        assert_eq!(dom.calls.clear_children, 1);
        let expected: Vec<String> = new_items.iter().map(|(k, _)| k.clone()).collect();
        assert_eq!(dom.items, expected);
    }

    /// 再同期（旧側も上限超過）でも作り直しで収束し、再び再同期を要求しない。
    #[test]
    fn apply_ops_with_items_resync_above_legacy_limit_converges() {
        let keys: Vec<String> = (0..LEGACY_MAX_ITEMS + 10)
            .map(|i| format!("k{i}"))
            .collect();
        let old_items: Vec<(String, Node)> = keys
            .iter()
            .map(|k| (k.clone(), Node::Text(String::new())))
            .collect();
        let new_items: Vec<(String, Node)> = keys.iter().rev().map(|k| item(k, "v")).collect();
        let mut dom = CountingDom {
            items: keys.clone(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        let expected: Vec<String> = keys.iter().rev().cloned().collect();
        assert_eq!(dom.items, expected);
    }

    /// 旧経路の上限を超えた一覧も全削除できる。
    #[test]
    fn apply_ops_with_items_clears_list_above_legacy_limit() {
        let keys: Vec<String> = (0..=LEGACY_MAX_ITEMS).map(|i| format!("k{i}")).collect();
        let old_items: Vec<(String, Node)> = keys.iter().map(|k| item(k, "v")).collect();
        let new_items: Vec<(String, Node)> = vec![];
        let mut dom = CountingDom {
            items: keys.clone(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert!(dom.items.is_empty());
    }

    /// core の上限を超えたら DOM に触れず再同期を要求する。
    #[test]
    fn apply_ops_with_items_signals_resync_required_above_core_limit() {
        let old_items: Vec<(String, Node)> = vec![item("k0", "v")];
        let new_items: Vec<(String, Node)> = (0
            ..=fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS)
            .map(|i| (format!("k{i}"), Node::Text(String::new())))
            .collect();
        let mut dom = CountingDom {
            items: vec!["k0".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(outcome.resync_required);
        assert!(!outcome.dom_mutated);
        assert_eq!(dom.items, vec!["k0".to_string()]);
    }

    /// 旧経路の上限ちょうどの件数は従来どおり照合する。
    #[test]
    fn apply_ops_with_items_reconciles_at_legacy_limit() {
        let old_items: Vec<(String, Node)> = vec![];
        let new_items: Vec<(String, Node)> = (0..LEGACY_MAX_ITEMS)
            .map(|i| item(&format!("k{i}"), "v"))
            .collect();
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(dom.items.len(), LEGACY_MAX_ITEMS);
    }

    /// 異常系（PR #1390 レビュー是正、イシュー #1375）: `diff_keyed_items`
    /// が上限超過（HashDoS 対策の追加防御）で `Err` を返す場合、
    /// `apply_ops_with_items` は `HashMap`/`HashSet` を構築する diff 計算・
    /// DOM 操作を一切行わず、既存の `resync_required` フォールバックへ
    /// 委ねる（ライブ DOM が一切変更されないことも固定する）。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_item_count_exceeds_limit() {
        let old_items: Vec<(String, Node)> = vec![];
        let new_items: Vec<(String, Node)> = (0
            ..=fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS)
            .map(|i| item(&format!("k{i}"), "v"))
            .collect();
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "項目数上限超過時は再同期を要求するはず"
        );
        assert!(
            dom.items.is_empty(),
            "上限超過時は diff 計算・DOM 操作を一切行わないはず"
        );
        assert!(outcome.invalidated_nested_fields.is_empty());
    }

    /// 一括 clear 経路も通常経路と同一の上限検証を先に
    /// 適用し、上限超過の `old_items` + 空 `new_items` で `clear_children`
    /// を呼ばず fail-closed に `resync_required` を返すこと（入力形状による
    /// 既存防御の迂回を塞ぐ）。
    #[test]
    fn clear_fast_path_signals_resync_required_when_old_items_exceed_limit() {
        let old_items: Vec<(String, Node)> = (0
            ..=fandhe_frontend_core::keyed::MAX_KEYED_LIST_ITEMS)
            .map(|i| item(&format!("k{i}"), "v"))
            .collect();
        let new_items: Vec<(String, Node)> = vec![];
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "上限超過の全削除は clear ではなく再同期を要求するはず"
        );
        assert_eq!(
            dom.calls.clear_children, 0,
            "上限超過時は clear_children を呼ばないはず"
        );
        assert!(outcome.final_keys.is_empty());
        assert!(outcome.invalidated_nested_fields.is_empty());
    }

    // --- コスト固定テスト（Update op 版）---
    //
    // `apply_ops` の cost-fixed テストは `diff_keys`（内容比較
    // なし）のみを経由するため `Update` を発行しない。`Update` 経路
    // （`apply_ops_with_items`）は `find_by_key` が `Remove`/`Move` 用の
    // sibling 走査 `find_child_by_key` を流用すると「`Update` 件数 ×
    // リスト長」に比例する呼び出しへ退行しうる（`find_by_key` doc 参照）。
    // 特に構造変化を伴わない純粋な内容
    //変更のみの構成（`Insert`/`Move` が 1 件も無く `child_at` が未呼び
    // 出しのケース）は `WebSysKeyedDom` のキャッシュも温まっていないため、
    // 素朴な実装だと最悪ケースになる。本テストはこの「全件 Update・構造
    // 変化なし」という最悪ケースの呼び出し回数を固定する。

    fn items_n(n: usize, content_prefix: &str) -> Vec<(String, Node)> {
        (0..n)
            .map(|i| item(&format!("k{i}"), &format!("{content_prefix}{i}")))
            .collect()
    }

    /// 1,000 行すべての内容が変わり構造変化が一切無い（キー集合・並びは
    /// 完全に同一）最悪ケース: 実測 4,000 回（`find_by_key`/`sync_attrs`/
    /// `replace_item_children`/`tag_name` 各 1,000 回。`tag_name` は `Update` 1 件につき
    /// 1 回、親タグ置換要否のライブ判定用の呼び出し。`find_by_key`
    /// 初回呼び出しの `first_element_child` によるキャッシュ構築コストは
    /// 本ケースでは計上されない〔以降は実 DOM 非依存の `Vec` 線形走査〕）に
    /// 対して +約 12.5% のタイトな上限（4,500 回）で固定する。`find_by_key`
    /// が sibling 走査（`first_element_child`/`next_element_sibling`/
    /// `item_key`）へ退行した場合、この呼び出し回数は N² 相当（実測
    /// 500,000 回超）へ跳ね上がるため、上限超過はこの O(n²) 退行の再発検知
    /// として機能する。
    #[test]
    fn apply_ops_with_items_update_all_1000_rows_with_no_structural_change_stays_linear() {
        const N: usize = 1_000;
        let old_items = items_n(N, "old-");
        let new_items = items_n(N, "new-");
        let mut dom = CountingDom {
            items: (0..N).map(|i| format!("k{i}")).collect(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(outcome.final_keys.len(), N);
        assert!(outcome.stale_update_keys.is_empty());
        let total = dom.calls.total();
        assert!(
            total <= 4_500,
            "1,000 行全件 Update（構造変化なし）の DOM 操作総数は 4,500 回 \
             以内のはず（実測: {total}、内訳: {:?}）。`find_by_key` の \
             O(1) 相当解決（イシュー #1324）からの退行（sibling 走査への \
             フォールバック等）を検知する上限",
            dom.calls
        );
    }

    /// 既存 1,000 行中 1 件のみ内容が変わるケース（実運用で最も典型的な
    /// 単一項目更新）: 実測 2,002 回程度（`first_element_child` 1 回 +
    /// `find_by_key`/`sync_attrs`/`replace_item_children`/`tag_name`
    /// （`Update` 1 件につき 1 回）各 1 回、キャッシュ構築の sibling 走査
    /// 999 回分は `next_element_sibling` に計上）に対してタイトな上限
    /// （1,500 回、末尾要素想定で `next_element_sibling` 999 回 + 前述
    /// 5 回 = 1,004 回に余裕を持たせた値）で固定する。
    #[test]
    fn apply_ops_with_items_update_one_of_1000_rows_stays_linear() {
        const N: usize = 1_000;
        let old_items = items_n(N, "v");
        let mut new_items = old_items.clone();
        new_items[0] = item("k0", "changed");
        let mut dom = CountingDom {
            items: (0..N).map(|i| format!("k{i}")).collect(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(outcome.final_keys.len(), N);
        assert!(outcome.stale_update_keys.is_empty());
        let total = dom.calls.total();
        assert!(
            total <= 1_500,
            "1,000 行中 1 件更新の DOM 操作総数は 1,500 回以内のはず \
             （実測: {total}、内訳: {:?}）",
            dom.calls
        );
    }

    // --- コスト固定テスト（イシュー #1374、Remove/Move のハンドル
    // キャッシュ統合版）---
    //
    // `apply_ops_with_items` は `Remove`/`Move` の対象解決に旧
    // `find_child_by_key`（`first_element_child`/`next_element_sibling`/
    // `item_key` による毎回の sibling 走査）を使わず、`Update` と共通の
    // `KeyedListDom::find_by_key`（ハンドルキャッシュ経由）を使う（本
    // モジュール doc・`find_by_key` トレイト doc 参照）。以下のテストは
    // `apply_ops_with_items` の diff 適用ループ中に sibling 走査系メソッド
    // （`first_element_child`/`next_element_sibling`/`item_key`）が一切
    // 呼ばれないことを固定する（受け入れ基準 1 の機械固定、退行時は
    // これらのカウンタが 0 でなくなり即座に検知する）。

    /// 1,000 行中 999 行削除・1 行保持（全削除ではなく、`Remove` op 適用
    /// ループを実際に通す構成）: `new_items` を空にすると、
    /// `apply_ops_with_items` 冒頭の一括 clear 高速経路（`new_items.is_empty()`
    /// かつ `old_items` 非空で `diff_keyed_items`/`find_by_key`/`remove_child`
    /// を一切呼ばず `clear_children` 1 回に集約する分岐、本関数冒頭のコメント
    /// 参照）へ迂回し、検証したい `Remove` op 適用ループ（`find_by_key`/
    /// `remove_child`）を一度も通らない。一括 clear 経路自体の検証は専用テスト
    /// [`apply_ops_with_items_clears_all_keys_via_single_clear_children_call`]・
    /// [`apply_ops_with_items_does_not_use_clear_path_when_some_keys_are_kept`]・
    /// [`apply_ops_with_items_signals_resync_required_when_clear_children_fails`]
    /// が担うため、本テストは `new_items` を非空（末尾 1 件を保持）にして
    /// 確実に通常の diff 適用ループへ入るようにする。
    ///
    /// `apply_ops_with_items` は `old_items`（引数）を diff 入力に使い、DOM
    /// から現在のキー列を読まない（[`apply_ops`] の `dom_item_keys` 呼び出し
    /// はここには無い）ため、sibling 走査は構造的にゼロになる。
    /// `diff_keyed_items` は `Remove` を `old_items` の出現順（`k0, k1, ...`）
    /// で発行し、各 `Remove` の対象キーは直前の `Remove` で先頭要素が取り
    /// 除かれた結果、常に `CountingDom.items` の先頭（index 0）に位置する。
    /// `find_by_key` の実装（`Vec::position`）は一致した時点で走査を打ち
    /// 切るため、この「常に先頭」という性質により 999 件の削除でも総走査コストは
    /// O(n) に収まる（最悪ケースなら O(n²) になり得る一般的な `Vec` 線形走査
    /// とは異なる、本テスト固有の理由。なお `CountingDom` は呼び出し回数のみを
    /// 数えるモックであり、実際の要素移動量〔`Vec::remove` によるシフトコスト〕は
    /// 計測しない — その計算量保証は実装本体
    /// [`crate::keyed_children_cache::KeyedChildrenCache`] を直接駆動する native
    /// テスト
    /// `crate::keyed_children_cache::tests::remove_all_but_last_never_shifts_elements`
    /// が固定する）。末尾 1 件（保持対象）は内容も位置も変わらないため
    /// `Move`/`Update` は発生しない。実測 1,998 回（`find_by_key`/
    /// `remove_child` 各 999 回）に余裕を持った上限（2,500 回）で固定する。
    #[test]
    fn apply_ops_with_items_remove_all_but_last_of_1000_rows_stays_linear() {
        const N: usize = 1_000;
        let old_items = items_n(N, "v");
        let new_items: Vec<(String, Node)> = vec![old_items[N - 1].clone()];
        let mut dom = CountingDom {
            items: (0..N).map(|i| format!("k{i}")).collect(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert_eq!(
            outcome.final_keys,
            vec![format!("k{}", N - 1)],
            "末尾 1 件のみ保持されるはず"
        );
        assert!(!outcome.resync_required);
        assert_eq!(
            dom.items,
            vec![format!("k{}", N - 1)],
            "全削除後はライブ側（items）も保持した 1 件のみになるはず"
        );
        assert_eq!(
            dom.calls.clear_children, 0,
            "本テストは一括 clear 高速経路（イシュー #1373）を通らない \
             構成のはず（`new_items` が非空）。0 でなければ意図せず \
             clear 経路へ迂回しており、Remove op 適用ループの \
             find_by_key/remove_child が未検証のまま PASS してしまう \
             （PR #1392 レビュー指摘〔Medium〕の再発検知）"
        );
        assert_eq!(
            dom.calls.first_element_child + dom.calls.next_element_sibling + dom.calls.item_key,
            0,
            "Remove の対象解決に sibling 走査（first_element_child/ \
             next_element_sibling/item_key）が発生してはならない \
             （旧 find_child_by_key の再混入を検知、内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.find_by_key,
            N - 1,
            "Remove 999 件それぞれが find_by_key を 1 回ずつ呼ぶはず \
             （内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.remove_child,
            N - 1,
            "Remove 999 件それぞれが remove_child を 1 回ずつ呼ぶはず \
             （内訳: {:?}）",
            dom.calls
        );
        let total = dom.calls.total();
        assert!(
            total <= 2_500,
            "1,000 行中 999 行削除の DOM 操作総数は 2,500 回以内のはず \
             （実測: {total}、内訳: {:?}）。ハンドルキャッシュ統合 \
             （イシュー #1374）からの退行を検知する上限",
            dom.calls
        );
    }

    /// 1,000 行の並び替え（先頭↔末尾を含む全体反転、Move 主体）:
    /// `Remove`/`Insert` を伴わない純粋な Move のみの構成でも sibling 走査
    /// （`first_element_child`/`next_element_sibling`/`item_key`）が一切
    /// 発生しないことを固定する（受け入れ基準 1）。適用後の並びが目標
    /// （反転順）と一致することも合わせて検証する。合計呼び出し回数は
    /// 上限を設けない（`find_by_key` の `Vec` 線形走査コスト自体は本
    /// イシューの対象外、本モジュール `find_by_key` トレイト doc 参照）。
    #[test]
    fn apply_ops_with_items_reorder_1000_rows_has_no_sibling_traversal() {
        const N: usize = 1_000;
        let old_items = items_n(N, "v");
        let mut new_items = old_items.clone();
        new_items.reverse();
        let mut dom = CountingDom {
            items: (0..N).map(|i| format!("k{i}")).collect(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        let expected: Vec<String> = (0..N).rev().map(|i| format!("k{i}")).collect();
        assert_eq!(
            dom.items, expected,
            "適用後のライブ側の並びは反転順と一致するはず"
        );
        assert_eq!(
            dom.calls.first_element_child + dom.calls.next_element_sibling + dom.calls.item_key,
            0,
            "Move の対象解決に sibling 走査が発生してはならない（旧 \
             find_child_by_key の再混入を検知、内訳: {:?}）",
            dom.calls
        );
    }

    // --- 連続 Insert 区間の行プロトタイプ clone 経路（イシュー #1385）---

    /// 空リストへ 1,000 行を一括挿入する構成（同型テンプレート成立）で
    /// `create_items_from_template` がちょうど 1 回だけ呼ばれ、`create_item`
    /// は 0 回のまま（個別生成を一切経由しない）ことを固定する（受け入れ
    /// 基準 1・計画 §5.1）。`insert_before_batch` も区間 1 件につき 1 回
    /// （#1320 の集約契約）に留まる。
    #[test]
    fn apply_ops_with_items_create_1000_rows_from_empty_uses_single_template_batch() {
        const N: usize = 1_000;
        let old_items: Vec<(String, Node)> = Vec::new();
        let new_items = items_n(N, "v");
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        let expected: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        assert_eq!(dom.items, expected);
        assert_eq!(
            dom.calls.create_items_from_template, 1,
            "同型 1,000 行は 1 回のテンプレート一括構築で完結するはず"
        );
        assert_eq!(
            dom.calls.create_item, 0,
            "テンプレート経路成功時は個別 create_item を呼ばないはず"
        );
        assert_eq!(
            dom.calls.insert_before_batch, 1,
            "連続 Insert 区間 1 件につき挿入は 1 回に集約されるはず（#1320）"
        );
    }

    /// 区間長 1（`Insert` が 1 件のみ、前後を保持キーが挟む）の場合は
    /// `derive_item_template` の呼び出し自体を含めテンプレート経路を使わず
    /// 従来どおり `create_item` 1 回で構築することを固定する（clone の
    /// 利得がない区間長 1 での退行防止、計画 §3.3）。
    #[test]
    fn apply_ops_with_items_single_insert_does_not_use_template_path() {
        let old_items = vec![item("a", "v"), item("c", "v")];
        let new_items = vec![item("a", "v"), item("b", "v"), item("c", "v")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "c".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(dom.calls.create_items_from_template, 0);
        assert_eq!(dom.calls.create_item, 1);
    }

    /// 非同型混在（1 行だけタグが異なる）区間は `derive_item_template` が
    /// `None` を返すため個別生成へフォールバックし、`create_items_from_template`
    /// 自体が呼ばれないことを固定する。
    #[test]
    fn apply_ops_with_items_falls_back_to_create_item_when_run_is_not_isomorphic() {
        let old_items: Vec<(String, Node)> = Vec::new();
        let mut new_items = vec![item("a", "v"), item("b", "v"), item("c", "v")];
        // "b" だけ異なるタグ（`span`）にして非同型を作る。
        new_items[1] = (
            "b".to_string(),
            el("span", vec![("data-key", "b")], vec![text("v")]),
        );
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(
            dom.calls.create_items_from_template, 0,
            "非同型混在は derive_item_template の時点で None になり \
             create_items_from_template 自体を呼ばないはず"
        );
        assert_eq!(dom.calls.create_item, 3);
    }

    /// `create_items_from_template` が `None`（本経路非対応/失敗）を返した
    /// 場合、区間全体が個別生成へフォールバックし、結果（並び・
    /// `resync_required`）が通常の個別挿入と一致することを固定する。
    #[test]
    fn apply_ops_with_items_falls_back_to_create_item_when_template_build_returns_none() {
        let old_items: Vec<(String, Node)> = Vec::new();
        let new_items = items_n(5, "v");
        let mut dom = CountingDom {
            force_template_path_unavailable: true,
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        let expected: Vec<String> = (0..5).map(|i| format!("k{i}")).collect();
        assert_eq!(dom.items, expected);
        assert_eq!(dom.calls.create_items_from_template, 1);
        assert_eq!(
            dom.calls.create_item, 5,
            "テンプレート構築失敗時は区間全体が個別生成へ倒れるはず"
        );
        assert_eq!(dom.calls.insert_before_batch, 1);
    }

    /// 別々の連続 Insert 区間（間に保持キーが挟まる）はそれぞれ独立して
    /// テンプレート一括構築の対象になることを固定する（区間検出が
    /// `apply_ops_list` と同じ「極大区間」規則で分割されることの確認）。
    #[test]
    fn apply_ops_with_items_batches_each_disjoint_insert_run_separately() {
        let old_items = vec![item("mid", "v")];
        let new_items = vec![
            item("a0", "v"),
            item("a1", "v"),
            item("mid", "v"),
            item("b0", "v"),
            item("b1", "v"),
        ];
        let mut dom = CountingDom {
            items: vec!["mid".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.items,
            vec![
                "a0".to_string(),
                "a1".to_string(),
                "mid".to_string(),
                "b0".to_string(),
                "b1".to_string(),
            ]
        );
        assert_eq!(
            dom.calls.create_items_from_template, 2,
            "保持キーで分断された 2 区間がそれぞれ一括構築されるはず"
        );
        assert_eq!(dom.calls.insert_before_batch, 2);
    }

    /// `RawHtml` 混入行は `derive_item_template`（core、`fandhe_frontend_core::
    /// keyed::template`）の同型判定で不成立（`None`）となるため、
    /// `apply_ops_with_items` は `create_items_from_template` 自体を呼ばず
    /// 区間全体を個別 `create_item` へフォールバックする。`CountingDom` は
    /// `Handle`/`NewNode` をキー文字列のみで表す簡易モックで `create_item`
    /// が `Node` の内容（`RawHtml` か否か）を見て失敗する挙動は持たない
    /// （実際に `RawHtml` 構築が失敗し `None` を返すのは `web-sys` 実装
    /// `WebSysKeyedDom::create_item` → `build_dom_node_with_namespace`、
    /// browser テスト側で確認する）ため、本 native テストは「非同型混入は
    /// テンプレート一括構築を経由せず個別生成へフォールバックする」経路
    /// 選択のみを固定する。
    #[test]
    fn apply_ops_with_items_run_with_raw_html_item_falls_back_and_skips_only_that_item() {
        let old_items: Vec<(String, Node)> = Vec::new();
        #[expect(
            clippy::disallowed_methods,
            reason = "ESCAPE-REVIEWED: RawHtml 混入時の同型判定不成立（フォールバック \
                      経路選択）を検証するテスト。固定の信頼済み文字列のみ"
        )]
        let raw_html_node = fandhe_frontend_core::raw_html("<b>x</b>");
        let new_items = vec![
            item("a", "v"),
            ("b".to_string(), raw_html_node),
            item("c", "v"),
        ];
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(
            dom.calls.create_items_from_template, 0,
            "RawHtml 混入は derive_item_template の時点で None になり \
             create_items_from_template 自体を呼ばないはず"
        );
        assert_eq!(dom.calls.create_item, 3);
    }

    /// 連続 Insert 区間のテンプレート一括構築が成功しても、`insert_before_batch`
    /// 自体が失敗すれば区間全体が未達成スロットとして扱われ
    /// `resync_required` が立つことを固定する（通常経路の挿入失敗と同型の契約を
    /// テンプレート経路にも適用）。
    #[test]
    fn apply_ops_with_items_signals_resync_required_when_batched_insert_fails() {
        let old_items: Vec<(String, Node)> = Vec::new();
        let new_items = items_n(3, "v");
        let mut dom = CountingDom {
            fail_insert_before_batch_for: ["k0".to_string(), "k1".to_string(), "k2".to_string()]
                .into_iter()
                .collect(),
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(outcome.resync_required);
        assert!(
            dom.items.is_empty(),
            "insert_before_batch 失敗時は DOM・内部キャッシュとも無変更のはず"
        );
        assert_eq!(dom.calls.create_items_from_template, 1);
    }

    /// ネストした `data-bind-list` を持つ行の一括挿入で、テンプレート経路
    /// 成功時も個別経路と同じく `invalidated_nested_fields` が全件分
    /// 収集されることを固定する（
    /// `ApplyOutcome::invalidated_nested_fields` doc 参照）。
    #[test]
    fn apply_ops_with_items_records_invalidated_nested_field_for_every_item_in_batched_insert() {
        let old_items: Vec<(String, Node)> = Vec::new();
        let nested_row = |key: &str| {
            (
                key.to_string(),
                el(
                    "li",
                    vec![("data-key", key)],
                    vec![el(
                        "ul",
                        vec![("data-bind-list", "children")],
                        vec![text("x")],
                    )],
                ),
            )
        };
        let new_items = vec![nested_row("a"), nested_row("b"), nested_row("c")];
        let mut dom = CountingDom::default();

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(dom.calls.create_items_from_template, 1);
        assert!(outcome.invalidated_nested_fields.contains("children"));
    }

    /// `Move` op の対象が既にライブ DOM 上で目標位置（`pos == adjusted`）に
    /// ある場合、`move_before`（参照ノード解決の `child_at` を含む）自体を
    /// 丸ごと省略する最適化（対象は `pos == adjusted` の厳密一致のみ。理由は
    /// `apply_ops_with_items` 内 `KeyedOp::Move` arm のコメント参照）。
    ///
    /// `old_items`/`new_items` は `diff_keyed_items` が
    /// `Move { index: 1, key: "c" }` 1 件のみを発行する構成
    /// （`old=[a,b,c]` → `new=[a,c,b]`）を使う。`dom`（ライブ側）は
    /// `old_items` とは独立した引数（`apply_ops_with_items` は両者の同期を
    /// 前提としない）だが、本テストでは意図的に**目標順を既に達成した**
    /// `[a, c, b]` で初期化する。`c` の現在位置 `pos=1` は `Move` の目標
    /// 位置 `adjusted=1` と厳密一致するため、`move_before`/`child_at` を
    /// 呼ばずに skip してもライブ DOM は目標順のまま変化しない（真に
    /// 「既に正位置」であるケースのみを skip 対象にする本来の意図を表す）。
    #[test]
    fn apply_ops_with_items_skips_move_before_when_already_in_position() {
        let old_items = vec![item("a", "v"), item("b", "v"), item("c", "v")];
        let new_items = vec![item("a", "v"), item("c", "v"), item("b", "v")];
        let mut dom = CountingDom {
            items: vec!["a".to_string(), "c".to_string(), "b".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(!outcome.resync_required);
        assert_eq!(
            dom.calls.move_before, 0,
            "既に正位置（pos == adjusted）の Move は move_before を呼ばずに \
             skip されるはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.calls.child_at, 1,
            "skip 前に実位置の照合（child_at）が 1 回だけ呼ばれるはず \
             （内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.items,
            vec!["a".to_string(), "c".to_string(), "b".to_string()],
            "skip 後もライブ DOM の並びは目標順のまま変化しないはず"
        );
    }

    /// 回帰固定: `pos + 1 == adjusted`（参照ノードが移動対象の直後の兄弟）
    /// というローカルな `insertBefore` no-op 条件だけで「既に正位置」とみなし
    /// `move_before` を skip すると、ライブ DOM が `old_items` の想定並びから
    /// 乖離している場合に**目標順へ到達していない Move を成功扱いしてしまう**
    /// （`apply_ops_with_items` 内 `KeyedOp::Move` arm の doc コメント「既に
    /// 正位置」判定の縮小理由も参照）。
    ///
    /// `old_items`/`new_items` は `diff_keyed_items` が
    /// `Move { index: 1, key: "c" }` 1 件のみを発行する構成
    /// （`old=[a,b,c]` → `new=[a,c,b]`）を使う。`dom`（ライブ側）は
    /// `old_items` の想定並びとは異なる `[c, a, b]` で初期化し、
    /// 「ライブ DOM が計画とずれている」不変条件違反を模擬する
    /// （`c` の現在位置 `pos=0` は目標位置 `adjusted=1` を 1 下回る
    /// `pos + 1 == adjusted` のケース）。
    ///
    /// 実装は `pos < adjusted` を検知した時点で不変条件違反として
    /// `resync_required` を立て、`move_before` を呼ばず DOM・キャッシュにも
    /// 触れない（本ケースで `move_before` を呼んでも `insertBefore` 自体は
    /// ローカルには no-op で、実 DOM の並びは `[c, a, b]` のまま目標順
    /// `[a, c, b]` には到達しないため、その未達成を `resync_required = true`
    /// で可視化する）。
    #[test]
    fn apply_ops_with_items_move_before_desync_below_adjusted_sets_resync_required() {
        let old_items = vec![item("a", "v"), item("b", "v"), item("c", "v")];
        let new_items = vec![item("a", "v"), item("c", "v"), item("b", "v")];
        let mut dom = CountingDom {
            items: vec!["c".to_string(), "a".to_string(), "b".to_string()],
            ..Default::default()
        };

        let outcome = apply_ops_with_items(&mut dom, &old_items, &new_items);

        assert!(
            outcome.resync_required,
            "ライブ DOM が計画上の並びから乖離している（pos < adjusted）\
             場合は resync_required が立つはず（内訳: {:?}）",
            dom.calls
        );
        // 不変条件違反（pos < adjusted）の検知時は DOM・キャッシュに一切
        // 触れず fail-closed に resync へ委ねる（違反状態で move_before を呼ぶと
        // `KeyedChildrenCache::move_to` の前提〔移動元は移動先以降〕が崩れ、同一
        // apply 内の後続 op がキャッシュと実 DOM の乖離を連鎖させる）。
        assert_eq!(
            dom.calls.move_before, 0,
            "不変条件違反の検知時は move_before を呼ばず DOM を無変更の \
             まま resync へ委ねるはず（内訳: {:?}）",
            dom.calls
        );
        assert_eq!(
            dom.items,
            vec!["c", "a", "b"],
            "不変条件違反の検知時はライブ DOM を変更しないはず"
        );
    }

    // `attr_value_unchanged`: 判定意味論の固定。
    // keyed_dom（wasm32 ゲート配下）から native テスト不能なため、
    // この host テストが名前の大小文字非区別・値のバイト厳密比較を
    // 契約として固定する（`is_attr_write_rejected` と同じ「述語共有」
    // パターンの踏襲）。

    #[test]
    fn attr_value_unchanged_true_when_name_case_insensitive_and_value_equal() {
        let old_attrs = vec![("Class".to_string(), "btn".to_string())];
        assert!(
            attr_value_unchanged(&old_attrs, "class", "btn"),
            "属性名の大小文字違いは無視して同値と判定するはず"
        );
    }

    #[test]
    fn attr_value_unchanged_false_when_value_case_differs() {
        let old_attrs = vec![("class".to_string(), "Btn".to_string())];
        assert!(
            !attr_value_unchanged(&old_attrs, "class", "btn"),
            "属性値は大小文字を区別するため不一致のはず（決定性維持）"
        );
    }

    #[test]
    fn attr_value_unchanged_false_when_name_absent() {
        let old_attrs = vec![("id".to_string(), "x".to_string())];
        assert!(
            !attr_value_unchanged(&old_attrs, "class", "btn"),
            "old_attrs に名前が存在しない場合は同値と判定しないはず"
        );
    }

    #[test]
    fn attr_value_unchanged_false_when_old_attrs_empty() {
        assert!(
            !attr_value_unchanged(&[], "class", "btn"),
            "空の old_attrs（cache-miss フォールバック経路相当）では \
             スキップが一切発動しないはず"
        );
    }

    // --- `diff_children`（per-child diff エンジン、イシュー #1381） ---

    /// [`diff_children`] 専用の最小ツリーモック。`Handle`/`ChildHandle` は
    /// いずれも合成 id（`String`）で、要素ノードはさらに `elements` に
    /// タグ・属性・子ノード id 列を保持する。テキストノードは `texts` に
    /// 現在値を保持する。`fail_set_text_for`/`fail_replace_children_for` で
    /// 書き込み失敗を注入できる（`CountingDom` と同じ命名規約）。
    /// element id -> (tag, 属性列, 子ノード id 列)（`MockChildDom` 専用、
    /// clippy 型複雑度抑制用エイリアス）。
    type MockElementEntry = (String, Vec<(String, String)>, Vec<String>);

    #[derive(Default)]
    struct MockChildDom {
        next_id: usize,
        elements: std::collections::HashMap<String, MockElementEntry>,
        /// text ノード id -> 現在の文字列値。
        texts: std::collections::HashMap<String, String>,
        fail_set_text_for: std::collections::HashSet<String>,
        fail_replace_children_for: std::collections::HashSet<String>,
        /// `setAttribute` の実行時失敗を模す注入（`(要素 id, 属性名)`）。
        /// `attrs_write_achieved`（§3.2「(B) 書き込み失敗」）の判定対象
        /// にするため、`sync_attrs` はこのエントリのみ新値を反映せず旧値
        /// （不在なら不在）のまま据え置く（イシュー #1381 §6.2 (B) 回帰）。
        fail_set_attribute_for: std::collections::HashSet<(String, String)>,
        /// `removeAttribute` の実行時失敗を模す注入（`(要素 id, 属性名)`）。
        /// `attrs_write_achieved` 判定 (ii)（`new_attrs` に無い名前の
        /// エントリが `synced` に残存していないか）の判定対象にするため、
        /// `sync_attrs` はこのエントリの削除を skip し、旧値を `synced`
        /// へ残存させる（イシュー #1381 §6.2 (B) 回帰、判定 (ii) 用）。
        fail_remove_attribute_for: std::collections::HashSet<(String, String)>,
        /// `sync_attrs` 内の同期コールバックを模す注入。呼ばれた時点で
        /// `(親 id, 子の位置, 置換後の子 id)` に従い親の子を差し替える。
        replace_child_on_sync: Option<(String, usize, String)>,
        calls: MockChildDomCalls,
    }

    #[derive(Default, Debug, Clone, Copy)]
    struct MockChildDomCalls {
        set_text_data: usize,
        sync_attrs: usize,
        replace_item_children: usize,
        /// 読み出し（`child_list`・`child_list_len`・`child_list_item`・
        /// `child_kind`・`as_element`・`text_data`・`tag_name`）の合計。
        reads: usize,
        /// `child_kind`（`nodeType` 読み出し相当）の回数。
        kind_reads: usize,
    }

    impl MockChildDom {
        /// テスト用: テキストノード `id` の現在値（読み出しカウンタに影響しない）。
        fn text_value(&self, id: &str) -> String {
            self.texts.get(id).cloned().unwrap_or_default()
        }

        fn fresh_id(&mut self) -> String {
            self.next_id += 1;
            format!("n{}", self.next_id)
        }

        /// `tag` の要素ノードを新規 id で登録し、その id を返す。
        fn push_element(&mut self, tag: &str, attrs: Vec<(&str, &str)>) -> String {
            let id = self.fresh_id();
            self.elements.insert(
                id.clone(),
                (
                    tag.to_string(),
                    attrs
                        .into_iter()
                        .map(|(n, v)| (n.to_string(), v.to_string()))
                        .collect(),
                    Vec::new(),
                ),
            );
            id
        }

        /// `value` のテキストノードを新規 id で登録し、その id を返す。
        fn push_text(&mut self, value: &str) -> String {
            let id = self.fresh_id();
            self.texts.insert(id.clone(), value.to_string());
            id
        }

        /// `parent`（要素 id）の子ノード列を `children` へ設定する。
        fn set_children(&mut self, parent: &str, children: Vec<String>) {
            self.elements.get_mut(parent).unwrap().2 = children;
        }
    }

    impl KeyedListDom for MockChildDom {
        type Handle = String;
        type NewNode = String;

        fn first_element_child(&mut self) -> Option<Self::Handle> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn next_element_sibling(&mut self, _child: &Self::Handle) -> Option<Self::Handle> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn item_key(&mut self, _child: &Self::Handle) -> Option<String> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn child_at(&mut self, _index: usize) -> Option<Self::Handle> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn create_item(&mut self, _key: &str) -> Option<Self::NewNode> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn insert_before_batch(
            &mut self,
            _start_index: usize,
            _items: Vec<(String, Self::NewNode)>,
            _reference: Option<&Self::Handle>,
        ) -> bool {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn move_before(
            &mut self,
            _index: usize,
            _key: &str,
            _child: &Self::Handle,
            _reference: Option<&Self::Handle>,
        ) -> bool {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn remove_child(&mut self, _key: &str, _child: &Self::Handle) -> bool {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn tag_name(&mut self, child: &Self::Handle) -> String {
            self.calls.reads += 1;
            self.elements
                .get(child)
                .map(|(tag, _, _)| tag.clone())
                .unwrap_or_default()
        }
        fn sync_attrs(
            &mut self,
            child: &Self::Handle,
            reserved_attr: &str,
            _old_attrs: &[(String, String)],
            new_attrs: &[(String, String)],
        ) -> Vec<(String, String)> {
            self.calls.sync_attrs += 1;
            if let Some((parent, idx, new_id)) = self.replace_child_on_sync.take() {
                if let Some(e) = self.elements.get_mut(&parent) {
                    e.2[idx] = new_id;
                }
            }
            let entry = self.elements.get_mut(child).unwrap();
            let reserved: Vec<(String, String)> = entry
                .1
                .iter()
                .filter(|(n, _)| n == reserved_attr)
                .cloned()
                .collect();
            let old_live: Vec<(String, String)> = entry.1.clone();
            // ポリシー拒否・実行時失敗の注入を反映した「実際に達成できた
            // 状態」のみを書き込む（`WebSysKeyedDom::sync_attrs` の契約と
            // 同じく、拒否・失敗したエントリは旧値〔不在なら不在〕のまま
            // 据え置く。イシュー #1381 §6.2 (B) 回帰テスト用）。
            let mut achieved: Vec<(String, String)> = Vec::with_capacity(new_attrs.len());
            for (name, value) in new_attrs {
                let rejected = is_attr_write_rejected(name, value);
                let write_failed = self
                    .fail_set_attribute_for
                    .contains(&(child.clone(), name.clone()));
                if rejected || write_failed {
                    if let Some((_, old_value)) = old_live.iter().find(|(n, _)| n == name) {
                        achieved.push((name.clone(), old_value.clone()));
                    }
                } else {
                    achieved.push((name.clone(), value.clone()));
                }
            }
            // 削除候補（`new_attrs`/予約属性のいずれにも無い旧ライブ属性）
            // のうち `fail_remove_attribute_for` に注入されたものは
            // `removeAttribute` 実行時失敗を模して `achieved` に残存させる
            // （`attrs_write_achieved` 判定 (ii) の「新しい view に無い
            // 名前の残存」ケースを構成するためのテスト専用フック、イシュー
            // #1381 §6.2 (B) 回帰）。
            for (name, value) in &old_live {
                if name == reserved_attr || new_attrs.iter().any(|(n, _)| n == name) {
                    continue;
                }
                if self
                    .fail_remove_attribute_for
                    .contains(&(child.clone(), name.clone()))
                {
                    achieved.push((name.clone(), value.clone()));
                }
            }
            let mut merged = achieved.clone();
            merged.extend(reserved);
            entry.1 = merged;
            achieved
        }
        fn replace_item_children(&mut self, child: &Self::Handle, new_children: &[Node]) -> bool {
            self.calls.replace_item_children += 1;
            if self.fail_replace_children_for.contains(child) {
                return false;
            }
            let mut ids = Vec::with_capacity(new_children.len());
            for c in new_children {
                let id = build_mock_node(self, c);
                ids.push(id);
            }
            self.set_children(child, ids);
            true
        }
        fn find_by_key(&mut self, _key: &str) -> Option<(usize, Self::Handle)> {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn replace_root(&mut self, _old: &Self::Handle, _key: &str, _new: Self::NewNode) -> bool {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
        fn clear_children(&mut self) -> bool {
            unreachable!("diff_children はこのメソッドを呼ばない")
        }
    }

    /// [`fandhe_frontend_core::Node`] から `MockChildDom` 上へ detached に
    /// 新規ノード（要素・テキスト）を構築する（`replace_item_children` の
    /// narrow fallback 経路専用ヘルパー、`RawHtml` は未対応=常に空要素扱い
    /// とする単純化）。
    fn build_mock_node(dom: &mut MockChildDom, node: &Node) -> String {
        match node {
            Node::Text(value) => dom.push_text(value),
            Node::Element {
                tag,
                attrs,
                children,
            } => {
                let id = dom.push_element(
                    tag,
                    attrs
                        .iter()
                        .map(|(n, v)| (n.as_str(), v.as_str()))
                        .collect(),
                );
                let child_ids: Vec<String> =
                    children.iter().map(|c| build_mock_node(dom, c)).collect();
                dom.set_children(&id, child_ids);
                id
            }
            Node::RawHtml(_) => {
                // per-child diff の narrow fallback 契約（本モジュール冒頭
                // doc「セキュリティ不変条件の引き継ぎ」参照）に合わせ、
                // `RawHtml` は構築失敗として扱いたいところだが、本モックの
                // `replace_item_children` は成否を一括で返す設計のため、
                // テストでは `RawHtml` を含む入力を使わない（未到達）。
                unreachable!("本テストスイートは RawHtml を含む入力を使わない")
            }
        }
    }

    impl ChildNodeDom for MockChildDom {
        type ChildHandle = String;

        /// live の意味論を保つため親 id だけを持ち、読み出しのたびに
        /// `elements` を引き直す（スナップショットにすると stale ハンドル系の
        /// テストが素通りになる）。
        type ChildList = String;

        fn child_list(&mut self, parent: &Self::Handle) -> Self::ChildList {
            self.calls.reads += 1;
            parent.clone()
        }

        fn child_list_len(&mut self, list: &Self::ChildList) -> usize {
            self.calls.reads += 1;
            self.elements
                .get(list)
                .map_or(0, |(_, _, children)| children.len())
        }

        fn child_list_item(
            &mut self,
            list: &Self::ChildList,
            index: usize,
        ) -> Option<Self::ChildHandle> {
            self.calls.reads += 1;
            self.elements
                .get(list)
                .and_then(|(_, _, children)| children.get(index).cloned())
        }

        fn child_kind(&mut self, node: &Self::ChildHandle) -> ChildNodeKind {
            self.calls.reads += 1;
            self.calls.kind_reads += 1;
            if self.elements.contains_key(node) {
                ChildNodeKind::Element
            } else if self.texts.contains_key(node) {
                ChildNodeKind::Text
            } else {
                ChildNodeKind::Other
            }
        }

        fn as_element(&mut self, node: &CheckedChild<Self::ChildHandle>) -> Option<Self::Handle> {
            self.calls.reads += 1;
            if self.elements.contains_key(node.handle()) {
                Some(node.handle().clone())
            } else {
                None
            }
        }

        fn set_text_data(&mut self, node: &CheckedChild<Self::ChildHandle>, value: &str) -> bool {
            self.calls.set_text_data += 1;
            if self.fail_set_text_for.contains(node.handle()) {
                return false;
            }
            self.texts.insert(node.handle().clone(), value.to_string());
            true
        }

        fn text_data(&mut self, node: &CheckedChild<Self::ChildHandle>) -> String {
            self.calls.reads += 1;
            self.texts.get(node.handle()).cloned().unwrap_or_default()
        }
    }

    #[test]
    fn item_index_uses_hint_falls_back_and_prefers_first_duplicate() {
        let items = vec![item("a", "1"), item("b", "2"), item("a", "dup")];
        let mut idx = ItemIndex::new(&items);
        assert_eq!(idx.get("b", Some(1)), Some(&items[1].1));
        assert_eq!(idx.get("b", Some(0)), Some(&items[1].1));
        assert_eq!(
            idx.get("a", Some(2)),
            Some(&items[2].1),
            "手がかりが当たれば位置を返す"
        );
        assert_eq!(idx.get("a", None), Some(&items[0].1), "索引は最初の出現");
        assert_eq!(idx.get("zz", Some(9)), None);
    }

    #[test]
    fn apply_ops_with_items_always_syncs_root_attrs() {
        let mk = |href: &str, label: &str| {
            (
                "a".to_string(),
                el(
                    "li",
                    vec![("data-key", "a"), ("title", href)],
                    vec![text(label.to_string())],
                ),
            )
        };
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };
        apply_ops_with_items(&mut dom, &[mk("t", "old")], &[mk("t", "new")]);
        assert_eq!(
            dom.calls.sync_attrs, 1,
            "同値でもライブ側の余分な属性を除去するため sync_attrs を呼ぶ"
        );

        let mk_href = |label: &str| {
            (
                "a".to_string(),
                el(
                    "li",
                    vec![("data-key", "a"), ("href", "/x")],
                    vec![text(label.to_string())],
                ),
            )
        };
        let mut dom = CountingDom {
            items: vec!["a".to_string()],
            ..Default::default()
        };
        apply_ops_with_items(&mut dom, &[mk_href("old")], &[mk_href("new")]);
        assert_eq!(dom.calls.sync_attrs, 1, "URL 属性は同値でも再検証する");
    }

    /// ハッピーパスの核心（イシュー #1381 受入基準 (a)）: テキストのみの
    /// 変更は `set_text_data` を 1 回呼ぶのみで、`replace_item_children`
    /// （子ノード列の丸ごと再構築）は一切呼ばれない。
    #[test]
    fn diff_children_updates_text_only_change_via_set_text_data() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let text_id = dom.push_text("old");
        dom.set_children(&root, vec![text_id.clone()]);

        let old_children = vec![text(String::from("old"))];
        let new_children = vec![text(String::from("new"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        match result {
            ChildDiffResult::Ok(achieved) => {
                assert_eq!(achieved, vec![text(String::from("new"))]);
            }
            ChildDiffResult::Failed => panic!("成功するはず"),
        }
        assert_eq!(dom.calls.set_text_data, 1);
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "テキストのみの変更で子ノード列の丸ごと再構築が発生してはならない"
        );
        assert!(dom_mutated, "set_text_data を試行したため true のはず");
        assert_eq!(dom.text_value(&text_id), "new");
    }

    /// 同値スキップ（イシュー #1381 §3.2 規則 2）: 旧新のテキスト値が同一
    /// なら境界呼び出しはゼロ、`dom_mutated` も立たない。
    #[test]
    fn diff_children_skips_write_when_text_value_is_unchanged() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let text_id = dom.push_text("same");
        dom.set_children(&root, vec![text_id]);

        let old_children = vec![text(String::from("same"))];
        let new_children = vec![text(String::from("same"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.set_text_data, 0, "同値なら書き込みゼロのはず");
        assert!(
            !dom_mutated,
            "書き込みを一切試行していないため false のはず"
        );
    }

    /// 同値 Text 位置の実ノードが Element に置換されていたら narrow fallback で
    /// 再構築する（危険属性を持つ Element を取りこぼさない）。
    #[test]
    fn diff_children_rebuilds_when_same_value_text_slot_is_live_element() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let evil = dom.push_element("img", vec![("onerror", "x")]);
        dom.set_children(&root, vec![evil]);

        let old_children = vec![text(String::from("same"))];
        let new_children = vec![text(String::from("same"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.replace_item_children, 1);
        assert!(dom_mutated);
    }

    /// 同期コールバックが書き込み中に末尾の同値 Text を Element へ置換しても、
    /// スナップショットを使い回さず narrow fallback で再構築する。
    #[test]
    fn diff_children_revalidates_after_write_when_callback_replaces_later_text() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let t0 = dom.push_text("a");
        let mid = dom.push_element("span", vec![]);
        let t2 = dom.push_text("b");
        let evil = dom.push_element("img", vec![("onerror", "x")]);
        dom.set_children(&root, vec![t0, mid, t2]);
        dom.replace_child_on_sync = Some((root.clone(), 2, evil));

        let old_children = vec![
            text(String::from("a")),
            el("span", vec![], vec![]),
            text(String::from("b")),
        ];
        let new_children = old_children.clone();
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.replace_item_children, 1);
    }

    /// 同値テキストでも `diff_children` は実テキストを検証し、
    /// 乖離を narrow fallback で修復する（自己修復を失わない）。
    #[test]
    fn diff_children_recovers_when_same_value_text_has_drifted_live_dom() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let text_id = dom.push_text("drifted");
        dom.set_children(&root, vec![text_id]);

        let old_children = vec![text(String::from("same"))];
        let new_children = vec![text(String::from("same"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.replace_item_children, 1);
        assert!(dom_mutated);
    }

    /// ベンチ形状（`tr > td, td` の 2 つ目のテキストだけ変更）の読み出し
    /// 回数を固定する。Element は同値でも経路検証と `sync_attrs` を通す
    /// （危険属性除去の維持）ため読み出しが残る。同値 Text も実テキストまで検証する。
    /// 内訳 21 回: tr スコープ = `child_list` 1 + td ごとに (len, item, kind,
    /// as_element, tag_name) 5 × 2、td スコープ = `child_list` 1 + (len, item,
    /// kind, text_data) 4 を 2 つ。種別（`nodeType` 相当）は td 2 + text 2 の
    /// 1 ハンドル 1 回、計 4 回。
    #[test]
    fn diff_children_reads_only_along_changed_path() {
        let mut dom = MockChildDom::default();
        let tr = dom.push_element("tr", vec![]);
        let td1 = dom.push_element("td", vec![]);
        let t1 = dom.push_text("1");
        dom.set_children(&td1, vec![t1]);
        let td2 = dom.push_element("td", vec![]);
        let t2 = dom.push_text("old");
        dom.set_children(&td2, vec![t2]);
        dom.set_children(&tr, vec![td1, td2]);

        let td = |s: &str| el("td", vec![], vec![text(s.to_string())]);
        let old_children = vec![td("1"), td("old")];
        let new_children = vec![td("1"), td("new")];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &tr,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.sync_attrs, 2,
            "属性が同値でも各 Element で sync_attrs を呼ぶ"
        );
        assert_eq!(dom.calls.set_text_data, 1);
        assert_eq!(dom.calls.kind_reads, 4, "種別はハンドルごとに 1 回");
        assert_eq!(dom.calls.reads, 21);
    }

    /// 変更のない子孫が URL 属性を持つ部分木はスキップせず、`sync_attrs`
    /// で安全値を書き戻す。
    #[test]
    fn diff_children_does_not_skip_unchanged_subtree_with_security_attr() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let a = dom.push_element("a", vec![("href", "/ok")]);
        let t = dom.push_text("x");
        dom.set_children(&a, vec![t]);
        dom.set_children(&root, vec![a]);

        let anchor = || el("a", vec![("href", "/ok")], vec![text("x".to_string())]);
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &[anchor()],
            &[anchor()],
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.sync_attrs, 1);
    }

    /// `data-bind-text` を持つ要素の子はスキップしない（別経路が更新する）。
    #[test]
    fn diff_children_does_not_skip_children_of_binding_scope() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let span = dom.push_element("span", vec![("data-bind-text", "f")]);
        let t = dom.push_text("x");
        dom.set_children(&span, vec![t]);
        dom.set_children(&root, vec![span]);

        let node = || {
            el(
                "span",
                vec![("data-bind-text", "f")],
                vec![text("x".to_string())],
            )
        };
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &[node()],
            &[node()],
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(dom.calls.sync_attrs, 1);
        assert!(dom.calls.reads > 0);
    }

    /// (B) 書き込み失敗（イシュー #1381 §3.2/§6.2）: `set_text_data` が
    /// `false` を返す場合、`ChildDiffResult::Failed` を返す（呼び出し元は
    /// アイテム全体を旧内容のまま据え置く）。書き込みを試行した事実は
    /// `dom_mutated` に反映される。
    #[test]
    fn diff_children_returns_failed_when_set_text_data_fails() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let text_id = dom.push_text("old");
        dom.set_children(&root, vec![text_id.clone()]);
        dom.fail_set_text_for.insert(text_id);

        let old_children = vec![text(String::from("old"))];
        let new_children = vec![text(String::from("new"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Failed));
        assert!(
            dom_mutated,
            "set_text_data の呼び出し自体は試行しているため true のはず \
             （dom_mutated は成功不問の試行フラグ、advisor 指摘の回帰固定）"
        );
    }

    /// 構造不一致（子数が変わる）ケースは narrow fallback
    /// （`replace_item_children`）へ倒れ、`set_text_data` は呼ばれない。
    #[test]
    fn diff_children_falls_back_to_replace_item_children_on_structural_mismatch() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("ul", vec![]);
        let t1 = dom.push_text("a");
        dom.set_children(&root, vec![t1]);

        let old_children = vec![text(String::from("a"))];
        let new_children = vec![text(String::from("a")), text(String::from("b"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.replace_item_children, 1,
            "子数不一致は narrow fallback（子ノード列丸ごと再構築）へ倒れるはず"
        );
        assert_eq!(dom.calls.set_text_data, 0);
        assert!(dom_mutated);
    }

    /// 回帰固定:
    /// narrow fallback は破棄される旧子ノード列に含まれる別 field の
    /// keyed list マーカーも `nested_fields` へ記録すること。新側の子
    /// ノード列にはこのマーカーが存在しないため、旧側スキャンなしでは
    /// この field の `Runtime::keyed_list_cache` エントリが破棄済み DOM
    /// を指したまま残置される。
    #[test]
    fn diff_children_narrow_fallback_invalidates_nested_field_present_only_in_old_children() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("ul", vec![]);
        let t1 = dom.push_text("a");
        dom.set_children(&root, vec![t1]);

        let old_children = vec![el(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "old_field")],
            vec![],
        )];
        // 子数不一致で `same_shape` を崩し、narrow fallback を強制する。
        let new_children = vec![text(String::from("a")), text(String::from("b"))];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert!(
            nested.contains("old_field"),
            "破棄される旧子ノード列にのみ存在した別 field も invalidate \
             されるはず: {:?}",
            nested
        );
    }

    /// ネスト Element の再帰: 子孫要素の属性同期（`sync_attrs`）とその
    /// さらに内側のテキスト変更が同じ規則で適用される
    /// （イシュー #1381 §3.2 規則 3「同じ深さで再適用」）。
    #[test]
    fn diff_children_recurses_into_nested_element_for_attrs_and_text() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let span = dom.push_element("span", vec![("class", "old")]);
        let inner_text = dom.push_text("old-text");
        dom.set_children(&span, vec![inner_text.clone()]);
        dom.set_children(&root, vec![span.clone()]);

        let old_children = vec![el(
            "span",
            vec![("class", "old")],
            vec![text(String::from("old-text"))],
        )];
        let new_children = vec![el(
            "span",
            vec![("class", "new")],
            vec![text(String::from("new-text"))],
        )];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.sync_attrs, 1,
            "span 自身の属性同期が 1 回呼ばれるはず"
        );
        assert_eq!(
            dom.calls.set_text_data, 1,
            "内側のテキスト変更も適用されるはず"
        );
        assert_eq!(dom.calls.replace_item_children, 0);
        assert_eq!(dom.text_value(&inner_text), "new-text");
    }

    /// 回帰固定: `data-bind-list` の値が
    /// 旧新で一致するネスト binding ルート（ネスト keyed list のルート）を
    /// 経由して、その子孫を **narrow fallback を一切経由せず** per-child
    /// 規則のみで直接書き換えた場合でも、この field 自身が `nested_fields`
    /// へ記録されること。narrow fallback を経由しないため
    /// `collect_nested_bind_list_fields_into` は一切呼ばれず、`diff_children`
    /// 自身がこの field を記録しない限り
    /// `Runtime::keyed_list_cache` のこの field 分のキャッシュがライブ DOM
    /// への直接書き込みを知らないまま残置される。
    #[test]
    fn diff_children_records_nested_field_when_per_child_rule_alone_mutates_bind_root_descendant() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let nested_root = dom.push_element(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
        );
        let inner_text = dom.push_text("old");
        dom.set_children(&nested_root, vec![inner_text.clone()]);
        dom.set_children(&root, vec![nested_root]);

        let old_children = vec![el(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
            vec![text(String::from("old"))],
        )];
        let new_children = vec![el(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
            vec![text(String::from("new"))],
        )];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "narrow fallback を一切経由しない per-child 経路のみで完結する \
             シナリオであることの前提確認"
        );
        assert_eq!(dom.calls.set_text_data, 1);
        assert!(
            nested.contains("same_field"),
            "narrow fallback を経由しなくても、bind root 自身の field は \
             invalidate されるはず: {:?}",
            nested
        );
    }

    /// 回帰固定: `data-bind-list` の値が旧新で一致するネスト
    /// binding ルートを per-child 規則で経由しても、その**内容が完全に
    /// 同一**（`old_kids == new_kids`）なら、この field 自身は
    /// `nested_fields` へ追加されない。上記
    /// `diff_children_records_nested_field_when_per_child_rule_alone_
    /// mutates_bind_root_descendant`（内容が実際に変わるケース）と対を
    /// なす: 設計書 §6.3.2 規則 2「`set_text_data`／`sync_attrs`
    /// （narrow fallback に至らなかった単位）は既存 DOM ノードを再生成
    /// しないため `invalidated_nested_fields` へ何も追加しない」の一般則
    /// は、is_bind_root スコープ自身の属性同期だけでなく、その子孫（＝
    /// ネスト field 自身の内容）が変化しない場合にも適用される。この
    /// field を不要に invalidate すると、次回その field を独立更新する
    /// 際に `Runtime::keyed_list_cache` の cache-miss 全再構築へ退行し、
    /// PR #1381 が最小差分化しようとした対象そのものが失われる。
    #[test]
    fn diff_children_does_not_invalidate_nested_field_when_content_is_unchanged() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let nested_root = dom.push_element(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
        );
        let inner_text = dom.push_text("same");
        dom.set_children(&nested_root, vec![inner_text.clone()]);
        dom.set_children(&root, vec![nested_root]);

        let old_children = vec![el(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
            vec![text(String::from("same"))],
        )];
        let new_children = old_children.clone();
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "narrow fallback を一切経由しない per-child 経路のみで完結する \
             シナリオであることの前提確認"
        );
        assert_eq!(
            dom.calls.set_text_data, 0,
            "内容が同値のため set_text_data は呼ばれないはず"
        );
        assert!(
            nested.is_empty(),
            "ネスト field の内容が完全に同一なら invalidate されないはず \
             （キャッシュはライブ DOM と乖離していない）: {:?}",
            nested
        );
    }

    /// advisor 指摘（PR #1401、イシュー #1381）の回帰固定: 上記
    /// `diff_children_does_not_invalidate_nested_field_when_content_is_
    /// unchanged` と異なり、`old_kids == new_kids`（`Node` 表現上は
    /// 同一）でも、ネスト binding ルート配下のライブ DOM が外部要因で
    /// 乖離している場合は narrow fallback（`replace_item_children`）で
    /// 修復され、その field 自身が `nested_fields` へ記録されなければ
    /// ならない。`old_kids != new_kids` という値比較だけをゲート条件に
    /// すると、この「値は同じだがライブ DOM だけ乖離している」ケースを
    /// 見逃し、`Runtime::keyed_list_cache["same_field"]` が破棄済みの
    /// DOM を指したまま残置される（`diff_children_core` doc「存在理由」
    /// 参照）。
    #[test]
    fn diff_children_invalidates_nested_field_when_bind_root_descendant_narrow_fallback_recovers_drift(
    ) {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let nested_root = dom.push_element(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
        );
        // ライブ DOM 側は「same」ではなく「drifted」（キャッシュされた
        // old_text とは無関係な外部改変を想定、`diff_children_recovers_
        // when_same_value_text_has_drifted_live_dom` と同じ手法）。
        let inner_text = dom.push_text("drifted");
        dom.set_children(&nested_root, vec![inner_text]);
        dom.set_children(&root, vec![nested_root]);

        let old_children = vec![el(
            "ul",
            vec![(fandhe_frontend_core::keyed::BIND_LIST_ATTR, "same_field")],
            vec![text(String::from("same"))],
        )];
        // `old_kids == new_kids`（`Node` 表現上は完全同一）だが、ライブ
        // DOM は上記のとおり乖離している。
        let new_children = old_children.clone();
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(matches!(result, ChildDiffResult::Ok(_)));
        assert_eq!(
            dom.calls.replace_item_children, 1,
            "ネスト binding ルート配下のライブ DOM 乖離は narrow fallback \
             （子ノード列丸ごと再構築）で修復されるはず"
        );
        assert!(
            nested.contains("same_field"),
            "narrow fallback で子ノード列が再構築された以上、この field \
             自身も invalidate されるはず（`old_kids == new_kids` という \
             値比較だけでは検知できないケース）: {:?}",
            nested
        );
    }

    /// 設計書 §6.2 段1「(B) 書き込み失敗」の回帰: 子孫 Element の
    /// `sync_attrs` の戻り値が期待 achieved 集合（ポリシー拒否を除く）と
    /// 一致しない場合（`setAttribute` の実行時失敗）、この Element 自身
    /// への narrow fallback（`replace_item_children`）は一切試みず、
    /// アイテム全体を [`ChildDiffResult::Failed`] として即座に打ち切る
    /// （P0-1: Element 自身の属性書き込み失敗は、その子ノード列交換では
    /// 修復できないため）。子ノード列への再帰（内側のテキスト変更）も
    /// この時点で一切開始されないことをあわせて確認する。
    #[test]
    fn diff_children_returns_failed_when_child_attr_write_fails_at_runtime() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let span = dom.push_element("span", vec![("class", "old")]);
        let inner_text = dom.push_text("old-text");
        dom.set_children(&span, vec![inner_text.clone()]);
        dom.set_children(&root, vec![span.clone()]);
        dom.fail_set_attribute_for
            .insert((span.clone(), "class".to_string()));

        let old_children = vec![el(
            "span",
            vec![("class", "old")],
            vec![text(String::from("old-text"))],
        )];
        let new_children = vec![el(
            "span",
            vec![("class", "new")],
            vec![text(String::from("new-text"))],
        )];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(
            matches!(result, ChildDiffResult::Failed),
            "class の setAttribute 失敗は (B) 判定によりアイテム全体を \
             段2 へ進めるはず"
        );
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "(B) 書き込み失敗は Element 自身への narrow fallback を \
             試みないはず（P0-1）"
        );
        assert_eq!(
            dom.calls.set_text_data, 0,
            "属性同期が (B) と判定された時点で子ノード列への再帰は \
             開始されないはず"
        );
        assert!(
            dom_mutated,
            "sync_attrs 呼び出し自体は試行しているため true のはず"
        );
        assert_eq!(
            dom.text_value(&inner_text),
            "old-text",
            "子ノード列への再帰が行われないため内側のテキストは旧値の \
             まま残るはず"
        );
    }

    /// 設計書 §6.2 段1「(B) 書き込み失敗」判定 (ii) の回帰:
    /// `removeAttribute` の実行時失敗により、新しい view には存在しない
    /// 属性名のエントリが `sync_attrs` の戻り値に残存するケース
    /// （`attrs_write_achieved` の「`synced` に `expected_new_attrs` の
    /// どの名前とも一致しないエントリが 1 件も含まれないこと」判定）。
    /// `setAttribute` 失敗（判定 (i)）とは異なる経路で (B) と判定され、
    /// 同じく narrow fallback を試みず段2へ直行することを確認する。
    #[test]
    fn diff_children_returns_failed_when_child_attr_removal_fails_at_runtime() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let span = dom.push_element("span", vec![("class", "old"), ("data-extra", "x")]);
        let inner_text = dom.push_text("old-text");
        dom.set_children(&span, vec![inner_text.clone()]);
        dom.set_children(&root, vec![span.clone()]);
        dom.fail_remove_attribute_for
            .insert((span.clone(), "data-extra".to_string()));

        let old_children = vec![el(
            "span",
            vec![("class", "old"), ("data-extra", "x")],
            vec![text(String::from("old-text"))],
        )];
        let new_children = vec![el(
            "span",
            vec![("class", "old")],
            vec![text(String::from("new-text"))],
        )];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(
            matches!(result, ChildDiffResult::Failed),
            "data-extra の removeAttribute 失敗は判定 (ii) によりアイテム \
             全体を段2 へ進めるはず"
        );
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "(B) 書き込み失敗は Element 自身への narrow fallback を \
             試みないはず（P0-1）"
        );
        assert_eq!(
            dom.calls.set_text_data, 0,
            "属性同期が (B) と判定された時点で子ノード列への再帰は \
             開始されないはず"
        );
        assert_eq!(
            dom.text_value(&inner_text),
            "old-text",
            "子ノード列への再帰が行われないため内側のテキストは旧値の \
             まま残るはず"
        );
    }

    /// 設計書 §3.2「(B) 書き込み失敗」がポリシー拒否（危険 URL スキーム等）
    /// を対象にしないことの回帰: `href` を `javascript:` スキームへ更新
    /// しようとする変更は `is_attr_write_rejected` により意図的に skip
    /// されるだけであり、実行時失敗ではないため段2へは進まない。属性の
    /// skip は成功として扱われ、子ノード列への再帰（内側のテキスト変更）
    /// も通常どおり継続する。
    #[test]
    fn diff_children_does_not_escalate_when_child_attr_update_is_policy_rejected() {
        let mut dom = MockChildDom::default();
        let root = dom.push_element("li", vec![]);
        let anchor = dom.push_element("a", vec![("href", "/safe")]);
        let inner_text = dom.push_text("old-text");
        dom.set_children(&anchor, vec![inner_text.clone()]);
        dom.set_children(&root, vec![anchor.clone()]);

        let old_children = vec![el(
            "a",
            vec![("href", "/safe")],
            vec![text(String::from("old-text"))],
        )];
        let new_children = vec![el(
            "a",
            vec![("href", "javascript:alert(1)")],
            vec![text(String::from("new-text"))],
        )];
        let mut dom_mutated = false;
        let mut nested = NestedFieldSet::default();

        let result = diff_children(
            &mut dom,
            &root,
            &old_children,
            &new_children,
            &mut dom_mutated,
            &mut nested,
        );

        assert!(
            matches!(result, ChildDiffResult::Ok(_)),
            "ポリシー拒否のみでは (B) に該当せず段2 へ進まないはず"
        );
        assert_eq!(
            dom.calls.replace_item_children, 0,
            "narrow fallback へ倒れていないはず"
        );
        assert_eq!(
            dom.calls.set_text_data, 1,
            "属性が成功扱いのため子ノード列への再帰は継続し、内側の \
             テキスト変更も適用されるはず"
        );
        assert_eq!(dom.text_value(&inner_text), "new-text");
        let ChildDiffResult::Ok(achieved) = result else {
            unreachable!()
        };
        let Node::Element { attrs, .. } = &achieved[0] else {
            panic!("要素ノードのはず");
        };
        assert!(
            attrs.contains(&("href".to_string(), "/safe".to_string())),
            "危険な href は書き込まれず旧安全値が達成 Node に反映される \
             はず: {attrs:?}"
        );
    }

    fn li_item(key: &str, extra: Vec<(&str, &str)>, kids: Vec<Node>) -> (String, Node) {
        let mut attrs = vec![("data-key", key)];
        attrs.extend(extra);
        (key.to_string(), el("li", attrs, kids))
    }

    fn seed_dom(old_items: &[(String, Node)]) -> CountingDom {
        let mut dom = CountingDom {
            items: old_items.iter().map(|(k, _)| k.clone()).collect(),
            ..Default::default()
        };
        for (k, n) in old_items {
            if let Node::Element { attrs, .. } = n {
                let live = attrs
                    .iter()
                    .filter(|(name, _)| name != "data-key")
                    .cloned()
                    .collect();
                dom.attrs.insert(k.clone(), live);
            }
        }
        dom
    }

    /// 旧実装との差分テスト: 実 op 適用を通した結果が参照実装と一致する。
    #[test]
    fn compose_matches_legacy_across_op_mixes() {
        let nested = || {
            el(
                "span",
                vec![("onclick", "x()"), ("href", "javascript:1"), ("title", "t")],
                vec![el("a", vec![("href", "data:text/html,x")], vec![text("l")])],
            )
        };
        let old_items = vec![
            li_item("a", vec![("class", "x")], vec![text("1")]),
            li_item("b", vec![("class", "x")], vec![text("2")]),
            li_item("c", vec![], vec![text("3")]),
            li_item("d", vec![], vec![text("4")]),
        ];
        let scenarios: Vec<Vec<(String, Node)>> = vec![
            old_items.clone(),
            vec![
                li_item("a", vec![("class", "x")], vec![text("1")]),
                li_item("b", vec![("class", "y")], vec![text("2")]),
                li_item("c", vec![("href", "javascript:alert(1)")], vec![nested()]),
                li_item("d", vec![], vec![text("4")]),
            ],
            vec![
                li_item("d", vec![], vec![text("4")]),
                li_item("e", vec![("onclick", "x()")], vec![nested()]),
                li_item("a", vec![("class", "x")], vec![text("1")]),
            ],
            vec![],
            vec![li_item(
                "z",
                vec![("srcset", "javascript:1 1x")],
                vec![nested()],
            )],
        ];
        for new_items in scenarios {
            for from in [old_items.clone(), vec![]] {
                let mut dom = seed_dom(&from);
                let outcome = apply_ops_with_items(&mut dom, &from, &new_items);
                if outcome.resync_required {
                    continue;
                }
                assert_eq!(
                    compose_achieved_children(&from, &new_items, &outcome),
                    legacy_compose_achieved_children(&from, &new_items, &outcome),
                );
                assert_eq!(
                    outcome.final_keys,
                    new_items.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()
                );
            }
        }
    }

    /// stale・failed insert・in-place 実測値を含む合成 outcome でも参照実装と一致する。
    #[test]
    fn compose_matches_legacy_with_stale_failed_and_achieved() {
        let old_items = vec![
            li_item("a", vec![("class", "old")], vec![text("old-a")]),
            li_item("b", vec![], vec![text("old-b")]),
        ];
        let new_items = vec![
            li_item("a", vec![("class", "new")], vec![text("new-a")]),
            li_item("b", vec![("onclick", "x()")], vec![text("new-b")]),
            li_item("c", vec![("href", "javascript:1")], vec![text("new-c")]),
            li_item("d", vec![("title", "ok")], vec![text("new-d")]),
        ];
        let mut outcome = ApplyOutcome {
            final_keys: vec!["a".into(), "b".into(), "d".into()],
            ..Default::default()
        };
        outcome.stale_update_keys.insert("a".to_string());
        outcome.failed_inserts.insert("c".to_string());
        outcome.achieved_nodes.insert(
            "b".to_string(),
            el("li", vec![("data-key", "b")], vec![text("achieved-b")]),
        );
        assert_eq!(
            compose_achieved_children(&old_items, &new_items, &outcome),
            legacy_compose_achieved_children(&old_items, &new_items, &outcome),
        );
    }

    /// `sanitize_node_in_place` は `sanitize_node_for_achieved` と同値。
    #[test]
    fn sanitize_in_place_equals_clone_version() {
        let nodes = vec![
            text("t"),
            Node::RawHtml("<b>".to_string()),
            el(
                "div",
                vec![
                    ("onclick", "x()"),
                    ("href", "javascript:1"),
                    ("id", "i"),
                    ("srcset", "javascript:1 1x"),
                ],
                vec![
                    text("a"),
                    el(
                        "svg",
                        vec![("onload", "x()")],
                        vec![el("a", vec![("href", "/ok")], vec![])],
                    ),
                ],
            ),
        ];
        for n in nodes {
            let mut m = n.clone();
            sanitize_node_in_place(&mut m);
            assert_eq!(m, sanitize_node_for_achieved(&n));
        }
    }

    /// 契約外の重複キーでも panic せず、失敗していない新アイテム数と同じ長さを返す。
    #[test]
    fn compose_with_duplicate_keys_keeps_length_without_panic() {
        let old_items = vec![li_item("a", vec![], vec![text("o")])];
        let new_items = vec![
            li_item("a", vec![], vec![text("1")]),
            li_item("a", vec![("onclick", "x()")], vec![text("2")]),
        ];
        let mut outcome = ApplyOutcome::default();
        outcome.stale_update_keys.insert("a".to_string());
        let out = compose_achieved_children(&old_items, &new_items, &outcome);
        assert_eq!(out.len(), 2);
        // 2 件目は取り出し済みのため新ノードの正規化（拒否属性は除去）へ退避する。
        assert_eq!(out[1], el("li", vec![("data-key", "a")], vec![text("2")]));
    }
}
