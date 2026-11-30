//! lexn — Lexicon Neo editor.
//!
//! # CLI UX (golden rule)
//!
//! | Invocation | Behavior |
//! |------------|----------|
//! | `lexn` on a TTY | Interactive TUI, empty untitled document |
//! | `lexn a.rs b.md` | TUI with those files (up to 10) |
//! | `cmd \| lexn` | Pipe → untitled buffer, then TUI on `/dev/tty` |
//! | `lexn -h` / `--help` / `-?` | Flag help only (never the default) |
//! | Batch flags (e.g. `--to-md`) | No TUI — script-friendly converters |
//!
//! Inspiration: MS-DOS `lex` / `nc` — launch into a living screen, not a help wall.

mod startup;
mod tty;
mod update;

use std::path::PathBuf;

use clap::{ArgAction, Parser};
use lexn_highlight::{BuiltinTheme, Theme};
use lexn_i18n::Lang;
use lexn_tui::{App, run};

const AFTER_HELP: &str = "\
Examples:
  lexn                      Open empty TUI (interactive terminal)
  lexn note.md a.rs         Open files in TUI
  cat log.txt | lexn        Edit command output in an untitled buffer
  ls -la | lexn --theme nord
  lexn --list-themes
  lexn --check-update       Ask update.rms-ds.com for a newer release
  lexn --to-md old.lex      Convert .lex (or any file) → Markdown on stdout

UX: no args on a TTY always starts the editor — never dumps --help.
";

#[derive(Debug, Parser)]
#[command(
    name = "lexn",
    version,
    about = "Lexicon Neo — modern editor with classic Lexicon UX",
    after_help = AFTER_HELP,
    // Bare `lexn` must open TUI, not help (DOS axiom).
    arg_required_else_help = false,
    disable_help_flag = true
)]
struct Cli {
    /// Print help (`-h`, `--help`, `-?`)
    #[arg(
        short = 'h',
        long = "help",
        short_alias = '?',
        action = ArgAction::Help,
        global = true
    )]
    help: (),

    /// Files to open in the TUI (up to 10)
    files: Vec<PathBuf>,

    /// UI language: en | ru
    #[arg(long, default_value = "en")]
    lang: String,

    /// Theme id or path to JSON theme file
    #[arg(long, default_value = "lexicon-blue")]
    theme: String,

    /// List built-in themes and exit (no TUI)
    #[arg(long)]
    list_themes: bool,

    /// Batch: convert a Lexicon `.lex` file to Markdown (no TUI)
    #[arg(long = "to-md", value_name = "FILE")]
    to_md: Option<PathBuf>,

    /// Batch: check the RMS update center for a newer release (no TUI)
    #[arg(long)]
    check_update: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // --- batch / non-TUI modes only when explicitly requested ---
    if cli.list_themes {
        for t in BuiltinTheme::all() {
            println!("{}", t.id());
        }
        return Ok(());
    }

    if cli.check_update {
        println!("{}", update::check()?);
        return Ok(());
    }

    if let Some(path) = cli.to_md {
        let doc = lexn_io::load_path(&path)?;
        let md = lexn_io::document_to_markdown(&doc);
        print!("{md}");
        return Ok(());
    }

    // --- interactive editor (default path) ---
    let lang = Lang::parse(&cli.lang).unwrap_or(Lang::En);
    let startup = startup::load_startup_docs(&cli.files)?;

    let theme_arg = cli.theme;
    let builtin_id = if std::path::Path::new(&theme_arg).is_file() {
        "lexicon-blue"
    } else {
        theme_arg.as_str()
    };

    let mut app = App::new(startup.docs, lang, builtin_id);
    if std::path::Path::new(&theme_arg).is_file() {
        match Theme::load_file(&theme_arg) {
            Ok(t) => {
                app.theme_id = t.name.clone();
                app.theme = t;
            }
            Err(e) => eprintln!("theme load failed: {e}; using {}", app.theme_id),
        }
    }

    if startup.from_stdin_pipe {
        app.status_message = "stdin → untitled buffer".into();
    } else if cli.files.is_empty() {
        // Bare `lexn` on a TTY → restore the last session if there is one,
        // else fall back to the file manager (zero-friction open).
        if !app.try_restore_session() {
            app.open_startup_explorer();
        }
    }

    run(app)?;
    Ok(())
}
