//! keyed list の上限とキー検証エラー。
//!
//! 行のキー照合は `fandhe-frontend-wasm-client` の `TemplateList`（`OwnedRuntime` の `Region::List`）が行い、
//! SSR の子一覧は [`crate::HtmlWriter::template_nested`] が書く。本モジュールはその両方が共有する
//! 上限定数と、キー検証の失敗を表す [`KeyedListError`] だけを持つ。

/// keyed list 1 件あたりに許容する最大項目数（HashDoS 対策の追加防御）。
///
/// - キー照合の操作回数（`get`/`insert`・`Vec` 走査・アロケーション）を有界にする。全ターゲット一律で強制し、
///   SSR で通る行が CSR でだけ拒否されるハイドレーション不一致を作らない。
/// - 10,000 行規模の一覧（JFB 07）に 6 倍以上の余裕を持たせる。実測は `docs/design/perf-scoreboard.md` の追補 #4456。
pub const MAX_KEYED_LIST_ITEMS: usize = 65_536;

/// keyed list 1 件あたりに許容するキー文字列の合計バイト数
/// （[`MAX_KEYED_LIST_ITEMS`] と対の追加防御）。
///
/// ハッシュ計算コストは走査したバイト数に比例するため、少数の巨大なキーによる計算量膨張を防ぐ。
/// 1 項目あたり 64 バイトの比率（[`MAX_KEYED_LIST_ITEMS`] × 64）で定める。
pub const MAX_KEYED_LIST_KEY_BYTES: usize = 4_194_304;

/// keyed list のキー検証で返す fail-closed エラー。
///
/// 衝突・欠落したキーを持つ行を DOM へ出さないため、検証時点で `Err` にする（panic しない）。
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyedListError {
    /// 項目数が [`MAX_KEYED_LIST_ITEMS`] を超えている。
    TooManyItems {
        /// 実際の項目数。
        count: usize,
    },
    /// 全項目のキー文字列の合計バイト数が [`MAX_KEYED_LIST_KEY_BYTES`] を超えている。
    KeyBytesExceeded {
        /// 実際の合計バイト数。
        total_bytes: usize,
    },
    /// キーが空文字列（キー欠落）。`index` は項目の位置。
    EmptyKey {
        /// 項目のインデックス。
        index: usize,
    },
    /// 同一リスト内でキーが重複している。
    DuplicateKey {
        /// 最初に当該キーが出現したインデックス。
        first_index: usize,
        /// 重複が検出されたインデックス。
        duplicate_index: usize,
    },
}

impl std::fmt::Display for KeyedListError {
    /// 英語の固定文言とインデックスだけを出す。キー値・項目内容は含めない（機微情報の非露出）。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyedListError::TooManyItems { count } => write!(
                f,
                "keyed list: item count {count} exceeds the maximum of {MAX_KEYED_LIST_ITEMS}"
            ),
            KeyedListError::KeyBytesExceeded { total_bytes } => write!(
                f,
                "keyed list: total key bytes {total_bytes} exceeds the maximum of \
                 {MAX_KEYED_LIST_KEY_BYTES}"
            ),
            KeyedListError::EmptyKey { index } => {
                write!(f, "keyed list: empty key at item index {index}")
            }
            KeyedListError::DuplicateKey {
                first_index,
                duplicate_index,
            } => write!(
                f,
                "keyed list: duplicate key at item index {duplicate_index} \
                 (first seen at index {first_index})"
            ),
        }
    }
}

impl std::error::Error for KeyedListError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_keep_documented_ratio() {
        assert_eq!(MAX_KEYED_LIST_KEY_BYTES, MAX_KEYED_LIST_ITEMS * 64);
    }

    #[test]
    fn display_does_not_include_key_contents() {
        let e = KeyedListError::DuplicateKey {
            first_index: 0,
            duplicate_index: 2,
        };
        assert_eq!(
            e.to_string(),
            "keyed list: duplicate key at item index 2 (first seen at index 0)"
        );
    }
}
