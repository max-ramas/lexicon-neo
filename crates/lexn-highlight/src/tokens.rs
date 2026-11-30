//! Semantic token kinds shared by highlighters and themes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeToken {
    Default,
    Keyword,
    Function,
    Type,
    String,
    Number,
    Comment,
    Operator,
    Punctuation,
    Variable,
    Constant,
    Attribute,
    Tag,
    Property,
    Module,
    Macro,
    Escape,
    Todo,
    Error,
    Gutter,
    GutterCurrent,
    Selection,
    StatusBar,
    Menu,
    MenuSelected,
    Border,
}
