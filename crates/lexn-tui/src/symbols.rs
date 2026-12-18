//! Symbol and emoji picker: a small built-in list searched by short names.

use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::paint::theme_style;

pub struct Symbol {
    /// What is typed to find it, shown as `:name`.
    pub name: &'static str,
    pub glyph: &'static str,
    /// Extra search words, English and Russian.
    words: &'static str,
}

macro_rules! symbols {
    ($($name:literal $glyph:literal $words:literal;)*) => {
        &[$(Symbol { name: $name, glyph: $glyph, words: $words }),*]
    };
}

pub static SYMBOLS: &[Symbol] = symbols! {
    // status
    "check" "✅" "ok done yes галочка готово";
    "cross" "❌" "no fail крестик ошибка";
    "warn" "⚠️" "warning attention внимание";
    "tick" "✓" "check галочка";
    "ballot" "✗" "cross крестик";
    "info" "ℹ️" "информация";
    "question" "❓" "help вопрос";
    "exclaim" "❗" "important важно";
    "stop" "⛔" "forbidden запрет";
    "no" "🚫" "forbidden запрещено";
    "red" "🔴" "circle красный";
    "orange" "🟠" "circle оранжевый";
    "yellow" "🟡" "circle жёлтый";
    "green" "🟢" "circle зелёный";
    "blue" "🔵" "circle синий";
    "white" "⚪" "circle белый";
    "black" "⚫" "circle чёрный";
    "hourglass" "⏳" "wait часы ждать";
    "clock" "🕒" "time время";
    "new" "🆕" "новое";
    "soon" "🔜" "скоро";
    // work
    "rocket" "🚀" "launch release релиз ракета";
    "fire" "🔥" "hot огонь";
    "star" "⭐" "favorite звезда";
    "sparkles" "✨" "new блеск";
    "bug" "🐛" "error жук баг";
    "wrench" "🔧" "fix ключ починить";
    "hammer" "🔨" "build молоток сборка";
    "gear" "⚙️" "settings настройки";
    "tools" "🛠️" "инструменты";
    "lock" "🔒" "secure замок";
    "unlock" "🔓" "открыто";
    "key" "🔑" "ключ";
    "shield" "🛡️" "security защита";
    "package" "📦" "box пакет";
    "table" "📊" "chart таблица график";
    "chart" "📈" "growth рост";
    "chartdown" "📉" "падение";
    "memo" "📝" "note заметка";
    "book" "📖" "docs книга";
    "books" "📚" "library библиотека";
    "page" "📄" "file файл";
    "folder" "📁" "directory папка";
    "clipboard" "📋" "буфер";
    "pin" "📌" "булавка";
    "paperclip" "📎" "скрепка";
    "link" "🔗" "ссылка";
    "search" "🔍" "find поиск лупа";
    "bulb" "💡" "idea идея лампа";
    "bell" "🔔" "notify звонок";
    "mail" "✉️" "email письмо";
    "phone" "📞" "телефон";
    "computer" "💻" "laptop компьютер";
    "disk" "💾" "save дискета";
    "cloud" "☁️" "облако";
    "globe" "🌐" "web сеть";
    "robot" "🤖" "bot робот";
    "test" "🧪" "lab тест";
    "target" "🎯" "goal цель";
    "flag" "🚩" "флаг";
    "trash" "🗑️" "delete корзина";
    "recycle" "♻️" "refactor переработка";
    "money" "💰" "деньги";
    "calendar" "📅" "date календарь";
    // faces and hands
    "smile" "🙂" "face улыбка";
    "grin" "😀" "радость";
    "joy" "😂" "laugh смех";
    "wink" "😉" "подмигнуть";
    "think" "🤔" "hmm думать";
    "sad" "🙁" "грусть";
    "cry" "😢" "слёзы";
    "cool" "😎" "очки круто";
    "party" "🎉" "celebrate праздник";
    "heart" "❤️" "love сердце";
    "thumbsup" "👍" "+1 like лайк";
    "thumbsdown" "👎" "-1 дизлайк";
    "clap" "👏" "аплодисменты";
    "pray" "🙏" "thanks спасибо";
    "eyes" "👀" "look глаза";
    "wave" "👋" "hello привет";
    "point" "👉" "рука указать";
    "muscle" "💪" "сила";
    // arrows
    "left" "←" "arrow стрелка влево";
    "right" "→" "arrow стрелка вправо";
    "up" "↑" "arrow стрелка вверх";
    "down" "↓" "arrow стрелка вниз";
    "leftright" "↔" "arrow стрелка";
    "updown" "↕" "arrow стрелка";
    "implies" "⇒" "arrow следует";
    "impliedby" "⇐" "arrow";
    "iff" "⇔" "arrow равносильно";
    "mapsto" "↦" "arrow";
    "return" "↵" "enter ввод";
    "tab" "⇥" "табуляция";
    "shift" "⇧" "key клавиша";
    "cmd" "⌘" "command mac клавиша";
    "option" "⌥" "alt mac клавиша";
    "ctrl" "⌃" "control клавиша";
    "backspace" "⌫" "delete клавиша";
    "esc" "⎋" "escape клавиша";
    "play" "▶" "triangle треугольник";
    "back" "◀" "triangle треугольник";
    // math
    "plusminus" "±" "плюс минус";
    "times" "×" "multiply умножить";
    "divide" "÷" "разделить";
    "approx" "≈" "about примерно";
    "noteq" "≠" "не равно";
    "le" "≤" "меньше или равно";
    "ge" "≥" "больше или равно";
    "equiv" "≡" "тождество";
    "infinity" "∞" "бесконечность";
    "sum" "∑" "сумма";
    "product" "∏" "произведение";
    "sqrt" "√" "root корень";
    "integral" "∫" "интеграл";
    "partial" "∂" "производная";
    "delta" "Δ" "greek дельта";
    "nabla" "∇" "набла";
    "in" "∈" "set принадлежит";
    "notin" "∉" "set не принадлежит";
    "subset" "⊂" "set подмножество";
    "union" "∪" "set объединение";
    "intersect" "∩" "set пересечение";
    "empty" "∅" "set пустое";
    "forall" "∀" "для всех";
    "exists" "∃" "существует";
    "and" "∧" "logic и";
    "or" "∨" "logic или";
    "not" "¬" "logic не";
    "degree" "°" "градус";
    "micro" "µ" "микро";
    "half" "½" "половина";
    "quarter" "¼" "четверть";
    "squared" "²" "квадрат";
    "cubed" "³" "куб";
    "permille" "‰" "промилле";
    // greek
    "alpha" "α" "greek альфа";
    "beta" "β" "greek бета";
    "gamma" "γ" "greek гамма";
    "lambda" "λ" "greek лямбда";
    "mu" "μ" "greek мю";
    "pi" "π" "greek пи";
    "sigma" "σ" "greek сигма";
    "phi" "φ" "greek фи";
    "omega" "Ω" "greek ohm омега";
    // typography and currency
    "bullet" "•" "list точка список";
    "middot" "·" "dot точка";
    "ellipsis" "…" "многоточие";
    "mdash" "—" "dash тире";
    "ndash" "–" "dash тире";
    "laquo" "«" "quote кавычка ёлочка";
    "raquo" "»" "quote кавычка ёлочка";
    "ldquo" "“" "quote кавычка";
    "rdquo" "”" "quote кавычка";
    "bdquo" "„" "quote кавычка лапка";
    "section" "§" "параграф";
    "para" "¶" "абзац";
    "numero" "№" "number номер";
    "copyright" "©" "авторское право";
    "registered" "®" "знак";
    "trademark" "™" "марка";
    "dagger" "†" "крестик сноска";
    "nbsp" "\u{a0}" "space неразрывный пробел";
    "euro" "€" "currency евро";
    "pound" "£" "currency фунт";
    "yen" "¥" "currency иена";
    "ruble" "₽" "currency рубль";
    "tenge" "₸" "currency тенге";
    "hryvnia" "₴" "currency гривна";
    "bitcoin" "₿" "currency биткоин";
    // shapes and table pieces
    "square" "■" "квадрат";
    "box" "□" "квадрат пустой";
    "circle" "●" "круг";
    "ring" "○" "круг пустой";
    "diamond" "◆" "ромб";
    "shade" "░" "block штриховка";
    "medium" "▒" "block штриховка";
    "dark" "▓" "block штриховка";
    "full" "█" "block блок";
    "hline" "─" "box table линия рамка";
    "vline" "│" "box table линия рамка";
    "topleft" "┌" "box table угол рамка";
    "topright" "┐" "box table угол рамка";
    "bottomleft" "└" "box table угол рамка";
    "bottomright" "┘" "box table угол рамка";
    "teeleft" "├" "box table рамка";
    "teeright" "┤" "box table рамка";
    "teetop" "┬" "box table рамка";
    "teebottom" "┴" "box table рамка";
    "crossing" "┼" "box table перекрёсток рамка";
    "dhline" "═" "box double двойная рамка";
    "dvline" "║" "box double двойная рамка";
    "dtopleft" "╔" "box double двойная угол";
    "dtopright" "╗" "box double двойная угол";
    "dbottomleft" "╚" "box double двойная угол";
    "dbottomright" "╝" "box double двойная угол";
    "dcrossing" "╬" "box double двойная перекрёсток";
};

