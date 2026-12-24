//! Foreground window inspection, keyboard layout switching, caret positioning,
//! fullscreen game detection, and background UI Automation password-field detection.

#![cfg(windows)]

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

pub type Hwnd = *mut c_void;
pub type Hkl = isize;

const WM_INPUTLANGCHANGEREQUEST: u32 = 0x0050;
const EM_GETPASSWORDCHAR: u32 = 0x00D2;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const MONITOR_DEFAULTTONEAREST: u32 = 2;

const LOCALE_SISO639LANGNAME: u32 = 0x0059;
const LOCALE_SLOCALIZEDLANGUAGENAME: u32 = 0x006F;

const LANG_RUSSIAN: u16 = 0x0419;
const LANG_ENGLISH_US: u16 = 0x0409;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
struct GuiThreadInfo {
    cb_size: u32,
    flags: u32,
    hwnd_active: Hwnd,
    hwnd_focus: Hwnd,
    hwnd_capture: Hwnd,
    hwnd_menu_owner: Hwnd,
    hwnd_move_size: Hwnd,
    hwnd_caret: Hwnd,
    rc_caret: Rect,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
    fn GetGUIThreadInfo(id_thread: u32, pgui: *mut GuiThreadInfo) -> i32;
    fn GetKeyboardLayout(id_thread: u32) -> Hkl;
    fn GetKeyboardLayoutList(n_buff: i32, lp_list: *mut Hkl) -> i32;
    fn ToUnicodeEx(
        w_virt_key: u32,
        w_scan_code: u32,
        lp_key_state: *const u8,
        pwsz_buff: *mut u16,
        cch_buff: i32,
        w_flags: u32,
        dwhkl: Hkl,
    ) -> i32;
    fn PostMessageW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SendMessageTimeoutW(
        hwnd: Hwnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
        fu_flags: u32,
        u_timeout: u32,
        lpdw_result: *mut usize,
    ) -> isize;
    fn ClientToScreen(hwnd: Hwnd, lp_point: *mut Point) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
    fn MonitorFromWindow(hwnd: Hwnd, dw_flags: u32) -> *mut c_void;
    fn GetMonitorInfoW(h_monitor: *mut c_void, lpmi: *mut MonitorInfo) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
    fn QueryFullProcessImageNameW(
        h_process: *mut c_void,
        dw_flags: u32,
        lp_exe_name: *mut u16,
        lpdw_size: *mut u32,
    ) -> i32;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn GetLocaleInfoW(locale: u32, lc_type: u32, lp_lc_data: *mut u16, cch_data: i32) -> i32;
}

pub fn is_sensitive_process(proc_name: &str) -> bool {
    let lower = proc_name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "keepassxc.exe"
            | "keepass.exe"
            | "bitwarden.exe"
            | "1password.exe"
            | "enpass.exe"
            | "dashlane.exe"
            | "lastpass.exe"
            | "mstsc.exe"
            | "vmconnect.exe"
            | "vmware.exe"
            | "virtualboxvm.exe"
            | "anydesk.exe"
            | "rustdesk.exe"
            | "teamviewer.exe"
    )
}

pub fn foreground_process_name() -> String {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return String::new();
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(fg, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let proc_h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc_h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc_h, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(proc_h);
        if ok == 0 || size == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

pub fn is_foreground_fullscreen_game(proc_name: &str) -> bool {
    let lower = proc_name.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "" | "explorer.exe"
            | "shellexperiencehost.exe"
            | "searchhost.exe"
            | "applicationframehost.exe"
            | "chrome.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "yandex.exe"
            | "browser.exe"
            | "code.exe"
            | "antigravity.exe"
            | "antigravity ide.exe"
            | "windowsterminal.exe"
            | "wt.exe"
            | "telegram.exe"
    ) {
        return false;
    }

    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut wr = Rect::default();
        if GetWindowRect(fg, &mut wr) == 0 {
            return false;
        }
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return false;
        }
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect::default(),
            rc_work: Rect::default(),
            dw_flags: 0,
        };
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rc_monitor;
        wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
    }
}

