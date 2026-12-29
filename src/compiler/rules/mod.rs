// src/compiler/rules/mod.rs
//! Custom Rule Engine, Power Profile, and Security Policy for Metor.
//! Enforces component-divided app architecture, capability sandboxing, and efficiency budgets.

use crate::compiler::parser::{ConfigEntry, ConfigValue, Expression, Statement};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct PowerProfile {
    pub mode: String, // "eco" | "balanced" | "turbo"
    pub max_threads: u32,
    pub idle_sleep_ms: u32,
    pub max_memory_mb: u32,
    pub cpu_budget_pct: u32,
}

impl Default for PowerProfile {
    fn default() -> Self {
        Self {
            mode: "eco".to_string(),
            max_threads: 4,
            idle_sleep_ms: 50,
            max_memory_mb: 128,
            cpu_budget_pct: 65,
        }
    }
}

impl PowerProfile {
    pub fn mode_code(&self) -> i32 {
        match self.mode.to_lowercase().as_str() {
            "eco" | "low" => 0,
            "balanced" | "normal" => 1,
            "turbo" | "high" | "performance" => 2,
            _ => 0,
        }
    }

    pub fn apply_entries(&mut self, entries: &[ConfigEntry]) {
        for e in entries {
            match (e.key.as_str(), &e.value) {
                ("mode", ConfigValue::String(s)) => self.mode = s.to_lowercase(),
                ("max_threads", ConfigValue::Number(n)) => self.max_threads = (*n).max(1.0) as u32,
                ("idle_sleep_ms", ConfigValue::Number(n)) => {
                    self.idle_sleep_ms = (*n).max(0.0) as u32
                }
                ("max_memory_mb", ConfigValue::Number(n)) => {
                    self.max_memory_mb = (*n).max(8.0) as u32
                }
                ("cpu_budget_pct", ConfigValue::Number(n)) => {
                    self.cpu_budget_pct = (*n).clamp(5.0, 100.0) as u32
                }
                _ => {}
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SecurityPolicy {
    pub enforce_capabilities: bool,
    pub security_headers: bool,
    pub rate_limit_per_min: u32,
    pub max_request_bytes: u32,
    pub socket_timeout_ms: u32,
}

impl Default for SecurityPolicy {
    fn default() -> Self {
        Self {
            enforce_capabilities: true,
            security_headers: true,
            rate_limit_per_min: 120,
            max_request_bytes: 65_536,
            socket_timeout_ms: 5_000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArchitectureRules {
    pub require_components: bool,
    pub require_app_format: bool,
    pub max_component_lines: usize,
    pub max_functions_per_component: usize,
    pub forbid_serve_in_component: bool,
    pub max_nesting_depth: usize,
    pub forbid_calls: HashSet<String>,
}

impl Default for ArchitectureRules {
    fn default() -> Self {
        Self {
            require_components: true,
            require_app_format: false,
            max_component_lines: 120,
            max_functions_per_component: 8,
            forbid_serve_in_component: true,
            max_nesting_depth: 5,
            forbid_calls: HashSet::new(),
        }
    }
}

impl ArchitectureRules {
    pub fn apply_entries(&mut self, entries: &[ConfigEntry]) {
        for e in entries {
            match (e.key.as_str(), &e.value) {
                ("require_components", ConfigValue::Bool(b)) => self.require_components = *b,
                ("require_app_format", ConfigValue::Bool(b)) => self.require_app_format = *b,
                ("max_component_lines", ConfigValue::Number(n)) => {
                    self.max_component_lines = (*n).max(1.0) as usize
                }
                ("max_functions_per_component", ConfigValue::Number(n)) => {
                    self.max_functions_per_component = (*n).max(1.0) as usize
                }
                ("forbid_serve_in_component", ConfigValue::Bool(b)) => {
                    self.forbid_serve_in_component = *b
                }
                ("max_nesting_depth", ConfigValue::Number(n)) => {
                    self.max_nesting_depth = (*n).max(1.0) as usize
                }
                ("forbid_call", ConfigValue::List(items))
                | ("forbid_calls", ConfigValue::List(items)) => {
                    for item in items {
                        self.forbid_calls.insert(item.clone());
                    }
                }
                ("forbid_call", ConfigValue::String(s)) => {
                    self.forbid_calls.insert(s.clone());
                }
                _ => {}
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ProjectConfig {
    pub power: PowerProfile,
    pub security: SecurityPolicy,
    pub rules: ArchitectureRules,
}

impl ProjectConfig {
    /// Load configuration from `metos.toml` if present, otherwise return secure eco defaults.
    pub fn load_from_dir(dir: &Path) -> Self {
        let mut cfg = ProjectConfig::default();
        let toml_path = dir.join("metos.toml");
        if !toml_path.exists() {
            return cfg;
        }
        let Ok(content) = fs::read_to_string(&toml_path) else {
            return cfg;
        };

        let mut section = String::new();
        for raw_line in content.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_string();
                continue;
            }
            let Some((k_raw, v_raw)) = line.split_once('=') else {
                continue;
            };
            let key = k_raw.trim();
            let val = v_raw.trim().trim_matches('"');
            match section.as_str() {
                "power" => match key {
                    "mode" => cfg.power.mode = val.to_lowercase(),
                    "max_threads" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.power.max_threads = n.max(1);
                        }
                    }
                    "idle_sleep_ms" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.power.idle_sleep_ms = n;
                        }
                    }
                    "max_memory_mb" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.power.max_memory_mb = n.max(8);
                        }
                    }
                    "cpu_budget_pct" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.power.cpu_budget_pct = n.clamp(5, 100);
                        }
                    }
                    _ => {}
                },
                "security" => match key {
                    "enforce_capabilities" => {
                        cfg.security.enforce_capabilities = val.eq_ignore_ascii_case("true")
                    }
                    "security_headers" => {
                        cfg.security.security_headers = val.eq_ignore_ascii_case("true")
                    }
                    "rate_limit_per_min" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.security.rate_limit_per_min = n;
                        }
                    }
                    "max_request_bytes" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.security.max_request_bytes = n.max(1024);
                        }
                    }
                    "socket_timeout_ms" => {
                        if let Ok(n) = val.parse::<u32>() {
                            cfg.security.socket_timeout_ms = n.max(100);
                        }
                    }
                    _ => {}
                },
                "rules" => match key {
                    "require_components" => {
                        cfg.rules.require_components = val.eq_ignore_ascii_case("true")
                    }
                    "require_app_format" => {
                        cfg.rules.require_app_format = val.eq_ignore_ascii_case("true")
                    }
                    "max_component_lines" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.rules.max_component_lines = n.max(1);
                        }
                    }
                    "max_functions_per_component" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.rules.max_functions_per_component = n.max(1);
                        }
                    }
                    "forbid_serve_in_component" => {
                        cfg.rules.forbid_serve_in_component = val.eq_ignore_ascii_case("true")
                    }
                    "max_nesting_depth" => {
                        if let Ok(n) = val.parse::<usize>() {
                            cfg.rules.max_nesting_depth = n.max(1);
                        }
                    }
                    "forbid_calls" => {
                        let inner = v_raw.trim().trim_start_matches('[').trim_end_matches(']');
                        for item in inner.split(',') {
                            let name = item.trim().trim_matches('"').trim_matches('\'');
                            if !name.is_empty() {
                                cfg.rules.forbid_calls.insert(name.to_string());
                            }
                        }
                    }
                    _ => {}
                },
                "package" if key == "format" && val == "app" => {
                    cfg.rules.require_app_format = true;
                    cfg.rules.require_components = true;
                }
                _ => {}
            }
        }
        cfg
    }

    /// Merge inline `power { ... }` and `rule ... { ... }` blocks from parsed ASTs.
    pub fn merge_inline_ast(&mut self, stmts: &[Statement]) {
        for stmt in stmts {
            match stmt {
                Statement::PowerConfig { entries, .. } => self.power.apply_entries(entries),
                Statement::RuleDecl { entries, .. } => self.rules.apply_entries(entries),
                Statement::AppDecl { body, .. } => self.merge_inline_ast(body),
                _ => {}
            }
        }
    }
}

