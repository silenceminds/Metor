// src/compiler/type_checker/mod.rs
use crate::compiler::parser::Statement;
use std::collections::HashMap;

pub fn validate(ast: &[Statement]) -> Result<(), String> {
    let mut env: HashMap<String, bool> = HashMap::new();
    validate_block(ast, &mut env)
}

fn validate_block(ast: &[Statement], env: &mut HashMap<String, bool>) -> Result<(), String> {
    for stmt in ast {
        match stmt {
            Statement::LetDeclaration { is_mutable, name, .. } => { env.insert(name.clone(), *is_mutable); }
            Statement::Assignment { name, .. } => {
                if let Some(is_mut) = env.get(name) {
                    if !is_mut { return Err(format!("Cannot reassign immutable variable '{}'.", name)); }
                } else { return Err(format!("Cannot assign to undeclared variable '{}'.", name)); }
            }
            Statement::If { then_branch, else_branch, .. } => {
                validate_block(then_branch, &mut env.clone())?;
                if let Some(eb) = else_branch { validate_block(eb, &mut env.clone())?; }
            }
            Statement::FunctionDef { args, body, .. } => {
                let mut local_env = env.clone();
                for arg in args { local_env.insert(arg.clone(), false); }
                validate_block(body, &mut local_env)?;
            }
            Statement::Return(_) => {}
            Statement::Print(_) => {}
            Statement::ExpressionStatement(_) => {} // FIX: Standalone functions are safe
        }
    }
    Ok(())
}