//! Local offline validation of untrusted archive source claims. The archive
//! itself never grants trust or supplies the authority for stable IDs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{de::IgnoredAny, Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{build_header, encode_header, read_header, write_archive, ArchiveTarget, LibHeader, MAGIC};
use crate::manifest::{identity_lock::LockedGit, Project};
use crate::source::{render_diagnostics, Diagnostic, Span};
use crate::stable_symbols::{check_source, collect, IdentitySource, StableSymbol};

const FORMAT: &str = "wang-archive-provenance/1";
const RESERVED_PREFIX: &str = "__wang_provenance__";
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Owner {
    #[serde(rename = "local-source")]
    Local { namespace: String, version: String },
    #[serde(rename = "locked-git")]
    Git {
        namespace: String,
        version: String,
        git: LockedGit,
    },
    #[serde(rename = "embedded-library")]
    Builtin { catalog: String },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceClaim {
    archive_file: String,
    module: String,
    source_sha256: String,
    owner: Owner,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Claims {
    format: String,
    sources: Vec<SourceClaim>,
}

#[derive(Serialize)]
struct OutputArchive<'a> {
    #[serde(flatten)]
    old_format: &'a LibHeader,
    provenance: &'a Claims,
}

#[derive(Deserialize)]
struct ReceivedClaims {
    provenance: Option<Claims>,
    // The known runtime header is parsed separately, where duplicate known
    // keys and duplicate members inside file/link records are rejected.
    #[serde(flatten)]
    fields: BTreeMap<String, IgnoredAny>,
}

#[derive(Serialize)]
pub struct VerifiedArchive {
    pub archive_sha256: String,
    pub verified_against: &'static str,
    pub symbols: Vec<StableSymbol>,
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn catalog_name(module: &crate::checker::CheckedModule) -> Option<&str> {
    let source = module.source.path.strip_prefix("<wang-stdlib>").ok()?;
    let name = source.file_stem()?.to_str()?;
    let package = crate::builtin_packages::lookup(name)?;
    (source == Path::new(&format!("{name}.wang")) && module.source.text == package.source)
        .then_some(package.name)
}

fn describe(source: &IdentitySource) -> Result<(LibHeader, Claims), String> {
    let build = &source.build;
    let mut names = vec![String::new(); build.program.modules.len()];
    let mut claims = Vec::with_capacity(names.len());
    let mut known = BTreeSet::new();
    for module in &build.program.modules {
        let (name, relative, owner) = if let Some(catalog) = catalog_name(module) {
            let relative = format!("{catalog}.wang");
            let name = format!("{RESERVED_PREFIX}/stdlib/{relative}");
            (
                name,
                relative,
                Owner::Builtin {
                    catalog: catalog.into(),
                },
            )
        } else {
            let (package, relative) = source.location(module)?;
            if relative == RESERVED_PREFIX || relative.starts_with(&format!("{RESERVED_PREFIX}/")) {
                return Err("source module uses the reserved archive provenance namespace".into());
            }
            if let Some(git) = package.git {
                let label = package
                    .package_id
                    .strip_prefix("wpkg1:")
                    .ok_or("unknown package identity format")?;
                let name = format!("{RESERVED_PREFIX}/git/{label}/{relative}");
                (
                    name,
                    relative,
                    Owner::Git {
                        namespace: package.namespace,
                        version: package.version,
                        git,
                    },
                )
            } else {
                (
                    relative.clone(),
                    relative,
                    Owner::Local {
                        namespace: package.namespace,
                        version: package.version,
                    },
                )
            }
        };
        if !known.insert(name.clone()) {
            return Err(format!("ambiguous archive provenance module `{name}`"));
        }
        names[module.id] = name.clone();
        claims.push(SourceClaim {
            archive_file: name,
            module: relative,
            source_sha256: sha256(module.source.text.as_bytes()),
            owner,
        });
    }
    let mut header = build_header(build, ArchiveTarget::Server, &names)?;
    canonicalize(&mut header, false)?;
    claims.sort_by(|a, b| a.archive_file.cmp(&b.archive_file));
    Ok((
        header,
        Claims {
            format: FORMAT.into(),
            sources: claims,
        },
    ))
}

fn canonicalize(header: &mut LibHeader, received: bool) -> Result<(), String> {
    header.files.sort_by(|a, b| a.name.cmp(&b.name));
    if header
        .files
        .windows(2)
        .any(|pair| pair[0].name == pair[1].name)
    {
        return Err("duplicate archived source name".into());
    }
    header
        .links
        .sort_by(|a, b| (&a.from, &a.package, &a.to).cmp(&(&b.from, &b.package, &b.to)));
    for pair in header.links.windows(2) {
        if pair[0].from == pair[1].from && pair[0].package == pair[1].package {
            if received || pair[0].to != pair[1].to {
                return Err("duplicate or ambiguous archived package link".into());
            }
        }
    }
    // Multiple source import aliases can reference the exact same package
    // edge. The checked source retains these aliases; store one edge on wire.
    header
        .links
        .dedup_by(|a, b| a.from == b.from && a.package == b.package && a.to == b.to);
    header.required.sort();
    if header.required.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("duplicate archived module capability".into());
    }
    Ok(())
}

fn evidence_error(message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(
        None,
        Span::default(),
        "E_STABLE_SYMBOL_ARCHIVE",
        message,
    )]
}