/// Capability required by built-in runtime functions.
pub fn required_capability(fn_name: &str) -> Option<&'static str> {
    match fn_name {
        "serve" | "send_http" | "http_response" | "req_method" | "req_path" | "req_body" => {
            Some("net")
        }
        "file_read" | "file_write" | "file_append" | "file_exists" => Some("fs"),
        "input_line" | "exit_code" => Some("io"),
        "json_get" => Some("json"),
        "matmul" => Some("tensor"),
        "env_get" | "env_set" => Some("env"),
        "secure_eq" | "hash_fnv" | "escape_html" | "safe_path" => Some("crypto"),
        "power_mode" | "set_power_mode" | "power_stats" | "sleep_ms" | "cpu_yield" => {
            Some("power")
        }
        _ => None,
    }
}

/// Enforce all component-division, custom rule, and capability-security invariants.
pub fn enforce_rules(
    asts: &[Statement],
    cfg: &ProjectConfig,
    strict_mode: bool,
) -> Result<(), String> {
    let mut violations = Vec::new();
    let mut component_count = 0usize;
    let mut app_count = 0usize;
    let mut has_top_level_serve = false;
    let mut seen_components: HashMap<String, usize> = HashMap::new();

    for stmt in asts {
        match stmt {
            Statement::ComponentDecl {
                name,
                capabilities,
                denied,
                body,
                span,
                end_line,
            } => {
                component_count += 1;
                if let Some(prev_line) = seen_components.insert(name.clone(), span.line) {
                    violations.push(format!(
                        "[Rule:DuplicateComponent] Component '{}' is declared more than once (lines {} and {}).",
                        name, prev_line, span.line
                    ));
                }

                // 1. Enforce component size limit to keep pieces modular
                let line_count = end_line.saturating_sub(span.line).saturating_add(1);
                if line_count > cfg.rules.max_component_lines {
                    violations.push(format!(
                        "[Rule:MaxComponentLines] Component '{}' is {} lines (max {}). Divide it into smaller components.",
                        name, line_count, cfg.rules.max_component_lines
                    ));
                }

                // 2. Enforce max functions per component
                let fn_count = body
                    .iter()
                    .filter(|s| matches!(s, Statement::FunctionDef { .. }))
                    .count();
                if fn_count > cfg.rules.max_functions_per_component {
                    violations.push(format!(
                        "[Rule:MaxFunctions] Component '{}' has {} functions (max {}). Split responsibilities into separate component files.",
                        name, fn_count, cfg.rules.max_functions_per_component
                    ));
                }

                // 3. Check capabilities, denied caps, direct serve, forbidden calls, and nesting depth
                let cap_set: HashSet<&str> = capabilities.iter().map(|s| s.as_str()).collect();
                let deny_set: HashSet<&str> = denied.iter().map(|s| s.as_str()).collect();
                check_statements_rules(
                    body,
                    Some(name),
                    &cap_set,
                    &deny_set,
                    !capabilities.is_empty(),
                    cfg,
                    0,
                    &mut violations,
                );
            }
            Statement::AppDecl {
                name,
                capabilities,
                denied,
                body,
                ..
            } => {
                app_count += 1;
                let cap_set: HashSet<&str> = capabilities.iter().map(|s| s.as_str()).collect();
                let deny_set: HashSet<&str> = denied.iter().map(|s| s.as_str()).collect();
                check_statements_rules(
                    body,
                    Some(&format!("app {}", name)),
                    &cap_set,
                    &deny_set,
                    false, // apps can orchestrate unless explicitly denied
                    cfg,
                    0,
                    &mut violations,
                );
            }
            other => {
                if stmt_contains_call(other, "serve") {
                    has_top_level_serve = true;
                }
                check_statement_forbidden_and_nesting(other, "top-level", cfg, 0, &mut violations);
            }
        }
    }

    // 4. Enforce app format & component division rules
    if (cfg.rules.require_app_format || strict_mode) && app_count == 0 {
        if has_top_level_serve || strict_mode {
            violations.push(
                "[Rule:RequireAppFormat] Server/project code must be wrapped in an 'app <Name> { ... }' block."
                    .to_string(),
            );
        }
    }

    if (cfg.rules.require_components || strict_mode)
        && (app_count > 0 || (strict_mode && has_top_level_serve))
        && component_count == 0
    {
        violations.push(
            "[Rule:RequireComponents] Monolithic app rejected: divide logic into at least one 'component <Name> { ... }' piece (or add files under src/components/)."
                .to_string(),
        );
    }

    // 5. Detect circular dependencies between components (A calls B and B calls A)
    let mut deps: HashMap<String, HashSet<String>> = HashMap::new();
    for stmt in asts {
        if let Statement::ComponentDecl { name, body, .. } = stmt {
            let mut called = HashSet::new();
            for s in body {
                collect_component_deps(s, &mut called);
            }
            called.remove(name);
            deps.insert(name.clone(), called);
        }
    }
    let mut visited = HashSet::new();
    let mut on_stack = HashSet::new();
    for comp in deps.keys() {
        if has_cycle(comp, &deps, &mut visited, &mut on_stack) {
            violations.push(format!(
                "[Rule:CircularComponentDep] Circular dependency detected involving component '{}'. Extract shared logic into a third component.",
                comp
            ));
            break;
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations.join("\n"))
    }
}

