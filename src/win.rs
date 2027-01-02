use crate::config::{AppMode, Config, Hotkey, InputMethod, ThemeMode};
use crate::convert;
use crate::engine::{Edit, Engine};
use crate::ui::{self, Action as UiAction, UiSnapshot};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, BOOL, HWND, LPARAM, LRESULT, MAX_PATH, POINT,
    WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC, DeleteObject,
    DrawTextW, FillRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_SINGLELINE,
    DT_VCENTER, FW_BOLD, TRANSPARENT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, SendInput, ToUnicode, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE,
    VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN,
    VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP, VK_Z,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DispatchMessageW, EnumWindows, FindWindowW,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsWindowVisible, LoadCursorW, LoadIconW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    SetWindowsHookExW, ShowWindow, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx,
    HC_ACTION, HICON, ICONINFO, IDC_ARROW, KBDLLHOOKSTRUCT, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_COMMAND, WM_DESTROY, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WNDCLASSW,
};

const SELF_TAG: usize = 0x564E_4B59; // "VNKY"
const WM_TRAY: u32 = WM_APP + 1;
const CF_UNICODETEXT: u32 = 13;

const ID_OPEN_UI: usize = 1000;
const ID_TOGGLE: usize = 1001;
const ID_TELEX: usize = 1002;
const ID_SIMPLE_TELEX: usize = 1003;
const ID_VNI: usize = 1004;
const ID_VIQR: usize = 1005;
const ID_MODERN_TONE: usize = 1006;
const ID_AUTO_SWITCH: usize = 1007;
const ID_GAME_MODE: usize = 1008;
const ID_MACRO: usize = 1009;
const ID_OPEN_CONFIG: usize = 1010;
const ID_RELOAD_CONFIG: usize = 1011;
const ID_EXIT: usize = 1012;

struct AppState {
    cfg: Config,
    engine: Engine,
    hwnd: HWND,
    ui_hwnd: HWND,
    icon_vi: HICON,
    icon_en: HICON,
    last_hwnd: HWND,
    last_exe: Option<String>,
    current_mode: AppMode,
    effective_enabled: bool,
    ctrl_shift_armed: bool,
    is_admin: bool,
    started_at: Instant,
    keys_typed: u64,
    transforms: u64,
    macros_used: u64,
    /// Ring buffer 20 cột lưu cường độ gõ theo chu kỳ 3 giây để vẽ sparkline kiểu Argus
    activity: [u32; 20],
    last_bucket: u64,
    is_light_theme: bool,
    sys_accent: u32,
    exe_size_kb: u64,
    last_cfg_mtime: Option<SystemTime>,
    last_cfg_check: Instant,
    cached_running_apps: Vec<String>,
    last_apps_scan: Instant,
    clipboard_status: Option<String>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

const STARTUP_REG_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const STARTUP_VAL_NAME: &str = "vnkey-rs";

unsafe fn is_startup_enabled() -> bool {
    unsafe {
        let sub = to_wide(STARTUP_REG_KEY);
        let val = to_wide(STARTUP_VAL_NAME);
        let mut size = 0u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        );
        status == 0 && size > 0
    }
}

unsafe fn set_startup_enabled(enable: bool) -> bool {
    unsafe {
        let sub = to_wide(STARTUP_REG_KEY);
        let val = to_wide(STARTUP_VAL_NAME);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.to_string_lossy());
                let wide = to_wide(&cmd);
                RegSetValueExW(
                    hkey,
                    val.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    (wide.len() * 2) as u32,
                ) == 0
            } else {
                false
            }
        } else {
            let st = RegDeleteValueW(hkey, val.as_ptr());
            st == 0 || st == 2 // ERROR_FILE_NOT_FOUND
        };
        RegCloseKey(hkey);
        ok
    }
}

unsafe fn relaunch_as_admin(extra_arg: Option<&str>) -> bool {
    unsafe {
        if let Ok(exe) = std::env::current_exe() {
            let op = to_wide("runas");
            let file = to_wide(&exe.to_string_lossy());
            let params_w = extra_arg.map(to_wide);
            let params_ptr = params_w.as_ref().map_or(null(), |v| v.as_ptr());
            let res = ShellExecuteW(
                null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params_ptr,
                null(),
                SW_SHOWNORMAL,
            );
            return res as isize > 32;
        }
        false
    }
}

unsafe fn read_reg_dword(subkey: &str, value_name: &str) -> Option<u32> {
    unsafe {
        let sub = to_wide(subkey);
        let val = to_wide(value_name);
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        );
        (status == 0).then_some(data)
    }
}

