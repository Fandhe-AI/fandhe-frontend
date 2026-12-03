//! keyed diff（[`crate::keyed`]）専用の `pub(crate)` ハッシュテーブル基盤。
//!
//! keyed diff と `keyed_list` の重複キー検査は文字列キーの `HashMap`/`HashSet` を多用する。既定の SipHash は wasm
//! payload の 12.8% を占めるため、wasm32-unknown-unknown でだけ軽量 `FxHasher`（固定初期状態）へ替える。
//!
//! # ターゲット別ハッシャ
//!
//! - `not(all(target_arch = "wasm32", target_os = "unknown"))`（ネイティブ・WASI 等）: `RandomState` そのもの。
//! - `all(target_arch = "wasm32", target_os = "unknown")`（ブラウザの 1 タブ内）: 軽量 `FxHasher`。wasm32 の
//!   `RandomState` も乱数化されず、クレート依存ゼロ（REQ-3）のため `getrandom` 等でも補えないので HashDoS 耐性は主張せず、劣化は当該タブの CPU 時間に閉じる。
//!
//! # 追加防御
//!
//! - `keyed_list` は項目数・キー総バイト数に上限を設け超過を fail-closed に拒否する（全ターゲット共通）。
//! - [`FxStrMap`]/[`FxStrSet`] は一次ハッシュ衝突を [`KeyHashCollisionError`] で即拒否し、意図的な衝突の被害を
//!   「決定的な即時エラー」に有界化する（衝突自体は防がない）。
//! - 対象マップは `get`/`insert`/`entry` のみでイテレートしないため、ハッシャが op 順序・出力に影響しない。
//! - `Hasher::write` は毎回バイト列の長さを先に混合する（`"a"` と `"a\0"` の衝突を防ぐ）。
//! - `forbid(unsafe_code)` 域のため、バイト列 → `u64` は `u64::from_le_bytes` と配列コピーで行う（REQ-2）。

use std::collections::HashMap;

/// [`FxStrMap`]/[`FxStrSet`] の構築回数を数えるテスト専用カウンタ
///
/// `crates/core/src/keyed.rs` の前段スキップ（共通接頭辞・接尾辞トリム）
/// が「キー列不変ケースで `HashMap`/`HashSet` を一切構築しない」ことを、
/// ベンチ実測に頼らずユニットテストで機械検証するための計測点。
/// `#[cfg(test)]` 限定であり、prod ビルドには一切残らない（コード自体が
/// コンパイル対象から除外される。`thread_local!` の実行時オーバーヘッドも
/// テストバイナリのみに閉じる）。
#[cfg(test)]
pub(crate) mod build_counter {
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<usize> = const { Cell::new(0) };
    }

    /// カウンタを 0 へリセットする（各テストの計測区間の開始点）。
    pub(crate) fn reset() {
        COUNT.with(|c| c.set(0));
    }

    /// 現在の構築回数を返す。
    pub(crate) fn get() -> usize {
        COUNT.with(|c| c.get())
    }

    /// [`super::FxStrMap`]/[`super::FxStrSet`] の `with_capacity_and_hasher`
    /// から呼ばれる、構築 1 回ぶんの計上。
    pub(crate) fn increment() {
        COUNT.with(|c| c.set(c.get() + 1));
    }
}