fn collect_component_deps(stmt: &Statement, out: &mut HashSet<String>) {
    match stmt {
        Statement::LetDeclaration { value, .. }
        | Statement::Assignment { value, .. }
        | Statement::Print(value)
        | Statement::ExpressionStatement(value) => collect_expr_component_deps(value, out),
        Statement::Return(Some(value)) => collect_expr_component_deps(value, out),
        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_expr_component_deps(condition, out);
            for s in then_branch {
                collect_component_deps(s, out);
            }
            if let Some(eb) = else_branch {
                for s in eb {
                    collect_component_deps(s, out);
                }
            }
        }
        Statement::While { condition, body } => {
            collect_expr_component_deps(condition, out);
            for s in body {
                collect_component_deps(s, out);
            }
        }
        Statement::For { iterable, body, .. } => {
            collect_expr_component_deps(iterable, out);
            for s in body {
                collect_component_deps(s, out);
            }
        }
        Statement::FunctionDef { body, .. } => {
            for s in body {
                collect_component_deps(s, out);
            }
        }
        _ => {}
    }
}

fn collect_expr_component_deps(expr: &Expression, out: &mut HashSet<String>) {
    match expr {
        Expression::MemberCall { object, args, .. } => {
            out.insert(object.clone());
            for a in args {
                collect_expr_component_deps(a, out);
            }
        }
        Expression::Call(_, args) => {
            for a in args {
                collect_expr_component_deps(a, out);
            }
        }
        Expression::BinaryOp(l, _, r) => {
            collect_expr_component_deps(l, out);
            collect_expr_component_deps(r, out);
        }
        Expression::Unary(_, inner) => collect_expr_component_deps(inner, out),
        Expression::Index(a, i) => {
            collect_expr_component_deps(a, out);
            collect_expr_component_deps(i, out);
        }
        Expression::Array(items) => {
            for i in items {
                collect_expr_component_deps(i, out);
            }
        }
        _ => {}
    }
}

