use crate::config::{Config, InputMethod};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// Số phím Backspace cần gửi trước khi gõ `text`
    pub backspaces: usize,
    /// Chuỗi Unicode cần chèn
    pub text: String,
    /// true nếu muốn nuốt luôn phím gốc người dùng vừa nhấn
    pub consume_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VowelBase {
    A,
    AW, // ă
    AA, // â
    E,
    EE, // ê
    I,
    O,
    OO, // ô
    OW, // ơ
    U,
    UW, // ư
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    None = 0,
    Acute = 1,    // sắc
    Grave = 2,    // huyền
    Hook = 3,     // hỏi
    Tilde = 4,    // ngã
    DotBelow = 5, // nặng
}

const VOWEL_TABLE: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'], // A
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'], // AW
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'], // AA
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'], // E
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'], // EE
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'], // I
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'], // O
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'], // OO
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'], // OW
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'], // U
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'], // UW
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'], // Y
];

const VOWEL_TABLE_UPPER: [[char; 6]; 12] = [
    ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
];

impl VowelBase {
    fn index(self) -> usize {
        self as usize
    }

    fn is_modified(self) -> bool {
        matches!(
            self,
            Self::AW | Self::AA | Self::EE | Self::OO | Self::OW | Self::UW
        )
    }

    fn is_plain(self) -> bool {
        !self.is_modified()
    }

    fn render(self, tone: Tone, upper: bool) -> char {
        if upper {
            VOWEL_TABLE_UPPER[self.index()][tone as usize]
        } else {
            VOWEL_TABLE[self.index()][tone as usize]
        }
    }
}

fn parse_vowel(ch: char) -> Option<(VowelBase, Tone, bool)> {
    for (i, row) in VOWEL_TABLE.iter().enumerate() {
        for (t, &c) in row.iter().enumerate() {
            if c == ch {
                return Some((index_to_base(i), index_to_tone(t), false));
            }
        }
    }
    for (i, row) in VOWEL_TABLE_UPPER.iter().enumerate() {
        for (t, &c) in row.iter().enumerate() {
            if c == ch {
                return Some((index_to_base(i), index_to_tone(t), true));
            }
        }
    }
    None
}

fn index_to_base(i: usize) -> VowelBase {
    match i {
        0 => VowelBase::A,
        1 => VowelBase::AW,
        2 => VowelBase::AA,
        3 => VowelBase::E,
        4 => VowelBase::EE,
        5 => VowelBase::I,
        6 => VowelBase::O,
        7 => VowelBase::OO,
        8 => VowelBase::OW,
        9 => VowelBase::U,
        10 => VowelBase::UW,
        _ => VowelBase::Y,
    }
}

fn index_to_tone(t: usize) -> Tone {
    match t {
        1 => Tone::Acute,
        2 => Tone::Grave,
        3 => Tone::Hook,
        4 => Tone::Tilde,
        5 => Tone::DotBelow,
        _ => Tone::None,
    }
}

