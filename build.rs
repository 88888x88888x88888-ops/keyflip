//! Generates the Telemetry Sigil Master Icon (.ico -> .res) and VS_VERSION_INFO,
//! and links them into the Windows executable.

use std::env;
use std::fs;
use std::path::PathBuf;

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
fn blend(bg: (f32, f32, f32, f32), fg: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let a = fg.3 + bg.3 * (1.0 - fg.3);
    if a <= 0.0001 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let r = (fg.0 * fg.3 + bg.0 * bg.3 * (1.0 - fg.3)) / a;
    let g = (fg.1 * fg.3 + bg.1 * bg.3 * (1.0 - fg.3)) / a;
    let b = (fg.2 * fg.3 + bg.2 * bg.3 * (1.0 - fg.3)) / a;
    (r, g, b, a)
}

#[inline]
fn sd_rbox(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, rad: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - rad);
    let qy = (py - cy).abs() - (hy - rad);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - rad
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h)
}

/// Renders the KeyFlip Telemetry Sigil Master Icon at `size x size`.
/// Two overlapping frosted keycaps (Sky top-left + Mint bottom-right) with a crisp flip chevron.
fn render_icon_dib(size: usize) -> Vec<u8> {
    let mut bgra = vec![0u8; size * size * 4];
    let scale = 32.0 / size as f32;
    let aa = (scale * 0.85).max(0.14);
    let ss = if size <= 32 { 6 } else if size <= 48 { 4 } else { 2 };
    let ss_f = ss as f32;

    for y in 0..size {
        for x in 0..size {
            let mut acc = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let px = (x as f32 + (sx as f32 + 0.5) / ss_f) * scale;
                    let py = (y as f32 + (sy as f32 + 0.5) / ss_f) * scale;
                    let mut col = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

                    // 1. Smoked obsidian glass squircle (#111A2E -> #070B14)
                    let d_sq = sd_rbox(px, py, 16.0, 16.0, 14.6, 14.6, 6.8);
                    let cov_sq = smoothstep(aa, -aa, d_sq);
                    if cov_sq > 0.001 {
                        let ty = ((py - 1.4) / 29.2).clamp(0.0, 1.0);
                        let mut bg_r = lerp(17.0, 7.0, ty);
                        let mut bg_g = lerp(26.0, 11.0, ty);
                        let mut bg_b = lerp(46.0, 20.0, ty);

                        // Top-left Sky (#38BDF8) glow
                        let d_tl = (px - 9.0).hypot(py - 9.0);
                        let glow_tl = (1.0 - (d_tl / 16.5)).clamp(0.0, 1.0).powi(2) * 0.16;
                        bg_r = lerp(bg_r, 56.0, glow_tl);
                        bg_g = lerp(bg_g, 189.0, glow_tl);
                        bg_b = lerp(bg_b, 248.0, glow_tl);

                        // Bottom-right Mint (#5EEAD4) glow
                        let d_br = (px - 23.0).hypot(py - 23.0);
                        let glow_br = (1.0 - (d_br / 16.0)).clamp(0.0, 1.0).powi(2) * 0.15;
                        bg_r = lerp(bg_r, 94.0, glow_br);
                        bg_g = lerp(bg_g, 234.0, glow_br);
                        bg_b = lerp(bg_b, 212.0, glow_br);

                        col = (bg_r, bg_g, bg_b, cov_sq);

                        if d_sq > -1.35 {
                            let rim_cov = smoothstep(-1.15, -0.35, d_sq) * cov_sq;
                            let top_highlight = lerp(0.28, 0.07, ty);
                            col = blend(col, (255.0, 255.0, 255.0, rim_cov * top_highlight));
                        }
                    }

                    // 2. Back-left Sky Keycap ("EN") centered at (12.2, 12.6)
                    let d_back = sd_rbox(px, py, 12.2, 12.6, 5.7, 5.7, 1.9);
                    let cov_back_fill = smoothstep(aa, -aa, d_back);
                    if cov_back_fill > 0.001 {
                        col = blend(col, (14.0, 24.0, 42.0, cov_back_fill * 0.94));
                        col = blend(col, (56.0, 189.0, 248.0, cov_back_fill * 0.14));
                    }
                    let d_back_rim = d_back.abs() - 0.60;
                    let cov_back_rim = smoothstep(aa, -aa, d_back_rim);
                    if cov_back_rim > 0.001 {
                        col = blend(col, (56.0, 189.0, 248.0, cov_back_rim * 0.92));
                    }
                    // Keycap "E" micro-glyph inside top-left keycap
                    let d_e = sd_segment(px, py, 9.6, 10.6, 9.6, 14.4)
                        .min(sd_segment(px, py, 9.6, 10.6, 12.0, 10.6))
                        .min(sd_segment(px, py, 9.6, 12.5, 11.5, 12.5))
                        .min(sd_segment(px, py, 9.6, 14.4, 12.0, 14.4))
                        - 0.52;
                    let cov_e = smoothstep(aa, -aa, d_e);
                    if cov_e > 0.001 {
                        col = blend(col, (241.0, 245.0, 249.0, cov_e * 0.96));
                    }

                    // 3. Soft elevation shadow under front-right keycap
                    let d_sh = sd_rbox(px - 0.4, py - 0.7, 19.8, 19.6, 6.2, 6.2, 2.2);
                    let cov_sh = smoothstep(aa * 2.4, -aa, d_sh);
                    if cov_sh > 0.001 {
                        col = blend(col, (4.0, 7.0, 14.0, cov_sh * 0.65));
                    }

                    // 4. Front-right Mint Keycap ("RU") centered at (19.8, 19.6)
                    let d_front = sd_rbox(px, py, 19.8, 19.6, 6.0, 6.0, 2.0);
                    let cov_front_fill = smoothstep(aa, -aa, d_front);
                    if cov_front_fill > 0.001 {
                        col = blend(col, (10.0, 17.0, 30.0, cov_front_fill * 0.98));
                        let t_inner = ((26.0 - px) / 12.0).clamp(0.0, 1.0);
                        col = blend(col, (94.0, 234.0, 212.0, cov_front_fill * t_inner * 0.12));
                    }
                    let d_front_rim = d_front.abs() - 0.65;
                    let cov_front_rim = smoothstep(aa, -aa, d_front_rim);
                    if cov_front_rim > 0.001 {
                        let t_rim = ((px - 13.8 + (py - 13.6)) / 24.0).clamp(0.0, 1.0);
                        col = blend(
                            col,
                            (
                                lerp(94.0, 56.0, t_rim),
                                lerp(234.0, 189.0, t_rim),
                                lerp(212.0, 248.0, t_rim),
                                cov_front_rim,
                            ),
                        );
                    }

                    // Keycap "Я" / flip rune inside front keycap (crisp Cyrillic/flip emblem)
                    let d_ya = sd_segment(px, py, 21.8, 16.9, 21.8, 22.3)
                        .min(sd_segment(px, py, 18.2, 16.9, 21.8, 16.9))
                        .min(sd_segment(px, py, 18.2, 16.9, 18.2, 19.5))
                        .min(sd_segment(px, py, 18.2, 19.5, 21.8, 19.5))
                        .min(sd_segment(px, py, 19.8, 19.5, 17.9, 22.3))
                        - 0.56;
                    let cov_ya = smoothstep(aa, -aa, d_ya);
                    if cov_ya > 0.001 {
                        col = blend(col, (248.0, 250.0, 252.0, cov_ya));
                    }

                    // 5. Top-right corner flip arrow arc (swap signal)
                    let d_arr = sd_segment(px, py, 20.6, 8.6, 24.4, 8.6)
                        .min(sd_segment(px, py, 24.4, 8.6, 24.4, 12.2))
                        .min(sd_segment(px, py, 24.4, 8.6, 22.6, 10.4))
                        - 0.52;
                    let cov_arr = smoothstep(aa, -aa, d_arr);
                    if cov_arr > 0.001 {
                        col = blend(col, (94.0, 234.0, 212.0, cov_arr * 0.95));
                    }

                    // 6. Bottom-left counter flip arrow
                    let d_arr2 = sd_segment(px, py, 7.6, 20.0, 7.6, 23.4)
                        .min(sd_segment(px, py, 7.6, 23.4, 11.4, 23.4))
                        .min(sd_segment(px, py, 7.6, 23.4, 9.4, 21.6))
                        - 0.52;
                    let cov_arr2 = smoothstep(aa, -aa, d_arr2);
                    if cov_arr2 > 0.001 {
                        col = blend(col, (56.0, 189.0, 248.0, cov_arr2 * 0.95));
                    }

                    acc.0 += col.0 * col.3;
                    acc.1 += col.1 * col.3;
                    acc.2 += col.2 * col.3;
                    acc.3 += col.3;
                }
            }
            let samples = (ss * ss) as f32;
            let a = (acc.3 / samples).clamp(0.0, 1.0);
            let dst_y = size - 1 - y; // DIB is bottom-up
            let idx = (dst_y * size + x) * 4;
            if a > 0.001 {
                bgra[idx] = (acc.2 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 1] = (acc.1 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 2] = (acc.0 / acc.3).round().clamp(0.0, 255.0) as u8;
                bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    // BITMAPINFOHEADER (40 bytes) + XOR BGRA + 1-bpp AND mask (DWORD-aligned rows)
    let and_stride = ((size + 31) / 32) * 4;
    let and_size = and_stride * size;
    let mut dib = Vec::with_capacity(40 + bgra.len() + and_size);
    dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
    dib.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    dib.extend_from_slice(&((bgra.len() + and_size) as u32).to_le_bytes()); // biSizeImage
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&bgra);
    dib.resize(dib.len() + and_size, 0);
    dib
}

