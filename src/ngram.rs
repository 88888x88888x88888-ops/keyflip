//! Code-aware RU <-> EN bigram-contrast auto-switch classifier and Dev & Code Shield.

use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct TypingContext {
    pub process_name: String,
    pub dev_shield_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoSwitchDecision {
    Keep,
    SwitchToRu,
    SwitchToEn,
}

/// Processes where aggressive auto-switching must stay disabled (manual hotkey still works).
/// Note: Antigravity IDE is intentionally excluded here so natural-language chat prompts
/// auto-switch smoothly while inline code identifiers remain protected by `is_code_like_token`.
pub fn is_code_only_process(proc_name: &str) -> bool {
    let lower = proc_name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "code.exe"
            | "code"
            | "code - insiders.exe"
            | "windowsterminal.exe"
            | "wt.exe"
            | "cmd.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "wezterm-gui.exe"
            | "alacritty.exe"
            | "mintty.exe"
            | "nvim.exe"
            | "vim.exe"
            | "idea64.exe"
            | "rider64.exe"
            | "clion64.exe"
            | "pycharm64.exe"
            | "goland64.exe"
            | "rustrover64.exe"
            | "devenv.exe"
            | "cursor.exe"
            | "windsurf.exe"
            | "sublime_text.exe"
    )
}

fn is_file_ext_or_tld(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "rs" | "exe" | "dll" | "com" | "ru" | "org" | "net" | "io" | "dev" | "app"
            | "js" | "ts" | "tsx" | "jsx" | "py" | "go" | "c" | "cpp" | "h" | "hpp"
            | "cs" | "java" | "kt" | "dart" | "toml" | "json" | "md" | "txt" | "png"
            | "jpg" | "jpeg" | "webp" | "svg" | "zip" | "rar" | "7z" | "dat" | "bak"
            | "yml" | "yaml" | "css" | "scss" | "html" | "xml" | "log" | "ini" | "cfg"
            | "sh" | "ps1" | "cmd" | "bat" | "pdf" | "docx" | "xlsx" | "csv" | "sql"
    )
}

/// Detects code identifiers, paths, flags, URLs, mixed digits, file extensions, or camelCase/snake_case tokens.
pub fn is_code_like_token(token: &str) -> bool {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() < 3 {
        return true;
    }
    if token.starts_with('-') || token.starts_with('.') || token.contains("://") {
        return true;
    }
    if let Some((_, tail)) = token.rsplit_once('.') {
        if !tail.is_empty() && is_file_ext_or_tld(tail) {
            return true;
        }
    }
    let has_digit = chars.iter().any(|c| c.is_ascii_digit());
    let has_alpha = chars.iter().any(|c| c.is_alphabetic());
    if has_digit && has_alpha {
        return true;
    }
    if chars.iter().any(|&c| {
        matches!(
            c,
            '/' | '\\' | '@' | '_' | '=' | '+' | '*' | '<' | '>' | '#' | '$'
        )
    }) {
        return true;
    }
    // camelCase / PascalCase / mixed internal uppercase (skip normal TitleCase where only index 0 is upper)
    let mut saw_lower = false;
    for (idx, &c) in chars.iter().enumerate() {
        if idx > 0 && saw_lower && c.is_uppercase() {
            return true;
        }
        if c.is_lowercase() {
            saw_lower = true;
        }
    }
    false
}

fn has_en_vowel(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y'))
}

fn has_strict_en_vowel(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'))
}

fn has_ru_vowel(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            'а' | 'е' | 'ё' | 'и' | 'о' | 'у' | 'ы' | 'э' | 'ю' | 'я'
                | 'А' | 'Е' | 'Ё' | 'И' | 'О' | 'У' | 'Ы' | 'Э' | 'Ю' | 'Я'
        )
    })
}