unsafe fn read_system_light_theme() -> bool {
    unsafe {
        read_reg_dword(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "AppsUseLightTheme",
        )
        .map(|v| v != 0)
        .unwrap_or(true)
    }
}

/// Đọc màu Accent của Windows (COLORREF định dạng 0x00BBGGRR), fallback xanh dương Argus.
unsafe fn read_system_accent_bgr() -> u32 {
    unsafe {
        if let Some(abgr) = read_reg_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor") {
            let bgr = abgr & 0x00FF_FFFF;
            if bgr != 0 {
                return bgr;
            }
        }
        if let Some(argb) = read_reg_dword("Software\\Microsoft\\Windows\\DWM", "ColorizationColor") {
            let r = (argb >> 16) & 0xFF;
            let g = (argb >> 8) & 0xFF;
            let b = argb & 0xFF;
            if r != 0 || g != 0 || b != 0 {
                return r | (g << 8) | (b << 16);
            }
        }
        0x00EB_6325 // rgb(37, 99, 235)
    }
}

unsafe fn check_is_admin() -> bool {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elev as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

pub fn run(cfg: Config) {
    unsafe {
        let mutex_name = to_wide("Local\\vnkey-rs-single-instance");
        let mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
        if mutex.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Đánh thức và đưa cửa sổ đang ẩn ở khay hệ thống lên phía trước
            let cls = to_wide(ui::UI_CLASS_NAME);
            let existing = FindWindowW(cls.as_ptr(), null());
            if !existing.is_null() {
                ShowWindow(existing, SW_RESTORE);
                ShowWindow(existing, SW_SHOW);
                SetForegroundWindow(existing);
            }
            CloseHandle(mutex);
            return;
        }

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("VnKeyRsTrayWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            CloseHandle(mutex);
            return;
        }

        let loaded_vi = LoadIconW(hinstance, 1usize as *const u16);
        let icon_vi = if !loaded_vi.is_null() {
            loaded_vi
        } else {
            create_letter_icon(b'V', 0x00_EB_63_25)
        };
        let icon_en = create_letter_icon(b'E', 0x00_80_72_6B); // xám slate (BGR)
        let is_admin = check_is_admin();
        // Nếu người dùng bật "Mỗi lần mở đều dùng quyền Admin", tự relaunch UAC (chỉ thử 1 lần)
        let already_tried = std::env::args().any(|a| a == "--elevated-try");
        if cfg.run_as_admin && !is_admin && !already_tried {
            if relaunch_as_admin(Some("--elevated-try")) {
                CloseHandle(mutex);
                return;
            }
        }

        let enabled = cfg.enabled;
        let is_light_theme = read_system_light_theme();
        let sys_accent = read_system_accent_bgr();
        let exe_size_kb = std::env::current_exe()
            .ok()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| (m.len() + 1023) / 1024)
            .unwrap_or(0);
        STATE.with(|s| {
            *s.borrow_mut() = Some(AppState {
                cfg,
                engine: Engine::new(),
                hwnd,
                ui_hwnd: null_mut(),
                icon_vi,
                icon_en,
                last_hwnd: null_mut(),
                last_exe: None,
                current_mode: AppMode::Vi,
                effective_enabled: enabled,
                ctrl_shift_armed: false,
                is_admin,
                started_at: Instant::now(),
                keys_typed: 0,
                transforms: 0,
                macros_used: 0,
                activity: [0; 20],
                last_bucket: 0,
                is_light_theme,
                sys_accent,
                exe_size_kb,
                last_cfg_mtime: config_mtime(),
                last_cfg_check: Instant::now(),
                cached_running_apps: Vec::new(),
                last_apps_scan: Instant::now() - Duration::from_secs(10),
                clipboard_status: None,
            });
        });

        let ui_hwnd = ui::create_window(snapshot_ui, handle_ui_action);
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                st.ui_hwnd = ui_hwnd;
            }
        });

        update_tray_icon(hwnd, true);

        let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hinstance, 0);
        let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hinstance, 0);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !kb_hook.is_null() {
            UnhookWindowsHookEx(kb_hook);
        }
        if !mouse_hook.is_null() {
            UnhookWindowsHookEx(mouse_hook);
        }

        remove_tray_icon(hwnd);
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().take() {
                if !st.icon_vi.is_null() {
                    DestroyIcon(st.icon_vi);
                }
                if !st.icon_en.is_null() {
                    DestroyIcon(st.icon_en);
                }
            }
        });
        CloseHandle(mutex);
    }
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) == 0 {
            return 1;
        }
        if let Some(exe) = foreground_exe_name(hwnd) {
            if !matches!(
                exe.as_str(),
                "vnkey-rs.exe"
                    | "applicationframehost.exe"
                    | "textinputhost.exe"
                    | "shellexperiencehost.exe"
                    | "searchhost.exe"
                    | "startmenuexperiencehost.exe"
            ) {
                let list = &mut *(lparam as *mut Vec<String>);
                if !list.contains(&exe) {
                    list.push(exe);
                }
            }
        }
        1
    }
}

