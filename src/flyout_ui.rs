//! TempoHUD Frosted Translucent Glass flyout layout, hit-testing, and Canvas32 renderer
//! (shared deterministically by live Win32 WM_PAINT and `--render-screenshots`).

use crate::glass::{
    Canvas32, Rect, RgbaCol, TextAlign, UiIcon, ACCENT_AMBER, ACCENT_EMERALD, ACCENT_MINT,
    ACCENT_ROSE, ACCENT_SKY, EXIT_BG, EXIT_BG_HOVER, EXIT_RIM, GLASS_BASE, GLASS_CARD,
    GLASS_CARD_HOVER, GLASS_DIVIDER, GLASS_PILL_BG, GLASS_PILL_HOVER, GLASS_RIM, GLASS_TOP_RIM,
    SEG_ACTIVE_BG, SEG_ACTIVE_INK, SEG_TRACK, TEXT_EYEBROW, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, TEXT_TITLE,
};
use crate::hotkeys::{HotkeyConfig, HotkeySlot};
use crate::i18n::{strings, Lang};
use crate::updater::{current_version, UpdateState};

pub const FLYOUT_WIDTH: i32 = 392;
const PAD_X: i32 = 14;
const HEADER_H: i32 = 46;
const SWITCH_W: i32 = 34;
const SWITCH_H: i32 = 19;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleId {
    AutoSwitch,
    DoubleShift,
    CaretHud,
    DevShield,
    PrivacyPause,
    Sound,
    Snippets,
    SnippetsInPasswords,
    TrayFlags,
    Autostart,
    ElevatedTask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlId {
    LangRu,
    LangEn,
    PauseResume,
    AddException,
    ImportPunto,
    AddSnippet,
    OpenEditor,
    Toggle(ToggleId),
    About,
    Back,
    Update,
    GitHub,
    Exit,
    EditHotkey(HotkeySlot),
    ResetHotkeys,
}

#[derive(Clone, Debug)]
pub struct FlyoutViewModel {
    pub lang: Lang,
    pub about_open: bool,
    pub app_paused: bool,
    pub privacy_paused: bool,
    pub dev_shield_active: bool,
    pub auto_switch: bool,
    pub double_shift: bool,
    pub caret_hud: bool,
    pub dev_shield: bool,
    pub privacy_pause: bool,
    pub sound_enabled: bool,
    pub snippets_enabled: bool,
    pub snippets_in_passwords: bool,
    pub tray_flag_icons: bool,
    pub autostart: bool,
    pub elevated_task: bool,
    pub snippet_count: usize,
    pub import_notice: Option<String>,
    pub last_undone_token: Option<String>,
    pub update_state: UpdateState,
    pub hotkeys: HotkeyConfig,
    pub recording_hotkey: Option<HotkeySlot>,
    pub hovered: Option<ControlId>,
}

#[derive(Clone, Debug)]
pub struct HitRegion {
    pub id: ControlId,
    pub rect: Rect,
}

pub struct FlyoutLayout {
    pub height: i32,
    pub hits: Vec<HitRegion>,
    pub status_card: Rect,
    pub undo_card: Option<Rect>,
    pub engine_card: Rect,
    pub engine_rows: [(ToggleId, Rect, bool); 6],
    pub snippets_card: Rect,
    pub snippets_rows: [(ToggleId, Rect, bool); 2],
    pub snippets_actions_row: Rect,
    pub import_btn: Rect,
    pub add_snippet_btn: Rect,
    pub open_editor_btn: Rect,
    pub system_card: Rect,
    pub system_rows: [(ToggleId, Rect, bool); 3],
    pub about_privacy_card: Rect,
    pub about_hotkeys_card: Rect,
    pub about_meta_card: Rect,
    pub footer_y: i32,
}

pub fn compute_layout(vm: &FlyoutViewModel) -> FlyoutLayout {
    let mut hits = Vec::new();
    let empty_rc = Rect::new(0, 0, 0, 0);

    // Header RU | EN segmented pill
    let lang_track = Rect::new(FLYOUT_WIDTH - PAD_X - 64, 11, FLYOUT_WIDTH - PAD_X, 35);
    hits.push(HitRegion {
        id: ControlId::LangRu,
        rect: Rect::new(lang_track.left + 2, lang_track.top + 2, lang_track.left + 32, lang_track.bottom - 2),
    });
    hits.push(HitRegion {
        id: ControlId::LangEn,
        rect: Rect::new(lang_track.left + 32, lang_track.top + 2, lang_track.right - 2, lang_track.bottom - 2),
    });

    if vm.about_open {
        let mut y = HEADER_H + 10;
        let about_privacy_card = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 92);
        y += 92 + 10;

        let about_hotkeys_card = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 144);
        let reset_hk_rc = Rect::new(about_hotkeys_card.right - 74, about_hotkeys_card.top + 6, about_hotkeys_card.right - 10, about_hotkeys_card.top + 26);
        hits.push(HitRegion {
            id: ControlId::ResetHotkeys,
            rect: reset_hk_rc,
        });
        let slots = [
            HotkeySlot::ConvertWord,
            HotkeySlot::ConvertSelection,
            HotkeySlot::TranslitSelection,
            HotkeySlot::FixCaps,
        ];
        for (idx, slot) in slots.iter().enumerate() {
            let ry = about_hotkeys_card.top + 32 + (idx as i32) * 26;
            let kpill = Rect::new(about_hotkeys_card.left + 12, ry + 2, about_hotkeys_card.left + 142, ry + 22);
            hits.push(HitRegion {
                id: ControlId::EditHotkey(*slot),
                rect: kpill,
            });
        }
        y += 144 + 10;

        let about_meta_card = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 48);
        let upd_btn = Rect::new(FLYOUT_WIDTH - PAD_X - 166, y + 10, FLYOUT_WIDTH - PAD_X - 10, y + 38);
        hits.push(HitRegion {
            id: ControlId::Update,
            rect: upd_btn,
        });
        y += 48 + 12;

        let footer_y = y;
        let back_rc = Rect::new(PAD_X, footer_y, PAD_X + 102, footer_y + 32);
        let gh_rc = Rect::new(PAD_X + 110, footer_y, FLYOUT_WIDTH - PAD_X - 88, footer_y + 32);
        let exit_rc = Rect::new(FLYOUT_WIDTH - PAD_X - 80, footer_y, FLYOUT_WIDTH - PAD_X, footer_y + 32);
        hits.push(HitRegion { id: ControlId::Back, rect: back_rc });
        hits.push(HitRegion { id: ControlId::GitHub, rect: gh_rc });
        hits.push(HitRegion { id: ControlId::Exit, rect: exit_rc });

        return FlyoutLayout {
            height: footer_y + 32 + 14,
            hits,
            status_card: empty_rc,
            undo_card: None,
            engine_card: empty_rc,
            engine_rows: [(ToggleId::AutoSwitch, empty_rc, false); 6],
            snippets_card: empty_rc,
            snippets_rows: [(ToggleId::Snippets, empty_rc, false); 2],
            snippets_actions_row: empty_rc,
            import_btn: empty_rc,
            add_snippet_btn: empty_rc,
            open_editor_btn: empty_rc,
            system_card: empty_rc,
            system_rows: [(ToggleId::TrayFlags, empty_rc, false); 3],
            about_privacy_card,
            about_hotkeys_card,
            about_meta_card,
            footer_y,
        };
    }

    let mut y = HEADER_H + 8;
    let status_card = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 44);
    let pause_btn = Rect::new(FLYOUT_WIDTH - PAD_X - 92, y + 8, FLYOUT_WIDTH - PAD_X - 10, y + 36);
    hits.push(HitRegion {
        id: ControlId::PauseResume,
        rect: pause_btn,
    });
    y += 44 + 6;

    let undo_card = if vm.last_undone_token.is_some() {
        let rc = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 38);
        let btn = Rect::new(FLYOUT_WIDTH - PAD_X - 114, y + 6, FLYOUT_WIDTH - PAD_X - 10, y + 32);
        hits.push(HitRegion {
            id: ControlId::AddException,
            rect: btn,
        });
        y += 38 + 6;
        Some(rc)
    } else {
        None
    };

    // Section 1: Switching & Protection
    y += 16;
    let engine_top = y;
    let specs: [(ToggleId, i32, bool); 6] = [
        (ToggleId::AutoSwitch, 39, true),
        (ToggleId::DoubleShift, 39, true),
        (ToggleId::CaretHud, 39, true),
        (ToggleId::DevShield, 39, true),
        (ToggleId::PrivacyPause, 39, true),
        (ToggleId::Sound, 32, false),
    ];
    let mut engine_rows = [(ToggleId::AutoSwitch, empty_rc, false); 6];
    for (i, (tid, rh, has_sub)) in specs.iter().enumerate() {
        let row_rc = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + *rh);
        engine_rows[i] = (*tid, row_rc, *has_sub);
        hits.push(HitRegion {
            id: ControlId::Toggle(*tid),
            rect: row_rc,
        });
        y += *rh;
    }
    let engine_card = Rect::new(PAD_X, engine_top, FLYOUT_WIDTH - PAD_X, y);
    y += 8;

    // Section 2: Auto-Replacement (Snippets)
    y += 16;
    let snip_top = y;
    let snip_specs: [(ToggleId, i32, bool); 2] = [
        (ToggleId::Snippets, 39, true),
        (ToggleId::SnippetsInPasswords, 39, true),
    ];
    let mut snippets_rows = [(ToggleId::Snippets, empty_rc, false); 2];
    for (i, (tid, rh, has_sub)) in snip_specs.iter().enumerate() {
        let row_rc = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + *rh);
        snippets_rows[i] = (*tid, row_rc, *has_sub);
        hits.push(HitRegion {
            id: ControlId::Toggle(*tid),
            rect: row_rc,
        });
        y += *rh;
    }
    let snippets_actions_row = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + 36);
    let import_btn = Rect::new(PAD_X + 10, y + 5, PAD_X + 120, y + 31);
    let add_snippet_btn = Rect::new(PAD_X + 126, y + 5, PAD_X + 222, y + 31);
    let open_editor_btn = Rect::new(PAD_X + 228, y + 5, FLYOUT_WIDTH - PAD_X - 10, y + 31);
    hits.push(HitRegion {
        id: ControlId::ImportPunto,
        rect: import_btn,
    });
    hits.push(HitRegion {
        id: ControlId::AddSnippet,
        rect: add_snippet_btn,
    });
    hits.push(HitRegion {
        id: ControlId::OpenEditor,
        rect: open_editor_btn,
    });
    y += 36;
    let snippets_card = Rect::new(PAD_X, snip_top, FLYOUT_WIDTH - PAD_X, y);
    y += 8;

    // Section 3: System
    y += 16;
    let sys_top = y;
    let sys_specs: [(ToggleId, i32, bool); 3] = [
        (ToggleId::TrayFlags, 32, false),
        (ToggleId::Autostart, 32, false),
        (ToggleId::ElevatedTask, 39, true),
    ];
    let mut system_rows = [(ToggleId::TrayFlags, empty_rc, false); 3];
    for (i, (tid, rh, has_sub)) in sys_specs.iter().enumerate() {
        let row_rc = Rect::new(PAD_X, y, FLYOUT_WIDTH - PAD_X, y + *rh);
        system_rows[i] = (*tid, row_rc, *has_sub);
        hits.push(HitRegion {
            id: ControlId::Toggle(*tid),
            rect: row_rc,
        });
        y += *rh;
    }
    let system_card = Rect::new(PAD_X, sys_top, FLYOUT_WIDTH - PAD_X, y);
    y += 10;

    let footer_y = y;
    let about_rc = Rect::new(PAD_X, footer_y, PAD_X + 96, footer_y + 30);
    let upd_rc = Rect::new(PAD_X + 104, footer_y, PAD_X + 278, footer_y + 30);
    let exit_rc = Rect::new(PAD_X + 286, footer_y, FLYOUT_WIDTH - PAD_X, footer_y + 30);
    hits.push(HitRegion { id: ControlId::About, rect: about_rc });
    hits.push(HitRegion { id: ControlId::Update, rect: upd_rc });
    hits.push(HitRegion { id: ControlId::Exit, rect: exit_rc });

    FlyoutLayout {
        height: footer_y + 30 + 12,
        hits,
        status_card,
        undo_card,
        engine_card,
        engine_rows,
        snippets_card,
        snippets_rows,
        snippets_actions_row,
        import_btn,
        add_snippet_btn,
        open_editor_btn,
        system_card,
        system_rows,
        about_privacy_card: empty_rc,
        about_hotkeys_card: empty_rc,
        about_meta_card: empty_rc,
        footer_y,
    }
}

