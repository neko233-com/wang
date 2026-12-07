//! Cranelift AOT backend for Wang.
//!
//! This is the first vertical slice of the Go-style `build-bin` path:
//! control flow, scalar values, strings, user functions and `io.print*`
//! are compiled to native code and linked with a small C runtime. Unsupported
//! language features fail at build time instead of silently falling back to
//! the interpreter.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    types, AbiParam, Block, BlockArg, InstBuilder, Signature, Type as ClType, UserFuncName, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{
    default_libcall_names, DataDescription, FuncId, Linkage, Module,
};
use cranelift_object::{ObjectBuilder, ObjectModule};
use target_lexicon::{BinaryFormat, OperatingSystem, Triple};
use wang_core::ast::{
    AssignOp, BinOp, Block as AstBlock, Expr, ExprKind, Stmt, StrSeg, UnOp,
};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::driver::Build;
use wang_core::types::Type;

const RUNTIME_C: &str = include_str!("runtime.c");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClTy {
    I8,
    I64,
    F64,
}

impl ClTy {
    fn ir(self) -> ClType {
        match self {
            ClTy::I8 => types::I8,
            ClTy::I64 => types::I64,
            ClTy::F64 => types::F64,
        }
    }
}

fn cl_type(ty: &Type) -> Result<Option<ClTy>, String> {
    Ok(Some(match ty {
        Type::Void => return Ok(None),
        Type::Bool => ClTy::I8,
        Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => ClTy::I64,
        Type::Float(_) | Type::LitFloat(_) => ClTy::F64,
        Type::Str => ClTy::I64,
        other => {
            return Err(format!(
                "AOT does not support type `{}` yet (supported: void, bool, integers, floats, string)",
                other
            ))
        }
    }))
}

fn symbol_for(key: &str) -> String {
    let mut out = String::from("wang_");
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

fn signature_for(f: &FnDef, call_conv: CallConv) -> Result<Signature, String> {
    let mut sig = Signature::new(call_conv);
    for (name, ty) in &f.params {
        let ct = cl_type(ty)?.ok_or_else(|| {
            format!("AOT function `{}` has a void parameter `{}`", f.name, name)
        })?;
        sig.params.push(AbiParam::new(ct.ir()));
    }
    if let Some(ct) = cl_type(&f.ret)? {
        sig.returns.push(AbiParam::new(ct.ir()));
    }
    Ok(sig)
}

struct Runtime {
    str_new: FuncId,
    str_concat: FuncId,
    str_from_int: FuncId,
    str_from_float: FuncId,
    str_from_bool: FuncId,
    str_eq: FuncId,
    str_cmp: FuncId,
    print_str: FuncId,
    println_str: FuncId,
    print_int: FuncId,
    println_int: FuncId,
    print_float: FuncId,
    println_float: FuncId,
    print_bool: FuncId,
    println_bool: FuncId,
    plugin: Option<FuncId>,
}

impl Runtime {
    fn declare(module: &mut ObjectModule, call_conv: CallConv, plugins: bool) -> Result<Self, String> {
        let ptr = module.target_config().pointer_type();
        let mut declare = |name: &str, params: &[ClType], returns: &[ClType]| {
            let mut sig = Signature::new(call_conv);
            for p in params {
                sig.params.push(AbiParam::new(*p));
            }
            for r in returns {
                sig.returns.push(AbiParam::new(*r));
            }
            module
                .declare_function(name, Linkage::Import, &sig)
                .map_err(|e| format!("cannot declare AOT runtime `{}`: {}", name, e))
        };
        Ok(Self {
            str_new: declare("wang_str_new", &[ptr, ptr], &[ptr])?,
            str_concat: declare("wang_str_concat", &[ptr, ptr], &[ptr])?,
            str_from_int: declare("wang_str_from_int", &[types::I64], &[ptr])?,
            str_from_float: declare("wang_str_from_float", &[types::F64], &[ptr])?,
            str_from_bool: declare("wang_str_from_bool", &[types::I64], &[ptr])?,
            str_eq: declare("wang_str_eq", &[ptr, ptr], &[types::I64])?,
            str_cmp: declare("wang_str_cmp", &[ptr, ptr], &[types::I64])?,
            print_str: declare("wang_print_str", &[ptr], &[])?,
            println_str: declare("wang_println_str", &[ptr], &[])?,
            print_int: declare("wang_print_int", &[types::I64], &[])?,
            println_int: declare("wang_println_int", &[types::I64], &[])?,
            print_float: declare("wang_print_float", &[types::F64], &[])?,
            println_float: declare("wang_println_float", &[types::F64], &[])?,
            print_bool: declare("wang_print_bool", &[types::I64], &[])?,
            println_bool: declare("wang_println_bool", &[types::I64], &[])?,
            plugin: if plugins {
                Some(declare("wang_plugin_bootstrap", &[], &[types::I32])?)
            } else {
                None
            },
        })
    }
}

#[derive(Clone, Copy)]
struct LoopTargets {
    break_block: Block,
    continue_block: Block,
}

struct FnState {
    scopes: Vec<HashMap<String, Variable>>,
    loops: Vec<LoopTargets>,
}

impl FnState {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
        }
    }

    fn lookup(&self, name: &str) -> Option<Variable> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    fn bind(&mut self, builder: &mut FunctionBuilder, name: &str, ty: ClTy) -> Variable {
        let var = builder.declare_var(ty.ir());
        self.scopes
            .last_mut()
            .expect("function scope")
            .insert(name.to_string(), var);
        var
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }
}

struct AotCompiler<'a> {
    program: &'a CheckedProject,
    module: ObjectModule,
    call_conv: CallConv,
    funcs: HashMap<String, (FuncId, Signature)>,
    runtime: Runtime,
    reachable: Vec<FnDef>,
    strings: u32,
}

