//! Zeroized ring buffer for up to 5 recent words (max 64 keystrokes each),
//! supporting repeated-hotkey expansion (1..5 words) and immediate auto-switch undo.

use crate::zeroize::{zeroize_slice, zeroize_string};

pub const MAX_WORDS: usize = 5;
pub const MAX_WORD_LEN: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyStroke {
    pub vk: u16,
    pub scan_code: u16,
    pub shift: bool,
    pub caps: bool,
    pub en_char: char,
    pub ru_char: char,
    /// True if this character currently appears on screen in Russian layout.
    pub typed_as_ru: bool,
    /// Actual Windows HKL under which this key was pressed (0 in unit tests / legacy).
    pub source_hkl: isize,
}

impl KeyStroke {
    const ZERO: Self = Self {
        vk: 0,
        scan_code: 0,
        shift: false,
        caps: false,
        en_char: '\0',
        ru_char: '\0',
        typed_as_ru: false,
        source_hkl: 0,
    };

    #[inline]
    pub fn current_char(&self) -> char {
        if self.typed_as_ru {
            self.ru_char
        } else {
            self.en_char
        }
    }

    #[inline]
    pub fn char_for_dir(&self, as_ru: bool) -> char {
        if as_ru {
            self.ru_char
        } else {
            self.en_char
        }
    }
}

#[derive(Clone, Debug)]
struct WordSlot {
    keys: [KeyStroke; MAX_WORD_LEN],
    len: usize,
    seps: [char; 4],
    sep_len: usize,
}

impl Default for WordSlot {
    fn default() -> Self {
        Self {
            keys: [KeyStroke::ZERO; MAX_WORD_LEN],
            len: 0,
            seps: ['\0'; 4],
            sep_len: 0,
        }
    }
}

impl WordSlot {
    fn zeroize(&mut self) {
        zeroize_slice(&mut self.keys, KeyStroke::ZERO);
        zeroize_slice(&mut self.seps, '\0');
        self.len = 0;
        self.sep_len = 0;
    }

    fn current_text(&self) -> String {
        let mut s = String::with_capacity(self.len);
        for k in &self.keys[..self.len] {
            s.push(k.current_char());
        }
        s
    }

    fn text_for_dir(&self, as_ru: bool) -> String {
        let mut s = String::with_capacity(self.len);
        for k in &self.keys[..self.len] {
            s.push(k.char_for_dir(as_ru));
        }
        s
    }

    fn en_text(&self) -> String {
        self.text_for_dir(false)
    }

    fn ru_text(&self) -> String {
        self.text_for_dir(true)
    }

    fn majority_is_ru(&self) -> bool {
        let ru_cnt = self.keys[..self.len]
            .iter()
            .filter(|k| k.typed_as_ru)
            .count();
        ru_cnt * 2 > self.len
    }

    fn set_dir(&mut self, as_ru: bool) {
        for k in &mut self.keys[..self.len] {
            k.typed_as_ru = as_ru;
        }
    }

    fn screen_char_count(&self) -> usize {
        self.len + self.sep_len
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertPlan {
    pub backspace_count: usize,
    pub replacement: String,
    pub target_is_ru: bool,
    pub words_covered: usize,
    pub is_undo: bool,
    pub undone_original: Option<String>,
}

#[derive(Clone, Debug)]
struct LastAutoSwitch {
    original_token: String,
    was_ru: bool,
}

#[derive(Debug)]
pub struct WordRingBuffer {
    slots: [WordSlot; MAX_WORDS],
    count: usize,
    expand_depth: usize,
    expand_target_ru: bool,
    last_auto: Option<LastAutoSwitch>,
}

impl Default for WordRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl WordRingBuffer {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| WordSlot::default()),
            count: 0,
            expand_depth: 0,
            expand_target_ru: false,
            last_auto: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Returns the active unseparated word currently on screen (for exact snippet trigger matching).
    #[cfg(test)]
    pub fn current_word_text(&self) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        let slot = &self.slots[self.count - 1];
        if slot.len == 0 || slot.sep_len > 0 {
            return None;
        }
        Some(slot.current_text())
    }

    /// Returns `(current_text, en_text, ru_text)` for the active unseparated word.
    pub fn current_word_all_forms(&self) -> Option<(String, String, String)> {
        if self.count == 0 {
            return None;
        }
        let slot = &self.slots[self.count - 1];
        if slot.len == 0 || slot.sep_len > 0 {
            return None;
        }
        Some((slot.current_text(), slot.en_text(), slot.ru_text()))
    }

    pub fn current_word_len(&self) -> usize {
        if self.count == 0 {
            return 0;
        }
        let slot = &self.slots[self.count - 1];
        if slot.sep_len > 0 {
            0
        } else {
            slot.len
        }
    }