fn has_cycle(
    node: &str,
    graph: &HashMap<String, HashSet<String>>,
    visited: &mut HashSet<String>,
    on_stack: &mut HashSet<String>,
) -> bool {
    if on_stack.contains(node) {
        return true;
    }
    if visited.contains(node) {
        return false;
    }
    visited.insert(node.to_string());
    on_stack.insert(node.to_string());
    if let Some(neighbors) = graph.get(node) {
        for next in neighbors {
            if has_cycle(next, graph, visited, on_stack) {
                return true;
            }
        }
    }
    on_stack.remove(node);
    false
}

#[allow(clippy::too_many_arguments)]
fn check_statements_rules(
    stmts: &[Statement],
    owner: Option<&str>,
    caps: &HashSet<&str>,
    denied: &HashSet<&str>,
    caps_explicit: bool,
    cfg: &ProjectConfig,
    depth: usize,
    violations: &mut Vec<String>,
) {
    let is_component = owner.is_some_and(|o| !o.starts_with("app "));
    let owner_label = owner.unwrap_or("module");

    for stmt in stmts {
        if depth + 1 > cfg.rules.max_nesting_depth
            && matches!(
                stmt,
                Statement::If { .. } | Statement::While { .. } | Statement::For { .. }
            )
        {
            violations.push(format!(
                "[Rule:MaxNestingDepth] In '{}': nesting depth exceeds max {} — extract a helper function or component.",
                owner_label, cfg.rules.max_nesting_depth
            ));
        }

        // Check calls in expressions
        visit_stmt_calls(stmt, &mut |fn_name| {
            if cfg.rules.forbid_calls.contains(fn_name) {
                violations.push(format!(
                    "[Rule:ForbidCall] Call to '{}' is forbidden in '{}'.",
                    fn_name, owner_label
                ));
            }
            if is_component && cfg.rules.forbid_serve_in_component && fn_name == "serve" {
                violations.push(format!(
                    "[Rule:NoServeInComponent] Component '{}' cannot call 'serve()' directly. Export a handler and wire it in 'app {{ route ... }}'.",
                    owner_label
                ));
            }
            if cfg.security.enforce_capabilities {
                if let Some(req_cap) = required_capability(fn_name) {
                    if denied.contains(req_cap) {
                        violations.push(format!(
                            "[Security:CapabilityDenied] '{}' calls '{}', which requires '{}' — explicitly denied.",
                            owner_label, fn_name, req_cap
                        ));
                    } else if is_component && caps_explicit && !caps.contains(req_cap) {
                        violations.push(format!(
                            "[Security:MissingCapability] Component '{}' calls '{}' which requires capability '{}'. Add '[{}]' or 'allow {}'.",
                            owner_label, fn_name, req_cap, req_cap, req_cap
                        ));
                    }
                }
            }
        });

        match stmt {
            Statement::If {
                then_branch,
                else_branch,
                ..
            } => {
                check_statements_rules(
                    then_branch,
                    owner,
                    caps,
                    denied,
                    caps_explicit,
                    cfg,
                    depth + 1,
                    violations,
                );
                if let Some(eb) = else_branch {
                    check_statements_rules(
                        eb,
                        owner,
                        caps,
                        denied,
                        caps_explicit,
                        cfg,
                        depth + 1,
                        violations,
                    );
                }
            }
            Statement::While { body, .. } | Statement::For { body, .. } => {
                check_statements_rules(
                    body,
                    owner,
                    caps,
                    denied,
                    caps_explicit,
                    cfg,
                    depth + 1,
                    violations,
                );
            }
            Statement::FunctionDef { body, .. } => {
                check_statements_rules(
                    body,
                    owner,
                    caps,
                    denied,
                    caps_explicit,
                    cfg,
                    0,
                    violations,
                );
            }
            _ => {}
        }
    }
}