impl<'a> AotCompiler<'a> {
    fn new(program: &'a CheckedProject, plugins: bool, target: Option<&str>) -> Result<Self, String> {
        let host = Triple::host();
        let target = match target {
            Some(raw) => raw
                .parse::<Triple>()
                .map_err(|e| format!("invalid AOT target `{}`: {}", raw, e))?,
            None => host.clone(),
        };
        let cross = target != host;
        let mut flag_builder = settings::builder();
        flag_builder
            .set("use_colocated_libcalls", "false")
            .map_err(|e| e.to_string())?;
        let pic = target.binary_format != BinaryFormat::Coff;
        flag_builder
            .set("is_pic", if pic { "true" } else { "false" })
            .map_err(|e| e.to_string())?;
        let isa_builder = if cross {
            cranelift_codegen::isa::lookup(target.clone())
                .map_err(|e| format!("unsupported AOT target `{}`: {:?}", target, e))?
        } else {
            cranelift_native::builder().map_err(|e| format!("cannot detect target ISA: {}", e))?
        };
        let isa = isa_builder
            .finish(settings::Flags::new(flag_builder))
            .map_err(|e| format!("cannot build target ISA: {}", e))?;
        let call_conv = isa.default_call_conv();
        let module = ObjectModule::new(
            ObjectBuilder::new(isa, "wang_aot", default_libcall_names())
                .map_err(|e| format!("cannot create object module: {}", e))?,
        );
        let mut compiler = Self {
            program,
            module,
            call_conv,
            funcs: HashMap::new(),
            runtime: Runtime {
                str_new: FuncId::from_u32(0),
                str_concat: FuncId::from_u32(0),
                str_from_int: FuncId::from_u32(0),
                str_from_float: FuncId::from_u32(0),
                str_from_bool: FuncId::from_u32(0),
                str_eq: FuncId::from_u32(0),
                str_cmp: FuncId::from_u32(0),
                print_str: FuncId::from_u32(0),
                println_str: FuncId::from_u32(0),
                print_int: FuncId::from_u32(0),
                println_int: FuncId::from_u32(0),
                print_float: FuncId::from_u32(0),
                println_float: FuncId::from_u32(0),
                print_bool: FuncId::from_u32(0),
                println_bool: FuncId::from_u32(0),
                plugin: None,
            },
            reachable: Vec::new(),
            strings: 0,
        };
        compiler.runtime = Runtime::declare(&mut compiler.module, call_conv, plugins)?;
        compiler.reachable = compiler.collect_reachable()?;
        compiler.declare_functions()?;
        Ok(compiler)
    }

    fn collect_reachable(&self) -> Result<Vec<FnDef>, String> {
        let main = self
            .program
            .main_key()
            .ok_or_else(|| "AOT requires a `main` function".to_string())?;
        let mut seen = HashSet::new();
        let mut queue = vec![main];
        while let Some(key) = queue.pop() {
            if !seen.insert(key.clone()) {
                continue;
            }
            let Some(f) = self.program.functions.get(&key) else {
                return Err(format!("AOT cannot find function `{}`", key));
            };
            if let Some(body) = &f.body {
                let mut calls = HashSet::new();
                collect_calls_block(body, self.program, &mut calls);
                for call in calls {
                    if !seen.contains(&call) {
                        queue.push(call);
                    }
                }
            }
        }
        let mut out: Vec<FnDef> = seen
            .into_iter()
            .filter_map(|key| self.program.functions.get(&key).cloned())
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(out)
    }

    fn declare_functions(&mut self) -> Result<(), String> {
        for f in self.reachable.clone() {
            let sig = signature_for(&f, self.call_conv)?;
            let id = self
                .module
                .declare_function(&symbol_for(&f.key), Linkage::Local, &sig)
                .map_err(|e| format!("cannot declare AOT function `{}`: {}", f.key, e))?;
            self.funcs.insert(f.key.clone(), (id, sig));
        }
        Ok(())
    }

    fn compile(mut self) -> Result<Vec<u8>, String> {
        let reachable = self.reachable.clone();
        for f in reachable {
            let (func_id, sig) = self
                .funcs
                .get(&f.key)
                .cloned()
                .ok_or_else(|| format!("AOT function `{}` was not declared", f.key))?;
            let mut ctx = Context::new();
            ctx.func = cranelift_codegen::ir::Function::with_name_signature(
                UserFuncName::user(0, func_id.as_u32()),
                sig.clone(),
            );
            let mut func_ctx = FunctionBuilderContext::new();
            {
                let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
                let mut state = FnState::new();
                self.compile_function_body(&mut builder, &mut state, &f)?;
                builder.seal_all_blocks();
                builder.finalize(self.module.target_config());
            }
            self.module
                .define_function(func_id, &mut ctx)
                .map_err(|e| format!("cannot define AOT function `{}`: {}", f.key, e))?;
        }
        self.emit_main()?;
        let product = self.module.finish();
        product
            .emit()
            .map_err(|e| format!("cannot emit AOT object: {}", e))
    }

    fn compile_function_body(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        f: &FnDef,
    ) -> Result<(), String> {
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let mut index = 0usize;
        for (name, ty) in &f.params {
            let Some(ct) = cl_type(ty)? else {
                continue;
            };
            let param = builder.block_params(entry)[index];
            index += 1;
            let var = state.bind(builder, name, ct);
            builder.def_var(var, param);
        }
        if let Some(body) = &f.body {
            self.compile_block(builder, state, body)?;
        }
        let block = builder.current_block().expect("function block");
        let terminated = builder
            .func
            .layout
            .last_inst(block)
            .map(|inst| builder.func.dfg.insts[inst].opcode().is_terminator())
            .unwrap_or(false);
        if !terminated {
            if let Some(ct) = cl_type(&f.ret)? {
                let zero = match ct {
                    ClTy::F64 => builder.ins().f64const(0.0),
                    _ => builder.ins().iconst(ct.ir(), 0),
                };
                builder.ins().return_(&[zero]);
            } else {
                builder.ins().return_(&[]);
            }
        }
        Ok(())
    }

