use crate::config::{AppMode, Config, Hotkey, InputMethod};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode,
    SetTextColor, UpdateWindow, CLEARTYPE_QUALITY, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HDC, PAINTSTRUCT,
    PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DrawIconEx, GetClientRect, GetSystemMetrics, KillTimer,
    LoadCursorW, LoadIconW, RegisterClassW, SetCursor, SetForegroundWindow, SetTimer, ShowWindow,
    DI_NORMAL, HICON, IDC_ARROW, IDC_HAND, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_RESTORE, SW_SHOW,
    WM_CLOSE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_TIMER,
    WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
};

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;
const ANIM_TIMER_ID: usize = 1;

const WIN_W: i32 = 1040;
const WIN_H: i32 = 656;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// Bảng màu sáng phong cách Argus
const C_BG: COLORREF = rgb(245, 247, 250);
const C_WHITE: COLORREF = rgb(255, 255, 255);
const C_SUBTLE: COLORREF = rgb(249, 250, 252);
const C_HOVER: COLORREF = rgb(239, 243, 249);
const C_BORDER: COLORREF = rgb(226, 230, 236);
const C_BORDER_STRONG: COLORREF = rgb(203, 210, 220);
const C_TEXT: COLORREF = rgb(17, 24, 39);
const C_TEXT_2: COLORREF = rgb(63, 73, 88);
const C_MUTED: COLORREF = rgb(100, 110, 126);
const C_ACCENT: COLORREF = rgb(37, 99, 235);
const C_ACCENT_SOFT: COLORREF = rgb(235, 243, 255);
const C_CYAN: COLORREF = rgb(14, 165, 233);
const C_INDIGO: COLORREF = rgb(99, 102, 241);
const C_AMBER: COLORREF = rgb(245, 158, 11);
const C_AMBER_SOFT: COLORREF = rgb(254, 243, 199);
const C_AMBER_TEXT: COLORREF = rgb(180, 83, 9);
const C_GREEN: COLORREF = rgb(16, 185, 129);
const C_GREEN_SOFT: COLORREF = rgb(220, 252, 231);
const C_GREEN_TEXT: COLORREF = rgb(21, 128, 61);
const C_ROSE: COLORREF = rgb(236, 72, 153);
const C_RED: COLORREF = rgb(220, 38, 38);
const C_RED_SOFT: COLORREF = rgb(254, 242, 242);
const C_RED_BORDER: COLORREF = rgb(254, 202, 202);
const C_SWITCH_OFF: COLORREF = rgb(203, 210, 220);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Apps,
    Macros,
    Convert,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    SelectTab(Tab),
    ToggleEnabled,
    SetMethod(InputMethod),
    SetHotkey(Hotkey),
    SetGameDelay(u32),
    ToggleModernTone,
    ToggleFreeTone,
    ToggleSpellCheck,
    ToggleStandaloneW,
    ToggleAutoSwitch,
    ToggleGameMode,
    ToggleFixBrowser,
    ToggleMacro,
    SetAppMode(String, AppMode),
    ConvertStripAccents,
    ConvertUpper,
    ConvertLower,
    ConvertTitle,
    ConvertUnicodeToVni,
    ConvertVniToUnicode,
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
    pub keys_typed: u64,
    pub transforms: u64,
    pub macros_used: u64,
    pub uptime_secs: u64,
    pub activity: [u32; 20],
    pub clipboard_status: Option<String>,
}

pub type SnapshotFn = fn() -> UiSnapshot;
pub type ActionFn = fn(Action);

struct AnimState {
    tab_l: f32,
    tab_r: f32,
    tab_offset: f32,
    hover_alpha: f32,
    switches: [f32; 8],
    initialized: bool,
    running: bool,
}

impl AnimState {
    const fn new() -> Self {
        Self {
            tab_l: 18.0,
            tab_r: 122.0,
            tab_offset: 0.0,
            hover_alpha: 0.0,
            switches: [0.0; 8],
            initialized: false,
            running: false,
        }
    }
}