    /// Pushes a printable keystroke into the current word slot, creating a new word if the
    /// previous word already ended with a separator.
    pub fn push_key(&mut self, stroke: KeyStroke) {
        self.expand_depth = 0;
        self.last_auto = None;

        if self.count == 0 {
            self.count = 1;
        } else if self.slots[self.count - 1].sep_len > 0 {
            self.push_new_empty_slot();
        }

        let cur = &mut self.slots[self.count - 1];
        if cur.len < MAX_WORD_LEN {
            cur.keys[cur.len] = stroke;
            cur.len += 1;
        }
    }

    /// Appends a word separator (typically `' '`) to the latest word.
    pub fn push_separator(&mut self, sep: char) {
        self.expand_depth = 0;
        if self.count == 0 {
            return;
        }
        let cur = &mut self.slots[self.count - 1];
        if cur.len == 0 {
            return;
        }
        if cur.sep_len < cur.seps.len() {
            cur.seps[cur.sep_len] = sep;
            cur.sep_len += 1;
        } else {
            // Too many consecutive separators; reset context safely
            self.clear_and_zeroize();
        }
    }

    /// Handles Backspace pressed by the user.
    pub fn pop_backspace(&mut self) {
        self.expand_depth = 0;
        self.last_auto = None;

        while self.count > 0 {
            let idx = self.count - 1;
            if self.slots[idx].sep_len > 0 {
                let sidx = self.slots[idx].sep_len - 1;
                zeroize_slice(&mut self.slots[idx].seps[sidx..=sidx], '\0');
                self.slots[idx].sep_len -= 1;
                return;
            }
            if self.slots[idx].len > 0 {
                let kidx = self.slots[idx].len - 1;
                zeroize_slice(&mut self.slots[idx].keys[kidx..=kidx], KeyStroke::ZERO);
                self.slots[idx].len -= 1;
                if self.slots[idx].len == 0 {
                    self.count -= 1;
                }
                return;
            }
            self.count -= 1;
        }
    }

    /// Scrubs all buffered keystrokes and separators in memory with volatile zeroes.
    pub fn clear_and_zeroize(&mut self) {
        for slot in &mut self.slots {
            slot.zeroize();
        }
        self.count = 0;
        self.expand_depth = 0;
        self.expand_target_ru = false;
        if let Some(mut auto) = self.last_auto.take() {
            zeroize_string(&mut auto.original_token);
        }
    }

    /// Snapshot of the latest word (excluding trailing separator) for auto-switch analysis.
    pub fn latest_word_snapshot(&self) -> Option<(String, String, bool)> {
        if self.count == 0 {
            return None;
        }
        let slot = &self.slots[self.count - 1];
        if slot.len == 0 {
            return None;
        }
        Some((slot.en_text(), slot.ru_text(), slot.majority_is_ru()))
    }

    /// Applies an automatic switch to the latest word (called right after `Space` was pushed).
    /// Returns `(backspace_count, replacement_with_sep, target_is_ru)`.
    #[allow(dead_code)]
    pub fn apply_auto_switch_latest(&mut self, target_is_ru: bool) -> Option<(usize, String, bool)> {
        if self.count == 0 {
            return None;
        }
        let slot = &mut self.slots[self.count - 1];
        if slot.len == 0 {
            return None;
        }
        let original = slot.current_text();
        let was_ru = slot.majority_is_ru();
        let bs = slot.screen_char_count();
        slot.set_dir(target_is_ru);

        let mut repl = slot.text_for_dir(target_is_ru);
        for &s in &slot.seps[..slot.sep_len] {
            repl.push(s);
        }

        self.last_auto = Some(LastAutoSwitch {
            original_token: original,
            was_ru,
        });
        self.expand_depth = 0;
        Some((bs, repl, target_is_ru))
    }

    /// Applies an automatic switch to the latest word when the trigger `Space` was swallowed.
    /// Returns `(backspace_count_without_space, converted_word_plus_space, target_is_ru)`.
    pub fn apply_auto_switch_with_swallowed_space(
        &mut self,
        target_is_ru: bool,
    ) -> Option<(usize, String, bool)> {
        if self.count == 0 {
            return None;
        }
        let slot = &mut self.slots[self.count - 1];
        if slot.len == 0 || slot.sep_len > 0 {
            return None;
        }
        let original = slot.current_text();
        let was_ru = slot.majority_is_ru();
        let bs = slot.len;
        slot.set_dir(target_is_ru);
        slot.seps[0] = ' ';
        slot.sep_len = 1;

        let mut repl = slot.text_for_dir(target_is_ru);
        repl.push(' ');

        self.last_auto = Some(LastAutoSwitch {
            original_token: original,
            was_ru,
        });
        self.expand_depth = 0;
        Some((bs, repl, target_is_ru))
    }

