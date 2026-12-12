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
    types, AbiParam, Block, BlockArg, InstBuilder, MemFlagsData, Signature, Type as ClType, UserFuncName,
    Value,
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
mod logging;
mod pointer;

const RUNTIME_C: &str = include_str!("runtime.c");
const RUNTIME_TYPES_C: &str = include_str!("runtime_types.c");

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

/// Maps a `sys.*` builtin to the runtime dispatch opcode and argument count.
/// The opcodes mirror the `T_SYS_*` enum in `runtime_types.c`.
fn sys_op(name: &str) -> Option<(i64, usize)> {
    Some(match name {
        "Sys.FsNormalize" => (1, 1),
        "Sys.FsJoin" => (2, 2),
        "Sys.FsIsAbsolute" => (3, 1),
        "Sys.FsRoot" => (4, 0),
        "Sys.FsSetRoot" => (5, 1),
        "Sys.FsReadText" => (6, 1),
        "Sys.FsReadBytes" => (7, 1),
        "Sys.FsWriteText" => (8, 2),
        "Sys.FsWriteBytes" => (9, 2),
        "Sys.FsAppendText" => (10, 2),
        "Sys.FsWriteTextAtomic" => (11, 2),
        "Sys.FsOpenReader" => (12, 1),
        "Sys.FsOpenWriter" => (13, 1),
        "Sys.FsOpenAppend" => (14, 1),
        "Sys.FsReadChunk" => (15, 2),
        "Sys.FsWriteChunk" => (16, 2),
        "Sys.FsClose" => (17, 1),
        "Sys.FsStat" => (18, 2),
        "Sys.FsExists" => (19, 1),
        "Sys.FsMkdir" => (20, 1),
        "Sys.FsMkdirAll" => (21, 1),
        "Sys.FsRemove" => (22, 1),
        "Sys.FsRemoveAll" => (23, 1),
        "Sys.FsRename" => (24, 2),
        "Sys.FsCopy" => (25, 2),
        "Sys.FsWalk" => (26, 1),
        "Sys.FsTempDir" => (27, 1),
        "Sys.FsCreateTemp" => (28, 1),
        "Sys.FsSymlink" => (29, 2),
        "Sys.FsLockExclusive" => (30, 1),
        "Sys.FsUnlock" => (31, 1),
        "Sys.FsGrant" => (32, 1),
        "Sys.FsRevoke" => (33, 1),
        "Sys.FsCaps" => (34, 0),
        "Sys.OsEnv" => (35, 1),
        "Sys.OsEnvAll" => (36, 0),
        "Sys.OsArgs" => (37, 0),
        "Sys.OsCwd" => (38, 0),
        "Sys.OsSetCwd" => (39, 1),
        "Sys.OsNowMs" => (40, 0),
        "Sys.OsMonotonicMs" => (41, 0),
        "Sys.OsPlatform" => (42, 0),
        "Sys.OsLocale" => (43, 0),
        "Sys.OsStdioWrite" => (44, 2),
        "Sys.OsExit" => (45, 1),
        // Sockets: the dispatcher mirrors the interpreter's `net.*` surface so
        // the same program runs natively instead of failing to compile.
        "Net.TcpConnect" => (46, 1),
        "Net.TcpListen" => (47, 1),
        "Net.TcpAccept" => (48, 1),
        "Net.TcpSend" => (49, 2),
        "Net.TcpSendHex" => (50, 2),
        "Net.TcpRecv" => (51, 2),
        "Net.TcpRecvHex" => (52, 2),
        "Net.Close" => (53, 1),
        "Net.SetTimeout" => (54, 2),
        "Net.LocalAddr" => (55, 1),
        "Net.PeerAddr" => (56, 1),
        "Net.UdpBind" => (57, 1),
        "Net.UdpSend" => (58, 3),
        "Net.UdpRecv" => (59, 2),
        "Sys.FsSeek" => (60, 3),
        "Sys.Exec" => (61, 3),
        "Fs.Exists" => (62, 1),
        // t_sys_sync in runtime_types.c
        "Sys.SyncMutexNew" => (100, 0),
        "Sys.SyncMutexLock" => (101, 2),
        "Sys.SyncMutexUnlock" => (102, 1),
        "Sys.SyncRwlockNew" => (103, 0),
        "Sys.SyncRlock" => (104, 2),
        "Sys.SyncWlock" => (105, 2),
        "Sys.SyncRunlock" => (106, 1),
        "Sys.SyncWunlock" => (107, 1),
        "Sys.SyncSemNew" => (108, 1),
        "Sys.SyncSemAcquire" => (109, 2),
        "Sys.SyncSemRelease" => (110, 2),
        "Sys.SyncCondNew" => (111, 0),
        "Sys.SyncCondWait" => (112, 3),
        "Sys.SyncCondSignal" => (113, 1),
        "Sys.SyncCondBroadcast" => (114, 1),
        "Sys.SyncOnceNew" => (115, 0),
        "Sys.SyncOnceEnter" => (116, 1),
        "Sys.SyncOnceDone" => (117, 1),
        "Sys.SyncWgNew" => (118, 0),
        "Sys.SyncWgAdd" => (119, 2),
        "Sys.SyncWgDone" => (120, 1),
        "Sys.SyncWgWait" => (121, 2),
        "Sys.SyncBarrierNew" => (122, 1),
        "Sys.SyncBarrierWait" => (123, 2),
        "Sys.SyncAtomI64New" => (124, 1),
        "Sys.SyncAtomI64Load" => (125, 2),
        "Sys.SyncAtomI64Store" => (126, 3),
        "Sys.SyncAtomI64Add" => (127, 3),
        "Sys.SyncAtomI64Sub" => (128, 3),
        "Sys.SyncAtomI64Cas" => (129, 4),
        "Sys.SyncAtomBoolNew" => (130, 1),
        "Sys.SyncAtomBoolLoad" => (131, 2),
        "Sys.SyncAtomBoolStore" => (132, 3),
        "Sys.SyncAtomBoolCas" => (133, 4),
        _ => return None,
    })
}

/// Types that AOT passes around as a 64-bit handle (pointer to a runtime
/// object). Scalars stay unboxed inside the generated code.
fn is_handle_type(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Struct(_)
            | Type::List(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::Queue(_)
            | Type::Array(_)
            | Type::ReadOnlyList(_)
            | Type::ReadOnlyMap(_, _)
            | Type::ReadOnlySet(_)
            | Type::Json
            | Type::Any
            | Type::TypeParam
            | Type::Fn(_, _)
    )
}