#[derive(Debug, Default)]
pub struct Engine {
    /// Chuỗi hiện đang hiển thị trên màn hình cho từ hiện tại
    buffer: Vec<char>,
    /// Lịch sử các từ vừa gõ (tối đa 16 từ) để có thể Backspace về sửa/thêm dấu không cần xóa cả từ
    history: Vec<Vec<char>>,
    /// Ngăn undo cho các thao tác biến đổi gần nhất trong cùng 1 từ
    last_undo_key: Option<(char, Vec<char>)>,
    /// Đã hủy biến đổi trong từ này (khi người dùng lặp phím để giữ nguyên tiếng Anh)
    raw_mode: bool,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.history.clear();
        self.last_undo_key = None;
        self.raw_mode = false;
    }

    fn clear_word(&mut self) {
        self.buffer.clear();
        self.last_undo_key = None;
        self.raw_mode = false;
    }

    pub fn backspace(&mut self) {
        self.last_undo_key = None;
        if !self.buffer.is_empty() {
            self.buffer.pop();
            if self.buffer.is_empty() {
                self.raw_mode = false;
            }
        } else if let Some(prev) = self.history.pop() {
            // Backspace vừa xóa ký tự phân cách (Space/dấu câu) -> khôi phục từ liền trước để thêm/sửa dấu
            self.buffer = prev;
            self.raw_mode = false;
        }
    }

    /// Xử lý phím kết thúc từ (space, enter, tab, dấu câu...) và mở rộng gõ tắt nếu khớp.
    #[cfg(test)]
    pub fn process_boundary(&mut self, cfg: &Config) -> Option<Edit> {
        self.process_boundary_ex(cfg, false)
    }

    pub fn process_boundary_ex(&mut self, cfg: &Config, is_game: bool) -> Option<Edit> {
        let mut committed = self.buffer.clone();
        let result = if cfg.macro_enabled && !self.buffer.is_empty() {
            let word: String = self.buffer.iter().collect();
            let lower = word.to_lowercase();
            let lookup = if is_game {
                cfg.game_macros
                    .get(&word)
                    .or_else(|| cfg.game_macros.get(&lower))
                    .or_else(|| cfg.macros.get(&word))
                    .or_else(|| cfg.macros.get(&lower))
            } else {
                cfg.macros
                    .get(&word)
                    .or_else(|| cfg.macros.get(&lower))
            };
            lookup.map(|replacement| {
                committed = replacement.chars().collect();
                Edit {
                    backspaces: self.buffer.len(),
                    text: replacement.clone(),
                    consume_key: false,
                }
            })
        } else {
            None
        };
        if !committed.is_empty() {
            if self.history.len() >= 16 {
                self.history.remove(0);
            }
            self.history.push(committed);
        }
        self.clear_word();
        result
    }

    /// Xử lý một ký tự in được người dùng vừa nhấn.
    /// `allow_standalone_w` truyền `false` trong Game Mode để tránh biến phím `w` thành `ư`.
    #[cfg(test)]
    pub fn process_char(&mut self, ch: char, cfg: &Config) -> Option<Edit> {
        self.process_char_ex(ch, cfg, cfg.standalone_w)
    }

    pub fn process_char_ex(
        &mut self,
        ch: char,
        cfg: &Config,
        allow_standalone_w: bool,
    ) -> Option<Edit> {
        // Nếu người dùng vừa nhấn lại đúng phím biến đổi để undo (vd: aaa -> aa, ass -> as)
        if let Some((prev_key, prev_buf)) = self.last_undo_key.clone() {
            if prev_key.eq_ignore_ascii_case(&ch) {
                let backspaces = self.buffer.len();
                let mut reverted = prev_buf;
                reverted.push(ch);
                let text: String = reverted.iter().collect();
                self.buffer = reverted;
                self.last_undo_key = None;
                self.raw_mode = true;
                return Some(Edit {
                    backspaces,
                    text,
                    consume_key: true,
                });
            }
        }

        if self.raw_mode {
            self.buffer.push(ch);
            self.last_undo_key = None;
            return None;
        }

        let lower = ch.to_ascii_lowercase();
        let mut next = self.buffer.clone();
        let mut transformed = false;

        if cfg.spell_check && !self.buffer.is_empty() && !looks_like_vietnamese(&self.buffer) {
            self.buffer.push(ch);
            self.last_undo_key = None;
            return None;
        }

        match cfg.input_method {
            InputMethod::Telex | InputMethod::SimpleTelex => {
                let enable_standalone_w =
                    cfg.input_method == InputMethod::Telex && allow_standalone_w;
                if let Some(tone) = telex_tone(lower) {
                    if can_apply_tone(&next, cfg.free_tone) {
                        transformed = apply_tone(&mut next, tone, cfg.modern_tone);
                    }
                } else if lower == 'z' {
                    transformed = apply_tone(&mut next, Tone::None, cfg.modern_tone);
                } else if lower == 'd' {
                    transformed = apply_dd(&mut next);
                } else if lower == 'w' {
                    transformed =
                        apply_telex_w(&mut next, ch.is_uppercase(), enable_standalone_w);
                    if transformed {
                        rebalance_tone(&mut next, cfg.modern_tone);
                    }
                } else if matches!(lower, 'a' | 'e' | 'o') {
                    transformed = apply_telex_hat(&mut next, lower);
                    if transformed {
                        rebalance_tone(&mut next, cfg.modern_tone);
                    }
                }
            }
            InputMethod::Vni => {
                if let Some(tone) = vni_tone(ch) {
                    if can_apply_tone(&next, cfg.free_tone) {
                        transformed = apply_tone(&mut next, tone, cfg.modern_tone);
                    }
                } else if ch == '0' {
                    transformed = apply_tone(&mut next, Tone::None, cfg.modern_tone);
                } else if ch == '9' {
                    transformed = apply_dd(&mut next);
                } else if ch == '6' {
                    transformed = apply_vni_6(&mut next);
                } else if ch == '7' {
                    transformed = apply_vni_7(&mut next);
                } else if ch == '8' {
                    transformed = apply_vni_8(&mut next);
                }
            }
            InputMethod::Viqr => {
                if let Some(tone) = viqr_tone(ch) {
                    if can_apply_tone(&next, cfg.free_tone) {
                        transformed = apply_tone(&mut next, tone, cfg.modern_tone);
                    }
                } else if ch == '0' {
                    transformed = apply_tone(&mut next, Tone::None, cfg.modern_tone);
                } else if ch == 'd' || ch == 'D' {
                    transformed = apply_dd(&mut next);
                } else if ch == '^' {
                    transformed = apply_vni_6(&mut next);
                } else if ch == '+' {
                    transformed = apply_vni_7(&mut next);
                } else if ch == '(' {
                    transformed = apply_vni_8(&mut next);
                }
            }
        }

        if transformed && next != self.buffer {
            let edit = diff_edit(&self.buffer, &next);
            self.last_undo_key = Some((ch, self.buffer.clone()));
            self.buffer = next;
            return Some(edit);
        }

        // Không biến đổi: nếu vừa gõ thêm nguyên âm và từ đang có dấu thì tái đặt dấu
        self.last_undo_key = None;
        next.push(ch);
        if parse_vowel(ch).is_some() {
            if let Some(rebalanced) = rebalance_tone(&mut next, cfg.modern_tone) {
                let _ = rebalanced;
                let edit = diff_edit(&self.buffer, &next);
                self.buffer = next;
                return Some(edit);
            }
        }

        self.buffer.push(ch);
        None
    }
}

