//! Persistent settings (`%APPDATA%\KeyFlip\config.toml` + `.bak` recovery)
//! and local exceptions dictionary (`%APPDATA%\KeyFlip\exceptions.toml`).

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::hotkeys::{HotkeyBinding, HotkeyConfig};
use crate::i18n::{detect_system_lang, Lang};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfig {
    pub lang: Option<Lang>,
    pub auto_switch: bool,
    pub double_shift_hotkey: bool,
    pub caret_hud_enabled: bool,
    pub dev_shield_enabled: bool,
    pub privacy_pause_enabled: bool,
    pub pause_in_games: bool,
    pub sound_enabled: bool,
    pub snippets_enabled: bool,
    pub snippets_in_passwords: bool,
    pub tray_flag_icons: bool,
    pub hotkeys: HotkeyConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            lang: None,
            auto_switch: false,
            double_shift_hotkey: true,
            caret_hud_enabled: true,
            dev_shield_enabled: true,
            privacy_pause_enabled: true,
            pause_in_games: true,
            sound_enabled: false,
            snippets_enabled: true,
            snippets_in_passwords: true,
            tray_flag_icons: true,
            hotkeys: HotkeyConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn effective_lang(&self) -> Lang {
        self.lang.unwrap_or_else(detect_system_lang)
    }
}

pub fn app_data_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|p| PathBuf::from(p).join("KeyFlip"))
}

pub fn config_file_path() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join("config.toml"))
}

pub fn exceptions_file_path() -> Option<PathBuf> {
    app_data_dir().map(|d| d.join("exceptions.toml"))
}

