use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMethod {
    Telex,
    /// Telex chuẩn game: giữ nguyên chữ `w` đơn (chỉ `uw` -> `ư`, `aw` -> `ă`, `ow` -> `ơ`)
    SimpleTelex,
    Vni,
    Viqr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hotkey {
    AltZ,
    CtrlShift,
    CapsLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppMode {
    Vi,
    En,
    Game,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub input_method: InputMethod,
    /// true: kiểu mới (oà, uý); false: kiểu cũ (òa, úy)
    pub modern_tone: bool,
    pub free_tone: bool,
    pub spell_check: bool,
    /// Cho phép gõ `w` đơn thành `ư` (tắt mặc định để không lỗi phím W khi chơi game / gõ tiếng Anh)
    pub standalone_w: bool,
    pub macro_enabled: bool,
    pub auto_switch: bool,
    /// Tự động bật chế độ gửi phím từng ký tự với delay để gõ có dấu trong game (FC Online, FIFA...)
    pub game_mode: bool,
    /// Gửi phím có khoảng trễ nhỏ khi ở chế độ Game (ms)
    pub game_delay_ms: u32,
    /// Sửa lỗi thanh địa chỉ / autocomplete trên trình duyệt bằng cách chèn ký tự sạch
    pub fix_browser_bar: bool,
    pub hotkey: Hotkey,
    pub theme: ThemeMode,
    /// Luôn tự yêu cầu quyền Administrator mỗi lần mở ứng dụng
    pub run_as_admin: bool,
    /// Danh sách ứng dụng tự chuyển sang tiếng Anh
    pub english_apps: Vec<String>,
    /// Danh sách game tự bật chế độ Game (gửi Unicode chậm, tách từng phím)
    pub game_apps: Vec<String>,
    /// Bảng gõ tắt thông thường (dùng ngoài game)
    pub macros: BTreeMap<String, String>,
    /// Bảng gõ tắt riêng cho Game Mode (ưu tiên trước `macros`, vd: gg -> good game)
    pub game_macros: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        let mut macros = BTreeMap::new();
        for (k, v) in Self::default_macros() {
            macros.insert(k.to_string(), v.to_string());
        }
        let mut game_macros = BTreeMap::new();
        for (k, v) in Self::default_game_macros() {
            game_macros.insert(k.to_string(), v.to_string());
        }

        Self {
            enabled: true,
            input_method: InputMethod::Telex,
            modern_tone: true,
            free_tone: true,
            spell_check: true,
            standalone_w: false,
            macro_enabled: true,
            auto_switch: true,
            game_mode: true,
            game_delay_ms: 4,
            fix_browser_bar: true,
            hotkey: Hotkey::AltZ,
            theme: ThemeMode::System,
            run_as_admin: false,
            english_apps: vec![
                "code.exe".to_string(),
                "code - insiders.exe".to_string(),
                "cursor.exe".to_string(),
                "zed.exe".to_string(),
                "windowsterminal.exe".to_string(),
                "wt.exe".to_string(),
                "pwsh.exe".to_string(),
                "powershell.exe".to_string(),
                "cmd.exe".to_string(),
                "idea64.exe".to_string(),
                "pycharm64.exe".to_string(),
                "rider64.exe".to_string(),
                "devenv.exe".to_string(),
                "wezterm-gui.exe".to_string(),
                "alacritty.exe".to_string(),
                "kitty.exe".to_string(),
            ],
            game_apps: vec![
                // FC Online / FIFA
                "fczf.exe".to_string(),
                "fifazf.exe".to_string(),
                "fc24.exe".to_string(),
                "fc25.exe".to_string(),
                "fifa23.exe".to_string(),
                // MOBA / FPS
                "league of legends.exe".to_string(),
                "valorant-win64-shipping.exe".to_string(),
                "cs2.exe".to_string(),
                "csgo.exe".to_string(),
                "dota2.exe".to_string(),
                "tslgame.exe".to_string(),
                "overwatch.exe".to_string(),
                "r5apex.exe".to_string(),
                // RPG / Sandbox / Casual
                "genshinimpact.exe".to_string(),
                "starrail.exe".to_string(),
                "zenlesszonezero.exe".to_string(),
                "robloxplayerbeta.exe".to_string(),
                "javaw.exe".to_string(),
                "minecraft.windows.exe".to_string(),
                "gta5.exe".to_string(),
                "fivem.exe".to_string(),
                "narakabladepoint.exe".to_string(),
                "audition.exe".to_string(),
            ],
            macros,
            game_macros,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("config.toml")))
            .unwrap_or_else(|| PathBuf::from("config.toml"))
    }

    pub fn load_or_create() -> Self {
        let path = Self::path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = toml::from_str::<Config>(&content) {
                cfg.normalize();
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn default_macros() -> &'static [(&'static str, &'static str)] {
        &[
            ("vn", "Việt Nam"),
            ("hn", "Hà Nội"),
            ("hcm", "TP. Hồ Chí Minh"),
            ("ko", "không"),
            ("dc", "được"),
            ("bt", "bình thường"),
            ("ntn", "như thế nào"),
            ("sdt", "số điện thoại"),
            ("ck", "chuyển khoản"),
            ("cty", "công ty"),
            ("nv", "nhân viên"),
            ("gd", "gia đình"),
            ("ae", "anh em"),
            ("ty", "cảm ơn"),
            ("ggl", "Google"),
        ]
    }

    pub fn default_game_macros() -> &'static [(&'static str, &'static str)] {
        &[
            ("gg", "good game"),
            ("gl", "chúc may mắn"),
            ("glhf", "chúc may mắn vui vẻ"),
            ("wp", "chơi hay lắm"),
            ("nt", "cố gắng tốt"),
        ]
    }

    pub fn merge_default_macros(&mut self) {
        for (k, v) in Self::default_macros() {
            self.macros
                .entry(k.to_string())
                .or_insert_with(|| v.to_string());
        }
        for (k, v) in Self::default_game_macros() {
            self.game_macros
                .entry(k.to_string())
                .or_insert_with(|| v.to_string());
        }
    }

    pub fn reset_apps_to_default(&mut self) {
        let def = Self::default();
        self.english_apps = def.english_apps;
        self.game_apps = def.game_apps;
        self.normalize();
    }

    pub fn add_macro(&mut self, key: &str, value: &str) -> bool {
        let k = key.trim().to_string();
        let v = value.trim().to_string();
        if k.is_empty() || v.is_empty() {
            return false;
        }
        self.macros.insert(k, v);
        true
    }

    pub fn remove_macro(&mut self, key: &str) {
        self.macros.remove(key);
    }

    pub fn save(&self) -> std::io::Result<()> {
        let header = "# Cấu hình vnkey-rs v0.13.0\n\
                      # input_method: \"telex\" | \"simple_telex\" | \"vni\" | \"viqr\"\n\
                      # hotkey: \"alt_z\" | \"ctrl_shift\" | \"caps_lock\"\n\
                      # modern_tone: true (oà, uý) | false (òa, úy)\n\
                      # standalone_w: false (khuyên dùng để không lỗi phím W trong FC Online / FIFA)\n\
                      # game_apps: các game tự bật chế độ gửi phím từng ký tự (FC Online, FIFA...)\n\n";
        let body = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        fs::write(Self::path(), format!("{header}{body}"))
    }

    pub fn normalize(&mut self) {
        for app in &mut self.english_apps {
            *app = app.trim().to_ascii_lowercase();
        }
        self.english_apps.retain(|s| !s.is_empty());
        self.english_apps.sort();
        self.english_apps.dedup();

        for app in &mut self.game_apps {
            *app = app.trim().to_ascii_lowercase();
        }
        self.game_apps.retain(|s| !s.is_empty());
        self.game_apps.sort();
        self.game_apps.dedup();
    }

    pub fn app_mode(&self, exe_name: &str) -> AppMode {
        let lower = exe_name.to_ascii_lowercase();
        if self.auto_switch && self.english_apps.iter().any(|a| a == &lower) {
            AppMode::En
        } else if self.game_mode && self.game_apps.iter().any(|a| a == &lower) {
            AppMode::Game
        } else {
            AppMode::Vi
        }
    }

    pub fn set_app_mode(&mut self, exe_name: &str, mode: AppMode) {
        let lower = exe_name.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return;
        }
        self.english_apps.retain(|a| a != &lower);
        self.game_apps.retain(|a| a != &lower);
        match mode {
            AppMode::En => self.english_apps.push(lower),
            AppMode::Game => self.game_apps.push(lower),
            AppMode::Vi => {}
        }
        self.normalize();
    }
}
