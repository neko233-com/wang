//! A bounded private bank for verified ordinary Win64 scalar machine-code
//! fragments. It cannot supply a semantic result, function references, or
//! object/link evidence. A function is fully lowered and verified again.
use super::*;
use cranelift_codegen::ir::{types, AbiParam, Function, InstructionData, Opcode, Value};
use cranelift_codegen::isa::{unwind::UnwindInst, CallConv};
use std::collections::BTreeMap;
use wang_core::checker::{CheckedModule, FnDef};
use wang_core::types::{IntTy, Type};

const MAGIC: &[u8] = b"WangNativeScalarFixedRbpBankV1\0";
const MAX_ROWS: usize = 32;
const MAX_CODE: usize = 512;
const MAX_PLAIN: usize = MAGIC.len() + 64 + 1 + MAX_ROWS * (32 + 2 + 2 + MAX_CODE) + 32;
pub(crate) const MAX_BLOB: usize = MAX_PLAIN + 4096;
const MAX_INSTS: usize = 12;
const MAX_SOURCE: usize = 1024 * 1024;

#[derive(Clone)]
pub(crate) struct Fragment {
    pub(crate) alignment: u16,
    pub(crate) code: Vec<u8>,
}

// Pinned ordinary Cranelift x64 RBP envelope: push rbp; mov rbp,rsp;
// ... pure body ...; mov rsp,rbp; pop rbp; ret. Every other code shape
// is a miss. This does not classify or accept a frame-free function.
fn sane(alignment: u16, code: &[u8]) -> bool {
    const PROLOGUE: &[u8] = &[0x55, 0x48, 0x89, 0xe5];
    const EPILOGUE: &[u8] = &[0x48, 0x89, 0xec, 0x5d, 0xc3];
    alignment.is_power_of_two() && alignment <= 64
        && (PROLOGUE.len() + EPILOGUE.len()..=MAX_CODE).contains(&code.len())
        && code.starts_with(PROLOGUE) && code.ends_with(EPILOGUE)
}

impl Fragment {
    // Only consume persisted code after the private cache has authenticated
    // its exact context. This checks shape, not code provenance.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn from_partition_row(alignment: u16, code: &[u8]) -> Option<Self> {
        sane(alignment, code).then(|| Self { alignment, code: code.to_vec() })
    }

    pub(crate) fn from_backend(context: &cranelift_codegen::Context) -> Option<Self> {
        let compiled = context.compiled_code()?;
        let buffer = &compiled.buffer;
        let frame = buffer.frame_layout()?;
        let alignment = u16::try_from(buffer.min_alignment).ok()?;
        let code = compiled.code_buffer();
        // The ISA still emits its internal frame proof. The existing
        // ordinary ObjectBuilder does not serialize that intermediate
        // proof into object unwind rows; no such rows are removed on reuse.
        let stock_frame = matches!(buffer.unwind_info(), [
            (1, UnwindInst::PushFrameRegs { offset_upward_to_caller_sp: 16 }),
            (4, UnwindInst::DefineNewFrame {
                offset_upward_to_caller_sp: 16, offset_downward_to_clobbers: 0,
            }),
        ]);
        if !stock_frame || frame.frame_to_fp_offset != 0 || frame.stackslots.iter().next().is_some()
            || !buffer.traps().is_empty()
            || !buffer.relocs().is_empty() || !buffer.user_stack_maps().is_empty()
            || buffer.call_sites().next().is_some() || buffer.patchable_call_sites().next().is_some()
            || !sane(alignment, code)
        { return None; }
        Some(Self { alignment, code: code.to_vec() })
    }
}

pub(crate) type Rows = BTreeMap<Key, Fragment>;

pub(crate) struct Bank<'a> {
    store: &'a dyn Store,
    key: EntryKey,
    previous: Rows,
    current: Rows,
    digests: BTreeMap<usize, Key>,
    pub(crate) reused: usize,
    pub(crate) compiled: usize,
}

impl<'a> Bank<'a> {
    pub(crate) fn open(store: &'a dyn Store, key: EntryKey) -> Self {
        Self { store, key, previous: store.load_leaves(&key), current: BTreeMap::new(),
            digests: BTreeMap::new(), reused: 0, compiled: 0 }
    }

    pub(crate) fn prove(&mut self, func: &Function, owner: &FnDef, module: &CheckedModule) -> Option<Key> {
        if self.current.len() >= MAX_ROWS || self.digests.len() >= MAX_ROWS
            || owner.module != module.id || owner.name.len() > 128
            || owner.key != format!("m{}::{}", owner.module, owner.name)
            || func.signature.params.len() != owner.params.len()
            || owner.is_async || owner.is_extern || owner.dll.is_some()
            || !owner.annotations.is_empty() || !owner.type_params.is_empty()
            || owner.generic_instance.is_some() || owner.name == "main"
            || owner.ret != Type::Int(IntTy::I64) || owner.params.len() > 2
            || owner.params.iter().any(|(_, ty)| *ty != Type::Int(IntTy::I64))
            || !owner.take_params.is_empty() || !owner.mutable_params.is_empty()
            || module.source.text.len() > MAX_SOURCE
            || module.source.path.as_os_str().as_encoded_bytes().len() > 2048
        { return None; }
        let recipe = recipe(func)?;
        let digest = self.digests.entry(module.id)
            .or_insert_with(|| Sha256::digest(module.source.text.as_bytes()).into());
        let mut hash = Sha256::new();
        for field in [
            b"wang-native-closed-scalar-function/1".as_slice(), self.key.exact.as_slice(),
            module.source.path.as_os_str().as_encoded_bytes(), digest.as_slice(),
            owner.name.as_bytes(), recipe.as_slice(),
        ] {
            hash.update((field.len() as u64).to_le_bytes());
            hash.update(field);
        }
        Some(hash.finalize().into())
    }

