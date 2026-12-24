//! Low-level Win32 keyboard (`WH_KEYBOARD_LL`) and mouse (`WH_MOUSE_LL`) hooks.
//! Runs strictly on the UI message-loop thread with zero blocking I/O and zero COM calls (< 0.1 ms).

#![cfg(windows)]

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::buffer::{ConvertPlan, KeyStroke, WordRingBuffer};
use crate::focus::{
    active_layout_hkl, is_hkl_en, is_hkl_ru, is_ru_en_pair_only, next_layout_hkl,
    translate_key_for_hkl, ContextMonitor,
};
use crate::hotkeys::{HotkeyBinding, HotkeyConfig, HotkeySlot};
use crate::mapper::key_from_vk_or_scan;
use crate::ngram::{analyze_word, AutoSwitchDecision, TypingContext};
use crate::snippets::{find_layout_agnostic_match, parse_cursor_macro, Snippet};

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;

const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;

const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_MBUTTONDOWN: u32 = 0x0207;

const LLKHF_INJECTED: u32 = 0x0000_0010;

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_PAUSE: u16 = 0x13;
const VK_CAPITAL: i32 = 0x14;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const VK_PRIOR: u16 = 0x21;
const VK_NEXT: u16 = 0x22;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_DELETE: u16 = 0x2E;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;
const VK_RMENU: u16 = 0xA5;

pub const WM_APP_CONVERT_WORD: u32 = 0x8000 + 20;
pub const WM_APP_CONVERT_SELECTION: u32 = 0x8000 + 21;
pub const WM_APP_FIX_CAPS: u32 = 0x8000 + 22;
pub const WM_APP_EXPAND_SNIPPET: u32 = 0x8000 + 24;
pub const WM_APP_AUTO_CONVERT: u32 = 0x8000 + 25;
pub const WM_APP_TRANSLIT_SELECTION: u32 = 0x8000 + 26;
pub const WM_APP_HOTKEY_RECORDED: u32 = 0x8000 + 27;

#[repr(C)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(
        id_hook: i32,
        lpfn: *const c_void,
        hmod: *mut c_void,
        dw_thread_id: u32,
    ) -> *mut c_void;
    fn UnhookWindowsHookEx(hhk: *mut c_void) -> i32;
    fn CallNextHookEx(hhk: *mut c_void, n_code: i32, w_param: usize, l_param: isize) -> isize;
    fn GetKeyState(n_virt_key: i32) -> i16;
    fn PostMessageW(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
}

pub struct HookRuntime {
    main_hwnd: *mut c_void,
    app_paused: Arc<AtomicBool>,
    double_shift_enabled: Arc<AtomicBool>,
    auto_switch_enabled: Arc<AtomicBool>,
    snippets_enabled: Arc<AtomicBool>,
    snippets_in_passwords: Arc<AtomicBool>,
    snippets: Arc<Mutex<Vec<Snippet>>>,
    exceptions: Arc<Mutex<HashSet<String>>>,
    hotkeys: Arc<Mutex<HotkeyConfig>>,
    recording_slot: Arc<Mutex<Option<HotkeySlot>>>,
    last_recorded: Arc<Mutex<Option<(HotkeySlot, Option<HotkeyBinding>)>>>,
    ctx_monitor: Arc<ContextMonitor>,
    ring: WordRingBuffer,
    lshift_down: bool,
    lshift_clean_press: bool,
    last_lshift_tap: Option<Instant>,
    rshift_down: bool,
    rshift_clean_press: bool,
    last_rshift_tap: Option<Instant>,
    swallow_pause_up: bool,
    swallow_vk_up: Option<u16>,
    pending_snippet: Option<(usize, String, usize)>,
    pending_auto: Option<(usize, String, bool)>,
}

impl HookRuntime {
    pub fn clear_and_zeroize(&mut self) {
        self.ring.clear_and_zeroize();
        self.last_lshift_tap = None;
        self.lshift_clean_press = false;
    }

    pub fn reset_transient_state(&mut self) {
        self.clear_and_zeroize();
        self.lshift_down = false;
        self.rshift_down = false;
        self.rshift_clean_press = false;
        self.last_rshift_tap = None;
        self.swallow_pause_up = false;
        self.swallow_vk_up = None;
        self.pending_snippet = None;
        self.pending_auto = None;
    }

