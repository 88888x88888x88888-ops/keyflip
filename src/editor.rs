//! Built-in TempoHUD Frosted Glass Snippets Editor window (`Canvas32` chrome +
//! dark-themed Win32 `EDIT` controls for trigger, search, and multiline replacement).

use crate::glass::{
    Canvas32, Rect, RgbaCol, TextAlign, UiIcon, ACCENT_AMBER, ACCENT_MINT, ACCENT_ROSE,
    ACCENT_SKY, EXIT_BG, EXIT_BG_HOVER, EXIT_RIM, GLASS_BASE, GLASS_CARD, GLASS_CARD_HOVER,
    GLASS_DIVIDER, GLASS_PILL_BG, GLASS_PILL_HOVER, GLASS_RIM, GLASS_TOP_RIM, TEXT_EYEBROW,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, TEXT_TITLE,
};
use crate::i18n::{strings, Lang};
use crate::snippets::{filter_snippets, Snippet};

pub const EDITOR_WIDTH: i32 = 560;
pub const EDITOR_HEIGHT: i32 = 480;
const HEADER_H: i32 = 44;
const LIST_ITEM_H: i32 = 35;
pub const LIST_VISIBLE_ROWS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorControlId {
    Close,
    OpenFile,
    NewSnippet,
    InsertCursor,
    Save,
    Delete,
    ListItem(usize),
}

