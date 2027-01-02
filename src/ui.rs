use crate::config::{AppMode, Config, Hotkey, InputMethod, ThemeMode};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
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
    CreateWindowExW, DefWindowProcW, DrawIconEx, GetClientRect, GetSystemMetrics, GetWindowTextW,
    KillTimer, LoadCursorW, LoadIconW, RegisterClassW, SendMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowTextW, ShowWindow, DI_NORMAL, ES_AUTOHSCROLL, HICON,
    IDC_ARROW, IDC_HAND, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_TIMER,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_SYSMENU,
    WS_TABSTOP,
};

pub const UI_CLASS_NAME: &str = "VnKeyRsArgusV8";
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;
const ANIM_TIMER_ID: usize = 1;

const WIN_W: i32 = 1120;
const WIN_H: i32 = 712;
const APP_VERSION: &str = "v0.14.0";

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
            initialized: false,
            running: false,
        }
    }
}

struct FontCache {
    f_logo: *mut core::ffi::c_void,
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
                f_logo: make_font(22, FW_BOLD),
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

unsafe fn start_anim(hwnd: HWND) {
    unsafe {
        let need_start = ANIM.with(|a| {
            let mut st = a.borrow_mut();
            if !st.running {
                st.running = true;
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
            let ease = 0.28f32;

            let dl = tl as f32 - st.tab_l;
            let dr = tr as f32 - st.tab_r;
            if dl.abs() > 0.3 || dr.abs() > 0.3 {
                st.tab_l += dl * ease;
                st.tab_r += dr * ease;
                still_moving = true;
            } else {
                st.tab_l = tl as f32;
                st.tab_r = tr as f32;
            }

            if st.tab_offset.abs() > 0.25 {
                st.tab_offset *= 0.66;
                still_moving = true;
            } else {
                st.tab_offset = 0.0;
            }

            let dh = hover_target - st.hover_alpha;
            if dh.abs() > 0.02 {
                st.hover_alpha += dh * 0.34;
                still_moving = true;
            } else {
                st.hover_alpha = hover_target;
            }

            for i in 0..10 {
                let d = targets[i] - st.switches[i];
                if d.abs() > 0.01 {
                    st.switches[i] += d * 0.30;
                    still_moving = true;
                } else {
                    st.switches[i] = targets[i];
                }
            }

            for i in 0..4 {
                let (sl_t, sr_t) = seg_targets[i];
                let dl = sl_t - st.seg_l[i];
                let dr = sr_t - st.seg_r[i];
                if dl.abs() > 0.3 || dr.abs() > 0.3 {
                    st.seg_l[i] += dl * 0.32;
                    st.seg_r[i] += dr * 0.32;
                    still_moving = true;
                } else {
                    st.seg_l[i] = sl_t;
                    st.seg_r[i] = sr_t;
                }
            }

            if !still_moving {
                st.running = false;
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

/// Vẽ thanh segmented control kiểu Argus (track xám nhạt, nút active trắng nổi viền mỏng)
unsafe fn draw_segment_button(
    dc: HDC,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    label: &str,
    active: bool,
    hovered: bool,
    th: Theme,
) {
    unsafe {
        let fill = if active {
            th.surface
        } else if hovered {
            th.hover
        } else {
            th.track
        };
        let bdr = if active {
            Some(th.border_strong)
        } else {
            None
        };
        draw_round_box(dc, l, t, r, b, 6, fill, bdr);
        draw_text(
            dc,
            label,
            l,
            t,
            r,
            b,
            if active { th.text } else { th.text_2 },
            DT_CENTER,
        );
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
        let (f_logo, f_title, f_kpi, f_tab, f_label, f_small, f_btn, f_icon) = FONTS.with(|fc| {
            let mut slot = fc.borrow_mut();
            let f = slot.get_or_insert_with(|| FontCache::get());
            (f.f_logo, f.f_title, f.f_kpi, f.f_tab, f.f_label, f.f_small, f.f_btn, f.f_icon)
        });

        // ─── 1. HEADER BAR (y=0..60) ───
        draw_round_box(mem, 0, 0, WIN_W, 60, 0, th.surface, None);
        draw_line(mem, 0, 60, WIN_W, 60, th.border, 1);

        let app_icon = APP_ICON.get();
        if !app_icon.is_null() {
            DrawIconEx(mem, 18, 11, app_icon, 38, 38, 0, null_mut(), DI_NORMAL);
        } else {
            aa_round_rect(
                px,
                w,
                h,
                18.0,
                11.0,
                56.0,
                49.0,
                9.0,
                if snap.effective_enabled {
                    th.accent
                } else {
                    th.muted
                },
            );
            SelectObject(mem, f_logo);
            draw_text(
                mem,
                if snap.effective_enabled { "V" } else { "E" },
                18,
                11,
                56,
                49,
                th.white,
                DT_CENTER,
            );
        }
        SelectObject(mem, f_title);
        draw_text(mem, "vnkey-rs", 68, 11, 188, 49, th.text, DT_LEFT);

        draw_round_box(mem, 224, 12, 768, 48, 10, th.bg, Some(th.border));
        let exe_disp = snap.last_exe.as_deref().unwrap_or("Đang chờ ứng dụng...");
        let mode_badge = match snap.current_mode {
            AppMode::Vi => "VI",
            AppMode::En => "EN",
            AppMode::Game => "GAME",
        };
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!("App đang mở:  {exe_disp}   ·   Chế độ tự động:  {mode_badge}"),
            242,
            12,
            752,
            48,
            th.text_2,
            DT_LEFT,
        );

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
        draw_round_box(mem, 784, 12, 898, 48, 8, toggle_fill, Some(toggle_border));
        aa_dot(
            px,
            w,
            h,
            804.0,
            30.0,
            4.5,
            if snap.cfg.enabled { th.green } else { th.muted },
        );
        SelectObject(mem, f_btn);
        draw_text(
            mem,
            if snap.cfg.enabled { "Bật VI" } else { "Đã tắt" },
            814,
            12,
            892,
            48,
            if snap.cfg.enabled {
                th.green_text
            } else {
                th.text_2
            },
            DT_CENTER,
        );
        push_hit(&mut hits, 784, 12, 898, 48, Action::ToggleEnabled);

        draw_round_box(
            mem,
            908,
            12,
            998,
            48,
            8,
            if hover == Some(Action::OpenConfig) {
                th.hover
            } else {
                th.surface
            },
            Some(th.border),
        );
        draw_text(mem, "Config", 908, 12, 998, 48, th.text_2, DT_CENTER);
        push_hit(&mut hits, 908, 12, 998, 48, Action::OpenConfig);

        draw_round_box(
            mem,
            1008,
            12,
            WIN_W - 18,
            48,
            8,
            if hover == Some(Action::HideToTray) {
                th.hover
            } else {
                th.surface
            },
            Some(th.border),
        );
        draw_text(
            mem,
            "Ẩn khay",
            1008,
            12,
            WIN_W - 18,
            48,
            th.text_2,
            DT_CENTER,
        );
        push_hit(&mut hits, 1008, 12, WIN_W - 18, 48, Action::HideToTray);

        // ─── 2. HORIZONTAL TAB BAR WITH ICONS (y=61..106) ───
        draw_round_box(mem, 0, 61, WIN_W, 106, 0, th.surface, None);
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
            if active || hov {
                aa_round_rect(
                    px,
                    w,
                    h,
                    l as f32,
                    66.0,
                    r as f32,
                    98.0,
                    7.0,
                    if active { th.accent_soft } else { th.hover },
                );
            }
            let col = if active {
                th.accent
            } else if hov {
                th.text
            } else {
                th.muted
            };
            SelectObject(mem, f_icon);
            draw_text(mem, icon, l + 10, 66, l + 34, 98, col, DT_CENTER);
            SelectObject(mem, f_tab);
            draw_text(mem, label, l + 34, 66, r - 6, 98, if active { th.text } else { col }, DT_LEFT);
            push_hit(&mut hits, l, 64, r, 104, Action::SelectTab(t));
        }
        let ind_mid = (tab_l + tab_r) as f32 * 0.5;
        aa_round_rect(px, w, h, ind_mid - 20.0, 102.0, ind_mid + 20.0, 105.0, 1.5, th.accent);

        // ─── 3. KPI METRIC STRIP (y=114..228) ───
        draw_round_box(mem, 16, 114, WIN_W - 16, 228, 10, th.surface, Some(th.border));
        let method_name = match snap.cfg.input_method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "S.Telex",
            InputMethod::Vni => "VNI",
            InputMethod::Viqr => "VIQR",
        };
        let kpis = [
            (
                th.cyan,
                "Trạng thái",
                if snap.effective_enabled { "V" } else { "E" }.to_string(),
                if snap.effective_enabled {
                    "Tiếng Việt"
                } else {
                    "Tiếng Anh"
                }
                .to_string(),
                if snap.effective_enabled {
                    "Đang hoạt động"
                } else {
                    "Đang tạm dừng"
                }
                .to_string(),
            ),
            (
                th.indigo,
                "Kiểu gõ",
                method_name.to_string(),
                if snap.cfg.modern_tone {
                    "oà, uý"
                } else {
                    "òa, úy"
                }
                .to_string(),
                if snap.cfg.standalone_w {
                    "W đơn → ư"
                } else {
                    "Giữ nguyên W"
                }
                .to_string(),
            ),
            (
                th.amber,
                "Game đang chạy",
                format!("{}", snap.active_games_running),
                "đang mở".to_string(),
                format!("{} game đã cấu hình", snap.cfg.game_apps.len()),
            ),
            (
                th.green,
                "Gõ tắt (Macro)",
                format!("{}", snap.cfg.macros.len()),
                "mục".to_string(),
                format!("Đã mở rộng {} lần", snap.macros_used),
            ),
            (
                th.rose,
                "Phiên gõ này",
                format!("{}", snap.keys_typed),
                "phím".to_string(),
                format!("Đã xử lý {} dấu", snap.transforms),
            ),
        ];

        let col_w = (WIN_W - 32) / 5;
        let kpi_actions = [
            Action::ToggleEnabled,
            Action::SelectTab(Tab::Settings),
            Action::SelectTab(Tab::Apps),
            Action::SelectTab(Tab::Macros),
            Action::SelectTab(Tab::Overview),
        ];
        for (i, (dot_col, label, val, unit, sub)) in kpis.iter().enumerate() {
            let x0 = 16 + i as i32 * col_w;
            let x1 = x0 + col_w;
            let act = kpi_actions[i].clone();
            if hover.as_ref() == Some(&act) {
                aa_round_rect(px, w, h, (x0 + 4) as f32, 118.0, (x1 - 4) as f32, 224.0, 8.0, th.subtle);
            }
            if i > 0 {
                draw_line(mem, x0, 124, x0, 218, th.border, 1);
            }
            aa_dot(px, w, h, (x0 + 20) as f32, 133.0, 4.5, *dot_col);
            SelectObject(mem, f_small);
            draw_text(mem, label, x0 + 32, 122, x1 - 12, 144, th.muted, DT_LEFT);

            SelectObject(mem, f_kpi);
            let vw = measure_width(mem, val);
            draw_text(mem, val, x0 + 16, 144, x0 + 16 + vw + 10, 180, th.text, DT_LEFT);

            SelectObject(mem, f_small);
            draw_text(mem, unit, x0 + 24 + vw, 154, x1 - 12, 180, th.muted, DT_LEFT);
            draw_text(mem, sub, x0 + 16, 180, x1 - 12, 200, th.text_2, DT_LEFT);
            if i == 4 {
                draw_sparkline(mem, x0 + 16, 223, (x1 - x0) - 32, 16, &snap.activity, *dot_col);
            } else {
                draw_line(mem, x0 + 16, 223, x1 - 16, 223, *dot_col, 2);
            }
            push_hit(&mut hits, x0, 114, x1, 228, act);
        }

        // ─── 4. MAIN AREA (y=236..654) ───
        let main_r = 804;
        let side_l = 818;
        let y_off = tab_off;

        match tab {
            Tab::Overview => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                SelectObject(mem, f_title);
                draw_text(mem, "Điều khiển nhanh", 34, 248, 360, 280, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Tất cả công tắc khử răng cưa mượt mà — lưu tức thì vào config.toml",
                    34,
                    278,
                    660,
                    298,
                    th.muted,
                    DT_LEFT,
                );

                let tiles = [
                    (0usize, "Đặt dấu kiểu mới", "oà, uý thay vì òa, úy", Action::ToggleModernTone, th.cyan),
                    (1, "Bỏ dấu tự do", "Thêm dấu bất kỳ vị trí nào", Action::ToggleFreeTone, th.indigo),
                    (2, "Kiểm tra chính tả", "Tránh biến đổi từ tiếng Anh", Action::ToggleSpellCheck, th.green),
                    (3, "Gõ W đơn thành ư", "Tắt để không lỗi phím W game", Action::ToggleStandaloneW, th.amber),
                    (4, "Tự chuyển theo app", "IDE / Terminal tự sang EN", Action::ToggleAutoSwitch, th.accent),
                    (5, "Chế độ Game (Đa game)", "FCO, FIFA, Val, CS2, LoL, GTA5...", Action::ToggleGameMode, th.amber),
                    (6, "Fix thanh địa chỉ", "Giảm lỗi autocomplete", Action::ToggleFixBrowser, th.rose),
                    (7, "Gõ tắt (Macro)", "Mở rộng khi nhấn Space", Action::ToggleMacro, th.green),
                ];

                let card_w = 368;
                let card_h = 76;
                for (idx, (sw_i, title, sub, action, dot)) in tiles.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col * (card_w + 16);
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
                    draw_round_box(mem, l, ta, r, ba, 8, fill, Some(bdr));
                    aa_dot(px, w, h, (l + 18) as f32, (ta + 26) as f32, 4.5, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 34, ta + 10, r - 68, ta + 40, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 34, ta + 40, r - 68, ta + 64, th.muted, DT_LEFT);
                    aa_switch(px, w, h, (r - 60) as f32, (ta + 25) as f32, sw_pos[*sw_i], th);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }
            }
            Tab::Apps => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                SelectObject(mem, f_title);
                draw_text(mem, "Quản lý Ứng dụng & Game", 34, 248, 440, 278, th.text, DT_LEFT);

                let rf_fill = if hover == Some(Action::ResetAppsToDefault) {
                    th.hover
                } else {
                    th.subtle
                };
                draw_round_box(mem, 588, 248, main_r - 18, 280, 7, rf_fill, Some(th.border));
                SelectObject(mem, f_btn);
                draw_text(mem, "Khôi phục mặc định", 588, 248, main_r - 18, 280, th.text_2, DT_CENTER);
                push_hit(&mut hits, 588, 248, main_r - 18, 280, Action::ResetAppsToDefault);

                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "VI = Gõ tiếng Việt  ·  EN = Tự tắt (cho IDE/VS Code)  ·  GAME = Giữ phím W + gửi phím chậm",
                    34,
                    280,
                    main_r - 18,
                    300,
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
                draw_round_box(mem, 30, 306, 470, 342, 8, th.track, None);
                SelectObject(mem, f_btn);
                for (f, lbl, fl, fr) in filters {
                    let act = filter == f;
                    draw_segment_button(mem, fl, 309, fr, 339, lbl, act, hover == Some(Action::SetAppFilter(f)), th);
                    push_hit(&mut hits, fl, 309, fr, 339, Action::SetAppFilter(f));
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
                    500,
                    309,
                    686,
                    339,
                    th.muted,
                    DT_RIGHT,
                );
                draw_round_box(mem, 696, 309, 738, 339, 6, th.subtle, Some(th.border));
                draw_text(mem, "‹", 696, 309, 738, 339, th.text, DT_CENTER);
                push_hit(&mut hits, 696, 309, 738, 339, Action::AppsPrevPage);
                draw_round_box(mem, 744, 309, main_r - 18, 339, 6, th.subtle, Some(th.border));
                draw_text(mem, "›", 744, 309, main_r - 18, 339, th.text, DT_CENTER);
                push_hit(&mut hits, 744, 309, main_r - 18, 339, Action::AppsNextPage);

                draw_round_box(mem, 30, 352, main_r - 18, 382, 6, th.bg, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TÊN ỨNG DỤNG (.EXE)", 46, 352, 460, 382, th.muted, DT_LEFT);
                draw_text(mem, "CHỌN CHẾ ĐỘ", 510, 352, main_r - 34, 382, th.muted, DT_RIGHT);

                let start = page * per_page;
                for (idx, (exe, mode)) in combined.iter().skip(start).take(per_page).enumerate() {
                    let y = 388 + idx as i32 * 42 + y_off;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 30, y, main_r - 18, y + 38, 6, th.subtle, None);
                    }
                    let dot_c = match mode {
                        AppMode::Game => th.amber,
                        AppMode::En => th.muted,
                        AppMode::Vi => th.green,
                    };
                    aa_dot(px, w, h, 46.0, (y + 19) as f32, 4.5, dot_c);
                    SelectObject(mem, f_label);
                    draw_text(mem, exe, 62, y, 480, y + 38, th.text, DT_LEFT);

                    let btns = [
                        (AppMode::Vi, "VI", 548, 606, th.green_soft, th.green_text),
                        (AppMode::En, "EN", 614, 672, th.hover, th.text),
                        (AppMode::Game, "GAME", 680, 760, th.amber_soft, th.amber_text),
                    ];
                    SelectObject(mem, f_btn);
                    for (target, lbl, bl, br, act_bg, act_fg) in btns {
                        let is_act = *mode == target;
                        draw_round_box(
                            mem,
                            bl,
                            y + 6,
                            br,
                            y + 32,
                            6,
                            if is_act { act_bg } else { th.surface },
                            Some(if is_act { act_fg } else { th.border }),
                        );
                        draw_text(
                            mem,
                            lbl,
                            bl,
                            y + 6,
                            br,
                            y + 32,
                            if is_act { act_fg } else { th.muted },
                            DT_CENTER,
                        );
                        push_hit(
                            &mut hits,
                            bl,
                            y + 6,
                            br,
                            y + 32,
                            Action::SetAppMode(exe.clone(), target),
                        );
                    }
                }
            }
            Tab::Macros => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                SelectObject(mem, f_title);
                draw_text(mem, "Bảng gõ tắt (Macro)", 34, 248, 380, 278, th.text, DT_LEFT);

                let mm_fill = if hover == Some(Action::MergeDefaultMacros) {
                    th.accent_soft
                } else {
                    th.subtle
                };
                draw_round_box(mem, 588, 248, main_r - 18, 280, 7, mm_fill, Some(th.border_strong));
                SelectObject(mem, f_btn);
                draw_text(mem, "Nạp 16 macro mẫu", 588, 248, main_r - 18, 280, th.text, DT_CENTER);
                push_hit(&mut hits, 588, 248, main_r - 18, 280, Action::MergeDefaultMacros);

                // Nhãn hướng dẫn ô nhập trực tiếp
                SelectObject(mem, f_small);
                draw_text(mem, "Từ khóa (vd: tks)", 34, 286, 194, 306, th.muted, DT_LEFT);
                draw_text(mem, "Nội dung mở rộng (vd: cảm ơn bạn)", 206, 286, 650, 306, th.muted, DT_LEFT);

                // Nút + Thêm (ngay cạnh 2 ô EDIT thật)
                let add_hov = hover == Some(Action::SubmitMacroFromInputs);
                draw_round_box(
                    mem,
                    662,
                    306,
                    main_r - 18,
                    342,
                    7,
                    if add_hov { th.hover } else { th.surface },
                    Some(th.border_strong),
                );
                SelectObject(mem, f_btn);
                draw_text(mem, "+ Thêm", 662, 306, main_r - 18, 342, th.text, DT_CENTER);
                push_hit(&mut hits, 662, 306, main_r - 18, 342, Action::SubmitMacroFromInputs);

                let items: Vec<(&String, &String)> = snap.cfg.macros.iter().collect();
                let per_page = 6usize;
                let total_pages = (items.len().max(1) + per_page - 1) / per_page;
                let mut page = MACROS_PAGE.get();
                if page >= total_pages {
                    page = total_pages - 1;
                    MACROS_PAGE.set(page);
                }

                draw_round_box(mem, 30, 354, main_r - 18, 384, 6, th.bg, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TỪ KHÓA", 46, 354, 190, 384, th.muted, DT_LEFT);
                draw_text(mem, "NỘI DUNG MỞ RỘNG", 214, 354, 560, 384, th.muted, DT_LEFT);
                draw_text(
                    mem,
                    &format!("Trang {}/{}", page + 1, total_pages),
                    560,
                    354,
                    686,
                    384,
                    th.muted,
                    DT_RIGHT,
                );
                draw_round_box(mem, 696, 356, 738, 382, 5, th.surface, Some(th.border));
                draw_text(mem, "‹", 696, 356, 738, 382, th.text, DT_CENTER);
                push_hit(&mut hits, 696, 356, 738, 382, Action::MacrosPrevPage);
                draw_round_box(mem, 744, 356, main_r - 18, 382, 5, th.surface, Some(th.border));
                draw_text(mem, "›", 744, 356, main_r - 18, 382, th.text, DT_CENTER);
                push_hit(&mut hits, 744, 356, main_r - 18, 382, Action::MacrosNextPage);

                let start = page * per_page;
                for (idx, (k, v)) in items.iter().skip(start).take(per_page).enumerate() {
                    let y = 392 + idx as i32 * 40 + y_off;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 30, y, main_r - 18, y + 36, 6, th.subtle, None);
                    }
                    SelectObject(mem, f_label);
                    draw_text(mem, k, 46, y, 180, y + 36, th.accent, DT_LEFT);
                    draw_text(mem, "→", 180, y, 210, y + 36, th.muted, DT_CENTER);
                    draw_text(mem, v, 214, y, main_r - 86, y + 36, th.text, DT_LEFT);

                    let del_act = Action::RemoveMacro((*k).clone());
                    let del_hov = hover.as_ref() == Some(&del_act);
                    draw_round_box(
                        mem,
                        main_r - 78,
                        y + 5,
                        main_r - 26,
                        y + 31,
                        6,
                        if del_hov { th.red_soft } else { th.surface },
                        Some(if del_hov { th.red_border } else { th.border }),
                    );
                    SelectObject(mem, f_small);
                    draw_text(
                        mem,
                        "Xóa",
                        main_r - 78,
                        y + 5,
                        main_r - 26,
                        y + 31,
                        if del_hov { th.red } else { th.muted },
                        DT_CENTER,
                    );
                    push_hit(&mut hits, main_r - 78, y + 5, main_r - 26, y + 31, del_act);
                }
            }
            Tab::Convert => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                SelectObject(mem, f_title);
                draw_text(mem, "Chuyển mã & Chuẩn hóa Clipboard", 34, 248, 520, 278, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Copy văn bản (Ctrl+C), sau đó nhấn 1 nút bên dưới để chuyển đổi trực tiếp trong Clipboard.",
                    34,
                    278,
                    main_r - 18,
                    298,
                    th.muted,
                    DT_LEFT,
                );

