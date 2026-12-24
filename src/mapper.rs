//! Exact bidirectional US QWERTY <-> RU ЙЦУКЕН key and string conversion,
//! plus CapsLock case-inversion repair.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MappedKey {
    pub en_char: char,
    pub ru_char: char,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertDir {
    EnToRu,
    RuToEn,
}

/// Lookup table indexed by Windows Virtual Key (`vk`) or hardware scan code fallback.
/// Returns `(en_unshifted, en_shifted, ru_unshifted, ru_shifted, is_alpha)`.
fn key_entry(vk: u16, scan_code: u16) -> Option<(char, char, char, char, bool)> {
    // Check standard ASCII letters A-Z first
    match vk {
        0x41 => return Some(('a', 'A', 'ф', 'Ф', true)),
        0x42 => return Some(('b', 'B', 'и', 'И', true)),
        0x43 => return Some(('c', 'C', 'с', 'С', true)),
        0x44 => return Some(('d', 'D', 'в', 'В', true)),
        0x45 => return Some(('e', 'E', 'у', 'У', true)),
        0x46 => return Some(('f', 'F', 'а', 'А', true)),
        0x47 => return Some(('g', 'G', 'п', 'П', true)),
        0x48 => return Some(('h', 'H', 'р', 'Р', true)),
        0x49 => return Some(('i', 'I', 'ш', 'Ш', true)),
        0x4A => return Some(('j', 'J', 'о', 'О', true)),
        0x4B => return Some(('k', 'K', 'л', 'Л', true)),
        0x4C => return Some(('l', 'L', 'д', 'Д', true)),
        0x4D => return Some(('m', 'M', 'ь', 'Ь', true)),
        0x4E => return Some(('n', 'N', 'т', 'Т', true)),
        0x4F => return Some(('o', 'O', 'щ', 'Щ', true)),
        0x50 => return Some(('p', 'P', 'з', 'З', true)),
        0x51 => return Some(('q', 'Q', 'й', 'Й', true)),
        0x52 => return Some(('r', 'R', 'к', 'К', true)),
        0x53 => return Some(('s', 'S', 'ы', 'Ы', true)),
        0x54 => return Some(('t', 'T', 'е', 'Е', true)),
        0x55 => return Some(('u', 'U', 'г', 'Г', true)),
        0x56 => return Some(('v', 'V', 'м', 'М', true)),
        0x57 => return Some(('w', 'W', 'ц', 'Ц', true)),
        0x58 => return Some(('x', 'X', 'ч', 'Ч', true)),
        0x59 => return Some(('y', 'Y', 'н', 'Н', true)),
        0x5A => return Some(('z', 'Z', 'я', 'Я', true)),
        // Top digit row
        0x31 => return Some(('1', '!', '1', '!', false)),
        0x32 => return Some(('2', '@', '2', '"', false)),
        0x33 => return Some(('3', '#', '3', '№', false)),
        0x34 => return Some(('4', '$', '4', ';', false)),
        0x35 => return Some(('5', '%', '5', '%', false)),
        0x36 => return Some(('6', '^', '6', ':', false)),
        0x37 => return Some(('7', '&', '7', '?', false)),
        0x38 => return Some(('8', '*', '8', '*', false)),
        0x39 => return Some(('9', '(', '9', '(', false)),
        0x30 => return Some(('0', ')', '0', ')', false)),
        // OEM punctuation keys (also handle RU-alpha OEM keys `[`, `]`, `;`, `'`, `,`, `.`, `` ` ``)
        0xBD => return Some(('-', '_', '-', '_', false)), // VK_OEM_MINUS
        0xBB => return Some(('=', '+', '=', '+', false)), // VK_OEM_PLUS
        0xDB => return Some(('[', '{', 'х', 'Х', true)),  // VK_OEM_4
        0xDD => return Some((']', '}', 'ъ', 'Ъ', true)),  // VK_OEM_6
        0xDC => return Some(('\\', '|', '\\', '/', false)), // VK_OEM_5
        0xBA => return Some((';', ':', 'ж', 'Ж', true)),  // VK_OEM_1
        0xDE => return Some(('\'', '"', 'э', 'Э', true)), // VK_OEM_7
        0xBC => return Some((',', '<', 'б', 'Б', true)),  // VK_OEM_COMMA
        0xBE => return Some(('.', '>', 'ю', 'Ю', true)),  // VK_OEM_PERIOD
        0xBF => return Some(('/', '?', '.', ',', false)), // VK_OEM_2
        0xC0 => return Some(('`', '~', 'ё', 'Ё', true)),  // VK_OEM_3
        _ => {}
    }

    // Fallback by standard Set-1 hardware scan code if VK differs
    match scan_code {
        0x02 => Some(('1', '!', '1', '!', false)),
        0x03 => Some(('2', '@', '2', '"', false)),
        0x04 => Some(('3', '#', '3', '№', false)),
        0x05 => Some(('4', '$', '4', ';', false)),
        0x06 => Some(('5', '%', '5', '%', false)),
        0x07 => Some(('6', '^', '6', ':', false)),
        0x08 => Some(('7', '&', '7', '?', false)),
        0x09 => Some(('8', '*', '8', '*', false)),
        0x0A => Some(('9', '(', '9', '(', false)),
        0x0B => Some(('0', ')', '0', ')', false)),
        0x0C => Some(('-', '_', '-', '_', false)),
        0x0D => Some(('=', '+', '=', '+', false)),
        0x10 => Some(('q', 'Q', 'й', 'Й', true)),
        0x11 => Some(('w', 'W', 'ц', 'Ц', true)),
        0x12 => Some(('e', 'E', 'у', 'У', true)),
        0x13 => Some(('r', 'R', 'к', 'К', true)),
        0x14 => Some(('t', 'T', 'е', 'Е', true)),
        0x15 => Some(('y', 'Y', 'н', 'Н', true)),
        0x16 => Some(('u', 'U', 'г', 'Г', true)),
        0x17 => Some(('i', 'I', 'ш', 'Ш', true)),
        0x18 => Some(('o', 'O', 'щ', 'Щ', true)),
        0x19 => Some(('p', 'P', 'з', 'З', true)),
        0x1A => Some(('[', '{', 'х', 'Х', true)),
        0x1B => Some((']', '}', 'ъ', 'Ъ', true)),
        0x1E => Some(('a', 'A', 'ф', 'Ф', true)),
        0x1F => Some(('s', 'S', 'ы', 'Ы', true)),
        0x20 => Some(('d', 'D', 'в', 'В', true)),
        0x21 => Some(('f', 'F', 'а', 'А', true)),
        0x22 => Some(('g', 'G', 'п', 'П', true)),
        0x23 => Some(('h', 'H', 'р', 'Р', true)),
        0x24 => Some(('j', 'J', 'о', 'О', true)),
        0x25 => Some(('k', 'K', 'л', 'Л', true)),
        0x26 => Some(('l', 'L', 'д', 'Д', true)),
        0x27 => Some((';', ':', 'ж', 'Ж', true)),
        0x28 => Some(('\'', '"', 'э', 'Э', true)),
        0x29 => Some(('`', '~', 'ё', 'Ё', true)),
        0x2B => Some(('\\', '|', '\\', '/', false)),
        0x2C => Some(('z', 'Z', 'я', 'Я', true)),
        0x2D => Some(('x', 'X', 'ч', 'Ч', true)),
        0x2E => Some(('c', 'C', 'с', 'С', true)),
        0x2F => Some(('v', 'V', 'м', 'М', true)),
        0x30 => Some(('b', 'B', 'и', 'И', true)),
        0x31 => Some(('n', 'N', 'т', 'Т', true)),
        0x32 => Some(('m', 'M', 'ь', 'Ь', true)),
        0x33 => Some((',', '<', 'б', 'Б', true)),
        0x34 => Some(('.', '>', 'ю', 'Ю', true)),
        0x35 => Some(('/', '?', '.', ',', false)),
        _ => None,
    }
}

