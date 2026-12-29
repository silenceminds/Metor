// src/compiler/codegen/c_backend.rs
//! Zero-dependency native C code generator for Metor.
//! Supports components, app route dispatch, power profiles, security policies,
//! typed functions, strings, bools, arrays, loops, and legacy standalone scripts.

use crate::compiler::parser::{Expression, Operator, RouteDecl, Statement, UnaryOp};
use crate::compiler::rules::ProjectConfig;
use crate::compiler::type_checker::ValueType;
use std::collections::HashMap;
use std::fmt::Write;

pub struct CCodeGen {
    out: String,
    indent: usize,
    /// Map of variable name -> inferred C-level ValueType in current scope
    var_types: HashMap<String, ValueType>,
    /// Map of component name -> (fn name -> return type)
    comp_ret_types: HashMap<String, HashMap<String, ValueType>>,
    /// Global/top-level fn name -> return type
    fn_ret_types: HashMap<String, ValueType>,
    current_component: Option<String>,
    tmp_counter: usize,
}

impl CCodeGen {
    pub fn new() -> Self {
        Self {
            out: String::new(),
            indent: 0,
            var_types: HashMap::new(),
            comp_ret_types: HashMap::new(),
            fn_ret_types: HashMap::new(),
            current_component: None,
            tmp_counter: 0,
        }
    }

    fn next_tmp(&mut self) -> usize {
        self.tmp_counter += 1;
        self.tmp_counter
    }