#[derive(Clone, Debug)]
pub struct EditorHit {
    pub id: EditorControlId,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct EditorViewModel {
    pub lang: Lang,
    pub snippets: Vec<Snippet>,
    pub search_query: String,
    pub scroll_offset: usize,
    pub editing_trigger: Option<String>,
    pub notice: Option<(String, bool)>, // (message, is_error)
    pub hovered: Option<EditorControlId>,
}

pub struct EditorLayout {
    pub hits: Vec<EditorHit>,
    pub close_btn: Rect,
    pub open_file_btn: Rect,
    pub list_card: Rect,
    pub search_box: Rect,
    pub search_edit: Rect,
    pub list_viewport: Rect,
    pub new_btn: Rect,
    pub form_card: Rect,
    pub trigger_box: Rect,
    pub trigger_edit: Rect,
    pub cursor_btn: Rect,
    pub repl_box: Rect,
    pub repl_edit: Rect,
    pub save_btn: Rect,
    pub delete_btn: Rect,
    pub filtered_indices: Vec<usize>,
    pub max_scroll: usize,
}

pub fn compute_editor_layout(vm: &EditorViewModel) -> EditorLayout {
    let mut hits = Vec::new();

    let close_btn = Rect::new(EDITOR_WIDTH - 40, 9, EDITOR_WIDTH - 14, 35);
    let open_file_btn = Rect::new(EDITOR_WIDTH - 150, 9, EDITOR_WIDTH - 48, 35);
    hits.push(EditorHit {
        id: EditorControlId::OpenFile,
        rect: open_file_btn,
    });
    hits.push(EditorHit {
        id: EditorControlId::Close,
        rect: close_btn,
    });

    let list_card = Rect::new(14, HEADER_H + 10, 234, EDITOR_HEIGHT - 14);
    let search_box = Rect::new(22, HEADER_H + 18, 226, HEADER_H + 48);
    let search_edit = Rect::new(30, HEADER_H + 24, 218, HEADER_H + 42);
    let list_viewport = Rect::new(20, HEADER_H + 54, 228, HEADER_H + 54 + (LIST_VISIBLE_ROWS as i32) * LIST_ITEM_H);
    let new_btn = Rect::new(22, EDITOR_HEIGHT - 50, 226, EDITOR_HEIGHT - 22);
    hits.push(EditorHit {
        id: EditorControlId::NewSnippet,
        rect: new_btn,
    });

    let filtered = filter_snippets(&vm.snippets, &vm.search_query);
    let max_scroll = filtered.len().saturating_sub(LIST_VISIBLE_ROWS);
    let clamped_scroll = vm.scroll_offset.min(max_scroll);
    let filtered_indices: Vec<usize> = filtered.iter().map(|(idx, _)| *idx).collect();

    for (vis_i, &(orig_idx, _)) in filtered
        .iter()
        .skip(clamped_scroll)
        .take(LIST_VISIBLE_ROWS)
        .enumerate()
    {
        let top = list_viewport.top + (vis_i as i32) * LIST_ITEM_H;
        let rc = Rect::new(list_viewport.left, top, list_viewport.right, top + LIST_ITEM_H - 2);
        hits.push(EditorHit {
            id: EditorControlId::ListItem(orig_idx),
            rect: rc,
        });
    }

    let form_card = Rect::new(244, HEADER_H + 10, EDITOR_WIDTH - 14, EDITOR_HEIGHT - 14);
    let trigger_box = Rect::new(256, HEADER_H + 56, EDITOR_WIDTH - 26, HEADER_H + 88);
    let trigger_edit = Rect::new(264, HEADER_H + 63, EDITOR_WIDTH - 34, HEADER_H + 81);
    let cursor_btn = Rect::new(EDITOR_WIDTH - 118, HEADER_H + 98, EDITOR_WIDTH - 26, HEADER_H + 122);
    let repl_box = Rect::new(256, HEADER_H + 128, EDITOR_WIDTH - 26, EDITOR_HEIGHT - 96);
    let repl_edit = Rect::new(264, HEADER_H + 135, EDITOR_WIDTH - 34, EDITOR_HEIGHT - 103);

    let save_btn = Rect::new(256, EDITOR_HEIGHT - 50, 410, EDITOR_HEIGHT - 22);
    let delete_btn = Rect::new(418, EDITOR_HEIGHT - 50, EDITOR_WIDTH - 26, EDITOR_HEIGHT - 22);

    hits.push(EditorHit {
        id: EditorControlId::InsertCursor,
        rect: cursor_btn,
    });
    hits.push(EditorHit {
        id: EditorControlId::Save,
        rect: save_btn,
    });
    if vm.editing_trigger.is_some() {
        hits.push(EditorHit {
            id: EditorControlId::Delete,
            rect: delete_btn,
        });
    }

    EditorLayout {
        hits,
        close_btn,
        open_file_btn,
        list_card,
        search_box,
        search_edit,
        list_viewport,
        new_btn,
        form_card,
        trigger_box,
        trigger_edit,
        cursor_btn,
        repl_box,
        repl_edit,
        save_btn,
        delete_btn,
        filtered_indices,
        max_scroll,
    }
}

pub fn editor_hit_test(vm: &EditorViewModel, x: i32, y: i32) -> Option<EditorControlId> {
    let layout = compute_editor_layout(vm);
    for h in layout.hits.iter().rev() {
        if h.rect.contains(x, y) {
            return Some(h.id);
        }
    }
    None
}

fn single_line_preview(text: &str, max_chars: usize) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    if flat.chars().count() <= max_chars {
        return flat;
    }
    let mut out: String = flat.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn render_editor_to_canvas(vm: &EditorViewModel) -> Canvas32 {
    let layout = compute_editor_layout(vm);
    let s = strings(vm.lang);
    let mut c = Canvas32::new(EDITOR_WIDTH, EDITOR_HEIGHT, GLASS_BASE);
    c.fill_rect(Rect::new(0, 0, EDITOR_WIDTH, 1), GLASS_TOP_RIM);

    // Header
    c.draw_icon(UiIcon::KeyFlipLogo, 24.0, 22.0, 20.0, TEXT_TITLE);
    c.draw_text(
        Rect::new(40, 8, 260, 36),
        s.ed_title,
        14,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_TITLE,
    );
    let cnt_str = format!("{}", vm.snippets.len());
    let cnt_pill = Rect::new(220, 12, 256, 32);
    c.fill_round_rect(cnt_pill, 7.0, Some(GLASS_PILL_BG), Some(GLASS_RIM));
    c.draw_text(cnt_pill, &cnt_str, 11, 600, true, TextAlign::Center, false, ACCENT_SKY);

    c.fill_round_rect(
        layout.open_file_btn,
        8.0,
        Some(if vm.hovered == Some(EditorControlId::OpenFile) {
            GLASS_PILL_HOVER
        } else {
            GLASS_PILL_BG
        }),
        Some(GLASS_RIM),
    );
    c.draw_text(
        layout.open_file_btn,
        s.ed_btn_open_file,
        11,
        600,
        false,
        TextAlign::Center,
        false,
        TEXT_SECONDARY,
    );

    c.fill_round_rect(
        layout.close_btn,
        8.0,
        Some(if vm.hovered == Some(EditorControlId::Close) {
            EXIT_BG_HOVER
        } else {
            GLASS_PILL_BG
        }),
        Some(if vm.hovered == Some(EditorControlId::Close) {
            EXIT_RIM
        } else {
            GLASS_RIM
        }),
    );
    c.draw_icon(
        UiIcon::Close,
        (layout.close_btn.left + layout.close_btn.right) as f32 / 2.0,
        (layout.close_btn.top + layout.close_btn.bottom) as f32 / 2.0,
        12.0,
        if vm.hovered == Some(EditorControlId::Close) {
            ACCENT_ROSE
        } else {
            TEXT_SECONDARY
        },
    );

    c.fill_rect(Rect::new(0, HEADER_H, EDITOR_WIDTH, HEADER_H + 1), GLASS_DIVIDER);

    // Left Column: Search + Scrollable List + "+ New"
    c.fill_round_rect(layout.list_card, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
    let input_bg = RgbaCol::rgba(18, 23, 34, 245);
    c.fill_round_rect(layout.search_box, 8.0, Some(input_bg), Some(GLASS_RIM));

    let clamped_scroll = vm.scroll_offset.min(layout.max_scroll);
    if layout.filtered_indices.is_empty() {
        c.draw_text(
            Rect::new(
                layout.list_viewport.left + 8,
                layout.list_viewport.top + 16,
                layout.list_viewport.right - 8,
                layout.list_viewport.top + 48,
            ),
            s.ed_empty_list,
            12,
            400,
            false,
            TextAlign::Center,
            false,
            TEXT_MUTED,
        );
    } else {
        for (vis_i, &orig_idx) in layout
            .filtered_indices
            .iter()
            .skip(clamped_scroll)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            let snip = &vm.snippets[orig_idx];
            let top = layout.list_viewport.top + (vis_i as i32) * LIST_ITEM_H;
            let row_rc = Rect::new(
                layout.list_viewport.left,
                top,
                layout.list_viewport.right,
                top + LIST_ITEM_H - 2,
            );
            let is_selected = vm.editing_trigger.as_deref() == Some(snip.trigger.as_str());
            let is_hov = vm.hovered == Some(EditorControlId::ListItem(orig_idx));

            if is_selected {
                c.fill_round_rect(
                    row_rc,
                    8.0,
                    Some(RgbaCol::rgba(56, 189, 248, 34)),
                    Some(RgbaCol::rgba(56, 189, 248, 90)),
                );
                c.fill_round_rect(
                    Rect::new(row_rc.left + 2, row_rc.top + 6, row_rc.left + 5, row_rc.bottom - 6),
                    1.5,
                    Some(ACCENT_SKY),
                    None,
                );
            } else if is_hov {
                c.fill_round_rect(row_rc, 8.0, Some(GLASS_CARD_HOVER), None);
            }

            let trig_preview = single_line_preview(&snip.trigger, 10);
            let trig_w = ((trig_preview.chars().count() as i32) * 7 + 14).clamp(32, 82);
            let trig_pill = Rect::new(row_rc.left + 8, row_rc.top + 6, row_rc.left + 8 + trig_w, row_rc.bottom - 6);
            c.fill_round_rect(trig_pill, 6.0, Some(GLASS_PILL_BG), Some(GLASS_RIM));
            c.draw_text(
                trig_pill,
                &trig_preview,
                11,
                600,
                true,
                TextAlign::Center,
                false,
                if is_selected { ACCENT_MINT } else { ACCENT_SKY },
            );

            let repl_prev = single_line_preview(&snip.replacement, 18);
            c.draw_text(
                Rect::new(trig_pill.right + 6, row_rc.top, row_rc.right - 6, row_rc.bottom),
                &repl_prev,
                11,
                400,
                false,
                TextAlign::Left,
                false,
                if is_selected { TEXT_PRIMARY } else { TEXT_SECONDARY },
            );
        }
    }

    c.fill_round_rect(
        layout.new_btn,
        8.0,
        Some(if vm.hovered == Some(EditorControlId::NewSnippet) {
            GLASS_PILL_HOVER
        } else {
            GLASS_PILL_BG
        }),
        Some(GLASS_RIM),
    );
    c.draw_text(
        layout.new_btn,
        s.ed_new_btn,
        12,
        600,
        false,
        TextAlign::Center,
        false,
        ACCENT_MINT,
    );

    // Right Column: Form
    c.fill_round_rect(layout.form_card, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));

