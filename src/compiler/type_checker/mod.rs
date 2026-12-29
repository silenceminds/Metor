// src/compiler/type_checker/mod.rs
use crate::compiler::parser::{Expression, Operator, Statement, TypeAnnotation, UnaryOp};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Float,
    String,
    Bool,
    Array,
    Void,
    Any,
}

impl From<&TypeAnnotation> for ValueType {
    fn from(ann: &TypeAnnotation) -> Self {
        match ann {
            TypeAnnotation::Num => ValueType::Float,
            TypeAnnotation::Str => ValueType::String,
            TypeAnnotation::Bool => ValueType::Bool,
            TypeAnnotation::Array => ValueType::Array,
            TypeAnnotation::Void => ValueType::Void,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FnSignature {
    pub is_pub: bool,
    pub params: Vec<ValueType>,
    pub ret: ValueType,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct TypeCheckInfo {
    /// Component name -> (fn name -> FnSignature)
    pub components: HashMap<String, HashMap<String, FnSignature>>,
    /// Global/top-level function signatures
    pub functions: HashMap<String, FnSignature>,
}

#[allow(dead_code)]
pub fn validate(ast: &[Statement]) -> Result<(), String> {
    let externals = HashMap::new();
    validate_with_externals(ast, &externals)
}

/// Validate an AST against built-in runtime functions, components, apps, and external module functions.
#[allow(dead_code)]
pub fn validate_with_externals(
    ast: &[Statement],
    external_fns: &HashMap<String, FnSignature>,
) -> Result<(), String> {
    validate_program(ast, external_fns).map(|_| ())
}

/// Validate a full program (potentially composed of multiple components + app) and return resolved signatures.
pub fn validate_program(
    ast: &[Statement],
    external_fns: &HashMap<String, FnSignature>,
) -> Result<TypeCheckInfo, String> {
    let mut fns = builtin_functions();
    for (name, sig) in external_fns {
        fns.insert(name.clone(), sig.clone());
    }

    let mut components: HashMap<String, HashMap<String, FnSignature>> = HashMap::new();

    // Pass 1: Collect all component & top-level function signatures (so forward refs work!)
    for stmt in ast {
        match stmt {
            Statement::FunctionDef {
                is_pub,
                name,
                params,
                return_type,
                ..
            } => {
                let param_types: Vec<ValueType> = params
                    .iter()
                    .map(|p| p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Any))
                    .collect();
                let ret = return_type
                    .as_ref()
                    .map(ValueType::from)
                    .unwrap_or(ValueType::Any);
                fns.insert(
                    name.clone(),
                    FnSignature {
                        is_pub: *is_pub,
                        params: param_types,
                        ret,
                    },
                );
            }
            Statement::ComponentDecl { name, body, .. } => {
                let comp_fns = components.entry(name.clone()).or_default();
                for inner in body {
                    if let Statement::FunctionDef {
                        is_pub,
                        name: fn_name,
                        params,
                        return_type,
                        ..
                    } = inner
                    {
                        let param_types: Vec<ValueType> = params
                            .iter()
                            .map(|p| p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Any))
                            .collect();
                        let ret = return_type
                            .as_ref()
                            .map(ValueType::from)
                            .unwrap_or(ValueType::Any);
                        comp_fns.insert(
                            fn_name.clone(),
                            FnSignature {
                                is_pub: *is_pub,
                                params: param_types,
                                ret,
                            },
                        );
                    }
                }
            }
            Statement::AppDecl { body, .. } => {
                for inner in body {
                    if let Statement::FunctionDef {
                        is_pub,
                        name: fn_name,
                        params,
                        return_type,
                        ..
                    } = inner
                    {
                        let param_types: Vec<ValueType> = params
                            .iter()
                            .map(|p| p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Any))
                            .collect();
                        let ret = return_type
                            .as_ref()
                            .map(ValueType::from)
                            .unwrap_or(ValueType::Any);
                        fns.insert(
                            fn_name.clone(),
                            FnSignature {
                                is_pub: *is_pub,
                                params: param_types,
                                ret,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }

    // Pass 2: Validate every statement, component body, and app routes/body
    let mut env: HashMap<String, (bool, ValueType)> = HashMap::new();
    for stmt in ast {
        match stmt {
            Statement::ComponentDecl { name, body, .. } => {
                let mut comp_env: HashMap<String, (bool, ValueType)> = HashMap::new();
                validate_block(
                    body,
                    &mut comp_env,
                    &fns,
                    &components,
                    Some(name.as_str()),
                    false,
                    false,
                    ValueType::Any,
                )?;
            }
            Statement::AppDecl { routes, body, .. } => {
                for r in routes {
                    if let Some(comp) = &r.target_component {
                        let comp_map = components.get(comp).ok_or_else(|| {
                            format!(
                                "Route '{} {}' references undefined component '{}'.",
                                r.method, r.path, comp
                            )
                        })?;
                        let sig = comp_map.get(&r.target_fn).ok_or_else(|| {
                            format!(
                                "Route '{} {}' references undefined function '{}.{}'.",
                                r.method, r.path, comp, r.target_fn
                            )
                        })?;
                        if !sig.is_pub {
                            return Err(format!(
                                "Route '{} {}' cannot access private function '{}.{}'. Mark it 'pub fn'.",
                                r.method, r.path, comp, r.target_fn
                            ));
                        }
                    } else if !fns.contains_key(&r.target_fn) {
                        return Err(format!(
                            "Route '{} {}' references undefined handler '{}'.",
                            r.method, r.path, r.target_fn
                        ));
                    }
                }
                let mut app_env = env.clone();
                validate_block(body, &mut app_env, &fns, &components, None, false, false, ValueType::Any)?;
            }
            Statement::Import { .. }
            | Statement::PowerConfig { .. }
            | Statement::RuleDecl { .. }
            | Statement::AllowCap { .. }
            | Statement::DenyCap { .. }
            | Statement::Route(_) => {}
            other => {
                validate_stmt(
                    other,
                    &mut env,
                    &fns,
                    &components,
                    None,
                    false,
                    false,
                    ValueType::Any,
                )?;
            }
        }
    }

    Ok(TypeCheckInfo {
        components,
        functions: fns,
    })
}

pub fn builtin_functions() -> HashMap<String, FnSignature> {
    let mut fns = HashMap::new();
    let reg = |m: &mut HashMap<String, FnSignature>, name: &str, params: Vec<ValueType>, ret: ValueType| {
        m.insert(
            name.to_string(),
            FnSignature {
                is_pub: true,
                params,
                ret,
            },
        );
    };

    // Networking / HTTP server
    reg(&mut fns, "serve", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "send_http", vec![ValueType::String], ValueType::Float);
    reg(
        &mut fns,
        "http_response",
        vec![ValueType::Float, ValueType::String, ValueType::String],
        ValueType::Float,
    );
    reg(&mut fns, "req_method", vec![], ValueType::String);
    reg(&mut fns, "req_path", vec![], ValueType::String);
    reg(&mut fns, "req_body", vec![], ValueType::String);
    reg(&mut fns, "handle_req", vec![], ValueType::Float);

    // JSON & AI Tensor
    reg(
        &mut fns,
        "json_get",
        vec![ValueType::String, ValueType::String],
        ValueType::String,
    );
    reg(
        &mut fns,
        "matmul",
        vec![
            ValueType::Array,
            ValueType::Array,
            ValueType::Float,
            ValueType::Float,
        ],
        ValueType::Array,
    );

    // Power management & efficiency
    reg(&mut fns, "power_mode", vec![], ValueType::String);
    reg(&mut fns, "set_power_mode", vec![ValueType::String], ValueType::Float);
    reg(&mut fns, "power_stats", vec![], ValueType::String);
    reg(&mut fns, "sleep_ms", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "cpu_yield", vec![], ValueType::Float);

    // Security & crypto utilities
    reg(
        &mut fns,
        "secure_eq",
        vec![ValueType::String, ValueType::String],
        ValueType::Bool,
    );
    reg(&mut fns, "escape_html", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "safe_path", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "hash_fnv", vec![ValueType::String], ValueType::Float);
    reg(&mut fns, "env_get", vec![ValueType::String], ValueType::String);

    // String & utility helpers
    reg(&mut fns, "str_len", vec![ValueType::String], ValueType::Float);
    reg(&mut fns, "str_contains", vec![ValueType::String, ValueType::String], ValueType::Bool);
    reg(&mut fns, "str_starts_with", vec![ValueType::String, ValueType::String], ValueType::Bool);
    reg(&mut fns, "str_ends_with", vec![ValueType::String, ValueType::String], ValueType::Bool);
    reg(&mut fns, "str_upper", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "str_lower", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "str_trim", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "str_substr", vec![ValueType::String, ValueType::Float, ValueType::Float], ValueType::String);
    reg(&mut fns, "str_replace", vec![ValueType::String, ValueType::String, ValueType::String], ValueType::String);
    reg(&mut fns, "url_encode", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "num_to_str", vec![ValueType::Float], ValueType::String);
    reg(&mut fns, "arr_len", vec![ValueType::Array], ValueType::Float);
    reg(&mut fns, "arr_push", vec![ValueType::Array, ValueType::Float], ValueType::Array);

    // File system (capability: fs)
    reg(&mut fns, "file_read", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "file_write", vec![ValueType::String, ValueType::String], ValueType::Float);
    reg(&mut fns, "file_append", vec![ValueType::String, ValueType::String], ValueType::Float);
    reg(&mut fns, "file_exists", vec![ValueType::String], ValueType::Bool);

    // Time & clocks
    reg(&mut fns, "now_ms", vec![], ValueType::Float);
    reg(&mut fns, "uptime_ms", vec![], ValueType::Float);
    reg(&mut fns, "timestamp_iso", vec![], ValueType::String);

    // Math
    reg(&mut fns, "math_sqrt", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_abs", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_floor", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_ceil", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_round", vec![ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_pow", vec![ValueType::Float, ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_min", vec![ValueType::Float, ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_max", vec![ValueType::Float, ValueType::Float], ValueType::Float);
    reg(&mut fns, "math_rand", vec![], ValueType::Float);

    // Process & interactive I/O
    reg(&mut fns, "env_set", vec![ValueType::String, ValueType::String], ValueType::Float);
    reg(&mut fns, "input_line", vec![ValueType::String], ValueType::String);
    reg(&mut fns, "exit_code", vec![ValueType::Float], ValueType::Float);

    // Assertions (used by `forge test` and runtime contracts)
    reg(&mut fns, "assert", vec![ValueType::Any, ValueType::String], ValueType::Float);
    reg(&mut fns, "assert_eq", vec![ValueType::Any, ValueType::Any, ValueType::String], ValueType::Float);

    fns
}

fn types_compatible(expected: ValueType, actual: ValueType) -> bool {
    expected == ValueType::Any || actual == ValueType::Any || expected == actual
}

#[allow(clippy::too_many_arguments)]
fn validate_block(
    ast: &[Statement],
    env: &mut HashMap<String, (bool, ValueType)>,
    fns: &HashMap<String, FnSignature>,
    components: &HashMap<String, HashMap<String, FnSignature>>,
    current_component: Option<&str>,
    in_function: bool,
    in_loop: bool,
    expected_ret: ValueType,
) -> Result<(), String> {
    for stmt in ast {
        validate_stmt(
            stmt,
            env,
            fns,
            components,
            current_component,
            in_function,
            in_loop,
            expected_ret,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_stmt(
    stmt: &Statement,
    env: &mut HashMap<String, (bool, ValueType)>,
    fns: &HashMap<String, FnSignature>,
    components: &HashMap<String, HashMap<String, FnSignature>>,
    current_component: Option<&str>,
    in_function: bool,
    in_loop: bool,
    expected_ret: ValueType,
) -> Result<(), String> {
    match stmt {
        Statement::LetDeclaration {
            is_mutable,
            is_const,
            name,
            ty,
            value,
        } => {
            let inferred = infer_expr(value, env, fns, components, current_component)?;
            let final_ty = if let Some(ann) = ty {
                let target = ValueType::from(ann);
                if !types_compatible(target, inferred) {
                    return Err(format!(
                        "Type mismatch declaring '{}': annotated {:?}, got {:?}.",
                        name, target, inferred
                    ));
                }
                target
            } else {
                inferred
            };
            env.insert(name.clone(), (*is_mutable && !*is_const, final_ty));
        }
        Statement::Assignment { name, value } => {
            let val_type = infer_expr(value, env, fns, components, current_component)?;
            if let Some(&(is_mut, prev_type)) = env.get(name) {
                if !is_mut {
                    return Err(format!("Cannot reassign immutable variable '{}'.", name));
                }
                if !types_compatible(prev_type, val_type) {
                    return Err(format!(
                        "Type mismatch assigning to '{}': expected {:?}, got {:?}.",
                        name, prev_type, val_type
                    ));
                }
            } else {
                return Err(format!("Cannot assign to undeclared variable '{}'.", name));
            }
        }
        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let cond_type = infer_expr(condition, env, fns, components, current_component)?;
            if !matches!(cond_type, ValueType::Float | ValueType::Bool | ValueType::Any) {
                return Err(format!(
                    "Condition in 'if' must be numeric or boolean, found {:?}.",
                    cond_type
                ));
            }
            validate_block(
                then_branch,
                &mut env.clone(),
                fns,
                components,
                current_component,
                in_function,
                in_loop,
                expected_ret,
            )?;
            if let Some(eb) = else_branch {
                validate_block(
                    eb,
                    &mut env.clone(),
                    fns,
                    components,
                    current_component,
                    in_function,
                    in_loop,
                    expected_ret,
                )?;
            }
        }
        Statement::While { condition, body } => {
            let cond_type = infer_expr(condition, env, fns, components, current_component)?;
            if !matches!(cond_type, ValueType::Float | ValueType::Bool | ValueType::Any) {
                return Err(format!(
                    "Condition in 'while' must be numeric or boolean, found {:?}.",
                    cond_type
                ));
            }
            validate_block(
                body,
                &mut env.clone(),
                fns,
                components,
                current_component,
                in_function,
                true,
                expected_ret,
            )?;
        }
        Statement::For { var, iterable, body } => {
            let iter_ty = infer_expr(iterable, env, fns, components, current_component)?;
            if !matches!(iter_ty, ValueType::Float | ValueType::Array | ValueType::Any) {
                return Err(format!(
                    "'for' loop iterable must be numeric count or array, found {:?}.",
                    iter_ty
                ));
            }
            let mut loop_env = env.clone();
            loop_env.insert(var.clone(), (false, ValueType::Float));
            validate_block(
                body,
                &mut loop_env,
                fns,
                components,
                current_component,
                in_function,
                true,
                expected_ret,
            )?;
        }
        Statement::Break | Statement::Continue => {
            if !in_loop {
                return Err("'break'/'continue' can only be used inside a loop.".to_string());
            }
        }
        Statement::FunctionDef {
            params,
            return_type,
            body,
            ..
        } => {
            let mut local_env = env.clone();
            for p in params {
                let p_ty = p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Any);
                local_env.insert(p.name.clone(), (false, p_ty));
            }
            let ret_ty = return_type
                .as_ref()
                .map(ValueType::from)
                .unwrap_or(ValueType::Any);
            validate_block(
                body,
                &mut local_env,
                fns,
                components,
                current_component,
                true,
                false,
                ret_ty,
            )?;
        }
        Statement::Return(expr_opt) => {
            if let Some(expr) = expr_opt {
                let ret_type = infer_expr(expr, env, fns, components, current_component)?;
                if in_function && !types_compatible(expected_ret, ret_type) {
                    return Err(format!(
                        "Return type mismatch: expected {:?}, found {:?}.",
                        expected_ret, ret_type
                    ));
                }
            }
        }
        Statement::Print(expr) | Statement::ExpressionStatement(expr) => {
            infer_expr(expr, env, fns, components, current_component)?;
        }
        _ => {}
    }
    Ok(())
}

fn infer_expr(
    expr: &Expression,
    env: &HashMap<String, (bool, ValueType)>,
    fns: &HashMap<String, FnSignature>,
    components: &HashMap<String, HashMap<String, FnSignature>>,
    current_component: Option<&str>,
) -> Result<ValueType, String> {
    match expr {
        Expression::Number(_) => Ok(ValueType::Float),
        Expression::Bool(_) => Ok(ValueType::Bool),
        Expression::StringLiteral(_) => Ok(ValueType::String),
        Expression::Array(elements) => {
            for elem in elements {
                let elem_type = infer_expr(elem, env, fns, components, current_component)?;
                if !matches!(elem_type, ValueType::Float | ValueType::Any) {
                    return Err(format!(
                        "Array elements must be numeric, found {:?}.",
                        elem_type
                    ));
                }
            }
            Ok(ValueType::Array)
        }
        Expression::Index(arr, idx) => {
            let arr_ty = infer_expr(arr, env, fns, components, current_component)?;
            let idx_ty = infer_expr(idx, env, fns, components, current_component)?;
            if !matches!(arr_ty, ValueType::Array | ValueType::Any) {
                return Err(format!("Cannot index into non-array type {:?}.", arr_ty));
            }
            if !matches!(idx_ty, ValueType::Float | ValueType::Any) {
                return Err(format!("Array index must be numeric, found {:?}.", idx_ty));
            }
            Ok(ValueType::Float)
        }
        Expression::Identifier(name) => env
            .get(name)
            .map(|&(_, ty)| ty)
            .ok_or_else(|| format!("Use of undeclared variable '{}'.", name)),
        Expression::Unary(op, inner) => {
            let inner_ty = infer_expr(inner, env, fns, components, current_component)?;
            match op {
                UnaryOp::Negate => {
                    if !matches!(inner_ty, ValueType::Float | ValueType::Any) {
                        return Err(format!("Unary '-' requires numeric operand, found {:?}.", inner_ty));
                    }
                    Ok(ValueType::Float)
                }
                UnaryOp::Not => Ok(ValueType::Bool),
            }
        }
        Expression::BinaryOp(left, op, right) => {
            let l_type = infer_expr(left, env, fns, components, current_component)?;
            let r_type = infer_expr(right, env, fns, components, current_component)?;
            match op {
                Operator::Add => {
                    if l_type == ValueType::String && r_type == ValueType::String {
                        Ok(ValueType::String)
                    } else if l_type == ValueType::String || r_type == ValueType::String {
                        Ok(ValueType::String)
                    } else if types_compatible(ValueType::Float, l_type)
                        && types_compatible(ValueType::Float, r_type)
                    {
                        if l_type == ValueType::Any || r_type == ValueType::Any {
                            Ok(ValueType::Any)
                        } else {
                            Ok(ValueType::Float)
                        }
                    } else {
                        Err(format!(
                            "Binary '+' requires numeric or string operands, found {:?} and {:?}.",
                            l_type, r_type
                        ))
                    }
                }
                Operator::Equal | Operator::NotEqual => Ok(ValueType::Bool),
                Operator::LessThan
                | Operator::LessEqual
                | Operator::GreaterThan
                | Operator::GreaterEqual => {
                    if !types_compatible(ValueType::Float, l_type)
                        || !types_compatible(ValueType::Float, r_type)
                    {
                        return Err(format!(
                            "Comparison requires numeric operands, found {:?} and {:?}.",
                            l_type, r_type
                        ));
                    }
                    Ok(ValueType::Bool)
                }
                Operator::And | Operator::Or => Ok(ValueType::Bool),
                Operator::Subtract | Operator::Multiply | Operator::Divide | Operator::Modulo => {
                    if !types_compatible(ValueType::Float, l_type)
                        || !types_compatible(ValueType::Float, r_type)
                    {
                        return Err(format!(
                            "Binary operation requires numeric operands, found {:?} and {:?}.",
                            l_type, r_type
                        ));
                    }
                    Ok(ValueType::Float)
                }
            }
        }
        Expression::Call(name, args) => {
            // Check component-local private function first
            if let Some(comp_name) = current_component {
                if let Some(comp_map) = components.get(comp_name) {
                    if let Some(sig) = comp_map.get(name) {
                        return check_call_args(name, sig, args, env, fns, components, current_component);
                    }
                }
            }
            let sig = fns
                .get(name)
                .ok_or_else(|| format!("Call to undefined function '{}'.", name))?;
            check_call_args(name, sig, args, env, fns, components, current_component)
        }
        Expression::MemberCall {
            object,
            method,
            args,
        } => {
            let comp_map = components.get(object).ok_or_else(|| {
                format!(
                    "Call to '{}.{}': component '{}' is not defined or imported.",
                    object, method, object
                )
            })?;
            let sig = comp_map.get(method).ok_or_else(|| {
                format!("Component '{}' has no function '{}'.", object, method)
            })?;
            if current_component != Some(object.as_str()) && !sig.is_pub {
                return Err(format!(
                    "Function '{}.{}' is private. Mark it 'pub fn' to call it from outside component '{}'.",
                    object, method, object
                ));
            }
            check_call_args(
                &format!("{}.{}", object, method),
                sig,
                args,
                env,
                fns,
                components,
                current_component,
            )
        }
    }
}

fn check_call_args(
    display_name: &str,
    sig: &FnSignature,
    args: &[Expression],
    env: &HashMap<String, (bool, ValueType)>,
    fns: &HashMap<String, FnSignature>,
    components: &HashMap<String, HashMap<String, FnSignature>>,
    current_component: Option<&str>,
) -> Result<ValueType, String> {
    if args.len() != sig.params.len() {
        return Err(format!(
            "Function '{}' expected {} argument(s), got {}.",
            display_name,
            sig.params.len(),
            args.len()
        ));
    }
    for (idx, (arg, expected)) in args.iter().zip(&sig.params).enumerate() {
        let actual = infer_expr(arg, env, fns, components, current_component)?;
        if !types_compatible(*expected, actual) {
            return Err(format!(
                "Argument {} of '{}' expected {:?}, found {:?}.",
                idx + 1,
                display_name,
                expected,
                actual
            ));
        }
    }
    Ok(sig.ret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::lexer::tokenize;
    use crate::compiler::parser::Parser;

    #[test]
    fn catches_undeclared_variable_read() {
        let tokens = tokenize("print missing_var").unwrap();
        let ast = Parser::new(tokens).parse().unwrap();
        let err = validate(&ast).unwrap_err();
        assert!(err.contains("undeclared variable 'missing_var'"));
    }

    #[test]
    fn catches_string_in_arithmetic() {
        let tokens = tokenize("let s = \"hi\"\nlet y = s - 1").unwrap();
        let ast = Parser::new(tokens).parse().unwrap();
        let err = validate(&ast).unwrap_err();
        assert!(err.contains("numeric operands"));
    }

    #[test]
    fn catches_private_component_call() {
        let src = r#"
component Secret {
    fn hidden() { return 42 }
}
component Caller {
    pub fn run() { return Secret.hidden() }
}
"#;
        let tokens = tokenize(src).unwrap();
        let ast = Parser::new(tokens).parse().unwrap();
        let err = validate(&ast).unwrap_err();
        assert!(err.contains("is private"));
    }

    #[test]
    fn validates_server_example() {
        let src = r#"
fn handle_req() {
    let sample_json = "{\"user\": \"Aditya\"}"
    let username = json_get(sample_json, "user")
    print username
    send_http("HTTP/1.1 200 OK\r\n\r\nok")
}
serve(8080)
"#;
        let tokens = tokenize(src).unwrap();
        let ast = Parser::new(tokens).parse().unwrap();
        validate(&ast).unwrap();
    }
}
