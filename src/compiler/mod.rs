// src/compiler/mod.rs
pub mod codegen;
pub mod formatter;
pub mod lexer;
pub mod parser;
pub mod rules;
pub mod runtime;
pub mod stdlib;
pub mod type_checker;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use parser::Statement;
use rules::ProjectConfig;
use type_checker::{FnSignature, ValueType};

struct TempCleanup {
    paths: Vec<PathBuf>,
}

impl Drop for TempCleanup {
    fn drop(&mut self) {
        for path in &self.paths {
            let _ = fs::remove_file(path);
        }
    }
}

pub struct LoadedProgram {
    pub ast: Vec<Statement>,
    pub external_fns: HashMap<String, FnSignature>,
    pub config: ProjectConfig,
    pub component_files: Vec<PathBuf>,
}

/// Resolve a file or project directory into its entry `.mtr` file.
pub fn resolve_entry_file(path_str: &str) -> Result<PathBuf, String> {
    let p = Path::new(path_str);
    if p.is_dir() {
        let app_mtr = p.join("src").join("app.mtr");
        if app_mtr.exists() {
            return Ok(app_mtr);
        }
        let main_mtr = p.join("src").join("main.mtr");
        if main_mtr.exists() {
            return Ok(main_mtr);
        }
        return Err(crate::error::report_error(
            "FileSystem",
            &format!(
                "Directory '{}' has no 'src/app.mtr' or 'src/main.mtr'.",
                path_str
            ),
        ));
    }
    if p.extension().and_then(|s| s.to_str()) != Some("mtr") {
        return Err(crate::error::report_error(
            "FileSystem",
            "Metor compiler only accepts '.mtr' files or project directories.",
        ));
    }
    Ok(p.to_path_buf())
}

/// Find the project root directory containing `metos.toml` (if any).
pub fn find_project_root(entry_file: &Path) -> PathBuf {
    let abs = entry_file
        .canonicalize()
        .unwrap_or_else(|_| entry_file.to_path_buf());
    let mut dir = abs.parent();
    while let Some(d) = dir {
        if d.join("metos.toml").exists() {
            return d.to_path_buf();
        }
        dir = d.parent();
    }
    entry_file
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Load entry file, auto-discover divided components and metos_modules, merge rules & power config.
pub fn load_program(file_path: &str) -> Result<LoadedProgram, String> {
    let entry_path = resolve_entry_file(file_path)?;
    let project_root = find_project_root(&entry_path);
    let mut config = ProjectConfig::load_from_dir(&project_root);

    let entry_source = fs::read_to_string(&entry_path).map_err(|e| {
        crate::error::report_error(
            "FileSystem",
            &format!("Could not read file '{}': {}", entry_path.display(), e),
        )
    })?;

    let entry_tokens =
        lexer::tokenize_spanned(&entry_source).map_err(|e| crate::error::report_error("Lexer", &e))?;
    let entry_ast = parser::Parser::new_spanned(entry_tokens)
        .parse()
        .map_err(|e| crate::error::report_error("Parser", &e))?;

    let mut combined_ast: Vec<Statement> = Vec::new();
    let mut loaded_paths: HashSet<PathBuf> = HashSet::new();
    let mut component_files: Vec<PathBuf> = Vec::new();
    let mut external_fns: HashMap<String, FnSignature> = HashMap::new();

    if let Ok(c) = entry_path.canonicalize() {
        loaded_paths.insert(c);
    }

    // 1. Discover component files referenced via `import` OR located under `src/components/` / `components/`
    let entry_dir = entry_path.parent().unwrap_or_else(|| Path::new("."));
    let comp_dirs = [
        entry_dir.join("components"),
        project_root.join("src").join("components"),
        project_root.join("components"),
    ];

    for dir in &comp_dirs {
        if dir.is_dir() {
            if let Ok(entries) = fs::read_dir(dir) {
                let mut paths: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("mtr"))
                    .collect();
                paths.sort();
                for path in paths {
                    let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
                    if loaded_paths.contains(&canon) {
                        continue;
                    }
                    let mod_code = fs::read_to_string(&path).map_err(|e| {
                        crate::error::report_error(
                            "FileSystem",
                            &format!("Could not read component '{}': {}", path.display(), e),
                        )
                    })?;
                    let tokens = lexer::tokenize_spanned(&mod_code).map_err(|e| {
                        crate::error::report_error(
                            "Lexer",
                            &format!("{}: {}", path.display(), e),
                        )
                    })?;
                    let comp_ast = parser::Parser::new_spanned(tokens).parse().map_err(|e| {
                        crate::error::report_error(
                            "Parser",
                            &format!("{}: {}", path.display(), e),
                        )
                    })?;
                    loaded_paths.insert(canon);
                    component_files.push(path);
                    combined_ast.extend(comp_ast);
                }
            }
        }
    }

    // 2. Discover installed `metos_modules/*.mtr`
    let mod_dir = project_root.join("metos_modules");
    if mod_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&mod_dir) {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("mtr"))
                .collect();
            paths.sort();
            for path in paths {
                let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
                if loaded_paths.contains(&canon) {
                    continue;
                }
                let mod_code = fs::read_to_string(&path).map_err(|e| {
                    crate::error::report_error(
                        "FileSystem",
                        &format!("Could not read module '{}': {}", path.display(), e),
                    )
                })?;
                let tokens = lexer::tokenize_spanned(&mod_code).map_err(|e| {
                    crate::error::report_error("Lexer", &format!("{}: {}", path.display(), e))
                })?;
                let mod_ast = parser::Parser::new_spanned(tokens).parse().map_err(|e| {
                    crate::error::report_error("Parser", &format!("{}: {}", path.display(), e))
                })?;
                for stmt in &mod_ast {
                    if let Statement::FunctionDef {
                        is_pub,
                        name,
                        params,
                        return_type,
                        ..
                    } = stmt
                    {
                        external_fns.insert(
                            name.clone(),
                            FnSignature {
                                is_pub: *is_pub,
                                params: params
                                    .iter()
                                    .map(|p| {
                                        p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Any)
                                    })
                                    .collect(),
                                ret: return_type
                                    .as_ref()
                                    .map(ValueType::from)
                                    .unwrap_or(ValueType::Any),
                            },
                        );
                    }
                }
                loaded_paths.insert(canon);
                combined_ast.extend(mod_ast);
            }
        }
    }

    // 3. Auto-load any embedded `import std/<name>` modules referenced by the entry file or components
    let mut loaded_std: HashSet<String> = HashSet::new();
    let mut std_ast: Vec<Statement> = Vec::new();
    let mut import_targets: Vec<String> = Vec::new();
    for stmt in combined_ast.iter().chain(entry_ast.iter()) {
        if let Statement::Import { target, .. } = stmt {
            import_targets.push(target.clone());
        }
    }
    for target in import_targets {
        if let Some(src) = stdlib::get_std_module(&target) {
            if loaded_std.insert(target.clone()) {
                let tokens = lexer::tokenize_spanned(src).map_err(|e| {
                    crate::error::report_error("StdLib", &format!("{}: {}", target, e))
                })?;
                let ast = parser::Parser::new_spanned(tokens).parse().map_err(|e| {
                    crate::error::report_error("StdLib", &format!("{}: {}", target, e))
                })?;
                std_ast.extend(ast);
            }
        }
    }
    if !std_ast.is_empty() {
        let mut merged = std_ast;
        merged.extend(combined_ast);
        combined_ast = merged;
    }

    // 4. Append entry AST last so its inline rules/power override defaults
    combined_ast.extend(entry_ast);
    config.merge_inline_ast(&combined_ast);

    Ok(LoadedProgram {
        ast: combined_ast,
        external_fns,
        config,
        component_files,
    })
}

