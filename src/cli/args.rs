// src/cli/args.rs
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "forge")]
#[command(about = "The Metor Language Toolchain", long_about = None)]
pub struct ForgeCli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Creates a new Metor project with metos.toml and metos_modules
    New {
        #[arg(required = true)]
        project_name: String,
    },
    /// Compiles a .mtr file into a native executable
    Build {
        #[arg(required = true)]
        file_path: String,
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Runs a .mtr file directly
    Run {
        #[arg(required = true)]
        file_path: String,
    },
    /// Installs dependencies defined in metos.toml into metos_modules
    Install,
}