pub fn is_win32_password_edit() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let tid = GetWindowThreadProcessId(fg, null_mut());
        if tid == 0 {
            return false;
        }
        let mut gti = GuiThreadInfo {
            cb_size: std::mem::size_of::<GuiThreadInfo>() as u32,
            flags: 0,
            hwnd_active: null_mut(),
            hwnd_focus: null_mut(),
            hwnd_capture: null_mut(),
            hwnd_menu_owner: null_mut(),
            hwnd_move_size: null_mut(),
            hwnd_caret: null_mut(),
            rc_caret: Rect::default(),
        };
        if GetGUIThreadInfo(tid, &mut gti) == 0 || gti.hwnd_focus.is_null() {
            return false;
        }
        let mut ch: usize = 0;
        let sent = SendMessageTimeoutW(
            gti.hwnd_focus,
            EM_GETPASSWORDCHAR,
            0,
            0,
            SMTO_ABORTIFHUNG,
            25,
            &mut ch,
        );
        sent != 0 && ch != 0
    }
}

pub fn active_layout_hkl() -> Hkl {
    unsafe {
        let mut gti = GuiThreadInfo {
            cb_size: std::mem::size_of::<GuiThreadInfo>() as u32,
            flags: 0,
            hwnd_active: null_mut(),
            hwnd_focus: null_mut(),
            hwnd_capture: null_mut(),
            hwnd_menu_owner: null_mut(),
            hwnd_move_size: null_mut(),
            hwnd_caret: null_mut(),
            rc_caret: Rect::default(),
        };
        let tid = if GetGUIThreadInfo(0, &mut gti) != 0 && !gti.hwnd_focus.is_null() {
            GetWindowThreadProcessId(gti.hwnd_focus, null_mut())
        } else {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, null_mut())
            }
        };
        GetKeyboardLayout(tid)
    }
}

pub fn installed_layouts() -> Vec<Hkl> {
    unsafe {
        let count = GetKeyboardLayoutList(0, null_mut());
        if count <= 0 || count > 64 {
            return Vec::new();
        }
        let mut list = vec![0isize; count as usize];
        let got = GetKeyboardLayoutList(count, list.as_mut_ptr());
        list.truncate(got.max(0) as usize);
        list
    }
}

pub fn next_layout_hkl(current: Hkl) -> Option<Hkl> {
    let list = installed_layouts();
    if list.len() < 2 {
        return None;
    }
    let cur_lang = (current as usize) & 0xFFFF;
    if let Some(pos) = list.iter().position(|&h| ((h as usize) & 0xFFFF) == cur_lang) {
        return Some(list[(pos + 1) % list.len()]);
    }
    list.first().copied()
}

pub fn is_hkl_ru(hkl: Hkl) -> bool {
    ((hkl as usize) & 0x03FF) as u16 == 0x0019
}

pub fn is_hkl_en(hkl: Hkl) -> bool {
    ((hkl as usize) & 0x03FF) as u16 == 0x0009
}

pub fn is_ru_en_pair_only() -> bool {
    let list = installed_layouts();
    list.len() == 2
        && list.iter().any(|&h| is_hkl_ru(h))
        && list.iter().any(|&h| is_hkl_en(h))
}

/// Returns uppercase 2-letter ISO 639-1 code for a Windows HKL (e.g. "RU", "EN", "DE", "UK").
pub fn layout_lang_code(hkl: Hkl) -> String {
    let lcid = ((hkl as usize) & 0xFFFF) as u32;
    if lcid == 0 {
        return "EN".to_string();
    }
    unsafe {
        let mut buf = [0u16; 16];
        let len = GetLocaleInfoW(lcid, LOCALE_SISO639LANGNAME, buf.as_mut_ptr(), buf.len() as i32);
        if len > 1 {
            let s = String::from_utf16_lossy(&buf[..(len - 1) as usize]);
            let up = s.trim().to_ascii_uppercase();
            if !up.is_empty() {
                return up.chars().take(2).collect();
            }
        }
    }
    if is_hkl_ru(hkl) {
        "RU".to_string()
    } else {
        "EN".to_string()
    }
}

