//! Cranelift AOT backend for Wang.
//!
//! This is the first vertical slice of the Go-style `build-bin` path:
//! control flow, scalar values, strings, user functions and `io.print*`
//! are compiled to native code and linked with a small C runtime. Unsupported
//! language features fail at build time instead of silently falling back to
//! the interpreter.

use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::hash::{Hash, Hasher};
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
use cranelift_module::{default_libcall_names, DataDescription, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use target_lexicon::{BinaryFormat, OperatingSystem, Triple};
use wang_core::ast::{AssignOp, BinOp, Block as AstBlock, Expr, ExprKind, Stmt, StrSeg, UnOp};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::driver::Build;
use wang_core::types::Type;

mod linker;

const RUNTIME_C: &str = include_str!("runtime.c");

/// Why a native `build-bin` build failed.
///
/// The CLI uses [`AotError::is_degradable_to_vm`] to decide whether the
/// zero-toolchain interpreter bundle may be produced. Classification is
/// structural; callers MUST NOT guess it from error text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AotErrorKind {
    /// The source uses a language feature the native backend cannot compile.
    ///
    /// NOT degradable: the gap is real and hiding it behind an interpreter
    /// bundle would mask a native-backend limitation. The CLI must surface
    /// this error; an explicit `--vm` flag chosen before the build may
    /// still produce a VM bundle.
    UnsupportedFeature,
    /// No C compiler / linker / MSVC environment could be located.
    ///
    /// Degradable: the VM bundle embeds the interpreter and needs no host
    /// toolchain at all.
    ToolchainMissing,
    /// The toolchain was found, but the compile/link command failed.
    ///
    /// Degradable; the CLI should still forward the toolchain stderr.
    ToolchainFailure,
    /// Failure inside wang's own in-tree linker / artifact writer.
    ///
    /// NOT degradable: this is an unfinished piece or a bug in wang, not a
    /// missing host toolchain. Falling back to a VM bundle would hide the
    /// defect, so the CLI must surface it loudly.
    LinkerInternal,
    /// Invalid target, bad configuration, or unrelated I/O failure.
    Config,
}

/// Structured native-build failure with an optional actionable suggestion.
#[derive(Clone, Debug)]
pub struct AotError {
    kind: AotErrorKind,
    message: String,
    suggestion: Option<String>,
}

impl AotError {
    pub fn new(kind: AotErrorKind, message: impl Into<String>, suggestion: Option<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            suggestion,
        }
    }

    /// A language feature the native backend cannot compile.
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(AotErrorKind::UnsupportedFeature, message, None)
    }

    /// A missing compiler / linker / SDK, with remediation steps.
    pub fn toolchain_missing(message: impl Into<String>, suggestion: impl Into<String>) -> Self {
        Self::new(
            AotErrorKind::ToolchainMissing,
            message,
            Some(suggestion.into()),
        )
    }

    /// The located toolchain failed during compile/link.
    pub fn toolchain_failure(message: impl Into<String>) -> Self {
        Self::new(AotErrorKind::ToolchainFailure, message, None)
    }

    /// Failure of wang's own in-tree linker / native artifact writer.
    pub fn linker_internal(message: impl Into<String>) -> Self {
        Self::new(AotErrorKind::LinkerInternal, message, None)
    }

    /// Invalid target / configuration / I/O failure.
    pub fn config(message: impl Into<String>) -> Self {
        Self::new(AotErrorKind::Config, message, None)
    }

    pub fn kind(&self) -> AotErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn suggestion(&self) -> Option<&str> {
        self.suggestion.as_deref()
    }

    /// Whether the CLI may fall back to the zero-toolchain VM bundle.
    ///
    /// Only toolchain problems are degradable; an unsupported language
    /// feature or a configuration error must fail the native build loudly.
    pub fn is_degradable_to_vm(&self) -> bool {
        matches!(self.kind, AotErrorKind::ToolchainMissing | AotErrorKind::ToolchainFailure)
    }
}

impl fmt::Display for AotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(suggestion) = &self.suggestion {
            write!(f, "\n\n{}", suggestion)?;
        }
        Ok(())
    }
}

impl Error for AotError {}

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
        Type::Channel(_) | Type::Task | Type::Cancellation => ClTy::I64,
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
        let ct = cl_type(ty)?
            .ok_or_else(|| format!("AOT function `{}` has a void parameter `{}`", f.name, name))?;
        sig.params.push(AbiParam::new(ct.ir()));
    }
    if let Some(ct) = cl_type(&f.ret)? {
        sig.returns.push(AbiParam::new(ct.ir()));
    }
    Ok(sig)
}

fn c_type_for(ty: &Type) -> Result<&'static str, String> {
    Ok(match ty {
        Type::Void => "void",
        Type::Bool => "int8_t",
        Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => "int64_t",
        Type::Float(_) | Type::LitFloat(_) => "double",
        Type::Str | Type::Channel(_) | Type::Task | Type::Cancellation => "int64_t",
        other => {
            return Err(format!(
                "AOT task entry cannot marshal parameter type `{}` yet",
                other
            ))
        }
    })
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
    channel_create: FuncId,
    channel_send: FuncId,
    channel_try_send: FuncId,
    channel_receive: FuncId,
    channel_try_receive: FuncId,
    channel_receive_or: FuncId,
    channel_close: FuncId,
    channel_closed: FuncId,
    channel_len: FuncId,
    channel_capacity: FuncId,
    task_ctx_new: FuncId,
    task_spawn: FuncId,
    task_spawn_detached: FuncId,
    task_cancel: FuncId,
    task_join: FuncId,
    task_done: FuncId,
    task_completed: FuncId,
    task_cancelled: FuncId,
    token_new: FuncId,
    token_cancel: FuncId,
    token_cancelled: FuncId,
    token_check: FuncId,
    cancel_check: FuncId,
    sleep_ms: FuncId,
    now_ms: FuncId,
    fail: FuncId,
    test_run: FuncId,
    hex_encode: FuncId,
    hex_decode: FuncId,
    plugin: Option<FuncId>,
}