fn check_statement_forbidden_and_nesting(
    stmt: &Statement,
    owner: &str,
    cfg: &ProjectConfig,
    depth: usize,
    violations: &mut Vec<String>,
) {
    visit_stmt_calls(stmt, &mut |fn_name| {
        if cfg.rules.forbid_calls.contains(fn_name) {
            violations.push(format!(
                "[Rule:ForbidCall] Call to '{}' is forbidden in '{}'.",
                fn_name, owner
            ));
        }
    });
    match stmt {
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => {
            if depth + 1 > cfg.rules.max_nesting_depth {
                violations.push(format!(
                    "[Rule:MaxNestingDepth] In '{}': nesting depth exceeds max {}.",
                    owner, cfg.rules.max_nesting_depth
                ));
            }
            for s in then_branch {
                check_statement_forbidden_and_nesting(s, owner, cfg, depth + 1, violations);
            }
            if let Some(eb) = else_branch {
                for s in eb {
                    check_statement_forbidden_and_nesting(s, owner, cfg, depth + 1, violations);
                }
            }
        }
        Statement::While { body, .. } | Statement::For { body, .. } => {
            if depth + 1 > cfg.rules.max_nesting_depth {
                violations.push(format!(
                    "[Rule:MaxNestingDepth] In '{}': nesting depth exceeds max {}.",
                    owner, cfg.rules.max_nesting_depth
                ));
            }
            for s in body {
                check_statement_forbidden_and_nesting(s, owner, cfg, depth + 1, violations);
            }
        }
        Statement::FunctionDef { body, .. } => {
            for s in body {
                check_statement_forbidden_and_nesting(s, owner, cfg, 0, violations);
            }
        }
        _ => {}
    }
}

