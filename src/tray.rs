//! Native Win32 system tray, RU/EN flag icons, self-healing single-instance guard,
//! TaskbarCreated recovery, WinEvent focus tracking, Punto-style snippet menu,
//! and TempoHUD Frosted Glass flyout window.

#![cfg(windows)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::autostart::{
    is_autostart_enabled, is_elevated_task_enabled, set_autostart_enabled, set_elevated_task_enabled,
};
use crate::config::{
    config_file_path, exceptions_file_path, load_config_from, load_exceptions_from,
    save_config_to, save_exceptions_to, AppConfig,
};
use crate::editor::{
    open_editor_window, process_editor_message, refresh_editor_if_open, EditorCallbacks,
};
use crate::flyout_ui::{
    compute_layout, hit_test, render_flyout_to_canvas, ControlId, FlyoutViewModel, ToggleId,
    FLYOUT_WIDTH,
};
use crate::focus::{
    active_layout_hkl, get_caret_screen_pos, installed_layouts, is_current_layout_ru, is_hkl_ru,
    layout_display_name, layout_lang_code, switch_active_layout, switch_to_hkl, ContextMonitor,
};
use crate::glass::{apply_frosted_backdrop, Rect};
use crate::hook::{
    install_hooks, with_hook_runtime, InstalledHooks, WM_APP_AUTO_CONVERT, WM_APP_CONVERT_SELECTION,
    WM_APP_CONVERT_WORD, WM_APP_EXPAND_SNIPPET, WM_APP_FIX_CAPS, WM_APP_HOTKEY_RECORDED,
    WM_APP_TRANSLIT_SELECTION,
};
use crate::hotkeys::{HotkeyBinding, HotkeyConfig, HotkeySlot};
use crate::hud::{create_caret_hud_window, play_tactile_cue, show_caret_badge, show_caret_badge_code};
use crate::i18n::{strings, Lang};
use crate::icon::{create_layout_flag_icon, create_tray_icon, TrayIconKind};
use crate::injector::{
    convert_selection, expand_snippet, replay_shift_tab, replace_last_word, SelectionMode,
};
use crate::snippets::{
    default_punto_replace_dat_path, format_menu_preview, load_snippets_from, merge_snippets,
    parse_cursor_macro, parse_punto_replace_dat, save_snippets_to, snippets_file_path, Snippet,
};
use crate::updater::{
    check_latest_release_manual, download_and_spawn_replace_manual, UpdateState,
};

pub const TRAY_WINDOW_CLASS: &str = "KeyFlipTrayWindowClass";
pub const FLYOUT_WINDOW_CLASS: &str = "KeyFlipFlyoutClass";
const GITHUB_REPO_URL: &str = "https://github.com/88888x88888x88888-ops/keyflip";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\KeyFlipSingleInstance";
const PING_ACK_MAGIC: isize = 0x4B46_AC41;

const WM_APP_TRAY: u32 = 0x8000 + 1;
const WM_APP_WAKEUP: u32 = 0x8000 + 2;
const WM_APP_PING: u32 = 0x8000 + 3;
const WM_APP_DESKTOP_HASH: u32 = 0x8000 + 4;
const WM_APP_UPDATE_DONE: u32 = 0x8000 + 5;

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_KEYDOWN: u32 = 0x0100;
const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_APMSUSPEND: usize = 0x0004;
const PBT_APMRESUMESUSPEND: usize = 0x0007;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

const WA_INACTIVE: usize = 0;
const VK_ESCAPE: usize = 0x1B;
const IDC_ARROW: usize = 32512;

const IDM_OPEN: usize = 1001;
const IDM_PAUSE: usize = 1002;
const IDM_ABOUT: usize = 1003;
const IDM_EXIT: usize = 1004;
const IDM_LAYOUT_RU: usize = 1005;
const IDM_LAYOUT_EN: usize = 1006;
const IDM_TOGGLE_AUTO: usize = 1007;
const IDM_TOGGLE_SNIPPETS: usize = 1008;
const IDM_IMPORT_PUNTO: usize = 1009;
const IDM_EDITOR: usize = 1010;
const IDM_LAYOUT_BASE: usize = 1500;
const MAX_MENU_LAYOUTS: usize = 24;
const IDM_SNIPPET_BASE: usize = 2000;
const MAX_MENU_SNIPPETS: usize = 45;

const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const HWND_TOPMOST: *mut c_void = -1isize as *mut c_void;

const MF_STRING: u32 = 0x0000_0000;
const MF_CHECKED: u32 = 0x0000_0008;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTALIGN: u32 = 0x0008;
const TPM_BOTTOMALIGN: u32 = 0x0020;

const SPI_GETWORKAREA: u32 = 0x0030;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const ERROR_ALREADY_EXISTS: u32 = 183;
const UOI_NAME: u32 = 2;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const PROCESS_TERMINATE: u32 = 0x0001;

const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_OBJECT_FOCUS: u32 = 0x8005;
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;

const POLL_TIMER_ID: usize = 7;
const SINGLE_CLICK_TIMER_ID: usize = 8;

