use crate::config::{AppMode, Config, Hotkey, InputMethod};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor, UpdateWindow,
    CLEARTYPE_QUALITY, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_MEDIUM,
    FW_NORMAL, FW_SEMIBOLD, HDC, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetSystemMetrics, LoadCursorW, RegisterClassW,
    SetCursor, SetForegroundWindow, ShowWindow, IDC_ARROW, IDC_HAND, SM_CXSCREEN, SM_CYSCREEN,
    SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
    WM_SETCURSOR, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU,
};

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: u32 = 2;

const WIN_W: i32 = 960;
const WIN_H: i32 = 600;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// Bảng màu sáng kiểu Argus (Light clean utility)
const C_BG: COLORREF = rgb(246, 247, 249);
const C_WHITE: COLORREF = rgb(255, 255, 255);
const C_SUBTLE: COLORREF = rgb(249, 250, 251);
const C_HOVER: COLORREF = rgb(241, 245, 249);
const C_BORDER: COLORREF = rgb(229, 231, 235);
const C_BORDER_STRONG: COLORREF = rgb(209, 213, 219);
const C_TEXT: COLORREF = rgb(17, 24, 39);
const C_TEXT_2: COLORREF = rgb(75, 85, 99);
const C_MUTED: COLORREF = rgb(107, 114, 128);
const C_ACCENT: COLORREF = rgb(37, 99, 235);
const C_ACCENT_SOFT: COLORREF = rgb(239, 246, 255);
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
const C_SWITCH_OFF: COLORREF = rgb(209, 213, 219);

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
    pub clipboard_status: Option<String>,
}

pub type SnapshotFn = fn() -> UiSnapshot;
pub type ActionFn = fn(Action);

