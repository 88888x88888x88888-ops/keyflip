//! Clipboard-safe SendInput text injector and Win+V-safe selection converter.
//!
//! - Word replacement (`replace_last_word`) never touches the clipboard at all.
//! - Selection conversion (`convert_selection`) snapshots all HGLOBAL clipboard formats,
//!   marks temporary swaps with Windows 11 `ExcludeClipboardContentFromMonitorProcessing`,
//!   `CanIncludeInClipboardHistory = 0`, and `CanUploadToCloudClipboard = 0`, and restores
//!   the original clipboard contents bit-for-bit after pasting.

#![cfg(windows)]

use std::ffi::c_void;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use crate::mapper::{
    contains_cyrillic, convert_text_auto, fix_caps_lock, transliterate_ru_to_lat, ConvertDir,
};
use crate::zeroize::{zeroize_bytes, zeroize_string};

/// Magic signature written into `KEYBDINPUT::dwExtraInfo` so our own LL hook ignores injected events.
pub const KEYFLIP_EXTRA_INFO: usize = 0x4B46_4C50; // "KFLP"

const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_CONTROL: u16 = 0x11;
const VK_LEFT: u16 = 0x25;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;
const VK_RMENU: u16 = 0xA5;
const VK_C: u16 = 0x43;
const VK_V: u16 = 0x56;

const CF_UNICODETEXT: u32 = 13;
const CF_BITMAP: u32 = 2;
const CF_METAFILEPICT: u32 = 3;
const CF_PALETTE: u32 = 9;
const CF_ENHMETAFILE: u32 = 14;
const CF_OWNERDISPLAY: u32 = 0x0080;
const GMEM_MOVEABLE: u32 = 0x0002;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    ConvertLayout,
    Transliterate,
    FixCaps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionOutcome {
    pub applied: bool,
    pub target_is_ru: Option<bool>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Input {
    r#type: u32,
    u: InputUnion,
}

#[link(name = "user32")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn GetAsyncKeyState(v_key: i32) -> i16;
    fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn EnumClipboardFormats(format: u32) -> u32;
    fn GetClipboardData(u_format: u32) -> *mut c_void;
    fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
    fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
    fn GetClipboardSequenceNumber() -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
    fn GlobalLock(h_mem: *mut c_void) -> *mut u8;
    fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    fn GlobalSize(h_mem: *mut c_void) -> usize;
    fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct ClipGuardFormats {
    exclude_monitor: u32,
    can_history: u32,
    can_cloud: u32,
}

fn guard_formats() -> &'static ClipGuardFormats {
    static CACHE: OnceLock<ClipGuardFormats> = OnceLock::new();
    CACHE.get_or_init(|| unsafe {
        let f1 = to_wide("ExcludeClipboardContentFromMonitorProcessing");
        let f2 = to_wide("CanIncludeInClipboardHistory");
        let f3 = to_wide("CanUploadToCloudClipboard");
        ClipGuardFormats {
            exclude_monitor: RegisterClipboardFormatW(f1.as_ptr()),
            can_history: RegisterClipboardFormatW(f2.as_ptr()),
            can_cloud: RegisterClipboardFormatW(f3.as_ptr()),
        }
    })
}

fn make_vk_input(vk: u16, flags: u32) -> Input {
    Input {
        r#type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: KEYFLIP_EXTRA_INFO,
            },
        },
    }
}

fn make_unicode_input(code_unit: u16, key_up: bool) -> Input {
    let flags = if key_up {
        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
    } else {
        KEYEVENTF_UNICODE
    };
    Input {
        r#type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: 0,
                w_scan: code_unit,
                dw_flags: flags,
                time: 0,
                dw_extra_info: KEYFLIP_EXTRA_INFO,
            },
        },
    }
}

fn append_release_held_modifiers(inputs: &mut Vec<Input>) {
    unsafe {
        for vk in [
            VK_LSHIFT,
            VK_RSHIFT,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_LMENU,
            VK_RMENU,
        ] {
            if (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 {
                inputs.push(make_vk_input(vk, KEYEVENTF_KEYUP));
            }
        }
    }
}

fn send_inputs(inputs: &[Input]) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<Input>() as i32,
        );
    }
}

/// Replaces the last `backspace_count` characters with `text` via atomic `SendInput`.
/// Never touches the clipboard.
pub fn replace_last_word(backspace_count: usize, text: &str) {
    let mut inputs = Vec::with_capacity(backspace_count * 2 + text.len() * 2 + 8);
    append_release_held_modifiers(&mut inputs);

    for _ in 0..backspace_count {
        inputs.push(make_vk_input(VK_BACK, 0));
        inputs.push(make_vk_input(VK_BACK, KEYEVENTF_KEYUP));
    }

    for unit in text.encode_utf16() {
        inputs.push(make_unicode_input(unit, false));
        inputs.push(make_unicode_input(unit, true));
    }

    send_inputs(&inputs);
}

