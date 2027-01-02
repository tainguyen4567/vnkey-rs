use crate::config::{AppMode, Config, Hotkey, InputMethod, ThemeMode};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY,
    DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_BOLD,
    FW_NORMAL, FW_SEMIBOLD, HDC, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetSystemMetrics, GetWindowTextW,
    KillTimer, LoadCursorW, LoadIconW, RegisterClassW, SendMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowTextW, ShowWindow, ES_AUTOHSCROLL, HICON,
    IDC_ARROW, IDC_HAND, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_TIMER,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_SYSMENU,
    WS_TABSTOP,
};

pub const UI_CLASS_NAME: &str = "VnKeyRsArgusV8";
const LOGO_38_RGBA: &[u8] = include_bytes!("../assets/logo_38.rgba");
const LOGO_56_RGBA: &[u8] = include_bytes!("../assets/logo_56.rgba");
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;
const ANIM_TIMER_ID: usize = 1;

const WIN_W: i32 = 1120;
const WIN_H: i32 = 712;
const APP_VERSION: &str = "v0.15.0";

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[derive(Clone, Copy)]
struct Theme {
    bg: COLORREF,
    surface: COLORREF,
    subtle: COLORREF,
    track: COLORREF,
    hover: COLORREF,
    border: COLORREF,
    border_strong: COLORREF,
    text: COLORREF,
    text_2: COLORREF,
    muted: COLORREF,
    accent: COLORREF,
    accent_soft: COLORREF,
    cyan: COLORREF,
    indigo: COLORREF,
    amber: COLORREF,
    amber_soft: COLORREF,
    amber_text: COLORREF,
    green: COLORREF,
    green_soft: COLORREF,
    green_text: COLORREF,
    rose: COLORREF,
    red: COLORREF,
    red_soft: COLORREF,
    red_border: COLORREF,
    switch_off: COLORREF,
    white: COLORREF,
}