const COMMON_EN_SAFE_WORDS: &[&str] = &[
    "the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "her", "was", "one",
    "our", "out", "day", "get", "has", "him", "his", "how", "man", "new", "now", "old", "see",
    "two", "way", "who", "boy", "did", "its", "let", "put", "say", "she", "too", "use", "had",
    "may", "end", "why", "ask", "men", "run", "own", "off", "big", "set", "try", "yet", "far",
    "few", "got", "yes", "via", "per", "fix", "add", "app", "key", "tab", "log", "bug", "dev",
    "api", "url", "win", "mac", "usb", "zip", "exe", "pdf", "png", "svg", "css", "sql", "git",
    "ssh", "ftp", "vpn", "ram", "cpu", "gpu", "ssd", "hdd", "led", "ios", "sdk", "cli", "gui",
    "ide", "orm", "dom", "xml", "yml", "ini", "cfg", "env", "src", "bin", "lib", "mod", "pub",
    "mut", "ref", "str", "vec", "box", "arc", "map", "int", "var", "val", "def", "cls", "fun",
    "ret", "err", "msg", "req", "res", "ack", "eof", "nil", "nan", "inf", "min", "max", "avg",
    "sum", "len", "cap", "idx", "pos", "row", "col", "top", "tag", "btn", "img", "div", "nav",
    "hub", "pro", "air", "six", "ten", "red", "hot", "ice", "job", "pay", "tax", "fee", "buy",
    "car", "bus", "eye", "ear", "arm", "leg", "dog", "cat", "sun", "sky", "sea", "god", "law",
    "war", "art", "pop", "hit", "cut", "fit", "bad", "low", "raw", "dry", "wet", "sad", "mad",
    "fat", "shy", "fly", "cry", "die", "lie", "tie", "pie", "tea", "cup", "bag", "pen", "hat",
    "bed", "bar", "jar", "fan", "van", "pan", "ton", "son", "mom", "dad", "bro", "sis", "auto",
    "menu", "list", "flag", "tray", "code", "file", "text", "name", "user", "data", "work",
    "time", "test", "like", "just", "have", "that", "this", "from", "with",
    "rhythm", "myth", "myths", "hymn", "hymns", "lynx", "sync", "crypt",
    "glyph", "nymph", "gypsy", "pygmy", "flyby", "tryst", "dryly", "slyly", "shyly", "wryly",
];

const COMMON_EN_BIGRAMS: &[&str] = &[
    "th", "he", "in", "er", "an", "re", "on", "at", "en", "nd", "ti", "es", "or", "te", "of",
    "ed", "is", "it", "al", "ar", "st", "to", "nt", "ng", "se", "ha", "as", "ou", "io", "le",
    "ve", "co", "me", "de", "hi", "ri", "ro", "ic", "ne", "ea", "ra", "ce", "li", "ch", "ll",
    "be", "ma", "si", "om", "ur", "ca", "el", "ta", "la", "ns", "di", "fo", "ho", "pe", "ec",
    "pr", "no", "ct", "us", "ac", "ot", "il", "tr", "ly", "nc", "et", "ut", "ss", "so", "rs",
    "un", "lo", "wa", "ge", "ie", "ee", "wi", "wh", "sh", "we", "ow", "ai", "oo", "qu", "ke",
    "pl", "gr", "br", "cr", "fr", "dr", "bl", "cl", "fl", "gl", "sl", "sp", "sw", "tw", "ck",
    "ld", "rk", "sk", "ft", "pt", "rt", "yo", "ag", "pa", "wo", "bu", "sy", "em", "ig", "gh",
    "ht", "up", "da", "ad", "na", "ty", "ry", "mi", "ki", "bo", "go", "mo", "po",
    "ey", "oa", "rd", "ay", "oy", "aw", "ew", "ui", "ue",
];