    pub fn prepare_manual_convert(&mut self) -> Option<(ConvertPlan, isize)> {
        if is_ru_en_pair_only() {
            let plan = self.ring.prepare_manual_convert()?;
            let target_hkl = crate::focus::installed_layouts()
                .into_iter()
                .find(|&h| is_hkl_ru(h) == plan.target_is_ru)
                .unwrap_or(0);
            return Some((plan, target_hkl));
        }
        let cur_hkl = {
            let lh = self.ring.last_word_hkl();
            if lh != 0 { lh } else { active_layout_hkl() }
        };
        let target_hkl = next_layout_hkl(cur_hkl)?;
        let target_is_ru = is_hkl_ru(target_hkl);
        let plan = self
            .ring
            .prepare_manual_convert_to_hkl(target_hkl, target_is_ru, translate_key_for_hkl)?;
        Some((plan, target_hkl))
    }

    pub fn take_pending_snippet(&mut self) -> Option<(usize, String, usize)> {
        self.pending_snippet.take()
    }

    pub fn take_pending_auto(&mut self) -> Option<(usize, String, bool)> {
        self.pending_auto.take()
    }
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookRuntime>> = const { RefCell::new(None) };
}

pub struct InstalledHooks {
    kbd: *mut c_void,
    mouse: *mut c_void,
}

impl InstalledHooks {
    /// Safely tears down and re-registers low-level keyboard and mouse hooks
    /// (critical after hibernation/sleep or Windows silently dropping a hook).
    pub fn reinstall(&mut self) -> bool {
        HOOK_STATE.with(|cell| {
            if let Some(ref mut rt) = *cell.borrow_mut() {
                rt.reset_transient_state();
            }
        });
        unsafe {
            if !self.kbd.is_null() {
                UnhookWindowsHookEx(self.kbd);
                self.kbd = null_mut();
            }
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
                self.mouse = null_mut();
            }
            let kbd = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                keyboard_hook_proc as *const c_void,
                null_mut(),
                0,
            );
            let mouse = SetWindowsHookExW(
                WH_MOUSE_LL,
                mouse_hook_proc as *const c_void,
                null_mut(),
                0,
            );
            self.kbd = kbd;
            self.mouse = mouse;
            !kbd.is_null()
        }
    }
}

impl Drop for InstalledHooks {
    fn drop(&mut self) {
        unsafe {
            if !self.kbd.is_null() {
                UnhookWindowsHookEx(self.kbd);
            }
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
            }
        }
        HOOK_STATE.with(|cell| {
            if let Some(ref mut rt) = *cell.borrow_mut() {
                rt.clear_and_zeroize();
            }
            *cell.borrow_mut() = None;
        });
    }
}

pub fn with_hook_runtime<R>(f: impl FnOnce(&mut HookRuntime) -> R) -> Option<R> {
    HOOK_STATE.with(|cell| cell.borrow_mut().as_mut().map(f))
}

#[allow(clippy::too_many_arguments)]
pub fn install_hooks(
    main_hwnd: *mut c_void,
    app_paused: Arc<AtomicBool>,
    double_shift_enabled: Arc<AtomicBool>,
    auto_switch_enabled: Arc<AtomicBool>,
    snippets_enabled: Arc<AtomicBool>,
    snippets_in_passwords: Arc<AtomicBool>,
    snippets: Arc<Mutex<Vec<Snippet>>>,
    exceptions: Arc<Mutex<HashSet<String>>>,
    hotkeys: Arc<Mutex<HotkeyConfig>>,
    recording_slot: Arc<Mutex<Option<HotkeySlot>>>,
    last_recorded: Arc<Mutex<Option<(HotkeySlot, Option<HotkeyBinding>)>>>,
    ctx_monitor: Arc<ContextMonitor>,
) -> Option<InstalledHooks> {
    HOOK_STATE.with(|cell| {
        *cell.borrow_mut() = Some(HookRuntime {
            main_hwnd,
            app_paused,
            double_shift_enabled,
            auto_switch_enabled,
            snippets_enabled,
            snippets_in_passwords,
            snippets,
            exceptions,
            hotkeys,
            recording_slot,
            last_recorded,
            ctx_monitor,
            ring: WordRingBuffer::new(),
            lshift_down: false,
            lshift_clean_press: false,
            last_lshift_tap: None,
            rshift_down: false,
            rshift_clean_press: false,
            last_rshift_tap: None,
            swallow_pause_up: false,
            swallow_vk_up: None,
            pending_snippet: None,
            pending_auto: None,
        });
    });

    unsafe {
        let kbd = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            keyboard_hook_proc as *const c_void,
            null_mut(),
            0,
        );
        let mouse = SetWindowsHookExW(
            WH_MOUSE_LL,
            mouse_hook_proc as *const c_void,
            null_mut(),
            0,
        );
        if kbd.is_null() {
            if !mouse.is_null() {
                UnhookWindowsHookEx(mouse);
            }
            return None;
        }
        Some(InstalledHooks { kbd, mouse })
    }
}

