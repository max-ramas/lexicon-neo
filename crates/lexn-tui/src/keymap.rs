//! Unified keymap: Lexicon F/Alt/Ctrl+K + modern Ctrl chords → [`Action`].

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lexn_core::Direction;

use crate::action::Action;
use crate::config::KeymapProfile;

/// Which F1–F10 hint strip / binding layer is active (FAR / Lexicon style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModifierLayer {
    #[default]
    None,
    Alt,
    Shift,
    /// Waiting for the second key after Ctrl+K.
    CtrlK,
}

impl ModifierLayer {
    pub fn from_modifiers(m: KeyModifiers) -> Self {
        if m.contains(KeyModifiers::ALT) {
            Self::Alt
        } else if m.contains(KeyModifiers::SHIFT) && !m.contains(KeyModifiers::CONTROL) {
            Self::Shift
        } else {
            Self::None
        }
    }

    pub fn i18n_suffix(self) -> &'static str {
        match self {
            Self::None => "base",
            Self::Alt => "alt",
            Self::Shift => "shift",
            Self::CtrlK => "ctrlk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Chord {
    /// Relevant modifier bits (CONTROL | ALT | SHIFT), excluding state-only flags.
    mods: u8,
    code: KeyCode,
}

impl Chord {
    fn new(modifiers: KeyModifiers, code: KeyCode) -> Self {
        let mut mods = 0u8;
        // macOS terminals report ⌘ as SUPER — treat like CONTROL so Cmd+Z/S/C match
        // the same chords as Ctrl+Z/S/C on Linux/Windows.
        if modifiers.contains(KeyModifiers::CONTROL) || modifiers.contains(KeyModifiers::SUPER) {
            mods |= 1;
        }
        if modifiers.contains(KeyModifiers::ALT) {
            mods |= 2;
        }
        if modifiers.contains(KeyModifiers::SHIFT) {
            mods |= 4;
        }
        Self { mods, code }
    }
}

/// Binding table. Lookup is exact on normalized modifiers + key code.
#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: Vec<(Chord, Action)>,
    ctrlk: Vec<(KeyCode, Action)>,
    pub profile: KeymapProfile,
}

impl Keymap {
    /// Build bindings for `profile` (shared modern Ctrl-* + profile-specific F/Alt).
    pub fn for_profile(profile: KeymapProfile) -> Self {
        let mut km = Self {
            bindings: Vec::new(),
            ctrlk: Vec::new(),
            profile,
        };
        km.bind_shared();
        match profile {
            KeymapProfile::Modern => km.bind_modern_fkeys(),
            KeymapProfile::Classic => km.bind_classic_fkeys(),
        }
        km.bind_ctrlk();
        km
    }

    /// Default: modern profile.
    pub fn default_lexn() -> Self {
        Self::for_profile(KeymapProfile::Modern)
    }

