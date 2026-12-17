//! First real module code partition: one checked, non-entry Win64 scalar
//! export in its own COFF object. No root, relocation or data.
//! The optional partition cache does not select this route in stock builds.
use super::{fragments::{self, Fragment}, module_bank::{self, PartitionRow},
    module_plan::{Hash, ModuleKey, ModuleSnapshot}, Store};
use crate::{
    is_win64_msvc, signature_for, AbiParam, AotCompiler, CallConv, Context,
    FnState, FunctionBuilder, FunctionBuilderContext, Linkage, Module, Signature,
    Triple, Type, UserFuncName, types,
};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol,
    SectionFlags, SectionKind, SymbolKind};
use std::collections::BTreeSet;
use wang_core::{driver::CheckedNativeSource, ir::{checked_scalar_register_graph, ScalarRegisterOp}};

const UNSUPPORTED: &str = "module emission requires one independent checked Win64 scalar export";
const SHAPE: &str = "module emission did not produce one exact closed AMD64 COFF code object";
pub(super) const MAX_OBJECT: usize = 64 * 1024;

/// Binds a real object to the current invocation. A reused object first needs
/// authenticated exact context plus a fresh checked signature, recipe and COFF
/// shape; raw bytes or an equal digest alone do not grant linkage.
pub(crate) struct EmittedScalarOwner<'a> {
    origin: &'a CheckedNativeSource,
    owner: ModuleKey,
    function: String,
    symbol: String,
    signature: Signature,
    implementation: Hash,
    exported_interface: Hash,
    object: Vec<u8>,
}

impl EmittedScalarOwner<'_> {
    pub(crate) fn belongs_to(&self, origin: &CheckedNativeSource) -> bool { std::ptr::eq(self.origin, origin) }
    pub(crate) fn owner(&self) -> &ModuleKey { &self.owner }
    pub(crate) fn function(&self) -> &str { &self.function }
    pub(crate) fn symbol(&self) -> &str { &self.symbol }
    pub(crate) fn signature(&self) -> &Signature { &self.signature }
    pub(crate) fn identities(&self) -> (Hash, Hash) { (self.implementation, self.exported_interface) }
    pub(crate) fn object(&self) -> &[u8] { &self.object }
}

pub(crate) fn emit_plain_owner<'a>(
    origin: &'a CheckedNativeSource, owner: &ModuleKey,
) -> Result<EmittedScalarOwner<'a>, String> {
    emit_or_reuse_plain_owner(origin, owner, None).map(|(owner, _)| owner)
}