    fn emit_main(&mut self) -> Result<(), String> {
        let main_key = self
            .program
            .main_key()
            .ok_or_else(|| "AOT requires a `main` function".to_string())?;
        let (user_id, user_sig) = self
            .funcs
            .get(&main_key)
            .cloned()
            .ok_or_else(|| "AOT main was not declared".to_string())?;
        if !user_sig.params.is_empty() {
            return Err("AOT `main` must not take parameters".to_string());
        }
        let mut sig = Signature::new(self.call_conv);
        sig.params.push(AbiParam::new(types::I32));
        sig.params
            .push(AbiParam::new(self.module.target_config().pointer_type()));
        sig.returns.push(AbiParam::new(types::I32));
        let main_id = self
            .module
            .declare_function("main", Linkage::Export, &sig)
            .map_err(|e| format!("cannot declare native main: {}", e))?;
        let mut ctx = Context::new();
        ctx.func = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, main_id.as_u32()),
            sig.clone(),
        );
        let mut func_ctx = FunctionBuilderContext::new();
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
            let entry = builder.create_block();
            builder.append_block_params_for_function_params(entry);
            builder.switch_to_block(entry);

            let run_block = builder.create_block();
            if let Some(plugin) = self.runtime.plugin {
                let exit_block = builder.create_block();
                let call = {
                    let callee = self.module.declare_func_in_func(plugin, builder.func);
                    builder.ins().call(callee, &[])
                };
                let code = builder.inst_results(call)[0];
                let handled = builder.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, code, 0);
                builder.ins().brif(handled, exit_block, &[], run_block, &[]);
                builder.switch_to_block(exit_block);
                builder.ins().return_(&[code]);
            } else {
                builder.ins().jump(run_block, &[]);
            }

            builder.switch_to_block(run_block);
            let call = {
                let callee = self.module.declare_func_in_func(user_id, builder.func);
                builder.ins().call(callee, &[])
            };
            let code = match user_sig.returns.first().map(|p| p.value_type) {
                None => builder.ins().iconst(types::I32, 0),
                Some(types::I8) => {
                    let value = builder.inst_results(call)[0];
                    builder.ins().uextend(types::I32, value)
                }
                Some(types::I64) => {
                    let value = builder.inst_results(call)[0];
                    builder.ins().ireduce(types::I32, value)
                }
                Some(other) => {
                    return Err(format!(
                        "AOT `main` cannot return {} (use void, bool or integer)",
                        other
                    ))
                }
            };
            builder.ins().return_(&[code]);
            builder.seal_all_blocks();
            builder.finalize(self.module.target_config());
        }
        self.module
            .define_function(main_id, &mut ctx)
            .map_err(|e| format!("cannot define native main: {}", e))?;
        Ok(())
    }

    fn compile_block(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        block: &AstBlock,
    ) -> Result<(), String> {
        for stmt in &block.stmts {
            if is_terminated(builder) {
                break;
            }
            self.compile_stmt(builder, state, stmt)?;
        }
        Ok(())
    }

    fn compile_stmt(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        stmt: &Stmt,
    ) -> Result<(), String> {
        match stmt {
            Stmt::Let { name, init, .. } => {
                let ty = self.expr_type(init.id)?;
                let Some(ct) = cl_type(&ty)? else {
                    return Err("AOT cannot bind a void value".to_string());
                };
                let value = self.expr(builder, state, init)?;
                let var = state.bind(builder, name, ct);
                builder.def_var(var, value);
            }
            Stmt::Assign {
                target, op, value, ..
            } => {
                let ExprKind::Ident(name) = &target.kind else {
                    return Err("AOT only supports assignment to local variables".to_string());
                };
                let Some(var) = state.lookup(name) else {
                    return Err(format!("AOT cannot assign unknown variable `{}`", name));
                };
                let rhs = self.expr(builder, state, value)?;
                let result = if *op == AssignOp::Set {
                    rhs
                } else {
                    let lhs = builder.use_var(var);
                    let bin = match op {
                        AssignOp::Add => BinOp::Add,
                        AssignOp::Sub => BinOp::Sub,
                        AssignOp::Mul => BinOp::Mul,
                        AssignOp::Div => BinOp::Div,
                        AssignOp::Mod => BinOp::Mod,
                        AssignOp::Set => unreachable!(),
                    };
                    self.binary(builder, lhs, &self.expr_type(target.id)?, bin, rhs, &self.expr_type(value.id)?)?
                };
                builder.def_var(var, result);
            }
            Stmt::Expr(expr) => {
                self.expr(builder, state, expr)?;
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let condition = self.expr(builder, state, cond)?;
                let then_bb = builder.create_block();
                let else_bb = builder.create_block();
                let merge_bb = builder.create_block();
                builder.ins().brif(condition, then_bb, &[], else_bb, &[]);
                builder.switch_to_block(then_bb);
                state.push_scope();
                self.compile_block(builder, state, then_block)?;
                state.pop_scope();
                jump_if_open(builder, merge_bb);
                builder.switch_to_block(else_bb);
                if let Some(else_block) = else_block {
                    state.push_scope();
                    self.compile_block(builder, state, else_block)?;
                    state.pop_scope();
                }
                jump_if_open(builder, merge_bb);
                builder.switch_to_block(merge_bb);
            }
            Stmt::While { cond, body, .. } => {
                let header = builder.create_block();
                let body_bb = builder.create_block();
                let exit = builder.create_block();
                builder.ins().jump(header, &[]);
                builder.switch_to_block(header);
                let condition = self.expr(builder, state, cond)?;
                builder.ins().brif(condition, body_bb, &[], exit, &[]);
                builder.switch_to_block(body_bb);
                state.loops.push(LoopTargets {
                    break_block: exit,
                    continue_block: header,
                });
                state.push_scope();
                self.compile_block(builder, state, body)?;
                state.pop_scope();
                state.loops.pop();
                jump_if_open(builder, header);
                builder.switch_to_block(exit);
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let start_value = self.expr(builder, state, start)?;
                let end_value = self.expr(builder, state, end)?;
                let index_var = state.bind(builder, var, ClTy::I64);
                builder.def_var(index_var, start_value);
                let end_name = format!("__aot_end_{}", var);
                let end_var = state.bind(builder, &end_name, ClTy::I64);
                builder.def_var(end_var, end_value);
                let header = builder.create_block();
                let body_bb = builder.create_block();
                let step_bb = builder.create_block();
                let exit = builder.create_block();
                builder.ins().jump(header, &[]);
                builder.switch_to_block(header);
                let current = builder.use_var(index_var);
                let limit = builder.use_var(end_var);
                let condition = builder
                    .ins()
                    .icmp(IntCC::SignedLessThan, current, limit);
                builder.ins().brif(condition, body_bb, &[], exit, &[]);
                builder.switch_to_block(body_bb);
                state.loops.push(LoopTargets {
                    break_block: exit,
                    continue_block: step_bb,
                });
                state.push_scope();
                self.compile_block(builder, state, body)?;
                state.pop_scope();
                state.loops.pop();
                jump_if_open(builder, step_bb);
                builder.switch_to_block(step_bb);
                let current = builder.use_var(index_var);
                let one = builder.ins().iconst(types::I64, 1);
                let next = builder.ins().iadd(current, one);
                builder.def_var(index_var, next);
                builder.ins().jump(header, &[]);
                builder.switch_to_block(exit);
            }
            Stmt::Break(_) => {
                let target = state
                    .loops
                    .last()
                    .ok_or_else(|| "AOT `break` outside a loop".to_string())?
                    .break_block;
                builder.ins().jump(target, &[]);
            }
            Stmt::Continue(_) => {
                let target = state
                    .loops
                    .last()
                    .ok_or_else(|| "AOT `continue` outside a loop".to_string())?
                    .continue_block;
                builder.ins().jump(target, &[]);
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    let value = self.expr(builder, state, value)?;
                    builder.ins().return_(&[value]);
                } else {
                    builder.ins().return_(&[]);
                }
            }
            Stmt::Spawn { .. } => {
                return Err("AOT does not support `go`/spawn yet".to_string());
            }
            Stmt::Block(block) => {
                state.push_scope();
                self.compile_block(builder, state, block)?;
                state.pop_scope();
            }
        }
        Ok(())
    }

    fn expr(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        expr: &Expr,
    ) -> Result<Value, String> {
        let ty = self.expr_type(expr.id)?;
        match &expr.kind {
            ExprKind::Int(value) => Ok(builder.ins().iconst(types::I64, *value)),
            ExprKind::Float(value) => Ok(builder.ins().f64const(*value)),
            ExprKind::Bool(value) => Ok(builder.ins().iconst(types::I8, i64::from(*value))),
            ExprKind::Str(segments) => self.string_value(builder, state, segments),
            ExprKind::Ident(name) => {
                if let Some(var) = state.lookup(name) {
                    return Ok(builder.use_var(var));
                }
                match self.program.resolutions.get(expr.id as usize) {
                    Some(Res::Global { .. }) => {
                        Err("AOT does not support mutable globals yet".to_string())
                    }
                    _ => Err(format!("AOT cannot resolve variable `{}`", name)),
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let value = self.expr(builder, state, inner)?;
                match op {
                    UnOp::Neg => match ty {
                        Type::Float(_) | Type::LitFloat(_) => Ok(builder.ins().fneg(value)),
                        _ => Ok(builder.ins().ineg(value)),
                    },
                    UnOp::Not => {
                        let one = builder.ins().iconst(types::I8, 1);
                        Ok(builder.ins().bxor(value, one))
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                if matches!(op, BinOp::And | BinOp::Or) && matches!(ty, Type::Bool) {
                    return self.logical(builder, state, left, right, *op);
                }
                let lhs = self.expr(builder, state, left)?;
                let rhs = self.expr(builder, state, right)?;
                let lhs_ty = self.expr_type(left.id)?;
                let rhs_ty = self.expr_type(right.id)?;
                self.binary(builder, lhs, &lhs_ty, *op, rhs, &rhs_ty)
            }
            ExprKind::Call { callee, args } => {
                self.call(builder, state, expr, callee, args)
            }
            ExprKind::Cast { expr: inner, .. } => {
                let value = self.expr(builder, state, inner)?;
                let from = self.expr_type(inner.id)?;
                let to = self.expr_type(expr.id)?;
                self.cast(builder, value, &from, &to)
            }
            ExprKind::Await(_) => Err("AOT does not support `await` yet".to_string()),
            ExprKind::Range { .. } => Err("AOT ranges are only supported in `for`".to_string()),
            ExprKind::Field { .. } => Err("AOT does not support field access yet".to_string()),
            ExprKind::Index { .. } => Err("AOT does not support indexing yet".to_string()),
            ExprKind::Array(_) => Err("AOT does not support arrays yet".to_string()),
            ExprKind::StructLit { .. } => Err("AOT does not support classes yet".to_string()),
        }
    }

    fn call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        call_expr: &Expr,
        _callee: &Expr,
        args: &[Expr],
    ) -> Result<Value, String> {
        match self.program.resolutions.get(call_expr.id as usize) {
            Some(Res::Fn { module, name, .. }) => {
                let key = format!("m{}::{}", module, name);
                let (func_id, sig) = self
                    .funcs
                    .get(&key)
                    .cloned()
                    .ok_or_else(|| format!("AOT function `{}` was not compiled", key))?;
                if sig.params.len() != args.len() {
                    return Err(format!("AOT call arity mismatch for `{}`", key));
                }
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.expr(builder, state, arg)?);
                }
                let callee = self.module.declare_func_in_func(func_id, builder.func);
                let call = builder.ins().call(callee, &values);
                Ok(builder
                    .inst_results(call)
                    .first()
                    .copied()
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)))
            }
            Some(Res::Builtin { name }) => {
                self.builtin_call(builder, state, name, args)
            }
            Some(Res::UserMethod { .. }) | Some(Res::Method { .. }) | Some(Res::InterfaceMethod { .. }) => {
                Err("AOT does not support methods yet".to_string())
            }
            _ => Err("AOT cannot resolve this call target".to_string()),
        }
    }

    fn builtin_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        args: &[Expr],
    ) -> Result<Value, String> {
        let (println, supported) = match name {
            "io.println" => (true, true),
            "io.print" => (false, true),
            _ => (false, false),
        };
        if !supported {
            return Err(format!("AOT does not support builtin `{}` yet", name));
        }
        if args.is_empty() {
            return Err(format!("AOT `{}` needs one argument", name));
        }
        if args.len() != 1 {
            return Err(format!("AOT `{}` takes one argument", name));
        }
        let value = self.expr(builder, state, &args[0])?;
        let ty = self.expr_type(args[0].id)?;
        let func = match (&ty, println) {
            (Type::Str, true) => self.runtime.println_str,
            (Type::Str, false) => self.runtime.print_str,
            (Type::Float(_) | Type::LitFloat(_), true) => self.runtime.println_float,
            (Type::Float(_) | Type::LitFloat(_), false) => self.runtime.print_float,
            (Type::Bool, true) => self.runtime.println_bool,
            (Type::Bool, false) => self.runtime.print_bool,
            (Type::Int(_) | Type::UInt(_) | Type::LitInt(_), true) => self.runtime.println_int,
            (Type::Int(_) | Type::UInt(_) | Type::LitInt(_), false) => self.runtime.print_int,
            _ => {
                return Err(format!(
                    "AOT `{}` does not support argument type `{}`",
                    name, ty
                ))
            }
        };
        let callee = self.module.declare_func_in_func(func, builder.func);
        builder.ins().call(callee, &[value]);
        Ok(builder.ins().iconst(types::I64, 0))
    }

    fn binary(
        &mut self,
        builder: &mut FunctionBuilder,
        lhs: Value,
        lhs_ty: &Type,
        op: BinOp,
        rhs: Value,
        _rhs_ty: &Type,
    ) -> Result<Value, String> {
        if matches!(lhs_ty, Type::Str) {
            return self.string_binary(builder, lhs, op, rhs);
        }
        if matches!(lhs_ty, Type::Float(_) | Type::LitFloat(_)) {
            return Ok(match op {
                BinOp::Add => builder.ins().fadd(lhs, rhs),
                BinOp::Sub => builder.ins().fsub(lhs, rhs),
                BinOp::Mul => builder.ins().fmul(lhs, rhs),
                BinOp::Div => builder.ins().fdiv(lhs, rhs),
                BinOp::Eq => builder.ins().fcmp(FloatCC::Equal, lhs, rhs),
                BinOp::Ne => builder.ins().fcmp(FloatCC::NotEqual, lhs, rhs),
                BinOp::Lt => builder.ins().fcmp(FloatCC::LessThan, lhs, rhs),
                BinOp::Le => builder.ins().fcmp(FloatCC::LessThanOrEqual, lhs, rhs),
                BinOp::Gt => builder.ins().fcmp(FloatCC::GreaterThan, lhs, rhs),
                BinOp::Ge => builder.ins().fcmp(FloatCC::GreaterThanOrEqual, lhs, rhs),
                BinOp::Mod => return Err("AOT does not support float modulo".to_string()),
                BinOp::And | BinOp::Or => {
                    return Err("AOT boolean operators need bool operands".to_string())
                }
            });
        }
        Ok(match op {
            BinOp::Add => builder.ins().iadd(lhs, rhs),
            BinOp::Sub => builder.ins().isub(lhs, rhs),
            BinOp::Mul => builder.ins().imul(lhs, rhs),
            BinOp::Div => builder.ins().sdiv(lhs, rhs),
            BinOp::Mod => builder.ins().srem(lhs, rhs),
            BinOp::Eq => builder.ins().icmp(IntCC::Equal, lhs, rhs),
            BinOp::Ne => builder.ins().icmp(IntCC::NotEqual, lhs, rhs),
            BinOp::Lt => builder.ins().icmp(IntCC::SignedLessThan, lhs, rhs),
            BinOp::Le => builder.ins().icmp(IntCC::SignedLessThanOrEqual, lhs, rhs),
            BinOp::Gt => builder.ins().icmp(IntCC::SignedGreaterThan, lhs, rhs),
            BinOp::Ge => builder.ins().icmp(IntCC::SignedGreaterThanOrEqual, lhs, rhs),
            BinOp::And => builder.ins().band(lhs, rhs),
            BinOp::Or => builder.ins().bor(lhs, rhs),
        })
    }

    fn string_binary(
        &mut self,
        builder: &mut FunctionBuilder,
        lhs: Value,
        op: BinOp,
        rhs: Value,
    ) -> Result<Value, String> {
        match op {
            BinOp::Add => {
                let callee = self.module.declare_func_in_func(self.runtime.str_concat, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                Ok(builder.inst_results(call)[0])
            }
            BinOp::Eq | BinOp::Ne => {
                let callee = self.module.declare_func_in_func(self.runtime.str_eq, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                let eq = builder.inst_results(call)[0];
                if op == BinOp::Ne {
                    Ok(builder.ins().icmp_imm_s(IntCC::Equal, eq, 0))
                } else {
                    Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, eq, 0))
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let callee = self.module.declare_func_in_func(self.runtime.str_cmp, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                let cmp = builder.inst_results(call)[0];
                Ok(match op {
                    BinOp::Lt => builder.ins().icmp_imm_s(IntCC::SignedLessThan, cmp, 0),
                    BinOp::Le => builder.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, cmp, 0),
                    BinOp::Gt => builder.ins().icmp_imm_s(IntCC::SignedGreaterThan, cmp, 0),
                    BinOp::Ge => builder.ins().icmp_imm_s(IntCC::SignedGreaterThanOrEqual, cmp, 0),
                    _ => unreachable!(),
                })
            }
            _ => Err("AOT strings only support + and comparisons".to_string()),
        }
    }

    fn logical(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        left: &Expr,
        right: &Expr,
        op: BinOp,
    ) -> Result<Value, String> {
        let lhs = self.expr(builder, state, left)?;
        let rhs_block = builder.create_block();
        let end_block = builder.create_block();
        builder.append_block_param(end_block, types::I8);
        if op == BinOp::And {
            builder
                .ins()
                .brif(lhs, rhs_block, &[], end_block, &[BlockArg::Value(lhs)]);
        } else {
            builder
                .ins()
                .brif(lhs, end_block, &[BlockArg::Value(lhs)], rhs_block, &[]);
        }
        builder.switch_to_block(rhs_block);
        let rhs = self.expr(builder, state, right)?;
        builder.ins().jump(end_block, &[BlockArg::Value(rhs)]);
        builder.switch_to_block(end_block);
        Ok(builder.block_params(end_block)[0])
    }

    fn cast(
        &mut self,
        builder: &mut FunctionBuilder,
        value: Value,
        from: &Type,
        to: &Type,
    ) -> Result<Value, String> {
        match (from, to) {
            (_, Type::Float(_) | Type::LitFloat(_)) => match from {
                Type::Float(_) | Type::LitFloat(_) => Ok(value),
                Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => {
                    Ok(builder.ins().fcvt_from_sint(types::F64, value))
                }
                Type::Bool => {
                    let wide = builder.ins().uextend(types::I64, value);
                    Ok(builder.ins().fcvt_from_sint(types::F64, wide))
                }
                _ => Err("AOT cannot cast this value to float".to_string()),
            },
            (_, Type::Int(_) | Type::UInt(_) | Type::LitInt(_)) => match from {
                Type::Float(_) | Type::LitFloat(_) => {
                    Ok(builder.ins().fcvt_to_sint(types::I64, value))
                }
                Type::Bool => Ok(builder.ins().uextend(types::I64, value)),
                Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => Ok(value),
                _ => Err("AOT cannot cast this value to int".to_string()),
            },
            (_, Type::Bool) => match from {
                Type::Bool => Ok(value),
                Type::Int(_) | Type::UInt(_) | Type::LitInt(_) | Type::Float(_) | Type::LitFloat(_) => {
                    Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0))
                }
                _ => Err("AOT cannot cast this value to bool".to_string()),
            },
            _ => Err("AOT does not support this cast".to_string()),
        }
    }

    fn string_value(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        segments: &[StrSeg],
    ) -> Result<Value, String> {
        let mut acc: Option<Value> = None;
        for segment in segments {
            let part = match segment {
                StrSeg::Text(text) => self.make_string(builder, text.as_bytes()),
                StrSeg::Expr(expr) => {
                    let value = self.expr(builder, state, expr)?;
                    Ok(self.to_string(builder, value, &self.expr_type(expr.id)?)?)
                }
            };
            acc = Some(match acc {
                None => part?,
                Some(previous) => {
                    let callee = self
                        .module
                        .declare_func_in_func(self.runtime.str_concat, builder.func);
                    let call = builder.ins().call(callee, &[previous, part?]);
                    builder.inst_results(call)[0]
                }
            });
        }
        acc.map_or_else(|| self.make_string(builder, b""), Ok)
    }

    fn to_string(
        &mut self,
        builder: &mut FunctionBuilder,
        value: Value,
        ty: &Type,
    ) -> Result<Value, String> {
        let func = match ty {
            Type::Str => return Ok(value),
            Type::Bool => self.runtime.str_from_bool,
            Type::Float(_) | Type::LitFloat(_) => self.runtime.str_from_float,
            Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => self.runtime.str_from_int,
            _ => {
                return Err(format!(
                    "AOT cannot interpolate value of type `{}`",
                    ty
                ))
            }
        };
        let callee = self.module.declare_func_in_func(func, builder.func);
        let call = builder.ins().call(callee, &[value]);
        Ok(builder.inst_results(call)[0])
    }

    fn make_string(&mut self, builder: &mut FunctionBuilder, bytes: &[u8]) -> Result<Value, String> {
        let name = format!(".wang.str.{}", self.strings);
        self.strings += 1;
        let data_id = self
            .module
            .declare_data(&name, Linkage::Local, false, false)
            .map_err(|e| format!("cannot declare AOT string data: {}", e))?;
        let mut desc = DataDescription::new();
        desc.define(bytes.to_vec().into_boxed_slice());
        self.module
            .define_data(data_id, &desc)
            .map_err(|e| format!("cannot define AOT string data: {}", e))?;
        let ptr_ty = self.module.target_config().pointer_type();
        let global = self.module.declare_data_in_func(data_id, builder.func);
        let ptr = builder.ins().symbol_value(ptr_ty, global);
        let len = builder.ins().iconst(ptr_ty, bytes.len() as i64);
        let callee = self
            .module
            .declare_func_in_func(self.runtime.str_new, builder.func);
        let call = builder.ins().call(callee, &[ptr, len]);
        Ok(builder.inst_results(call)[0])
    }

    fn expr_type(&self, id: u32) -> Result<Type, String> {
        self.program
            .types
            .get(id as usize)
            .cloned()
            .ok_or_else(|| format!("AOT missing type for expression {}", id))
    }
}