/// ターゲット別のハッシャ実体・[`FxBuildHasher`] 定義（理由はモジュール doc 参照）。
///
/// 軽量ハッシャの選択は `target_arch = "wasm32"` 単独ではなく `target_os = "unknown"` も要求し、
/// `wasm32-unknown-unknown`（ブラウザの 1 タブ内）に限る。WASI 等の共有サーバープロセスでは
/// 意図的な衝突が CPU 消費の HashDoS になるため、ネイティブと同じ `RandomState` を使う。
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod backend {
    /// ネイティブおよび wasm32-wasi 等（SSR/SSG・共有サーバープロセス
    /// 想定）では std 既定の `RandomState`（SipHash-1-3、OS エントロピー
    /// 由来の乱数シード）をそのまま使う。本物の HashDoS 耐性が必要な
    /// ターゲットであり、payload 削減の動機もないため、独自ハッシャへの
    /// 置き換えは行わない。
    pub(crate) type FxBuildHasher = std::collections::hash_map::RandomState;
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod backend {
    use std::hash::{BuildHasherDefault, Hasher};

    /// rustc-hash 由来の乗数定数。`0x9E3779B97F4A7C15`（黄金比の 64bit
    /// 近似）を奇数化したもので、mix 後のビットが全域に拡散するよう選ばれ
    /// ている。rustc-hash クレート（rustc 本体・Firefox が内部で使用する
    /// 周知の実装、MIT OR Apache-2.0）由来のアルゴリズムの再実装であり、
    /// rustc-hash クレート自体への依存は追加していない（コードの出所を
    /// 追跡可能にするための出典明記）。
    const FX_MULTIPLIER: u64 = 0x51_7c_c1_b7_27_22_0a_95;

    /// FxHash 相当の軽量ハッシャ本体。状態は `u64` 1 語のみ。
    ///
    /// wasm32-unknown-unknown には real な OS エントロピー源が無いため
    /// （モジュール doc 参照）、初期状態は固定定数とする。HashDoS 耐性は
    /// 主張しない（このターゲットでの脅威モデルはモジュール doc
    /// 「ターゲット別ハッシャ」節参照）。
    pub(crate) struct FxHasher {
        hash: u64,
    }

    impl Default for FxHasher {
        #[inline]
        fn default() -> Self {
            FxHasher {
                hash: FX_MULTIPLIER,
            }
        }
    }

    impl FxHasher {
        /// 1 ワード（`u64`）分の状態を混合する。
        /// `rotate_left(5)` + xor + 定数乗算という rustc-hash と同型の mix。
        #[inline]
        fn write_u64_inner(&mut self, word: u64) {
            self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_MULTIPLIER);
        }
    }

    impl Hasher for FxHasher {
        #[inline]
        fn write(&mut self, mut bytes: &[u8]) {
            // まず長さを混合する（ゼロ埋め残余バイトによる衝突バグの是正、
            // モジュール doc 参照。例: "a" と "a\0" のような異なる長さの
            // 入力を早期にハッシュ状態上で分岐させる）。
            self.write_u64_inner(bytes.len() as u64);

            // 8 バイトずつ little-endian で取り込む。`core` の対象キーは
            // すべて `&str`（`Hasher::write_str` は不安定 API のため未使用、
            // `write` 経由の既定実装に委ねる）。
            while bytes.len() >= 8 {
                let mut buf = [0u8; 8];
                buf.copy_from_slice(&bytes[..8]);
                self.write_u64_inner(u64::from_le_bytes(buf));
                bytes = &bytes[8..];
            }
            // 残余（0〜7 バイト）はゼロ埋めした固定長バッファへコピーして
            // から同じ mix にかける。長さは既に混合済みのため、この段階
            // でのゼロパディングが異なる入力間の衝突を生むことはない。
            if !bytes.is_empty() {
                let mut buf = [0u8; 8];
                buf[..bytes.len()].copy_from_slice(bytes);
                self.write_u64_inner(u64::from_le_bytes(buf));
            }
        }

        #[inline]
        fn finish(&self) -> u64 {
            self.hash
        }
    }

    /// wasm32 では `RandomState`（SipHash）を一切参照しない軽量ハッシャを
    /// 既定にする。これにより SipHash 実装がリンクから脱落し、payload を削減できる
    /// （モジュール doc「ターゲット別ハッシャ」節参照）。
    pub(crate) type FxBuildHasher = BuildHasherDefault<FxHasher>;
}

/// [`backend`] が選ぶ `BuildHasher`（ネイティブ: `RandomState`、wasm32:
/// 軽量 `FxHasher`）。`keyed.rs` はターゲット差を意識せずこの型を使う。
pub(crate) type FxBuildHasher = backend::FxBuildHasher;