impl Runtime {
    fn declare(
        module: &mut ObjectModule,
        call_conv: CallConv,
        plugins: bool,
    ) -> Result<Self, String> {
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
            channel_create: declare("wang_channel_create", &[types::I64], &[types::I64])?,
            channel_send: declare(
                "wang_channel_send",
                &[types::I64, types::I64],
                &[types::I64],
            )?,
            channel_try_send: declare(
                "wang_channel_try_send",
                &[types::I64, types::I64],
                &[types::I64],
            )?,
            channel_receive: declare("wang_channel_receive", &[types::I64], &[types::I64])?,
            channel_try_receive: declare("wang_channel_try_receive", &[types::I64], &[types::I64])?,
            channel_receive_or: declare(
                "wang_channel_receive_or",
                &[types::I64, types::I64],
                &[types::I64],
            )?,
            channel_close: declare("wang_channel_close", &[types::I64], &[types::I64])?,
            channel_closed: declare("wang_channel_closed", &[types::I64], &[types::I64])?,
            channel_len: declare("wang_channel_len", &[types::I64], &[types::I64])?,
            channel_capacity: declare("wang_channel_capacity", &[types::I64], &[types::I64])?,
            task_ctx_new: declare(
                "wang_task_ctx_new",
                &[types::I64, types::I64, types::I64, types::I64, types::I64],
                &[types::I64],
            )?,
            task_spawn: declare(
                "wang_task_spawn",
                &[types::I64, types::I64, types::I64],
                &[types::I64],
            )?,
            task_spawn_detached: declare(
                "wang_task_spawn_detached",
                &[types::I64, types::I64],
                &[types::I64],
            )?,
            task_cancel: declare("wang_task_cancel", &[types::I64], &[types::I64])?,
            task_join: declare("wang_task_join", &[types::I64], &[types::I64])?,
            task_done: declare("wang_task_done", &[types::I64], &[types::I64])?,
            task_completed: declare("wang_task_completed", &[types::I64], &[types::I64])?,
            task_cancelled: declare("wang_task_cancelled", &[types::I64], &[types::I64])?,
            token_new: declare("wang_token_new", &[], &[types::I64])?,
            token_cancel: declare("wang_token_cancel", &[types::I64], &[types::I64])?,
            token_cancelled: declare("wang_token_cancelled", &[types::I64], &[types::I64])?,
            token_check: declare("wang_token_check", &[types::I64], &[types::I64])?,
            cancel_check: declare("wang_cancel_check", &[], &[types::I64])?,
            sleep_ms: declare("wang_sleep_ms", &[types::I64], &[])?,
            now_ms: declare("wang_now_ms", &[], &[types::I64])?,
            fail: declare("wang_fail", &[ptr, types::I64], &[])?,
            test_run: declare("wang_test_run", &[ptr, ptr], &[types::I32])?,
            hex_encode: declare("wang_hex_encode", &[ptr], &[ptr])?,
            hex_decode: declare("wang_hex_decode", &[ptr], &[ptr])?,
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
    cancel_block: Option<Block>,
}

impl FnState {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
            cancel_block: None,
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
    thunks: String,
    thunk_count: u32,
    thunk_ids: HashMap<String, FuncId>,
    test_mode: bool,
    test_entries: Vec<(String, String)>,
}

impl<'a> AotCompiler<'a> {
    fn new(
        program: &'a CheckedProject,
        plugins: bool,
        target: Option<&str>,
        test_entries: Vec<(String, String)>,
    ) -> Result<Self, String> {
        let test_mode = !test_entries.is_empty();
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
                channel_create: FuncId::from_u32(0),
                channel_send: FuncId::from_u32(0),
                channel_try_send: FuncId::from_u32(0),
                channel_receive: FuncId::from_u32(0),
                channel_try_receive: FuncId::from_u32(0),
                channel_receive_or: FuncId::from_u32(0),
                channel_close: FuncId::from_u32(0),
                channel_closed: FuncId::from_u32(0),
                channel_len: FuncId::from_u32(0),
                channel_capacity: FuncId::from_u32(0),
                task_ctx_new: FuncId::from_u32(0),
                task_spawn: FuncId::from_u32(0),
                task_spawn_detached: FuncId::from_u32(0),
                task_cancel: FuncId::from_u32(0),
                task_join: FuncId::from_u32(0),
                task_done: FuncId::from_u32(0),
                task_completed: FuncId::from_u32(0),
                task_cancelled: FuncId::from_u32(0),
                token_new: FuncId::from_u32(0),
                token_cancel: FuncId::from_u32(0),
                token_cancelled: FuncId::from_u32(0),
                token_check: FuncId::from_u32(0),
                cancel_check: FuncId::from_u32(0),
                sleep_ms: FuncId::from_u32(0),
                now_ms: FuncId::from_u32(0),
                fail: FuncId::from_u32(0),
                test_run: FuncId::from_u32(0),
                hex_encode: FuncId::from_u32(0),
                hex_decode: FuncId::from_u32(0),
                plugin: None,
            },
            reachable: Vec::new(),
            strings: 0,
            thunks: String::new(),
            thunk_count: 0,
            thunk_ids: HashMap::new(),
            test_mode,
            test_entries,
        };
        compiler.runtime = Runtime::declare(&mut compiler.module, call_conv, plugins)?;
        compiler.reachable = compiler.collect_reachable()?;
        compiler.declare_functions()?;
        Ok(compiler)
    }

    fn collect_reachable(&self) -> Result<Vec<FnDef>, String> {
        let roots: Vec<String> = if self.test_mode {
            self.test_entries.iter().map(|(key, _)| key.clone()).collect()
        } else {
            let main = self
                .program
                .main_key()
                .ok_or_else(|| "AOT requires a `main` function".to_string())?;
            vec![main]
        };
        let mut seen = HashSet::new();
        let mut queue = roots;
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
                .declare_function(&symbol_for(&f.key), Linkage::Export, &sig)
                .map_err(|e| format!("cannot declare AOT function `{}`: {}", f.key, e))?;
            self.funcs.insert(f.key.clone(), (id, sig));
        }
        Ok(())
    }

    fn compile(mut self) -> Result<(Vec<u8>, String), String> {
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
                .map_err(|e| format!("cannot define AOT function `{}`: {:?}", f.key, e))?;
        }
        if self.test_mode {
            self.emit_test_main()?;
        } else {
            self.emit_main()?;
        }
        let thunks = std::mem::take(&mut self.thunks);
        let product = self.module.finish();
        let bytes = product
            .emit()
            .map_err(|e| format!("cannot emit AOT object: {}", e))?;
        Ok((bytes, thunks))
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
        let cancel_bb = builder.create_block();
        state.cancel_block = Some(cancel_bb);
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
            self.emit_default_return(builder, &f.ret)?;
        }
        builder.switch_to_block(cancel_bb);
        self.emit_default_return(builder, &f.ret)?;
        Ok(())
    }

    fn emit_default_return(
        &mut self,
        builder: &mut FunctionBuilder,
        ty: &Type,
    ) -> Result<(), String> {
        if let Some(ct) = cl_type(ty)? {
            let zero = match ct {
                ClTy::F64 => builder.ins().f64const(0.0),
                _ => builder.ins().iconst(ct.ir(), 0),
            };
            builder.ins().return_(&[zero]);
        } else {
            builder.ins().return_(&[]);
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
                let handled = builder
                    .ins()
                    .icmp_imm_s(IntCC::SignedGreaterThanOrEqual, code, 0);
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

    /// Emit the test-harness `main`: call every selected `@test` function
    /// through the C runtime's per-case isolation wrapper, OR-ing the
    /// per-case status into the process exit code.
    fn emit_test_main(&mut self) -> Result<(), String> {
        let ptr = self.module.target_config().pointer_type();
        let mut sig = Signature::new(self.call_conv);
        sig.params.push(AbiParam::new(types::I32));
        sig.params.push(AbiParam::new(ptr));
        sig.returns.push(AbiParam::new(types::I32));
        let main_id = self
            .module
            .declare_function("main", Linkage::Export, &sig)
            .map_err(|e| format!("cannot declare native test main: {}", e))?;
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

            let mut acc = builder.ins().iconst(types::I32, 0);
            let test_run_id = self.runtime.test_run;
            let entries = self.test_entries.clone();
            for (key, name) in &entries {
                let (func_id, _) = self
                    .funcs
                    .get(key)
                    .cloned()
                    .ok_or_else(|| format!("AOT test function `{}` was not declared", key))?;
                let callee_ref = self.module.declare_func_in_func(func_id, builder.func);
                let fn_addr = builder.ins().func_addr(ptr, callee_ref);
                let name_ptr = self.make_c_str(&mut builder, name.as_bytes())?;
                let run = self.module.declare_func_in_func(test_run_id, builder.func);
                let call = builder.ins().call(run, &[name_ptr, fn_addr]);
                let status = builder.inst_results(call)[0];
                acc = builder.ins().bor(acc, status);
            }
            builder.ins().return_(&[acc]);
            builder.seal_all_blocks();
            builder.finalize(self.module.target_config());
        }
        self.module
            .define_function(main_id, &mut ctx)
            .map_err(|e| format!("cannot define native test main: {}", e))?;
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

    fn fn_key_of(&self, expr: &Expr) -> Option<String> {
        match self.program.resolutions.get(expr.id as usize) {
            Some(Res::Fn { module, name, .. }) | Some(Res::FnRef { module, name }) => {
                Some(format!("m{}::{}", module, name))
            }
            _ => None,
        }
    }

    fn call_runtime(
        &mut self,
        builder: &mut FunctionBuilder,
        id: FuncId,
        args: &[Value],
    ) -> Option<Value> {
        let callee = self.module.declare_func_in_func(id, builder.func);
        let call = builder.ins().call(callee, args);
        builder.inst_results(call).first().copied()
    }

    fn task_thunk(&mut self, key: &str) -> Result<FuncId, String> {
        if let Some(id) = self.thunk_ids.get(key) {
            return Ok(*id);
        }
        let f = self
            .program
            .functions
            .get(key)
            .cloned()
            .ok_or_else(|| format!("AOT cannot find task entry `{}`", key))?;
        let n = self.thunk_count;
        self.thunk_count += 1;
        let name = format!("wang_task_thunk_{}", n);
        let mut params = Vec::new();
        let mut call_args = Vec::new();
        for (i, (_, ty)) in f.params.iter().enumerate() {
            let cty = c_type_for(ty)?;
            params.push(format!("{} p{}", cty, i));
            call_args.push(match cty {
                "double" => format!("wang_bits_f64(a[{}])", i + 1),
                "int8_t" => format!("(int8_t)a[{}]", i + 1),
                _ => format!("a[{}]", i + 1),
            });
        }
        let ret = c_type_for(&f.ret)?;
        let symbol = symbol_for(key);
        let proto = format!(
            "extern {} {}({});\n",
            ret,
            symbol,
            if params.is_empty() {
                "void".to_string()
            } else {
                params.join(", ")
            }
        );
        let call = format!("{}({})", symbol, call_args.join(", "));
        let body = if ret == "void" {
            format!("    {}({});\n", symbol, call_args.join(", "))
        } else {
            format!("    (void){};\n", call)
        };
        self.thunks.push_str(&proto);
        self.thunks.push_str(&format!(
            "void {}(void *raw) {{\n    int64_t *a = (int64_t *)raw;\n    (void)raw;\n{} }}\n",
            name, body
        ));
        let ptr = self.module.target_config().pointer_type();
        let mut sig = Signature::new(self.call_conv);
        sig.params.push(AbiParam::new(ptr));
        let id = self
            .module
            .declare_function(&name, Linkage::Import, &sig)
            .map_err(|e| format!("cannot declare AOT task thunk `{}`: {}", name, e))?;
        self.thunk_ids.insert(key.to_string(), id);
        Ok(id)
    }

    fn emit_task_spawn(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        key: &str,
        args: &[Expr],
        token: Option<Value>,
        handle: bool,
    ) -> Result<Value, String> {
        if args.len() > 4 {
            return Err("AOT task launch supports at most 4 arguments".to_string());
        }
        let mut values = Vec::new();
        for arg in args {
            values.push(self.expr(builder, state, arg)?);
        }
        let zero = builder.ins().iconst(types::I64, 0);
        let mut ctx_args = vec![builder.ins().iconst(types::I64, values.len() as i64)];
        for i in 0..4 {
            ctx_args.push(*values.get(i).unwrap_or(&zero));
        }
        let ctx = self
            .call_runtime(builder, self.runtime.task_ctx_new, &ctx_args)
            .ok_or_else(|| "AOT task context allocation returned no value".to_string())?;
        let thunk = self.task_thunk(key)?;
        let thunk_ref = self.module.declare_func_in_func(thunk, builder.func);
        let ptr = self.module.target_config().pointer_type();
        let entry = builder.ins().func_addr(ptr, thunk_ref);
        let token = token.unwrap_or(zero);
        let id = if handle {
            self.runtime.task_spawn
        } else {
            self.runtime.task_spawn_detached
        };
        let spawn_args = if handle {
            vec![entry, ctx, token]
        } else {
            vec![entry, ctx]
        };
        self.call_runtime(builder, id, &spawn_args)
            .ok_or_else(|| "AOT task spawn returned no handle".to_string())
    }

    fn emit_cancel_check(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
    ) -> Result<(), String> {
        let Some(cancel_bb) = state.cancel_block else {
            return Ok(());
        };
        let flag = self
            .call_runtime(builder, self.runtime.cancel_check, &[])
            .ok_or_else(|| "AOT cancel check returned no value".to_string())?;
        let cancelled = builder.ins().icmp_imm_s(IntCC::NotEqual, flag, 0);
        let cont = builder.create_block();
        builder.ins().brif(cancelled, cancel_bb, &[], cont, &[]);
        builder.switch_to_block(cont);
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
                    self.binary(
                        builder,
                        lhs,
                        &self.expr_type(target.id)?,
                        bin,
                        rhs,
                        &self.expr_type(value.id)?,
                    )?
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
                self.emit_cancel_check(builder, state)?;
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
                let condition = builder.ins().icmp(IntCC::SignedLessThan, current, limit);
                builder.ins().brif(condition, body_bb, &[], exit, &[]);
                builder.switch_to_block(body_bb);
                self.emit_cancel_check(builder, state)?;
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
            Stmt::Spawn { call, .. } => {
                let ExprKind::Call { callee: _, args } = &call.kind else {
                    return Err("`wang func` expects a call".to_string());
                };
                let key = self
                    .fn_key_of(call)
                    .ok_or_else(|| "AOT `wang func` requires a named function".to_string())?;
                self.emit_task_spawn(builder, state, &key, args, None, false)?;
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
            ExprKind::Call { callee, args } => self.call(builder, state, expr, callee, args),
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
            Some(Res::Builtin { name }) => self.builtin_call(builder, state, name, args),
            Some(Res::Method { name }) => {
                let ExprKind::Field { base, .. } = &_callee.kind else {
                    return Err("invalid AOT method call".to_string());
                };
                let recv_ty = self.expr_type(base.id)?;
                let receiver = self.expr(builder, state, base)?;
                match recv_ty {
                    Type::Channel(_) => self.channel_method(builder, state, name, receiver, args),
                    Type::Task => self.task_method(builder, name, receiver, args),
                    Type::Cancellation => self.token_method(builder, name, receiver, args),
                    other => Err(format!("AOT does not support methods on `{}` yet", other)),
                }
            }
            Some(Res::UserMethod { .. }) | Some(Res::InterfaceMethod { .. }) => {
                Err("AOT does not support user-defined methods yet".to_string())
            }
            _ => Err("AOT cannot resolve this call target".to_string()),
        }
    }

    fn as_bool(&self, builder: &mut FunctionBuilder, value: Value) -> Value {
        if builder.func.dfg.value_type(value) == types::I64 {
            builder.ins().ireduce(types::I8, value)
        } else {
            value
        }
    }

    fn channel_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        args: &[Expr],
    ) -> Result<Value, String> {
        let mut values = Vec::new();
        for arg in args {
            values.push(self.expr(builder, state, arg)?);
        }
        let zero = builder.ins().iconst(types::I64, 0);
        let id = match name {
            "send" | "sendBlocking" => self.runtime.channel_send,
            "trySend" => self.runtime.channel_try_send,
            "receive" | "recv" => self.runtime.channel_receive,
            "tryReceive" | "tryRecv" => self.runtime.channel_try_receive,
            "receiveOr" => self.runtime.channel_receive_or,
            "close" => self.runtime.channel_close,
            "isClosed" | "isClosedForSend" | "isClosedForReceive" => self.runtime.channel_closed,
            "len" | "size" => self.runtime.channel_len,
            "capacity" => self.runtime.channel_capacity,
            _ => return Err(format!("AOT does not support `Channel.{}` yet", name)),
        };
        let mut call_args = vec![receiver];
        call_args.push(*values.first().unwrap_or(&zero));
        if name == "capacity"
            || name == "isClosed"
            || name == "len"
            || name == "size"
            || name == "close"
            || name == "receive"
            || name == "recv"
            || name == "tryReceive"
            || name == "tryRecv"
        {
            call_args.truncate(1);
        }
        let out = self
            .call_runtime(builder, id, &call_args)
            .ok_or_else(|| format!("AOT `Channel.{}` returned no value", name))?;
        if matches!(
            name,
            "trySend" | "isClosed" | "isClosedForSend" | "isClosedForReceive"
        ) {
            Ok(self.as_bool(builder, out))
        } else {
            Ok(out)
        }
    }

    fn task_method(
        &mut self,
        builder: &mut FunctionBuilder,
        name: &str,
        receiver: Value,
        _args: &[Expr],
    ) -> Result<Value, String> {
        let id = match name {
            "cancel" => self.runtime.task_cancel,
            "join" | "await" => self.runtime.task_join,
            "isDone" => self.runtime.task_done,
            "isCompleted" => self.runtime.task_completed,
            "isCancelled" => self.runtime.task_cancelled,
            _ => return Err(format!("AOT does not support `Task.{}` yet", name)),
        };
        let out = self
            .call_runtime(builder, id, &[receiver])
            .ok_or_else(|| format!("AOT `Task.{}` returned no value", name))?;
        Ok(self.as_bool(builder, out))
    }

    fn token_method(
        &mut self,
        builder: &mut FunctionBuilder,
        name: &str,
        receiver: Value,
        _args: &[Expr],
    ) -> Result<Value, String> {
        let id = match name {
            "cancel" => self.runtime.token_cancel,
            "isCancelled" => self.runtime.token_cancelled,
            "check" | "throwIfCancelled" => self.runtime.token_check,
            _ => return Err(format!("AOT does not support `Cancellation.{}` yet", name)),
        };
        let out = self
            .call_runtime(builder, id, &[receiver])
            .ok_or_else(|| format!("AOT `Cancellation.{}` returned no value", name))?;
        if matches!(name, "cancel" | "isCancelled") {
            Ok(self.as_bool(builder, out))
        } else {
            Ok(out)
        }
    }

    fn builtin_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        args: &[Expr],
    ) -> Result<Value, String> {
        if name.starts_with("channel.") {
            let cap = match name {
                "channel.create" | "channel.buffered" => {
                    let value = args
                        .first()
                        .ok_or_else(|| "AOT `channel.create` requires a capacity".to_string())?;
                    self.expr(builder, state, value)?
                }
                "channel.unlimited" => builder.ins().iconst(types::I64, 1_000_000),
                "channel.rendezvous" => builder.ins().iconst(types::I64, 1),
                other => return Err(format!("AOT does not support `{}` yet", other)),
            };
            return self
                .call_runtime(builder, self.runtime.channel_create, &[cap])
                .ok_or_else(|| "AOT `channel.create` returned no handle".to_string());
        }
        if name == "cancel.token" {
            return self
                .call_runtime(builder, self.runtime.token_new, &[])
                .ok_or_else(|| "AOT `cancel.token` returned no handle".to_string());
        }
        if name == "time.sleep_ms" {
            let value = args
                .first()
                .ok_or_else(|| "AOT `time.sleep_ms` requires a duration".to_string())?;
            let ms = self.expr(builder, state, value)?;
            self.call_runtime(builder, self.runtime.sleep_ms, &[ms]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "time.now_ms" {
            return self
                .call_runtime(builder, self.runtime.now_ms, &[])
                .ok_or_else(|| "AOT `time.now_ms` returned no value".to_string());
        }
        if name == "task.launch" || name == "task.launch_with" {
            let fn_pos = if name == "task.launch_with" { 1 } else { 0 };
            let fn_arg = args
                .get(fn_pos)
                .ok_or_else(|| format!("AOT `{}` requires a named function", name))?;
            let key = self
                .fn_key_of(fn_arg)
                .ok_or_else(|| format!("AOT `{}` requires a named function", name))?;
            let token = if name == "task.launch_with" {
                let token_expr = args
                    .first()
                    .ok_or_else(|| "AOT `task.launch_with` requires a token".to_string())?;
                Some(self.expr(builder, state, token_expr)?)
            } else {
                None
            };
            return self.emit_task_spawn(builder, state, &key, &args[fn_pos + 1..], token, true);
        }
        if name == "crypto.hex_encode" || name == "crypto.hex_decode" {
            let Some(arg) = args.first() else {
                return Err(format!("AOT `{}` requires one string argument", name));
            };
            let value = self.expr(builder, state, arg)?;
            let ty = self.expr_type(arg.id)?;
            if !matches!(ty, Type::Str) {
                return Err(format!(
                    "AOT `{}` expects a string argument, got `{}`",
                    name, ty
                ));
            }
            let id = if name == "crypto.hex_encode" {
                self.runtime.hex_encode
            } else {
                self.runtime.hex_decode
            };
            return self
                .call_runtime(builder, id, &[value])
                .ok_or_else(|| format!("AOT `{}` returned no value", name));
        }
        if name == "assert" {
            let Some(cond_arg) = args.first() else {
                return Err("AOT `assert` requires a condition".to_string());
            };
            let cond_value = self.expr(builder, state, cond_arg)?;
            let cond = self.as_bool(builder, cond_value);
            let fail_block = builder.create_block();
            let cont = builder.create_block();
            builder.ins().brif(cond, cont, &[], fail_block, &[]);
            builder.switch_to_block(fail_block);
            self.emit_fail(builder, "assertion failed")?;
            builder.ins().jump(cont, &[]);
            builder.switch_to_block(cont);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "assert_eq" || name == "assert_ne" {
            if args.len() != 2 {
                return Err(format!("AOT `{}` takes two arguments", name));
            }
            let lhs = self.expr(builder, state, &args[0])?;
            let rhs = self.expr(builder, state, &args[1])?;
            let lhs_ty = self.expr_type(args[0].id)?;
            let rhs_ty = self.expr_type(args[1].id)?;
            let eq = self.binary(builder, lhs, &lhs_ty, BinOp::Eq, rhs, &rhs_ty)?;
            let eq_bool = self.as_bool(builder, eq);
            let fail_when = if name == "assert_eq" {
                builder.ins().icmp_imm_s(IntCC::Equal, eq_bool, 0)
            } else {
                builder.ins().icmp_imm_s(IntCC::NotEqual, eq_bool, 0)
            };
            let fail_block = builder.create_block();
            let cont = builder.create_block();
            builder.ins().brif(fail_when, fail_block, &[], cont, &[]);
            builder.switch_to_block(fail_block);
            let message = if name == "assert_eq" {
                "assertion failed: values are not equal"
            } else {
                "assertion failed: values are equal"
            };
            self.emit_fail(builder, message)?;
            builder.ins().jump(cont, &[]);
            builder.switch_to_block(cont);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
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
        let value = if matches!(ty, Type::Bool) {
            builder.ins().uextend(types::I64, value)
        } else {
            value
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
            BinOp::Ge => builder
                .ins()
                .icmp(IntCC::SignedGreaterThanOrEqual, lhs, rhs),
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
                let callee = self
                    .module
                    .declare_func_in_func(self.runtime.str_concat, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                Ok(builder.inst_results(call)[0])
            }
            BinOp::Eq | BinOp::Ne => {
                let callee = self
                    .module
                    .declare_func_in_func(self.runtime.str_eq, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                let eq = builder.inst_results(call)[0];
                if op == BinOp::Ne {
                    Ok(builder.ins().icmp_imm_s(IntCC::Equal, eq, 0))
                } else {
                    Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, eq, 0))
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let callee = self
                    .module
                    .declare_func_in_func(self.runtime.str_cmp, builder.func);
                let call = builder.ins().call(callee, &[lhs, rhs]);
                let cmp = builder.inst_results(call)[0];
                Ok(match op {
                    BinOp::Lt => builder.ins().icmp_imm_s(IntCC::SignedLessThan, cmp, 0),
                    BinOp::Le => builder
                        .ins()
                        .icmp_imm_s(IntCC::SignedLessThanOrEqual, cmp, 0),
                    BinOp::Gt => builder.ins().icmp_imm_s(IntCC::SignedGreaterThan, cmp, 0),
                    BinOp::Ge => builder
                        .ins()
                        .icmp_imm_s(IntCC::SignedGreaterThanOrEqual, cmp, 0),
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
                Type::Int(_)
                | Type::UInt(_)
                | Type::LitInt(_)
                | Type::Float(_)
                | Type::LitFloat(_) => Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0)),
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
            _ => return Err(format!("AOT cannot interpolate value of type `{}`", ty)),
        };
        let value = if matches!(ty, Type::Bool) {
            builder.ins().uextend(types::I64, value)
        } else {
            value
        };
        let callee = self.module.declare_func_in_func(func, builder.func);
        let call = builder.ins().call(callee, &[value]);
        Ok(builder.inst_results(call)[0])
    }

    fn make_string(
        &mut self,
        builder: &mut FunctionBuilder,
        bytes: &[u8],
    ) -> Result<Value, String> {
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

    /// Declare a null-terminated C string in the object and return its raw
    /// pointer (no `WangStr` wrapper). Used for test names and diagnostics.
    fn make_c_str(&mut self, builder: &mut FunctionBuilder, bytes: &[u8]) -> Result<Value, String> {
        let name = format!(".wang.test.name.{}", self.strings);
        self.strings += 1;
        let data_id = self
            .module
            .declare_data(&name, Linkage::Local, false, false)
            .map_err(|e| format!("cannot declare AOT string data: {}", e))?;
        let mut desc = DataDescription::new();
        let mut data = bytes.to_vec();
        data.push(0);
        desc.define(data.into_boxed_slice());
        self.module
            .define_data(data_id, &desc)
            .map_err(|e| format!("cannot define AOT string data: {}", e))?;
        let global = self.module.declare_data_in_func(data_id, builder.func);
        let ptr_ty = self.module.target_config().pointer_type();
        Ok(builder.ins().symbol_value(ptr_ty, global))
    }

    /// Record an assertion/panic diagnostic and unwind the current test case
    /// back to the harness wrapper. Outside a test binary the runtime aborts.
    fn emit_fail(&mut self, builder: &mut FunctionBuilder, message: &str) -> Result<(), String> {
        let ptr = self.make_c_str(builder, message.as_bytes())?;
        let len = builder
            .ins()
            .iconst(self.module.target_config().pointer_type(), message.len() as i64);
        let callee = self.module.declare_func_in_func(self.runtime.fail, builder.func);
        builder.ins().call(callee, &[ptr, len]);
        Ok(())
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
            Stmt::Return {
                value: Some(value), ..
            } => collect_calls_expr(value, program, calls),
            Stmt::Spawn { call, .. } => {
                if let ExprKind::Call { callee, .. } = &call.kind {
                    for id in [call.id, callee.id] {
                        match program.resolutions.get(id as usize) {
                            Some(Res::Fn { module, name, .. })
                            | Some(Res::FnRef { module, name }) => {
                                calls.insert(format!("m{}::{}", module, name));
                            }
                            _ => {}
                        }
                    }
                    if let ExprKind::Ident(name) = &callee.kind {
                        if let Some(key) = program
                            .functions
                            .keys()
                            .find(|key| key.rsplit("::").next() == Some(name.as_str()))
                        {
                            calls.insert(key.clone());
                        }
                    }
                }
                collect_calls_expr(call, program, calls);
            }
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
            if let Some(Res::Builtin { name }) = program.resolutions.get(expr.id as usize) {
                if name == "task.launch" || name == "task.launch_with" {
                    let pos = if name == "task.launch_with" { 1 } else { 0 };
                    if let Some(arg) = args.get(pos) {
                        if let Some(Res::FnRef { module, name }) =
                            program.resolutions.get(arg.id as usize)
                        {
                            calls.insert(format!("m{}::{}", module, name));
                        }
                    }
                }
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
) -> Result<PathBuf, AotError> {
    let host = Triple::host();
    let triple = match target {
        Some(raw) => raw
            .parse::<Triple>()
            .map_err(|e| AotError::config(format!("invalid AOT target `{}`: {}", raw, e)))?,
        None => host.clone(),
    };
    let cross = triple != host;
    if cross && plugins {
        return Err(AotError::config(
            "cross builds require `--no-plugins` unless a target plugin host is provided",
        ));
    }
    let dir = out
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| build.root.join("build"));
    fs::create_dir_all(&dir)
        .map_err(|e| AotError::config(format!("cannot create {}: {}", dir.display(), e)))?;
    let stem = sanitize_file(&build.name);
    let compiler = AotCompiler::new(&build.program, plugins, target, Vec::new())
        .map_err(AotError::unsupported)?;
    let (object, thunks) = compiler.compile().map_err(AotError::unsupported)?;
    let host = if plugins { host_runtime_path() } else { None };
    let obj_name = if triple.binary_format == BinaryFormat::Coff {
        format!("{}.obj", stem)
    } else {
        format!("{}.o", stem)
    };
    let obj_path = dir.join(obj_name);
    fs::write(&obj_path, object)
        .map_err(|e| AotError::config(format!("cannot write {}: {}", obj_path.display(), e)))?;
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
        &thunks,
    )?;
    match host {
        Some(host) => append_host(&exe_path, &host)
            .map_err(|e| AotError::config(format!("cannot append plugin host: {}", e)))?,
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

fn annotation_is_test(name: &str) -> bool {
    matches!(name, "test" | "Test")
}

fn annotation_is_skip(name: &str) -> bool {
    matches!(name, "skip" | "Skip" | "ignore" | "Ignore")
}

/// Mirror `wang_core::testing`'s selection rules: `@test`/`@Test` annotated,
/// no parameters, non-extern, with a body; `@skip`/`@ignore` excluded.
fn select_tests(program: &CheckedProject) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for meta in &program.reflection.functions {
        if !meta.annotations.iter().any(|a| annotation_is_test(&a.name)) {
            continue;
        }
        if meta.annotations.iter().any(|a| annotation_is_skip(&a.name)) {
            continue;
        }
        let Some(f) = program.functions.get(&meta.key) else {
            continue;
        };
        if !f.params.is_empty() || f.is_extern || f.body.is_none() {
            continue;
        }
        out.push((meta.key.clone(), meta.name.clone()));
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Compile every eligible `@test` function of `build` into one native
/// executable. Its `main` runs the cases sequentially and prints
/// `test <name> ... ok` / `test <name> ... FAILED`; exit code 0 when all
/// pass, 1 otherwise.
///
/// Unsupported language features surface as
/// [`AotErrorKind::UnsupportedFeature`]; there is no silent interpreter
/// fallback.
pub fn build_test_bin(build: &Build, out_dir: &Path) -> Result<PathBuf, AotError> {
    let entries = select_tests(&build.program);
    if entries.is_empty() {
        return Err(AotError::config("no eligible `@test` functions found"));
    }
    fs::create_dir_all(out_dir)
        .map_err(|e| AotError::config(format!("cannot create {}: {}", out_dir.display(), e)))?;
    let stem = sanitize_file(&build.name);
    let compiler = AotCompiler::new(&build.program, false, None, entries)
        .map_err(AotError::unsupported)?;
    let (object, thunks) = compiler.compile().map_err(AotError::unsupported)?;
    let triple = Triple::host();
    let obj_name = if triple.binary_format == BinaryFormat::Coff {
        format!("{stem}.obj")
    } else {
        format!("{stem}.o")
    };
    let obj_path = out_dir.join(obj_name);
    fs::write(&obj_path, object)
        .map_err(|e| AotError::config(format!("cannot write {}: {}", obj_path.display(), e)))?;
    let suffix = if triple.operating_system == OperatingSystem::Windows {
        ".exe"
    } else {
        ""
    };
    let exe_path = out_dir.join(format!("{stem}{suffix}"));
    link(
        &obj_path,
        &exe_path,
        out_dir,
        false,
        &triple,
        false,
        false,
        &thunks,
    )?;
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
    thunks: &str,
) -> Result<(), AotError> {
    let debug_cc = std::env::var("WANG_AOT_CC").is_ok();
    let self_link_ok = !debug_cc
        && !cross
        && target.operating_system == OperatingSystem::Windows
        && target.architecture == target_lexicon::Architecture::X86_64;
    if self_link_ok {
        linker::self_link(obj, exe, target)?;
        return Ok(());
    }
    let cache = dir.join(".wang-aot");
    fs::create_dir_all(&cache)
        .map_err(|e| AotError::config(format!("cannot create AOT cache {}: {}", cache.display(), e)))?;
    let has_thunks = !thunks.trim().is_empty();
    let mut hasher = DefaultHasher::new();
    RUNTIME_C.hash(&mut hasher);
    thunks.hash(&mut hasher);
    let thunk_hash = hasher.finish();
    let runtime_c = cache.join(format!("runtime_{:016x}.c", thunk_hash));
    let source = if has_thunks {
        format!("{}\n{}", RUNTIME_C, thunks)
    } else {
        RUNTIME_C.to_string()
    };
    fs::write(&runtime_c, source)
        .map_err(|e| AotError::config(format!("cannot write {}: {}", runtime_c.display(), e)))?;
    let obj_ext = if target.binary_format == BinaryFormat::Coff {
        "obj"
    } else {
        "o"
    };
    let runtime_obj = cache.join(format!(
        "runtime_{}_{}{}_{:016x}.{}",
        target_label(target),
        if plugins { "plugins" } else { "noplugins" },
        if appended_host { "_appended" } else { "" },
        thunk_hash,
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
            let vcvars = find_vcvars()?;
            let bat = cache.join("link.bat");
            let script = format!(
                "@echo off\r\ncall \"{}\" >nul\r\ncl /nologo /O2 /DNDEBUG \"{}\" \"{}\" /Fe:\"{}\"\r\n",
                plain(&vcvars),
                plain(obj),
                plain(&runtime_obj),
                plain(exe)
            );
            fs::write(&bat, script)
                .map_err(|e| AotError::config(format!("cannot write {}: {}", bat.display(), e)))?;
            let output = Command::new("cmd")
                .arg("/C")
                .arg(plain(&bat))
                .output()
                .map_err(|e| AotError::toolchain_failure(format!("cannot run MSVC linker: {}", e)))?;
            if !output.status.success() {
                return Err(AotError::toolchain_failure(format!(
                    "AOT link failed:\n{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                )));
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
                command
                    .arg("-no-pie")
                    .arg("-lm")
                    .arg("-ldl")
                    .arg("-lpthread");
            }
            let output = command
                .output()
                .map_err(|e| spawn_error(&cc, &e, "C linker", Some(host_cc_suggestion(&cc))))?;
            if !output.status.success() {
                return Err(AotError::toolchain_failure(format!(
                    "AOT link failed:\n{}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
        }
    }
    if !exe.is_file() {
        return Err(AotError::toolchain_failure(format!(
            "AOT link produced no executable at {}",
            exe.display()
        )));
    }
    Ok(())
}

fn cross_link(obj: &Path, exe: &Path, runtime_obj: &Path, target: &Triple) -> Result<(), AotError> {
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
            command
                .arg("-no-pie")
                .arg("-lm")
                .arg("-ldl")
                .arg("-lpthread");
        }
        OperatingSystem::Windows => {
            command.arg("-lkernel32");
        }
        _ => {}
    }
    let output = command.output().map_err(|e| {
        spawn_error(
            &cc,
            &e,
            "cross linker",
            Some(format!(
                "set TARGET_CC (or CC_{}) to a {} C linker",
                target_label(target),
                target
            )),
        )
    })?;
    if !output.status.success() {
        return Err(AotError::toolchain_failure(format!(
            "AOT cross link for {} failed:\n{}",
            target,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}

fn compile_c(
    source: &Path,
    object: &Path,
    defines: &[&str],
    target: &Triple,
    cross: bool,
) -> Result<(), AotError> {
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
        let output = command.output().map_err(|e| {
            spawn_error(
                &cc,
                &e,
                "cross C compiler",
                Some(format!(
                    "set TARGET_CC (or CC_{}) to a {} C compiler",
                    target_label(target),
                    target
                )),
            )
        })?;
        if !output.status.success() {
            return Err(AotError::toolchain_failure(format!(
                "AOT cross runtime build for {} failed:\n{}",
                target,
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        return Ok(());
    }

    #[cfg(windows)]
    {
        let vcvars = find_vcvars()?;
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
            .map_err(|e| AotError::config(format!("cannot write {}: {}", bat.display(), e)))?;
        let output = Command::new("cmd")
            .arg("/C")
            .arg(plain(&bat))
            .output()
            .map_err(|e| AotError::toolchain_failure(format!("cannot run MSVC runtime build: {}", e)))?;
        if !output.status.success() {
            return Err(AotError::toolchain_failure(format!(
                "AOT runtime build failed:\n{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )));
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
            .map_err(|e| spawn_error(&cc, &e, "C compiler", Some(host_cc_suggestion(&cc))))?;
        if !output.status.success() {
            return Err(AotError::toolchain_failure(format!(
                "AOT runtime build failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
            )));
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

fn spawn_error(
    cc: &str,
    e: &std::io::Error,
    role: &str,
    suggestion: Option<String>,
) -> AotError {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::NotFound => AotError::toolchain_missing(
            format!("cannot find {role} `{cc}`: {e}"),
            suggestion.unwrap_or_else(|| host_cc_suggestion(cc)),
        ),
        _ => AotError::toolchain_failure(format!("cannot run {role} `{cc}`: {e}")),
    }
}

fn host_cc_suggestion(cc: &str) -> String {
    #[cfg(windows)]
    {
        let _ = cc;
        windows_msvc_suggestion()
    }
    #[cfg(not(windows))]
    {
        format!(
            "Install a C compiler providing `{cc}`, or set the `CC` environment variable to one.\n\
             Zero-toolchain alternative: build the interpreter bundle explicitly with `wang build-bin <file> --vm`."
        )
    }
}

#[cfg(windows)]
fn windows_msvc_suggestion() -> String {
    "native backend needs an MSVC C/C++ toolchain. Probes checked, in order:\n\
     1. `WANG_MSVC` environment variable (a vcvars64.bat path, or a Visual Studio root)\n\
     2. vswhere.exe -> latest installed Visual Studio\n\
     3. default VS 2022/2019 install roots under `C:\\Program Files\\Microsoft Visual Studio`\n\
     Fix either:\n\
       - Install Visual Studio 2022 Build Tools with the \"Desktop development with C++\" workload; or\n\
       - Set `WANG_MSVC` to your vcvars64.bat, e.g.\n\
           $env:WANG_MSVC = \"C:\\Program Files\\Microsoft Visual Studio\\2022\\Community\\VC\\Auxiliary\\Build\\vcvars64.bat\"\n\
     Zero-toolchain alternative: build the interpreter bundle explicitly with `wang build-bin <file> --vm` (no compiler required)."
        .to_string()
}

/// Locate `vcvars64.bat` for the host MSVC toolchain.
///
/// Resolution order: explicit `WANG_MSVC` override → vswhere → default VS
/// install roots. Failure carries an actionable remediation suggestion.
fn find_vcvars() -> Result<PathBuf, AotError> {
    if let Ok(raw) = std::env::var("WANG_MSVC") {
        let raw = raw.trim();
        if !raw.is_empty() {
            let candidate = PathBuf::from(raw);
            let resolved = if candidate.is_file() {
                Some(candidate)
            } else {
                let joined = candidate.join("VC/Auxiliary/Build/vcvars64.bat");
                joined.is_file().then_some(joined)
            };
            return match resolved {
                Some(path) => Ok(path),
                None => Err(AotError::toolchain_missing(
                    format!("WANG_MSVC points to `{raw}` but no vcvars64.bat was found there"),
                    windows_msvc_suggestion(),
                )),
            };
        }
    }

    let program_files = std::env::var("ProgramFiles(x86)")
        .or_else(|_| std::env::var("ProgramFiles"))
        .unwrap_or_default();
    let vswhere = PathBuf::from(program_files)
        .join("Microsoft Visual Studio")
        .join("Installer")
        .join("vswhere.exe");
    if vswhere.is_file() {
        if let Ok(output) = Command::new(vswhere)
            .args(["-latest", "-property", "installationPath"])
            .output()
        {
            let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !root.is_empty() {
                let path = PathBuf::from(root).join("VC/Auxiliary/Build/vcvars64.bat");
                if path.is_file() {
                    return Ok(path);
                }
            }
        }
    }

    for year in ["2022", "2019"] {
        for edition in ["Community", "Professional", "Enterprise", "BuildTools"] {
            let path = PathBuf::from("C:/Program Files/Microsoft Visual Studio")
                .join(year)
                .join(edition)
                .join("VC/Auxiliary/Build/vcvars64.bat");
            if path.is_file() {
                return Ok(path);
            }
        }
    }

    Err(AotError::toolchain_missing(
        "cannot locate an MSVC vcvars64.bat (vswhere found no installation, and no default VS 2022/2019 root exists)",
        windows_msvc_suggestion(),
    ))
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

    let bytes =
        fs::read(host).map_err(|e| format!("cannot read plugin host {}: {}", host.display(), e))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_annotation_recognizes_case_variants() {
        assert!(annotation_is_test("test"));
        assert!(annotation_is_test("Test"));
        assert!(!annotation_is_test("skip"));
        assert!(annotation_is_skip("skip"));
        assert!(annotation_is_skip("Ignore"));
        assert!(!annotation_is_skip("test"));
    }
}