    let mode_label = if vm.editing_trigger.is_some() {
        s.ed_mode_edit
    } else {
        s.ed_mode_new
    };
    c.draw_text(
        Rect::new(256, HEADER_H + 18, 410, HEADER_H + 34),
        mode_label,
        10,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_EYEBROW,
    );

    if let Some((ref msg, is_err)) = vm.notice {
        c.draw_text(
            Rect::new(370, HEADER_H + 16, EDITOR_WIDTH - 26, HEADER_H + 34),
            msg,
            11,
            600,
            false,
            TextAlign::Right,
            false,
            if is_err { ACCENT_AMBER } else { ACCENT_MINT },
        );
    }

    c.draw_text(
        Rect::new(256, HEADER_H + 38, EDITOR_WIDTH - 26, HEADER_H + 54),
        s.ed_trigger_label,
        11,
        600,
        false,
        TextAlign::Left,
        false,
        TEXT_SECONDARY,
    );
    c.fill_round_rect(layout.trigger_box, 8.0, Some(input_bg), Some(GLASS_RIM));

    c.draw_text(
        Rect::new(256, HEADER_H + 102, EDITOR_WIDTH - 124, HEADER_H + 120),
        s.ed_repl_label,
        11,
        600,
        false,
        TextAlign::Left,
        false,
        TEXT_SECONDARY,
    );
    c.fill_round_rect(
        layout.cursor_btn,
        7.0,
        Some(if vm.hovered == Some(EditorControlId::InsertCursor) {
            GLASS_PILL_HOVER
        } else {
            GLASS_PILL_BG
        }),
        Some(GLASS_RIM),
    );
    c.draw_text(
        layout.cursor_btn,
        s.ed_insert_cursor,
        11,
        600,
        true,
        TextAlign::Center,
        false,
        ACCENT_SKY,
    );