fn diff_edit(old: &[char], new: &[char]) -> Edit {
    let common = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
    Edit {
        backspaces: old.len() - common,
        text: new[common..].iter().collect(),
        consume_key: true,
    }
}

fn telex_tone(lower: char) -> Option<Tone> {
    match lower {
        's' => Some(Tone::Acute),
        'f' => Some(Tone::Grave),
        'r' => Some(Tone::Hook),
        'x' => Some(Tone::Tilde),
        'j' => Some(Tone::DotBelow),
        _ => None,
    }
}

fn vni_tone(ch: char) -> Option<Tone> {
    match ch {
        '1' => Some(Tone::Acute),
        '2' => Some(Tone::Grave),
        '3' => Some(Tone::Hook),
        '4' => Some(Tone::Tilde),
        '5' => Some(Tone::DotBelow),
        _ => None,
    }
}

fn viqr_tone(ch: char) -> Option<Tone> {
    match ch {
        '\'' => Some(Tone::Acute),
        '`' => Some(Tone::Grave),
        '?' => Some(Tone::Hook),
        '~' => Some(Tone::Tilde),
        '.' => Some(Tone::DotBelow),
        _ => None,
    }
}

fn can_apply_tone(buf: &[char], free_tone: bool) -> bool {
    if buf.is_empty() {
        return false;
    }
    if free_tone {
        return buf.iter().any(|&c| parse_vowel(c).is_some());
    }
    parse_vowel(*buf.last().unwrap()).is_some()
}

/// Kiểm tra nhanh để tránh biến đổi các từ tiếng Anh có cụm phụ âm đầu không tồn tại trong tiếng Việt.
fn looks_like_vietnamese(buf: &[char]) -> bool {
    let first_non_vowel = buf
        .iter()
        .take_while(|&&c| parse_vowel(c).is_none())
        .map(|c| c.to_ascii_lowercase())
        .collect::<String>();

    if first_non_vowel.is_empty() {
        return true;
    }

    matches!(
        first_non_vowel.as_str(),
        "b" | "c"
            | "ch"
            | "d"
            | "đ"
            | "g"
            | "gh"
            | "gi"
            | "h"
            | "k"
            | "kh"
            | "l"
            | "m"
            | "n"
            | "ng"
            | "ngh"
            | "nh"
            | "p"
            | "ph"
            | "q"
            | "qu"
            | "r"
            | "s"
            | "t"
            | "th"
            | "tr"
            | "v"
            | "x"
    )
}

fn apply_dd(buf: &mut [char]) -> bool {
    // Chỉ biến đổi chữ d/D ở đầu từ
    let Some(first) = buf.first_mut() else {
        return false;
    };
    match *first {
        'd' => {
            *first = 'đ';
            true
        }
        'D' => {
            *first = 'Đ';
            true
        }
        _ => false,
    }
}