fn list_running_apps() -> Vec<String> {
    let mut apps: Vec<String> = Vec::new();
    unsafe {
        EnumWindows(
            Some(enum_windows_proc),
            (&mut apps as *mut Vec<String>) as LPARAM,
        );
    }
    apps.sort();
    apps.dedup();
    apps
}

fn config_mtime() -> Option<SystemTime> {
    std::fs::metadata(Config::path()).and_then(|m| m.modified()).ok()
}

fn maybe_reload_config(st: &mut AppState) -> bool {
    if st.last_cfg_check.elapsed() < Duration::from_millis(500) {
        return false;
    }
    st.last_cfg_check = Instant::now();
    let mtime = config_mtime();
    if mtime.is_some() && mtime != st.last_cfg_mtime {
        st.last_cfg_mtime = mtime;
        st.cfg = Config::load_or_create();
        recompute_mode(st);
        st.engine.reset();
        return true;
    }
    false
}

fn snapshot_ui() -> UiSnapshot {
    let mut need_tray = false;
    let mut tray_hwnd: HWND = null_mut();
    let snap = STATE.with(|s| {
        let mut borrow = s.borrow_mut();
        let st = borrow.as_mut().unwrap();
        if maybe_reload_config(st) {
            need_tray = true;
            tray_hwnd = st.hwnd;
        }
        // Cache danh sách cửa sổ đang chạy trong 1.5s để animation 60fps siêu mượt
        if st.last_apps_scan.elapsed() >= Duration::from_millis(1500) {
            st.cached_running_apps = list_running_apps();
            st.last_apps_scan = Instant::now();
        }
        let running_apps = st.cached_running_apps.clone();
        let active_games_running = running_apps
            .iter()
            .filter(|exe| st.cfg.app_mode(exe) == AppMode::Game)
            .count();
        let is_light_theme = match st.cfg.theme {
            ThemeMode::System => st.is_light_theme,
            ThemeMode::Light => true,
            ThemeMode::Dark => false,
        };
        UiSnapshot {
            cfg: st.cfg.clone(),
            effective_enabled: st.effective_enabled,
            current_mode: st.current_mode,
            last_exe: st.last_exe.clone(),
            is_admin: st.is_admin,
            startup_enabled: unsafe { is_startup_enabled() },
            keys_typed: st.keys_typed,
            transforms: st.transforms,
            macros_used: st.macros_used,
            uptime_secs: st.started_at.elapsed().as_secs(),
            activity: st.activity,
            is_light_theme,
            sys_accent: st.sys_accent,
            exe_size_kb: st.exe_size_kb,
            running_apps,
            active_games_running,
            clipboard_status: st.clipboard_status.clone(),
        }
    });
    if need_tray && !tray_hwnd.is_null() {
        unsafe {
            update_tray_icon(tray_hwnd, false);
        }
    }
    snap
}

fn recompute_mode(st: &mut AppState) {
    st.current_mode = match st.last_exe.as_deref() {
        Some(exe) => st.cfg.app_mode(exe),
        None => AppMode::Vi,
    };
    st.effective_enabled = st.cfg.enabled && st.current_mode != AppMode::En;
}

unsafe fn transform_clipboard(label: &str, f: fn(&str) -> String) -> String {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return "Không thể mở Clipboard (đang bị app khác khóa).".to_string();
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            CloseClipboard();
            return "Clipboard hiện không có văn bản Unicode.".to_string();
        }
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            CloseClipboard();
            return "Không thể đọc dữ liệu Clipboard.".to_string();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let original = String::from_utf16_lossy(slice);
        GlobalUnlock(handle);

        let converted = f(&original);
        let wide: Vec<u16> = converted.encode_utf16().chain(Some(0)).collect();
        let bytes = wide.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !mem.is_null() {
            let dst = GlobalLock(mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(mem);
                EmptyClipboard();
                SetClipboardData(CF_UNICODETEXT, mem);
            }
        }
        CloseClipboard();
        format!("✓ {label}: đã chuyển {} ký tự trong Clipboard!", converted.chars().count())
    }
}

