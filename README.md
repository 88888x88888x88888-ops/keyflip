# KeyFlip

> [English](#english) | [Русский](#русский)

**KeyFlip** is a 100% offline, zero-network-import keyboard layout switcher, auto-replacement snippet engine, and tray language flag indicator (`RU ↔ EN`) for Windows 11 written in pure Rust + Win32 with a TempoHUD Frosted Glass tray UI.

---

## English

### Key Features

1. **Verifiable Privacy (`Zero-Network Binary` & `Volatile Zeroize`):**
   - Compiled with **zero external crates** and **zero network DLL imports** (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `dnsapi.dll`, `iphlpapi.dll` are completely absent from the PE import table).
   - Stores only the active line's transient ring buffer (up to 5 words × 64 keystrokes) in RAM, volatile-zeroized on `Space`, `Enter`, `Tab`, `Esc`, mouse clicks, or window/focus switches — never written to disk.
   - Automatic **Privacy Pause** in password fields (`UI Automation IsPassword` + `EM_GETPASSWORDCHAR`), password managers (`KeePassXC`, `Bitwarden`, `1Password`), RDP/SSH sessions, and fullscreen games.

2. **Built-In Frosted Glass Snippets Editor & Punto `replace.dat` Importer:**
   - Dedicated TempoHUD Frosted Glass **Snippets Editor** (`+ Add` or tray menu) plus a clickable **`List (N)`** quick-insert menu: instant search, create, edit, delete, multiline `\n`, 1-click `[cursor]` macro insertion, and `Ctrl+S` save.
   - Expands custom triggers on `Space` / `Tab` / `Enter` via atomic `SendInput` (zero clipboard pollution, zero stray delimiter spaces) in any active keyboard layout.
   - Native binary parser & **1-click importer** for Punto Switcher's `%APPDATA%\Yandex\Punto Switcher\User Data\replace.dat` (`PSRF` format), auto-importing on first run if `%APPDATA%\KeyFlip\snippets.toml` does not exist yet and live-reloading edits automatically. See `snippets.example.toml` for demo replacements.
   - **Single left-click** on the tray flag opens the clickable snippets list for instant insertion into the active window; **double left-click** opens the main settings panel; **right-click** opens the full context menu.
   - Automatic hook recovery after sleep, hibernation, or Modern Standby (`WM_POWERBROADCAST` + timer gap guard).
   - Configurable toggle to allow snippet expansion inside password fields while keeping layout auto-switching strictly disabled there.

3. **All-Language Tray Flags (`35+` Procedural Flags + ISO Fallback), Selection Transliteration & Clean `Win+V` Clipboard:**
   - Displays crisp antialiased procedural vector flags for **35+ world language layouts** (`RU`, `EN`, `DE`, `FR`, `UK`, `BE`, `KK`, `PL`, `ES`, `IT`, `PT`, `NL`, `SV`, `NO`, `DA`, `FI`, `IS`, `RO`, `HU`, `BG`, `LT`, `LV`, `ET`, `CS`/`SK`, `SR`, `HR`, `SL`, `EL`, `KA`, `HY`, `AZ`, `UZ`, `TR`, `HE`, `JA`, `KO`, `ZH`, `VI`, `TH`, `HI`, `ID`, `GA`, `AR`) plus a frosted glass ISO badge fallback for any rare layout.
   - Universal multi-layout switching & conversion via Win32 `ToUnicodeEx` (supports 2 non-English layouts or 3+ installed layouts seamlessly; fast `RU ↔ EN` bigram auto-switch stays safely scoped to `RU + EN`).
   - **Last-word conversion** (`Pause` or `2× Left Shift`) uses atomic `SendInput` (`VK_BACK` + layout mapping) and **never touches the clipboard**; repeated presses expand across the last `2..5` words.
   - **Selection layout conversion** (`Shift + Pause` or `2× Right Shift` for tablets/laptops without `Pause`), **Russian → Latin transliteration** (`Shift + Tab` when Russian text is selected; otherwise passes `Shift + Tab` through normally), and **CapsLock repair** (`Alt + Pause`) snapshot all HGLOBAL clipboard formats (including images and files), apply Windows 11 `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0`, and `CanUploadToCloudClipboard = 0`, and restore the original clipboard bit-for-bit.

4. **Dev & Code Shield + Opt-In Bigram Auto-Switch & UAC Support:**
   - Predictable **hotkey-only mode** for layout switching is active by default (zero false triggers).
   - Optional `RU ↔ EN` bigram/trigram auto-switching automatically steps back to hotkey-only inside IDEs/terminals (`VS Code`, `Antigravity IDE`, `Windows Terminal`, `pwsh`, `nvim`) and ignores `camelCase`, `snake_case`, URLs, paths, and `--flags`.
   - Pressing `Pause` right after an auto-switch reverts the word and offers 1-click addition to `%APPDATA%\KeyFlip\exceptions.toml`.
   - Lightweight frosted glass `RU` / `EN` micro-badge near the caret (`600 ms`) + optional Task Scheduler elevated startup (`HIGHEST` privileges).

### Hotkeys

| Shortcut | Action |
|---|---|
| `trigger` + `Space` / `Tab` / `Enter` | Expand auto-replacement snippet (with `[cursor]` support) |
| `Pause` or `2× Left Shift` | Convert last word (repeat for 2–5 words, or revert last auto-switch) |
| `Shift + Pause` or `2× Right Shift` | Convert selected text without polluting `Win+V` (tablet-friendly!) |
| `Shift + Tab` | Transliterate selected Russian text (`привет` → `privet`); normal `Shift+Tab` otherwise |
| `Alt + Pause` | Fix inverted CapsLock (`hELLO` → `Hello`, `пРИВЕТ` → `Привет`) |

### Screenshots

<p align="center">
  <img src="assets/screenshot-flyout-en.png" alt="KeyFlip Tray Panel (EN)" width="392" />
  <img src="assets/screenshot-about-en.png" alt="KeyFlip About View (EN)" width="392" />
  <img src="assets/screenshot-editor-en.png" alt="KeyFlip Snippets Editor (EN)" width="560" />
</p>

### Build & Verify Zero-Network Imports

```powershell
cargo test
cargo build --release
```

### Feedback & Other Projects

- Give this repository a `★ Star` to help others discover the utility.
- Explore our catalog of other free releases: [88888x88888x88888-ops/apps-catalog](https://github.com/88888x88888x88888-ops/apps-catalog)
- Found a bug or have a feature idea? Open an [Issue](https://github.com/88888x88888x88888-ops/keyflip/issues).

---

## Русский

**KeyFlip** — 100% локальный переключатель раскладки, движок автозамены сниппетов и индикатор языков в виде флагов (`RU ↔ EN`) в трее для Windows 11 без сетевых библиотек, на чистом Rust + Win32 с интерфейсом TempoHUD Frosted Glass.

### Основные возможности

1. **Доказуемая приватность (`0% сети` и `Zeroize`):**
   - Собирается **без внешних зависимостей** и **без сетевых DLL** (`ws2_32.dll`, `winhttp.dll`, `wininet.dll`, `dnsapi.dll`, `iphlpapi.dll` полностью отсутствуют в таблице импортов `.exe`).
   - В оперативной памяти хранится только кольцевой буфер последних `1..5` слов текущей строки (до `64` клавиш), который мгновенно затирается нулями (`write_volatile`) при `Enter`, `Tab`, `Esc`, клике мыши или смене окна и никогда не пишется на диск.
   - Автоматическая **Пауза приватности** в полях паролей (`UIA IsPassword` + `EM_GETPASSWORDCHAR`), менеджерах паролей (`KeePassXC`, `Bitwarden`, `1Password`), сессиях RDP и полноэкранных играх.

2. **Встроенный стеклянный редактор сниппетов и импорт из `Punto Switcher` (`replace.dat`):**
   - Встроенное окно **Редактор сниппетов** в стиле TempoHUD Frosted Glass (`+ Добавить` или через меню трея) и кликабельное меню **`Список (N)`**: поиск по триггеру и тексту, создание, правка, удаление, многострочный ввод (`\n`), кнопка вставки `[курсор]` и сохранение по `Ctrl+S`.
   - Мгновенно раскрывает набранный триггер по `Space` / `Tab` / `Enter` через атомарный `SendInput` (без порчи буфера обмена и без лишнего пробела/переноса) независимо от активной раскладки.
   - Встроенный бинарный парсер и **импорт в 1 клик** из `%APPDATA%\Yandex\Punto Switcher\User Data\replace.dat` (формат `PSRF`) с автоматическим первичным импортом и автоперезагрузкой при редактировании `%APPDATA%\KeyFlip\snippets.toml`. В комплекте есть демо-файл `snippets.example.toml` без личных данных.
   - **Одинарный клик ЛКМ** по флажку в трее открывает кликабельный список замен для мгновенной вставки в активное окно; **двойной клик ЛКМ** — главную панель программы; **ПКМ** — полное контекстное меню.
   - Автоматическое восстановление хуков клавиатуры и мыши после сна, гибернации и Modern Standby (`WM_POWERBROADCAST` + проверка паузы таймера).
   - Отдельная настройка разрешает автозамену сниппетов в полях паролей (при этом автопереключение раскладки в паролях всегда отключено).

3. **Флаги для всех языков в трее (`35+` флагов + ISO-бейдж), транслит выделенного и чистый буфер `Win+V`:**
   - Чёткие сглаженные процедурные флаги для **35+ мировых раскладок** (`RU`, `EN`, `DE`, `FR`, `UK`, `BE`, `KK`, `PL`, `ES`, `IT`, `PT`, `NL`, `SV`, `NO`, `DA`, `FI`, `IS`, `RO`, `HU`, `BG`, `LT`, `LV`, `ET`, `CS`/`SK`, `SR`, `HR`, `SL`, `EL`, `KA`, `HY`, `AZ`, `UZ`, `TR`, `HE`, `JA`, `KO`, `ZH`, `VI`, `TH`, `HI`, `ID`, `GA`, `AR`) и стеклянный ISO-бейдж для редких языков.
   - Универсальное переключение и перевод для 2 и 3+ установленных раскладок через Win32 `ToUnicodeEx` (включая `QWERTZ`/`AZERTY`/`Dvorak`; биграммное автопереключение безопасно ограничено парой `RU + EN`).
   - **Конвертация последнего слова** (`Pause` или `2× Left Shift`) работает через атомарный `SendInput` и **вообще не трогает буфер обмена**; повторное нажатие расширяет перевод на `2–5` слов.
   - **Конвертация выделенного фрагмента** (`Shift + Pause` или **`2× Right Shift`** для планшетов и ноутбуков без `Pause`), **транслитерация русского выделенного текста** (`Shift + Tab`: `привет мир → privet mir`; если русский текст не выделен — работает как обычный `Shift+Tab`) и **исправление `CapsLock`** (`Alt + Pause`, `пРИВЕТ → Привет`) сохраняют все форматы буфера (включая картинки и файлы), используют флаги Windows 11 `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0`, `CanUploadToCloudClipboard = 0` и восстанавливают исходный буфер бит-в-бит.

4. **Защита разработчика (`Dev Shield`), опциональный авторежим и работа в окнах Admin:**
   - По умолчанию включён предсказуемый **ручной режим по хоткею** (0 ложных срабатываний).
   - Опциональный авторежим `RU ↔ EN` отключается в IDE и терминалах (`VS Code`, `Antigravity IDE`, `Windows Terminal`, `pwsh`, `nvim`), игнорирует `camelCase`, `snake_case`, URL, пути и `--флаги`, а откат по `Pause` предлагает в 1 клик добавить слово в `%APPDATA%\KeyFlip\exceptions.toml`.
   - Невесомый стеклянный микро-бейдж `RU` / `EN` у текстовой каретки (`600 мс`) и опциональный запуск через Планировщик Windows (`HIGHEST` права) для работы в окнах Администратора без ежедневного UAC.

### Горячие клавиши

| Сочетание | Действие |
|---|---|
| `триггер` + `Space` / `Tab` / `Enter` | Раскрыть автозамену (поддержка `[курсор]` и `\n`) |
| `Pause` или `2× Left Shift` | Перевести последнее слово (повтор: `2–5` слов или откат автозамены) |
| `Shift + Pause` или `2× Right Shift` | Перевести выделенный текст без мусора в `Win+V` (удобно без клавиши `Pause`!) |
| `Shift + Tab` | Транслитерировать выделенный русский текст (`привет` → `privet`); иначе обычный `Shift+Tab` |
| `Alt + Pause` | Исправить `CapsLock` (`пРИВЕТ` → `Привет`, `hELLO` → `Hello`) |

### Скриншоты

<p align="center">
  <img src="assets/screenshot-flyout.png" alt="Панель KeyFlip (RU)" width="392" />
  <img src="assets/screenshot-about.png" alt="О программе KeyFlip (RU)" width="392" />
  <img src="assets/screenshot-editor.png" alt="Редактор сниппетов KeyFlip (RU)" width="560" />
</p>

### Обратная связь и другие проекты

Утилита бесплатна и с открытым исходным кодом:

- Поставьте звезду (`★ Star`) этому репозиторию — это помогает другим пользователям найти утилиту.
- Загляните в наш общий каталог релизов: [88888x88888x88888-ops/apps-catalog](https://github.com/88888x88888x88888-ops/apps-catalog) ([Веб-витрина](https://88888x88888x88888-ops.github.io/apps-catalog/))
- Нашли баг или есть идея для новой функции? Создайте [Issue](https://github.com/88888x88888x88888-ops/keyflip/issues).