    pub(crate) fn previous(&self, key: &Key) -> Option<&Fragment> {
        self.previous.get(key)
    }

    pub(crate) fn record(&mut self, key: Key, fragment: Fragment, reused: bool) {
        if self.current.len() < MAX_ROWS {
            self.current.insert(key, fragment);
        }
        if reused { self.reused += 1; } else { self.compiled += 1; }
    }

    pub(crate) fn save(&self) {
        if !self.current.is_empty() { self.store.save_leaves(&self.key, &self.current); }
    }
}

// Neither displayed CLIF nor per-generation entity numbers are a proof.
// Normalize exact plain ABI and the defined SSA operands in one bounded
// block. All other code shapes still go through normal backend emission.
pub(super) fn recipe(func: &Function) -> Option<Vec<u8>> {
    let sig = &func.signature;
    let param = AbiParam::new(types::I64);
    if sig.call_conv != CallConv::WindowsFastcall || sig.returns.as_slice() != [param]
        || sig.params.len() > 2 || sig.params.iter().any(|p| *p != param)
        || !func.global_values.is_empty() || func.stack_limit.is_some()
        || !func.sized_stack_slots.is_empty() || !func.dynamic_stack_slots.is_empty()
        || !func.dfg.ext_funcs.is_empty() || !func.dfg.signatures.is_empty()
    { return None; }
    let mut blocks = func.layout.blocks();
    let entry = blocks.next()?;
    if blocks.next().is_some() { return None; }
    let params = func.dfg.block_params(entry);
    if params.len() != sig.params.len() || params.iter().any(|&v| func.dfg.value_type(v) != types::I64) {
        return None;
    }
    let mut values: Vec<Value> = params.to_vec();
    let mut out = vec![params.len() as u8];
    let mut returned = false;
    for (n, inst) in func.layout.block_insts(entry).enumerate() {
        if n == MAX_INSTS || returned { return None; }
        let data = &func.dfg.insts[inst];
        let args = func.dfg.inst_args(inst);
        let results = func.dfg.inst_results(inst);
        let value_index = |v| values.iter().position(|&known| known == v).map(|i| i as u8);
        match data.opcode() {
            Opcode::Iconst => {
                let InstructionData::UnaryImm { imm, .. } = data else { return None; };
                if !args.is_empty() { return None; }
                out.push(1);
                out.extend_from_slice(&imm.bits().to_le_bytes());
            }
            op @ (Opcode::Iadd | Opcode::Isub | Opcode::Imul) => {
                let [left, right] = args else { return None; };
                out.push(match op { Opcode::Iadd => 2, Opcode::Isub => 3, _ => 4 });
                out.push(value_index(*left)?);
                out.push(value_index(*right)?);
            }
            Opcode::Return => {
                let [value] = args else { return None; };
                if !results.is_empty() { return None; }
                out.push(5);
                out.push(value_index(*value)?);
                returned = true;
                continue;
            }
            _ => return None,
        }
        let [result] = results else { return None; };
        if func.dfg.value_type(*result) != types::I64 { return None; }
        values.push(*result);
    }
    returned.then_some(out)
}

pub(crate) fn encode_bank(key: &EntryKey, rows: &Rows) -> Option<Vec<u8>> {
    if rows.is_empty() || rows.len() > MAX_ROWS { return None; }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&key.scope);
    out.extend_from_slice(&key.exact);
    out.push(rows.len() as u8);
    for (digest, row) in rows {
        if !sane(row.alignment, &row.code) { return None; }
        out.extend_from_slice(digest);
        out.extend_from_slice(&row.alignment.to_le_bytes());
        out.extend_from_slice(&(row.code.len() as u16).to_le_bytes());
        out.extend_from_slice(&row.code);
    }
    let checksum = Sha256::digest(&out);
    out.extend_from_slice(&checksum);
    Some(out)
}

pub(crate) fn decode_bank(data: &[u8]) -> Option<(EntryKey, Rows)> {
    if data.len() > MAX_PLAIN { return None; }
    let (body, checksum) = data.split_at_checked(data.len().checked_sub(32)?)?;
    if Sha256::digest(body).as_slice() != checksum { return None; }
    let (scope, tail) = body.strip_prefix(MAGIC)?.split_at_checked(32)?;
    let (exact, tail) = tail.split_at_checked(32)?;
    let (&count, mut tail) = tail.split_first()?;
    if count == 0 || usize::from(count) > MAX_ROWS { return None; }
    let mut rows = BTreeMap::new();
    for _ in 0..count {
        let (digest, rest) = tail.split_at_checked(32)?;
        let (alignment, rest) = rest.split_at_checked(2)?;
        let (len, rest) = rest.split_at_checked(2)?;
        let alignment = u16::from_le_bytes(alignment.try_into().ok()?);
        let len = u16::from_le_bytes(len.try_into().ok()?);
        let (code, rest) = rest.split_at_checked(usize::from(len))?;
        let digest: Key = digest.try_into().ok()?;
        if !sane(alignment, code) || rows.last_key_value().is_some_and(|(previous, _)| previous >= &digest) {
            return None;
        }
        rows.insert(digest, Fragment { alignment, code: code.to_vec() });
        tail = rest;
    }
    if !tail.is_empty() { return None; }
    Some((EntryKey { scope: scope.try_into().ok()?, exact: exact.try_into().ok()? }, rows))
}
