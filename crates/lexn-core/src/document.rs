//! Rope-backed document with cursor, markup, and undo.

use std::path::PathBuf;

use ropey::Rope;

use crate::markup::MarkupSpans;
use crate::selection::{BlockMode, Selection, SelectionKind};
use crate::undo::{EditOp, UndoStack};

/// Lexicon historically allowed up to 10 open files.
pub const MAX_OPEN_DOCS: usize = 10;

#[derive(Debug, Clone, Copy, Default)]
pub struct Cursor {
    /// Byte offset into the rope.
    pub byte: usize,
}

/// Last buffer mutation for incremental highlighter sync.
#[derive(Debug, Clone)]
pub struct PendingEdit {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub new_text: String,
}

#[derive(Debug)]
pub struct Document {
    pub rope: Rope,
    pub path: Option<PathBuf>,
    pub cursor: Cursor,
    pub selection: Option<Selection>,
    /// New selection drags use this kind (F9 / ToggleBlockMode).
    pub block_mode: BlockMode,
    pub markup: MarkupSpans,
    pub dirty: bool,
    pub gutter_visible: bool,
    pub syntax_enabled: bool,
    /// Language id for highlighter (`"rust"`, `"python"`, …); empty = plain.
    pub language: String,
    /// Session UI: Markdown rendered view for this buffer (not file content).
    pub view_md_render: bool,
    /// Session UI: hex dump view for this buffer.
    pub view_hex: bool,
    /// Last editor scroll row for this buffer (tab switch / session).
    pub view_scroll_y: usize,
    /// When true, arrow keys with Shift extend selection; drawing mode for box chars.
    pub box_draw_mode: bool,
    /// What plain arrows do while box drawing.
    pub box_pen: crate::BoxPen,
    /// Additional carets (primary is `cursor.byte`). Cleared on plain navigation.
    pub extra_cursors: Vec<usize>,
    /// Additional linear/rect selections (multi-select). Primary is `selection`.
    pub extra_selections: Vec<Selection>,
    /// Set on insert/delete/undo-redo; consumed by the UI highlighter sync.
    pub pending_edit: Option<PendingEdit>,
    /// Encoding used when this buffer is written as `.lex`.
    pub lex_encoding: crate::LexEncoding,
    /// Formatting commands found on load that cannot be written back.
    pub unknown_commands: usize,
    /// Hash of the file bytes at the last load / save; `None` = no file yet.
    pub disk_stamp: Option<u64>,
    /// Name of this buffer's crash-recovery file, once one was written.
    pub recovery_key: Option<String>,
    undo: UndoStack,
}

impl Document {
    pub fn new() -> Self {
        Self {
            rope: Rope::new(),
            path: None,
            cursor: Cursor::default(),
            selection: None,
            block_mode: BlockMode::default(),
            markup: MarkupSpans::new(),
            dirty: false,
            gutter_visible: true,
            syntax_enabled: false,
            language: String::new(),
            view_md_render: false,
            view_hex: false,
            view_scroll_y: 0,
            box_draw_mode: false,
            box_pen: crate::BoxPen::default(),
            extra_cursors: Vec::new(),
            extra_selections: Vec::new(),
            pending_edit: None,
            lex_encoding: crate::LexEncoding::default(),
            unknown_commands: 0,
            disk_stamp: None,
            recovery_key: None,
            undo: UndoStack::new(256),
        }
    }

    pub fn take_pending_edit(&mut self) -> Option<PendingEdit> {
        self.pending_edit.take()
    }