/// キー型を `&str` に限らない一般形。[`FxStrMap`]/[`FxStrSet`]
/// （`keyed.rs` が実際に使う 64bit 一次ハッシュ間接テーブル）の内側実装
/// として使われる（型 doc「内側 `HashMap<u64, ..>` のハッシャに追加防御が
/// 不要な理由」節参照）。
pub(crate) type FxHashMap<K, V> = HashMap<K, V, FxBuildHasher>;

/// 容量指定付きで空の [`FxHashMap`] を作る。
///
/// `HashMap::with_capacity` は既定ハッシャ（`RandomState`）専用のため、
/// カスタムハッシャでの容量確保には `with_capacity_and_hasher` を使う
/// 薄いラッパとして提供する（[`FxStrMap`]/[`FxStrSet`] の内側マップ構築を
/// 簡潔に保つ）。
#[inline]
pub(crate) fn map_with_capacity<K, V>(capacity: usize) -> FxHashMap<K, V> {
    FxHashMap::with_capacity_and_hasher(capacity, FxBuildHasher::default())
}

/// [`FxStrMap`]/[`FxStrSet`] が「同一の 64bit ハッシュ値を持つが中身の
/// 異なる 2 つの文字列キー」を検出したときに返す fail-closed エラー。
///
/// # 意図的にキー文字列を含めない理由
///
/// `KeyedListError::Display`（`keyed.rs`）と同じ規約（ログ・エラー
/// メッセージへアプリ状態を含めない、OWASP A09 対策）に合わせ、衝突した
/// 2 つの文字列そのものは運ばない。呼び出し側（`keyed.rs`）が
/// `KeyedListError::KeyHashCollision` へ変換する際も同様に内容を含めない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyHashCollisionError;

/// `str` キーの `HashMap` を「64bit 一次ハッシュ値をキーとする間接テーブル」に置き換えた
/// `pub(crate)` コレクション。
///
/// # 何を解決するか
///
/// 素の `HashMap<&str, V, FxBuildHasher>` は同一バケットの候補ごとに `str` を比較する。項目数・キー総バイト数の
/// 上限は比較回数を拘束するが個々の比較の重さ（共通接頭辞長）は拘束せず、固定初期状態の軽量ハッシャ
/// （wasm32-unknown-unknown）では 4096 件・64 byte でも比較総量が約 10 億 byte 相当まで劣化し得る。
/// 本型は `S::hash_one(key)` の `u64` を内側 `HashMap<u64, (&str, V), FxBuildHasher>` のキーにし、スロットが
/// 埋まっていれば格納済み `&str` と probe を高々 1 回だけ比較する。不一致（64bit 衝突）は [`KeyHashCollisionError`]
/// で即拒否し、総比較バイト数を `O(総キーバイト数)`（上限は [`crate::keyed::MAX_KEYED_LIST_KEY_BYTES`]）に拘束する。
///
/// # 設計上の前提
///
/// - 内側マップの二次衝突は `u64` の等値比較（O(1)）にしか至らないため、追加のハッシャは不要。
/// - 偶発的な一次衝突の確率は `n^2 / 2 / 2^64`（`n = 4096` で約 `4.5 * 10^-13`）。
/// - 内側 `HashMap` はイテレートしないため、衝突分布が op 順序・出力バイトに影響しない。
/// - `S` を型パラメータにするのはテストで定数ハッシャを注入するため（[`Self::with_capacity_and_hasher`]）。
pub(crate) struct FxStrMap<'a, V, S = FxBuildHasher> {
    entries: FxHashMap<u64, (&'a str, V)>,
    hasher: S,
}

impl<'a, V> FxStrMap<'a, V, FxBuildHasher> {
    /// 既定ハッシャ（[`FxBuildHasher`]）で容量指定付きの空マップを作る。
    #[inline]
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self::with_capacity_and_hasher(capacity, FxBuildHasher::default())
    }
}

