//! Contextual Word/Notion markup chords (Ctrl/Cmd+B/I/U/E, Tab-as-Ctrl+I).
//!
//! Kept outside `App` so the Tab/Ctrl+I policy is unit-testable without a TUI.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::action::Action;

/// Snapshot of editor state needed to resolve markup vs indent/wiki/explorer.
#[derive(Debug, Clone, Copy)]
pub struct MarkupContext {
    pub md_buf: bool,
    pub md_view: bool,
    pub has_sel: bool,
    pub at_bol: bool,
}

impl MarkupContext {
    pub fn md_ctx(self) -> bool {
        self.md_buf || self.md_view
    }
}

/// Resolve Ctrl/Cmd markup chords. Returns `None` to fall through to the static keymap.
pub fn resolve_markup_chord(key: KeyEvent, ctx: MarkupContext) -> Option<Action> {
    let mods = key.modifiers;
    if mods.contains(KeyModifiers::ALT) {
        return None;
    }
    let chord = mods.contains(KeyModifiers::CONTROL) || mods.contains(KeyModifiers::SUPER);
    let md_ctx = ctx.md_ctx();

    match key.code {
        KeyCode::Char('b') if chord => {
            if md_ctx || ctx.has_sel {
                Some(Action::MarkupBold)
            } else {
                None // keymap → ToggleWikiPanel
            }
        }
        KeyCode::Char('i') if chord => {
            // Kitty / protocol terminals send real Ctrl+I as Char('i').
            if ctx.has_sel || ctx.md_view || (ctx.md_buf && !ctx.at_bol) {
                Some(Action::MarkupItalic)
            } else if ctx.md_buf && ctx.at_bol && !ctx.has_sel {
                Some(Action::InsertTab)
            } else {
                None
            }
        }
        KeyCode::Tab => {
            // Many TTYs map Ctrl+I → Tab (often without CONTROL bit).
            let ctrl_i_like = chord || mods.is_empty();
            if !ctrl_i_like {
                return None;
            }
            if ctx.has_sel || ctx.md_view || (ctx.md_buf && !ctx.at_bol && chord) {
                Some(Action::MarkupItalic)
            } else {
                None // plain Tab → InsertTab from keymap
            }
        }
        KeyCode::Char('u') if chord => {
            if md_ctx || ctx.has_sel {
                Some(Action::MarkupUnderline)
            } else {
                None
            }
        }
        KeyCode::Char('e') if chord && !mods.contains(KeyModifiers::SHIFT) => {
            if md_ctx || ctx.has_sel {
                Some(Action::MarkupCode)
            } else {
                None // keymap → ToggleExplorer
            }
        }
        _ => None,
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

    fn ctx(md_buf: bool, md_view: bool, has_sel: bool, at_bol: bool) -> MarkupContext {
        MarkupContext {
            md_buf,
            md_view,
            has_sel,
            at_bol,
        }
    }

    #[test]
    fn ctrl_b_bold_in_md_else_falls_through() {
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::CONTROL, KeyCode::Char('b')),
                ctx(true, false, false, false)
            ),
            Some(Action::MarkupBold)
        );
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::CONTROL, KeyCode::Char('b')),
                ctx(false, false, false, false)
            ),
            None
        );
    }

    #[test]
    fn tab_at_bol_stays_indent_without_selection() {
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::NONE, KeyCode::Tab),
                ctx(true, false, false, true)
            ),
            None
        );
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::NONE, KeyCode::Tab),
                ctx(true, false, true, true)
            ),
            Some(Action::MarkupItalic)
        );
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::NONE, KeyCode::Tab),
                ctx(true, true, false, true)
            ),
            Some(Action::MarkupItalic)
        );
    }

    #[test]
    fn ctrl_i_at_bol_inserts_tab_in_md_source() {
        assert_eq!(
            resolve_markup_chord(
                key(KeyModifiers::CONTROL, KeyCode::Char('i')),
                ctx(true, false, false, true)
            ),
            Some(Action::InsertTab)
        );
    }
}