/// Maps a Windows Virtual Key / scan code + modifier state into exact EN and RU characters.
/// Note: on Windows, `CapsLock` affects letters (including RU letters on OEM keys `[`, `]`, `;`, `'`, `,`, `.`, `` ` ``),
/// whereas punctuation on EN (`[`, `;`, `,`, etc.) only shifts with `Shift`, not `CapsLock`.
pub fn key_from_vk_or_scan(vk: u16, scan_code: u16, shift: bool, caps: bool) -> Option<MappedKey> {
    let (en_lo, en_hi, ru_lo, ru_hi, is_ru_or_both_alpha) = key_entry(vk, scan_code)?;

    let en_is_alpha = en_lo.is_ascii_alphabetic();
    let en_upper = if en_is_alpha { shift ^ caps } else { shift };
    let ru_upper = if is_ru_or_both_alpha { shift ^ caps } else { shift };

    Some(MappedKey {
        en_char: if en_upper { en_hi } else { en_lo },
        ru_char: if ru_upper { ru_hi } else { ru_lo },
    })
}

#[inline]
pub fn map_char_en_to_ru(c: char) -> char {
    match c {
        'q' => 'й', 'Q' => 'Й',
        'w' => 'ц', 'W' => 'Ц',
        'e' => 'у', 'E' => 'У',
        'r' => 'к', 'R' => 'К',
        't' => 'е', 'T' => 'Е',
        'y' => 'н', 'Y' => 'Н',
        'u' => 'г', 'U' => 'Г',
        'i' => 'ш', 'I' => 'Ш',
        'o' => 'щ', 'O' => 'Щ',
        'p' => 'з', 'P' => 'З',
        '[' => 'х', '{' => 'Х',
        ']' => 'ъ', '}' => 'Ъ',
        'a' => 'ф', 'A' => 'Ф',
        's' => 'ы', 'S' => 'Ы',
        'd' => 'в', 'D' => 'В',
        'f' => 'а', 'F' => 'А',
        'g' => 'п', 'G' => 'П',
        'h' => 'р', 'H' => 'Р',
        'j' => 'о', 'J' => 'О',
        'k' => 'л', 'K' => 'Л',
        'l' => 'д', 'L' => 'Д',
        ';' => 'ж', ':' => 'Ж',
        '\'' => 'э', '"' => 'Э',
        'z' => 'я', 'Z' => 'Я',
        'x' => 'ч', 'X' => 'Ч',
        'c' => 'с', 'C' => 'С',
        'v' => 'м', 'V' => 'М',
        'b' => 'и', 'B' => 'И',
        'n' => 'т', 'N' => 'Т',
        'm' => 'ь', 'M' => 'Ь',
        ',' => 'б', '<' => 'Б',
        '.' => 'ю', '>' => 'Ю',
        '/' => '.', '?' => ',',
        '`' => 'ё', '~' => 'Ё',
        '@' => '"',
        '#' => '№',
        '$' => ';',
        '^' => ':',
        '&' => '?',
        '|' => '/',
        _ => c,
    }
}