    c.fill_round_rect(layout.repl_box, 8.0, Some(input_bg), Some(GLASS_RIM));

    c.draw_text(
        Rect::new(256, EDITOR_HEIGHT - 88, EDITOR_WIDTH - 26, EDITOR_HEIGHT - 56),
        s.ed_hint,
        11,
        400,
        false,
        TextAlign::Left,
        true,
        TEXT_MUTED,
    );

    let save_lbl = if vm.editing_trigger.is_some() {
        s.ed_btn_save
    } else {
        s.ed_btn_add
    };
    c.fill_round_rect(
        layout.save_btn,
        8.0,
        Some(if vm.hovered == Some(EditorControlId::Save) {
            RgbaCol::rgba(32, 92, 76, 235)
        } else {
            RgbaCol::rgba(22, 72, 60, 215)
        }),
        Some(RgbaCol::rgba(52, 211, 153, 140)),
    );
    c.draw_text(
        layout.save_btn,
        save_lbl,
        12,
        600,
        false,
        TextAlign::Center,
        false,
        ACCENT_MINT,
    );

    if vm.editing_trigger.is_some() {
        c.fill_round_rect(
            layout.delete_btn,
            8.0,
            Some(if vm.hovered == Some(EditorControlId::Delete) {
                EXIT_BG_HOVER
            } else {
                EXIT_BG
            }),
            Some(EXIT_RIM),
        );
        c.draw_text(
            layout.delete_btn,
            s.ed_btn_delete,
            12,
            600,
            false,
            TextAlign::Center,
            false,
            ACCENT_ROSE,
        );
    }

    c
}

#[cfg(windows)]
mod win32 {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use super::{
        compute_editor_layout, editor_hit_test, render_editor_to_canvas, EditorControlId,
        EditorViewModel, EDITOR_HEIGHT, EDITOR_WIDTH,
    };
    use crate::glass::{apply_frosted_backdrop, Rect};
    use crate::i18n::{strings, Lang};
    use crate::snippets::{delete_snippet, upsert_snippet, Snippet, SnippetError};

    type Hwnd = *mut c_void;
    type Hdc = *mut c_void;

    const EDITOR_CLASS: &str = "KeyFlipEditorClass";
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_CLIPCHILDREN: u32 = 0x0200_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const WS_EX_APPWINDOW: u32 = 0x0004_0000;

    const ES_AUTOHSCROLL: u32 = 0x0080;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_WANTRETURN: u32 = 0x1000;

    const EM_SETSEL: u32 = 0x00B1;
    const EM_REPLACESEL: u32 = 0x00C2;
    const EM_SETCUEBANNER: u32 = 0x1501;

    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETFONT: u32 = 0x0030;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_COMMAND: u32 = 0x0111;
    const WM_CTLCOLOREDIT: u32 = 0x0133;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_MOUSEWHEEL: u32 = 0x020A;

    const EN_CHANGE: usize = 0x0300;
    const HTCAPTION: isize = 2;
    const HTCLIENT: isize = 1;
    const IDC_ARROW: usize = 32512;
    const SPI_GETWORKAREA: u32 = 0x0030;
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOSIZE: u32 = 0x0001;

