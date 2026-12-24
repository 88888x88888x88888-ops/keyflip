//! Auto-replacement snippets store (`%APPDATA%\KeyFlip\snippets.toml`),
//! Punto Switcher binary `replace.dat` (`PSRF`) importer, and `[курсор]`/`[cursor]` macro parser.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub trigger: String,
    pub replacement: String,
}

pub fn snippets_file_path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|p| PathBuf::from(p).join("KeyFlip").join("snippets.toml"))
}

pub fn default_punto_replace_dat_path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Yandex")
            .join("Punto Switcher")
            .join("User Data")
            .join("replace.dat")
    })
}

/// Parses `[курсор]` or `[cursor]` (case-insensitive for `[cursor]`) from a replacement string.
/// Returns `(clean_text, chars_after_cursor)` so the injector can move caret left by `chars_after_cursor`.
pub fn parse_cursor_macro(replacement: &str) -> (String, usize) {
    let ru_marker = "[курсор]";
    if let Some(byte_pos) = replacement.find(ru_marker) {
        let before = &replacement[..byte_pos];
        let after = &replacement[byte_pos + ru_marker.len()..];
        let left_moves = after.chars().filter(|&c| c != '\r').count();
        let mut clean = String::with_capacity(before.len() + after.len());
        clean.push_str(before);
        clean.push_str(after);
        return (clean, left_moves);
    }

    let lower = replacement.to_lowercase();
    let en_marker = "[cursor]";
    if let Some(char_idx) = lower.find(en_marker) {
        // Note: `find` on `lower` gives byte offset in `lower`; check safe char-boundary match
        // by locating byte offset via case-insensitive char scan on original `replacement`.
        let _ = char_idx;
        let marker_chars: Vec<char> = en_marker.chars().collect();
        let orig_indices: Vec<(usize, char)> = replacement.char_indices().collect();
        for w in 0..=orig_indices.len().saturating_sub(marker_chars.len()) {
            let matches = (0..marker_chars.len()).all(|k| {
                orig_indices[w + k]
                    .1
                    .to_lowercase()
                    .eq(marker_chars[k].to_lowercase())
            });
            if matches {
                let start_byte = orig_indices[w].0;
                let end_idx = w + marker_chars.len();
                let end_byte = if end_idx < orig_indices.len() {
                    orig_indices[end_idx].0
                } else {
                    replacement.len()
                };
                let before = &replacement[..start_byte];
                let after = &replacement[end_byte..];
                let left_moves = after.chars().filter(|&c| c != '\r').count();
                let mut clean = String::with_capacity(before.len() + after.len());
                clean.push_str(before);
                clean.push_str(after);
                return (clean, left_moves);
            }
        }
    }

    (replacement.to_string(), 0)
}

fn xor_punto_payload(payload: &[u8]) -> Vec<u8> {
    let mut seed: u32 = 0x91DA_FA48;
    let mut out = Vec::with_capacity(payload.len());
    for &b in payload {
        seed = seed.wrapping_mul(214013).wrapping_add(2531011);
        out.push(b ^ ((seed >> 16) as u8));
    }
    out
}

/// Decodes Punto Switcher's binary `replace.dat` (`PSRF` header + XOR-scrambled UTF-16LE records).
pub fn parse_punto_replace_dat(bytes: &[u8]) -> Result<Vec<Snippet>, String> {
    if bytes.len() < 4 || &bytes[..4] != b"PSRF" {
        return Err("Invalid Punto Switcher replace.dat signature (expected PSRF)".to_string());
    }

    let mut pos = 4usize;
    let mut out = Vec::new();
    while pos + 5 <= bytes.len() {
        let rec_len = u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        if rec_len < 5 || pos + rec_len > bytes.len() {
            break;
        }
        let payload = &bytes[pos + 5..pos + rec_len];
        let dec = xor_punto_payload(payload);
        let mut units = Vec::with_capacity(dec.len() / 2);
        for chunk in dec.chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        let text = String::from_utf16_lossy(&units);
        let mut parts = text.split('\0').filter(|p| !p.is_empty());
        if let (Some(trig), Some(repl)) = (parts.next(), parts.next()) {
            let clean_trig = trig.trim();
            if !clean_trig.is_empty() {
                out.push(Snippet {
                    trigger: clean_trig.to_string(),
                    replacement: repl.to_string(),
                });
            }
        }
        pos += rec_len;
    }

    Ok(out)
}

