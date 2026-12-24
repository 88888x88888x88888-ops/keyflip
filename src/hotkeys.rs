//! Customizable keyboard hotkey bindings (`config.toml` serialization, parsing,
//! human-readable labels, and fast hook matching).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeySlot {
    ConvertWord,
    ConvertSelection,
    TranslitSelection,
    FixCaps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u16,
}

impl HotkeyBinding {
    pub const fn new(ctrl: bool, alt: bool, shift: bool, vk: u16) -> Self {
        Self { ctrl, alt, shift, vk }
    }

    pub fn matches(&self, vk: u16, ctrl: bool, alt: bool, shift: bool) -> bool {
        self.vk != 0
            && self.vk == vk
            && self.ctrl == ctrl
            && self.alt == alt
            && self.shift == shift
    }

    pub fn display_label(&self) -> String {
        if self.vk == 0 {
            return "—".to_string();
        }
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(vk_to_name(self.vk));
        parts.join(" + ")
    }

    pub fn to_config_str(&self) -> String {
        if self.vk == 0 {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(vk_to_name(self.vk));
        parts.join("+")
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let clean = raw.trim().trim_matches('"');
        if clean.is_empty() {
            return None;
        }
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut vk: Option<u16> = None;

        for token in clean.split('+') {
            let t = token.trim();
            if t.eq_ignore_ascii_case("ctrl") || t.eq_ignore_ascii_case("control") {
                ctrl = true;
            } else if t.eq_ignore_ascii_case("alt") || t.eq_ignore_ascii_case("menu") {
                alt = true;
            } else if t.eq_ignore_ascii_case("shift") {
                shift = true;
            } else {
                vk = name_to_vk(t);
            }
        }
        let vk = vk?;
        Some(Self { ctrl, alt, shift, vk })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub convert_word: HotkeyBinding,
    pub convert_selection: HotkeyBinding,
    pub translit_selection: HotkeyBinding,
    pub fix_caps: HotkeyBinding,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            convert_word: HotkeyBinding::new(false, false, false, 0x13),      // Pause
            convert_selection: HotkeyBinding::new(false, false, true, 0x13),  // Shift+Pause
            translit_selection: HotkeyBinding::new(false, false, true, 0x09), // Shift+Tab
            fix_caps: HotkeyBinding::new(false, true, false, 0x13),           // Alt+Pause
        }
    }
}

impl HotkeyConfig {
    pub fn get(&self, slot: HotkeySlot) -> HotkeyBinding {
        match slot {
            HotkeySlot::ConvertWord => self.convert_word,
            HotkeySlot::ConvertSelection => self.convert_selection,
            HotkeySlot::TranslitSelection => self.translit_selection,
            HotkeySlot::FixCaps => self.fix_caps,
        }
    }

    pub fn set(&mut self, slot: HotkeySlot, binding: HotkeyBinding) {
        match slot {
            HotkeySlot::ConvertWord => self.convert_word = binding,
            HotkeySlot::ConvertSelection => self.convert_selection = binding,
            HotkeySlot::TranslitSelection => self.translit_selection = binding,
            HotkeySlot::FixCaps => self.fix_caps = binding,
        }
    }

    /// Resolves a key press to a hotkey slot, checking exact modifier combinations.
    pub fn match_slot(&self, vk: u16, ctrl: bool, alt: bool, shift: bool) -> Option<HotkeySlot> {
        if self.convert_word.matches(vk, ctrl, alt, shift) {
            return Some(HotkeySlot::ConvertWord);
        }
        if self.convert_selection.matches(vk, ctrl, alt, shift) {
            return Some(HotkeySlot::ConvertSelection);
        }
        if self.translit_selection.matches(vk, ctrl, alt, shift) {
            return Some(HotkeySlot::TranslitSelection);
        }
        if self.fix_caps.matches(vk, ctrl, alt, shift) {
            return Some(HotkeySlot::FixCaps);
        }
        None
    }
}

pub fn vk_to_name(vk: u16) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x14 => "CapsLock".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x91 => "ScrollLock".into(),
        0x30..=0x39 => (vk as u8 as char).to_string(),
        0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("VK_{vk:02X}"),
    }
}

pub fn name_to_vk(name: &str) -> Option<u16> {
    let t = name.trim();
    if t.len() == 1 {
        let ch = t.chars().next()?.to_ascii_uppercase();
        return match ch {
            '0'..='9' | 'A'..='Z' => Some(ch as u16),
            ';' => Some(0xBA),
            '=' => Some(0xBB),
            ',' => Some(0xBC),
            '-' => Some(0xBD),
            '.' => Some(0xBE),
            '/' => Some(0xBF),
            '`' => Some(0xC0),
            '[' => Some(0xDB),
            '\\' => Some(0xDC),
            ']' => Some(0xDD),
            '\'' => Some(0xDE),
            _ => None,
        };
    }
    let up = t.to_ascii_uppercase();
    if let Some(rest) = up.strip_prefix("VK_") {
        return u16::from_str_radix(rest, 16).ok();
    }
    if let Some(rest) = up.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u16>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    match up.as_str() {
        "BACKSPACE" | "BS" => Some(0x08),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "PAUSE" | "BREAK" => Some(0x13),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "PGUP" | "PAGEUP" => Some(0x21),
        "PGDN" | "PAGEDOWN" => Some(0x22),
        "END" => Some(0x23),
        "HOME" => Some(0x24),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "SCROLLLOCK" | "SCRLK" => Some(0x91),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_parse_and_round_trip() {
        let b = HotkeyBinding::parse("Ctrl+Alt+L").unwrap();
        assert!(b.ctrl && b.alt && !b.shift);
        assert_eq!(b.vk, b'L' as u16);
        assert_eq!(b.to_config_str(), "Ctrl+Alt+L");
        assert_eq!(b.display_label(), "Ctrl + Alt + L");

        let s = HotkeyBinding::parse("Shift+Pause").unwrap();
        assert!(s.matches(0x13, false, false, true));
        assert!(!s.matches(0x13, false, false, false));

        let f9 = HotkeyBinding::parse("F9").unwrap();
        assert_eq!(f9.vk, 0x78);
        assert_eq!(f9.display_label(), "F9");
    }

    #[test]
    fn default_hotkeys_match_slots() {
        let cfg = HotkeyConfig::default();
        assert_eq!(cfg.match_slot(0x13, false, false, false), Some(HotkeySlot::ConvertWord));
        assert_eq!(cfg.match_slot(0x13, false, false, true), Some(HotkeySlot::ConvertSelection));
        assert_eq!(cfg.match_slot(0x09, false, false, true), Some(HotkeySlot::TranslitSelection));
        assert_eq!(cfg.match_slot(0x13, false, true, false), Some(HotkeySlot::FixCaps));
    }
}
