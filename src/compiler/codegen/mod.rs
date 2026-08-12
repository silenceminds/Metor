// src/compiler/codegen/mod.rs
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::builder::Builder;
use inkwell::values::{PointerValue, BasicValueEnum, AnyValue}; 
use inkwell::types::BasicTypeEnum;
use inkwell::targets::{Target, InitializationConfig, TargetMachine, RelocMode, CodeModel, FileType};
use inkwell::OptimizationLevel;
use inkwell::FloatPredicate;
use std::collections::HashMap;
use std::path::Path;

use crate::compiler::parser::{Statement, Expression, Operator};

pub struct CodeGen<'ctx> {
    pub context: &'ctx Context,
    pub module: Module<'ctx>,
    pub builder: Builder<'ctx>,
    variables: HashMap<String, (PointerValue<'ctx>, BasicTypeEnum<'ctx>)>,
}

impl<'ctx> CodeGen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str) -> Self {
        let module = context.create_module(module_name);
        
        let f64_type = context.f64_type();
        let ptr_type = context.ptr_type(inkwell::AddressSpace::default());
        
        // Register Standard Library signatures
        module.add_function("serve", f64_type.fn_type(&[f64_type.into()], false), None);
        module.add_function("send_http", f64_type.fn_type(&[ptr_type.into()], false), None);
        module.add_function("json_get", ptr_type.fn_type(&[ptr_type.into(), ptr_type.into()], false), None);
        module.add_function("matmul", ptr_type.fn_type(&[ptr_type.into(), ptr_type.into(), f64_type.into(), f64_type.into()], false), None);

        CodeGen {
            context,
            module,
            builder: context.create_builder(),
            variables: HashMap::new(),
        }
    }

    pub fn compile(&mut self, ast: &[Statement]) -> Result<String, String> {
        let function = self.module.add_function("main", self.context.i32_type().fn_type(&[], false), None);
        let basic_block = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(basic_block);

        for stmt in ast { self.compile_statement(stmt)?; }
        
        self.builder.build_return(Some(&self.context.i32_type().const_zero())).unwrap();
        Ok(self.module.print_to_string().to_string())
    }

    pub fn compile_to_object_file(&self, output_path: &Path) -> Result<(), String> {
        Target::initialize_native(&InitializationConfig::default()).unwrap();
        let target_triple = TargetMachine::get_default_triple();
        let target = Target::from_triple(&target_triple).unwrap();
        let target_machine = target.create_target_machine(
            &target_triple, "generic", "", OptimizationLevel::Default, RelocMode::PIC, CodeModel::Default,
        ).unwrap();
        target_machine.write_to_file(&self.module, FileType::Object, output_path).unwrap();
        Ok(())
    }

    fn compile_statement(&mut self, stmt: &Statement) -> Result<(), String> {
        match stmt {
            Statement::LetDeclaration { name, value, .. } => {
                let val = self.compile_expression(value)?;
                let val_type = val.get_type();
                let alloca = self.builder.build_alloca(val_type, name).unwrap();
                self.builder.build_store(alloca, val).unwrap();
                self.variables.insert(name.clone(), (alloca, val_type));
            }
            Statement::Assignment { name, value } => {
                let val = self.compile_expression(value)?;
                let (ptr, _) = self.variables.get(name).unwrap();
                self.builder.build_store(*ptr, val).unwrap();
            }
            Statement::Print(expr) => {
                let val = self.compile_expression(expr)?;
                let printf_fn = self.module.get_function("printf").unwrap_or_else(|| {
                    let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
                    self.module.add_function("printf", self.context.i32_type().fn_type(&[ptr_type.into()], true), None)
                });
                
                if val.is_float_value() {
                    let fmt = self.builder.build_global_string_ptr("%f\n", "fmt_f").unwrap();
                    self.builder.build_call(printf_fn, &[fmt.as_pointer_value().into(), val.into()], "call").unwrap();
                } else if val.is_pointer_value() {
                    let fmt = self.builder.build_global_string_ptr("%s\n", "fmt_s").unwrap();
                    self.builder.build_call(printf_fn, &[fmt.as_pointer_value().into(), val.into()], "call").unwrap();
                }
            }
            Statement::If { condition, then_branch, else_branch } => {
                let cond_val = self.compile_expression(condition)?.into_float_value();
                let zero = self.context.f64_type().const_float(0.0);
                let cond_bool = self.builder.build_float_compare(FloatPredicate::ONE, cond_val, zero, "ifcond").unwrap();

                let parent_fn = self.builder.get_insert_block().unwrap().get_parent().unwrap();
                let then_bb = self.context.append_basic_block(parent_fn, "then");
                let else_bb = self.context.append_basic_block(parent_fn, "else");
                let merge_bb = self.context.append_basic_block(parent_fn, "merge");

                self.builder.build_conditional_branch(cond_bool, then_bb, else_bb).unwrap();

                self.builder.position_at_end(then_bb);
                for s in then_branch { self.compile_statement(s)?; }
                self.builder.build_unconditional_branch(merge_bb).unwrap();

                self.builder.position_at_end(else_bb);
                if let Some(eb) = else_branch { for s in eb { self.compile_statement(s)?; } }
                self.builder.build_unconditional_branch(merge_bb).unwrap();

                self.builder.position_at_end(merge_bb);
            }
            Statement::FunctionDef { name, args, body } => {
                let f64_type = self.context.f64_type();
                let arg_types: Vec<_> = args.iter().map(|_| f64_type.into()).collect();
                let fn_type = f64_type.fn_type(&arg_types, false);
                let function = self.module.add_function(name, fn_type, None);

                let previous_block = self.builder.get_insert_block();
                let basic_block = self.context.append_basic_block(function, "entry");
                self.builder.position_at_end(basic_block);

                let old_vars = self.variables.clone();

                for (i, arg_name) in args.iter().enumerate() {
                    let arg_val = function.get_nth_param(i as u32).unwrap();
                    let alloca = self.builder.build_alloca(f64_type, arg_name).unwrap();
                    self.builder.build_store(alloca, arg_val).unwrap();
                    self.variables.insert(arg_name.clone(), (alloca, f64_type.into()));
                }

                for s in body { self.compile_statement(s)?; }

                if self.builder.get_insert_block().unwrap().get_terminator().is_none() {
                    self.builder.build_return(Some(&f64_type.const_float(0.0))).unwrap();
                }

                self.variables = old_vars;
                if let Some(bb) = previous_block { self.builder.position_at_end(bb); }
            }
            Statement::Return(expr) => {
                let val = self.compile_expression(expr)?;
                self.builder.build_return(Some(&val)).unwrap();
            }
            Statement::ExpressionStatement(expr) => {
                self.compile_expression(expr)?;
            }
        }
        Ok(())
    }

    fn compile_expression(&self, expr: &Expression) -> Result<BasicValueEnum<'ctx>, String> {
        match expr {
            Expression::Number(n) => Ok(self.context.f64_type().const_float(*n).into()),
            Expression::StringLiteral(s) => {
                let ptr = self.builder.build_global_string_ptr(s, "str_literal").unwrap();
                Ok(ptr.as_pointer_value().into())
            }
            Expression::Array(elements) => {
                let array_type = self.context.f64_type().array_type(elements.len() as u32);
                let array_alloca = self.builder.build_alloca(array_type, "array_alloc").unwrap();
                Ok(array_alloca.into())
            }
            Expression::Identifier(name) => {
                let (ptr, var_type) = self.variables.get(name).unwrap();
                Ok(self.builder.build_load(*var_type, *ptr, name).unwrap())
            }
            Expression::Call(name, args) => {
                let func = self.module.get_function(name).ok_or(format!("Function not found: {}", name))?;
                let mut compiled_args = Vec::new();
                for arg in args { compiled_args.push(self.compile_expression(arg)?.into()); }
                
                let call_val = self.builder.build_call(func, &compiled_args, "calltmp").unwrap();
                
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
                let l = self.compile_expression(left)?.into_float_value();
                let r = self.compile_expression(right)?.into_float_value();
                match op {
                    Operator::Add => Ok(self.builder.build_float_add(l, r, "tmp").unwrap().into()),
                    Operator::Subtract => Ok(self.builder.build_float_sub(l, r, "tmp").unwrap().into()),
                    Operator::Multiply => Ok(self.builder.build_float_mul(l, r, "tmp").unwrap().into()),
                    Operator::Divide => Ok(self.builder.build_float_div(l, r, "tmp").unwrap().into()),
                    Operator::Equal => {
                        let cmp = self.builder.build_float_compare(FloatPredicate::OEQ, l, r, "cmp").unwrap();
                        Ok(self.builder.build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp").unwrap().into())
                    }
                    Operator::LessThan => {
                        let cmp = self.builder.build_float_compare(FloatPredicate::OLT, l, r, "cmp").unwrap();
                        Ok(self.builder.build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp").unwrap().into())
                    }
                    Operator::GreaterThan => {
                        let cmp = self.builder.build_float_compare(FloatPredicate::OGT, l, r, "cmp").unwrap();
                        Ok(self.builder.build_unsigned_int_to_float(cmp, self.context.f64_type(), "booltmp").unwrap().into())
                    }
                }
            }
        }
    }
}