                let actions = [
                    ("Bỏ dấu tiếng Việt", "Tiếng Việt Đẹp → Tieng Viet Dep", Action::ConvertStripAccents, th.cyan),
                    ("Chuẩn hóa khoảng trắng", "Xóa dấu cách thừa liên tiếp", Action::ConvertNormalizeSpaces, th.green),
                    ("CHUYỂN IN HOA", "tiếng việt → TIẾNG VIỆT", Action::ConvertUpper, th.indigo),
                    ("chuyển in thường", "TIẾNG VIỆT → tiếng việt", Action::ConvertLower, th.amber),
                    ("Viết Hoa Đầu Từ", "việt nam → Việt Nam", Action::ConvertTitle, th.rose),
                    ("Unicode → VNI Windows", "Xuất sang bảng mã VNI cũ", Action::ConvertUnicodeToVni, th.accent),
                    ("VNI Windows → Unicode", "Chuyển văn bản VNI về Unicode", Action::ConvertVniToUnicode, th.cyan),
                    ("Unicode → TCVN3 (ABC)", "Xuất sang bảng mã .VnTime cũ", Action::ConvertUnicodeToTcvn3, th.indigo),
                ];

                let cw = 368;
                let ch = 70;
                for (idx, (title, sub, action, dot)) in actions.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col * (cw + 16);
                    let t = 308 + row * (ch + 10) + y_off;
                    let r = l + cw;
                    let b = t + ch;
                    let fill = if hover.as_ref() == Some(action) {
                        th.hover
                    } else {
                        th.subtle
                    };
                    let bdr = if hover.as_ref() == Some(action) {
                        th.border_strong
                    } else {
                        th.border
                    };
                    draw_round_box(mem, l, t, r, b, 8, fill, Some(bdr));
                    aa_dot(px, w, h, (l + 18) as f32, (t + 25) as f32, 4.5, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 34, t + 9, r - 14, t + 37, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 34, t + 37, r - 14, t + 61, th.muted, DT_LEFT);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }

                if let Some(ref st_msg) = snap.clipboard_status {
                    draw_round_box(mem, 34, 622, main_r - 20, 646, 7, th.green_soft, Some(th.green));
                    SelectObject(mem, f_small);
                    draw_text(mem, st_msg, 48, 622, main_r - 30, 646, th.green_text, DT_LEFT);
                }
            }
            Tab::Settings => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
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

                // Row 1: Giao diện (Theo Windows / Sáng / Tối)
                let r1 = 300 + y_off;
                aa_round_rect(px, w, h, 34.0, r1 as f32, (main_r - 24) as f32, (r1 + 52) as f32, 8.0, th.subtle);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E790}", 44, r1, 74, r1 + 52, th.accent, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Giao diện", 78, r1, 250, r1 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r1 + 8) as f32, (main_r - 38) as f32, (r1 + 44) as f32, 8.0, th.track);
                // Sliding SDF AA active pill
                aa_round_rect(px, w, h, seg_l[0] - 0.5, (r1 + 10) as f32, seg_r[0] + 0.5, (r1 + 42) as f32, 7.0, th.border_strong);
                aa_round_rect(px, w, h, seg_l[0], (r1 + 11) as f32, seg_r[0], (r1 + 41) as f32, 6.0, th.surface);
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
                aa_round_rect(px, w, h, 34.0, r2 as f32, (main_r - 24) as f32, (r2 + 52) as f32, 8.0, th.subtle);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E765}", 44, r2, 74, r2 + 52, th.indigo, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Kiểu gõ", 78, r2, 250, r2 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 286.0, (r2 + 8) as f32, (main_r - 38) as f32, (r2 + 44) as f32, 8.0, th.track);
                aa_round_rect(px, w, h, seg_l[1] - 0.5, (r2 + 10) as f32, seg_r[1] + 0.5, (r2 + 42) as f32, 7.0, th.border_strong);
                aa_round_rect(px, w, h, seg_l[1], (r2 + 11) as f32, seg_r[1], (r2 + 41) as f32, 6.0, th.surface);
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
                aa_round_rect(px, w, h, 34.0, r3 as f32, (main_r - 24) as f32, (r3 + 52) as f32, 8.0, th.subtle);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E8AB}", 44, r3, 74, r3 + 52, th.cyan, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Phím tắt VI / EN", 78, r3, 260, r3 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r3 + 8) as f32, (main_r - 38) as f32, (r3 + 44) as f32, 8.0, th.track);
                aa_round_rect(px, w, h, seg_l[2] - 0.5, (r3 + 10) as f32, seg_r[2] + 0.5, (r3 + 42) as f32, 7.0, th.border_strong);
                aa_round_rect(px, w, h, seg_l[2], (r3 + 11) as f32, seg_r[2], (r3 + 41) as f32, 6.0, th.surface);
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
                aa_round_rect(px, w, h, 34.0, r4 as f32, (main_r - 24) as f32, (r4 + 52) as f32, 8.0, th.subtle);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E945}", 44, r4, 74, r4 + 52, th.amber, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Độ trễ Game Mode", 78, r4, 280, r4 + 52, th.text, DT_LEFT);
                aa_round_rect(px, w, h, 370.0, (r4 + 8) as f32, (main_r - 38) as f32, (r4 + 44) as f32, 8.0, th.track);
                aa_round_rect(px, w, h, seg_l[3] - 0.5, (r4 + 10) as f32, seg_r[3] + 0.5, (r4 + 42) as f32, 7.0, th.border_strong);
                aa_round_rect(px, w, h, seg_l[3], (r4 + 11) as f32, seg_r[3], (r4 + 41) as f32, 6.0, th.surface);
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

                // Row 5: Khởi động cùng Windows (trái) + Quyền Administrator (phải)
                let r5 = 534 + y_off;
                let st_hov = hover == Some(Action::ToggleStartup);
                aa_round_rect(px, w, h, 34.0, r5 as f32, 396.0, (r5 + 56) as f32, 8.0, if st_hov { th.hover } else { th.subtle });
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E7E8}", 44, r5, 74, r5 + 56, th.green, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Chạy khi mở máy", 78, r5 + 6, 326, r5 + 32, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, if snap.startup_enabled { "Đang bật tự khởi động" } else { "Tắt tự khởi động" }, 78, r5 + 30, 326, r5 + 50, th.muted, DT_LEFT);
                aa_switch(px, w, h, 336.0, (r5 + 15) as f32, sw_pos[8], th);
                push_hit(&mut hits, 34, 534, 396, 590, Action::ToggleStartup);

                let adm_hov = hover == Some(Action::ToggleRunAsAdmin);
                aa_round_rect(px, w, h, 410.0, r5 as f32, (main_r - 24) as f32, (r5 + 56) as f32, 8.0, if adm_hov { th.hover } else { th.subtle });
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E72E}", 420, r5, 450, r5 + 56, if snap.is_admin { th.green } else { th.accent }, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Luôn mở bằng Admin", 454, r5 + 6, 704, r5 + 32, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                let adm_sub = match (snap.cfg.run_as_admin, snap.is_admin) {
                    (true, true) => "Bật · Hiện đang chạy quyền Admin",
                    (true, false) => "Bật · Sẽ yêu cầu Admin khi mở lại",
                    (false, true) => "Tắt · Phiên này đang là Admin",
                    (false, false) => "Tắt · Bật để dùng cho game/app Admin",
                };
                draw_text(mem, adm_sub, 454, r5 + 30, 712, r5 + 50, th.muted, DT_LEFT);
                aa_switch(px, w, h, (main_r - 82) as f32, (r5 + 15) as f32, sw_pos[9], th);
                push_hit(&mut hits, 410, 534, main_r - 24, 590, Action::ToggleRunAsAdmin);

                // Footer buttons
                let r6 = 602 + y_off;
                draw_round_box(
                    mem,
                    34,
                    r6,
                    224,
                    r6 + 38,
                    8,
                    if hover == Some(Action::OpenConfig) { th.hover } else { th.subtle },
                    Some(th.border),
                );
                SelectObject(mem, f_btn);
                draw_text(mem, "Mở config.toml", 34, r6, 224, r6 + 38, th.text, DT_CENTER);
                push_hit(&mut hits, 34, 602, 224, 640, Action::OpenConfig);

                draw_round_box(
                    mem,
                    238,
                    r6,
                    428,
                    r6 + 38,
                    8,
                    if hover == Some(Action::ReloadConfig) { th.hover } else { th.subtle },
                    Some(th.border),
                );
                draw_text(mem, "Tải lại cấu hình", 238, r6, 428, r6 + 38, th.text, DT_CENTER);
                push_hit(&mut hits, 238, 602, 428, 640, Action::ReloadConfig);
            }
            Tab::Guide => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                SelectObject(mem, f_title);
                draw_text(mem, "Hướng dẫn sử dụng nhanh", 34, 248, 460, 278, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    &format!("Tóm tắt cách dùng các tính năng chính của vnkey-rs {APP_VERSION}"),
                    34,
                    278,
                    main_r - 20,
                    298,
                    th.muted,
                    DT_LEFT,
                );

                let guides = [
                    (
                        th.accent,
                        "1. Tự tắt tiếng Việt khi mở VS Code / IDE",
                        "Tab \"Ứng dụng & Game\" mặc định hiển thị các app đang chạy. Bấm EN ngay trên code.exe để tự tắt tiếng Việt khi vào VS Code.",
                    ),
                    (
                        th.amber,
                        "2. Chat có dấu trong Game (FC Online, FIFA, Val, CS2...)",
                        "Đánh dấu GAME cho game đang chạy: giữ phím W đơn để di chuyển (uw→ư, aw→ă, ow→ơ) và gửi phím chậm (4–8ms) tránh mất chữ.",
                    ),
                    (
                        th.cyan,
                        "3. Gõ hết từ rồi mới gõ dấu (Telex / Simple Telex)",
                        "Đã fix: nuawx / nuaxw → nữa; uuw / luuw → ưu / lưu; cuuws → cứu; huuwx → hữu. Khuyên dùng Simple Telex khi chơi game.",
                    ),
                    (
                        th.green,
                        "4. Tự thêm/xóa Gõ tắt (Macro) ngay trên app",
                        "Vào tab \"Gõ tắt\": gõ từ khóa + nội dung mở rộng rồi nhấn \"+ Thêm\". Gõ từ khóa + Space để tự mở rộng. Nhấn \"Xóa\" để gỡ.",
                    ),
                    (
                        th.rose,
                        "5. Phím tắt, Giao diện & Quyền Administrator",
                        "Nhấn Alt+Z (đổi ở tab Cài đặt) hoặc click trái icon khay. Có thể chọn Giao diện Theo Windows / Sáng / Tối trực tiếp trong app.",
                    ),
                ];

                for (i, (dot, heading, body)) in guides.iter().enumerate() {
                    let y = 308 + i as i32 * 65 + y_off;
                    draw_round_box(mem, 30, y, main_r - 18, y + 58, 8, th.subtle, Some(th.border));
                    aa_dot(px, w, h, 48.0, (y + 18) as f32, 4.5, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, heading, 64, y + 4, main_r - 30, y + 30, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, body, 64, y + 30, main_r - 30, y + 54, th.text_2, DT_LEFT);
                }
            }
            Tab::About => {
                draw_round_box(mem, 16, 236, main_r, 654, 10, th.surface, Some(th.border));
                if !app_icon.is_null() {
                    DrawIconEx(mem, 38, 260 + y_off, app_icon, 56, 56, 0, null_mut(), DI_NORMAL);
                }
                SelectObject(mem, f_title);
                draw_text(mem, "vnkey-rs", 110, 256 + y_off, 380, 290 + y_off, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    &format!("Phiên bản {APP_VERSION}  ·  Bộ gõ tiếng Việt gọn nhẹ viết bằng Rust cho Windows"),
                    110,
                    288 + y_off,
                    main_r - 30,
                    314 + y_off,
                    th.muted,
                    DT_LEFT,
                );

                // Card GitHub
                let gy = 338 + y_off;
                aa_round_rect(px, w, h, 34.0, gy as f32, (main_r - 24) as f32, (gy + 128) as f32, 10.0, th.subtle);
                SelectObject(mem, f_icon);
                draw_text(mem, "\u{E774}", 52, gy + 16, 84, gy + 48, th.accent, DT_CENTER);
                SelectObject(mem, f_label);
                draw_text(mem, "Mã nguồn mở trên GitHub", 90, gy + 14, 480, gy + 46, th.text, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, "Tác giả: tainguyen4567   ·   https://github.com/tainguyen4567/vnkey-rs", 90, gy + 44, main_r - 40, gy + 68, th.text_2, DT_LEFT);

                let repo_url = "https://github.com/tainguyen4567/vnkey-rs".to_string();
                let rel_url = "https://github.com/tainguyen4567/vnkey-rs/releases".to_string();
                let b1_hov = hover == Some(Action::OpenUrl(repo_url.clone()));
                let b2_hov = hover == Some(Action::OpenUrl(rel_url.clone()));

                aa_round_rect(px, w, h, 90.0, (gy + 78) as f32, 280.0, (gy + 114) as f32, 7.0, if b1_hov { th.accent_soft } else { th.surface });
                SelectObject(mem, f_btn);
                draw_text(mem, "Mở GitHub Repo", 90, gy + 78, 280, gy + 114, th.accent, DT_CENTER);
                push_hit(&mut hits, 90, gy + 78, 280, gy + 114, Action::OpenUrl(repo_url));

                aa_round_rect(px, w, h, 294.0, (gy + 78) as f32, 490.0, (gy + 114) as f32, 7.0, if b2_hov { th.hover } else { th.surface });
                draw_text(mem, "Xem Releases", 294, gy + 78, 490, gy + 114, th.text, DT_CENTER);
                push_hit(&mut hits, 294, gy + 78, 490, gy + 114, Action::OpenUrl(rel_url));

                // 3 info tiles
                let iy = 486 + y_off;
                let info_cards = [
                    ("\u{E950}", "Công nghệ", "Rust 2024 · windows-sys", th.cyan),
                    ("\u{E74C}", "Hiệu năng", "File < 1 MB · 0% CPU chờ", th.green),
                    ("\u{E8D7}", "Tính năng nổi bật", "Telex · VNI · VIQR · Game Mode", th.amber),
                ];
                let iw = 238;
                for (i, (ico, title, desc, col)) in info_cards.iter().enumerate() {
                    let xl = 34 + i as i32 * (iw + 12);
                    aa_round_rect(px, w, h, xl as f32, iy as f32, (xl + iw) as f32, (iy + 100) as f32, 10.0, th.subtle);
                    SelectObject(mem, f_icon);
                    draw_text(mem, ico, xl + 16, iy + 16, xl + 44, iy + 44, *col, DT_CENTER);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, xl + 16, iy + 46, xl + iw - 14, iy + 70, th.text, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, desc, xl + 16, iy + 70, xl + iw - 14, iy + 92, th.muted, DT_LEFT);
                }
            }
        }

        // ─── 5. RIGHT INSPECTOR SIDEBAR ───
        draw_round_box(mem, side_l, 236, WIN_W - 16, 654, 10, th.surface, Some(th.border));
        aa_dot(px, w, h, (side_l + 22) as f32, 262.0, 5.0, th.accent);
        SelectObject(mem, f_title);
        draw_text(mem, "Thông tin nhanh", side_l + 36, 246, WIN_W - 28, 278, th.text, DT_LEFT);
        draw_line(mem, side_l + 16, 286, WIN_W - 32, 286, th.border, 1);

        draw_round_box(mem, side_l + 16, 298, WIN_W - 32, 404, 8, th.subtle, Some(th.border));
        SelectObject(mem, f_small);
        draw_text(mem, "Chống lỗi ưu / nữa / W game", side_l + 28, 308, WIN_W - 40, 330, th.amber_text, DT_LEFT);
        draw_text(mem, "• uu + w → ưu (không ra uư)", side_l + 28, 330, WIN_W - 40, 350, th.text_2, DT_LEFT);
        draw_text(mem, "• nua + w + x → nữa", side_l + 28, 350, WIN_W - 40, 370, th.text_2, DT_LEFT);
        draw_text(mem, "• W đơn giữ nguyên w game", side_l + 28, 370, WIN_W - 40, 390, th.text_2, DT_LEFT);

        let theme_label = match snap.cfg.theme {
            ThemeMode::System => if snap.is_light_theme { "Hệ thống: Sáng" } else { "Hệ thống: Tối" },
            ThemeMode::Light => "Thủ công: Sáng",
            ThemeMode::Dark => "Thủ công: Tối",
        };
        let engine_label = format!("vnkey-rs {APP_VERSION} (Rust)");
        let specs = [
            ("\u{E950}", "Engine", engine_label.as_str(), th.cyan),
            ("\u{E790}", "Giao diện", theme_label, th.accent),
            ("\u{E8D2}", "Phông chữ", "Segoe UI Variable", th.indigo),
            ("\u{E71D}", "App active", exe_disp, th.amber),
        ];
        for (i, (icon, k, v, dot)) in specs.iter().enumerate() {
            let y = 420 + i as i32 * 46;
            aa_round_rect(px, w, h, (side_l + 16) as f32, y as f32, (side_l + 44) as f32, (y + 28) as f32, 7.0, th.bg);
            SelectObject(mem, f_icon);
            draw_text(mem, icon, side_l + 16, y, side_l + 44, y + 28, *dot, DT_CENTER);
            SelectObject(mem, f_small);
            draw_text(mem, k, side_l + 52, y - 4, WIN_W - 28, y + 14, th.muted, DT_LEFT);
            SelectObject(mem, f_btn);
            draw_text(mem, v, side_l + 52, y + 12, WIN_W - 28, y + 32, th.text, DT_LEFT);
        }

        if let Some(ref cur_exe) = snap.last_exe {
            if cur_exe != "vnkey-rs.exe" {
                SelectObject(mem, f_small);
                draw_text(mem, "Đặt nhanh cho app:", side_l + 18, 594, WIN_W - 28, 612, th.muted, DT_LEFT);
                draw_round_box(mem, side_l + 16, 614, side_l + 132, 642, 6, th.hover, Some(th.border));
                draw_text(mem, "Ép EN", side_l + 16, 614, side_l + 132, 642, th.text_2, DT_CENTER);
                push_hit(&mut hits, side_l + 16, 614, side_l + 132, 642, Action::SetAppMode(cur_exe.clone(), AppMode::En));

                draw_round_box(mem, side_l + 140, 614, WIN_W - 32, 642, 6, th.amber_soft, Some(th.amber));
                draw_text(mem, "Game", side_l + 140, 614, WIN_W - 32, 642, th.amber_text, DT_CENTER);
                push_hit(&mut hits, side_l + 140, 614, WIN_W - 32, 642, Action::SetAppMode(cur_exe.clone(), AppMode::Game));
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
                ShowWindow(hwnd, SW_HIDE);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
