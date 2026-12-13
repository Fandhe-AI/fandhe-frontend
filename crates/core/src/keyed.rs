//! keyed list プリミティブ（構造変化の唯一の経路）。
//!
//! `docs/design/dom-binding-update-design.md` 第 5 節が定める、リストの挿入・削除・並べ替えを表現できる
//! 唯一の経路。汎用 diff・仮想 DOM は実装しない。
//!
//! SSR/SSG 出力ではリスト親要素に [`BIND_LIST_ATTR`]（`data-bind-list="<field>"`）、各子要素に
//! [`KEY_ATTR`]（`data-key="<key>"`）が現れる。`wasm-full` の CSR 側はこの 2 属性を走査してキー照合を行い、
//! 全置換ではなく最小の DOM 操作を適用する。本モジュールが生成するのはこの属性形式の `Node` 木と、
//! op 生成（[`KeyedOp`] / [`diff_keys`] / [`diff_keyed_items`]、`docs/design/keyed-update-op-design.md`
//! §4.1）で、DOM 適用は責務外。
//!
//! # 不変条件
//!
//! [`keyed_list`] は既存の [`crate::Node`] 木を組み立てるだけで、新しい `Node` バリアント・レンダリング経路・
//! エスケープ処理を追加しない。`data-key`/`data-bind-list` の属性値は [`crate::render`] の既定エスケープを
//! 必ず経由する。diff 関数はキー列・`Node` 木の比較のみで HTML を組み立てない。サブモジュール [`template`] は
//! Insert 対象アイテム群の構造同型判定と束縛点パス導出を担う（詳細は [`template`] の doc）。
use crate::{classify_tag, HtmlWriter, Node, TagClass};

pub mod template;

/// リスト束縛のマーカー属性名。
///
/// keyed list の親要素に付与され、値はリスト化対象のフィールド名
/// （`&'static str`）。`wasm-full` はこの属性を走査してリスト
/// 親要素を特定する契約値であり、値は本モジュールの `render()` 出力上で
/// 固定される（設計書 §3.1 で凍結）。
pub const BIND_LIST_ATTR: &str = "data-bind-list";

/// キー属性名。
///
/// keyed list の各子要素に付与され、値はアプリ側が指定した一意キー。
/// `wasm-full` はこの属性値でキー照合を行い、挿入・削除・
/// 並べ替えを最小の DOM 操作へ変換する契約値（設計書 §3.1 で凍結）。
pub const KEY_ATTR: &str = "data-key";

/// keyed list 1 件あたりに許容する最大項目数（HashDoS 対策の追加防御）。
///
/// wasm32-unknown-unknown は固定初期状態の軽量 `FxHasher` を使う（`crate::fx_hash` モジュール doc）。
/// 攻撃可能な計算量を拘束するため、[`keyed_list`] 構築時点で上限超過を fail-closed に拒否する。
///
/// # 全ターゲット一律で強制する理由
///
/// - wasm32 限定のガードは、wasm32 上で `cargo test` を流す CI が無く、`cfg` 分岐が未検証になる。
/// - ネイティブ（SSR/SSG）だけ上限が無いと、サーバーで通る `items` が CSR でのみ拒否される
///   ハイドレーション不一致を生み、ハッシャ選択が出力バイトへ影響しないという `fx_hash` の不変条件と矛盾する。
///
/// # 上限の役割
///
/// バイト比較コストの線形拘束（`O(総キーバイト数)`）は `crate::fx_hash::FxStrMap`/`FxStrSet` の一次ハッシュ
/// 間接化が担い（衝突は [`KeyedListError::KeyHashCollision`] で fail-closed）、本定数はその上でも残る
/// 操作回数（`get`/`insert` 呼び出し・`Vec` 走査・アロケーション）を有界にする。
pub const MAX_KEYED_LIST_ITEMS: usize = 4_096;

/// keyed list 1 件あたりに許容するキー文字列の合計バイト数
/// （[`MAX_KEYED_LIST_ITEMS`] と対の追加防御）。
///
/// ハッシュ計算コストは走査したバイト数に比例するため、項目数の上限
/// だけでは「少数の巨大なキー文字列」による計算量膨張を防げない。総
/// バイト数を独立に拘束することで、この経路も塞ぐ。
pub const MAX_KEYED_LIST_KEY_BYTES: usize = 262_144;

/// [`MAX_KEYED_LIST_ITEMS`]/[`MAX_KEYED_LIST_KEY_BYTES`] を強制する共通ゲート。
///
/// [`diff_keys`]/[`diff_keyed_items`] は `keyed_list` を経由しない生の `&[String]`/`&[(String, Node)]` を
/// 受け取る公開 API で、攻撃者が選んだキー列を直接投入できる。wasm32-unknown-unknown の軽量 `FxHasher` は
/// 固定初期状態なので、ここで拒否しないと `keyed_list` の上限が無意味になる。このため両関数も、内部で
/// `HashMap`/`HashSet` を構築する前に必ず通す。
fn enforce_key_limits(count: usize, total_key_bytes: usize) -> Result<(), KeyedListError> {
    if count > MAX_KEYED_LIST_ITEMS {
        return Err(KeyedListError::TooManyItems { count });
    }
    if total_key_bytes > MAX_KEYED_LIST_KEY_BYTES {
        return Err(KeyedListError::KeyBytesExceeded {
            total_bytes: total_key_bytes,
        });
    }
    Ok(())
}

/// [`keyed_list`] 構築時、および [`diff_keys`]/[`diff_keyed_items`] 実行時の
/// fail-closed エラー。
///
/// いずれの異常系も `panic!`/`unwrap()` ではなく `Err` として安全側に倒す
/// （ライブラリコードでの panic 回避規約、OWASP A05 安全でない設計への対抗）。
/// 「衝突・欠落したキーを持つ不正な HTML を出力しない」という fail-closed の
/// 目的を、`render()` 呼び出し時点ではなく**構築時点**で満たす（不正な状態を
/// そもそも表現不能にする設計。`docs/design/dom-binding-update-design.md`
/// §5.2 改訂内容を参照）。
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyedListError {
    /// 項目数が [`MAX_KEYED_LIST_ITEMS`] を超えている（HashDoS 対策の追加防御）。
    /// [`keyed_list`]・[`diff_keys`]・[`diff_keyed_items`] のいずれからも返り得る
    /// （後二者も同じゲート `enforce_key_limits` を適用する）。
    TooManyItems {
        /// 実際の項目数。
        count: usize,
    },
    /// 全項目のキー文字列の合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`]
    /// を超えている（同上。同じく 3 関数いずれからも返り得る）。
    KeyBytesExceeded {
        /// 実際の合計バイト数。
        total_bytes: usize,
    },
    /// キーが空文字列（キー欠落）。`index` は `items` 内の位置。
    /// [`keyed_list`] 専用（[`diff_keys`]/[`diff_keyed_items`] は生の
    /// キー列を比較するのみで空キーを拒否しない）。
    EmptyKey {
        /// `items` 内のインデックス。
        index: usize,
    },
    /// 同一リスト内でキーが重複している（直下の子スコープのみが対象）。
    /// [`keyed_list`] 専用。
    DuplicateKey {
        /// 最初に当該キーが出現したインデックス。
        first_index: usize,
        /// 重複が検出されたインデックス。
        duplicate_index: usize,
    },
    /// 子ノードが `Node::Element` でなく、`data-key` 属性を付与できない。
    /// [`keyed_list`] 専用。
    NonElementItem {
        /// `items` 内のインデックス。
        index: usize,
    },
    /// 呼び出し側が渡した属性列に予約マーカー属性
    /// （[`BIND_LIST_ATTR`] / [`KEY_ATTR`]）が既に含まれている。
    /// [`keyed_list`] 専用。
    ReservedAttr {
        /// 衝突した予約属性名。
        attr: &'static str,
    },
    /// 内部のキー用ハッシュテーブル（`crate::fx_hash::FxStrMap`/`FxStrSet`）が、64bit 一次ハッシュ値の
    /// 衝突する異なる文字列キーを検出した（HashDoS 対策の追加防御）。[`keyed_list`]・[`diff_keys`]・
    /// [`diff_keyed_items`] のいずれからも返り得る。
    ///
    /// 偶発的な衝突確率・設計根拠は `crate::fx_hash::FxStrMap` の型 doc を参照。wasm32-unknown-unknown では
    /// 攻撃者が意図的に衝突を構成できるため、本 variant は衝突を防ぐ保証ではなく、CPU を無期限に消費させず
    /// その場で決定的に拒否する保証を表す（`crate::fx_hash` モジュール doc「追加防御」節）。
    /// ネイティブ等（`RandomState`、秘匿シード）では事前計算できず、実質的に偶発確率のみに支配される。
    KeyHashCollision,
}

impl std::fmt::Display for KeyedListError {
    /// エラーメッセージは英語・固定文言 + インデックスのみとし、キー値・
    /// 項目内容（アプリ状態）は含めない（ログ・エラーメッセージへの機微
    /// 情報非露出、OWASP A09 対策。設計書 §9 不変条件 7 を継承）。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyedListError::TooManyItems { count } => write!(
                f,
                "keyed_list: item count {count} exceeds the maximum of {MAX_KEYED_LIST_ITEMS}"
            ),
            KeyedListError::KeyBytesExceeded { total_bytes } => write!(
                f,
                "keyed_list: total key bytes {total_bytes} exceeds the maximum of \
                 {MAX_KEYED_LIST_KEY_BYTES}"
            ),
            KeyedListError::EmptyKey { index } => {
                write!(f, "keyed_list: empty key at item index {index}")
            }
            KeyedListError::DuplicateKey {
                first_index,
                duplicate_index,
            } => write!(
                f,
                "keyed_list: duplicate key at item index {duplicate_index} \
                 (first seen at index {first_index})"
            ),
            KeyedListError::NonElementItem { index } => {
                write!(
                    f,
                    "keyed_list: item at index {index} is not an Element node"
                )
            }
            KeyedListError::ReservedAttr { attr } => {
                write!(f, "keyed_list: attribute \"{attr}\" is reserved")
            }
            KeyedListError::KeyHashCollision => {
                write!(
                    f,
                    "keyed_list: two distinct keys collided on their primary hash value"
                )
            }
        }
    }
}

impl std::error::Error for KeyedListError {}

/// [`crate::fx_hash::FxStrMap`]/[`crate::fx_hash::FxStrSet`] が返す
/// 一次ハッシュ衝突エラーを [`KeyedListError::KeyHashCollision`] へ変換する。
/// キー文字列そのものは運ばない（`KeyedListError::Display` と同じ
/// 機微情報非露出方針、OWASP A09 対策）ため、変換は情報を持たない単純な
/// マッピングで済む。
impl From<crate::fx_hash::KeyHashCollisionError> for KeyedListError {
    fn from(_: crate::fx_hash::KeyHashCollisionError) -> Self {
        KeyedListError::KeyHashCollision
    }
}

/// keyed list を構築する。構造変化（挿入・削除・並べ替え）を表現できる**唯一の経路**（設計書第 5 節）。
///
/// 親要素のタグ名・属性・リスト化対象フィールド名・`(キー, 子ノード)` のペア列を渡す。成功時は、`attrs` の
/// 末尾に `data-bind-list="<field>"` を付加した親要素と、元の属性列の末尾に `data-key="<key>"` を付加した
/// 各子要素からなる `Node::Element` を返す。キーの一意性検査は**直下の子のみ**が対象（ネストした
/// `keyed_list` のキー空間とは独立）。
///
/// # Errors
///
/// - [`KeyedListError::TooManyItems`][] / [`KeyedListError::KeyBytesExceeded`][]: 項目数が
///   [`MAX_KEYED_LIST_ITEMS`]、キー合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`] を超えている（HashDoS 対策）。
/// - [`KeyedListError::EmptyKey`][]: いずれかのキーが空文字列。
/// - [`KeyedListError::DuplicateKey`][]: 同一リスト内でキーが重複。
/// - [`KeyedListError::NonElementItem`]: 子ノードが `Node::Element` でない（`data-key` を付与できない）。
/// - [`KeyedListError::ReservedAttr`]: `attrs` または各子要素の属性列に [`BIND_LIST_ATTR`] / [`KEY_ATTR`] が
///   既に含まれている（マーカー属性の重複・偽装を防ぐ）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, render, keyed::keyed_list};
///
/// let list = keyed_list(
///     "ul",
///     vec![("data-testid", "item-list")],
///     "items",
///     vec![
///         ("a".to_string(), el("li", vec![], vec![text("item-a")])),
///         ("b".to_string(), el("li", vec![], vec![text("item-b")])),
///     ],
/// )
/// .expect("valid keyed list");
///
/// assert_eq!(
///     render(&list),
///     concat!(
///         r#"<ul data-testid="item-list" data-bind-list="items">"#,
///         r#"<li data-key="a">item-a</li>"#,
///         r#"<li data-key="b">item-b</li>"#,
///         "</ul>",
///     ),
/// );
/// ```
///
/// wasm クライアントでは戻り値を `.expect()`/`.unwrap()` せず `?`/`match` で扱う（`Debug` 整形が約 6KB 増える）。
pub fn keyed_list(
    tag: &'static str,
    attrs: Vec<(&str, &str)>,
    field: &'static str,
    items: Vec<(String, Node)>,
) -> Result<Node, KeyedListError> {
    // (1) 親属性への予約属性の混入を拒否する。呼び出し側が data-bind-list を
    // 直接指定できると、実際のリスト構造と食い違う値で CSR 側のキー照合
    // 契約を偽装できてしまうため fail-closed で遮断する。
    reject_reserved_attr(&attrs, BIND_LIST_ATTR)?;
    reject_reserved_attr(&attrs, KEY_ATTR)?;

    // (1.5) 項目数・キー総バイト数の上限チェック（全ターゲット共通、[`MAX_KEYED_LIST_ITEMS`] doc 参照）。
    // 項目数が過大なら `first_index_of` の `with_capacity` 割り当てより前に拒否する。
    // [`enforce_key_limits`] は [`diff_keys`]/[`diff_keyed_items`] とも共有する。
    let total_key_bytes: usize = items.iter().map(|(key, _)| key.len()).sum();
    enforce_key_limits(items.len(), total_key_bytes)?;

    // (2)(3) 各子要素の検証（`items` を消費しない参照走査）: Element・キー非空・キー一意性・予約属性の非混入。
    // 検証順序（空キー → 重複キー → 非 Element → 予約属性）とエラーの index/first_index は
    // 回帰テスト `duplicate_error_precedence_is_stable` が固定する。
    // 一次ハッシュ衝突は [`crate::fx_hash::FxStrMap`] が fail-closed 検出する（`fx_hash` モジュール doc 参照）。
    let mut first_index_of: crate::fx_hash::FxStrMap<'_, usize> =
        crate::fx_hash::FxStrMap::with_capacity(items.len());

    for (index, (key, item)) in items.iter().enumerate() {
        if key.is_empty() {
            return Err(KeyedListError::EmptyKey { index });
        }
        if let Some(&first_index) = first_index_of.get(key.as_str())? {
            return Err(KeyedListError::DuplicateKey {
                first_index,
                duplicate_index: index,
            });
        }
        first_index_of.insert(key.as_str(), index)?;

        let Node::Element {
            attrs: item_attrs, ..
        } = item
        else {
            return Err(KeyedListError::NonElementItem { index });
        };

        // 子要素の既存属性にも同じ予約属性チェックをかける（親と同じ理由）。
        // `reject_reserved_attr_owned` は `Vec<(&str, &str)>` への中間 collect
        // を経由せず `&[(String, String)]` を直接走査する（項目数ぶんの Vec
        // アロケーションを避ける、イシュー #1326）。
        reject_reserved_attr_owned(item_attrs, KEY_ATTR)?;
        reject_reserved_attr_owned(item_attrs, BIND_LIST_ATTR)?;
    }

    // (2')(3') パス 2（構築）: 検証をすべて通過した後にのみ `items` を
    // `into_iter()` でムーブ消費し、各項目の属性 Vec・子ノード木を**一切
    // clone しない**（パス 1 時点では clone していた deep clone を全廃、
    // イシュー #1326）。パス 1 で全項目の妥当性を確認済みのため、ここでの
    // パターンマッチが `NonElementItem` に落ちることはない
    // （`unreachable!` は使わず、`Node::Text`/`Node::RawHtml` は
    // 空 children の要素として扱う縮退経路にせず、パス 1 と同じ判定を
    // 再度行い prod ビルドでも安全側に倒す。ただし到達しない前提であり
    // 二重コストは軽微）。
    let mut children = Vec::with_capacity(items.len());
    for (index, (key, item)) in items.into_iter().enumerate() {
        let Node::Element {
            tag: item_tag,
            attrs: mut item_attrs,
            children: item_children,
        } = item
        else {
            // パス 1 で検証済みのため通常到達しないが、`items` の消費順序が
            // 変わっても fail-closed であり続けるよう安全側の分岐を残す
            // （ライブラリコードでの panic 回避規約）。
            return Err(KeyedListError::NonElementItem { index });
        };

        item_attrs.push((KEY_ATTR.to_string(), key));
        children.push(Node::Element {
            tag: item_tag,
            attrs: item_attrs,
            children: item_children,
        });
    }

    // (4) 親 Node::Element を組み立てる。data-bind-list は呼び出し側 attrs の
    // 後ろへ決定的順序で付加する（出力バイトの決定性・SSR/SSG 一致の土台）。
    let mut parent_attrs: Vec<(String, String)> = attrs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    parent_attrs.push((BIND_LIST_ATTR.to_string(), field.to_string()));

    Ok(Node::Element {
        tag,
        attrs: parent_attrs,
        children,
    })
}