fn cl_type(ty: &Type) -> Result<Option<ClTy>, String> {
    Ok(Some(match ty {
        Type::Void => return Ok(None),
        Type::Bool => ClTy::I8,
        Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => ClTy::I64,
        Type::Float(_) | Type::LitFloat(_) => ClTy::F64,
        Type::Str | Type::Ptr => ClTy::I64,
        Type::Channel(_) | Type::Task | Type::Cancellation => ClTy::I64,
        other if is_handle_type(other) => ClTy::I64,
        other => {
            return Err(format!(
            "AOT does not support type `{}` yet (supported: void, bool, integers, floats, string, objects, containers)",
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

fn is_method_key(key: &str) -> bool {
    key.split("::").count() == 3
}

fn signature_for(f: &FnDef, call_conv: CallConv) -> Result<Signature, String> {
    let mut sig = Signature::new(call_conv);
    if is_method_key(&f.key) {
        // The receiver (`self`) is an implicit first parameter.
        sig.params.push(AbiParam::new(types::I64));
    }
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
        Type::Str | Type::Ptr | Type::Channel(_) | Type::Task | Type::Cancellation => "int64_t",
        other if is_handle_type(other) => "int64_t",
        other => {
            return Err(format!(
                "AOT task entry cannot marshal parameter type `{}` yet",
                other
            ))
        }
    })
}

struct Runtime {
    ffi_resolve: FuncId,
    ptr_alloc: FuncId,
    ptr_free: FuncId,
    ptr_check: FuncId,
    ptr_resolve: FuncId,
    ptr_to_cstr: FuncId,
    ptr_read_cstr: FuncId,
    str_new: FuncId,
    str_concat: FuncId,
    str_concat_imm: FuncId,
    rt_free: FuncId,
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
    math: HashMap<&'static str, FuncId>,
    list_join: FuncId,
    sha256_text: FuncId,
    sha1_text: FuncId,
    sha256_bytes: FuncId,
    sha1_bytes: FuncId,
    hmac_sha256: FuncId,
    hmac_sha256_hex: FuncId,
    pbkdf2_sha256: FuncId,
    pbkdf2_sha256_hex: FuncId,
    fs_mkdir: FuncId,
    sys_call: FuncId,
    os_cwd: FuncId,
    http_response: FuncId,
    os_args: FuncId,
    b64_encode: FuncId,
    b64_decode: FuncId,
    uuid_new: FuncId,
    uuid_v7: FuncId,
    plugin: Option<FuncId>,
    obj_new: FuncId,
    obj_get: FuncId,
    obj_set: FuncId,
    obj_set_type: FuncId,
    obj_type: FuncId,
    list_new: FuncId,
    list_push: FuncId,
    list_pop: FuncId,
    list_get: FuncId,
    list_set: FuncId,
    list_len: FuncId,
    list_insert: FuncId,
    list_remove: FuncId,
    list_contains: FuncId,
    list_clear: FuncId,
    map_new: FuncId,
    map_set: FuncId,
    map_get: FuncId,
    map_has: FuncId,
    map_remove: FuncId,
    map_len: FuncId,
    map_keys: FuncId,
    set_new: FuncId,
    set_add: FuncId,
    set_has: FuncId,
    set_remove: FuncId,
    set_len: FuncId,
    queue_new: FuncId,
    queue_push: FuncId,
    queue_pop: FuncId,
    queue_peek: FuncId,
    queue_len: FuncId,
    mock_set: FuncId,
    mock_get: FuncId,
    mock_has: FuncId,
    mock_clear: FuncId,
    f64_bits: FuncId,
    bits_f64: FuncId,
    json_parse: FuncId,
    json_get: FuncId,
    json_set: FuncId,
    json_type: FuncId,
    json_stringify: FuncId,
    json_pretty: FuncId,
    json_get_path: FuncId,
    json_has_path: FuncId,
    json_remove: FuncId,
    json_from_i64: FuncId,
    json_as_i64: FuncId,
    json_from_bool: FuncId,
    json_as_bool: FuncId,
    json_from_f64: FuncId,
    json_as_f64: FuncId,
    yaml_parse: FuncId,
    str_len: FuncId,
    str_contains: FuncId,
    str_starts: FuncId,
    str_ends: FuncId,
    str_index_of: FuncId,
    str_substr: FuncId,
    str_replace: FuncId,
    str_upper: FuncId,
    str_lower: FuncId,
    str_trim: FuncId,
    str_split: FuncId,
    str_to_i64: FuncId,
    str_to_f64: FuncId,
    panic_str: FuncId,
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
            ffi_resolve: declare("wang_ffi_resolve", &[ptr, ptr], &[ptr])?,
            ptr_alloc: declare("wang_ptr_alloc", &[types::I64], &[ptr])?,
            ptr_free: declare("wang_ptr_free", &[ptr], &[])?,
            ptr_check: declare("wang_ptr_check", &[ptr, types::I64], &[])?,
            ptr_resolve: declare("wang_ptr_resolve", &[ptr, ptr], &[ptr])?,
            ptr_to_cstr: declare("wang_ptr_to_cstr", &[ptr], &[ptr])?,
            ptr_read_cstr: declare("wang_ptr_read_cstr", &[ptr], &[ptr])?,
            str_new: declare("wang_str_new", &[ptr, ptr], &[ptr])?,
            str_concat: declare("wang_str_concat", &[ptr, ptr], &[ptr])?,
            str_concat_imm: declare("wang_str_concat_imm", &[ptr, ptr], &[ptr])?,
            rt_free: declare("wang_rt_free_str", &[ptr], &[])?,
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
            math: {
                let mut functions = HashMap::new();
                for (method, arity) in [
                    ("Abs", 1), ("Sqrt", 1), ("Floor", 1), ("Ceil", 1), ("Round", 1),
                    ("Sin", 1), ("Cos", 1), ("Tan", 1), ("Exp", 1), ("Log", 1),
                    ("Atan2", 2), ("Pow", 2), ("Min", 2), ("Max", 2),
                ] {
                    let symbol = format!("wang_math_{}", method.to_ascii_lowercase());
                    let id = declare(&symbol, &[types::F64; 2][..arity], &[types::F64])?;
                    functions.insert(method, id);
                }
                functions
            },
            list_join: declare("wang_list_join", &[ptr, ptr], &[ptr])?,
            sha256_text: declare("wang_sha256_hex", &[ptr], &[ptr])?,
            sha1_text: declare("wang_sha1_hex", &[ptr], &[ptr])?,
            sha256_bytes: declare("wang_sha256_hex_bytes", &[ptr], &[ptr])?,
            sha1_bytes: declare("wang_sha1_hex_bytes", &[ptr], &[ptr])?,
            hmac_sha256: declare("wang_hmac_sha256_hex", &[ptr, ptr], &[ptr])?,
            hmac_sha256_hex: declare("wang_hmac_sha256_hex_bytes", &[ptr, ptr], &[ptr])?,
            pbkdf2_sha256: declare("wang_pbkdf2_sha256_hex", &[ptr, ptr, types::I64], &[ptr])?,
            pbkdf2_sha256_hex: declare(
                "wang_pbkdf2_sha256_hex_bytes",
                &[ptr, ptr, types::I64],
                &[ptr],
            )?,
            fs_mkdir: declare("wang_fs_mkdir", &[ptr], &[types::I64])?,
            sys_call: declare(
                "wang_sys_dispatch",
                &[types::I64, types::I64, types::I64, types::I64],
                &[types::I64],
            )?,
            os_cwd: declare("wang_os_cwd", &[], &[types::I64])?,
            http_response: declare(
                "wang_http_response",
                &[types::I64, ptr, ptr],
                &[ptr],
            )?,
            os_args: declare("wang_os_args", &[], &[ptr])?,
            b64_encode: declare("wang_b64_encode", &[ptr], &[ptr])?,
            b64_decode: declare("wang_b64_decode", &[ptr], &[ptr])?,
            uuid_new: declare("wang_uuid_new", &[], &[ptr])?,
            uuid_v7: declare("wang_uuid_v7", &[], &[ptr])?,
            plugin: if plugins {
                Some(declare("wang_plugin_bootstrap", &[], &[types::I32])?)
            } else {
                None
            },
            obj_new: declare("wang_obj_new", &[types::I64], &[ptr])?,
            obj_get: declare("wang_obj_get", &[ptr, types::I64], &[types::I64])?,
            obj_set: declare("wang_obj_set", &[ptr, types::I64, types::I64], &[])?,
            obj_set_type: declare("wang_obj_set_type", &[ptr, types::I64], &[ptr])?,
            obj_type: declare("wang_obj_type", &[ptr], &[types::I64])?,
            list_new: declare("wang_list_new", &[], &[ptr])?,
            list_push: declare("wang_list_push", &[ptr, types::I64], &[])?,
            list_pop: declare("wang_list_pop", &[ptr], &[types::I64])?,
            list_get: declare("wang_list_get", &[ptr, types::I64], &[types::I64])?,
            list_set: declare("wang_list_set", &[ptr, types::I64, types::I64], &[])?,
            list_len: declare("wang_list_len", &[ptr], &[types::I64])?,
            list_insert: declare("wang_list_insert", &[ptr, types::I64, types::I64], &[])?,
            list_remove: declare("wang_list_remove", &[ptr, types::I64], &[types::I64])?,
            list_contains: declare("wang_list_contains", &[ptr, types::I64, types::I64], &[types::I64])?,
            list_clear: declare("wang_list_clear", &[ptr], &[])?,
            map_new: declare("wang_map_new", &[], &[ptr])?,
            map_set: declare("wang_map_set", &[ptr, types::I64, types::I64, types::I64], &[])?,
            map_get: declare("wang_map_get", &[ptr, types::I64, types::I64], &[types::I64])?,
            map_has: declare("wang_map_has", &[ptr, types::I64, types::I64], &[types::I64])?,
            map_remove: declare("wang_map_remove", &[ptr, types::I64, types::I64], &[types::I64])?,
            map_len: declare("wang_map_len", &[ptr], &[types::I64])?,
            map_keys: declare("wang_map_keys", &[ptr], &[types::I64])?,
            set_new: declare("wang_set_new", &[], &[ptr])?,
            set_add: declare("wang_set_add", &[ptr, types::I64, types::I64], &[types::I64])?,
            set_has: declare("wang_set_has", &[ptr, types::I64, types::I64], &[types::I64])?,
            set_remove: declare("wang_set_remove", &[ptr, types::I64, types::I64], &[types::I64])?,
            set_len: declare("wang_set_len", &[ptr], &[types::I64])?,
            queue_new: declare("wang_queue_new", &[], &[ptr])?,
            queue_push: declare("wang_queue_push", &[ptr, types::I64], &[])?,
            queue_pop: declare("wang_queue_pop", &[ptr], &[types::I64])?,
            queue_peek: declare("wang_queue_peek", &[ptr], &[types::I64])?,
            queue_len: declare("wang_queue_len", &[ptr], &[types::I64])?,
            mock_set: declare("wang_mock_set", &[ptr, types::I64], &[])?,
            mock_get: declare("wang_mock_get", &[ptr], &[types::I64])?,
            mock_has: declare("wang_mock_has", &[ptr], &[types::I64])?,
            mock_clear: declare("wang_mock_clear", &[], &[])?,
            f64_bits: declare("wang_f64_bits", &[types::F64], &[types::I64])?,
            bits_f64: declare("wang_bits_f64", &[types::I64], &[types::F64])?,
            json_parse: declare("wang_json_parse", &[ptr], &[ptr])?,
            json_get: declare("wang_json_get", &[ptr, ptr], &[types::I64])?,
            json_set: declare("wang_json_set", &[ptr, ptr, types::I64], &[])?,
            json_type: declare("wang_json_type", &[types::I64], &[ptr])?,
            json_stringify: declare("wang_json_stringify", &[types::I64], &[ptr])?,
            json_pretty: declare("wang_json_pretty", &[types::I64], &[ptr])?,
            json_get_path: declare("wang_json_get_path", &[ptr, ptr], &[types::I64])?,
            json_has_path: declare("wang_json_has_path", &[ptr, ptr], &[types::I64])?,
            json_remove: declare("wang_json_remove", &[ptr, ptr], &[types::I64])?,
            json_from_i64: declare("wang_json_from_i64", &[types::I64], &[types::I64])?,
            json_as_i64: declare("wang_json_as_i64", &[types::I64], &[types::I64])?,
            json_from_bool: declare("wang_json_from_bool", &[types::I64], &[types::I64])?,
            json_as_bool: declare("wang_json_as_bool", &[types::I64], &[types::I64])?,
            json_from_f64: declare("wang_json_from_f64", &[types::F64], &[types::I64])?,
            json_as_f64: declare("wang_json_as_f64", &[types::I64], &[types::F64])?,
            yaml_parse: declare("wang_yaml_parse", &[ptr], &[ptr])?,
            str_len: declare("wang_str_len", &[ptr], &[types::I64])?,
            str_contains: declare("wang_str_contains", &[ptr, ptr], &[types::I64])?,
            str_starts: declare("wang_str_starts", &[ptr, ptr], &[types::I64])?,
            str_ends: declare("wang_str_ends", &[ptr, ptr], &[types::I64])?,
            str_index_of: declare("wang_str_index_of", &[ptr, ptr], &[types::I64])?,
            str_substr: declare("wang_str_substr", &[ptr, types::I64, types::I64], &[ptr])?,
            str_replace: declare("wang_str_replace", &[ptr, ptr, ptr], &[ptr])?,
            str_upper: declare("wang_str_upper", &[ptr], &[ptr])?,
            str_lower: declare("wang_str_lower", &[ptr], &[ptr])?,
            str_trim: declare("wang_str_trim", &[ptr], &[ptr])?,
            str_split: declare("wang_str_split", &[ptr, ptr], &[types::I64])?,
            str_to_i64: declare("wang_str_to_i64", &[ptr], &[types::I64])?,
            str_to_f64: declare("wang_str_to_f64", &[ptr], &[types::F64])?,
            panic_str: declare("wang_panic_str", &[ptr], &[])?,
        })
    }
}

/// Stable 63-bit type id for a struct/class key. The low bit is cleared so the
/// value never collides with a tagged json slot, and it is recorded both when
/// the object is constructed and when interface dispatch compares receivers.
fn type_id_of(key: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash & 0x7FFF_FFFF_FFFF_FFFE
}

#[derive(Clone, Copy)]
struct LoopTargets {    break_block: Block,
    continue_block: Block,
}

struct FnState {
    scopes: Vec<HashMap<String, (Variable, Type)>>,
    loops: Vec<LoopTargets>,
    cancel_block: Option<Block>,
    /// String/handle values this statement lowering allocated itself (string
    /// literals and interpolation results). They are freed as soon as a
    /// consuming operation copies them, so loops no longer accumulate one
    /// dead temporary per iteration.
    temps: HashSet<Value>,
}

impl FnState {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
            cancel_block: None,
            temps: HashSet::new(),
        }
    }

    fn lookup(&self, name: &str) -> Option<Variable> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).map(|(var, _)| *var))
    }

    /// Declared Wang type of a local, used where the checker left a node untyped
    /// (for example the receiver passed straight to `reflect.field_set`).
    fn lookup_type(&self, name: &str) -> Option<Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).map(|(_, ty)| ty.clone()))
    }

    fn bind(&mut self, builder: &mut FunctionBuilder, name: &str, ty: ClTy) -> Variable {
        self.bind_typed(builder, name, ty, Type::Void)
    }

    fn bind_typed(
        &mut self,
        builder: &mut FunctionBuilder,
        name: &str,
        ty: ClTy,
        wang_ty: Type,
    ) -> Variable {
        let var = builder.declare_var(ty.ir());
        self.scopes
            .last_mut()
            .expect("function scope")
            .insert(name.to_string(), (var, wang_ty));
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
        fast_compile: bool,
    ) -> Result<Self, String> {
        let test_mode = !test_entries.is_empty();
        let host = Triple::host();
        let target = match target {
            Some(raw) => parse_target(raw)?,
            None => host.clone(),
        };
        let cross = target != host;
        let mut flag_builder = settings::builder();
        if fast_compile {
            flag_builder
                .set("opt_level", "none")
                .map_err(|e| e.to_string())?;
            let _ = flag_builder.set("enable_verifier", "false");
        }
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
                ffi_resolve: FuncId::from_u32(0),
                ptr_alloc: FuncId::from_u32(0),
                ptr_free: FuncId::from_u32(0),
                ptr_check: FuncId::from_u32(0),
                ptr_resolve: FuncId::from_u32(0),
                ptr_to_cstr: FuncId::from_u32(0),
                ptr_read_cstr: FuncId::from_u32(0),
                str_new: FuncId::from_u32(0),
                str_concat: FuncId::from_u32(0),
                str_concat_imm: FuncId::from_u32(0),
                rt_free: FuncId::from_u32(0),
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
                math: HashMap::new(),
                list_join: FuncId::from_u32(0),
                sha256_text: FuncId::from_u32(0),
                sha1_text: FuncId::from_u32(0),
                sha256_bytes: FuncId::from_u32(0),
                sha1_bytes: FuncId::from_u32(0),
                hmac_sha256: FuncId::from_u32(0),
                hmac_sha256_hex: FuncId::from_u32(0),
                pbkdf2_sha256: FuncId::from_u32(0),
                pbkdf2_sha256_hex: FuncId::from_u32(0),
                fs_mkdir: FuncId::from_u32(0),
                sys_call: FuncId::from_u32(0),
                os_cwd: FuncId::from_u32(0),
                http_response: FuncId::from_u32(0),
                os_args: FuncId::from_u32(0),
                b64_encode: FuncId::from_u32(0),
                b64_decode: FuncId::from_u32(0),
                uuid_new: FuncId::from_u32(0),
                uuid_v7: FuncId::from_u32(0),
                plugin: None,
                obj_new: FuncId::from_u32(0),
                obj_get: FuncId::from_u32(0),
                obj_set: FuncId::from_u32(0),
                obj_set_type: FuncId::from_u32(0),
                obj_type: FuncId::from_u32(0),
                list_new: FuncId::from_u32(0),
                list_push: FuncId::from_u32(0),
                list_pop: FuncId::from_u32(0),
                list_get: FuncId::from_u32(0),
                list_set: FuncId::from_u32(0),
                list_len: FuncId::from_u32(0),
                list_insert: FuncId::from_u32(0),
                list_remove: FuncId::from_u32(0),
                list_contains: FuncId::from_u32(0),
                list_clear: FuncId::from_u32(0),
                map_new: FuncId::from_u32(0),
                map_set: FuncId::from_u32(0),
                map_get: FuncId::from_u32(0),
                map_has: FuncId::from_u32(0),
                map_remove: FuncId::from_u32(0),
                map_len: FuncId::from_u32(0),
                map_keys: FuncId::from_u32(0),
                set_new: FuncId::from_u32(0),
                set_add: FuncId::from_u32(0),
                set_has: FuncId::from_u32(0),
                set_remove: FuncId::from_u32(0),
                set_len: FuncId::from_u32(0),
                queue_new: FuncId::from_u32(0),
                queue_push: FuncId::from_u32(0),
                queue_pop: FuncId::from_u32(0),
                queue_peek: FuncId::from_u32(0),
                queue_len: FuncId::from_u32(0),
                mock_set: FuncId::from_u32(0),
                mock_get: FuncId::from_u32(0),
                mock_has: FuncId::from_u32(0),
                mock_clear: FuncId::from_u32(0),
                f64_bits: FuncId::from_u32(0),
                bits_f64: FuncId::from_u32(0),
                json_parse: FuncId::from_u32(0),
                json_get: FuncId::from_u32(0),
                json_set: FuncId::from_u32(0),
                json_type: FuncId::from_u32(0),
                json_stringify: FuncId::from_u32(0),
                json_pretty: FuncId::from_u32(0),
                json_get_path: FuncId::from_u32(0),
                json_has_path: FuncId::from_u32(0),
                json_remove: FuncId::from_u32(0),
                json_from_i64: FuncId::from_u32(0),
                json_as_i64: FuncId::from_u32(0),
                json_from_bool: FuncId::from_u32(0),
                json_as_bool: FuncId::from_u32(0),
                json_from_f64: FuncId::from_u32(0),
                json_as_f64: FuncId::from_u32(0),
                yaml_parse: FuncId::from_u32(0),
                str_len: FuncId::from_u32(0),
                str_contains: FuncId::from_u32(0),
                str_starts: FuncId::from_u32(0),
                str_ends: FuncId::from_u32(0),
                str_index_of: FuncId::from_u32(0),
                str_substr: FuncId::from_u32(0),
                str_replace: FuncId::from_u32(0),
                str_upper: FuncId::from_u32(0),
                str_lower: FuncId::from_u32(0),
                str_trim: FuncId::from_u32(0),
                str_split: FuncId::from_u32(0),
                str_to_i64: FuncId::from_u32(0),
                str_to_f64: FuncId::from_u32(0),
                panic_str: FuncId::from_u32(0),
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
        if f.is_extern {
            return self.compile_extern(builder, entry, f);
        }
        let cancel_bb = builder.create_block();
        state.cancel_block = Some(cancel_bb);
        let method = is_method_key(&f.key);
        let mut index = 0usize;
        if method {
            let self_var = state.bind(builder, "self", ClTy::I64);
            builder.def_var(self_var, builder.block_params(entry)[0]);
            index = 1;
        }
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
            state.temps.clear();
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
        let sigref = builder.func.dfg.ext_funcs[callee].signature;
        let sig = &builder.func.dfg.signatures[sigref];
        let want: Vec<types::Type> = sig.params.iter().map(|p| p.value_type).collect();
        let mut widened = Vec::with_capacity(args.len());
        for (i, &arg) in args.iter().enumerate() {
            let want_ty = want.get(i).copied().unwrap_or(types::I64);
            let got = builder.func.dfg.value_type(arg);
            let v = if got == types::I8 && want_ty == types::I64 {
                builder.ins().uextend(types::I64, arg)
            } else if got == types::I64 && want_ty == types::I8 {
                builder.ins().ireduce(types::I8, arg)
            } else {
                arg
            };
            widened.push(v);
        }
        let call = builder.ins().call(callee, &widened);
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
        let (target, _) = self
            .funcs
            .get(key)
            .cloned()
            .ok_or_else(|| format!("AOT task entry `{}` was not declared", key))?;
        let n = self.thunk_count;
        self.thunk_count += 1;
        let name = format!("wang_task_thunk_{}", n);
        let ptr = self.module.target_config().pointer_type();
        let mut sig = Signature::new(self.call_conv);
        sig.params.push(AbiParam::new(ptr));
        // Defined in this object: the in-tree linker has no C compilation step,
        // so emitting the trampoline as C text (the old `thunks` string) left
        // `wang_task_thunk_N` as an unresolved import and the image refused to
        // load with 0xC0000139.
        let id = self
            .module
            .declare_function(&name, Linkage::Local, &sig)
            .map_err(|e| format!("cannot declare AOT task thunk `{}`: {}", name, e))?;
        let mut ctx = Context::new();
        ctx.func = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, id.as_u32()),
            sig,
        );
        let mut func_ctx = FunctionBuilderContext::new();
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
            let block = builder.create_block();
            builder.append_block_params_for_function_params(block);
            builder.switch_to_block(block);
            builder.seal_block(block);
            let raw = builder.block_params(block)[0];
            let mut args = Vec::new();
            for (i, (_, ty)) in f.params.iter().enumerate() {
                let ct = cl_type(ty)?
                    .ok_or_else(|| format!("AOT task entry `{}` has a void parameter", key))?
                    .ir();
                let bits = builder.ins().load(
                    types::I64,
                    MemFlagsData::trusted(),
                    raw,
                    ((i as i32) + 1) * 8,
                );
                let value = match ct {
                    types::I64 => bits,
                    types::I8 => builder.ins().ireduce(types::I8, bits),
                    types::F64 => builder.ins().bitcast(types::F64, MemFlagsData::new(), bits),
                    other => {
                        return Err(format!(
                            "AOT task entry `{}` cannot marshal parameter type {:?}",
                            key, other
                        ))
                    }
                };
                args.push(value);
            }
            let tref = self.module.declare_func_in_func(target, builder.func);
            builder.ins().call(tref, &args);
            builder.ins().return_(&[]);
            builder.seal_all_blocks();
            builder.finalize(self.module.target_config());
        }
        self.module
            .define_function(id, &mut ctx)
            .map_err(|e| format!("cannot define AOT task thunk `{}`: {:?}", name, e))?;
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
                let var = state.bind_typed(builder, name, ct, ty.clone());
                let stored = self.coerce(builder, value, ct);
                builder.def_var(var, stored);
            }
            Stmt::Assign {
                target, op, value, ..
            } => {
                match &target.kind {
                    ExprKind::Ident(name) => {
                        let Some(var) = state.lookup(name) else {
                            return Err(format!("AOT cannot assign unknown variable `{}`", name));
                        };
                        let target_ct = cl_type(&self.expr_type(target.id)?)?
                            .unwrap_or(ClTy::I64);
                        // `out = out + rhs`: the left operand is the owned local being
                        // reassigned, so reuse its buffer in place (str_concat frees the
                        // old left when it grows). Anything else keeps the non-destructive
                        // concat so borrowed/constant left operands are not freed.
                        let self_add = matches!(&value.kind,
                            ExprKind::Binary { op: BinOp::Add, left, .. }
                            if matches!(left.kind, ExprKind::Ident(ref n) if n == name));
                        let result = if *op == AssignOp::Set && !self_add {
                            self.expr(builder, state, value)?
                        } else {
                            let lhs = builder.use_var(var);
                            let (bin, rhs) = if *op == AssignOp::Set {
                                let ExprKind::Binary { right, .. } = &value.kind else {
                                    return Err("internal: self-add RHS mismatch".to_string());
                                };
                                (BinOp::Add, self.expr(builder, state, right)?)
                            } else {
                                let bin = match op {
                                    AssignOp::Add => BinOp::Add,
                                    AssignOp::Sub => BinOp::Sub,
                                    AssignOp::Mul => BinOp::Mul,
                                    AssignOp::Div => BinOp::Div,
                                    AssignOp::Mod => BinOp::Mod,
                                    AssignOp::Set => unreachable!(),
                                };
                                (bin, self.expr(builder, state, value)?)
                            };
                            let result = self.binary(
                                builder,
                                lhs,
                                &self.expr_type(target.id)?,
                                bin,
                                rhs,
                                &self.expr_type(value.id)?,
                                true,
                            )?;
                            if state.temps.remove(&rhs) {
                                self.free_rt(builder, rhs);
                            }
                            result
                        };
                        let stored = self.coerce(builder, result, target_ct);
                        builder.def_var(var, stored);
                    }
                    ExprKind::Field { base, name } => {
                        let obj = self.expr(builder, state, base)?;
                        let base_ty = self.expr_type(base.id)?;
                        let Type::Struct(key) = base_ty else {
                            return Err(format!("AOT field write on non-struct `{}`", base_ty));
                        };
                        let def_idx = self.struct_field_index(&key, name)?;
                        let field_ty = self.struct_field_type(&key, name);
                        let idx_v = builder.ins().iconst(types::I64, def_idx as i64);
                        let cur_slot = self
                            .call_runtime(builder, self.runtime.obj_get, &[obj, idx_v])
                            .ok_or_else(|| "AOT obj_get returned no slot".to_string())?;
                        let cur = self.value_from_slot(builder, cur_slot, &field_ty);
                        let rhs = self.expr(builder, state, value)?;
                        let rhs_ty = self.expr_type(value.id)?;
                        let result = if *op == AssignOp::Set {
                            rhs
                        } else {
                            let bin = match op {
                                AssignOp::Add => BinOp::Add,
                                AssignOp::Sub => BinOp::Sub,
                                AssignOp::Mul => BinOp::Mul,
                                AssignOp::Div => BinOp::Div,
                                AssignOp::Mod => BinOp::Mod,
                                AssignOp::Set => unreachable!(),
                            };
                            self.binary(builder, cur, &field_ty, bin, rhs, &rhs_ty, false)?
                        };
                        let slot = self.slot_from_value(builder, result, &field_ty);
                        self.call_runtime(
                            builder,
                            self.runtime.obj_set,
                            &[obj, idx_v, slot],
                        );
                    }
                    ExprKind::Index { base, index } => {
                        let h = self.expr(builder, state, base)?;
                        let i = self.expr(builder, state, index)?;
                        let base_ty = self.expr_type(base.id)?;
                        let inner = match &base_ty {
                            Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => {
                                (**t).clone()
                            }
                            other => {
                                return Err(format!(
                                    "AOT index write on non-list/array `{}`",
                                    other
                                ))
                            }
                        };
                        let cur_slot = self
                            .call_runtime(builder, self.runtime.list_get, &[h, i])
                            .ok_or_else(|| "AOT list_get returned no slot".to_string())?;
                        let cur = self.value_from_slot(builder, cur_slot, &inner);
                        let rhs = self.expr(builder, state, value)?;
                        let rhs_ty = self.expr_type(value.id)?;
                        let result = if *op == AssignOp::Set {
                            rhs
                        } else {
                            let bin = match op {
                                AssignOp::Add => BinOp::Add,
                                AssignOp::Sub => BinOp::Sub,
                                AssignOp::Mul => BinOp::Mul,
                                AssignOp::Div => BinOp::Div,
                                AssignOp::Mod => BinOp::Mod,
                                AssignOp::Set => unreachable!(),
                            };
                            self.binary(builder, cur, &inner, bin, rhs, &rhs_ty, false)?
                        };
                        let slot = self.slot_from_value(builder, result, &inner);
                        self.call_runtime(builder, self.runtime.list_set, &[h, i, slot]);
                    }
                    _ => return Err("AOT only supports assignment to locals, fields and indexes".to_string()),
                }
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
                let raw = self.expr(builder, state, cond)?;
                let condition = self.as_bool(builder, raw);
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
                let raw = self.expr(builder, state, cond)?;
                let condition = self.as_bool(builder, raw);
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
                    let raw = self.expr(builder, state, value)?;
                    let out = match self.expr_type(value.id)? {
                        Type::Bool => self.as_bool(builder, raw),
                        _ => raw,
                    };
                    builder.ins().return_(&[out]);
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
            ExprKind::EnumVariant { value, .. } => {
                Ok(builder.ins().iconst(types::I64, *value))
            }
            ExprKind::Float(value) => Ok(builder.ins().f64const(*value)),
            ExprKind::Bool(value) => Ok(builder.ins().iconst(types::I8, i64::from(*value))),
            ExprKind::Str(segments) => {
                let value = self.string_value(builder, state, segments)?;
                state.temps.insert(value);
                Ok(value)
            }
            ExprKind::Ident(name) => {
                if let Some(var) = state.lookup(name) {
                    return Ok(builder.use_var(var));
                }
                match self.program.resolutions.get(expr.id as usize) {
                    Some(Res::Global { module, name }) => {
                        let key = format!("m{module}::{name}");
                        let def = self
                            .program
                            .globals
                            .get(&key)
                            .ok_or_else(|| format!("AOT cannot resolve global `{}`", name))?;
                        if def.mutable {
                            return Err(
                                "AOT does not support mutable (`var`) globals yet: no global \
                                 slot backing store; mutable state needs a global slot array \
                                 plus one-time init lowering"
                                    .to_string(),
                            );
                        }
                        match &def.init {
                            Some(init) => self.expr(builder, state, init),
                            None => Err(format!("AOT global `{}` has no initializer", name)),
                        }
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
                        let wide = if builder.func.dfg.value_type(value) == types::I8 {
                            builder.ins().uextend(types::I64, value)
                        } else {
                            value
                        };
                        let one = builder.ins().iconst(types::I64, 1);
                        Ok(builder.ins().bxor(wide, one))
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
                let result = self.binary(builder, lhs, &lhs_ty, *op, rhs, &rhs_ty, false)?;
                if matches!(lhs_ty, Type::Str) && *op == BinOp::Add {
                    // `a + b` on strings copies into a fresh buffer, so any
                    // operand this lowering allocated itself is dead once the
                    // call returns. Operands that came from a variable are
                    // borrowed and stay untouched.
                    for operand in [lhs, rhs] {
                        if state.temps.remove(&operand) {
                            self.free_rt(builder, operand);
                        }
                    }
                    state.temps.insert(result);
                }
                Ok(result)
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
            ExprKind::Field { base, name } => self.field_access(builder, state, base, name),
            ExprKind::Index { base, index } => self.index_access(builder, state, base, index),
            ExprKind::Array(items) => self.array_literal(builder, state, expr, items),
            ExprKind::StructLit { fields, .. } => self.struct_lit(builder, state, expr, fields),
            ExprKind::BytesLit(_) => Err("byte[] literal is not supported by the AOT backend".to_string()),
        }
    }

    fn struct_field_count(&self, key: &str) -> usize {
        self.program
            .structs
            .get(key)
            .map(|def| def.fields.len())
            .unwrap_or(0)
    }

    fn struct_field_index(&self, key: &str, name: &str) -> Result<usize, String> {
        let def = self
            .program
            .structs
            .get(key)
            .ok_or_else(|| format!("AOT cannot find struct `{}`", key))?;
        def.fields
            .iter()
            .position(|(n, _, _)| n == name)
            .ok_or_else(|| format!("AOT struct `{}` has no field `{}`", def.name, name))
    }

    fn struct_field_type(&self, key: &str, name: &str) -> Type {
        self.program
            .structs
            .get(key)
            .and_then(|def| def.field_type(name).cloned())
            .unwrap_or(Type::Void)
    }

    fn slot_from_value(
        &mut self,
        builder: &mut FunctionBuilder,
        value: Value,
        ty: &Type,
    ) -> Value {
        match ty {
            Type::Float(_) | Type::LitFloat(_) => {
                // A literal may be typed float by the checker while codegen still
                // produced an integer constant (e.g. `3` inside `[1, 2.5, 3]`).
                let actual = builder.func.dfg.value_type(value);
                let value = if actual == types::I64 || actual == types::I32 {
                    builder.ins().fcvt_from_sint(types::F64, value)
                } else {
                    value
                };
                self.call_runtime(builder, self.runtime.f64_bits, &[value])
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0))
            }
            _ => value,
        }
    }

    fn value_from_slot(
        &mut self,
        builder: &mut FunctionBuilder,
        slot: Value,
        ty: &Type,
    ) -> Value {
        match ty {
            Type::Float(_) | Type::LitFloat(_) => self
                .call_runtime(builder, self.runtime.bits_f64, &[slot])
                .unwrap_or_else(|| builder.ins().f64const(0.0)),
            Type::Bool => builder.ins().ireduce(types::I8, slot),
            _ => slot,
        }
    }

    fn struct_lit(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        expr: &Expr,
        fields: &[(String, Expr)],
    ) -> Result<Value, String> {
        let key = match self.program.resolutions.get(expr.id as usize) {
            Some(Res::StructCtor { key }) => key.clone(),
            _ => return Err("AOT cannot resolve struct literal".to_string()),
        };
        let def_count = self.struct_field_count(&key);
        let count = builder.ins().iconst(types::I64, def_count as i64);
        let obj = self
            .call_runtime(builder, self.runtime.obj_new, &[count])
            .ok_or_else(|| "AOT obj_new returned no handle".to_string())?;
        // Stamp the concrete type so interface dispatch can recognise it.
        let type_id = builder.ins().iconst(types::I64, type_id_of(&key) as i64);
        let obj = self
            .call_runtime(builder, self.runtime.obj_set_type, &[obj, type_id])
            .unwrap_or(obj);
        for (fname, value_expr) in fields {
            let idx = self.struct_field_index(&key, fname)?;
            let v = self.expr(builder, state, value_expr)?;
            let ty = self.expr_type(value_expr.id)?;
            let slot = self.slot_from_value(builder, v, &ty);
            let idx_v = builder.ins().iconst(types::I64, idx as i64);
            self.call_runtime(builder, self.runtime.obj_set, &[obj, idx_v, slot]);
        }
        Ok(obj)
    }

    /// Materialise a struct with every field at its type's zero value, matching
    /// what `reflect.new(name)` returns in the interpreter.
    fn default_struct(
        &mut self,
        builder: &mut FunctionBuilder,
        key: &str,
    ) -> Result<Value, String> {
        let field_count = self.struct_field_count(key);
        let count = builder.ins().iconst(types::I64, field_count as i64);
        let obj = self
            .call_runtime(builder, self.runtime.obj_new, &[count])
            .ok_or_else(|| "AOT obj_new returned no handle".to_string())?;
        let type_id = builder.ins().iconst(types::I64, type_id_of(key) as i64);
        let obj = self
            .call_runtime(builder, self.runtime.obj_set_type, &[obj, type_id])
            .unwrap_or(obj);
        let fields = self
            .program
            .structs
            .get(key)
            .map(|def| def.fields.clone())
            .unwrap_or_default();
        for (idx, (_name, ty, _annotations)) in fields.iter().enumerate() {
            let zero = match ty {
                Type::Str => {
                    let empty = self.make_string(builder, b"")?;
                    self.slot_from_value(builder, empty, ty)
                }
                Type::List(_) => self
                    .call_runtime(builder, self.runtime.list_new, &[])
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)),
                Type::Map(_, _) => self
                    .call_runtime(builder, self.runtime.map_new, &[])
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)),
                Type::Set(_) => self
                    .call_runtime(builder, self.runtime.set_new, &[])
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)),
                Type::Queue(_) => self
                    .call_runtime(builder, self.runtime.queue_new, &[])
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)),
                Type::Float(_) | Type::LitFloat(_) => {
                    let zero = builder.ins().f64const(0.0);
                    self.slot_from_value(builder, zero, ty)
                }
                _ => builder.ins().iconst(types::I64, 0),
            };
            let idx_v = builder.ins().iconst(types::I64, idx as i64);
            self.call_runtime(builder, self.runtime.obj_set, &[obj, idx_v, zero]);
        }
        Ok(obj)
    }

    fn field_access(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        base: &Expr,
        name: &str,
    ) -> Result<Value, String> {
        let base_ty = self.expr_type(base.id)?;
        let obj = self.expr(builder, state, base)?;
        let Type::Struct(key) = base_ty else {
            return Err(format!("AOT field access on non-struct `{}`", base_ty));
        };
        let idx = self.struct_field_index(&key, name)?;
        let idx_v = builder.ins().iconst(types::I64, idx as i64);
        let slot = self
            .call_runtime(builder, self.runtime.obj_get, &[obj, idx_v])
            .ok_or_else(|| "AOT obj_get returned no slot".to_string())?;
        let field_ty = self.struct_field_type(&key, name);
        Ok(self.value_from_slot(builder, slot, &field_ty))
    }

    fn index_access(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        base: &Expr,
        index: &Expr,
    ) -> Result<Value, String> {
        let base_ty = self.expr_type(base.id)?;
        let h = self.expr(builder, state, base)?;
        let i = self.expr(builder, state, index)?;
        let inner = match &base_ty {
            Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => (**t).clone(),
            other => return Err(format!("AOT indexing only supports lists/arrays, got `{}`", other)),
        };
        let slot = self
            .call_runtime(builder, self.runtime.list_get, &[h, i])
            .ok_or_else(|| "AOT list_get returned no slot".to_string())?;
        Ok(self.value_from_slot(builder, slot, &inner))
    }

    fn array_literal(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        expr: &Expr,
        items: &[Expr],
    ) -> Result<Value, String> {
        let h = self
            .call_runtime(builder, self.runtime.list_new, &[])
            .ok_or_else(|| "AOT list_new returned no handle".to_string())?;
        // A mixed literal like `[1, 2.5, 3]` has a float element type while
        // individual items are integer literals; the interpreter stores them as
        // floats, so widen before boxing.
        let mut element_ty = match self.expr_type(expr.id)? {
            Type::Array(inner) | Type::List(inner) | Type::ReadOnlyList(inner) => Some(*inner),
            _ => None,
        };
        let any_float = items.iter().any(|item| {
            matches!(
                self.expr_type(item.id),
                Ok(Type::Float(_)) | Ok(Type::LitFloat(_))
            )
        });
        if any_float
            && !matches!(
                element_ty,
                Some(Type::Float(_)) | Some(Type::LitFloat(_))
            )
        {
            element_ty = Some(Type::Float(wang_core::types::FloatTy::F64));
        }
        for item in items {
            let mut v = self.expr(builder, state, item)?;
            let ty = self.expr_type(item.id)?;
            let target = element_ty.clone().unwrap_or_else(|| ty.clone());
            if matches!(target, Type::Float(_) | Type::LitFloat(_))
                && matches!(ty, Type::Int(_) | Type::UInt(_) | Type::LitInt(_))
            {
                v = builder.ins().fcvt_from_sint(types::F64, v);
            }
            let slot = self.slot_from_value(builder, v, &target);
            self.call_runtime(builder, self.runtime.list_push, &[h, slot]);
        }
        Ok(h)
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
                for (i, arg) in args.iter().enumerate() {
                    let v = self.expr(builder, state, arg)?;
                    let expected = sig
                        .params
                        .get(i)
                        .map(|p| p.value_type)
                        .unwrap_or(types::I64);
                    // The interpreter implicitly widens integer literals to a
                    // float parameter (`fn f(x: float64)` called with `3`), so
                    // the native call must insert the same conversion.
                    let arg_ty = self.expr_type(arg.id)?;
                    let coerced = if expected == types::F64
                        && matches!(
                            arg_ty,
                            Type::Int(_) | Type::UInt(_) | Type::LitInt(_)
                        ) {
                        builder.ins().fcvt_from_sint(types::F64, v)
                    } else {
                        self.coerce_sig_arg(builder, v, expected)
                    };
                    values.push(coerced);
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
                    Type::List(_) | Type::Array(_) | Type::ReadOnlyList(_) => {
                        self.list_method(builder, state, name, receiver, &recv_ty, args)
                    }
                    Type::Map(_, _) => {
                        self.map_method(builder, state, name, receiver, &recv_ty, args)
                    }
                    Type::Set(_) => self.set_method(builder, state, name, receiver, &recv_ty, args),
                    Type::Queue(_) => {
                        self.queue_method(builder, state, name, receiver, &recv_ty, args)
                    }
                    Type::Str => self.string_method(builder, state, name, receiver, args),
                    other => Err(format!("AOT does not support methods on `{}` yet", other)),
                }
            }
            Some(Res::UserMethod { key, .. }) => {
                let ExprKind::Field { base, .. } = &_callee.kind else {
                    return Err("invalid AOT method call".to_string());
                };
                let (func_id, sig) = self
                    .funcs
                    .get(key)
                    .cloned()
                    .ok_or_else(|| format!("AOT method `{}` was not compiled", key))?;
                let receiver = self.expr(builder, state, base)?;
                let mut values = Vec::with_capacity(args.len() + 1);
                values.push(receiver);
                for (i, arg) in args.iter().enumerate() {
                    let v = self.expr(builder, state, arg)?;
                    let expected = sig
                        .params
                        .get(i + 1)
                        .map(|p| p.value_type)
                        .unwrap_or(types::I64);
                    values.push(self.coerce_sig_arg(builder, v, expected));
                }
                if sig.params.len() != values.len() {
                    return Err(format!("AOT method arity mismatch for `{}`", key));
                }
                let callee = self.module.declare_func_in_func(func_id, builder.func);
                let call = builder.ins().call(callee, &values);
                Ok(builder
                    .inst_results(call)
                    .first()
                    .copied()
                    .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)))
            }
            Some(Res::InterfaceMethod { interface, method }) => {
                let ExprKind::Field { base, .. } = &_callee.kind else {
                    return Err("invalid AOT interface method call".to_string());
                };
                let receiver = self.expr(builder, state, base)?;
                let tag = self
                    .call_runtime(builder, self.runtime.obj_type, &[receiver])
                    .ok_or_else(|| "AOT obj_type returned no value".to_string())?;
                // Every class that implements the interface, paired with the
                // concrete method that satisfies it.
                let mut candidates: Vec<(u64, String, FuncId, Signature)> = Vec::new();
                for (key, def) in &self.program.structs {
                    if !def.implements.iter().any(|i| i == interface) {
                        continue;
                    }
                    let method_key = format!("{}::{}", key, method);
                    if let Some((id, sig)) = self.funcs.get(&method_key) {
                        candidates.push((type_id_of(key), method_key, *id, sig.clone()));
                    }
                }
                if candidates.is_empty() {
                    return Err(format!(
                        "AOT found no implementation of `{}::{}`",
                        interface, method
                    ));
                }
                let ret_ty = candidates[0]
                    .3
                    .returns
                    .first()
                    .map(|p| p.value_type)
                    .unwrap_or(types::I64);
                let mut values = vec![receiver];
                for (i, arg) in args.iter().enumerate() {
                    let v = self.expr(builder, state, arg)?;
                    let expected = candidates[0]
                        .3
                        .params
                        .get(i + 1)
                        .map(|p| p.value_type)
                        .unwrap_or(types::I64);
                    values.push(self.coerce_sig_arg(builder, v, expected));
                }
                let zero = if ret_ty == types::F64 {
                    builder.ins().f64const(0.0)
                } else {
                    builder.ins().iconst(ret_ty, 0)
                };
                let merge = builder.create_block();
                builder.append_block_param(merge, ret_ty);
                let last = candidates.len() - 1;
                for (i, (type_id, method_key, func_id, sig)) in candidates.iter().enumerate() {
                    let then_block = builder.create_block();
                    let next_block = builder.create_block();
                    let id = builder.ins().iconst(types::I64, *type_id as i64);
                    let eq = builder.ins().icmp(IntCC::Equal, tag, id);
                    builder
                        .ins()
                        .brif(eq, then_block, &[], next_block, &[]);
                    builder.switch_to_block(then_block);
                    let callee = self.module.declare_func_in_func(*func_id, builder.func);
                    if sig.params.len() != values.len() {
                        return Err(format!(
                            "AOT interface method `{}` arity mismatch",
                            method_key
                        ));
                    }
                    let call = builder.ins().call(callee, &values);
                    let result = builder
                        .inst_results(call)
                        .first()
                        .copied()
                        .unwrap_or(zero);
                    builder.ins().jump(merge, &[BlockArg::Value(result)]);
                    builder.switch_to_block(next_block);
                    if i == last {
                        builder.ins().jump(merge, &[BlockArg::Value(zero)]);
                    }
                }
                builder.switch_to_block(merge);
                Ok(builder.block_params(merge)[0])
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

    /// Widen a boolean value to an i64 ABI slot. Slot reads already return an
    /// i64; literal/comparison booleans are I8 and must be zero-extended.
    fn bool_widen(&self, builder: &mut FunctionBuilder, value: Value) -> Value {
        if builder.func.dfg.value_type(value) == types::I64 {
            value
        } else {
            builder.ins().uextend(types::I64, value)
        }
    }

    /// Store a value into an I64 local slot: zero-extend any I8 source.
    fn store_slot(&self, builder: &mut FunctionBuilder, value: Value) -> Value {
        if builder.func.dfg.value_type(value) == types::I8 {
            builder.ins().uextend(types::I64, value)
        } else {
            value
        }
    }

    /// Convert an argument to the cranelift type the callee signature expects,
    /// reinterpreting f64 <-> i64 slot bits across the ABI boundary.
    fn coerce_sig_arg(
        &mut self,
        builder: &mut FunctionBuilder,
        value: Value,
        expected: types::Type,
    ) -> Value {
        let vt = builder.func.dfg.value_type(value);
        if vt == expected {
            return value;
        }
        match (vt, expected) {
            (types::F64, types::I64) => self
                .call_runtime(builder, self.runtime.f64_bits, &[value])
                .unwrap_or_else(|| builder.ins().iconst(types::I64, 0)),
            (types::I64, types::F64) => self
                .call_runtime(builder, self.runtime.bits_f64, &[value])
                .unwrap_or_else(|| builder.ins().f64const(0.0)),
            _ => value,
        }
    }

    /// Coerce a freshly computed value to the local variable's declared type.
    fn coerce(&mut self, builder: &mut FunctionBuilder, value: Value, ct: ClTy) -> Value {
        match ct {
            ClTy::I8 => self.as_bool(builder, value),
            ClTy::F64 => {
                if builder.func.dfg.value_type(value) == types::F64 {
                    value
                } else {
                    self.call_runtime(builder, self.runtime.bits_f64, &[value])
                        .unwrap_or_else(|| builder.ins().f64const(0.0))
                }
            }
            ClTy::I64 => self.store_slot(builder, value),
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
            "Send" | "SendBlocking" => self.runtime.channel_send,
            "TrySend" => self.runtime.channel_try_send,
            "Receive" | "Recv" => self.runtime.channel_receive,
            "TryReceive" | "TryRecv" => self.runtime.channel_try_receive,
            "ReceiveOr" => self.runtime.channel_receive_or,
            "Close" => self.runtime.channel_close,
            "IsClosed" | "IsClosedForSend" | "IsClosedForReceive" => self.runtime.channel_closed,
            "Len" | "Size" => self.runtime.channel_len,
            "Capacity" => self.runtime.channel_capacity,
            _ => return Err(format!("AOT does not support `Channel.{}` yet", name)),
        };
        let mut call_args = vec![receiver];
        call_args.push(*values.first().unwrap_or(&zero));
        if name == "Capacity"
            || name == "IsClosed"
            || name == "Len"
            || name == "Size"
            || name == "Close"
            || name == "Receive"
            || name == "Recv"
            || name == "TryReceive"
            || name == "TryRecv"
        {
            call_args.truncate(1);
        }
        let out = self
            .call_runtime(builder, id, &call_args)
            .ok_or_else(|| format!("AOT `Channel.{}` returned no value", name))?;
        if matches!(
            name,
            "TrySend" | "IsClosed" | "IsClosedForSend" | "IsClosedForReceive"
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
            "Cancel" => self.runtime.task_cancel,
            "Join" | "Await" => self.runtime.task_join,
            "IsDone" => self.runtime.task_done,
            "IsCompleted" => self.runtime.task_completed,
            "IsCancelled" => self.runtime.task_cancelled,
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
            "Cancel" => self.runtime.token_cancel,
            "IsCancelled" => self.runtime.token_cancelled,
            "check" | "ThrowIfCancelled" => self.runtime.token_check,
            _ => return Err(format!("AOT does not support `Cancellation.{}` yet", name)),
        };
        let out = self
            .call_runtime(builder, id, &[receiver])
            .ok_or_else(|| format!("AOT `Cancellation.{}` returned no value", name))?;
        if matches!(name, "Cancel" | "IsCancelled") {
            Ok(self.as_bool(builder, out))
        } else {
            Ok(out)
        }
    }

    fn eval_args(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        args: &[Expr],
    ) -> Result<Vec<Value>, String> {
        let mut out = Vec::with_capacity(args.len());
        for arg in args {
            out.push(self.expr(builder, state, arg)?);
        }
        Ok(out)
    }

    fn slot_tag(ty: &Type) -> i64 {
        match ty {
            Type::Str => 1,
            t if is_handle_type(t) => 2,
            _ => 0,
        }
    }

    /// Equality tag for the collection's key/element type, not the receiver
    /// handle itself.
    fn coll_key_tag(ty: &Type) -> i64 {
        let inner = match ty {
            Type::Map(k, _) | Type::ReadOnlyMap(k, _) => Some(k.as_ref()),
            Type::List(t)
            | Type::Array(t)
            | Type::Set(t)
            | Type::Queue(t)
            | Type::ReadOnlyList(t)
            | Type::ReadOnlySet(t) => Some(t.as_ref()),
            _ => None,
        };
        inner.map_or(0, Self::slot_tag)
    }

    fn list_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        recv_ty: &Type,
        args: &[Expr],
    ) -> Result<Value, String> {
        let vals = self.eval_args(builder, state, args)?;
        let zero = builder.ins().iconst(types::I64, 0);
        match name {
            "Join" if matches!(recv_ty, Type::List(t) | Type::ReadOnlyList(t) if **t == Type::Str) => self
                .call_runtime(builder, self.runtime.list_join, &[receiver, vals[0]])
                .ok_or_else(|| "AOT list_join returned no value".to_string()),
            "Len" => self
                .call_runtime(builder, self.runtime.list_len, &[receiver])
                .ok_or_else(|| "AOT list_len returned no value".to_string()),
            "Push" => {
                let ty = self.expr_type(args[0].id)?;
                let slot = self.slot_from_value(builder, vals[0], &ty);
                self.call_runtime(builder, self.runtime.list_push, &[receiver, slot]);
                Ok(zero)
            }
            "Pop" => self
                .call_runtime(builder, self.runtime.list_pop, &[receiver])
                .ok_or_else(|| "AOT list_pop returned no value".to_string()),
            "Get" => {
                let inner = match recv_ty {
                    Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => (**t).clone(),
                    other => Type::Any,
                };
                let slot = self
                    .call_runtime(builder, self.runtime.list_get, &[receiver, vals[0]])
                    .ok_or_else(|| "AOT list_get returned no value".to_string())?;
                Ok(self.value_from_slot(builder, slot, &inner))
            }
            "Set" => {
                let ty = self.expr_type(args[1].id)?;
                let slot = self.slot_from_value(builder, vals[1], &ty);
                self.call_runtime(builder, self.runtime.list_set, &[receiver, vals[0], slot]);
                Ok(zero)
            }
            "Insert" => {
                let ty = self.expr_type(args[1].id)?;
                let slot = self.slot_from_value(builder, vals[1], &ty);
                self.call_runtime(builder, self.runtime.list_insert, &[receiver, vals[0], slot]);
                Ok(zero)
            }
            "Remove" => self
                .call_runtime(builder, self.runtime.list_remove, &[receiver, vals[0]])
                .ok_or_else(|| "AOT list_remove returned no value".to_string()),
            "Contains" => {
                let tag = builder.ins().iconst(types::I64, Self::coll_key_tag(recv_ty));
                self.call_runtime(builder, self.runtime.list_contains, &[receiver, vals[0], tag])
                    .ok_or_else(|| "AOT list_contains returned no value".to_string())
            }
            "Clear" => {
                self.call_runtime(builder, self.runtime.list_clear, &[receiver]);
                Ok(zero)
            }
            other => Err(format!("AOT does not support `List.{}` yet", other)),
        }
    }

    fn map_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        recv_ty: &Type,
        args: &[Expr],
    ) -> Result<Value, String> {
        let vals = self.eval_args(builder, state, args)?;
        let zero = builder.ins().iconst(types::I64, 0);
        let tag = builder.ins().iconst(types::I64, Self::coll_key_tag(recv_ty));
        match name {
            "Len" => self
                .call_runtime(builder, self.runtime.map_len, &[receiver])
                .ok_or_else(|| "AOT map_len returned no value".to_string()),
            "Keys" => self
                .call_runtime(builder, self.runtime.map_keys, &[receiver])
                .ok_or_else(|| "AOT map_keys returned no value".to_string()),
            "Set" => {
                let ty = self.expr_type(args[1].id)?;
                let slot = self.slot_from_value(builder, vals[1], &ty);
                self.call_runtime(builder, self.runtime.map_set, &[receiver, vals[0], slot, tag]);
                Ok(zero)
            }
            "Get" => self
                .call_runtime(builder, self.runtime.map_get, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT map_get returned no value".to_string()),
            "GetOr" => self
                .call_runtime(builder, self.runtime.map_get, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT map_get returned no value".to_string()),
            "Has" => self
                .call_runtime(builder, self.runtime.map_has, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT map_has returned no value".to_string()),
            "Remove" => self
                .call_runtime(builder, self.runtime.map_remove, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT map_remove returned no value".to_string()),
            other => Err(format!("AOT does not support `Map.{}` yet", other)),
        }
    }

    fn set_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        recv_ty: &Type,
        args: &[Expr],
    ) -> Result<Value, String> {
        let vals = self.eval_args(builder, state, args)?;
        let tag = builder.ins().iconst(types::I64, Self::coll_key_tag(recv_ty));
        match name {
            "Len" => self
                .call_runtime(builder, self.runtime.set_len, &[receiver])
                .ok_or_else(|| "AOT set_len returned no value".to_string()),
            "Add" => self
                .call_runtime(builder, self.runtime.set_add, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT set_add returned no value".to_string()),
            "Has" => self
                .call_runtime(builder, self.runtime.set_has, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT set_has returned no value".to_string()),
            "Remove" => self
                .call_runtime(builder, self.runtime.set_remove, &[receiver, vals[0], tag])
                .ok_or_else(|| "AOT set_remove returned no value".to_string()),
            other => Err(format!("AOT does not support `Set.{}` yet", other)),
        }
    }

    fn queue_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        _recv_ty: &Type,
        args: &[Expr],
    ) -> Result<Value, String> {
        let vals = self.eval_args(builder, state, args)?;
        let zero = builder.ins().iconst(types::I64, 0);
        match name {
            "Len" => self
                .call_runtime(builder, self.runtime.queue_len, &[receiver])
                .ok_or_else(|| "AOT queue_len returned no value".to_string()),
            "Push" | "Enqueue" => {
                self.call_runtime(builder, self.runtime.queue_push, &[receiver, vals[0]]);
                Ok(zero)
            }
            "Pop" | "Dequeue" => self
                .call_runtime(builder, self.runtime.queue_pop, &[receiver])
                .ok_or_else(|| "AOT queue_pop returned no value".to_string()),
            "Peek" => self
                .call_runtime(builder, self.runtime.queue_peek, &[receiver])
                .ok_or_else(|| "AOT queue_peek returned no value".to_string()),
            other => Err(format!("AOT does not support `Queue.{}` yet", other)),
        }
    }

    fn string_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        receiver: Value,
        args: &[Expr],
    ) -> Result<Value, String> {
        let vals = self.eval_args(builder, state, args)?;
        match name {
            "Len" => self
                .call_runtime(builder, self.runtime.str_len, &[receiver])
                .ok_or_else(|| "AOT str_len returned no value".to_string()),
            "Contains" => self
                .call_runtime(builder, self.runtime.str_contains, &[receiver, vals[0]])
                .ok_or_else(|| "AOT str_contains returned no value".to_string()),
            "StartsWith" => self
                .call_runtime(builder, self.runtime.str_starts, &[receiver, vals[0]])
                .ok_or_else(|| "AOT str_starts returned no value".to_string()),
            "EndsWith" => self
                .call_runtime(builder, self.runtime.str_ends, &[receiver, vals[0]])
                .ok_or_else(|| "AOT str_ends returned no value".to_string()),
            "IndexOf" => self
                .call_runtime(builder, self.runtime.str_index_of, &[receiver, vals[0]])
                .ok_or_else(|| "AOT str_index_of returned no value".to_string()),
            "Substr" => self
                .call_runtime(builder, self.runtime.str_substr, &[receiver, vals[0], vals[1]])
                .ok_or_else(|| "AOT str_substr returned no value".to_string()),
            "Replace" => self
                .call_runtime(builder, self.runtime.str_replace, &[receiver, vals[0], vals[1]])
                .ok_or_else(|| "AOT str_replace returned no value".to_string()),
            "ToUpper" => self
                .call_runtime(builder, self.runtime.str_upper, &[receiver])
                .ok_or_else(|| "AOT str_upper returned no value".to_string()),
            "ToLower" => self
                .call_runtime(builder, self.runtime.str_lower, &[receiver])
                .ok_or_else(|| "AOT str_lower returned no value".to_string()),
            "Trim" => self
                .call_runtime(builder, self.runtime.str_trim, &[receiver])
                .ok_or_else(|| "AOT str_trim returned no value".to_string()),
            "Split" => self
                .call_runtime(builder, self.runtime.str_split, &[receiver, vals[0]])
                .ok_or_else(|| "AOT str_split returned no value".to_string()),
            "ToInt" | "ToI64" => self
                .call_runtime(builder, self.runtime.str_to_i64, &[receiver])
                .ok_or_else(|| "AOT str_to_i64 returned no value".to_string()),
            "ToF64" => self
                .call_runtime(builder, self.runtime.str_to_f64, &[receiver])
                .ok_or_else(|| "AOT str_to_f64 returned no value".to_string()),
            other => Err(format!("AOT does not support `string.{}` yet", other)),
        }
    }

    fn builtin_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        args: &[Expr],
    ) -> Result<Value, String> {
        if name.starts_with("Ptr.") {
            return self.pointer_call(builder, state, name, args);
        }
        if name.starts_with("Log.") {
            return self.log_call(builder, state, name, args);
        }
        if name == "List.New" || name == "Map.New" || name == "Set.New" || name == "Queue.New" {
            let id = match name {
                "List.New" => self.runtime.list_new,
                "Map.New" => self.runtime.map_new,
                "Set.New" => self.runtime.set_new,
                _ => self.runtime.queue_new,
            };
            return self
                .call_runtime(builder, id, &[])
                .ok_or_else(|| format!("AOT `{}` returned no handle", name));
        }
        if name == "gc.collect" {
            return Err(
                "AOT `gc.collect` is removed: no automatic collector".to_string(),
            );
        }
        if name == "Reflect.New" {
            // The name is a compile-time literal in every supported program, so
            // the struct is resolved statically and materialised with the same
            // zero defaults the interpreter uses.
            let Some(struct_name) = args.first().and_then(literal_string) else {
                return Err(
                    "AOT `reflect.new` requires a compile-time string literal name".to_string()
                );
            };
            let key = self
                .program
                .structs
                .values()
                .find(|def| def.name == struct_name)
                .map(|def| def.key.clone())
                .ok_or_else(|| {
                    // A struct that is not part of the compiled program cannot be
                    // materialised at all — that is a backend capability gap, not a
                    // user typo, so it is reported as unsupported rather than as a
                    // config error (the CLI must not degrade it to the vm bundle).
                    format!("AOT does not support `reflect.new` for struct `{struct_name}` (not compiled into this program)")
                })?;
            return self.default_struct(builder, &key);
        }
        if name == "Reflect.FieldSet" {
            if args.len() != 3 {
                return Err("AOT `reflect.field_set` expects 3 arguments".to_string());
            }
            let mut obj_ty = self.expr_type(args[0].id)?;
            // The checker leaves a bare identifier argument untyped, so fall
            // back to the declared type of the local it names.
            if !matches!(obj_ty, Type::Struct(_)) {
                if let ExprKind::Ident(name) = &args[0].kind {
                    if let Some(declared) = state.lookup_type(name) {
                        obj_ty = declared;
                    }
                }
            }
            let field = literal_string(&args[1]);
            let obj = self.expr(builder, state, &args[0])?;
            let value = self.expr(builder, state, &args[2])?;
            let value_ty = self.expr_type(args[2].id)?;
            let slot = self.slot_from_value(builder, value, &value_ty);
            if let (Type::Struct(key), Some(field)) = (&obj_ty, field.as_ref()) {
                if let Ok(idx) = self.struct_field_index(key, field) {
                    let idx_v = builder.ins().iconst(types::I64, idx as i64);
                    self.call_runtime(builder, self.runtime.obj_set, &[obj, idx_v, slot]);
                    return Ok(builder.ins().iconst(types::I8, 1));
                }
            }
            return Ok(builder.ins().iconst(types::I8, 0));
        }
        if name == "Reflect.TypeOf" {
            let ty = args
                .first()
                .map(|arg| self.expr_type(arg.id))
                .transpose()?
                .unwrap_or(Type::Void);
            if let Some(arg) = args.first() {
                let _ = self.expr(builder, state, arg)?;
            }
            let simple = match ty {
                Type::Struct(key) => key.rsplit("::").next().unwrap_or("").to_string(),
                _ => String::new(),
            };
            return self.make_string(builder, simple.as_bytes());
        }
        if let Some((op, arity)) = sys_op(name) {
            if args.len() != arity {
                return Err(format!("AOT {name} expects {arity} arguments"));
            }
            if name == "Sys.Exec" {
                let argv = self.expr_type(args[1].id)?;
                if self.expr_type(args[0].id)? != Type::Str
                    || !matches!(argv, Type::List(t) | Type::Array(t) if *t == Type::Str)
                    || self.expr_type(args[2].id)? != Type::Str
                {
                    return Err("AOT Sys.Exec expects (string, List<string>, string)".into());
                }
            }
            if name == "Fs.Exists" && self.expr_type(args[0].id)? != Type::Str {
                return Err("AOT Fs.Exists expects a string path".into());
            }
            let zero = builder.ins().iconst(types::I64, 0);
            let mut slots = [zero; 3];
            // The fourth CAS argument is the memory-order expression.
            // Evaluate it for side effects; the runtime always uses SeqCst.
            for (i, arg) in args.iter().enumerate() {
                let v = self.expr(builder, state, arg)?;
                if let Some(slot) = slots.get_mut(i) {
                    *slot = self.coerce_sig_arg(builder, v, types::I64);
                }
            }
            let op_value = builder.ins().iconst(types::I64, op);
            let result = self
                .call_runtime(builder, self.runtime.sys_call, &[
                    op_value,
                    slots[0],
                    slots[1],
                    slots[2],
                ])
                .ok_or_else(|| format!("AOT `{name}` returned no value"))?;
            return Ok(if name == "Fs.Exists" { self.as_bool(builder, result) } else { result });
        }
        if name == "Sys.OsArgs" || name == "Os.Args" {
            return self
                .call_runtime(builder, self.runtime.os_args, &[])
                .ok_or_else(|| "AOT `sys.os_args` returned no value".to_string());
        }
        if name == "Sys.OsCwd" {
            return self
                .call_runtime(builder, self.runtime.os_cwd, &[])
                .ok_or_else(|| "AOT `sys.os_cwd` returned no value".to_string());
        }
        if name == "Http.Response" {
            let status = self.expr(builder, state, &args[0])?;
            let content_type = self.expr(builder, state, &args[1])?;
            let body = self.expr(builder, state, &args[2])?;
            return self
                .call_runtime(
                    builder,
                    self.runtime.http_response,
                    &[status, content_type, body],
                )
                .ok_or_else(|| "AOT `http.response` returned no value".to_string());
        }
        if name == "Sys.FsMkdir" {
            let path = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.fs_mkdir, &[path])
                .ok_or_else(|| "AOT `sys.fs_mkdir` returned no value".to_string());
        }
        if name == "Mock.Set" {
            let key = self.expr(builder, state, &args[0])?;
            let value = self.expr(builder, state, &args[1])?;
            self.call_runtime(builder, self.runtime.mock_set, &[key, value]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Mock.Get" || name == "Mock.GetI64" || name == "Mock.GetBool" {
            let key = self.expr(builder, state, &args[0])?;
            let out = self
                .call_runtime(builder, self.runtime.mock_get, &[key])
                .ok_or_else(|| "AOT `mock.get` returned no value".to_string())?;
            if name == "Mock.GetBool" {
                return Ok(self.as_bool(builder, out));
            }
            return Ok(out);
        }
        if name == "Mock.Has" {
            let key = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.mock_has, &[key])
                .ok_or_else(|| "AOT `mock.has` returned no value".to_string());
        }
        if name == "Mock.Clear" {
            self.call_runtime(builder, self.runtime.mock_clear, &[]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Json.Parse" {
            let s = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_parse, &[s])
                .ok_or_else(|| "AOT `json.parse` returned no handle".to_string());
        }
        if name == "Json.Get" {
            let doc = self.expr(builder, state, &args[0])?;
            let key = self.expr(builder, state, &args[1])?;
            return self
                .call_runtime(builder, self.runtime.json_get_path, &[doc, key])
                .ok_or_else(|| "AOT `json.get` returned no value".to_string());
        }
        if name == "Json.Type" {
            let slot = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_type, &[slot])
                .ok_or_else(|| "AOT `json.type` returned no value".to_string());
        }
        if matches!(name, "Json.Stringify" | "Json.Pretty") {
            let encoder = if name == "Json.Pretty" { self.runtime.json_pretty } else { self.runtime.json_stringify };
            let slot = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, encoder, &[slot])
                .ok_or_else(|| "AOT `json.stringify` returned no value".to_string());
        }
        if name == "Json.Set" {
            let doc = self.expr(builder, state, &args[0])?;
            let key = self.expr(builder, state, &args[1])?;
            let val = self.expr(builder, state, &args[2])?;
            self.call_runtime(builder, self.runtime.json_set, &[doc, key, val]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Json.AsString" {
            return self.expr(builder, state, &args[0]);
        }
        if name == "Json.AsI64" {
            let v = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_as_i64, &[v])
                .ok_or_else(|| "AOT `json.as_i64` returned no value".to_string());
        }
        if name == "Json.FromString" {
            return self.expr(builder, state, &args[0]);
        }
        if name == "Json.FromI64" {
            let v = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_from_i64, &[v])
                .ok_or_else(|| "AOT `json.from_i64` returned no value".to_string());
        }
        if name == "Json.FromBool" {
            let v = self.expr(builder, state, &args[0])?;
            let v = self.bool_widen(builder, v);
            return self
                .call_runtime(builder, self.runtime.json_from_bool, &[v])
                .ok_or_else(|| "AOT `json.from_bool` returned no value".to_string());
        }
        if name == "Json.FromF64" {
            let v = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_from_f64, &[v])
                .ok_or_else(|| "AOT `json.from_f64` returned no value".to_string());
        }
        if name == "Json.AsF64" {
            let v = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.json_as_f64, &[v])
                .ok_or_else(|| "AOT `json.as_f64` returned no value".to_string());
        }
        if matches!(name, "Json.Has" | "Json.Remove") {
            let doc = self.expr(builder, state, &args[0])?;
            let key = self.expr(builder, state, &args[1])?;
            if name == "Json.Remove" {
                self.call_runtime(builder, self.runtime.json_remove, &[doc, key]);
                return Ok(builder.ins().iconst(types::I64, 0));
            }
            return self
                .call_runtime(builder, self.runtime.json_has_path, &[doc, key])
                .ok_or_else(|| "AOT json_has_path returned no value".to_string());
        }
        if name == "Json.Keys" {
            let doc = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.map_keys, &[doc])
                .ok_or_else(|| "AOT map_keys returned no value".to_string());
        }
        if name == "Math.Pi" {
            return Ok(builder.ins().f64const(std::f64::consts::PI));
        }
        if name == "Math.Iabs" {
            let a = self.expr(builder, state, &args[0])?;
            return Ok(builder.ins().iabs(a));
        }
        if matches!(name, "Math.Imin" | "Math.IminI64" | "Math.Imax") {
            let a = self.expr(builder, state, &args[0])?;
            let b = self.expr(builder, state, &args[1])?;
            let cmp = if name == "Math.Imax" { IntCC::SignedGreaterThan } else { IntCC::SignedLessThan };
            let pick_a = builder.ins().icmp(cmp, a, b);
            return Ok(builder.ins().select(pick_a, a, b));
        }
        if name == "Json.AsBool" {
            let v = self.expr(builder, state, &args[0])?;
            let b = self
                .call_runtime(builder, self.runtime.json_as_bool, &[v])
                .ok_or_else(|| "AOT `json.as_bool` returned no value".to_string())?;
            return Ok(self.as_bool(builder, b));
        }
        if name == "Panic" {
            let v = self.expr(builder, state, &args[0])?;
            self.call_runtime(builder, self.runtime.panic_str, &[v]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "ToString" {
            let v = self.expr(builder, state, &args[0])?;
            let ty = self.expr_type(args[0].id)?;
            return match ty {
                Type::Str => Ok(v),
                Type::Float(_) | Type::LitFloat(_) => self
                    .call_runtime(builder, self.runtime.str_from_float, &[v])
                    .ok_or_else(|| "AOT str_from_float returned no value".to_string()),
                Type::Bool => {
                    let w = self.bool_widen(builder, v);
                    self.call_runtime(builder, self.runtime.str_from_bool, &[w])
                        .ok_or_else(|| "AOT str_from_bool returned no value".to_string())
                }
                _ => self
                    .call_runtime(builder, self.runtime.str_from_int, &[v])
                    .ok_or_else(|| "AOT str_from_int returned no value".to_string()),
            };
        }
        if name == "Json.Len" {
            let doc = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.map_len, &[doc])
                .ok_or_else(|| "AOT json.len returned no value".to_string());
        }
        if name == "Json.Array" {
            return self
                .call_runtime(builder, self.runtime.list_new, &[])
                .ok_or_else(|| "AOT json.array returned no handle".to_string());
        }
        if name == "Json.Object" {
            return self
                .call_runtime(builder, self.runtime.map_new, &[])
                .ok_or_else(|| "AOT json.object returned no handle".to_string());
        }
        if name == "Json.Put" {
            let doc = self.expr(builder, state, &args[0])?;
            let key = self.expr(builder, state, &args[1])?;
            let val = self.expr(builder, state, &args[2])?;
            let one = builder.ins().iconst(types::I64, 1);
            self.call_runtime(builder, self.runtime.map_set, &[doc, key, val, one]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Json.Push" {
            let doc = self.expr(builder, state, &args[0])?;
            let val = self.expr(builder, state, &args[1])?;
            self.call_runtime(builder, self.runtime.list_push, &[doc, val]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "ParseI64" || name == "ParseI32" {
            let s = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.str_to_i64, &[s])
                .ok_or_else(|| "AOT parse_i64 returned no value".to_string());
        }
        if name == "ParseF64" {
            let s = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.str_to_f64, &[s])
                .ok_or_else(|| "AOT parse_f64 returned no value".to_string());
        }
        if name == "Yaml.Parse" {
            let s = self.expr(builder, state, &args[0])?;
            return self
                .call_runtime(builder, self.runtime.yaml_parse, &[s])
                .ok_or_else(|| "AOT `yaml.parse` returned no handle".to_string());
        }
        if name.starts_with("Channel.") {
            let cap = match name {
                "Channel.Create" | "Channel.Buffered" => {
                    let value = args
                        .first()
                        .ok_or_else(|| "AOT `channel.create` requires a capacity".to_string())?;
                    self.expr(builder, state, value)?
                }
                "Channel.Unlimited" => builder.ins().iconst(types::I64, 1_000_000),
                "Channel.Rendezvous" => builder.ins().iconst(types::I64, 1),
                other => return Err(format!("AOT does not support `{}` yet", other)),
            };
            return self
                .call_runtime(builder, self.runtime.channel_create, &[cap])
                .ok_or_else(|| "AOT `channel.create` returned no handle".to_string());
        }
        if name == "Cancel.Token" {
            return self
                .call_runtime(builder, self.runtime.token_new, &[])
                .ok_or_else(|| "AOT `cancel.token` returned no handle".to_string());
        }
        if name == "Time.SleepMs" {
            let value = args
                .first()
                .ok_or_else(|| "AOT `time.sleep_ms` requires a duration".to_string())?;
            let ms = self.expr(builder, state, value)?;
            self.call_runtime(builder, self.runtime.sleep_ms, &[ms]);
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Time.NowMs" {
            return self
                .call_runtime(builder, self.runtime.now_ms, &[])
                .ok_or_else(|| "AOT `time.now_ms` returned no value".to_string());
        }
        if name == "Task.Launch" || name == "Task.LaunchWith" {
            let fn_pos = if name == "Task.LaunchWith" { 1 } else { 0 };
            let fn_arg = args
                .get(fn_pos)
                .ok_or_else(|| format!("AOT `{}` requires a named function", name))?;
            let key = self
                .fn_key_of(fn_arg)
                .ok_or_else(|| format!("AOT `{}` requires a named function", name))?;
            let token = if name == "Task.LaunchWith" {
                let token_expr = args
                    .first()
                    .ok_or_else(|| "AOT `task.launch_with` requires a token".to_string())?;
                Some(self.expr(builder, state, token_expr)?)
            } else {
                None
            };
            return self.emit_task_spawn(builder, state, &key, &args[fn_pos + 1..], token, true);
        }
        if name == "Crypto.HexEncode" || name == "Crypto.HexDecode" {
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
            let id = if name == "Crypto.HexEncode" {
                self.runtime.hex_encode
            } else {
                self.runtime.hex_decode
            };
            return self
                .call_runtime(builder, id, &[value])
                .ok_or_else(|| format!("AOT `{}` returned no value", name));
        }
        if let Some(&id) = name.strip_prefix("Math.").and_then(|m| self.runtime.math.get(m)) {
            let mut operands = Vec::with_capacity(args.len());
            for arg in args {
                let value = self.expr(builder, state, arg)?;
                // Checked literals can already be annotated float while the IR
                // value is still an integer constant. Convert the emitted value.
                let number = if builder.func.dfg.value_type(value) == types::F64 {
                    value
                } else if matches!(self.expr_type(arg.id)?, Type::UInt(_)) {
                    builder.ins().fcvt_from_uint(types::F64, value)
                } else {
                    builder.ins().fcvt_from_sint(types::F64, value)
                };
                operands.push(number);
            }
            return self.call_runtime(builder, id, &operands)
                .ok_or_else(|| format!("AOT {name} returned no value"));
        }
        if matches!(
            name,
            "Crypto.Sha256"
                | "Crypto.Sha1"
                | "Crypto.Sha256Hex"
                | "Crypto.Sha1Hex"
                | "Crypto.Base64Encode"
                | "Crypto.Base64Decode"
        ) {
            let Some(arg) = args.first() else {
                return Err(format!("AOT `{}` requires one argument", name));
            };
            let value = self.expr(builder, state, arg)?;
            let id = match name {
                "Crypto.Sha256" => self.runtime.sha256_text,
                "Crypto.Sha1" => self.runtime.sha1_text,
                "Crypto.Sha256Hex" => self.runtime.sha256_bytes,
                "Crypto.Sha1Hex" => self.runtime.sha1_bytes,
                "Crypto.Base64Encode" => self.runtime.b64_encode,
                _ => self.runtime.b64_decode,
            };
            return self
                .call_runtime(builder, id, &[value])
                .ok_or_else(|| format!("AOT `{}` returned no value", name));
        }
        if name == "Crypto.HmacSha256" || name == "Crypto.HmacSha256Hex" {
            let key = self.expr(builder, state, &args[0])?;
            let msg = self.expr(builder, state, &args[1])?;
            let id = if name == "Crypto.HmacSha256Hex" {
                self.runtime.hmac_sha256_hex
            } else {
                self.runtime.hmac_sha256
            };
            return self
                .call_runtime(builder, id, &[key, msg])
                .ok_or_else(|| "AOT `crypto.hmac_sha256` returned no value".to_string());
        }
        if name == "Crypto.Pbkdf2Sha256" || name == "Crypto.Pbkdf2Sha256Hex" {
            let pw = self.expr(builder, state, &args[0])?;
            let salt = self.expr(builder, state, &args[1])?;
            let iters = self.expr(builder, state, &args[2])?;
            let id = if name == "Crypto.Pbkdf2Sha256Hex" {
                self.runtime.pbkdf2_sha256_hex
            } else {
                self.runtime.pbkdf2_sha256
            };
            return self
                .call_runtime(builder, id, &[pw, salt, iters])
                .ok_or_else(|| "AOT `crypto.pbkdf2_sha256_hex` returned no value".to_string());
        }
        if name == "Json.Null" {
            return Ok(builder.ins().iconst(types::I64, 0));
        }
        if name == "Uuid.New" || name == "Uuid.V7" {
            let id = if name == "Uuid.V7" {
                self.runtime.uuid_v7
            } else {
                self.runtime.uuid_new
            };
            return self
                .call_runtime(builder, id, &[])
                .ok_or_else(|| "AOT `uuid.new` returned no value".to_string());
        }
        if name == "Assert" {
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
        if name == "AssertEq" || name == "AssertNe" {
            if args.len() != 2 {
                return Err(format!("AOT `{}` takes two arguments", name));
            }
            let lhs = self.expr(builder, state, &args[0])?;
            let rhs = self.expr(builder, state, &args[1])?;
            let lhs_ty = self.expr_type(args[0].id)?;
            let rhs_ty = self.expr_type(args[1].id)?;
            let eq = self.binary(builder, lhs, &lhs_ty, BinOp::Eq, rhs, &rhs_ty, false)?;
            let eq_bool = self.as_bool(builder, eq);
            let fail_when = if name == "AssertEq" {
                builder.ins().icmp_imm_s(IntCC::Equal, eq_bool, 0)
            } else {
                builder.ins().icmp_imm_s(IntCC::NotEqual, eq_bool, 0)
            };
            let fail_block = builder.create_block();
            let cont = builder.create_block();
            builder.ins().brif(fail_when, fail_block, &[], cont, &[]);
            builder.switch_to_block(fail_block);
            let message = if name == "AssertEq" {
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
            "Io.Println" => (true, true),
            "Io.Print" => (false, true),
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
            self.bool_widen(builder, value)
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
        rhs_ty: &Type,
        inplace: bool,
    ) -> Result<Value, String> {
        // Stored booleans occupy an ABI slot; boolean literals are I8.
        let (lhs, rhs) = if matches!(lhs_ty, Type::Bool) && matches!(rhs_ty, Type::Bool) {
            (self.as_bool(builder, lhs), self.as_bool(builder, rhs))
        } else {
            (lhs, rhs)
        };
        if matches!(lhs_ty, Type::Str) {
            return self.string_binary(builder, lhs, op, rhs, inplace);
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
        inplace: bool,
    ) -> Result<Value, String> {
        match op {
            BinOp::Add => {
                let callee = self
                    .module
                    .declare_func_in_func(
                        if inplace { self.runtime.str_concat } else { self.runtime.str_concat_imm },
                        builder.func,
                    );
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
        let lhs = self.as_bool(builder, lhs);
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
        let rhs = self.as_bool(builder, rhs);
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
                    let wide = self.bool_widen(builder, value);
                    Ok(builder.ins().fcvt_from_sint(types::F64, wide))
                }
                _ => Err("AOT cannot cast this value to float".to_string()),
            },
            (_, Type::Int(_) | Type::UInt(_) | Type::LitInt(_)) => match from {
                Type::Float(_) | Type::LitFloat(_) => {
                    // Saturating, never trapping. The interpreter's
                    // `float as int` follows IEEE "convert with saturation":
                    // NaN -> 0, +/-inf and out-of-range -> i64::MIN /
                    // i64::MAX. The trapping `fcvt_to_sint` instead raised
                    // a fault the moment a cast saw a NaN (bloom's
                    // `m as int64` divides 0/0 when math.log is stubbed),
                    // taking the whole process down with 0xC00000FD before a
                    // single test line reached stdout.
                    Ok(builder.ins().fcvt_to_sint_sat(types::I64, value))
                }
                Type::Bool => Ok(self.bool_widen(builder, value)),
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
            (Type::Any, Type::Str) => Ok(value),
            (Type::Any, Type::Struct(_)) => Ok(value),
            (Type::Any, Type::Float(_) | Type::LitFloat(_)) => Ok(value),
            (Type::Any, Type::Int(_) | Type::UInt(_) | Type::LitInt(_)) => Ok(value),
            (Type::Any, Type::Bool) => Ok(self.as_bool(builder, value)),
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
            let (part, part_temp) = match segment {
                StrSeg::Text(text) => (self.make_string(builder, text.as_bytes())?, true),
                StrSeg::Expr(expr) => {
                    let value = self.expr(builder, state, expr)?;
                    let ty = self.expr_type(expr.id)?;
                    if matches!(ty, Type::Str) {
                        // Existing variable/parameter: owned outside this
                        // lowering, must not be released here.
                        (value, false)
                    } else {
                        (self.to_string(builder, value, &ty)?, true)
                    }
                }
            };
            acc = Some(match acc {
                None => part,
                Some(previous) => {
                    let callee = self
                        .module
                        .declare_func_in_func(self.runtime.str_concat_imm, builder.func);
                    let call = builder.ins().call(callee, &[previous, part]);
                    let result = builder.inst_results(call)[0];
                    // Release only this lowering's own temporaries. The result
                    // and any passthrough source string stay live.
                    self.free_rt(builder, previous);
                    if part_temp {
                        self.free_rt(builder, part);
                    }
                    result
                }
            });
        }
        acc.map_or_else(|| self.make_string(builder, b""), Ok)
    }

    /// Release a heap string/handle produced on the shared runtime heap.
    fn free_rt(&mut self, builder: &mut FunctionBuilder, value: Value) {
        let callee = self.module.declare_func_in_func(self.runtime.rt_free, builder.func);
        builder.ins().call(callee, &[value]);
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
            self.bool_widen(builder, value)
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

/// Extract a compile-time string literal; interpolation makes it `None`.
fn literal_string(expr: &Expr) -> Option<String> {
    if let ExprKind::Str(segments) = &expr.kind {
        if let [StrSeg::Text(text)] = segments.as_slice() {
            return Some(text.clone());
        }
    }
    None
}

fn collect_calls_block(block: &AstBlock, program: &CheckedProject, calls: &mut HashSet<String>) {    for stmt in &block.stmts {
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
            if let Some(Res::UserMethod { key, .. }) = program.resolutions.get(expr.id as usize) {
                calls.insert(key.clone());
            }
            if let Some(Res::InterfaceMethod { interface, method }) =
                program.resolutions.get(expr.id as usize)
            {
                // Dispatch is a compile-time chain over every implementer, so
                // all of their methods must be compiled even though the source
                // only names the interface.
                for (key, def) in &program.structs {
                    if def.implements.iter().any(|i| i == interface) {
                        calls.insert(format!("{}::{}", key, method));
                    }
                }
            }
            if let Some(Res::Builtin { name }) = program.resolutions.get(expr.id as usize) {
                if name == "Task.Launch" || name == "Task.LaunchWith" {
                    let pos = if name == "Task.LaunchWith" { 1 } else { 0 };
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
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Ident(_)
        | ExprKind::EnumVariant { .. }
        | ExprKind::BytesLit(_) => {}
    }
}
pub fn build_bin(
    build: &Build,
    out: Option<&Path>,
    plugins: bool,
    target: Option<&str>,
) -> Result<PathBuf, AotError> {
    build_bin_fast(build, out, plugins, target, false)
}

pub fn build_bin_fast(
    build: &Build,
    out: Option<&Path>,
    plugins: bool,
    target: Option<&str>,
    fast_compile: bool,
) -> Result<PathBuf, AotError> {
    let host = Triple::host();
    let triple = match target {
        Some(raw) => {
            parse_target(raw).map_err(|e| AotError::config(e))?
        }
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
    let timing = std::env::var("WANG_AOT_TIMING").is_ok();
    let ta = std::time::Instant::now();
    let compiler = AotCompiler::new(&build.program, plugins, target, Vec::new(), fast_compile)
        .map_err(AotError::unsupported)?;
    if timing { eprintln!("[timing] aot-new={:?}", ta.elapsed()); }
    let tb = std::time::Instant::now();
    let (object, thunks) = compiler.compile().map_err(AotError::unsupported)?;
    if timing { eprintln!("[timing] codegen={:?}", tb.elapsed()); }
    let host = if plugins { host_runtime_path() } else { None };
    let obj_name = if triple.binary_format == BinaryFormat::Coff {
        format!("{}.obj", stem)
    } else {
        format!("{}.o", stem)
    };
    let obj_path = dir.join(obj_name);
    let tc = std::time::Instant::now();
    fs::write(&obj_path, object)
        .map_err(|e| AotError::config(format!("cannot write {}: {}", obj_path.display(), e)))?;
    let suffix = if triple.operating_system == OperatingSystem::Windows {
        ".exe"
    } else {
        ""
    };
    if timing { eprintln!("[timing] write-obj={:?}", tc.elapsed()); }
    let exe_path = dir.join(format!("{}{}", stem, suffix));
    let td = std::time::Instant::now();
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
    if timing { eprintln!("[timing] link={:?}", td.elapsed()); }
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
pub fn select_tests(program: &CheckedProject, filter: Option<&str>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for meta in &program.reflection.functions {
        if filter.is_some_and(|part| !meta.name.contains(part)) { continue; }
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
    build_selected_tests(build, out_dir, None)
}

/// Only selected roots and their transitive callees enter the test binary.
pub fn build_selected_tests(build: &Build, out_dir: &Path, filter: Option<&str>) -> Result<PathBuf, AotError> {
    let entries = select_tests(&build.program, filter);
    if entries.is_empty() {
        return Err(AotError::config("no eligible `@test` functions found"));
    }
    fs::create_dir_all(out_dir)
        .map_err(|e| AotError::config(format!("cannot create {}: {}", out_dir.display(), e)))?;
    let stem = sanitize_file(&build.name);
    let compiler = AotCompiler::new(&build.program, false, None, entries, false)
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
    /* Lane-owned type/runtime helpers: separate obj until the in-tree
     * self-linker merges multiple objects. */
    let rt_types_c = cache.join("runtime_types.c");
    fs::write(&rt_types_c, RUNTIME_TYPES_C)
        .map_err(|e| AotError::config(format!("cannot write {}: {}", rt_types_c.display(), e)))?;
    let rt_types_obj = cache.join(format!("runtime_types.{}", obj_ext));
    if !rt_types_obj.is_file() {
        compile_c(&rt_types_c, &rt_types_obj, &[], target, cross)?;
    }

    if cross {
        cross_link(obj, exe, &runtime_obj, &rt_types_obj, target)?;
    } else {
        #[cfg(windows)]
        {
            let vcvars = find_vcvars()?;
            let bat = cache.join("link.bat");
            let script = format!(
                "@echo off\r\ncall \"{}\" >nul\r\ncl /nologo /O2 /DNDEBUG \"{}\" \"{}\" \"{}\" /Fe:\"{}\"\r\n",
                plain(&vcvars),
                plain(obj),
                plain(&runtime_obj),
                plain(&rt_types_obj),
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
                .arg(&rt_types_obj)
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

fn cross_link(
    obj: &Path,
    exe: &Path,
    runtime_obj: &Path,
    rt_types_obj: &Path,
    target: &Triple,
) -> Result<(), AotError> {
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
        .arg(rt_types_obj)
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

/// Accepts a full LLVM-style triple or a short platform name. The short form
/// picks the architecture the platform actually ships today, so `--target
/// android` means `aarch64-linux-android` instead of forcing every caller to
/// spell a triple.
fn parse_target(raw: &str) -> Result<Triple, String> {
    let text = match raw {
        "windows" | "win" | "win64" => "x86_64-pc-windows-msvc",
        "windows-arm64" | "win-arm64" => "aarch64-pc-windows-msvc",
        "linux" => "x86_64-unknown-linux-gnu",
        "linux-arm64" => "aarch64-unknown-linux-gnu",
        "macos" | "darwin" | "osx" => "aarch64-apple-darwin",
        "macos-x64" => "x86_64-apple-darwin",
        "android" => "aarch64-linux-android",
        "android-x64" => "x86_64-linux-android",
        "ios" => "aarch64-apple-ios",
        other => other,
    };
    text.parse::<Triple>()
        .map_err(|e| format!("invalid AOT target `{}`: {}", raw, e))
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
#[cfg(windows)]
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
