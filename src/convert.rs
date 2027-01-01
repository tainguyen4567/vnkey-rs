/// Chuyển đổi bảng mã và chuẩn hóa văn bản tiếng Việt (dùng cho Clipboard Toolkit).

const ACCENT_MAP: &[(char, char)] = &[
    ('à', 'a'), ('á', 'a'), ('ả', 'a'), ('ã', 'a'), ('ạ', 'a'),
    ('ă', 'a'), ('ằ', 'a'), ('ắ', 'a'), ('ẳ', 'a'), ('ẵ', 'a'), ('ặ', 'a'),
    ('â', 'a'), ('ầ', 'a'), ('ấ', 'a'), ('ẩ', 'a'), ('ẫ', 'a'), ('ậ', 'a'),
    ('è', 'e'), ('é', 'e'), ('ẻ', 'e'), ('ẽ', 'e'), ('ẹ', 'e'),
    ('ê', 'e'), ('ề', 'e'), ('ế', 'e'), ('ể', 'e'), ('ễ', 'e'), ('ệ', 'e'),
    ('ì', 'i'), ('í', 'i'), ('ỉ', 'i'), ('ĩ', 'i'), ('ị', 'i'),
    ('ò', 'o'), ('ó', 'o'), ('ỏ', 'o'), ('õ', 'o'), ('ọ', 'o'),
    ('ô', 'o'), ('ồ', 'o'), ('ố', 'o'), ('ổ', 'o'), ('ỗ', 'o'), ('ộ', 'o'),
    ('ơ', 'o'), ('ờ', 'o'), ('ớ', 'o'), ('ở', 'o'), ('ỡ', 'o'), ('ợ', 'o'),
    ('ù', 'u'), ('ú', 'u'), ('ủ', 'u'), ('ũ', 'u'), ('ụ', 'u'),
    ('ư', 'u'), ('ừ', 'u'), ('ứ', 'u'), ('ử', 'u'), ('ữ', 'u'), ('ự', 'u'),
    ('ỳ', 'y'), ('ý', 'y'), ('ỷ', 'y'), ('ỹ', 'y'), ('ỵ', 'y'),
    ('đ', 'd'),
    ('À', 'A'), ('Á', 'A'), ('Ả', 'A'), ('Ã', 'A'), ('Ạ', 'A'),
    ('Ă', 'A'), ('Ằ', 'A'), ('Ắ', 'A'), ('Ẳ', 'A'), ('Ẵ', 'A'), ('Ặ', 'A'),
    ('Â', 'A'), ('Ầ', 'A'), ('Ấ', 'A'), ('Ẩ', 'A'), ('Ẫ', 'A'), ('Ậ', 'A'),
    ('È', 'E'), ('É', 'E'), ('Ẻ', 'E'), ('Ẽ', 'E'), ('Ẹ', 'E'),
    ('Ê', 'E'), ('Ề', 'E'), ('Ế', 'E'), ('Ể', 'E'), ('Ễ', 'E'), ('Ệ', 'E'),
    ('Ì', 'I'), ('Í', 'I'), ('Ỉ', 'I'), ('Ĩ', 'I'), ('Ị', 'I'),
    ('Ò', 'O'), ('Ó', 'O'), ('Ỏ', 'O'), ('Õ', 'O'), ('Ọ', 'O'),
    ('Ô', 'O'), ('Ồ', 'O'), ('Ố', 'O'), ('Ổ', 'O'), ('Ỗ', 'O'), ('Ộ', 'O'),
    ('Ơ', 'O'), ('Ờ', 'O'), ('Ớ', 'O'), ('Ở', 'O'), ('Ỡ', 'O'), ('Ợ', 'O'),
    ('Ù', 'U'), ('Ú', 'U'), ('Ủ', 'U'), ('Ũ', 'U'), ('Ụ', 'U'),
    ('Ư', 'U'), ('Ừ', 'U'), ('Ứ', 'U'), ('Ử', 'U'), ('Ữ', 'U'), ('Ự', 'U'),
    ('Ỳ', 'Y'), ('Ý', 'Y'), ('Ỷ', 'Y'), ('Ỹ', 'Y'), ('Ỵ', 'Y'),
    ('Đ', 'D'),
];