fn handle_ui_action(action: UiAction) {
    let mut need_tray = false;
    let mut hwnd: HWND = null_mut();
    let mut ui_hwnd: HWND = null_mut();

    match action {
        UiAction::SelectTab(_) => return,
        UiAction::ToggleStartup => {
            unsafe {
                let cur = is_startup_enabled();
                let _ = set_startup_enabled(!cur);
            }
            STATE.with(|s| {
                if let Some(st) = s.borrow().as_ref() {
                    ui_hwnd = st.ui_hwnd;
                }
            });
            unsafe {
                ui::refresh(ui_hwnd);
            }
            return;
        }
        UiAction::ToggleRunAsAdmin => {
            let mut need_elevate = false;
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.cfg.run_as_admin = !st.cfg.run_as_admin;
                    let _ = st.cfg.save();
                    if st.cfg.run_as_admin && !st.is_admin {
                        need_elevate = true;
                    }
                    ui_hwnd = st.ui_hwnd;
                }
            });
            if need_elevate {
                unsafe {
                    if relaunch_as_admin(Some("--elevated-try")) {
                        PostQuitMessage(0);
                    }
                }
            }
            unsafe {
                ui::refresh(ui_hwnd);
            }
            return;
        }
        UiAction::OpenUrl(url) => {
            let op = to_wide("open");
            let target = to_wide(&url);
            unsafe {
                ShellExecuteW(null_mut(), op.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL);
            }
            return;
        }
        UiAction::OpenConfig => {
            let path = Config::path();
            let op = to_wide("open");
            let file = to_wide(&path.to_string_lossy());
            unsafe {
                ShellExecuteW(null_mut(), op.as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL);
            }
            return;
        }
        UiAction::HideToTray => {
            STATE.with(|s| {
                if let Some(st) = s.borrow().as_ref() {
                    ui_hwnd = st.ui_hwnd;
                }
            });
            if !ui_hwnd.is_null() {
                unsafe {
                    ui::release_backbuffer(ui_hwnd);
                    ShowWindow(ui_hwnd, SW_HIDE);
                }
            }
            return;
        }
        UiAction::ReloadConfig => {
            let new_cfg = Config::load_or_create();
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.cfg = new_cfg;
                    st.last_hwnd = null_mut();
                    recompute_mode(st);
                    st.engine.reset();
                    hwnd = st.hwnd;
                    ui_hwnd = st.ui_hwnd;
                }
            });
            need_tray = true;
        }
        UiAction::ConvertStripAccents => {
            let msg = unsafe { transform_clipboard("Bỏ dấu", convert::strip_accents) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertUpper => {
            let msg = unsafe { transform_clipboard("IN HOA", convert::to_upper) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertLower => {
            let msg = unsafe { transform_clipboard("in thường", convert::to_lower) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertTitle => {
            let msg = unsafe { transform_clipboard("Viết Hoa Đầu Từ", convert::to_title_case) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertUnicodeToVni => {
            let msg = unsafe { transform_clipboard("Unicode → VNI", convert::unicode_to_vni) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertVniToUnicode => {
            let msg = unsafe { transform_clipboard("VNI → Unicode", convert::vni_to_unicode) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertUnicodeToTcvn3 => {
            let msg = unsafe { transform_clipboard("Unicode → TCVN3", convert::unicode_to_tcvn3) };
            set_clipboard_status(msg);
            return;
        }
        UiAction::ConvertNormalizeSpaces => {
            let msg = unsafe { transform_clipboard("Chuẩn hóa khoảng trắng", convert::normalize_spaces) };
            set_clipboard_status(msg);
            return;
        }
        other => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    match other {
                        UiAction::ToggleEnabled => {
                            st.cfg.enabled = !st.cfg.enabled;
                            recompute_mode(st);
                            st.engine.reset();
                            need_tray = true;
                        }
                        UiAction::SetMethod(m) => {
                            st.cfg.input_method = m;
                            st.engine.reset();
                            need_tray = true;
                        }
                        UiAction::SetHotkey(hk) => st.cfg.hotkey = hk,
                        UiAction::SetGameDelay(d) => st.cfg.game_delay_ms = d,
                        UiAction::ToggleModernTone => st.cfg.modern_tone = !st.cfg.modern_tone,
                        UiAction::ToggleFreeTone => st.cfg.free_tone = !st.cfg.free_tone,
                        UiAction::ToggleSpellCheck => st.cfg.spell_check = !st.cfg.spell_check,
                        UiAction::ToggleStandaloneW => {
                            st.cfg.standalone_w = !st.cfg.standalone_w;
                        }
                        UiAction::ToggleAutoSwitch => {
                            st.cfg.auto_switch = !st.cfg.auto_switch;
                            recompute_mode(st);
                            need_tray = true;
                        }
                        UiAction::ToggleGameMode => {
                            st.cfg.game_mode = !st.cfg.game_mode;
                            recompute_mode(st);
                            need_tray = true;
                        }
                        UiAction::ToggleFixBrowser => {
                            st.cfg.fix_browser_bar = !st.cfg.fix_browser_bar;
                        }
                        UiAction::ToggleMacro => st.cfg.macro_enabled = !st.cfg.macro_enabled,
                        UiAction::SetTheme(mode) => {
                            st.cfg.theme = mode;
                            let is_light = match mode {
                                ThemeMode::System => st.is_light_theme,
                                ThemeMode::Light => true,
                                ThemeMode::Dark => false,
                            };
                            unsafe {
                                ui::apply_titlebar_theme(st.ui_hwnd, is_light);
                            }
                        }
                        UiAction::AddMacro(k, v) => {
                            st.cfg.add_macro(&k, &v);
                        }
                        UiAction::RemoveMacro(k) => {
                            st.cfg.remove_macro(&k);
                        }
                        UiAction::MergeDefaultMacros => st.cfg.merge_default_macros(),
                        UiAction::ResetAppsToDefault => {
                            st.cfg.reset_apps_to_default();
                            recompute_mode(st);
                            need_tray = true;
                        }
                        UiAction::SetAppMode(exe, mode) => {
                            st.cfg.set_app_mode(&exe, mode);
                            recompute_mode(st);
                            need_tray = true;
                        }
                        _ => {}
                    }
                    let _ = st.cfg.save();
                    st.last_cfg_mtime = config_mtime();
                    hwnd = st.hwnd;
                    ui_hwnd = st.ui_hwnd;
                }
            });
        }
    }
    unsafe {
        if need_tray && !hwnd.is_null() {
            update_tray_icon(hwnd, false);
        }
        if !ui_hwnd.is_null() {
            ui::refresh(ui_hwnd);
        }
    }
}

fn set_clipboard_status(msg: String) {
    let mut ui_hwnd: HWND = null_mut();
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.clipboard_status = Some(msg);
            ui_hwnd = st.ui_hwnd;
        }
    });
    unsafe {
        ui::refresh(ui_hwnd);
    }
}

unsafe fn create_letter_icon(letter: u8, bg_bgr: u32) -> HICON {
    unsafe {
        let size = 32i32;
        let dc = CreateCompatibleDC(null_mut());
        let bmp = CreateBitmap(size, size, 1, 32, null());
        let old_bmp = SelectObject(dc, bmp);

        let brush = CreateSolidBrush(bg_bgr);
        let rect = windows_sys::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        FillRect(dc, &rect, brush);
        DeleteObject(brush);

        let font_name = to_wide("Segoe UI");
        let font = CreateFontW(
            26,
            0,
            0,
            0,
            FW_BOLD as i32,
            0,
            0,
            0,
            1,
            0,
            0,
            0,
            0,
            font_name.as_ptr(),
        );
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00_FF_FF_FF);
        let mut text = [letter as u16];
        let mut draw_rect = rect;
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            1,
            &mut draw_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, old_font);
        DeleteObject(font);
        SelectObject(dc, old_bmp);
        DeleteDC(dc);

        let mask = CreateBitmap(size, size, 1, 1, null());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: bmp,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(mask);
        DeleteObject(bmp);
        icon
    }
}

unsafe fn update_tray_icon(hwnd: HWND, add: bool) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;

        let (icon, tip) = STATE.with(|s| {
            let borrow = s.borrow();
            let st = borrow.as_ref().unwrap();
            let mode = match st.cfg.input_method {
                InputMethod::Telex => "Telex",
                InputMethod::SimpleTelex => "Simple Telex",
                InputMethod::Vni => "VNI",
                InputMethod::Viqr => "VIQR",
            };
            if st.effective_enabled {
                let extra = if st.current_mode == AppMode::Game {
                    " - Game Mode"
                } else {
                    ""
                };
                (st.icon_vi, format!("vnkey-rs: Tiếng Việt ({mode}{extra})"))
            } else {
                (st.icon_en, format!("vnkey-rs: Tiếng Anh ({mode})"))
            }
        });
        nid.hIcon = icon;
        let tip_w = to_wide(&tip);
        let len = tip_w.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip_w[..len]);
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid);
    }
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe fn foreground_exe_name(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; MAX_PATH as usize];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        full.rsplit('\\').next().map(|s| s.to_ascii_lowercase())
    }
}