impl Theme {
    fn from_system(is_light: bool, sys_accent: COLORREF) -> Self {
        // Luôn ưu tiên màu Accent thực tế của hệ thống Windows
        let accent = if sys_accent != 0 {
            sys_accent
        } else {
            rgb(37, 99, 235)
        };
        if is_light {
            Self {
                bg: rgb(244, 246, 250),
                surface: rgb(255, 255, 255),
                subtle: rgb(248, 250, 252),
                track: rgb(238, 242, 247),
                hover: rgb(232, 238, 247),
                border: rgb(224, 230, 239),
                border_strong: rgb(195, 205, 220),
                text: rgb(15, 23, 42),
                text_2: rgb(55, 65, 81),
                muted: rgb(100, 116, 139),
                accent,
                accent_soft: lerp_color(rgb(255, 255, 255), accent, 0.12),
                cyan: rgb(14, 165, 233),
                indigo: rgb(99, 102, 241),
                amber: rgb(245, 158, 11),
                amber_soft: rgb(254, 243, 199),
                amber_text: rgb(180, 83, 9),
                green: rgb(16, 185, 129),
                green_soft: rgb(220, 252, 231),
                green_text: rgb(21, 128, 61),
                rose: rgb(225, 29, 72),
                red: rgb(220, 38, 38),
                red_soft: rgb(254, 242, 242),
                red_border: rgb(254, 202, 202),
                switch_off: rgb(203, 213, 225),
                white: rgb(255, 255, 255),
            }
        } else {
            Self {
                bg: rgb(20, 22, 27),
                surface: rgb(30, 33, 40),
                subtle: rgb(36, 40, 49),
                track: rgb(24, 27, 34),
                hover: rgb(46, 51, 62),
                border: rgb(54, 60, 72),
                border_strong: rgb(76, 84, 100),
                text: rgb(241, 245, 249),
                text_2: rgb(203, 213, 225),
                muted: rgb(148, 163, 184),
                accent: rgb(239, 68, 68),
                accent_soft: rgb(69, 26, 26),
                cyan: rgb(56, 189, 248),
                indigo: rgb(129, 140, 248),
                amber: rgb(251, 191, 36),
                amber_soft: rgb(69, 49, 16),
                amber_text: rgb(252, 211, 77),
                green: rgb(52, 211, 153),
                green_soft: rgb(16, 62, 46),
                green_text: rgb(110, 231, 183),
                rose: rgb(244, 114, 182),
                red: rgb(248, 113, 113),
                red_soft: rgb(69, 26, 26),
                red_border: rgb(127, 29, 29),
                switch_off: rgb(71, 80, 96),
                white: rgb(255, 255, 255),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Apps,
    Macros,
    Convert,
    Settings,
    Guide,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppFilter {
    Running,
    All,
    Game,
    English,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    SelectTab(Tab),
    SetAppFilter(AppFilter),
    AppsPrevPage,
    AppsNextPage,
    MacrosPrevPage,
    MacrosNextPage,
    ToggleEnabled,
    SetMethod(InputMethod),
    SetHotkey(Hotkey),
    SetTheme(ThemeMode),
    SetGameDelay(u32),
    ToggleModernTone,
    ToggleFreeTone,
    ToggleSpellCheck,
    ToggleStandaloneW,
    ToggleAutoSwitch,
    ToggleGameMode,
    ToggleFixBrowser,
    ToggleMacro,
    ToggleStartup,
    ToggleRunAsAdmin,
    OpenUrl(String),
    AddMacro(String, String),
    RemoveMacro(String),
    SubmitMacroFromInputs,
    MergeDefaultMacros,
    ResetAppsToDefault,
    SetAppMode(String, AppMode),
    ConvertStripAccents,
    ConvertUpper,
    ConvertLower,
    ConvertTitle,
    ConvertUnicodeToVni,
    ConvertVniToUnicode,
    ConvertUnicodeToTcvn3,
    ConvertNormalizeSpaces,
    OpenConfig,
    ReloadConfig,
    HideToTray,
}

#[derive(Clone)]
struct HitRect {
    rect: RECT,
    action: Action,
}

pub struct UiSnapshot {
    pub cfg: Config,
    pub effective_enabled: bool,
    pub current_mode: AppMode,
    pub last_exe: Option<String>,
    pub is_admin: bool,
    pub startup_enabled: bool,
    pub keys_typed: u64,
    pub transforms: u64,
    pub macros_used: u64,
    pub uptime_secs: u64,
    pub activity: [u32; 20],
    pub is_light_theme: bool,
    pub sys_accent: u32,
    pub exe_size_kb: u64,
    pub running_apps: Vec<String>,
    pub active_games_running: usize,
    pub clipboard_status: Option<String>,
}

pub type SnapshotFn = fn() -> UiSnapshot;
pub type ActionFn = fn(Action);

struct AnimState {
    tab_l: f32,
    tab_r: f32,
    tab_offset: f32,
    hover_alpha: f32,
    switches: [f32; 10],
    /// 4 thanh trượt pill cho 4 segmented control trong tab Cài đặt (l, r)
    seg_l: [f32; 4],
    seg_r: [f32; 4],
    last_frame: Option<Instant>,
    initialized: bool,
    running: bool,
}

impl AnimState {
    const fn new() -> Self {
        Self {
            tab_l: 18.0,
            tab_r: 146.0,
            tab_offset: 0.0,
            hover_alpha: 0.0,
            switches: [0.0; 10],
            seg_l: [374.0, 290.0, 374.0, 374.0],
            seg_r: [514.0, 392.0, 498.0, 466.0],
            last_frame: None,
            initialized: false,
            running: false,
        }
    }
}

struct FontCache {
    f_title: *mut core::ffi::c_void,
    f_kpi: *mut core::ffi::c_void,
    f_tab: *mut core::ffi::c_void,
    f_label: *mut core::ffi::c_void,
    f_small: *mut core::ffi::c_void,
    f_btn: *mut core::ffi::c_void,
    f_icon: *mut core::ffi::c_void,
}

impl FontCache {
    unsafe fn get() -> Self {
        unsafe {
            Self {
                f_title: make_font(22, FW_BOLD),
                f_kpi: make_font(32, FW_BOLD),
                f_tab: make_font(15, FW_SEMIBOLD),
                f_label: make_font(16, FW_SEMIBOLD),
                f_small: make_font(14, FW_NORMAL),
                f_btn: make_font(14, FW_SEMIBOLD),
                f_icon: make_icon_font(16),
            }
        }
    }
}

struct BackBuffer {
    dc: HDC,
    bmp: *mut core::ffi::c_void,
    bits: *mut u32,
    w: i32,
    h: i32,
}

thread_local! {
    static ON_SNAPSHOT: Cell<Option<SnapshotFn>> = const { Cell::new(None) };
    static ON_ACTION: Cell<Option<ActionFn>> = const { Cell::new(None) };
    static ACTIVE_TAB: Cell<Tab> = const { Cell::new(Tab::Overview) };
    static APP_FILTER: Cell<AppFilter> = const { Cell::new(AppFilter::Running) };
    static APPS_PAGE: Cell<usize> = const { Cell::new(0) };
    static MACROS_PAGE: Cell<usize> = const { Cell::new(0) };
    static HOVER_ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    static HITS: RefCell<Vec<HitRect>> = const { RefCell::new(Vec::new()) };
    static ANIM: RefCell<AnimState> = const { RefCell::new(AnimState::new()) };
    static APP_ICON: Cell<HICON> = const { Cell::new(null_mut()) };
    static MACRO_KEY_EDIT: Cell<HWND> = const { Cell::new(null_mut()) };
    static MACRO_VAL_EDIT: Cell<HWND> = const { Cell::new(null_mut()) };
    static FONTS: RefCell<Option<FontCache>> = const { RefCell::new(None) };
    static BACKBUF: RefCell<Option<BackBuffer>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn tab_bounds(tab: Tab) -> (i32, i32) {
    match tab {
        Tab::Overview => (18, 146),
        Tab::Apps => (154, 342),
        Tab::Macros => (350, 456),
        Tab::Convert => (464, 596),
        Tab::Settings => (604, 712),
        Tab::Guide => (720, 854),
        Tab::About => (862, 994),
    }
}

fn switch_targets(cfg: &Config, startup_enabled: bool) -> [f32; 10] {
    [
        if cfg.modern_tone { 1.0 } else { 0.0 },
        if cfg.free_tone { 1.0 } else { 0.0 },
        if cfg.spell_check { 1.0 } else { 0.0 },
        if cfg.standalone_w { 1.0 } else { 0.0 },
        if cfg.auto_switch { 1.0 } else { 0.0 },
        if cfg.game_mode { 1.0 } else { 0.0 },
        if cfg.fix_browser_bar { 1.0 } else { 0.0 },
        if cfg.macro_enabled { 1.0 } else { 0.0 },
        if startup_enabled { 1.0 } else { 0.0 },
        if cfg.run_as_admin { 1.0 } else { 0.0 },
    ]
}

pub unsafe fn apply_titlebar_theme(hwnd: HWND, is_light: bool) {
    unsafe {
        if hwnd.is_null() {
            return;
        }
        let dark: u32 = if is_light { 0 } else { 1 };
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

unsafe fn sync_macro_inputs(tab: Tab) {
    unsafe {
        let show = if tab == Tab::Macros { SW_SHOW } else { SW_HIDE };
        let k = MACRO_KEY_EDIT.get();
        let v = MACRO_VAL_EDIT.get();
        if !k.is_null() {
            ShowWindow(k, show);
        }
        if !v.is_null() {
            ShowWindow(v, show);
        }
    }
}

unsafe fn read_edit_text(hwnd: HWND) -> String {
    unsafe {
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// Giải phóng backbuffer khi ẩn xuống khay để giảm RAM tối đa khi chạy nền.
pub unsafe fn release_backbuffer(hwnd: HWND) {
    unsafe {
        if !hwnd.is_null() {
            KillTimer(hwnd, ANIM_TIMER_ID);
        }
        ANIM.with(|a| {
            let mut st = a.borrow_mut();
            st.running = false;
            st.last_frame = None;
        });
        BACKBUF.with(|bb| {
            if let Some(old) = bb.borrow_mut().take() {
                DeleteObject(old.bmp);
                DeleteDC(old.dc);
            }
        });
    }
}

unsafe fn start_anim(hwnd: HWND) {
    unsafe {
        let need_start = ANIM.with(|a| {
            let mut st = a.borrow_mut();
            if !st.running {
                st.running = true;
                st.last_frame = Some(Instant::now());
                true
            } else {
                false
            }
        });
        if need_start && !hwnd.is_null() {
            SetTimer(hwnd, ANIM_TIMER_ID, 16, None);
        }
    }
}

fn settings_seg_targets(cfg: &Config, main_r: i32) -> [(f32, f32); 4] {
    let theme = match cfg.theme {
        ThemeMode::System => (374.0, 514.0),
        ThemeMode::Light => (518.0, 636.0),
        ThemeMode::Dark => (640.0, (main_r - 42) as f32),
    };
    let method = match cfg.input_method {
        InputMethod::Telex => (290.0, 392.0),
        InputMethod::SimpleTelex => (396.0, 536.0),
        InputMethod::Vni => (540.0, 648.0),
        InputMethod::Viqr => (652.0, (main_r - 42) as f32),
    };
    let hk = match cfg.hotkey {
        Hotkey::AltZ => (374.0, 498.0),
        Hotkey::CtrlShift => (502.0, 636.0),
        Hotkey::CapsLock => (640.0, (main_r - 42) as f32),
    };
    let delay = match cfg.game_delay_ms {
        0 => (374.0, 466.0),
        4 => (470.0, 564.0),
        8 => (568.0, 662.0),
        _ => (666.0, (main_r - 42) as f32),
    };
    [theme, method, hk, delay]
}

unsafe fn step_anim(hwnd: HWND) {
    unsafe {
        let Some(get_snap) = ON_SNAPSHOT.get() else {
            return;
        };
        let snap = get_snap();
        let (tl, tr) = tab_bounds(ACTIVE_TAB.get());
        let targets = switch_targets(&snap.cfg, snap.startup_enabled);
        let seg_targets = settings_seg_targets(&snap.cfg, 804);

        let mut still_moving = false;
        let has_hover = HOVER_ACTION.with(|h| h.borrow().is_some());
        let hover_target = if has_hover { 1.0f32 } else { 0.0f32 };
        ANIM.with(|a| {
            let mut st = a.borrow_mut();
            let now = Instant::now();
            let dt = st
                .last_frame
                .map(|t| now.duration_since(t).as_secs_f32())
                .unwrap_or(1.0 / 60.0)
                .clamp(0.001, 0.05);
            st.last_frame = Some(now);

            // Easing mượt không phụ thuộc FPS: k = 1 - e^(-speed * dt)
            let ease_tab = 1.0 - (-18.0 * dt).exp();
            let ease_sw = 1.0 - (-21.0 * dt).exp();
            let ease_seg = 1.0 - (-22.0 * dt).exp();
            let ease_hov = 1.0 - (-24.0 * dt).exp();

            let dl = tl as f32 - st.tab_l;
            let dr = tr as f32 - st.tab_r;
            if dl.abs() > 0.25 || dr.abs() > 0.25 {
                st.tab_l += dl * ease_tab;
                st.tab_r += dr * ease_tab;
                still_moving = true;
            } else {
                st.tab_l = tl as f32;
                st.tab_r = tr as f32;
            }

            if st.tab_offset.abs() > 0.2 {
                st.tab_offset *= (-24.0 * dt).exp();
                still_moving = true;
            } else {
                st.tab_offset = 0.0;
            }

            let dh = hover_target - st.hover_alpha;
            if dh.abs() > 0.015 {
                st.hover_alpha += dh * ease_hov;
                still_moving = true;
            } else {
                st.hover_alpha = hover_target;
            }

            for i in 0..10 {
                let d = targets[i] - st.switches[i];
                if d.abs() > 0.008 {
                    st.switches[i] += d * ease_sw;
                    still_moving = true;
                } else {
                    st.switches[i] = targets[i];
                }
            }

            for i in 0..4 {
                let (sl_t, sr_t) = seg_targets[i];
                let dl = sl_t - st.seg_l[i];
                let dr = sr_t - st.seg_r[i];
                if dl.abs() > 0.25 || dr.abs() > 0.25 {
                    st.seg_l[i] += dl * ease_seg;
                    st.seg_r[i] += dr * ease_seg;
                    still_moving = true;
                } else {
                    st.seg_l[i] = sl_t;
                    st.seg_r[i] = sr_t;
                }
            }

            if !still_moving {
                st.running = false;
                st.last_frame = None;
            }
        });

        InvalidateRect(hwnd, null(), 0);
        if !still_moving {
            KillTimer(hwnd, ANIM_TIMER_ID);
        }
    }
}

pub unsafe fn create_window(on_snapshot: SnapshotFn, on_action: ActionFn) -> HWND {
    unsafe {
        ON_SNAPSHOT.set(Some(on_snapshot));
        ON_ACTION.set(Some(on_action));

        let is_light = on_snapshot().is_light_theme;
        let hinstance = GetModuleHandleW(null());
        let app_icon = LoadIconW(hinstance, 1usize as *const u16);
        APP_ICON.set(app_icon);
        let class_name = to_wide(UI_CLASS_NAME);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(ui_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            hIcon: app_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let outer_w = WIN_W + 16;
        let outer_h = WIN_H + 39;
        let x = ((screen_w - outer_w) / 2).max(16);
        let y = ((screen_h - outer_h) / 2).max(16);

        let title = to_wide("vnkey-rs  —  Vietnamese Input Engine");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            x,
            y,
            outer_w,
            outer_h,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if !hwnd.is_null() {
            apply_titlebar_theme(hwnd, is_light);
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&round as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );

            // 2 ô nhập Macro trực tiếp trên giao diện (ẩn khi không ở tab Gõ tắt)
            let edit_cls = to_wide("EDIT");
            let empty = to_wide("");
            let edit_font = make_font(15, FW_NORMAL);
            let key_edit = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                34,
                308,
                160,
                32,
                hwnd,
                null_mut(),
                hinstance,
                null(),
            );
            let val_edit = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                206,
                308,
                444,
                32,
                hwnd,
                null_mut(),
                hinstance,
                null(),
            );
            SendMessageW(key_edit, WM_SETFONT, edit_font as WPARAM, 1);
            SendMessageW(val_edit, WM_SETFONT, edit_font as WPARAM, 1);
            MACRO_KEY_EDIT.set(key_edit);
            MACRO_VAL_EDIT.set(val_edit);

            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
        }
        hwnd
    }
}

pub unsafe fn show_and_focus(hwnd: HWND) {
    unsafe {
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_RESTORE);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

pub unsafe fn refresh(hwnd: HWND) {
    unsafe {
        if !hwnd.is_null() {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

fn push_hit(hits: &mut Vec<HitRect>, l: i32, t: i32, r: i32, b: i32, action: Action) {
    hits.push(HitRect {
        rect: RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        },
        action,
    });
}

fn hit_test(x: i32, y: i32) -> Option<Action> {
    HITS.with(|h| {
        h.borrow().iter().rev().find_map(|item| {
            (x >= item.rect.left
                && x <= item.rect.right
                && y >= item.rect.top
                && y <= item.rect.bottom)
                .then(|| item.action.clone())
        })
    })
}

unsafe fn make_icon_font(height: i32) -> *mut core::ffi::c_void {
    unsafe {
        // Windows 11 Segoe Fluent Icons (tự fallback về Segoe MDL2 Assets nếu Win10)
        let name = to_wide("Segoe Fluent Icons");
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            1,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            name.as_ptr(),
        )
    }
}

unsafe fn make_font(height: i32, weight: u32) -> *mut core::ffi::c_void {
    unsafe {
        // Windows 11 font chuẩn như Ray-lea/Argus (tự fallback sang Segoe UI nếu Win10)
        let name = to_wide("Segoe UI Variable Text");
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            1,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            name.as_ptr(),
        )
    }
}

unsafe fn measure_width(dc: HDC, text: &str) -> i32 {
    unsafe {
        let wide: Vec<u16> = OsStr::new(text).encode_wide().collect();
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut sz);
        sz.cx
    }
}

unsafe fn draw_round_box(
    dc: HDC,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    radius: i32,
    fill: COLORREF,
    border: Option<COLORREF>,
) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID as i32, 1, border.unwrap_or(fill));
        let old_b = SelectObject(dc, brush);
        let old_p = SelectObject(dc, pen);
        RoundRect(dc, l, t, r, b, radius, radius);
        SelectObject(dc, old_b);
        SelectObject(dc, old_p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

unsafe fn draw_line(dc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, width: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID as i32, width, color);
        let old_p = SelectObject(dc, pen);
        MoveToEx(dc, x1, y1, null_mut());
        LineTo(dc, x2, y2);
        SelectObject(dc, old_p);
        DeleteObject(pen);
    }
}

unsafe fn draw_text(
    dc: HDC,
    text: &str,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    color: COLORREF,
    align: u32,
) {
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let mut wide: Vec<u16> = OsStr::new(text).encode_wide().collect();
        let mut rect = RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        };
        DrawTextW(
            dc,
            wide.as_mut_ptr(),
            wide.len() as i32,
            &mut rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

fn lerp_color(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let ar = (a & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = ((a >> 16) & 0xFF) as f32;
    let br = (b & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = ((b >> 16) & 0xFF) as f32;
    rgb(
        (ar + (br - ar) * t) as u8,
        (ag + (bg - ag) * t) as u8,
        (ab + (bb - ab) * t) as u8,
    )
}

/// Vẽ hình chữ nhật bo góc KHỬ RĂNG CƯA (SDF anti-aliasing) trực tiếp lên DIB 32-bit BGRA.
unsafe fn aa_round_rect(
    pixels: *mut u32,
    buf_w: i32,
    buf_h: i32,
    l: f32,
    t: f32,
    r: f32,
    b: f32,
    radius: f32,
    color: COLORREF,
) {
    if pixels.is_null() {
        return;
    }
    let sr = (color & 0xFF) as f32;
    let sg = ((color >> 8) & 0xFF) as f32;
    let sb = ((color >> 16) & 0xFF) as f32;

    let x0 = (l.floor() as i32 - 1).max(0);
    let y0 = (t.floor() as i32 - 1).max(0);
    let x1 = (r.ceil() as i32 + 1).min(buf_w - 1);
    let y1 = (b.ceil() as i32 + 1).min(buf_h - 1);

    let cx = (l + r) * 0.5;
    let cy = (t + b) * 0.5;
    let hw = (r - l) * 0.5 - radius;
    let hh = (b - t) * 0.5 - radius;

    unsafe {
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            let dy = (py - cy).abs() - hh;
            let row = pixels.add((y * buf_w) as usize);
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let dx = (px - cx).abs() - hw;
                let qx = dx.max(0.0);
                let qy = dy.max(0.0);
                let dist = (qx * qx + qy * qy).sqrt() + dx.max(dy).min(0.0) - radius;
                let alpha = (0.5 - dist).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let p = row.add(x as usize);
                if alpha >= 0.999 {
                    *p = ((sr as u32) << 16) | ((sg as u32) << 8) | (sb as u32);
                } else {
                    let dst = *p;
                    let db = (dst & 0xFF) as f32;
                    let dg = ((dst >> 8) & 0xFF) as f32;
                    let dr = ((dst >> 16) & 0xFF) as f32;
                    let nr = (dr + (sr - dr) * alpha) as u32;
                    let ng = (dg + (sg - dg) * alpha) as u32;
                    let nb = (db + (sb - db) * alpha) as u32;
                    *p = (nr << 16) | (ng << 8) | nb;
                }
            }
        }
    }
}

unsafe fn aa_dot(pixels: *mut u32, buf_w: i32, buf_h: i32, cx: f32, cy: f32, rad: f32, color: COLORREF) {
    unsafe {
        aa_round_rect(pixels, buf_w, buf_h, cx - rad, cy - rad, cx + rad, cy + rad, rad, color);
    }
}

/// Blit pixel-perfect Lanczos RGBA logo trực tiếp vào DIB 32-bit BGRA (không bao giờ bị mờ/nhòe).
unsafe fn blit_rgba(
    pixels: *mut u32,
    buf_w: i32,
    buf_h: i32,
    dst_x: i32,
    dst_y: i32,
    size: i32,
    rgba: &[u8],
) {
    if pixels.is_null() || rgba.len() < (size * size * 4) as usize {
        return;
    }
    unsafe {
        for sy in 0..size {
            let dy = dst_y + sy;
            if dy < 0 || dy >= buf_h {
                continue;
            }
            let row = pixels.add((dy * buf_w) as usize);
            for sx in 0..size {
                let dx = dst_x + sx;
                if dx < 0 || dx >= buf_w {
                    continue;
                }
                let off = ((sy * size + sx) * 4) as usize;
                let a = rgba[off + 3] as f32 / 255.0;
                if a <= 0.0 {
                    continue;
                }
                let sr = rgba[off] as f32;
                let sg = rgba[off + 1] as f32;
                let sb = rgba[off + 2] as f32;
                let p = row.add(dx as usize);
                if a >= 0.999 {
                    *p = ((sr as u32) << 16) | ((sg as u32) << 8) | (sb as u32);
                } else {
                    let dst = *p;
                    let db = (dst & 0xFF) as f32;
                    let dg = ((dst >> 8) & 0xFF) as f32;
                    let dr = ((dst >> 16) & 0xFF) as f32;
                    let nr = (dr + (sr - dr) * a) as u32;
                    let ng = (dg + (sg - dg) * a) as u32;
                    let nb = (db + (sb - db) * a) as u32;
                    *p = (nr << 16) | (ng << 8) | nb;
                }
            }
        }
    }
}

/// Vẽ thẻ bo góc có viền khử răng cưa mượt mà bằng SDF.
unsafe fn aa_card(
    pixels: *mut u32,
    buf_w: i32,
    buf_h: i32,
    l: f32,
    t: f32,
    r: f32,
    b: f32,
    radius: f32,
    fill: COLORREF,
    border: COLORREF,
) {
    unsafe {
        aa_round_rect(pixels, buf_w, buf_h, l, t, r, b, radius, border);
        aa_round_rect(
            pixels,
            buf_w,
            buf_h,
            l + 1.0,
            t + 1.0,
            r - 1.0,
            b - 1.0,
            (radius - 1.0).max(0.0),
            fill,
        );
    }
}

unsafe fn aa_switch(
    pixels: *mut u32,
    buf_w: i32,
    buf_h: i32,
    x: f32,
    y: f32,
    progress: f32,
    th: Theme,
) {
    let p = progress.clamp(0.0, 1.0);
    let bg = lerp_color(th.switch_off, th.accent, p);
    unsafe {
        aa_round_rect(pixels, buf_w, buf_h, x, y, x + 46.0, y + 26.0, 13.0, bg);
        let kx = x + 3.0 + 20.0 * p;
        aa_round_rect(pixels, buf_w, buf_h, kx, y + 3.0, kx + 20.0, y + 23.0, 10.0, th.white);
    }
}

unsafe fn draw_sparkline(
    dc: HDC,
    x0: i32,
    y_base: i32,
    width: i32,
    max_h: i32,
    data: &[u32; 20],
    color: COLORREF,
) {
    unsafe {
        let max_val = data.iter().copied().max().unwrap_or(1).max(1) as f32;
        let step = width as f32 / (data.len() - 1) as f32;
        let pen = CreatePen(PS_SOLID as i32, 2, color);
        let old_p = SelectObject(dc, pen);
        for (i, &v) in data.iter().enumerate() {
            let x = x0 + (i as f32 * step).round() as i32;
            let h = ((v as f32 / max_val) * max_h as f32).round() as i32;
            let y = y_base - h;
            if i == 0 {
                MoveToEx(dc, x, y, null_mut());
            } else {
                LineTo(dc, x, y);
            }
        }
        SelectObject(dc, old_p);
        DeleteObject(pen);
    }
}

fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let Some(get_snap) = ON_SNAPSHOT.get() else {
            return;
        };
        let snap = get_snap();
        let th = Theme::from_system(snap.is_light_theme, snap.sys_accent);
        let tab = ACTIVE_TAB.get();
        let hover = HOVER_ACTION.with(|h| h.borrow().clone());

        let (tab_l, tab_r, tab_off, hov_a, sw_pos, seg_l, seg_r) = ANIM.with(|a| {
            let mut st = a.borrow_mut();
            if !st.initialized {
                let (tl, tr) = tab_bounds(tab);
                st.tab_l = tl as f32;
                st.tab_r = tr as f32;
                st.switches = switch_targets(&snap.cfg, snap.startup_enabled);
                let segs = settings_seg_targets(&snap.cfg, 804);
                for i in 0..4 {
                    st.seg_l[i] = segs[i].0;
                    st.seg_r[i] = segs[i].1;
                }
                st.initialized = true;
            }
            (
                st.tab_l.round() as i32,
                st.tab_r.round() as i32,
                st.tab_offset.round() as i32,
                st.hover_alpha,
                st.switches,
                st.seg_l,
                st.seg_r,
            )
        });

        let mut hits: Vec<HitRect> = Vec::with_capacity(96);
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut client);
        let w = (client.right - client.left).max(1);
        let h = (client.bottom - client.top).max(1);

        // Tái sử dụng backbuffer 32-bit DIBSection để animation 60fps không cấp phát mỗi frame
        let (mem, px) = BACKBUF.with(|bb| {
            let mut slot = bb.borrow_mut();
            let need_new = slot.as_ref().is_none_or(|b| b.w != w || b.h != h);
            if need_new {
                if let Some(old) = slot.take() {
                    DeleteObject(old.bmp);
                    DeleteDC(old.dc);
                }
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        ..std::mem::zeroed()
                    },
                    bmiColors: [std::mem::zeroed()],
                };
                let mut raw_bits: *mut core::ffi::c_void = null_mut();
                let dc = CreateCompatibleDC(hdc);
                let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut raw_bits, null_mut(), 0);
                SelectObject(dc, bmp);
                *slot = Some(BackBuffer {
                    dc,
                    bmp,
                    bits: raw_bits as *mut u32,
                    w,
                    h,
                });
            }
            let b = slot.as_ref().unwrap();
            (b.dc, b.bits)
        });

        let bg = CreateSolidBrush(th.bg);
        FillRect(mem, &client, bg);
        DeleteObject(bg);

        // Cache 8 HFONT dùng lại giữa các frame (không tạo/xóa mỗi 16ms)
        let (f_title, f_kpi, f_tab, f_label, f_small, f_btn, f_icon) = FONTS.with(|fc| {
            let mut slot = fc.borrow_mut();
            let f = slot.get_or_insert_with(|| FontCache::get());
            (f.f_title, f.f_kpi, f.f_tab, f.f_label, f.f_small, f.f_btn, f.f_icon)
        });

        // ─── 1. HEADER BAR (y=0..64) ───
        draw_round_box(mem, 0, 0, WIN_W, 64, 0, th.surface, None);
        draw_line(mem, 0, 64, WIN_W, 64, th.border, 1);

        // Logo 38x38 Lanczos pixel-perfect (sắc nét 100%, không mờ)
        blit_rgba(px, w, h, 18, 13, 38, LOGO_38_RGBA);

        SelectObject(mem, f_title);
        draw_text(mem, "vnkey-rs", 68, 10, 166, 36, th.text, DT_LEFT);
        // Version pill badge cạnh tiêu đề
        aa_card(px, w, h, 164.0, 14.0, 224.0, 34.0, 6.0, th.subtle, th.border);
        SelectObject(mem, f_small);
        draw_text(mem, APP_VERSION, 164, 14, 224, 34, th.text_2, DT_CENTER);
        draw_text(mem, "Vietnamese Input Engine · Windows", 68, 36, 300, 54, th.muted, DT_LEFT);

        // Thanh trạng thái trung tâm sạch sẽ
        aa_card(px, w, h, 316.0, 14.0, 748.0, 50.0, 18.0, th.subtle, th.border);
        let exe_disp = snap.last_exe.as_deref().unwrap_or("Đang chờ ứng dụng...");
        let (mode_badge, mode_bg, mode_fg) = match snap.current_mode {
            AppMode::Vi => ("VI", th.accent_soft, th.accent),
            AppMode::En => ("EN", th.track, th.text_2),
            AppMode::Game => ("GAME", th.amber_soft, th.amber_text),
        };
        aa_dot(
            px,
            w,
            h,
            334.0,
            32.0,
            4.0,
            if snap.effective_enabled { th.green } else { th.muted },
        );
        SelectObject(mem, f_icon);
        draw_text(mem, "\u{E7F4}", 344, 14, 368, 50, th.muted, DT_CENTER);
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!("App đang mở:  {exe_disp}   |   Tự động:"),
            372,
            14,
            682,
            50,
            th.text_2,
            DT_LEFT,
        );
        aa_round_rect(px, w, h, 686.0, 20.0, 738.0, 44.0, 7.0, mode_bg);
        SelectObject(mem, f_btn);
        draw_text(mem, mode_badge, 686, 20, 738, 44, mode_fg, DT_CENTER);

