<div align="center">
🇷🇺 <b>Русский</b> • 🇬🇧 <a href="README.md">English</a>
</div>

<div align="center">

# lexn — Lexicon Neo

**Текстовый редактор и файловый менеджер в стиле десктопа — в терминале.**  
Привычные меню, мышь, стандартные шорткаты, Markdown-просмотр и мгновенный shell — в одном бинарнике: `lexn` (~19 МБ) или [`lexnm`](#lexnm-для-alpine-и-docker) (~2 МБ) для Alpine и Docker.

[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![Crates.io](https://img.shields.io/crates/v/lexicon-neo)](https://crates.io/crates/lexicon-neo)
[![Release](https://img.shields.io/github/v/release/max-ramas/lexicon-neo?color=blue)](https://github.com/max-ramas/lexicon-neo/releases)
![Downloads](https://img.shields.io/github/downloads/max-ramas/lexicon-neo/total)
![CI](https://github.com/max-ramas/lexicon-neo/actions/workflows/ci.yml/badge.svg)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows*-lightgrey)](#установка)

\*Windows — best-effort (TTY / буфер обмена через PowerShell).

[Зачем](#зачем) • [lexnm](#lexnm-для-alpine-и-docker) • [Скачать](#скачать) • [Сравнение](#сравнение) • [Возможности](#возможности) • [Установка](#установка) • [Лицензия](#лицензия)

</div>

---

> ### Приватность
>
> **lexn** — local-first. Сам редактор никогда не открывает сетевых соединений: нет телеметрии, аналитики и выгрузки файлов. Установщики и `cargo binstall` качают артефакты только по вашей команде.
>
> Единственное исключение — по явной команде: `lexn --check-update` спрашивает у [`update.rms-ds.com`](https://update.rms-ds.com), вышла ли новая версия. В запросе канал, ОС, архитектура процессора и ваша версия (без аккаунта, имён и содержимого файлов); как при любом веб-запросе, сервер видит ваш IP-адрес. Ничего не скачивается и не устанавливается. `lexnm --check-update` делает то же самое через системный `curl` или `wget`. Отключается переменной `LEXN_NO_UPDATE_CHECK=1`.
>
> [Ссылки для скачивания](#скачать) ведут на тот же сервер, он считает скачивания (ссылки помечены `src=readme`).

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

**Статус:** ранний beta / dogfood (`0.3.0`). См. [docs/release.md](docs/release.md), прежде чем полагаться на единственные копии важных файлов.

## lexnm для Alpine и Docker

В разработке и DevOps есть задачи, где лёгкость важнее богатой подсветки кода. `lexnm` (Lexicon Neo Mini) сделан для образов Alpine и Docker: удобство и мощь Lexicon Neo в одном статическом бинарнике около 2 МБ, а размер сэкономлен на некритичных частях. Подсветка кода упрощена — тот, кто дошёл до сборки образов Alpine и Docker, легко с этим справится :)

Всё описанное на этой странице относится к обоим, кроме того, что названо в [таблице сравнения](#сравнение) и [docs/mini.md](docs/mini.md): подсветка, размер, платформы и способ соединения у `--check-update`.

## Скачать

Ссылки всегда отдают последний релиз с сервера обновлений [update.rms-ds.com](https://update.rms-ds.com).

| Система | `lexn` | `lexnm` |
| --- | --- | --- |
| Linux x86_64 | [.deb](https://update.rms-ds.com/get/lexn/deb?platform=linux&arch=amd64&src=readme) · [.rpm](https://update.rms-ds.com/get/lexn/rpm?platform=linux&arch=amd64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=linux&arch=amd64&src=readme) | [.tar.gz](https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=amd64&src=readme) |
| Linux aarch64 | [.deb](https://update.rms-ds.com/get/lexn/deb?platform=linux&arch=arm64&src=readme) · [.rpm](https://update.rms-ds.com/get/lexn/rpm?platform=linux&arch=arm64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=linux&arch=arm64&src=readme) | [.tar.gz](https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=arm64&src=readme) |
| macOS (Apple Silicon) | [.pkg](https://update.rms-ds.com/get/lexn/pkg?platform=darwin&arch=arm64&src=readme) · [.tar.gz](https://update.rms-ds.com/get/lexn/tar.gz?platform=darwin&arch=arm64&src=readme) | — |
| Windows x64 | [.msi](https://update.rms-ds.com/get/lexn/msi?platform=windows&arch=amd64&src=readme) · [.zip](https://update.rms-ds.com/get/lexn/zip?platform=windows&arch=amd64&src=readme) | — |

`lexnm` в образе (архитектуру подставляет BuildKit):

```dockerfile
FROM alpine:3.22
ARG TARGETARCH
RUN wget -qO- "https://update.rms-ds.com/get/lexnm/tar.gz?platform=linux&arch=${TARGETARCH}&src=readme" \
    | tar -xz -C /usr/local/bin lexnm
```

## Сравнение

Легенда: **✅** включено по умолчанию / готово к использованию · **⚠️ встроено** без плагинов, но нужно включить или это другой UX · **⚠️ плагин** · **❌** нет.

| Фича | **lexn** | **lexnm** | nano | micro | vim |
| --- | --- | --- | --- | --- | --- |
| Порог входа | **Нулевой** (меню + F-клавиши) | **Нулевой** (меню + F-клавиши) | Низкий (cryptic) | Нулевой (GUI) | Высокий (моды) |
| Мышь | ✅ по умолчанию (меню, FM, диалоги) | ✅ по умолчанию (меню, FM, диалоги) | ⚠️ встроено (часто выкл. по умолчанию) | ✅ | ⚠️ встроено (`set mouse=a`) |
| File Manager (2 панели) | ✅ FAR-стиль | ✅ FAR-стиль | ❌ | ❌ | ❌ |
| Файловые операции (cp/mv/rm/mkdir) | ✅ F5–F8 | ✅ F5–F8 | ❌ | ❌ | ⚠️ шелл / netrw |
| Атрибуты (chmod) | ✅ Ctrl+A | ✅ Ctrl+A | ❌ | ❌ | ❌ |
| Quick Look + размер папок (Space) | ✅ | ✅ | ❌ | ❌ | ❌ |
| Multi-document | ✅ до 10 окон (Alt+1…9) | ✅ до 10 окон (Alt+1…9) | ⚠️ буферы (не окна) | ✅ вкладки | ✅ buffers + tabs |
| Нативные хоткеи (Ctrl+C/V/Z/S) | ✅ (+ выделить всё) | ✅ (+ выделить всё) | ❌ | ✅ | ⚠️ remap / моды |
| Две раскладки (modern / classic) | ✅ на лету | ✅ на лету | ❌ | ❌ | ❌ |
| Soft wrap | ✅ gutter абзацев | ✅ gutter абзацев | ⚠️ | ✅ | ⚠️ встроено |
| Подсветка синтаксиса | ✅ tree-sitter | ✅ облегчённая (комментарии, строки, ключевые слова) | ⚠️ базовая | ✅ | ✅ |
| Git gutter + Diff vs HEAD | ✅ из коробки | ✅ из коробки | ❌ | ⚠️ плагин | ⚠️ плагин |
| Встроенный subshell | ✅ Ctrl+O FAR/MC | ✅ Ctrl+O FAR/MC | ❌ | ❌ | ✅ `:terminal` |
| Прямоугольные блоки | ✅ немодальный | ✅ немодальный | ❌ | ❌ | ✅ visual-block (модальный) |
| Мультикурсор | ✅ групповой undo | ✅ групповой undo | ❌ | ❌ | ⚠️ плагин |
| Второй буфер обмена | ✅ карман | ✅ карман | ❌ | ❌ | ✅ регистры |
| OSC 52 (SSH clipboard) | ✅ (+ системный буфер) | ✅ (+ системный буфер) | ❌ | ❌ | ⚠️ плагин / term |
| Псевдографика / таблицы | ✅ автостыковка | ✅ автостыковка | ❌ | ❌ | ❌ |
| Markdown preview | ✅ | ✅ | ❌ | ❌ | ⚠️ плагин |
| Поиск / замена по проекту | ✅ project UI | ✅ project UI | ❌ | ❌ | ✅ `:grep` / `:vimgrep` |
| `[[wikilink]]` / wiki-панель | ✅ | ✅ | ❌ | ❌ | ⚠️ плагин |
| Восстановление сессии | ✅ буферы, виды, тема | ✅ буферы, виды, тема | ❌ | ⚠️ | ✅ `:mksession` |
| `.lex` (CP866 / UTF-8) | ✅ | ✅ | ❌ | ❌ | ❌ |
| Темы | ✅ 7 + редактор | ✅ 7 + редактор | ❌ | ✅ | ✅ |
| Деплой | **один бинарник**, без отдельного runtime | **один статический бинарник** для Alpine / Docker (Linux x86_64 / aarch64) | системный пакет | один бинарник | часто + runtime |
| Размер бинарника | ~18–19 MiB | **~1.7–2 MiB** | ~100 KiB | ~10 MiB | ~3 MiB |

## Возможности

Одинаковы в `lexn` и `lexnm`; в `lexnm` проще только подсветка кода.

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
brew install max-ramas/tap/lexn

# Из клона
cargo install --path crates/lexn --force

lexn --version
```

Для `lexnm` есть [готовые архивы](#скачать); собрать его из crates.io можно так (на ARM — `aarch64-unknown-linux-musl`):

```bash
rustup target add x86_64-unknown-linux-musl
cargo install lexicon-neo --locked --target x86_64-unknown-linux-musl \
  --profile mini --no-default-features --features mini --bin lexnm
lexnm --version
```

Готовые файлы, в том числе `lexnm` для Alpine / Docker: [Скачать](#скачать).

Release CI (тег `v*`): linux (x86_64 + aarch64) / macOS arm64 / Windows — портативные `.tar.gz`/`.zip` **и** нативные `.deb`/`.rpm`/`.pkg`/`.msi` (как у Memory), статические архивы `lexnm` для Linux, плюс манифесты релиза `lexn` и `lexnm` для update center при наличии secrets, crates.io и Homebrew tap. Подробнее: [docs/release.md](docs/release.md) · [docs/homebrew.md](docs/homebrew.md).

### Обновление, откат и подписи

`lexn --check-update` сообщает, вышла ли новая версия; обновляйтесь тем же способом, каким ставили. Откат — установка прошлой версии (`cargo install lexicon-neo --version X.Y.Z --locked` или старый файл из [Releases](https://github.com/max-ramas/lexicon-neo/releases)). С `lexnm --check-update` так же: скачайте новый архив или пересоберите образ; прошлая версия лежит там же, в Releases. Программа и `.pkg` для macOS подписаны Developer ID и нотаризованы Apple. Файлы для Windows **не подписаны**, система об этом предупредит. Манифесты релиза обоих продуктов подписаны, и `--check-update` проверяет эту подпись.

## Ваши данные

`lexn` и `lexnm` обращаются с файлами одинаково и используют общий каталог `~/.config/lexn/`.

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
| [docs/homebrew.md](docs/homebrew.md) | Tap и формула |
| [docs/mini.md](docs/mini.md) | `lexnm`, маленькая сборка для Alpine / Docker |
| [docs/vision.md](docs/vision.md) | Фокус продукта |

## Лицензия

[AGPL-3.0-only](LICENSE) — GNU Affero General Public License v3.0.

RMS Digital Services · [rms-ds.com](https://rms-ds.com) · [support@rms-ds.com](mailto:support@rms-ds.com)
