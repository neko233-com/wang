//! Closed, opt-in staging for the selected Win64 deadline production role.
//! Only the explicit stock publisher can use the bounded non-test adapter.

use crate::linker;
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use crate::linker::DeadlineLinkedEvidence;
use crate::typed_deadline_fixture_emit::{ObjectRole, PRINT};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use crate::typed_deadline_fixture_emit::emit_for_role;
#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use crate::typed_deadline_fixture_emit::emit_stock;
use crate::AotError;
use sha2::{Digest, Sha256};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use std::fs::{self, File};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use std::io::{Read, Write};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use std::path::{Component, Path, PathBuf};
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
use wang_core::driver::FreestandingWin64DeadlineFixture;

const ABI: &str = "wang-win64-authored-deadline/1";
const STOCK_POLICY: &str = "stock-deadline-2000-observe-2000-close/1";
const PRIVATE_POLICY: &str = "private-deadline-max-plus-5000-6000/1";
#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use wang_core::driver::Win64StockDeadlineSource;
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
const STAGE: &str = "verified-win64-deadline-production";
const PE_CAP: usize = 2 * 1024 * 1024;
const RUNTIME_CAP: usize = 8 * 1024 * 1024;
const STACK_CAP: usize = 64 * 1024;
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
const FILE_SHARE_READ: u32 = 1;
#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

#[derive(Clone, Copy)]
struct GeneratedDeadlineProductionBundle {
    abi: &'static str,
    producer_commit: &'static str,
    producer_policy: &'static str,
    producer_tree: &'static str,
    producer_receipt: [u8; 32],
    source_closure: [u8; 32],
    runtime: &'static [u8],
    runtime_sha: [u8; 32],
    stack: &'static [u8],
    stack_sha: [u8; 32],
}
include!(concat!(env!("OUT_DIR"), "/wang_win64_deadline_production_assets.rs"));

struct VerifiedProductionBundle(GeneratedDeadlineProductionBundle);

