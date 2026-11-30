//! Operation-oriented undo / redo (supports grouped multi-cursor transactions).

#[derive(Debug, Clone)]
pub enum EditOp {
    Insert {
        pos: usize,
        text: String,
    },
    Delete {
        pos: usize,
        text: String,
    },
    /// One undo step undoes all children (high→low for apply order on undo).
    Group(Vec<EditOp>),
}

#[derive(Debug, Default)]
pub struct UndoStack {
    undo: Vec<EditOp>,
    redo: Vec<EditOp>,
    limit: usize,
}

impl UndoStack {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }

    pub fn push(&mut self, op: EditOp) {
        self.redo.clear();
        self.undo.push(op);
        while self.undo.len() > self.limit {
            self.undo.remove(0);
        }
    }

    /// Push several atomic ops as a single undoable group (skips empty).
    pub fn push_group(&mut self, ops: Vec<EditOp>) {
        match ops.len() {
            0 => {}
            1 => self.push(ops.into_iter().next().unwrap()),
            _ => self.push(EditOp::Group(ops)),
        }
    }

    /// Pop last op and return its inverse to apply.
    pub fn undo(&mut self) -> Option<EditOp> {
        let op = self.undo.pop()?;
        let inverse = invert(&op);
        self.redo.push(op);
        Some(inverse)
    }

    /// Pop redo op and return the forward op to re-apply.
    pub fn redo(&mut self) -> Option<EditOp> {
        let op = self.redo.pop()?;
        self.undo.push(op.clone());
        Some(op)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

fn invert(op: &EditOp) -> EditOp {
    match op {
        EditOp::Insert { pos, text } => EditOp::Delete {
            pos: *pos,
            text: text.clone(),
        },
        EditOp::Delete { pos, text } => EditOp::Insert {
            pos: *pos,
            text: text.clone(),
        },
        EditOp::Group(ops) => {
            // Inverse applies in reverse order of originals.
            let mut inv: Vec<EditOp> = ops.iter().rev().map(invert).collect();
            // Flatten nested? keep as group of inverses.
            if inv.len() == 1 {
                inv.pop().unwrap()
            } else {
                EditOp::Group(inv)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_undo_is_one_step() {
        let mut s = UndoStack::new(100);
        s.push_group(vec![
            EditOp::Insert {
                pos: 0,
                text: "a".into(),
            },
            EditOp::Insert {
                pos: 2,
                text: "b".into(),
            },
        ]);
        assert!(s.can_undo());
        let inv = s.undo().unwrap();
        match inv {
            EditOp::Group(ops) => assert_eq!(ops.len(), 2),
            _ => panic!("expected group inverse"),
        }
        assert!(!s.can_undo());
        assert!(s.can_redo());
        let again = s.redo().unwrap();
        match again {
            EditOp::Group(ops) => assert_eq!(ops.len(), 2),
            EditOp::Insert { .. } => {}
            _ => panic!("expected forward group/insert on redo"),
        }
        assert!(s.can_undo());
    }

    #[test]
    fn redo_reapplies_forward_insert() {
        let mut s = UndoStack::new(100);
        s.push(EditOp::Insert {
            pos: 0,
            text: "hi".into(),
        });
        let inv = s.undo().unwrap();
        match inv {
            EditOp::Delete { pos: 0, text } => assert_eq!(text, "hi"),
            _ => panic!("expected delete inverse"),
        }
        let fwd = s.redo().unwrap();
        match fwd {
            EditOp::Insert { pos: 0, text } => assert_eq!(text, "hi"),
            _ => panic!("expected forward insert on redo"),
        }
    }
}