/// Returns localized display name for a Windows HKL (falls back to ISO code).
pub fn layout_display_name(hkl: Hkl) -> String {
    let lcid = ((hkl as usize) & 0xFFFF) as u32;
    let code = layout_lang_code(hkl);
    if lcid != 0 {
        unsafe {
            let mut buf = [0u16; 64];
            let len = GetLocaleInfoW(
                lcid,
                LOCALE_SLOCALIZEDLANGUAGENAME,
                buf.as_mut_ptr(),
                buf.len() as i32,
            );
            if len > 1 {
                let s = String::from_utf16_lossy(&buf[..(len - 1) as usize]);
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return format!("{code} — {trimmed}");
                }
            }
        }
    }
    code
}

/// Translates a physical keystroke (`vk`, `scan`, `shift`, `caps`) into a character in `target_hkl`.
pub fn translate_key_for_hkl(
    vk: u16,
    scan: u16,
    shift: bool,
    caps: bool,
    target_hkl: Hkl,
) -> Option<char> {
    if target_hkl == 0 {
        return None;
    }
    let mut state = [0u8; 256];
    if shift {
        state[0x10] = 0x80; // VK_SHIFT
    }
    if caps {
        state[0x14] = 0x01; // VK_CAPITAL
    }
    let mut out = [0u16; 8];
    // Flag 0x04 = do not alter dead-key keyboard state (Windows 10 1607+)
    let ret = unsafe {
        ToUnicodeEx(
            vk as u32,
            scan as u32,
            state.as_ptr(),
            out.as_mut_ptr(),
            out.len() as i32,
            0x04,
            target_hkl,
        )
    };
    if ret == 1 {
        let ch = char::from_u32(out[0] as u32)?;
        if !ch.is_control() {
            return Some(ch);
        }
    }
    None
}

pub fn is_current_layout_ru() -> bool {
    is_hkl_ru(active_layout_hkl())
}

pub fn switch_to_hkl(target_hkl: Hkl) -> bool {
    if target_hkl == 0 {
        return false;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut gti = GuiThreadInfo {
            cb_size: std::mem::size_of::<GuiThreadInfo>() as u32,
            flags: 0,
            hwnd_active: null_mut(),
            hwnd_focus: null_mut(),
            hwnd_capture: null_mut(),
            hwnd_menu_owner: null_mut(),
            hwnd_move_size: null_mut(),
            hwnd_caret: null_mut(),
            rc_caret: Rect::default(),
        };
        if GetGUIThreadInfo(0, &mut gti) != 0 {
            if !gti.hwnd_focus.is_null() {
                PostMessageW(gti.hwnd_focus, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl);
            }
            if !gti.hwnd_active.is_null()
                && gti.hwnd_active != gti.hwnd_focus
                && gti.hwnd_active != fg
            {
                PostMessageW(gti.hwnd_active, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl);
            }
        }
        PostMessageW(fg, WM_INPUTLANGCHANGEREQUEST, 0, target_hkl);
        true
    }
}

pub fn switch_active_layout(to_ru: bool) -> bool {
    let target_primary: u16 = if to_ru { 0x0019 } else { 0x0009 };
    let preferred_full: u16 = if to_ru { LANG_RUSSIAN } else { LANG_ENGLISH_US };
    let list = installed_layouts();
    let hkl = list
        .iter()
        .copied()
        .find(|&h| ((h as usize) & 0xFFFF) as u16 == preferred_full)
        .or_else(|| {
            list.iter()
                .copied()
                .find(|&h| ((h as usize) & 0x03FF) as u16 == target_primary)
        });
    if let Some(target_hkl) = hkl {
        return switch_to_hkl(target_hkl);
    }
    false
}

