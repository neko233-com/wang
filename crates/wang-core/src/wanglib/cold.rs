//! Dedicated one-shot server CLI. Framing selects a verifier, never a grant.
//! These unsigned bytes identify no publisher. They can restrict, but never
//! extend, the stock executor's own capability set.
use super::*;
use crate::{host::StdHost, manifest::Project, Vm};
use std::io::Read;

const COLD: &[u8; 8] = b"WANGLIB\x02";
const FORMAT: &str = "wanglib/2";
const LIMIT: usize = 1024 * 1024;

fn ceiling() -> BTreeSet<String> {
    ["Assert", "Io", "Task"].into_iter().map(String::from).collect()
}

fn capabilities(program: &CheckedProject) -> Vec<String> {
    program.referenced_capabilities().collect::<BTreeSet<_>>()
        .into_iter().map(String::from).collect()
}

pub(crate) struct ColdRoot {
    program: Arc<CheckedProject>,
    allowed: BTreeSet<String>,
}

impl ColdRoot {
    pub(crate) fn into_parts(self) -> (Arc<CheckedProject>, BTreeSet<String>) {
        (self.program, self.allowed)
    }
}

pub(crate) enum Opened {
    Legacy(LibPackage),
    Cold(ColdRoot),
}

#[doc(hidden)]
pub struct FreshCliArchive {
    opened: Opened,
    banner: String,
}

impl FreshCliArchive {
    pub fn banner(&self) -> &str { &self.banner }
    pub(crate) fn into_opened(self) -> Opened { self.opened }
}