impl<'a, V, S: std::hash::BuildHasher> FxStrMap<'a, V, S> {
    /// 一次ハッシュに使うハッシャ `S` を明示指定して空マップを作る
    /// （テスト用の衝突ハッシャ注入経路、型 doc 参照）。
    #[inline]
    pub(crate) fn with_capacity_and_hasher(capacity: usize, hasher: S) -> Self {
        // テスト専用の構築回数カウンタ（`build_counter`
        // doc 参照）。prod ビルドには一切残らない。
        #[cfg(test)]
        build_counter::increment();
        FxStrMap {
            entries: map_with_capacity(capacity),
            hasher,
        }
    }

    /// `key` の一次ハッシュ（`u64`）を計算する。
    #[inline]
    fn primary_hash(&self, key: &str) -> u64 {
        self.hasher.hash_one(key)
    }

    /// `key` に対応する値への参照を返す。
    ///
    /// スロットが空なら `Ok(None)`。スロットが埋まっており格納済みキーが
    /// `key` と一致すれば `Ok(Some(&value))`。格納済みキーが `key` と
    /// 不一致（一次ハッシュの衝突）なら [`KeyHashCollisionError`]。
    #[inline]
    pub(crate) fn get(&self, key: &str) -> Result<Option<&V>, KeyHashCollisionError> {
        match self.entries.get(&self.primary_hash(key)) {
            None => Ok(None),
            Some((stored_key, value)) if *stored_key == key => Ok(Some(value)),
            Some(_) => Err(KeyHashCollisionError),
        }
    }

    /// `key` に対応する値への可変参照を返す（[`Self::get`] の `&mut` 版）。
    #[inline]
    pub(crate) fn get_mut(&mut self, key: &str) -> Result<Option<&mut V>, KeyHashCollisionError> {
        match self.entries.get_mut(&self.primary_hash(key)) {
            None => Ok(None),
            Some((stored_key, value)) if *stored_key == key => Ok(Some(value)),
            Some(_) => Err(KeyHashCollisionError),
        }
    }

    /// `key` に `value` を関連付ける。
    ///
    /// スロットが空なら新規挿入して `Ok(None)`。格納済みキーが `key` と
    /// 一致すれば値を上書きして `Ok(Some(旧値))`（通常の `HashMap::insert`
    /// と同じ同一キー上書きセマンティクス）。格納済みキーが `key` と不一致
    /// （一次ハッシュの衝突）なら **値を書き換えずに**
    /// [`KeyHashCollisionError`] を返す。
    #[inline]
    pub(crate) fn insert(
        &mut self,
        key: &'a str,
        value: V,
    ) -> Result<Option<V>, KeyHashCollisionError> {
        use std::collections::hash_map::Entry;
        match self.entries.entry(self.hasher.hash_one(key)) {
            Entry::Vacant(slot) => {
                slot.insert((key, value));
                Ok(None)
            }
            Entry::Occupied(mut slot) => {
                if slot.get().0 == key {
                    let (_, old_value) = std::mem::replace(slot.get_mut(), (key, value));
                    Ok(Some(old_value))
                } else {
                    Err(KeyHashCollisionError)
                }
            }
        }
    }

    /// `key` の値が既にあればその可変参照を返し、なければ `default()` で
    /// 生成した値を挿入してその可変参照を返す（`entry(..).or_insert_with`
    /// 相当。`keyed.rs` の `queue` 構築で使う）。
    #[inline]
    pub(crate) fn get_or_insert_with(
        &mut self,
        key: &'a str,
        default: impl FnOnce() -> V,
    ) -> Result<&mut V, KeyHashCollisionError> {
        let slot = self
            .entries
            .entry(self.hasher.hash_one(key))
            .or_insert_with(|| (key, default()));
        if slot.0 == key {
            Ok(&mut slot.1)
        } else {
            Err(KeyHashCollisionError)
        }
    }
}