#[inline]
fn is_key_down_sync(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

#[inline]
fn is_caps_on() -> bool {
    unsafe { (GetKeyState(VK_CAPITAL) as u16 & 0x0001) != 0 }
}

extern "system" fn mouse_hook_proc(n_code: i32, w_param: usize, l_param: isize) -> isize {
    if n_code >= 0 {
        let msg = w_param as u32;
        if matches!(msg, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
            HOOK_STATE.with(|cell| {
                if let Some(ref mut rt) = *cell.borrow_mut() {
                    rt.clear_and_zeroize();
                }
            });
        }
    }
    unsafe { CallNextHookEx(null_mut(), n_code, w_param, l_param) }
}

extern "system" fn keyboard_hook_proc(n_code: i32, w_param: usize, l_param: isize) -> isize {
    if n_code < 0 || l_param == 0 {
        return unsafe { CallNextHookEx(null_mut(), n_code, w_param, l_param) };
    }

    let kb = unsafe { &*(l_param as *const KbdLlHookStruct) };
    if (kb.flags & LLKHF_INJECTED) != 0
        || kb.dw_extra_info == crate::injector::KEYFLIP_EXTRA_INFO
    {
        return unsafe { CallNextHookEx(null_mut(), n_code, w_param, l_param) };
    }

    let msg = w_param as u32;
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    let vk = kb.vk_code as u16;
    let scan = kb.scan_code as u16;

    let swallow = HOOK_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(ref mut rt) = *borrow else {
            return false;
        };

        if is_up && rt.swallow_vk_up == Some(vk) {
            rt.swallow_vk_up = None;
            return true;
        }

        if rt.app_paused.load(Ordering::Relaxed) {
            if !rt.ring.is_empty() {
                rt.clear_and_zeroize();
            }
            return false;
        }

        let priv_paused = rt.ctx_monitor.privacy_paused.load(Ordering::Relaxed);
        let allow_pw_snip = rt.snippets_enabled.load(Ordering::Relaxed)
            && rt.snippets_in_passwords.load(Ordering::Relaxed);

        if priv_paused && !allow_pw_snip {
            if !rt.ring.is_empty() {
                rt.clear_and_zeroize();
            }
            return false;
        }

        // Double Left Shift detection (disabled during privacy pause)
        if vk == VK_LSHIFT {
            if priv_paused {
                rt.last_lshift_tap = None;
                return false;
            }
            if is_down {
                if !rt.lshift_down {
                    rt.lshift_down = true;
                    rt.lshift_clean_press = !is_key_down_sync(VK_CONTROL)
                        && !is_key_down_sync(VK_MENU);
                }
            } else if is_up {
                let was_clean = rt.lshift_down && rt.lshift_clean_press;
                rt.lshift_down = false;
                rt.lshift_clean_press = false;
                if was_clean && rt.double_shift_enabled.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if let Some(prev) = rt.last_lshift_tap.take() {
                        if now.duration_since(prev).as_millis() <= 320 {
                            unsafe {
                                PostMessageW(rt.main_hwnd, WM_APP_CONVERT_WORD, 0, 0);
                            }
                            return false;
                        }
                    }
                    rt.last_lshift_tap = Some(now);
                } else {
                    rt.last_lshift_tap = None;
                }
            }
            return false;
        }

        // Double Right Shift detection (converts selection — great on tablets/laptops without Pause)
        if vk == VK_RSHIFT {
            if priv_paused {
                rt.last_rshift_tap = None;
                return false;
            }
            if is_down {
                if !rt.rshift_down {
                    rt.rshift_down = true;
                    rt.rshift_clean_press = !is_key_down_sync(VK_CONTROL)
                        && !is_key_down_sync(VK_MENU);
                }
            } else if is_up {
                let was_clean = rt.rshift_down && rt.rshift_clean_press;
                rt.rshift_down = false;
                rt.rshift_clean_press = false;
                if was_clean && rt.double_shift_enabled.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if let Some(prev) = rt.last_rshift_tap.take() {
                        if now.duration_since(prev).as_millis() <= 320 {
                            unsafe {
                                PostMessageW(rt.main_hwnd, WM_APP_CONVERT_SELECTION, 0, 0);
                            }
                            return false;
                        }
                    }
                    rt.last_rshift_tap = Some(now);
                } else {
                    rt.last_rshift_tap = None;
                }
            }
            return false;
        }

        // Any other key invalidates clean double-Left/Right-Shift sequence
        if is_down {
            rt.lshift_clean_press = false;
            rt.rshift_clean_press = false;
            if vk != VK_PAUSE {
                rt.last_lshift_tap = None;
                rt.last_rshift_tap = None;
            }
        }

        // Ignore bare modifier keys in buffer tracking
        if matches!(
            vk,
            VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN
        ) || vk == VK_CONTROL as u16
            || vk == VK_SHIFT as u16
            || vk == VK_MENU as u16
            || vk == VK_CAPITAL as u16
        {
            return false;
        }

        // Hotkey recording mode (intercepts the next non-modifier key combo)
        if is_down {
            let rec_opt = rt.recording_slot.try_lock().ok().and_then(|g| *g);
            if let Some(slot) = rec_opt {
                let is_mod = matches!(
                    vk,
                    VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | VK_LMENU | VK_RMENU
                        | VK_LWIN | VK_RWIN
                ) || vk == VK_SHIFT as u16
                    || vk == VK_CONTROL as u16
                    || vk == VK_MENU as u16;
                if is_mod {
                    return false;
                }
                let ctrl = is_key_down_sync(VK_CONTROL);
                let alt = is_key_down_sync(VK_MENU);
                let shift = is_key_down_sync(VK_SHIFT);
                let binding = if vk == VK_ESCAPE {
                    None
                } else {
                    Some(HotkeyBinding::new(ctrl, alt, shift, vk))
                };
                if let Ok(mut g) = rt.recording_slot.try_lock() {
                    *g = None;
                }
                if let Ok(mut g) = rt.last_recorded.try_lock() {
                    *g = Some((slot, binding));
                }
                rt.swallow_vk_up = Some(vk);
                unsafe {
                    PostMessageW(rt.main_hwnd, WM_APP_HOTKEY_RECORDED, 0, 0);
                }
                return true;
            }
        }

        // Custom configurable hotkeys (disabled during privacy pause)
        if is_down && !priv_paused {
            let ctrl = is_key_down_sync(VK_CONTROL);
            let alt = is_key_down_sync(VK_MENU);
            let shift = is_key_down_sync(VK_SHIFT);
            let matched = rt
                .hotkeys
                .try_lock()
                .ok()
                .and_then(|hk| hk.match_slot(vk, ctrl, alt, shift));
            if let Some(slot) = matched {
                let post_msg = match slot {
                    HotkeySlot::ConvertWord => WM_APP_CONVERT_WORD,
                    HotkeySlot::ConvertSelection => WM_APP_CONVERT_SELECTION,
                    HotkeySlot::TranslitSelection => WM_APP_TRANSLIT_SELECTION,
                    HotkeySlot::FixCaps => WM_APP_FIX_CAPS,
                };
                if slot == HotkeySlot::TranslitSelection {
                    rt.clear_and_zeroize();
                }
                if vk == VK_PAUSE {
                    rt.swallow_pause_up = true;
                } else {
                    rt.swallow_vk_up = Some(vk);
                }
                unsafe {
                    PostMessageW(rt.main_hwnd, post_msg, 0, 0);
                }
                return true;
            }
        }
        if is_up && vk == VK_PAUSE && rt.swallow_pause_up {
            rt.swallow_pause_up = false;
            return true;
        }

        if !is_down {
            return false;
        }

        let ctrl_down = is_key_down_sync(VK_CONTROL);
        let alt_down = is_key_down_sync(VK_MENU);
        let lwin_down = is_key_down_sync(VK_LWIN as i32) || is_key_down_sync(VK_RWIN as i32);
        if ctrl_down || alt_down || lwin_down {
            rt.clear_and_zeroize();
            return false;
        }

        // Check layout-agnostic Auto-Replacement snippet expansion on Space / Tab / Enter
        let in_editor = crate::editor::is_editor_foreground();
        if !in_editor
            && matches!(vk, VK_SPACE | VK_TAB | VK_RETURN)
            && rt.snippets_enabled.load(Ordering::Relaxed)
        {
            if let Some((cur, en, ru)) = rt.ring.current_word_all_forms() {
                if let Ok(guard) = rt.snippets.try_lock() {
                    if let Some(matched) = find_layout_agnostic_match(&guard, &cur, &en, &ru) {
                        let (clean, left_moves) = parse_cursor_macro(&matched.replacement);
                        rt.pending_snippet = Some((cur.chars().count(), clean, left_moves));
                        rt.ring.clear_and_zeroize();
                        rt.swallow_vk_up = Some(vk);
                        unsafe {
                            PostMessageW(rt.main_hwnd, WM_APP_EXPAND_SNIPPET, 0, 0);
                        }
                        return true;
                    }
                }
            }
        }

        match vk {
            VK_BACK => {
                rt.ring.pop_backspace();
            }
            VK_SPACE => {
                if priv_paused || in_editor {
                    rt.clear_and_zeroize();
                } else {
                    if rt.auto_switch_enabled.load(Ordering::Relaxed)
                        && is_ru_en_pair_only()
                        && !rt.ctx_monitor.dev_shield_active.load(Ordering::Relaxed)
                    {
                        if let Some((en, ru, typed_as_ru)) = rt.ring.latest_word_snapshot() {
                            if let Ok(exc_guard) = rt.exceptions.try_lock() {
                                let ctx = TypingContext {
                                    process_name: String::new(),
                                    dev_shield_enabled: false,
                                };
                                let decision = analyze_word(&en, &ru, typed_as_ru, &ctx, &exc_guard);
                                let target_ru = match decision {
                                    AutoSwitchDecision::SwitchToRu => Some(true),
                                    AutoSwitchDecision::SwitchToEn => Some(false),
                                    AutoSwitchDecision::Keep => None,
                                };
                                if let Some(to_ru) = target_ru {
                                    if let Some((bs, repl, final_ru)) =
                                        rt.ring.apply_auto_switch_with_swallowed_space(to_ru)
                                    {
                                        rt.pending_auto = Some((bs, repl, final_ru));
                                        rt.swallow_vk_up = Some(VK_SPACE);
                                        unsafe {
                                            PostMessageW(rt.main_hwnd, WM_APP_AUTO_CONVERT, 0, 0);
                                        }
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    rt.ring.push_separator(' ');
                }
            }
            VK_RETURN | VK_TAB | VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME
            | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE => {
                rt.clear_and_zeroize();
            }
            _ => {
                if priv_paused && rt.ring.current_word_len() >= 16 {
                    // Never keep long password inputs in RAM
                    rt.clear_and_zeroize();
                    return false;
                }
                let shift = is_key_down_sync(VK_SHIFT);
                let caps = is_caps_on();
                let cur_hkl = active_layout_hkl();
                let typed_as_ru = is_hkl_ru(cur_hkl);
                if let Some(mapped) = key_from_vk_or_scan(vk, scan, shift, caps) {
                    rt.ring.push_key(KeyStroke {
                        vk,
                        scan_code: scan,
                        shift,
                        caps,
                        en_char: mapped.en_char,
                        ru_char: mapped.ru_char,
                        typed_as_ru,
                        source_hkl: cur_hkl,
                    });
                } else if let Some(ch) = translate_key_for_hkl(vk, scan, shift, caps, cur_hkl) {
                    rt.ring.push_key(KeyStroke {
                        vk,
                        scan_code: scan,
                        shift,
                        caps,
                        en_char: ch,
                        ru_char: ch,
                        typed_as_ru: is_hkl_ru(cur_hkl) && !is_hkl_en(cur_hkl),
                        source_hkl: cur_hkl,
                    });
                } else {
                    rt.clear_and_zeroize();
                }
            }
        }

        false
    });

    if swallow {
        1
    } else {
        unsafe { CallNextHookEx(null_mut(), n_code, w_param, l_param) }
    }
}
