//! Semantic editor actions — single registry for Lexicon + modern bindings.

/// What the editor should do. Key chords resolve here; UI never switches on raw keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    // --- modern / universal ---
    Quit,
    Save,
    /// Close the active document; asks first when it has unsaved changes.
    CloseDocument,
    Undo,
    Redo,
    ToggleGutter,
    /// Soft-wrap long lines (gutter shows paragraph numbers).
    ToggleSoftWrap,
    /// Open color-theme picker (list, not a cycle).
    PickTheme,
    /// Open UI language picker (scalable list, not a binary toggle).
    PickUiLang,
    /// Toggle Markdown rendered view in the editor (source ↔ formatted).
    ToggleMdRender,
    /// RMS-style About card (product / version / developer / links).
    About,
    /// Diff current buffer vs git HEAD.
    DiffGit,
    /// Toggle hex view of the current buffer / file bytes.
    ToggleHex,
    /// Start/stop macro recording.
    MacroToggleRecord,
    /// Replay last recorded macro.
    MacroPlay,
    /// Open theme editor (tweak colors → save JSON).
    EditTheme,

    // --- navigation / editing ---
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    SelectLeft,
    SelectRight,
    SelectUp,
    SelectDown,
    MoveLineStart,
    MoveLineEnd,
    ShiftBlockLeft,
    ShiftBlockRight,
    ToggleBoxDraw,
    /// Previous cell of a Markdown table (Tab goes forward via [`Self::InsertTab`]).
    TablePrevCell,
    TableAlign,
    TableInsertRow,
    TableDeleteRow,
    TableInsertColumn,
    TableDeleteColumn,
    /// Draw a line one cell that way (`true` = double); box-drawing mode.
    DrawBox(lexn_core::Direction, bool),
    /// Blank a cell and move; box-drawing mode with the eraser.
    EraseBox(lexn_core::Direction),
    /// Arrows move → draw single → draw double → erase.
    CycleBoxPen,
    InsertBoxH,
    InsertBoxV,
    InsertChar(char),
    /// Insert a string at the cursor (symbol picker).
    InsertText(String),
    /// Open the symbol and emoji picker.
    PickSymbol,
    InsertNewline,
    InsertTab,
    Backspace,
    Delete,

    // --- Lotus menu ---
    ToggleMenu,
    CloseMenu,
    MenuLeft,
    MenuRight,
    MenuUp,
    MenuDown,
    MenuActivate,

    // --- Lexicon / FAR-style F-keys (resolved per modifier layer) ---
    Help,
    /// Quick project file tree overlay.
    ToggleExplorer,
    /// Suspend TUI and spawn interactive `$SHELL` (MC/FAR Ctrl+O).
    SuspendShell,
    /// Open file dialog (alias to explorer).
    OpenFile,
    /// Save as path dialog.
    SaveAs,
    Search,
    Replace,
    /// Jump to line number dialog.
    GotoLine,
    /// Find-in-files across project.
    ProjectGrep,
    /// Follow `[[wikilink]]` under cursor.
    FollowWikilink,
    /// Backlinks + tag browse panel.
    ToggleWikiPanel,
    /// Add caret on next line (same column).
    AddCursorDown,
    /// Add next match selection (Ctrl+D).
    AddNextMatch,
    /// Clear extra carets / multi-selections.
    ClearExtraCarets,
    NextWindow,
    PrevWindow,
    ToggleSyntax,
    /// Pocket: copy selection.
    PocketCopy,
    /// Pocket: cut.
    PocketCut,
    /// Pocket: paste (respects pocket rectangular flag).
    PocketPaste,
    /// Paste pocket as linear fragment (Lexicon Ctrl+F4).
    PocketPasteLinear,
    /// Paste pocket as rectangular fragment (Lexicon Shift+F4).
    PocketPasteRect,
    /// Rect vs linear selection mode.
    ToggleBlockMode,
    /// Lexicon F3 — begin linear selection.
    BeginLinearSelect,
    /// Lexicon Shift+F3 — begin rectangular selection.
    BeginRectSelect,
    /// Lexicon F4 — clear selection.
    ClearSelection,
    /// Select entire buffer (Ctrl/Cmd+A in the editor).
    SelectAll,
    /// Toggle bold markup / Markdown `**` on selection.
    MarkupBold,
    /// Toggle italic / Markdown `*`.
    MarkupItalic,
    /// Toggle underline markup.
    MarkupUnderline,
    /// Toggle inline code / Markdown `` ` ``.
    MarkupCode,
    /// Jump to window index 0..9 (Alt+1…9 / Alt+0 → 9).
    ActivateWindow(usize),
    /// Maximize editor canvas (dismiss FM / overlays).
    MaximizeWindow,
    /// Center current/selected lines to wrap width (F8).
    CenterLine,
    /// Left-align current/selected lines (strip pad).
    AlignLeft,
    /// Right-align current/selected lines to wrap width.
    AlignRight,
    /// Justify paragraph to wrap width (reflow + distribute spaces).
    AlignJustify,
    /// Reflow paragraph to wrap width (Ctrl+F8).
    FormatParagraph,
    /// Open keymap profile picker (classic | modern).
    PickKeymap,
    /// Reopen / save the `.lex` buffer in another encoding.
    PickEncoding,
    /// Chmod / Attr dialog for current file (FM selection or buffer path).
    ChmodAttr,
    /// Toggle execute bits (script +x / −x).
    ToggleExecute,
    /// Start Ctrl+K chord wait.
    PrefixCtrlK,
}

impl Action {
    pub fn is_editing(&self) -> bool {
        matches!(
            self,
            Self::InsertChar(_)
                | Self::InsertText(_)
                | Self::InsertNewline
                | Self::InsertTab
                | Self::Backspace
                | Self::Delete
        )
    }

    /// Commands that rewrite a Markdown table.
    pub fn is_table_edit(&self) -> bool {
        matches!(
            self,
            Self::TablePrevCell
                | Self::TableAlign
                | Self::TableInsertRow
                | Self::TableDeleteRow
                | Self::TableInsertColumn
                | Self::TableDeleteColumn
        )
    }

    /// Markup / align / reflow — edits the rope but may keep Markdown rendered view.
    pub fn is_format_edit(&self) -> bool {
        matches!(
            self,
            Self::CenterLine
                | Self::AlignLeft
                | Self::AlignRight
                | Self::AlignJustify
                | Self::FormatParagraph
                | Self::MarkupBold
                | Self::MarkupItalic
                | Self::MarkupUnderline
                | Self::MarkupCode
        )
    }

    pub fn as_markup_kind(&self) -> Option<crate::format_edit::MarkupKind> {
        use crate::format_edit::MarkupKind;
        match self {
            Self::MarkupBold => Some(MarkupKind::Bold),
            Self::MarkupItalic => Some(MarkupKind::Italic),
            Self::MarkupUnderline => Some(MarkupKind::Underline),
            Self::MarkupCode => Some(MarkupKind::Code),
            _ => None,
        }
    }

    pub fn as_align_kind(&self) -> Option<crate::format_edit::AlignKind> {
        use crate::format_edit::AlignKind;
        match self {
            Self::AlignLeft => Some(AlignKind::Left),
            Self::CenterLine => Some(AlignKind::Center),
            Self::AlignRight => Some(AlignKind::Right),
            Self::AlignJustify => Some(AlignKind::Justify),
            Self::FormatParagraph => Some(AlignKind::Reflow),
            _ => None,
        }
    }
}