/// Expands an auto-replacement snippet via atomic `SendInput` (zero clipboard interaction),
/// supporting `\n` line breaks and `[курсор]`/`[cursor]` `VK_LEFT` repositioning.
pub fn expand_snippet(backspace_count: usize, text: &str, cursor_left_moves: usize) {
    let mut inputs = Vec::with_capacity(
        backspace_count * 2 + text.len() * 2 + cursor_left_moves * 2 + 8,
    );
    append_release_held_modifiers(&mut inputs);

    for _ in 0..backspace_count {
        inputs.push(make_vk_input(VK_BACK, 0));
        inputs.push(make_vk_input(VK_BACK, KEYEVENTF_KEYUP));
    }

    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            inputs.push(make_vk_input(VK_RETURN, 0));
            inputs.push(make_vk_input(VK_RETURN, KEYEVENTF_KEYUP));
        } else {
            let mut buf = [0u16; 2];
            for unit in ch.encode_utf16(&mut buf) {
                inputs.push(make_unicode_input(*unit, false));
                inputs.push(make_unicode_input(*unit, true));
            }
        }
    }

    for _ in 0..cursor_left_moves {
        inputs.push(make_vk_input(VK_LEFT, 0));
        inputs.push(make_vk_input(VK_LEFT, KEYEVENTF_KEYUP));
    }

    send_inputs(&inputs);
}

fn is_non_hglobal_format(fmt: u32) -> bool {
    matches!(
        fmt,
        CF_BITMAP | CF_METAFILEPICT | CF_PALETTE | CF_ENHMETAFILE | CF_OWNERDISPLAY
    ) || (0x0081..=0x008E).contains(&fmt)
}

unsafe fn open_clipboard_retry(owner: *mut c_void) -> bool {
    for _ in 0..12 {
        if OpenClipboard(owner) != 0 {
            return true;
        }
        thread::sleep(Duration::from_millis(8));
    }
    false
}

