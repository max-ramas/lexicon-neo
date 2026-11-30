//! Document model for lexn: rope text, markup spans, selections, pocket, undo.

mod blocks;
mod boxdraw;
mod document;
mod markup;
mod paragraph;
mod pocket;
mod selection;
mod undo;
mod wiki;

pub use blocks::BlockFragment;
pub use boxdraw::{
    BoxStroke, join as box_join, join_from_neighbors, join_with_stroke,
    neighbor_connects_from_east, neighbor_connects_from_north, neighbor_connects_from_south,
    neighbor_connects_from_west,
};
pub use document::{Cursor, Document, MAX_OPEN_DOCS, PendingEdit, replace_ci};
pub use markup::{MarkupAttr, MarkupSpan, MarkupSpans};
pub use paragraph::{
    center_line, justify_line, justify_paragraph, left_align_line, reflow_paragraph,
    right_align_line,
};
pub use pocket::Pocket;
pub use selection::{BlockMode, Selection, SelectionKind};
pub use undo::{EditOp, UndoStack};
pub use wiki::{Tag, WikiLink, find_tags, find_wikilinks, link_at};