type Hwnd = *mut c_void;
type Hicon = *mut c_void;
type Hmenu = *mut c_void;
type Hdc = *mut c_void;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: *mut c_void,
    h_icon: Hicon,
    h_cursor: *mut c_void,
    hbr_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: Hwnd,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: Hicon,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: *mut c_void,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> isize;
    fn PostQuitMessage(n_exit_code: i32);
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
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> Hwnd;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
    fn SetWindowPos(
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn AllowSetForegroundWindow(dw_process_id: u32) -> i32;
    fn BringWindowToTop(hwnd: Hwnd) -> i32;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
    fn LoadCursorW(h_instance: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
    fn DestroyIcon(h_icon: Hicon) -> i32;
    fn CreatePopupMenu() -> Hmenu;
    fn AppendMenuW(h_menu: Hmenu, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    fn TrackPopupMenu(
        h_menu: Hmenu,
        u_flags: u32,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: Hwnd,
        prc_rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(h_menu: Hmenu) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
    fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
    fn SetTimer(hwnd: Hwnd, n_id_event: usize, u_elapse: u32, lp_timer_func: *const c_void) -> usize;
    fn KillTimer(hwnd: Hwnd, u_id_event: usize) -> i32;
    fn GetDoubleClickTime() -> u32;
    fn SetWinEventHook(
        event_min: u32,
        event_max: u32,
        hmod_win_event_proc: *mut c_void,
        pfn_win_event_proc: extern "system" fn(*mut c_void, u32, Hwnd, i32, i32, u32, u32),
        id_process: u32,
        id_thread: u32,
        dw_flags: u32,
    ) -> *mut c_void;
    fn UnhookWinEvent(h_win_event_hook: *mut c_void) -> i32;
    fn GetThreadDesktop(dw_thread_id: u32) -> *mut c_void;
    fn GetUserObjectInformationW(
        h_obj: *mut c_void,
        n_index: i32,
        pv_info: *mut c_void,
        n_length: u32,
        lpn_length_needed: *mut u32,
    ) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
    fn ShellExecuteW(
        hwnd: Hwnd,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    fn CreateMutexW(lp_mutex_attributes: *mut c_void, b_initial_owner: i32, lp_name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn GetCurrentThreadId() -> u32;
    fn GetCurrentProcessId() -> u32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
    fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
    fn TerminateProcess(h_process: *mut c_void, u_exit_code: u32) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_tip(dst: &mut [u16; 128], tip: &str) {
    dst.fill(0);
    for (i, u) in tip.encode_utf16().take(127).enumerate() {
        dst[i] = u;
    }
}

fn open_external_url(url: &str) {
    unsafe {
        let verb = to_wide("open");
        let target = to_wide(url);
        ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), 5);
    }
}

fn current_desktop_hash() -> isize {
    unsafe {
        let desk = GetThreadDesktop(GetCurrentThreadId());
        if desk.is_null() {
            return 0;
        }
        let mut buf = [0u16; 128];
        let mut needed: u32 = 0;
        if GetUserObjectInformationW(
            desk,
            UOI_NAME as i32,
            buf.as_mut_ptr() as *mut c_void,
            (buf.len() * 2) as u32,
            &mut needed,
        ) == 0
        {
            return 0;
        }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &u in &buf {
            if u == 0 {
                break;
            }
            h ^= u as u64;
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
        (h as isize) & 0x7FFF_FFFF
    }
}

fn terminate_stale_instances() {
    unsafe {
        let my_pid = GetCurrentProcessId();
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == (-1isize as *mut c_void) {
            return;
        }
        let mut pe: ProcessEntry32W = std::mem::zeroed();
        pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                if pe.th32_process_id != 0 && pe.th32_process_id != my_pid {
                    let len = pe.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(0);
                    let name = String::from_utf16_lossy(&pe.sz_exe_file[..len]);
                    if name.eq_ignore_ascii_case("keyflip.exe") {
                        let proc_h = OpenProcess(PROCESS_TERMINATE, 0, pe.th32_process_id);
                        if !proc_h.is_null() {
                            TerminateProcess(proc_h, 1);
                            CloseHandle(proc_h);
                        }
                    }
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
}

pub struct InstanceGuard(*mut c_void);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn acquire_single_instance() -> Option<InstanceGuard> {
    unsafe {
        let name = to_wide(SINGLE_INSTANCE_MUTEX);
        let h = CreateMutexW(null_mut(), 0, name.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return Some(InstanceGuard(h));
        }

        let cls = to_wide(TRAY_WINDOW_CLASS);
        let existing = FindWindowW(cls.as_ptr(), null());
        if !existing.is_null() {
            let mut ack: usize = 0;
            let ok = SendMessageTimeoutW(existing, WM_APP_PING, 0, 0, SMTO_ABORTIFHUNG, 500, &mut ack);
            let mut desk_ack: usize = 0;
            let ok_desk = SendMessageTimeoutW(
                existing,
                WM_APP_DESKTOP_HASH,
                0,
                0,
                SMTO_ABORTIFHUNG,
                500,
                &mut desk_ack,
            );
            let same_desk = ok_desk != 0 && (desk_ack as isize) == current_desktop_hash();
            if ok != 0 && (ack as isize) == PING_ACK_MAGIC && same_desk {
                AllowSetForegroundWindow(0xFFFF_FFFF);
                PostMessageW(existing, WM_APP_WAKEUP, 0, 0);
                CloseHandle(h);
                return None;
            }
        }

        CloseHandle(h);
        terminate_stale_instances();
        thread::sleep(Duration::from_millis(120));

        let retry = CreateMutexW(null_mut(), 0, name.as_ptr());
        if retry.is_null() {
            None
        } else {
            Some(InstanceGuard(retry))
        }
    }
}

struct TrayIcons {
    flag_ru: Hicon,
    flag_ru_paused: Hicon,
    flag_en: Hicon,
    flag_en_paused: Hicon,
    sigil: Hicon,
    sigil_paused: Hicon,
    flags_cache: Mutex<HashMap<(String, bool), Hicon>>,
}

impl TrayIcons {
    fn create_all() -> Self {
        Self {
            flag_ru: create_tray_icon(TrayIconKind::FlagRu, false),
            flag_ru_paused: create_tray_icon(TrayIconKind::FlagRu, true),
            flag_en: create_tray_icon(TrayIconKind::FlagEn, false),
            flag_en_paused: create_tray_icon(TrayIconKind::FlagEn, true),
            sigil: create_tray_icon(TrayIconKind::Sigil, false),
            sigil_paused: create_tray_icon(TrayIconKind::Sigil, true),
            flags_cache: Mutex::new(HashMap::new()),
        }
    }

    fn pick_code(&self, code: &str, paused: bool, use_flags: bool) -> Hicon {
        if !use_flags {
            return if paused { self.sigil_paused } else { self.sigil };
        }
        let up = code.to_ascii_uppercase();
        if up == "RU" {
            return if paused { self.flag_ru_paused } else { self.flag_ru };
        }
        if up == "EN" {
            return if paused { self.flag_en_paused } else { self.flag_en };
        }
        let key = (up.clone(), paused);
        let mut cache = self.flags_cache.lock().unwrap();
        if let Some(&h) = cache.get(&key) {
            return h;
        }
        let h = create_layout_flag_icon(&up, paused);
        cache.insert(key, h);
        h
    }

    fn destroy_all(&self) {
        unsafe {
            for h in [
                self.flag_ru,
                self.flag_ru_paused,
                self.flag_en,
                self.flag_en_paused,
                self.sigil,
                self.sigil_paused,
            ] {
                if !h.is_null() {
                    DestroyIcon(h);
                }
            }
            let mut cache = self.flags_cache.lock().unwrap();
            for (_, h) in cache.drain() {
                if !h.is_null() {
                    DestroyIcon(h);
                }
            }
        }
    }
}

struct AppState {
    config: Mutex<AppConfig>,
    config_path: Option<PathBuf>,
    exceptions: Arc<Mutex<HashSet<String>>>,
    exceptions_path: Option<PathBuf>,
    snippets: Arc<Mutex<Vec<Snippet>>>,
    snippets_path: Option<PathBuf>,
    last_snippets_mtime: Mutex<Option<SystemTime>>,
    app_paused: Arc<AtomicBool>,
    double_shift: Arc<AtomicBool>,
    auto_switch: Arc<AtomicBool>,
    snippets_enabled: Arc<AtomicBool>,
    snippets_in_passwords: Arc<AtomicBool>,
    tray_flag_icons: AtomicBool,
    caret_hud_enabled: AtomicBool,
    sound_enabled: AtomicBool,
    ctx_monitor: Arc<ContextMonitor>,
    lang: Mutex<Lang>,
    about_open: AtomicBool,
    autostart: AtomicBool,
    elevated_task: AtomicBool,
    import_notice: Mutex<Option<String>>,
    last_undone_token: Mutex<Option<String>>,
    update_state: Mutex<UpdateState>,
    hotkeys: Arc<Mutex<HotkeyConfig>>,
    recording_slot: Arc<Mutex<Option<HotkeySlot>>>,
    last_recorded: Arc<Mutex<Option<(HotkeySlot, Option<HotkeyBinding>)>>>,
    hovered: Mutex<Option<ControlId>>,
    tray_hwnd: Mutex<Hwnd>,
    flyout_hwnd: Mutex<Hwnd>,
    caret_hud_hwnd: Mutex<Hwnd>,
    menu_target_hwnd: AtomicUsize,
    icons: TrayIcons,
    taskbar_created_msg: Mutex<u32>,
    last_priv_ui: AtomicBool,
    last_tray_state: Mutex<(String, bool, bool)>,
    last_fg_hwnd: AtomicUsize,
    poll_ticks: AtomicUsize,
    last_timer_tick: Mutex<Instant>,
    ignore_next_tray_lbuttonup: AtomicBool,
}

thread_local! {
    static LIVE_HOOKS: RefCell<Option<InstalledHooks>> = const { RefCell::new(None) };
}

fn recover_hooks_after_resume(app: &AppState) {
    LIVE_HOOKS.with(|cell| {
        if let Some(ref mut hooks) = *cell.borrow_mut() {
            hooks.reinstall();
        }
    });
    app.ctx_monitor.notify_focus_changed();
    app.refresh_tray_icon();
    app.repaint_flyout_if_visible();
}

static APP_PTR: AtomicUsize = AtomicUsize::new(0);

fn get_app() -> Option<&'static AppState> {
    let p = APP_PTR.load(Ordering::Acquire);
    if p == 0 {
        None
    } else {
        Some(unsafe { &*(p as *const AppState) })
    }
}

impl AppState {
    fn snapshot_vm(&self) -> FlyoutViewModel {
        let cfg = self.config.lock().unwrap();
        let lang = *self.lang.lock().unwrap();
        let snip_cnt = self.snippets.lock().map(|s| s.len()).unwrap_or(0);
        FlyoutViewModel {
            lang,
            about_open: self.about_open.load(Ordering::Relaxed),
            app_paused: self.app_paused.load(Ordering::Relaxed),
            privacy_paused: self.ctx_monitor.privacy_paused.load(Ordering::Relaxed),
            dev_shield_active: self.ctx_monitor.dev_shield_active.load(Ordering::Relaxed),
            auto_switch: cfg.auto_switch,
            double_shift: cfg.double_shift_hotkey,
            caret_hud: cfg.caret_hud_enabled,
            dev_shield: cfg.dev_shield_enabled,
            privacy_pause: cfg.privacy_pause_enabled,
            sound_enabled: cfg.sound_enabled,
            snippets_enabled: cfg.snippets_enabled,
            snippets_in_passwords: cfg.snippets_in_passwords,
            tray_flag_icons: cfg.tray_flag_icons,
            autostart: self.autostart.load(Ordering::Relaxed),
            elevated_task: self.elevated_task.load(Ordering::Relaxed),
            snippet_count: snip_cnt,
            import_notice: self.import_notice.lock().unwrap().clone(),
            last_undone_token: self.last_undone_token.lock().unwrap().clone(),
            update_state: self.update_state.lock().unwrap().clone(),
            hotkeys: *self.hotkeys.lock().unwrap(),
            recording_hotkey: *self.recording_slot.lock().unwrap(),
            hovered: *self.hovered.lock().unwrap(),
        }
    }

    fn persist_config(&self) {
        if let Some(ref p) = self.config_path {
            let cfg = self.config.lock().unwrap().clone();
            let _ = save_config_to(p, &cfg);
        }
    }

    fn maybe_reload_snippets(&self) {
        let Some(ref p) = self.snippets_path else {
            return;
        };
        let Ok(meta) = fs::metadata(p) else {
            return;
        };
        let Ok(mtime) = meta.modified() else {
            return;
        };
        let mut last = self.last_snippets_mtime.lock().unwrap();
        if last.as_ref() == Some(&mtime) {
            return;
        }
        *last = Some(mtime);
        drop(last);
        let reloaded = load_snippets_from(p);
        if let Ok(mut guard) = self.snippets.lock() {
            *guard = reloaded;
        }
    }

    fn current_tray_state(&self) -> (String, bool, bool) {
        let code = layout_lang_code(active_layout_hkl());
        let paused = self.app_paused.load(Ordering::Relaxed)
            || self.ctx_monitor.privacy_paused.load(Ordering::Relaxed);
        let flags = self.tray_flag_icons.load(Ordering::Relaxed);
        (code, paused, flags)
    }

    fn refresh_tray_icon(&self) {
        let hwnd = *self.tray_hwnd.lock().unwrap();
        if hwnd.is_null() {
            return;
        }
        let state = self.current_tray_state();
        *self.last_tray_state.lock().unwrap() = state.clone();
        let h_icon = self.icons.pick_code(&state.0, state.1, state.2);
        let lang = *self.lang.lock().unwrap();
        let mut nid: NotifyIconDataW = unsafe { std::mem::zeroed() };
        nid.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_ICON | NIF_TIP;
        nid.h_icon = h_icon;
        copy_tip(&mut nid.sz_tip, strings(lang).tray_tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn sync_tray_icon_if_needed(&self) {
        let next = self.current_tray_state();
        let mut cur = self.last_tray_state.lock().unwrap();
        if *cur != next {
            *cur = next;
            drop(cur);
            self.refresh_tray_icon();
        }
    }

    fn add_tray_icon(&self) {
        let hwnd = *self.tray_hwnd.lock().unwrap();
        if hwnd.is_null() {
            return;
        }
        let state = self.current_tray_state();
        *self.last_tray_state.lock().unwrap() = state.clone();
        let h_icon = self.icons.pick_code(&state.0, state.1, state.2);
        let lang = *self.lang.lock().unwrap();
        let mut nid: NotifyIconDataW = unsafe { std::mem::zeroed() };
        nid.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = hwnd;
        nid.u_id = 1;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_APP_TRAY;
        nid.h_icon = h_icon;
        copy_tip(&mut nid.sz_tip, strings(lang).tray_tip);
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn show_flyout(&self) {
        let fhwnd = *self.flyout_hwnd.lock().unwrap();
        if fhwnd.is_null() {
            return;
        }
        let prev_fg = unsafe { GetForegroundWindow() };
        let thwnd = *self.tray_hwnd.lock().unwrap();
        if !prev_fg.is_null() && prev_fg != fhwnd && prev_fg != thwnd {
            self.menu_target_hwnd.store(prev_fg as usize, Ordering::Relaxed);
        }
        self.maybe_reload_snippets();
        self.autostart.store(is_autostart_enabled(), Ordering::Relaxed);
        self.elevated_task.store(is_elevated_task_enabled(), Ordering::Relaxed);
        let vm = self.snapshot_vm();
        let layout = compute_layout(&vm);
        let fh = layout.height;

        unsafe {
            let mut work = Rect::new(0, 0, 1920, 1040);
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut Rect as *mut c_void, 0);
            let mut pt = Point {
                x: work.right - 20,
                y: work.bottom - 10,
            };
            GetCursorPos(&mut pt);

            let x = (pt.x - FLYOUT_WIDTH / 2).clamp(
                work.left + 8,
                (work.right - FLYOUT_WIDTH - 8).max(work.left + 8),
            );
            let y = (work.bottom - fh - 10).max(work.top + 8);

            AllowSetForegroundWindow(0xFFFF_FFFF);
            SetWindowPos(fhwnd, HWND_TOPMOST, x, y, FLYOUT_WIDTH, fh, SWP_NOACTIVATE);
            ShowWindow(fhwnd, SW_SHOW);
            BringWindowToTop(fhwnd);
            SetForegroundWindow(fhwnd);
            InvalidateRect(fhwnd, null(), 0);
        }
    }

    fn toggle_flyout(&self) {
        let fhwnd = *self.flyout_hwnd.lock().unwrap();
        if fhwnd.is_null() {
            return;
        }
        unsafe {
            if IsWindowVisible(fhwnd) != 0 {
                ShowWindow(fhwnd, SW_HIDE);
            } else {
                self.show_flyout();
            }
        }
    }

    fn repaint_flyout_if_visible(&self) {
        let fhwnd = *self.flyout_hwnd.lock().unwrap();
        if !fhwnd.is_null() {
            unsafe {
                if IsWindowVisible(fhwnd) != 0 {
                    let vm = self.snapshot_vm();
                    let fh = compute_layout(&vm).height;
                    SetWindowPos(
                        fhwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        FLYOUT_WIDTH,
                        fh,
                        SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE,
                    );
                    InvalidateRect(fhwnd, null(), 0);
                }
            }
        }
    }

    fn notify_conversion_feedback(&self, to_ru: bool) {
        if self.caret_hud_enabled.load(Ordering::Relaxed) {
            let (cx, cy) = get_caret_screen_pos();
            let hud = *self.caret_hud_hwnd.lock().unwrap();
            show_caret_badge(hud, cx, cy, to_ru);
        }
        if self.sound_enabled.load(Ordering::Relaxed) {
            play_tactile_cue(to_ru);
        }
    }

    fn notify_conversion_feedback_code(&self, code: &str, use_mint: bool) {
        if self.caret_hud_enabled.load(Ordering::Relaxed) {
            let (cx, cy) = get_caret_screen_pos();
            let hud = *self.caret_hud_hwnd.lock().unwrap();
            show_caret_badge_code(hud, cx, cy, code, use_mint);
        }
        if self.sound_enabled.load(Ordering::Relaxed) {
            play_tactile_cue(use_mint);
        }
    }

    fn import_from_punto(&self) {
        let lang = *self.lang.lock().unwrap();
        let s = strings(lang);
        let Some(dat_path) = default_punto_replace_dat_path() else {
            *self.import_notice.lock().unwrap() = Some(s.snippets_not_found.to_string());
            return;
        };
        let Ok(bytes) = fs::read(&dat_path) else {
            *self.import_notice.lock().unwrap() = Some(s.snippets_not_found.to_string());
            return;
        };
        match parse_punto_replace_dat(&bytes) {
            Ok(imported) => {
                let mut guard = self.snippets.lock().unwrap();
                let count = merge_snippets(&mut guard, imported);
                if let Some(ref p) = self.snippets_path {
                    let _ = save_snippets_to(p, &guard);
                    if let Ok(m) = fs::metadata(p).and_then(|md| md.modified()) {
                        *self.last_snippets_mtime.lock().unwrap() = Some(m);
                    }
                }
                *self.import_notice.lock().unwrap() =
                    Some(format!("{} {count}", s.snippets_imported_prefix));
            }
            Err(_) => {
                *self.import_notice.lock().unwrap() = Some(s.snippets_not_found.to_string());
            }
        }
    }

    fn open_snippets_file(&self) {
        let Some(ref p) = self.snippets_path else {
            return;
        };
        if !p.exists() {
            let guard = self.snippets.lock().unwrap();
            let _ = save_snippets_to(p, &guard);
        }
        open_external_url(&p.to_string_lossy());
    }

    fn open_snippets_editor(&self, start_new: bool) {
        let fhwnd = *self.flyout_hwnd.lock().unwrap();
        if !fhwnd.is_null() {
            unsafe {
                ShowWindow(fhwnd, SW_HIDE);
            }
        }
        self.maybe_reload_snippets();

        fn cb_load() -> Vec<Snippet> {
            get_app()
                .map(|a| a.snippets.lock().unwrap().clone())
                .unwrap_or_default()
        }
        fn cb_lang() -> Lang {
            get_app()
                .map(|a| *a.lang.lock().unwrap())
                .unwrap_or(Lang::Ru)
        }
        fn cb_save(list: Vec<Snippet>) {
            if let Some(app) = get_app() {
                if let Some(ref p) = app.snippets_path {
                    let _ = save_snippets_to(p, &list);
                    if let Ok(m) = fs::metadata(p).and_then(|md| md.modified()) {
                        *app.last_snippets_mtime.lock().unwrap() = Some(m);
                    }
                }
                *app.snippets.lock().unwrap() = list;
                app.repaint_flyout_if_visible();
            }
        }
        fn cb_open_file() {
            if let Some(app) = get_app() {
                app.open_snippets_file();
            }
        }

        open_editor_window(
            start_new,
            self.icons.sigil,
            EditorCallbacks {
                load_snippets: cb_load,
                get_lang: cb_lang,
                save_snippets: cb_save,
                open_file: cb_open_file,
            },
        );
    }

    fn handle_click(&self, ctrl: ControlId) {
        match ctrl {
            ControlId::LangRu => {
                *self.lang.lock().unwrap() = Lang::Ru;
                self.config.lock().unwrap().lang = Some(Lang::Ru);
                self.persist_config();
                self.refresh_tray_icon();
                self.repaint_flyout_if_visible();
                let snips = self.snippets.lock().unwrap().clone();
                refresh_editor_if_open(Lang::Ru, snips);
            }
            ControlId::LangEn => {
                *self.lang.lock().unwrap() = Lang::En;
                self.config.lock().unwrap().lang = Some(Lang::En);
                self.persist_config();
                self.refresh_tray_icon();
                self.repaint_flyout_if_visible();
                let snips = self.snippets.lock().unwrap().clone();
                refresh_editor_if_open(Lang::En, snips);
            }
            ControlId::PauseResume => {
                let next = !self.app_paused.load(Ordering::Relaxed);
                self.app_paused.store(next, Ordering::Relaxed);
                if next {
                    with_hook_runtime(|rt| rt.clear_and_zeroize());
                }
                self.refresh_tray_icon();
                self.repaint_flyout_if_visible();
            }
            ControlId::AddException => {
                if let Some(tok) = self.last_undone_token.lock().unwrap().take() {
                    let lower: String = tok.chars().flat_map(|c| c.to_lowercase()).collect();
                    let mut exc = self.exceptions.lock().unwrap();
                    exc.insert(lower);
                    if let Some(ref p) = self.exceptions_path {
                        let _ = save_exceptions_to(p, &exc);
                    }
                }
                self.repaint_flyout_if_visible();
            }
            ControlId::ImportPunto => {
                self.import_from_punto();
                self.repaint_flyout_if_visible();
                let lang = *self.lang.lock().unwrap();
                let snips = self.snippets.lock().unwrap().clone();
                refresh_editor_if_open(lang, snips);
            }
            ControlId::AddSnippet => {
                self.open_snippets_editor(true);
            }
            ControlId::OpenEditor => {
                let fhwnd = *self.flyout_hwnd.lock().unwrap();
                let thwnd = *self.tray_hwnd.lock().unwrap();
                if !fhwnd.is_null() {
                    unsafe {
                        ShowWindow(fhwnd, SW_HIDE);
                    }
                }
                if !thwnd.is_null() {
                    show_tray_menu(thwnd, self, true);
                }
            }
            ControlId::Toggle(tid) => {
                match tid {
                    ToggleId::AutoSwitch => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.auto_switch = !cfg.auto_switch;
                        self.auto_switch.store(cfg.auto_switch, Ordering::Relaxed);
                    }
                    ToggleId::DoubleShift => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.double_shift_hotkey = !cfg.double_shift_hotkey;
                        self.double_shift.store(cfg.double_shift_hotkey, Ordering::Relaxed);
                    }
                    ToggleId::CaretHud => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.caret_hud_enabled = !cfg.caret_hud_enabled;
                        self.caret_hud_enabled.store(cfg.caret_hud_enabled, Ordering::Relaxed);
                    }
                    ToggleId::DevShield => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.dev_shield_enabled = !cfg.dev_shield_enabled;
                        self.ctx_monitor
                            .dev_shield_enabled
                            .store(cfg.dev_shield_enabled, Ordering::Relaxed);
                        self.ctx_monitor.notify_focus_changed();
                    }
                    ToggleId::PrivacyPause => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.privacy_pause_enabled = !cfg.privacy_pause_enabled;
                        self.ctx_monitor
                            .privacy_enabled
                            .store(cfg.privacy_pause_enabled, Ordering::Relaxed);
                        self.ctx_monitor.notify_focus_changed();
                    }
                    ToggleId::Sound => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.sound_enabled = !cfg.sound_enabled;
                        self.sound_enabled.store(cfg.sound_enabled, Ordering::Relaxed);
                    }
                    ToggleId::Snippets => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.snippets_enabled = !cfg.snippets_enabled;
                        self.snippets_enabled.store(cfg.snippets_enabled, Ordering::Relaxed);
                    }
                    ToggleId::SnippetsInPasswords => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.snippets_in_passwords = !cfg.snippets_in_passwords;
                        self.snippets_in_passwords
                            .store(cfg.snippets_in_passwords, Ordering::Relaxed);
                    }
                    ToggleId::TrayFlags => {
                        let mut cfg = self.config.lock().unwrap();
                        cfg.tray_flag_icons = !cfg.tray_flag_icons;
                        self.tray_flag_icons.store(cfg.tray_flag_icons, Ordering::Relaxed);
                        drop(cfg);
                        self.refresh_tray_icon();
                    }
                    ToggleId::Autostart => {
                        let target = !is_autostart_enabled();
                        if set_autostart_enabled(target).is_ok() {
                            self.autostart.store(target, Ordering::Relaxed);
                        }
                    }
                    ToggleId::ElevatedTask => {
                        let target = !is_elevated_task_enabled();
                        if set_elevated_task_enabled(target).is_ok() {
                            self.elevated_task.store(target, Ordering::Relaxed);
                        }
                    }
                }
                self.persist_config();
                self.repaint_flyout_if_visible();
            }
            ControlId::About => {
                self.about_open.store(true, Ordering::Relaxed);
                self.repaint_flyout_if_visible();
            }
            ControlId::Back => {
                self.about_open.store(false, Ordering::Relaxed);
                self.repaint_flyout_if_visible();
            }
            ControlId::GitHub => {
                open_external_url(GITHUB_REPO_URL);
            }
            ControlId::Update => {
                self.trigger_manual_update();
            }
            ControlId::EditHotkey(slot) => {
                let mut rec = self.recording_slot.lock().unwrap();
                if *rec == Some(slot) {
                    *rec = None;
                } else {
                    *rec = Some(slot);
                }
                drop(rec);
                self.repaint_flyout_if_visible();
            }
            ControlId::ResetHotkeys => {
                let def = HotkeyConfig::default();
                *self.hotkeys.lock().unwrap() = def;
                *self.recording_slot.lock().unwrap() = None;
                self.config.lock().unwrap().hotkeys = def;
                self.persist_config();
                self.repaint_flyout_if_visible();
            }
            ControlId::Exit => unsafe {
                PostQuitMessage(0);
            },
        }
    }

    fn trigger_manual_update(&self) {
        let cur = self.update_state.lock().unwrap().clone();
        let tray_hwnd = *self.tray_hwnd.lock().unwrap() as isize;
        match cur {
            UpdateState::Checking | UpdateState::Downloading => {}
            UpdateState::Available { download_url, .. } => {
                *self.update_state.lock().unwrap() = UpdateState::Downloading;
                self.repaint_flyout_if_visible();
                thread::spawn(move || {
                    let res = download_and_spawn_replace_manual(&download_url);
                    if let Some(app) = get_app() {
                        if res.is_ok() {
                            unsafe {
                                PostMessageW(tray_hwnd as Hwnd, 0x0012 /* WM_QUIT */, 0, 0);
                            }
                        } else {
                            *app.update_state.lock().unwrap() = UpdateState::Error;
                            unsafe {
                                PostMessageW(tray_hwnd as Hwnd, WM_APP_UPDATE_DONE, 0, 0);
                            }
                        }
                    }
                });
            }
            _ => {
                *self.update_state.lock().unwrap() = UpdateState::Checking;
                self.repaint_flyout_if_visible();
                thread::spawn(move || {
                    let next = check_latest_release_manual();
                    if let Some(app) = get_app() {
                        *app.update_state.lock().unwrap() = next;
                        unsafe {
                            PostMessageW(tray_hwnd as Hwnd, WM_APP_UPDATE_DONE, 0, 0);
                        }
                    }
                });
            }
        }
    }
}

