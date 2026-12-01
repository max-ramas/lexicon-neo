//! `lexnm`: Lexicon Neo Mini, the same program as `main.rs` built with
//! `--no-default-features --features mini` (docs/mini.md).

mod cli;
mod startup;
mod tty;
mod update;

fn main() -> anyhow::Result<()> {
    cli::main()
}