/// Ánh xạ Unicode <-> VNI Windows (chuỗi ký tự đặc trưng)
const VNI_PAIRS: &[(char, &str)] = &[
    ('à', "aø"), ('á', "aù"), ('ả', "aû"), ('ã', "aõ"), ('ạ', "aï"),
    ('ă', "aê"), ('ằ', "aè"), ('ắ', "aé"), ('ẳ', "aú"), ('ẵ', "aü"), ('ặ', "aë"),
    ('â', "aâ"), ('ầ', "aà"), ('ấ', "aá"), ('ẩ', "aå"), ('ẫ', "aã"), ('ậ', "aä"),
    ('đ', "ñ"),
    ('è', "eø"), ('é', "eù"), ('ẻ', "eû"), ('ẽ', "eõ"), ('ẹ', "eï"),
    ('ê', "eâ"), ('ề', "eà"), ('ế', "eá"), ('ể', "eå"), ('ễ', "eã"), ('ệ', "eä"),
    ('ì', "ì"),  ('í', "í"),  ('ỉ', "æ"),  ('ĩ', "ó"),  ('ị', "ò"),
    ('ò', "oø"), ('ó', "où"), ('ỏ', "oû"), ('õ', "oõ"), ('ọ', "oï"),
    ('ô', "oâ"), ('ồ', "oà"), ('ố', "oá"), ('ổ', "oå"), ('ỗ', "oã"), ('ộ', "oä"),
    ('ơ', "ô"),  ('ờ', "ôø"), ('ớ', "ôù"), ('ở', "ôû"), ('ỡ', "ôõ"), ('ợ', "ôï"),
    ('ù', "uø"), ('ú', "uù"), ('ủ', "uû"), ('ũ', "uõ"), ('ụ', "uï"),
    ('ư', "ö"),  ('ừ', "öø"), ('ứ', "öù"), ('ử', "öû"), ('ữ', "öõ"), ('ự', "öï"),
    ('ỳ', "yø"), ('ý', "yù"), ('ỷ', "yû"), ('ỹ', "yõ"), ('ỵ', "î"),
    ('Đ', "Ñ"),
];