fn collect_calls_block(block: &AstBlock, program: &CheckedProject, calls: &mut HashSet<String>) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { init, .. } => collect_calls_expr(init, program, calls),
            Stmt::Assign { target, value, .. } => {
                collect_calls_expr(target, program, calls);
                collect_calls_expr(value, program, calls);
            }
            Stmt::Expr(expr) => collect_calls_expr(expr, program, calls),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                collect_calls_expr(cond, program, calls);
                collect_calls_block(then_block, program, calls);
                if let Some(block) = else_block {
                    collect_calls_block(block, program, calls);
                }
            }
            Stmt::While { cond, body, .. } => {
                collect_calls_expr(cond, program, calls);
                collect_calls_block(body, program, calls);
            }
            Stmt::For {
                start, end, body, ..
            } => {
                collect_calls_expr(start, program, calls);
                collect_calls_expr(end, program, calls);
                collect_calls_block(body, program, calls);
            }
            Stmt::Return { value: Some(value), .. } => collect_calls_expr(value, program, calls),
            Stmt::Spawn { call, .. } => collect_calls_expr(call, program, calls),
            Stmt::Block(block) => collect_calls_block(block, program, calls),
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return { value: None, .. } => {}
        }
    }
}

fn collect_calls_expr(expr: &Expr, program: &CheckedProject, calls: &mut HashSet<String>) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let Some(Res::Fn { module, name, .. }) = program.resolutions.get(expr.id as usize) {
                calls.insert(format!("m{}::{}", module, name));
            }
            collect_calls_expr(callee, program, calls);
            for arg in args {
                collect_calls_expr(arg, program, calls);
            }
        }
        ExprKind::Unary { expr, .. } => collect_calls_expr(expr, program, calls),
        ExprKind::Await(expr) => collect_calls_expr(expr, program, calls),
        ExprKind::Binary { left, right, .. } => {
            collect_calls_expr(left, program, calls);
            collect_calls_expr(right, program, calls);
        }
        ExprKind::Range { start, end } => {
            collect_calls_expr(start, program, calls);
            collect_calls_expr(end, program, calls);
        }
        ExprKind::Field { base, .. } => collect_calls_expr(base, program, calls),
        ExprKind::Index { base, index } => {
            collect_calls_expr(base, program, calls);
            collect_calls_expr(index, program, calls);
        }
        ExprKind::Array(items) => {
            for item in items {
                collect_calls_expr(item, program, calls);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, value) in fields {
                collect_calls_expr(value, program, calls);
            }
        }
        ExprKind::Cast { expr, .. } => collect_calls_expr(expr, program, calls),
        ExprKind::Str(segments) => {
            for segment in segments {
                if let StrSeg::Expr(expr) = segment {
                    collect_calls_expr(expr, program, calls);
                }
            }
        }
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {}
    }
}
pub fn build_bin(
    build: &Build,
    out: Option<&Path>,
    plugins: bool,
    target: Option<&str>,
) -> Result<PathBuf, String> {
    let host = Triple::host();
    let triple = match target {
        Some(raw) => raw
            .parse::<Triple>()
            .map_err(|e| format!("invalid AOT target `{}`: {}", raw, e))?,
        None => host.clone(),
    };
    let cross = triple != host;
    if cross && plugins {
        return Err(
            "cross builds require `--no-plugins` unless a target plugin host is provided"
                .to_string(),
        );
    }
    let dir = out
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| build.root.join("build"));
    fs::create_dir_all(&dir)
        .map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    let stem = sanitize_file(&build.name);
    let compiler = AotCompiler::new(&build.program, plugins, target)?;
    let object = compiler.compile()?;
    let host = if plugins { host_runtime_path() } else { None };
    let obj_name = if triple.binary_format == BinaryFormat::Coff {
        format!("{}.obj", stem)
    } else {
        format!("{}.o", stem)
    };
    let obj_path = dir.join(obj_name);
    fs::write(&obj_path, object)
        .map_err(|e| format!("cannot write {}: {}", obj_path.display(), e))?;
    let suffix = if triple.operating_system == OperatingSystem::Windows {
        ".exe"
    } else {
        ""
    };
    let exe_path = dir.join(format!("{}{}", stem, suffix));
    link(
        &obj_path,
        &exe_path,
        &dir,
        plugins,
        &triple,
        cross,
        host.is_some(),
    )?;
    match host {
        Some(host) => append_host(&exe_path, &host)?,
        None if plugins => {
            eprintln!(
                "wang-aot: warning: plugin host not found next to the CLI; \
                 the AOT binary will look for it beside the executable"
            );
            copy_host_runtime(&dir);
        }
        None => {}
    }
    Ok(exe_path)
}