    fn bind_shared(&mut self) {
        // --- modern Ctrl-* (always available) ---
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('q'), Action::Quit);
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('s'), Action::Save);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('w'),
            Action::CloseDocument,
        );
        // Undo/Redo: Ctrl/Cmd+Z; Redo also Ctrl/Cmd+Y and Ctrl/Cmd+Shift+Z.
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('z'), Action::Undo);
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('y'), Action::Redo);
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyCode::Char('z'),
            Action::Redo,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('g'),
            Action::ToggleGutter,
        );
        // Soft wrap (Alt+Z — unused elsewhere; View menu also toggles).
        self.bind(
            KeyModifiers::ALT,
            KeyCode::Char('z'),
            Action::ToggleSoftWrap,
        );
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('t'), Action::PickTheme);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('l'),
            Action::PickUiLang,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('k'),
            Action::PrefixCtrlK,
        );
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('f'), Action::Search);
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('h'), Action::Replace);
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('j'), Action::GotoLine);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('n'),
            Action::NextWindow,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('p'),
            Action::PrevWindow,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('e'),
            Action::ToggleExplorer,
        );
        // Ctrl+O = MC/FAR suspend-to-shell (explorer stays on Ctrl+E / F2).
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('o'),
            Action::SuspendShell,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('r'),
            Action::ProjectGrep,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char(']'),
            Action::FollowWikilink,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('b'),
            Action::ToggleWikiPanel,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('d'),
            Action::AddNextMatch,
        );
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('c'),
            Action::PocketCopy,
        );
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('x'), Action::PocketCut);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('v'),
            Action::PocketPaste,
        );
        // Cmd+A ≡ Ctrl+A via Chord SUPER→CONTROL; FM still intercepts Ctrl+A for chmod.
        self.bind(KeyModifiers::CONTROL, KeyCode::Char('a'), Action::SelectAll);
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::ALT,
            KeyCode::Down,
            Action::AddCursorDown,
        );

        // Lotus menu
        self.bind(KeyModifiers::NONE, KeyCode::F(10), Action::ToggleMenu);
        self.bind(KeyModifiers::NONE, KeyCode::Esc, Action::ToggleMenu);

        // Alt+0…9 → windows (0 = window 10 / index 9)
        for d in 0u8..=9 {
            let idx = if d == 0 { 9 } else { (d - 1) as usize };
            self.bind(
                KeyModifiers::ALT,
                KeyCode::Char(char::from(b'0' + d)),
                Action::ActivateWindow(idx),
            );
        }
        self.bind(KeyModifiers::ALT, KeyCode::F(9), Action::MaximizeWindow);

        // Lexicon Alt+F1…F4 markup — both profiles (Word/Notion also use Ctrl+B/I/U in App)
        self.bind(KeyModifiers::ALT, KeyCode::F(1), Action::MarkupBold);
        self.bind(KeyModifiers::ALT, KeyCode::F(2), Action::MarkupItalic);
        self.bind(KeyModifiers::ALT, KeyCode::F(3), Action::MarkupUnderline);
        self.bind(KeyModifiers::ALT, KeyCode::F(4), Action::MarkupCode);

        // Ctrl+` → inline code (does not collide with explorer / wiki)
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Char('`'),
            Action::MarkupCode,
        );
        self.bind(KeyModifiers::SUPER, KeyCode::Char('`'), Action::MarkupCode);

        // Paragraph / align (Lexicon F8 family) — shared
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::F(8),
            Action::FormatParagraph,
        );
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyCode::Char('l'),
            Action::AlignLeft,
        );
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyCode::Char('r'),
            Action::AlignRight,
        );
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyCode::Char('j'),
            Action::AlignJustify,
        );
        self.bind(
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            KeyCode::Char('e'),
            Action::CenterLine,
        );

        // Movement / edit
        // Box drawing: Alt+arrows single, Alt+Shift+arrows double.
        for (code, direction) in [
            (KeyCode::Up, Direction::Up),
            (KeyCode::Right, Direction::Right),
            (KeyCode::Down, Direction::Down),
            (KeyCode::Left, Direction::Left),
        ] {
            self.bind(KeyModifiers::ALT, code, Action::DrawBox(direction, false));
            self.bind(
                KeyModifiers::ALT | KeyModifiers::SHIFT,
                code,
                Action::DrawBox(direction, true),
            );
        }
        self.bind(KeyModifiers::NONE, KeyCode::Left, Action::MoveLeft);
        self.bind(KeyModifiers::NONE, KeyCode::Right, Action::MoveRight);
        self.bind(KeyModifiers::NONE, KeyCode::Up, Action::MoveUp);
        self.bind(KeyModifiers::NONE, KeyCode::Down, Action::MoveDown);
        self.bind(KeyModifiers::SHIFT, KeyCode::Left, Action::SelectLeft);
        self.bind(KeyModifiers::SHIFT, KeyCode::Right, Action::SelectRight);
        self.bind(KeyModifiers::SHIFT, KeyCode::Up, Action::SelectUp);
        self.bind(KeyModifiers::SHIFT, KeyCode::Down, Action::SelectDown);
        self.bind(KeyModifiers::NONE, KeyCode::Home, Action::MoveLineStart);
        self.bind(KeyModifiers::NONE, KeyCode::End, Action::MoveLineEnd);
        self.bind(KeyModifiers::CONTROL, KeyCode::Left, Action::ShiftBlockLeft);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::Right,
            Action::ShiftBlockRight,
        );
        self.bind(KeyModifiers::NONE, KeyCode::Enter, Action::InsertNewline);
        self.bind(KeyModifiers::NONE, KeyCode::Tab, Action::InsertTab);
        // Terminals report Shift+Tab as BackTab, with or without the Shift bit.
        self.bind(KeyModifiers::SHIFT, KeyCode::BackTab, Action::TablePrevCell);
        self.bind(KeyModifiers::NONE, KeyCode::BackTab, Action::TablePrevCell);
        self.bind(KeyModifiers::NONE, KeyCode::Backspace, Action::Backspace);
        self.bind(KeyModifiers::NONE, KeyCode::Delete, Action::Delete);
    }

    fn bind_modern_fkeys(&mut self) {
        self.bind(KeyModifiers::NONE, KeyCode::F(1), Action::Help);
        self.bind(KeyModifiers::NONE, KeyCode::F(2), Action::ToggleExplorer);
        self.bind(KeyModifiers::NONE, KeyCode::F(3), Action::SaveAs);
        self.bind(KeyModifiers::NONE, KeyCode::F(4), Action::Search);
        self.bind(KeyModifiers::NONE, KeyCode::F(5), Action::Replace);
        self.bind(KeyModifiers::NONE, KeyCode::F(6), Action::NextWindow);
        self.bind(KeyModifiers::NONE, KeyCode::F(7), Action::PocketCopy);
        self.bind(KeyModifiers::NONE, KeyCode::F(8), Action::PocketPaste);
        self.bind(KeyModifiers::NONE, KeyCode::F(9), Action::ToggleBlockMode);

        // Alt+F1…F4 = markup (shared). Chrome: Alt+F5 lang; pocket on Alt+F7/F8.
        self.bind(KeyModifiers::ALT, KeyCode::F(5), Action::PickUiLang);
        self.bind(KeyModifiers::ALT, KeyCode::F(7), Action::PocketCut);
        self.bind(KeyModifiers::ALT, KeyCode::F(8), Action::PocketCopy);
        // Alt+F9 = MaximizeWindow (shared); Alt+F10 menu
        self.bind(KeyModifiers::ALT, KeyCode::F(10), Action::ToggleMenu);

        self.bind(KeyModifiers::SHIFT, KeyCode::F(1), Action::Help);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(2), Action::Save);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(4), Action::Search);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(6), Action::PrevWindow);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(10), Action::ToggleMenu);

        // Modern still gets CenterLine via Shift+F8
        self.bind(KeyModifiers::SHIFT, KeyCode::F(8), Action::CenterLine);
    }

    fn bind_classic_fkeys(&mut self) {
        // F1 help, F2 tree (keep useful); F3–F4 selection; F8 center; F9 block
        self.bind(KeyModifiers::NONE, KeyCode::F(1), Action::Help);
        self.bind(KeyModifiers::NONE, KeyCode::F(2), Action::ToggleExplorer);
        self.bind(KeyModifiers::NONE, KeyCode::F(3), Action::BeginLinearSelect);
        self.bind(KeyModifiers::NONE, KeyCode::F(4), Action::ClearSelection);
        self.bind(KeyModifiers::NONE, KeyCode::F(5), Action::Replace);
        self.bind(KeyModifiers::NONE, KeyCode::F(6), Action::NextWindow);
        self.bind(KeyModifiers::NONE, KeyCode::F(7), Action::Search);
        self.bind(KeyModifiers::NONE, KeyCode::F(8), Action::CenterLine);
        self.bind(KeyModifiers::NONE, KeyCode::F(9), Action::ToggleBlockMode);

        self.bind(KeyModifiers::SHIFT, KeyCode::F(3), Action::BeginRectSelect);
        self.bind(KeyModifiers::CONTROL, KeyCode::F(3), Action::PocketCut);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::F(4),
            Action::PocketPasteLinear,
        );
        self.bind(KeyModifiers::SHIFT, KeyCode::F(4), Action::PocketPasteRect);

        // Alt+F1…F4 markup via bind_shared
        self.bind(KeyModifiers::ALT, KeyCode::F(5), Action::PickUiLang);
        self.bind(KeyModifiers::ALT, KeyCode::F(6), Action::AlignLeft);
        self.bind(KeyModifiers::ALT, KeyCode::F(7), Action::AlignRight);
        self.bind(KeyModifiers::ALT, KeyCode::F(8), Action::AlignJustify);
        self.bind(KeyModifiers::ALT, KeyCode::F(10), Action::ToggleMenu);

        self.bind(KeyModifiers::SHIFT, KeyCode::F(1), Action::Help);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(2), Action::Save);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(6), Action::PrevWindow);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(8), Action::AlignRight);
        self.bind(KeyModifiers::SHIFT, KeyCode::F(10), Action::ToggleMenu);
        self.bind(KeyModifiers::CONTROL, KeyCode::F(5), Action::ShiftBlockLeft);
        self.bind(
            KeyModifiers::CONTROL,
            KeyCode::F(6),
            Action::ShiftBlockRight,
        );
    }

    fn bind_ctrlk(&mut self) {
        self.ctrlk.push((KeyCode::Char('s'), Action::Save));
        self.ctrlk.push((KeyCode::Tab, Action::TableAlign));
        // `;` and `:` are the same key; either works.
        self.ctrlk.push((KeyCode::Char(';'), Action::PickSymbol));
        self.ctrlk.push((KeyCode::Char(':'), Action::PickSymbol));
        self.ctrlk.push((KeyCode::Down, Action::TableInsertRow));
        self.ctrlk.push((KeyCode::Right, Action::TableInsertColumn));
        self.ctrlk
            .push((KeyCode::Backspace, Action::TableDeleteRow));
        self.ctrlk
            .push((KeyCode::Delete, Action::TableDeleteColumn));
        self.ctrlk.push((KeyCode::Char('q'), Action::Quit));
        self.ctrlk.push((KeyCode::Char('g'), Action::ToggleGutter));
        self.ctrlk.push((KeyCode::Char('t'), Action::PickTheme));
        self.ctrlk
            .push((KeyCode::Char('b'), Action::ToggleBlockMode));
        self.ctrlk.push((KeyCode::Char('o'), Action::ToggleBoxDraw));
        self.ctrlk.push((KeyCode::Char('c'), Action::PocketCopy));
        self.ctrlk.push((KeyCode::Char('x'), Action::PocketCut));
        self.ctrlk.push((KeyCode::Char('v'), Action::PocketPaste));
        self.ctrlk
            .push((KeyCode::Char('e'), Action::ToggleExplorer));
        self.ctrlk.push((KeyCode::Char('f'), Action::ProjectGrep));
        self.ctrlk.push((KeyCode::Char('j'), Action::GotoLine));
        self.ctrlk
            .push((KeyCode::Char('w'), Action::FollowWikilink));
        self.ctrlk
            .push((KeyCode::Char('m'), Action::ToggleMdRender));
        self.ctrlk
            .push((KeyCode::Char('u'), Action::ClearExtraCarets));
        self.ctrlk
            .push((KeyCode::Char('r'), Action::MacroToggleRecord));
        self.ctrlk.push((KeyCode::Char('p'), Action::MacroPlay));
        self.ctrlk.push((KeyCode::Char('d'), Action::DiffGit));
        self.ctrlk.push((KeyCode::Char('h'), Action::ToggleHex));
        self.ctrlk.push((KeyCode::Char('y'), Action::EditTheme));
        self.ctrlk.push((KeyCode::Char('l'), Action::PickKeymap));
        self.ctrlk.push((KeyCode::Char('a'), Action::ChmodAttr));
        self.ctrlk.push((KeyCode::Char('i'), Action::ToggleExecute));
        self.ctrlk.push((KeyCode::Char('n'), Action::PickEncoding));
    }

    fn bind(&mut self, modifiers: KeyModifiers, code: KeyCode, action: Action) {
        self.bindings.push((Chord::new(modifiers, code), action));
    }

    /// Resolve a key press. `ctrlk_pending` means the previous key was Ctrl+K.
    pub fn resolve(&self, key: KeyEvent, ctrlk_pending: bool) -> Option<Action> {
        if ctrlk_pending {
            return self
                .ctrlk
                .iter()
                .find(|(c, _)| *c == normalize_char(key.code))
                .map(|(_, a)| a.clone());
        }

        // Char input: plain / Shift+letter inserts (unless an exact binding exists).
        // SUPER (⌘) is a chord modifier, not typing — same as CONTROL/ALT.
        if let KeyCode::Char(c) = key.code {
            let typing = !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT)
                && !key.modifiers.contains(KeyModifiers::SUPER);
            let chord = Chord::new(key.modifiers, normalize_char(key.code));
            if typing && !self.bindings.iter().any(|(ch, _)| ch == &chord) {
                return Some(Action::InsertChar(c));
            }
        }

        let chord = Chord::new(key.modifiers, normalize_char(key.code));
        self.bindings
            .iter()
            .find(|(c, _)| c == &chord)
            .map(|(_, a)| a.clone())
    }
}