fn is_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

unsafe fn vk_to_char(vk: u32, scan_code: u32) -> Option<char> {
    unsafe {
        let mut state = [0u8; 256];
        if is_down(VK_SHIFT) {
            state[VK_SHIFT as usize] = 0x80;
        }
        if (GetKeyState(VK_CAPITAL as i32) & 1) != 0 {
            state[VK_CAPITAL as usize] = 0x01;
        }
        let mut out = [0u16; 4];
        let n = ToUnicode(vk, scan_code, state.as_ptr(), out.as_mut_ptr(), out.len() as i32, 0);
        if n == 1 {
            char::from_u32(out[0] as u32)
        } else {
            None
        }
    }
}

unsafe fn send_edit(edit: &Edit, game_mode: bool, delay_ms: u32) {
    unsafe {
        let utf16: Vec<u16> = edit.text.encode_utf16().collect();
        if game_mode && delay_ms > 0 {
            // Chế độ tương thích game (FC Online, FIFA...): gửi tách từng phím với khoảng nghỉ nhỏ
            let pause = Duration::from_millis(delay_ms as u64);
            for _ in 0..edit.backspaces {
                let pair = [make_vk_input(VK_BACK, false), make_vk_input(VK_BACK, true)];
                SendInput(2, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                std::thread::sleep(pause);
            }
            for unit in utf16 {
                let pair = [make_unicode_input(unit, false), make_unicode_input(unit, true)];
                SendInput(2, pair.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                std::thread::sleep(pause);
            }
            return;
        }

        let mut inputs: Vec<INPUT> = Vec::with_capacity((edit.backspaces + utf16.len()) * 2);
        for _ in 0..edit.backspaces {
            inputs.push(make_vk_input(VK_BACK, false));
            inputs.push(make_vk_input(VK_BACK, true));
        }
        for unit in utf16 {
            inputs.push(make_unicode_input(unit, false));
            inputs.push(make_unicode_input(unit, true));
        }
        if !inputs.is_empty() {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }
}

fn make_vk_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: SELF_TAG,
            },
        },
    }
}

