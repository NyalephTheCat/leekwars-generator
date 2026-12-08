//! `cargo xtask <command>`: automation for the fight generator.
//!
//! `oracle`: builds and drives the Java fight oracle, the official Leek Wars fight generator
//! fetched into `oracle/build` and run through our own runner (see `oracle/README.md`), and
//! grades our engine against it.

mod oracle;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "xtask")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build or query the Java fight oracle (the official generator, run on our scenarios).
    Oracle {
        #[command(subcommand)]
        command: oracle::OracleCommand,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Oracle { command } => oracle::main(command),
    }
}