fn pad4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn push_utf16_nul(buf: &mut Vec<u8>, s: &str) {
    for unit in s.encode_utf16().chain(std::iter::once(0u16)) {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
}

fn build_ver_node(
    key: &str,
    w_type: u16,
    value_len: u16,
    value: &[u8],
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut node = Vec::new();
    node.extend_from_slice(&0u16.to_le_bytes()); // wLength placeholder
    node.extend_from_slice(&value_len.to_le_bytes());
    node.extend_from_slice(&w_type.to_le_bytes());
    push_utf16_nul(&mut node, key);
    pad4(&mut node);
    if !value.is_empty() {
        node.extend_from_slice(value);
        if !children.is_empty() {
            pad4(&mut node);
        }
    }
    for (i, child) in children.iter().enumerate() {
        node.extend_from_slice(child);
        if i + 1 < children.len() {
            pad4(&mut node);
        }
    }
    let total_len = node.len() as u16;
    node[0..2].copy_from_slice(&total_len.to_le_bytes());
    node
}

fn build_ver_string(key: &str, val: &str) -> Vec<u8> {
    let units: Vec<u16> = val.encode_utf16().chain(std::iter::once(0u16)).collect();
    let mut bytes = Vec::with_capacity(units.len() * 2);
    for u in &units {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    build_ver_node(key, 1, units.len() as u16, &bytes, &[])
}

fn build_version_info_bytes() -> Vec<u8> {
    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());
    let mut parts = pkg_ver.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(1);
    let patch = parts.next().unwrap_or(0);
    let build = 0u16;
    let file_ver_str = format!("{major}.{minor}.{patch}.{build}");

    let ver_ms: u32 = ((major as u32) << 16) | (minor as u32);
    let ver_ls: u32 = ((patch as u32) << 16) | (build as u32);

    // VS_FIXEDFILEINFO (52 bytes)
    let mut fixed = Vec::with_capacity(52);
    fixed.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes()); // dwSignature
    fixed.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // dwStrucVersion
    fixed.extend_from_slice(&ver_ms.to_le_bytes()); // dwFileVersionMS
    fixed.extend_from_slice(&ver_ls.to_le_bytes()); // dwFileVersionLS
    fixed.extend_from_slice(&ver_ms.to_le_bytes()); // dwProductVersionMS
    fixed.extend_from_slice(&ver_ls.to_le_bytes()); // dwProductVersionLS
    fixed.extend_from_slice(&0x0000_003Fu32.to_le_bytes()); // dwFileFlagsMask
    fixed.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileFlags
    fixed.extend_from_slice(&0x0004_0004u32.to_le_bytes()); // dwFileOS (VOS_NT_WINDOWS32)
    fixed.extend_from_slice(&0x0000_0001u32.to_le_bytes()); // dwFileType (VFT_APP)
    fixed.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileSubtype
    fixed.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileDateMS
    fixed.extend_from_slice(&0x0000_0000u32.to_le_bytes()); // dwFileDateLS

    let strings = vec![
        build_ver_string("CompanyName", "DiM-SoTiS"),
        build_ver_string(
            "FileDescription",
            "KeyFlip — Private Zero-Network Keyboard Layout Switcher",
        ),
        build_ver_string("FileVersion", &file_ver_str),
        build_ver_string("InternalName", "keyflip"),
        build_ver_string("LegalCopyright", "Copyright © 2026 DiM-SoTiS"),
        build_ver_string("OriginalFilename", "keyflip.exe"),
        build_ver_string("ProductName", "KeyFlip"),
        build_ver_string("ProductVersion", &pkg_ver),
        build_ver_string(
            "Comments",
            "https://github.com/88888x88888x88888-ops/keyflip",
        ),
    ];

    // 0000 = Language Neutral, 04B0 = Unicode (UTF-16)
    let string_table = build_ver_node("000004B0", 1, 0, &[], &strings);
    let string_file_info = build_ver_node("StringFileInfo", 1, 0, &[], &[string_table]);

    let mut translation = Vec::with_capacity(4);
    translation.extend_from_slice(&0x0000u16.to_le_bytes()); // Language Neutral
    translation.extend_from_slice(&0x04B0u16.to_le_bytes()); // Unicode CP 1200
    let var_node = build_ver_node("Translation", 0, 4, &translation, &[]);
    let var_file_info = build_ver_node("VarFileInfo", 1, 0, &[], &[var_node]);

    build_ver_node(
        "VS_VERSION_INFO",
        0,
        fixed.len() as u16,
        &fixed,
        &[string_file_info, var_file_info],
    )
}

