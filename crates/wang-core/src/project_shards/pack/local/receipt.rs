//! Explicit immutable V2 receipts. Not the V1 local pack manifest or an
//! active pointer. Reopening a receipt does not bypass retained-shard
//! verification in the next prepare call.
use super::{file_options, identify, invalid, DiskStats, HeldDir, LocalPackStore, PackDescriptor, FILE_SHARE_READ};
use crate::project_shards::pack::{encode_reuse_receipt, open_reuse_receipt, MAX_PACK_RECEIPT_BYTES};
use std::io::{self, Read};

const SUFFIX: &str = "receipt";

#[derive(Debug)]
pub struct LocalReuseReceipt {
    /// Relative immutable key, not a filesystem path supplied by a receipt.
    pub key: String,
    pub sha256: [u8; 32],
    pub len: u64,
    /// Write accounting for this explicit receipt only, not the earlier pack.
    pub disk: DiskStats,
}

impl LocalPackStore {
    /// Export one exact immutable receipt without changing the V1 layout,
    /// prior files, or active selection. Caller retains this digest separately.
    /// A descriptor does not by itself certify payload presence in this store.
    pub fn write_reuse_receipt(&mut self, descriptor: &PackDescriptor) -> io::Result<LocalReuseReceipt> {
        self.check_receipt_custody()?;
        let receipt = encode_reuse_receipt(descriptor);
        let sha256 = receipt.sha256();
        let len = receipt.bytes().len() as u64;
        self.files.usage = DiskStats::default();
        self.files.peak.set(0);
        let name = self.files.metadata(receipt.bytes(), sha256, SUFFIX)?;
        let mut disk = std::mem::take(&mut self.files.usage);
        disk.peak_owned_stage_bytes = self.files.peak.get();
        Ok(LocalReuseReceipt { key: format!("catalog/{name}"), sha256, len, disk })
    }

    /// Reopen only the caller's explicitly pinned V2 receipt for this scope.
    /// No fallback to V1, search, previous path, inferred digest, or trust
    /// adoption. The same no-follow ordinary file handle pins volume, length,
    /// exact bytes and EOF; the codec verifies SHA and reconstructs metadata.
    pub fn read_reuse_receipt(
        &self, namespace: &str, independently_pinned_sha256: [u8; 32],
    ) -> io::Result<PackDescriptor> {
        self.check_receipt_custody()?;
        read_pinned_from(&self.files.catalog, namespace, independently_pinned_sha256)
    }

    pub(super) fn check_receipt_custody(&self) -> io::Result<()> {
        self.root.check()?;
        self.files.catalog.check()?;
        if identify(&self.writer, false)? != self.writer_id {
            return Err(invalid("pack writer identity changed"));
        }
        Ok(())
    }
}

pub(super) fn read_pinned_from(
    catalog: &HeldDir, namespace: &str, independently_pinned_sha256: [u8; 32],
) -> io::Result<PackDescriptor> {
    catalog.check()?;
    let name = format!("{}.{}", hex::encode(independently_pinned_sha256), SUFFIX);
    let mut file = file_options(FILE_SHARE_READ).read(true).open(catalog.path.join(name))?;
    if identify(&file, false)?.volume != catalog.id.volume {
        return Err(invalid("pack receipt is not on the store volume"));
    }
    let len = file.metadata()?.len();
    if len > MAX_PACK_RECEIPT_BYTES as u64 {
        return Err(invalid("pack receipt above byte limit"));
    }
    let len = usize::try_from(len).map_err(|_| invalid("pack receipt length cannot fit"))?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(len).map_err(|_| io::Error::other("pack receipt allocation refused"))?;
    buffer.resize(len, 0);
    file.read_exact(&mut buffer)?;
    let mut sentinel = [0];
    loop {
        match file.read(&mut sentinel) {
            Ok(0) => break,
            Ok(_) => return Err(invalid("pack receipt exceeds the opened length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    let descriptor = open_reuse_receipt(namespace, independently_pinned_sha256, &buffer);
    drop(file);
    descriptor
}