fn stmt_contains_call(stmt: &Statement, target: &str) -> bool {
    let mut found = false;
    visit_stmt_calls(stmt, &mut |name| {
        if name == target {
            found = true;
        }
    });
    found
}

fn visit_stmt_calls<F: FnMut(&str)>(stmt: &Statement, f: &mut F) {
    match stmt {
        Statement::LetDeclaration { value, .. }
        | Statement::Assignment { value, .. }
        | Statement::Print(value)
        | Statement::ExpressionStatement(value) => visit_expr_calls(value, f),
        Statement::Return(Some(value)) => visit_expr_calls(value, f),
        Statement::If { condition, .. } | Statement::While { condition, .. } => {
            visit_expr_calls(condition, f)
        }
        Statement::For { iterable, .. } => visit_expr_calls(iterable, f),
        _ => {}
    }
}

fn visit_expr_calls<F: FnMut(&str)>(expr: &Expression, f: &mut F) {
    match expr {
        Expression::Call(name, args) => {
            f(name);
            for a in args {
                visit_expr_calls(a, f);
            }
        }
        Expression::MemberCall { args, .. } => {
            for a in args {
                visit_expr_calls(a, f);
            }
        }
        Expression::BinaryOp(l, _, r) => {
            visit_expr_calls(l, f);
            visit_expr_calls(r, f);
        }
        Expression::Unary(_, inner) => visit_expr_calls(inner, f),
        Expression::Index(arr, idx) => {
            visit_expr_calls(arr, f);
            visit_expr_calls(idx, f);
        }
        Expression::Array(items) => {
            for i in items {
                visit_expr_calls(i, f);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::lexer::tokenize_spanned;
    use crate::compiler::parser::Parser;

    #[test]
    fn rejects_monolithic_app_without_components() {
        let src = r#"
app Solo {
    pub fn start() {
        serve(8080)
    }
}
"#;
        let tokens = tokenize_spanned(src).unwrap();
        let ast = Parser::new_spanned(tokens).parse().unwrap();
        let cfg = ProjectConfig::default();
        let err = enforce_rules(&ast, &cfg, false).unwrap_err();
        assert!(err.contains("RequireComponents"));
    }

    #[test]
    fn rejects_serve_inside_component() {
        let src = r#"
component Bad [net] {
    pub fn run() {
        serve(8080)
    }
}
"#;
        let tokens = tokenize_spanned(src).unwrap();
        let ast = Parser::new_spanned(tokens).parse().unwrap();
        let cfg = ProjectConfig::default();
        let err = enforce_rules(&ast, &cfg, false).unwrap_err();
        assert!(err.contains("NoServeInComponent"));
    }

    #[test]
    fn rejects_missing_capability_in_component() {
        let src = r#"
component Reader [json] {
    pub fn read_secret() {
        return env_get("SECRET")
    }
}
"#;
        let tokens = tokenize_spanned(src).unwrap();
        let ast = Parser::new_spanned(tokens).parse().unwrap();
        let cfg = ProjectConfig::default();
        let err = enforce_rules(&ast, &cfg, false).unwrap_err();
        assert!(err.contains("MissingCapability"));
    }

    #[test]
    fn rejects_circular_component_dependency() {
        let src = r#"
component A {
    pub fn go() { return B.back() }
}
component B {
    pub fn back() { return A.go() }
}
"#;
        let tokens = tokenize_spanned(src).unwrap();
        let ast = Parser::new_spanned(tokens).parse().unwrap();
        let cfg = ProjectConfig::default();
        let err = enforce_rules(&ast, &cfg, false).unwrap_err();
        assert!(err.contains("CircularComponentDep"));
    }
}