extern "system" fn win_event_proc(
    _hook: *mut c_void,
    event: u32,
    _hwnd: Hwnd,
    _id_obj: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _time: u32,
) {
    if let Some(app) = get_app() {
        if event == EVENT_SYSTEM_FOREGROUND {
            let fg = unsafe { GetForegroundWindow() } as usize;
            if fg != 0 && app.last_fg_hwnd.swap(fg, Ordering::Relaxed) != fg {
                with_hook_runtime(|rt| rt.clear_and_zeroize());
            }
        }
        app.ctx_monitor.notify_focus_changed();
        app.sync_tray_icon_if_needed();
    }
}

extern "system" fn tray_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    if let Some(app) = get_app() {
        let tb_msg = *app.taskbar_created_msg.lock().unwrap();
        if tb_msg != 0 && msg == tb_msg {
            app.add_tray_icon();
            return 0;
        }
    }

    match msg {
        WM_APP_PING => return PING_ACK_MAGIC,
        WM_APP_DESKTOP_HASH => return current_desktop_hash(),
        WM_APP_WAKEUP => {
            if let Some(app) = get_app() {
                recover_hooks_after_resume(app);
                app.add_tray_icon();
                app.show_flyout();
            }
            return 0;
        }
        WM_POWERBROADCAST => {
            if let Some(app) = get_app() {
                match w_param {
                    PBT_APMSUSPEND => {
                        with_hook_runtime(|rt| rt.reset_transient_state());
                    }
                    PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => {
                        recover_hooks_after_resume(app);
                    }
                    _ => {}
                }
            }
            return 1;
        }
        WM_APP_UPDATE_DONE => {
            if let Some(app) = get_app() {
                app.repaint_flyout_if_visible();
            }
            return 0;
        }
        WM_APP_HOTKEY_RECORDED => {
            if let Some(app) = get_app() {
                if let Some((slot, binding_opt)) = app.last_recorded.lock().unwrap().take() {
                    if let Some(binding) = binding_opt {
                        app.hotkeys.lock().unwrap().set(slot, binding);
                        app.config.lock().unwrap().hotkeys.set(slot, binding);
                        app.persist_config();
                    }
                }
                app.repaint_flyout_if_visible();
            }
            return 0;
        }
        WM_APP_EXPAND_SNIPPET => {
            if let Some(app) = get_app() {
                let item = with_hook_runtime(|rt| rt.take_pending_snippet()).flatten();
                if let Some((bs, text, left_moves)) = item {
                    expand_snippet(bs, &text, left_moves);
                    if app.sound_enabled.load(Ordering::Relaxed) {
                        play_tactile_cue(true);
                    }
                }
            }
            return 0;
        }
        WM_APP_CONVERT_WORD => {
            if let Some(app) = get_app() {
                let res_opt = with_hook_runtime(|rt| rt.prepare_manual_convert()).flatten();
                if let Some((plan, target_hkl)) = res_opt {
                    replace_last_word(plan.backspace_count, &plan.replacement);
                    if target_hkl != 0 {
                        switch_to_hkl(target_hkl);
                    } else {
                        switch_active_layout(plan.target_is_ru);
                    }
                    app.sync_tray_icon_if_needed();
                    if plan.is_undo {
                        if let Some(tok) = plan.undone_original {
                            *app.last_undone_token.lock().unwrap() = Some(tok);
                            app.repaint_flyout_if_visible();
                        }
                    }
                    if target_hkl != 0 {
                        let code = layout_lang_code(target_hkl);
                        app.notify_conversion_feedback_code(&code, is_hkl_ru(target_hkl));
                    } else {
                        app.notify_conversion_feedback(plan.target_is_ru);
                    }
                }
            }
            return 0;
        }
        WM_APP_CONVERT_SELECTION => {
            if let Some(app) = get_app() {
                let res = convert_selection(hwnd, SelectionMode::ConvertLayout);
                if res.applied {
                    if let Some(target_ru) = res.target_is_ru {
                        switch_active_layout(target_ru);
                        app.sync_tray_icon_if_needed();
                        app.notify_conversion_feedback(target_ru);
                    }
                }
            }
            return 0;
        }
        WM_APP_TRANSLIT_SELECTION => {
            if let Some(app) = get_app() {
                let res = convert_selection(hwnd, SelectionMode::Transliterate);
                if res.applied {
                    switch_active_layout(false);
                    app.sync_tray_icon_if_needed();
                    app.notify_conversion_feedback(false);
                } else {
                    replay_shift_tab();
                }
            }
            return 0;
        }
        WM_APP_FIX_CAPS => {
            let _ = convert_selection(hwnd, SelectionMode::FixCaps);
            return 0;
        }
        WM_APP_AUTO_CONVERT => {
            if let Some(app) = get_app() {
                if let Some((bs, repl, to_ru)) =
                    with_hook_runtime(|rt| rt.take_pending_auto()).flatten()
                {
                    replace_last_word(bs, &repl);
                    switch_active_layout(to_ru);
                    app.sync_tray_icon_if_needed();
                    app.notify_conversion_feedback(to_ru);
                }
            }
            return 0;
        }
        WM_TIMER if w_param == POLL_TIMER_ID => {
            if let Some(app) = get_app() {
                // Detect sleep/hibernation even when WM_POWERBROADCAST is missed (e.g. Modern Standby)
                let now = Instant::now();
                let woke_from_sleep = {
                    let mut last = app.last_timer_tick.lock().unwrap();
                    let gap = now.duration_since(*last);
                    *last = now;
                    gap > Duration::from_secs(4)
                };
                if woke_from_sleep {
                    recover_hooks_after_resume(app);
                }

                app.sync_tray_icon_if_needed();
                let cur_priv = app.ctx_monitor.privacy_paused.load(Ordering::Relaxed);
                if app.last_priv_ui.swap(cur_priv, Ordering::Relaxed) != cur_priv {
                    app.refresh_tray_icon();
                    app.repaint_flyout_if_visible();
                }
                let tick = app.poll_ticks.fetch_add(1, Ordering::Relaxed);
                if tick % 16 == 0 {
                    app.maybe_reload_snippets();
                }
            }
            return 0;
        }
        WM_TIMER if w_param == SINGLE_CLICK_TIMER_ID => {
            unsafe {
                KillTimer(hwnd, SINGLE_CLICK_TIMER_ID);
            }
            if let Some(app) = get_app() {
                show_tray_menu(hwnd, app, true);
            }
            return 0;
        }
        WM_APP_TRAY => {
            let ev = (l_param as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP {
                if let Some(app) = get_app() {
                    if app.ignore_next_tray_lbuttonup.swap(false, Ordering::Relaxed) {
                        return 0;
                    }
                    let prev_fg = unsafe { GetForegroundWindow() };
                    let fhwnd = *app.flyout_hwnd.lock().unwrap();
                    if !prev_fg.is_null() && prev_fg != hwnd && prev_fg != fhwnd {
                        app.menu_target_hwnd.store(prev_fg as usize, Ordering::Relaxed);
                    }
                    unsafe {
                        let delay = GetDoubleClickTime().clamp(180, 320);
                        SetTimer(hwnd, SINGLE_CLICK_TIMER_ID, delay, null());
                    }
                }
            } else if ev == WM_LBUTTONDBLCLK {
                unsafe {
                    KillTimer(hwnd, SINGLE_CLICK_TIMER_ID);
                }
                if let Some(app) = get_app() {
                    app.ignore_next_tray_lbuttonup.store(true, Ordering::Relaxed);
                    app.toggle_flyout();
                }
            } else if ev == WM_RBUTTONUP {
                unsafe {
                    KillTimer(hwnd, SINGLE_CLICK_TIMER_ID);
                }
                if let Some(app) = get_app() {
                    let prev_fg = unsafe { GetForegroundWindow() };
                    let fhwnd = *app.flyout_hwnd.lock().unwrap();
                    if !prev_fg.is_null() && prev_fg != hwnd && prev_fg != fhwnd {
                        app.menu_target_hwnd.store(prev_fg as usize, Ordering::Relaxed);
                    }
                    show_tray_menu(hwnd, app, false);
                }
            }
            return 0;
        }
        WM_COMMAND => {
            if let Some(app) = get_app() {
                let cmd = w_param & 0xFFFF;
                if cmd >= IDM_SNIPPET_BASE && cmd < IDM_SNIPPET_BASE + MAX_MENU_SNIPPETS {
                    let idx = cmd - IDM_SNIPPET_BASE;
                    let snip = app.snippets.lock().unwrap().get(idx).cloned();
                    if let Some(s) = snip {
                        let (clean, left_moves) = parse_cursor_macro(&s.replacement);
                        let target = app.menu_target_hwnd.load(Ordering::Relaxed) as Hwnd;
                        unsafe {
                            if !target.is_null() {
                                SetForegroundWindow(target);
                            }
                        }
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(45));
                            expand_snippet(0, &clean, left_moves);
                        });
                    }
                    return 0;
                }

                if cmd >= IDM_LAYOUT_BASE && cmd < IDM_LAYOUT_BASE + MAX_MENU_LAYOUTS {
                    let idx = cmd - IDM_LAYOUT_BASE;
                    if let Some(&hkl) = installed_layouts().get(idx) {
                        let target = app.menu_target_hwnd.load(Ordering::Relaxed) as Hwnd;
                        unsafe {
                            if !target.is_null() {
                                SetForegroundWindow(target);
                            }
                        }
                        switch_to_hkl(hkl);
                        app.sync_tray_icon_if_needed();
                    }
                    return 0;
                }

                match cmd {
                    IDM_LAYOUT_RU => {
                        let target = app.menu_target_hwnd.load(Ordering::Relaxed) as Hwnd;
                        unsafe {
                            if !target.is_null() {
                                SetForegroundWindow(target);
                            }
                        }
                        switch_active_layout(true);
                        app.sync_tray_icon_if_needed();
                    }
                    IDM_LAYOUT_EN => {
                        let target = app.menu_target_hwnd.load(Ordering::Relaxed) as Hwnd;
                        unsafe {
                            if !target.is_null() {
                                SetForegroundWindow(target);
                            }
                        }
                        switch_active_layout(false);
                        app.sync_tray_icon_if_needed();
                    }
                    IDM_TOGGLE_AUTO => {
                        app.handle_click(ControlId::Toggle(ToggleId::AutoSwitch));
                    }
                    IDM_TOGGLE_SNIPPETS => {
                        app.handle_click(ControlId::Toggle(ToggleId::Snippets));
                    }
                    IDM_IMPORT_PUNTO => {
                        app.handle_click(ControlId::ImportPunto);
                        app.show_flyout();
                    }
                    IDM_EDITOR => {
                        app.open_snippets_editor(false);
                    }
                    IDM_OPEN => {
                        app.about_open.store(false, Ordering::Relaxed);
                        app.show_flyout();
                    }
                    IDM_PAUSE => {
                        app.handle_click(ControlId::PauseResume);
                    }
                    IDM_ABOUT => {
                        app.about_open.store(true, Ordering::Relaxed);
                        app.show_flyout();
                    }
                    IDM_EXIT => unsafe {
                        PostQuitMessage(0);
                    },
                    _ => {}
                }
            }
            return 0;
        }
        WM_DESTROY => unsafe {
            PostQuitMessage(0);
            return 0;
        },
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

