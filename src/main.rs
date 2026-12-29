// src/main.rs
use clap::Parser;
use metor::cli;

fn main() {
    let cli_args = cli::args::ForgeCli::parse();
    cli::execute(cli_args);
}