fn normalize_char(code: KeyCode) -> KeyCode {
    match code {
        KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
        other => other,
    }
}

/// File-manager F1–F10 strip (FAR/NC ideology while explorer is open).
pub fn fkey_fm_label_keys() -> [&'static str; 10] {
    [
        "fkey.fm.1",
        "fkey.fm.2",
        "fkey.fm.3",
        "fkey.fm.4",
        "fkey.fm.5",
        "fkey.fm.6",
        "fkey.fm.7",
        "fkey.fm.8",
        "fkey.fm.9",
        "fkey.fm.10",
    ]
}

/// F1–F10 label i18n keys for the bottom strip under the given layer + profile.
pub fn fkey_label_keys(layer: ModifierLayer, profile: KeymapProfile) -> [&'static str; 10] {
    let s = layer.i18n_suffix();
    if profile == KeymapProfile::Classic && s == "base" {
        return [
            "fkey.classic.1",
            "fkey.classic.2",
            "fkey.classic.3",
            "fkey.classic.4",
            "fkey.classic.5",
            "fkey.classic.6",
            "fkey.classic.7",
            "fkey.classic.8",
            "fkey.classic.9",
            "fkey.classic.10",
        ];
    }
    if profile == KeymapProfile::Classic && s == "alt" {
        return [
            "fkey.classic_alt.1",
            "fkey.classic_alt.2",
            "fkey.classic_alt.3",
            "fkey.classic_alt.4",
            "fkey.classic_alt.5",
            "fkey.classic_alt.6",
            "fkey.classic_alt.7",
            "fkey.classic_alt.8",
            "fkey.classic_alt.9",
            "fkey.classic_alt.10",
        ];
    }
    match s {
        "alt" => [
            "fkey.alt.1",
            "fkey.alt.2",
            "fkey.alt.3",
            "fkey.alt.4",
            "fkey.alt.5",
            "fkey.alt.6",
            "fkey.alt.7",
            "fkey.alt.8",
            "fkey.alt.9",
            "fkey.alt.10",
        ],
        "shift" => [
            "fkey.shift.1",
            "fkey.shift.2",
            "fkey.shift.3",
            "fkey.shift.4",
            "fkey.shift.5",
            "fkey.shift.6",
            "fkey.shift.7",
            "fkey.shift.8",
            "fkey.shift.9",
            "fkey.shift.10",
        ],
        "ctrlk" => [
            "fkey.ctrlk.1",
            "fkey.ctrlk.2",
            "fkey.ctrlk.3",
            "fkey.ctrlk.4",
            "fkey.ctrlk.5",
            "fkey.ctrlk.6",
            "fkey.ctrlk.7",
            "fkey.ctrlk.8",
            "fkey.ctrlk.9",
            "fkey.ctrlk.10",
        ],
        _ => [
            "fkey.base.1",
            "fkey.base.2",
            "fkey.base.3",
            "fkey.base.4",
            "fkey.base.5",
            "fkey.base.6",
            "fkey.base.7",
            "fkey.base.8",
            "fkey.base.9",
            "fkey.base.10",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEventKind;

    fn key(mods: KeyModifiers, code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: mods,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::empty(),
        }
    }

    #[test]
    fn modern_and_lexicon_share_registry() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('s')), false),
            Some(Action::Save)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::NONE, KeyCode::F(10)), false),
            Some(Action::ToggleMenu)
        );
    }

    #[test]
    fn ctrl_and_cmd_a_select_all() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('a')), false),
            Some(Action::SelectAll)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::SUPER, KeyCode::Char('a')), false),
            Some(Action::SelectAll),
            "macOS ⌘A"
        );
    }

    #[test]
    fn ctrl_o_suspends_shell_not_explorer() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('o')), false),
            Some(Action::SuspendShell)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('e')), false),
            Some(Action::ToggleExplorer)
        );
        let classic = Keymap::for_profile(KeymapProfile::Classic);
        assert_eq!(
            classic.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('o')), false),
            Some(Action::SuspendShell)
        );
    }

    #[test]
    fn undo_redo_standard_chords() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('z')), false),
            Some(Action::Undo)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::SUPER, KeyCode::Char('z')), false),
            Some(Action::Undo),
            "macOS ⌘Z"
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('y')), false),
            Some(Action::Redo)
        );
        assert_eq!(
            km.resolve(
                key(
                    KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                    KeyCode::Char('z')
                ),
                false
            ),
            Some(Action::Redo)
        );
        assert_eq!(
            km.resolve(
                key(
                    KeyModifiers::SUPER | KeyModifiers::SHIFT,
                    KeyCode::Char('z')
                ),
                false
            ),
            Some(Action::Redo),
            "macOS ⌘⇧Z"
        );
    }

    #[test]
    fn classic_f3_select_and_ctrl_f3_cut() {
        let km = Keymap::for_profile(KeymapProfile::Classic);
        assert_eq!(
            km.resolve(key(KeyModifiers::NONE, KeyCode::F(3)), false),
            Some(Action::BeginLinearSelect)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::F(3)), false),
            Some(Action::PocketCut)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::ALT, KeyCode::F(1)), false),
            Some(Action::MarkupBold)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::NONE, KeyCode::F(8)), false),
            Some(Action::CenterLine)
        );
    }

    #[test]
    fn alt_digits_activate_window() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::ALT, KeyCode::Char('1')), false),
            Some(Action::ActivateWindow(0))
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::ALT, KeyCode::Char('0')), false),
            Some(Action::ActivateWindow(9))
        );
    }

    #[test]
    fn ctrlk_prefix_second_key() {
        let km = Keymap::default_lexn();
        assert_eq!(
            km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('k')), false),
            Some(Action::PrefixCtrlK)
        );
        assert_eq!(
            km.resolve(key(KeyModifiers::NONE, KeyCode::Char('s')), true),
            Some(Action::Save)
        );
    }

    #[test]
    fn both_profiles_alt_f1_markup() {
        for profile in [KeymapProfile::Modern, KeymapProfile::Classic] {
            let km = Keymap::for_profile(profile);
            assert_eq!(
                km.resolve(key(KeyModifiers::ALT, KeyCode::F(1)), false),
                Some(Action::MarkupBold),
                "{profile:?}"
            );
            assert_eq!(
                km.resolve(key(KeyModifiers::CONTROL, KeyCode::Char('`')), false),
                Some(Action::MarkupCode),
                "{profile:?}"
            );
        }
    }

    #[test]
    fn align_chords_shared_and_classic() {
        let modern = Keymap::for_profile(KeymapProfile::Modern);
        assert_eq!(
            modern.resolve(
                key(
                    KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                    KeyCode::Char('j')
                ),
                false
            ),
            Some(Action::AlignJustify)
        );
        let classic = Keymap::for_profile(KeymapProfile::Classic);
        assert_eq!(
            classic.resolve(key(KeyModifiers::ALT, KeyCode::F(6)), false),
            Some(Action::AlignLeft)
        );
        assert_eq!(
            classic.resolve(key(KeyModifiers::ALT, KeyCode::F(8)), false),
            Some(Action::AlignJustify)
        );
    }
}