    fn emit_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push_str("    ");
        }
    }

    fn c_type(ty: ValueType) -> &'static str {
        match ty {
            ValueType::String => "const char*",
            ValueType::Bool => "int",
            ValueType::Array => "MetorArray",
            ValueType::Void => "void",
            ValueType::Float | ValueType::Any => "double",
        }
    }

    fn escape_c_string(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\0' => out.push_str("\\0"),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    }

    fn mangle_comp_fn(comp: &str, name: &str) -> String {
        format!("__mtr_{}_{}", comp, name)
    }

    fn builtin_ret_type(name: &str) -> Option<ValueType> {
        match name {
            "json_get" | "req_method" | "req_path" | "req_body" | "power_mode"
            | "power_stats" | "escape_html" | "safe_path" | "env_get" | "num_to_str"
            | "file_read" | "timestamp_iso" | "str_upper" | "str_lower" | "str_trim"
            | "str_substr" | "str_replace" | "url_encode" | "input_line" => {
                Some(ValueType::String)
            }
            "secure_eq" | "file_exists" | "str_contains" | "str_starts_with" | "str_ends_with" => {
                Some(ValueType::Bool)
            }
            "matmul" | "arr_push" => Some(ValueType::Array),
            "serve" | "send_http" | "http_response" | "set_power_mode" | "sleep_ms"
            | "cpu_yield" | "hash_fnv" | "str_len" | "arr_len" | "handle_req"
            | "file_write" | "file_append" | "now_ms" | "uptime_ms" | "math_sqrt"
            | "math_abs" | "math_floor" | "math_ceil" | "math_round" | "math_pow"
            | "math_min" | "math_max" | "math_rand" | "env_set" | "exit_code"
            | "assert" | "assert_eq" => Some(ValueType::Float),
            _ => None,
        }
    }

    fn infer_fn_return_type(&self, body: &[Statement], explicit: Option<ValueType>) -> ValueType {
        if let Some(t) = explicit {
            if t != ValueType::Any {
                return t;
            }
        }
        for stmt in body {
            if let Statement::Return(Some(expr)) = stmt {
                let ty = self.expr_type(expr);
                if ty != ValueType::Any {
                    return ty;
                }
            }
        }
        ValueType::Float
    }

    fn expr_type(&self, expr: &Expression) -> ValueType {
        match expr {
            Expression::Number(_) => ValueType::Float,
            Expression::Bool(_) => ValueType::Bool,
            Expression::StringLiteral(_) => ValueType::String,
            Expression::Array(_) => ValueType::Array,
            Expression::Index(_, _) => ValueType::Float,
            Expression::Identifier(name) => {
                self.var_types.get(name).copied().unwrap_or(ValueType::Float)
            }
            Expression::Unary(UnaryOp::Negate, _) => ValueType::Float,
            Expression::Unary(UnaryOp::Not, _) => ValueType::Bool,
            Expression::BinaryOp(l, op, r) => match op {
                Operator::Add => {
                    if self.expr_type(l) == ValueType::String
                        || self.expr_type(r) == ValueType::String
                    {
                        ValueType::String
                    } else {
                        ValueType::Float
                    }
                }
                Operator::Equal
                | Operator::NotEqual
                | Operator::LessThan
                | Operator::LessEqual
                | Operator::GreaterThan
                | Operator::GreaterEqual
                | Operator::And
                | Operator::Or => ValueType::Bool,
                Operator::Subtract | Operator::Multiply | Operator::Divide | Operator::Modulo => {
                    ValueType::Float
                }
            },
            Expression::Call(name, _) => {
                if let Some(comp) = &self.current_component {
                    if let Some(ret) = self.comp_ret_types.get(comp).and_then(|m| m.get(name)) {
                        return *ret;
                    }
                }
                self.fn_ret_types
                    .get(name)
                    .copied()
                    .or_else(|| Self::builtin_ret_type(name))
                    .unwrap_or(ValueType::Float)
            }
            Expression::MemberCall { object, method, .. } => self
                .comp_ret_types
                .get(object)
                .and_then(|m| m.get(method))
                .copied()
                .unwrap_or(ValueType::Float),
        }
    }

    pub fn generate(&mut self, ast: &[Statement], cfg: &ProjectConfig) -> Result<String, String> {
        self.out.push_str("/* Generated by Metor 2 Compiler v2.0.0 */\n");
        self.out.push_str("#include <stdio.h>\n");
        self.out.push_str("#include <stdlib.h>\n");
        self.out.push_str("#include <string.h>\n");
        self.out.push_str("#include <math.h>\n\n");
        self.out.push_str(
            r#"typedef struct { double* data; size_t len; } MetorArray;
extern void metor_init_power(int mode, unsigned int idle_sleep_ms, unsigned int max_threads, unsigned int max_memory_mb, unsigned int cpu_budget_pct);
extern void metor_init_security(int security_headers, unsigned int rate_limit_per_min, unsigned int max_request_bytes, unsigned int socket_timeout_ms);
extern double metor_div(double a, double b);
extern double metor_mod(double a, double b);
extern MetorArray metor_arr_make(const double* elems, size_t len);
extern double metor_arr_get(MetorArray arr, double idx_f);
extern double arr_len(MetorArray arr);
extern const char* metor_str_concat(const char* a, const char* b);
extern int metor_str_eq(const char* a, const char* b);
extern double str_len(const char* s);
extern const char* num_to_str(double n);
extern const char* power_mode(void);
extern double set_power_mode(const char* mode);
extern const char* power_stats(void);
extern double sleep_ms(double ms);
extern double cpu_yield(void);
extern int secure_eq(const char* a, const char* b);
extern double hash_fnv(const char* s);
extern const char* escape_html(const char* input);
extern const char* safe_path(const char* p);
extern const char* env_get(const char* key);
extern double env_set(const char* key, const char* val);
extern double metor_assert(int cond, const char* msg);
extern double metor_assert_eq_num(double a, double b, const char* msg);
extern double metor_assert_eq_str(const char* a, const char* b, const char* msg);
extern int metor_test_failures(void);
extern const char* file_read(const char* raw_path);
extern double file_write(const char* raw_path, const char* content);
extern double file_append(const char* raw_path, const char* content);
extern int file_exists(const char* raw_path);
extern double now_ms(void);
extern double uptime_ms(void);
extern const char* timestamp_iso(void);
extern double math_sqrt(double x);
extern double math_abs(double x);
extern double math_floor(double x);
extern double math_ceil(double x);
extern double math_round(double x);
extern double math_pow(double a, double b);
extern double math_min(double a, double b);
extern double math_max(double a, double b);
extern double math_rand(void);
extern int str_contains(const char* s, const char* sub);
extern int str_starts_with(const char* s, const char* prefix);
extern int str_ends_with(const char* s, const char* suffix);
extern const char* str_upper(const char* s);
extern const char* str_lower(const char* s);
extern const char* str_trim(const char* s);
extern const char* str_substr(const char* s, double start_f, double len_f);
extern const char* str_replace(const char* s, const char* from, const char* to);
extern const char* url_encode(const char* s);
extern const char* input_line(const char* prompt);
extern double exit_code(double code);
extern MetorArray arr_push(MetorArray arr, double val);
extern MetorArray matmul(MetorArray A, MetorArray B, double rows_f, double cols_f);
extern const char* json_get(const char* json, const char* key);
extern const char* req_method(void);
extern const char* req_path(void);
extern const char* req_body(void);
extern double send_http(const char* response);
extern double http_response(double status_f, const char* content_type, const char* body);
extern double serve(double port_float);

"#,
        );

        // Pass 1: Collect signatures & emit forward declarations
        let mut all_routes: Vec<RouteDecl> = Vec::new();
        let mut app_start_fn: Option<String> = None;
        let mut top_level_stmts: Vec<&Statement> = Vec::new();
        let mut comp_defs: Vec<(&str, &[Statement])> = Vec::new();
        let mut top_fns: Vec<&Statement> = Vec::new();

        for stmt in ast {
            match stmt {
                Statement::ComponentDecl { name, body, .. } => {
                    comp_defs.push((name.as_str(), body.as_slice()));
                    let mut collected = Vec::new();
                    for inner in body {
                        if let Statement::FunctionDef {
                            name: fn_name,
                            return_type,
                            body: fn_body,
                            ..
                        } = inner
                        {
                            let explicit = return_type.as_ref().map(ValueType::from);
                            let ret = self.infer_fn_return_type(fn_body, explicit);
                            collected.push((fn_name.clone(), ret));
                        }
                    }
                    let comp_map = self.comp_ret_types.entry(name.clone()).or_default();
                    for (fn_name, ret) in collected {
                        comp_map.insert(fn_name, ret);
                    }
                }
                Statement::AppDecl { routes, body, .. } => {
                    all_routes.extend(routes.clone());
                    for inner in body {
                        if let Statement::FunctionDef {
                            name: fn_name,
                            return_type,
                            body: fn_body,
                            ..
                        } = inner
                        {
                            if fn_name == "start" {
                                app_start_fn = Some(fn_name.clone());
                            }
                            let explicit = return_type.as_ref().map(ValueType::from);
                            let ret = self.infer_fn_return_type(fn_body, explicit);
                            self.fn_ret_types.insert(fn_name.clone(), ret);
                            top_fns.push(inner);
                        } else if !matches!(
                            inner,
                            Statement::PowerConfig { .. }
                                | Statement::RuleDecl { .. }
                                | Statement::AllowCap { .. }
                                | Statement::DenyCap { .. }
                        ) {
                            top_level_stmts.push(inner);
                        }
                    }
                }
                Statement::FunctionDef {
                    name: fn_name,
                    return_type,
                    body: fn_body,
                    ..
                } => {
                    let explicit = return_type.as_ref().map(ValueType::from);
                    let ret = self.infer_fn_return_type(fn_body, explicit);
                    self.fn_ret_types.insert(fn_name.clone(), ret);
                    top_fns.push(stmt);
                }
                Statement::Import { .. }
                | Statement::PowerConfig { .. }
                | Statement::RuleDecl { .. }
                | Statement::AllowCap { .. }
                | Statement::DenyCap { .. } => {}
                Statement::Route(r) => all_routes.push(r.clone()),
                other => top_level_stmts.push(other),
            }
        }

        // Emit forward declarations for component functions
        for (comp_name, body) in &comp_defs {
            for inner in *body {
                if let Statement::FunctionDef {
                    name: fn_name,
                    params,
                    ..
                } = inner
                {
                    let ret = self
                        .comp_ret_types
                        .get(*comp_name)
                        .and_then(|m| m.get(fn_name))
                        .copied()
                        .unwrap_or(ValueType::Float);
                    let c_params = Self::format_params(params);
                    let _ = writeln!(
                        self.out,
                        "{} {}({});",
                        Self::c_type(ret),
                        Self::mangle_comp_fn(comp_name, fn_name),
                        c_params
                    );
                }
            }
        }

        // Emit forward declarations for top-level/app functions
        for stmt in &top_fns {
            if let Statement::FunctionDef {
                name: fn_name,
                params,
                ..
            } = stmt
            {
                let ret = self
                    .fn_ret_types
                    .get(fn_name)
                    .copied()
                    .unwrap_or(ValueType::Float);
                let c_params = Self::format_params(params);
                let _ = writeln!(self.out, "{} {}({});", Self::c_type(ret), fn_name, c_params);
            }
        }
        self.out.push('\n');

        // Pass 2: Emit component definitions
        for (comp_name, body) in &comp_defs {
            self.current_component = Some((*comp_name).to_string());
            let _ = writeln!(self.out, "/* Component: {} */", comp_name);
            for inner in *body {
                if let Statement::FunctionDef {
                    name: fn_name,
                    params,
                    body: fn_body,
                    ..
                } = inner
                {
                    let ret = self
                        .comp_ret_types
                        .get(*comp_name)
                        .and_then(|m| m.get(fn_name))
                        .copied()
                        .unwrap_or(ValueType::Float);
                    self.emit_function(
                        &Self::mangle_comp_fn(comp_name, fn_name),
                        params,
                        ret,
                        fn_body,
                    )?;
                }
            }
            self.current_component = None;
        }

        // Pass 3: Emit top-level/app functions
        for stmt in &top_fns {
            if let Statement::FunctionDef {
                name: fn_name,
                params,
                body: fn_body,
                ..
            } = stmt
            {
                let ret = self
                    .fn_ret_types
                    .get(fn_name)
                    .copied()
                    .unwrap_or(ValueType::Float);
                self.emit_function(fn_name, params, ret, fn_body)?;
            }
        }

        // Pass 4: If routes are defined and no explicit handle_req() exists, generate handle_req()
        let has_handle_req = top_fns
            .iter()
            .any(|s| matches!(s, Statement::FunctionDef { name, .. } if name == "handle_req"));
        if !all_routes.is_empty() && !has_handle_req {
            self.emit_route_dispatcher(&all_routes);
        }

        // Pass 5: Emit main() initializing power & security before running statements
        self.out.push_str("int main(void) {\n");
        self.indent = 1;
        self.emit_indent();
        let _ = writeln!(
            self.out,
            "metor_init_power({}, {}, {}, {}, {});",
            cfg.power.mode_code(),
            cfg.power.idle_sleep_ms,
            cfg.power.max_threads,
            cfg.power.max_memory_mb,
            cfg.power.cpu_budget_pct
        );
        self.emit_indent();
        let _ = writeln!(
            self.out,
            "metor_init_security({}, {}, {}, {});",
            if cfg.security.security_headers { 1 } else { 0 },
            cfg.security.rate_limit_per_min,
            cfg.security.max_request_bytes,
            cfg.security.socket_timeout_ms
        );

        self.var_types.clear();
        for stmt in top_level_stmts {
            self.emit_statement(stmt, true)?;
        }

        if let Some(start_fn) = app_start_fn {
            self.emit_indent();
            let _ = writeln!(self.out, "{}();", start_fn);
        }

        self.emit_indent();
        self.out.push_str("return 0;\n}\n");
        Ok(self.out.clone())
    }

    fn format_params(params: &[crate::compiler::parser::Param]) -> String {
        if params.is_empty() {
            return "void".to_string();
        }
        params
            .iter()
            .map(|p| {
                let ty = p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Float);
                format!("{} {}", Self::c_type(ty), p.name)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn emit_function(
        &mut self,
        c_name: &str,
        params: &[crate::compiler::parser::Param],
        ret: ValueType,
        body: &[Statement],
    ) -> Result<(), String> {
        let prev_vars = self.var_types.clone();
        self.var_types.clear();
        for p in params {
            let ty = p.ty.as_ref().map(ValueType::from).unwrap_or(ValueType::Float);
            self.var_types.insert(p.name.clone(), ty);
        }

        let _ = writeln!(
            self.out,
            "{} {}({}) {{",
            Self::c_type(ret),
            c_name,
            Self::format_params(params)
        );
        self.indent += 1;
        for stmt in body {
            self.emit_statement(stmt, false)?;
        }
        if ret != ValueType::Void {
            self.emit_indent();
            match ret {
                ValueType::String => self.out.push_str("return \"\";\n"),
                ValueType::Bool => self.out.push_str("return 0;\n"),
                ValueType::Array => self.out.push_str("return metor_arr_make(NULL, 0);\n"),
                _ => self.out.push_str("return 0.0;\n"),
            }
        }
        self.indent -= 1;
        self.out.push_str("}\n\n");
        self.var_types = prev_vars;
        Ok(())
    }

    fn emit_route_dispatcher(&mut self, routes: &[RouteDecl]) {
        self.out.push_str("double handle_req(void) {\n");
        self.out.push_str("    const char* __m = req_method();\n");
        self.out.push_str("    const char* __p = req_path();\n");
        for r in routes {
            let method_lit = Self::escape_c_string(&r.method);
            let path_lit = Self::escape_c_string(&r.path);
            let (call_name, ret_ty) = if let Some(comp) = &r.target_component {
                let ret = self
                    .comp_ret_types
                    .get(comp)
                    .and_then(|m| m.get(&r.target_fn))
                    .copied()
                    .unwrap_or(ValueType::Float);
                (Self::mangle_comp_fn(comp, &r.target_fn), ret)
            } else {
                let ret = self
                    .fn_ret_types
                    .get(&r.target_fn)
                    .copied()
                    .unwrap_or(ValueType::Float);
                (r.target_fn.clone(), ret)
            };

            let _ = writeln!(
                self.out,
                "    if (metor_str_eq(__m, {}) && metor_str_eq(__p, {})) {{",
                method_lit, path_lit
            );
            if ret_ty == ValueType::String {
                let _ = writeln!(self.out, "        const char* __res = {}();", call_name);
                self.out.push_str("        const char* __ct = (__res && __res[0] == '{') ? \"application/json\" : \"text/plain; charset=utf-8\";\n");
                self.out.push_str("        return http_response(200.0, __ct, __res);\n");
            } else {
                let _ = writeln!(self.out, "        return (double){}();", call_name);
            }
            self.out.push_str("    }\n");
        }
        self.out.push_str(
            "    return http_response(404.0, \"application/json\", \"{\\\"error\\\":\\\"Not Found\\\"}\");\n",
        );
        self.out.push_str("}\n\n");
    }

    fn emit_statement(&mut self, stmt: &Statement, in_main: bool) -> Result<(), String> {
        match stmt {
            Statement::LetDeclaration { name, ty, value, .. } => {
                let val_ty = ty
                    .as_ref()
                    .map(ValueType::from)
                    .unwrap_or_else(|| self.expr_type(value));
                let expr_code = self.emit_expr(value)?;
                self.var_types.insert(name.clone(), val_ty);
                self.emit_indent();
                let _ = writeln!(self.out, "{} {} = {};", Self::c_type(val_ty), name, expr_code);
            }
            Statement::Assignment { name, value } => {
                let expr_code = self.emit_expr(value)?;
                self.emit_indent();
                let _ = writeln!(self.out, "{} = {};", name, expr_code);
            }
            Statement::Print(expr) => {
                let ty = self.expr_type(expr);
                let code = self.emit_expr(expr)?;
                self.emit_indent();
                match ty {
                    ValueType::String => {
                        let _ = writeln!(self.out, "printf(\"%s\\n\", {});", code);
                    }
                    ValueType::Bool => {
                        let _ = writeln!(
                            self.out,
                            "printf(\"%s\\n\", ({}) ? \"true\" : \"false\");",
                            code
                        );
                    }
                    ValueType::Array => {
                        let _ = writeln!(
                            self.out,
                            "printf(\"[array len=%zu]\\n\", ({}).len);",
                            code
                        );
                    }
                    _ => {
                        let _ = writeln!(self.out, "printf(\"%g\\n\", (double)({}));", code);
                    }
                }
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond = self.emit_expr(condition)?;
                self.emit_indent();
                let _ = writeln!(self.out, "if ({}) {{", cond);
                self.indent += 1;
                for s in then_branch {
                    self.emit_statement(s, in_main)?;
                }
                self.indent -= 1;
                if let Some(eb) = else_branch {
                    self.emit_indent();
                    self.out.push_str("} else {\n");
                    self.indent += 1;
                    for s in eb {
                        self.emit_statement(s, in_main)?;
                    }
                    self.indent -= 1;
                }
                self.emit_indent();
                self.out.push_str("}\n");
            }
            Statement::While { condition, body } => {
                let cond = self.emit_expr(condition)?;
                self.emit_indent();
                let _ = writeln!(self.out, "while ({}) {{", cond);
                self.indent += 1;
                for s in body {
                    self.emit_statement(s, in_main)?;
                }
                self.indent -= 1;
                self.emit_indent();
                self.out.push_str("}\n");
            }
            Statement::For { var, iterable, body } => {
                let iter_ty = self.expr_type(iterable);
                let iter_code = self.emit_expr(iterable)?;
                let id = self.next_tmp();
                let prev = self.var_types.insert(var.clone(), ValueType::Float);
                if iter_ty == ValueType::Array {
                    self.emit_indent();
                    let _ = writeln!(self.out, "MetorArray __arr_{} = {};", id, iter_code);
                    self.emit_indent();
                    let _ = writeln!(
                        self.out,
                        "for (size_t __i_{} = 0; __i_{} < __arr_{}.len; __i_{}++) {{",
                        id, id, id, id
                    );
                    self.indent += 1;
                    self.emit_indent();
                    let _ = writeln!(self.out, "double {} = __arr_{}.data[__i_{}];", var, id, id);
                } else {
                    self.emit_indent();
                    let _ = writeln!(
                        self.out,
                        "for (double {} = 0.0; {} < (double)({}); {} += 1.0) {{",
                        var, var, iter_code, var
                    );
                    self.indent += 1;
                }
                for s in body {
                    self.emit_statement(s, in_main)?;
                }
                self.indent -= 1;
                self.emit_indent();
                self.out.push_str("}\n");
                if let Some(p) = prev {
                    self.var_types.insert(var.clone(), p);
                } else {
                    self.var_types.remove(var);
                }
            }
            Statement::Break => {
                self.emit_indent();
                self.out.push_str("break;\n");
            }
            Statement::Continue => {
                self.emit_indent();
                self.out.push_str("continue;\n");
            }
            Statement::Return(expr_opt) => {
                self.emit_indent();
                if let Some(expr) = expr_opt {
                    let code = self.emit_expr(expr)?;
                    if in_main {
                        let _ = writeln!(self.out, "return (int)({});", code);
                    } else {
                        let _ = writeln!(self.out, "return {};", code);
                    }
                } else if in_main {
                    self.out.push_str("return 0;\n");
                } else {
                    self.out.push_str("return;\n");
                }
            }
            Statement::ExpressionStatement(expr) => {
                let code = self.emit_expr(expr)?;
                self.emit_indent();
                let _ = writeln!(self.out, "{};", code);
            }
            _ => {}
        }
        Ok(())
    }

    fn emit_expr(&mut self, expr: &Expression) -> Result<String, String> {
        match expr {
            Expression::Number(n) => Ok(format!("{:?}", n)),
            Expression::Bool(b) => Ok(if *b { "1" } else { "0" }.to_string()),
            Expression::StringLiteral(s) => Ok(Self::escape_c_string(s)),
            Expression::Identifier(name) => Ok(name.clone()),
            Expression::Array(elems) => {
                if elems.is_empty() {
                    return Ok("metor_arr_make(NULL, 0)".to_string());
                }
                let mut parts = Vec::with_capacity(elems.len());
                for e in elems {
                    parts.push(self.emit_expr(e)?);
                }
                Ok(format!(
                    "metor_arr_make((const double[]){{ {} }}, {})",
                    parts.join(", "),
                    elems.len()
                ))
            }
            Expression::Index(arr, idx) => {
                let a = self.emit_expr(arr)?;
                let i = self.emit_expr(idx)?;
                Ok(format!("metor_arr_get({}, {})", a, i))
            }
            Expression::Unary(op, inner) => {
                let inner_code = self.emit_expr(inner)?;
                match op {
                    UnaryOp::Negate => Ok(format!("(-({}))", inner_code)),
                    UnaryOp::Not => Ok(format!("(!({}))", inner_code)),
                }
            }
            Expression::BinaryOp(l, op, r) => {
                let l_ty = self.expr_type(l);
                let r_ty = self.expr_type(r);
                let lc = self.emit_expr(l)?;
                let rc = self.emit_expr(r)?;
                match op {
                    Operator::Add => {
                        if l_ty == ValueType::String || r_ty == ValueType::String {
                            let ls = if l_ty == ValueType::String {
                                lc
                            } else {
                                format!("num_to_str((double)({}))", lc)
                            };
                            let rs = if r_ty == ValueType::String {
                                rc
                            } else {
                                format!("num_to_str((double)({}))", rc)
                            };
                            Ok(format!("metor_str_concat({}, {})", ls, rs))
                        } else {
                            Ok(format!("(({}) + ({}))", lc, rc))
                        }
                    }
                    Operator::Subtract => Ok(format!("(({}) - ({}))", lc, rc)),
                    Operator::Multiply => Ok(format!("(({}) * ({}))", lc, rc)),
                    Operator::Divide => Ok(format!("metor_div({}, {})", lc, rc)),
                    Operator::Modulo => Ok(format!("metor_mod({}, {})", lc, rc)),
                    Operator::Equal => {
                        if l_ty == ValueType::String || r_ty == ValueType::String {
                            Ok(format!("metor_str_eq({}, {})", lc, rc))
                        } else {
                            Ok(format!("(({}) == ({}))", lc, rc))
                        }
                    }
                    Operator::NotEqual => {
                        if l_ty == ValueType::String || r_ty == ValueType::String {
                            Ok(format!("(!metor_str_eq({}, {}))", lc, rc))
                        } else {
                            Ok(format!("(({}) != ({}))", lc, rc))
                        }
                    }
                    Operator::LessThan => Ok(format!("(({}) < ({}))", lc, rc)),
                    Operator::LessEqual => Ok(format!("(({}) <= ({}))", lc, rc)),
                    Operator::GreaterThan => Ok(format!("(({}) > ({}))", lc, rc)),
                    Operator::GreaterEqual => Ok(format!("(({}) >= ({}))", lc, rc)),
                    Operator::And => Ok(format!("(({}) && ({}))", lc, rc)),
                    Operator::Or => Ok(format!("(({}) || ({}))", lc, rc)),
                }
            }
            Expression::Call(name, args) => {
                if name == "assert" && args.len() == 2 {
                    let c = self.emit_expr(&args[0])?;
                    let m = self.emit_expr(&args[1])?;
                    return Ok(format!("metor_assert((int)({}), {})", c, m));
                }
                if name == "assert_eq" && args.len() == 3 {
                    let lty = self.expr_type(&args[0]);
                    let rty = self.expr_type(&args[1]);
                    let a = self.emit_expr(&args[0])?;
                    let b = self.emit_expr(&args[1])?;
                    let m = self.emit_expr(&args[2])?;
                    if lty == ValueType::String || rty == ValueType::String {
                        return Ok(format!("metor_assert_eq_str({}, {}, {})", a, b, m));
                    } else {
                        return Ok(format!("metor_assert_eq_num((double)({}), (double)({}), {})", a, b, m));
                    }
                }
                let mut compiled_args = Vec::with_capacity(args.len());
                for a in args {
                    compiled_args.push(self.emit_expr(a)?);
                }
                let target = if let Some(comp) = &self.current_component {
                    if self
                        .comp_ret_types
                        .get(comp)
                        .is_some_and(|m| m.contains_key(name))
                    {
                        Self::mangle_comp_fn(comp, name)
                    } else {
                        name.clone()
                    }
                } else {
                    name.clone()
                };
                Ok(format!("{}({})", target, compiled_args.join(", ")))
            }
            Expression::MemberCall {
                object,
                method,
                args,
            } => {
                let mut compiled_args = Vec::with_capacity(args.len());
                for a in args {
                    compiled_args.push(self.emit_expr(a)?);
                }
                Ok(format!(
                    "{}({})",
                    Self::mangle_comp_fn(object, method),
                    compiled_args.join(", ")
                ))
            }
        }
    }
}
