//! An in-memory ordinary Win64 root for exactly one fresh scalar owner.
//! No cache input, stock routing, hosted linker, output path or fallback.
use super::{module_emit::EmittedScalarOwner, module_plan::{DependencyKind, ModuleSnapshot}};
use crate::{
    authored_function_linkage, is_win64_msvc, signature_for, symbol_for, AotCompiler,
    CallConv, Context, FnState, FunctionBuilder, FunctionBuilderContext, Linkage,
    MetadataEvidence, Module, Triple, Type, UserFuncName,
};
use cranelift_codegen::ir::{ExternalName, InstructionData};
use std::collections::BTreeSet;
use wang_core::{
    ast::{ExprKind, Stmt}, checker::Res, driver::CheckedNativeSource,
};

const UNSUPPORTED: &str = "partitioned native root requires one exact checked local scalar call";
const MAX_ROOT_CODE: usize = 4096;

pub(crate) struct VerifiedRoot<'a, 'source> {
    object: Vec<u8>,
    caller: String,
    caller_code: Vec<u8>,
    call_operand: u32,
    owner: &'a EmittedScalarOwner<'source>,
}

impl VerifiedRoot<'_, '_> {
    pub(crate) fn object(&self) -> &[u8] { &self.object }
    pub(crate) fn caller(&self) -> &str { &self.caller }
    pub(crate) fn caller_code(&self) -> &[u8] { &self.caller_code }
    pub(crate) fn call_operand(&self) -> u32 { self.call_operand }
    pub(crate) fn owner(&self) -> &EmittedScalarOwner<'_> { self.owner }
}

pub(crate) fn prepare_plain_partition(
    source: &CheckedNativeSource, owner: &EmittedScalarOwner<'_>,
) -> Result<(Vec<u8>, MetadataEvidence), crate::AotError> {
    let (root, metadata) = emit_root(source, owner).map_err(crate::AotError::unsupported)?;
    let image = crate::linker::link_plain_scalar_partition(&root)?;
    Ok((image, metadata))
}

