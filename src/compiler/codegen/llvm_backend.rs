// src/compiler/codegen/mod.rs
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::targets::{CodeModel, FileType, InitializationConfig, RelocMode, Target, TargetMachine};
use inkwell::types::BasicTypeEnum;
use inkwell::values::{AnyValue, BasicValueEnum, PointerValue};
use inkwell::FloatPredicate;
use inkwell::OptimizationLevel;
use std::collections::HashMap;
use std::path::Path;

use crate::compiler::parser::{Expression, Operator, Statement};

pub struct CodeGen<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
    pub builder: Builder<'ctx>,
    variables: HashMap<String, (PointerValue<'ctx>, BasicTypeEnum<'ctx>)>,
    in_user_fn: bool,
}

impl<'ctx> CodeGen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str) -> Self {
        let module = context.create_module(module_name);

        let f64_type = context.f64_type();
        let ptr_type = context.ptr_type(inkwell::AddressSpace::default());

        // Register Standard Library signatures
        module.add_function("serve", f64_type.fn_type(&[f64_type.into()], false), None);
        module.add_function("send_http", f64_type.fn_type(&[ptr_type.into()], false), None);
        module.add_function(
            "json_get",
            ptr_type.fn_type(&[ptr_type.into(), ptr_type.into()], false),
            None,
        );
        module.add_function(
            "matmul",
            ptr_type.fn_type(
                &[
                    ptr_type.into(),
                    ptr_type.into(),
                    f64_type.into(),
                    f64_type.into(),
                ],
                false,
            ),
            None,
        );

        CodeGen {
            context,
            module,
            builder: context.create_builder(),
            variables: HashMap::new(),
            in_user_fn: false,
        }
    }

    pub fn compile(&mut self, ast: &[Statement]) -> Result<String, String> {
        self.compile_entry(ast)
    }

    /// Compile an executable entry module (emitting `main`).
    pub fn compile_entry(&mut self, ast: &[Statement]) -> Result<String, String> {
        let function = self
            .module
            .add_function("main", self.context.i32_type().fn_type(&[], false), None);
        let basic_block = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(basic_block);
        self.in_user_fn = false;

        for stmt in ast {
            self.compile_statement(stmt)?;
        }

        if self
            .builder
            .get_insert_block()
            .and_then(|bb| bb.get_terminator())
            .is_none()
        {
            self.builder
                .build_return(Some(&self.context.i32_type().const_zero()))
                .map_err(|e| format!("Failed to emit main return: {}", e))?;
        }
        Ok(self.module.print_to_string().to_string())
    }

    /// Compile a library module (`metos_modules/*.mtr`), omitting `main` to avoid linker symbol collisions.
    pub fn compile_library(&mut self, ast: &[Statement]) -> Result<String, String> {
        for stmt in ast {
            if let Statement::FunctionDef { .. } = stmt {
                self.compile_statement(stmt)?;
            }
        }
        Ok(self.module.print_to_string().to_string())
    }

    pub fn compile_to_object_file(&self, output_path: &Path) -> Result<(), String> {
        Target::initialize_native(&InitializationConfig::default())
            .map_err(|e| format!("Failed to initialize LLVM native target: {}", e))?;
        let target_triple = TargetMachine::get_default_triple();
        let target = Target::from_triple(&target_triple)
            .map_err(|e| format!("Failed to resolve LLVM target triple: {}", e))?;
        let target_machine = target
            .create_target_machine(
                &target_triple,
                "generic",
                "",
                OptimizationLevel::Default,
                RelocMode::PIC,
                CodeModel::Default,
            )
            .ok_or_else(|| "Failed to create LLVM target machine".to_string())?;
        target_machine
            .write_to_file(&self.module, FileType::Object, output_path)
            .map_err(|e| format!("Failed to write object file: {}", e))?;
        Ok(())
    }

    fn compile_statement(&mut self, stmt: &Statement) -> Result<(), String> {
        match stmt {
            Statement::LetDeclaration { name, value, .. } => {
                let val = self.compile_expression(value)?;
                let val_type = val.get_type();
                let alloca = self
                    .builder
                    .build_alloca(val_type, name)
                    .map_err(|e| format!("Failed to allocate variable '{}': {}", name, e))?;
                self.builder
                    .build_store(alloca, val)
                    .map_err(|e| format!("Failed to store variable '{}': {}", name, e))?;
                self.variables.insert(name.clone(), (alloca, val_type));
            }
            Statement::Assignment { name, value } => {
                let val = self.compile_expression(value)?;
                let (ptr, _) = self
                    .variables
                    .get(name)
                    .ok_or_else(|| format!("Undefined variable '{}' in assignment", name))?;
                self.builder
                    .build_store(*ptr, val)
                    .map_err(|e| format!("Failed to assign variable '{}': {}", name, e))?;
            }
            Statement::Print(expr) => {
                let val = self.compile_expression(expr)?;
                let printf_fn = self.module.get_function("printf").unwrap_or_else(|| {
                    let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
                    self.module.add_function(
                        "printf",
                        self.context.i32_type().fn_type(&[ptr_type.into()], true),
                        None,
                    )
                });

                if val.is_float_value() {
                    let fmt = self
                        .builder
                        .build_global_string_ptr("%f\n", "fmt_f")
                        .map_err(|e| format!("Failed to build float format string: {}", e))?;
                    self.builder
                        .build_call(printf_fn, &[fmt.as_pointer_value().into(), val.into()], "call")
                        .map_err(|e| format!("Failed to emit printf call: {}", e))?;
                } else if val.is_pointer_value() {
                    let fmt = self
                        .builder
                        .build_global_string_ptr("%s\n", "fmt_s")
                        .map_err(|e| format!("Failed to build string format string: {}", e))?;
                    self.builder
                        .build_call(printf_fn, &[fmt.as_pointer_value().into(), val.into()], "call")
                        .map_err(|e| format!("Failed to emit printf call: {}", e))?;
                }
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond_enum = self.compile_expression(condition)?;
                if !cond_enum.is_float_value() {
                    return Err("If condition must evaluate to a number".to_string());
                }
                let cond_val = cond_enum.into_float_value();
                let zero = self.context.f64_type().const_float(0.0);
                let cond_bool = self
                    .builder
                    .build_float_compare(FloatPredicate::ONE, cond_val, zero, "ifcond")
                    .map_err(|e| format!("Failed to emit if comparison: {}", e))?;

                let parent_fn = self
                    .builder
                    .get_insert_block()
                    .and_then(|bb| bb.get_parent())
                    .ok_or_else(|| "Missing parent function for if statement".to_string())?;
                let then_bb = self.context.append_basic_block(parent_fn, "then");
                let else_bb = self.context.append_basic_block(parent_fn, "else");
                let merge_bb = self.context.append_basic_block(parent_fn, "merge");

                self.builder
                    .build_conditional_branch(cond_bool, then_bb, else_bb)
                    .map_err(|e| format!("Failed to emit if branch: {}", e))?;

                self.builder.position_at_end(then_bb);
                for s in then_branch {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.compile_statement(s)?;
                }
                let then_open = !self.current_block_terminated();
                if then_open {
                    self.builder
                        .build_unconditional_branch(merge_bb)
                        .map_err(|e| format!("Failed to branch to merge: {}", e))?;
                }

                self.builder.position_at_end(else_bb);
                if let Some(eb) = else_branch {
                    for s in eb {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.compile_statement(s)?;
                    }
                }
                let else_open = !self.current_block_terminated();
                if else_open {
                    self.builder
                        .build_unconditional_branch(merge_bb)
                        .map_err(|e| format!("Failed to branch to merge: {}", e))?;
                }

                if then_open || else_open {
                    self.builder.position_at_end(merge_bb);
                } else {
                    unsafe {
                        let _ = merge_bb.remove_from_function();
                    }
                }
            }
            Statement::FunctionDef { name, args, body } => {
                let f64_type = self.context.f64_type();
                let arg_types: Vec<_> = args.iter().map(|_| f64_type.into()).collect();
                let fn_type = f64_type.fn_type(&arg_types, false);
                let function = self.module.add_function(name, fn_type, None);

                let previous_block = self.builder.get_insert_block();
                let previous_in_fn = self.in_user_fn;
                let basic_block = self.context.append_basic_block(function, "entry");
                self.builder.position_at_end(basic_block);
                self.in_user_fn = true;

                let old_vars = self.variables.clone();

                for (i, arg_name) in args.iter().enumerate() {
                    let arg_val = function
                        .get_nth_param(i as u32)
                        .ok_or_else(|| format!("Missing parameter '{}' in '{}'", arg_name, name))?;
                    let alloca = self
                        .builder
                        .build_alloca(f64_type, arg_name)
                        .map_err(|e| format!("Failed to allocate arg '{}': {}", arg_name, e))?;
                    self.builder
                        .build_store(alloca, arg_val)
                        .map_err(|e| format!("Failed to store arg '{}': {}", arg_name, e))?;
                    self.variables
                        .insert(arg_name.clone(), (alloca, f64_type.into()));
                }

                for s in body {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.compile_statement(s)?;
                }

                if !self.current_block_terminated() {
                    self.builder
                        .build_return(Some(&f64_type.const_float(0.0)))
                        .map_err(|e| format!("Failed to emit implicit return: {}", e))?;
                }

                self.variables = old_vars;
                self.in_user_fn = previous_in_fn;
                if let Some(bb) = previous_block {
                    self.builder.position_at_end(bb);
                }
            }
            Statement::Return(expr) => {
                let val = self.compile_expression(expr)?;
                if self.in_user_fn {
                    self.builder
                        .build_return(Some(&val))
                        .map_err(|e| format!("Failed to emit function return: {}", e))?;
                } else if val.is_float_value() {
                    let code = self
                        .builder
                        .build_float_to_signed_int(
                            val.into_float_value(),
                            self.context.i32_type(),
                            "exitcode",
                        )
                        .map_err(|e| format!("Failed to convert main return code: {}", e))?;
                    self.builder
                        .build_return(Some(&code))
                        .map_err(|e| format!("Failed to emit main return: {}", e))?;
                } else {
                    return Err("Top-level return requires a numeric value".to_string());
                }
            }
            Statement::ExpressionStatement(expr) => {
                self.compile_expression(expr)?;
            }
        }
        Ok(())
    }

    fn current_block_terminated(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|bb| bb.get_terminator())
            .is_some()
    }

    fn compile_expression(&self, expr: &Expression) -> Result<BasicValueEnum<'ctx>, String> {
        match expr {
            Expression::Number(n) => Ok(self.context.f64_type().const_float(*n).into()),
            Expression::StringLiteral(s) => {
                let ptr = self
                    .builder
                    .build_global_string_ptr(s, "str_literal")
                    .map_err(|e| format!("Failed to build string literal: {}", e))?;
                Ok(ptr.as_pointer_value().into())
            }
            Expression::Array(elements) => {
                let f64_type = self.context.f64_type();
                let count = elements.len().max(1) as u64;
                let count_val = self.context.i32_type().const_int(count, false);
                let array_alloca = self
                    .builder
                    .build_array_alloca(f64_type, count_val, "array_alloc")
                    .map_err(|e| format!("Failed to allocate array: {}", e))?;

                for (i, elem) in elements.iter().enumerate() {
                    let elem_val = self.compile_expression(elem)?;
                    if !elem_val.is_float_value() {
                        return Err("Array elements must be numeric".to_string());
                    }
                    let idx = self.context.i32_type().const_int(i as u64, false);
                    let elem_ptr = unsafe {
                        self.builder
                            .build_in_bounds_gep(f64_type, array_alloca, &[idx], "elem_ptr")
                            .map_err(|e| format!("Failed to index array element {}: {}", i, e))?
                    };
                    self.builder
                        .build_store(elem_ptr, elem_val)
                        .map_err(|e| format!("Failed to initialize array element {}: {}", i, e))?;
                }
                Ok(array_alloca.into())
            }
            Expression::Identifier(name) => {
                let (ptr, var_type) = self
                    .variables
                    .get(name)
                    .ok_or_else(|| format!("Undefined variable '{}'", name))?;
                self.builder
                    .build_load(*var_type, *ptr, name)
                    .map_err(|e| format!("Failed to load variable '{}': {}", name, e))
            }
            Expression::Call(name, args) => {
                let func = self
                    .module
                    .get_function(name)
                    .ok_or_else(|| format!("Function not found: {}", name))?;
                let mut compiled_args = Vec::new();
                for arg in args {
                    compiled_args.push(self.compile_expression(arg)?.into());
                }

                let call_val = self
                    .builder
                    .build_call(func, &compiled_args, "calltmp")
                    .map_err(|e| format!("Failed to call '{}': {}", name, e))?;

                let any_val = call_val.as_any_value_enum();
                if any_val.is_float_value() {
                    Ok(any_val.into_float_value().into())
                } else if any_val.is_pointer_value() {
                    Ok(any_val.into_pointer_value().into())
                } else {
                    Ok(self.context.f64_type().const_float(0.0).into())
                }
            }
            Expression::BinaryOp(left, op, right) => {
                let l_val = self.compile_expression(left)?;
                let r_val = self.compile_expression(right)?;
                if !l_val.is_float_value() || !r_val.is_float_value() {
                    return Err("Binary arithmetic requires numeric operands".to_string());
                }
                let l = l_val.into_float_value();
                let r = r_val.into_float_value();
                match op {
                    Operator::Add => self
                        .builder
                        .build_float_add(l, r, "tmp")
                        .map(Into::into)
                        .map_err(|e| format!("Float add error: {}", e)),
                    Operator::Subtract => self
                        .builder
                        .build_float_sub(l, r, "tmp")
                        .map(Into::into)
                        .map_err(|e| format!("Float sub error: {}", e)),
                    Operator::Multiply => self
                        .builder
                        .build_float_mul(l, r, "tmp")
                        .map(Into::into)
                        .map_err(|e| format!("Float mul error: {}", e)),
                    Operator::Divide => self
                        .builder
                        .build_float_div(l, r, "tmp")
                        .map(Into::into)
                        .map_err(|e| format!("Float div error: {}", e)),
                    Operator::Equal => {
                        let cmp = self
                            .builder
                            .build_float_compare(FloatPredicate::OEQ, l, r, "cmp")
                            .map_err(|e| format!("Float eq error: {}", e))?;
                        self.builder
                            .build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp")
                            .map(Into::into)
                            .map_err(|e| format!("Bool conversion error: {}", e))
                    }
                    Operator::LessThan => {
                        let cmp = self
                            .builder
                            .build_float_compare(FloatPredicate::OLT, l, r, "cmp")
                            .map_err(|e| format!("Float lt error: {}", e))?;
                        self.builder
                            .build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp")
                            .map(Into::into)
                            .map_err(|e| format!("Bool conversion error: {}", e))
                    }
                    Operator::GreaterThan => {
                        let cmp = self
                            .builder
                            .build_float_compare(FloatPredicate::OGT, l, r, "cmp")
                            .map_err(|e| format!("Float gt error: {}", e))?;
                        self.builder
                            .build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp")
                            .map(Into::into)
                            .map_err(|e| format!("Bool conversion error: {}", e))
                    }
                }
            }
        }
    }
}
