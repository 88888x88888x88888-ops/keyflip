//! TempoHUD Frosted Translucent Glass backdrop helper, 32-bit premultiplied BGRA compositor
//! (`Canvas32`), high-contrast palette tokens, crisp vector icons, and pure-Rust PNG writer.

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::ptr::null_mut;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RgbaCol {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaCol {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

// High-Contrast TempoHUD Frosted Glass Palette
pub const GLASS_BASE: RgbaCol = RgbaCol::rgba(14, 17, 24, 24);
pub const GLASS_CARD: RgbaCol = RgbaCol::rgba(22, 27, 38, 175);
pub const GLASS_CARD_HOVER: RgbaCol = RgbaCol::rgba(28, 35, 50, 200);
pub const GLASS_RIM: RgbaCol = RgbaCol::rgba(255, 255, 255, 32);
pub const GLASS_TOP_RIM: RgbaCol = RgbaCol::rgba(255, 255, 255, 24);
pub const GLASS_DIVIDER: RgbaCol = RgbaCol::rgba(255, 255, 255, 24);
pub const GLASS_PILL_BG: RgbaCol = RgbaCol::rgba(255, 255, 255, 20);
pub const GLASS_PILL_HOVER: RgbaCol = RgbaCol::rgba(255, 255, 255, 36);

pub const SEG_TRACK: RgbaCol = RgbaCol::rgba(255, 255, 255, 18);
pub const SEG_ACTIVE_BG: RgbaCol = RgbaCol::rgba(241, 245, 249, 255);
pub const SEG_ACTIVE_INK: RgbaCol = RgbaCol::rgba(11, 16, 26, 255);

pub const SWITCH_OFF: RgbaCol = RgbaCol::rgba(255, 255, 255, 40);
pub const SWITCH_OFF_HOVER: RgbaCol = RgbaCol::rgba(255, 255, 255, 58);
pub const SWITCH_ON: RgbaCol = RgbaCol::rgba(52, 211, 153, 255); // #34D399 Emerald
pub const SWITCH_ON_HOVER: RgbaCol = RgbaCol::rgba(94, 234, 212, 255); // #5EEAD4 Mint

pub const ACCENT_MINT: RgbaCol = RgbaCol::rgba(94, 234, 212, 255); // #5EEAD4
pub const ACCENT_SKY: RgbaCol = RgbaCol::rgba(56, 189, 248, 255); // #38BDF8
pub const ACCENT_AMBER: RgbaCol = RgbaCol::rgba(246, 173, 85, 255); // #F6AD55
pub const ACCENT_EMERALD: RgbaCol = RgbaCol::rgba(52, 211, 153, 255); // #34D399
pub const ACCENT_ROSE: RgbaCol = RgbaCol::rgba(251, 113, 133, 255); // #FB7185
pub const EXIT_BG: RgbaCol = RgbaCol::rgba(45, 26, 36, 170);
pub const EXIT_BG_HOVER: RgbaCol = RgbaCol::rgba(68, 32, 46, 200);
pub const EXIT_RIM: RgbaCol = RgbaCol::rgba(251, 113, 133, 75);

pub const TEXT_TITLE: RgbaCol = RgbaCol::rgba(255, 255, 255, 255);
pub const TEXT_PRIMARY: RgbaCol = RgbaCol::rgba(244, 247, 251, 255);
pub const TEXT_SECONDARY: RgbaCol = RgbaCol::rgba(214, 223, 236, 255);
pub const TEXT_EYEBROW: RgbaCol = RgbaCol::rgba(180, 194, 214, 255);
pub const TEXT_MUTED: RgbaCol = RgbaCol::rgba(150, 166, 189, 255);

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiIcon {
    Shield,
    Info,
    Close,
    Refresh,
    ExternalLink,
    Check,
    KeyFlipLogo,
}

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    pub type Hwnd = *mut c_void;
    pub type Hdc = *mut c_void;
    pub type Hbitmap = *mut c_void;
    pub type Hfont = *mut c_void;

    #[repr(C)]
    pub struct Margins {
        pub cx_left_width: i32,
        pub cx_right_width: i32,
        pub cy_top_height: i32,
        pub cy_bottom_height: i32,
    }

    #[repr(C)]
    pub struct BitmapInfoHeader {
        pub bi_size: u32,
        pub bi_width: i32,
        pub bi_height: i32,
        pub bi_planes: u16,
        pub bi_bit_count: u16,
        pub bi_compression: u32,
        pub bi_size_image: u32,
        pub bi_x_pels_per_meter: i32,
        pub bi_y_pels_per_meter: i32,
        pub bi_clr_used: u32,
        pub bi_clr_important: u32,
    }

    #[repr(C)]
    pub struct WinRect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    pub struct AccentPolicy {
        pub accent_state: u32,
        pub accent_flags: u32,
        pub gradient_color: u32,
        pub animation_id: u32,
    }

    #[repr(C)]
    pub struct WindowCompositionAttribData {
        pub attrib: u32,
        pub pv_data: *mut c_void,
        pub cb_data: usize,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: Hwnd,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
        pub fn DwmExtendFrameIntoClientArea(hwnd: Hwnd, p_mar_inset: *const Margins) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        pub fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn DrawTextW(
            hdc: Hdc,
            lpch_text: *const u16,
            cch_text: i32,
            lprc: *mut WinRect,
            format: u32,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        pub fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        pub fn DeleteDC(hdc: Hdc) -> i32;
        pub fn CreateDIBSection(
            hdc: Hdc,
            pbmi: *const BitmapInfoHeader,
            usage: u32,
            ppv_bits: *mut *mut u8,
            h_section: *mut c_void,
            offset: u32,
        ) -> Hbitmap;
        pub fn SelectObject(hdc: Hdc, h: *mut c_void) -> *mut c_void;
        pub fn DeleteObject(ho: *mut c_void) -> i32;
        pub fn BitBlt(
            hdc_dest: Hdc,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            hdc_src: Hdc,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> i32;
        pub fn CreateFontW(
            h: i32,
            w: i32,
            esc: i32,
            ori: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            out_prec: u32,
            clip_prec: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> Hfont;
        pub fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
        pub fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    }
}

/// Applies Dark Frosted Acrylic via `SetWindowCompositionAttribute` with `DWMSBT_TRANSIENTWINDOW` fallback.
#[cfg(windows)]
pub unsafe fn apply_frosted_backdrop(hwnd: *mut c_void) {
    if hwnd.is_null() {
        return;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWCP_ROUND: u32 = 2;
    const DWMSBT_TRANSIENTWINDOW: u32 = 3;

    let dark: u32 = 1;
    ffi::DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const u32 as *const c_void,
        4,
    );

    let corner: u32 = DWMWCP_ROUND;
    ffi::DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const u32 as *const c_void,
        4,
    );

    let margins = ffi::Margins {
        cx_left_width: -1,
        cx_right_width: -1,
        cy_top_height: -1,
        cy_bottom_height: -1,
    };
    ffi::DwmExtendFrameIntoClientArea(hwnd, &margins);

    let mut applied_acrylic = false;
    let user32_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let h_mod = ffi::GetModuleHandleW(user32_name.as_ptr());
    if !h_mod.is_null() {
        let proc = ffi::GetProcAddress(h_mod, c"SetWindowCompositionAttribute".as_ptr().cast::<u8>());
        if !proc.is_null() {
            type SetWinCompFn =
                unsafe extern "system" fn(*mut c_void, *mut ffi::WindowCompositionAttribData) -> i32;
            let func: SetWinCompFn = std::mem::transmute(proc);
            let mut accent = ffi::AccentPolicy {
                accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                accent_flags: 2,
                gradient_color: 0xD01A_110C, // ABGR smoked translucent obsidian
                animation_id: 0,
            };
            let mut data = ffi::WindowCompositionAttribData {
                attrib: 19,
                pv_data: &mut accent as *mut ffi::AccentPolicy as *mut c_void,
                cb_data: std::mem::size_of::<ffi::AccentPolicy>(),
            };
            applied_acrylic = func(hwnd, &mut data) != 0;
        }
    }

    if !applied_acrylic {
        let backdrop: u32 = DWMSBT_TRANSIENTWINDOW;
        ffi::DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const u32 as *const c_void,
            4,
        );
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sd_rbox(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, rad: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - rad);
    let qy = (py - cy).abs() - (hy - rad);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
}

#[inline]
fn dist_point_to_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

#[cfg(windows)]
fn resolve_gdi_font(weight: i32, mono: bool) -> (&'static str, i32) {
    if mono {
        ("Consolas\0", if weight >= 600 { 700 } else { 400 })
    } else if weight >= 700 {
        ("Segoe UI\0", 700)
    } else if weight >= 500 {
        ("Segoe UI Semibold\0", 400)
    } else {
        ("Segoe UI\0", 400)
    }
}

/// Top-down 32-bit premultiplied BGRA software canvas.
pub struct Canvas32 {
    pub width: i32,
    pub height: i32,
    pub bgra: Vec<u8>,
}

impl Canvas32 {
    pub fn new(width: i32, height: i32, base_tint: RgbaCol) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        let a = base_tint.a as u32;
        let pb = ((base_tint.b as u32 * a + 127) / 255) as u8;
        let pg = ((base_tint.g as u32 * a + 127) / 255) as u8;
        let pr = ((base_tint.r as u32 * a + 127) / 255) as u8;
        let pa = base_tint.a;

        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for chunk in bgra.chunks_exact_mut(4) {
            chunk[0] = pb;
            chunk[1] = pg;
            chunk[2] = pr;
            chunk[3] = pa;
        }
        Self {
            width: w,
            height: h,
            bgra,
        }
    }

    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, col: RgbaCol, cov: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || cov <= 0.002 || col.a == 0 {
            return;
        }
        let src_a = (col.a as f32 / 255.0) * cov.clamp(0.0, 1.0);
        if src_a <= 0.002 {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        if src_a >= 0.998 {
            self.bgra[idx] = col.b;
            self.bgra[idx + 1] = col.g;
            self.bgra[idx + 2] = col.r;
            self.bgra[idx + 3] = 255;
            return;
        }

        let inv = 1.0 - src_a;
        let sb = col.b as f32 * src_a;
        let sg = col.g as f32 * src_a;
        let sr = col.r as f32 * src_a;

        let db = self.bgra[idx] as f32;
        let dg = self.bgra[idx + 1] as f32;
        let dr = self.bgra[idx + 2] as f32;
        let da = self.bgra[idx + 3] as f32;

        self.bgra[idx] = (sb + db * inv).round().clamp(0.0, 255.0) as u8;
        self.bgra[idx + 1] = (sg + dg * inv).round().clamp(0.0, 255.0) as u8;
        self.bgra[idx + 2] = (sr + dr * inv).round().clamp(0.0, 255.0) as u8;
        self.bgra[idx + 3] = (src_a * 255.0 + da * inv).round().clamp(0.0, 255.0) as u8;
    }

    pub fn fill_rect(&mut self, rc: Rect, col: RgbaCol) {
        let x0 = rc.left.max(0);
        let y0 = rc.top.max(0);
        let x1 = rc.right.min(self.width);
        let y1 = rc.bottom.min(self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                self.blend_px(x, y, col, 1.0);
            }
        }
    }

    pub fn fill_round_rect(
        &mut self,
        rc: Rect,
        radius: f32,
        fill: Option<RgbaCol>,
        border: Option<RgbaCol>,
    ) {
        let rw = rc.width() as f32;
        let rh = rc.height() as f32;
        if rw <= 0.5 || rh <= 0.5 {
            return;
        }
        let rad = radius.min(rw * 0.5).min(rh * 0.5).max(0.0);
        let cx = rc.left as f32 + rw * 0.5;
        let cy = rc.top as f32 + rh * 0.5;
        let hx = rw * 0.5;
        let hy = rh * 0.5;

        let x0 = (rc.left - 1).max(0);
        let y0 = (rc.top - 1).max(0);
        let x1 = (rc.right + 1).min(self.width);
        let y1 = (rc.bottom + 1).min(self.height);

        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let d = sd_rbox(px, py, cx, cy, hx, hy, rad);
                if let Some(fcol) = fill {
                    let cov = smoothstep(0.65, -0.65, d);
                    if cov > 0.002 {
                        self.blend_px(x, y, fcol, cov);
                    }
                }
                if let Some(bcol) = border {
                    let ring_cov = smoothstep(0.65, -0.35, (d + 0.5).abs() - 0.55);
                    if ring_cov > 0.002 {
                        self.blend_px(x, y, bcol, ring_cov);
                    }
                }
            }
        }
    }

    pub fn fill_circle(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<RgbaCol>,
        border: Option<RgbaCol>,
    ) {
        let x0 = ((cx - r - 2.0).floor() as i32).max(0);
        let y0 = ((cy - r - 2.0).floor() as i32).max(0);
        let x1 = ((cx + r + 2.0).ceil() as i32).min(self.width);
        let y1 = ((cy + r + 2.0).ceil() as i32).min(self.height);
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let d = (px - cx).hypot(py - cy) - r;
                if let Some(fcol) = fill {
                    let cov = smoothstep(0.65, -0.65, d);
                    if cov > 0.002 {
                        self.blend_px(x, y, fcol, cov);
                    }
                }
                if let Some(bcol) = border {
                    let ring_cov = smoothstep(0.65, -0.35, (d + 0.45).abs() - 0.55);
                    if ring_cov > 0.002 {
                        self.blend_px(x, y, bcol, ring_cov);
                    }
                }
            }
        }
    }

    pub fn draw_line_aa(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, col: RgbaCol) {
        let half = (thickness * 0.5).max(0.45);
        let pad = (half + 2.0).ceil() as i32;
        let min_x = (x1.min(x2).floor() as i32 - pad).max(0);
        let max_x = (x1.max(x2).ceil() as i32 + pad).min(self.width - 1);
        let min_y = (y1.min(y2).floor() as i32 - pad).max(0);
        let max_y = (y1.max(y2).ceil() as i32 + pad).min(self.height - 1);

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let d = dist_point_to_seg(px, py, x1, y1, x2, y2);
                let cov = smoothstep(half + 0.65, half - 0.55, d);
                if cov > 0.002 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    pub fn draw_toggle_switch(&mut self, rc: Rect, on: bool, hover: bool) {
        let h = rc.height() as f32;
        let r = h * 0.5;
        let track_col = match (on, hover) {
            (true, true) => SWITCH_ON_HOVER,
            (true, false) => SWITCH_ON,
            (false, true) => SWITCH_OFF_HOVER,
            (false, false) => SWITCH_OFF,
        };
        let border = if on { None } else { Some(GLASS_RIM) };
        self.fill_round_rect(rc, r, Some(track_col), border);

        let knob_r = (h - 6.0) * 0.5;
        let knob_cx = if on {
            rc.right as f32 - r
        } else {
            rc.left as f32 + r
        };
        let knob_cy = rc.top as f32 + r;
        self.fill_circle(knob_cx, knob_cy, knob_r, Some(TEXT_TITLE), None);
    }

    pub fn draw_icon(&mut self, kind: UiIcon, cx: f32, cy: f32, size: f32, col: RgbaCol) {
        let r = size * 0.5;
        let t = (size * 0.088).max(1.25);

        match kind {
            UiIcon::Shield => {
                let top = cy - r * 0.78;
                let shoulder = cy - r * 0.42;
                let waist = cy + r * 0.14;
                let tip = cy + r * 0.76;
                let hw = r * 0.64;
                self.draw_line_aa(cx, top, cx + hw, shoulder, t, col);
                self.draw_line_aa(cx + hw, shoulder, cx + hw * 0.86, waist, t, col);
                self.draw_line_aa(cx + hw * 0.86, waist, cx, tip, t, col);
                self.draw_line_aa(cx, tip, cx - hw * 0.86, waist, t, col);
                self.draw_line_aa(cx - hw * 0.86, waist, cx - hw, shoulder, t, col);
                self.draw_line_aa(cx - hw, shoulder, cx, top, t, col);
            }
            UiIcon::Info => {
                self.draw_circle_outline(cx, cy, r * 0.76, t, col);
                self.fill_circle(cx, cy - r * 0.34, t * 0.62, Some(col), None);
                self.draw_line_aa(cx, cy - r * 0.06, cx, cy + r * 0.40, t, col);
            }
            UiIcon::Close => {
                let e = r * 0.52;
                self.draw_line_aa(cx - e, cy - e, cx + e, cy + e, t, col);
                self.draw_line_aa(cx + e, cy - e, cx - e, cy + e, t, col);
            }
            UiIcon::Refresh => {
                self.draw_arc_aa(cx, cy, r * 0.64, 0.4, std::f32::consts::PI * 1.78, t, col);
                let ax = cx + r * 0.64 * 0.4f32.cos();
                let ay = cy + r * 0.64 * 0.4f32.sin();
                self.draw_line_aa(ax, ay, ax - r * 0.30, ay + r * 0.04, t, col);
                self.draw_line_aa(ax, ay, ax + r * 0.02, ay + r * 0.32, t, col);
            }
            UiIcon::ExternalLink => {
                let ax = cx - r * 0.55;
                let ay = cy + r * 0.55;
                let bx = cx + r * 0.55;
                let by = cy - r * 0.55;
                self.draw_line_aa(ax, ay, bx, by, t, col);
                self.draw_line_aa(bx, by, bx - r * 0.50, by, t, col);
                self.draw_line_aa(bx, by, bx, by + r * 0.50, t, col);
            }
            UiIcon::Check => {
                self.draw_line_aa(cx - r * 0.55, cy + r * 0.04, cx - r * 0.14, cy + r * 0.44, t, col);
                self.draw_line_aa(cx - r * 0.14, cy + r * 0.44, cx + r * 0.58, cy - r * 0.42, t, col);
            }
            UiIcon::KeyFlipLogo => {
                // Overlapping EN (Sky) & RU (Mint) keycaps sigil
                let b_rc = Rect::new(
                    (cx - r * 0.85) as i32,
                    (cy - r * 0.82) as i32,
                    (cx + r * 0.12) as i32,
                    (cy + r * 0.15) as i32,
                );
                self.fill_round_rect(
                    b_rc,
                    r * 0.25,
                    Some(RgbaCol::rgba(14, 24, 42, 235)),
                    Some(ACCENT_SKY),
                );
                let f_rc = Rect::new(
                    (cx - r * 0.12) as i32,
                    (cy - r * 0.15) as i32,
                    (cx + r * 0.85) as i32,
                    (cy + r * 0.82) as i32,
                );
                self.fill_round_rect(
                    f_rc,
                    r * 0.25,
                    Some(RgbaCol::rgba(10, 17, 30, 245)),
                    Some(ACCENT_MINT),
                );
                // Flip arrows at top-right & bottom-left
                self.draw_line_aa(cx + r * 0.35, cy - r * 0.62, cx + r * 0.72, cy - r * 0.62, t, ACCENT_MINT);
                self.draw_line_aa(cx + r * 0.72, cy - r * 0.62, cx + r * 0.72, cy - r * 0.25, t, ACCENT_MINT);
                self.draw_line_aa(cx - r * 0.72, cy + r * 0.25, cx - r * 0.72, cy + r * 0.62, t, ACCENT_SKY);
                self.draw_line_aa(cx - r * 0.72, cy + r * 0.62, cx - r * 0.35, cy + r * 0.62, t, ACCENT_SKY);
            }
        }
    }

    fn draw_circle_outline(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, col: RgbaCol) {
        let half = (thickness * 0.5).max(0.45);
        let pad = (radius + half + 2.0).ceil() as i32;
        let x0 = (cx.floor() as i32 - pad).max(0);
        let x1 = (cx.ceil() as i32 + pad).min(self.width - 1);
        let y0 = (cy.floor() as i32 - pad).max(0);
        let y1 = (cy.ceil() as i32 + pad).min(self.height - 1);
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let d = ((px - cx).hypot(py - cy) - radius).abs();
                let cov = smoothstep(half + 0.65, half - 0.55, d);
                if cov > 0.002 {
                    self.blend_px(x, y, col, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_arc_aa(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_ang: f32,
        end_ang: f32,
        thickness: f32,
        col: RgbaCol,
    ) {
        let steps = 20;
        for i in 0..steps {
            let t0 = start_ang + (end_ang - start_ang) * (i as f32 / steps as f32);
            let t1 = start_ang + (end_ang - start_ang) * ((i + 1) as f32 / steps as f32);
            self.draw_line_aa(
                cx + radius * t0.cos(),
                cy + radius * t0.sin(),
                cx + radius * t1.cos(),
                cy + radius * t1.sin(),
                thickness,
                col,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(windows)]
    pub fn draw_text(
        &mut self,
        rc: Rect,
        text: &str,
        font_px: i32,
        weight: i32,
        mono: bool,
        align: TextAlign,
        wrap: bool,
        col: RgbaCol,
    ) {
        let rw = rc.width();
        let rh = rc.height();
        if rw <= 0 || rh <= 0 || text.is_empty() {
            return;
        }
        let (face_str, gdi_weight) = resolve_gdi_font(weight, mono);
        let face_w: Vec<u16> = face_str.encode_utf16().collect();
        let text_w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();

        const DT_LEFT: u32 = 0x0000;
        const DT_CENTER: u32 = 0x0001;
        const DT_RIGHT: u32 = 0x0002;
        const DT_VCENTER: u32 = 0x0004;
        const DT_WORDBREAK: u32 = 0x0010;
        const DT_SINGLELINE: u32 = 0x0020;
        const DT_NOPREFIX: u32 = 0x0800;
        const DT_END_ELLIPSIS: u32 = 0x8000;

        let mut flags = DT_NOPREFIX;
        flags |= match align {
            TextAlign::Left => DT_LEFT,
            TextAlign::Center => DT_CENTER,
            TextAlign::Right => DT_RIGHT,
        };
        if wrap {
            flags |= DT_WORDBREAK;
        } else {
            flags |= DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        }

        unsafe {
            let hdc = ffi::CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return;
            }
            let font = ffi::CreateFontW(
                -font_px.max(8),
                0,
                0,
                0,
                gdi_weight,
                0,
                0,
                0,
                1,
                0,
                0,
                4, // ANTIALIASED_QUALITY
                0,
                face_w.as_ptr(),
            );
            let old_font = ffi::SelectObject(hdc, font);

            let bmi = ffi::BitmapInfoHeader {
                bi_size: std::mem::size_of::<ffi::BitmapInfoHeader>() as u32,
                bi_width: rw,
                bi_height: -rh,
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
            let hbm = ffi::CreateDIBSection(hdc, &bmi, 0, &mut bits, null_mut(), 0);
            if !hbm.is_null() && !bits.is_null() {
                let old_bm = ffi::SelectObject(hdc, hbm);
                std::ptr::write_bytes(bits, 0, (rw * rh * 4) as usize);
                ffi::SetBkMode(hdc, 1);
                ffi::SetTextColor(hdc, 0x00FF_FFFF);
                let mut draw_rc = ffi::WinRect {
                    left: 0,
                    top: 0,
                    right: rw,
                    bottom: rh,
                };
                ffi::DrawTextW(hdc, text_w.as_ptr(), -1, &mut draw_rc, flags);

                let slice = std::slice::from_raw_parts(bits, (rw * rh * 4) as usize);
                for y in 0..rh {
                    let dy = rc.top + y;
                    if dy < 0 || dy >= self.height {
                        continue;
                    }
                    for x in 0..rw {
                        let dx = rc.left + x;
                        if dx < 0 || dx >= self.width {
                            continue;
                        }
                        let idx = ((y * rw + x) * 4) as usize;
                        let raw = slice[idx + 1] as f32 / 255.0;
                        let cov = raw.powf(1.85);
                        if cov > 0.015 {
                            self.blend_px(dx, dy, col, cov);
                        }
                    }
                }
                ffi::SelectObject(hdc, old_bm);
                ffi::DeleteObject(hbm);
            }

            ffi::SelectObject(hdc, old_font);
            ffi::DeleteObject(font);
            ffi::DeleteDC(hdc);
        }
    }

    #[cfg(not(windows))]
    pub fn draw_text(
        &mut self,
        _rc: Rect,
        _text: &str,
        _font_px: i32,
        _weight: i32,
        _mono: bool,
        _align: TextAlign,
        _wrap: bool,
        _col: RgbaCol,
    ) {
    }

    #[cfg(windows)]
    pub unsafe fn present(&self, hdc_win: *mut c_void) {
        let mem_dc = ffi::CreateCompatibleDC(hdc_win);
        if mem_dc.is_null() {
            return;
        }
        let bmi = ffi::BitmapInfoHeader {
            bi_size: std::mem::size_of::<ffi::BitmapInfoHeader>() as u32,
            bi_width: self.width,
            bi_height: -self.height,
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
        let hbm = ffi::CreateDIBSection(mem_dc, &bmi, 0, &mut bits, null_mut(), 0);
        if !hbm.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(self.bgra.as_ptr(), bits, self.bgra.len());
            let old_bm = ffi::SelectObject(mem_dc, hbm);
            ffi::BitBlt(hdc_win, 0, 0, self.width, self.height, mem_dc, 0, 0, 0x00CC_0020);
            ffi::SelectObject(mem_dc, old_bm);
            ffi::DeleteObject(hbm);
        }
        ffi::DeleteDC(mem_dc);
    }

    /// Exports the canvas composited onto a dark frosted desktop backdrop as an uncompressed PNG file.
    pub fn write_png_preview(&self, path: &Path) -> Result<(), String> {
        let w = self.width as usize;
        let h = self.height as usize;
        // Simulated frosted desktop backdrop (#0B101A with subtle ambient mint/sky gradient)
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let fx = x as f32 / (w.max(1) as f32);
                let fy = y as f32 / (h.max(1) as f32);
                let bg_r = 12.0 + (1.0 - fy) * 8.0 + (1.0 - fx) * 6.0;
                let bg_g = 17.0 + (1.0 - fy) * 14.0 + fx * 8.0;
                let bg_b = 28.0 + (1.0 - fy) * 20.0 + fx * 12.0;

                let idx = (y * w + x) * 4;
                let pb = self.bgra[idx] as f32;
                let pg = self.bgra[idx + 1] as f32;
                let pr = self.bgra[idx + 2] as f32;
                let pa = self.bgra[idx + 3] as f32 / 255.0;
                let inv = 1.0 - pa;

                rgba.push((pr + bg_r * inv).round().clamp(0.0, 255.0) as u8);
                rgba.push((pg + bg_g * inv).round().clamp(0.0, 255.0) as u8);
                rgba.push((pb + bg_b * inv).round().clamp(0.0, 255.0) as u8);
                rgba.push(255);
            }
        }
        write_png_rgba(path, w as u32, h as u32, &rgba)
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let mut crc_buf = Vec::with_capacity(4 + payload.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

/// Pure-Rust zero-dependency RGBA PNG encoder (zlib stored deflate blocks).
pub fn write_png_rgba(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0); // filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Wrap raw scanlines in zlib stored blocks (max 65535 bytes per block)
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78); // CMF
    zlib.push(0x01); // FLG
    let mut pos = 0usize;
    while pos < raw.len() {
        let end = (pos + 65535).min(raw.len());
        let is_last = end == raw.len();
        let len = (end - pos) as u16;
        zlib.push(if is_last { 0x01 } else { 0x00 });
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..end]);
        pos = end;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);

    fs::write(path, png).map_err(|e| e.to_string())
}