/// [`FxStrMap`] の集合版（`FxStrMap<'a, ()>` の薄いラッパではなく、
/// `contains`/`insert` の呼び出し側可読性のため専用の型として提供する）。
/// 設計・脅威モデルは [`FxStrMap`] の型 doc と完全に同一。
pub(crate) struct FxStrSet<'a, S = FxBuildHasher> {
    entries: FxHashMap<u64, &'a str>,
    hasher: S,
}

impl<'a> FxStrSet<'a, FxBuildHasher> {
    /// 既定ハッシャ（[`FxBuildHasher`]）で容量指定付きの空集合を作る。
    #[inline]
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self::with_capacity_and_hasher(capacity, FxBuildHasher::default())
    }
}

impl<'a, S: std::hash::BuildHasher> FxStrSet<'a, S> {
    /// 一次ハッシュに使うハッシャ `S` を明示指定して空集合を作る
    /// （テスト用の衝突ハッシャ注入経路、[`FxStrMap`] 型 doc 参照）。
    #[inline]
    pub(crate) fn with_capacity_and_hasher(capacity: usize, hasher: S) -> Self {
        // テスト専用の構築回数カウンタ（`build_counter`
        // doc 参照）。prod ビルドには一切残らない。
        #[cfg(test)]
        build_counter::increment();
        FxStrSet {
            entries: map_with_capacity(capacity),
            hasher,
        }
    }

    /// `key` が集合に含まれるかを返す（[`FxStrMap::get`] と同じ衝突判定）。
    #[inline]
    pub(crate) fn contains(&self, key: &str) -> Result<bool, KeyHashCollisionError> {
        match self.entries.get(&self.hasher.hash_one(key)) {
            None => Ok(false),
            Some(stored_key) if *stored_key == key => Ok(true),
            Some(_) => Err(KeyHashCollisionError),
        }
    }

