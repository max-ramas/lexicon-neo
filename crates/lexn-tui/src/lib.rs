//! Lexicon-style TUI: menus, editor pane, gutter, F-key strip, keymap.

mod action;
mod app;
mod clipboard;
mod config;
mod dialog;
mod diff_view;
mod explorer;
mod file_risk;
mod format_edit;
mod fs_ops;
mod fs_perm;
mod gitgutter;
mod grep;
mod gutter;
mod help;
mod keymap;
mod macros;
mod markup_chord;
mod md_preview;
mod menu;
mod paint;
mod path_shorten;
mod recovery;
mod session;
mod soft_wrap;
mod suspend;
mod widgets;
mod wiki_panel;

pub use action::Action;
pub use app::{App, LoopControl, run};
pub use config::{KeymapProfile, UserConfig};
pub use gutter::{GutterState, gutter_width};
pub use keymap::{Keymap, ModifierLayer};
pub use paint::theme_style;

#[cfg(test)]
mod repro_tests;
