// src/main.rs
mod cli;
mod compiler;
mod error;

use clap::Parser;

fn main() {
    // Parse arguments and hand off to the CLI router
    let cli_args = cli::args::ForgeCli::parse();
    cli::execute(cli_args);
}