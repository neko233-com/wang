//! A separately checked production role using the existing caller-owned
//! fresh-directory commit. No incumbent or ordinary build/session writer.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};

fn checked_file_id(file: &File) -> io::Result<FileId> {
    let info = information(file)?;
    let number = u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow);
    if !file.metadata()?.is_file() || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || info.nNumberOfLinks != 1 || number == 0
    {
        return Err(io::Error::other("not the sole identified generation file"));
    }
    Ok(FileId { volume: info.dwVolumeSerialNumber, number })
}

struct Original {
    file: File,
    id: FileId,
}

impl Original {
    fn write_new(path: &Path, bytes: &[u8], volume: u32) -> io::Result<Self> {
        // Exclude subsequent write handles while authenticating the file.
        // Windows can forbid parent rename even with shared-delete files;
        // none of these child handles will survive the commit boundary.
        let mut file = File::options().read(true).write(true).create_new(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
        let id = checked_file_id(&file)?;
        if id.volume != volume || bytes.is_empty() {
            return Err(io::Error::other("invalid final generation content or volume"));
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(Self { file, id })
    }

    fn check(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let at = File::options().read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
        if checked_file_id(&at)? != self.id || checked_file_id(&self.file)? != self.id {
            return Err(io::Error::other("staged generation file identity changed"));
        }
        verify_contents(&mut self.file, bytes)
    }
}

fn verify_contents(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    if file.metadata()?.len() != bytes.len() as u64 {
        return Err(io::Error::other("checked generation file length changed"));
    }
    file.seek(SeekFrom::Start(0))?;
    let mut chunk = [0u8; 16 * 1024];
    for expected in bytes.chunks(chunk.len()) {
        let actual = &mut chunk[..expected.len()];
        file.read_exact(actual)?;
        if &*actual != expected {
            return Err(io::Error::other("generation bytes differ from exact proof"));
        }
    }
    Ok(())
}

fn verify_published(path: &Path, id: FileId, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::options().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if checked_file_id(&file)? != id {
        return Err(io::Error::other("published generation file identity changed"));
    }
    verify_contents(&mut file, bytes)
}

fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

pub(super) fn publish(path: &Path, leaf: &Path) -> Result<(), String> {
    let explain = |context: &str, e| format!("{context}: {e}");
    let checked = wang_core::driver::build_win64_stock_deadline_source(path, None)
        .map_err(|diags| wang_core::source::render_diagnostics(&diags))?;
    let build = checked.build();
    let stem = build.name.as_str();
    if !ordinary_stem(stem) {
        return Err("invalid native deadline package stem".into());
    }
    // The same checked filesystem origin picks the package directory. No
    // caller path or custom output chooses the runtime object bundle.
    let boundary = LocalWorkspaceRoot::open(&build.root)?;
    let root = Directory::open(boundary.path(), false)
        .map_err(|e| explain("cannot identify checked deadline root", e))?;
    root.check().map_err(|e| explain("cannot verify checked deadline root", e))?;
    let output = boundary.admit_direct_child(leaf)?;
    if plain_metadata(&output).map_err(|e| explain("cannot inspect generation slot", e))?.is_some() {
        return Err("E_NATIVE_PUBLISH_OCCUPIED: the generation directory must not already exist".into());
    }

    // AOT rebinds the same checked source and the measured closed production
    // role. The entire object/PE is produced and verified before any stage
    // exists. No path-based compiler, foreign object, or partial PE enters.
    let native = wang_aot::stage_win64_stock_deadline(&checked)
        .map_err(|e| format!("native deadline generation check failed: {e}"))?;
    let stage = Stage::reserve(&root, &boundary, stem)?;
    let mut committed = false;
    let result = (|| {
        stage.check(&root).map_err(|e| explain("cannot verify deadline stage", e))?;
        let payload = native.executable_bytes();
        let object = native.object_bytes();
        let stats = native.pe_runtime();
        let evidence = serde_json::json!({
            "format": "wang-deadline-retention/1",
            "role": "wang-win64-authored-deadline/1",
            "target": "x86_64-pc-windows-msvc",
            "plugins": false,
            "image": {"file": format!("{stem}.exe"), "bytes": payload.len(), "sha256": sha(payload),
                "entry_rva": native.entry_rva(), "appended_bytes": 0},
            "object": {"file": format!("{stem}.obj"), "bytes": object.len(), "sha256": sha(object)},
            "pe_runtime": {"kept_chunks": stats.kept_chunks, "omitted_chunks": stats.omitted_chunks,
                "kept_raw_bytes": stats.kept_raw_bytes, "omitted_raw_bytes": stats.omitted_raw_bytes},
        });
        let report = pack_manifest(build, "server", "bin-aot", Some(evidence))?;
        let files = [(&stage.image, payload), (&stage.object, object), (&stage.pack, report.as_slice())];
        let mut originals = files.iter().map(|(name, bytes)| Original::write_new(name, bytes, root.id.volume))
            .collect::<Result<Vec<_>, _>>().map_err(|e| explain("cannot seal deadline stage content", e))?;
        for (proof, (name, bytes)) in originals.iter_mut().zip(files) {
            proof.check(name, bytes).map_err(|e| explain("deadline stage readback", e))?;
        }
        // Preserve the exact witnesses, not open child handles. The existing
        // caller-owned stage/root directory handles and complete-file check
        // remain authoritative over the single same-volume no-replace commit.
        let ids: Vec<_> = originals.iter().map(|proof| proof.id).collect();
        drop(originals);
        stage.commit(&root, &output).map_err(|e| explain("E_NATIVE_PUBLISH_COMMIT", e))?;
        committed = true;

        // An uncertain result after the atomic directory commit is not
        // permission to delete/retry the destination or restore an old one.
        let destination = Directory::open(&output, false)
            .map_err(|e| explain("E_NATIVE_PUBLISH_PROOF", e))?;
        if destination.id != stage.directory.id {
            return Err("E_NATIVE_PUBLISH_PROOF: generation directory identity differs after commit".into());
        }
        for (id, (old, bytes)) in ids.into_iter().zip(files) {
            let name = old.file_name().ok_or("missing authenticated release file name")?;
            verify_published(&output.join(name), id, bytes).map_err(|e| explain("E_NATIVE_PUBLISH_PROOF", e))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        if committed {
            return Err(error);
        }
        let path = stage.directory.path.display().to_string();
        return match stage.cleanup(&root) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(format!("{error}; private stage {path} not fully cleaned: {cleanup}")),
        };
    }
    println!("wang-aot: published checked Win64 deadline generation {}", output.display());
    Ok(())
}