const COMMON_RU_BIGRAMS: &[&str] = &[
    "ст", "но", "то", "на", "ен", "ов", "ни", "ра", "во", "ко", "ро", "ос", "по", "пр", "ре",
    "ер", "го", "ли", "ал", "ор", "не", "ет", "ла", "ка", "ел", "те", "ва", "от", "ол", "та",
    "ло", "ак", "ан", "ат", "де", "ес", "за", "ил", "ин", "ис", "ит", "ле", "ме", "мо", "ня",
    "об", "од", "ое", "ой", "ок", "ом", "он", "оп", "па", "пе", "пи", "ри", "ру", "са", "се",
    "си", "ск", "сл", "со", "сп", "ти", "тр", "ту", "ть", "ся", "ул", "ум", "ун", "ус", "ут",
    "хо", "ча", "че", "чи", "чт", "ши", "ща", "ще", "щи", "ыв", "ый", "ым", "ых", "ьн", "ью",
    "ья", "эт", "ющ", "яв", "яз", "ян", "яс", "ят", "бя", "бы", "ве", "ви", "вн", "вс", "вы",
    "га", "гд", "ге", "гл", "да", "дл", "до", "др", "ду", "дь", "ег", "ед", "еж", "ей", "ек",
    "ем", "еп", "ех", "еч", "же", "жи", "зн", "зо", "зы", "ив", "иг", "ид", "из", "ик", "им",
    "ир", "иц", "ич", "ия", "ки", "кл", "кн", "кр", "ку", "лы", "лю", "ма", "ми", "мн", "му",
    "мы", "мя", "нк", "нн", "ну", "ны", "нь", "ог", "ож", "оз", "ои", "оч", "ош", "пл", "пн",
    "пт", "рд", "рж", "рк", "рн", "рс", "рт", "ры", "ря", "св", "см", "сн", "су", "сч", "сы",
    "тв", "тк", "тн", "ты", "уг", "уд", "уж", "уз", "ук", "ур", "уч", "ущ", "фа", "фи", "фо",
    "ха", "хр", "це", "ци", "чк", "чн", "чу", "ша", "ше", "шк", "шл", "шн", "що", "щу", "эк",
    "эл", "эм", "эн", "юб", "юд", "юж", "юл", "юр", "ют", "яд", "як", "ям", "яр", "яч", "ящ",
    "ав", "вт", "вш", "иш", "шу", "сс", "бо", "та", "ае", "иг", "че", "ск", "ль", "жн", "на",
    "юю", "бь", "кц", "вк", "дн", "жн", "зк", "кв", "кз", "мж", "мз", "нж", "пк", "пт", "рв",
    "тк", "тл", "тс", "тч", "чк", "чт", "шт", "ьк", "ьм", "ьс", "ьш", "юг", "юж", "юк", "яб",
    "яг", "як", "ям", "яп", "яр", "яс", "ят", "яц", "яч", "яш", "яз", "аз", "ам", "ар", "ас",
    "ач", "аш", "ащ", "аю", "ая", "бе", "бл", "бо", "бр", "бу", "ва", "вз", "вк", "вл", "вм",
    "вп", "вр", "вт", "ву", "вх", "ги", "гн", "го", "гр", "гу", "дв", "де", "ди", "дн", "ды",
    "дю", "дя", "еа", "ев", "ее", "ез", "ел", "ен", "ер", "ес", "ет", "еф", "ец", "еш", "ещ",
    "ею", "ея", "жа", "жд", "жу", "за", "зв", "зд", "зе", "зи", "зл", "зм", "зо", "зр", "зу",
    "зя", "иа", "иб", "ие", "иж", "ий", "ил", "ин", "ио", "ип", "ис", "ит", "иф", "их", "иш",
    "ищ", "ию", "ка", "кв", "ке", "ки", "кл", "ко", "кт", "ку", "ла", "лг", "ле", "лж", "ли",
    "лк", "лл", "лн", "ло", "лу", "лы", "ль", "лю", "ля", "ме", "мз", "ми", "мл", "мо", "мр",
    "му", "мы", "мя", "на", "не", "ни", "но", "нр", "нс", "нт", "ну", "ны", "нь", "ню", "ня",
    "оа", "об", "ов", "од", "ое", "ож", "оз", "ой", "ок", "ол", "ом", "он", "оо", "оп", "ор",
    "ос", "от", "оу", "оф", "ох", "оц", "оч", "ош", "ощ", "ою", "оя", "па", "пе", "пи", "пл",
    "по", "пр", "пс", "пу", "пы", "пь", "пя", "ра", "рб", "рв", "рг", "рд", "ре", "рз", "ри",
    "рк", "рл", "рм", "рн", "ро", "рп", "рс", "рт", "ру", "рх", "рц", "рч", "рш", "ры", "рь",
    "рю", "ря", "са", "сб", "св", "сд", "се", "си", "ск", "сл", "см", "сн", "со", "сп", "ср",
    "сс", "ст", "су", "сх", "сц", "сч", "сы", "сь", "сю", "ся", "та", "тв", "те", "ти", "тк",
    "тл", "тм", "тн", "то", "тр", "тс", "тт", "ту", "тц", "тч", "ты", "ть", "тю", "тя", "уа",
    "уб", "ув", "уг", "уд", "уе", "уж", "уз", "уи", "уй", "ук", "ул", "ум", "ун", "уо", "уп",
    "ур", "ус", "ут", "уф", "ух", "уц", "уч", "уш", "ущ", "ую", "уя", "фа", "фе", "фи", "фл",
    "фо", "фр", "фт", "фу", "ха", "хв", "хе", "хи", "хл", "хм", "хн", "хо", "хр", "хт", "ху",
    "ца", "це", "ци", "цк", "цу", "цы", "ча", "че", "чи", "чк", "чл", "чм", "чн", "чо", "чт",
    "чу", "чь", "ша", "шв", "ше", "ши", "шк", "шл", "шм", "шн", "шо", "шп", "шт", "шу", "шь",
    "ща", "ще", "щи", "щу", "щь", "ыб", "ыв", "ыг", "ыд", "ые", "ыз", "ый", "ык", "ыл", "ым",
    "ын", "ып", "ыр", "ыс", "ыт", "ых", "ыч", "ыш", "ьб", "ьв", "ьг", "ьд", "ье", "ьз", "ьи",
    "ьк", "ьл", "ьм", "ьн", "ьо", "ьп", "ьр", "ьс", "ьт", "ьф", "ьх", "ьц", "ьч", "ьш", "ьщ",
    "ью", "ья", "эв", "эг", "эд", "эй", "эк", "эл", "эм", "эн", "эп", "эр", "эс", "эт", "эф",
    "эх", "юб", "юг", "юд", "юе", "юз", "юй", "юк", "юл", "юм", "юн", "юр", "юс", "ют", "юх",
    "юч", "юш", "ющ", "яб", "яв", "яг", "яд", "яе", "яз", "яй", "як", "ял", "ям", "ян", "яп",
    "яр", "яс", "ят", "яу", "яф", "ях", "яц", "яч", "яш", "ящ",
];