    pub fn from_text(text: impl AsRef<str>) -> Self {
        let mut doc = Self::new();
        doc.rope = Rope::from_str(text.as_ref());
        doc
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Clamp a byte offset to the buffer and move it back to a char boundary
    /// (saved cursors can point into a multi-byte char after external edits).
    pub fn snap_byte(&self, byte: usize) -> usize {
        let byte = byte.min(self.len_bytes());
        self.rope.char_to_byte(self.rope.byte_to_char(byte))
    }

    pub fn len_lines(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn is_empty(&self) -> bool {
        self.rope.len_bytes() == 0
    }

    pub fn line_byte_range(&self, line_idx: usize) -> Option<(usize, usize)> {
        if line_idx >= self.rope.len_lines() {
            return None;
        }
        let start = self.rope.line_to_byte(line_idx);
        let end = if line_idx + 1 < self.rope.len_lines() {
            self.rope.line_to_byte(line_idx + 1)
        } else {
            self.rope.len_bytes()
        };
        Some((start, end))
    }

    pub fn cursor_line_col(&self) -> (usize, usize) {
        let line = self
            .rope
            .byte_to_line(self.cursor.byte.min(self.len_bytes()));
        let line_start = self.rope.line_to_byte(line);
        let col = self.cursor.byte.saturating_sub(line_start);
        (line, col)
    }

    pub fn clear_extra_carets(&mut self) {
        self.extra_cursors.clear();
        self.extra_selections.clear();
    }

    pub fn all_cursor_bytes(&self) -> Vec<usize> {
        let mut v = self.extra_cursors.clone();
        v.push(self.cursor.byte.min(self.len_bytes()));
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Insert at a byte offset without changing primary cursor / pending (caller manages).
    /// When `record` is false, the caller batches undo via `push_group`.
    fn insert_bytes_at(&mut self, pos: usize, text: &str, record: bool) -> EditOp {
        let pos = pos.min(self.len_bytes());
        self.rope.insert(self.rope.byte_to_char(pos), text);
        self.markup.apply_edit(pos, 0, text.len());
        let op = EditOp::Insert {
            pos,
            text: text.to_string(),
        };
        if record {
            self.undo.push(op.clone());
        }
        self.dirty = true;
        op
    }

    pub fn insert(&mut self, text: &str) {
        if self.selection.is_some() || !self.extra_selections.is_empty() {
            self.delete_all_selections();
        }
        let positions = self.all_cursor_bytes();
        if positions.len() <= 1 {
            let pos = self.cursor.byte.min(self.len_bytes());
            self.insert_bytes_at(pos, text, true);
            self.cursor.byte = pos + text.len();
            self.pending_edit = Some(PendingEdit {
                start_byte: pos,
                old_end_byte: pos,
                new_end_byte: pos + text.len(),
                new_text: text.to_string(),
            });
            return;
        }
        // Multi-cursor: one grouped undo step for all carets.
        let mut delta = 0usize;
        let mut new_positions = Vec::with_capacity(positions.len());
        let mut ops = Vec::with_capacity(positions.len());
        for pos in positions {
            let p = pos + delta;
            ops.push(self.insert_bytes_at(p, text, false));
            new_positions.push(p + text.len());
            delta += text.len();
        }
        self.undo.push_group(ops);
        if let Some((last, rest)) = new_positions.split_last() {
            self.cursor.byte = *last;
            self.extra_cursors = rest.to_vec();
        }
        self.pending_edit = None;
    }

    pub fn backspace(&mut self) {
        if self.selection.is_some() || !self.extra_selections.is_empty() {
            self.delete_all_selections();
            return;
        }
        let positions = self.all_cursor_bytes();
        if positions.len() <= 1 {
            if self.cursor.byte == 0 {
                return;
            }
            let end = self.cursor.byte;
            let start = prev_char_boundary(&self.rope, end);
            self.delete_range(start, end);
            return;
        }
        // High→low so earlier offsets stay valid; one grouped undo.
        let mut sorted = positions;
        sorted.sort_unstable();
        let mut ops = Vec::new();
        for pos in sorted.into_iter().rev() {
            if pos == 0 {
                continue;
            }
            let end = pos.min(self.len_bytes());
            let start = prev_char_boundary(&self.rope, end);
            if let Some(op) = self.delete_range_ex(start, end, false) {
                ops.push(op);
            }
            let removed = end - start;
            self.shift_carets_after(end, -(removed as isize));
        }
        // Keep apply order (high→low). Invert reverses for undo; redo must
        // replay the same high→low sequence or later deletes land on wrong offsets.
        self.undo.push_group(ops);
        self.pending_edit = None; // full highlighter resync
    }

    pub fn delete_forward(&mut self) {
        if self.selection.is_some() || !self.extra_selections.is_empty() {
            self.delete_all_selections();
            return;
        }
        let positions = self.all_cursor_bytes();
        if positions.len() <= 1 {
            let start = self.cursor.byte.min(self.len_bytes());
            if start >= self.len_bytes() {
                return;
            }
            let end = next_char_boundary(&self.rope, start);
            self.delete_range(start, end);
            return;
        }
        let mut sorted = positions;
        sorted.sort_unstable();
        let mut ops = Vec::new();
        for pos in sorted.into_iter().rev() {
            let start = pos.min(self.len_bytes());
            if start >= self.len_bytes() {
                continue;
            }
            let end = next_char_boundary(&self.rope, start);
            let removed = end - start;
            if let Some(op) = self.delete_range_ex(start, end, false) {
                ops.push(op);
            }
            self.shift_carets_after(end, -(removed as isize));
        }
        self.undo.push_group(ops);
        self.pending_edit = None; // full highlighter resync
    }

    fn shift_carets_after(&mut self, at: usize, delta: isize) {
        let bump = |b: &mut usize| {
            if *b >= at {
                if delta >= 0 {
                    *b += delta as usize;
                } else {
                    *b = b.saturating_sub((-delta) as usize);
                }
            }
        };
        bump(&mut self.cursor.byte);
        for c in &mut self.extra_cursors {
            bump(c);
        }
        self.extra_cursors.sort_unstable();
        self.extra_cursors.dedup();
        self.extra_cursors.retain(|c| *c != self.cursor.byte);
    }

    fn delete_all_selections(&mut self) {
        let mut sels = Vec::new();
        if let Some(s) = self.selection.take() {
            sels.push(s);
        }
        sels.append(&mut self.extra_selections);
        // Delete from high byte to low so offsets remain valid.
        sels.sort_by_key(|s| {
            std::cmp::Reverse(match s.normalized() {
                Selection::Linear(r) => r.start,
                Selection::Rect { start_line, .. } => self
                    .line_byte_range(start_line)
                    .map(|(a, _)| a)
                    .unwrap_or(0),
            })
        });
        for s in sels {
            self.selection = Some(s);
            self.delete_selection();
        }
        self.selection = None;
        self.extra_selections.clear();
    }

    /// Add a caret on the next line at the same char column.
    pub fn add_cursor_down(&mut self) {
        let (line, col) = self.cursor_line_char_col();
        if line + 1 >= self.len_lines() {
            return;
        }
        let Some(byte) = self.byte_at_line_char(line + 1, col) else {
            return;
        };
        if byte == self.cursor.byte || self.extra_cursors.contains(&byte) {
            return;
        }
        self.extra_cursors.push(self.cursor.byte);
        self.cursor.byte = byte;
    }

    /// Ctrl+D: select next match of current selection / word (adds multi-select).
    pub fn add_next_match_selection(&mut self) -> bool {
        let needle = if let Some(frag) = self.selection_fragment() {
            if frag.kind != SelectionKind::Linear || frag.text.is_empty() {
                return false;
            }
            frag.text
        } else {
            let w = self.word_at_cursor();
            if w.is_empty() {
                return false;
            }
            // Select word under primary cursor first.
            if let Some((a, b)) = self.word_byte_range_at(self.cursor.byte) {
                self.selection = Some(Selection::Linear(a..b));
                self.cursor.byte = b;
            }
            w
        };
        let text = self.rope.to_string();
        let from = self
            .selection
            .as_ref()
            .and_then(|s| match s.normalized() {
                Selection::Linear(r) => Some(r.end),
                _ => None,
            })
            .unwrap_or(self.cursor.byte);
        let Some(rel) = text[from.min(text.len())..].find(&needle) else {
            // wrap
            let Some(rel) = text.find(&needle) else {
                return false;
            };
            let start = rel;
            let end = start + needle.len();
            if self.selection_covers(start, end) {
                return false;
            }
            self.push_extra_or_primary_sel(start, end);
            return true;
        };
        let start = from + rel;
        let end = start + needle.len();
        if self.selection_covers(start, end) {
            return false;
        }
        self.push_extra_or_primary_sel(start, end);
        true
    }

    fn selection_covers(&self, start: usize, end: usize) -> bool {
        let covers = |s: &Selection| match s.normalized() {
            Selection::Linear(r) => r.start == start && r.end == end,
            _ => false,
        };
        self.selection.as_ref().is_some_and(covers) || self.extra_selections.iter().any(covers)
    }

    fn push_extra_or_primary_sel(&mut self, start: usize, end: usize) {
        let sel = Selection::Linear(start..end);
        if self.selection.is_none() {
            self.selection = Some(sel);
        } else {
            self.extra_selections.push(sel);
        }
        self.cursor.byte = end;
        if !self.extra_cursors.contains(&start) && start != self.cursor.byte {
            // Keep a caret at each selection end; primary already at end.
        }
    }

    fn word_at_cursor(&self) -> String {
        let Some((a, b)) = self.word_byte_range_at(self.cursor.byte) else {
            return String::new();
        };
        self.text_slice_string(a, b)
    }

    /// Word under cursor (Unicode alphanumeric + `_`), byte range.
    pub fn word_byte_range_at(&self, byte: usize) -> Option<(usize, usize)> {
        let text = self.rope.to_string();
        if text.is_empty() {
            return None;
        }
        let byte = byte.min(text.len());
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        // Snap to previous char if sitting on a boundary.
        let mut at = byte;
        if at > 0 {
            let prev = text[..at].chars().next_back();
            let cur = text[at..].chars().next();
            if cur.is_none_or(|c| !is_word(c)) {
                if let Some(c) = prev {
                    if is_word(c) {
                        at -= c.len_utf8();
                    }
                }
            }
        }
        let ch = text[at..].chars().next()?;
        if !is_word(ch) {
            return None;
        }
        let mut start = at;
        while start > 0 {
            let Some(c) = text[..start].chars().next_back() else {
                break;
            };
            if !is_word(c) {
                break;
            }
            start -= c.len_utf8();
        }
        let mut end = at + ch.len_utf8();
        while end < text.len() {
            let Some(c) = text[end..].chars().next() else {
                break;
            };
            if !is_word(c) {
                break;
            }
            end += c.len_utf8();
        }
        Some((start, end))
    }

    /// Linear selection if non-empty, else word under cursor — for markup toggles.
    pub fn markup_target_range(&self) -> Option<std::ops::Range<usize>> {
        if let Some(r) = self.primary_linear_range() {
            return Some(r);
        }
        let (a, b) = self.word_byte_range_at(self.cursor.byte)?;
        if a < b { Some(a..b) } else { None }
    }

    pub fn toggle_block_mode(&mut self) {
        self.block_mode.kind = match self.block_mode.kind {
            SelectionKind::Linear => SelectionKind::Rect,
            SelectionKind::Rect => SelectionKind::Linear,
        };
        self.selection = None;
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.extra_selections.clear();
    }

    /// Select the entire document (Ctrl/Cmd+A). Cursor moves to end.
    pub fn select_all(&mut self) {
        let len = self.len_bytes();
        self.block_mode.kind = SelectionKind::Linear;
        self.extra_selections.clear();
        self.clear_extra_carets();
        self.selection = Some(Selection::Linear(0..len));
        self.cursor.byte = len;
    }

    /// Lexicon F3 — arm linear selection at the cursor (then arrows extend).
    pub fn begin_linear_select(&mut self) {
        self.block_mode.kind = SelectionKind::Linear;
        let byte = self.cursor.byte.min(self.len_bytes());
        self.selection = Some(Selection::Linear(byte..byte));
        self.extra_selections.clear();
    }

    /// Lexicon Shift+F3 — arm rectangular selection at the cursor.
    pub fn begin_rect_select(&mut self) {
        self.block_mode.kind = SelectionKind::Rect;
        let (line, col) = self.cursor_line_char_col();
        self.selection = Some(Selection::Rect {
            start_line: line,
            end_line: line,
            start_col: col,
            end_col: col,
        });
        self.extra_selections.clear();
    }

    /// Primary linear selection byte range, if non-empty.
    pub fn primary_linear_range(&self) -> Option<std::ops::Range<usize>> {
        match self.selection.as_ref()?.normalized() {
            Selection::Linear(r) if r.start < r.end => Some(r),
            _ => None,
        }
    }

    /// Toggle durable markup on selection or word under cursor.
    pub fn toggle_markup_selection(&mut self, attr: crate::MarkupAttr) -> bool {
        let Some(r) = self.markup_target_range() else {
            return false;
        };
        self.markup.toggle_attr(r, attr);
        true
    }

    /// Center the current line (or each line of a linear selection) to `width`.
    pub fn center_lines(&mut self, width: usize) {
        let lines = self.lines_for_format();
        self.replace_lines(lines, |s| crate::center_line(s, width));
    }

    /// Right-align current/selected lines to `width`.
    pub fn right_align_lines(&mut self, width: usize) {
        let lines = self.lines_for_format();
        self.replace_lines(lines, |s| crate::right_align_line(s, width));
    }

    /// Left-align current/selected lines (strip pad spaces).
    pub fn left_align_lines(&mut self, width: usize) {
        let lines = self.lines_for_format();
        self.replace_lines(lines, |s| crate::left_align_line(s, width));
    }

    /// Justify the paragraph containing the cursor to `width`.
    pub fn justify_paragraph(&mut self, width: usize) {
        self.replace_paragraph(width, crate::justify_paragraph);
    }

    /// Reflow the paragraph containing the cursor (blank-line bounded) to `width`.
    pub fn format_paragraph(&mut self, width: usize) {
        self.replace_paragraph(width, crate::reflow_paragraph);
    }

    fn replace_paragraph(&mut self, width: usize, map: fn(&str, usize) -> String) {
        let (line0, _) = self.cursor_line_char_col();
        let n = self.len_lines();
        if n == 0 {
            return;
        }
        let mut start = line0.min(n.saturating_sub(1));
        while start > 0 && !self.line_is_blank(start - 1) {
            start -= 1;
        }
        let mut end = start;
        while end + 1 < n && !self.line_is_blank(end + 1) {
            end += 1;
        }
        // Inclusive end line index → byte range covering those lines.
        let Some((a, _)) = self.line_byte_range(start) else {
            return;
        };
        let b = if end + 1 < n {
            self.line_byte_range(end + 1)
                .map(|(s, _)| s)
                .unwrap_or(self.len_bytes())
        } else {
            self.len_bytes()
        };
        if a >= b {
            return;
        }
        let raw = self.text_slice_string(a, b);
        // Drop a single trailing newline for reflow input; restore after.
        let had_trail_nl = raw.ends_with('\n');
        let body = raw.trim_end_matches('\n');
        let mut out = map(body, width);
        if had_trail_nl || end + 1 < n {
            out.push('\n');
        }
        self.cursor.byte = a;
        self.clear_selection();
        self.delete_range(a, b);
        self.insert(&out);
        self.cursor.byte = a;
    }

    fn line_is_blank(&self, line: usize) -> bool {
        let Some((s, e)) = self.line_byte_range(line) else {
            return true;
        };
        let t = self.text_slice_string(s, e);
        t.trim().is_empty()
    }

    fn lines_for_format(&self) -> Vec<usize> {
        match self.selection.as_ref().map(|s| s.normalized()) {
            Some(Selection::Linear(r)) if r.start < r.end => {
                let l0 = self.rope.byte_to_line(r.start.min(self.len_bytes()));
                let end = r.end.saturating_sub(1).min(self.len_bytes());
                let l1 = self.rope.byte_to_line(end);
                (l0..=l1).collect()
            }
            _ => {
                let (l, _) = self.cursor_line_char_col();
                vec![l]
            }
        }
    }

    fn replace_lines(&mut self, lines: Vec<usize>, map: impl Fn(&str) -> String) {
        // High→low so earlier offsets stay valid.
        let mut lines = lines;
        lines.sort_unstable();
        lines.dedup();
        for line in lines.into_iter().rev() {
            let Some((s, e)) = self.line_byte_range(line) else {
                continue;
            };
            let mut raw = self.text_slice_string(s, e);
            let nl = if raw.ends_with('\n') {
                raw.pop();
                if raw.ends_with('\r') {
                    raw.pop();
                }
                true
            } else {
                false
            };
            let mut next = map(&raw);
            if nl {
                next.push('\n');
            }
            if next == self.text_slice_string(s, e) {
                continue;
            }
            self.cursor.byte = s;
            self.delete_range(s, e);
            self.insert(&next);
        }
    }

    /// True if any primary/extra selection contains this document byte (linear) or line/col (rect).
    pub fn is_selected_byte_or_col(&self, byte: usize, line: usize, col: usize) -> bool {
        let check = |s: &Selection| match s.normalized() {
            Selection::Linear(r) => byte >= r.start && byte < r.end,
            Selection::Rect { .. } => s.contains_line_col_rect(line, col),
        };
        self.selection.as_ref().is_some_and(check) || self.extra_selections.iter().any(check)
    }

    /// Begin or extend selection to the current cursor (after a move).
    pub fn extend_selection_to_cursor(&mut self) {
        let (line, col) = self.cursor_line_char_col();
        let byte = self.cursor.byte;
        match self.selection.take() {
            None => {
                self.selection = Some(match self.block_mode.kind {
                    SelectionKind::Linear => Selection::Linear(byte..byte),
                    SelectionKind::Rect => Selection::Rect {
                        start_line: line,
                        end_line: line,
                        start_col: col,
                        end_col: col,
                    },
                });
            }
            Some(Selection::Linear(r)) => {
                self.selection = Some(Selection::Linear(r.start..byte));
            }
            Some(Selection::Rect {
                start_line,
                start_col,
                ..
            }) => {
                self.selection = Some(Selection::Rect {
                    start_line,
                    end_line: line,
                    start_col,
                    end_col: col,
                });
            }
        }
    }

    pub fn move_left_select(&mut self, selecting: bool) {
        if selecting {
            self.ensure_selection_anchor();
        } else {
            self.clear_extra_carets();
        }
        self.move_left();
        if selecting {
            self.extend_selection_to_cursor();
        } else {
            self.clear_selection();
        }
    }

    pub fn move_right_select(&mut self, selecting: bool) {
        if selecting {
            self.ensure_selection_anchor();
        }
        self.move_right();
        if selecting {
            self.extend_selection_to_cursor();
        } else {
            self.clear_selection();
        }
    }

    pub fn move_up_select(&mut self, selecting: bool) {
        if selecting {
            self.ensure_selection_anchor();
        }
        self.move_up();
        if selecting {
            self.extend_selection_to_cursor();
        } else {
            self.clear_selection();
        }
    }

    pub fn move_down_select(&mut self, selecting: bool) {
        if selecting {
            self.ensure_selection_anchor();
        }
        self.move_down();
        if selecting {
            self.extend_selection_to_cursor();
        } else {
            self.clear_selection();
        }
    }

    fn ensure_selection_anchor(&mut self) {
        if self.selection.is_some() {
            return;
        }
        let byte = self.cursor.byte;
        let (line, col) = self.cursor_line_char_col();
        self.selection = Some(match self.block_mode.kind {
            SelectionKind::Linear => Selection::Linear(byte..byte),
            SelectionKind::Rect => Selection::Rect {
                start_line: line,
                end_line: line,
                start_col: col,
                end_col: col,
            },
        });
    }

    pub fn delete_range(&mut self, start: usize, end: usize) {
        self.delete_range_ex(start, end, true);
    }

    fn delete_range_ex(&mut self, start: usize, end: usize, record: bool) -> Option<EditOp> {
        if start >= end || end > self.len_bytes() {
            return None;
        }
        let start_char = self.rope.byte_to_char(start);
        let end_char = self.rope.byte_to_char(end);
        let text = self.rope.slice(start_char..end_char).to_string();
        self.rope.remove(start_char..end_char);
        self.markup.apply_edit(start, end - start, 0);
        let op = EditOp::Delete { pos: start, text };
        if record {
            self.undo.push(op.clone());
        }
        self.cursor.byte = start;
        self.dirty = true;
        self.pending_edit = Some(PendingEdit {
            start_byte: start,
            old_end_byte: end,
            new_end_byte: start,
            new_text: String::new(),
        });
        Some(op)
    }

    /// Replace `start..end` with `text` as one undo step; the cursor follows the text.
    pub(crate) fn replace_range(&mut self, start: usize, end: usize, text: &str) {
        let mut ops = Vec::new();
        ops.extend(self.delete_range_ex(start, end, false));
        ops.push(self.insert_bytes_at(start, text, false));
        self.undo.push_group(ops);
        self.cursor.byte = start + text.len();
        self.pending_edit = None; // full highlighter resync
    }

    pub fn move_left(&mut self) {
        if self.cursor.byte == 0 {
            return;
        }
        self.cursor.byte = prev_char_boundary(&self.rope, self.cursor.byte);
    }

    pub fn move_right(&mut self) {
        if self.cursor.byte >= self.len_bytes() {
            return;
        }
        self.cursor.byte = next_char_boundary(&self.rope, self.cursor.byte);
    }

    pub fn move_up(&mut self) {
        let (line, col) = self.cursor_line_char_col();
        if line == 0 {
            return;
        }
        self.move_to_line(line, col, line - 1);
    }

    pub fn move_down(&mut self) {
        let (line, col) = self.cursor_line_char_col();
        if line + 1 >= self.len_lines() {
            return;
        }
        self.move_to_line(line, col, line + 1);
    }

    /// Go to `target` keeping the screen column, so table borders stay in reach.
    fn move_to_line(&mut self, line: usize, col: usize, target: usize) {
        let text = |l: usize| {
            let (s, e) = self.line_byte_range(l).unwrap_or((0, 0));
            let mut t = self.text_slice_string(s, e);
            t.truncate(t.trim_end_matches(['\n', '\r']).len());
            t
        };
        let cell: usize = text(line).chars().take(col).map(crate::char_cells).sum();
        let col = crate::col_at_cell(text(target).chars(), cell);
        self.set_line_char_col(target, col);
    }

    pub fn set_line_char_col(&mut self, line: usize, col: usize) {
        let line = line.min(self.len_lines().saturating_sub(1));
        if let Some(byte) = self.byte_at_line_char(line, col) {
            self.cursor.byte = byte;
        }
    }

    /// Legacy byte-ish column setter (Home/End still use char helpers).
    pub fn set_line_col(&mut self, line: usize, col: usize) {
        self.set_line_char_col(line, col);
    }

    pub fn undo(&mut self) {
        if let Some(op) = self.undo.undo() {
            self.apply_raw(&op);
        }
    }

    pub fn redo(&mut self) {
        if let Some(op) = self.undo.redo() {
            self.apply_raw(&op);
        }
    }

    fn apply_raw(&mut self, op: &EditOp) {
        match op {
            EditOp::Group(ops) => {
                for child in ops {
                    self.apply_raw(child);
                }
                // Group spans multiple ranges — one PendingEdit would desync tree-sitter.
                self.pending_edit = None;
            }
            EditOp::Insert { pos, text } => {
                let pos = (*pos).min(self.len_bytes());
                self.rope.insert(self.rope.byte_to_char(pos), text);
                self.markup.apply_edit(pos, 0, text.len());
                self.cursor.byte = pos + text.len();
                self.dirty = true;
                self.pending_edit = Some(PendingEdit {
                    start_byte: pos,
                    old_end_byte: pos,
                    new_end_byte: pos + text.len(),
                    new_text: text.clone(),
                });
            }
            EditOp::Delete { pos, text } => {
                let pos = (*pos).min(self.len_bytes());
                let end = (pos + text.len()).min(self.len_bytes());
                let start_char = self.rope.byte_to_char(pos);
                let end_char = self.rope.byte_to_char(end);
                self.rope.remove(start_char..end_char);
                self.markup.apply_edit(pos, end - pos, 0);
                self.cursor.byte = pos;
                self.dirty = true;
                self.pending_edit = Some(PendingEdit {
                    start_byte: pos,
                    old_end_byte: end,
                    new_end_byte: pos,
                    new_text: String::new(),
                });
            }
        }
    }

    pub fn text_slice_string(&self, start: usize, end: usize) -> String {
        let start = start.min(self.len_bytes());
        let end = end.min(self.len_bytes()).max(start);
        let a = self.rope.byte_to_char(start);
        let b = self.rope.byte_to_char(end);
        self.rope.slice(a..b).to_string()
    }

    /// Full document text (UTF-8).
    pub fn to_string_doc(&self) -> String {
        self.rope.to_string()
    }

    /// Character at line/col, if within the line (excluding newline).
    pub fn char_at_line_col(&self, line: usize, col: usize) -> Option<char> {
        let (start, end) = self.line_byte_range(line)?;
        let slice = self.text_slice_string(start, end);
        let mut chars = slice.chars().filter(|c| *c != '\n' && *c != '\r');
        chars.nth(col)
    }

    /// Replace a single character at line/col (must exist); returns false if OOB.
    pub fn replace_char_at_line_col(&mut self, line: usize, col: usize, ch: char) -> bool {
        let Some(old) = self.char_at_line_col(line, col) else {
            return false;
        };
        let Some(byte) = self.byte_at_line_char(line, col) else {
            return false;
        };
        let end = byte + old.len_utf8();
        self.delete_range(byte, end);
        self.cursor.byte = byte;
        self.insert(&ch.to_string());
        true
    }

    /// Place a box stroke at cursor (overwrite if a char exists), weld the
    /// neighboring lines to it and step right. One undo step.
    pub fn insert_box_stroke(&mut self, stroke: crate::boxdraw::BoxStroke) {
        let (line, col) = self.cursor_line_char_col();
        let [n, e, s, w] = self.neighbors(line, col);
        let ch = crate::boxdraw::join_with_stroke(stroke, n, e, s, w);
        let mut ops = Vec::new();
        self.put_char(line, col, ch, &mut ops);
        let around = [
            (line.checked_sub(1), Some(col)),
            (Some(line + 1), Some(col)),
            (Some(line), col.checked_sub(1)),
            (Some(line), Some(col + 1)),
        ];
        for (l, c) in around {
            let (Some(l), Some(c)) = (l, c) else {
                continue;
            };
            let Some(current) = self.char_at_line_col(l, c) else {
                continue;
            };
            let [n, e, s, w] = self.neighbors(l, c);
            match crate::boxdraw::weld(current, n, e, s, w) {
                Some(joined) if joined != current => self.put_char(l, c, joined, &mut ops),
                _ => {}
            }
        }
        self.undo.push_group(ops);
        self.clear_selection();
        self.pending_edit = None; // full highlighter resync
        self.set_line_char_col(line, col + 1);
    }

    /// Draw a line one cell towards `direction` and move there, joining the
    /// lines it meets. One undo step; `false` past the top or left edge.
    pub fn draw_box_line(&mut self, direction: crate::Direction, double: bool) -> bool {
        let (line, col) = self.cursor_line_char_col();
        let cell = self.cell_of(line, col);
        let Some((next_line, next_cell)) = direction.step(line, cell) else {
            return false;
        };
        let weight = if double { 2 } else { 1 };
        let mut ops = Vec::new();
        self.stroke_cell(line, cell, direction, weight, &mut ops);
        let col = self.stroke_cell(next_line, next_cell, direction.opposite(), weight, &mut ops);
        self.finish_drawing(ops, next_line, col);
        true
    }

    /// Blank the cell under the cursor and move one cell towards `direction`.
    pub fn erase_box_cell(&mut self, direction: crate::Direction) {
        let (line, col) = self.cursor_line_char_col();
        let cell = self.cell_of(line, col);
        let mut ops = Vec::new();
        let mut col = col;
        if self.char_at_cell(line, cell).is_some() {
            col = self.put_at_cell(line, cell, ' ', &mut ops);
        }
        let (line, col) = match direction.step(line, cell) {
            Some((l, c)) if l < self.len_lines() => (l, crate::col_at_cell(self.line_chars(l), c)),
            _ => (line, col),
        };
        self.finish_drawing(ops, line, col);
    }

    fn finish_drawing(&mut self, ops: Vec<EditOp>, line: usize, col: usize) {
        self.undo.push_group(ops);
        self.clear_extra_carets();
        self.clear_selection();
        self.pending_edit = None; // full highlighter resync
        self.set_line_char_col(line, col);
    }

    fn line_chars(&self, line: usize) -> Vec<char> {
        let (start, end) = self.line_byte_range(line).unwrap_or((0, 0));
        self.text_slice_string(start, end)
            .chars()
            .take_while(|c| *c != '\n' && *c != '\r')
            .collect()
    }

    /// Screen column of char `col`.
    fn cell_of(&self, line: usize, col: usize) -> usize {
        self.line_chars(line)
            .into_iter()
            .take(col)
            .map(crate::char_cells)
            .sum()
    }

    fn char_at_cell(&self, line: usize, cell: usize) -> Option<char> {
        let chars = self.line_chars(line);
        let col = crate::col_at_cell(chars.iter().copied(), cell);
        chars.get(col).copied()
    }

    fn stroke_cell(
        &mut self,
        line: usize,
        cell: usize,
        direction: crate::Direction,
        weight: u8,
        ops: &mut Vec<EditOp>,
    ) -> usize {
        let linked = |d: crate::Direction| {
            d.step(line, cell)
                .and_then(|(l, c)| self.char_at_cell(l, c))
                .and_then(crate::boxdraw::Cell::decode)
                .is_some_and(|n| n.has_arm(d.opposite()))
        };
        let current = self.char_at_cell(line, cell);
        let glyph = crate::boxdraw::Cell::stroke(current, direction, weight, linked);
        self.put_at_cell(line, cell, glyph, ops)
    }

    /// Put a one-cell `ch` at a screen column, padding with blanks as needed.
    /// Returns its char column.
    fn put_at_cell(&mut self, line: usize, cell: usize, ch: char, ops: &mut Vec<EditOp>) -> usize {
        while self.len_lines() <= line {
            ops.push(self.insert_bytes_at(self.len_bytes(), "\n", false));
        }
        let chars = self.line_chars(line);
        let col = crate::col_at_cell(chars.iter().copied(), cell);
        let before: usize = chars.iter().take(col).map(|c| crate::char_cells(*c)).sum();
        let lead = cell.saturating_sub(before);
        let Some(byte) = self.byte_at_line_char(line, col) else {
            return col;
        };
        let mut text = " ".repeat(lead);
        text.push(ch);
        if let Some(old) = chars.get(col) {
            // Keep what follows in place when a wide char is split.
            text.push_str(&" ".repeat(crate::char_cells(*old).saturating_sub(lead + 1)));
            ops.extend(self.delete_range_ex(byte, byte + old.len_utf8(), false));
        }
        ops.push(self.insert_bytes_at(byte, &text, false));
        col + lead
    }

    /// Chars to the north, east, south and west of a cell.
    fn neighbors(&self, line: usize, col: usize) -> [Option<char>; 4] {
        [
            line.checked_sub(1)
                .and_then(|l| self.char_at_line_col(l, col)),
            self.char_at_line_col(line, col + 1),
            self.char_at_line_col(line + 1, col),
            col.checked_sub(1)
                .and_then(|c| self.char_at_line_col(line, c)),
        ]
    }

    /// Overwrite the char at `col` of an existing line, or append it at the end.
    fn put_char(&mut self, line: usize, col: usize, ch: char, ops: &mut Vec<EditOp>) {
        let Some(byte) = self.byte_at_line_char(line, col) else {
            return;
        };
        if let Some(old) = self.char_at_line_col(line, col) {
            ops.extend(self.delete_range_ex(byte, byte + old.len_utf8(), false));
        }
        ops.push(self.insert_bytes_at(byte, &ch.to_string(), false));
    }

    /// Find next occurrence of `query` at or after `from` (byte). Wraps once.
    /// Returns byte offset of match start.
    pub fn find_next(&self, query: &str, from: usize) -> Option<usize> {
        if query.is_empty() {
            return None;
        }
        let text = self.rope.to_string();
        let from = ceil_boundary(&text, from);
        if let Some(rel) = text[from..].find(query) {
            return Some(from + rel);
        }
        text[..from].find(query)
    }

    /// Case-insensitive (Unicode) find next. Wraps once.
    pub fn find_next_ci(&self, query: &str, from: usize) -> Option<usize> {
        let text = self.rope.to_string();
        // `cursor + 1` may land inside a multi-byte char: continue from the next one.
        let from = ceil_boundary(&text, from);
        crate::find_ci(&text, query, from)
            .or_else(|| crate::find_ci(&text, query, 0))
            .map(|found| found.start)
    }

    /// Replace all non-overlapping occurrences (case-sensitive). Returns count.
    pub fn replace_all(&mut self, query: &str, replacement: &str) -> usize {
        if query.is_empty() {
            return 0;
        }
        let text = self.rope.to_string();
        if !text.contains(query) {
            return 0;
        }
        let count = text.matches(query).count();
        let new_text = text.replace(query, replacement);
        self.replace_whole_text(&new_text);
        count
    }

    /// Case-insensitive (Unicode) replace, one grouped undo. Returns count.
    pub fn replace_all_ci(&mut self, query: &str, replacement: &str) -> usize {
        if query.is_empty() {
            return 0;
        }
        let text = self.rope.to_string();
        let (new_text, n) = crate::replace_ci(&text, query, replacement);
        if n == 0 {
            return 0;
        }
        self.replace_whole_text(&new_text);
        n
    }

    /// Replace entire buffer contents as a single undo group.
    fn replace_whole_text(&mut self, new_text: &str) {
        let len = self.len_bytes();
        let mut ops = Vec::new();
        if len > 0 {
            if let Some(op) = self.delete_range_ex(0, len, false) {
                ops.push(op);
            }
        }
        if !new_text.is_empty() {
            ops.push(self.insert_bytes_at(0, new_text, false));
        }
        self.undo.push_group(ops);
        self.cursor.byte = 0;
        self.clear_selection();
        self.clear_extra_carets();
        self.dirty = true;
        self.pending_edit = None;
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

fn ceil_boundary(text: &str, from: usize) -> usize {
    let mut from = from.min(text.len());
    while !text.is_char_boundary(from) {
        from += 1;
    }
    from
}

fn prev_char_boundary(rope: &Rope, byte: usize) -> usize {
    if byte == 0 {
        return 0;
    }
    let mut c = rope.byte_to_char(byte);
    if c == 0 {
        return 0;
    }
    c -= 1;
    rope.char_to_byte(c)
}

fn next_char_boundary(rope: &Rope, byte: usize) -> usize {
    if byte >= rope.len_bytes() {
        return rope.len_bytes();
    }
    let c = rope.byte_to_char(byte) + 1;
    if c >= rope.len_chars() {
        return rope.len_bytes();
    }
    rope.char_to_byte(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_next_advances_over_multibyte_matches() {
        let doc = Document::from_text("да нет да");
        let second = doc.find_next_ci("да", 1).unwrap();
        assert_eq!(second, "да нет ".len());
        assert_eq!(doc.find_next("да", 1), Some(second));
    }

    #[test]
    fn snap_byte_lands_on_char_boundary() {
        let doc = Document::from_text("яz");
        assert_eq!(doc.snap_byte(1), 0);
        assert_eq!(doc.snap_byte(2), 2);
        assert_eq!(doc.snap_byte(99), 3);
    }

    #[test]
    fn insert_and_backspace() {
        let mut doc = Document::new();
        doc.insert("привет");
        assert_eq!(doc.rope.to_string(), "привет");
        doc.backspace();
        assert_eq!(doc.rope.to_string(), "приве");
        doc.undo();
        assert_eq!(doc.rope.to_string(), "привет");
    }

    #[test]
    fn select_all_covers_document() {
        let mut doc = Document::from_text("hello\n");
        doc.extra_cursors = vec![1];
        doc.select_all();
        assert_eq!(doc.primary_linear_range(), Some(0..6));
        assert_eq!(doc.cursor.byte, 6);
        assert!(doc.extra_cursors.is_empty());
    }

    #[test]
    fn move_across_lines() {
        let mut doc = Document::from_text("ab\ncd\n");
        doc.cursor.byte = 0;
        doc.move_down();
        assert_eq!(doc.cursor_line_col(), (1, 0));
        doc.move_right();
        assert_eq!(doc.cursor_line_col(), (1, 1));
    }

    #[test]
    fn multi_cursor_insert() {
        let mut doc = Document::from_text("a\nb\n");
        doc.cursor.byte = 0;
        doc.extra_cursors = vec![2]; // start of second line
        doc.insert("X");
        assert_eq!(doc.rope.to_string(), "Xa\nXb\n");
        assert_eq!(doc.all_cursor_bytes().len(), 2);
    }

    #[test]
    fn multi_cursor_insert_one_undo() {
        let mut doc = Document::from_text("a\nb\n");
        doc.cursor.byte = 0;
        doc.extra_cursors = vec![2];
        doc.insert("X");
        assert_eq!(doc.rope.to_string(), "Xa\nXb\n");
        doc.undo();
        assert_eq!(doc.rope.to_string(), "a\nb\n");
        doc.redo();
        assert_eq!(doc.rope.to_string(), "Xa\nXb\n");
    }

    #[test]
    fn multi_cursor_delete_undo_redo_order() {
        // "abcd" — carets on 'b' (1) and 'd' (3)
        let mut doc = Document::from_text("abcd");
        doc.cursor.byte = 1;
        doc.extra_cursors = vec![3];
        doc.delete_forward();
        assert_eq!(doc.rope.to_string(), "ac");
        doc.undo();
        assert_eq!(doc.rope.to_string(), "abcd");
        doc.redo();
        assert_eq!(doc.rope.to_string(), "ac");
    }

    #[test]
    fn multi_cursor_backspace_undo_redo() {
        let mut doc = Document::from_text("abcd");
        doc.cursor.byte = 2; // after 'b'
        doc.extra_cursors = vec![4]; // after 'd'
        doc.backspace();
        assert_eq!(doc.rope.to_string(), "ac");
        doc.undo();
        assert_eq!(doc.rope.to_string(), "abcd");
        doc.redo();
        assert_eq!(doc.rope.to_string(), "ac");
    }

    #[test]
    fn group_undo_clears_pending_edit() {
        let mut doc = Document::from_text("abcd");
        doc.cursor.byte = 1;
        doc.extra_cursors = vec![3];
        doc.delete_forward();
        assert!(doc.take_pending_edit().is_none());
        doc.undo();
        assert!(doc.take_pending_edit().is_none());
    }

    #[test]
    fn box_stroke_leaves_plain_text_alone_and_undoes_in_one_step() {
        let mut doc = Document::from_text("-ab");
        doc.set_line_char_col(0, 1);
        doc.insert_box_stroke(crate::BoxStroke::H);
        assert_eq!(doc.to_string_doc(), "-─b");
        assert_eq!(doc.cursor_line_char_col(), (0, 2));
        doc.undo();
        assert_eq!(doc.to_string_doc(), "-ab");
    }

    #[test]
    fn box_stroke_welds_lines_without_dropping_their_arms() {
        let mut doc = Document::from_text("─ │\n   \n");
        doc.set_line_char_col(0, 1);
        doc.insert_box_stroke(crate::BoxStroke::H);
        // The vertical to the right turns into a tee; the horizontal stays.
        assert_eq!(doc.to_string_doc(), "──┤\n   \n");
        assert!(doc.to_string_doc().is_char_boundary(doc.cursor.byte));
        assert_eq!(doc.cursor_line_char_col(), (0, 2));
    }
}