#[inline]
pub fn map_char_ru_to_en(c: char) -> char {
    match c {
        'й' => 'q', 'Й' => 'Q',
        'ц' => 'w', 'Ц' => 'W',
        'у' => 'e', 'У' => 'E',
        'к' => 'r', 'К' => 'R',
        'е' => 't', 'Е' => 'T',
        'н' => 'y', 'Н' => 'Y',
        'г' => 'u', 'Г' => 'U',
        'ш' => 'i', 'Ш' => 'I',
        'щ' => 'o', 'Щ' => 'O',
        'з' => 'p', 'З' => 'P',
        'х' => '[', 'Х' => '{',
        'ъ' => ']', 'Ъ' => '}',
        'ф' => 'a', 'Ф' => 'A',
        'ы' => 's', 'Ы' => 'S',
        'в' => 'd', 'В' => 'D',
        'а' => 'f', 'А' => 'F',
        'п' => 'g', 'П' => 'G',
        'р' => 'h', 'Р' => 'H',
        'о' => 'j', 'О' => 'J',
        'л' => 'k', 'Л' => 'K',
        'д' => 'l', 'Д' => 'L',
        'ж' => ';', 'Ж' => ':',
        'э' => '\'', 'Э' => '"',
        'я' => 'z', 'Я' => 'Z',
        'ч' => 'x', 'Ч' => 'X',
        'с' => 'c', 'С' => 'C',
        'м' => 'v', 'М' => 'V',
        'и' => 'b', 'И' => 'B',
        'т' => 'n', 'Т' => 'N',
        'ь' => 'm', 'Ь' => 'M',
        'б' => ',', 'Б' => '<',
        'ю' => '.', 'Ю' => '>',
        'ё' => '`', 'Ё' => '~',
        '.' => '/', ',' => '?',
        '"' => '@',
        '№' => '#',
        ';' => '$',
        ':' => '^',
        '?' => '&',
        '/' => '|',
        _ => c,
    }
}

