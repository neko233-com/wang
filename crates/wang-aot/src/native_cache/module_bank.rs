//! One bounded AMD64 COFF partition per root-placement way, in its own domain.
//! Only the compiler's existing private same-user store authenticates rows.
//! Framing and checksum detect damage; neither is an origin signature.
use super::{fragments::Fragment, module_emit::MAX_OBJECT, AotCompiler,
    CheckedNativeSource, EntryKey, Key, Sha256, Digest, Store};

const MAGIC: &[u8] = b"WangNativeScalarCoffPartitionV1\0";
const MAX_FRAME: usize = 512;
const MAX_PLAIN: usize = MAGIC.len() + 64 + 2 + 2 + 4 + MAX_FRAME + MAX_OBJECT + 32;
pub(super) const MAX_BLOB: usize = MAX_PLAIN + 4096;

pub(crate) struct PartitionRow {
    pub(super) object: Vec<u8>,
    pub(super) frame: Fragment,
}

pub(super) fn key(
    store: &dyn Store, origin: &CheckedNativeSource, compiler: &AotCompiler<'_>,
    symbol: &str, implementation: &Key, interface: &Key, recipe: &[u8],
) -> EntryKey {
    // No whole-root body identity: current checked owner and recipe bind the
    // exact module, while the existing key binds target and compiler settings.
    let mut input = Sha256::new();
    for bytes in [
        origin.fragment_context().as_slice(), symbol.as_bytes(),
        implementation.as_slice(), interface.as_slice(), recipe,
    ] {
        input.update((bytes.len() as u64).to_le_bytes());
        input.update(bytes);
    }
    let input: Key = input.finalize().into();
    super::key_with_input(store, origin, compiler, MAGIC, &input)
}

pub(super) fn encode(key: &EntryKey, row: &PartitionRow) -> Option<Vec<u8>> {
    let len = row.object.len();
    let frame_len = row.frame.code.len();
    if len == 0 || len > MAX_OBJECT || frame_len > MAX_FRAME { return None; }
    Fragment::from_partition_row(row.frame.alignment, &row.frame.code)?;
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&key.scope);
    out.extend_from_slice(&key.exact);
    out.extend_from_slice(&row.frame.alignment.to_le_bytes());
    out.extend_from_slice(&(frame_len as u16).to_le_bytes());
    out.extend_from_slice(&(len as u32).to_le_bytes());
    out.extend_from_slice(&row.frame.code);
    out.extend_from_slice(&row.object);
    let checksum = Sha256::digest(&out);
    out.extend_from_slice(&checksum);
    Some(out)
}

pub(super) fn decode(bytes: &[u8]) -> Option<(EntryKey, PartitionRow)> {
    if bytes.len() > MAX_PLAIN { return None; }
    let (body, checksum) = bytes.split_at_checked(bytes.len().checked_sub(32)?)?;
    if Sha256::digest(body).as_slice() != checksum { return None; }
    let (scope, body) = body.strip_prefix(MAGIC)?.split_at_checked(32)?;
    let (exact, body) = body.split_at_checked(32)?;
    let (alignment, body) = body.split_at_checked(2)?;
    let (frame_len, body) = body.split_at_checked(2)?;
    let (object_len, body) = body.split_at_checked(4)?;
    let alignment = u16::from_le_bytes(alignment.try_into().ok()?);
    let frame_len = usize::from(u16::from_le_bytes(frame_len.try_into().ok()?));
    let object_len = usize::try_from(u32::from_le_bytes(object_len.try_into().ok()?)).ok()?;
    if frame_len > MAX_FRAME || object_len == 0 || object_len > MAX_OBJECT { return None; }
    let (code, object) = body.split_at_checked(frame_len)?;
    if object.len() != object_len { return None; }
    let frame = Fragment::from_partition_row(alignment, code)?;
    Some((EntryKey { scope: scope.try_into().ok()?, exact: exact.try_into().ok()? },
        PartitionRow { frame, object: object.to_vec() }))
}