fn push_res_record(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&0x1030u16.to_le_bytes()); // MemoryFlags
    out.extend_from_slice(&0x0409u16.to_le_bytes()); // LanguageId (en-US)
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_res_bytes() -> Vec<u8> {
    let mut res = Vec::new();
    // Standard 32-byte empty .res header record
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    res.extend_from_slice(&0xFFFFu16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0xFFFFu16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());

    let sizes: [usize; 4] = [16, 32, 48, 256];
    let mut grp = Vec::new();
    grp.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    grp.extend_from_slice(&1u16.to_le_bytes()); // idType = 1 (ICON)
    grp.extend_from_slice(&(sizes.len() as u16).to_le_bytes()); // idCount

    for (idx, &sz) in sizes.iter().enumerate() {
        let icon_id = (idx + 1) as u16;
        let dib = render_icon_dib(sz);
        push_res_record(&mut res, 3 /* RT_ICON */, icon_id, &dib);

        let dim_byte = if sz >= 256 { 0u8 } else { sz as u8 };
        grp.push(dim_byte);
        grp.push(dim_byte);
        grp.push(0);
        grp.push(0);
        grp.extend_from_slice(&1u16.to_le_bytes());
        grp.extend_from_slice(&32u16.to_le_bytes());
        grp.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        grp.extend_from_slice(&icon_id.to_le_bytes());
    }

    push_res_record(&mut res, 14 /* RT_GROUP_ICON */, 1, &grp);
    let ver = build_version_info_bytes();
    push_res_record(&mut res, 16 /* RT_VERSION */, 1, &ver);
    res
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let res_path = out_dir.join("app_icon.res");
        let bytes = build_res_bytes();
        fs::write(&res_path, bytes).expect("write app_icon.res");
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}