impl VerifiedProductionBundle {
    fn resolve(raw: Option<GeneratedDeadlineProductionBundle>) -> Result<Self, AotError> {
        let raw = raw.filter(|_| DEADLINE_PRODUCTION_QUALIFIED).ok_or_else(||
            AotError::unsupported("E_TYPED_TASK_EXECUTOR: Win64 deadline production assets unavailable"))?;
        if raw.abi != ABI || !matches!(raw.producer_policy, PRIVATE_POLICY | STOCK_POLICY)
            || !valid_oid(raw.producer_commit) || !valid_oid(raw.producer_tree)
            || raw.producer_receipt == [0; 32] || raw.source_closure == [0; 32]
            || !(1..=RUNTIME_CAP).contains(&raw.runtime.len()) || !(1..=STACK_CAP).contains(&raw.stack.len())
            || raw.runtime_sha == raw.stack_sha || sha(raw.runtime) != raw.runtime_sha
            || sha(raw.stack) != raw.stack_sha
        {
            return Err(AotError::config("sealed Win64 deadline production asset evidence differs"));
        }
        Ok(Self(raw))
    }
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
struct StagedProductionDeadline {
    object: PathBuf,
    executable: PathBuf,
    object_sha: [u8; 32],
    executable_sha: [u8; 32],
    linked: DeadlineLinkedEvidence,
    _object_hold: File,
    _executable_hold: File,
    producer_receipt: [u8; 32],
    source_closure: [u8; 32],
    runtime_sha: [u8; 32],
    stack_sha: [u8; 32],
}

fn valid_oid(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && s.bytes().any(|b| b != b'0')
}

fn sha(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
fn entire_directory(path: &Path) -> Result<(), AotError> {
    if !path.is_absolute() || path.components().any(|part|
        matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(AotError::config("Win64 deadline stage parent needs an absolute physical path"));
    }
    for ancestor in path.ancestors() {
        let meta = fs::symlink_metadata(ancestor).map_err(stage_io)?;
        if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
            return Err(AotError::config("Win64 deadline stage may not traverse reparses"));
        }
    }
    Ok(())
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
fn stage_io(error: std::io::Error) -> AotError {
    AotError::config(format!("Win64 deadline staging: {error}"))
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
fn read_physical(path: &Path, cap: usize) -> Result<(File, Vec<u8>), AotError> {
    let meta = fs::symlink_metadata(path).map_err(stage_io)?;
    if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
        return Err(AotError::config("Win64 deadline staging requires regular output files"));
    }
    let mut file = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(stage_io)?;
    let meta = file.metadata().map_err(stage_io)?;
    if !meta.is_file() || meta.file_attributes() & 0x400 != 0
        || !(1..=cap as u64).contains(&meta.len())
    {
        return Err(AotError::config("Win64 deadline staging readback would exceed its role bound"));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    (&mut file).take((cap + 1) as u64).read_to_end(&mut bytes).map_err(stage_io)?;
    if bytes.len() as u64 != meta.len() {
        return Err(AotError::config("Win64 deadline staging file changed during readback"));
    }
    Ok((file, bytes))
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
fn stage_checked_production_deadline(
    checked: &FreestandingWin64DeadlineFixture, parent: &Path,
) -> Result<StagedProductionDeadline, AotError> {
    stage_with_generated_record(checked, VERIFIED_DEADLINE_PRODUCTION_PAIR, parent)
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
fn stage_with_generated_record(
    checked: &FreestandingWin64DeadlineFixture, record: Option<GeneratedDeadlineProductionBundle>,
    parent: &Path,
) -> Result<StagedProductionDeadline, AotError> {
    let bundle = VerifiedProductionBundle::resolve(record)?.0;
    let role = ObjectRole::Production;
    let authored = emit_for_role(checked, role).map_err(AotError::unsupported)?;
    linker::validate_production_deadline_objects(
        &authored, bundle.runtime, &bundle.runtime_sha, bundle.stack, &bundle.stack_sha,
    ).map_err(AotError::linker_internal)?;

    // Reject shape/authority before doing anything to the output directory.
    // Reserve one new child: never reuse, replace, or recover an old stage.
    entire_directory(parent)?;
    let root = parent.join(STAGE);
    fs::create_dir(&root).map_err(stage_io)?;
    entire_directory(&root)?;
    let executable = root.join("authored-deadline.exe");
    let object = root.join("authored-deadline.obj");
    let (live, joined) = linker::link_production_deadline_object(
        &authored, bundle.runtime, &bundle.runtime_sha, bundle.stack, &bundle.stack_sha, &executable,
    )?;
    verify_live_production_role(&live)?;
    let (image_handle, image) = read_physical(&executable, PE_CAP)?;
    linker::verify_deadline_linked_image(&image, &joined).map_err(AotError::linker_internal)?;

    let mut out = File::create_new(&object).map_err(stage_io)?;
    out.write_all(authored.bytes()).map_err(stage_io)?;
    out.flush().map_err(stage_io)?;
    drop(out);
    let (coff_handle, coff) = read_physical(&object, RUNTIME_CAP)?;
    if coff.as_slice() != authored.bytes() {
        return Err(AotError::linker_internal("staged authored COFF differs from the original emitter"));
    }

    // A caller can only obtain this joined success record after both actual
    // files were read back and verified. Failure scratch is not published.
    Ok(StagedProductionDeadline {
        object, executable, object_sha: sha(&coff), executable_sha: sha(&image), linked: joined,
        _object_hold: coff_handle, _executable_hold: image_handle,
        producer_receipt: bundle.producer_receipt, source_closure: bundle.source_closure,
        runtime_sha: bundle.runtime_sha, stack_sha: bundle.stack_sha,
    })
}


#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[doc(hidden)]
pub struct StagedWin64StockDeadline {
    object: Vec<u8>,
    executable: Vec<u8>,
    entry_rva: u32,
    pe_runtime: crate::PeRuntimeSections,
}

#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl StagedWin64StockDeadline {
    pub fn object_bytes(&self) -> &[u8] { &self.object }
    pub fn executable_bytes(&self) -> &[u8] { &self.executable }
    pub fn entry_rva(&self) -> u32 { self.entry_rva }
    pub fn pe_runtime(&self) -> &crate::PeRuntimeSections { &self.pe_runtime }
}

/// The only non-test consumer of the bound Win64 deadline production role.
/// It accepts neither a generic Build nor paths, role objects, overrides,
/// output options or an ordinary object cache. The explicit release caller
/// must publish the exact returned bytes through its own no-replace protocol.
#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[doc(hidden)]
pub fn stage_win64_stock_deadline(
    checked: &Win64StockDeadlineSource,
) -> Result<StagedWin64StockDeadline, AotError> {
    let bundle = VerifiedProductionBundle::resolve(VERIFIED_DEADLINE_PRODUCTION_PAIR)?.0;
    if bundle.producer_policy != STOCK_POLICY || std::env::var_os("WANG_AOT_CC").is_some() {
        return Err(AotError::unsupported(
            "E_TYPED_TASK_EXECUTOR: Win64 stock deadline requires the reviewed 2s observe/2s close production runtime",
        ));
    }

    let authored = emit_stock(checked).map_err(AotError::unsupported)?;
    let (image, live, joined) = linker::link_production_deadline_bytes(
        &authored, bundle.runtime, &bundle.runtime_sha, bundle.stack, &bundle.stack_sha,
    )?;
    verify_live_production_role(&live)?;
    if !(1..=PE_CAP).contains(&image.len()) || !(1..=RUNTIME_CAP).contains(&authored.bytes().len()) {
        return Err(AotError::linker_internal("Win64 deadline emitted image is outside its role bound"));
    }
    let entry_rva = linker::verify_deadline_linked_image(&image, &joined)
        .map_err(AotError::linker_internal)?;
    let entry_rva = u32::try_from(entry_rva)
        .map_err(|_| AotError::linker_internal("Win64 deadline entry RVA is outside PE32+ range"))?;
    Ok(StagedWin64StockDeadline {
        object: authored.bytes().to_vec(), executable: image, entry_rva, pe_runtime: live,
    })
}

fn verify_live_production_role(live: &crate::PeRuntimeSections) -> Result<(), AotError> {
    let role = ObjectRole::Production;
    let symbols = role.symbols();
    for need in [symbols.start, symbols.enter, symbols.submit, symbols.observe, symbols.fail, PRINT] {
        if !live.kept_entries.contains(need) {
            return Err(AotError::linker_internal(format!("production deadline role is not live: {need}")));
        }
    }
    if live.kept_entries.iter().any(|name|
        name.starts_with("wang_private_deadline_fixture_")
            || name.starts_with("wang_typed_deadline_expiry_fixture_")
            || matches!(name.as_str(), "wang_typed_mainCRTStartup" | "wang_task_join" | "wang_task_spawn_resumable"))
    {
        return Err(AotError::linker_internal("foreign deadline or ordinary task route became live"));
    }
    Ok(())
}

#[cfg(all(test, feature = "private-win64-deadline-production-stage"))]
mod tests {
    use super::*;
    use crate::typed_deadline_fixture_tests::{Fixture, SOURCE};
    use wang_core::driver::build_freestanding_win64_deadline_fixture;

    #[test]
    fn absent_production_bundle_refuses_before_reserving_output() {
        let fixture = Fixture::new();
        let sealed = build_freestanding_win64_deadline_fixture(&fixture.source).unwrap();
        let output = &fixture.root;
        let before = fs::read_dir(output).unwrap().count();
        let result = stage_with_generated_record(&sealed, None, output);
        assert!(matches!(result, Err(error)
            if error.to_string().contains("Win64 deadline production assets unavailable")));
        assert!(!output.join(STAGE).exists());
        assert_eq!(fs::read_dir(output).unwrap().count(), before);
    }

    #[test]
    #[ignore = "requires expressly qualified installed Win64 production assets and fresh approved output parent; link only"]
    fn qualified_production_certificate_stages_one_verified_pair_without_running() {
        let parent = PathBuf::from(std::env::var_os("WANG_PRIVATE_PRODUCTION_DEADLINE_STAGE_PARENT")
            .expect("exact owned fresh parent for private LinkOnly"));
        assert!(!parent.join(STAGE).exists());
        let fixture = Fixture::new();
        assert_eq!(fs::read(&fixture.source).unwrap().as_slice(), SOURCE.as_bytes());
        let sealed = build_freestanding_win64_deadline_fixture(&fixture.source).unwrap();
        let refused_shape = Fixture::new();
        fs::write(&refused_shape.source, SOURCE.replace("Io.Println(result)", "Io.Println(999)")).unwrap();
        let checked_wrong_tail = build_freestanding_win64_deadline_fixture(&refused_shape.source).unwrap();
        assert!(matches!(stage_checked_production_deadline(&checked_wrong_tail, &parent), Err(error)
            if error.to_string().contains("E_TYPED_TASK_CONTEXT:")));
        assert!(!parent.join(STAGE).exists());
        let staged = stage_checked_production_deadline(&sealed, &parent).unwrap();
        let (_pe, image) = read_physical(&staged.executable, PE_CAP).unwrap();
        let (_obj, coff) = read_physical(&staged.object, RUNTIME_CAP).unwrap();
        assert_eq!(sha(&image), staged.executable_sha);
        assert_eq!(sha(&coff), staged.object_sha);
        let entry = linker::verify_deadline_linked_image(&image, &staged.linked).unwrap();
        let snapshot = VERIFIED_DEADLINE_PRODUCTION_PAIR.unwrap();
        assert_eq!(staged.producer_receipt, snapshot.producer_receipt);
        assert_eq!(staged.source_closure, snapshot.source_closure);
        for exact in [&staged.object, &staged.executable] {
            assert_eq!(fs::OpenOptions::new().write(true).open(exact).unwrap_err().raw_os_error(), Some(32),
                "returned proof must still hold the exact staged file against replacement");
        }

        // With the same valid source and assets, an existing stage is an
        // all-or-nothing refusal. It cannot replace either previously proved file.
        let refused = stage_checked_production_deadline(&sealed, &parent);
        assert!(matches!(refused, Err(error) if error.to_string().contains("staging")));
        assert_eq!(sha(&fs::read(&staged.executable).unwrap()), staged.executable_sha);
        assert_eq!(sha(&fs::read(&staged.object).unwrap()), staged.object_sha);
        assert_eq!(fs::read_dir(parent.join(STAGE)).unwrap().count(), 2);

        let hex = |bytes: [u8; 32]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
        println!(concat!("production-deadline-stage-link-only/1 source={:x} runtime={} stack={} ",
                "producer={} closure={} authored={} pe={} entry_rva={:x}"),
            Sha256::digest(SOURCE.as_bytes()), hex(staged.runtime_sha), hex(staged.stack_sha),
            hex(staged.producer_receipt), hex(staged.source_closure), hex(staged.object_sha), hex(staged.executable_sha), entry);
    }
}
