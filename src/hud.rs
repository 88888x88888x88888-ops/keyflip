//! Lightweight click-through TempoHUD Frosted Glass caret micro-badge (`RU` / `EN`)
//! shown briefly (600 ms) near the text caret on layout conversion or auto-switch.

#![cfg(windows)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use crate::glass::{Canvas32, Rect, RgbaCol, TextAlign, ACCENT_MINT, ACCENT_SKY, TEXT_TITLE};

pub const CARET_HUD_CLASS: &str = "KeyFlipCaretHudClass";
const HUD_W: i32 = 44;
const HUD_H: i32 = 22;
const HUD_HIDE_TIMER_ID: usize = 99;
const HUD_DURATION_MS: u32 = 600;

const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HWND_TOPMOST: *mut c_void = -1isize as *mut c_void;

const ULW_ALPHA: u32 = 0x0000_0002;
const AC_SRC_OVER: u8 = 0;
const AC_SRC_ALPHA: u8 = 1;
const IDC_ARROW: usize = 32512;
const WM_TIMER: u32 = 0x0113;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct BlendFunction {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: *mut c_void,
    h_icon: *mut c_void,
    h_cursor: *mut c_void,
    hbr_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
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
        h_wnd_parent: *mut c_void,
        h_menu: *mut c_void,
        h_instance: *mut c_void,
        lp_param: *mut c_void,
    ) -> *mut c_void;
    fn DefWindowProcW(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn ShowWindow(hwnd: *mut c_void, n_cmd_show: i32) -> i32;
    fn SetWindowPos(
        hwnd: *mut c_void,
        hwnd_insert_after: *mut c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    fn SetTimer(hwnd: *mut c_void, n_id_event: usize, u_elapse: u32, lp_timer_func: *const c_void) -> usize;
    fn KillTimer(hwnd: *mut c_void, u_id_event: usize) -> i32;
    fn LoadCursorW(h_instance: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    fn UpdateLayeredWindow(
        hwnd: *mut c_void,
        hdc_dst: *mut c_void,
        ppt_dst: *const Point,
        psize: *const Size,
        hdc_src: *mut c_void,
        ppt_src: *const Point,
        cr_key: u32,
        pblend: *const BlendFunction,
        dw_flags: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        pbmi: *const BitmapInfoHeader,
        usage: u32,
        ppv_bits: *mut *mut u8,
        h_section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
    fn DeleteObject(ho: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    fn Beep(dw_freq: u32, dw_duration: u32) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

extern "system" fn hud_wnd_proc(
    hwnd: *mut c_void,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    if msg == WM_TIMER && w_param == HUD_HIDE_TIMER_ID {
        unsafe {
            KillTimer(hwnd, HUD_HIDE_TIMER_ID);
            ShowWindow(hwnd, SW_HIDE);
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

pub fn create_caret_hud_window() -> *mut c_void {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let cls = to_wide(CARET_HUD_CLASS);
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: hud_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let title = to_wide("KeyFlip Caret HUD");
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            HUD_W,
            HUD_H,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        )
    }
}

pub fn show_caret_badge(hwnd: *mut c_void, x: i32, y: i32, to_ru: bool) {
    let label = if to_ru { "RU" } else { "EN" };
    show_caret_badge_code(hwnd, x, y, label, to_ru);
}

pub fn show_caret_badge_code(hwnd: *mut c_void, x: i32, y: i32, code: &str, use_mint: bool) {
    if hwnd.is_null() {
        return;
    }
    let mut canvas = Canvas32::new(HUD_W, HUD_H, RgbaCol::rgba(0, 0, 0, 0));
    let accent = if use_mint { ACCENT_MINT } else { ACCENT_SKY };
    let border = RgbaCol::rgba(accent.r, accent.g, accent.b, 190);
    canvas.fill_round_rect(
        Rect::new(0, 0, HUD_W, HUD_H),
        8.0,
        Some(RgbaCol::rgba(13, 18, 29, 232)),
        Some(border),
    );
    canvas.fill_circle(10.0, HUD_H as f32 * 0.5, 3.0, Some(accent), None);
    let label: String = code.to_ascii_uppercase().chars().take(2).collect();
    canvas.draw_text(
        Rect::new(15, 0, HUD_W - 4, HUD_H),
        &label,
        12,
        700,
        true,
        TextAlign::Center,
        false,
        TEXT_TITLE,
    );

    unsafe {
        let screen_dc = GetDC(null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: HUD_W,
            bi_height: -HUD_H,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let mut bits: *mut u8 = null_mut();
        let hbm = CreateDIBSection(mem_dc, &bmi, 0, &mut bits, null_mut(), 0);
        if !hbm.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(canvas.bgra.as_ptr(), bits, canvas.bgra.len());
            let old_bm = SelectObject(mem_dc, hbm);
            let dst_pt = Point { x: x.max(4), y: y.max(4) };
            let size = Size { cx: HUD_W, cy: HUD_H };
            let src_pt = Point { x: 0, y: 0 };
            let blend = BlendFunction {
                blend_op: AC_SRC_OVER,
                blend_flags: 0,
                source_constant_alpha: 255,
                alpha_format: AC_SRC_ALPHA,
            };
            UpdateLayeredWindow(
                hwnd,
                screen_dc,
                &dst_pt,
                &size,
                mem_dc,
                &src_pt,
                0,
                &blend,
                ULW_ALPHA,
            );
            SelectObject(mem_dc, old_bm);
            DeleteObject(hbm);
        }
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x.max(4),
            y.max(4),
            HUD_W,
            HUD_H,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, HUD_HIDE_TIMER_ID, HUD_DURATION_MS, null());
    }
}

pub fn play_tactile_cue(to_ru: bool) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    thread::spawn(move || {
        unsafe {
            let freq = if to_ru { 880 } else { 740 };
            Beep(freq, 16);
        }
        BUSY.store(false, Ordering::Relaxed);
    });
}