pub fn hit_test(vm: &FlyoutViewModel, x: i32, y: i32) -> Option<ControlId> {
    let layout = compute_layout(vm);
    for h in layout.hits.iter().rev() {
        if h.rect.contains(x, y) {
            return Some(h.id);
        }
    }
    None
}

fn draw_pill_button_size(
    c: &mut Canvas32,
    rc: Rect,
    text: &str,
    font_px: i32,
    bg: RgbaCol,
    border: RgbaCol,
    fg: RgbaCol,
) {
    c.fill_round_rect(rc, 8.0, Some(bg), Some(border));
    c.draw_text(rc, text, font_px, 600, false, TextAlign::Center, false, fg);
}

fn draw_pill_button(
    c: &mut Canvas32,
    rc: Rect,
    text: &str,
    bg: RgbaCol,
    border: RgbaCol,
    fg: RgbaCol,
) {
    draw_pill_button_size(c, rc, text, 12, bg, border, fg);
}

fn toggle_value(vm: &FlyoutViewModel, id: ToggleId) -> bool {
    match id {
        ToggleId::AutoSwitch => vm.auto_switch,
        ToggleId::DoubleShift => vm.double_shift,
        ToggleId::CaretHud => vm.caret_hud,
        ToggleId::DevShield => vm.dev_shield,
        ToggleId::PrivacyPause => vm.privacy_pause,
        ToggleId::Sound => vm.sound_enabled,
        ToggleId::Snippets => vm.snippets_enabled,
        ToggleId::SnippetsInPasswords => vm.snippets_in_passwords,
        ToggleId::TrayFlags => vm.tray_flag_icons,
        ToggleId::Autostart => vm.autostart,
        ToggleId::ElevatedTask => vm.elevated_task,
    }
}