fn check_local_transport(header: &LibHeader) -> Result<(), String> {
    // The ordinary decoder checks the locally generated in-memory graph, not
    // the reported archive. It does not execute source. For example, a file
    // alias lost when canonicalizing its checkout must not yield a proof.
    super::open_bytes(&encode_header(header)?)
        .map(|_| ())
        .map_err(|message| format!("canonical archive transport is not loadable: {message}"))
}

/// Publish a new archive with descriptive source claims. No build lifecycle
/// hooks run. Compatible ordinary loaders continue to ignore these claims.
pub fn pack(project: &Project, out: Option<&Path>, target: &str) -> Result<PathBuf, String> {
    if target != ArchiveTarget::Server.tag() {
        return Err("archive source provenance V1 supports only the server target".into());
    }
    let source = check_source(project, None).map_err(|diags| render_diagnostics(&diags))?;
    collect(&source).map_err(|diags| render_diagnostics(&diags))?;
    let explicit_filename =
        out.and_then(Path::extension).and_then(|ext| ext.to_str()) == Some("wanglib");
    if !explicit_filename
        && (!crate::hot_schema::valid_id(&source.build.name)
            || matches!(source.build.name.as_str(), "." | ".."))
    {
        return Err("use an explicit .wanglib output path with this package display name".into());
    }
    let (header, claims) = describe(&source)?;
    check_local_transport(&header)?;
    let bytes = encode_header(&OutputArchive {
        old_format: &header,
        provenance: &claims,
    })?;
    if bytes.len() > MAX_BYTES {
        return Err("archive exceeds the 16 MiB provenance limit".into());
    }
    write_archive(&source.build, out, &bytes)
}

fn read_claims(bytes: &[u8]) -> Result<Claims, Vec<Diagnostic>> {
    let raw = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| evidence_error("invalid .wanglib magic"))?;
    let received: ReceivedClaims = serde_json::from_slice(raw)
        .map_err(|err| evidence_error(format!("invalid archive provenance envelope: {err}")))?;
    let claims = received.provenance.ok_or_else(|| {
        evidence_error("archive has no source provenance claims; rebuild with --provenance")
    })?;
    if claims.format != FORMAT {
        return Err(evidence_error("unsupported archive provenance format"));
    }
    let known = [
        "abi",
        "entry",
        "files",
        "format",
        "links",
        "name",
        "package_version",
        "policy",
        "required",
        "target",
        "version",
    ];
    if !received.fields.keys().map(String::as_str).eq(known) {
        return Err(evidence_error(
            "archive has missing or unknown provenance envelope fields",
        ));
    }
    if claims
        .sources
        .windows(2)
        .any(|pair| pair[0].archive_file >= pair[1].archive_file)
    {
        return Err(evidence_error(
            "archive has duplicate or unsorted provenance source claims",
        ));
    }
    Ok(claims)
}

/// Verify against the explicitly supplied source project. The archive is
/// read as bounded data and never type-checked or executed as a program.
pub fn verify(path: &Path, trusted_source: &Project) -> Result<VerifiedArchive, Vec<Diagnostic>> {
    let file =
        File::open(path).map_err(|err| evidence_error(format!("cannot open archive: {err}")))?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|err| evidence_error(format!("cannot read archive: {err}")))?;
    if bytes.len() > MAX_BYTES {
        return Err(evidence_error(
            "archive exceeds the 16 MiB provenance limit",
        ));
    }
    let claims = read_claims(&bytes)?;
    let mut archived = read_header(&bytes).map_err(evidence_error)?;
    if archived.abi != super::ABI_VERSION || archived.target != ArchiveTarget::Server.tag() {
        return Err(evidence_error(
            "unsupported archive ABI or target for source provenance V1",
        ));
    }
    canonicalize(&mut archived, true).map_err(evidence_error)?;

    let source = check_source(trusted_source, None)?;
    let (mut expected, expected_claims) = describe(&source).map_err(evidence_error)?;
    if claims != expected_claims {
        return Err(evidence_error("archive source claims do not match the local package manifests, lock and checked modules"));
    }
    // Producer version is display metadata, not authenticated provenance.
    // All data used by the loader (bytes, entry, links, policy, target, ABI)
    // must match independently of claims or outer JSON presentation.
    archived.version.clear();
    expected.version.clear();
    if serde_json::to_value(archived).map_err(|err| evidence_error(err.to_string()))?
        != serde_json::to_value(&expected).map_err(|err| evidence_error(err.to_string()))?
    {
        return Err(evidence_error(
            "archive source bytes or runtime graph do not match the checked local source",
        ));
    }
    check_local_transport(&expected).map_err(evidence_error)?;
    Ok(VerifiedArchive {
        archive_sha256: sha256(&bytes),
        verified_against: "local-checked-source-and-git-locks",
        symbols: collect(&source)?,
    })
}
