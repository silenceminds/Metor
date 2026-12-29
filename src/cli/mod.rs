// src/cli/mod.rs
pub mod args;

use crate::compiler;
use colored::Colorize;
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn execute(cli: args::ForgeCli) {
    match cli.command {
        args::Commands::New { project_name } => {
            if let Err(e) = init_project(&project_name) {
                eprintln!("{} {}", "Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
        args::Commands::Component { name, caps } => {
            if let Err(e) = create_component(&name, &caps) {
                eprintln!("{} {}", "Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
        args::Commands::Check { path, strict } => {
            println!("{} {}", "Checking".cyan().bold(), path);
            match compiler::check_file(&path, strict) {
                Ok(prog) => {
                    println!(
                        "{} All checks passed ({} divided component file(s), power={}, rate_limit={}/min).",
                        "OK:".green().bold(),
                        prog.component_files.len(),
                        prog.config.power.mode.yellow(),
                        prog.config.security.rate_limit_per_min
                    );
                }
                Err(e) => {
                    eprintln!("\n{}", e);
                    std::process::exit(1);
                }
            }
        }
        args::Commands::Rules { path } => {
            let p = Path::new(&path);
            let cfg = compiler::rules::ProjectConfig::load_from_dir(p);
            println!("{}", "Metor Active Configuration".green().bold());
            println!("  [rules]");
            println!("    require_components          = {}", cfg.rules.require_components);
            println!("    require_app_format          = {}", cfg.rules.require_app_format);
            println!("    max_component_lines         = {}", cfg.rules.max_component_lines);
            println!("    max_functions_per_component = {}", cfg.rules.max_functions_per_component);
            println!("    forbid_serve_in_component   = {}", cfg.rules.forbid_serve_in_component);
            println!("    max_nesting_depth           = {}", cfg.rules.max_nesting_depth);
            println!("  [power]");
            println!("    mode                        = \"{}\"", cfg.power.mode);
            println!("    idle_sleep_ms               = {}", cfg.power.idle_sleep_ms);
            println!("    max_threads                 = {}", cfg.power.max_threads);
            println!("    max_memory_mb               = {}", cfg.power.max_memory_mb);
            println!("    cpu_budget_pct              = {}", cfg.power.cpu_budget_pct);
            println!("  [security]");
            println!("    enforce_capabilities        = {}", cfg.security.enforce_capabilities);
            println!("    security_headers            = {}", cfg.security.security_headers);
            println!("    rate_limit_per_min          = {}", cfg.security.rate_limit_per_min);
            println!("    max_request_bytes           = {}", cfg.security.max_request_bytes);
            println!("    socket_timeout_ms           = {}", cfg.security.socket_timeout_ms);
        }
        args::Commands::Install => {
            if let Err(e) = install_dependencies() {
                eprintln!("{} {}", "Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
        args::Commands::Fmt { path } => {
            if let Err(e) = format_path(&path) {
                eprintln!("{} {}", "Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
        args::Commands::Test { path } => {
            println!("{} {}", "Testing".cyan().bold(), path);
            match compiler::run_tests(&path) {
                Ok((passed, 0)) => {
                    println!(
                        "{} {} test(s) passed.",
                        "Success:".green().bold(),
                        passed
                    );
                }
                Ok((_, failed)) => {
                    eprintln!("{} {} test suite failed.", "Error:".red().bold(), failed);
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("\n{}", e);
                    std::process::exit(1);
                }
            }
        }
        args::Commands::Repl => {
            if let Err(e) = run_repl() {
                eprintln!("{} {}", "Error:".red().bold(), e);
                std::process::exit(1);
            }
        }
        args::Commands::Doctor => {
            run_doctor();
        }
        args::Commands::Std => {
            println!("{}", "Metor 2 Standard & Server-Room Component Library (22 modules)".green().bold());
            for m in compiler::stdlib::list_std_modules() {
                println!("  import {}", m.cyan());
            }
        }
        args::Commands::Build {
            file_path,
            output,
            strict,
        } => {
            println!("{} {}", "Compiling".green().bold(), file_path);
            if let Err(e) = compiler::compile_file(&file_path, output.as_deref(), strict) {
                eprintln!("\n{}", e);
                std::process::exit(1);
            }
            println!("{}", "Build Successful.".green().bold());
        }
        args::Commands::Run { file_path, strict } => {
            println!("{} {}", "Running".cyan().bold(), file_path);
            let temp_bin_path = std::env::current_dir()
                .unwrap_or_else(|_| Path::new(".").to_path_buf())
                .join(if cfg!(target_os = "windows") {
                    "metor_run_app.exe"
                } else {
                    "metor_run_app"
                });
            let temp_bin = temp_bin_path.to_string_lossy().into_owned();
            if let Err(e) = compiler::compile_file(&file_path, Some(&temp_bin), strict) {
                eprintln!("\n{}", e);
                std::process::exit(1);
            }
            let exec_result = Command::new(&temp_bin_path).status();
            let _ = fs::remove_file(&temp_bin_path);
            match exec_result {
                Ok(status) if !status.success() => {
                    std::process::exit(status.code().unwrap_or(1));
                }
                Err(e) => {
                    eprintln!(
                        "{} Failed to execute '{}': {}",
                        "Error:".red().bold(),
                        temp_bin,
                        e
                    );
                    std::process::exit(1);
                }
                Ok(_) => {}
            }
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn init_project(project_name: &str) -> Result<(), String> {
    println!(
        "{} component-divided Metor app: {}",
        "Creating".green().bold(),
        project_name.cyan()
    );
    fs::create_dir_all(format!("{}/src/components", project_name))
        .map_err(|e| format!("Failed to create src/components directory: {}", e))?;
    fs::create_dir_all(format!("{}/metos_modules", project_name))
        .map_err(|e| format!("Failed to create metos_modules directory: {}", e))?;

    let toml_content = format!(
        r#"[package]
name = "{}"
version = "0.1.0"
format = "app"

[power]
mode = "eco"
max_threads = 4
idle_sleep_ms = 50
max_memory_mb = 128
cpu_budget_pct = 65

[security]
enforce_capabilities = true
security_headers = true
rate_limit_per_min = 120
max_request_bytes = 65536
socket_timeout_ms = 5000

[rules]
require_components = true
require_app_format = true
max_component_lines = 120
max_functions_per_component = 8
forbid_serve_in_component = true
max_nesting_depth = 5

[dependencies]
http = "1.0.0"
"#,
        project_name
    );
    fs::write(format!("{}/metos.toml", project_name), toml_content)
        .map_err(|e| format!("Failed to write metos.toml: {}", e))?;

    let health_comp = r#"// src/components/health.mtr
component Health [power] {
    pub fn status(): str {
        return power_stats()
    }
}
"#;
    fs::write(format!("{}/src/components/health.mtr", project_name), health_comp)
        .map_err(|e| format!("Failed to write health component: {}", e))?;

    let api_comp = r#"// src/components/api.mtr
component Api [json, crypto] {
    pub fn hello(): str {
        let name = escape_html("Metor")
        return "{\"message\":\"Hello from " + name + " Component Server!\"}"
    }
}
"#;
    fs::write(format!("{}/src/components/api.mtr", project_name), api_comp)
        .map_err(|e| format!("Failed to write api component: {}", e))?;

    let app_name = capitalize(&project_name.replace(['-', '_'], ""));
    let app_content = format!(
        r#"// src/app.mtr — Application root composing divided components
import Health
import Api

power {{
    mode = "eco"
    idle_sleep_ms = 50
    cpu_budget_pct = 65
}}

rule Architecture {{
    require_components = true
    require_app_format = true
    max_component_lines = 120
    max_functions_per_component = 8
    forbid_serve_in_component = true
}}

app {}Server {{
    route GET "/health" => Health.status
    route GET "/api/hello" => Api.hello

    pub fn start() {{
        print "Starting component-divided Metor server in eco mode..."
        serve(8080)
    }}
}}
"#,
        app_name
    );
    fs::write(format!("{}/src/app.mtr", project_name), app_content)
        .map_err(|e| format!("Failed to write src/app.mtr: {}", e))?;

    println!(
        "{} Project '{}' initialized with component-divided app format.",
        "Success:".green().bold(),
        project_name
    );
    println!("  Run: forge check {}", project_name);
    println!("  Run: forge run {}", project_name);
    Ok(())
}

fn create_component(name: &str, caps: &str) -> Result<(), String> {
    let file_stem = name.to_lowercase();
    let comp_name = capitalize(&file_stem);
    let dir = Path::new("src/components");
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create src/components: {}", e))?;
    let path = dir.join(format!("{}.mtr", file_stem));
    if path.exists() {
        return Err(format!("Component '{}' already exists.", path.display()));
    }
    let content = format!(
        r#"// src/components/{file_stem}.mtr
component {comp_name} [{caps}] {{
    pub fn handle(): str {{
        return "{{\"component\":\"{file_stem}\",\"status\":\"ok\"}}"
    }}
}}
"#
    );
    fs::write(&path, content)
        .map_err(|e| format!("Failed to write component '{}': {}", path.display(), e))?;
    println!(
        "{} Created component '{}' at {}",
        "Success:".green().bold(),
        comp_name.cyan(),
        path.display()
    );
    Ok(())
}

fn install_dependencies() -> Result<(), String> {
    println!("{} dependencies from metos.toml...", "Resolving".green().bold());

    if !Path::new("metos.toml").exists() {
        return Err("No 'metos.toml' found in the current directory.".to_string());
    }

    let content = fs::read_to_string("metos.toml")
        .map_err(|e| format!("Could not read metos.toml: {}", e))?;
    fs::create_dir_all("metos_modules")
        .map_err(|e| format!("Could not create metos_modules directory: {}", e))?;

    let mut parsing_deps = false;
    let mut count = 0;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("[dependencies]") {
            parsing_deps = true;
            continue;
        } else if trimmed.starts_with('[') {
            parsing_deps = false;
            continue;
        }

        if parsing_deps && !trimmed.is_empty() && !trimmed.starts_with('#') {
            if let Some((pkg_raw, ver_raw)) = trimmed.split_once('=') {
                let pkg_name = pkg_raw.trim();
                let version = ver_raw.trim().trim_matches('"');

                println!(
                    " -> Generating local module stub '{}' version {}...",
                    pkg_name.cyan(),
                    version.yellow()
                );

                let pkg_code = format!(
                    "// Metos Package: {} v{}\npub fn get_version(): str {{\n    return \"{}\"\n}}\n",
                    pkg_name, version, version
                );
                fs::write(format!("metos_modules/{}.mtr", pkg_name), pkg_code)
                    .map_err(|e| format!("Failed to write module '{}': {}", pkg_name, e))?;
                count += 1;
            }
        }
    }

    println!(
        "{} Successfully installed {} package(s) into metos_modules/",
        "Success:".green().bold(),
        count
    );
    Ok(())
}

fn format_path(path_str: &str) -> Result<(), String> {
    let p = Path::new(path_str);
    let mut files = Vec::new();
    if p.is_file() {
        files.push(p.to_path_buf());
    } else if p.is_dir() {
        collect_mtr_files(p, &mut files)?;
    } else {
        return Err(format!("Path '{}' does not exist.", path_str));
    }

    let mut count = 0;
    for f in files {
        let src = fs::read_to_string(&f)
            .map_err(|e| format!("Failed to read '{}': {}", f.display(), e))?;
        let formatted = compiler::formatter::format_source(&src);
        if formatted != src {
            fs::write(&f, formatted)
                .map_err(|e| format!("Failed to write '{}': {}", f.display(), e))?;
            println!("  {} {}", "Formatted".green(), f.display());
            count += 1;
        }
    }
    println!(
        "{} Format complete ({} file(s) updated).",
        "Success:".green().bold(),
        count
    );
    Ok(())
}

fn collect_mtr_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name == "target" || name == ".git" {
                continue;
            }
            collect_mtr_files(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("mtr") {
            out.push(path);
        }
    }
    Ok(())
}

fn run_doctor() {
    println!("{}", "Metor 2 Toolchain Doctor (v2.0.0)".green().bold());
    let cc = compiler::detect_c_compiler();
    let cc_ok = Command::new(&cc)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    println!(
        "  Native C backend ({}) : {}",
        cc,
        if cc_ok { "OK".green() } else { "MISSING".red() }
    );
    println!(
        "  Embedded stdlib       : {} ({} modules)",
        "OK".green(),
        compiler::stdlib::list_std_modules().len()
    );
    println!(
        "  LLVM feature          : {}",
        if cfg!(feature = "llvm") {
            "enabled".green()
        } else {
            "optional (disabled; using native C backend)".yellow()
        }
    );
    let has_toml = Path::new("metos.toml").exists();
    println!(
        "  Project metos.toml    : {}",
        if has_toml {
            "found".green()
        } else {
            "none in current directory".yellow()
        }
    );
}

fn run_repl() -> Result<(), String> {
    use std::io::{self, Write};
    println!("{}", "Metor 2 Interactive REPL v2.0.0".green().bold());
    println!("Type Metor code to execute. Commands: :help, :std, :clear, :exit\n");

    let mut history: Vec<String> = Vec::new();
    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        print!("{} ", "metor>".cyan().bold());
        let _ = io::stdout().flush();
        line.clear();
        if stdin.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match trimmed {
            ":exit" | ":quit" => break,
            ":help" => {
                println!("  :help   Show this help");
                println!("  :std    List built-in std/* components");
                println!("  :clear  Reset session variables");
                println!("  :exit   Quit the REPL");
                continue;
            }
            ":std" => {
                for m in compiler::stdlib::list_std_modules() {
                    println!("  import {}", m);
                }
                continue;
            }
            ":clear" => {
                history.clear();
                println!("  Session cleared.");
                continue;
            }
            _ => {}
        }

        let candidate = if trimmed.starts_with("let ")
            || trimmed.starts_with("const ")
            || trimmed.starts_with("fn ")
            || trimmed.starts_with("component ")
            || trimmed.starts_with("import ")
            || trimmed.starts_with("print ")
            || trimmed.starts_with("if ")
            || trimmed.starts_with("while ")
            || trimmed.starts_with("for ")
        {
            trimmed.to_string()
        } else {
            format!("print ({})", trimmed)
        };

        let mut source = history.join("\n");
        if !source.is_empty() {
            source.push('\n');
        }
        source.push_str(&candidate);

        let tmp_mtr = std::env::current_dir()
            .unwrap_or_else(|_| Path::new(".").to_path_buf())
            .join(".metor_repl_tmp.mtr");
        let tmp_exe = std::env::current_dir()
            .unwrap_or_else(|_| Path::new(".").to_path_buf())
            .join(if cfg!(target_os = "windows") {
                ".metor_repl_tmp.exe"
            } else {
                ".metor_repl_tmp"
            });

        fs::write(&tmp_mtr, &source).map_err(|e| e.to_string())?;
        let tmp_mtr_str = tmp_mtr.to_string_lossy().into_owned();
        let tmp_exe_str = tmp_exe.to_string_lossy().into_owned();

        match compiler::compile_file(&tmp_mtr_str, Some(&tmp_exe_str), false) {
            Ok(()) => {
                let _ = Command::new(&tmp_exe).status();
                if trimmed.starts_with("let ")
                    || trimmed.starts_with("const ")
                    || trimmed.starts_with("fn ")
                    || trimmed.starts_with("component ")
                    || trimmed.starts_with("import ")
                {
                    history.push(trimmed.to_string());
                }
            }
            Err(e) => {
                eprintln!("{}", e);
            }
        }
        let _ = fs::remove_file(&tmp_mtr);
        let _ = fs::remove_file(&tmp_exe);
    }
    Ok(())
}