        // 3 nút hành động bên phải
        let toggle_fill = if hover == Some(Action::ToggleEnabled) {
            th.hover
        } else if snap.cfg.enabled {
            th.green_soft
        } else {
            th.subtle
        };
        let toggle_border = if snap.cfg.enabled {
            th.green
        } else {
            th.border_strong
        };
        aa_card(px, w, h, 772.0, 14.0, 882.0, 50.0, 18.0, toggle_fill, toggle_border);
        aa_dot(
            px,
            w,
            h,
            794.0,
            32.0,
            4.5,
            if snap.cfg.enabled { th.green } else { th.muted },
        );
        SelectObject(mem, f_btn);
        draw_text(
            mem,
            if snap.cfg.enabled { "Bật VI" } else { "Đã tắt" },
            804,
            14,
            872,
            50,
            if snap.cfg.enabled { th.green_text } else { th.text_2 },
            DT_CENTER,
        );
        push_hit(&mut hits, 772, 14, 882, 50, Action::ToggleEnabled);

        aa_card(
            px,
            w,
            h,
            892.0,
            14.0,
            990.0,
            50.0,
            18.0,
            if hover == Some(Action::OpenConfig) { th.hover } else { th.surface },
            th.border,
        );
        SelectObject(mem, f_icon);
        draw_text(mem, "\u{E9E9}", 904, 14, 926, 50, th.text_2, DT_CENTER);
        SelectObject(mem, f_btn);
        draw_text(mem, "Config", 926, 14, 982, 50, th.text_2, DT_CENTER);
        push_hit(&mut hits, 892, 14, 990, 50, Action::OpenConfig);

