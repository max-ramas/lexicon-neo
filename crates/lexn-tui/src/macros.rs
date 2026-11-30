//! Record / replay Action sequences (simple macros, no plugins yet).

use crate::action::Action;

#[derive(Debug, Clone, Default)]
pub struct MacroRecorder {
    pub recording: bool,
    pub tape: Vec<Action>,
}

impl MacroRecorder {
    pub fn toggle_record(&mut self) -> bool {
        if self.recording {
            self.recording = false;
        } else {
            self.tape.clear();
            self.recording = true;
        }
        self.recording
    }

    pub fn push(&mut self, action: &Action) {
        if !self.recording {
            return;
        }
        // Skip chord prefix / menu chrome noise.
        if matches!(
            action,
            Action::PrefixCtrlK
                | Action::ToggleMenu
                | Action::CloseMenu
                | Action::MenuLeft
                | Action::MenuRight
                | Action::MenuUp
                | Action::MenuDown
                | Action::MenuActivate
                // Never record macro chrome itself — prevents re-entrant
                // record-while-recording and runaway playback loops.
                | Action::MacroToggleRecord
                | Action::MacroPlay
        ) {
            return;
        }
        self.tape.push(action.clone());
        // Cap runaway recordings.
        if self.tape.len() > 2_000 {
            self.tape.drain(0..500);
        }
    }

    pub fn play(&self) -> Vec<Action> {
        self.tape.clone()
    }

    pub fn len(&self) -> usize {
        self.tape.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_skips_prefix() {
        let mut m = MacroRecorder::default();
        assert!(m.toggle_record());
        m.push(&Action::PrefixCtrlK);
        m.push(&Action::InsertChar('a'));
        m.push(&Action::MoveRight);
        assert!(!m.toggle_record());
        assert_eq!(m.len(), 2);
        let play = m.play();
        assert_eq!(play[0], Action::InsertChar('a'));
    }
}
