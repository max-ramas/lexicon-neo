<div align="center">
🇷🇺 <b>Русский</b> • 🇬🇧 <a href="README.md">English</a>
</div>

<div align="center">

# lexn — Lexicon Neo

**Текстовый редактор и файловый менеджер в стиле десктопа — в терминале.**  
Привычные меню, мышь, стандартные шорткаты, Markdown-просмотр и мгновенный shell — один бинарник ~17 МБ.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexicon-neo)](https://crates.io/crates/lexicon-neo)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#установка)

\*Windows — best-effort (TTY / буфер обмена через PowerShell).

[Зачем](#зачем) • [Сравнение](#сравнение) • [Возможности](#возможности) • [Установка](#установка) • [Лицензия](#лицензия)

</div>

---

> ### Приватность
>
> **lexn** — local-first. Сам редактор никогда не открывает сетевых соединений: нет телеметрии, аналитики и выгрузки файлов. Установщики и `cargo binstall` качают артефакты только по вашей команде.
>
> Единственное исключение — по явной команде: `lexn --check-update` спрашивает у [`update.rms-ds.com`](https://update.rms-ds.com), вышла ли новая версия. В запросе канал, ОС, архитектура процессора и ваша версия (без аккаунта, имён и содержимого файлов); как при любом веб-запросе, сервер видит ваш IP-адрес. Ничего не скачивается и не устанавливается. Отключается переменной `LEXN_NO_UPDATE_CHECK=1`.

---

## Скриншоты

<p align="center">
  <img src="docs/media/lexn-demo.gif" alt="lexn demo" width="900">
</p>

| | |
| --- | --- |
| ![Редактор: подсветка синтаксиса и метки git](docs/media/editor.png)<br><sub>Редактор: подсветка синтаксиса и метки git</sub> | ![Просмотр Markdown](docs/media/markdown.png)<br><sub>Просмотр Markdown</sub> |
| ![Файл-менеджер и быстрый просмотр](docs/media/files.png)<br><sub>Файл-менеджер и быстрый просмотр</sub> | ![Выбор темы](docs/media/themes.png)<br><sub>Выбор темы</sub> |
| ![Меню в стиле Lotus](docs/media/menu.png)<br><sub>Меню в стиле Lotus</sub> |  |

## Зачем

TUI, который ведёт себя как небольшой десктопный комплект: меню Lotus, слои F-клавиш, двухпанельный FM, мультиокна, карман, Markdown-вид, темы и раскладки modern/classic — не покидая терминал.

Родословная UX — **Лексикон** и **FAR**: плотный, быстрый, с меню. **lexn** сохраняет эту мышечную память на современном Rust (rope, атомарное сохранение, tree-sitter, git-gutter), не превращаясь в DOS-текстовый процессор. Оригинал Лексикона — советская разработка с богатой русскоязычной аудиторией; **Neo** — универсальный инструмент (английский UI по умолчанию, русский — по желанию).

**Статус:** ранний beta / dogfood (`0.2.0`). См. [docs/release.md](docs/release.md), прежде чем полагаться на единственные копии важных файлов.

## Сравнение

Легенда: **✅** включено по умолчанию / готово к использованию · **⚠️ встроено** без плагинов, но нужно включить или это другой UX · **⚠️ плагин** · **❌** нет.

| Фича | nano | micro | vim | **lexn** |
| --- | --- | --- | --- | --- |
| Порог входа | Низкий (cryptic) | Нулевой (GUI) | Высокий (моды) | **Нулевой** (меню + F-клавиши) |
| Мышь | ⚠️ встроено (часто выкл. по умолчанию) | ✅ | ⚠️ встроено (`set mouse=a`) | ✅ по умолчанию (меню, FM, диалоги) |
| File Manager (2 панели) | ❌ | ❌ | ❌ | ✅ FAR-стиль |
| Файловые операции (cp/mv/rm/mkdir) | ❌ | ❌ | ⚠️ шелл / netrw | ✅ F5–F8 |
| Атрибуты (chmod) | ❌ | ❌ | ❌ | ✅ Ctrl+A |
| Quick Look + размер папок (Space) | ❌ | ❌ | ❌ | ✅ |
| Multi-document | ⚠️ буферы (не окна) | ✅ вкладки | ✅ buffers + tabs | ✅ до 10 окон (Alt+1…9) |
| Нативные хоткеи (Ctrl+C/V/Z/S) | ❌ | ✅ | ⚠️ remap / моды | ✅ (+ выделить всё) |
| Две раскладки (modern / classic) | ❌ | ❌ | ❌ | ✅ на лету |
| Soft wrap | ⚠️ | ✅ | ⚠️ встроено | ✅ gutter абзацев |
| Подсветка синтаксиса | ⚠️ базовая | ✅ | ✅ | ✅ tree-sitter |
| Git gutter + Diff vs HEAD | ❌ | ⚠️ плагин | ⚠️ плагин | ✅ из коробки |
| Встроенный subshell | ❌ | ❌ | ✅ `:terminal` | ✅ Ctrl+O FAR/MC |
| Прямоугольные блоки | ❌ | ❌ | ✅ visual-block (модальный) | ✅ немодальный |
| Мультикурсор | ❌ | ❌ | ⚠️ плагин | ✅ групповой undo |
| Второй буфер обмена | ❌ | ❌ | ✅ регистры | ✅ карман |
| OSC 52 (SSH clipboard) | ❌ | ❌ | ⚠️ плагин / term | ✅ (+ системный буфер) |
| Псевдографика / таблицы | ❌ | ❌ | ❌ | ✅ автостыковка |
| Markdown preview | ❌ | ❌ | ⚠️ плагин | ✅ |
| Поиск / замена по проекту | ❌ | ❌ | ✅ `:grep` / `:vimgrep` | ✅ project UI |
| `[[wikilink]]` / wiki-панель | ❌ | ❌ | ⚠️ плагин | ✅ |
| Восстановление сессии | ❌ | ⚠️ | ✅ `:mksession` | ✅ буферы, виды, тема |
| `.lex` (CP866 / UTF-8) | ❌ | ❌ | ❌ | ✅ |
| Темы | ❌ | ✅ | ✅ | ✅ 7 + редактор |
| Деплой | системный пакет | один бинарник | часто + runtime | **один бинарник**, без отдельного runtime |
| Размер бинарника | ~100 KiB | ~10 MiB | ~3 MiB | ~17 MiB |

## Возможности

| Область | Что есть |
| --- | --- |
| **Chrome** | Меню Lotus, полоса F1–F10 (слои Alt / Shift / Ctrl+K), двухпанельный FM в духе FAR |
| **Правка** | Rope, undo/redo (групповой multi-cursor), блоки, карман + OSC 52 / системный буфер |
| **Клавиши** | Профили `modern` и `classic` → один реестр Action ([docs/keymap.md](docs/keymap.md)) |
| **Виды** | Soft wrap, Markdown, hex, diff vs HEAD |
| **Проект** | Дерево + fuzzy, Quick Look, grep/replace, `[[wikilink]]` / wiki-панель |
| **Разметка** | Жирный / курсив / подчёркивание / код; выравнивание абзацев |
| **Темы** | Встроенные + JSON-редактор; язык UI (en / ru) |
| **Сессии** | Восстановление буферов, курсоров, скролла, темы, языка, флагов вида |
| **Форматы** | UTF-8; `.lex` с CP866/UTF-8; `lexn --to-md` |

## Быстрый старт

```bash
cargo run -p lexicon-neo
cargo run -p lexicon-neo -- README.ru.md
cargo run -p lexicon-neo -- --theme helix-dark --lang ru src/main.rs
cargo run -p lexicon-neo -- --help
```

**Правило:** без аргументов на TTY → интерактивный редактор. Флаги — для скриптов и `--help`. Подробнее: [docs/cli-ux.md](docs/cli-ux.md).

Голый `lexn` сначала открывает **файловый менеджер**. Space — Quick Look; Enter на крупных/бинарных файлах — подтверждение.

## Клавиши

Полная карта — [docs/keymap.md](docs/keymap.md). F1 показывает актуальный список.

| Клавиша | Действие |
|---------|----------|
| F10 / Esc | Меню Lotus (клик + колёсико по пунктам) |
| F1 | Справка; About — версия / RMS |
| F2 / Ctrl+E (в Markdown Ctrl+E оформляет код) | Файловый менеджер |
| Ctrl+O | Shell (как в MC/FAR; повтор / `exit` / Ctrl+D — назад) |
| Insert / Ctrl+T · F5–F8 | FM: метка · копирование · переименование · mkdir · удаление |
| Space · Ctrl+F3 | Quick Look · сортировка |
| Ctrl+A · Ctrl/Cmd+C X V | Выделить всё (+ копирование). В Terminal.app ⌘A перехватывает система |
| Ctrl+S / Z / Y / Q | Сохранить · отмена · повтор · выход |
| Мышь | Меню, F-полоса, диалоги выбора, выделение, FM, колёсико |

## Установка

```bash
# crates.io (пакет lexicon-neo → бинарник `lexn`)
cargo install lexicon-neo --locked

# Готовый бинарник (GitHub Releases)
cargo binstall lexicon-neo

# Homebrew (общий tap RMS)
brew tap max-ramas/tap
brew install lexn

# Из клона
cargo install --path crates/lexn --force

lexn --version
```

**Alpine / Docker:** `lexnm` — тот же редактор маленьким статическим musl-бинарником, см. [docs/mini.md](docs/mini.md).

Release CI (тег `v*`): linux (x86_64 + aarch64) / macOS arm64 / Windows — портативные `.tar.gz`/`.zip` **и** нативные `.deb`/`.rpm`/`.pkg`/`.msi` (как у Memory), плюс манифесты релиза `lexn` и `lexnm` для update center при наличии secrets, crates.io и Homebrew tap. Подробнее: [docs/release.md](docs/release.md) · [docs/homebrew.md](docs/homebrew.md).

### Обновление, откат и подписи

`lexn --check-update` сообщает, вышла ли новая версия; обновляйтесь тем же способом, каким ставили. Откат — установка прошлой версии (`cargo install lexicon-neo --version X.Y.Z --locked` или старый файл из [Releases](https://github.com/max-ramas/lexicon-neo/releases)). Программа и `.pkg` для macOS подписаны Developer ID и нотаризованы Apple. Файлы для Windows **не подписаны**, система об этом предупредит.

## Ваши данные

- **Кодировки `.lex`:** определяются при открытии (CP866 / UTF-8), выбираются при «Сохранить как», меняются по `Ctrl+K N`, задаются ключом `--encoding cp866|cp1251|utf8`. Символы, не помещающиеся в кодировку, молча не заменяются.
- **Вопрос перед потерей:** файл, изменённый вне lexn, существующий файл при «Сохранить как», копирование и перенос поверх существующих файлов и замена по проекту — сначала спрашивают.
- **Восстановление:** несохранённые буферы копируются в `~/.config/lexn/recovery/` и предлагаются после сбоя или закрытого терминала.
- **Сессии** лежат в `~/.config/lexn/sessions/`; в ваши проекты ничего не пишется.

## Документация

| Документ | Тема |
| --- | --- |
| [CHANGELOG.md](CHANGELOG.md) | Что вышло |
| [docs/keymap.md](docs/keymap.md) | Action и профили |
| [docs/cli-ux.md](docs/cli-ux.md) | TTY vs флаги |
| [docs/release.md](docs/release.md) | Готовность релиза и пайплайн |
| [docs/vision.md](docs/vision.md) | Фокус продукта |

## Лицензия

[AGPL-3.0-only](LICENSE) — GNU Affero General Public License v3.0.

RMS Digital Services · [rms-ds.com](https://rms-ds.com) · [support@rms-ds.com](mailto:support@rms-ds.com)