fn apply_telex_hat(buf: &mut [char], lower: char) -> bool {
    let target = match lower {
        'a' => (VowelBase::A, VowelBase::AA),
        'e' => (VowelBase::E, VowelBase::EE),
        'o' => (VowelBase::O, VowelBase::OO),
        _ => return false,
    };
    for c in buf.iter_mut().rev() {
        if let Some((base, tone, upper)) = parse_vowel(*c) {
            if base == target.0 {
                *c = target.1.render(tone, upper);
                return true;
            }
        }
    }
    false
}

fn apply_telex_w(buf: &mut Vec<char>, is_upper: bool, allow_standalone_w: bool) -> bool {
    // 1. Nếu có cụm uo -> ưu + ơ (vd: truowng -> trương, nguoiw -> người)
    if apply_uo_horn(buf) {
        return true;
    }
    // 2. Nếu có cụm ua (không tính "qu" vì đã bị vowel_positions lọc ra) -> ưa
    //    Khắc phục lỗi gõ cả từ rồi mới gõ dấu: "nuawx" / "nuaxw" -> "nữa" (không phải "nuẵ")
    if apply_ua_horn(buf) {
        return true;
    }
    // 3. Nếu có cụm uu -> ưu (KHÔNG bao giờ ra "uư"!)
    //    Vd: "luuw" -> "lưu", "cuuws" -> "cứu", "huuwx" -> "hữu", "uuw" -> "ưu"
    if apply_uu_horn(buf) {
        return true;
    }
    // 4. Ngược lại biến đổi nguyên âm cuối cùng thuộc {a, o, u}
    for c in buf.iter_mut().rev() {
        if let Some((base, tone, upper)) = parse_vowel(*c) {
            let new_base = match base {
                VowelBase::A => Some(VowelBase::AW),
                VowelBase::O => Some(VowelBase::OW),
                VowelBase::U => Some(VowelBase::UW),
                _ => None,
            };
            if let Some(nb) = new_base {
                *c = nb.render(tone, upper);
                return true;
            }
        }
    }
    // 5. w đứng riêng -> ư CHỈ KHI allow_standalone_w được bật (tránh lỗi phím W trong game!)
    if allow_standalone_w {
        let has_vowel = buf.iter().any(|&c| parse_vowel(c).is_some());
        if !has_vowel {
            buf.push(if is_upper { 'Ư' } else { 'ư' });
            return true;
        }
    }
    false
}

fn apply_uu_horn(buf: &mut [char]) -> bool {
    let vowels = vowel_positions(buf);
    if vowels.len() < 2 {
        return false;
    }
    for win in vowels.windows(2).rev() {
        let (i1, i2) = (win[0], win[1]);
        if i2 != i1 + 1 {
            continue;
        }
        let Some((b1, t1, u1)) = parse_vowel(buf[i1]) else {
            continue;
        };
        let Some((b2, _, _)) = parse_vowel(buf[i2]) else {
            continue;
        };
        if b1 == VowelBase::U && b2 == VowelBase::U {
            buf[i1] = VowelBase::UW.render(t1, u1);
            return true;
        }
    }
    false
}

fn apply_ua_horn(buf: &mut [char]) -> bool {
    let vowels = vowel_positions(buf);
    if vowels.len() < 2 {
        return false;
    }
    for win in vowels.windows(2).rev() {
        let (i1, i2) = (win[0], win[1]);
        if i2 != i1 + 1 {
            continue;
        }
        let Some((b1, t1, u1)) = parse_vowel(buf[i1]) else {
            continue;
        };
        let Some((b2, _, _)) = parse_vowel(buf[i2]) else {
            continue;
        };
        if b1 == VowelBase::U && b2 == VowelBase::A {
            buf[i1] = VowelBase::UW.render(t1, u1);
            return true;
        }
    }
    false
}

fn apply_vni_6(buf: &mut [char]) -> bool {
    for c in buf.iter_mut().rev() {
        if let Some((base, tone, upper)) = parse_vowel(*c) {
            let nb = match base {
                VowelBase::A => Some(VowelBase::AA),
                VowelBase::E => Some(VowelBase::EE),
                VowelBase::O => Some(VowelBase::OO),
                _ => None,
            };
            if let Some(nb) = nb {
                *c = nb.render(tone, upper);
                return true;
            }
        }
    }
    false
}

