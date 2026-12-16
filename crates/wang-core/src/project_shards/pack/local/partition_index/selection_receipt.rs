//! Bounded, caller-carried checkpoint for one explicit local selection.
//! The independent receipt pin is the authority. No store path is in the wire.
use super::{invalid, LocalPartitionSelection, LocalPartitionSelectionVersion};
use sha2::{Digest, Sha256};
use std::{io, path::Path};

const MAGIC: &[u8; 8] = b"WANGSEL\0";
const VERSION: u8 = 1;
const HEADER_BYTES: usize = 50;
pub const MAX_RESOURCE_SELECTION_RECEIPT_BYTES: usize = HEADER_BYTES + u8::MAX as usize;

/// A canonical selection checkpoint. The caller owns storage and pin custody;
/// this type never writes to a path or selects a process other than its owner.
pub struct LocalPartitionSelectionReceipt {
    bytes: Vec<u8>,
    sha256: [u8; 32],
}

impl LocalPartitionSelectionReceipt {
    pub fn bytes(&self) -> &[u8] { &self.bytes }

    /// Store this pin through an independent trusted application channel.
    /// Recomputing it from untrusted receipt bytes does not authorize reopening.
    pub fn sha256(&self) -> [u8; 32] { self.sha256 }
}

fn valid_namespace(namespace: &str) -> bool {
    namespace.len() <= u8::MAX as usize && crate::hot_schema::valid_id(namespace)
}

fn encode(namespace: &str, selection: LocalPartitionSelectionVersion)
    -> io::Result<LocalPartitionSelectionReceipt>
{
    if !valid_namespace(namespace) {
        return Err(invalid("invalid resource selection receipt namespace"));
    }
    let mut bytes = Vec::with_capacity(HEADER_BYTES + namespace.len());
    bytes.extend_from_slice(MAGIC);
    bytes.push(VERSION);
    bytes.push(namespace.len() as u8);
    bytes.extend_from_slice(&selection.generation.to_le_bytes());
    bytes.extend_from_slice(&selection.index_sha256);
    bytes.extend_from_slice(namespace.as_bytes());
    let sha256 = Sha256::digest(&bytes).into();
    Ok(LocalPartitionSelectionReceipt { bytes, sha256 })
}

fn admit(namespace: &str, independent_receipt_sha256: [u8; 32], bytes: &[u8])
    -> io::Result<LocalPartitionSelectionVersion>
{
    if !valid_namespace(namespace) {
        return Err(invalid("invalid resource selection receipt namespace"));
    }
    // Bound hashing as well as allocation. Exact length and namespace bytes
    // below prevent alternate encodings, arbitrary UTF-8 or trailing records.
    if bytes.len() < HEADER_BYTES || bytes.len() > MAX_RESOURCE_SELECTION_RECEIPT_BYTES {
        return Err(invalid("invalid resource selection receipt length"));
    }
    if <[u8; 32]>::from(Sha256::digest(bytes)) != independent_receipt_sha256 {
        return Err(invalid("resource selection receipt digest mismatch"));
    }
    if &bytes[..8] != MAGIC || bytes[8] != VERSION {
        return Err(invalid("unknown resource selection receipt format"));
    }
    if usize::from(bytes[9]) != namespace.len() || &bytes[HEADER_BYTES..] != namespace.as_bytes() {
        return Err(invalid("resource selection receipt namespace or framing mismatch"));
    }
    let mut generation = [0; 8];
    generation.copy_from_slice(&bytes[10..18]);
    let mut index_sha256 = [0; 32];
    index_sha256.copy_from_slice(&bytes[18..HEADER_BYTES]);
    Ok(LocalPartitionSelectionVersion { generation: u64::from_le_bytes(generation), index_sha256 })
}

impl LocalPartitionSelection {
    /// Append the exact checkpoint to this selection's held store, under a
    /// digest-named catalog leaf. Does not replace a pointer or the current
    /// selection. The returned digest still needs independent caller custody.
    pub fn persist_checkpoint(
        &self, expected: LocalPartitionSelectionVersion,
    ) -> io::Result<[u8; 32]> {
        if self.version() != expected {
            return Err(invalid("stale local partition selection generation or pin"));
        }
        let receipt = self.export_receipt()?;
        let mut writer = super::LocalPackStore::open(&self.root.path)?;
        if writer.root.id != self.root.id || writer.files.catalog.id != self.catalog.id {
            return Err(invalid("resource checkpoint store identity changed"));
        }
        self.check_custody()?;
        writer.check_receipt_custody()?;
        let pin = receipt.sha256();
        writer.files.metadata(receipt.bytes(), pin, "selection")?;
        if read_checkpoint(&self.catalog, pin)? != receipt.bytes() {
            return Err(invalid("published resource checkpoint readback differs"));
        }
        self.check_custody()?;
        writer.check_receipt_custody()?;
        Ok(pin)
    }

