//! keyed list の削除行を退場アニメーションさせるオプトイン属性（`feature = "presence"`）。
//!
//! 退場ゴーストの配線は `OwnedRuntime` の一覧フック（`owned_list_hooks`）が担い、
//! 座標計測・ゴースト配置・除去タイマーは `fandhe_frontend_animation::presence` の責務。

/// keyed list の親要素に付け、削除行の退場アニメーション対象であることを明示するオプトイン属性名。
/// 値は不問（存在のみを見る）。
pub const PRESENCE_AUTO_ATTR: &str = "data-fandhe-presence-auto";
