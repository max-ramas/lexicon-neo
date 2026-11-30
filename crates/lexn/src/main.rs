//! `lexn`: Lexicon Neo, the full build. The program itself is in `cli.rs`.

mod cli;
mod startup;
mod tty;
mod update;

fn main() -> anyhow::Result<()> {
    cli::main()
}