    const ID_EDIT_SEARCH: usize = 301;
    const ID_EDIT_TRIGGER: usize = 302;
    const ID_EDIT_REPL: usize = 303;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: extern "system" fn(Hwnd, u32, usize, isize) -> isize,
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
    struct PaintStruct {
        hdc: Hdc,
        f_erase: i32,
        rc_paint: Rect,
        f_restore: i32,
        f_inc_update: i32,
        rgb_reserved: [u8; 32],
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
            h_menu: *mut c_void,
            h_instance: *mut c_void,
            lp_param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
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
        fn BringWindowToTop(hwnd: Hwnd) -> i32;
        fn SetFocus(hwnd: Hwnd) -> Hwnd;
        fn IsDialogMessageW(h_dlg: Hwnd, lp_msg: *const c_void) -> i32;
        fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
        fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
        fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
        fn LoadCursorW(h_instance: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
        fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
        fn ScreenToClient(hwnd: Hwnd, lp_point: *mut Point) -> i32;
        fn SendMessageW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> i32;
        fn GetKeyState(n_virt_key: i32) -> i16;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
        fn SetTextColor(hdc: Hdc, color: u32) -> u32;
        fn SetBkColor(hdc: Hdc, color: u32) -> u32;
        fn CreateFontW(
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
        ) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn get_edit_text(hwnd: Hwnd) -> String {
        if hwnd.is_null() {
            return String::new();
        }
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied <= 0 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..copied as usize])
        }
    }

    fn set_edit_text(hwnd: Hwnd, text: &str) {
        if hwnd.is_null() {
            return;
        }
        let win_text = text.replace('\n', "\r\n");
        let w = to_wide(&win_text);
        unsafe {
            SetWindowTextW(hwnd, w.as_ptr());
        }
    }

    pub struct EditorCallbacks {
        pub load_snippets: fn() -> Vec<Snippet>,
        pub get_lang: fn() -> Lang,
        pub save_snippets: fn(Vec<Snippet>),
        pub open_file: fn(),
    }

    struct EditorWinState {
        hwnd: Hwnd,
        search_hwnd: Hwnd,
        trigger_hwnd: Hwnd,
        repl_hwnd: Hwnd,
        edit_brush: *mut c_void,
        edit_font: *mut c_void,
        vm: EditorViewModel,
        callbacks: EditorCallbacks,
    }

    thread_local! {
        static EDITOR_STATE: RefCell<Option<EditorWinState>> = const { RefCell::new(None) };
    }

    fn with_editor<R>(f: impl FnOnce(&mut EditorWinState) -> R) -> Option<R> {
        EDITOR_STATE.with(|cell| {
            let mut opt = cell.try_borrow_mut().ok()?;
            opt.as_mut().map(f)
        })
    }

    fn update_cue_banners(search_hwnd: Hwnd, trigger_hwnd: Hwnd, lang: Lang) {
        let s = strings(lang);
        let search_w = to_wide(s.ed_search_hint);
        let trig_w = to_wide(s.ed_trigger_hint);
        unsafe {
            if !search_hwnd.is_null() {
                SendMessageW(search_hwnd, EM_SETCUEBANNER, 1, search_w.as_ptr() as isize);
            }
            if !trigger_hwnd.is_null() {
                SendMessageW(trigger_hwnd, EM_SETCUEBANNER, 1, trig_w.as_ptr() as isize);
            }
        }
    }

    fn load_into_form(st: &mut EditorWinState, idx: usize) -> Option<(Hwnd, String, Hwnd, String)> {
        if let Some(snip) = st.vm.snippets.get(idx).cloned() {
            st.vm.editing_trigger = Some(snip.trigger.clone());
            st.vm.notice = None;
            return Some((st.trigger_hwnd, snip.trigger, st.repl_hwnd, snip.replacement));
        }
        None
    }

    fn clear_form_for_new(st: &mut EditorWinState) -> (Hwnd, Hwnd) {
        st.vm.editing_trigger = None;
        st.vm.notice = None;
        (st.trigger_hwnd, st.repl_hwnd)
    }

    fn apply_clear_form(trigger_hwnd: Hwnd, repl_hwnd: Hwnd, focus_trigger: bool) {
        set_edit_text(trigger_hwnd, "");
        set_edit_text(repl_hwnd, "");
        if focus_trigger {
            unsafe {
                if !trigger_hwnd.is_null() {
                    SetFocus(trigger_hwnd);
                }
            }
        }
    }

    fn save_current_form(trigger_hwnd: Hwnd, repl_hwnd: Hwnd) {
        let trig = get_edit_text(trigger_hwnd);
        let repl = get_edit_text(repl_hwnd);
        let to_save = with_editor(|st| {
            let s = strings(st.vm.lang);
            let old_trig = st.vm.editing_trigger.clone();
            match upsert_snippet(&mut st.vm.snippets, old_trig.as_deref(), &trig, &repl) {
                Ok(pos) => {
                    let saved_trig = st.vm.snippets[pos].trigger.clone();
                    st.vm.editing_trigger = Some(saved_trig);
                    st.vm.notice = Some((s.ed_saved.to_string(), false));
                    Some((st.callbacks.save_snippets, st.vm.snippets.clone()))
                }
                Err(err) => {
                    let msg = match err {
                        SnippetError::EmptyTrigger => s.ed_err_empty_trig,
                        SnippetError::InvalidTriggerChars => s.ed_err_bad_trig,
                        SnippetError::EmptyReplacement => s.ed_err_empty_repl,
                    };
                    st.vm.notice = Some((msg.to_string(), true));
                    None
                }
            }
        })
        .flatten();
        if let Some((cb, updated)) = to_save {
            cb(updated);
        }
    }

    fn delete_current_form() {
        let info = with_editor(|st| {
            let trig = st.vm.editing_trigger.clone()?;
            let s = strings(st.vm.lang);
            if delete_snippet(&mut st.vm.snippets, &trig) {
                let updated = st.vm.snippets.clone();
                let (th, rh) = clear_form_for_new(st);
                st.vm.notice = Some((s.ed_deleted.to_string(), false));
                return Some((st.callbacks.save_snippets, updated, th, rh));
            }
            None
        })
        .flatten();
        if let Some((cb, updated, th, rh)) = info {
            cb(updated);
            apply_clear_form(th, rh, true);
        }
    }

    fn handle_click(hwnd: Hwnd, ctrl: EditorControlId) -> bool {
        match ctrl {
            EditorControlId::Close => {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                false
            }
            EditorControlId::OpenFile => {
                if let Some(cb) = with_editor(|st| st.callbacks.open_file) {
                    cb();
                }
                false
            }
            EditorControlId::NewSnippet => {
                if let Some((th, rh)) = with_editor(clear_form_for_new) {
                    apply_clear_form(th, rh, true);
                }
                true
            }
            EditorControlId::InsertCursor => {
                let macro_info = with_editor(|st| {
                    (st.repl_hwnd, strings(st.vm.lang).ed_cursor_macro.to_string())
                });
                if let Some((repl_hwnd, macro_str)) = macro_info {
                    let w = to_wide(&macro_str);
                    unsafe {
                        if !repl_hwnd.is_null() {
                            SetFocus(repl_hwnd);
                            SendMessageW(repl_hwnd, EM_REPLACESEL, 1, w.as_ptr() as isize);
                        }
                    }
                }
                false
            }
            EditorControlId::Save => {
                if let Some((th, rh)) = with_editor(|st| (st.trigger_hwnd, st.repl_hwnd)) {
                    save_current_form(th, rh);
                }
                true
            }
            EditorControlId::Delete => {
                delete_current_form();
                true
            }
            EditorControlId::ListItem(idx) => {
                if let Some((th, trig, rh, repl)) = with_editor(|st| load_into_form(st, idx)).flatten() {
                    set_edit_text(th, &trig);
                    set_edit_text(rh, &repl);
                }
                true
            }
        }
    }

    extern "system" fn editor_wnd_proc(
        hwnd: Hwnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        match msg {
            WM_CREATE => return 0,
            WM_ERASEBKGND => return 1,
            WM_CLOSE => {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                return 0;
            }
            WM_NCHITTEST => {
                let sx = ((l_param as i32) & 0xFFFF) as i16 as i32;
                let sy = (((l_param as i32) >> 16) & 0xFFFF) as i16 as i32;
                let mut pt = Point { x: sx, y: sy };
                unsafe {
                    ScreenToClient(hwnd, &mut pt);
                }
                if pt.y >= 0 && pt.y < 44 {
                    let over_btn = with_editor(|st| {
                        let layout = compute_editor_layout(&st.vm);
                        layout.close_btn.contains(pt.x, pt.y)
                            || layout.open_file_btn.contains(pt.x, pt.y)
                    })
                    .unwrap_or(false);
                    if !over_btn {
                        return HTCAPTION;
                    }
                }
                return HTCLIENT;
            }
            WM_CTLCOLOREDIT => {
                let hdc = w_param as Hdc;
                unsafe {
                    SetTextColor(hdc, 0x00FB_F7F4);
                    SetBkColor(hdc, 0x0022_1712);
                }
                let brush = with_editor(|st| st.edit_brush).unwrap_or(null_mut());
                return brush as isize;
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                let code = (w_param >> 16) & 0xFFFF;
                if id == ID_EDIT_SEARCH && code == EN_CHANGE {
                    if let Some(search_hwnd) = with_editor(|st| st.search_hwnd) {
                        let q = get_edit_text(search_hwnd);
                        with_editor(|st| {
                            st.vm.search_query = q;
                            st.vm.scroll_offset = 0;
                        });
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                    return 0;
                }
            }
            WM_KEYDOWN => {
                if w_param == 0x1B {
                    unsafe {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                    return 0;
                }
                let ctrl_down = unsafe { (GetKeyState(0x11) as u16 & 0x8000) != 0 };
                if ctrl_down && w_param == 0x53 {
                    if let Some((th, rh)) = with_editor(|st| (st.trigger_hwnd, st.repl_hwnd)) {
                        save_current_form(th, rh);
                    }
                    unsafe {
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return 0;
                }
            }
            WM_MOUSEWHEEL => {
                let delta = ((w_param >> 16) as u16 as i16) as i32;
                let changed = with_editor(|st| {
                    let layout = compute_editor_layout(&st.vm);
                    if delta < 0 {
                        st.vm.scroll_offset = (st.vm.scroll_offset + 2).min(layout.max_scroll);
                        true
                    } else if delta > 0 {
                        st.vm.scroll_offset = st.vm.scroll_offset.saturating_sub(2);
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if changed {
                    unsafe {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                return 0;
            }
            WM_MOUSEMOVE => {
                let x = ((l_param as i32) & 0xFFFF) as i16 as i32;
                let y = (((l_param as i32) >> 16) & 0xFFFF) as i16 as i32;
                let changed = with_editor(|st| {
                    let next = editor_hit_test(&st.vm, x, y);
                    if st.vm.hovered != next {
                        st.vm.hovered = next;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
                if changed {
                    unsafe {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let x = ((l_param as i32) & 0xFFFF) as i16 as i32;
                let y = (((l_param as i32) >> 16) & 0xFFFF) as i16 as i32;
                if let Some(ctrl) = with_editor(|st| editor_hit_test(&st.vm, x, y)).flatten() {
                    if handle_click(hwnd, ctrl) {
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
                return 0;
            }
            WM_PAINT => unsafe {
                let mut ps: PaintStruct = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let canvas_opt = with_editor(|st| render_editor_to_canvas(&st.vm));
                if let Some(canvas) = canvas_opt {
                    canvas.present(hdc);
                }
                EndPaint(hwnd, &ps);
                return 0;
            },
            WM_DESTROY => {
                let old = EDITOR_STATE.with(|cell| cell.borrow_mut().take());
                if let Some(st) = old {
                    unsafe {
                        if !st.edit_brush.is_null() {
                            DeleteObject(st.edit_brush);
                        }
                        if !st.edit_font.is_null() {
                            DeleteObject(st.edit_font);
                        }
                    }
                }
                return 0;
            }
            _ => {}
        }
        unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
    }

    pub fn open_editor_window(
        start_new: bool,
        h_icon: *mut c_void,
        callbacks: EditorCallbacks,
    ) {
        let needs_create = EDITOR_STATE.with(|cell| cell.borrow().is_none());
        if needs_create {
            unsafe {
                let hinst = GetModuleHandleW(null());
                let arrow = LoadCursorW(null_mut(), IDC_ARROW as *const u16);
                let cls_w = to_wide(EDITOR_CLASS);
                let wc = WndClassW {
                    style: 0,
                    lpfn_wnd_proc: editor_wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinst,
                    h_icon,
                    h_cursor: arrow,
                    hbr_background: null_mut(),
                    lpsz_menu_name: null(),
                    lpsz_class_name: cls_w.as_ptr(),
                };
                RegisterClassW(&wc);

                let mut work = Rect::new(0, 0, 1920, 1040);
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    &mut work as *mut Rect as *mut c_void,
                    0,
                );
                let x = work.left + (work.width() - EDITOR_WIDTH) / 2;
                let y = work.top + (work.height() - EDITOR_HEIGHT) / 2;

                let title_w = to_wide("KeyFlip — Snippets Editor");
                let hwnd = CreateWindowExW(
                    WS_EX_APPWINDOW,
                    cls_w.as_ptr(),
                    title_w.as_ptr(),
                    WS_POPUP | WS_CLIPCHILDREN,
                    x,
                    y,
                    EDITOR_WIDTH,
                    EDITOR_HEIGHT,
                    null_mut(),
                    null_mut(),
                    hinst,
                    null_mut(),
                );
                if hwnd.is_null() {
                    return;
                }
                apply_frosted_backdrop(hwnd);

                let lang = (callbacks.get_lang)();
                let snippets = (callbacks.load_snippets)();
                let vm = EditorViewModel {
                    lang,
                    snippets,
                    search_query: String::new(),
                    scroll_offset: 0,
                    editing_trigger: None,
                    notice: None,
                    hovered: None,
                };
                let layout = compute_editor_layout(&vm);

                let edit_cls = to_wide("EDIT");
                let search_hwnd = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
                    layout.search_edit.left,
                    layout.search_edit.top,
                    layout.search_edit.width(),
                    layout.search_edit.height(),
                    hwnd,
                    ID_EDIT_SEARCH as *mut c_void,
                    hinst,
                    null_mut(),
                );
                let trigger_hwnd = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
                    layout.trigger_edit.left,
                    layout.trigger_edit.top,
                    layout.trigger_edit.width(),
                    layout.trigger_edit.height(),
                    hwnd,
                    ID_EDIT_TRIGGER as *mut c_void,
                    hinst,
                    null_mut(),
                );
                let repl_hwnd = CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    null(),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_TABSTOP
                        | WS_VSCROLL
                        | ES_MULTILINE
                        | ES_AUTOVSCROLL
                        | ES_WANTRETURN,
                    layout.repl_edit.left,
                    layout.repl_edit.top,
                    layout.repl_edit.width(),
                    layout.repl_edit.height(),
                    hwnd,
                    ID_EDIT_REPL as *mut c_void,
                    hinst,
                    null_mut(),
                );

                let font_face = to_wide("Segoe UI");
                let edit_font = CreateFontW(
                    -13,
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    font_face.as_ptr(),
                );
                for eh in [search_hwnd, trigger_hwnd, repl_hwnd] {
                    if !eh.is_null() && !edit_font.is_null() {
                        SendMessageW(eh, WM_SETFONT, edit_font as usize, 1);
                    }
                }
                let edit_brush = CreateSolidBrush(0x0022_1712);

                let st = EditorWinState {
                    hwnd,
                    search_hwnd,
                    trigger_hwnd,
                    repl_hwnd,
                    edit_brush,
                    edit_font,
                    vm,
                    callbacks,
                };
                EDITOR_STATE.with(|cell| {
                    *cell.borrow_mut() = Some(st);
                });
            }
        }

        // Update state inside a short borrow, then perform ALL Win32 calls after dropping the borrow
        // so synchronous WM_PAINT / WM_CTLCOLOREDIT / WM_NCHITTEST never hit a borrow conflict or deadlock.
        let prep = with_editor(|st| {
            let lang = (st.callbacks.get_lang)();
            st.vm.lang = lang;
            st.vm.snippets = (st.callbacks.load_snippets)();
            st.vm.notice = None;
            let form_action = if start_new || st.vm.snippets.is_empty() {
                let (th, rh) = clear_form_for_new(st);
                (true, th, String::new(), rh, String::new())
            } else if let Some((th, trig, rh, repl)) = load_into_form(st, 0) {
                (false, th, trig, rh, repl)
            } else {
                let (th, rh) = clear_form_for_new(st);
                (true, th, String::new(), rh, String::new())
            };
            (st.hwnd, st.search_hwnd, st.trigger_hwnd, lang, form_action)
        });

        if let Some((hwnd, search_hwnd, trigger_hwnd, lang, (is_new, th, trig, rh, repl))) = prep {
            update_cue_banners(search_hwnd, trigger_hwnd, lang);
            if is_new {
                apply_clear_form(th, rh, false);
            } else {
                set_edit_text(th, &trig);
                set_edit_text(rh, &repl);
            }
            unsafe {
                let mut work = Rect::new(0, 0, 1920, 1040);
                SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    &mut work as *mut Rect as *mut c_void,
                    0,
                );
                let x = work.left + (work.width() - EDITOR_WIDTH) / 2;
                let y = work.top + (work.height() - EDITOR_HEIGHT) / 2;
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOZORDER | SWP_NOSIZE,
                );
                ShowWindow(hwnd, SW_SHOW);
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                if start_new && !trigger_hwnd.is_null() {
                    SetFocus(trigger_hwnd);
                    SendMessageW(trigger_hwnd, EM_SETSEL, 0, -1);
                }
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    pub fn refresh_editor_if_open(lang: Lang, snippets: Vec<Snippet>) {
        let target = with_editor(|st| {
            st.vm.lang = lang;
            st.vm.snippets = snippets;
            (st.hwnd, st.search_hwnd, st.trigger_hwnd)
        });
        if let Some((hwnd, search_hwnd, trigger_hwnd)) = target {
            unsafe {
                if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
                    update_cue_banners(search_hwnd, trigger_hwnd, lang);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
        }
    }

    pub fn is_editor_foreground() -> bool {
        let hwnd = with_editor(|st| st.hwnd).unwrap_or(null_mut());
        if hwnd.is_null() {
            return false;
        }
        unsafe {
            let fg = GetForegroundWindow();
            !fg.is_null() && IsWindowVisible(hwnd) != 0 && fg == hwnd
        }
    }

    /// Processes Tab / Shift+Tab / Esc / Ctrl+S for the Snippets Editor when it is active.
    pub fn process_editor_message(msg_ptr: *const c_void, msg_id: u32, w_param: usize) -> bool {
        if msg_id != WM_KEYDOWN {
            return false;
        }
        let info = with_editor(|st| (st.hwnd, st.trigger_hwnd, st.repl_hwnd));
        let Some((hwnd, th, rh)) = info else {
            return false;
        };
        unsafe {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || GetForegroundWindow() != hwnd {
                return false;
            }
            if w_param == 0x1B {
                ShowWindow(hwnd, SW_HIDE);
                return true;
            }
            let ctrl_down = (GetKeyState(0x11) as u16 & 0x8000) != 0;
            if ctrl_down && w_param == 0x53 {
                save_current_form(th, rh);
                InvalidateRect(hwnd, null(), 0);
                return true;
            }
            if w_param == 0x09 {
                return IsDialogMessageW(hwnd, msg_ptr) != 0;
            }
            false
        }
    }
}

#[cfg(windows)]
pub use win32::{
    is_editor_foreground, open_editor_window, process_editor_message, refresh_editor_if_open,
    EditorCallbacks,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_layout_and_hit_test_cover_list_and_form() {
        let vm = EditorViewModel {
            lang: Lang::Ru,
            snippets: vec![
                Snippet {
                    trigger: "br".into(),
                    replacement: "Best regards,".into(),
                },
                Snippet {
                    trigger: "Су".into(),
                    replacement: "С уважением,".into(),
                },
            ],
            search_query: String::new(),
            scroll_offset: 0,
            editing_trigger: Some("br".into()),
            notice: None,
            hovered: None,
        };
        let layout = compute_editor_layout(&vm);

        assert_eq!(
            editor_hit_test(&vm, layout.new_btn.left + 10, layout.new_btn.top + 8),
            Some(EditorControlId::NewSnippet)
        );
        assert_eq!(
            editor_hit_test(&vm, layout.save_btn.left + 10, layout.save_btn.top + 8),
            Some(EditorControlId::Save)
        );
        assert_eq!(
            editor_hit_test(&vm, layout.delete_btn.left + 10, layout.delete_btn.top + 8),
            Some(EditorControlId::Delete)
        );
        assert_eq!(
            editor_hit_test(&vm, layout.cursor_btn.left + 10, layout.cursor_btn.top + 8),
            Some(EditorControlId::InsertCursor)
        );
        assert_eq!(
            editor_hit_test(
                &vm,
                layout.list_viewport.left + 16,
                layout.list_viewport.top + 10
            ),
            Some(EditorControlId::ListItem(0))
        );
    }
}
