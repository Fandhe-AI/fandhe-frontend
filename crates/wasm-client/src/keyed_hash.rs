//! keyed 適用系のハッシュテーブル用ハッシャ。
//!
//! `wasm32-unknown-unknown` では `RandomState`（SipHash）を避けて軽量 `FxHasher` を使い、
//! wasm payload を削る。それ以外のターゲットは `RandomState` のままで HashDoS 耐性を保つ。
//! アルゴリズムと脅威モデルは `fandhe-frontend-core` の `fx_hash.rs` と同じ
//! （wasm32 の `RandomState` はもともと乱数化されず、劣化は当該タブの CPU 時間に閉じる。
//! キーは `MAX_KEYED_LIST_ITEMS` 等の上限を通った入力に限られ、対象マップの反復順は出力に影響しない）。
//! `forbid(unsafe_code)` 域のため `u64::from_le_bytes` のみを使う。

/// wasm32-unknown-unknown 用の軽量ハッシャ。
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod backend {
    use std::hash::{BuildHasherDefault, Hasher};

    const FX_MULTIPLIER: u64 = 0x51_7c_c1_b7_27_22_0a_95;

    /// 固定初期状態の FxHash 相当ハッシャ。
    pub struct KeyedFxHasher {
        hash: u64,
    }

    impl Default for KeyedFxHasher {
        #[inline]
        fn default() -> Self {
            Self {
                hash: FX_MULTIPLIER,
            }
        }
    }

    impl KeyedFxHasher {
        #[inline]
        fn mix(&mut self, word: u64) {
            self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_MULTIPLIER);
        }
    }

    /// 8 バイト以下の列をゼロ埋めして little-endian の `u64` にする。
    #[inline]
    fn le_word(chunk: &[u8]) -> u64 {
        let mut buf = [0u8; 8];
        for (dst, src) in buf.iter_mut().zip(chunk) {
            *dst = *src;
        }
        u64::from_le_bytes(buf)
    }

    impl Hasher for KeyedFxHasher {
        #[inline]
        fn write(&mut self, bytes: &[u8]) {
            // 長さを先に混合し、ゼロ埋めされた残余による衝突（"a" と "a\0"）を防ぐ。
            self.mix(bytes.len() as u64);
            let (chunks, rest) = bytes.as_chunks::<8>();
            for chunk in chunks {
                self.mix(u64::from_le_bytes(*chunk));
            }
            if !rest.is_empty() {
                self.mix(le_word(rest));
            }
        }

        #[inline]
        fn finish(&self) -> u64 {
            self.hash
        }
    }

    pub type Build = BuildHasherDefault<KeyedFxHasher>;
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod backend {
    pub type Build = std::collections::hash_map::RandomState;
}

/// keyed 適用系のマップ・集合が使う `BuildHasher`。
pub type KeyedBuildHasher = backend::Build;

/// 無効化された入れ子 keyed list の field 名集合（[`crate::KeyedListApplyResult`] が返す）。
pub type NestedFieldSet = std::collections::HashSet<String, KeyedBuildHasher>;

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) type KeyedHashMap<K, V> = std::collections::HashMap<K, V, KeyedBuildHasher>;
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) type KeyedHashSet<K> = std::collections::HashSet<K, KeyedBuildHasher>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::BuildHasher;

    #[test]
    fn same_input_same_hash_within_one_builder() {
        let b = KeyedBuildHasher::default();
        assert_eq!(b.hash_one("row-1"), b.hash_one("row-1"));
    }

    #[test]
    fn differing_length_inputs_are_distinguished() {
        let b = KeyedBuildHasher::default();
        assert_ne!(b.hash_one("a"), b.hash_one("a\0"));
    }

    #[test]
    fn map_and_set_aliases_work() {
        let mut m: KeyedHashMap<String, usize> = KeyedHashMap::default();
        m.insert("k".to_string(), 1);
        assert_eq!(m.get("k"), Some(&1));
        let mut s: NestedFieldSet = NestedFieldSet::default();
        assert!(s.insert("f".to_string()));
        assert!(!s.insert("f".to_string()));
        let c: KeyedHashSet<u8> = KeyedHashSet::with_capacity_and_hasher(4, Default::default());
        assert!(c.is_empty());
    }
}