fn unescape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape_value(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for c in val.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

pub fn parse_snippets_text(raw: &str) -> Vec<Snippet> {
    let mut list = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once('=') else {
            continue;
        };
        let trigger = lhs.trim();
        if trigger.is_empty() {
            continue;
        }
        // Preserve leading space after `=` only if user did not use standard ` = ` spacing:
        // strip a single optional space right after `=`.
        let rhs_clean = rhs.strip_prefix(' ').unwrap_or(rhs);
        let replacement = unescape_value(rhs_clean);
        if !replacement.is_empty() {
            if let Some(existing) = list.iter_mut().find(|s: &&mut Snippet| s.trigger == trigger) {
                existing.replacement = replacement;
            } else {
                list.push(Snippet {
                    trigger: trigger.to_string(),
                    replacement,
                });
            }
        }
    }
    list
}

pub fn serialize_snippets_text(list: &[Snippet]) -> String {
    let mut out = String::from(
        "# KeyFlip Auto-Replacement Snippets (100% local, never synced to cloud)\n\
         # Format: trigger = replacement  (supports \\n for newline and [курсор] / [cursor])\n\n",
    );
    for item in list {
        out.push_str(&item.trigger);
        out.push_str(" = ");
        out.push_str(&escape_value(&item.replacement));
        out.push('\n');
    }
    out
}

fn backup_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

pub fn load_snippets_from(path: &Path) -> Vec<Snippet> {
    if let Ok(raw) = fs::read_to_string(path) {
        return parse_snippets_text(&raw);
    }
    let bak = backup_path(path);
    if let Ok(raw) = fs::read_to_string(&bak) {
        let list = parse_snippets_text(&raw);
        let _ = save_snippets_to(path, &list);
        return list;
    }
    Vec::new()
}

pub fn save_snippets_to(path: &Path, list: &[Snippet]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = serialize_snippets_text(list);
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, content.as_bytes()).map_err(|e| e.to_string())?;
    if path.exists() {
        let bak = backup_path(path);
        let _ = fs::copy(path, &bak);
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn merge_snippets(existing: &mut Vec<Snippet>, imported: Vec<Snippet>) -> usize {
    let mut count = 0usize;
    for item in imported {
        count += 1;
        if let Some(found) = existing.iter_mut().find(|s| s.trigger == item.trigger) {
            found.replacement = item.replacement;
        } else {
            existing.push(item);
        }
    }
    count
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnippetError {
    EmptyTrigger,
    InvalidTriggerChars,
    EmptyReplacement,
}

/// Inserts a new snippet or updates an existing one (`old_trigger`).
/// Rejects empty triggers, triggers with `=` or newlines, and empty replacements.
pub fn upsert_snippet(
    list: &mut Vec<Snippet>,
    old_trigger: Option<&str>,
    raw_trigger: &str,
    raw_replacement: &str,
) -> Result<usize, SnippetError> {
    let trigger = raw_trigger.trim();
    if trigger.is_empty() {
        return Err(SnippetError::EmptyTrigger);
    }
    if trigger.contains('=') || trigger.contains('\n') || trigger.contains('\r') {
        return Err(SnippetError::InvalidTriggerChars);
    }
    let replacement = raw_replacement.replace("\r\n", "\n").replace('\r', "\n");
    if replacement.is_empty() {
        return Err(SnippetError::EmptyReplacement);
    }

    if let Some(old) = old_trigger {
        if old == trigger {
            if let Some(pos) = list.iter().position(|s| s.trigger == old) {
                list[pos].replacement = replacement;
                return Ok(pos);
            }
        } else if let Some(pos) = list.iter().position(|s| s.trigger == old) {
            list[pos].trigger = trigger.to_string();
            list[pos].replacement = replacement;
            // Deduplicate if the target trigger already existed at another index
            let mut idx = 0usize;
            let mut kept_pos = pos;
            list.retain(|s| {
                let keep = idx == kept_pos || s.trigger != trigger;
                if !keep && idx < kept_pos {
                    kept_pos -= 1;
                }
                idx += 1;
                keep
            });
            return Ok(kept_pos);
        }
    }

    if let Some(pos) = list.iter().position(|s| s.trigger == trigger) {
        list[pos].replacement = replacement;
        return Ok(pos);
    }

    list.push(Snippet {
        trigger: trigger.to_string(),
        replacement,
    });
    Ok(list.len() - 1)
}

pub fn delete_snippet(list: &mut Vec<Snippet>, trigger: &str) -> bool {
    let before = list.len();
    list.retain(|s| s.trigger != trigger);
    list.len() != before
}

pub fn filter_snippets<'a>(list: &'a [Snippet], query: &str) -> Vec<(usize, &'a Snippet)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return list.iter().enumerate().collect();
    }
    list.iter()
        .enumerate()
        .filter(|(_, s)| {
            s.trigger.to_lowercase().contains(&q) || s.replacement.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn find_exact_match<'a>(snippets: &'a [Snippet], token: &str) -> Option<&'a Snippet> {
    snippets.iter().find(|s| s.trigger == token)
}

/// Layout-agnostic snippet trigger lookup:
/// 1. Exact match on `current` (what is currently on screen; preserves e.g. `МИ` vs `MI`).
/// 2. Fallback exact match on physical-key `en` form (e.g. `вып` in RU -> matches `dsg`).
/// 3. Fallback exact match on physical-key `ru` form (e.g. `Ce` in EN -> matches `Су`).
pub fn find_layout_agnostic_match<'a>(
    snippets: &'a [Snippet],
    current: &str,
    en: &str,
    ru: &str,
) -> Option<&'a Snippet> {
    if let Some(m) = find_exact_match(snippets, current) {
        return Some(m);
    }
    if en != current {
        if let Some(m) = find_exact_match(snippets, en) {
            return Some(m);
        }
    }
    if ru != current && ru != en {
        if let Some(m) = find_exact_match(snippets, ru) {
            return Some(m);
        }
    }
    None
}