#[derive(Debug, Clone, Default)]
pub struct SymbolPicker {
    pub open: bool,
    pub query: String,
    pub cursor: usize,
}

impl SymbolPicker {
    pub fn open(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Matches for the query: names starting with it first, then the rest.
    pub fn matches(&self) -> Vec<&'static Symbol> {
        let query = self.query.trim().trim_start_matches(':').to_lowercase();
        let mut found: Vec<(u8, &'static Symbol)> = SYMBOLS
            .iter()
            .filter_map(|s| {
                let rank = if s.name == query {
                    0
                } else if s.name.starts_with(&query) {
                    1
                } else if s.name.contains(&query) {
                    2
                } else if s.words.split(' ').any(|w| w.starts_with(&query)) {
                    3
                } else if s.glyph == query {
                    4
                } else {
                    return None;
                };
                Some((if query.is_empty() { 0 } else { rank }, s))
            })
            .collect();
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().map(|(_, s)| s).collect()
    }

    pub fn type_char(&mut self, c: char) {
        self.query.push(c);
        self.cursor = 0;
    }

    pub fn erase(&mut self) {
        self.query.pop();
        self.cursor = 0;
    }

    pub fn move_by(&mut self, delta: isize) {
        let last = self.matches().len().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(delta).min(last);
    }

    pub fn selected(&self) -> Option<&'static Symbol> {
        self.matches().get(self.cursor).copied()
    }