        aa_card(
            px,
            w,
            h,
            1000.0,
            14.0,
            (WIN_W - 18) as f32,
            50.0,
            18.0,
            if hover == Some(Action::HideToTray) { th.hover } else { th.surface },
            th.border,
        );
        SelectObject(mem, f_icon);
        draw_text(mem, "\u{ED1A}", 1010, 14, 1032, 50, th.text_2, DT_CENTER);
        SelectObject(mem, f_btn);
        draw_text(mem, "Ẩn khay", 1032, 14, WIN_W - 24, 50, th.text_2, DT_CENTER);
        push_hit(&mut hits, 1000, 14, WIN_W - 18, 50, Action::HideToTray);

        // ─── 2. HORIZONTAL TAB BAR CLEAN (y=65..106) ───
        draw_round_box(mem, 0, 65, WIN_W, 106, 0, th.surface, None);
        draw_line(mem, 0, 106, WIN_W, 106, th.border, 1);

        let tabs = [
            (Tab::Overview, "\u{E80F}", "Tổng quan"),
            (Tab::Apps, "\u{E7FC}", "Ứng dụng & Game"),
            (Tab::Macros, "\u{E8C8}", "Gõ tắt"),
            (Tab::Convert, "\u{E8AB}", "Chuyển mã"),
            (Tab::Settings, "\u{E713}", "Cài đặt"),
            (Tab::Guide, "\u{E897}", "Hướng dẫn"),
            (Tab::About, "\u{E946}", "Giới thiệu"),
        ];
        for (t, icon, label) in tabs {
            let (l, r) = tab_bounds(t);
            let active = tab == t;
            let hov = hover == Some(Action::SelectTab(t));
            if hov && !active {
                aa_round_rect(px, w, h, l as f32, 70.0, r as f32, 99.0, 7.0, th.subtle);
            }
            let col = if active {
                th.accent
            } else if hov {
                th.text
            } else {
                th.muted
            };
            SelectObject(mem, f_icon);
            draw_text(mem, icon, l + 8, 68, l + 32, 101, col, DT_CENTER);
            SelectObject(mem, f_tab);
            draw_text(mem, label, l + 32, 68, r - 6, 101, if active { th.text } else { col }, DT_LEFT);
            push_hit(&mut hits, l, 66, r, 105, Action::SelectTab(t));
        }
        aa_round_rect(px, w, h, (tab_l + 8) as f32, 103.0, (tab_r - 8) as f32, 106.0, 1.5, th.accent);