/// 呼び出し側属性列に予約マーカー属性が含まれていないか検査する。
///
/// HTML の属性名は大文字小文字を区別しないため、比較は
/// `eq_ignore_ascii_case` で行う。単純な完全一致（大文字小文字を区別する
/// 比較）だと `DATA-BIND-LIST` / `Data-Key` のような表記ゆれでこの検査を
/// 迂回でき、その後 `keyed_list` が正規のマーカー属性を追加することで
/// 重複・競合するリストマーカーが生成されてしまう。これは
/// `docs/design/dom-binding-update-design.md` §5.2 が要求する
/// fail-closed のなりすまし防止保証を破るため、大文字小文字を区別しない
/// 比較で確実に遮断する。
fn reject_reserved_attr(
    attrs: &[(&str, &str)],
    reserved: &'static str,
) -> Result<(), KeyedListError> {
    if attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(reserved)) {
        return Err(KeyedListError::ReservedAttr { attr: reserved });
    }
    Ok(())
}

/// [`reject_reserved_attr`] の所有属性列版。
///
/// `Vec<(String, String)>` を `Vec<(&str, &str)>` へ中間 collect すること
/// なく `&[(String, String)]` を直接走査する（`keyed_list` の各項目検証で
/// 項目数ぶんの Vec アロケーションを避けるため、イシュー #1326）。判定
/// ロジック（大文字小文字を区別しない比較・fail-closed）は
/// [`reject_reserved_attr`] と完全に同一。
fn reject_reserved_attr_owned(
    attrs: &[(String, String)],
    reserved: &'static str,
) -> Result<(), KeyedListError> {
    if attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(reserved)) {
        return Err(KeyedListError::ReservedAttr { attr: reserved });
    }
    Ok(())
}

/// [`write_keyed_list`] の 1 項目ぶんの書き込み口。項目は要素ちょうど 1 つでなければならない。
pub struct KeyedItem<'a> {
    w: &'a mut HtmlWriter,
    key: &'a str,
    index: usize,
    elements: usize,
    error: Option<KeyedListError>,
}