    /// Prepares a manual hotkey conversion (`Pause` / double `Left Shift`).
    /// - If pressed immediately after an auto-switch, reverts the auto-switch and offers exception capture.
    /// - Otherwise converts the last `1` word, and repeated presses expand to `2..5` words.
    pub fn prepare_manual_convert(&mut self) -> Option<ConvertPlan> {
        if self.count == 0 {
            return None;
        }

        // Immediate auto-switch undo
        if let Some(mut auto) = self.last_auto.take() {
            let slot = &mut self.slots[self.count - 1];
            if slot.len > 0 {
                let bs = slot.screen_char_count();
                slot.set_dir(auto.was_ru);
                let mut repl = slot.text_for_dir(auto.was_ru);
                for &s in &slot.seps[..slot.sep_len] {
                    repl.push(s);
                }
                let orig = auto.original_token.clone();
                zeroize_string(&mut auto.original_token);
                return Some(ConvertPlan {
                    backspace_count: bs,
                    replacement: repl,
                    target_is_ru: auto.was_ru,
                    words_covered: 1,
                    is_undo: true,
                    undone_original: Some(orig),
                });
            }
            zeroize_string(&mut auto.original_token);
        }

        if self.expand_depth == 0 {
            let last = &self.slots[self.count - 1];
            if last.len == 0 {
                return None;
            }
            self.expand_target_ru = !last.majority_is_ru();
            self.expand_depth = 1;
        } else if self.expand_depth < self.count {
            self.expand_depth += 1;
        } else {
            // Already covering all buffered words; toggle entire span direction
            self.expand_target_ru = !self.expand_target_ru;
        }

        let start = self.count - self.expand_depth;
        let target_ru = self.expand_target_ru;

        let mut backspace_count = 0usize;
        let mut replacement = String::new();

        for idx in start..self.count {
            let slot = &mut self.slots[idx];
            backspace_count += slot.screen_char_count();
            slot.set_dir(target_ru);
            replacement.push_str(&slot.text_for_dir(target_ru));
            for &s in &slot.seps[..slot.sep_len] {
                replacement.push(s);
            }
        }

        Some(ConvertPlan {
            backspace_count,
            replacement,
            target_is_ru: target_ru,
            words_covered: self.expand_depth,
            is_undo: false,
            undone_original: None,
        })
    }

    /// Prepares a manual hotkey conversion to an explicit Windows `target_hkl` using a
    /// caller-supplied translator closure (e.g. `ToUnicodeEx`). Works for ANY installed layout.
    pub fn prepare_manual_convert_to_hkl(
        &mut self,
        target_hkl: isize,
        target_is_ru: bool,
        mut translate: impl FnMut(u16, u16, bool, bool, isize) -> Option<char>,
    ) -> Option<ConvertPlan> {
        if self.count == 0 {
            return None;
        }
        if self.expand_depth == 0 {
            if self.slots[self.count - 1].len == 0 {
                return None;
            }
            self.expand_depth = 1;
        } else if self.expand_depth < self.count {
            self.expand_depth += 1;
        }
        self.expand_target_ru = target_is_ru;

        let start = self.count - self.expand_depth;
        let mut backspace_count = 0usize;
        let mut replacement = String::new();

        for idx in start..self.count {
            let slot = &mut self.slots[idx];
            backspace_count += slot.screen_char_count();
            for k in &mut slot.keys[..slot.len] {
                let ch = translate(k.vk, k.scan_code, k.shift, k.caps, target_hkl)
                    .unwrap_or_else(|| k.char_for_dir(target_is_ru));
                k.typed_as_ru = target_is_ru;
                k.source_hkl = target_hkl;
                replacement.push(ch);
            }
            for &s in &slot.seps[..slot.sep_len] {
                replacement.push(s);
            }
        }

        Some(ConvertPlan {
            backspace_count,
            replacement,
            target_is_ru,
            words_covered: self.expand_depth,
            is_undo: false,
            undone_original: None,
        })
    }

    pub fn last_word_hkl(&self) -> isize {
        if self.count == 0 {
            return 0;
        }
        let slot = &self.slots[self.count - 1];
        if slot.len == 0 {
            return 0;
        }
        slot.keys[slot.len - 1].source_hkl
    }

    fn push_new_empty_slot(&mut self) {
        if self.count < MAX_WORDS {
            self.slots[self.count].zeroize();
            self.count += 1;
        } else {
            // Shift left [1..MAX_WORDS) -> [0..MAX_WORDS-1), zeroize evicted/last
            for i in 0..(MAX_WORDS - 1) {
                self.slots[i] = self.slots[i + 1].clone();
            }
            self.slots[MAX_WORDS - 1].zeroize();
        }
    }
}