fn toggle_labels<'a>(id: ToggleId, s: &'a crate::i18n::Strings) -> (&'a str, Option<&'a str>) {
    match id {
        ToggleId::AutoSwitch => (s.opt_auto_switch, Some(s.opt_auto_switch_sub)),
        ToggleId::DoubleShift => (s.opt_double_shift, Some(s.opt_double_shift_sub)),
        ToggleId::CaretHud => (s.opt_caret_hud, Some(s.opt_caret_hud_sub)),
        ToggleId::DevShield => (s.opt_dev_shield, Some(s.opt_dev_shield_sub)),
        ToggleId::PrivacyPause => (s.opt_privacy_pause, Some(s.opt_privacy_pause_sub)),
        ToggleId::Sound => (s.opt_sound, None),
        ToggleId::Snippets => (s.opt_snippets, Some(s.opt_snippets_sub)),
        ToggleId::SnippetsInPasswords => (s.opt_snippets_pw, Some(s.opt_snippets_pw_sub)),
        ToggleId::TrayFlags => (s.opt_tray_flags, None),
        ToggleId::Autostart => (s.opt_autostart, None),
        ToggleId::ElevatedTask => (s.opt_elevated_task, Some(s.opt_elevated_task_sub)),
    }
}

fn draw_toggle_rows(
    c: &mut Canvas32,
    vm: &FlyoutViewModel,
    s: &crate::i18n::Strings,
    rows: &[(ToggleId, Rect, bool)],
) {
    for (idx, (tid, rrc, has_sub)) in rows.iter().enumerate() {
        let hovered = vm.hovered == Some(ControlId::Toggle(*tid));
        if hovered {
            c.fill_round_rect(
                Rect::new(rrc.left + 2, rrc.top + 2, rrc.right - 2, rrc.bottom - 2),
                9.0,
                Some(GLASS_CARD_HOVER),
                None,
            );
        }
        if idx > 0 {
            c.fill_rect(Rect::new(rrc.left + 12, rrc.top, rrc.right - 12, rrc.top + 1), GLASS_DIVIDER);
        }
        let (title, sub) = toggle_labels(*tid, s);
        if *has_sub {
            c.draw_text(
                Rect::new(rrc.left + 12, rrc.top + 3, rrc.right - 56, rrc.top + 21),
                title,
                12,
                600,
                false,
                TextAlign::Left,
                false,
                TEXT_PRIMARY,
            );
            if let Some(sub_txt) = sub {
                c.draw_text(
                    Rect::new(rrc.left + 12, rrc.top + 20, rrc.right - 56, rrc.bottom - 3),
                    sub_txt,
                    11,
                    400,
                    false,
                    TextAlign::Left,
                    false,
                    TEXT_MUTED,
                );
            }
        } else {
            c.draw_text(
                Rect::new(rrc.left + 12, rrc.top, rrc.right - 56, rrc.bottom),
                title,
                12,
                600,
                false,
                TextAlign::Left,
                false,
                TEXT_PRIMARY,
            );
        }
        let sw_y = rrc.top + (rrc.height() - SWITCH_H) / 2;
        let sw_rc = Rect::new(rrc.right - 12 - SWITCH_W, sw_y, rrc.right - 12, sw_y + SWITCH_H);
        c.draw_toggle_switch(sw_rc, toggle_value(vm, *tid), hovered);
    }
}