pub fn convert_en_to_ru(s: &str) -> String {
    s.chars().map(map_char_en_to_ru).collect()
}

pub fn convert_ru_to_en(s: &str) -> String {
    s.chars().map(map_char_ru_to_en).collect()
}

pub fn is_cyrillic(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

pub fn contains_cyrillic(s: &str) -> bool {
    s.chars().any(is_cyrillic)
}

/// Transliterates Russian Cyrillic text into readable Latin (`привет` -> `privet`, `Щука` -> `Shchuka`).
/// Non-Cyrillic characters (ASCII, digits, punctuation, whitespace) are preserved as-is.
pub fn transliterate_ru_to_lat(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() * 2);

    for (i, &c) in chars.iter().enumerate() {
        let next_is_upper = chars
            .get(i + 1)
            .copied()
            .is_some_and(|nc| nc.is_alphabetic() && nc.is_uppercase());

        let mapped: &str = match c {
            'а' => "a",
            'А' => "A",
            'б' => "b",
            'Б' => "B",
            'в' => "v",
            'В' => "V",
            'г' => "g",
            'Г' => "G",
            'д' => "d",
            'Д' => "D",
            'е' => "e",
            'Е' => "E",
            'ё' => "yo",
            'Ё' => if next_is_upper { "YO" } else { "Yo" },
            'ж' => "zh",
            'Ж' => if next_is_upper { "ZH" } else { "Zh" },
            'з' => "z",
            'З' => "Z",
            'и' => "i",
            'И' => "I",
            'й' => "y",
            'Й' => "Y",
            'к' => "k",
            'К' => "K",
            'л' => "l",
            'Л' => "L",
            'м' => "m",
            'М' => "M",
            'н' => "n",
            'Н' => "N",
            'о' => "o",
            'О' => "O",
            'п' => "p",
            'П' => "P",
            'р' => "r",
            'Р' => "R",
            'с' => "s",
            'С' => "S",
            'т' => "t",
            'Т' => "T",
            'у' => "u",
            'У' => "U",
            'ф' => "f",
            'Ф' => "F",
            'х' => "kh",
            'Х' => if next_is_upper { "KH" } else { "Kh" },
            'ц' => "ts",
            'Ц' => if next_is_upper { "TS" } else { "Ts" },
            'ч' => "ch",
            'Ч' => if next_is_upper { "CH" } else { "Ch" },
            'ш' => "sh",
            'Ш' => if next_is_upper { "SH" } else { "Sh" },
            'щ' => "shch",
            'Щ' => if next_is_upper { "SHCH" } else { "Shch" },
            'ъ' | 'Ъ' | 'ь' | 'Ь' => "",
            'ы' => "y",
            'Ы' => "Y",
            'э' => "e",
            'Э' => "E",
            'ю' => "yu",
            'Ю' => if next_is_upper { "YU" } else { "Yu" },
            'я' => "ya",
            'Я' => if next_is_upper { "YA" } else { "Ya" },
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(mapped);
    }

    out
}

/// Determines conversion direction for an arbitrary selected text fragment.
pub fn detect_target_direction(s: &str) -> ConvertDir {
    let mut cyr = 0usize;
    let mut lat = 0usize;
    for c in s.chars() {
        if is_cyrillic(c) {
            cyr += 1;
        } else if c.is_ascii_alphabetic() {
            lat += 1;
        }
    }
    if cyr > lat {
        ConvertDir::RuToEn
    } else {
        ConvertDir::EnToRu
    }
}

/// Converts text automatically (RU -> EN if majority Cyrillic, otherwise EN -> RU).
pub fn convert_text_auto(s: &str) -> (String, ConvertDir) {
    let dir = detect_target_direction(s);
    let converted = match dir {
        ConvertDir::EnToRu => convert_en_to_ru(s),
        ConvertDir::RuToEn => convert_ru_to_en(s),
    };
    (converted, dir)
}

/// Repairs inverted CapsLock text (e.g. `пРИВЕТ мИР` -> `Привет Мир`, `ПРИВЕТ` -> `привет`, `hELLO` -> `Hello`).
pub fn fix_caps_lock(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_lowercase() {
            for uc in c.to_uppercase() {
                out.push(uc);
            }
        } else if c.is_uppercase() {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_en_to_ru_words_and_punctuation() {
        assert_eq!(convert_en_to_ru("rbhbkkbwtq"), "кириллицей");
        assert_eq!(convert_en_to_ru("ghbdtn"), "привет");
        assert_eq!(convert_en_to_ru("cgfcb,j"), "спасибо");
        assert_eq!(convert_en_to_ru("j;blfybt"), "ожидание");
        assert_eq!(convert_en_to_ru("['nj"), "хэто");
        assert_eq!(convert_en_to_ru("ghbdtn? vbh/"), "привет, мир.");
        assert_eq!(convert_en_to_ru("Ghbdtn< Vbh>"), "ПриветБ МирЮ");
        assert_eq!(convert_en_to_ru("`krf"), "ёлка");
    }

    #[test]
    fn converts_ru_to_en_words_and_punctuation() {
        assert_eq!(convert_ru_to_en("руддщ"), "hello");
        assert_eq!(convert_ru_to_en("сщву"), "code");
        assert_eq!(convert_ru_to_en("руддщб цщкдвю"), "hello, world.");
        assert_eq!(convert_ru_to_en("РУДДЩ"), "HELLO");
        assert_eq!(convert_ru_to_en("ёлка"), "`krf");
    }

    #[test]
    fn auto_direction_handles_mixed_punctuation() {
        let (out1, dir1) = convert_text_auto("rbhbkkbwtq!");
        assert_eq!(dir1, ConvertDir::EnToRu);
        assert_eq!(out1, "кириллицей!");

        let (out2, dir2) = convert_text_auto("руддщ.");
        assert_eq!(dir2, ConvertDir::RuToEn);
        assert_eq!(out2, "hello/");
    }

    #[test]
    fn caps_lock_repair_works() {
        assert_eq!(fix_caps_lock("пРИВЕТ"), "Привет");
        assert_eq!(fix_caps_lock("hELLO wORLD"), "Hello World");
        assert_eq!(fix_caps_lock("ПРИВЕТ"), "привет");
    }

    #[test]
    fn vk_mapping_respects_shift_and_caps() {
        // 'a' / 'ф' with CapsLock on, Shift off -> 'A' / 'Ф'
        let k1 = key_from_vk_or_scan(0x41, 0x1E, false, true).unwrap();
        assert_eq!((k1.en_char, k1.ru_char), ('A', 'Ф'));

        // ',' / 'б' with CapsLock on, Shift off -> ',' on EN, 'Б' on RU
        let k2 = key_from_vk_or_scan(0xBC, 0x33, false, true).unwrap();
        assert_eq!((k2.en_char, k2.ru_char), (',', 'Б'));

        // '2' with Shift on -> '@' on EN, '"' on RU (CapsLock ignored)
        let k3 = key_from_vk_or_scan(0x32, 0x03, true, true).unwrap();
        assert_eq!((k3.en_char, k3.ru_char), ('@', '"'));
    }

    #[test]
    fn transliterates_russian_text_with_proper_casing() {
        assert_eq!(transliterate_ru_to_lat("привет мир"), "privet mir");
        assert_eq!(transliterate_ru_to_lat("Щука и ёжик"), "Shchuka i yozhik");
        assert_eq!(transliterate_ru_to_lat("ЩУКА"), "SHCHUKA");
        assert_eq!(transliterate_ru_to_lat("Юрий, Яблоко, Чай!"), "Yuriy, Yabloko, Chay!");
        assert_eq!(transliterate_ru_to_lat("объект 123 test"), "obekt 123 test");
        assert!(contains_cyrillic("hello привет"));
        assert!(!contains_cyrillic("hello world 123"));
    }
}
