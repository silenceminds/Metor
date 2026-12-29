// src/cli/args.rs
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "forge")]
#[command(about = "Metor 2 Language Toolchain — Server-room, component-divided, secure, power-aware", long_about = None)]
pub struct ForgeCli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Creates a new component-divided Metor app project (app + components + rules + power)
    New {
        #[arg(required = true)]
        project_name: String,
    },
    /// Scaffolds a new divided component under src/components/<name>.mtr
    Component {
        #[arg(required = true)]
        name: String,
        /// Comma-separated capabilities to grant (e.g. net,json,crypto,power,tensor,env)
        #[arg(short, long, default_value = "json")]
        caps: String,
    },
    /// Checks types, capability security, and custom component-division rules without building
    Check {
        #[arg(default_value = ".")]
        path: String,
        /// Enforce strict app-format and component-division rules
        #[arg(long)]
        strict: bool,
    },
    /// Displays active power, security, and component-division rules
    Rules {
        #[arg(default_value = ".")]
        path: String,
    },
    /// Compiles a .mtr file or component-divided project directory into a native executable
    Build {
        #[arg(required = true)]
        file_path: String,
        #[arg(short, long)]
        output: Option<String>,
        /// Enforce strict app-format and component-division rules
        #[arg(long)]
        strict: bool,
    },
    /// Runs a .mtr file or project directly
    Run {
        #[arg(required = true)]
        file_path: String,
        /// Enforce strict app-format and component-division rules
        #[arg(long)]
        strict: bool,
    },
    /// Installs dependencies defined in metos.toml into metos_modules
    Install,
    /// Formats a .mtr file or all .mtr files in a directory
    Fmt {
        #[arg(default_value = ".")]
        path: String,
    },
    /// Runs built-in Metor test_*() functions in a .mtr file or project
    Test {
        #[arg(default_value = ".")]
        path: String,
    },
    /// Launches the interactive Metor REPL shell
    Repl,
    /// Diagnoses the local Metor compiler toolchain and environment
    Doctor,
    /// Lists all built-in standard library components (std/*)
    Std,
}