thread_local! {
    static ON_SNAPSHOT: Cell<Option<SnapshotFn>> = const { Cell::new(None) };
    static ON_ACTION: Cell<Option<ActionFn>> = const { Cell::new(None) };
    static ACTIVE_TAB: Cell<Tab> = const { Cell::new(Tab::Overview) };
    static HOVER_ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    static HITS: RefCell<Vec<HitRect>> = const { RefCell::new(Vec::new()) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub unsafe fn create_window(on_snapshot: SnapshotFn, on_action: ActionFn) -> HWND {
    unsafe {
        ON_SNAPSHOT.set(Some(on_snapshot));
        ON_ACTION.set(Some(on_action));

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("VnKeyRsArgusLight");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(ui_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let outer_w = WIN_W + 16;
        let outer_h = WIN_H + 39;
        let x = ((screen_w - outer_w) / 2).max(20);
        let y = ((screen_h - outer_h) / 2).max(20);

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
        h.borrow()
            .iter()
            .rev()
            .find_map(|item| {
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
            align | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

unsafe fn draw_switch(dc: HDC, x: i32, y: i32, on: bool) {
    unsafe {
        let bg = if on { C_ACCENT } else { C_SWITCH_OFF };
        draw_round_box(dc, x, y, x + 38, y + 20, 20, bg, None);
        let kx = if on { x + 21 } else { x + 3 };
        draw_round_box(dc, kx, y + 3, kx + 14, y + 17, 14, C_WHITE, None);
    }
}

unsafe fn draw_dot(dc: HDC, cx: i32, cy: i32, color: COLORREF) {
    unsafe {
        draw_round_box(dc, cx - 4, cy - 4, cx + 4, cy + 4, 8, color, None);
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
        let mut hits: Vec<HitRect> = Vec::with_capacity(48);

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

        // Nền sáng toàn cửa sổ
        let bg = CreateSolidBrush(C_BG);
        FillRect(mem, &client, bg);
        DeleteObject(bg);

        let f_logo = make_font(16, FW_BOLD);
        let f_title = make_font(15, FW_SEMIBOLD);
        let f_kpi = make_font(22, FW_SEMIBOLD);
        let f_tab = make_font(13, FW_MEDIUM);
        let f_label = make_font(13, FW_MEDIUM);
        let f_small = make_font(11, FW_NORMAL);
        let f_btn = make_font(12, FW_MEDIUM);

        // ─── 1. HEADER BAR (y=0..48) ───
        draw_round_box(mem, 0, 0, WIN_W, 48, 0, C_WHITE, None);
        draw_line(mem, 0, 48, WIN_W, 48, C_BORDER, 1);

        // Logo badge kiểu Argus
        let badge_col = if snap.effective_enabled {
            C_ACCENT
        } else {
            C_MUTED
        };
        draw_round_box(mem, 16, 10, 44, 38, 8, badge_col, None);
        SelectObject(mem, f_logo);
        draw_text(
            mem,
            if snap.effective_enabled { "V" } else { "E" },
            16,
            10,
            44,
            38,
            C_WHITE,
            DT_CENTER,
        );
        SelectObject(mem, f_title);
        draw_text(mem, "vnkey-rs", 54, 10, 150, 38, C_TEXT, DT_LEFT);

        // Thanh trạng thái trung tâm (kiểu ô search của Argus)
        draw_round_box(mem, 240, 10, 660, 38, 10, C_BG, Some(C_BORDER));
        let exe_disp = snap.last_exe.as_deref().unwrap_or("Đang chờ ứng dụng...");
        let mode_badge = match snap.current_mode {
            AppMode::Vi => "VI",
            AppMode::En => "EN",
            AppMode::Game => "GAME",
        };
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!("App đang dùng:  {exe_disp}    ·    Chế độ tự động:  {mode_badge}"),
            258,
            10,
            644,
            38,
            C_TEXT_2,
            DT_LEFT,
        );

        // Nút header phải
        let toggle_fill = if hover == Some(Action::ToggleEnabled) {
            C_ACCENT_SOFT
        } else if snap.cfg.enabled {
            C_GREEN_SOFT
        } else {
            C_HOVER
        };
        let toggle_border = if snap.cfg.enabled { C_GREEN } else { C_BORDER_STRONG };
        let toggle_txt = if snap.cfg.enabled { C_GREEN_TEXT } else { C_TEXT_2 };
        draw_round_box(mem, 680, 10, 774, 38, 8, toggle_fill, Some(toggle_border));
        SelectObject(mem, f_btn);
        draw_text(
            mem,
            if snap.cfg.enabled { "● Bật VI" } else { "○ Đã tắt" },
            680,
            10,
            774,
            38,
            toggle_txt,
            DT_CENTER,
        );
        push_hit(&mut hits, 680, 10, 774, 38, Action::ToggleEnabled);

        let f_cfg = if hover == Some(Action::OpenConfig) { C_HOVER } else { C_WHITE };
        draw_round_box(mem, 782, 10, 862, 38, 8, f_cfg, Some(C_BORDER));
        draw_text(mem, "Config", 782, 10, 862, 38, C_TEXT_2, DT_CENTER);
        push_hit(&mut hits, 782, 10, 862, 38, Action::OpenConfig);

        let f_hide = if hover == Some(Action::HideToTray) { C_HOVER } else { C_WHITE };
        draw_round_box(mem, 870, 10, 944, 38, 8, f_hide, Some(C_BORDER));
        draw_text(mem, "Ẩn khay", 870, 10, 944, 38, C_TEXT_2, DT_CENTER);
        push_hit(&mut hits, 870, 10, 944, 38, Action::HideToTray);

        // ─── 2. HORIZONTAL TAB BAR (y=49..86) ───
        draw_round_box(mem, 0, 49, WIN_W, 86, 0, C_WHITE, None);
        draw_line(mem, 0, 86, WIN_W, 86, C_BORDER, 1);

        let tabs = [
            (Tab::Overview, "Tổng quan", 18, 104),
            (Tab::Apps, "Ứng dụng & Game", 112, 240),
            (Tab::Macros, "Gõ tắt", 248, 316),
            (Tab::Convert, "Chuyển mã", 324, 412),
            (Tab::Settings, "Cài đặt", 420, 492),
        ];
        SelectObject(mem, f_tab);
        for (t, label, l, r) in tabs {
            let active = tab == t;
            let hov = hover == Some(Action::SelectTab(t));
            let col = if active {
                C_TEXT
            } else if hov {
                C_ACCENT
            } else {
                C_MUTED
            };
            draw_text(mem, label, l, 49, r, 85, col, DT_CENTER);
            if active {
                draw_line(mem, l + 4, 85, r - 4, 85, C_ACCENT, 2);
            }
            push_hit(&mut hits, l, 49, r, 86, Action::SelectTab(t));
        }

        // ─── 3. KPI METRIC STRIP (y=94..174, kiểu Argus 5 cột ngang) ───
        draw_round_box(mem, 16, 94, WIN_W - 16, 174, 10, C_WHITE, Some(C_BORDER));
        let method_name = match snap.cfg.input_method {
            InputMethod::Telex => "Telex",
            InputMethod::Vni => "VNI",
            InputMethod::Viqr => "VIQR",
        };
        let kpis = [
            (
                C_CYAN,
                "Trạng thái",
                if snap.effective_enabled { "V" } else { "E" }.to_string(),
                if snap.effective_enabled { "Tiếng Việt" } else { "Tiếng Anh" }.to_string(),
                if snap.effective_enabled { "Hoạt động tốt" } else { "Tạm dừng" }.to_string(),
            ),
            (
                C_INDIGO,
                "Kiểu gõ",
                method_name.to_string(),
                if snap.cfg.modern_tone { "oà, uý" } else { "òa, úy" }.to_string(),
                if snap.cfg.free_tone { "Bỏ dấu tự do" } else { "Chặt chẽ" }.to_string(),
            ),
            (
                C_AMBER,
                "Game Mode",
                format!("{}", snap.cfg.game_apps.len()),
                "game".to_string(),
                if snap.current_mode == AppMode::Game {
                    "Đang chạy game!".to_string()
                } else {
                    format!("Delay {}ms (FC Online)", snap.cfg.game_delay_ms)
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
                draw_line(mem, x0, 102, x0, 166, C_BORDER, 1);
            }
            draw_dot(mem, x0 + 18, 111, *dot_col);
            SelectObject(mem, f_small);
            draw_text(mem, label, x0 + 28, 100, x1 - 12, 122, C_MUTED, DT_LEFT);

            SelectObject(mem, f_kpi);
            draw_text(mem, val, x0 + 14, 122, x0 + 96, 152, C_TEXT, DT_LEFT);
            SelectObject(mem, f_small);
            draw_text(mem, unit, x0 + 96, 128, x1 - 12, 152, C_MUTED, DT_LEFT);
            draw_text(mem, sub, x0 + 14, 150, x1 - 12, 168, C_TEXT_2, DT_LEFT);
            // Thanh màu accent mỏng như đường đồ thị Argus
            draw_line(mem, x0 + 14, 171, x1 - 14, 171, *dot_col, 2);
        }

        // ─── 4. MAIN AREA (y=184..562) ───
        let main_r = 684;
        let side_l = 696;

        match tab {
            Tab::Overview => {
                // Panel trái: 2 cột horizontal cards của các tính năng chính
                draw_round_box(mem, 16, 184, main_r, 560, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Điều khiển nhanh", 32, 196, 300, 222, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Bật/tắt trực tiếp các tính năng xử lý tiếng Việt",
                    32,
                    218,
                    400,
                    236,
                    C_MUTED,
                    DT_LEFT,
                );

                let tiles = [
                    (
                        "Đặt dấu kiểu mới",
                        "oà, uý thay vì òa, úy",
                        snap.cfg.modern_tone,
                        Action::ToggleModernTone,
                        C_CYAN,
                    ),
                    (
                        "Bỏ dấu tự do",
                        "Gõ dấu bất kỳ lúc nào",
                        snap.cfg.free_tone,
                        Action::ToggleFreeTone,
                        C_INDIGO,
                    ),
                    (
                        "Kiểm tra chính tả",
                        "Tránh biến đổi từ tiếng Anh",
                        snap.cfg.spell_check,
                        Action::ToggleSpellCheck,
                        C_GREEN,
                    ),
                    (
                        "Tự chuyển theo app",
                        "IDE/Terminal tự sang EN",
                        snap.cfg.auto_switch,
                        Action::ToggleAutoSwitch,
                        C_ACCENT,
                    ),
                    (
                        "Chế độ Game (FC Online)",
                        "Gửi từng phím + delay",
                        snap.cfg.game_mode,
                        Action::ToggleGameMode,
                        C_AMBER,
                    ),
                    (
                        "Fix thanh địa chỉ",
                        "Giảm lỗi autocomplete",
                        snap.cfg.fix_browser_bar,
                        Action::ToggleFixBrowser,
                        C_ROSE,
                    ),
                    (
                        "Gõ tắt (Macro)",
                        "Mở rộng khi nhấn Space",
                        snap.cfg.macro_enabled,
                        Action::ToggleMacro,
                        C_GREEN,
                    ),
                ];

                let card_w = 304;
                let card_h = 64;
                for (idx, (title, sub, on, action, dot)) in tiles.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 32 + col * (card_w + 12);
                    let t = 248 + row * (card_h + 10);
                    let r = l + card_w;
                    let b = t + card_h;
                    let fill = if hover.as_ref() == Some(action) {
                        C_HOVER
                    } else {
                        C_SUBTLE
                    };
                    draw_round_box(mem, l, t, r, b, 8, fill, Some(C_BORDER));
                    draw_dot(mem, l + 16, t + 22, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 28, t + 8, r - 58, t + 32, C_TEXT, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 28, t + 32, r - 58, t + 52, C_MUTED, DT_LEFT);
                    draw_switch(mem, r - 50, t + 22, *on);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }

                // Tile thứ 8: Chọn kiểu gõ nhanh Telex / VNI / VIQR
                let l = 32 + (card_w + 12);
                let t = 248 + 3 * (card_h + 10);
                let r = l + card_w;
                let b = t + card_h;
                draw_round_box(mem, l, t, r, b, 8, C_SUBTLE, Some(C_BORDER));
                SelectObject(mem, f_label);
                draw_text(mem, "Kiểu gõ nhanh", l + 14, t + 6, r - 14, t + 26, C_TEXT, DT_LEFT);
                let opts = [
                    (InputMethod::Telex, "Telex", l + 14, l + 102),
                    (InputMethod::Vni, "VNI", l + 108, l + 196),
                    (InputMethod::Viqr, "VIQR", l + 202, r - 14),
                ];
                SelectObject(mem, f_btn);
                for (m, lbl, ol, or_) in opts {
                    let active = snap.cfg.input_method == m;
                    let fill = if active { C_ACCENT } else { C_WHITE };
                    let txt = if active { C_WHITE } else { C_TEXT_2 };
                    draw_round_box(mem, ol, t + 32, or_, t + 56, 6, fill, Some(if active { C_ACCENT } else { C_BORDER }));
                    draw_text(mem, lbl, ol, t + 32, or_, t + 56, txt, DT_CENTER);
                    push_hit(&mut hits, ol, t + 32, or_, t + 56, Action::SetMethod(m));
                }
            }
            Tab::Apps => {
                draw_round_box(mem, 16, 184, main_r, 560, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(
                    mem,
                    "Quản lý Ứng dụng & Chế độ Game",
                    32,
                    196,
                    420,
                    222,
                    C_TEXT,
                    DT_LEFT,
                );
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Chọn VI (tiếng Việt), EN (tiếng Anh), hoặc GAME (FC Online / FIFA - gửi phím từng ký tự có delay)",
                    32,
                    218,
                    main_r - 20,
                    236,
                    C_MUTED,
                    DT_LEFT,
                );

                // Header bảng
                draw_round_box(mem, 24, 244, main_r - 12, 270, 6, C_BG, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TÊN TIẾN TRÌNH (.EXE)", 38, 244, 340, 270, C_MUTED, DT_LEFT);
                draw_text(mem, "CHẾ ĐỘ HIỆN TẠI", 430, 244, main_r - 24, 270, C_MUTED, DT_RIGHT);

                let mut combined: Vec<(String, AppMode)> = Vec::new();
                for g in &snap.cfg.game_apps {
                    combined.push((g.clone(), AppMode::Game));
                }
                for e in &snap.cfg.english_apps {
                    combined.push((e.clone(), AppMode::En));
                }
                for (idx, (exe, mode)) in combined.iter().take(9).enumerate() {
                    let y = 274 + idx as i32 * 30;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 24, y, main_r - 12, y + 28, 4, C_SUBTLE, None);
                    }
                    let dot_c = match mode {
                        AppMode::Game => C_AMBER,
                        AppMode::En => C_MUTED,
                        AppMode::Vi => C_GREEN,
                    };
                    draw_dot(mem, 38, y + 14, dot_c);
                    SelectObject(mem, f_label);
                    draw_text(mem, exe, 52, y, 420, y + 28, C_TEXT, DT_LEFT);

                    // 3 pill buttons VI | EN | GAME
                    let btns = [
                        (AppMode::Vi, "VI", 470, 514, C_GREEN_SOFT, C_GREEN_TEXT),
                        (AppMode::En, "EN", 522, 566, C_HOVER, C_TEXT_2),
                        (AppMode::Game, "GAME", 574, 636, C_AMBER_SOFT, C_AMBER_TEXT),
                    ];
                    SelectObject(mem, f_small);
                    for (target, lbl, bl, br, act_bg, act_fg) in btns {
                        let is_act = *mode == target;
                        draw_round_box(
                            mem,
                            bl,
                            y + 4,
                            br,
                            y + 24,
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
                            y + 24,
                            if is_act { act_fg } else { C_MUTED },
                            DT_CENTER,
                        );
                        push_hit(
                            &mut hits,
                            bl,
                            y + 4,
                            br,
                            y + 24,
                            Action::SetAppMode(exe.clone(), target),
                        );
                    }
                }
            }
            Tab::Macros => {
                draw_round_box(mem, 16, 184, main_r, 560, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Bảng gõ tắt (Macro)", 32, 196, 300, 222, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Gõ từ khóa rồi nhấn Space để tự động thay thế. Chỉnh sửa đầy đủ trong config.toml.",
                    32,
                    218,
                    main_r - 20,
                    236,
                    C_MUTED,
                    DT_LEFT,
                );

                draw_round_box(mem, 24, 244, main_r - 12, 270, 6, C_BG, None);
                SelectObject(mem, f_small);
                draw_text(mem, "TỪ KHÓA", 38, 244, 180, 270, C_MUTED, DT_LEFT);
                draw_text(mem, "KẾT QUẢ MỞ RỘNG", 200, 244, main_r - 24, 270, C_MUTED, DT_LEFT);

                for (idx, (k, v)) in snap.cfg.macros.iter().take(9).enumerate() {
                    let y = 274 + idx as i32 * 30;
                    if idx % 2 == 1 {
                        draw_round_box(mem, 24, y, main_r - 12, y + 28, 4, C_SUBTLE, None);
                    }
                    SelectObject(mem, f_label);
                    draw_text(mem, k, 38, y, 180, y + 28, C_ACCENT, DT_LEFT);
                    draw_text(mem, "→", 174, y, 194, y + 28, C_MUTED, DT_CENTER);
                    draw_text(mem, v, 200, y, main_r - 24, y + 28, C_TEXT, DT_LEFT);
                }
            }
            Tab::Convert => {
                draw_round_box(mem, 16, 184, main_r, 560, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Chuyển mã & Chuẩn hóa Clipboard", 32, 196, 400, 222, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(
                    mem,
                    "Copy đoạn văn bản bất kỳ (Ctrl+C), sau đó nhấn 1 nút bên dưới để chuyển đổi trực tiếp trong Clipboard.",
                    32,
                    218,
                    main_r - 20,
                    236,
                    C_MUTED,
                    DT_LEFT,
                );

                let actions = [
                    ("Bỏ dấu tiếng Việt", "Tiếng Việt Đẹp → Tieng Viet Dep", Action::ConvertStripAccents, C_CYAN),
                    ("CHUYỂN IN HOA", "tiếng việt → TIẾNG VIỆT", Action::ConvertUpper, C_INDIGO),
                    ("chuyển in thường", "TIẾNG VIỆT → tiếng việt", Action::ConvertLower, C_GREEN),
                    ("Viết Hoa Đầu Từ", "việt nam → Việt Nam", Action::ConvertTitle, C_AMBER),
                    ("Unicode → VNI Windows", "Xuất sang font VNI cũ", Action::ConvertUnicodeToVni, C_ROSE),
                    ("VNI Windows → Unicode", "Chuyển văn bản VNI cũ sang chuẩn", Action::ConvertVniToUnicode, C_ACCENT),
                ];

                let cw = 304;
                let ch = 72;
                for (idx, (title, sub, action, dot)) in actions.iter().enumerate() {
                    let col = (idx % 2) as i32;
                    let row = (idx / 2) as i32;
                    let l = 32 + col * (cw + 12);
                    let t = 252 + row * (ch + 12);
                    let r = l + cw;
                    let b = t + ch;
                    let fill = if hover.as_ref() == Some(action) { C_ACCENT_SOFT } else { C_SUBTLE };
                    let bdr = if hover.as_ref() == Some(action) { C_ACCENT } else { C_BORDER };
                    draw_round_box(mem, l, t, r, b, 8, fill, Some(bdr));
                    draw_dot(mem, l + 18, t + 24, *dot);
                    SelectObject(mem, f_label);
                    draw_text(mem, title, l + 32, t + 10, r - 14, t + 36, C_TEXT, DT_LEFT);
                    SelectObject(mem, f_small);
                    draw_text(mem, sub, l + 32, t + 36, r - 14, t + 58, C_MUTED, DT_LEFT);
                    push_hit(&mut hits, l, t, r, b, action.clone());
                }

                if let Some(ref st_msg) = snap.clipboard_status {
                    draw_round_box(mem, 32, 502, main_r - 20, 540, 8, C_GREEN_SOFT, Some(C_GREEN));
                    SelectObject(mem, f_label);
                    draw_text(mem, st_msg, 48, 502, main_r - 36, 540, C_GREEN_TEXT, DT_LEFT);
                }
            }
            Tab::Settings => {
                draw_round_box(mem, 16, 184, main_r, 560, 10, C_WHITE, Some(C_BORDER));
                SelectObject(mem, f_title);
                draw_text(mem, "Cài đặt hệ thống", 32, 196, 300, 222, C_TEXT, DT_LEFT);

                // Phím tắt
                SelectObject(mem, f_label);
                draw_text(mem, "Phím tắt chuyển Anh / Việt", 32, 248, 280, 278, C_TEXT, DT_LEFT);
                let hks = [
                    (Hotkey::AltZ, "Alt+Z", 320, 420),
                    (Hotkey::CtrlShift, "Ctrl+Shift", 428, 536),
                    (Hotkey::CapsLock, "CapsLock", 544, 652),
                ];
                SelectObject(mem, f_btn);
                for (hk, lbl, l, r) in hks {
                    let act = snap.cfg.hotkey == hk;
                    draw_round_box(mem, l, 248, r, 280, 6, if act { C_ACCENT } else { C_SUBTLE }, Some(if act { C_ACCENT } else { C_BORDER }));
                    draw_text(mem, lbl, l, 248, r, 280, if act { C_WHITE } else { C_TEXT_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 248, r, 280, Action::SetHotkey(hk));
                }

                // Delay Game Mode
                SelectObject(mem, f_label);
                draw_text(mem, "Độ trễ gửi phím Game Mode", 32, 304, 280, 336, C_TEXT, DT_LEFT);
                SelectObject(mem, f_small);
                draw_text(mem, "Khuyến nghị 4-8ms cho FC Online / FIFA", 32, 330, 300, 350, C_MUTED, DT_LEFT);
                let delays = [
                    (0u32, "0 ms", 320, 396),
                    (4u32, "4 ms", 404, 480),
                    (8u32, "8 ms", 488, 564),
                    (15u32, "15 ms", 572, 652),
                ];
                SelectObject(mem, f_btn);
                for (d, lbl, l, r) in delays {
                    let act = snap.cfg.game_delay_ms == d;
                    draw_round_box(mem, l, 304, r, 336, 6, if act { C_AMBER } else { C_SUBTLE }, Some(if act { C_AMBER } else { C_BORDER }));
                    draw_text(mem, lbl, l, 304, r, 336, if act { C_WHITE } else { C_TEXT_2 }, DT_CENTER);
                    push_hit(&mut hits, l, 304, r, 336, Action::SetGameDelay(d));
                }

                // Nút config
                draw_line(mem, 32, 380, main_r - 24, 380, C_BORDER, 1);
                draw_round_box(mem, 32, 404, 210, 442, 8, if hover == Some(Action::OpenConfig) { C_HOVER } else { C_SUBTLE }, Some(C_BORDER));
                draw_text(mem, "Mở config.toml", 32, 404, 210, 442, C_TEXT, DT_CENTER);
                push_hit(&mut hits, 32, 404, 210, 442, Action::OpenConfig);

                draw_round_box(mem, 224, 404, 400, 442, 8, if hover == Some(Action::ReloadConfig) { C_HOVER } else { C_SUBTLE }, Some(C_BORDER));
                draw_text(mem, "Tải lại cấu hình", 224, 404, 400, 442, C_TEXT, DT_CENTER);
                push_hit(&mut hits, 224, 404, 400, 442, Action::ReloadConfig);
            }
        }

        // ─── 5. RIGHT INSPECTOR SIDEBAR (kiểu "This PC" của Argus) ───
        draw_round_box(mem, side_l, 184, WIN_W - 16, 560, 10, C_WHITE, Some(C_BORDER));
        draw_dot(mem, side_l + 20, 210, C_ACCENT);
        SelectObject(mem, f_title);
        draw_text(mem, "Thông tin nhanh", side_l + 32, 196, WIN_W - 28, 224, C_TEXT, DT_LEFT);
        draw_line(mem, side_l + 14, 232, WIN_W - 30, 232, C_BORDER, 1);

        // Card mẹo / Game Mode
        draw_round_box(mem, side_l + 14, 244, WIN_W - 30, 326, 8, C_SUBTLE, Some(C_BORDER));
        SelectObject(mem, f_small);
        draw_text(mem, "Gợi ý Game Mode (FC Online)", side_l + 24, 252, WIN_W - 40, 272, C_AMBER_TEXT, DT_LEFT);
        draw_text(mem, "• Chat tiếng Việt trong game ổn định", side_l + 24, 274, WIN_W - 40, 294, C_TEXT_2, DT_LEFT);
        draw_text(mem, "• Tự chèn delay giữa các phím", side_l + 24, 292, WIN_W - 40, 312, C_TEXT_2, DT_LEFT);
        draw_text(mem, "• Tự chạy khi mở fczf.exe / fifazf.exe", side_l + 24, 310, WIN_W - 40, 324, C_TEXT_2, DT_LEFT);

        // Spec items
        let specs = [
            ("Engine", "vnkey-rs v0.2.0 (Rust 2024)", C_CYAN),
            ("Hook", "Win32 WH_KEYBOARD_LL", C_INDIGO),
            ("Bộ nhớ", "Siêu nhẹ (< 2 MB RAM)", C_GREEN),
            ("App active", exe_disp, C_AMBER),
        ];
        for (i, (k, v, dot)) in specs.iter().enumerate() {
            let y = 342 + i as i32 * 40;
            draw_round_box(mem, side_l + 14, y, side_l + 40, y + 26, 6, C_BG, None);
            draw_dot(mem, side_l + 27, y + 13, *dot);
            SelectObject(mem, f_small);
            draw_text(mem, k, side_l + 48, y - 2, WIN_W - 28, y + 13, C_MUTED, DT_LEFT);
            SelectObject(mem, f_btn);
            draw_text(mem, v, side_l + 48, y + 12, WIN_W - 28, y + 28, C_TEXT, DT_LEFT);
        }

        // Quick set buttons cho app hiện tại
        if let Some(ref cur_exe) = snap.last_exe {
            if cur_exe != "vnkey-rs.exe" {
                SelectObject(mem, f_small);
                draw_text(mem, "Đặt nhanh cho app đang mở:", side_l + 16, 502, WIN_W - 28, 520, C_MUTED, DT_LEFT);
                draw_round_box(mem, side_l + 14, 522, side_l + 114, 548, 6, C_HOVER, Some(C_BORDER));
                draw_text(mem, "Ép EN", side_l + 14, 522, side_l + 114, 548, C_TEXT_2, DT_CENTER);
                push_hit(&mut hits, side_l + 14, 522, side_l + 114, 548, Action::SetAppMode(cur_exe.clone(), AppMode::En));

                draw_round_box(mem, side_l + 122, 522, WIN_W - 30, 548, 6, C_AMBER_SOFT, Some(C_AMBER));
                draw_text(mem, "Game Mode", side_l + 122, 522, WIN_W - 30, 548, C_AMBER_TEXT, DT_CENTER);
                push_hit(&mut hits, side_l + 122, 522, WIN_W - 30, 548, Action::SetAppMode(cur_exe.clone(), AppMode::Game));
            }
        }

        // ─── 6. BOTTOM STATUS BAR (y=568..600, kiểu Argus!) ───
        draw_round_box(mem, 0, 568, WIN_W, WIN_H, 0, C_WHITE, None);
        draw_line(mem, 0, 568, WIN_W, 568, C_BORDER, 1);
        SelectObject(mem, f_small);
        draw_text(
            mem,
            &format!(
                "v0.2.0    ·    Uptime {}    ·    {} phím    ·    {} dấu",
                format_uptime(snap.uptime_secs),
                snap.keys_typed,
                snap.transforms
            ),
            16,
            568,
            560,
            WIN_H,
            C_MUTED,
            DT_LEFT,
        );

        draw_dot(mem, 748, 584, if snap.effective_enabled { C_GREEN } else { C_MUTED });
        draw_text(
            mem,
            if snap.effective_enabled { "Đang chạy" } else { "Tạm dừng" },
            758,
            568,
            838,
            WIN_H,
            C_TEXT_2,
            DT_LEFT,
        );

        let (pill_bg, pill_bdr, pill_fg, pill_txt) = if snap.is_admin {
            (C_RED_SOFT, C_RED_BORDER, C_RED, "Administrator")
        } else {
            (C_SUBTLE, C_BORDER, C_TEXT_2, "Standard")
        };
        draw_round_box(mem, 844, 574, 944, 594, 10, pill_bg, Some(pill_bdr));
        draw_text(mem, pill_txt, 844, 574, 944, 594, pill_fg, DT_CENTER);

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
                        ACTIVE_TAB.set(t);
                        InvalidateRect(hwnd, null(), 0);
                    } else if let Some(cb) = ON_ACTION.get() {
                        cb(action);
                        InvalidateRect(hwnd, null(), 0);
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