pub fn format_menu_preview(s: &Snippet, max_chars: usize) -> String {
    let flat: String = s
        .replacement
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    let full = format!("{} = {}", s.trigger, flat);
    let char_count = full.chars().count();
    if char_count <= max_chars {
        return full;
    }
    let take_n = max_chars.saturating_sub(1);
    let mut out: String = full.chars().take(take_n).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_psrf_for_test(pairs: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::from(&b"PSRF"[..]);
        for &(trig, repl) in pairs {
            let mut u16_bytes = Vec::new();
            for u in trig.encode_utf16().chain(std::iter::once(0u16)) {
                u16_bytes.extend_from_slice(&u.to_le_bytes());
            }
            for u in repl.encode_utf16().chain(std::iter::once(0u16)) {
                u16_bytes.extend_from_slice(&u.to_le_bytes());
            }
            let enc = xor_punto_payload(&u16_bytes);
            let rec_len = (enc.len() + 5) as u32;
            out.extend_from_slice(&rec_len.to_le_bytes());
            out.push(0); // reserved/flag byte
            out.extend_from_slice(&enc);
        }
        out
    }

    #[test]
    fn parses_synthetic_psrf_replace_dat() {
        let raw = encode_psrf_for_test(&[
            ("Су", "С уважением,"),
            ("br", "Best regards,"),
            ("t#", "Tag#123"),
            ("tpl", "Hello [курсор]!"),
        ]);
        let parsed = parse_punto_replace_dat(&raw).unwrap();
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0], Snippet { trigger: "Су".into(), replacement: "С уважением,".into() });
        assert_eq!(parsed[1], Snippet { trigger: "br".into(), replacement: "Best regards,".into() });
        assert_eq!(parsed[2], Snippet { trigger: "t#".into(), replacement: "Tag#123".into() });
        assert_eq!(parsed[3], Snippet { trigger: "tpl".into(), replacement: "Hello [курсор]!".into() });
    }

    #[test]
    fn rejects_invalid_psrf_magic() {
        assert!(parse_punto_replace_dat(b"NOPE1234").is_err());
    }

    #[test]
    fn cursor_macro_calculates_left_moves() {
        assert_eq!(parse_cursor_macro("abc[курсор]def"), ("abcdef".to_string(), 3));
        assert_eq!(parse_cursor_macro("Hello[cursor]"), ("Hello".to_string(), 0));
        assert_eq!(parse_cursor_macro("plain"), ("plain".to_string(), 0));
    }

    #[test]
    fn snippets_file_round_trip_and_merge() {
        let dir = env::temp_dir().join(format!("keyflip_snip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("snippets.toml");

        let initial = vec![
            Snippet { trigger: "br".into(), replacement: "Best regards,\nTeam".into() },
            Snippet { trigger: "tpl".into(), replacement: "Hi [курсор]!".into() },
        ];
        save_snippets_to(&path, &initial).unwrap();
        let loaded = load_snippets_from(&path);
        assert_eq!(loaded, initial);

        let mut merged = loaded;
        let imported_cnt = merge_snippets(
            &mut merged,
            vec![
                Snippet { trigger: "br".into(), replacement: "Best regards,".into() },
                Snippet { trigger: "sig".into(), replacement: "Cheers".into() },
            ],
        );
        assert_eq!(imported_cnt, 2);
        assert_eq!(merged.len(), 3);
        assert_eq!(find_exact_match(&merged, "br").unwrap().replacement, "Best regards,");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn formats_menu_preview_with_ellipsis() {
        let s = Snippet {
            trigger: "addr".into(),
            replacement: "Very long synthetic example string for menu truncation".into(),
        };
        let p = format_menu_preview(&s, 20);
        assert_eq!(p.chars().count(), 20);
        assert!(p.ends_with('…'));
    }

    #[test]
    fn layout_agnostic_match_works_across_layouts() {
        let list = vec![
            Snippet { trigger: "Су".into(), replacement: "С уважением,".into() },
            Snippet { trigger: "МИ".into(), replacement: "Мария И.".into() },
            Snippet { trigger: "MI".into(), replacement: "Maria I.".into() },
            Snippet { trigger: "t#".into(), replacement: "Tag#123".into() },
            Snippet { trigger: "ip-".into(), replacement: "10.0.0.1".into() },
        ];

        // Exact current match wins when both MI and МИ exist
        assert_eq!(
            find_layout_agnostic_match(&list, "MI", "MI", "ЬШ").unwrap().replacement,
            "Maria I."
        );
        assert_eq!(
            find_layout_agnostic_match(&list, "МИ", "VB", "МИ").unwrap().replacement,
            "Мария И."
        );
        // RU trigger typed in EN layout ("Ce" -> "Су")
        assert_eq!(
            find_layout_agnostic_match(&list, "Ce", "Ce", "Су").unwrap().replacement,
            "С уважением,"
        );
        // EN trigger with # typed in RU layout ("е№" -> "t#")
        assert_eq!(
            find_layout_agnostic_match(&list, "е№", "t#", "е№").unwrap().replacement,
            "Tag#123"
        );
        // EN trigger with - typed in RU layout ("шз-" -> "ip-")
        assert_eq!(
            find_layout_agnostic_match(&list, "шз-", "ip-", "шз-").unwrap().replacement,
            "10.0.0.1"
        );
    }

    #[test]
    fn crud_and_filter_snippets_work() {
        let mut list = vec![
            Snippet { trigger: "br".into(), replacement: "Best regards,".into() },
            Snippet { trigger: "Су".into(), replacement: "С уважением,".into() },
        ];

        assert_eq!(
            upsert_snippet(&mut list, None, "  ", "abc"),
            Err(SnippetError::EmptyTrigger)
        );
        assert_eq!(
            upsert_snippet(&mut list, None, "a=b", "abc"),
            Err(SnippetError::InvalidTriggerChars)
        );
        assert_eq!(
            upsert_snippet(&mut list, None, "ok", ""),
            Err(SnippetError::EmptyReplacement)
        );

        let idx = upsert_snippet(&mut list, None, "addr", "Line 1\r\nLine 2 [курсор]").unwrap();
        assert_eq!(idx, 2);
        assert_eq!(list[2].replacement, "Line 1\nLine 2 [курсор]");

        // Rename trigger cleanly
        let idx2 = upsert_snippet(&mut list, Some("br"), "reg", "Regards,").unwrap();
        assert_eq!(idx2, 0);
        assert_eq!(list[0].trigger, "reg");

        let filtered = filter_snippets(&list, "уваж");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].1.trigger, "Су");

        assert!(delete_snippet(&mut list, "reg"));
        assert!(!delete_snippet(&mut list, "missing"));
        assert_eq!(list.len(), 2);
    }
}
