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

use std::path::PathBuf;

use clap::{ArgAction, Parser};
use lexn_highlight::{BuiltinTheme, Theme};
use lexn_i18n::Lang;
use lexn_io::LexEncoding;
use lexn_tui::{App, run};

use crate::{startup, update};

/// Name of the binary being built: `lexn`, or `lexnm` for the mini build.
const BIN: &str = env!("CARGO_BIN_NAME");

/// Same product, developer and site lines as the About card.
const BANNER: &str = concat!(
    env!("CARGO_BIN_NAME"),
    " — Lexicon Neo\n",
    "RMS Digital Services · https://rms-ds.com\n",
    "Version: ",
    env!("CARGO_PKG_VERSION"),
);

fn after_help() -> String {
    format!(
        "\
Examples:
  {BIN}                      Open empty TUI (interactive terminal)
  {BIN} note.md a.rs         Open files in TUI
  cat log.txt | {BIN}        Edit command output in an untitled buffer
  ls -la | {BIN} --theme nord
  {BIN} --list-themes
  {BIN} --check-update       Ask update.rms-ds.com for a newer release
  {BIN} --to-md old.lex      Convert .lex (or any file) → Markdown on stdout

UX: no args on a TTY always starts the editor — never dumps --help.
"
    )
}

fn parse_encoding(value: &str) -> Result<LexEncoding, String> {
    LexEncoding::parse(value).ok_or_else(|| "expected cp866, cp1251 or utf8".into())
}

#[derive(Debug, Parser)]
#[command(
    name = BIN,
    before_help = BANNER,
    about = "A desktop-style text editor and file manager for the terminal.",
    after_help = after_help(),
    // Bare `lexn` must open TUI, not help (DOS axiom).
    arg_required_else_help = false,
    disable_help_flag = true,
    disable_version_flag = true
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

    /// Print product and version (`-V`, `--version`)
    #[arg(short = 'V', long = "version")]
    version: bool,

    /// Files to open in the TUI (up to 10)
    files: Vec<PathBuf>,

    /// UI language: en | ru [default: en, or the restored session's]
    #[arg(long)]
    lang: Option<String>,

    /// Theme id or path to JSON theme file [default: lexicon-blue]
    #[arg(long)]
    theme: Option<String>,

    /// Encoding of `.lex` files: cp866 | cp1251 | utf8 [default: detect]
    #[arg(long, value_name = "NAME", value_parser = parse_encoding)]
    encoding: Option<LexEncoding>,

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

pub(crate) fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // --- batch / non-TUI modes only when explicitly requested ---
    if cli.version {
        println!("{BANNER}");
        return Ok(());
    }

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
        let doc = lexn_io::load_path_as(&path, cli.encoding)?;
        let md = lexn_io::document_to_markdown(&doc);
        print!("{md}");
        return Ok(());
    }

    // --- interactive editor (default path) ---
    let lang = cli.lang.as_deref().and_then(Lang::parse);
    let startup = startup::load_startup_docs(&cli.files, cli.encoding)?;

    let theme_file = cli
        .theme
        .as_deref()
        .filter(|t| std::path::Path::new(t).is_file());
    let builtin_id = cli.theme.as_deref().filter(|_| theme_file.is_none());

    let mut app = App::new(
        startup.docs,
        lang.unwrap_or(Lang::En),
        builtin_id.unwrap_or("lexicon-blue"),
    );

    if startup.from_stdin_pipe {
        app.status_message = "stdin → untitled buffer".into();
    } else if cli.files.is_empty() {
        // Bare `lexn` on a TTY → restore the last session if there is one,
        // else fall back to the file manager (zero-friction open).
        if !app.try_restore_session() {
            app.open_startup_explorer();
        }
    }
    // Explicit flags win over the restored session.
    if let Some(lang) = lang {
        app.set_lang(lang);
    }
    if let Some(id) = builtin_id {
        app.set_builtin_theme(id);
    }
    if let Some(path) = theme_file {
        match Theme::load_file(path) {
            Ok(t) => {
                app.theme_id = t.name.clone();
                app.theme = t;
            }
            Err(e) => eprintln!("theme load failed: {e}; using {}", app.theme_id),
        }
    }
    if startup.skipped > 0 {
        app.status_message = format!(
            "{} {}",
            startup.skipped,
            lexn_i18n::Catalog::new(lang.unwrap_or(Lang::En)).t("status.files_skipped")
        );
    }

    run(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn help_and_version_carry_the_brand_block() {
        let help = Cli::command().render_help().to_string();
        assert!(help.starts_with(BANNER), "{help}");
        assert!(help.contains(&format!("Usage: {BIN}")), "{help}");
        for flag in ["-V", "--version", "-?"] {
            let parsed = Cli::try_parse_from([BIN, flag]);
            match flag {
                "-?" => {
                    assert!(parsed.is_err_and(|e| e.kind() == clap::error::ErrorKind::DisplayHelp))
                }
                _ => assert!(parsed.unwrap().version),
            }
        }
    }

    #[test]
    fn bare_invocation_is_not_help() {
        let cli = Cli::try_parse_from([BIN]).unwrap();
        assert!(!cli.version && cli.files.is_empty());
    }
}