pub fn strip_accents(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if let Some(&(_, plain)) = ACCENT_MAP.iter().find(|&&(c, _)| c == ch) {
            out.push(plain);
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn to_upper(input: &str) -> String {
    input.to_uppercase()
}

pub fn to_lower(input: &str) -> String {
    input.to_lowercase()
}

pub fn to_title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cap_next = true;
    for ch in input.chars() {
        if ch.is_whitespace() || ch.is_ascii_punctuation() {
            cap_next = true;
            out.push(ch);
        } else if cap_next {
            for u in ch.to_uppercase() {
                out.push(u);
            }
            cap_next = false;
        } else {
            for l in ch.to_lowercase() {
                out.push(l);
            }
        }
    }
    out
}

pub fn unicode_to_vni(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        if let Some(&(_, vni)) = VNI_PAIRS.iter().find(|&&(u, _)| u == ch) {
            out.push_str(vni);
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn vni_to_unicode(input: &str) -> String {
    let mut result = input.to_string();
    // Thay thế chuỗi dài (2 ký tự) trước để tránh trùng chuỗi 1 ký tự
    let mut pairs: Vec<(char, &str)> = VNI_PAIRS.to_vec();
    pairs.sort_by(|a, b| b.1.chars().count().cmp(&a.1.chars().count()));
    for (u, vni) in pairs {
        if vni.chars().count() > 1 {
            result = result.replace(vni, &u.to_string());
        }
    }
    for (u, vni) in VNI_PAIRS {
        if vni.chars().count() == 1 && vni != &u.to_string() {
            result = result.replace(vni, &u.to_string());
        }
    }
    result
}

/// Xóa khoảng trắng thừa liên tiếp và trim hai đầu.
pub fn normalize_spaces(input: &str) -> String {
    input
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Ánh xạ Unicode -> TCVN3 (ABC) cho các ký tự tiếng Việt phổ biến.
const TCVN3_PAIRS: &[(char, char)] = &[
    ('à', '\u{00B5}'), ('ả', '\u{00B6}'), ('ã', '\u{00B7}'), ('á', '\u{00B8}'), ('ạ', '\u{00B9}'),
    ('ă', '\u{00A8}'), ('ằ', '\u{00BB}'), ('ẳ', '\u{00BC}'), ('ẵ', '\u{00BD}'), ('ắ', '\u{00BE}'), ('ặ', '\u{00C6}'),
    ('â', '\u{00A9}'), ('ầ', '\u{00C7}'), ('ẩ', '\u{00C8}'), ('ẫ', '\u{00C9}'), ('ấ', '\u{00CA}'), ('ậ', '\u{00CB}'),
    ('đ', '\u{00AE}'), ('Đ', '\u{00A7}'),
    ('è', '\u{00CC}'), ('ẻ', '\u{00CE}'), ('ẽ', '\u{00CF}'), ('é', '\u{00D0}'), ('ẹ', '\u{00D1}'),
    ('ê', '\u{00AA}'), ('ề', '\u{00D2}'), ('ể', '\u{00D3}'), ('ễ', '\u{00D4}'), ('ế', '\u{00D5}'), ('ệ', '\u{00D6}'),
    ('ì', '\u{00D7}'), ('ỉ', '\u{00D8}'), ('ĩ', '\u{00DC}'), ('í', '\u{00DD}'), ('ị', '\u{00DE}'),
    ('ò', '\u{00DF}'), ('ỏ', '\u{00E1}'), ('õ', '\u{00E2}'), ('ó', '\u{00E3}'), ('ọ', '\u{00E4}'),
    ('ô', '\u{00AB}'), ('ồ', '\u{00E5}'), ('ổ', '\u{00E6}'), ('ỗ', '\u{00E7}'), ('ố', '\u{00E8}'), ('ộ', '\u{00E9}'),
    ('ơ', '\u{00AC}'), ('ờ', '\u{00EA}'), ('ở', '\u{00EB}'), ('ỡ', '\u{00EC}'), ('ớ', '\u{00ED}'), ('ợ', '\u{00EE}'),
    ('ù', '\u{00EF}'), ('ủ', '\u{00F1}'), ('ũ', '\u{00F2}'), ('ú', '\u{00F3}'), ('ụ', '\u{00F4}'),
    ('ư', '\u{00AD}'), ('ừ', '\u{00F5}'), ('ử', '\u{00F6}'), ('ữ', '\u{00F7}'), ('ứ', '\u{00F8}'), ('ự', '\u{00F9}'),
    ('ỳ', '\u{00FA}'), ('ỷ', '\u{00FB}'), ('ỹ', '\u{00FC}'), ('ý', '\u{00FD}'), ('ỵ', '\u{00FE}'),
    ('Ă', '\u{00A1}'), ('Â', '\u{00A2}'), ('Ê', '\u{00A3}'), ('Ô', '\u{00A4}'), ('Ơ', '\u{00A5}'), ('Ư', '\u{00A6}'),
];

pub fn unicode_to_tcvn3(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if let Some(&(_, mapped)) = TCVN3_PAIRS.iter().find(|&&(u, _)| u == ch) {
            out.push(mapped);
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_and_case() {
        assert_eq!(strip_accents("Tiếng Việt Đẹp"), "Tieng Viet Dep");
        assert_eq!(to_title_case("việt nam vô địch"), "Việt Nam Vô Địch");
        assert_eq!(to_upper("tiếng việt"), "TIẾNG VIỆT");
        assert_eq!(to_lower("TIẾNG VIỆT"), "tiếng việt");
        assert_eq!(normalize_spaces("  xin   chào   bạn  "), "xin chào bạn");
    }

    #[test]
    fn vni_roundtrip_sample() {
        let s = "tiếng việt được";
        let vni = unicode_to_vni(s);
        assert_eq!(vni_to_unicode(&vni), s);
        assert_ne!(unicode_to_tcvn3("tiếng việt"), "tiếng việt");
    }
}