/// Impossible or ultra-rare English bigrams that appear frequently when Russian words are typed on QWERTY.
const IMPOSSIBLE_EN_BIGRAMS: &[&str] = &[
    "bf", "bk", "bq", "bx", "bz", "cf", "cj", "cn", "cv", "cx", "cz",
    "df", "dk", "dx", "dz", "fb", "fc", "fd", "fg", "fh", "fj", "fk",
    "fm", "fn", "fp", "fq", "fv", "fw", "fx", "fz", "gb", "gc", "gd",
    "gf", "gj", "gk", "gp", "gq", "gv", "gx", "gz", "hb", "hc", "hd",
    "hf", "hg", "hh", "hj", "hk", "hp", "hq", "hv", "hw", "hx", "hz",
    "jb", "jc", "jd", "jf", "jg", "jh", "jj", "jk", "jl", "jm", "jn",
    "jp", "jq", "jr", "js", "jt", "jv", "jw", "jx", "jz", "kb", "kc",
    "kd", "kf", "kg", "kj", "kk", "km", "kp", "kq", "kv", "kx", "kz",
    "lj", "lq", "lx", "lz", "mg", "mj", "mk", "mq", "mx", "mz", "nj",
    "nq", "nx", "nz", "pb", "pf", "pg", "pj", "pk", "pq", "pv", "pw",
    "px", "pz", "qa", "qb", "qc", "qd", "qe", "qf", "qg", "qh", "qi",
    "qj", "qk", "ql", "qm", "qn", "qo", "qp", "qq", "qr", "qs", "qt",
    "qv", "qw", "qx", "qy", "qz", "rj", "rq", "rx", "sj", "sq", "sx",
    "sz", "tj", "tq", "tx", "tz", "vb", "vc", "vd", "vf", "vg", "vh",
    "vj", "vk", "vm", "vn", "vp", "vq", "vv", "vw", "vx", "vz", "wj",
    "wk", "wp", "wq", "wv", "wx", "wz", "xb", "xd", "xf", "xg", "xj",
    "xk", "xl", "xm", "xn", "xq", "xr", "xs", "xv", "xw", "xx", "xz",
    "yj", "yk", "yq", "yv", "yx", "yz", "zb", "zc", "zd", "zf", "zg",
    "zh", "zj", "zk", "zl", "zm", "zn", "zp", "zq", "zr", "zs", "zt",
    "zv", "zw", "zx", "wf", "yf", "cg",
];