impl KeyedItem<'_> {
    /// 項目の要素を書く。末尾に `data-key` を付ける。
    ///
    /// 呼び出しは 1 回だけ。`attrs` に予約属性（`data-key`・`data-bind-list`、大文字小文字無視）が
    /// あるとき、または 2 回目以降の呼び出しは何も書かず、`write_keyed_list` が `Err` にする。
    pub fn element(
        &mut self,
        tag: &'static str,
        attrs: &[(&'static str, &str)],
        children: impl FnOnce(&mut HtmlWriter),
    ) {
        if self.error.is_some() {
            return;
        }
        self.elements += 1;
        if self.elements > 1 {
            self.error = Some(KeyedListError::NonElementItem { index: self.index });
            return;
        }
        let reserved = [KEY_ATTR, BIND_LIST_ATTR]
            .into_iter()
            .find(|r| attrs.iter().any(|(k, _)| k.eq_ignore_ascii_case(r)));
        if let Some(attr) = reserved {
            self.error = Some(KeyedListError::ReservedAttr { attr });
            return;
        }
        self.w
            .element_ext(tag, attrs, None, Some((KEY_ATTR, self.key)), children);
    }
}

/// [`keyed_list`] の writer 版。木を作らず `w` へ直接書く。
///
/// 成功時の出力は、同じ内容の [`keyed_list`] を `render` した結果とバイト単位で一致する。
/// 検証（親の予約属性 → 件数・キー総バイト数の上限 → 項目ごとに空キー・重複キー・
/// 要素 1 個・子の予約属性）は [`keyed_list`] と同じ順序で行い、同じ [`KeyedListError`] を返す。
/// 失敗時は `w` を呼び出し前の長さへ戻すため、部分的な HTML は残らない。
///
/// `item` は各項目で [`KeyedItem::element`] をちょうど 1 回呼ぶ。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::keyed::write_keyed_list;
/// use fandhe_frontend_core::HtmlWriter;
///
/// let rows = [("a", "A"), ("b", "B")];
/// let mut w = HtmlWriter::new();
/// write_keyed_list(&mut w, "ul", &[], "rows", &rows, |r| r.0, |it, r| {
///     it.element("li", &[], |w| w.text(r.1));
/// })
/// .unwrap();
/// assert_eq!(
///     w.finish(),
///     r#"<ul data-bind-list="rows"><li data-key="a">A</li><li data-key="b">B</li></ul>"#
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn write_keyed_list<T>(
    w: &mut HtmlWriter,
    tag: &'static str,
    attrs: &[(&'static str, &str)],
    field: &'static str,
    items: &[T],
    key: impl Fn(&T) -> &str,
    mut item: impl FnMut(&mut KeyedItem<'_>, &T),
) -> Result<(), KeyedListError> {
    reject_reserved_attr(attrs, BIND_LIST_ATTR)?;
    reject_reserved_attr(attrs, KEY_ATTR)?;
    // 借用キーは同一バッファを指せるため合計が usize を超えうる。件数を先に検証し、
    // 総バイト数は飽和加算で集計して折り返しによる上限すり抜けを防ぐ。
    enforce_key_limits(items.len(), 0)?;
    // `key` は `Fn` で内部状態を変えうるため、項目ごとに 1 度だけ呼んで検証済みの借用を保持し、
    // 以降の重複検査・出力はこの値だけを使う（再呼び出しによる上限すり抜けを防ぐ）。
    let keys: Vec<&str> = items.iter().map(&key).collect();
    let total_key_bytes = keys
        .iter()
        .fold(0usize, |acc, k| acc.saturating_add(k.len()));
    enforce_key_limits(items.len(), total_key_bytes)?;

    let mark = w.mark();
    let result = write_items(w, tag, attrs, field, items, &keys, &mut item);
    if result.is_err() {
        w.rollback(mark);
    }
    result
}

fn write_items<T>(
    w: &mut HtmlWriter,
    tag: &'static str,
    attrs: &[(&'static str, &str)],
    field: &'static str,
    items: &[T],
    keys: &[&str],
    item: &mut impl FnMut(&mut KeyedItem<'_>, &T),
) -> Result<(), KeyedListError> {
    let mut result = Ok(());
    // 親が不正タグ・void のとき `element_ext` は子を呼ばないため、検証だけ捨て先へ書いて行う。
    let writes_children = classify_tag(tag) == TagClass::Normal;
    let mut scratch = HtmlWriter::new();
    let mut run = |w: &mut HtmlWriter| {
        result = write_item_list(w, items, keys, item);
    };
    if writes_children {
        w.element_ext(tag, attrs, None, Some((BIND_LIST_ATTR, field)), run);
    } else {
        run(&mut scratch);
        w.element_ext(tag, attrs, None, Some((BIND_LIST_ATTR, field)), |_| {});
    }
    result
}

fn write_item_list<T>(
    w: &mut HtmlWriter,
    items: &[T],
    keys: &[&str],
    item: &mut impl FnMut(&mut KeyedItem<'_>, &T),
) -> Result<(), KeyedListError> {
    let mut first_index_of: crate::fx_hash::FxStrMap<'_, usize> =
        crate::fx_hash::FxStrMap::with_capacity(items.len());
    for (index, (it, &k)) in items.iter().zip(keys).enumerate() {
        if k.is_empty() {
            return Err(KeyedListError::EmptyKey { index });
        }
        if let Some(&first_index) = first_index_of.get(k)? {
            return Err(KeyedListError::DuplicateKey {
                first_index,
                duplicate_index: index,
            });
        }
        first_index_of.insert(k, index)?;
        let mut slot = KeyedItem {
            w: &mut *w,
            key: k,
            index,
            elements: 0,
            error: None,
        };
        item(&mut slot, it);
        if let Some(e) = slot.error {
            return Err(e);
        }
        if slot.elements == 0 {
            return Err(KeyedListError::NonElementItem { index });
        }
    }
    Ok(())
}

/// keyed list へ適用する 1 操作（設計書 §3.4）。
///
/// `Remove`/`Insert`/`Move`/`Update` の 4 variant。`index` は操作適用後の「新しい並び」における位置で、
/// 挿入・移動先の決定的な位置決め（DOM 適用層が `insert_before` の参照ノードを求める入力）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyedOp {
    /// 当該キーの既存ノードを削除する。
    Remove {
        /// 削除対象のキー。
        key: String,
    },
    /// 当該キーに対応する新規ノードを `index` の位置へ挿入する
    /// （旧キー列に存在しなかったキー）。
    Insert {
        /// 挿入先の位置（新しい並びでのインデックス）。
        index: usize,
        /// 挿入するキー。
        key: String,
    },
    /// 当該キーに対応する既存ノードを `index` の位置へ移動する（旧キー列に
    /// 存在したが位置が変わったキー）。既存 DOM ノードを再生成せず参照を
    /// 保持したまま移動することがフォーカス・入力途中の値の保持に直結する
    /// ため、`Remove` + `Insert` へ分解しない専用の操作として区別する。
    Move {
        /// 移動先の位置（新しい並びでのインデックス）。
        index: usize,
        /// 移動するキー。
        key: String,
    },
    /// 当該キーの既存ノードの内容（属性・子要素）だけが変わったことを表す
    /// （設計書 §3.1・§4.2）。
    ///
    /// フィールドは `key` のみで、変更後の `Node` そのものは運ばない。
    /// [`diff_keyed_items`] の呼び出し側（DOM 適用側、#1324 の
    /// `apply_keyed_list_with_previous` が想定消費者）は自身の入力である
    /// 新旧 `(String, Node)` 列を必ず保持しているため、`key` から新旧
    /// `Node` を O(n) の一括 map 構築で解決できる契約とする（`Node` 複製の
    /// 埋め込みは冗長データであり避ける）。`Update` は「保持キー
    /// （新旧両方に存在するキー）のうち `Node` の内容が
    /// `PartialEq` で不一致だったもの」にのみ発行され、[`diff_keyed_items`]
    /// の `new_items` 順で並ぶ（設計書 §3.4）。
    Update {
        /// 内容が変化したキー。
        key: String,
    },
}

/// 「現在のキー列」から「新しいキー列」へ変換する最小の操作列を計画する（O(n) の 2 パス、設計書 §5・§7）。
///
/// 1. `old_keys` のうち `new_keys` に無いキーを [`KeyedOp::Remove`] にして作業列 `working` から除く。
/// 2. `new_keys` を走査し、`working` の残りから探して [`KeyedOp::Move`]、無ければ [`KeyedOp::Insert`]。
///
/// キー重複（DOM 改ざん等への防御。[`keyed_list`] が拒否するため通常は到達しない）では panic せず新旧とも
/// 1 件のみ対象にする。旧側は最後の出現を保持して前の出現を Remove し（`remove_pass` 参照）、新側は最初の
/// 出現を保持して 2 件目以降は op なしでスキップする（`index` の正規化は `insert_or_move_pass`）。
///
/// 前段スキップ: `trimmed_bounds` の共通接頭辞・接尾辞を除いた中間区間にだけ 2 パスを適用する（`base_index`
/// で位置補正）。完全一致なら `FxStrMap`/`FxStrSet` を作らず空の `ops` を返す。適用は新旧とも内部に重複が無い
/// とき（`has_duplicate_keys`）に限る。重複が接頭辞・接尾辞に閉じる `old=["a","a","c"], new=["a","a","d"]` は
/// 中間区間のみの diff だと `remove_pass` の自己修復を取りこぼすため、全域スローパスへ戻す。
///
/// # Errors
///
/// 生の `&[String]` を受け取る公開 API のため、構築前に上限ゲート `enforce_key_limits` を適用する。
/// - [`KeyedListError::TooManyItems`][]: 要素数が [`MAX_KEYED_LIST_ITEMS`] 超。
/// - [`KeyedListError::KeyBytesExceeded`][]: キー合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`] 超。
///
/// wasm クライアントでは戻り値を `.expect()`/`.unwrap()` せず `?`/`match` で扱う（`Debug` 整形が約 6KB 増える）。
pub fn diff_keys(old_keys: &[String], new_keys: &[String]) -> Result<Vec<KeyedOp>, KeyedListError> {
    enforce_key_limits(old_keys.len(), old_keys.iter().map(String::len).sum())?;
    enforce_key_limits(new_keys.len(), new_keys.iter().map(String::len).sum())?;

    let (prefix, suffix) = trimmed_bounds(old_keys, new_keys);
    let mid_old_len = old_keys.len() - prefix - suffix;
    let mid_new_len = new_keys.len() - prefix - suffix;

    if mid_old_len == 0 && mid_new_len == 0 {
        // 完全一致（新旧キー列が要素ごとに同一。CSR update ワークロードの
        // 典型）。old_keys に重複がなければ new_keys も要素ごとに同一の
        // ため重複はなく、安全に空 ops を返せる（キーマップを構築しない）。
        // 重複があれば remove_pass の自己修復が必要なため下段の全域
        // スローパスへフォールバックする（本関数 doc「前段スキップ」節）。
        if !has_duplicate_keys(old_keys.iter().map(String::as_str)) {
            return Ok(Vec::new());
        }
    } else if prefix > 0 || suffix > 0 {
        // 中間区間のみの diff（前段スキップ、本関数 doc 参照）。安全性
        // 検証ゲート（重複キーなし）を通過したときのみ適用する。
        if !has_duplicate_keys(old_keys.iter().map(String::as_str))
            && !has_duplicate_keys(new_keys.iter().map(String::as_str))
        {
            let mid_old = &old_keys[prefix..old_keys.len() - suffix];
            let mid_new = &new_keys[prefix..new_keys.len() - suffix];
            let mut ops = Vec::new();
            let working = remove_pass(mid_old, mid_new, &mut ops)?;
            insert_or_move_pass(working, mid_new, &mut ops, prefix)?;
            return Ok(ops);
        }
    }

    // 全域スローパス（トリムの余地がない場合、または重複キー混入によるフォールバック）。
    let mut ops = Vec::new();
    let working = remove_pass(old_keys, new_keys, &mut ops)?;
    insert_or_move_pass(working, new_keys, &mut ops, 0)?;
    Ok(ops)
}

/// [`diff_keys`]/[`diff_keyed_items`] の前段スキップが用いる共通接頭辞・
/// 共通接尾辞長 `(p, s)` を計算する（イシュー #1376）。
///
/// `p + s <= min(old.len(), new.len())` にクランプする（接頭辞・接尾辞の
/// 走査範囲が重なって二重にスキップされることを防ぐ。例:
/// `old=["a","b"], new=["a","x","b"]` で素朴に接頭辞 `p=1`・接尾辞 `s=1`
/// を独立に求めると `p+s=2 <= old.len()=2` で境界だが、`old.len()` が
/// より小さいケースでは重なりが起き得るため、接尾辞側の走査上限を
/// `remaining = len - p` に基づいて算出する）。要素の `==` 比較のみで
/// 完結し、`HashMap`/`HashSet` を一切構築しない。
fn trimmed_bounds<T: PartialEq>(old: &[T], new: &[T]) -> (usize, usize) {
    // 添字（`old[prefix]` 等）による走査は panic 整形機構
    // （`panic_bounds_check`）を wasm へ引き込むため、イテレータ
    // （`zip`/`take_while`）で表現する（イシュー #1388）。
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();

    let remaining_old = old.len() - prefix;
    let remaining_new = new.len() - prefix;
    let max_suffix = remaining_old.min(remaining_new);
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();

    (prefix, suffix)
}

/// [`trimmed_bounds`] の `(String, Node)` ペア列版。キー（`.0`）のみを
/// 比較し、`Node`（`.1`）の内容比較は行わない（前段スキップの境界判定は
/// キー一致のみに基づく。内容比較は [`diff_keyed_items`] の Update
/// 判定パスが別途担う）。
fn trimmed_bounds_items(old: &[(String, Node)], new: &[(String, Node)]) -> (usize, usize) {
    // trimmed_bounds と同じ理由（添字アクセスの panic 整形機構回避、
    // イシュー #1388）で zip/take_while イテレータ化する。
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a.0 == b.0)
        .count();

    let remaining_old = old.len() - prefix;
    let remaining_new = new.len() - prefix;
    let max_suffix = remaining_old.min(remaining_new);
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a.0 == b.0)
        .count();

    (prefix, suffix)
}

/// `keys` の中に重複するキー文字列がないか（または安全に判定できない一次ハッシュ衝突が起きていないか）を
/// 判定する。[`diff_keys`]/[`diff_keyed_items`] が前段スキップを適用してよいかのゲートに使う。
///
/// # 実装
///
/// 各キーを [`crate::fx_hash::FxBuildHasher`]（[`FxStrMap`]/[`FxStrSet`] と同じ一次ハッシュ）で `u64` にし、
/// 容量を事前確保した `u64` 集合へ入れる。既に同じ `u64` があれば `&str` を比較せず `true` を返す。
/// 一致が真の重複でも一次ハッシュ衝突でも、呼び出し元は `true` を「全域スローパスへフォールバックせよ」の
/// 合図にしか使わない。フォールバック先は同じ衝突検知を持つ [`FxStrMap`]/[`FxStrSet`] なので、衝突は
/// [`KeyedListError::KeyHashCollision`] で拒否され、真の重複は自己修復ロジックが処理する。
/// 偽陰性は起きず、偽陽性は前段スキップを 1 回逃すだけで安全。
///
/// 文字列を比較しないため総コストは `O(総キーバイト数 + n)` で、[`crate::fx_hash`] の線形拘束を保つ
/// （件数・バイト数の上限は [`enforce_key_limits`]）。容量の事前確保は再ハッシュによる割り当てを 1 回に抑える。
fn has_duplicate_keys<'a>(keys: impl Iterator<Item = &'a str>) -> bool {
    has_duplicate_keys_with(keys, crate::fx_hash::FxBuildHasher::default())
}

/// [`has_duplicate_keys`] のハッシャ注入版（テストで一次ハッシュ衝突を再現するための継ぎ目）。
fn has_duplicate_keys_with<'a, S: std::hash::BuildHasher + Clone>(
    keys: impl Iterator<Item = &'a str>,
    hasher: S,
) -> bool {
    let mut seen: std::collections::HashSet<u64, S> =
        std::collections::HashSet::with_capacity_and_hasher(keys.size_hint().0, hasher.clone());
    for key in keys {
        // 添字アクセスや `unwrap` は使わない（panic 整形機構を wasm へ引き込まない、イシュー #1388）。
        if !seen.insert(hasher.hash_one(key)) {
            return true;
        }
    }
    false
}

/// [`diff_keys`] 第 1 パス: `new_keys` に存在しないキーを [`KeyedOp::Remove`] として記録し、
/// 残り（保持キーのみ）を `working` として返す。[`diff_keyed_items`] と共有する。
///
/// `old_keys` にキー重複がある場合（[`keyed_list`] が拒否するため通常は到達しない）は、**最後の出現のみ**を
/// `working` に残し、それより前の出現は `new_keys` に存在するかに関わらず [`KeyedOp::Remove`] にする。
///
/// 「最初」でなく「最後」を残す理由: Remove は `key` のみを運び、DOM 適用側（テスト用シミュレータは
/// [`tests::apply_ops`]）は「現時点で最初に一致するノード」を除去する契約（実 DOM の `querySelector` 相当）。
/// 古い出現順に Remove を発行すれば最後の出現だけが残る。最初の出現を残す設計では最初の Remove が保持したい
/// ノードを消してしまう（`old=["a","b","a"], new=["a","b"]` で発生し、
/// `diff_keys_keeps_last_old_occurrence_of_duplicate_key` が固定する）。
///
/// これにより `working` は重複を含まず、後続の [`insert_or_move_pass`] が余剰ノードを取りこぼさない。
/// [`diff_keyed_items`] の Update 判定（`old_by_key`）も、保持される最後の出現に合わせて上書き挿入で構築する。
fn remove_pass(
    old_keys: &[String],
    new_keys: &[String],
    ops: &mut Vec<KeyedOp>,
) -> Result<Vec<String>, KeyedListError> {
    // 一次ハッシュ衝突は [`crate::fx_hash::FxStrMap`]/[`crate::fx_hash::FxStrSet`] が fail-closed 検出する
    // （`fx_hash` モジュール doc 参照）。
    let mut new_set: crate::fx_hash::FxStrSet<'_> =
        crate::fx_hash::FxStrSet::with_capacity(new_keys.len());
    for key in new_keys.iter() {
        new_set.insert(key.as_str())?;
    }

    // 各キーの「最後の出現インデックス」を先に求める。ループ中に
    // 「これ以降その key は二度と現れない」かを判定する必要があるため、
    // 逆順走査ではなく前方 1 パスで `key -> 最後に出現した index` を
    // 構築してから本走査に使う。
    let mut last_index_of: crate::fx_hash::FxStrMap<'_, usize> =
        crate::fx_hash::FxStrMap::with_capacity(old_keys.len());
    for (index, key) in old_keys.iter().enumerate() {
        last_index_of.insert(key.as_str(), index)?;
    }

    let mut working: Vec<String> = Vec::with_capacity(old_keys.len());
    for (index, key) in old_keys.iter().enumerate() {
        let is_last_occurrence = last_index_of.get(key.as_str())? == Some(&index);
        if new_set.contains(key.as_str())? && is_last_occurrence {
            working.push(key.clone());
        } else {
            ops.push(KeyedOp::Remove { key: key.clone() });
        }
    }
    Ok(working)
}

/// [`diff_keys`] 第 2 パス: `working`（保持キーのみ、旧順序）を `new_keys` の並びへ揃えながら
/// [`KeyedOp::Move`] / [`KeyedOp::Insert`] を記録する。
///
/// # 計算量
///
/// O(旧キー数 + 新キー数)。`working` を添字ベースの双方向連結リスト（`next`/`prev`）で表し、キーごとの
/// 未消費ノードを出現順に持つ `queue`（`HashMap<&str, VecDeque<usize>>`）を併用する。取り外し（`splice`）は
/// 前後ノードの参照を張り替える O(1)、「探索位置以降で最初の一致」は `pop_front` の償却 O(1)。
/// 未消費ノードの相対順序は `working` の元の並びから変わらない（`Insert` は既存ノードの順序に影響せず、
/// `Move` で取り外したノードは以後参照されない）ため、`pop_front` は常に最初の一致を返す。
///
/// # `base_index`
///
/// 前段スキップで中間区間だけを対象にするとき、`working`/`new_keys` は元配列の `[p..len-s)` で、
/// `Insert`/`Move` の `index` は「新しい並び全体」での位置でなければならない。`out_index` の初期値を
/// `base_index`（共通接頭辞長 `p`。全域スローパスは 0）にしてオフセットを補正する。
fn insert_or_move_pass(
    working: Vec<String>,
    new_keys: &[String],
    ops: &mut Vec<KeyedOp>,
    base_index: usize,
) -> Result<(), KeyedListError> {
    let n = working.len();

    // `new_keys` 側のキー重複（`remove_pass` と対称の防御）は `seen_new` で最初の出現のみを処理し、
    // 2 件目以降は op を発行せずスキップする。重複分にも Insert/Move を発行すると同一キーのノードが
    // 2 つ生成され「最初の 1 件のみ」の fail-closed 契約に反する。
    // 一次ハッシュ衝突は [`crate::fx_hash::FxStrSet`] が fail-closed 検出する（`fx_hash` モジュール doc 参照）。
    let mut seen_new: crate::fx_hash::FxStrSet<'_> =
        crate::fx_hash::FxStrSet::with_capacity(new_keys.len());

    // Insert/Move の `index` には、生インデックスではなく重複スキップ分を除いた出力後の位置を使う。
    // 生インデックスだと重複分の隙間が残り適用結果がずれる（`old=["b"], new=["a","a","c","b"]` で `c` が
    // `index: 2` になり `["a","b","c"]` となるが、正しくは `["a","c","b"]`）。
    // `out_index` は処理対象になった要素（マッチ消費・Move・Insert）ごとに 1 進め、初期値は `base_index`。
    let mut out_index: usize = base_index;

    if n == 0 {
        for key in new_keys.iter() {
            if !seen_new.insert(key.as_str())? {
                continue;
            }
            ops.push(KeyedOp::Insert {
                index: out_index,
                key: key.clone(),
            });
            out_index += 1;
        }
        return Ok(());
    }

    // working を双方向連結リストとして表現する（ノード index = working
    // 内の添字）。`next[i]`/`prev[i]` はそれぞれ次・前ノードの添字。
    let mut next: Vec<Option<usize>> = (0..n)
        .map(|i| if i + 1 < n { Some(i + 1) } else { None })
        .collect();
    let mut prev: Vec<Option<usize>> = (0..n)
        .map(|i| if i == 0 { None } else { Some(i - 1) })
        .collect();
    let mut head: Option<usize> = Some(0);

    // キーごとに未消費ノードの添字を出現順（昇順）で保持するキュー。
    // 一次ハッシュ衝突は [`crate::fx_hash::FxStrMap`] が fail-closed 検出する（`fx_hash` モジュール doc 参照）。
    let mut queue: crate::fx_hash::FxStrMap<'_, std::collections::VecDeque<usize>> =
        crate::fx_hash::FxStrMap::with_capacity(n);
    for (i, key) in working.iter().enumerate() {
        queue
            .get_or_insert_with(key.as_str(), std::collections::VecDeque::new)?
            .push_back(i);
    }

    for key in new_keys.iter() {
        if !seen_new.insert(key.as_str())? {
            // 2 件目以降の重複キーは無条件にスキップする（op を発行せず、
            // `out_index` も進めない。上記コメント参照）。
            continue;
        }

        // `working.get(h)`/`next.get(h)` 等: `h`/`node` は連結リスト内部で
        // 生成された `working` の添字であり不変条件上は常に範囲内だが、
        // 添字アクセスは panic 整形機構（`panic_bounds_check`）を wasm へ
        // 引き込むため `get`/`get_mut` へ置換した（イシュー #1388）。
        // 到達不能分岐（`None`）は「操作を発行せず次のキーへ進む」
        // fail-closed に倒す。
        if let Some(h) = head {
            if working.get(h) == Some(key) {
                // 先頭ノードが期待キーと一致: 操作を発行せず消費するのみ。
                if let Some(q) = queue.get_mut(key.as_str())? {
                    q.pop_front();
                }
                head = next.get(h).copied().flatten();
                out_index += 1;
                continue;
            }
        }

        let found = queue.get_mut(key.as_str())?.and_then(|q| q.pop_front());
        if let Some(node) = found {
            // 連結リストから O(1) で取り外す（`Vec::remove` の O(n) シフトを避ける）。
            let node_prev = prev.get(node).copied().flatten();
            let node_next = next.get(node).copied().flatten();
            if let Some(p) = node_prev {
                if let Some(slot) = next.get_mut(p) {
                    *slot = node_next;
                }
            }
            if let Some(nx) = node_next {
                if let Some(slot) = prev.get_mut(nx) {
                    *slot = node_prev;
                }
            }
            if head == Some(node) {
                head = node_next;
            }
            ops.push(KeyedOp::Move {
                index: out_index,
                key: key.clone(),
            });
        } else {
            ops.push(KeyedOp::Insert {
                index: out_index,
                key: key.clone(),
            });
        }
        out_index += 1;
    }
    Ok(())
}

/// 内容比較付き keyed list diff（設計書 §3.1・§3.4・§4.2）。
///
/// `old_items`/`new_items` は `(キー, Node)` のペア列。[`diff_keys`] と同じ Remove・Insert/Move 発行
/// （`remove_pass`・`insert_or_move_pass` を共有）に続き、新旧に存在する保持キーすべてについて新旧 `Node` を
/// [`PartialEq`] で比較し、不一致のときだけ [`KeyedOp::Update`] を `new_items` の順序で発行する。
/// 重複キー混入時は [`diff_keys`] と同じ fail-closed。計算量は O(キー数) + O(Σ 保持キーの部分木サイズ)
/// （設計書 §3.5。保持キー 1 件あたり `Node::eq` 1 回のみ）。
///
/// # Examples
///
/// ```
/// use fandhe_frontend_core::{el, text, keyed::{diff_keyed_items, KeyedOp}};
///
/// let old_items = vec![
///     ("a".to_string(), el("li", vec![], vec![text("a")])),
///     ("b".to_string(), el("li", vec![], vec![text("b-old")])),
/// ];
/// let new_items = vec![
///     ("b".to_string(), el("li", vec![], vec![text("b-new")])),
///     ("a".to_string(), el("li", vec![], vec![text("a")])),
/// ];
///
/// let ops = diff_keyed_items(&old_items, &new_items).expect("within limits");
/// assert_eq!(
///     ops,
///     vec![
///         KeyedOp::Move { index: 0, key: "b".to_string() },
///         KeyedOp::Update { key: "b".to_string() },
///     ],
/// );
/// ```
///
/// 前段スキップ（[`diff_keys`] doc 参照）と同じ前処理・ゲートを使うが、キー一致は内容一致を意味しないため
/// スキップ区間にも Update 判定が必須。構造 op は中間区間のみで計算し（`base_index` で補正）、Update は
/// 接頭辞・中間区間・接尾辞の順に追記するので、発行順・内容はトリムなしの全域走査と一致する。
///
/// # Errors
///
/// 構築前に `enforce_key_limits` を適用する（[`diff_keys`] と同じ理由）。
/// - [`KeyedListError::TooManyItems`][] / [`KeyedListError::KeyBytesExceeded`][]: 要素数が
///   [`MAX_KEYED_LIST_ITEMS`]、キー合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`] を超えている。
///
/// wasm クライアントでは戻り値を `.expect()`/`.unwrap()` せず `?`/`match` で扱う（`Debug` 整形が約 6KB 増える）。
pub fn diff_keyed_items(
    old_items: &[(String, Node)],
    new_items: &[(String, Node)],
) -> Result<Vec<KeyedOp>, KeyedListError> {
    enforce_key_limits(
        old_items.len(),
        old_items.iter().map(|(k, _)| k.len()).sum(),
    )?;
    enforce_key_limits(
        new_items.len(),
        new_items.iter().map(|(k, _)| k.len()).sum(),
    )?;

    let (prefix, suffix) = trimmed_bounds_items(old_items, new_items);
    let old_len = old_items.len();
    let new_len = new_items.len();
    let mid_old_len = old_len - prefix - suffix;
    let mid_new_len = new_len - prefix - suffix;

    if mid_old_len == 0 && mid_new_len == 0 {
        // 完全一致（キー列が要素ごとに同一）。重複キーがなければ構造 op は
        // 発生しない（diff_keys 側と同じ理由）。Update 判定のみ、全位置を
        // 直接比較する（キーマップを構築しない）。
        if !has_duplicate_keys(old_items.iter().map(|(k, _)| k.as_str())) {
            let mut ops = Vec::new();
            // 添字（`old_items[i]`/`new_items[i]`）は panic 整形機構
            // （`panic_bounds_check`）を wasm へ引き込むため zip イテレータで
            // 表現する（イシュー #1388）。
            for ((_, old_node), (new_key, new_node)) in old_items.iter().zip(new_items.iter()) {
                if old_node != new_node {
                    ops.push(KeyedOp::Update {
                        key: new_key.clone(),
                    });
                }
            }
            return Ok(ops);
        }
    } else if prefix > 0 || suffix > 0 {
        // 中間区間のみの diff（前段スキップ、本関数 doc 参照）。安全性
        // 検証ゲート（重複キーなし）を通過したときのみ適用する。
        if !has_duplicate_keys(old_items.iter().map(|(k, _)| k.as_str()))
            && !has_duplicate_keys(new_items.iter().map(|(k, _)| k.as_str()))
        {
            let mid_old_items = &old_items[prefix..old_len - suffix];
            let mid_new_items = &new_items[prefix..new_len - suffix];
            // 中間区間分のみキーを clone する。
            let mid_old_keys: Vec<String> = mid_old_items.iter().map(|(k, _)| k.clone()).collect();
            let mid_new_keys: Vec<String> = mid_new_items.iter().map(|(k, _)| k.clone()).collect();

            let mut ops = Vec::new();
            let working = remove_pass(&mid_old_keys, &mid_new_keys, &mut ops)?;
            insert_or_move_pass(working, &mid_new_keys, &mut ops, prefix)?;

            // Update 判定（本関数 doc「前段スキップ」節）: 接頭辞 → 中間 →
            // 接尾辞の順で new_items 全体の順序を維持する。
            for (old_item, new_item) in old_items.iter().zip(new_items.iter()).take(prefix) {
                if old_item.1 != new_item.1 {
                    ops.push(KeyedOp::Update {
                        key: new_item.0.clone(),
                    });
                }
            }

            // 中間区間限定の小さな old_by_key/seen_new_keys（ハッシャ・衝突時 fail-closed は全域スローパス側と同じ）。
            let mut old_by_key: crate::fx_hash::FxStrMap<'_, &Node> =
                crate::fx_hash::FxStrMap::with_capacity(mid_old_items.len());
            for (key, node) in mid_old_items {
                old_by_key.insert(key.as_str(), node)?;
            }
            let mut seen_new_keys: crate::fx_hash::FxStrSet<'_> =
                crate::fx_hash::FxStrSet::with_capacity(mid_new_items.len());
            for (key, new_node) in mid_new_items {
                if !seen_new_keys.insert(key.as_str())? {
                    continue;
                }
                if let Some(old_node) = old_by_key.get(key.as_str())? {
                    if *old_node != new_node {
                        ops.push(KeyedOp::Update { key: key.clone() });
                    }
                }
            }

            // 接尾辞区間はスライス + zip で走査する（計算した添字での
            // 直接アクセスは panic 整形機構を引き込むため、イシュー #1388）。
            let old_suffix_items = &old_items[old_len - suffix..];
            let new_suffix_items = &new_items[new_len - suffix..];
            for (old_item, new_item) in old_suffix_items.iter().zip(new_suffix_items.iter()) {
                if old_item.1 != new_item.1 {
                    ops.push(KeyedOp::Update {
                        key: new_item.0.clone(),
                    });
                }
            }

            return Ok(ops);
        }
    }

    // 全域スローパス（トリムの余地がない場合、または重複キー混入によるフォールバック）。
    let old_keys: Vec<String> = old_items.iter().map(|(k, _)| k.clone()).collect();
    let new_keys: Vec<String> = new_items.iter().map(|(k, _)| k.clone()).collect();

    let mut ops = Vec::new();
    let working = remove_pass(&old_keys, &new_keys, &mut ops)?;
    insert_or_move_pass(working, &new_keys, &mut ops, 0)?;

    // 第 3 パス: 保持キー（重複混入時も `remove_pass` と同じ fail-closed
    // 防御を適用）を new_items 順に走査し、新旧 Node が不一致のときのみ
    // Update を発行する。
    // `old_by_key` は最後の出現で上書きしながら記録する（`entry().or_insert()` ではなく `insert()`）。
    // `remove_pass` が重複キーのうち保持するのは最後の出現なので、Update の比較対象も最後の出現の内容でなければ
    // ならない（最初の出現と比べると Remove される側のノードと比較してしまう。`remove_pass` rustdoc 参照）。
    // 一次ハッシュ衝突は [`crate::fx_hash::FxStrMap`]/[`crate::fx_hash::FxStrSet`] が fail-closed 検出する。
    let mut old_by_key: crate::fx_hash::FxStrMap<'_, &Node> =
        crate::fx_hash::FxStrMap::with_capacity(old_items.len());
    for (key, node) in old_items {
        old_by_key.insert(key.as_str(), node)?;
    }

    let mut seen_new_keys: crate::fx_hash::FxStrSet<'_> =
        crate::fx_hash::FxStrSet::with_capacity(new_items.len());
    for (key, new_node) in new_items {
        // new_items 側の重複キーも最初の 1 件のみを対象とする（同一防御を
        // 対称に適用する）。
        if !seen_new_keys.insert(key.as_str())? {
            continue;
        }
        if let Some(old_node) = old_by_key.get(key.as_str())? {
            if *old_node != new_node {
                ops.push(KeyedOp::Update { key: key.clone() });
            }
        }
    }

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{el, li, render, text, ul};

    /// 正常系: SSR 出力のバイトを固定する。属性の付加順序
    /// （呼び出し側 attrs の後ろに data-bind-list / data-key）を保証する。
    #[test]
    fn keyed_list_renders_expected_byte_output() {
        let list = keyed_list(
            "ul",
            vec![("data-testid", "item-list")],
            "items",
            vec![
                ("a".to_string(), el("li", vec![], vec![text("item-a")])),
                ("b".to_string(), el("li", vec![], vec![text("item-b")])),
            ],
        )
        .expect("valid keyed list");

        assert_eq!(
            render(&list),
            concat!(
                r#"<ul data-testid="item-list" data-bind-list="items">"#,
                r#"<li data-key="a">item-a</li>"#,
                r#"<li data-key="b">item-b</li>"#,
                "</ul>",
            ),
        );
    }

    /// 決定性: 同一入力を 2 回構築しても同一出力になる（SSR/SSG 出力一致の
    /// 保証・新レンダリング経路を追加しないことの回帰確認）。
    #[test]
    fn keyed_list_output_is_deterministic() {
        let build = || {
            keyed_list(
                "ul",
                vec![],
                "items",
                vec![
                    ("x".to_string(), el("li", vec![], vec![text("x")])),
                    ("y".to_string(), el("li", vec![], vec![text("y")])),
                ],
            )
            .expect("valid keyed list")
        };
        assert_eq!(render(&build()), render(&build()));
    }

    /// 空 items は正常系（空リスト状態）。親要素のみが出力される。
    #[test]
    fn keyed_list_with_empty_items_renders_parent_only() {
        let list = keyed_list("ul", vec![], "items", vec![]).expect("valid keyed list");
        assert_eq!(render(&list), r#"<ul data-bind-list="items"></ul>"#);
    }

    /// ネスト: 子孫に別の keyed_list を含んでも、一意性検査は直下スコープの
    /// みが対象であるため正常に構築できる（設計書 §3.1 直下子スコープ規約）。
    #[test]
    fn nested_keyed_list_is_allowed() {
        let inner = keyed_list(
            "ul",
            vec![],
            "children",
            vec![("c1".to_string(), el("li", vec![], vec![text("c1")]))],
        )
        .expect("valid inner keyed list");

        let outer = keyed_list(
            "div",
            vec![],
            "groups",
            vec![("g1".to_string(), el("li", vec![], vec![inner]))],
        )
        .expect("valid outer keyed list");

        let html = render(&outer);
        assert!(html.contains(r#"data-bind-list="groups""#));
        assert!(html.contains(r#"data-bind-list="children""#));
        assert!(html.contains(r#"data-key="g1""#));
        assert!(html.contains(r#"data-key="c1""#));
    }

    /// 異常系（HashDoS 追加防御、イシュー #1375）: 項目数が
    /// [`MAX_KEYED_LIST_ITEMS`] を超えると TooManyItems で拒否される。
    /// 全ターゲット共通のガード（`cfg` 分岐なし）であるため、ネイティブの
    /// `cargo test`（本テスト）でも実際に検証できる。
    #[test]
    fn too_many_items_is_rejected() {
        let items: Vec<(String, Node)> = (0..=MAX_KEYED_LIST_ITEMS)
            .map(|i| (format!("k{i}"), el("li", vec![], vec![])))
            .collect();
        let count = items.len();
        let err = keyed_list("ul", vec![], "items", items).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 正常系（境界値）: 項目数がちょうど [`MAX_KEYED_LIST_ITEMS`] 件なら
    /// 拒否されない。
    #[test]
    fn item_count_at_the_limit_is_accepted() {
        let items: Vec<(String, Node)> = (0..MAX_KEYED_LIST_ITEMS)
            .map(|i| (format!("k{i}"), el("li", vec![], vec![])))
            .collect();
        assert!(keyed_list("ul", vec![], "items", items).is_ok());
    }

    /// 借用キーが同一の巨大バッファを共有しても、総バイト数の加算が折り返さず
    /// KeyBytesExceeded で拒否される（wasm32 の usize 溢れ回帰、#4259）。
    #[test]
    fn write_keyed_list_borrowed_keys_total_does_not_wrap() {
        let shared = "k".repeat(1 << 20);
        let items: Vec<&str> = (0..MAX_KEYED_LIST_ITEMS).map(|_| shared.as_str()).collect();
        let mut w = HtmlWriter::new();
        let err =
            write_keyed_list(&mut w, "ul", &[], "rows", &items, |k| *k, |_, _| {}).unwrap_err();
        assert!(matches!(err, KeyedListError::KeyBytesExceeded { .. }));
    }

    /// 状態を変える key クロージャが 2 回目に巨大キーを返しても、key は項目ごとに
    /// 1 度しか呼ばれず、検証済みのキーだけが出力される（#4259）。
    #[test]
    fn write_keyed_list_calls_key_once_per_item() {
        use std::cell::Cell;
        let huge = "k".repeat(MAX_KEYED_LIST_KEY_BYTES + 1);
        let calls = Cell::new(0usize);
        let items = ["a"];
        let mut w = HtmlWriter::new();
        let r = write_keyed_list(
            &mut w,
            "ul",
            &[],
            "rows",
            &items,
            |k| {
                calls.set(calls.get() + 1);
                if calls.get() == 1 {
                    *k
                } else {
                    huge.as_str()
                }
            },
            |it, _| it.element("li", &[], |_| {}),
        );
        assert!(r.is_ok());
        assert_eq!(calls.get(), 1);
        assert_eq!(
            w.finish(),
            r#"<ul data-bind-list="rows"><li data-key="a"></li></ul>"#
        );
    }

    /// 異常系（HashDoS 追加防御、イシュー #1375）: 項目数は少なくても
    /// キー文字列の合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`] を超えると
    /// KeyBytesExceeded で拒否される（項目数の上限だけでは「少数の巨大な
    /// キー」による計算量膨張を防げないことの回帰確認）。
    #[test]
    fn key_bytes_exceeded_is_rejected() {
        let huge_key = "k".repeat(MAX_KEYED_LIST_KEY_BYTES + 1);
        let total_bytes = huge_key.len();
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![(huge_key, el("li", vec![], vec![]))],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::KeyBytesExceeded { total_bytes });
    }

    /// 回帰: サイズ上限（項目数・キー総バイト数）は per-item 検証
    /// （空キー・重複キー・非 Element・予約属性）より先に評価される。
    /// 項目数超過かつ先頭項目が空キーというケースで TooManyItems が
    /// 優先されることを固定する（`duplicate_error_precedence_is_stable_
    /// across_mixed_violations` と対をなす追加の優先順位固定）。
    #[test]
    fn too_many_items_takes_precedence_over_empty_key() {
        let mut items: Vec<(String, Node)> = vec![(String::new(), el("li", vec![], vec![]))];
        items
            .extend((0..MAX_KEYED_LIST_ITEMS).map(|i| (format!("k{i}"), el("li", vec![], vec![]))));
        let count = items.len();
        let err = keyed_list("ul", vec![], "items", items).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 回帰: キー総バイト数超過も per-item 検証より先に評価される
    /// （項目数自体は上限以内でも、先頭項目が空キーであるより先に
    /// KeyBytesExceeded が返ることを固定する）。
    #[test]
    fn key_bytes_exceeded_takes_precedence_over_empty_key() {
        let huge_key = "k".repeat(MAX_KEYED_LIST_KEY_BYTES + 1);
        let total_bytes = huge_key.len();
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![
                (huge_key, el("li", vec![], vec![])),
                (String::new(), el("li", vec![], vec![])),
            ],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::KeyBytesExceeded { total_bytes });
    }

    /// 異常系: 空文字列キーは EmptyKey で拒否される。
    #[test]
    fn empty_key_is_rejected() {
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![(String::new(), el("li", vec![], vec![]))],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::EmptyKey { index: 0 });
    }

    /// 異常系: 同一リスト内のキー重複は DuplicateKey で拒否される。
    #[test]
    fn duplicate_key_is_rejected() {
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![
                ("a".to_string(), el("li", vec![], vec![])),
                ("b".to_string(), el("li", vec![], vec![])),
                ("a".to_string(), el("li", vec![], vec![])),
            ],
        )
        .unwrap_err();
        assert_eq!(
            err,
            KeyedListError::DuplicateKey {
                first_index: 0,
                duplicate_index: 2,
            }
        );
    }

    /// 異常系: 子が Element でない（Text）場合は NonElementItem で拒否される。
    #[test]
    fn non_element_item_is_rejected() {
        let err =
            keyed_list("ul", vec![], "items", vec![("a".to_string(), text("bare"))]).unwrap_err();
        assert_eq!(err, KeyedListError::NonElementItem { index: 0 });
    }

    /// 異常系: 親属性に予約属性 data-bind-list を渡すと ReservedAttr で拒否
    /// される（マーカー属性の偽装防止）。
    #[test]
    fn reserved_attr_on_parent_is_rejected() {
        let err = keyed_list(
            "ul",
            vec![(BIND_LIST_ATTR, "fake")],
            "items",
            vec![("a".to_string(), el("li", vec![], vec![]))],
        )
        .unwrap_err();
        assert_eq!(
            err,
            KeyedListError::ReservedAttr {
                attr: BIND_LIST_ATTR
            }
        );
    }

    /// 異常系: 子要素の属性に予約属性 data-key を渡すと ReservedAttr で拒否
    /// される。
    #[test]
    fn reserved_attr_on_item_is_rejected() {
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![("a".to_string(), el("li", vec![(KEY_ATTR, "fake")], vec![]))],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::ReservedAttr { attr: KEY_ATTR });
    }

    /// 異常系: 親属性に予約属性を大文字小文字違いの表記（`DATA-BIND-LIST`）
    /// で渡しても ReservedAttr で拒否される。HTML の属性名は大文字小文字を
    /// 区別しないため、表記ゆれでの偽装防止バリデーション迂回を許さない。
    #[test]
    fn reserved_attr_on_parent_is_rejected_case_insensitively() {
        let err = keyed_list(
            "ul",
            vec![("DATA-BIND-LIST", "fake")],
            "items",
            vec![("a".to_string(), el("li", vec![], vec![]))],
        )
        .unwrap_err();
        assert_eq!(
            err,
            KeyedListError::ReservedAttr {
                attr: BIND_LIST_ATTR
            }
        );
    }

    /// 異常系: 子要素の属性に予約属性を大文字小文字違いの表記
    /// （`Data-Key`）で渡しても ReservedAttr で拒否される（同上）。
    #[test]
    fn reserved_attr_on_item_is_rejected_case_insensitively() {
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![(
                "a".to_string(),
                el("li", vec![("Data-Key", "fake")], vec![]),
            )],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::ReservedAttr { attr: KEY_ATTR });
    }

    /// 回帰: 複数項目に異種の違反が混在するとき、**先行項目のエラーが
    /// 優先される**こと（検証順序: 空キー → 重複キー → 非 Element → 予約
    /// 属性）を固定する。パス分離（検証 → ムーブ構築）を経ても、同じエラー優先順位・index が
    /// 得られることの回帰確認。
    #[test]
    fn duplicate_error_precedence_is_stable_across_mixed_violations() {
        // index 0: 正常項目。index 1: 予約属性混入。index 2: 非 Element。
        // 予約属性チェックは非 Element 判定より後（Element マッチ後）に
        // 行われるため、非 Element 項目自体は NonElementItem を先に返す。
        // ここでは「先に出現した違反が優先される」ことを、同種違反が複数
        // 混在するケースで固定する（先行 = index 1 の予約属性違反が、
        // 後続 index 2 の非 Element 違反より先に検出される）。
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![
                ("a".to_string(), el("li", vec![], vec![])),
                ("b".to_string(), el("li", vec![(KEY_ATTR, "fake")], vec![])),
                ("c".to_string(), text("bare")),
            ],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::ReservedAttr { attr: KEY_ATTR });

        // 空キー・重複キーが予約属性違反・非 Element より先に来る場合も
        // 検証順序どおり空キーが優先される。
        let err = keyed_list(
            "ul",
            vec![],
            "items",
            vec![
                (String::new(), el("li", vec![(KEY_ATTR, "fake")], vec![])),
                ("dup".to_string(), text("bare")),
            ],
        )
        .unwrap_err();
        assert_eq!(err, KeyedListError::EmptyKey { index: 0 });
    }

    /// PoC-5 相当デモ: `interactive` クレートの list_section（項目 + 削除
    /// ボタン、`data-action="remove_item"`/`data-payload`）と同型の構造を
    /// `keyed_list` で構築できることを固定する（受け入れ条件 3 の証跡）。
    #[test]
    fn poc5_style_dynamic_list_is_expressible_as_keyed_list() {
        let raw_items = ["牛乳を買う".to_string(), "掃除する".to_string()];
        let items: Vec<(String, Node)> = raw_items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let key = i.to_string();
                (
                    key.clone(),
                    li(
                        vec![],
                        vec![
                            text(item.clone()),
                            el(
                                "button",
                                vec![
                                    ("data-action", "remove_item"),
                                    ("data-payload", &key),
                                    ("data-testid", "remove-btn"),
                                ],
                                vec![text("削除")],
                            ),
                        ],
                    ),
                )
            })
            .collect();

        let list = keyed_list("ul", vec![("data-testid", "item-list")], "items", items).unwrap();
        let html = render(&list);

        assert!(html.contains(r#"data-bind-list="items""#));
        assert!(html.contains(r#"data-key="0""#));
        assert!(html.contains(r#"data-key="1""#));
        assert!(html.contains(r#"data-action="remove_item""#));
        assert!(html.contains("牛乳を買う"));
    }

    /// 非影響回帰: `keyed_list` を使わない既存ノード構築の `render()` 出力が
    /// バイト不変であることを固定する（#342 の同旨テストと対をなす）。
    #[test]
    fn existing_node_construction_output_is_unaffected() {
        let tree = ul(
            vec![],
            vec![
                li(vec![], vec![text("item1")]),
                li(vec![], vec![text("item2")]),
            ],
        );
        assert_eq!(render(&tree), "<ul><li>item1</li><li>item2</li></ul>");
    }

    // --- diff_keys（イシュー #1323 で fandhe-frontend-wasm-client から移管。
    // テスト内容は移管元 `crates/wasm-client/src/keyed_diff.rs` と完全同一。
    // 挙動不変・op 発行順不変であることの回帰確認、受け入れ条件 2）。

    fn keys(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// 変化なし: 操作列は空。
    #[test]
    fn diff_keys_returns_empty_ops_when_unchanged() {
        let old = keys(&["a", "b", "c"]);
        let new = keys(&["a", "b", "c"]);
        assert_eq!(diff_keys(&old, &new).unwrap(), Vec::new());
    }

    /// 末尾への追加は Insert 1 件のみ。
    #[test]
    fn diff_keys_detects_append_at_tail() {
        let old = keys(&["a", "b"]);
        let new = keys(&["a", "b", "c"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Insert {
                index: 2,
                key: "c".to_string()
            }]
        );
    }

    /// 先頭への追加は Insert 1 件のみ。
    #[test]
    fn diff_keys_detects_prepend_at_head() {
        let old = keys(&["b", "c"]);
        let new = keys(&["a", "b", "c"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Insert {
                index: 0,
                key: "a".to_string()
            }]
        );
    }

    /// 中間削除は Remove 1 件のみ（受け入れ条件: 無関係ノードへの操作なし）。
    #[test]
    fn diff_keys_detects_middle_removal() {
        let old = keys(&["a", "b", "c"]);
        let new = keys(&["a", "c"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Remove {
                key: "b".to_string()
            }]
        );
    }

    /// 全削除は各キーの Remove のみ。
    #[test]
    fn diff_keys_detects_removal_to_empty() {
        let old = keys(&["a", "b"]);
        let new: Vec<String> = Vec::new();
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![
                KeyedOp::Remove {
                    key: "a".to_string()
                },
                KeyedOp::Remove {
                    key: "b".to_string()
                },
            ]
        );
    }

    /// 空から全追加は各キーの Insert のみ。
    #[test]
    fn diff_keys_detects_insertion_from_empty() {
        let old: Vec<String> = Vec::new();
        let new = keys(&["a", "b"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![
                KeyedOp::Insert {
                    index: 0,
                    key: "a".to_string()
                },
                KeyedOp::Insert {
                    index: 1,
                    key: "b".to_string()
                },
            ]
        );
    }

    /// 隣接 2 件の入れ替えは Move 1 件で表現される（既存ノード参照を保持し
    /// 再生成しないことがフォーカス保持の土台、設計書 §5.3）。
    #[test]
    fn diff_keys_detects_adjacent_swap_as_single_move() {
        let old = keys(&["a", "b"]);
        let new = keys(&["b", "a"]);
        let ops = diff_keys(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![KeyedOp::Move {
                index: 0,
                key: "b".to_string()
            }]
        );
    }

    /// 末尾要素を先頭へ移動。
    #[test]
    fn diff_keys_detects_move_from_tail_to_head() {
        let old = keys(&["a", "b", "c"]);
        let new = keys(&["c", "a", "b"]);
        let ops = diff_keys(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![KeyedOp::Move {
                index: 0,
                key: "c".to_string()
            }]
        );
    }

    /// 削除・挿入・移動が同時に起きる複合ケースでも、無関係キーの操作は
    /// 生成されない。
    #[test]
    fn diff_keys_handles_mixed_remove_insert_move() {
        let old = keys(&["a", "b", "c", "d"]);
        let new = keys(&["d", "a", "e", "c"]);
        let ops = diff_keys(&old, &new).unwrap();
        // "b" は new に存在しないため削除される。
        assert!(ops.contains(&KeyedOp::Remove {
            key: "b".to_string()
        }));
        // "e" は old に存在しない新規キーのため挿入される。
        assert!(ops
            .iter()
            .any(|op| matches!(op, KeyedOp::Insert { key, .. } if key == "e")));
        // "d" は末尾から先頭へ移動する。
        assert!(ops
            .iter()
            .any(|op| matches!(op, KeyedOp::Move { key, .. } if key == "d")));
    }

    /// 重複キーが混入していても panic しない（DOM 改ざん等の異常系に対する
    /// fail-closed 防御、本モジュール doc 参照。旧側は最後の出現のみを
    /// 対象とする非対称な扱いになる理由は [`remove_pass`] の doc 参照）。
    #[test]
    fn diff_keys_does_not_panic_on_duplicate_keys_in_old() {
        let old = keys(&["a", "a", "b"]);
        let new = keys(&["a", "b"]);
        // panic しないことのみを確認する。
        let _ = diff_keys(&old, &new).unwrap();
    }

    /// `old_keys` に発行された [`KeyedOp`] 列を素朴に適用し、結果のキー列
    /// を返す（実 DOM 適用の代わりに `Vec<String>` 上でシミュレートする
    /// テスト専用ヘルパー）。`Remove`/`Move` の `key` ベースの検索は
    /// 「現時点で最初に一致する要素」を対象とする（実 DOM の
    /// `querySelector` 相当の位置ベース照合を模す。`key` だけでは重複時に
    /// 物理ノードを一意に特定できないため、`remove_pass` は除去対象を
    /// 古い出現順に発行し最後の出現だけが残るよう op 列側で辻褄を合わせて
    /// いる。詳細は [`remove_pass`] の doc 参照）。
    fn apply_ops(old_keys: &[String], ops: &[KeyedOp]) -> Vec<String> {
        let mut result: Vec<String> = old_keys.to_vec();
        for op in ops {
            match op {
                KeyedOp::Remove { key } => {
                    if let Some(pos) = result.iter().position(|k| k == key) {
                        result.remove(pos);
                    }
                }
                KeyedOp::Insert { index, key } => {
                    result.insert((*index).min(result.len()), key.clone());
                }
                KeyedOp::Move { index, key } => {
                    if let Some(pos) = result.iter().position(|k| k == key) {
                        result.remove(pos);
                    }
                    result.insert((*index).min(result.len()), key.clone());
                }
                KeyedOp::Update { .. } => {}
            }
        }
        result
    }

    /// 回帰: `old_keys` 側に重複キーが混入していても、発行された操作列を適用した結果が
    /// `new_keys` と厳密に一致する（旧側の重複ノードが残らない）ことを固定する。
    /// `remove_pass` が `new_keys` の集合会員性のみで判定すると、`old_keys = ["a", "a", "b"]` →
    /// `new_keys = ["a", "b"]` で 2 個目の `"a"` に対する Remove が発行されず重複ノードが残る。
    #[test]
    fn diff_keys_duplicate_old_key_is_fully_removed_after_applying_ops() {
        let old = keys(&["a", "a", "b"]);
        let new = keys(&["a", "b"]);

        let ops = diff_keys(&old, &new).unwrap();
        let applied = apply_ops(&old, &ops);

        assert_eq!(
            applied, new,
            "重複キー混入時も操作列適用後は new_keys と厳密に一致するはず（余剰ノードが残ってはならない）"
        );
    }

    /// 回帰: 重複キーが 3 件以上・複数キーにまたがって混入していても、
    /// 操作列適用後は `new_keys` と一致する。
    #[test]
    fn diff_keys_multiple_duplicate_old_keys_are_fully_removed_after_applying_ops() {
        let old = keys(&["a", "a", "a", "b", "b", "c"]);
        let new = keys(&["c", "a", "b"]);

        let ops = diff_keys(&old, &new).unwrap();
        let applied = apply_ops(&old, &ops);

        assert_eq!(applied, new);
    }

    /// 回帰: 重複キーが `working` の途中・末尾に挟まる（先頭以外の位置に最後の出現がある）場合でも、
    /// 「最初の出現を残す」設計だと Remove が `position()` で常に「残って
    /// いる中の最初の一致」＝保持したかったノードそのものを削除してしまい、
    /// 適用結果が `new_keys` と一致しなくなる（`key` のみが `apply_ops` の
    /// 入力である `Vec<String>` 上でも観測できる、実 DOM の node identity
    /// 問題を必要としない再現）。`old=["a","b","a"], new=["a","b"]` は
    /// 「最初の出現を残す」設計だと `ops=[Remove{a}]` を適用して
    /// `["a","b","a"]` → `["b","a"]` となり `new` と一致しない。最後の
    /// 出現を残す現設計では `ops=[Remove{a}, Move{index:0,key:"a"}]` を
    /// 適用して `["a","b","a"]` → (Remove) `["b","a"]` → (Move) `["a","b"]`
    /// となり一致する。
    #[test]
    fn diff_keys_keeps_last_old_occurrence_of_duplicate_key() {
        let old = keys(&["a", "b", "a"]);
        let new = keys(&["a", "b"]);

        let ops = diff_keys(&old, &new).unwrap();
        let applied = apply_ops(&old, &ops);

        assert_eq!(
            applied, new,
            "重複キーの保持対象は最後の出現でなければならない: ops={ops:?}"
        );
    }

    /// 回帰: `new_keys` 側に重複キーが混入していても、2 件目以降に対して [`KeyedOp::Insert`] を
    /// 発行しない（最初の 1 件のみを対象とする fail-closed 契約）。重複を検出せず全要素を走査すると、
    /// `old_keys = ["a"]` → `new_keys = ["a", "a"]` で保持キューが枯渇した 2 個目の `"a"` が
    /// `Insert { index: 1, key: "a" }` として誤って発行され、適用後の DOM に重複ノードが残る。
    #[test]
    fn diff_keys_duplicate_new_key_does_not_emit_insert_for_second_occurrence() {
        let old = keys(&["a"]);
        let new = keys(&["a", "a"]);

        let ops = diff_keys(&old, &new).unwrap();

        assert!(
            !ops.iter()
                .any(|op| matches!(op, KeyedOp::Insert { key, .. } if key == "a")),
            "new_keys 側の重複キーに対して Insert を発行してはならない: {ops:?}"
        );
        let applied = apply_ops(&old, &ops);
        assert_eq!(
            applied,
            vec!["a".to_string()],
            "重複キー混入時は最初の 1 件のみを対象とするため、適用後の結果は重複を含まない"
        );
    }

    /// 回帰: `working` が空（`old_keys` が空）の状態でも `new_keys` 側の
    /// 重複キーは最初の 1 件のみ [`KeyedOp::Insert`] される
    /// （`insert_or_move_pass` の `n == 0` 分岐も同一防御を共有する）。
    #[test]
    fn diff_keys_duplicate_new_key_from_empty_old_inserts_only_once() {
        let old: Vec<String> = vec![];
        let new = keys(&["a", "a", "b"]);

        let ops = diff_keys(&old, &new).unwrap();

        let insert_count_for_a = ops
            .iter()
            .filter(|op| matches!(op, KeyedOp::Insert { key, .. } if key == "a"))
            .count();
        assert_eq!(
            insert_count_for_a, 1,
            "重複キー \"a\" に対する Insert は 1 件のみのはず: {ops:?}"
        );
    }

    /// 回帰（`n == 0` 分岐の index 補正）: `old_keys` が空のまま `new_keys` 側に重複キーが挟まると、
    /// スキップした重複分だけ後続 Insert の `index` に「隙間」が残って
    /// はならない。`insert_or_move_pass_from_empty_old_normalizes_index`
    /// と同じ契約を `n == 0` 分岐（`old_keys` が空）側で固定する。
    /// `apply_ops` は `index` を `result.len()` へ `.min()` でクランプする
    /// ため、この index ずれは `Insert` の個数・キーだけを見るテストでは
    /// 検知できず op の `index` フィールドを直接検証する必要がある。
    #[test]
    fn diff_keys_duplicate_new_key_from_empty_old_normalizes_index() {
        let old: Vec<String> = vec![];
        let new = keys(&["a", "a", "c", "b"]);

        let ops = diff_keys(&old, &new).unwrap();

        assert_eq!(
            ops,
            vec![
                KeyedOp::Insert {
                    index: 0,
                    key: "a".to_string(),
                },
                KeyedOp::Insert {
                    index: 1,
                    key: "c".to_string(),
                },
                KeyedOp::Insert {
                    index: 2,
                    key: "b".to_string(),
                },
            ],
            "重複でスキップした要素の分だけ後続 Insert の index を詰めるはず: {ops:?}"
        );

        let applied = apply_ops(&old, &ops);
        assert_eq!(applied, keys(&["a", "c", "b"]));
    }

    /// 回帰: `new_keys` 側の重複キーをスキップした際に後続 Insert/Move の `index` がずれない
    /// （`n > 0` 側）ことを固定する。`old=["b"], new=["a","a","c","b"]` は、`index` を生の走査位置の
    /// まま使うと `c` が `index: 2` として発行され、適用結果が `["a","b","c"]` になってしまう
    /// （正しくは `["a","c","b"]`）。
    #[test]
    fn diff_keys_duplicate_new_key_normalizes_index_of_later_inserts() {
        let old = keys(&["b"]);
        let new = keys(&["a", "a", "c", "b"]);

        let ops = diff_keys(&old, &new).unwrap();
        let applied = apply_ops(&old, &ops);

        // new_keys 側の重複は最初の 1 件のみを対象とする fail-closed
        // 契約のため、適用結果は new から 2 個目の "a" を除いた重複除去後
        // の並びと一致する（"a" の 2 個目は Insert 自体が発行されない）。
        assert_eq!(
            applied,
            keys(&["a", "c", "b"]),
            "重複でスキップした要素の分だけ後続 Insert/Move の index を詰めるはず: ops={ops:?}"
        );
    }

    /// 回帰: `new_keys` 側に重複キーが 3 件以上混入していても panic せず、
    /// 最初の 1 件のみが処理対象となる。
    #[test]
    fn diff_keys_does_not_panic_on_duplicate_keys_in_new() {
        let old = keys(&["a", "b"]);
        let new = keys(&["a", "a", "a", "b"]);
        // panic しないことに加え、重複分に Insert が発行されないことも確認する。
        let ops = diff_keys(&old, &new).unwrap();
        let insert_count_for_a = ops
            .iter()
            .filter(|op| matches!(op, KeyedOp::Insert { key, .. } if key == "a"))
            .count();
        assert_eq!(
            insert_count_for_a, 0,
            "\"a\" は old にも存在するため Insert 自体が不要: {ops:?}"
        );
    }

    // --- 大規模ケースの op 数を契約化する。`diff_keys` 自体は O(n) だが、発行する op 数が想定外に
    // 膨らむと DOM 適用側の操作コスト（sibling 走査）も連動して膨らむため、diff 層で上限を固定する。

    /// 空 → N 行（N=1,000）: Insert がちょうど N 件、index は 0..N の昇順で
    /// 1 つも欠けない（余分な Remove/Move が発生しないこと）。
    #[test]
    fn diff_keys_from_empty_to_n_rows_emits_exactly_n_inserts_in_order() {
        const N: usize = 1_000;
        let old: Vec<String> = Vec::new();
        let new: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();

        let ops = diff_keys(&old, &new).unwrap();

        assert_eq!(ops.len(), N, "空 → N 行は Insert ちょうど N 件のみのはず");
        for (i, op) in ops.iter().enumerate() {
            assert_eq!(
                op,
                &KeyedOp::Insert {
                    index: i,
                    key: format!("k{i}"),
                },
                "Insert の index は 0..N の昇順で欠けないはず"
            );
        }
    }

    /// 既存 N 行の先頭へ 1 件挿入: op はちょうど 1 件（Insert index=0）の
    /// みで、既存 N 件への無関係な Remove/Move は発生しない。
    #[test]
    fn diff_keys_prepend_one_to_n_rows_emits_exactly_one_insert() {
        const N: usize = 1_000;
        let old: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        let mut new: Vec<String> = vec!["new".to_string()];
        new.extend(old.iter().cloned());

        let ops = diff_keys(&old, &new).unwrap();

        assert_eq!(
            ops,
            vec![KeyedOp::Insert {
                index: 0,
                key: "new".to_string(),
            }]
        );
    }

    /// 既存 N 行の末尾へ 1 件挿入: op はちょうど 1 件（Insert index=N）の
    /// みで、既存 N 件への無関係な Remove/Move は発生しない。
    #[test]
    fn diff_keys_append_one_to_n_rows_emits_exactly_one_insert() {
        const N: usize = 1_000;
        let old: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        let mut new: Vec<String> = old.clone();
        new.push("new".to_string());

        let ops = diff_keys(&old, &new).unwrap();

        assert_eq!(
            ops,
            vec![KeyedOp::Insert {
                index: N,
                key: "new".to_string(),
            }]
        );
    }

    /// 完全逆順（reverse）: 全件が同じ集合のまま並びだけが反転するケース。
    /// Remove/Insert は 1 件も発生せず、Move が高々 N-1 件で収まる
    /// （全 N 件が Move になるとは限らない実装だが、上限として N-1 を
    /// 固定し「N 件超の異常な op 数」の再発を検知する）。
    #[test]
    fn diff_keys_full_reverse_emits_only_moves_within_n_minus_one() {
        const N: usize = 1_000;
        let old: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        let new: Vec<String> = old.iter().rev().cloned().collect();

        let ops = diff_keys(&old, &new).unwrap();

        assert!(
            ops.iter().all(|op| matches!(op, KeyedOp::Move { .. })),
            "完全逆順は Remove/Insert を発生させず Move のみのはず"
        );
        assert!(
            ops.len() < N,
            "Move の件数は N-1 件以内のはず（実測: {}）",
            ops.len()
        );
    }

    /// 固定シード LCG（線形合同法）による決定的シャッフル
    /// （Fisher–Yates）。乱数・時刻・環境に依存する `rand` クレート等は
    /// 使わず標準ライブラリのみで完結させる（REQ-3: 外部依存追加ゼロ）。
    fn lcg_shuffle(items: &mut [String], seed: u64) {
        let mut state = seed;
        let mut next = move || {
            // Numerical Recipes の定数（決定的であれば具体的な定数の由来は
            // 問わない用途。テストの再現性のみが目的）。
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state
        };
        for i in (1..items.len()).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            items.swap(i, j);
        }
    }

    /// 固定シード LCG によるシャッフル（N=1,000）: 集合は変化しないため
    /// Remove/Insert は発生せず、Move の件数は N-1 件を超えない
    /// （O(n²) 再発検知: op 数自体が線形の上限に収まることを固定する）。
    #[test]
    fn diff_keys_deterministic_shuffle_emits_only_moves_within_n_minus_one() {
        const N: usize = 1_000;
        let old: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        let mut new = old.clone();
        lcg_shuffle(&mut new, 0x1318_1318_1318_1318);

        let ops = diff_keys(&old, &new).unwrap();

        assert!(
            ops.iter().all(|op| matches!(op, KeyedOp::Move { .. })),
            "同一集合のシャッフルは Remove/Insert を発生させず Move のみのはず"
        );
        assert!(
            ops.len() < N,
            "Move の件数は N-1 件以内のはず（実測: {}）",
            ops.len()
        );
    }

    // --- diff_keyed_items（イシュー #1323 新設: 内容比較付き diff）。

    fn item(key: &str, text_content: &str) -> (String, Node) {
        (key.to_string(), el("li", vec![], vec![text(text_content)]))
    }

    /// 同一キー内容変更のみ: Update がちょうど 1 件発行される。
    #[test]
    fn diff_keyed_items_detects_content_only_change_as_single_update() {
        let old = vec![item("a", "old")];
        let new = vec![item("a", "new")];

        assert_eq!(
            diff_keyed_items(&old, &new).unwrap(),
            vec![KeyedOp::Update {
                key: "a".to_string()
            }]
        );
    }

    /// 新旧完全一致: op ゼロ件（大規模 N=1,000 でも成立）。
    #[test]
    fn diff_keyed_items_emits_no_ops_when_fully_unchanged() {
        let old: Vec<(String, Node)> = (0..1_000).map(|i| item(&format!("k{i}"), "v")).collect();
        let new = old.clone();

        assert_eq!(diff_keyed_items(&old, &new).unwrap(), Vec::new());
    }

    /// 混在ケース: 削除 + 新規挿入 + 移動かつ内容変更。無関係キーへの余分な
    /// op が発生せず、パス順（Remove 群 → Insert/Move 群 → Update 群）が
    /// 固定される。
    #[test]
    fn diff_keyed_items_handles_mixed_remove_insert_move_and_update() {
        let old = vec![item("a", "a-v"), item("b", "b-v"), item("c", "c-v")];
        // b は削除される。c は先頭へ移動しつつ内容変更。d は新規挿入。
        let new = vec![item("c", "c-v2"), item("a", "a-v"), item("d", "d-v")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![
                KeyedOp::Remove {
                    key: "b".to_string()
                },
                KeyedOp::Move {
                    index: 0,
                    key: "c".to_string()
                },
                KeyedOp::Insert {
                    index: 2,
                    key: "d".to_string()
                },
                KeyedOp::Update {
                    key: "c".to_string()
                },
            ]
        );
    }

    /// 設計書 §3.4 正準例: a は位置のみ変更・b は位置と内容変更。
    #[test]
    fn diff_keyed_items_canonical_example_from_design_doc() {
        let old = vec![item("a", "a-v"), item("b", "b-old")];
        let new = vec![item("b", "b-new"), item("a", "a-v")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![
                KeyedOp::Move {
                    index: 0,
                    key: "b".to_string()
                },
                KeyedOp::Update {
                    key: "b".to_string()
                },
            ]
        );
    }

    /// Move 対象なしで両キーとも内容変更: Update が new_items 順で 2 件。
    #[test]
    fn diff_keyed_items_emits_updates_in_new_items_order_without_move() {
        let old = vec![item("a", "a-old"), item("b", "b-old")];
        let new = vec![item("a", "a-new"), item("b", "b-new")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![
                KeyedOp::Update {
                    key: "a".to_string()
                },
                KeyedOp::Update {
                    key: "b".to_string()
                },
            ]
        );
    }

    /// 保持キーが Move のみ（内容一致）: Update は発行されない。
    #[test]
    fn diff_keyed_items_does_not_emit_update_for_move_only_change() {
        let old = vec![item("a", "v"), item("b", "v")];
        let new = vec![item("b", "v"), item("a", "v")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![KeyedOp::Move {
                index: 0,
                key: "b".to_string()
            }]
        );
    }

    /// Insert された新規キーには Update が発行されない（old 側に存在しない
    /// ため比較対象そのものがない）。
    #[test]
    fn diff_keyed_items_does_not_emit_update_for_newly_inserted_key() {
        let old = vec![item("a", "v")];
        let new = vec![item("a", "v"), item("b", "v")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![KeyedOp::Insert {
                index: 1,
                key: "b".to_string()
            }]
        );
    }

    /// 重複キー混入（old 側）でも panic しない（fail-closed 防御の継承）。
    #[test]
    fn diff_keyed_items_does_not_panic_on_duplicate_keys_in_old() {
        let old = vec![item("a", "v1"), item("a", "v2"), item("b", "v")];
        let new = vec![item("a", "v3"), item("b", "v")];

        // panic しないことのみを確認する（重複時の正確な操作列は未規定）。
        let _ = diff_keyed_items(&old, &new).unwrap();
    }

    /// 回帰: `old_items` 側にキーが
    /// 重複していても、保持される（`working` に残る）のは最後の出現
    /// であるため、Update 判定の比較対象（`old_by_key`）も同じ「最後の
    /// 出現」の内容でなければならない。`old=[("a",v1),("a",v2)],
    /// new=[("a",v1)]` は、最初の出現（v1）と比較する設計だと新旧が
    /// 一致していると誤判定して `Update` を発行せず、`Remove` で v1 が
    /// 消えて実際には残る v2 が古い内容のまま放置される。最後の出現
    /// （v2）と正しく比較する現設計では、`Remove` で v1 が消えたあと
    /// 残る v2 の内容が `new` の要求する v1 と食い違うため `Update` が
    /// 発行される。
    #[test]
    fn diff_keyed_items_compares_last_old_occurrence_for_update_detection() {
        let old = vec![item("a", "v1"), item("a", "v2")];
        let new = vec![item("a", "v1")];

        let ops = diff_keyed_items(&old, &new).unwrap();

        assert_eq!(
            ops,
            vec![
                KeyedOp::Remove {
                    key: "a".to_string()
                },
                KeyedOp::Update {
                    key: "a".to_string()
                },
            ],
            "保持される最後の出現（v2）が new の要求する内容（v1）と \
             食い違うため Update が必要: {ops:?}"
        );
    }

    /// 重複キー混入（new 側）でも panic しない（対称的な fail-closed 防御）。
    #[test]
    fn diff_keyed_items_does_not_panic_on_duplicate_keys_in_new() {
        let old = vec![item("a", "v")];
        let new = vec![item("a", "v1"), item("a", "v2")];

        let _ = diff_keyed_items(&old, &new).unwrap();
    }

    /// 構造的固定: 内容全一致時、`diff_keys`（キー列のみ）と
    /// `diff_keyed_items`（内容比較つき）の op 列は一致する（第 1・2 パス
    /// 共有の回帰確認）。
    #[test]
    fn diff_keys_and_diff_keyed_items_agree_when_content_is_unchanged() {
        let old_items = vec![item("a", "v"), item("b", "v"), item("c", "v")];
        let new_items = vec![item("c", "v"), item("a", "v"), item("d", "v")];

        let old_keys: Vec<String> = old_items.iter().map(|(k, _)| k.clone()).collect();
        let new_keys: Vec<String> = new_items.iter().map(|(k, _)| k.clone()).collect();

        assert_eq!(
            diff_keys(&old_keys, &new_keys).unwrap(),
            diff_keyed_items(&old_items, &new_items).unwrap(),
        );
    }

    /// 異常系: `diff_keys` は
    /// `keyed_list` を経由しない生のキー列を直接受け取れる公開 API のため、
    /// `old_keys`/`new_keys` いずれかの要素数が [`MAX_KEYED_LIST_ITEMS`] を
    /// 超えると `HashMap`/`HashSet` を構築せず TooManyItems で拒否される
    /// （`keyed_list` 側の上限を経由しない直接投入をここで塞ぐ）。
    #[test]
    fn diff_keys_rejects_too_many_new_keys() {
        let old: Vec<String> = Vec::new();
        let new: Vec<String> = (0..=MAX_KEYED_LIST_ITEMS)
            .map(|i| format!("k{i}"))
            .collect();
        let count = new.len();
        let err = diff_keys(&old, &new).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 異常系（同上）: `old_keys` 側の要素数超過も同じ上限で拒否される
    /// （`new_keys` 側のみを検査する非対称な実装になっていないことの固定）。
    #[test]
    fn diff_keys_rejects_too_many_old_keys() {
        let old: Vec<String> = (0..=MAX_KEYED_LIST_ITEMS)
            .map(|i| format!("k{i}"))
            .collect();
        let new: Vec<String> = Vec::new();
        let count = old.len();
        let err = diff_keys(&old, &new).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 異常系（同上）: 項目数は少なくてもキー文字列の合計バイト数が
    /// [`MAX_KEYED_LIST_KEY_BYTES`] を超えると KeyBytesExceeded で拒否
    /// される（`keyed_list` の `key_bytes_exceeded_is_rejected` と対称）。
    #[test]
    fn diff_keys_rejects_key_bytes_exceeded() {
        let huge_key = "k".repeat(MAX_KEYED_LIST_KEY_BYTES + 1);
        let total_bytes = huge_key.len();
        let old: Vec<String> = Vec::new();
        let new: Vec<String> = vec![huge_key];
        let err = diff_keys(&old, &new).unwrap_err();
        assert_eq!(err, KeyedListError::KeyBytesExceeded { total_bytes });
    }

    /// 異常系: `diff_keyed_items`
    /// も同じ上限ゲートを `old_items`/`new_items` それぞれへ適用する
    /// （`diff_keys` と対称の回帰確認）。
    #[test]
    fn diff_keyed_items_rejects_too_many_new_items() {
        let old: Vec<(String, Node)> = Vec::new();
        let new: Vec<(String, Node)> = (0..=MAX_KEYED_LIST_ITEMS)
            .map(|i| (format!("k{i}"), el("li", vec![], vec![])))
            .collect();
        let count = new.len();
        let err = diff_keyed_items(&old, &new).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 異常系（同上）: `old_items` 側の要素数超過も同じ上限で拒否される。
    #[test]
    fn diff_keyed_items_rejects_too_many_old_items() {
        let old: Vec<(String, Node)> = (0..=MAX_KEYED_LIST_ITEMS)
            .map(|i| (format!("k{i}"), el("li", vec![], vec![])))
            .collect();
        let new: Vec<(String, Node)> = Vec::new();
        let count = old.len();
        let err = diff_keyed_items(&old, &new).unwrap_err();
        assert_eq!(err, KeyedListError::TooManyItems { count });
    }

    /// 正常系（境界値）: `old_keys`/`new_keys` ともちょうど
    /// [`MAX_KEYED_LIST_ITEMS`] 件なら拒否されない（`diff_keys` 版の
    /// `item_count_at_the_limit_is_accepted` 相当）。
    #[test]
    fn diff_keys_item_count_at_the_limit_is_accepted() {
        let old: Vec<String> = (0..MAX_KEYED_LIST_ITEMS).map(|i| format!("k{i}")).collect();
        let new: Vec<String> = old.clone();
        assert!(diff_keys(&old, &new).is_ok());
    }

    // --- 前段スキップ（共通接頭辞・接尾辞トリム、イシュー #1376）。

    /// [`diff_keys`] の全域スローパスを直接呼び出す（前段スキップを経由
    /// しないリファレンス実装）。等価性テスト
    /// （[`diff_keys_fast_path_matches_slow_path_reference_for_all_duplicate_free_pairs`]
    /// 等）が「トリム適用時の出力」と比較する基準として使う。
    fn diff_keys_slow_path_reference(
        old_keys: &[String],
        new_keys: &[String],
    ) -> Result<Vec<KeyedOp>, KeyedListError> {
        let mut ops = Vec::new();
        let working = remove_pass(old_keys, new_keys, &mut ops)?;
        insert_or_move_pass(working, new_keys, &mut ops, 0)?;
        Ok(ops)
    }

    /// 性質テスト: 接頭辞・接尾辞を共有した中間区間のみの変化は、中間
    /// 区間ぶんの Remove/Insert のみを発行する（イシュー #1376 実装方針の
    /// 中核ケース）。
    #[test]
    fn diff_keys_trims_shared_prefix_and_suffix_around_middle_change() {
        let old = keys(&["a", "b", "c", "d", "e"]);
        let new = keys(&["a", "b", "x", "d", "e"]);

        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![
                KeyedOp::Remove {
                    key: "c".to_string()
                },
                KeyedOp::Insert {
                    index: 2,
                    key: "x".to_string()
                },
            ]
        );
    }

    /// 性質テスト: 中間区間内での Move も、共有端の外側（接頭辞・接尾辞）
    /// には一切 op を発行しない。
    #[test]
    fn diff_keys_trims_shared_ends_around_middle_move() {
        let old = keys(&["a", "b", "c", "d", "e"]);
        let new = keys(&["a", "d", "c", "b", "e"]);

        let ops = diff_keys(&old, &new).unwrap();
        // 共有端（先頭 "a"・末尾 "e"）に対する op は存在しない。
        assert!(ops
            .iter()
            .all(|op| !matches!(op, KeyedOp::Remove { key } | KeyedOp::Insert { key, .. } | KeyedOp::Move { key, .. } if key == "a" || key == "e")));
        // 適用結果は new と一致する（apply_ops は本モジュール tests 内の
        // 既存ヘルパー）。
        assert_eq!(apply_ops(&old, &ops), new);
    }

    /// 性質テスト: 先頭削除は Remove 1 件のみ（接尾辞側全体が共有端として
    /// スキップされる）。
    #[test]
    fn diff_keys_trims_removal_at_head() {
        let old = keys(&["a", "b", "c"]);
        let new = keys(&["b", "c"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Remove {
                key: "a".to_string()
            }]
        );
    }

    /// 性質テスト: 末尾削除は Remove 1 件のみ。
    #[test]
    fn diff_keys_trims_removal_at_tail() {
        let old = keys(&["a", "b", "c"]);
        let new = keys(&["a", "b"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Remove {
                key: "c".to_string()
            }]
        );
    }

    /// 境界値: `p + s` が `min(old.len(), new.len())` にちょうどクランプ
    /// される（接頭辞・接尾辞の走査範囲が重ならないことの回帰確認）。
    /// `old=["a","b"], new=["a","x","b"]` は接頭辞 "a" 1 件・接尾辞 "b"
    /// 1 件が候補だが、`old.len()=2` のため合計は 2 件に留まり、
    /// 中間区間は old 側が空・new 側が `["x"]` になる。
    #[test]
    fn diff_keys_trim_bounds_clamp_at_shorter_length() {
        let old = keys(&["a", "b"]);
        let new = keys(&["a", "x", "b"]);
        assert_eq!(
            diff_keys(&old, &new).unwrap(),
            vec![KeyedOp::Insert {
                index: 1,
                key: "x".to_string()
            }]
        );
    }

    /// 等価性テスト（イシュー #1376）: 重複キーを含まないランダムな
    /// キー列ペアについて、前段スキップ適用時の出力（[`diff_keys`]）が
    /// 全域スローパス（[`diff_keys_slow_path_reference`]）の出力と
    /// 完全一致する。固定シード LCG シャッフル（[`lcg_shuffle`]）で複数
    /// パターンの新旧キー列を決定的に生成する。
    #[test]
    fn diff_keys_fast_path_matches_slow_path_reference_for_shuffled_pairs() {
        const N: usize = 200;
        let base: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();

        for seed in [
            0x1318_1318_1318_1318,
            0x0000_0000_0000_0001,
            0xDEAD_BEEF_CAFE_F00D,
            0x1234_5678_9abc_def0,
        ] {
            let old = base.clone();
            let mut new = base.clone();
            lcg_shuffle(&mut new, seed);

            let fast = diff_keys(&old, &new).unwrap();
            let slow = diff_keys_slow_path_reference(&old, &new).unwrap();
            assert_eq!(fast, slow, "seed={seed:#x}");
            assert_eq!(apply_ops(&old, &fast), new, "seed={seed:#x}");
        }
    }

    /// 網羅テスト（イシュー #1376）: 小アルファベット（3 記号・長さ ≤ 4）
    /// の全 old/new 組み合わせについて、`diff_keys` が panic しないこと、
    /// および重複キーを含まないペアでは前段スキップ適用時の出力が全域
    /// スローパスの出力と完全一致することを固定する。重複キーを含む
    /// ペアは（本関数 doc の安全性検証ゲートにより）常に全域スローパスへ
    /// フォールバックするため `diff_keys` 自身が両者の等価性を保証する
    /// （素朴な実装ではなく、フォールバック分岐そのものの健全性を検査
    /// する）。
    #[test]
    fn diff_keys_exhaustive_small_alphabet_sweep() {
        let all_sequences = small_alphabet_key_sequences();

        for old in &all_sequences {
            for new in &all_sequences {
                let fast = diff_keys(old, new).unwrap();
                let slow = diff_keys_slow_path_reference(old, new).unwrap();
                assert_eq!(fast, slow, "old={old:?}, new={new:?}");
            }
        }
    }

    /// 小アルファベット（3 記号・長さ ≤ 4）の全キー列を列挙する
    /// （[`diff_keys_exhaustive_small_alphabet_sweep`]/
    /// [`diff_keyed_items_exhaustive_small_alphabet_sweep`] が共有する
    /// 生成ロジック）。空列 1 件 + 各長さ（1〜4）ぶんの `3^len` 件、
    /// 合計 121 件を返す。
    fn small_alphabet_key_sequences() -> Vec<Vec<String>> {
        let alphabet = ["a", "b", "c"];
        let mut all_sequences: Vec<Vec<String>> = vec![Vec::new()];
        // `frontier` は「直前の反復で生成した、ちょうど 1 つ短い長さの
        // 列」だけを保持する。`all_sequences` 全体を毎回再走査すると
        // 既に生成済みの短い列を繰り返し拡張してしまい、意図しない重複
        // （かつ長さ 4 超への拡張）を生む。
        let mut frontier: Vec<Vec<String>> = vec![Vec::new()];
        for _ in 0..4 {
            let mut next = Vec::new();
            for seq in &frontier {
                for &symbol in &alphabet {
                    let mut extended = seq.clone();
                    extended.push(symbol.to_string());
                    next.push(extended);
                }
            }
            all_sequences.extend(next.iter().cloned());
            frontier = next;
        }
        all_sequences
    }

    #[test]
    fn has_duplicate_keys_detects_duplicates_anywhere() {
        let dup = |ks: &[&str]| has_duplicate_keys(ks.iter().copied());
        assert!(!dup(&[]));
        assert!(!dup(&["a"]));
        assert!(!dup(&["a", "b", "c"]));
        assert!(dup(&["a", "a", "b"]));
        assert!(dup(&["a", "b", "c", "a"]));
        let many: Vec<String> = (0..4096).map(|i| format!("k{i}")).collect();
        let mut refs: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(!has_duplicate_keys(refs.iter().copied()));
        refs.push("k0");
        assert!(has_duplicate_keys(refs.iter().copied()));
    }

    /// 一次ハッシュ衝突は中身が異なっても安全側（`true`）に倒す。
    #[test]
    fn has_duplicate_keys_with_treats_hash_collision_as_duplicate() {
        use std::hash::BuildHasherDefault;
        #[derive(Default)]
        struct Constant;
        impl std::hash::Hasher for Constant {
            fn finish(&self) -> u64 {
                7
            }
            fn write(&mut self, _: &[u8]) {}
        }
        let h = BuildHasherDefault::<Constant>::default();
        assert!(has_duplicate_keys_with(["x", "y"].into_iter(), h.clone()));
        assert!(!has_duplicate_keys_with(["x"].into_iter(), h));
    }

    /// map 非構築テスト（受け入れ条件 2、イシュー #1376）: キー列が
    /// 完全一致（内容変更なし）の場合、`diff_keys` は
    /// `FxStrMap`/`FxStrSet` を 1 回も構築しない
    /// （[`crate::fx_hash::build_counter`] で計測）。
    #[test]
    fn diff_keys_builds_no_hash_tables_when_keys_unchanged() {
        let old = keys(&["a", "b", "c", "d", "e"]);
        let new = old.clone();

        crate::fx_hash::build_counter::reset();
        let ops = diff_keys(&old, &new).unwrap();
        assert_eq!(ops, Vec::new());
        assert_eq!(
            crate::fx_hash::build_counter::get(),
            0,
            "キー列不変ケースでは FxStrMap/FxStrSet を一切構築しないはず"
        );
    }

    /// map 非構築テスト（受け入れ条件 2 の健全性確認）: シャッフル済み
    /// （大規模な並べ替え）キー列では、前段スキップの中間区間 diff が
    /// `FxStrMap`/`FxStrSet` を構築する（カウンタ自体が実際に増分する
    /// ことの回帰確認。常に 0 を返す壊れたカウンタの見逃しを防ぐ）。
    #[test]
    fn diff_keys_builds_hash_tables_when_keys_are_shuffled() {
        const N: usize = 50;
        let old: Vec<String> = (0..N).map(|i| format!("k{i}")).collect();
        let mut new = old.clone();
        lcg_shuffle(&mut new, 0x1318_1318_1318_1318);

        crate::fx_hash::build_counter::reset();
        let _ = diff_keys(&old, &new).unwrap();
        assert!(
            crate::fx_hash::build_counter::get() > 0,
            "シャッフル済みキー列では FxStrMap/FxStrSet が構築されるはず"
        );
    }

    /// Update 判定テスト（イシュー #1376 の明示要件）: キー列が完全一致
    /// していても、内容（`Node`）が変化した位置には `Update` が発行される
    /// （スキップは「map 構築と移動判定」のみに限られ、内容比較は
    /// スキップしないことの回帰確認）。
    #[test]
    fn diff_keyed_items_emits_update_for_content_change_when_keys_unchanged() {
        let old = vec![item("a", "a1"), item("b", "b-old"), item("c", "c1")];
        let new = vec![item("a", "a1"), item("b", "b-new"), item("c", "c1")];

        assert_eq!(
            diff_keyed_items(&old, &new).unwrap(),
            vec![KeyedOp::Update {
                key: "b".to_string()
            }]
        );
    }

    /// Update 判定テスト: 前段スキップが適用される（先頭・末尾が共有端）
    /// ケースでも、共有端そのものの内容変更は Update として検出される
    /// （スキップ区間は「構造 op なし」を意味するのみで「内容比較なし」
    /// ではないことの回帰確認）。op 列は「構造 op（中間区間） → Update
    /// （接頭辞 → 中間 → 接尾辞の new_items 順）」という契約どおりの
    /// 完全な列を `assert_eq!` で固定する（`contains` ベースの旧アサート
    /// では順序違反・重複発行・余剰 op を見逃すため、イシュー #1376
    /// advisor 指摘を受けて厳格化）。
    #[test]
    fn diff_keyed_items_detects_update_within_trimmed_prefix_and_suffix() {
        let old = vec![item("a", "a-old"), item("b", "b"), item("c", "c-old")];
        // b は削除される（中間区間の構造変化）。a（接頭辞）・c（接尾辞）は
        // キー位置こそ保持されるが内容が変わっている。
        let new = vec![item("a", "a-new"), item("c", "c-new")];

        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![
                KeyedOp::Remove {
                    key: "b".to_string()
                },
                KeyedOp::Update {
                    key: "a".to_string()
                },
                KeyedOp::Update {
                    key: "c".to_string()
                },
            ]
        );
    }

    /// 契約差分固定テスト（イシュー #1376）: `diff_keys`/`diff_keyed_items`
    /// は前段スキップの安全性検証ゲート（[`has_duplicate_keys`]、
    /// old/new それぞれの内部に重複キーがないことを要求）により、
    /// 重複キーが混入した入力では常に全域スローパスへフォールバックする
    /// （既存の重複キー回帰テスト群が固定する op 列・
    /// `apply_ops` 適用結果が `dedup(new)` と一致する契約は、前段スキップ
    /// 導入後も一切変化しない）。この事実そのものを、完全一致かつ重複
    /// ありという「素朴なゲートなら見逃しやすい」境界ケースで固定する:
    /// old=new=["a","a","b"]（内容も完全一致）でも、`remove_pass` の
    /// 自己修復（最後の出現のみ保持）により最初の "a" への `Remove` が
    /// 発行される（前段スキップの完全一致ショートカットは重複なし
    /// 入力のみに限定されることの回帰確認、本モジュール `diff_keys`
    /// doc「前段スキップ」節参照）。
    #[test]
    fn diff_keys_full_match_with_duplicate_keys_still_self_repairs() {
        let old = keys(&["a", "a", "b"]);
        let new = old.clone();

        let ops = diff_keys(&old, &new).unwrap();
        assert_eq!(
            ops,
            vec![KeyedOp::Remove {
                key: "a".to_string()
            }],
            "完全一致でも重複キーがあれば自己修復 Remove が発行されるはず"
        );
        assert_eq!(apply_ops(&old, &ops), keys(&["a", "b"]));
    }

    /// 契約差分固定テスト（advisor 指摘の反例、イシュー #1376）:
    /// 重複キーが前段スキップの共有端（接頭辞）にのみ閉じており、中間
    /// 区間には現れない入力
    /// （`old=["a","a","c"], new=["a","a","d"]`）でも、
    /// `has_duplicate_keys` による全域スローパスへのフォールバックにより
    /// 適用結果が `dedup(new)`（`["a","d"]`）と一致する。素朴な「共有端
    /// キーが中間区間のキー集合に含まれるか」だけを見るゲートでは
    /// このケースを見逃し、適用結果が `["a","a","d"]`
    /// （`dedup(new)` と不一致）になってしまう。
    #[test]
    fn diff_keys_duplicate_confined_to_skip_region_still_falls_back_to_slow_path() {
        let old = keys(&["a", "a", "c"]);
        let new = keys(&["a", "a", "d"]);

        let ops = diff_keys(&old, &new).unwrap();
        let applied = apply_ops(&old, &ops);
        assert_eq!(
            applied,
            keys(&["a", "d"]),
            "重複キーが接頭辞に閉じていても dedup(new) と一致するはず"
        );
    }

    // --- diff_keyed_items の前段スキップ等価性検証（イシュー #1376、
    // advisor 指摘: diff_keys 側の等価性テストのみでは `diff_keyed_items`
    // 固有の Update 発行（接頭辞 → 中間 → 接尾辞の 3 段合成）を検証
    // できないため、同型のリファレンス実装 + 全数スイープを追加する）。

    /// [`diff_keyed_items`] の全域スローパスを直接呼び出す（前段スキップを
    /// 経由しないリファレンス実装。関数本体はフォールバック分岐と
    /// 完全に同一）。
    fn diff_keyed_items_slow_path_reference(
        old_items: &[(String, Node)],
        new_items: &[(String, Node)],
    ) -> Result<Vec<KeyedOp>, KeyedListError> {
        let old_keys: Vec<String> = old_items.iter().map(|(k, _)| k.clone()).collect();
        let new_keys: Vec<String> = new_items.iter().map(|(k, _)| k.clone()).collect();

        let mut ops = Vec::new();
        let working = remove_pass(&old_keys, &new_keys, &mut ops)?;
        insert_or_move_pass(working, &new_keys, &mut ops, 0)?;

        let mut old_by_key: crate::fx_hash::FxStrMap<'_, &Node> =
            crate::fx_hash::FxStrMap::with_capacity(old_items.len());
        for (key, node) in old_items {
            old_by_key.insert(key.as_str(), node)?;
        }

        let mut seen_new_keys: crate::fx_hash::FxStrSet<'_> =
            crate::fx_hash::FxStrSet::with_capacity(new_items.len());
        for (key, new_node) in new_items {
            if !seen_new_keys.insert(key.as_str())? {
                continue;
            }
            if let Some(old_node) = old_by_key.get(key.as_str())? {
                if *old_node != new_node {
                    ops.push(KeyedOp::Update { key: key.clone() });
                }
            }
        }

        Ok(ops)
    }

    /// `seq` から `(キー, Node)` 列を構築する。`mutate_key` と一致するキーは
    /// 内容（テキスト）を変化させ、それ以外はキーそのものを内容とする
    /// （新旧で `mutate_key` を変えることで、位置（接頭辞/中間/接尾辞）に
    /// 関わらず Update が実際に発火するケースをスイープへ含める）。
    fn build_items_with_mutation(seq: &[String], mutate_key: &str) -> Vec<(String, Node)> {
        seq.iter()
            .map(|k| {
                let content = if k == mutate_key {
                    format!("{k}-mutated")
                } else {
                    k.clone()
                };
                item(k, &content)
            })
            .collect()
    }

    /// 網羅テスト（イシュー #1376、advisor 指摘対応）: 小アルファベット
    /// （3 記号・長さ ≤ 4）の全 old/new 組み合わせ × 変異キー（"a"/"b"/"c"/
    /// 変異なし）について、`diff_keyed_items`（前段スキップ適用）の出力が
    /// 全域スローパス（[`diff_keyed_items_slow_path_reference`]）の出力と
    /// 完全一致することを固定する。重複キーを含むペアも
    /// `diff_keyed_items` 自身が内部でフォールバックするため、除外せず
    /// 全ペアを対象にする。
    #[test]
    fn diff_keyed_items_exhaustive_small_alphabet_sweep() {
        let all_sequences = small_alphabet_key_sequences();

        for old_seq in &all_sequences {
            for new_seq in &all_sequences {
                for mutate_key in ["", "a", "b", "c"] {
                    let old_items = build_items_with_mutation(old_seq, "");
                    let new_items = build_items_with_mutation(new_seq, mutate_key);

                    let fast = diff_keyed_items(&old_items, &new_items).unwrap();
                    let slow =
                        diff_keyed_items_slow_path_reference(&old_items, &new_items).unwrap();
                    assert_eq!(
                        fast, slow,
                        "old={old_seq:?}, new={new_seq:?}, mutate_key={mutate_key:?}"
                    );
                }
            }
        }
    }

    /// map 非構築テスト（受け入れ条件 2、イシュー #1376、advisor 指摘対応）:
    /// `diff_keys` 版（[`diff_keys_builds_no_hash_tables_when_keys_unchanged`]）
    /// と対になる `diff_keyed_items` 版。キー列・内容ともに完全一致の場合、
    /// `diff_keyed_items` は `FxStrMap`/`FxStrSet` を 1 回も構築しない
    /// （完全一致ブランチが位置ベースの直接比較のみで完結することの
    /// 回帰確認）。
    #[test]
    fn diff_keyed_items_builds_no_hash_tables_when_fully_unchanged() {
        let old = vec![item("a", "a1"), item("b", "b1"), item("c", "c1")];
        let new = old.clone();

        crate::fx_hash::build_counter::reset();
        let ops = diff_keyed_items(&old, &new).unwrap();
        assert_eq!(ops, Vec::new());
        assert_eq!(
            crate::fx_hash::build_counter::get(),
            0,
            "キー列・内容とも完全一致ケースでは FxStrMap/FxStrSet を一切構築しないはず"
        );
    }
}
