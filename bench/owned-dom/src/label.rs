//! ラベル・ID 文字列の生成（bench/csr/fandhe と同一の規則）。
//! `format!` / `core::fmt` を wasm へリンクしないため、10 進変換は手書きにする。

const HEAD: &str = "Row ";
const TAIL: &str = " & \"quoted\" 'single' <script>alert(1)</script>";

fn decimal_digits(id: u32) -> ([u8; 10], usize) {
    let mut digits = [b'0'; 10];
    let mut n = id;
    let mut start = digits.len();
    loop {
        start -= 1;
        if let Some(d) = digits.get_mut(start) {
            *d = b'0' + (n % 10) as u8;
        }
        n /= 10;
        if n == 0 {
            break;
        }
    }
    (digits, start)
}

fn push_id(out: &mut String, id: u32) {
    let (digits, start) = decimal_digits(id);
    for d in digits.get(start..).unwrap_or_default() {
        out.push(char::from(*d));
    }
}

/// 10 進表記の ID。
pub fn id_string(id: u32) -> String {
    let mut s = String::with_capacity(10);
    push_id(&mut s, id);
    s
}

/// XSS 回帰用の特殊文字を含む label。
pub fn build_label(id: u32) -> String {
    let mut label = String::with_capacity(HEAD.len() + 10 + TAIL.len() + 4);
    label.push_str(HEAD);
    push_id(&mut label, id);
    label.push_str(TAIL);
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_csr_fandhe_rule() {
        for id in [0u32, 7, 999, 1000] {
            assert_eq!(
                build_label(id),
                format!("Row {id} & \"quoted\" 'single' <script>alert(1)</script>")
            );
            assert_eq!(id_string(id), id.to_string());
        }
        assert_eq!(id_string(u32::MAX), u32::MAX.to_string());
    }
}