fn show_tray_menu(hwnd: Hwnd, app: &AppState, snippets_only: bool) {
    app.maybe_reload_snippets();

    let lang = *app.lang.lock().unwrap();
    let s = strings(lang);
    let paused = app.app_paused.load(Ordering::Relaxed);
    let auto_on = app.auto_switch.load(Ordering::Relaxed);
    let snip_on = app.snippets_enabled.load(Ordering::Relaxed);
    let is_ru = is_current_layout_ru();
    let snippets = app.snippets.lock().unwrap().clone();

    unsafe {
        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }

        // Quick-insert Auto-Replacement Snippets at the top (Punto Switcher parity)
        let shown = snippets.iter().take(MAX_MENU_SNIPPETS).collect::<Vec<_>>();
        for (i, item) in shown.iter().enumerate() {
            let line = format_menu_preview(item, 38);
            let w = to_wide(&line);
            AppendMenuW(hmenu, MF_STRING, IDM_SNIPPET_BASE + i, w.as_ptr());
        }
        if !shown.is_empty() {
            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        }

        if snippets_only {
            let editor_w = to_wide(s.menu_editor);
            let open_w = to_wide(s.menu_open);
            AppendMenuW(hmenu, MF_STRING, IDM_EDITOR, editor_w.as_ptr());
            AppendMenuW(hmenu, MF_STRING, IDM_OPEN, open_w.as_ptr());

            let mut pt = Point { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(hmenu, TPM_RIGHTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
            DestroyMenu(hmenu);
            return;
        }

        let layouts = installed_layouts();
        let cur_lang = (active_layout_hkl() as usize) & 0xFFFF;
        if layouts.is_empty() {
            let ru_w = to_wide(s.menu_ru);
            let en_w = to_wide(s.menu_en);
            AppendMenuW(
                hmenu,
                MF_STRING | if is_ru { MF_CHECKED } else { 0 },
                IDM_LAYOUT_RU,
                ru_w.as_ptr(),
            );
            AppendMenuW(
                hmenu,
                MF_STRING | if !is_ru { MF_CHECKED } else { 0 },
                IDM_LAYOUT_EN,
                en_w.as_ptr(),
            );
        } else {
            for (i, &hkl) in layouts.iter().take(MAX_MENU_LAYOUTS).enumerate() {
                let checked = ((hkl as usize) & 0xFFFF) == cur_lang;
                let label = layout_display_name(hkl);
                let lw = to_wide(&label);
                AppendMenuW(
                    hmenu,
                    MF_STRING | if checked { MF_CHECKED } else { 0 },
                    IDM_LAYOUT_BASE + i,
                    lw.as_ptr(),
                );
            }
        }
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());

        let auto_w = to_wide(s.menu_auto_switch);
        let snip_w = to_wide(s.menu_snippets);
        AppendMenuW(
            hmenu,
            MF_STRING | if auto_on { MF_CHECKED } else { 0 },
            IDM_TOGGLE_AUTO,
            auto_w.as_ptr(),
        );
        AppendMenuW(
            hmenu,
            MF_STRING | if snip_on { MF_CHECKED } else { 0 },
            IDM_TOGGLE_SNIPPETS,
            snip_w.as_ptr(),
        );
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());

        let open_w = to_wide(s.menu_open);
        let editor_w = to_wide(s.menu_editor);
        let imp_w = to_wide(s.menu_import_punto);
        let pause_w = to_wide(if paused { s.menu_resume } else { s.menu_pause });
        let about_w = to_wide(s.menu_about);
        let exit_w = to_wide(s.menu_exit);

        AppendMenuW(hmenu, MF_STRING, IDM_OPEN, open_w.as_ptr());
        AppendMenuW(hmenu, MF_STRING, IDM_EDITOR, editor_w.as_ptr());
        AppendMenuW(hmenu, MF_STRING, IDM_IMPORT_PUNTO, imp_w.as_ptr());
        AppendMenuW(hmenu, MF_STRING, IDM_PAUSE, pause_w.as_ptr());
        AppendMenuW(hmenu, MF_STRING, IDM_ABOUT, about_w.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        AppendMenuW(hmenu, MF_STRING, IDM_EXIT, exit_w.as_ptr());

        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(hmenu, TPM_RIGHTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(hmenu);
    }
}

extern "system" fn flyout_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE => {
            if (w_param & 0xFFFF) == WA_INACTIVE {
                if let Some(app) = get_app() {
                    *app.recording_slot.lock().unwrap() = None;
                }
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            return 0;
        }
        WM_KEYDOWN => {
            if w_param == VK_ESCAPE {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return 0;
            }
        }
        WM_MOUSEMOVE => {
            let x = (l_param as i32) & 0xFFFF;
            let y = ((l_param as i32) >> 16) & 0xFFFF;
            if let Some(app) = get_app() {
                let vm = app.snapshot_vm();
                let next = hit_test(&vm, x as i16 as i32, y as i16 as i32);
                let mut hov = app.hovered.lock().unwrap();
                if *hov != next {
                    *hov = next;
                    unsafe {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            let x = ((l_param as i32) & 0xFFFF) as i16 as i32;
            let y = (((l_param as i32) >> 16) & 0xFFFF) as i16 as i32;
            if let Some(app) = get_app() {
                let vm = app.snapshot_vm();
                if let Some(ctrl) = hit_test(&vm, x, y) {
                    app.handle_click(ctrl);
                }
            }
            return 0;
        }
        WM_PAINT => unsafe {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(app) = get_app() {
                let vm = app.snapshot_vm();
                let canvas = render_flyout_to_canvas(&vm);
                canvas.present(hdc);
            }
            EndPaint(hwnd, &ps);
            return 0;
        },
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

pub fn run_app() {
    let _guard = match acquire_single_instance() {
        Some(g) => g,
        None => return,
    };

    let cfg_path = config_file_path();
    let exc_path = exceptions_file_path();
    let snip_path = snippets_file_path();

    let cfg = cfg_path
        .as_deref()
        .map(load_config_from)
        .unwrap_or_default();
    let exceptions = Arc::new(Mutex::new(
        exc_path
            .as_deref()
            .map(load_exceptions_from)
            .unwrap_or_default(),
    ));

    // Auto-import Punto Switcher replace.dat once on first launch if snippets.toml doesn't exist yet
    let initial_snippets = if let Some(ref sp) = snip_path {
        if sp.exists() {
            load_snippets_from(sp)
        } else if let Some(dat) = default_punto_replace_dat_path() {
            if let Ok(bytes) = fs::read(&dat) {
                if let Ok(imported) = parse_punto_replace_dat(&bytes) {
                    if !imported.is_empty() {
                        let _ = save_snippets_to(sp, &imported);
                    }
                    imported
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let initial_mtime = snip_path
        .as_deref()
        .and_then(|p| fs::metadata(p).ok())
        .and_then(|m| m.modified().ok());

    let lang = cfg.effective_lang();
    let app_paused = Arc::new(AtomicBool::new(false));
    let double_shift = Arc::new(AtomicBool::new(cfg.double_shift_hotkey));
    let auto_switch = Arc::new(AtomicBool::new(cfg.auto_switch));
    let snippets_enabled = Arc::new(AtomicBool::new(cfg.snippets_enabled));
    let snippets_in_passwords = Arc::new(AtomicBool::new(cfg.snippets_in_passwords));
    let snippets = Arc::new(Mutex::new(initial_snippets));
    let hotkeys = Arc::new(Mutex::new(cfg.hotkeys));
    let recording_slot: Arc<Mutex<Option<HotkeySlot>>> = Arc::new(Mutex::new(None));
    let last_recorded: Arc<Mutex<Option<(HotkeySlot, Option<HotkeyBinding>)>>> =
        Arc::new(Mutex::new(None));
    let ctx_monitor = ContextMonitor::new(
        cfg.dev_shield_enabled,
        cfg.privacy_pause_enabled,
        cfg.pause_in_games,
    );

    let icons = TrayIcons::create_all();
    let initial_code = layout_lang_code(active_layout_hkl());
    let initial_icon = icons.pick_code(&initial_code, false, cfg.tray_flag_icons);

    let app = Box::new(AppState {
        config: Mutex::new(cfg.clone()),
        config_path: cfg_path,
        exceptions: Arc::clone(&exceptions),
        exceptions_path: exc_path,
        snippets: Arc::clone(&snippets),
        snippets_path: snip_path,
        last_snippets_mtime: Mutex::new(initial_mtime),
        app_paused: Arc::clone(&app_paused),
        double_shift: Arc::clone(&double_shift),
        auto_switch: Arc::clone(&auto_switch),
        snippets_enabled: Arc::clone(&snippets_enabled),
        snippets_in_passwords: Arc::clone(&snippets_in_passwords),
        tray_flag_icons: AtomicBool::new(cfg.tray_flag_icons),
        caret_hud_enabled: AtomicBool::new(cfg.caret_hud_enabled),
        sound_enabled: AtomicBool::new(cfg.sound_enabled),
        ctx_monitor: Arc::clone(&ctx_monitor),
        lang: Mutex::new(lang),
        about_open: AtomicBool::new(false),
        autostart: AtomicBool::new(is_autostart_enabled()),
        elevated_task: AtomicBool::new(is_elevated_task_enabled()),
        import_notice: Mutex::new(None),
        last_undone_token: Mutex::new(None),
        update_state: Mutex::new(UpdateState::Idle),
        hotkeys: Arc::clone(&hotkeys),
        recording_slot: Arc::clone(&recording_slot),
        last_recorded: Arc::clone(&last_recorded),
        hovered: Mutex::new(None),
        tray_hwnd: Mutex::new(null_mut()),
        flyout_hwnd: Mutex::new(null_mut()),
        caret_hud_hwnd: Mutex::new(null_mut()),
        menu_target_hwnd: AtomicUsize::new(0),
        icons,
        taskbar_created_msg: Mutex::new(0),
        last_priv_ui: AtomicBool::new(false),
        last_tray_state: Mutex::new((initial_code, false, cfg.tray_flag_icons)),
        last_fg_hwnd: AtomicUsize::new(unsafe { GetForegroundWindow() } as usize),
        poll_ticks: AtomicUsize::new(0),
        last_timer_tick: Mutex::new(Instant::now()),
        ignore_next_tray_lbuttonup: AtomicBool::new(false),
    });
    let app_raw = Box::into_raw(app);
    APP_PTR.store(app_raw as usize, Ordering::Release);

    unsafe {
        let hinst = GetModuleHandleW(null());
        let arrow = LoadCursorW(null_mut(), IDC_ARROW as *const u16);

        let tray_cls = to_wide(TRAY_WINDOW_CLASS);
        let wc_tray = WndClassW {
            style: 0,
            lpfn_wnd_proc: tray_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: initial_icon,
            h_cursor: arrow,
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: tray_cls.as_ptr(),
        };
        RegisterClassW(&wc_tray);

        let fly_cls = to_wide(FLYOUT_WINDOW_CLASS);
        let wc_fly = WndClassW {
            style: 0,
            lpfn_wnd_proc: flyout_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: initial_icon,
            h_cursor: arrow,
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: fly_cls.as_ptr(),
        };
        RegisterClassW(&wc_fly);

        let tb_str = to_wide("TaskbarCreated");
        let tb_msg = RegisterWindowMessageW(tb_str.as_ptr());
        let app_ref = get_app().unwrap();
        *app_ref.taskbar_created_msg.lock().unwrap() = tb_msg;

        let tray_title = to_wide("KeyFlip");
        let tray_hwnd = CreateWindowExW(
            0,
            tray_cls.as_ptr(),
            tray_title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        *app_ref.tray_hwnd.lock().unwrap() = tray_hwnd;

        let fly_title = to_wide("KeyFlip Panel");
        let fly_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            fly_cls.as_ptr(),
            fly_title.as_ptr(),
            WS_POPUP,
            0,
            0,
            FLYOUT_WIDTH,
            560,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        apply_frosted_backdrop(fly_hwnd);
        *app_ref.flyout_hwnd.lock().unwrap() = fly_hwnd;

        let hud_hwnd = create_caret_hud_window();
        *app_ref.caret_hud_hwnd.lock().unwrap() = hud_hwnd;

        app_ref.add_tray_icon();
        SetTimer(tray_hwnd, POLL_TIMER_ID, 120, null());

        let hooks = install_hooks(
            tray_hwnd,
            Arc::clone(&app_paused),
            Arc::clone(&double_shift),
            Arc::clone(&auto_switch),
            Arc::clone(&snippets_enabled),
            Arc::clone(&snippets_in_passwords),
            Arc::clone(&snippets),
            Arc::clone(&exceptions),
            Arc::clone(&hotkeys),
            Arc::clone(&recording_slot),
            Arc::clone(&last_recorded),
            Arc::clone(&ctx_monitor),
        );
        LIVE_HOOKS.with(|cell| {
            *cell.borrow_mut() = hooks;
        });

        let win_hook_fg = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            win_event_proc,
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let win_hook_focus = SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            null_mut(),
            win_event_proc,
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !process_editor_message(&mut msg as *mut Msg as *mut c_void, msg.message, msg.w_param) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !win_hook_fg.is_null() {
            UnhookWinEvent(win_hook_fg);
        }
        if !win_hook_focus.is_null() {
            UnhookWinEvent(win_hook_focus);
        }

        let mut nid: NotifyIconDataW = std::mem::zeroed();
        nid.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = tray_hwnd;
        nid.u_id = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);

        LIVE_HOOKS.with(|cell| {
            *cell.borrow_mut() = None;
        });

        app_ref.icons.destroy_all();
    }

    APP_PTR.store(0, Ordering::Release);
    unsafe {
        drop(Box::from_raw(app_raw));
    }
}
