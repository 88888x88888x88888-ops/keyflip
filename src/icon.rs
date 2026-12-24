//! Tray icon generators: crisp 32x32 antialiased RU/EN language flags and
//! transparent-background Telemetry Sigil icon (with optional paused badge).

#![cfg(windows)]

use std::ffi::c_void;

type Hicon = *mut c_void;
type Hbitmap = *mut c_void;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIconKind {
    FlagRu,
    FlagEn,
    Sigil,
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: Hbitmap,
    hbm_color: Hbitmap,
}

#[link(name = "user32")]
extern "system" {
    fn CreateIconIndirect(piconinfo: *const IconInfo) -> Hicon;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const c_void,
    ) -> Hbitmap;
    fn DeleteObject(ho: *mut c_void) -> i32;
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sd_rbox(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, rad: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - rad);
    let qy = (py - cy).abs() - (hy - rad);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
fn blend(bg: (f32, f32, f32, f32), fg: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let a = fg.3 + bg.3 * (1.0 - fg.3);
    if a <= 0.001 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let r = (fg.0 * fg.3 + bg.0 * bg.3 * (1.0 - fg.3)) / a;
    let g = (fg.1 * fg.3 + bg.1 * bg.3 * (1.0 - fg.3)) / a;
    let b = (fg.2 * fg.3 + bg.2 * bg.3 * (1.0 - fg.3)) / a;
    (r, g, b, a)
}

fn sample_flag_ru(px: f32, py: f32) -> (f32, f32, f32, f32) {
    let aa = 0.45f32;
    let d_flag = sd_rbox(px, py, 16.0, 16.0, 14.0, 10.0, 3.0);
    let cov_fill = smoothstep(aa, -aa, d_flag);
    let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

    if cov_fill > 0.002 {
        // Horizontal tricolor: White (#F8FAFC), Royal Blue (#0044CC), Red (#DC2626)
        let stripe = if py < 12.67 {
            (248.0, 250.0, 252.0)
        } else if py < 19.33 {
            (0.0, 68.0, 204.0)
        } else {
            (220.0, 38.0, 38.0)
        };
        col = (stripe.0, stripe.1, stripe.2, cov_fill);
    }

    // Crisp dark rim for contrast on both light and dark taskbars
    let cov_rim = smoothstep(aa, -aa, (d_flag + 0.35).abs() - 0.75);
    if cov_rim > 0.002 {
        col = blend(col, (10.0, 15.0, 28.0, cov_rim * 0.85));
    }
    col
}

fn sample_flag_en(px: f32, py: f32) -> (f32, f32, f32, f32) {
    let aa = 0.45f32;
    let d_flag = sd_rbox(px, py, 16.0, 16.0, 14.0, 10.0, 3.0);
    let cov_fill = smoothstep(aa, -aa, d_flag);
    let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

    if cov_fill > 0.002 {
        // 7 alternating red/white stripes across y = 6..26
        let band = (((py - 6.0) / 20.0) * 7.0).floor() as i32;
        let is_red = band % 2 == 0;
        let mut base = if is_red {
            (220.0, 38.0, 38.0)
        } else {
            (248.0, 250.0, 252.0)
        };

        // Navy blue canton (top-left)
        if px < 15.2 && py < 17.4 {
            base = (30.0, 58.0, 138.0);
            // Crisp white star dots
            for &(sx, sy) in &[
                (5.2, 9.2),
                (9.0, 9.2),
                (12.8, 9.2),
                (7.1, 12.1),
                (10.9, 12.1),
                (5.2, 15.0),
                (9.0, 15.0),
                (12.8, 15.0),
            ] {
                let d_star = (px - sx).hypot(py - sy) - 0.88;
                let s_cov = smoothstep(0.45, -0.35, d_star);
                if s_cov > 0.01 {
                    base = (
                        lerp(base.0, 248.0, s_cov),
                        lerp(base.1, 250.0, s_cov),
                        lerp(base.2, 252.0, s_cov),
                    );
                }
            }
        }
        col = (base.0, base.1, base.2, cov_fill);
    }

    let cov_rim = smoothstep(aa, -aa, (d_flag + 0.35).abs() - 0.75);
    if cov_rim > 0.002 {
        col = blend(col, (10.0, 15.0, 28.0, cov_rim * 0.85));
    }
    col
}