/// Returns screen coordinates near the active text caret, falling back to cursor position.
pub fn get_caret_screen_pos() -> (i32, i32) {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.is_null() {
            let tid = GetWindowThreadProcessId(fg, null_mut());
            if tid != 0 {
                let mut gti = GuiThreadInfo {
                    cb_size: std::mem::size_of::<GuiThreadInfo>() as u32,
                    flags: 0,
                    hwnd_active: null_mut(),
                    hwnd_focus: null_mut(),
                    hwnd_capture: null_mut(),
                    hwnd_menu_owner: null_mut(),
                    hwnd_move_size: null_mut(),
                    hwnd_caret: null_mut(),
                    rc_caret: Rect::default(),
                };
                if GetGUIThreadInfo(tid, &mut gti) != 0 && !gti.hwnd_caret.is_null() {
                    let mut pt = Point {
                        x: gti.rc_caret.left,
                        y: gti.rc_caret.top,
                    };
                    if ClientToScreen(gti.hwnd_caret, &mut pt) != 0 && (pt.x != 0 || pt.y != 0) {
                        return (pt.x + 8, pt.y - 26);
                    }
                }
            }
        }
        let mut cur = Point::default();
        GetCursorPos(&mut cur);
        (cur.x + 12, cur.y - 28)
    }
}

// === Background COM UI Automation Password & Privacy Detector ===

mod uia {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const COINIT_MULTITHREADED: u32 = 0x0;
    const RPC_E_CHANGED_MODE: i32 = -2147417850; // 0x80010106
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const UIA_IS_PASSWORD_PROPERTY_ID: i32 = 30019;
    const VT_BOOL: u16 = 11;

    #[repr(C)]
    pub struct Guid {
        pub data1: u32,
        pub data2: u16,
        pub data3: u16,
        pub data4: [u8; 8],
    }

    const CLSID_CUI_AUTOMATION: Guid = Guid {
        data1: 0xFF48_DBA4,
        data2: 0x60EF,
        data3: 0x4201,
        data4: [0xAA, 0x87, 0x54, 0x10, 0x3E, 0xEF, 0x59, 0x4E],
    };

    const IID_IUI_AUTOMATION: Guid = Guid {
        data1: 0x30CB_E57D,
        data2: 0xD9D0,
        data3: 0x452A,
        data4: [0xAB, 0x13, 0x7A, 0xC5, 0xAC, 0x48, 0x25, 0xEE],
    };

    #[repr(C)]
    struct VariantRaw {
        vt: u16,
        w_reserved1: u16,
        w_reserved2: u16,
        w_reserved3: u16,
        val: usize,
        #[cfg(target_pointer_width = "64")]
        _pad: usize,
    }

