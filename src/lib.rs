// src/lib.rs
//! **Metor 2** Programming Language Library (`v2.0.0`).
//!
//! Embed the Metor 2 lexer, parser, type checker, custom component-division rule engine,
//! hardened power-aware runtime, formatter, and standard library directly in Rust applications.

pub mod cli;
pub mod compiler;
pub mod error;

pub const VERSION: &str = "2.0.0";
pub const LANGUAGE_NAME: &str = "Metor 2";

pub use compiler::{
    check_file, compile_file, detect_c_compiler, load_program, run_tests, LoadedProgram,
};
pub use compiler::formatter::format_source;
pub use compiler::rules::{
    enforce_rules, ArchitectureRules, PowerProfile, ProjectConfig, SecurityPolicy,
};
pub use compiler::stdlib::{get_std_module, list_std_modules};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_22_stdlib_server_room_components_parse_and_typecheck() {
        let modules = list_std_modules();
        assert_eq!(modules.len(), 22);
        let externals = std::collections::HashMap::new();
        for name in modules {
            let src = get_std_module(name).expect("std module should exist");
            let tokens = compiler::lexer::tokenize_spanned(src)
                .unwrap_or_else(|e| panic!("lex failed in {}: {}", name, e));
            let ast = compiler::parser::Parser::new_spanned(tokens)
                .parse()
                .unwrap_or_else(|e| panic!("parse failed in {}: {}", name, e));
            compiler::type_checker::validate_program(&ast, &externals)
                .unwrap_or_else(|e| panic!("typecheck failed in {}: {}", name, e));
        }
    }
}