    /// `key` を集合へ追加する。新規追加なら `Ok(true)`、既に同一文字列の
    /// キーが存在していたなら追加せず `Ok(false)`（`HashSet::insert` と
    /// 同じ戻り値セマンティクス）。一次ハッシュが衝突した場合（格納済み
    /// キーが `key` と不一致）は [`KeyHashCollisionError`]。
    #[inline]
    pub(crate) fn insert(&mut self, key: &'a str) -> Result<bool, KeyHashCollisionError> {
        use std::collections::hash_map::Entry;
        match self.entries.entry(self.hasher.hash_one(key)) {
            Entry::Vacant(slot) => {
                slot.insert(key);
                Ok(true)
            }
            Entry::Occupied(slot) => {
                if *slot.get() == key {
                    Ok(false)
                } else {
                    Err(KeyHashCollisionError)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`map_with_capacity`] が通常の get/insert 操作で機能することを
    /// 確認する（[`FxStrMap`]/[`FxStrSet`] が内側マップとして使う際の
    /// 最小再現。ネイティブ・wasm32 いずれのハッシャ実体でも成立する）。
    #[test]
    fn map_basic_operations() {
        let mut map: FxHashMap<&str, usize> = map_with_capacity(4);
        map.insert("a", 0);
        map.insert("b", 1);
        assert_eq!(map.get("a"), Some(&0));
        assert_eq!(map.get("z"), None);
    }

    /// テスト専用 `BuildHasher`: 入力に関わらず常に同一の `u64` を返す
    /// （全キーが同一バケットへ強制的に衝突する状況を [`FxStrMap`]/
    /// [`FxStrSet`] に対して再現するための注入用ハッシャ）。
    #[derive(Clone, Default)]
    struct ConstantHasher;

    struct ConstantHasherImpl;

    impl std::hash::Hasher for ConstantHasherImpl {
        fn write(&mut self, _bytes: &[u8]) {}
        fn finish(&self) -> u64 {
            42
        }
    }

    impl std::hash::BuildHasher for ConstantHasher {
        type Hasher = ConstantHasherImpl;
        fn build_hasher(&self) -> Self::Hasher {
            ConstantHasherImpl
        }
    }

    /// (a) [`FxStrMap`]: 一次ハッシュが衝突する異なる文字列キーは
    /// [`KeyHashCollisionError`] で拒否される。
    #[test]
    fn str_map_rejects_different_keys_that_collide_on_primary_hash() {
        let mut map: FxStrMap<'_, usize, ConstantHasher> =
            FxStrMap::with_capacity_and_hasher(4, ConstantHasher);
        assert_eq!(map.insert("alpha", 1), Ok(None));
        // "beta" は ConstantHasher の下で "alpha" と同一の一次ハッシュ値に
        // なるが、格納済み文字列は "alpha" のため不一致 = 衝突として拒否
        // される。
        assert_eq!(map.insert("beta", 2), Err(KeyHashCollisionError));
        assert_eq!(map.get("beta"), Err(KeyHashCollisionError));
        assert_eq!(map.get_mut("beta"), Err(KeyHashCollisionError));
        assert_eq!(
            map.get_or_insert_with("beta", || 99),
            Err(KeyHashCollisionError)
        );
        // 衝突拒否後も先着の "alpha" エントリは書き換えられていない
        // （fail-closed: 拒否時に既存状態を変更しない）。
        assert_eq!(map.get("alpha"), Ok(Some(&1)));
    }

    /// (b) [`FxStrMap`]: 一次ハッシュが衝突しても同一文字列キーであれば
    /// 従来の `HashMap` と同じ上書き・参照セマンティクスのまま動作する。
    #[test]
    fn str_map_same_key_reuses_normal_semantics_even_under_forced_collision() {
        let mut map: FxStrMap<'_, usize, ConstantHasher> =
            FxStrMap::with_capacity_and_hasher(4, ConstantHasher);
        assert_eq!(map.insert("alpha", 1), Ok(None));
        assert_eq!(map.insert("alpha", 2), Ok(Some(1)));
        assert_eq!(map.get("alpha"), Ok(Some(&2)));
        // "missing" は未挿入だが `ConstantHasher` の下では "alpha" と同一
        // スロットへ写像されるため、空スロットの `Ok(None)` ではなく
        // 衝突として `Err` になる（これは意図した仕様どおりの挙動: 空か
        // どうかの判定もスロット占有状況に依存するため）。

        let value = map.get_or_insert_with("alpha", || 999).unwrap();
        assert_eq!(*value, 2);
        *value = 3;
        assert_eq!(map.get("alpha"), Ok(Some(&3)));
    }

    /// (a) [`FxStrSet`]: 一次ハッシュが衝突する異なる文字列キーは
    /// [`KeyHashCollisionError`] で拒否される。
    #[test]
    fn str_set_rejects_different_keys_that_collide_on_primary_hash() {
        let mut set: FxStrSet<'_, ConstantHasher> =
            FxStrSet::with_capacity_and_hasher(4, ConstantHasher);
        assert_eq!(set.insert("alpha"), Ok(true));
        assert_eq!(set.insert("beta"), Err(KeyHashCollisionError));
        assert_eq!(set.contains("beta"), Err(KeyHashCollisionError));
        // 衝突拒否後も先着の "alpha" は影響を受けない。
        assert_eq!(set.contains("alpha"), Ok(true));
    }

    /// (b) [`FxStrSet`]: 一次ハッシュが衝突しても同一文字列キーであれば
    /// 従来の `HashSet` と同じ重複判定セマンティクスのまま動作する。
    #[test]
    fn str_set_same_key_reuses_normal_semantics_even_under_forced_collision() {
        let mut set: FxStrSet<'_, ConstantHasher> =
            FxStrSet::with_capacity_and_hasher(4, ConstantHasher);
        assert_eq!(set.insert("alpha"), Ok(true));
        assert_eq!(set.insert("alpha"), Ok(false));
        assert_eq!(set.contains("alpha"), Ok(true));
        // "missing" は "alpha" と同一スロットへ写像されるため衝突として
        // `Err` になる（上の [`FxStrMap`] 版テストの注記と同じ理由）。
        assert_eq!(set.contains("missing"), Err(KeyHashCollisionError));
    }
}

/// wasm32-unknown-unknown 専用 [`backend::FxHasher`] の単体テスト。
/// ネイティブビルド（`cargo test -p fandhe-frontend-core`）では一切
/// コンパイルされない（`cfg(all(target_arch = "wasm32", target_os =
/// "unknown"))` の実装自体がネイティブ・wasm32-wasi 等には存在しないため。
/// 判定条件を `target_os = "unknown"` まで絞り込む理由はモジュール doc
/// 「cfg 判定はブラウザ実行に限定する」節参照）。
/// `clippy-wasm32` ジョブ（`.claude/rules/ci.md` 参照）はこの実装を
/// コンパイルレベルで検証するが、`cargo test` を wasm32 target で実行する
/// CI ジョブは現状存在しないため、本テストの実行は wasm-pack 等の
/// ブラウザ/Node ハーネスをローカルまたは将来の CI で用いる場合に限られる
/// （既知の制約。std 自身のターゲット限定コードと同じ扱い）。
#[cfg(all(test, target_arch = "wasm32", target_os = "unknown"))]
mod wasm_tests {
    use super::backend::FxHasher;
    use std::hash::{Hash, Hasher};

    fn hash_of<T: Hash + ?Sized>(value: &T) -> u64 {
        let mut hasher = FxHasher::default();
        value.hash(&mut hasher);
        hasher.finish()
    }

    /// 再現性: 同一入力からは常に同一ハッシュ値が得られる（決定性、
    /// SSR/SSG 出力バイトの安定性を支える前提。CSR 側でも同一プロセス
    /// 内での再現性は必要）。
    #[test]
    fn same_input_produces_same_hash() {
        assert_eq!(hash_of("hello-world"), hash_of("hello-world"));
        assert_eq!(hash_of(""), hash_of(""));
    }

    /// 素朴な分散確認: 異なる文字列は（衝突しないとは限らないが）通常は
    /// 異なるハッシュ値になる。テストデータ間で偶然の総当たり衝突がない
    /// ことのみを確認する軽量な健全性チェック。
    #[test]
    fn distinct_inputs_usually_hash_differently() {
        let keys = [
            "a",
            "b",
            "item-0",
            "item-1",
            "item-2",
            "key-with-more-bytes",
        ];
        let hashes: Vec<u64> = keys.iter().map(|k| hash_of(*k)).collect();
        for i in 0..hashes.len() {
            for j in (i + 1)..hashes.len() {
                assert_ne!(
                    hashes[i], hashes[j],
                    "unexpected collision between {:?} and {:?}",
                    keys[i], keys[j]
                );
            }
        }
    }

    /// 境界確認: 空文字列・8 の倍数境界（7/8/9 バイト）を含む長さで
    /// `write` の chunk 処理（8 バイトずつ + 残余）が panic せず
    /// 決定的に完了することを確認する。
    #[test]
    fn handles_length_boundaries() {
        for len in [0usize, 1, 7, 8, 9, 15, 16, 17, 63, 64, 65] {
            let s: String = "x".repeat(len);
            assert_eq!(hash_of(s.as_str()), hash_of(s.as_str()));
        }
    }

    /// 回帰テスト: `b"a"`（1 バイト）と `b"a\0"`（2 バイト、末尾に実データとしての
    /// `0x00` を持つ）が、長さを混合しない実装では末尾ゼロパディング後の 8 バイトバッファが
    /// 一致して同一ハッシュ値になる衝突を防ぐ。
    #[test]
    fn distinguishes_short_inputs_that_differ_only_by_trailing_zero_byte() {
        let hash_bytes = |bytes: &[u8]| -> u64 {
            let mut hasher = FxHasher::default();
            hasher.write(bytes);
            hasher.finish()
        };
        assert_ne!(hash_bytes(b"a"), hash_bytes(b"a\0"));
        assert_ne!(hash_bytes(b"abcdefg"), hash_bytes(b"abcdefg\0"));
    }
}