fn parse_bool(val: &str) -> Option<bool> {
    match val.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

pub fn parse_config_toml(raw: &str) -> Result<AppConfig, ()> {
    let mut cfg = AppConfig::default();
    let mut parsed_any_valid = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(());
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "lang" => {
                let clean = val.trim_matches('"');
                if clean.eq_ignore_ascii_case("ru") {
                    cfg.lang = Some(Lang::Ru);
                    parsed_any_valid = true;
                } else if clean.eq_ignore_ascii_case("en") {
                    cfg.lang = Some(Lang::En);
                    parsed_any_valid = true;
                } else if clean.eq_ignore_ascii_case("auto") || clean.is_empty() {
                    cfg.lang = None;
                    parsed_any_valid = true;
                } else {
                    return Err(());
                }
            }
            "auto_switch" => {
                cfg.auto_switch = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "double_shift_hotkey" => {
                cfg.double_shift_hotkey = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "caret_hud_enabled" => {
                cfg.caret_hud_enabled = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "dev_shield_enabled" => {
                cfg.dev_shield_enabled = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "privacy_pause_enabled" => {
                cfg.privacy_pause_enabled = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "pause_in_games" => {
                cfg.pause_in_games = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "sound_enabled" => {
                cfg.sound_enabled = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "snippets_enabled" => {
                cfg.snippets_enabled = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "snippets_in_passwords" => {
                cfg.snippets_in_passwords = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "tray_flag_icons" => {
                cfg.tray_flag_icons = parse_bool(val).ok_or(())?;
                parsed_any_valid = true;
            }
            "hk_convert_word" => {
                if let Some(b) = HotkeyBinding::parse(val) {
                    cfg.hotkeys.convert_word = b;
                    parsed_any_valid = true;
                }
            }
            "hk_convert_selection" => {
                if let Some(b) = HotkeyBinding::parse(val) {
                    cfg.hotkeys.convert_selection = b;
                    parsed_any_valid = true;
                }
            }
            "hk_translit_selection" => {
                if let Some(b) = HotkeyBinding::parse(val) {
                    cfg.hotkeys.translit_selection = b;
                    parsed_any_valid = true;
                }
            }
            "hk_fix_caps" => {
                if let Some(b) = HotkeyBinding::parse(val) {
                    cfg.hotkeys.fix_caps = b;
                    parsed_any_valid = true;
                }
            }
            _ => {}
        }
    }
    if parsed_any_valid || raw.trim().is_empty() {
        Ok(cfg)
    } else {
        Err(())
    }
}

pub fn serialize_config_toml(cfg: &AppConfig) -> String {
    let lang_str = match cfg.lang {
        Some(Lang::Ru) => "ru",
        Some(Lang::En) => "en",
        None => "auto",
    };
    format!(
        "# KeyFlip configuration (100% local)\n\
         lang = \"{lang_str}\"\n\
         auto_switch = {}\n\
         double_shift_hotkey = {}\n\
         caret_hud_enabled = {}\n\
         dev_shield_enabled = {}\n\
         privacy_pause_enabled = {}\n\
         pause_in_games = {}\n\
         sound_enabled = {}\n\
         snippets_enabled = {}\n\
         snippets_in_passwords = {}\n\
         tray_flag_icons = {}\n\
         hk_convert_word = \"{}\"\n\
         hk_convert_selection = \"{}\"\n\
         hk_translit_selection = \"{}\"\n\
         hk_fix_caps = \"{}\"\n",
        cfg.auto_switch,
        cfg.double_shift_hotkey,
        cfg.caret_hud_enabled,
        cfg.dev_shield_enabled,
        cfg.privacy_pause_enabled,
        cfg.pause_in_games,
        cfg.sound_enabled,
        cfg.snippets_enabled,
        cfg.snippets_in_passwords,
        cfg.tray_flag_icons,
        cfg.hotkeys.convert_word.to_config_str(),
        cfg.hotkeys.convert_selection.to_config_str(),
        cfg.hotkeys.translit_selection.to_config_str(),
        cfg.hotkeys.fix_caps.to_config_str()
    )
}

fn backup_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

fn atomic_write_with_backup(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, content.as_bytes()).map_err(|e| e.to_string())?;
    if path.exists() {
        let bak = backup_path(path);
        let _ = fs::copy(path, &bak);
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn load_config_from(path: &Path) -> AppConfig {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(cfg) = parse_config_toml(&raw) {
            return cfg;
        }
    }
    let bak = backup_path(path);
    if let Ok(raw) = fs::read_to_string(&bak) {
        if let Ok(cfg) = parse_config_toml(&raw) {
            let _ = atomic_write_with_backup(path, &raw);
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    let body = serialize_config_toml(cfg);
    atomic_write_with_backup(path, &body)
}

pub fn parse_exceptions_toml(raw: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t == "words = [" || t == "]" {
            continue;
        }
        let cleaned = t
            .trim_start_matches("words =")
            .trim()
            .trim_matches('[')
            .trim_matches(']')
            .trim_end_matches(',')
            .trim()
            .trim_matches('"')
            .trim_matches('\'');
        if !cleaned.is_empty() {
            let lower: String = cleaned.chars().flat_map(|c| c.to_lowercase()).collect();
            set.insert(lower);
        }
    }
    set
}

pub fn serialize_exceptions_toml(set: &HashSet<String>) -> String {
    let mut words: Vec<&String> = set.iter().collect();
    words.sort();
    let mut out = String::from("# KeyFlip local auto-switch exceptions\nwords = [\n");
    for w in words {
        let esc = w.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("  \"{esc}\",\n"));
    }
    out.push_str("]\n");
    out
}

pub fn load_exceptions_from(path: &Path) -> HashSet<String> {
    if let Ok(raw) = fs::read_to_string(path) {
        return parse_exceptions_toml(&raw);
    }
    let bak = backup_path(path);
    if let Ok(raw) = fs::read_to_string(&bak) {
        let set = parse_exceptions_toml(&raw);
        let _ = atomic_write_with_backup(path, &raw);
        return set;
    }
    HashSet::new()
}

pub fn save_exceptions_to(path: &Path, set: &HashSet<String>) -> Result<(), String> {
    let body = serialize_exceptions_toml(set);
    atomic_write_with_backup(path, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(name: &str) -> PathBuf {
        let p = env::temp_dir().join(format!("keyflip_cfg_test_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn round_trip_and_bak_recovery() {
        let dir = temp_test_dir("cfg");
        let cfg_path = dir.join("config.toml");

        let mut cfg = AppConfig::default();
        cfg.lang = Some(Lang::Ru);
        cfg.auto_switch = true;
        cfg.sound_enabled = true;
        save_config_to(&cfg_path, &cfg).unwrap();

        // Save second time so .bak is created
        cfg.dev_shield_enabled = false;
        save_config_to(&cfg_path, &cfg).unwrap();

        let loaded = load_config_from(&cfg_path);
        assert_eq!(loaded, cfg);

        // Corrupt primary config and verify .bak recovery
        fs::write(&cfg_path, "CORRUPT{{{GARBAGE").unwrap();
        let recovered = load_config_from(&cfg_path);
        assert_eq!(recovered.lang, Some(Lang::Ru));
        assert!(recovered.auto_switch);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exceptions_round_trip() {
        let dir = temp_test_dir("exc");
        let path = dir.join("exceptions.toml");
        let mut set = HashSet::new();
        set.insert("ghbdtn".to_string());
        set.insert("customword".to_string());
        save_exceptions_to(&path, &set).unwrap();

        let loaded = load_exceptions_from(&path);
        assert!(loaded.contains("ghbdtn"));
        assert!(loaded.contains("customword"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v010_config_keeps_v020_defaults() {
        let old = "lang = \"en\"\nauto_switch = false\n";
        let cfg = parse_config_toml(old).unwrap();
        assert_eq!(cfg.lang, Some(Lang::En));
        assert!(cfg.snippets_enabled);
        assert!(cfg.snippets_in_passwords);
        assert!(cfg.tray_flag_icons);
    }
}
