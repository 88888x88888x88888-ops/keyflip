#![cfg_attr(not(test), windows_subsystem = "windows")]

mod autostart;
mod buffer;
mod config;
mod editor;
mod flyout_ui;
mod focus;
mod glass;
mod hook;
mod hotkeys;
mod hud;
mod i18n;
mod icon;
mod injector;
mod mapper;
mod ngram;
mod snippets;
mod tray;
mod updater;
mod zeroize;

use std::env;
use std::path::Path;

use crate::editor::{render_editor_to_canvas, EditorViewModel};
use crate::flyout_ui::{render_flyout_to_canvas, FlyoutViewModel};
use crate::i18n::Lang;
use crate::snippets::Snippet;
use crate::updater::UpdateState;

fn render_screenshots(out_dir: &Path) -> Result<(), String> {
    let cases = [
        ("screenshot-flyout.png", Lang::Ru, false),
        ("screenshot-flyout-en.png", Lang::En, false),
        ("screenshot-about.png", Lang::Ru, true),
        ("screenshot-about-en.png", Lang::En, true),
    ];

    for (filename, lang, about_open) in cases {
        let vm = FlyoutViewModel {
            lang,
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
            autostart: true,
            elevated_task: false,
            snippet_count: 5,
            import_notice: None,
            last_undone_token: None,
            update_state: UpdateState::Idle,
            hotkeys: crate::hotkeys::HotkeyConfig::default(),
            recording_hotkey: None,
            hovered: None,
        };
        let canvas = render_flyout_to_canvas(&vm);
        canvas.write_png_preview(&out_dir.join(filename))?;
    }

    let sample_snippets = vec![
        Snippet {
            trigger: "Су".into(),
            replacement: "С уважением,\n[курсор]".into(),
        },
        Snippet {
            trigger: "br".into(),
            replacement: "Best regards,".into(),
        },
        Snippet {
            trigger: "addr".into(),
            replacement: "123 Example St, Suite 400".into(),
        },
        Snippet {
            trigger: "mail".into(),
            replacement: "name@example.com".into(),
        },
        Snippet {
            trigger: "tel".into(),
            replacement: "+7 (999) 000-00-00".into(),
        },
    ];
    for (filename, lang) in [
        ("screenshot-editor.png", Lang::Ru),
        ("screenshot-editor-en.png", Lang::En),
    ] {
        let ed_vm = EditorViewModel {
            lang,
            snippets: sample_snippets.clone(),
            search_query: String::new(),
            scroll_offset: 0,
            editing_trigger: Some("Су".into()),
            notice: None,
            hovered: None,
        };
        let canvas = render_editor_to_canvas(&ed_vm);
        canvas.write_png_preview(&out_dir.join(filename))?;
    }
    Ok(())
}

fn main() {
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--render-screenshots" {
            let dir = args.next().unwrap_or_else(|| "assets".to_string());
            if let Err(e) = render_screenshots(Path::new(&dir)) {
                eprintln!("Failed to render screenshots: {e}");
                std::process::exit(1);
            }
            return;
        }
    }

    #[cfg(windows)]
    tray::run_app();
}