impl Drop for WordRingBuffer {
    fn drop(&mut self) {
        self.clear_and_zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapper::key_from_vk_or_scan;

    fn stroke_en(vk: u16, scan: u16) -> KeyStroke {
        let m = key_from_vk_or_scan(vk, scan, false, false).unwrap();
        KeyStroke {
            vk,
            scan_code: scan,
            shift: false,
            caps: false,
            en_char: m.en_char,
            ru_char: m.ru_char,
            typed_as_ru: false,
            source_hkl: 0,
        }
    }

    fn push_en_word(buf: &mut WordRingBuffer, word: &str) {
        for b in word.bytes() {
            let vk = match b {
                b'a'..=b'z' => (b - b'a' + 0x41) as u16,
                b',' => 0xBC,
                b'.' => 0xBE,
                _ => panic!("unexpected test char"),
            };
            buf.push_key(stroke_en(vk, 0));
        }
    }

    #[test]
    fn converts_single_word_and_toggles_back() {
        let mut buf = WordRingBuffer::new();
        push_en_word(&mut buf, "ghbdtn");
        let p1 = buf.prepare_manual_convert().unwrap();
        assert_eq!(p1.backspace_count, 6);
        assert_eq!(p1.replacement, "привет");
        assert!(p1.target_is_ru);
        assert_eq!(p1.words_covered, 1);

        // Second press on single-word buffer toggles back to EN
        let p2 = buf.prepare_manual_convert().unwrap();
        assert_eq!(p2.backspace_count, 6);
        assert_eq!(p2.replacement, "ghbdtn");
        assert!(!p2.target_is_ru);
    }

    #[test]
    fn expands_across_multiple_words() {
        let mut buf = WordRingBuffer::new();
        push_en_word(&mut buf, "ghbdtn");
        buf.push_separator(' ');
        push_en_word(&mut buf, "vbh");

        let p1 = buf.prepare_manual_convert().unwrap();
        assert_eq!(p1.backspace_count, 3);
        assert_eq!(p1.replacement, "мир");
        assert_eq!(p1.words_covered, 1);

        let p2 = buf.prepare_manual_convert().unwrap();
        // "ghbdtn" (6) + " " (1) + "мир" (3) = 10 backspaces
        assert_eq!(p2.backspace_count, 10);
        assert_eq!(p2.replacement, "привет мир");
        assert_eq!(p2.words_covered, 2);
        assert!(p2.target_is_ru);
    }

    #[test]
    fn undo_reverts_auto_switch_and_returns_exception_token() {
        let mut buf = WordRingBuffer::new();
        push_en_word(&mut buf, "ghbdtn");
        buf.push_separator(' ');
        let (bs, repl, to_ru) = buf.apply_auto_switch_latest(true).unwrap();
        assert_eq!(bs, 7);
        assert_eq!(repl, "привет ");
        assert!(to_ru);

        let undo = buf.prepare_manual_convert().unwrap();
        assert!(undo.is_undo);
        assert_eq!(undo.backspace_count, 7);
        assert_eq!(undo.replacement, "ghbdtn ");
        assert_eq!(undo.undone_original.as_deref(), Some("ghbdtn"));
    }

    #[test]
    fn backspace_and_zeroize_behave_cleanly() {
        let mut buf = WordRingBuffer::new();
        push_en_word(&mut buf, "ghbdtn");
        buf.pop_backspace();
        let p = buf.prepare_manual_convert().unwrap();
        assert_eq!(p.replacement, "приве");

        buf.clear_and_zeroize();
        assert!(buf.is_empty());
        assert!(buf.prepare_manual_convert().is_none());
    }

    #[test]
    fn current_word_text_tracks_active_token_only() {
        let mut buf = WordRingBuffer::new();
        assert_eq!(buf.current_word_text(), None);
        push_en_word(&mut buf, "br");
        assert_eq!(buf.current_word_text().as_deref(), Some("br"));
        assert_eq!(buf.current_word_len(), 2);
        buf.push_separator(' ');
        assert_eq!(buf.current_word_text(), None);
        assert_eq!(buf.current_word_len(), 0);
    }

    #[test]
    fn current_word_all_forms_and_swallowed_space_auto_switch_work() {
        let mut buf = WordRingBuffer::new();
        push_en_word(&mut buf, "ghbdtn");
        let (cur, en, ru) = buf.current_word_all_forms().unwrap();
        assert_eq!(cur, "ghbdtn");
        assert_eq!(en, "ghbdtn");
        assert_eq!(ru, "привет");

        let (bs, repl, to_ru) = buf.apply_auto_switch_with_swallowed_space(true).unwrap();
        assert_eq!(bs, 6);
        assert_eq!(repl, "привет ");
        assert!(to_ru);

        let undo = buf.prepare_manual_convert().unwrap();
        assert!(undo.is_undo);
        assert_eq!(undo.backspace_count, 7);
        assert_eq!(undo.replacement, "ghbdtn ");
    }
}
