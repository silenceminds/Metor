// src/cli/mod.rs
pub mod args;

use std::path::Path;
use std::fs;
use colored::Colorize;
use crate::compiler;

pub fn execute(cli: args::ForgeCli) {
    match cli.command {
        args::Commands::New { project_name } => {
            println!("{} new Metor project: {}", "Creating".green().bold(), project_name.cyan());
            let _ = fs::create_dir(&project_name);
            let _ = fs::create_dir(format!("{}/src", project_name));
            let _ = fs::create_dir(format!("{}/metos_modules", project_name));
            
            let toml_content = format!("[package]\nname = \"{}\"\nversion = \"0.1.0\"\n\n[dependencies]\nhttp = \"1.0.0\"\n", project_name);
            fs::write(format!("{}/metos.toml", project_name), toml_content).unwrap();
            
            let main_content = "let msg = \"Hello from Metor!\"\nprint msg\n";
            fs::write(format!("{}/src/main.mtr", project_name), main_content).unwrap();
            println!("{} Project '{}' initialized.", "Success:".green().bold(), project_name);
        }
        args::Commands::Install => {
            println!("{} dependencies from metos.toml...", "Resolving".green().bold());
            
            if !Path::new("metos.toml").exists() {
                eprintln!("{} No 'metos.toml' found in the current directory.", "Error:".red().bold());
                std::process::exit(1);
            }

            let content = fs::read_to_string("metos.toml").unwrap();
            let _ = fs::create_dir_all("metos_modules");

            let mut parsing_deps = false;
            let mut count = 0;

            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("[dependencies]") {
                    parsing_deps = true;
                    continue;
                } else if trimmed.starts_with('[') {
                    parsing_deps = false;
                }

                if parsing_deps && !trimmed.is_empty() && !trimmed.starts_with('#') {
                    let parts: Vec<&str> = trimmed.split('=').collect();
                    if parts.len() == 2 {
                        let pkg_name = parts[0].trim();
                        let version = parts[1].trim().replace('"', "");
                        
                        println!(" -> Fetching package '{}' version {}...", pkg_name.cyan(), version.yellow());
                        
                        // FIXED: Escaped closing brace with `}}`
                        let pkg_code = format!("// Metos Package: {} v{}\nfn get_version() {{\n    print \"{}\"\n}}\n", pkg_name, version, version);
                        fs::write(format!("metos_modules/{}.mtr", pkg_name), pkg_code).unwrap();
                        count += 1;
                    }
                }
            }

            println!("{} Successfully installed {} package(s) into metos_modules/", "Success:".green().bold(), count);
        }
        args::Commands::Build { file_path, output } => {
            validate_extension(&file_path);
            println!("{} {}", "Compiling".green().bold(), file_path);
            if let Err(e) = compiler::compile_file(&file_path, output.as_deref()) {
                eprintln!("\n{}", e);
                std::process::exit(1);
            }
            println!("{}", "Build Successful.".green().bold());
        }
        args::Commands::Run { file_path } => {
            validate_extension(&file_path);
            println!("{} {}", "Running".cyan().bold(), file_path);
            if let Err(e) = compiler::compile_file(&file_path, None) {
                eprintln!("\n{}", e);
                std::process::exit(1);
            }
        }
    }
}

fn validate_extension(file_path: &str) {
    let path = Path::new(file_path);
    match path.extension().and_then(|s| s.to_str()) {
        Some("mtr") => {} 
        _ => {
            eprintln!(
                "{} Invalid file type. Metor compiler only accepts '{}' files.",
                "Error:".red().bold(),
                ".mtr".yellow().bold()
            );
            std::process::exit(1);
        }
    }
}