fn apply_vni_7(buf: &mut [char]) -> bool {
    if apply_uo_horn(buf) {
        return true;
    }
    for c in buf.iter_mut().rev() {
        if let Some((base, tone, upper)) = parse_vowel(*c) {
            let nb = match base {
                VowelBase::O => Some(VowelBase::OW),
                VowelBase::U => Some(VowelBase::UW),
                _ => None,
            };
            if let Some(nb) = nb {
                *c = nb.render(tone, upper);
                return true;
            }
        }
    }
    false
}

fn apply_vni_8(buf: &mut [char]) -> bool {
    for c in buf.iter_mut().rev() {
        if let Some((base, tone, upper)) = parse_vowel(*c) {
            if base == VowelBase::A {
                *c = VowelBase::AW.render(tone, upper);
                return true;
            }
        }
    }
    false
}

fn apply_uo_horn(buf: &mut [char]) -> bool {
    let vowels = vowel_positions(buf);
    if vowels.len() < 2 {
        return false;
    }
    for win in vowels.windows(2).rev() {
        let (i1, i2) = (win[0], win[1]);
        if i2 != i1 + 1 {
            continue;
        }
        let Some((b1, t1, u1)) = parse_vowel(buf[i1]) else {
            continue;
        };
        let Some((b2, t2, u2)) = parse_vowel(buf[i2]) else {
            continue;
        };
        if matches!(b1, VowelBase::U | VowelBase::UW) && b2 == VowelBase::O {
            buf[i1] = VowelBase::UW.render(t1, u1);
            buf[i2] = VowelBase::OW.render(t2, u2);
            return true;
        }
    }
    false
}

fn vowel_positions(buf: &[char]) -> Vec<usize> {
    let mut pos: Vec<usize> = buf
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| parse_vowel(c).map(|_| i))
        .collect();

    // Bỏ qua 'u' trong "qu" nếu còn nguyên âm khác
    if pos.len() >= 2 && pos[0] == 1 && buf[0].eq_ignore_ascii_case(&'q') {
        if let Some((VowelBase::U, _, _)) = parse_vowel(buf[pos[0]]) {
            pos.remove(0);
        }
    }
    // Bỏ qua 'i' trong "gi" nếu còn nguyên âm khác
    if pos.len() >= 2 && pos[0] == 1 && buf[0].eq_ignore_ascii_case(&'g') {
        if let Some((VowelBase::I, _, _)) = parse_vowel(buf[pos[0]]) {
            pos.remove(0);
        }
    }
    pos
}

fn find_tone_target(buf: &[char], modern_tone: bool) -> Option<usize> {
    let pos = vowel_positions(buf);
    if pos.is_empty() {
        return None;
    }
    if pos.len() == 1 {
        return Some(pos[0]);
    }

    // Ưu tiên nguyên âm có dấu mũ/móc (â, ă, ê, ô, ơ, ư); nếu có 2 (vd: ươ) thì chọn cái sau
    let modified: Vec<usize> = pos
        .iter()
        .copied()
        .filter(|&i| parse_vowel(buf[i]).is_some_and(|(b, _, _)| b.is_modified()))
        .collect();
    if let Some(&last_mod) = modified.last() {
        return Some(last_mod);
    }

    let has_final_consonant = pos.last().is_some_and(|&last| last < buf.len() - 1);
    if has_final_consonant {
        // Âm tiết đóng: đặt dấu vào nguyên âm gần cuối (vd: hoàn, toán, hoàng)
        return Some(*pos.last().unwrap());
    }

    if pos.len() >= 3 {
        return Some(pos[1]);
    }

    // 2 nguyên âm, âm tiết mở
    let (i1, i2) = (pos[0], pos[1]);
    let b1 = parse_vowel(buf[i1]).unwrap().0;
    let b2 = parse_vowel(buf[i2]).unwrap().0;
    let is_oa_oe_uy = (b1 == VowelBase::O && matches!(b2, VowelBase::A | VowelBase::E))
        || (b1 == VowelBase::U && b2 == VowelBase::Y);

    if b1.is_plain() && b2.is_plain() && is_oa_oe_uy && modern_tone {
        Some(i2)
    } else {
        Some(i1)
    }
}