/// Validate types, capability security, and custom component-division rules without building.
pub fn check_file(file_path: &str, strict: bool) -> Result<LoadedProgram, String> {
    let prog = load_program(file_path)?;
    rules::enforce_rules(&prog.ast, &prog.config, strict)
        .map_err(|e| crate::error::report_error("RuleEngine", &e))?;
    type_checker::validate_program(&prog.ast, &prog.external_fns)
        .map_err(|e| crate::error::report_error("TypeChecker", &e))?;
    Ok(prog)
}

/// Compile a `.mtr` file or component-divided project directory into a native executable.
pub fn compile_file(
    file_path: &str,
    output_name: Option<&str>,
    strict: bool,
) -> Result<(), String> {
    let prog = check_file(file_path, strict)?;

    let mut gen = codegen::c_backend::CCodeGen::new();
    let generated_c = gen
        .generate(&prog.ast, &prog.config)
        .map_err(|e| crate::error::report_error("CodeGen", &e))?;

    let main_c_path = PathBuf::from("metor_temp_main.c");
    let core_c_path = PathBuf::from("metor_core.c");
    let main_obj_path = PathBuf::from("metor_temp_main.o");
    let core_obj_path = PathBuf::from("metor_core.o");
    let _cleanup = TempCleanup {
        paths: vec![
            main_c_path.clone(),
            core_c_path.clone(),
            main_obj_path.clone(),
            core_obj_path.clone(),
        ],
    };

    fs::write(&main_c_path, generated_c).map_err(|e| {
        crate::error::report_error("CodeGen", &format!("Failed to write generated C: {}", e))
    })?;
    fs::write(&core_c_path, runtime::CORE_C_RUNTIME).map_err(|e| {
        crate::error::report_error("Runtime", &format!("Failed to write metor_core.c: {}", e))
    })?;

    let cc = detect_c_compiler();

    let c1 = Command::new(&cc)
        .args(["-O2", "-c"])
        .arg(&main_c_path)
        .arg("-o")
        .arg(&main_obj_path)
        .status()
        .map_err(|e| {
            crate::error::report_error(
                "Compiler",
                &format!("Failed to launch '{}' for generated code: {}", cc, e),
            )
        })?;
    if !c1.success() {
        return Err(crate::error::report_error(
            "Compiler",
            "Failed to compile generated Metor C code.",
        ));
    }

    let c2 = Command::new(&cc)
        .args(["-O2", "-c"])
        .arg(&core_c_path)
        .arg("-o")
        .arg(&core_obj_path)
        .status()
        .map_err(|e| {
            crate::error::report_error(
                "Compiler",
                &format!("Failed to launch '{}' for metor_core.c: {}", cc, e),
            )
        })?;
    if !c2.success() {
        return Err(crate::error::report_error(
            "Compiler",
            "Failed to compile metor_core.c runtime.",
        ));
    }

    let exe_name = output_name.unwrap_or(if cfg!(target_os = "windows") {
        "app.exe"
    } else {
        "app"
    });
    let mut linker = Command::new(&cc);
    linker
        .arg(&main_obj_path)
        .arg(&core_obj_path)
        .arg("-o")
        .arg(exe_name);
    if cfg!(target_os = "windows") {
        linker.arg("-lws2_32");
    } else {
        linker.arg("-lm");
    }

    let link_status = linker.status().map_err(|e| {
        crate::error::report_error("Linker", &format!("Failed to launch '{}' linker: {}", cc, e))
    })?;
    if !link_status.success() {
        return Err(crate::error::report_error(
            "Linker",
            "Failed to link executable.",
        ));
    }

    Ok(())
}