/// Genuinely impossible Cyrillic bigrams (orthography violations + unnatural ЙЦУКЕН collisions).
const IMPOSSIBLE_RU_BIGRAMS: &[&str] = &[
    "жы", "шы", "чы", "щы", "кы", "гы", "хы", "йы", "ьы", "ъы",
    "яь", "юь", "ыь", "уь", "еь", "аь", "оь", "эь", "иь", "йь",
    "яъ", "юъ", "ыъ", "уъ", "еъ", "аъ", "оъ", "эъ", "иъ", "ьъ",
    "ъь", "ъъ", "ьь", "йй", "цй", "щй", "фй", "ыы", "эя", "яэ",
    "щя", "щю", "чя", "чю", "шя", "шю", "жя", "жю",
    "дщ", "щв", "цщ", "пш", "щт", "сщ", "щм", "ьщ", "йц", "ьт", "кп", "фз",
    "щф", "щп", "щг", "щд", "щж", "щз", "щб", "щс", "щх", "щц", "щч", "щш",
    "фж", "фх", "фч", "фш", "фщ",
];

/// Distinct Cyrillic trigrams produced when common English words are typed on ЙЦУКЕН.
const EN_IN_RU_TRIGRAMS: &[&str] = &[
    "рудд", "сщв", "цщк", "щкд", "пше", "еру", "знер", "кгы", "цшт", "вщц", "щцы", "фзз",
];

const RU_PUNCT_CHARS_IN_EN_WORD: &[char] = &[',', ';', '\'', '[', ']', '`', '.'];

fn normalize_ru_lower(s: &str) -> String {
    s.chars().flat_map(|c| c.to_lowercase()).collect()
}

fn count_matching_bigrams(lower: &str, table: &[&str]) -> usize {
    let chars: Vec<char> = lower.chars().collect();
    let mut hits = 0usize;
    let mut pair = String::with_capacity(8);
    for w in chars.windows(2) {
        pair.clear();
        pair.push(w[0]);
        pair.push(w[1]);
        if table.contains(&pair.as_str()) {
            hits += 1;
        }
    }
    hits
}

fn has_matching_trigram(lower: &str, table: &[&str]) -> bool {
    table.iter().any(|t| lower.contains(t))
}