fn apply_tone(buf: &mut [char], tone: Tone, modern_tone: bool) -> bool {
    let Some(target_idx) = find_tone_target(buf, modern_tone) else {
        return false;
    };
    let mut changed = false;
    for i in vowel_positions(buf) {
        if let Some((base, cur_tone, upper)) = parse_vowel(buf[i]) {
            let new_tone = if i == target_idx { tone } else { Tone::None };
            if cur_tone != new_tone {
                buf[i] = base.render(new_tone, upper);
                changed = true;
            }
        }
    }
    changed
}

fn rebalance_tone(buf: &mut [char], modern_tone: bool) -> Option<()> {
    let existing = vowel_positions(buf).into_iter().find_map(|i| {
        let (_, t, _) = parse_vowel(buf[i])?;
        (t != Tone::None).then_some(t)
    })?;
    if apply_tone(buf, existing, modern_tone) {
        Some(())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_word(input: &str, cfg: &Config) -> String {
        let mut engine = Engine::new();
        let mut out: Vec<char> = Vec::new();
        for ch in input.chars() {
            match engine.process_char(ch, cfg) {
                Some(edit) => {
                    for _ in 0..edit.backspaces {
                        out.pop();
                    }
                    out.extend(edit.text.chars());
                    if !edit.consume_key {
                        out.push(ch);
                    }
                }
                None => out.push(ch),
            }
        }
        out.into_iter().collect()
    }

    #[test]
    fn telex_basic_and_complex() {
        let mut cfg = Config::default();
        cfg.standalone_w = true;
        assert_eq!(type_word("tieengs", &cfg), "tiếng");
        assert_eq!(type_word("vieetj", &cfg), "việt");
        assert_eq!(type_word("Vieetj", &cfg), "Việt");
        assert_eq!(type_word("nguowif", &cfg), "người");
        assert_eq!(type_word("truowngf", &cfg), "trường");
        assert_eq!(type_word("dduwowcj", &cfg), "được");
        assert_eq!(type_word("quas", &cfg), "quá");
        assert_eq!(type_word("gias", &cfg), "giá");
        assert_eq!(type_word("gif", &cfg), "gì");
        assert_eq!(type_word("w", &cfg), "ư");
    }

    #[test]
    fn type_whole_word_then_marks() {
        let cfg = Config::default(); // standalone_w = false
        // Lỗi người dùng gặp: "nuawx" / "nuaxw" từng ra "nuẵ" thay vì "nữa"
        assert_eq!(type_word("nuawx", &cfg), "nữa");
        assert_eq!(type_word("nuaxw", &cfg), "nữa");
        assert_eq!(type_word("nuwax", &cfg), "nữa");
        assert_eq!(type_word("cuawr", &cfg), "cửa");
        assert_eq!(type_word("luawr", &cfg), "lửa");
        assert_eq!(type_word("muaw", &cfg), "mưa");
        assert_eq!(type_word("chuaw", &cfg), "chưa");
        assert_eq!(type_word("suawx", &cfg), "sữa");
        assert_eq!(type_word("nhuawj", &cfg), "nhựa");
        // Đảm bảo "qu" vẫn coi 'u' là phụ âm đầu: "quang" + w -> "quăng"
        assert_eq!(type_word("quawng", &cfg), "quăng");
        assert_eq!(type_word("quangw", &cfg), "quăng");
        // Đảm bảo KHÔNG BAO GIỜ ra "uư" thay vì "ưu" khi gõ hết rồi mới gõ w/dấu
        assert_eq!(type_word("uuw", &cfg), "ưu");
        assert_eq!(type_word("luuw", &cfg), "lưu");
        assert_eq!(type_word("cuuws", &cfg), "cứu");
        assert_eq!(type_word("cuusw", &cfg), "cứu");
        assert_eq!(type_word("huuwx", &cfg), "hữu");
        assert_eq!(type_word("huuxw", &cfg), "hữu");
        assert_eq!(type_word("muuw", &cfg), "mưu");
        assert_eq!(type_word("tuuwr", &cfg), "tửu");
        assert_eq!(type_word("nguuw", &cfg), "ngưu");
        assert_eq!(type_word("tuwuw", &cfg), "tưư"); // edge: explicit u after ư keeps original
        // Gõ hết từ rồi mới gõ w/dấu với uo
        assert_eq!(type_word("nguoiwf", &cfg), "người");
        assert_eq!(type_word("nguoifw", &cfg), "người");
        assert_eq!(type_word("dduocjw", &cfg), "được");
    }

    #[test]
    fn game_safe_standalone_w_disabled() {
        let cfg = Config::default(); // standalone_w = false
        assert_eq!(type_word("w", &cfg), "w");
        assert_eq!(type_word("win", &cfg), "win");
        assert_eq!(type_word("with", &cfg), "with");
        assert_eq!(type_word("uw", &cfg), "ư");
        assert_eq!(type_word("aw", &cfg), "ă");
        assert_eq!(type_word("ow", &cfg), "ơ");
        assert_eq!(type_word("nguowif", &cfg), "người");
        assert_eq!(type_word("dduwowcj", &cfg), "được");
    }

    #[test]
    fn telex_modern_vs_old_tone() {
        let mut cfg = Config::default();
        cfg.modern_tone = true;
        assert_eq!(type_word("hoaf", &cfg), "hoà");
        assert_eq!(type_word("thuys", &cfg), "thuý");

        cfg.modern_tone = false;
        assert_eq!(type_word("hoaf", &cfg), "hòa");
        assert_eq!(type_word("thuys", &cfg), "thúy");
    }

    #[test]
    fn telex_undo_and_english_guard() {
        let cfg = Config::default();
        assert_eq!(type_word("aaa", &cfg), "aa");
        assert_eq!(type_word("ass", &cfg), "as");
        assert_eq!(type_word("class", &cfg), "class");
        assert_eq!(type_word("print", &cfg), "print");
    }

    #[test]
    fn vni_basic() {
        let mut cfg = Config::default();
        cfg.input_method = InputMethod::Vni;
        assert_eq!(type_word("tie6ng1", &cfg), "tiếng");
        assert_eq!(type_word("vie6t5", &cfg), "việt");
        assert_eq!(type_word("d9u7o7c5", &cfg), "được");
        assert_eq!(type_word("hoa2", &cfg), "hoà");
    }

    #[test]
    fn viqr_basic() {
        let mut cfg = Config::default();
        cfg.input_method = InputMethod::Viqr;
        assert_eq!(type_word("tie^ng'", &cfg), "tiếng");
        assert_eq!(type_word("vie^t.", &cfg), "việt");
        assert_eq!(type_word("ddu+o+c.", &cfg), "được");
    }

    #[test]
    fn macro_expansion() {
        let cfg = Config::default();
        let mut engine = Engine::new();
        engine.process_char('v', &cfg);
        engine.process_char('n', &cfg);
        let edit = engine.process_boundary(&cfg).unwrap();
        assert_eq!(edit.backspaces, 2);
        assert_eq!(edit.text, "Việt Nam");
    }

    #[test]
    fn context_aware_game_macros() {
        let cfg = Config::default();
        let mut engine = Engine::new();

        // Ngoài game: "gg" không bị biến thành "good game"; "ggl" -> "Google"
        engine.process_char('g', &cfg);
        engine.process_char('g', &cfg);
        assert!(engine.process_boundary_ex(&cfg, false).is_none());

        for ch in "ggl".chars() {
            engine.process_char(ch, &cfg);
        }
        let g = engine.process_boundary_ex(&cfg, false).unwrap();
        assert_eq!(g.text, "Google");

        // Trong game: "gg" -> "good game"
        engine.process_char('g', &cfg);
        engine.process_char('g', &cfg);
        let gm = engine.process_boundary_ex(&cfg, true).unwrap();
        assert_eq!(gm.text, "good game");
    }

    #[test]
    fn backspace_restores_previous_word_for_tone() {
        let cfg = Config::default();
        let mut engine = Engine::new();
        // Gõ "tieeng" ("tiêng") + Space -> quên dấu -> Backspace về cuối "tiêng" -> gõ "s" -> "tiếng"
        let mut out: Vec<char> = Vec::new();
        for ch in "tieeng".chars() {
            if let Some(e) = engine.process_char(ch, &cfg) {
                for _ in 0..e.backspaces {
                    out.pop();
                }
                out.extend(e.text.chars());
            } else {
                out.push(ch);
            }
        }
        engine.process_boundary(&cfg);
        out.push(' ');
        // Xóa dấu cách -> khôi phục buffer "tiêng"
        engine.backspace();
        out.pop();
        let edit = engine.process_char('s', &cfg).expect("must add tone after backspace");
        for _ in 0..edit.backspaces {
            out.pop();
        }
        out.extend(edit.text.chars());
        let final_str: String = out.into_iter().collect();
        assert_eq!(final_str, "tiếng");
    }
}