    /// Reopen one explicitly supplied independent persisted checkpoint pin.
    /// Open the exact index under the same held catalog; no discovery of a
    /// current version, rollback policy, or publication of a new selection.
    pub fn reopen_persisted_checkpoint(
        store: &Path, namespace: &str, independent_receipt_sha256: [u8; 32],
    ) -> io::Result<Self> {
        if !valid_namespace(namespace) {
            return Err(invalid("invalid resource selection receipt namespace"));
        }
        let (root, catalog) = super::open_partition_catalog(store)?;
        let bytes = read_checkpoint(&catalog, independent_receipt_sha256)?;
        let expected = admit(namespace, independent_receipt_sha256, &bytes)?;
        let (file, id, index) = super::hold_pinned_from(&catalog, namespace, expected.index_sha256)?;
        let selection = Self { root, catalog, active: super::SelectedIndex {
            generation: expected.generation, file, id, index,
        }};
        selection.check_custody()?;
        Ok(selection)
    }
    /// Export just the exact checked held index and local generation. Disk
    /// persistence, independent pin custody, and freshness belong to the caller.
    pub fn export_receipt(&self) -> io::Result<LocalPartitionSelectionReceipt> {
        self.check_custody()?;
        encode(self.active.index.index().namespace(), self.version())
    }

    /// Reopen only an independently pinned checkpoint's installed top index.
    /// Receipt validation precedes store access. This reestablishes fresh
    /// handles, never claims the old handles survived, and does not restore
    /// cache, availability, a global current index, or anti-rollback history.
    pub fn reopen_from_receipt(
        store: &Path, namespace: &str, independent_receipt_sha256: [u8; 32], bytes: &[u8],
    ) -> io::Result<Self> {
        let expected = admit(namespace, independent_receipt_sha256, bytes)?;
        let mut selection = Self::open(store, namespace, expected.index_sha256)?;
        selection.active.generation = expected.generation;
        Ok(selection)
    }
}

fn read_checkpoint(catalog: &super::HeldDir, pin: [u8; 32]) -> io::Result<Vec<u8>> {
    use std::os::windows::fs::MetadataExt;

    catalog.check()?;
    let path = catalog.path.join(format!("{}.selection", hex::encode(pin)));
    let file = super::file_options(super::FILE_SHARE_READ).read(true).open(&path)?;
    let id = super::identify(&file, false)?;
    let metadata = file.metadata()?;
    if id.volume != catalog.id.volume || metadata.file_attributes() & super::SPARSE_FILE != 0
        || path.canonicalize()? != path
    {
        return Err(invalid("resource checkpoint requires an exact plain file on the catalog volume"));
    }
    let bytes = super::read_exact_bytes(&file, metadata.len(), MAX_RESOURCE_SELECTION_RECEIPT_BYTES)?;
    if super::identify(&file, false)? != id {
        return Err(invalid("resource checkpoint identity changed"));
    }
    catalog.check()?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_selection_receipt_is_canonical_and_preserves_exact_version() {
        let version = LocalPartitionSelectionVersion { generation: u64::MAX, index_sha256: [0x5a; 32] };
        let written = encode("studio.game", version).unwrap();
        assert_eq!(written.bytes.len(), HEADER_BYTES + 11);
        assert_eq!(&written.bytes[..10], b"WANGSEL\0\x01\x0b");
        assert_eq!(&written.bytes[10..18], &[0xff; 8]);
        assert_eq!(&written.bytes[18..HEADER_BYTES], &[0x5a; 32]);
        assert_eq!(&written.bytes[HEADER_BYTES..], b"studio.game");
        assert_eq!(admit("studio.game", written.sha256(), written.bytes()).unwrap(), version);
        assert_ne!(encode("studio.game", LocalPartitionSelectionVersion { generation: 0, ..version })
            .unwrap().sha256(), written.sha256());
    }

    #[test]
    fn resource_selection_receipt_refuses_bad_pin_scope_or_format_before_store() {
        let version = LocalPartitionSelectionVersion { generation: 7, index_sha256: [3; 32] };
        let written = encode("studio.game", version).unwrap();
        fn check(namespace: &str, pin: [u8; 32], bytes: &[u8], expected: &str) {
            let failure = LocalPartitionSelection::reopen_from_receipt(Path::new(""), namespace, pin, bytes)
                .err().expect("must fail before opening a store");
            assert_eq!(failure.to_string(), expected);
        }
        check("studio.game", [0; 32], written.bytes(), "resource selection receipt digest mismatch");
        check("studio.other", written.sha256(), written.bytes(),
            "resource selection receipt namespace or framing mismatch");

        let mut mutated = written.bytes().to_vec();
        mutated[8] = 2;
        check("studio.game", Sha256::digest(&mutated).into(), &mutated,
            "unknown resource selection receipt format");
        mutated[8] = VERSION;
        mutated.push(0);
        check("studio.game", Sha256::digest(&mutated).into(), &mutated,
            "resource selection receipt namespace or framing mismatch");
        check("studio.game", [0; 32], &[0; MAX_RESOURCE_SELECTION_RECEIPT_BYTES + 1],
            "invalid resource selection receipt length");
    }
}