    /// Outer frame inside `area` (paint and mouse share it).
    pub fn rect(area: Rect) -> Rect {
        let width = area.width.min(44);
        let height = area.height.min(18);
        Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - height) / 3,
            width,
            height,
        }
    }

    /// First match on screen and the number of list rows.
    fn window(&self, rect: Rect) -> (usize, usize) {
        // Borders, the query line and the hint.
        let rows = usize::from(rect.height.saturating_sub(4));
        ((self.cursor + 1).saturating_sub(rows), rows)
    }

    /// Match index under a screen cell.
    pub fn item_at(&self, area: Rect, col: u16, row: u16) -> Option<usize> {
        let rect = Self::rect(area);
        let (first, rows) = self.window(rect);
        let inside = col > rect.x && col + 1 < rect.right() && row >= rect.y + 2;
        let offset = usize::from(row.saturating_sub(rect.y + 2));
        let index = first + offset;
        (inside && offset < rows && index < self.matches().len()).then_some(index)
    }
}

pub struct SymbolView<'a> {
    pub picker: &'a SymbolPicker,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for SymbolView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.picker.open || area.width < 16 || area.height < 5 {
            return;
        }
        let rect = SymbolPicker::rect(area);
        Clear.render(rect, buf);
        let menu = theme_style(self.theme, ThemeToken::Menu);
        let selected = theme_style(self.theme, ThemeToken::MenuSelected);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme_style(self.theme, ThemeToken::Border))
            .title(Span::styled(
                format!(" {} ", self.catalog.t("symbols.title")),
                selected,
            ))
            .style(menu);
        let inner = block.inner(rect);
        block.render(rect, buf);
        let mut put = |y: u16, text: String, style| {
            buf.set_line(
                inner.x,
                y,
                &Line::from(Span::styled(text, style)),
                inner.width,
            );
        };
        put(inner.y, format!("> :{}", self.picker.query), menu);
        let matches = self.picker.matches();
        let (first, rows) = self.picker.window(rect);
        for (row, (index, symbol)) in matches
            .iter()
            .enumerate()
            .skip(first)
            .take(rows)
            .enumerate()
        {
            let style = if index == self.picker.cursor {
                selected
            } else {
                menu
            };
            // Pad by cells so names line up after narrow and wide glyphs.
            let pad = 4usize.saturating_sub(lexn_core::str_cells(symbol.glyph));
            let text = format!(" {}{}:{}", symbol.glyph, " ".repeat(pad), symbol.name);
            put(inner.y + 1 + row as u16, text, style);
        }
        put(
            inner.bottom().saturating_sub(1),
            self.catalog.t("symbols.hint").to_string(),
            selected,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(query: &str) -> Vec<&'static str> {
        let picker = SymbolPicker {
            query: query.into(),
            ..SymbolPicker::default()
        };
        picker.matches().iter().map(|s| s.glyph).collect()
    }

    #[test]
    fn short_names_find_their_symbol_first() {
        for (name, glyph) in [
            (":check", "✅"),
            (":warn", "⚠️"),
            ("rocket", "🚀"),
            (":table", "📊"),
        ] {
            assert_eq!(search(name).first(), Some(&glyph), "{name}");
        }
        assert!(search("рамка").contains(&"┼"));
        assert_eq!(search("").len(), SYMBOLS.len());
        assert!(search("zzzz").is_empty());
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<_> = SYMBOLS.iter().map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SYMBOLS.len());
    }
}