fn sanitize_file(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "wang-app".to_string()
    } else {
        out
    }
}

fn link(
    obj: &Path,
    exe: &Path,
    dir: &Path,
    plugins: bool,
    target: &Triple,
    cross: bool,
    appended_host: bool,
) -> Result<(), String> {
    let cache = dir.join(".wang-aot");
    fs::create_dir_all(&cache)
        .map_err(|e| format!("cannot create AOT cache {}: {}", cache.display(), e))?;
    let runtime_c = cache.join("runtime.c");
    if !runtime_c.is_file() {
        fs::write(&runtime_c, RUNTIME_C)
            .map_err(|e| format!("cannot write {}: {}", runtime_c.display(), e))?;
    }
    let obj_ext = if target.binary_format == BinaryFormat::Coff {
        "obj"
    } else {
        "o"
    };
    let runtime_obj = cache.join(format!(
        "runtime_{}_{}{}.{}",
        target_label(target),
        if plugins { "plugins" } else { "noplugins" },
        if appended_host { "_appended" } else { "" },
        obj_ext
    ));
    if !runtime_obj.is_file() {
        let mut defines = Vec::new();
        if plugins {
            defines.push("WANG_PLUGINS");
        }
        if appended_host {
            defines.push("WANG_HOST_APPENDED");
        }
        compile_c(&runtime_c, &runtime_obj, &defines, target, cross)?;
    }

    if cross {
        cross_link(obj, exe, &runtime_obj, target)?;
    } else {
        #[cfg(windows)]
        {
            let vcvars = find_vcvars().ok_or_else(|| {
                "cannot find Visual Studio vcvars64.bat; install MSVC Build Tools".to_string()
            })?;
            let bat = cache.join("link.bat");
            let script = format!(
                "@echo off\r\ncall \"{}\" >nul\r\ncl /nologo /O2 /DNDEBUG \"{}\" \"{}\" /Fe:\"{}\"\r\n",
                plain(&vcvars),
                plain(obj),
                plain(&runtime_obj),
                plain(exe)
            );
            fs::write(&bat, script)
                .map_err(|e| format!("cannot write {}: {}", bat.display(), e))?;
            let output = Command::new("cmd")
                .arg("/C")
                .arg(plain(&bat))
                .output()
                .map_err(|e| format!("cannot run MSVC linker: {}", e))?;
            if !output.status.success() {
                return Err(format!(
                    "AOT link failed:\n{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
        }

        #[cfg(not(windows))]
        {
            let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
            let mut command = Command::new(&cc);
            command
                .arg("-O2")
                .arg("-DNDEBUG")
                .arg(obj)
                .arg(&runtime_obj)
                .arg("-o")
                .arg(exe);
            if cfg!(target_os = "linux") {
                command.arg("-no-pie").arg("-lm").arg("-ldl").arg("-lpthread");
            }
            let output = command
                .output()
                .map_err(|e| format!("cannot run {}: {}", cc, e))?;
            if !output.status.success() {
                return Err(format!(
                    "AOT link failed:\n{}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
        }
    }
    if !exe.is_file() {
        return Err(format!("AOT link produced no executable at {}", exe.display()));
    }
    Ok(())
}

fn cross_link(obj: &Path, exe: &Path, runtime_obj: &Path, target: &Triple) -> Result<(), String> {
    let cc = target_cc(target);
    let mut command = Command::new(&cc);
    if cc.contains("clang") {
        command.arg(format!("--target={}", target));
    }
    command
        .arg("-O2")
        .arg("-DNDEBUG")
        .arg(obj)
        .arg(runtime_obj)
        .arg("-o")
        .arg(exe);
    match target.operating_system {
        OperatingSystem::Linux => {
            command.arg("-no-pie").arg("-lm").arg("-ldl").arg("-lpthread");
        }
        OperatingSystem::Windows => {
            command.arg("-lkernel32");
        }
        _ => {}
    }
    let output = command
        .output()
        .map_err(|e| format!("cannot run cross linker {}: {} (set TARGET_CC)", cc, e))?;
    if !output.status.success() {
        return Err(format!(
            "AOT cross link for {} failed:\n{}",
            target,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

fn compile_c(
    source: &Path,
    object: &Path,
    defines: &[&str],
    target: &Triple,
    cross: bool,
) -> Result<(), String> {
    if cross {
        let cc = target_cc(target);
        let mut command = Command::new(&cc);
        if cc.contains("clang") {
            command.arg(format!("--target={}", target));
        }
        command.arg("-O2").arg("-DNDEBUG");
        for define in defines {
            command.arg(format!("-D{}", define));
        }
        command.arg("-c").arg(source).arg("-o").arg(object);
        let output = command
            .output()
            .map_err(|e| format!("cannot run cross C compiler {}: {} (set TARGET_CC)", cc, e))?;
        if !output.status.success() {
            return Err(format!(
                "AOT cross runtime build for {} failed:\n{}",
                target,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        return Ok(());
    }

    #[cfg(windows)]
    {
        let vcvars = find_vcvars().ok_or_else(|| {
            "cannot find Visual Studio vcvars64.bat; install MSVC Build Tools".to_string()
        })?;
        let bat = object.with_extension("build.bat");
        let define = defines
            .iter()
            .map(|define| format!(" /D{}", define))
            .collect::<String>();
        let script = format!(
            "@echo off\r\ncall \"{}\" >nul\r\ncl /nologo /O2 /TC{} /c \"{}\" /Fo:\"{}\"\r\n",
            plain(&vcvars),
            define,
            plain(source),
            plain(object)
        );
        fs::write(&bat, script)
            .map_err(|e| format!("cannot write {}: {}", bat.display(), e))?;
        let output = Command::new("cmd")
            .arg("/C")
            .arg(plain(&bat))
            .output()
            .map_err(|e| format!("cannot run MSVC runtime build: {}", e))?;
        if !output.status.success() {
            return Err(format!(
                "AOT runtime build failed:\n{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }

    #[cfg(not(windows))]
    {
        let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
        let mut command = Command::new(&cc);
        command.arg("-O2").arg("-DNDEBUG");
        for define in defines {
            command.arg(format!("-D{}", define));
        }
        command.arg("-c").arg(source).arg("-o").arg(object);
        let output = command
            .output()
            .map_err(|e| format!("cannot run {}: {}", cc, e))?;
        if !output.status.success() {
            return Err(format!(
                "AOT runtime build failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    Ok(())
}

fn target_label(target: &Triple) -> String {
    target
        .to_string()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

fn target_cc(target: &Triple) -> String {
    if let Ok(cc) = std::env::var("TARGET_CC") {
        if !cc.trim().is_empty() {
            return cc;
        }
    }
    let key = format!("CC_{}", target_label(target));
    if let Ok(cc) = std::env::var(&key) {
        if !cc.trim().is_empty() {
            return cc;
        }
    }
    "cc".to_string()
}
fn is_terminated(builder: &FunctionBuilder) -> bool {
    let Some(block) = builder.current_block() else {
        return false;
    };
    builder
        .func
        .layout
        .last_inst(block)
        .map(|inst| builder.func.dfg.insts[inst].opcode().is_terminator())
        .unwrap_or(false)
}

fn jump_if_open(builder: &mut FunctionBuilder, target: Block) {
    if !is_terminated(builder) {
        builder.ins().jump(target, &[]);
    }
}

fn plain(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix("\\\\?\\").unwrap_or(&text).to_string()
}

fn find_vcvars() -> Option<PathBuf> {
    let vswhere = PathBuf::from(std::env::var("ProgramFiles(x86)").ok()?)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let output = Command::new(vswhere)
        .args(["-latest", "-property", "installationPath"])
        .output()
        .ok()?;
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if root.is_empty() {
        return None;
    }
    let path = PathBuf::from(root).join("VC/Auxiliary/Build/vcvars64.bat");
    path.is_file().then_some(path)
}

fn host_runtime_file() -> &'static str {
    if cfg!(windows) {
        "wang_host.dll"
    } else if cfg!(target_os = "macos") {
        "libwang_host.dylib"
    } else {
        "libwang_host.so"
    }
}

fn host_runtime_path() -> Option<PathBuf> {
    let file = host_runtime_file();
    std::env::var("WANG_HOST_RUNTIME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|parent| parent.join(file)))
        })
        .filter(|path| path.is_file())
}

fn append_host(exe: &Path, host: &Path) -> Result<(), String> {
    use std::io::Write;

    let bytes = fs::read(host)
        .map_err(|e| format!("cannot read plugin host {}: {}", host.display(), e))?;
    if bytes.is_empty() {
        return Err(format!("plugin host {} is empty", host.display()));
    }
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(exe)
        .map_err(|e| format!("cannot append plugin host to {}: {}", exe.display(), e))?;
    file.write_all(&bytes)
        .and_then(|_| file.write_all(&(bytes.len() as u64).to_le_bytes()))
        .and_then(|_| file.write_all(b"WANGHOST"))
        .map_err(|e| format!("cannot append plugin host to {}: {}", exe.display(), e))?;
    Ok(())
}

fn copy_host_runtime(dir: &Path) {
    let file = host_runtime_file();
    if let Some(source) = host_runtime_path() {
        let target = dir.join(file);
        if source != target {
            if let Err(error) = fs::copy(&source, &target) {
                eprintln!(
                    "wang-aot: warning: cannot copy plugin host {}: {}",
                    source.display(),
                    error
                );
            }
        }
    }
}