fn update_button_label(vm: &FlyoutViewModel) -> String {
    let s = strings(vm.lang);
    match &vm.update_state {
        UpdateState::Idle => s.update_check.to_string(),
        UpdateState::Checking => s.update_checking.to_string(),
        UpdateState::UpToDate => s.update_uptodate.to_string(),
        UpdateState::Available { version, .. } => format!("{} {version}", s.update_available),
        UpdateState::Downloading => s.update_downloading.to_string(),
        UpdateState::Error => s.update_error.to_string(),
    }
}

/// Renders the entire KeyFlip TempoHUD Frosted Glass panel into a `Canvas32`.
pub fn render_flyout_to_canvas(vm: &FlyoutViewModel) -> Canvas32 {
    let layout = compute_layout(vm);
    let s = strings(vm.lang);
    let mut c = Canvas32::new(FLYOUT_WIDTH, layout.height, GLASS_BASE);

    c.fill_rect(Rect::new(0, 0, FLYOUT_WIDTH, 1), GLASS_TOP_RIM);

    // === Header ===
    c.draw_icon(UiIcon::KeyFlipLogo, 25.0, 23.0, 22.0, TEXT_TITLE);
    c.draw_text(
        Rect::new(42, 9, 106, 37),
        "KeyFlip",
        15,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_TITLE,
    );

    let ver_str = format!("v{}", current_version());
    let ver_pill = Rect::new(108, 13, 158, 33);
    c.fill_round_rect(ver_pill, 7.0, Some(GLASS_PILL_BG), Some(GLASS_RIM));
    c.draw_text(ver_pill, &ver_str, 11, 600, true, TextAlign::Center, false, TEXT_EYEBROW);

    let net_pill = Rect::new(164, 13, 244, 33);
    c.fill_round_rect(
        net_pill,
        7.0,
        Some(RgbaCol::rgba(16, 48, 42, 165)),
        Some(RgbaCol::rgba(52, 211, 153, 85)),
    );
    c.fill_circle(175.0, 23.0, 3.0, Some(ACCENT_EMERALD), None);
    c.draw_text(
        Rect::new(182, 13, 241, 33),
        s.zero_net_badge,
        11,
        600,
        false,
        TextAlign::Left,
        false,
        ACCENT_MINT,
    );

    let lang_track = Rect::new(FLYOUT_WIDTH - PAD_X - 64, 11, FLYOUT_WIDTH - PAD_X, 35);
    c.fill_round_rect(lang_track, 10.0, Some(SEG_TRACK), Some(GLASS_RIM));
    let ru_rc = Rect::new(lang_track.left + 2, lang_track.top + 2, lang_track.left + 32, lang_track.bottom - 2);
    let en_rc = Rect::new(lang_track.left + 32, lang_track.top + 2, lang_track.right - 2, lang_track.bottom - 2);
    if vm.lang == Lang::Ru {
        c.fill_round_rect(ru_rc, 8.0, Some(SEG_ACTIVE_BG), None);
    } else {
        c.fill_round_rect(en_rc, 8.0, Some(SEG_ACTIVE_BG), None);
    }
    c.draw_text(
        ru_rc,
        "RU",
        11,
        700,
        false,
        TextAlign::Center,
        false,
        if vm.lang == Lang::Ru { SEG_ACTIVE_INK } else { TEXT_SECONDARY },
    );
    c.draw_text(
        en_rc,
        "EN",
        11,
        700,
        false,
        TextAlign::Center,
        false,
        if vm.lang == Lang::En { SEG_ACTIVE_INK } else { TEXT_SECONDARY },
    );

    c.fill_rect(Rect::new(0, HEADER_H, FLYOUT_WIDTH, HEADER_H + 1), GLASS_DIVIDER);

    if vm.about_open {
        let pr = layout.about_privacy_card;
        c.fill_round_rect(pr, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
        c.draw_icon(UiIcon::Shield, (pr.left + 20) as f32, (pr.top + 20) as f32, 16.0, ACCENT_MINT);
        c.draw_text(
            Rect::new(pr.left + 36, pr.top + 10, pr.right - 12, pr.top + 30),
            s.about_zero_net_title,
            13,
            700,
            false,
            TextAlign::Left,
            false,
            TEXT_TITLE,
        );
        c.draw_text(
            Rect::new(pr.left + 12, pr.top + 32, pr.right - 12, pr.bottom - 8),
            s.about_zero_net_desc,
            11,
            400,
            false,
            TextAlign::Left,
            true,
            TEXT_SECONDARY,
        );

        let hk = layout.about_hotkeys_card;
        c.fill_round_rect(hk, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
        c.draw_text(
            Rect::new(hk.left + 12, hk.top + 8, hk.right - 82, hk.top + 26),
            s.about_hotkeys_title,
            12,
            700,
            false,
            TextAlign::Left,
            false,
            TEXT_TITLE,
        );
        let reset_rc = Rect::new(hk.right - 74, hk.top + 6, hk.right - 10, hk.top + 26);
        draw_pill_button_size(
            &mut c,
            reset_rc,
            if vm.lang == Lang::Ru { "Сброс" } else { "Reset" },
            10,
            if vm.hovered == Some(ControlId::ResetHotkeys) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
            GLASS_RIM,
            TEXT_SECONDARY,
        );
        let rows = [
            (HotkeySlot::ConvertWord, s.hk_word_desc),
            (HotkeySlot::ConvertSelection, s.hk_sel_desc),
            (HotkeySlot::TranslitSelection, s.hk_translit_desc),
            (HotkeySlot::FixCaps, s.hk_caps_desc),
        ];
        for (idx, (slot, desc)) in rows.iter().enumerate() {
            let ry = hk.top + 32 + (idx as i32) * 26;
            let kpill = Rect::new(hk.left + 12, ry + 2, hk.left + 142, ry + 22);
            let is_rec = vm.recording_hotkey == Some(*slot);
            let is_hov = vm.hovered == Some(ControlId::EditHotkey(*slot));
            let (pbg, pbrd, pfg) = if is_rec {
                (
                    RgbaCol::rgba(60, 40, 14, 220),
                    ACCENT_AMBER,
                    ACCENT_AMBER,
                )
            } else if is_hov {
                (GLASS_PILL_HOVER, ACCENT_SKY, TEXT_TITLE)
            } else {
                (GLASS_PILL_BG, GLASS_RIM, ACCENT_SKY)
            };
            let key_label = if is_rec {
                if vm.lang == Lang::Ru {
                    "Нажмите...".to_string()
                } else {
                    "Press keys...".to_string()
                }
            } else {
                vm.hotkeys.get(*slot).display_label()
            };
            c.fill_round_rect(kpill, 6.0, Some(pbg), Some(pbrd));
            c.draw_text(kpill, &key_label, 10, 600, !is_rec, TextAlign::Center, false, pfg);
            c.draw_text(
                Rect::new(hk.left + 150, ry, hk.right - 10, ry + 24),
                desc,
                11,
                400,
                false,
                TextAlign::Left,
                false,
                TEXT_SECONDARY,
            );
        }

        let mc = layout.about_meta_card;
        c.fill_round_rect(mc, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
        c.draw_text(
            Rect::new(mc.left + 12, mc.top, mc.right - 172, mc.bottom),
            s.about_author,
            11,
            500,
            false,
            TextAlign::Left,
            false,
            TEXT_EYEBROW,
        );
        let upd_rc = Rect::new(mc.right - 166, mc.top + 10, mc.right - 10, mc.bottom - 10);
        let upd_hover = vm.hovered == Some(ControlId::Update);
        let upd_label = update_button_label(vm);
        let (ubg, ubrd, ufg) = match vm.update_state {
            UpdateState::Available { .. } => (RgbaCol::rgba(20, 56, 48, 220), ACCENT_MINT, ACCENT_MINT),
            UpdateState::Error => (EXIT_BG, EXIT_RIM, ACCENT_ROSE),
            _ => (if upd_hover { GLASS_PILL_HOVER } else { GLASS_PILL_BG }, GLASS_RIM, TEXT_PRIMARY),
        };
        draw_pill_button(&mut c, upd_rc, &upd_label, ubg, ubrd, ufg);

        let fy = layout.footer_y;
        let back_rc = Rect::new(PAD_X, fy, PAD_X + 102, fy + 32);
        let gh_rc = Rect::new(PAD_X + 110, fy, FLYOUT_WIDTH - PAD_X - 88, fy + 32);
        let exit_rc = Rect::new(FLYOUT_WIDTH - PAD_X - 80, fy, FLYOUT_WIDTH - PAD_X, fy + 32);

        draw_pill_button(
            &mut c,
            back_rc,
            s.btn_back,
            if vm.hovered == Some(ControlId::Back) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
            GLASS_RIM,
            TEXT_PRIMARY,
        );
        draw_pill_button(
            &mut c,
            gh_rc,
            s.btn_github,
            if vm.hovered == Some(ControlId::GitHub) { TEXT_TITLE } else { SEG_ACTIVE_BG },
            SEG_ACTIVE_BG,
            SEG_ACTIVE_INK,
        );
        draw_pill_button(
            &mut c,
            exit_rc,
            s.btn_exit,
            if vm.hovered == Some(ControlId::Exit) { EXIT_BG_HOVER } else { EXIT_BG },
            EXIT_RIM,
            ACCENT_ROSE,
        );
        return c;
    }

    // === Main View ===
    let sc = layout.status_card;
    c.fill_round_rect(sc, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
    let (dot_col, status_txt) = if vm.app_paused {
        (TEXT_MUTED, s.status_paused)
    } else if vm.privacy_paused {
        (ACCENT_AMBER, s.status_privacy)
    } else if vm.dev_shield_active && vm.auto_switch {
        (ACCENT_SKY, s.status_dev_shield)
    } else {
        (ACCENT_EMERALD, s.status_active)
    };
    c.fill_circle((sc.left + 16) as f32, (sc.top + 22) as f32, 4.0, Some(dot_col), None);
    c.draw_text(
        Rect::new(sc.left + 28, sc.top + 4, sc.right - 98, sc.bottom - 4),
        status_txt,
        12,
        600,
        false,
        TextAlign::Left,
        false,
        TEXT_PRIMARY,
    );
    let pause_rc = Rect::new(sc.right - 92, sc.top + 8, sc.right - 10, sc.bottom - 8);
    let pause_txt = if vm.app_paused { s.resume_btn } else { s.pause_btn };
    draw_pill_button(
        &mut c,
        pause_rc,
        pause_txt,
        if vm.hovered == Some(ControlId::PauseResume) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
        GLASS_RIM,
        if vm.app_paused { ACCENT_MINT } else { TEXT_PRIMARY },
    );

    if let (Some(uc), Some(tok)) = (layout.undo_card, vm.last_undone_token.as_deref()) {
        c.fill_round_rect(
            uc,
            12.0,
            Some(RgbaCol::rgba(46, 33, 18, 175)),
            Some(RgbaCol::rgba(246, 173, 85, 110)),
        );
        let msg = format!("{} \"{}\"", s.undo_prefix, tok);
        c.draw_text(
            Rect::new(uc.left + 12, uc.top, uc.right - 118, uc.bottom),
            &msg,
            11,
            500,
            false,
            TextAlign::Left,
            false,
            ACCENT_AMBER,
        );
        let add_rc = Rect::new(uc.right - 114, uc.top + 6, uc.right - 10, uc.bottom - 6);
        draw_pill_button(
            &mut c,
            add_rc,
            s.add_exception_btn,
            if vm.hovered == Some(ControlId::AddException) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
            RgbaCol::rgba(246, 173, 85, 140),
            TEXT_TITLE,
        );
    }

    // Section 1: Engine
    c.draw_text(
        Rect::new(PAD_X + 4, layout.engine_card.top - 16, FLYOUT_WIDTH - PAD_X, layout.engine_card.top - 2),
        s.section_engine,
        10,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_EYEBROW,
    );
    c.fill_round_rect(layout.engine_card, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
    draw_toggle_rows(&mut c, vm, s, &layout.engine_rows);

    // Section 2: Snippets
    c.draw_text(
        Rect::new(PAD_X + 4, layout.snippets_card.top - 16, FLYOUT_WIDTH - PAD_X, layout.snippets_card.top - 2),
        s.section_snippets,
        10,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_EYEBROW,
    );
    c.fill_round_rect(layout.snippets_card, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
    draw_toggle_rows(&mut c, vm, s, &layout.snippets_rows);

    let act_rc = layout.snippets_actions_row;
    c.fill_rect(Rect::new(act_rc.left + 12, act_rc.top, act_rc.right - 12, act_rc.top + 1), GLASS_DIVIDER);
    let imp_txt = vm
        .import_notice
        .as_deref()
        .unwrap_or(s.btn_import_punto);
    let imp_col = if vm.import_notice.is_some() { ACCENT_MINT } else { TEXT_PRIMARY };
    draw_pill_button_size(
        &mut c,
        layout.import_btn,
        imp_txt,
        11,
        if vm.hovered == Some(ControlId::ImportPunto) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
        GLASS_RIM,
        imp_col,
    );
    draw_pill_button_size(
        &mut c,
        layout.add_snippet_btn,
        s.btn_add_snippet,
        11,
        if vm.hovered == Some(ControlId::AddSnippet) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
        GLASS_RIM,
        ACCENT_MINT,
    );
    let open_txt = format!("{} ({})", s.btn_open_snippets, vm.snippet_count);
    draw_pill_button_size(
        &mut c,
        layout.open_editor_btn,
        &open_txt,
        11,
        if vm.hovered == Some(ControlId::OpenEditor) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
        GLASS_RIM,
        ACCENT_SKY,
    );

    // Section 3: System
    c.draw_text(
        Rect::new(PAD_X + 4, layout.system_card.top - 16, FLYOUT_WIDTH - PAD_X, layout.system_card.top - 2),
        s.section_system,
        10,
        700,
        false,
        TextAlign::Left,
        false,
        TEXT_EYEBROW,
    );
    c.fill_round_rect(layout.system_card, 14.0, Some(GLASS_CARD), Some(GLASS_RIM));
    draw_toggle_rows(&mut c, vm, s, &layout.system_rows);

    // Footer
    let fy = layout.footer_y;
    let about_rc = Rect::new(PAD_X, fy, PAD_X + 96, fy + 30);
    let upd_rc = Rect::new(PAD_X + 104, fy, PAD_X + 278, fy + 30);
    let exit_rc = Rect::new(PAD_X + 286, fy, FLYOUT_WIDTH - PAD_X, fy + 30);

    draw_pill_button(
        &mut c,
        about_rc,
        s.btn_about,
        if vm.hovered == Some(ControlId::About) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
        GLASS_RIM,
        TEXT_PRIMARY,
    );

    let upd_label = update_button_label(vm);
    let (ubg, ubrd, ufg) = match vm.update_state {
        UpdateState::Available { .. } => (RgbaCol::rgba(20, 56, 48, 220), ACCENT_MINT, ACCENT_MINT),
        UpdateState::Error => (EXIT_BG, EXIT_RIM, ACCENT_ROSE),
        _ => (
            if vm.hovered == Some(ControlId::Update) { GLASS_PILL_HOVER } else { GLASS_PILL_BG },
            GLASS_RIM,
            TEXT_PRIMARY,
        ),
    };
    draw_pill_button(&mut c, upd_rc, &upd_label, ubg, ubrd, ufg);

    draw_pill_button(
        &mut c,
        exit_rc,
        s.btn_exit,
        if vm.hovered == Some(ControlId::Exit) { EXIT_BG_HOVER } else { EXIT_BG },
        EXIT_RIM,
        ACCENT_ROSE,
    );

    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vm(about_open: bool) -> FlyoutViewModel {
        FlyoutViewModel {
            lang: Lang::Ru,
            about_open,
            app_paused: false,
            privacy_paused: false,
            dev_shield_active: false,
            auto_switch: false,
            double_shift: true,
            caret_hud: true,
            dev_shield: true,
            privacy_pause: true,
            sound_enabled: false,
            snippets_enabled: true,
            snippets_in_passwords: true,
            tray_flag_icons: true,
            autostart: false,
            elevated_task: false,
            snippet_count: 34,
            import_notice: None,
            last_undone_token: None,
            update_state: UpdateState::Idle,
            hotkeys: HotkeyConfig::default(),
            recording_hotkey: None,
            hovered: None,
        }
    }

    #[test]
    fn hit_testing_covers_header_snippets_flags_and_footer() {
        let vm = sample_vm(false);
        let layout = compute_layout(&vm);
        assert!(layout.height <= 680, "flyout height {} should fit comfortably", layout.height);

        assert_eq!(hit_test(&vm, FLYOUT_WIDTH - PAD_X - 48, 24), Some(ControlId::LangRu));
        assert_eq!(hit_test(&vm, FLYOUT_WIDTH - PAD_X - 16, 24), Some(ControlId::LangEn));
        assert_eq!(
            hit_test(&vm, layout.engine_rows[0].1.left + 20, layout.engine_rows[0].1.top + 10),
            Some(ControlId::Toggle(ToggleId::AutoSwitch))
        );
        assert_eq!(
            hit_test(&vm, layout.snippets_rows[0].1.left + 20, layout.snippets_rows[0].1.top + 10),
            Some(ControlId::Toggle(ToggleId::Snippets))
        );
        assert_eq!(
            hit_test(&vm, layout.import_btn.left + 12, layout.import_btn.top + 10),
            Some(ControlId::ImportPunto)
        );
        assert_eq!(
            hit_test(&vm, layout.add_snippet_btn.left + 12, layout.add_snippet_btn.top + 10),
            Some(ControlId::AddSnippet)
        );
        assert_eq!(
            hit_test(&vm, layout.open_editor_btn.left + 12, layout.open_editor_btn.top + 10),
            Some(ControlId::OpenEditor)
        );
        assert_eq!(
            hit_test(&vm, layout.system_rows[0].1.left + 20, layout.system_rows[0].1.top + 10),
            Some(ControlId::Toggle(ToggleId::TrayFlags))
        );
        assert_eq!(
            hit_test(&vm, PAD_X + 30, layout.footer_y + 12),
            Some(ControlId::About)
        );
        assert_eq!(
            hit_test(&vm, FLYOUT_WIDTH - PAD_X - 20, layout.footer_y + 12),
            Some(ControlId::Exit)
        );
    }

    #[test]
    fn about_view_hit_testing_works() {
        let vm = sample_vm(true);
        let layout = compute_layout(&vm);
        assert_eq!(hit_test(&vm, PAD_X + 30, layout.footer_y + 12), Some(ControlId::Back));
        assert_eq!(hit_test(&vm, PAD_X + 160, layout.footer_y + 12), Some(ControlId::GitHub));
        assert_eq!(hit_test(&vm, FLYOUT_WIDTH - PAD_X - 20, layout.footer_y + 12), Some(ControlId::Exit));
    }
}