fn sample_sigil(px: f32, py: f32, paused: bool) -> (f32, f32, f32, f32) {
    let aa = 0.65f32;
    let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let sky = if paused { (148.0, 163.0, 184.0) } else { (56.0, 189.0, 248.0) };
    let mint = if paused { (100.0, 116.0, 139.0) } else { (94.0, 234.0, 212.0) };

    let d_back = sd_rbox(px, py, 10.5, 10.5, 8.2, 8.2, 2.8);
    let cov_bf = smoothstep(aa, -aa, d_back);
    if cov_bf > 0.002 {
        col = blend(col, (14.0, 24.0, 42.0, cov_bf * 0.92));
    }
    let cov_br = smoothstep(aa, -aa, d_back.abs() - 0.95);
    if cov_br > 0.002 {
        col = blend(col, (sky.0, sky.1, sky.2, cov_br));
    }

    let d_front = sd_rbox(px, py, 21.5, 21.5, 8.5, 8.5, 2.8);
    let cov_ff = smoothstep(aa, -aa, d_front);
    if cov_ff > 0.002 {
        col = blend(col, (10.0, 17.0, 30.0, cov_ff * 0.98));
    }
    let cov_fr = smoothstep(aa, -aa, d_front.abs() - 1.0);
    if cov_fr > 0.002 {
        col = blend(col, (mint.0, mint.1, mint.2, cov_fr));
    }

    let d_bar = sd_rbox(px, py, 21.5, 21.5, 3.6, 1.4, 0.7);
    let cov_bar = smoothstep(aa, -aa, d_bar);
    if cov_bar > 0.002 {
        col = blend(col, (248.0, 250.0, 252.0, cov_bar));
    }
    col
}

/// Generates a 32x32 antialiased tray icon (`FlagRu`, `FlagEn`, or `Sigil`).
pub fn create_tray_icon(kind: TrayIconKind, paused: bool) -> Hicon {
    const SZ: usize = 32;
    const SS: usize = 4;
    let mut bgra = vec![0u8; SZ * SZ * 4];
    let ss_f = SS as f32;
    let samples = (SS * SS) as f32;

    for y in 0..SZ {
        for x in 0..SZ {
            let mut acc = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / ss_f;
                    let py = y as f32 + (sy as f32 + 0.5) / ss_f;
                    let mut col = match kind {
                        TrayIconKind::FlagRu => sample_flag_ru(px, py),
                        TrayIconKind::FlagEn => sample_flag_en(px, py),
                        TrayIconKind::Sigil => sample_sigil(px, py, paused),
                    };

                    if paused && kind != TrayIconKind::Sigil {
                        if col.3 > 0.002 {
                            col.0 = lerp(col.0, 71.0, 0.45);
                            col.1 = lerp(col.1, 85.0, 0.45);
                            col.2 = lerp(col.2, 105.0, 0.45);
                        }
                        // Crisp amber pause indicator dot in bottom-right corner
                        let d_dot = (px - 26.2).hypot(py - 24.8);
                        let cov_ring = smoothstep(0.45, -0.45, d_dot - 4.8);
                        if cov_ring > 0.002 {
                            col = blend(col, (11.0, 16.0, 26.0, cov_ring));
                        }
                        let cov_amber = smoothstep(0.45, -0.45, d_dot - 3.5);
                        if cov_amber > 0.002 {
                            col = blend(col, (246.0, 173.0, 85.0, cov_amber));
                        }
                    }

                    acc.0 += col.0 * col.3;
                    acc.1 += col.1 * col.3;
                    acc.2 += col.2 * col.3;
                    acc.3 += col.3;
                }
            }

            let a = (acc.3 / samples).clamp(0.0, 1.0);
            let idx = (y * SZ + x) * 4;
            if a > 0.002 {
                bgra[idx] = (acc.2 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 1] = (acc.1 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 2] = (acc.0 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    let mask_bytes = vec![0u8; (SZ * SZ) / 8];
    unsafe {
        let hbm_color = CreateBitmap(SZ as i32, SZ as i32, 1, 32, bgra.as_ptr() as *const c_void);
        let hbm_mask = CreateBitmap(SZ as i32, SZ as i32, 1, 1, mask_bytes.as_ptr() as *const c_void);
        let info = IconInfo {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let icon = CreateIconIndirect(&info);
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        icon
    }
}