        // ─── 3. 5 SEPARATED KPI CARDS (y=118..224) ───
        let method_name = match snap.cfg.input_method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "S.Telex",
            InputMethod::Vni => "VNI",
            InputMethod::Viqr => "VIQR",
        };
        let hk_name = match snap.cfg.hotkey {
            Hotkey::AltZ => "Alt+Z",
            Hotkey::CtrlShift => "Ctrl+Shift",
            Hotkey::CapsLock => "CapsLock",
        };
        let kpis = [
            (
                th.accent,
                th.accent_soft,
                "\u{E765}",
                "Trạng thái",
                if snap.effective_enabled { "V" } else { "E" }.to_string(),
                if snap.effective_enabled { "Tiếng Việt" } else { "Tiếng Anh" }.to_string(),
                if snap.effective_enabled { "Đang hoạt động" } else { "Đang tạm dừng" }.to_string(),
            ),
            (
                th.indigo,
                lerp_color(th.surface, th.indigo, 0.12),
                "\u{E765}",
                "Kiểu gõ",
                method_name.to_string(),
                if snap.cfg.modern_tone { "oà, uý" } else { "òa, úy" }.to_string(),
                if snap.cfg.standalone_w { "W đơn → ư" } else { "Giữ nguyên W" }.to_string(),
            ),
            (
                th.amber,
                th.amber_soft,
                "\u{E7FC}",
                "Game đang chạy",
                format!("{}", snap.active_games_running),
                "đang mở".to_string(),
                format!("{} game đã cấu hình", snap.cfg.game_apps.len()),
            ),
            (
                th.green,
                th.green_soft,
                "\u{E945}",
                "Gõ tắt (Macro)",
                format!("{}", snap.cfg.macros.len()),
                "mục".to_string(),
                format!("Đã mở rộng {} lần", snap.macros_used),
            ),
            (
                th.accent,
                th.accent_soft,
                "\u{E9D2}",
                "Phiên gõ này",
                format!("{}", snap.keys_typed),
                "phím".to_string(),
                format!("{} dấu", snap.transforms),
            ),
        ];

        let gap = 12i32;
        let card_w_kpi = (WIN_W - 32 - gap * 4) / 5;
        let kpi_actions = [
            Action::ToggleEnabled,
            Action::SelectTab(Tab::Settings),
            Action::SelectTab(Tab::Apps),
            Action::SelectTab(Tab::Macros),
            Action::SelectTab(Tab::Overview),
        ];
        for (i, (col, soft_col, ico, label, val, unit, sub)) in kpis.iter().enumerate() {
            let x0 = 16 + i as i32 * (card_w_kpi + gap);
            let x1 = x0 + card_w_kpi;
            let act = kpi_actions[i].clone();
            let hov = hover.as_ref() == Some(&act);
            aa_card(
                px,
                w,
                h,
                x0 as f32,
                118.0,
                x1 as f32,
                224.0,
                11.0,
                if hov { th.subtle } else { th.surface },
                if hov { th.border_strong } else { th.border },
            );

            if i == 0 {
                aa_dot(px, w, h, (x0 + 18) as f32, 138.0, 3.8, *col);
                SelectObject(mem, f_small);
                draw_text(mem, label, x0 + 28, 126, x1 - 70, 150, th.text_2, DT_LEFT);
                // Hotkey badge góc phải card Trạng thái
                aa_card(px, w, h, (x1 - 68) as f32, 126.0, (x1 - 12) as f32, 148.0, 6.0, th.subtle, th.border);
                draw_text(mem, hk_name, x1 - 68, 126, x1 - 12, 148, th.text_2, DT_CENTER);
            } else {
                SelectObject(mem, f_small);
                draw_text(mem, label, x0 + 14, 126, x1 - 46, 150, th.text_2, DT_LEFT);
                aa_round_rect(px, w, h, (x1 - 40) as f32, 127.0, (x1 - 12) as f32, 155.0, 7.0, *soft_col);
                SelectObject(mem, f_icon);
                draw_text(mem, ico, x1 - 40, 127, x1 - 12, 155, *col, DT_CENTER);
            }

            SelectObject(mem, f_kpi);
            let vw = measure_width(mem, val);
            draw_text(mem, val, x0 + 14, 152, x0 + 14 + vw + 8, 186, th.text, DT_LEFT);
            SelectObject(mem, f_small);
            draw_text(mem, unit, x0 + 22 + vw, 160, x1 - 12, 186, th.muted, DT_LEFT);

            if i == 2 {
                // Progress bar phản ánh đúng tỉ lệ game đang mở / tổng game đã cấu hình
                aa_round_rect(px, w, h, (x0 + 14) as f32, 190.0, (x1 - 14) as f32, 194.0, 2.0, th.track);
                if snap.active_games_running > 0 && !snap.cfg.game_apps.is_empty() {
                    let ratio = (snap.active_games_running as f32 / snap.cfg.game_apps.len() as f32).clamp(0.0, 1.0);
                    let fw = ((x1 - x0 - 28) as f32 * ratio).max(6.0);
                    aa_round_rect(px, w, h, (x0 + 14) as f32, 190.0, (x0 + 14) as f32 + fw, 194.0, 2.0, *col);
                }
                draw_text(mem, sub, x0 + 14, 198, x1 - 12, 218, th.muted, DT_LEFT);
            } else if i == 3 {
                // Progress bar phản ánh đúng tỉ lệ macro thường / tổng (thường + game)
                aa_round_rect(px, w, h, (x0 + 14) as f32, 190.0, (x1 - 14) as f32, 194.0, 2.0, th.track);
                let total_m = snap.cfg.macros.len() + snap.cfg.game_macros.len();
                if snap.cfg.macro_enabled && total_m > 0 {
                    let ratio = (snap.cfg.macros.len() as f32 / total_m as f32).clamp(0.0, 1.0);
                    let fw = ((x1 - x0 - 28) as f32 * ratio).max(6.0);
                    aa_round_rect(px, w, h, (x0 + 14) as f32, 190.0, (x0 + 14) as f32 + fw, 194.0, 2.0, *col);
                }
                draw_text(mem, sub, x0 + 14, 198, x1 - 12, 218, th.muted, DT_LEFT);
            } else if i == 4 {
                draw_text(mem, sub, x1 - 66, 160, x1 - 14, 186, th.muted, DT_RIGHT);
                draw_sparkline(mem, x0 + 14, 214, (x1 - x0) - 28, 18, &snap.activity, *col);
            } else {
                draw_text(mem, sub, x0 + 14, 196, x1 - 12, 218, th.muted, DT_LEFT);
            }
            push_hit(&mut hits, x0, 118, x1, 224, act);
        }

        // ─── 4. MAIN AREA (y=236..654) ───
        let main_r = 804;
        let side_l = 818;
        let y_off = tab_off;

        match tab {
            Tab::Overview => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Điều khiển nhanh", 34, 248, 360, 280, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Tất cả công tắc phản hồi mượt mà — lưu tức thì vào config.toml",
                    34,
                    278,
                    600,
                    298,
                    th.muted,
                    DT_LEFT,
                );

                // Badge đếm số tính năng đang bật
                let active_cnt = [
                    snap.cfg.modern_tone,
                    snap.cfg.free_tone,
                    snap.cfg.spell_check,
                    snap.cfg.standalone_w,
                    snap.cfg.auto_switch,
                    snap.cfg.game_mode,
                    snap.cfg.fix_browser_bar,
                    snap.cfg.macro_enabled,
                ]
                .into_iter()
                .filter(|&b| b)
                .count();
                aa_card(px, w, h, (main_r - 134) as f32, 256.0, (main_r - 24) as f32, 284.0, 14.0, th.accent_soft, th.accent);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    &format!("{active_cnt} / 8 đang bật"),
                    main_r - 134,
                    256,
                    main_r - 24,
                    284,
                    th.accent,
                    DT_CENTER,
                );

                let tiles = [
                    (0usize, "\u{E8D2}", "Đặt dấu kiểu mới", "oà, uý thay vì òa, úy", Action::ToggleModernTone, th.cyan, lerp_color(th.surface, th.cyan, 0.14)),
                    (1, "\u{E70F}", "Bỏ dấu tự do", "Thêm dấu bất kỳ vị trí nào", Action::ToggleFreeTone, th.indigo, lerp_color(th.surface, th.indigo, 0.14)),
                    (2, "\u{E73E}", "Kiểm tra chính tả", "Tránh biến đổi từ tiếng Anh", Action::ToggleSpellCheck, th.green, th.green_soft),
                    (3, "\u{E765}", "Gõ W đơn thành ư", "Tắt để không lỗi phím W game", Action::ToggleStandaloneW, th.amber, th.amber_soft),
                    (4, "\u{E7F4}", "Tự chuyển theo app", "IDE / Terminal tự sang EN", Action::ToggleAutoSwitch, th.accent, th.accent_soft),
                    (5, "\u{E7FC}", "Chế độ Game (Đa game)", "FCO, FIFA, Val, CS2, LoL, GTA5...", Action::ToggleGameMode, th.amber, th.amber_soft),
                    (6, "\u{E721}", "Fix thanh địa chỉ", "Giảm lỗi autocomplete", Action::ToggleFixBrowser, th.cyan, lerp_color(th.surface, th.cyan, 0.14)),
                    (7, "\u{E945}", "Gõ tắt (Macro)", "Mở rộng khi nhấn Space", Action::ToggleMacro, th.green, th.green_soft),
                ];

                let card_w = 368;
                let card_h = 76;
                for (idx, (sw_i, ico, title, sub, action, col, soft)) in tiles.iter().enumerate() {
                    let col_i = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col_i * (card_w + 16);
                    let t = 308 + row * (card_h + 10);
                    let r = l + card_w;
                    let b = t + card_h;
                    let fill = if hover.as_ref() == Some(action) {
                        lerp_color(th.subtle, th.hover, hov_a)
                    } else {
                        th.subtle
                    };
                    let bdr = if hover.as_ref() == Some(action) {
                        lerp_color(th.border, th.border_strong, hov_a)
                    } else {
                        th.border
                    };
                    let ta = t + y_off;
                    let ba = b + y_off;
                    aa_card(px, w, h, l as f32, ta as f32, r as f32, ba as f32, 10.0, fill, bdr);
                    // Ô icon bo góc nền pastel sắc nét
                    aa_round_rect(px, w, h, (l + 14) as f32, (ta + 20) as f32, (l + 50) as f32, (ta + 56) as f32, 9.0, *soft);
                    SelectObject(mem, f_icon);
                    draw_text(mem, ico, l + 14, ta + 20, l + 50, ta + 56, *col, DT_CENTER);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 62, ta + 14, r - 66, ta + 40, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 62, ta + 40, r - 66, ta + 64, th.muted, DT_LEFT);
                    aa_switch(px, w, h, (r - 60) as f32, (ta + 25) as f32, sw_pos[*sw_i], th);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }
            }
            Tab::Apps => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Quản lý Ứng dụng & Game", 34, 246, 440, 276, th.text, DT_LEFT);

                let rf_hov = hover == Some(Action::ResetAppsToDefault);
                aa_card(px, w, h, 588.0, 248.0, (main_r - 22) as f32, 282.0, 8.0, if rf_hov { th.hover } else { th.surface }, th.border);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E72C}", 598, 248, 622, 282, th.text_2, DT_CENTER);
                SelectObject(mem, f_btn);
                draw_text(mem, "Khôi phục mặc định", 622, 248, main_r - 28, 282, th.text_2, DT_CENTER);
                push_hit(&mut hits, 588, 248, main_r - 22, 282, Action::ResetAppsToDefault);

                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "VI = Gõ tiếng Việt · EN = Tự tắt (IDE/VS Code) · GAME = Giữ phím W + gửi phím chậm",
                    34,
                    276,
                    main_r - 18,
                    296,
                    th.muted,
                    DT_LEFT,
                );

                let filter = APP_FILTER.get();
                let filters = [
                    (AppFilter::Running, "Đang chạy", 34, 138),
                    (AppFilter::All, "Đã cấu hình", 146, 268),
                    (AppFilter::Game, "Game", 276, 354),
                    (AppFilter::English, "Tiếng Anh", 362, 466),
                ];
                aa_round_rect(px, w, h, 30.0, 304.0, 470.0, 342.0, 8.0, th.track);
                SelectObject(mem, f_btn);
                for (f, lbl, fl, fr) in filters {
                    let act = filter == f;
                    let hov = !act && hover == Some(Action::SetAppFilter(f));
                    if act {
                        aa_card(px, w, h, fl as f32, 307.0, fr as f32, 339.0, 6.0, th.surface, th.border_strong);
                    } else if hov {
                        aa_round_rect(px, w, h, fl as f32, 307.0, fr as f32, 339.0, 6.0, th.hover);
                    }
                    draw_text(mem, lbl, fl, 307, fr, 339, if act { th.text } else { th.text_2 }, DT_CENTER);
                    push_hit(&mut hits, fl, 307, fr, 339, Action::SetAppFilter(f));
                }

                let mut combined: Vec<(String, AppMode)> = Vec::new();
                match filter {
                    AppFilter::Running => {
                        for exe in &snap.running_apps {
                            combined.push((exe.clone(), snap.cfg.app_mode(exe)));
                        }
                    }
                    AppFilter::All => {
                        for g in &snap.cfg.game_apps {
                            combined.push((g.clone(), AppMode::Game));
                        }
                        for e in &snap.cfg.english_apps {
                            combined.push((e.clone(), AppMode::En));
                        }
                    }
                    AppFilter::Game => {
                        for g in &snap.cfg.game_apps {
                            combined.push((g.clone(), AppMode::Game));
                        }
                    }
                    AppFilter::English => {
                        for e in &snap.cfg.english_apps {
                            combined.push((e.clone(), AppMode::En));
                        }
                    }
                }

                let per_page = 6usize;
                let total_pages = (combined.len().max(1) + per_page - 1) / per_page;
                let mut page = APPS_PAGE.get();
                if page >= total_pages {
                    page = total_pages - 1;
                    APPS_PAGE.set(page);
                }

                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    &format!("Trang {}/{} ({} app)", page + 1, total_pages, combined.len()),
                    490,
                    307,
                    686,
                    339,
                    th.muted,
                    DT_RIGHT,
                );
                aa_card(px, w, h, 696.0, 307.0, 738.0, 339.0, 7.0, if hover == Some(Action::AppsPrevPage) { th.hover } else { th.surface }, th.border);
                draw_text(mem, "‹", 696, 307, 738, 339, th.text, DT_CENTER);
                push_hit(&mut hits, 696, 307, 738, 339, Action::AppsPrevPage);
                aa_card(px, w, h, 744.0, 307.0, (main_r - 22) as f32, 339.0, 7.0, if hover == Some(Action::AppsNextPage) { th.hover } else { th.surface }, th.border);
                draw_text(mem, "›", 744, 307, main_r - 22, 339, th.text, DT_CENTER);
                push_hit(&mut hits, 744, 307, main_r - 22, 339, Action::AppsNextPage);

                // Khung bảng bo góc phẳng
                aa_card(px, w, h, 30.0, 352.0, (main_r - 22) as f32, 636.0, 10.0, th.surface, th.border);
                aa_round_rect(px, w, h, 31.0, 353.0, (main_r - 23) as f32, 384.0, 9.0, th.subtle);
                draw_line(mem, 30, 384, main_r - 22, 384, th.border, 1);
                SelectObject(mem, f_small);
                draw_text(mem, "TÊN ỨNG DỤNG (.EXE)", 48, 353, 460, 384, th.muted, DT_LEFT);
                draw_text(mem, "CHỌN CHẾ ĐỘ", 510, 353, main_r - 36, 384, th.muted, DT_RIGHT);

                let start = page * per_page;
                for (idx, (exe, mode)) in combined.iter().skip(start).take(per_page).enumerate() {
                    let y = 385 + idx as i32 * 41 + y_off;
                    if idx > 0 {
                        draw_line(mem, 44, y, main_r - 36, y, th.border, 1);
                    }
                    let dot_c = match mode {
                        AppMode::Game => th.amber,
                        AppMode::En => th.muted,
                        AppMode::Vi => th.green,
                    };
                    aa_dot(px, w, h, 48.0, (y + 20) as f32, 4.5, dot_c);
                    SelectObject(mem, f_label);
                    draw_text(mem, exe, 64, y, 490, y + 40, th.text, DT_LEFT);

                    // Nhóm 3 nút VI | EN | GAME gọn gàng có viền SDF AA
                    let btns = [
                        (AppMode::Vi, "VI", 548, 606, th.green_soft, th.green, th.green_text),
                        (AppMode::En, "EN", 614, 672, th.accent_soft, th.accent, th.accent),
                        (AppMode::Game, "GAME", 680, 760, th.amber_soft, th.amber, th.amber_text),
                    ];
                    SelectObject(mem, f_btn);
                    for (target, lbl, bl, br, act_bg, act_bdr, act_fg) in btns {
                        let is_act = *mode == target;
                        aa_card(
                            px,
                            w,
                            h,
                            bl as f32,
                            (y + 7) as f32,
                            br as f32,
                            (y + 33) as f32,
                            7.0,
                            if is_act { act_bg } else { th.surface },
                            if is_act { act_bdr } else { th.border },
                        );
                        draw_text(
                            mem,
                            lbl,
                            bl,
                            y + 7,
                            br,
                            y + 33,
                            if is_act { act_fg } else { th.muted },
                            DT_CENTER,
                        );
                        push_hit(
                            &mut hits,
                            bl,
                            y + 7,
                            br,
                            y + 33,
                            Action::SetAppMode(exe.clone(), target),
                        );
                    }
                }
            }
            Tab::Macros => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Bảng gõ tắt (Macro)", 34, 246, 380, 276, th.text, DT_LEFT);

                let mm_hov = hover == Some(Action::MergeDefaultMacros);
                aa_card(px, w, h, 594.0, 248.0, (main_r - 22) as f32, 282.0, 8.0, if mm_hov { th.hover } else { th.accent_soft }, th.accent);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E8C8}", 604, 248, 628, 282, th.accent, DT_CENTER);
                SelectObject(mem, f_btn);
                let def_m_label = format!("Nạp {} macro mẫu", Config::default_macros().len());
                draw_text(mem, &def_m_label, 628, 248, main_r - 28, 282, th.accent, DT_CENTER);
                push_hit(&mut hits, 594, 248, main_r - 22, 282, Action::MergeDefaultMacros);

                SelectObject(mem, f_small);
                draw_text(mem, "Tự động mở rộng từ viết tắt khi nhấn Space", 34, 274, 420, 294, th.muted, DT_LEFT);

                // Card chứa 2 ô nhập + nút + Thêm
                aa_card(px, w, h, 30.0, 294.0, (main_r - 22) as f32, 350.0, 10.0, th.subtle, th.border);
                draw_text(mem, "Từ khóa (vd: tks)", 34, 295, 194, 310, th.muted, DT_LEFT);
                draw_text(mem, "Nội dung mở rộng (vd: cảm ơn bạn)", 206, 295, 650, 310, th.muted, DT_LEFT);

                let add_hov = hover == Some(Action::SubmitMacroFromInputs);
                aa_round_rect(
                    px,
                    w,
                    h,
                    662.0,
                    307.0,
                    (main_r - 30) as f32,
                    341.0,
                    7.0,
                    if add_hov { lerp_color(th.accent, th.white, 0.14) } else { th.accent },
                );
                SelectObject(mem, f_btn);
                draw_text(mem, "+ Thêm", 662, 307, main_r - 30, 341, th.white, DT_CENTER);
                push_hit(&mut hits, 662, 307, main_r - 30, 341, Action::SubmitMacroFromInputs);

                let items: Vec<(&String, &String)> = snap.cfg.macros.iter().collect();
                let per_page = 6usize;
                let total_pages = (items.len().max(1) + per_page - 1) / per_page;
                let mut page = MACROS_PAGE.get();
                if page >= total_pages {
                    page = total_pages - 1;
                    MACROS_PAGE.set(page);
                }

                // Khung bảng Macro bo góc
                aa_card(px, w, h, 30.0, 360.0, (main_r - 22) as f32, 636.0, 10.0, th.surface, th.border);
                aa_round_rect(px, w, h, 31.0, 361.0, (main_r - 23) as f32, 392.0, 9.0, th.subtle);
                draw_line(mem, 30, 392, main_r - 22, 392, th.border, 1);
                SelectObject(mem, f_small);
                draw_text(mem, "TỪ KHÓA", 48, 361, 190, 392, th.muted, DT_LEFT);
                draw_text(mem, "NỘI DUNG MỞ RỘNG", 214, 361, 560, 392, th.muted, DT_LEFT);
                draw_text(
                    mem,
                    &format!("Trang {}/{}", page + 1, total_pages),
                    560,
                    361,
                    686,
                    392,
                    th.muted,
                    DT_RIGHT,
                );
                aa_card(px, w, h, 696.0, 364.0, 738.0, 389.0, 6.0, th.surface, th.border);
                draw_text(mem, "‹", 696, 364, 738, 389, th.text, DT_CENTER);
                push_hit(&mut hits, 696, 364, 738, 389, Action::MacrosPrevPage);
                aa_card(px, w, h, 744.0, 364.0, (main_r - 30) as f32, 389.0, 6.0, th.surface, th.border);
                draw_text(mem, "›", 744, 364, main_r - 30, 389, th.text, DT_CENTER);
                push_hit(&mut hits, 744, 364, main_r - 30, 389, Action::MacrosNextPage);

                let start = page * per_page;
                for (idx, (k, v)) in items.iter().skip(start).take(per_page).enumerate() {
                    let y = 393 + idx as i32 * 40 + y_off;
                    if idx > 0 {
                        draw_line(mem, 44, y, main_r - 36, y, th.border, 1);
                    }
                    // Keyword badge bo góc nền accent_soft
                    SelectObject(mem, f_btn);
                    let kw = (measure_width(mem, k) + 22).clamp(44, 130);
                    aa_card(px, w, h, 46.0, (y + 7) as f32, (46 + kw) as f32, (y + 33) as f32, 6.0, th.accent_soft, th.border);
                    draw_text(mem, k, 46, y + 7, 46 + kw, y + 33, th.accent, DT_CENTER);

                    SelectObject(mem, f_label);
                    draw_text(mem, "→", 184, y, 210, y + 40, th.muted, DT_CENTER);
                    draw_text(mem, v, 214, y, main_r - 94, y + 40, th.text, DT_LEFT);

                    let del_act = Action::RemoveMacro((*k).clone());
                    let del_hov = hover.as_ref() == Some(&del_act);
                    aa_card(
                        px,
                        w,
                        h,
                        (main_r - 86) as f32,
                        (y + 7) as f32,
                        (main_r - 30) as f32,
                        (y + 33) as f32,
                        6.0,
                        if del_hov { th.red_soft } else { th.surface },
                        if del_hov { th.red_border } else { th.border },
                    );
                    SelectObject(mem, f_small);
                    draw_text(
                        mem,
                        "Xóa",
                        main_r - 86,
                        y + 7,
                        main_r - 30,
                        y + 33,
                        if del_hov { th.red } else { th.muted },
                        DT_CENTER,
                    );
                    push_hit(&mut hits, main_r - 86, y + 7, main_r - 30, y + 33, del_act);
                }
            }
            Tab::Convert => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Chuyển mã & Chuẩn hóa Clipboard", 34, 248, 520, 278, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Copy văn bản (Ctrl+C), sau đó nhấn 1 nút bên dưới để chuyển đổi trực tiếp trong Clipboard.",
                    34,
                    278,
                    600,
                    298,
                    th.muted,
                    DT_LEFT,
                );
                aa_card(px, w, h, (main_r - 150) as f32, 256.0, (main_r - 24) as f32, 284.0, 14.0, th.accent_soft, th.accent);
                draw_text(mem, "8 công cụ nhanh", main_r - 150, 256, main_r - 24, 284, th.accent, DT_CENTER);

                let actions = [
                    ("\u{E8D2}", "Bỏ dấu tiếng Việt", "Tiếng Việt Đẹp → Tieng Viet Dep", Action::ConvertStripAccents, th.accent, th.accent_soft),
                    ("\u{E70F}", "Chuẩn hóa khoảng trắng", "Xóa dấu cách thừa liên tiếp", Action::ConvertNormalizeSpaces, th.green, th.green_soft),
                    ("\u{E8E9}", "CHUYỂN IN HOA", "tiếng việt → TIẾNG VIỆT", Action::ConvertUpper, th.indigo, lerp_color(th.surface, th.indigo, 0.14)),
                    ("\u{E8E8}", "chuyển in thường", "TIẾNG VIỆT → tiếng việt", Action::ConvertLower, th.amber, th.amber_soft),
                    ("\u{E8D3}", "Viết Hoa Đầu Từ", "việt nam → Việt Nam", Action::ConvertTitle, th.rose, th.red_soft),
                    ("\u{E8AB}", "Unicode → VNI Windows", "Xuất sang bảng mã VNI cũ", Action::ConvertUnicodeToVni, th.amber, th.amber_soft),
                    ("\u{E8AB}", "VNI Windows → Unicode", "Chuyển văn bản VNI về Unicode", Action::ConvertVniToUnicode, th.cyan, lerp_color(th.surface, th.cyan, 0.14)),
                    ("\u{E8C8}", "Unicode → TCVN3 (ABC)", "Xuất sang bảng mã .VnTime cũ", Action::ConvertUnicodeToTcvn3, th.accent, th.accent_soft),
                ];

                let cw = 368;
                let ch = 70;
                for (idx, (ico, title, sub, action, col, soft)) in actions.iter().enumerate() {
                    let col_i = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col_i * (cw + 16);
                    let t = 308 + row * (ch + 10) + y_off;
                    let r = l + cw;
                    let b = t + ch;
                    let hov = hover.as_ref() == Some(action);
                    aa_card(px, w, h, l as f32, t as f32, r as f32, b as f32, 10.0, if hov { th.hover } else { th.subtle }, if hov { *col } else { th.border });
                    // Thanh màu dọc bên trái thẻ
                    aa_round_rect(px, w, h, l as f32, (t + 10) as f32, (l + 4) as f32, (b - 10) as f32, 2.0, *col);
                    // Ô icon bên trái
                    aa_round_rect(px, w, h, (l + 16) as f32, (t + 17) as f32, (l + 52) as f32, (t + 53) as f32, 9.0, *soft);
                    SelectObject(mem, f_icon);
                    draw_text(mem, ico, l + 16, t + 17, l + 52, t + 53, *col, DT_CENTER);
                    // Text
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 64, t + 11, r - 48, t + 37, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 64, t + 37, r - 48, t + 61, th.muted, DT_LEFT);
                    // Icon clipboard nhỏ bên phải
                    aa_card(px, w, h, (r - 42) as f32, (t + 20) as f32, (r - 12) as f32, (t + 50) as f32, 7.0, th.surface, th.border);
                    SelectObject(mem, f_icon);
                    draw_text(mem, "\u{E77F}", r - 42, t + 20, r - 12, t + 50, th.muted, DT_CENTER);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }

                if let Some(ref st_msg) = snap.clipboard_status {
                    aa_card(px, w, h, 34.0, 622.0, (main_r - 20) as f32, 646.0, 7.0, th.green_soft, th.green);
                    SelectObject(mem, f_small);
                    draw_text(mem, st_msg, 48, 622, main_r - 30, 646, th.green_text, DT_LEFT);
                }
            }
            Tab::Settings => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Cài đặt hệ thống", 34, 246, 360, 276, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Màu sắc tự đồng bộ theo Windows — lưu tức thì vào config.toml",
                    34,
                    274,
                    600,
                    294,
                    th.muted,
                    DT_LEFT,
                );

                // Row 1: Giao diện
                let r1 = 300 + y_off;
                aa_card(px, w, h, 34.0, r1 as f32, (main_r - 24) as f32, (r1 + 52) as f32, 10.0, th.subtle, th.border);
                aa_round_rect(px, w, h, 46.0, (r1 + 10) as f32, 78.0, (r1 + 42) as f32, 8.0, th.red_soft);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E790}", 46, r1 + 10, 78, r1 + 42, th.rose, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Giao diện", 90, r1, 250, r1 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r1 + 8) as f32, (main_r - 38) as f32, (r1 + 44) as f32, 8.0, th.track);
                aa_card(px, w, h, seg_l[0], (r1 + 11) as f32, seg_r[0], (r1 + 41) as f32, 6.0, th.surface, th.border_strong);
                SelectObject(mem, f_btn);
                let themes = [
                    (ThemeMode::System, "Theo Windows", 374, 514),
                    (ThemeMode::Light, "Sáng", 518, 636),
                    (ThemeMode::Dark, "Tối", 640, main_r - 42),
                ];
                for (tm, lbl, l, r) in themes {
                    let act = snap.cfg.theme == tm;
                    let hov = !act && hover == Some(Action::SetTheme(tm));
                    if hov {
                        aa_round_rect(px, w, h, l as f32, (r1 + 11) as f32, r as f32, (r1 + 41) as f32, 6.0, th.hover);
                    }
                    draw_text(mem, lbl, l, r1 + 11, r, r1 + 41, if act { th.text } else { th.text_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 311, r, 341, Action::SetTheme(tm));
                }

                // Row 2: Kiểu gõ
                let r2 = 358 + y_off;
                aa_card(px, w, h, 34.0, r2 as f32, (main_r - 24) as f32, (r2 + 52) as f32, 10.0, th.subtle, th.border);
                aa_round_rect(px, w, h, 46.0, (r2 + 10) as f32, 78.0, (r2 + 42) as f32, 8.0, th.accent_soft);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E765}", 46, r2 + 10, 78, r2 + 42, th.accent, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Kiểu gõ", 90, r2, 250, r2 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 286.0, (r2 + 8) as f32, (main_r - 38) as f32, (r2 + 44) as f32, 8.0, th.track);
                aa_card(px, w, h, seg_l[1], (r2 + 11) as f32, seg_r[1], (r2 + 41) as f32, 6.0, th.surface, th.border_strong);
                SelectObject(mem, f_btn);
                let methods = [
                    (InputMethod::Telex, "Telex", 290, 392),
                    (InputMethod::SimpleTelex, "Simple Telex", 396, 536),
                    (InputMethod::Vni, "VNI", 540, 648),
                    (InputMethod::Viqr, "VIQR", 652, main_r - 42),
                ];
                for (m, lbl, l, r) in methods {
                    let act = snap.cfg.input_method == m;
                    let hov = !act && hover == Some(Action::SetMethod(m));
                    if hov {
                        aa_round_rect(px, w, h, l as f32, (r2 + 11) as f32, r as f32, (r2 + 41) as f32, 6.0, th.hover);
                    }
                    draw_text(mem, lbl, l, r2 + 11, r, r2 + 41, if act { th.text } else { th.text_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 369, r, 399, Action::SetMethod(m));
                }

                // Row 3: Phím tắt
                let r3 = 416 + y_off;
                aa_card(px, w, h, 34.0, r3 as f32, (main_r - 24) as f32, (r3 + 52) as f32, 10.0, th.subtle, th.border);
                aa_round_rect(px, w, h, 46.0, (r3 + 10) as f32, 78.0, (r3 + 42) as f32, 8.0, lerp_color(th.surface, th.cyan, 0.14));
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E8AB}", 46, r3 + 10, 78, r3 + 42, th.cyan, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Phím tắt VI / EN", 90, r3, 260, r3 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r3 + 8) as f32, (main_r - 38) as f32, (r3 + 44) as f32, 8.0, th.track);
                aa_card(px, w, h, seg_l[2], (r3 + 11) as f32, seg_r[2], (r3 + 41) as f32, 6.0, th.surface, th.border_strong);
                SelectObject(mem, f_btn);
                let hks = [
                    (Hotkey::AltZ, "Alt+Z", 374, 498),
                    (Hotkey::CtrlShift, "Ctrl+Shift", 502, 636),
                    (Hotkey::CapsLock, "CapsLock", 640, main_r - 42),
                ];
                for (hk, lbl, l, r) in hks {
                    let act = snap.cfg.hotkey == hk;
                    let hov = !act && hover == Some(Action::SetHotkey(hk));
                    if hov {
                        aa_round_rect(px, w, h, l as f32, (r3 + 11) as f32, r as f32, (r3 + 41) as f32, 6.0, th.hover);
                    }
                    draw_text(mem, lbl, l, r3 + 11, r, r3 + 41, if act { th.text } else { th.text_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 427, r, 457, Action::SetHotkey(hk));
                }

                // Row 4: Độ trễ Game Mode
                let r4 = 474 + y_off;
                aa_card(px, w, h, 34.0, r4 as f32, (main_r - 24) as f32, (r4 + 52) as f32, 10.0, th.subtle, th.border);
                aa_round_rect(px, w, h, 46.0, (r4 + 10) as f32, 78.0, (r4 + 42) as f32, 8.0, th.amber_soft);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E945}", 46, r4 + 10, 78, r4 + 42, th.amber_text, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Độ trễ Game Mode", 90, r4, 280, r4 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r4 + 8) as f32, (main_r - 38) as f32, (r4 + 44) as f32, 8.0, th.track);
                aa_card(px, w, h, seg_l[3], (r4 + 11) as f32, seg_r[3], (r4 + 41) as f32, 6.0, th.surface, th.border_strong);
                SelectObject(mem, f_btn);
                let delays = [
                    (0u32, "0 ms", 374, 466),
                    (4u32, "4 ms", 470, 564),
                    (8u32, "8 ms", 568, 662),
                    (15u32, "15 ms", 666, main_r - 42),
                ];
                for (d, lbl, l, r) in delays {
                    let act = snap.cfg.game_delay_ms == d;
                    let hov = !act && hover == Some(Action::SetGameDelay(d));
                    if hov {
                        aa_round_rect(px, w, h, l as f32, (r4 + 11) as f32, r as f32, (r4 + 41) as f32, 6.0, th.hover);
                    }
                    draw_text(mem, lbl, l, r4 + 11, r, r4 + 41, if act { th.text } else { th.text_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 485, r, 515, Action::SetGameDelay(d));
                }

                // Row 5: Chạy khi mở máy + Luôn mở bằng Admin
                let r5 = 534 + y_off;
                let st_hov = hover == Some(Action::ToggleStartup);
                aa_card(px, w, h, 34.0, r5 as f32, 398.0, (r5 + 56) as f32, 10.0, if st_hov { th.hover } else { th.subtle }, th.border);
                aa_round_rect(px, w, h, 46.0, (r5 + 12) as f32, 78.0, (r5 + 44) as f32, 8.0, th.green_soft);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E7E8}", 46, r5 + 12, 78, r5 + 44, th.green_text, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Chạy khi mở máy", 90, r5 + 6, 330, r5 + 32, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, if snap.startup_enabled { "Đang bật tự khởi động" } else { "Tắt tự khởi động" }, 90, r5 + 30, 330, r5 + 50, th.muted, DT_LEFT);
                aa_switch(px, w, h, 338.0, (r5 + 15) as f32, sw_pos[8], th);
                push_hit(&mut hits, 34, 534, 398, 590, Action::ToggleStartup);

                let adm_hov = hover == Some(Action::ToggleRunAsAdmin);
                aa_card(px, w, h, 412.0, r5 as f32, (main_r - 24) as f32, (r5 + 56) as f32, 10.0, if adm_hov { th.hover } else { th.subtle }, th.border);
                aa_round_rect(px, w, h, 424.0, (r5 + 12) as f32, 456.0, (r5 + 44) as f32, 8.0, if snap.is_admin { th.green_soft } else { th.accent_soft });
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E72E}", 424, r5 + 12, 456, r5 + 44, if snap.is_admin { th.green_text } else { th.accent }, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Luôn mở bằng Admin", 468, r5 + 6, 706, r5 + 32, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                let adm_sub = match (snap.cfg.run_as_admin, snap.is_admin) {
                    (true, true) => "Bật · Hiện đang chạy quyền Admin",
                    (true, false) => "Bật · Sẽ yêu cầu Admin khi mở lại",
                    (false, true) => "Tắt · Phiên này đang là Admin",
                    (false, false) => "Tắt · Bật để dùng cho game/app Admin",
                };
                draw_text(mem, adm_sub, 468, r5 + 30, 714, r5 + 50, th.muted, DT_LEFT);
                aa_switch(px, w, h, (main_r - 82) as f32, (r5 + 15) as f32, sw_pos[9], th);
                push_hit(&mut hits, 412, 534, main_r - 24, 590, Action::ToggleRunAsAdmin);

                // Footer buttons
                let r6 = 602 + y_off;
                aa_card(px, w, h, 34.0, r6 as f32, 224.0, (r6 + 38) as f32, 8.0, if hover == Some(Action::OpenConfig) { th.hover } else { th.surface }, th.border);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E8A5}", 46, r6, 70, r6 + 38, th.text_2, DT_CENTER);
                SelectObject(mem, f_btn);
                draw_text(mem, "Mở config.toml", 70, r6, 214, r6 + 38, th.text, DT_CENTER);
                push_hit(&mut hits, 34, 602, 224, 640, Action::OpenConfig);

                aa_card(px, w, h, 238.0, r6 as f32, 428.0, (r6 + 38) as f32, 8.0, if hover == Some(Action::ReloadConfig) { th.hover } else { th.surface }, th.border);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E72C}", 250, r6, 274, r6 + 38, th.text_2, DT_CENTER);
                SelectObject(mem, f_btn);
                draw_text(mem, "Tải lại cấu hình", 274, r6, 418, r6 + 38, th.text, DT_CENTER);
                push_hit(&mut hits, 238, 602, 428, 640, Action::ReloadConfig);
            }
            Tab::Guide => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);
                SelectObject(mem, f_title);
                draw_text(mem, "Hướng dẫn sử dụng nhanh", 34, 246, 460, 276, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    &format!("Tóm tắt cách dùng các tính năng chính của vnkey-rs {APP_VERSION}"),
                    34,
                    276,
                    main_r - 180,
                    296,
                    th.muted,
                    DT_LEFT,
                );
                aa_card(px, w, h, (main_r - 140) as f32, 254.0, (main_r - 24) as f32, 282.0, 14.0, th.accent_soft, th.accent);
                draw_text(mem, "5 mẹo cốt lõi", main_r - 140, 254, main_r - 24, 282, th.accent, DT_CENTER);

                let guides = [
                    (th.rose, th.red_soft, "\u{E7F4}", "01", "Tự tắt tiếng Việt khi mở VS Code / IDE", "Tab \"Ứng dụng & Game\" mặc định hiển thị các app đang chạy. Bấm EN ngay trên code.exe để tự tắt tiếng Việt."),
                    (th.amber, th.amber_soft, "\u{E7FC}", "02", "Chat có dấu trong Game (FC Online, FIFA, Val, CS2...)", "Đánh dấu GAME cho game đang chạy: giữ phím W đơn (uw→ư, aw→ă, ow→ơ) và gửi phím chậm (4–8ms) tránh mất chữ."),
                    (th.cyan, lerp_color(th.surface, th.cyan, 0.14), "\u{E8D2}", "03", "Gõ hết từ rồi mới gõ dấu (Telex / Simple Telex)", "Đã fix: nuawx → nữa; uuw / luuw → ưu / lưu; cuuws → cứu; huuwx → hữu. Khuyên dùng Simple Telex khi chơi game."),
                    (th.green, th.green_soft, "\u{E945}", "04", "Tự thêm/xóa Gõ tắt (Macro) ngay trên app", "Vào tab \"Gõ tắt\": gõ từ khóa + nội dung mở rộng rồi nhấn \"+ Thêm\". Gõ từ khóa + Space để mở rộng. Nhấn \"Xóa\" để gỡ."),
                    (th.accent, th.accent_soft, "\u{E72E}", "05", "Phím tắt, Giao diện & Quyền Administrator", "Nhấn Alt+Z (đổi ở tab Cài đặt) hoặc click trái icon khay. Có thể chọn Giao diện Theo Windows / Sáng / Tối."),
                ];

                for (i, (col, soft, ico, num, heading, body)) in guides.iter().enumerate() {
                    let y = 304 + i as i32 * 67 + y_off;
                    aa_card(px, w, h, 30.0, y as f32, (main_r - 22) as f32, (y + 59) as f32, 10.0, th.subtle, th.border);
                    aa_round_rect(px, w, h, 30.0, (y + 8) as f32, 34.0, (y + 51) as f32, 2.0, *col);
                    aa_round_rect(px, w, h, 46.0, (y + 13) as f32, 80.0, (y + 47) as f32, 8.0, *soft);
                    SelectObject(mem, f_icon);
                    draw_text(mem, ico, 46, y + 13, 80, y + 47, *col, DT_CENTER);
                    SelectObject(mem, f_small);
                    draw_text(mem, num, 92, y + 6, 118, y + 30, *col, DT_LEFT);
                    SelectObject(mem, f_label);
                    draw_text(mem, heading, 118, y + 6, main_r - 30, y + 30, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, body, 92, y + 31, main_r - 30, y + 54, th.text_2, DT_LEFT);
                }
            }
            Tab::About => {
                aa_card(px, w, h, 16.0, 236.0, main_r as f32, 654.0, 12.0, th.surface, th.border);

                // Hero Banner màu Accent hệ thống Windows
                let hero_col = th.accent;
                aa_round_rect(px, w, h, 34.0, (256 + y_off) as f32, (main_r - 24) as f32, (364 + y_off) as f32, 12.0, hero_col);
                // Nền tối nhẹ cho logo nổi bật trên banner
                aa_round_rect(px, w, h, 50.0, (278 + y_off) as f32, 114.0, (342 + y_off) as f32, 14.0, lerp_color(hero_col, th.white, 0.18));
                blit_rgba(px, w, h, 54, 282 + y_off, 56, LOGO_56_RGBA);

                SelectObject(mem, f_title);
                draw_text(mem, "vnkey-rs", 130, 276 + y_off, 250, 308 + y_off, th.white, DT_LEFT);
                aa_round_rect(px, w, h, 246.0, (282 + y_off) as f32, 314.0, (304 + y_off) as f32, 6.0, lerp_color(hero_col, th.white, 0.25));
                SelectObject(mem, f_small);
                draw_text(mem, APP_VERSION, 246, 282 + y_off, 314, 304 + y_off, th.white, DT_CENTER);
                draw_text(
                    mem,
                    "Bộ gõ tiếng Việt gọn nhẹ viết bằng Rust cho Windows 11",
                    130,
                    312 + y_off,
                    590,
                    338 + y_off,
                    lerp_color(hero_col, th.white, 0.88),
                    DT_LEFT,
                );
                // Pill MIT Open Source
                aa_round_rect(px, w, h, (main_r - 168) as f32, (292 + y_off) as f32, (main_r - 40) as f32, (324 + y_off) as f32, 16.0, th.white);
                SelectObject(mem, f_btn);
                draw_text(mem, "MIT Open Source", main_r - 168, 292 + y_off, main_r - 40, 324 + y_off, hero_col, DT_CENTER);

                // Card GitHub
                let gy = 382 + y_off;
                aa_card(px, w, h, 34.0, gy as f32, (main_r - 24) as f32, (gy + 82) as f32, 12.0, th.subtle, th.border);
                aa_round_rect(px, w, h, 50.0, (gy + 22) as f32, 88.0, (gy + 60) as f32, 10.0, th.red_soft);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E774}", 50, gy + 22, 88, gy + 60, th.rose, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Mã nguồn mở trên GitHub", 100, gy + 16, 410, gy + 44, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, "Tác giả: tainguyen4567 · github.com/tainguyen4567/vnkey-rs", 100, gy + 44, 460, gy + 66, th.text_2, DT_LEFT);

                let repo_url = "https://github.com/tainguyen4567/vnkey-rs".to_string();
                let rel_url = "https://github.com/tainguyen4567/vnkey-rs/releases".to_string();
                let b1_hov = hover == Some(Action::OpenUrl(repo_url.clone()));
                let b2_hov = hover == Some(Action::OpenUrl(rel_url.clone()));

                aa_round_rect(px, w, h, 470.0, (gy + 22) as f32, 622.0, (gy + 60) as f32, 8.0, if b1_hov { lerp_color(th.accent, th.white, 0.14) } else { th.accent });
                SelectObject(mem, f_btn);
                draw_text(mem, "Mở GitHub Repo", 470, gy + 22, 622, gy + 60, th.white, DT_CENTER);
                push_hit(&mut hits, 470, gy + 22, 622, gy + 60, Action::OpenUrl(repo_url));

                aa_card(px, w, h, 632.0, (gy + 22) as f32, (main_r - 36) as f32, (gy + 60) as f32, 8.0, if b2_hov { th.hover } else { th.surface }, th.border);
                draw_text(mem, "Xem Releases", 632, gy + 22, main_r - 36, gy + 60, th.text, DT_CENTER);
                push_hit(&mut hits, 632, gy + 22, main_r - 36, gy + 60, Action::OpenUrl(rel_url));

                // 3 info cards với thanh màu accent trên đỉnh
                let iy = 482 + y_off;
                let perf_desc = if snap.exe_size_kb > 0 {
                    format!("File {} KB · 0% CPU chờ", snap.exe_size_kb)
                } else {
                    "Gọn nhẹ · 0% CPU chờ".to_string()
                };
                let info_cards = [
                    ("\u{E950}", "Công nghệ", "Rust 2024 · windows-sys", th.cyan, lerp_color(th.surface, th.cyan, 0.14)),
                    ("\u{E9D2}", "Hiệu năng", perf_desc.as_str(), th.green, th.green_soft),
                    ("\u{E8D7}", "Tính năng nổi bật", "Telex · VNI · VIQR · Game Mode", th.amber, th.amber_soft),
                ];
                let iw = 238;
                for (i, (ico, title, desc, col, soft)) in info_cards.iter().enumerate() {
                    let xl = 34 + i as i32 * (iw + 16);
                    aa_card(px, w, h, xl as f32, iy as f32, (xl + iw) as f32, (iy + 120) as f32, 12.0, th.subtle, th.border);
                    aa_round_rect(px, w, h, (xl + 14) as f32, iy as f32, (xl + iw - 14) as f32, (iy + 3) as f32, 1.5, *col);
                    aa_round_rect(px, w, h, (xl + 18) as f32, (iy + 18) as f32, (xl + 54) as f32, (iy + 54) as f32, 9.0, *soft);
                    SelectObject(mem, f_icon);
                    draw_text(mem, ico, xl + 18, iy + 18, xl + 54, iy + 54, *col, DT_CENTER);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, xl + 18, iy + 62, xl + iw - 14, iy + 86, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, desc, xl + 18, iy + 86, xl + iw - 14, iy + 110, th.muted, DT_LEFT);
                }
            }
        }

        // ─── 5. RIGHT INSPECTOR SIDEBAR ───
        aa_card(px, w, h, side_l as f32, 236.0, (WIN_W - 16) as f32, 654.0, 12.0, th.surface, th.border);
        aa_dot(px, w, h, (WIN_W - 36) as f32, 262.0, 4.5, th.accent);
        SelectObject(mem, f_title);
        draw_text(mem, "Thông tin nhanh", side_l + 18, 246, WIN_W - 48, 278, th.text, DT_LEFT);
        draw_line(mem, side_l + 16, 286, WIN_W - 32, 286, th.border, 1);

        aa_card(px, w, h, (side_l + 16) as f32, 298.0, (WIN_W - 32) as f32, 404.0, 10.0, th.amber_soft, th.amber);
        SelectObject(mem, f_icon);
        draw_text(mem, "\u{EA18}", side_l + 24, 307, side_l + 46, 329, th.amber_text, DT_CENTER);
        SelectObject(mem, f_small);
        draw_text(mem, "Chống lỗi ưu / nữa / W game", side_l + 48, 307, WIN_W - 40, 329, th.amber_text, DT_LEFT);
        draw_text(mem, "• uu + w → ưu (không ra uư)", side_l + 28, 331, WIN_W - 40, 351, th.text_2, DT_LEFT);
        draw_text(mem, "• nua + w + x → nữa", side_l + 28, 351, WIN_W - 40, 371, th.text_2, DT_LEFT);
        draw_text(mem, "• W đơn giữ nguyên w game", side_l + 28, 371, WIN_W - 40, 391, th.text_2, DT_LEFT);

        let theme_label = match snap.cfg.theme {
            ThemeMode::System => if snap.is_light_theme { "Hệ thống: Sáng" } else { "Hệ thống: Tối" },
            ThemeMode::Light => "Thủ công: Sáng",
            ThemeMode::Dark => "Thủ công: Tối",
        };
        let engine_label = format!("vnkey-rs {APP_VERSION} (Rust)");
        let specs = [
            ("\u{E950}", "Engine", engine_label.as_str(), th.accent, th.accent_soft),
            ("\u{E790}", "Giao diện", theme_label, th.cyan, lerp_color(th.surface, th.cyan, 0.14)),
            ("\u{E8D2}", "Phông chữ", "Segoe UI Variable", th.indigo, lerp_color(th.surface, th.indigo, 0.14)),
            ("\u{E71D}", "App active", exe_disp, th.green, th.green_soft),
        ];
        for (i, (icon, k, v, col, soft)) in specs.iter().enumerate() {
            let y = 420 + i as i32 * 46;
            aa_round_rect(px, w, h, (side_l + 16) as f32, y as f32, (side_l + 48) as f32, (y + 32) as f32, 8.0, *soft);
            SelectObject(mem, f_icon);
            draw_text(mem, icon, side_l + 16, y, side_l + 48, y + 32, *col, DT_CENTER);
            SelectObject(mem, f_small);
            draw_text(mem, k, side_l + 56, y - 2, WIN_W - 28, y + 16, th.muted, DT_LEFT);
            SelectObject(mem, f_btn);
            draw_text(mem, v, side_l + 56, y + 14, WIN_W - 28, y + 34, th.text, DT_LEFT);
        }

        if let Some(ref cur_exe) = snap.last_exe {
            if cur_exe != "vnkey-rs.exe" {
                SelectObject(mem, f_small);
                draw_text(mem, "Đặt nhanh cho app:", side_l + 18, 594, WIN_W - 28, 612, th.muted, DT_LEFT);
                aa_card(px, w, h, (side_l + 16) as f32, 614.0, (side_l + 132) as f32, 644.0, 7.0, th.subtle, th.border);
                draw_text(mem, "Ép EN", side_l + 16, 614, side_l + 132, 644, th.text_2, DT_CENTER);
                push_hit(&mut hits, side_l + 16, 614, side_l + 132, 644, Action::SetAppMode(cur_exe.clone(), AppMode::En));

                aa_card(px, w, h, (side_l + 140) as f32, 614.0, (WIN_W - 32) as f32, 644.0, 7.0, th.amber_soft, th.amber);
                draw_text(mem, "Game", side_l + 140, 614, WIN_W - 32, 644, th.amber_text, DT_CENTER);
                push_hit(&mut hits, side_l + 140, 614, WIN_W - 32, 644, Action::SetAppMode(cur_exe.clone(), AppMode::Game));
            }
        }

        // ─── 6. BOTTOM STATUS BAR (y=672..712) ───
        draw_round_box(mem, 0, WIN_H - 40, WIN_W, WIN_H, 0, th.surface, None);
        draw_line(mem, 0, WIN_H - 40, WIN_W, WIN_H - 40, th.border, 1);
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!(
                "{APP_VERSION}   ·   Uptime {}   ·   {} phím   ·   {} dấu   ·   Đồng bộ màu Windows",
                format_uptime(snap.uptime_secs),
                snap.keys_typed,
                snap.transforms
            ),
            18,
            WIN_H - 40,
            720,
            WIN_H,
            th.muted,
            DT_LEFT,
        );

        aa_dot(
            px,
            w,
            h,
            (WIN_W - 252) as f32,
            (WIN_H - 20) as f32,
            4.5,
            if snap.effective_enabled {
                th.green
            } else {
                th.muted
            },
        );
        draw_text(
            mem,
            if snap.effective_enabled {
                "Đang chạy"
            } else {
                "Tạm dừng"
            },
            WIN_W - 240,
            WIN_H - 40,
            WIN_W - 138,
            WIN_H,
            th.text_2,
            DT_LEFT,
        );

        let (pill_bg, pill_bdr, pill_fg, pill_txt) = if snap.is_admin {
            (th.red_soft, th.red_border, th.red, "Administrator")
        } else {
            (th.subtle, th.border, th.text_2, "Standard")
        };
        draw_round_box(mem, WIN_W - 130, WIN_H - 32, WIN_W - 18, WIN_H - 8, 12, pill_bg, Some(pill_bdr));
        draw_text(mem, pill_txt, WIN_W - 130, WIN_H - 32, WIN_W - 18, WIN_H - 8, pill_fg, DT_CENTER);

        HITS.with(|h| *h.borrow_mut() = hits);

        BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn ui_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_TIMER => {
                if wparam == ANIM_TIMER_ID {
                    step_anim(hwnd);
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let hit = hit_test(x, y);
                let changed = HOVER_ACTION.with(|h| {
                    let mut b = h.borrow_mut();
                    if *b != hit {
                        *b = hit;
                        true
                    } else {
                        false
                    }
                });
                if changed {
                    start_anim(hwnd);
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_SETCURSOR => {
                let any = HOVER_ACTION.with(|h| h.borrow().is_some());
                SetCursor(LoadCursorW(null_mut(), if any { IDC_HAND } else { IDC_ARROW }));
                1
            }
            WM_LBUTTONDOWN => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let Some(action) = hit_test(x, y) {
                    match action {
                        Action::SelectTab(t) => {
                            if ACTIVE_TAB.get() != t {
                                ACTIVE_TAB.set(t);
                                sync_macro_inputs(t);
                                ANIM.with(|a| a.borrow_mut().tab_offset = 10.0);
                            }
                            start_anim(hwnd);
                        }
                        Action::SetAppFilter(f) => {
                            APP_FILTER.set(f);
                            APPS_PAGE.set(0);
                            InvalidateRect(hwnd, null(), 0);
                        }
                        Action::AppsPrevPage => {
                            APPS_PAGE.set(APPS_PAGE.get().saturating_sub(1));
                            InvalidateRect(hwnd, null(), 0);
                        }
                        Action::AppsNextPage => {
                            APPS_PAGE.set(APPS_PAGE.get().saturating_add(1));
                            InvalidateRect(hwnd, null(), 0);
                        }
                        Action::MacrosPrevPage => {
                            MACROS_PAGE.set(MACROS_PAGE.get().saturating_sub(1));
                            InvalidateRect(hwnd, null(), 0);
                        }
                        Action::MacrosNextPage => {
                            MACROS_PAGE.set(MACROS_PAGE.get().saturating_add(1));
                            InvalidateRect(hwnd, null(), 0);
                        }
                        Action::SubmitMacroFromInputs => {
                            let k = read_edit_text(MACRO_KEY_EDIT.get());
                            let v = read_edit_text(MACRO_VAL_EDIT.get());
                            if !k.trim().is_empty() && !v.trim().is_empty() {
                                if let Some(cb) = ON_ACTION.get() {
                                    cb(Action::AddMacro(k, v));
                                }
                                let empty = to_wide("");
                                SetWindowTextW(MACRO_KEY_EDIT.get(), empty.as_ptr());
                                SetWindowTextW(MACRO_VAL_EDIT.get(), empty.as_ptr());
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        other => {
                            if let Some(cb) = ON_ACTION.get() {
                                cb(other);
                                start_anim(hwnd);
                            }
                        }
                    }
                }
                0
            }
            WM_CLOSE => {
                release_backbuffer(hwnd);
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