pub fn detect_c_compiler() -> String {
    for candidate in ["cc", "gcc", "clang"] {
        if Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return candidate.to_string();
        }
    }
    "cc".to_string()
}

/// Compile and run all `test_*()` functions in a `.mtr` file or project directory.
pub fn run_tests(file_path: &str) -> Result<(usize, usize), String> {
    let prog = check_file(file_path, false)?;
    let mut test_fns: Vec<String> = Vec::new();
    for stmt in &prog.ast {
        if let Statement::FunctionDef { name, params, .. } = stmt {
            if name.starts_with("test_") && params.is_empty() {
                test_fns.push(name.clone());
            }
        }
    }
    if test_fns.is_empty() {
        return Err("No 'test_*()' functions found to run.".to_string());
    }

    let mut runner_ast = prog.ast.clone();
    // Append test runner calls as top-level statements inside main()
    let mut gen = codegen::c_backend::CCodeGen::new();
    let mut generated_c = gen
        .generate(&runner_ast, &prog.config)
        .map_err(|e| crate::error::report_error("CodeGen", &e))?;

    // Inject test execution block just before `return 0;` in main()
    let mut block = String::new();
    for tname in &test_fns {
        block.push_str(&format!(
            "    {{ int __before = metor_test_failures(); {}(); if (metor_test_failures() == __before) {{ printf(\"  [PASS] {}\\n\"); }} }}\n",
            tname, tname
        ));
    }
    block.push_str("    if (metor_test_failures() > 0) { fprintf(stderr, \"\\n%d assertion(s) failed.\\n\", metor_test_failures()); return 1; }\n");
    if let Some(pos) = generated_c.rfind("return 0;\n}\n") {
        generated_c.insert_str(pos, &block);
    }
    let _ = &mut runner_ast;

    let main_c_path = PathBuf::from("metor_test_main.c");
    let core_c_path = PathBuf::from("metor_test_core.c");
    let main_obj_path = PathBuf::from("metor_test_main.o");
    let core_obj_path = PathBuf::from("metor_test_core.o");
    let exe_path = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(if cfg!(target_os = "windows") {
            "metor_test_runner.exe"
        } else {
            "metor_test_runner"
        });
    let _cleanup = TempCleanup {
        paths: vec![
            main_c_path.clone(),
            core_c_path.clone(),
            main_obj_path.clone(),
            core_obj_path.clone(),
            exe_path.clone(),
        ],
    };

    fs::write(&main_c_path, generated_c).map_err(|e| e.to_string())?;
    fs::write(&core_c_path, runtime::CORE_C_RUNTIME).map_err(|e| e.to_string())?;

    let cc = detect_c_compiler();
    let ok1 = Command::new(&cc)
        .args(["-O2", "-c"])
        .arg(&main_c_path)
        .arg("-o")
        .arg(&main_obj_path)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    let ok2 = Command::new(&cc)
        .args(["-O2", "-c"])
        .arg(&core_c_path)
        .arg("-o")
        .arg(&core_obj_path)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if !ok1 || !ok2 {
        return Err("Failed to compile test runner.".to_string());
    }

    let mut link = Command::new(&cc);
    link.arg(&main_obj_path)
        .arg(&core_obj_path)
        .arg("-o")
        .arg(&exe_path);
    if cfg!(target_os = "windows") {
        link.arg("-lws2_32");
    } else {
        link.arg("-lm");
    }
    if !link.status().map_err(|e| e.to_string())?.success() {
        return Err("Failed to link test runner.".to_string());
    }

    let status = Command::new(&exe_path).status().map_err(|e| e.to_string())?;
    if status.success() {
        Ok((test_fns.len(), 0))
    } else {
        Ok((0, test_fns.len()))
    }
}