/// Optional authenticated store; still requires fresh check and verified CLIF.
/// The outcome only counts this owner, never indicates a skipped root or link.
pub(crate) fn emit_or_reuse_plain_owner<'a>(
    origin: &'a CheckedNativeSource, owner: &ModuleKey, store: Option<&dyn Store>,
) -> Result<(EmittedScalarOwner<'a>, bool), String> {
    if !is_win64_msvc(&Triple::host()) { return Err(UNSUPPORTED.into()); }
    let snapshot = ModuleSnapshot::capture(origin).ok_or(UNSUPPORTED)?;
    let record = snapshot.records().get(owner).ok_or(UNSUPPORTED)?;
    if !record.dependencies.is_empty() { return Err(UNSUPPORTED.into()); }
    let build = origin.build();
    let mut modules = build.program.modules.iter().filter(|module|
        owner.identifies(&module.package_root, &module.source.path));
    let found = modules.next().ok_or(UNSUPPORTED)?;
    if modules.next().is_some() || found.id == build.program.entry {
        return Err(UNSUPPORTED.into());
    }
    let mut functions = build.program.functions.values().filter(|f| f.module == found.id);
    let function = functions.next().ok_or(UNSUPPORTED)?;
    let scalar = |ty: &Type| matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_));
    if functions.next().is_some() || !function.is_pub || function.name == "main"
        || function.params.len() > 4 || !function.params.iter().all(|(_, ty)| scalar(ty))
        || !scalar(&function.ret)
    { return Err(UNSUPPORTED.into()); }

    // No general lowering fallback, worker poll, call edge or startup
    // promise enters this first fragment role. The graph is the core's real
    // checked graph, tied to this exact checked function by its statement cache.
    let graph = checked_scalar_register_graph(&build.program, function).ok_or(UNSUPPORTED)?;
    use ScalarRegisterOp::*;
    if graph.instructions().is_empty() || graph.instructions().len() > 32
        || !matches!(graph.instructions().last(), Some(Return(_)))
        || graph.instructions().iter().any(|op| !matches!(op,
            Statement(_) | EndStatement | Const(..) | Copy(..) | CastInteger { .. }
            | Unary { .. } | Binary {
                operator: wang_core::ast::BinOp::Add | wang_core::ast::BinOp::Sub
                    | wang_core::ast::BinOp::Mul | wang_core::ast::BinOp::Eq | wang_core::ast::BinOp::Ne
                    | wang_core::ast::BinOp::Lt | wang_core::ast::BinOp::Le
                    | wang_core::ast::BinOp::Gt | wang_core::ast::BinOp::Ge, ..
            } | Return(_)))
    { return Err(UNSUPPORTED.into()); }

    let mut compiler = AotCompiler::with_undeclared_source_symbols(
        build, false, None, Vec::new(), false, &BTreeSet::new(), None, crate::private_symbols::Policy::Preserve,
    )?;
    if !compiler.self_link_win64 || !std::ptr::eq(compiler.program, build.program.as_ref())
        || !is_win64_msvc(compiler.module.isa().triple())
        || !compiler.module.isa().flags().enable_verifier()
        || compiler.call_conv != CallConv::WindowsFastcall || compiler.runtime.plugin.is_some()
        || !compiler.funcs.is_empty() || !compiler.retained_by.contains_key(&function.key)
    { return Err(UNSUPPORTED.into()); }
    let signature = signature_for(function, &compiler)?;
    let word = |param: &AbiParam| *param == AbiParam::new(types::I64) || *param == AbiParam::new(types::I8);
    if signature.params.len() != function.params.len() || !signature.params.iter().all(word)
        || !matches!(signature.returns.as_slice(), [param] if word(param))
    { return Err(UNSUPPORTED.into()); }
    let symbol = owner.plain_symbol(&function.name).ok_or(UNSUPPORTED)?;
    let slot = compiler.module.declare_function(&symbol, Linkage::Export, &signature)
        .map_err(|e| format!("cannot declare checked module export: {e}"))?;
    compiler.funcs.insert(function.key.clone(), (slot, signature.clone()));
    let plan = compiler.scalar_register_plan(function, &signature, false).ok_or(UNSUPPORTED)?;
    let mut cx = Context::new();
    cx.func = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, slot.as_u32()), signature.clone(),
    );
    {
        let mut body = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut cx.func, &mut body);
        let mut state = FnState::new();
        state.source_module = Some(function.module);
        compiler.emit_scalar_register_graph(&mut builder, &mut state, plan)?;
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());
    }
    cranelift_codegen::verify_function(&cx.func, compiler.module.isa())
        .map_err(|_| "selected module CLIF did not verify")?;
    // Only the existing fixed-RBP i64 recipe family is cacheable. A selected
    // partition cache route refuses an unsupported owner rather than claiming a miss.
    let cache = store.and_then(|store| {
        if function.ret != Type::Int(wang_core::types::IntTy::I64)
            || function.params.iter().any(|(_, ty)| *ty != function.ret)
            || compiler.root_plan.is_some()
            || !super::admitted(origin, build, &compiler, false)
        { return None; }
        let recipe = fragments::recipe(&cx.func)?;
        let key = module_bank::key(store, origin, &compiler, &symbol,
            &record.implementation, &record.exported_interface, &recipe);
        Some((store, key))
    });
    if store.is_some() && cache.is_none() { return Err(UNSUPPORTED.into()); }
    let witness = |object| EmittedScalarOwner {
        origin, owner: owner.clone(), function: function.name.clone(), symbol: symbol.clone(),
        signature: signature.clone(), implementation: record.implementation,
        exported_interface: record.exported_interface, object,
    };
    if let Some(row) = cache.as_ref().and_then(|(store, key)| store.load_partition(key)) {
        if require_exact_object(&row.object, &symbol, &row.frame).is_some() {
            return Ok((witness(row.object), true));
        }
    }
    compiler.module.define_function(slot, &mut cx)
        .map_err(|e| format!("cannot emit checked module function: {e}"))?;
    // This is the same actual backend frame/reloc proof used by the existing
    // scalar bank. No fragment is loaded or reused to manufacture this object.
    let frame = Fragment::from_backend(&cx).ok_or(SHAPE)?;
    let object = compiler.module.finish().emit().map_err(|e| format!("cannot emit checked module COFF: {e}"))?;
    require_exact_object(&object, &symbol, &frame).ok_or(SHAPE)?;
    if let Some((store, key)) = cache {
        let row = PartitionRow { object, frame };
        store.save_partition(&key, &row);
        return Ok((witness(row.object), false));
    }
    Ok((witness(object), false))
}

fn require_exact_object(bytes: &[u8], expected: &str, native: &Fragment) -> Option<()> {
    if bytes.is_empty() || bytes.len() > MAX_OBJECT { return None; }
    let object = object::File::parse(bytes).ok()?;
    if object.architecture() != Architecture::X86_64 || object.format() != BinaryFormat::Coff
        || object.kind() != ObjectKind::Relocatable
    { return None; }
    let mut sections = object.sections();
    let text = sections.next()?;
    if sections.next().is_some() || text.name().ok()? != ".text" || text.kind() != SectionKind::Text
        || text.address() != 0 || !text.align().is_power_of_two() || text.align() < u64::from(native.alignment)
        || text.data().ok()? != native.code.as_slice() || text.relocations().next().is_some()
        || !matches!(text.flags(), SectionFlags::Coff { characteristics }
            if characteristics.contains(object::pe::IMAGE_SCN_MEM_EXECUTE)
            && !characteristics.contains(object::pe::IMAGE_SCN_MEM_WRITE)
            && !characteristics.contains(object::pe::IMAGE_SCN_LNK_COMDAT))
    { return None; }

    let mut definition = false;
    for symbol in object.symbols() {
        if symbol.is_undefined() || symbol.is_weak() { return None; }
        match symbol.kind() {
            SymbolKind::File if !symbol.is_global() => {}
            SymbolKind::Section if !symbol.is_global() && symbol.section_index() == Some(text.index()) => {}
            SymbolKind::Text if !definition && symbol.is_definition() && symbol.is_global()
                && symbol.name().ok()? == expected && symbol.section_index() == Some(text.index())
                && symbol.address() == text.address() =>
            {
                definition = true;
            }
            _ => return None,
        }
    }
    definition.then_some(())
}