    impl Default for VariantRaw {
        fn default() -> Self {
            Self {
                vt: 0,
                w_reserved1: 0,
                w_reserved2: 0,
                w_reserved3: 0,
                val: 0,
                #[cfg(target_pointer_width = "64")]
                _pad: 0,
            }
        }
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "oleaut32")]
    extern "system" {
        fn VariantClear(pvarg: *mut VariantRaw) -> i32;
    }

    struct ComObj(*mut c_void);

    impl ComObj {
        unsafe fn vtbl(&self) -> *const *const c_void {
            *(self.0 as *const *const *const c_void)
        }
    }

    impl Drop for ComObj {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let release: extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(*self.vtbl().add(2));
                    release(self.0);
                }
            }
        }
    }

    pub struct UiaChecker {
        uia: Option<ComObj>,
        should_uninit: bool,
    }

    impl UiaChecker {
        pub fn new() -> Self {
            unsafe {
                let hr_init = CoInitializeEx(null_mut(), COINIT_MULTITHREADED);
                let should_uninit = hr_init == 0 || hr_init == 1;
                if hr_init < 0 && hr_init != RPC_E_CHANGED_MODE {
                    return Self {
                        uia: None,
                        should_uninit: false,
                    };
                }
                let mut uia_raw: *mut c_void = null_mut();
                let hr = CoCreateInstance(
                    &CLSID_CUI_AUTOMATION,
                    null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_IUI_AUTOMATION,
                    &mut uia_raw,
                );
                let uia = if hr >= 0 && !uia_raw.is_null() {
                    Some(ComObj(uia_raw))
                } else {
                    None
                };
                Self { uia, should_uninit }
            }
        }

        pub fn is_focused_password(&self) -> bool {
            let Some(ref uia) = self.uia else {
                return false;
            };
            unsafe {
                // IUIAutomation::GetFocusedElement [slot 8]
                let get_focused: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                    std::mem::transmute(*uia.vtbl().add(8));
                let mut el_raw: *mut c_void = null_mut();
                if get_focused(uia.0, &mut el_raw) < 0 || el_raw.is_null() {
                    return false;
                }
                let el = ComObj(el_raw);

                // IUIAutomationElement::GetCurrentPropertyValue [slot 10]
                let get_prop: extern "system" fn(*mut c_void, i32, *mut VariantRaw) -> i32 =
                    std::mem::transmute(*el.vtbl().add(10));
                let mut var = VariantRaw::default();
                let hr = get_prop(el.0, UIA_IS_PASSWORD_PROPERTY_ID, &mut var);
                let is_pw = hr >= 0 && var.vt == VT_BOOL && (var.val as u16) != 0;
                VariantClear(&mut var);
                is_pw
            }
        }
    }

    impl Drop for UiaChecker {
        fn drop(&mut self) {
            self.uia.take();
            if self.should_uninit {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
}

/// Shared privacy/context state updated on a background worker thread so the LL keyboard hook
/// reads only lock-free `AtomicBool` flags (< 0.01 ms).
pub struct ContextMonitor {
    pub privacy_paused: AtomicBool,
    pub dev_shield_active: AtomicBool,
    pub dev_shield_enabled: AtomicBool,
    pub privacy_enabled: AtomicBool,
    pub pause_in_games: AtomicBool,
    wake_lock: Mutex<u64>,
    wake_cvar: Condvar,
}

impl ContextMonitor {
    pub fn new(dev_shield_enabled: bool, privacy_enabled: bool, pause_in_games: bool) -> Arc<Self> {
        let m = Arc::new(Self {
            privacy_paused: AtomicBool::new(false),
            dev_shield_active: AtomicBool::new(false),
            dev_shield_enabled: AtomicBool::new(dev_shield_enabled),
            privacy_enabled: AtomicBool::new(privacy_enabled),
            pause_in_games: AtomicBool::new(pause_in_games),
            wake_lock: Mutex::new(0),
            wake_cvar: Condvar::new(),
        });
        let worker = Arc::clone(&m);
        thread::spawn(move || worker.run_worker());
        m
    }

    pub fn notify_focus_changed(&self) {
        if let Ok(mut g) = self.wake_lock.lock() {
            *g = g.wrapping_add(1);
            self.wake_cvar.notify_one();
        }
    }

    fn run_worker(&self) {
        let checker = uia::UiaChecker::new();
        let mut last_seq = 0u64;
        loop {
            let proc_name = foreground_process_name();

            let shield = self.dev_shield_enabled.load(Ordering::Relaxed)
                && crate::ngram::is_code_only_process(&proc_name);
            self.dev_shield_active.store(shield, Ordering::Relaxed);

            let priv_on = self.privacy_enabled.load(Ordering::Relaxed);
            let games_on = self.pause_in_games.load(Ordering::Relaxed);
            let is_priv = if priv_on {
                is_sensitive_process(&proc_name)
                    || (games_on && is_foreground_fullscreen_game(&proc_name))
                    || is_win32_password_edit()
                    || checker.is_focused_password()
            } else {
                false
            };
            self.privacy_paused.store(is_priv, Ordering::Relaxed);

            let guard = self.wake_lock.lock().unwrap_or_else(|e| e.into_inner());
            if *guard == last_seq {
                let (after, _) = self
                    .wake_cvar
                    .wait_timeout(guard, std::time::Duration::from_millis(450))
                    .unwrap_or_else(|e| e.into_inner());
                last_seq = *after;
            } else {
                last_seq = *guard;
            }
        }
    }
}
