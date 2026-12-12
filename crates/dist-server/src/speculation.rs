//! Speculation Rules の配信設定（オプトイン、既定 off）。
//!
//! 環境変数 `FANDHE_FRONTEND_SPECULATION_RULES`（`off` / `prefetch` / `prerender`）で有効化する。ルール JSON は
//! `Speculation-Rules` ヘッダ経由の外部資源（[`RULES_PATH`]）として配り、インライン `<script>` は出さない（CSP と非衝突）。
//! JSON・ヘッダ値はモードごとのコンパイル時固定文字列で、環境変数はモードの選択にだけ使う。

use std::fmt;

/// ルール JSON の配信パス（クエリ文字列を除いたパスの完全一致）。
pub const RULES_PATH: &str = "/speculation-rules.json";
/// ルール JSON の `Content-Type`。
pub const RULES_CONTENT_TYPE: &str = "application/speculationrules+json";
/// `Speculation-Rules` ヘッダ値（引用符付き URL）。
pub const HEADER_VALUE: &str = "\"/speculation-rules.json\"";

/// 静的アセット・計測ルート・ルール JSON 自身・`rel=nofollow` を投機対象から外す共通条件。
macro_rules! rules_json {
    ($key:literal) => {
        concat!(
            "{\"",
            $key,
            "\":[{\"source\":\"document\",\"where\":{\"and\":[",
            "{\"href_matches\":\"/*\"},",
            "{\"not\":{\"href_matches\":\"/static/*\"}},",
            "{\"not\":{\"href_matches\":\"/__bench/*\"}},",
            "{\"not\":{\"href_matches\":\"/speculation-rules.json\"}},",
            "{\"not\":{\"selector_matches\":\"[rel~=nofollow]\"}}",
            "]},\"eagerness\":\"moderate\"}]}"
        )
    };
}

const PREFETCH_JSON: &str = rules_json!("prefetch");
const PRERENDER_JSON: &str = rules_json!("prerender");

/// 投機的読み込みのモード。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpeculationMode {
    /// 無効（既定）。ヘッダも JSON 経路も出さない。
    #[default]
    Off,
    /// 先読み（prefetch）のみ。
    Prefetch,
    /// 先描画（prerender）。
    Prerender,
}

/// [`SpeculationMode::from_env_value`] の失敗。`Display` は固定文言で入力値を含めない。
#[derive(Debug, PartialEq, Eq)]
pub struct SpeculationModeError;

impl fmt::Display for SpeculationModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "invalid FANDHE_FRONTEND_SPECULATION_RULES (expected off, prefetch or prerender)",
        )
    }
}

impl std::error::Error for SpeculationModeError {}

impl SpeculationMode {
    /// 環境変数値から決める純粋関数。未設定・空文字は `Off`、小文字完全一致の 3 値以外は `Err`（fail-closed）。
    pub fn from_env_value(value: Option<&str>) -> Result<Self, SpeculationModeError> {
        match value {
            None | Some("" | "off") => Ok(Self::Off),
            Some("prefetch") => Ok(Self::Prefetch),
            Some("prerender") => Ok(Self::Prerender),
            Some(_) => Err(SpeculationModeError),
        }
    }

    /// ルール JSON 本文。`Off` は `None`。
    pub const fn rules_json(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Prefetch => Some(PREFETCH_JSON),
            Self::Prerender => Some(PRERENDER_JSON),
        }
    }

    /// `Speculation-Rules` ヘッダ値。`Off` は `None`。
    pub const fn header_value(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Prefetch | Self::Prerender => Some(HEADER_VALUE),
        }
    }

    /// 起動ログ用の固定名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Prefetch => "prefetch",
            Self::Prerender => "prerender",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_value_parsing_covers_every_branch() {
        use SpeculationMode::*;
        assert_eq!(SpeculationMode::from_env_value(None), Ok(Off));
        assert_eq!(SpeculationMode::from_env_value(Some("")), Ok(Off));
        assert_eq!(SpeculationMode::from_env_value(Some("off")), Ok(Off));
        assert_eq!(
            SpeculationMode::from_env_value(Some("prefetch")),
            Ok(Prefetch)
        );
        assert_eq!(
            SpeculationMode::from_env_value(Some("prerender")),
            Ok(Prerender)
        );
        assert!(SpeculationMode::from_env_value(Some("Prefetch")).is_err());
        assert!(SpeculationMode::from_env_value(Some("foo")).is_err());
    }

    #[test]
    fn error_message_does_not_leak_the_value() {
        let err = SpeculationMode::from_env_value(Some("secret-value")).unwrap_err();
        assert!(!err.to_string().contains("secret-value"));
    }

    #[test]
    fn rules_and_header_match_the_mode() {
        assert_eq!(SpeculationMode::Off.rules_json(), None);
        assert_eq!(SpeculationMode::Off.header_value(), None);
        assert_eq!(
            SpeculationMode::Prefetch.header_value(),
            Some("\"/speculation-rules.json\"")
        );
        let pre = SpeculationMode::Prefetch.rules_json().unwrap();
        assert!(pre.starts_with("{\"prefetch\":["));
        assert!(pre.contains("\"eagerness\":\"moderate\""));
        let ren = SpeculationMode::Prerender.rules_json().unwrap();
        assert!(ren.starts_with("{\"prerender\":["));
        assert_eq!(
            pre.replacen("prefetch", "prerender", 1),
            ren,
            "両モードは投機の種別キー以外が同一"
        );
        assert_eq!(RULES_PATH, "/speculation-rules.json");
    }

    #[test]
    fn rules_are_valid_json_shaped() {
        for m in [SpeculationMode::Prefetch, SpeculationMode::Prerender] {
            let j = m.rules_json().unwrap();
            assert_eq!(j.matches('{').count(), j.matches('}').count());
            assert_eq!(j.matches('[').count(), j.matches(']').count());
        }
    }
}