fn encode(header: &LibHeader) -> Result<Vec<u8>, String> {
    let mut bytes = COLD.to_vec();
    serde_json::to_writer(&mut bytes, header).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn verify(bytes: &[u8], host: &BTreeSet<String>) -> Result<FreshCliArchive, String> {
    if bytes.len() > LIMIT {
        return Err("E_ARCHIVE_TYPED_SIZE: typed .wanglib exceeds 1 MiB".into());
    }
    let body = bytes.strip_prefix(COLD).ok_or("E_ARCHIVE_TYPED_FORMAT: bad framing")?;
    let h: LibHeader = serde_json::from_slice(body)
        .map_err(|e| format!("E_ARCHIVE_TYPED_FORMAT: {e}"))?;
    // Byte equality also rejects unknown keys, missing defaulted fields,
    // trailing whitespace and alternate spellings within nested metadata.
    if h.format != FORMAT || h.abi != ABI_VERSION || h.target != ArchiveTarget::Server.tag()
        || h.files.len() != 1 || h.files[0].name != h.entry || !h.links.is_empty()
        || !h.policy.profiles.is_empty() || encode(&h)?.as_slice() != bytes
    {
        return Err("E_ARCHIVE_TYPED_FORMAT: expected canonical single-source server ABI 2".into());
    }
    let mut allowed = ceiling();
    allowed.retain(|name| host.contains(name));
    if !h.policy.is_default() {
        let baked = h.policy.effective_allow(None);
        allowed.retain(|name| baked.contains(name));
    }
    let program = crate::driver::check_typed_cold_snapshot(&h.entry, &h.files[0].source, &allowed)
        .map_err(|errors| crate::source::render_diagnostics(&errors))?;
    if h.required != capabilities(&program) {
        return Err("E_ARCHIVE_TYPED_CAPABILITIES: noncanonical required capabilities".into());
    }
    if !Vm::<StdHost>::eligible_cold_root(&program) {
        return Err("E_TYPED_TASK_EXECUTOR: ineligible typed cold root".into());
    }
    let version = h.package_version.as_deref().unwrap_or(&h.version);
    Ok(FreshCliArchive {
        banner: format!("[wanglib] installed {} v{} (1 module(s), entry {})", h.name, version, h.entry),
        opened: Opened::Cold(ColdRoot { program, allowed }),
    })
}

fn read_once(mut file: File, profile: Option<&str>) -> Result<FreshCliArchive, String> {
    let mut bytes = Vec::new();
    Read::by_ref(&mut file).take(COLD.len() as u64).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.as_slice() == COLD {
        if profile.is_some() {
            return Err("E_MODULE_DENIED: typed cold archives do not accept a profile override".into());
        }
        file.take((LIMIT + 1 - COLD.len()) as u64)
            .read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        return verify(&bytes, &ceiling());
    }
    if bytes.as_slice() == MAGIC {
        file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    }
    let package = open_bytes(&bytes)?;
    Ok(FreshCliArchive {
        banner: format!("[wanglib] installed {} v{} ({} module(s), entry {})",
            package.name, package.display_version(), package.program.modules.len(), package.entry),
        opened: Opened::Legacy(package),
    })
}

#[doc(hidden)]
pub fn open_fresh_cli_archive(path: &Path, profile: Option<&str>) -> Result<FreshCliArchive, String> {
    let file = File::open(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    read_once(file, profile).map_err(|e| format!("{}: {}", path.display(), e))
}

/// Only the explicit build-lib server route uses this loader. The CLI report
/// callback receives metadata, not the checked project or an execution token.
#[doc(hidden)]
pub fn pack_cli_server(
    project: &Project, out: Option<&Path>,
    report: impl FnOnce(&str, &str, usize, usize) -> Result<Vec<u8>, String>,
) -> Result<PathBuf, String> {
    let host = ceiling();
    let build = crate::driver::build_typed_cold_pack_source(project, None, &host)
        .map_err(|errors| crate::source::render_diagnostics(&errors))?;
    let bytes = if build.program.uses_typed_tasks() {
        let mut header = ordinary_header(&build, ArchiveTarget::Server)?;
        header.format = FORMAT.into();
        header.required = capabilities(&build.program);
        let bytes = encode(&header)?;
        // Reparse exactly what would be published, under the original
        // effective policy as well as its serialized snapshot.
        verify(&bytes, build.allowed_modules.as_ref().unwrap_or(&host))?;
        bytes
    } else {
        encode_for_target(&build, ArchiveTarget::Server)?
    };
    let manifest = report(&build.name, &build.package_version, build.program.modules.len(), build.program.entry)?;
    write_outputs(&build, out, &bytes, Some(&manifest))
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;

    fn fixture() -> LibHeader {
        let source = r#"
async fn echo(n: int32) -> int32 { return n; }
fn main() {
    let pending: Task<int32> = Task.Launch(echo, -2147483648);
    let result: int32 = await pending;
    Io.Println(result);
}
"#;
        LibHeader {
            format: FORMAT.into(), abi: ABI_VERSION, name: "demo".into(),
            version: env!("CARGO_PKG_VERSION").into(), package_version: Some("1.0.0".into()),
            entry: "main.wang".into(), target: "server".into(),
            files: vec![LibFile { name: "main.wang".into(), source: source.into() }],
            links: vec![], required: vec!["Io".into(), "Task".into()], policy: ModulePolicy::default(),
        }
    }

    #[test]
    fn typed_cold_framing_is_not_an_ordinary_package_or_a_grant() {
        let h = fixture();
        let mut bytes = encode(&h).unwrap();
        assert!(open_bytes(&bytes).is_err());
        assert!(open_bytes_for(&bytes, "server").is_err());
        let packet = verify(&bytes, &ceiling()).unwrap();
        let Opened::Cold(root) = packet.into_opened() else { panic!("ordinary fallback"); };
        let (program, allowed) = root.into_parts();
        assert!(Vm::<StdHost>::run_fresh_cli(program, Some(&allowed), vec![]).is_err());
        bytes.push(b' ');
        assert!(verify(&bytes, &ceiling()).is_err());
        bytes.resize(LIMIT + 1, b' ');
        assert!(verify(&bytes, &ceiling()).err().unwrap().contains("E_ARCHIVE_TYPED_SIZE"));
    }

    #[test]
    fn typed_cold_metadata_and_policy_cannot_supply_authority() {
        let reject = |change: fn(&mut LibHeader)| {
            let mut h = fixture();
            change(&mut h);
            assert!(verify(&encode(&h).unwrap(), &ceiling()).is_err(), "{h:?}");
        };
        reject(|h| h.format = "wanglib/1".into());
        reject(|h| h.abi += 1);
        reject(|h| h.target = "android".into());
        reject(|h| h.files.push(h.files[0].clone()));
        reject(|h| h.files[0].name = "./main.wang".into());
        reject(|h| h.links.push(LibLink { from: h.entry.clone(), package: "extra".into(), to: h.entry.clone() }));
        reject(|h| h.files[0].source = "fn main() { Io.Println(1); }".into());
        reject(|h| h.required.reverse());
        reject(|h| h.required.push("Task".into()));
        reject(|h| h.required.insert(0, "Assert".into()));
        reject(|h| h.required.retain(|cap| cap != "Task"));
        reject(|h| {
            h.policy.allow = h.required.clone();
            h.policy.deny.push("Task".into());
        });
        let mut host = ceiling();
        host.remove("Io");
        assert!(verify(&encode(&fixture()).unwrap(), &host).is_err());
    }
}