/// Evaluates whether the just-completed word should trigger an automatic layout switch.
pub fn analyze_word(
    en_str: &str,
    ru_str: &str,
    typed_as_ru: bool,
    ctx: &TypingContext,
    exceptions: &HashSet<String>,
) -> AutoSwitchDecision {
    if ctx.dev_shield_enabled && is_code_only_process(&ctx.process_name) {
        return AutoSwitchDecision::Keep;
    }

    let current = if typed_as_ru { ru_str } else { en_str };
    if is_code_like_token(current) {
        return AutoSwitchDecision::Keep;
    }

    let cur_lower = normalize_ru_lower(current);
    if exceptions.contains(&cur_lower) {
        return AutoSwitchDecision::Keep;
    }

    let en_lower = en_str.to_ascii_lowercase();
    let ru_lower = normalize_ru_lower(ru_str);

    if !typed_as_ru {
        if COMMON_EN_SAFE_WORDS.contains(&en_lower.as_str()) {
            return AutoSwitchDecision::Keep;
        }
        let ru_alpha_count = ru_lower
            .chars()
            .filter(|c| matches!(c, 'а'..='я' | 'ё'))
            .count();
        if ru_alpha_count < 3 || !has_ru_vowel(&ru_lower) {
            return AutoSwitchDecision::Keep;
        }
        let en_has_ru_punct = en_lower
            .chars()
            .any(|c| RU_PUNCT_CHARS_IN_EN_WORD.contains(&c));

        let en_bad = count_matching_bigrams(&en_lower, IMPOSSIBLE_EN_BIGRAMS);
        let ru_bad = count_matching_bigrams(&ru_lower, IMPOSSIBLE_RU_BIGRAMS);
        let en_good = count_matching_bigrams(&en_lower, COMMON_EN_BIGRAMS);
        let ru_good = count_matching_bigrams(&ru_lower, COMMON_RU_BIGRAMS);
        let en_vowels = has_en_vowel(&en_lower);
        let strict_en_vowels = has_strict_en_vowel(&en_lower);
        let bigram_count = en_lower.chars().count().saturating_sub(1);

        if ru_bad == 0
            && (en_has_ru_punct
                || !en_vowels
                || en_bad >= 2
                || (en_bad >= 1 && ru_good > en_good)
                || (en_good == 0 && ru_good >= 2)
                || (!strict_en_vowels && ru_good == bigram_count && bigram_count >= 3)
                || (ru_good == bigram_count && bigram_count >= 3 && ru_good >= en_good + 2)
                || (ru_good >= en_good + 3 && en_good * 2 < bigram_count))
        {
            return AutoSwitchDecision::SwitchToRu;
        }
    } else {
        let en_alpha_count = en_lower.chars().filter(|c| c.is_ascii_alphabetic()).count();
        if en_alpha_count < 3 || !has_en_vowel(&en_lower) {
            return AutoSwitchDecision::Keep;
        }
        let ru_bad = count_matching_bigrams(&ru_lower, IMPOSSIBLE_RU_BIGRAMS);
        let en_bad = count_matching_bigrams(&en_lower, IMPOSSIBLE_EN_BIGRAMS);
        let en_good = count_matching_bigrams(&en_lower, COMMON_EN_BIGRAMS);
        let ru_good = count_matching_bigrams(&ru_lower, COMMON_RU_BIGRAMS);
        let ru_vowels = has_ru_vowel(&ru_lower);
        let en_in_ru_tri = has_matching_trigram(&ru_lower, EN_IN_RU_TRIGRAMS);
        let bigram_count = ru_lower.chars().count().saturating_sub(1);

        if en_bad == 0
            && (!ru_vowels
                || ru_bad >= 1
                || en_in_ru_tri
                || (en_good >= ru_good + 3 && ru_good * 2 < bigram_count))
        {
            return AutoSwitchDecision::SwitchToEn;
        }
    }

    AutoSwitchDecision::Keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapper::{convert_en_to_ru, convert_ru_to_en};

    fn default_ctx() -> TypingContext {
        TypingContext {
            process_name: "notepad.exe".to_string(),
            dev_shield_enabled: true,
        }
    }

    fn check_en_typed(en: &str) -> AutoSwitchDecision {
        let ru = convert_en_to_ru(en);
        analyze_word(en, &ru, false, &default_ctx(), &HashSet::new())
    }

    fn check_ru_typed(ru: &str) -> AutoSwitchDecision {
        let en = convert_ru_to_en(ru);
        analyze_word(&en, ru, true, &default_ctx(), &HashSet::new())
    }

    #[test]
    fn detects_russian_typed_in_en_layout() {
        for word in [
            "rbhbkkbwtq",  // кириллицей
            "ghbdtn",      // привет
            "cgfcb,j",     // спасибо
            "lj,hsq",      // добрый
            "pf,sk",       // забыл
            "dctv",        // всем
            "xnj",         // что
            "gjrf",        // пока
            "j;blfybt",    // ожидание
            "fdnjpfvtyf",  // автозамена
            "zpsrf",       // языка
            "hf,jnftn",    // работает
            "gbcfk",       // писал
            "heccrjv",     // русском
            "fyukbqcrjq",  // английской
            "hfcrkflrt",   // раскладке
            "ybxtuj",      // ничего
            "pfvtyf",      // замена
            "cjrhfotybq",  // сокращений
            "njkmrj",      // только
            "ljk;yf",      // должна
            "k.,jq",       // любой
            "gbie",        // пишу
            "heccrbq",     // русский
            "zpsr",        // язык
            "vtyz",        // меня
            "jyb",         // они
            "tuj",         // его
            "ytne",        // нету
            "pyf.",        // знаю
            "k.,k.",       // люблю
            "ybrfr",       // никак
            "ytvyjuj",     // немного
            "gbib",        // пиши
            "gbibnt",      // пишите
        ] {
            assert_eq!(
                check_en_typed(word),
                AutoSwitchDecision::SwitchToRu,
                "expected SwitchToRu for {word}"
            );
        }
    }

    #[test]
    fn detects_english_typed_in_ru_layout() {
        for word in [
            "руддщ",  // hello
            "сщву",   // code
            "цщкдв",  // world
            "пшеруи", // github
            "знерщт", // python
            "кгые",   // rust
            "цштвщцы",// windows
        ] {
            assert_eq!(
                check_ru_typed(word),
                AutoSwitchDecision::SwitchToEn,
                "expected SwitchToEn for {word}"
            );
        }
    }

    #[test]
    fn preserves_valid_english_words() {
        for word in [
            "hello", "world", "github", "keyboard", "window", "switch",
            "config", "password", "system", "readme", "build", "update",
            "privacy", "release", "desktop", "right", "night", "carbon",
            "rhythm", "growth", "width", "subhead", "the", "and", "for",
            "you", "not", "but", "with", "from", "this", "that", "have",
            "just", "like", "work", "time", "test", "file", "text", "name",
            "user", "data", "code", "list", "menu", "flag", "tray", "auto",
            "main.rs", "replace.dat", "example.com", "google.ru",
        ] {
            assert_eq!(
                check_en_typed(word),
                AutoSwitchDecision::Keep,
                "should keep valid EN word {word}"
            );
        }
    }

    #[test]
    fn preserves_valid_russian_words() {
        for word in [
            "привет",
            "спасибо",
            "кириллицей",
            "раскладка",
            "клавиатура",
            "работает",
            "пароль",
            "настройки",
            "удача",
            "будет",
            "теперь",
            "звезда",
            "дверь",
            "автозамена",
            "языка",
            "писал",
            "русском",
            "английской",
            "ничего",
            "сокращений",
            "должна",
            "любой",
            "знаю",
            "люблю",
            "немного",
        ] {
            assert_eq!(
                check_ru_typed(word),
                AutoSwitchDecision::Keep,
                "should keep valid RU word {word}"
            );
        }
    }

    #[test]
    fn dev_shield_blocks_ide_and_code_tokens() {
        let ide_ctx = TypingContext {
            process_name: "Code.exe".to_string(),
            dev_shield_enabled: true,
        };
        assert_eq!(
            analyze_word("ghbdtn", "привет", false, &ide_ctx, &HashSet::new()),
            AutoSwitchDecision::Keep
        );

        let term_ctx = TypingContext {
            process_name: "WindowsTerminal.exe".to_string(),
            dev_shield_enabled: true,
        };
        assert_eq!(
            analyze_word("rbhbkkbwtq", "кириллицей", false, &term_ctx, &HashSet::new()),
            AutoSwitchDecision::Keep
        );

        // Antigravity chat allows prose while code-like tokens still stay Keep
        let ag_ctx = TypingContext {
            process_name: "Antigravity.exe".to_string(),
            dev_shield_enabled: true,
        };
        assert_eq!(
            analyze_word("ghbdtn", "привет", false, &ag_ctx, &HashSet::new()),
            AutoSwitchDecision::SwitchToRu
        );

        for code_tok in ["camelCase", "snake_case", "--verbose", "C:\\Users", "https://github.com", "v0.1.0", ".gitignore"] {
            assert_eq!(
                check_en_typed(code_tok),
                AutoSwitchDecision::Keep,
                "code token {code_tok} should stay Keep"
            );
        }

        let mut exc = HashSet::new();
        exc.insert("ghbdtn".to_string());
        assert_eq!(
            analyze_word("ghbdtn", "привет", false, &default_ctx(), &exc),
            AutoSwitchDecision::Keep
        );
    }
}