fn make_unicode_input(unit: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: unit,
                dwFlags: KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: SELF_TAG,
            },
        },
    }
}

fn is_boundary_vk(vk: u32) -> bool {
    let v = vk as u16;
    matches!(v, VK_SPACE | VK_RETURN | VK_TAB)
}

fn is_reset_vk(vk: u32) -> bool {
    let v = vk as u16;
    matches!(
        v,
        VK_LEFT
            | VK_RIGHT
            | VK_UP
            | VK_DOWN
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_DELETE
            | VK_ESCAPE
    )
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let msg = wparam as u32;
            if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN {
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        st.engine.reset();
                    }
                });
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code != HC_ACTION as i32 {
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo == SELF_TAG {
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        let msg = wparam as u32;
        let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        if !is_key_down {
            let toggled = STATE.with(|s| {
                let mut borrow = s.borrow_mut();
                let Some(st) = borrow.as_mut() else {
                    return None;
                };
                if st.cfg.hotkey == Hotkey::CtrlShift && st.ctrl_shift_armed {
                    let ctrl = is_down(VK_CONTROL);
                    let shift = is_down(VK_SHIFT);
                    if !ctrl && !shift {
                        st.ctrl_shift_armed = false;
                        st.cfg.enabled = !st.cfg.enabled;
                        recompute_mode(st);
                        st.engine.reset();
                        let _ = st.cfg.save();
                        return Some((st.hwnd, st.ui_hwnd));
                    }
                }
                None
            });
            if let Some((hwnd, ui_hwnd)) = toggled {
                update_tray_icon(hwnd, false);
                ui::refresh(ui_hwnd);
            }
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        let vk = kb.vkCode;
        let ctrl = is_down(VK_CONTROL);
        let alt = is_down(VK_MENU);
        let shift = is_down(VK_SHIFT);
        let win = is_down(VK_LWIN) || is_down(VK_RWIN);

        // Hotkey Alt+Z / CapsLock / Ctrl+Shift
        let hotkey_hit = STATE.with(|s| {
            let mut borrow = s.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return None;
            };
            match st.cfg.hotkey {
                Hotkey::AltZ if alt && !ctrl && !win && vk == VK_Z as u32 => {
                    st.cfg.enabled = !st.cfg.enabled;
                    recompute_mode(st);
                    st.engine.reset();
                    let _ = st.cfg.save();
                    return Some((st.hwnd, st.ui_hwnd));
                }
                Hotkey::CapsLock if !ctrl && !alt && !win && !shift && vk == VK_CAPITAL as u32 => {
                    st.cfg.enabled = !st.cfg.enabled;
                    recompute_mode(st);
                    st.engine.reset();
                    let _ = st.cfg.save();
                    return Some((st.hwnd, st.ui_hwnd));
                }
                Hotkey::CtrlShift => {
                    if ctrl && shift && !alt && !win && matches!(vk as u16, 0xA0..=0xA3) {
                        st.ctrl_shift_armed = true;
                    } else if ctrl && shift && !matches!(vk as u16, 0xA0..=0xA3) {
                        st.ctrl_shift_armed = false;
                    }
                }
                _ => {}
            }
            None
        });
        if let Some((hwnd, ui_hwnd)) = hotkey_hit {
            update_tray_icon(hwnd, false);
            ui::refresh(ui_hwnd);
            return 1;
        }

        if ctrl || alt || win {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.engine.reset();
                }
            });
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        // Cập nhật foreground app & auto-switch (VI / EN / GAME)
        let fg = GetForegroundWindow();
        let tray_update = STATE.with(|s| {
            let mut borrow = s.borrow_mut();
            let st = borrow.as_mut()?;
            if fg != st.last_hwnd {
                st.last_hwnd = fg;
                st.engine.reset();
                let prev_eff = st.effective_enabled;
                let prev_mode = st.current_mode;
                st.last_exe = foreground_exe_name(fg);
                recompute_mode(st);
                let changed_tray = prev_eff != st.effective_enabled || prev_mode != st.current_mode;
                return Some((if changed_tray { st.hwnd } else { null_mut() }, st.ui_hwnd));
            }
            None
        });
        if let Some((tray_hwnd, ui_hwnd)) = tray_update {
            if !tray_hwnd.is_null() {
                update_tray_icon(tray_hwnd, false);
            }
            ui::refresh(ui_hwnd);
        }

        if vk == VK_BACK as u32 {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.engine.backspace();
                }
            });
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        if is_reset_vk(vk) {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.engine.reset();
                }
            });
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        if is_boundary_vk(vk) {
            let edit_ctx = STATE.with(|s| {
                let mut borrow = s.borrow_mut();
                let st = borrow.as_mut()?;
                if !st.effective_enabled {
                    st.engine.reset();
                    return None;
                }
                let is_game = st.current_mode == AppMode::Game;
                let edit = st.engine.process_boundary_ex(&st.cfg, is_game);
                if vk == VK_RETURN as u32 {
                    // Sau Enter sang dòng mới: không Backspace ngược về từ của dòng cũ
                    st.engine.reset();
                }
                let edit = edit?;
                st.macros_used += 1;
                Some((edit, is_game, st.cfg.game_delay_ms))
            });
            if let Some((edit, is_game, delay)) = edit_ctx {
                send_edit(&edit, is_game, delay);
            }
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }

        let Some(ch) = vk_to_char(vk, kb.scanCode) else {
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        };

        let result = STATE.with(|s| {
            let mut borrow = s.borrow_mut();
            let st = borrow.as_mut()?;
            let _ = maybe_reload_config(st);
            st.keys_typed += 1;
            let bucket = st.started_at.elapsed().as_secs() / 3;
            if bucket > st.last_bucket {
                let shift = ((bucket - st.last_bucket) as usize).min(20);
                if shift >= 20 {
                    st.activity = [0; 20];
                } else {
                    st.activity.rotate_left(shift);
                    for slot in &mut st.activity[20 - shift..] {
                        *slot = 0;
                    }
                }
                st.last_bucket = bucket;
            }
            st.activity[19] = st.activity[19].saturating_add(1);
            if !st.effective_enabled {
                st.engine.reset();
                return None;
            }
            let is_game = st.current_mode == AppMode::Game;
            let allow_standalone_w = st.cfg.standalone_w && !is_game;
            let edit = if ch.is_alphanumeric()
                || matches!(ch, '^' | '(' | '+' | '\'' | '`' | '?' | '~' | '.')
            {
                st.engine.process_char_ex(ch, &st.cfg, allow_standalone_w)
            } else {
                st.engine.process_boundary_ex(&st.cfg, is_game)
            }?;
            st.transforms += 1;
            Some((edit, is_game, st.cfg.game_delay_ms))
        });

        if let Some((edit, is_game, delay)) = result {
            send_edit(&edit, is_game, delay);
            if edit.consume_key {
                return 1;
            }
        }

        CallNextHookEx(null_mut(), code, wparam, lparam)
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let (enabled, method, modern, auto_sw, game_mode, macro_on) = STATE.with(|s| {
            let borrow = s.borrow();
            let st = borrow.as_ref().unwrap();
            (
                st.cfg.enabled,
                st.cfg.input_method,
                st.cfg.modern_tone,
                st.cfg.auto_switch,
                st.cfg.game_mode,
                st.cfg.macro_enabled,
            )
        });

        let flag = |b: bool| if b { MF_CHECKED } else { MF_UNCHECKED } | MF_STRING;

        let t_open_ui = to_wide("Mở giao diện điều khiển");
        let t_toggle = to_wide("Bật tiếng Việt");
        let t_telex = to_wide("Kiểu gõ: Telex");
        let t_simple_telex = to_wide("Kiểu gõ: Simple Telex (giữ W)");
        let t_vni = to_wide("Kiểu gõ: VNI");
        let t_viqr = to_wide("Kiểu gõ: VIQR");
        let t_modern = to_wide("Đặt dấu kiểu mới (oà, uý)");
        let t_auto = to_wide("Tự chuyển Anh/Việt theo app");
        let t_game = to_wide("Chế độ Game (FC Online / FIFA)");
        let t_macro = to_wide("Bật gõ tắt (macro)");
        let t_open = to_wide("Mở config.toml");
        let t_reload = to_wide("Tải lại config.toml");
        let t_exit = to_wide("Thoát");

        AppendMenuW(menu, MF_STRING, ID_OPEN_UI, t_open_ui.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, flag(enabled), ID_TOGGLE, t_toggle.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, flag(method == InputMethod::Telex), ID_TELEX, t_telex.as_ptr());
        AppendMenuW(
            menu,
            flag(method == InputMethod::SimpleTelex),
            ID_SIMPLE_TELEX,
            t_simple_telex.as_ptr(),
        );
        AppendMenuW(menu, flag(method == InputMethod::Vni), ID_VNI, t_vni.as_ptr());
        AppendMenuW(menu, flag(method == InputMethod::Viqr), ID_VIQR, t_viqr.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, flag(modern), ID_MODERN_TONE, t_modern.as_ptr());
        AppendMenuW(menu, flag(auto_sw), ID_AUTO_SWITCH, t_auto.as_ptr());
        AppendMenuW(menu, flag(game_mode), ID_GAME_MODE, t_game.as_ptr());
        AppendMenuW(menu, flag(macro_on), ID_MACRO, t_macro.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_OPEN_CONFIG, t_open.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_RELOAD_CONFIG, t_reload.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_EXIT, t_exit.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_TRAY => {
                let event = lparam as u32;
                if event == WM_LBUTTONUP {
                    handle_ui_action(UiAction::ToggleEnabled);
                } else if event == WM_LBUTTONDBLCLK {
                    let ui_hwnd = STATE.with(|s| {
                        s.borrow().as_ref().map(|st| st.ui_hwnd).unwrap_or(null_mut())
                    });
                    ui::show_and_focus(ui_hwnd);
                } else if event == WM_RBUTTONUP {
                    show_tray_menu(hwnd);
                }
                0
            }
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                match id {
                    ID_OPEN_UI => {
                        let ui_hwnd = STATE.with(|s| {
                            s.borrow().as_ref().map(|st| st.ui_hwnd).unwrap_or(null_mut())
                        });
                        ui::show_and_focus(ui_hwnd);
                    }
                    ID_TOGGLE => handle_ui_action(UiAction::ToggleEnabled),
                    ID_TELEX => handle_ui_action(UiAction::SetMethod(InputMethod::Telex)),
                    ID_SIMPLE_TELEX => {
                        handle_ui_action(UiAction::SetMethod(InputMethod::SimpleTelex))
                    }
                    ID_VNI => handle_ui_action(UiAction::SetMethod(InputMethod::Vni)),
                    ID_VIQR => handle_ui_action(UiAction::SetMethod(InputMethod::Viqr)),
                    ID_MODERN_TONE => handle_ui_action(UiAction::ToggleModernTone),
                    ID_AUTO_SWITCH => handle_ui_action(UiAction::ToggleAutoSwitch),
                    ID_GAME_MODE => handle_ui_action(UiAction::ToggleGameMode),
                    ID_MACRO => handle_ui_action(UiAction::ToggleMacro),
                    ID_OPEN_CONFIG => handle_ui_action(UiAction::OpenConfig),
                    ID_RELOAD_CONFIG => handle_ui_action(UiAction::ReloadConfig),
                    ID_EXIT => PostQuitMessage(0),
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