thread_local! {
    static ON_SNAPSHOT: Cell<Option<SnapshotFn>> = const { Cell::new(None) };
    static ON_ACTION: Cell<Option<ActionFn>> = const { Cell::new(None) };
    static ACTIVE_TAB: Cell<Tab> = const { Cell::new(Tab::Overview) };
    static HOVER_ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    static HITS: RefCell<Vec<HitRect>> = const { RefCell::new(Vec::new()) };
    static ANIM: RefCell<AnimState> = const { RefCell::new(AnimState::new()) };
    static APP_ICON: Cell<HICON> = const { Cell::new(null_mut()) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn tab_bounds(tab: Tab) -> (i32, i32) {
    match tab {
        Tab::Overview => (18, 122),
        Tab::Apps => (130, 286),
        Tab::Macros => (294, 376),
        Tab::Convert => (384, 492),
        Tab::Settings => (500, 588),
    }
}

fn switch_targets(cfg: &Config) -> [f32; 8] {
    [
        if cfg.modern_tone { 1.0 } else { 0.0 },
        if cfg.free_tone { 1.0 } else { 0.0 },
        if cfg.spell_check { 1.0 } else { 0.0 },
        if cfg.standalone_w { 1.0 } else { 0.0 },
        if cfg.auto_switch { 1.0 } else { 0.0 },
        if cfg.game_mode { 1.0 } else { 0.0 },
        if cfg.fix_browser_bar { 1.0 } else { 0.0 },
        if cfg.macro_enabled { 1.0 } else { 0.0 },
    ]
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

unsafe fn step_anim(hwnd: HWND) {
    unsafe {
        let Some(get_snap) = ON_SNAPSHOT.get() else {
            return;
        };
        let snap = get_snap();
        let (tl, tr) = tab_bounds(ACTIVE_TAB.get());
        let targets = switch_targets(&snap.cfg);

        let mut still_moving = false;
        let has_hover = HOVER_ACTION.with(|h| h.borrow().is_some());
        let hover_target = if has_hover { 1.0f32 } else { 0.0f32 };
        ANIM.with(|a| {
            let mut st = a.borrow_mut();
            let ease = 0.24f32;

            let dl = tl as f32 - st.tab_l;
            let dr = tr as f32 - st.tab_r;
            if dl.abs() > 0.4 || dr.abs() > 0.4 {
                st.tab_l += dl * ease;
                st.tab_r += dr * ease;
                still_moving = true;
            } else {
                st.tab_l = tl as f32;
                st.tab_r = tr as f32;
            }

            if st.tab_offset.abs() > 0.3 {
                st.tab_offset *= 0.72;
                still_moving = true;
            } else {
                st.tab_offset = 0.0;
            }

            let dh = hover_target - st.hover_alpha;
            if dh.abs() > 0.02 {
                st.hover_alpha += dh * 0.30;
                still_moving = true;
            } else {
                st.hover_alpha = hover_target;
            }

            for i in 0..8 {
                let d = targets[i] - st.switches[i];
                if d.abs() > 0.015 {
                    st.switches[i] += d * ease;
                    still_moving = true;
                } else {
                    st.switches[i] = targets[i];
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

        let hinstance = GetModuleHandleW(null());
        let app_icon = LoadIconW(hinstance, 1usize as *const u16);
        APP_ICON.set(app_icon);
        let class_name = to_wide("VnKeyRsArgusLightV3");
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
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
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
            let light: u32 = 0;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&light as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&round as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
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

unsafe fn make_font(height: i32, weight: u32) -> *mut core::ffi::c_void {
    unsafe {
        let name = to_wide("Segoe UI");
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

unsafe fn draw_switch_anim(dc: HDC, x: i32, y: i32, progress: f32) {
    unsafe {
        let p = progress.clamp(0.0, 1.0);
        let bg = lerp_color(C_SWITCH_OFF, C_ACCENT, p);
        draw_round_box(dc, x, y, x + 44, y + 24, 24, bg, None);
        let kx = x + 3 + (20.0 * p).round() as i32;
        draw_round_box(dc, kx, y + 3, kx + 18, y + 21, 18, C_WHITE, None);
    }
}

unsafe fn draw_dot(dc: HDC, cx: i32, cy: i32, color: COLORREF) {
    unsafe {
        draw_round_box(dc, cx - 5, cy - 5, cx + 5, cy + 5, 10, color, None);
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
        let tab = ACTIVE_TAB.get();
        let hover = HOVER_ACTION.with(|h| h.borrow().clone());

        let (tab_l, tab_r, tab_off, hov_a, sw_pos) = ANIM.with(|a| {
            let mut st = a.borrow_mut();
            if !st.initialized {
                let (tl, tr) = tab_bounds(tab);
                st.tab_l = tl as f32;
                st.tab_r = tr as f32;
                st.switches = switch_targets(&snap.cfg);
                st.initialized = true;
            }
            (
                st.tab_l.round() as i32,
                st.tab_r.round() as i32,
                st.tab_offset.round() as i32,
                st.hover_alpha,
                st.switches,
            )
        });

        let mut hits: Vec<HitRect> = Vec::with_capacity(64);
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut client);
        let w = client.right - client.left;
        let h = client.bottom - client.top;

        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem, bmp);

        let bg = CreateSolidBrush(C_BG);
        FillRect(mem, &client, bg);
        DeleteObject(bg);

        // Typography lớn hơn, rõ nét chuẩn Argus
        let f_logo = make_font(20, FW_BOLD);
        let f_title = make_font(18, FW_SEMIBOLD);
        let f_kpi = make_font(28, FW_SEMIBOLD);
        let f_tab = make_font(15, FW_MEDIUM);
        let f_label = make_font(15, FW_MEDIUM);
        let f_small = make_font(13, FW_NORMAL);
        let f_btn = make_font(14, FW_MEDIUM);

        // ─── 1. HEADER BAR (y=0..56) ───
        draw_round_box(mem, 0, 0, WIN_W, 56, 0, C_WHITE, None);
        draw_line(mem, 0, 56, WIN_W, 56, C_BORDER, 1);

        let app_icon = APP_ICON.get();
        if !app_icon.is_null() {
            DrawIconEx(mem, 18, 10, app_icon, 36, 36, 0, null_mut(), DI_NORMAL);
        } else {
            let badge_col = if snap.effective_enabled {
                C_ACCENT
            } else {
                C_MUTED
            };
            draw_round_box(mem, 18, 11, 52, 45, 9, badge_col, None);
            SelectObject(mem, f_logo);
            draw_text(
                mem,
                if snap.effective_enabled { "V" } else { "E" },
                18,
                11,
                52,
                45,
                C_WHITE,
                DT_CENTER,
            );
        }
        SelectObject(mem, f_title);
        draw_text(mem, "vnkey-rs", 64, 11, 175, 45, C_TEXT, DT_LEFT);

        // Pill trung tâm
        draw_round_box(mem, 224, 11, 704, 45, 10, C_BG, Some(C_BORDER));
        let exe_disp = snap.last_exe.as_deref().unwrap_or("Đang chờ ứng dụng...");
        let mode_badge = match snap.current_mode {
            AppMode::Vi => "VI",
            AppMode::En => "EN",
            AppMode::Game => "GAME",
        };
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!("App đang dùng:  {exe_disp}   ·   Chế độ:  {mode_badge}"),
            244,
            11,
            688,
            45,
            C_TEXT_2,
            DT_LEFT,
        );

        let toggle_fill = if hover == Some(Action::ToggleEnabled) {
            C_ACCENT_SOFT
        } else if snap.cfg.enabled {
            C_GREEN_SOFT
        } else {
            C_HOVER
        };
        let toggle_border = if snap.cfg.enabled {
            C_GREEN
        } else {
            C_BORDER_STRONG
        };
        let toggle_txt = if snap.cfg.enabled {
            C_GREEN_TEXT
        } else {
            C_TEXT_2
        };
        draw_round_box(mem, 720, 11, 828, 45, 8, toggle_fill, Some(toggle_border));
        SelectObject(mem, f_btn);
        draw_text(
            mem,
            if snap.cfg.enabled { "● Bật VI" } else { "○ Đã tắt" },
            720,
            11,
            828,
            45,
            toggle_txt,
            DT_CENTER,
        );
        push_hit(&mut hits, 720, 11, 828, 45, Action::ToggleEnabled);

        let f_cfg = if hover == Some(Action::OpenConfig) {
            C_HOVER
        } else {
            C_WHITE
        };
        draw_round_box(mem, 838, 11, 924, 45, 8, f_cfg, Some(C_BORDER));
        draw_text(mem, "Config", 838, 11, 924, 45, C_TEXT_2, DT_CENTER);
        push_hit(&mut hits, 838, 11, 924, 45, Action::OpenConfig);

        let f_hide = if hover == Some(Action::HideToTray) {
            C_HOVER
        } else {
            C_WHITE
        };
        draw_round_box(mem, 934, 11, 1022, 45, 8, f_hide, Some(C_BORDER));
        draw_text(mem, "Ẩn khay", 934, 11, 1022, 45, C_TEXT_2, DT_CENTER);
        push_hit(&mut hits, 934, 11, 1022, 45, Action::HideToTray);

        // ─── 2. HORIZONTAL TAB BAR WITH SLIDING INDICATOR (y=57..98) ───
        draw_round_box(mem, 0, 57, WIN_W, 98, 0, C_WHITE, None);
        draw_line(mem, 0, 98, WIN_W, 98, C_BORDER, 1);

        let tabs = [
            (Tab::Overview, "Tổng quan"),
            (Tab::Apps, "Ứng dụng & Game"),
            (Tab::Macros, "Gõ tắt"),
            (Tab::Convert, "Chuyển mã"),
            (Tab::Settings, "Cài đặt"),
        ];
        SelectObject(mem, f_tab);
        for (t, label) in tabs {
            let (l, r) = tab_bounds(t);
            let active = tab == t;
            let hov = hover == Some(Action::SelectTab(t));
            let col = if active {
                C_TEXT
            } else if hov {
                C_ACCENT
            } else {
                C_MUTED
            };
            draw_text(mem, label, l, 57, r, 96, col, DT_CENTER);
            push_hit(&mut hits, l, 57, r, 98, Action::SelectTab(t));
        }
        // Thanh gạch chân trượt mượt theo animation
        draw_line(mem, tab_l + 6, 97, tab_r - 6, 97, C_ACCENT, 3);

        // ─── 3. KPI METRIC STRIP (y=110..202) ───
        draw_round_box(mem, 16, 110, WIN_W - 16, 202, 10, C_WHITE, Some(C_BORDER));
        let method_name = match snap.cfg.input_method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "S.Telex",
            InputMethod::Vni => "VNI",
            InputMethod::Viqr => "VIQR",
        };
        let kpis = [
            (
                C_CYAN,
                "Trạng thái",
                if snap.effective_enabled { "V" } else { "E" }.to_string(),
                if snap.effective_enabled {
                    "Tiếng Việt"
                } else {
                    "Tiếng Anh"
                }
                .to_string(),
                if snap.effective_enabled {
                    "Hoạt động tốt"
                } else {
                    "Đang tạm dừng"
                }
                .to_string(),
            ),
            (
                C_INDIGO,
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
                C_AMBER,
                "Game Mode",
                format!("{}", snap.cfg.game_apps.len()),
                "game".to_string(),
                if snap.current_mode == AppMode::Game {
                    "Đang trong game!".to_string()
                } else {
                    format!("Delay {}ms · Đa game", snap.cfg.game_delay_ms)
                },
            ),
            (
                C_GREEN,
                "Gõ tắt (Macro)",
                format!("{}", snap.cfg.macros.len()),
                "mục".to_string(),
                format!("Đã mở rộng {} lần", snap.macros_used),
            ),
            (
                C_ROSE,
                "Phiên gõ này",
                format!("{}", snap.keys_typed),
                "phím".to_string(),
                format!("Đã xử lý {} dấu", snap.transforms),
            ),
        ];

        let col_w = (WIN_W - 32) / 5;
        for (i, (dot_col, label, val, unit, sub)) in kpis.iter().enumerate() {
            let x0 = 16 + i as i32 * col_w;
            let x1 = x0 + col_w;
            if i > 0 {
                draw_line(mem, x0, 120, x0, 192, C_BORDER, 1);
            }
            draw_dot(mem, x0 + 20, 129, *dot_col);
            SelectObject(mem, f_small);
            draw_text(mem, label, x0 + 32, 118, x1 - 12, 140, C_MUTED, DT_LEFT);

            SelectObject(mem, f_kpi);
            let vw = measure_width(mem, val);
            draw_text(mem, val, x0 + 16, 140, x0 + 16 + vw + 8, 174, C_TEXT, DT_LEFT);

            SelectObject(mem, f_small);
            draw_text(
                mem,
                unit,
                x0 + 24 + vw,
                148,
                x1 - 12,
                174,
                C_MUTED,
                DT_LEFT,
            );
            draw_text(mem, sub, x0 + 16, 174, x1 - 12, 194, C_TEXT_2, DT_LEFT);
            if i == 4 {
                // Sparkline trực quan tốc độ gõ theo thời gian thực (giống biểu đồ Argus!)
                draw_sparkline(mem, x0 + 16, 199, (x1 - x0) - 32, 18, &snap.activity, *dot_col);
            } else {
                draw_line(mem, x0 + 16, 199, x1 - 16, 199, *dot_col, 2);
            }
        }

        // ─── 4. MAIN AREA (y=214..612) — subtle slide-in offset ───
        let main_r = 740;
        let side_l = 754;
        let y_off = tab_off;

        match tab {
            Tab::Overview => {
                draw_round_box(mem, 16, 214, main_r, 610, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Điều khiển nhanh", 34, 226, 360, 256, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Tùy chỉnh trực tiếp — chuyển động mượt và lưu tức thì vào config.toml",
                    34,
                    254,
                    580,
                    274,
                    C_MUTED,
                    DT_LEFT,
                );

                let tiles = [
                    (
                        0usize,
                        "Đặt dấu kiểu mới",
                        "oà, uý thay vì òa, úy",
                        Action::ToggleModernTone,
                        C_CYAN,
                    ),
                    (
                        1,
                        "Bỏ dấu tự do",
                        "Thêm dấu bất kỳ vị trí nào",
                        Action::ToggleFreeTone,
                        C_INDIGO,
                    ),
                    (
                        2,
                        "Kiểm tra chính tả",
                        "Tránh biến đổi từ tiếng Anh",
                        Action::ToggleSpellCheck,
                        C_GREEN,
                    ),
                    (
                        3,
                        "Gõ W đơn thành ư",
                        "Tắt để không lỗi phím W game",
                        Action::ToggleStandaloneW,
                        C_AMBER,
                    ),
                    (
                        4,
                        "Tự chuyển theo app",
                        "IDE / Terminal tự sang EN",
                        Action::ToggleAutoSwitch,
                        C_ACCENT,
                    ),
                    (
                        5,
                        "Chế độ Game (Đa game)",
                        "FCO, FIFA, Val, CS2, LoL, GTA5...",
                        Action::ToggleGameMode,
                        C_AMBER,
                    ),
                    (
                        6,
                        "Fix thanh địa chỉ",
                        "Giảm lỗi autocomplete",
                        Action::ToggleFixBrowser,
                        C_ROSE,
                    ),
                    (
                        7,
                        "Gõ tắt (Macro)",
                        "Mở rộng khi nhấn Space",
                        Action::ToggleMacro,
                        C_GREEN,
                    ),
                ];

                let card_w = 336;
                let card_h = 72;
                for (idx, (sw_i, title, sub, action, dot)) in tiles.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col * (card_w + 14);
                    let t = 282 + row * (card_h + 10);
                    let r = l + card_w;
                    let b = t + card_h;
                    let fill = if hover.as_ref() == Some(action) {
                        lerp_color(C_SUBTLE, C_HOVER, hov_a)
                    } else {
                        C_SUBTLE
                    };
                    let bdr = if hover.as_ref() == Some(action) {
                        lerp_color(C_BORDER, C_BORDER_STRONG, hov_a)
                    } else {
                        C_BORDER
                    };
                    let t_anim = t + y_off;
                    let b_anim = b + y_off;
                    draw_round_box(mem, l, t_anim, r, b_anim, 8, fill, Some(bdr));
                    draw_dot(mem, l + 18, t_anim + 26, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 32, t_anim + 10, r - 62, t_anim + 38, C_TEXT, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 32, t_anim + 38, r - 62, t_anim + 60, C_MUTED, DT_LEFT);
                    draw_switch_anim(mem, r - 56, t_anim + 24, sw_pos[*sw_i]);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }
            }
            Tab::Apps => {
                draw_round_box(mem, 16, 214, main_r, 610, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(
                    mem,
                    "Quản lý Ứng dụng & Chế độ Game",
                    34,
                    226,
                    480,
                    256,
                    C_TEXT,
                    DT_LEFT,
                );
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "VI (tiếng Việt) · EN (tiếng Anh) · GAME (tự tắt W đơn→ư & gửi phím có delay cho FC Online/FIFA)",
                    34,
                    254,
                    main_r - 20,
                    274,
                    C_MUTED,
                    DT_LEFT,
                );

                draw_round_box(mem, 28, 282, main_r - 16, 312, 6, C_BG, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TIẾN TRÌNH (.EXE)", 44, 282, 420, 312, C_MUTED, DT_LEFT);
                draw_text(
                    mem,
                    "CHẾ ĐỘ HOẠT ĐỘNG",
                    480,
                    282,
                    main_r - 32,
                    312,
                    C_MUTED,
                    DT_RIGHT,
                );

                let mut combined: Vec<(String, AppMode)> = Vec::new();
                for g in &snap.cfg.game_apps {
                    combined.push((g.clone(), AppMode::Game));
                }
                for e in &snap.cfg.english_apps {
                    combined.push((e.clone(), AppMode::En));
                }
                for (idx, (exe, mode)) in combined.iter().take(8).enumerate() {
                    let y = 318 + idx as i32 * 35;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 28, y, main_r - 16, y + 32, 5, C_SUBTLE, None);
                    }
                    let dot_c = match mode {
                        AppMode::Game => C_AMBER,
                        AppMode::En => C_MUTED,
                        AppMode::Vi => C_GREEN,
                    };
                    draw_dot(mem, 44, y + 16, dot_c);
                    SelectObject(mem, f_label);
                    draw_text(mem, exe, 60, y, 470, y + 32, C_TEXT, DT_LEFT);

                    let btns = [
                        (AppMode::Vi, "VI", 500, 554, C_GREEN_SOFT, C_GREEN_TEXT),
                        (AppMode::En, "EN", 562, 616, C_HOVER, C_TEXT_2),
                        (AppMode::Game, "GAME", 624, 698, C_AMBER_SOFT, C_AMBER_TEXT),
                    ];
                    SelectObject(mem, f_small);
                    for (target, lbl, bl, br, act_bg, act_fg) in btns {
                        let is_act = *mode == target;
                        draw_round_box(
                            mem,
                            bl,
                            y + 4,
                            br,
                            y + 28,
                            6,
                            if is_act { act_bg } else { C_WHITE },
                            Some(if is_act { act_fg } else { C_BORDER }),
                        );
                        draw_text(
                            mem,
                            lbl,
                            bl,
                            y + 4,
                            br,
                            y + 28,
                            if is_act { act_fg } else { C_MUTED },
                            DT_CENTER,
                        );
                        push_hit(
                            &mut hits,
                            bl,
                            y + 4,
                            br,
                            y + 28,
                            Action::SetAppMode(exe.clone(), target),
                        );
                    }
                }
            }
            Tab::Macros => {
                draw_round_box(mem, 16, 214, main_r, 610, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Bảng gõ tắt (Macro)", 34, 226, 360, 256, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Gõ từ khóa rồi nhấn Space để tự thay thế. Chỉnh sửa đầy đủ trong config.toml.",
                    34,
                    254,
                    main_r - 20,
                    274,
                    C_MUTED,
                    DT_LEFT,
                );

                draw_round_box(mem, 28, 282, main_r - 16, 312, 6, C_BG, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TỪ KHÓA", 44, 282, 200, 312, C_MUTED, DT_LEFT);
                draw_text(
                    mem,
                    "KẾT QUẢ MỞ RỘNG",
                    220,
                    282,
                    main_r - 24,
                    312,
                    C_MUTED,
                    DT_LEFT,
                );

                for (idx, (k, v)) in snap.cfg.macros.iter().take(8).enumerate() {
                    let y = 318 + idx as i32 * 35;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 28, y, main_r - 16, y + 32, 5, C_SUBTLE, None);
                    }
                    SelectObject(mem, f_label);
                    draw_text(mem, k, 44, y, 190, y + 32, C_ACCENT, DT_LEFT);
                    draw_text(mem, "→", 190, y, 214, y + 32, C_MUTED, DT_CENTER);
                    draw_text(mem, v, 220, y, main_r - 24, y + 32, C_TEXT, DT_LEFT);
                }
            }
            Tab::Convert => {
                draw_round_box(mem, 16, 214, main_r, 610, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(
                    mem,
                    "Chuyển mã & Chuẩn hóa Clipboard",
                    34,
                    226,
                    480,
                    256,
                    C_TEXT,
                    DT_LEFT,
                );
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Copy văn bản (Ctrl+C), sau đó nhấn 1 nút bên dưới để chuyển đổi trực tiếp trong Clipboard.",
                    34,
                    254,
                    main_r - 20,
                    274,
                    C_MUTED,
                    DT_LEFT,
                );

                let actions = [
                    (
                        "Bỏ dấu tiếng Việt",
                        "Tiếng Việt Đẹp → Tieng Viet Dep",
                        Action::ConvertStripAccents,
                        C_CYAN,
                    ),
                    (
                        "CHUYỂN IN HOA",
                        "tiếng việt → TIẾNG VIỆT",
                        Action::ConvertUpper,
                        C_INDIGO,
                    ),
                    (
                        "chuyển in thường",
                        "TIẾNG VIỆT → tiếng việt",
                        Action::ConvertLower,
                        C_GREEN,
                    ),
                    (
                        "Viết Hoa Đầu Từ",
                        "việt nam → Việt Nam",
                        Action::ConvertTitle,
                        C_AMBER,
                    ),
                    (
                        "Unicode → VNI Windows",
                        "Xuất sang bảng mã VNI cũ",
                        Action::ConvertUnicodeToVni,
                        C_ROSE,
                    ),
                    (
                        "VNI Windows → Unicode",
                        "Chuyển văn bản VNI về Unicode",
                        Action::ConvertVniToUnicode,
                        C_ACCENT,
                    ),
                ];

                let cw = 336;
                let ch = 80;
                for (idx, (title, sub, action, dot)) in actions.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 34 + col * (cw + 14);
                    let t = 286 + row * (ch + 12);
                    let r = l + cw;
                    let b = t + ch;
                    let fill = if hover.as_ref() == Some(action) {
                        C_ACCENT_SOFT
                    } else {
                        C_SUBTLE
                    };
                    let bdr = if hover.as_ref() == Some(action) {
                        C_ACCENT
                    } else {
                        C_BORDER
                    };
                    draw_round_box(mem, l, t, r, b, 8, fill, Some(bdr));
                    draw_dot(mem, l + 18, t + 28, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 34, t + 12, r - 14, t + 40, C_TEXT, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 34, t + 42, r - 14, t + 66, C_MUTED, DT_LEFT);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }

                if let Some(ref st_msg) = snap.clipboard_status {
                    draw_round_box(mem, 34, 558, main_r - 22, 594, 8, C_GREEN_SOFT, Some(C_GREEN));
                    SelectObject(mem, f_label);
                    draw_text(mem, st_msg, 50, 558, main_r - 36, 594, C_GREEN_TEXT, DT_LEFT);
                }
            }
            Tab::Settings => {
                draw_round_box(mem, 16, 214, main_r, 610, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Cài đặt hệ thống", 34, 226, 360, 256, C_TEXT, DT_LEFT);

                // Kiểu gõ (4 options: Telex / Simple Telex / VNI / VIQR)
                SelectObject(mem, f_label);
                draw_text(mem, "Kiểu gõ", 34, 280, 220, 316, C_TEXT, DT_LEFT);
                let methods = [
                    (InputMethod::Telex, "Telex", 240, 336),
                    (InputMethod::SimpleTelex, "Simple Telex", 344, 488),
                    (InputMethod::Vni, "VNI", 496, 592),
                    (InputMethod::Viqr, "VIQR", 600, 710),
                ];
                SelectObject(mem, f_btn);
                for (m, lbl, l, r) in methods {
                    let act = snap.cfg.input_method == m;
                    draw_round_box(
                        mem,
                        l,
                        280,
                        r,
                        316,
                        7,
                        if act { C_ACCENT } else { C_SUBTLE },
                        Some(if act { C_ACCENT } else { C_BORDER }),
                    );
                    draw_text(mem, lbl, l, 280, r, 316, if act { C_WHITE } else { C_TEXT_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 280, r, 316, Action::SetMethod(m));
                }

                // Phím tắt
                SelectObject(mem, f_label);
                draw_text(mem, "Phím tắt chuyển VI / EN", 34, 344, 260, 380, C_TEXT, DT_LEFT);
                let hks = [
                    (Hotkey::AltZ, "Alt+Z", 320, 444),
                    (Hotkey::CtrlShift, "Ctrl+Shift", 452, 576),
                    (Hotkey::CapsLock, "CapsLock", 584, 710),
                ];
                SelectObject(mem, f_btn);
                for (hk, lbl, l, r) in hks {
                    let act = snap.cfg.hotkey == hk;
                    draw_round_box(
                        mem,
                        l,
                        344,
                        r,
                        380,
                        7,
                        if act { C_ACCENT } else { C_SUBTLE },
                        Some(if act { C_ACCENT } else { C_BORDER }),
                    );
                    draw_text(mem, lbl, l, 344, r, 380, if act { C_WHITE } else { C_TEXT_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 344, r, 380, Action::SetHotkey(hk));
                }

                // Delay Game Mode
                SelectObject(mem, f_label);
                draw_text(mem, "Độ trễ Game Mode", 34, 408, 280, 434, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, "Khuyên dùng 4-8ms cho FC Online / FIFA", 34, 432, 320, 452, C_MUTED, DT_LEFT);
                let delays = [
                    (0u32, "0 ms", 320, 412),
                    (4u32, "4 ms", 420, 512),
                    (8u32, "8 ms", 520, 612),
                    (15u32, "15 ms", 620, 710),
                ];
                SelectObject(mem, f_btn);
                for (d, lbl, l, r) in delays {
                    let act = snap.cfg.game_delay_ms == d;
                    draw_round_box(
                        mem,
                        l,
                        410,
                        r,
                        446,
                        7,
                        if act { C_AMBER } else { C_SUBTLE },
                        Some(if act { C_AMBER } else { C_BORDER }),
                    );
                    draw_text(mem, lbl, l, 410, r, 446, if act { C_WHITE } else { C_TEXT_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 410, r, 446, Action::SetGameDelay(d));
                }

                draw_line(mem, 34, 480, main_r - 24, 480, C_BORDER, 1);
                draw_round_box(
                    mem,
                    34,
                    506,
                    220,
                    548,
                    8,
                    if hover == Some(Action::OpenConfig) { C_HOVER } else { C_SUBTLE },
                    Some(C_BORDER),
                );
                draw_text(mem, "Mở config.toml", 34, 506, 220, 548, C_TEXT, DT_CENTER);
                push_hit(&mut hits, 34, 506, 220, 548, Action::OpenConfig);

                draw_round_box(
                    mem,
                    234,
                    506,
                    420,
                    548,
                    8,
                    if hover == Some(Action::ReloadConfig) { C_HOVER } else { C_SUBTLE },
                    Some(C_BORDER),
                );
                draw_text(mem, "Tải lại cấu hình", 234, 506, 420, 548, C_TEXT, DT_CENTER);
                push_hit(&mut hits, 234, 506, 420, 548, Action::ReloadConfig);
            }
        }

        // ─── 5. RIGHT INSPECTOR SIDEBAR ───
        draw_round_box(mem, side_l, 214, WIN_W - 16, 610, 10, C_WHITE, Some(C_BORDER));
        draw_dot(mem, side_l + 22, 240, C_ACCENT);
        SelectObject(mem, f_title);
        draw_text(mem, "Thông tin nhanh", side_l + 36, 224, WIN_W - 28, 256, C_TEXT, DT_LEFT);
        draw_line(mem, side_l + 16, 264, WIN_W - 32, 264, C_BORDER, 1);

        draw_round_box(mem, side_l + 16, 276, WIN_W - 32, 376, 8, C_SUBTLE, Some(C_BORDER));
        SelectObject(mem, f_small);
        draw_text(mem, "Chống lỗi phím W game", side_l + 28, 286, WIN_W - 42, 308, C_AMBER_TEXT, DT_LEFT);
        draw_text(mem, "• W đơn giữ nguyên w", side_l + 28, 310, WIN_W - 42, 330, C_TEXT_2, DT_LEFT);
        draw_text(mem, "• uw → ư, aw → ă, ow → ơ", side_l + 28, 330, WIN_W - 42, 350, C_TEXT_2, DT_LEFT);
        draw_text(mem, "• Tự bật cho FCO, Val, CS2, LoL...", side_l + 28, 350, WIN_W - 42, 370, C_TEXT_2, DT_LEFT);

        let specs = [
            ("Engine", "vnkey-rs v0.4.1 (Rust)", C_CYAN),
            ("Hook", "Win32 WH_KEYBOARD_LL", C_INDIGO),
            ("Bộ nhớ", "Siêu nhẹ (< 2 MB RAM)", C_GREEN),
            ("App active", exe_disp, C_AMBER),
        ];
        for (i, (k, v, dot)) in specs.iter().enumerate() {
            let y = 392 + i as i32 * 44;
            draw_round_box(mem, side_l + 16, y, side_l + 44, y + 28, 6, C_BG, None);
            draw_dot(mem, side_l + 30, y + 14, *dot);
            SelectObject(mem, f_small);
            draw_text(mem, k, side_l + 52, y - 4, WIN_W - 28, y + 14, C_MUTED, DT_LEFT);
            SelectObject(mem, f_btn);
            draw_text(mem, v, side_l + 52, y + 12, WIN_W - 28, y + 32, C_TEXT, DT_LEFT);
        }

        if let Some(ref cur_exe) = snap.last_exe {
            if cur_exe != "vnkey-rs.exe" {
                SelectObject(mem, f_small);
                draw_text(mem, "Đặt nhanh cho app:", side_l + 18, 560, WIN_W - 28, 578, C_MUTED, DT_LEFT);
                draw_round_box(mem, side_l + 16, 580, side_l + 124, 604, 6, C_HOVER, Some(C_BORDER));
                draw_text(mem, "Ép EN", side_l + 16, 580, side_l + 124, 604, C_TEXT_2, DT_CENTER);
                push_hit(&mut hits, side_l + 16, 580, side_l + 124, 604, Action::SetAppMode(cur_exe.clone(), AppMode::En));

                draw_round_box(mem, side_l + 132, 580, WIN_W - 32, 604, 6, C_AMBER_SOFT, Some(C_AMBER));
                draw_text(mem, "Game", side_l + 132, 580, WIN_W - 32, 604, C_AMBER_TEXT, DT_CENTER);
                push_hit(&mut hits, side_l + 132, 580, WIN_W - 32, 604, Action::SetAppMode(cur_exe.clone(), AppMode::Game));
            }
        }

        // ─── 6. BOTTOM STATUS BAR (y=620..656) ───
        draw_round_box(mem, 0, 620, WIN_W, WIN_H, 0, C_WHITE, None);
        draw_line(mem, 0, 620, WIN_W, 620, C_BORDER, 1);
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!(
                "v0.4.1   ·   Uptime {}   ·   {} phím   ·   {} dấu",
                format_uptime(snap.uptime_secs),
                snap.keys_typed,
                snap.transforms
            ),
            18,
            620,
            600,
            WIN_H,
            C_MUTED,
            DT_LEFT,
        );

        draw_dot(
            mem,
            794,
            638,
            if snap.effective_enabled {
                C_GREEN
            } else {
                C_MUTED
            },
        );
        draw_text(
            mem,
            if snap.effective_enabled {
                "Đang chạy"
            } else {
                "Tạm dừng"
            },
            806,
            620,
            906,
            WIN_H,
            C_TEXT_2,
            DT_LEFT,
        );

        let (pill_bg, pill_bdr, pill_fg, pill_txt) = if snap.is_admin {
            (C_RED_SOFT, C_RED_BORDER, C_RED, "Administrator")
        } else {
            (C_SUBTLE, C_BORDER, C_TEXT_2, "Standard")
        };
        draw_round_box(mem, 912, 626, 1022, 650, 12, pill_bg, Some(pill_bdr));
        draw_text(mem, pill_txt, 912, 626, 1022, 650, pill_fg, DT_CENTER);

        HITS.with(|h| *h.borrow_mut() = hits);

        BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);

        DeleteObject(f_logo);
        DeleteObject(f_title);
        DeleteObject(f_kpi);
        DeleteObject(f_tab);
        DeleteObject(f_label);
        DeleteObject(f_small);
        DeleteObject(f_btn);
        SelectObject(mem, old_bmp);
        DeleteObject(bmp);
        DeleteDC(mem);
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
                    if let Action::SelectTab(t) = action {
                        if ACTIVE_TAB.get() != t {
                            ACTIVE_TAB.set(t);
                            ANIM.with(|a| a.borrow_mut().tab_offset = 10.0);
                        }
                        start_anim(hwnd);
                    } else if let Some(cb) = ON_ACTION.get() {
                        cb(action);
                        start_anim(hwnd);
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