fn emit_root<'a, 'source>(
    source: &CheckedNativeSource, owner: &'a EmittedScalarOwner<'source>,
) -> Result<(VerifiedRoot<'a, 'source>, MetadataEvidence), String> {
    let build = source.build();
    let program = build.program.as_ref();
    if !owner.belongs_to(source) || !is_win64_msvc(&Triple::host())
        || program.modules.len() != 2 || program.functions.len() != 2
        || program.modules.iter().any(|module| module.is_dep || !module.package_imports.is_empty()
            || module.source.text.len() > 64 * 1024)
    { return Err(UNSUPPORTED.into()); }
    let snapshot = ModuleSnapshot::capture(source).ok_or(UNSUPPORTED)?;
    let record = snapshot.records().get(owner.owner()).ok_or(UNSUPPORTED)?;
    if owner.identities() != (record.implementation, record.exported_interface)
        || !record.dependencies.is_empty()
        || owner.owner().plain_symbol(owner.function()).as_deref() != Some(owner.symbol())
    { return Err(UNSUPPORTED.into()); }

    let entry = program.modules.get(program.entry).ok_or(UNSUPPORTED)?;
    let leaf = program.modules.iter().find(|module|
        owner.owner().identifies(&module.package_root, &module.source.path)).ok_or(UNSUPPORTED)?;
    if leaf.id == entry.id || leaf.package_root != entry.package_root { return Err(UNSUPPORTED.into()); }
    let (_, entry_record) = snapshot.records().iter().find(|(key, _)|
        key.identifies(&entry.package_root, &entry.source.path)).ok_or(UNSUPPORTED)?;
    let [edge] = entry_record.dependencies.as_slice() else { return Err(UNSUPPORTED.into()); };
    if &edge.target != owner.owner() || edge.kind != DependencyKind::ResolvedAlias {
        return Err(UNSUPPORTED.into());
    }

    let key = program.main_key().ok_or(UNSUPPORTED)?;
    let caller = program.functions.get(&key).ok_or(UNSUPPORTED)?;
    let target = program.functions.get(&format!("m{}::{}", leaf.id, owner.function())).ok_or(UNSUPPORTED)?;
    let [Stmt::Return { value: Some(expr), .. }] = caller.body.as_ref().ok_or(UNSUPPORTED)?.stmts.as_slice()
        else { return Err(UNSUPPORTED.into()); };
    let ExprKind::Call { callee, args } = &expr.kind else { return Err(UNSUPPORTED.into()); };
    let ExprKind::Field { base, name: written } = &callee.kind else { return Err(UNSUPPORTED.into()); };
    let Res::Fn { module, name, is_extern: false, dll: None, take_params, mutable_params } =
        program.resolutions.get(expr.id as usize).ok_or(UNSUPPORTED)?
        else { return Err(UNSUPPORTED.into()); };
    if caller.module != entry.id || caller.name != "main" || !caller.params.is_empty()
        || &caller.ret != &target.ret || !matches!(&caller.ret, Type::Bool | Type::Int(_) | Type::UInt(_))
        || target.module != leaf.id || !target.is_pub || *module != leaf.id
        || !take_params.is_empty() || !mutable_params.is_empty() || name != owner.function()
        || written != name || !matches!(&base.kind, ExprKind::Ident(alias) if alias == &edge.name)
        || args.len() != target.params.len()
        || args.iter().any(|arg| !matches!(&arg.kind, ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_)))
    { return Err(UNSUPPORTED.into()); }

    let mut compiler = AotCompiler::with_undeclared_source_symbols(
        build, false, None, Vec::new(), false, &BTreeSet::new(), None, crate::private_symbols::Policy::Preserve,
    )?;
    if !super::admitted(source, build, &compiler, false)
        || !is_win64_msvc(compiler.module.isa().triple()) || compiler.call_conv != CallConv::WindowsFastcall
        || compiler.runtime.plugin.is_some() || compiler.has_typed_owner() || compiler.test_mode
        || compiler.reachable.len() != 2 || !compiler.funcs.is_empty()
        || compiler.retained_by.get(&key) != Some(&crate::RetainedBy::Entry)
        || compiler.retained_by.get(&target.key) != Some(&crate::RetainedBy::Caller(key.clone()))
        || authored_function_linkage(caller) != Linkage::Export
        || authored_function_linkage(target) != Linkage::Export
    { return Err(UNSUPPORTED.into()); }
    if let Some(plan) = &compiler.root_plan { plan.verify(&compiler)?; }
    compiler.check_register_storage()?;

    let root_label = symbol_for(&key);
    let caller_sig = signature_for(caller, &compiler)?;
    let target_sig = signature_for(target, &compiler)?;
    if &target_sig != owner.signature() { return Err(UNSUPPORTED.into()); }
    let imported = compiler.module.declare_function(owner.symbol(), Linkage::Import, &target_sig)
        .map_err(|err| format!("cannot declare partition import: {err}"))?;
    let root = compiler.module.declare_function(&root_label, Linkage::Export, &caller_sig)
        .map_err(|err| format!("cannot declare partition root: {err}"))?;
    compiler.funcs.insert(target.key.clone(), (imported, target_sig.clone()));
    compiler.funcs.insert(key, (root, caller_sig.clone()));

    let mut cx = Context::new();
    cx.func = cranelift_codegen::ir::Function::with_name_signature(UserFuncName::user(0, root.as_u32()), caller_sig);
    {
        let mut ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut cx.func, &mut ctx);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), caller, None)?;
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());
    }

    // The selected definition is in this same private image but still an
    // undefined COFF import here. Never hint colocated on a stock function
    // or arbitrary external target; check the actual CLIF call and ABI first.
    let mut direct = None;
    for block in cx.func.layout.blocks() {
        for inst in cx.func.layout.block_insts(block) {
            if !cx.func.dfg.insts[inst].opcode().is_call() { continue; }
            let InstructionData::Call { func_ref, .. } = &cx.func.dfg.insts[inst]
                else { return Err(UNSUPPORTED.into()); };
            let external = &cx.func.dfg.ext_funcs[*func_ref];
            let ExternalName::User(id) = &external.name else { return Err(UNSUPPORTED.into()); };
            let named = &cx.func.params.user_named_funcs()[*id];
            if named.namespace != 0 || named.index != imported.as_u32()
                || cx.func.dfg.signatures[external.signature] != target_sig
                || direct.replace(*func_ref).is_some()
            { return Err(UNSUPPORTED.into()); }
        }
    }
    cx.func.dfg.ext_funcs[direct.ok_or(UNSUPPORTED)?].colocated = true;
    compiler.module.define_function(root, &mut cx)
        .map_err(|err| format!("cannot emit partition caller: {err}"))?;
    let actual = cx.compiled_code().ok_or(UNSUPPORTED)?;
    let [reloc] = actual.buffer.relocs() else { return Err(UNSUPPORTED.into()); };
    if reloc.kind != cranelift_codegen::binemit::Reloc::X86CallPCRel4
        || reloc.addend != -4 || actual.code_buffer().len() > MAX_ROOT_CODE
    { return Err(UNSUPPORTED.into()); }
    let call_operand = reloc.offset;
    let caller_code = actual.code_buffer().to_vec();

    // No definition is emitted for imported; the ordinary entry wrapper,
    // metadata, verifier flags and FS startup remain on the stock backend.
    compiler.emit_main()?;
    if !compiler.thunks.is_empty() { return Err(UNSUPPORTED.into()); }
    let object = compiler.module.finish().emit().map_err(|err| format!("cannot emit partition root: {err}"))?;
    Ok((VerifiedRoot { object, caller: root_label, caller_code, call_operand, owner }, compiler.metadata))
}
