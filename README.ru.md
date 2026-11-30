<div align="center">
🇷🇺 <b>Русский</b> • 🇬🇧 <a href="README.md">English</a>
</div>

<div align="center">

# lexn — Lexicon Neo

**Классический UX Лексикона / FAR в современном Rust TUI** — меню Lotus, слои F-клавиш, два профиля клавиш, мультиокна, карман, блоки, темы и подсветка tree-sitter.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexn)](https://crates.io/crates/lexn)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#установка)

\*Windows — best-effort (TTY / буфер обмена через PowerShell).

[Зачем](#зачем) • [Сравнение](#сравнение) • [Возможности](#возможности) • [Установка](#установка) • [Лицензия](#лицензия)

</div>

---

> ### Приватность
> **lexn** — local-first. Нет телеметрии, аналитики и выгрузки ваших файлов.
> Единственный опциональный контакт с RMS — **проверка обновлений** на [`update.rms-ds.com`](https://update.rms-ds.com)
> (ОС, архитектура CPU и версия — без аккаунта и без содержимого файлов). Отключение: `LEXN_NO_UPDATE_CHECK=1`,
> когда появится клиентский путь проверки. Установщики и `cargo binstall` скачивают только то, что вы запросили.

---

## Зачем

Лексикон и FAR показали, что плотный TUI может быть быстрым: меню Lotus, слои F-клавиш, две панели, карман, линейные и прямоугольные блоки. **lexn** сохраняет эту мышечную память на Rust — rope-буфер, атомарное сохранение, темы, git-gutter, нечёткий поиск по проекту, Markdown-вид и переключатель modern/classic — без превращения в DOS-текстовый процессор.

Исторически оригинал Лексикона — советская разработка с богатой русскоязычной аудиторией; **Neo** — универсальный инструмент (английский UI по умолчанию, русский — по желанию).

**Статус:** ранний beta / dogfood (`0.1.0`). См. [docs/release.md](docs/release.md), прежде чем полагаться на единственные копии важных файлов.

## Сравнение

Где **lexn** относительно привычных терминальных редакторов (только встроенное; плагины — ⚠️):

| Фича | nano | micro | vim | **lexn** |
| --- | --- | --- | --- | --- |
| Порог входа | Низкий (cryptic) | Нулевой (GUI) | Высокий (моды) | **Нулевой** (меню + F-клавиши) |
| Мышь | ❌ | ✅ | ⚠️ конфиг | ✅ (меню, FM, диалоги, выделение) |
| File Manager (2 панели) | ❌ | ❌ | ❌ | ✅ FAR-стиль |
| Файловые операции (cp/mv/rm/mkdir) | ❌ | ❌ | ⚠️ шелл | ✅ F5–F8 |
| Атрибуты (chmod) | ❌ | ❌ | ❌ | ✅ Ctrl+A |
| Quick Look + размер папок (Space) | ❌ | ❌ | ❌ | ✅ |
| Multi-document (до 10 окон) | ❌ | ⚠️ вкладки | ⚠️ буферы | ✅ Alt+1…9 / меню Window |
| Нативные хоткеи (Ctrl+C/V/Z/S) | ❌ | ✅ | ⚠️ настройка | ✅ (+ выделить всё) |
| Две раскладки (modern / classic) | ❌ | ❌ | ❌ | ✅ на лету |
| Soft wrap | ⚠️ | ✅ | ⚠️ | ✅ gutter абзацев |
| Подсветка синтаксиса | ⚠️ regex | ✅ | ✅ | ✅ tree-sitter |
| Git gutter + Diff vs HEAD | ❌ | ⚠️ плагин | ⚠️ плагин | ✅ из коробки |
| Встроенный subshell (Ctrl+O) | ❌ | ❌ | ⚠️ `:terminal` | ✅ FAR/MC |
| Прямоугольные блоки | ❌ | ❌ | ✅ модальный | ✅ немодальный |
| Мультикурсор | ❌ | ❌ | ⚠️ плагин | ✅ групповой undo |
| Карман (мультибуфер) | ❌ | ❌ | ⚠️ регистры | ✅ |
| OSC 52 (SSH clipboard) | ❌ | ❌ | ⚠️ плагин | ✅ (+ системный буфер) |
| Псевдографика / таблицы | ❌ | ❌ | ❌ | ✅ автостыковка |
| Markdown view | ❌ | ❌ | ⚠️ плагин | ✅ |
| Project grep / replace | ❌ | ❌ | ⚠️ плагин | ✅ |
| `[[wikilink]]` / wiki-панель | ❌ | ❌ | ⚠️ плагин | ✅ |
| Восстановление сессии | ❌ | ⚠️ | ⚠️ | ✅ буферы, виды, тема |
| `.lex` (CP866 / UTF-8) | ❌ | ❌ | ❌ | ✅ |
| Темы | ❌ | ✅ | ✅ | ✅ 7 + редактор |
| Зависимости при деплое | Системные либы | Один бинарник | Runtime-файлы | **0** (статический бинарник) |
| Размер бинарника | ~100 KiB | ~10 MiB | ~3 MiB | ~16.5 MiB |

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
cargo run -p lexn
cargo run -p lexn -- README.ru.md
cargo run -p lexn -- --theme helix-dark --lang ru src/main.rs
cargo run -p lexn -- --help
```

**Правило:** без аргументов на TTY → интерактивный редактор. Флаги — для скриптов и `--help`. Подробнее: [docs/cli-ux.md](docs/cli-ux.md).

Голый `lexn` сначала открывает **файловый менеджер**. Space — Quick Look; Enter на крупных/бинарных файлах — подтверждение.

## Клавиши

Полная карта — [docs/keymap.md](docs/keymap.md). F1 показывает актуальный список.

| Клавиша | Действие |
|---------|----------|
| F10 / Esc | Меню Lotus (клик + колёсико по пунктам) |
| F1 | Справка; About — версия / RMS |
| F2 / Ctrl+E | Файловый менеджер |
| Ctrl+O | Shell (как в MC/FAR; повтор / `exit` / Ctrl+D — назад) |
| Insert / Ctrl+T · F5–F8 | FM: метка · копирование · переименование · mkdir · удаление |
| Space · Ctrl+F3 | Quick Look · сортировка |
| Ctrl+A · Ctrl/Cmd+C X V | Выделить всё (+ копирование). В Terminal.app ⌘A перехватывает система |
| Ctrl+S / Z / Y / Q | Сохранить · отмена · повтор · выход |
| Мышь | Меню, F-полоса, диалоги выбора, выделение, FM, колёсико |

## Установка

```bash
# Homebrew (общий tap RMS) — предпочтительно
brew tap max-ramas/tap
brew install lexn

# Готовый бинарник с GitHub Releases
cargo binstall --git https://github.com/max-ramas/lexicon-neo lexn
# или скачать lexn_*_*.tar.gz / .zip со страницы Releases

# Из git / клона (имя бинарника по-прежнему `lexn`)
cargo install --git https://github.com/max-ramas/lexicon-neo --locked
```

> **Замечание:** имя `lexn` на crates.io занято чужим проектом, а ряд `lexn-*` — плейсхолдерами. Пока пакеты не переименуют, используйте Homebrew / Releases / `cargo install --git`.

Пайплайн: [docs/release.md](docs/release.md) · Homebrew: [docs/homebrew.md](docs/homebrew.md).

## Документация

| Документ | Тема |
| --- | --- |
| [CHANGELOG.md](CHANGELOG.md) | Что вышло |
| [docs/keymap.md](docs/keymap.md) | Action и профили |
| [docs/cli-ux.md](docs/cli-ux.md) | TTY vs флаги |
| [docs/release.md](docs/release.md) | Готовность 0.1.0 и пайплайн |
| [docs/vision.md](docs/vision.md) | Фокус продукта |

## Лицензия

[AGPL-3.0-only](LICENSE) — GNU Affero General Public License v3.0.

RMS Digital Services · [rms-ds.com](https://rms-ds.com) · [support@rms-ds.com](mailto:support@rms-ds.com)