unsafe fn set_hglobal_bytes(fmt: u32, data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let h = GlobalAlloc(GMEM_MOVEABLE, data.len());
    if h.is_null() {
        return;
    }
    let ptr = GlobalLock(h);
    if ptr.is_null() {
        GlobalFree(h);
        return;
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
    GlobalUnlock(h);
    if SetClipboardData(fmt, h).is_null() {
        GlobalFree(h);
    }
}

unsafe fn apply_win11_clipboard_privacy_markers() {
    let f = guard_formats();
    let zero_u32 = 0u32.to_le_bytes();
    if f.exclude_monitor != 0 {
        set_hglobal_bytes(f.exclude_monitor, &zero_u32);
    }
    if f.can_history != 0 {
        set_hglobal_bytes(f.can_history, &zero_u32);
    }
    if f.can_cloud != 0 {
        set_hglobal_bytes(f.can_cloud, &zero_u32);
    }
}

unsafe fn snapshot_clipboard() -> Vec<(u32, Vec<u8>)> {
    let mut items = Vec::new();
    let f = guard_formats();
    let mut fmt = EnumClipboardFormats(0);
    while fmt != 0 {
        if !is_non_hglobal_format(fmt)
            && fmt != f.exclude_monitor
            && fmt != f.can_history
            && fmt != f.can_cloud
        {
            let h = GetClipboardData(fmt);
            if !h.is_null() {
                let sz = GlobalSize(h);
                if sz > 0 && sz <= 64 * 1024 * 1024 {
                    let ptr = GlobalLock(h);
                    if !ptr.is_null() {
                        let slice = std::slice::from_raw_parts(ptr, sz);
                        items.push((fmt, slice.to_vec()));
                        GlobalUnlock(h);
                    }
                }
            }
        }
        fmt = EnumClipboardFormats(fmt);
    }
    items
}

unsafe fn read_clipboard_unicode() -> Option<String> {
    let h = GetClipboardData(CF_UNICODETEXT);
    if h.is_null() {
        return None;
    }
    let sz = GlobalSize(h);
    if sz < 2 {
        return None;
    }
    let ptr = GlobalLock(h);
    if ptr.is_null() {
        return None;
    }
    let units = std::slice::from_raw_parts(ptr as *const u16, sz / 2);
    let nul_pos = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    let text = String::from_utf16_lossy(&units[..nul_pos]);
    GlobalUnlock(h);
    Some(text)
}

fn send_ctrl_key(vk: u16) {
    let mut inputs = Vec::with_capacity(12);
    append_release_held_modifiers(&mut inputs);
    inputs.push(make_vk_input(VK_CONTROL, 0));
    inputs.push(make_vk_input(vk, 0));
    inputs.push(make_vk_input(vk, KEYEVENTF_KEYUP));
    inputs.push(make_vk_input(VK_CONTROL, KEYEVENTF_KEYUP));
    send_inputs(&inputs);
}

/// Replays `Shift+Tab` with `KEYFLIP_EXTRA_INFO` when `Shift+Tab` was intercepted
/// but no Russian selection was transliterated, preserving normal backward navigation/unindent.
pub fn replay_shift_tab() {
    let mut inputs = Vec::with_capacity(6);
    inputs.push(make_vk_input(VK_LSHIFT, 0));
    inputs.push(make_vk_input(VK_TAB, 0));
    inputs.push(make_vk_input(VK_TAB, KEYEVENTF_KEYUP));
    let shift_still_down = unsafe {
        ((GetAsyncKeyState(VK_LSHIFT as i32) as u16) & 0x8000) != 0
            || ((GetAsyncKeyState(VK_RSHIFT as i32) as u16) & 0x8000) != 0
    };
    if !shift_still_down {
        inputs.push(make_vk_input(VK_LSHIFT, KEYEVENTF_KEYUP));
    }
    send_inputs(&inputs);
}

/// Converts the currently selected text in the active application without polluting Win+V
/// and restores the previous clipboard contents (images, files, HTML, etc.) bit-for-bit.
pub fn convert_selection(owner_hwnd: *mut c_void, mode: SelectionMode) -> SelectionOutcome {
    unsafe {
        if !open_clipboard_retry(owner_hwnd) {
            return SelectionOutcome {
                applied: false,
                target_is_ru: None,
            };
        }
        let mut backup = snapshot_clipboard();
        CloseClipboard();

        let seq_before = GetClipboardSequenceNumber();
        send_ctrl_key(VK_C);

        // Wait up to 200ms for target app to populate clipboard
        let mut copied = false;
        for _ in 0..20 {
            if GetClipboardSequenceNumber() != seq_before {
                copied = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        let mut selected = if copied && open_clipboard_retry(owner_hwnd) {
            let txt = read_clipboard_unicode();
            CloseClipboard();
            txt
        } else {
            None
        };

        let mut applied = false;
        let mut layout_target: Option<bool> = None;

        if let Some(ref mut src_text) = selected {
            if !src_text.is_empty() {
                let mut converted_opt: Option<String> = match mode {
                    SelectionMode::ConvertLayout => {
                        let (c, dir) = convert_text_auto(src_text);
                        layout_target = Some(dir == ConvertDir::EnToRu);
                        Some(c)
                    }
                    SelectionMode::Transliterate => {
                        if contains_cyrillic(src_text) {
                            layout_target = Some(false);
                            Some(transliterate_ru_to_lat(src_text))
                        } else {
                            None
                        }
                    }
                    SelectionMode::FixCaps => Some(fix_caps_lock(src_text)),
                };

                if let Some(ref mut converted) = converted_opt {
                    if *converted != *src_text && open_clipboard_retry(owner_hwnd) {
                        EmptyClipboard();
                        let utf16: Vec<u16> = converted.encode_utf16().chain(std::iter::once(0)).collect();
                        let bytes = std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2);
                        set_hglobal_bytes(CF_UNICODETEXT, bytes);
                        apply_win11_clipboard_privacy_markers();
                        CloseClipboard();

                        send_ctrl_key(VK_V);
                        thread::sleep(Duration::from_millis(65));
                        applied = true;
                    }
                    zeroize_string(converted);
                }
            }
            zeroize_string(src_text);
        }

        // Restore original clipboard contents with Win+V suppression markers
        if open_clipboard_retry(owner_hwnd) {
            EmptyClipboard();
            for (fmt, bytes) in &backup {
                set_hglobal_bytes(*fmt, bytes);
            }
            apply_win11_clipboard_privacy_markers();
            CloseClipboard();
        }

        for (_, bytes) in &mut backup {
            zeroize_bytes(bytes);
        }

        SelectionOutcome {
            applied,
            target_is_ru: if applied { layout_target } else { None },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_input_struct_matches_abi_size() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<Input>(), 40);
        #[cfg(target_pointer_width = "32")]
        assert_eq!(std::mem::size_of::<Input>(), 28);
    }
}
