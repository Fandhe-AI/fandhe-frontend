//! keyed list プリミティブ（構造変化の唯一の経路）。
//!
//! `docs/design/dom-binding-update-design.md` 第 5 節が定める、リストの挿入・削除・並べ替えを表現できる
//! 唯一の経路。汎用 diff・仮想 DOM は実装しない。
//!
//! SSR/SSG 出力ではリスト親要素に [`BIND_LIST_ATTR`]（`data-bind-list="<field>"`）、各子要素に
//! [`KEY_ATTR`]（`data-key="<key>"`）が現れる。`wasm-full` の CSR 側はこの 2 属性を走査してキー照合を行い、
//! 全置換ではなく最小の DOM 操作を適用する。本モジュールが生成するのはこの属性形式の `Node` 木で、
//! DOM 適用は責務外。
//!
//! # 不変条件
//!
//! [`keyed_list`] は既存の [`crate::Node`] 木を組み立てるだけで、新しい `Node` バリアント・レンダリング経路・
//! エスケープ処理を追加しない。`data-key`/`data-bind-list` の属性値は [`crate::render`] の既定エスケープを
//! 必ず経由する。
use crate::{classify_tag, HtmlWriter, Node, TagClass};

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
/// バイト比較コストの線形拘束（`O(総キーバイト数)`）は `crate::fx_hash::FxStrMap` の一次ハッシュ
/// 間接化が担い（衝突は [`KeyedListError::KeyHashCollision`] で fail-closed）、本定数はその上でも残る
/// 操作回数（`get`/`insert` 呼び出し・`Vec` 走査・アロケーション）を有界にする。
///
/// # 値の根拠（65,536）
///
/// - 上限が拘束する操作回数は項目数に対して線形で、比較バイト数は `O(総キーバイト数)` に収まる。
/// - 64bit 一次ハッシュの衝突確率は、ハッシュが一様なら `n = 65,536` で約 `1.2 * 10^-10`。衝突しても
///   [`KeyedListError::KeyHashCollision`] で拒否する fail-closed のまま。
/// - 10,000 行規模の一覧（JFB 07）に 6 倍以上の余裕を持たせ、上限そのものは撤廃しない。
/// - 上限ちょうどの入力の実測（時間・メモリ）は `docs/design/perf-scoreboard.md` の追補 #4456。
pub const MAX_KEYED_LIST_ITEMS: usize = 65_536;

/// keyed list 1 件あたりに許容するキー文字列の合計バイト数
/// （[`MAX_KEYED_LIST_ITEMS`] と対の追加防御）。
///
/// ハッシュ計算コストは走査したバイト数に比例するため、項目数の上限
/// だけでは「少数の巨大なキー文字列」による計算量膨張を防げない。総
/// バイト数を独立に拘束することで、この経路も塞ぐ。
/// 1 項目あたり 64 バイトの比率（[`MAX_KEYED_LIST_ITEMS`] × 64）で定める。
pub const MAX_KEYED_LIST_KEY_BYTES: usize = 4_194_304;

/// [`MAX_KEYED_LIST_ITEMS`]/[`MAX_KEYED_LIST_KEY_BYTES`] を強制する共通ゲート。
///
/// wasm32-unknown-unknown の軽量 `FxHasher` は固定初期状態なので、ハッシュ表を構築する前に必ず通す。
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

/// [`keyed_list`] 構築時の fail-closed エラー。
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
    TooManyItems {
        /// 実際の項目数。
        count: usize,
    },
    /// 全項目のキー文字列の合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`]
    /// を超えている（同上）。
    KeyBytesExceeded {
        /// 実際の合計バイト数。
        total_bytes: usize,
    },
    /// キーが空文字列（キー欠落）。`index` は `items` 内の位置。
    /// [`keyed_list`] 専用。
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
    /// 内部のキー用ハッシュテーブル（`crate::fx_hash::FxStrMap`）が、64bit 一次ハッシュ値の
    /// 衝突する異なる文字列キーを検出した（HashDoS 対策の追加防御）。[`keyed_list`] から返り得る。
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

/// [`crate::fx_hash::FxStrMap`] が返す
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

    /// JFB 07 と同じ 10 進の数値キー 10,000 件（10 桁キーを含む）が上限内で受け付けられる。
    #[test]
    fn ten_thousand_numeric_keys_are_accepted() {
        let keys: Vec<String> = (0..10_000u32).map(|i| (u32::MAX - i).to_string()).collect();
        assert!(keys.iter().all(|k| k.len() <= 10));
        let items: Vec<(String, Node)> = keys
            .iter()
            .map(|k| (k.clone(), el("li", vec![], vec![])))
            .collect();
        assert!(keyed_list("ul", vec![], "items", items).is_ok());
    }

    /// 上限値の関係を固定する（10,000 行以上・1 項目あたり 64 バイト）。
    #[test]
    fn limits_keep_documented_ratio() {
        const { assert!(MAX_KEYED_LIST_ITEMS >= 10_000) };
        assert_eq!(MAX_KEYED_LIST_KEY_BYTES, MAX_KEYED_LIST_ITEMS * 64);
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
}
