//! Rust テンプレートエンジンのレジストリ。エンジン追加は 1 ファイルと [`ENGINES`] への 1 行で済む。

mod askama;
mod hypertext;
mod maud;
mod sailfish;

/// 1 行分のデータ（連番とラベル）。
pub struct Row {
    pub i: usize,
    pub label: String,
}

/// 比較対象エンジン 1 件。
pub struct Engine {
    /// `--engine` と出力 `framework` に使う名前（Cargo.lock のパッケージ名と一致）。
    pub name: &'static str,
    /// 行データを HTML 文字列へ描画する（既定エスケープ経路のみ）。
    pub render_rows: fn(&[Row]) -> String,
}

pub const ENGINES: &[Engine] = &[
    Engine {
        name: "sailfish",
        render_rows: sailfish::render_rows,
    },
    Engine {
        name: "maud",
        render_rows: maud::render_rows,
    },
    Engine {
        name: "askama",
        render_rows: askama::render_rows,
    },
    Engine {
        name: "hypertext",
        render_rows: hypertext::render_rows,
    },
];
