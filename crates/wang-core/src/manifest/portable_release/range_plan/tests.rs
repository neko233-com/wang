use super::*;
use super::super::{GitReleaseClaims, IndependentReleasePin};
use crate::manifest::store::{ModuleTreeEntry, ModuleTreeManifest};

const ORIGIN: &str = "https://example.org/studio/modules";
const EMPTY_EDGES: &[u8] = b"version = 1\n";
const SOURCE: &[u8] = b"pub fn Answer() -> int32 { return 42; }\n";

fn indexed_package(manifest: &[u8]) -> ModuleTreeManifest {
    let row = |path: &str, bytes: &[u8]| ModuleTreeEntry {
        path: path.into(), len: bytes.len() as u64, sha256: Sha256::digest(bytes).into(),
    };
    ModuleTreeManifest::from_ordered(vec![row("src/Main.wang", SOURCE), row("wang.toml", manifest)]).unwrap()
}

fn fixture_manifest(name: &str, version: &str, ranges: &[u8]) -> String {
    let section = "[package.metadata.wang_resolve";
    let ranges = std::str::from_utf8(ranges).unwrap().replace("[dependencies.", &format!("{section}.dependencies."));
    format!("[package]\nname='{name}'\nversion='{version}'\nentry='src/Main.wang'\n\n{section}]\n{ranges}")
}

fn edge(text: &mut String, alias: &str, subdir: &str, name: &str, requirement: &str) {
    use std::fmt::Write;
    write!(text, "\n[dependencies.{alias}]\norigin = '{ORIGIN}'\nsubdir = '{subdir}'\nmodule = '{name}'\nrequirement = '{requirement}'\n").unwrap();
}

fn row(
    subdir: &str, name: &str, version: &str, tag_digit: char, edges: &[u8],
) -> (ModuleKey, Candidate) {
    let route = GitModuleRoute::new(PortableHttpsOrigin::parse(ORIGIN).unwrap(),
        subdir, name, version).unwrap();
    let raw_tag: String = std::iter::repeat_n(tag_digit, 40).collect();
    let commit = "a".repeat(40);
    let manifest = fixture_manifest(name, version, edges);
    let indexed = indexed_package(manifest.as_bytes());
    let content = indexed.content_id();
    let claims = GitReleaseClaims::new(route.clone(), &route.stable_ref(), &raw_tag, &commit, *content.as_bytes()).unwrap();
    let expected = IndependentReleasePin::from_fixture(route, claims.transcript_sha256()).unwrap();
    let approved = claims.admit(&expected).unwrap();
    assert!(admit_member(approved.pin(), &[9; 32], manifest.as_bytes()).is_err());
    let older = fixture_manifest(name, "0.0.0", edges);
    assert!(admit_member(approved.pin(), content.as_bytes(), older.as_bytes()).is_err());
    let no_marker = format!("[package]\nname='{name}'\nversion='{version}'\n");
    assert!(admit_member(approved.pin(), content.as_bytes(), no_marker.as_bytes()).is_err());
    admit_member(approved.pin(), content.as_bytes(), manifest.as_bytes()).unwrap()
}

#[test]
fn authenticated_ranges_backtrack_and_explain_diamond_without_moving_a_pin() {
    let leaf = fixture_manifest("tiny", "1.0.0", EMPTY_EDGES);
    let index = indexed_package(leaf.as_bytes());
    assert_eq!(ModuleTreeManifest::parse_header(index.canonical_bytes()).unwrap().content_id(), index.content_id());
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    crate::manifest::store::assert_range_index_selects_only_manifest(&index, leaf.as_bytes());

    let mut root = "version = 1\n".to_string();
    edge(&mut root, "alpha", "", "alpha", "^1.0.0");
    edge(&mut root, "beta", "lib/beta", "beta", "^1.0.0");
    let mut low = "version = 1\n".to_string();
    edge(&mut low, "low", "lib/common", "common", "^1.0.0");
    let mut high = "version = 1\n".to_string();
    edge(&mut high, "high", "lib/common", "common", "^2.0.0");
    let mut right = "version = 1\n".to_string();
    edge(&mut right, "right", "lib/common", "common", ">=1.4.0, <2.0.0");
    let rows = [
        row("", "alpha", "1.2.0", '1', high.as_bytes()),
        row("lib/beta", "beta", "1.0.0", '2', right.as_bytes()),
        row("lib/common", "common", "2.0.0", '3', EMPTY_EDGES),
        row("", "alpha", "1.1.0", '4', low.as_bytes()),
        row("lib/common", "common", "1.5.0", '5', EMPTY_EDGES),
    ];
    let build_catalog = |rows: Vec<(ModuleKey, Candidate)>| {
        let mut catalog = CandidateCatalog::new();
        for (key, candidate) in rows { catalog.entry(key).or_default().push(candidate); }
        catalog
    };
    let normal = build_catalog(rows.to_vec());
    let reversed = build_catalog(rows.iter().cloned().rev().collect());
    let planned = solve(root.as_bytes(), &normal, None, false).unwrap();
    assert_eq!(planned, solve(root.as_bytes(), &reversed, None, false).unwrap());
    assert_eq!(planned.selected.len(), 3);
    let (alpha, common) = (ModuleKey::new(ORIGIN, "", "alpha").unwrap(),
        ModuleKey::new(ORIGIN, "lib/common", "common").unwrap());
    assert_eq!(planned.selected[&alpha].release().route().version(), "1.1.0");
    assert_eq!(planned.selected[&common].release().route().version(), "1.5.0");

    let mut conflict = normal;
    conflict.get_mut(&alpha).unwrap().retain(|c| c.version.to_string() == "1.2.0");
    let message = solve(root.as_bytes(), &conflict, None, false).unwrap_err();
    for witness in ["-> alpha", "-> high", "^2.0.0", "-> beta", "-> right", ">=1.4.0,<2.0.0"] {
        assert!(message.contains(witness), "{message}");
    }
    let mut moved = reversed;
    let (_, changed) = row("lib/common", "common", "1.5.0", '6', EMPTY_EDGES);
    let incumbent = moved.get_mut(&common).unwrap().iter_mut().find(|c| c.version == changed.version).unwrap();
    assert_eq!(incumbent.release.commit(), changed.release.commit());
    *incumbent = changed;
    for update in [false, true] {
        let error = solve(root.as_bytes(), &moved, Some(&planned), update).unwrap_err();
        assert!(error.contains("moved or changed proof"), "{error}");
    }
    assert_eq!(planned.selected[&common].release().raw_tag(), "5".repeat(40));
    // A missing approved input is not a compatibility failure and must
    // not change the prior selection or silently skip dependency edges.
    moved.remove(&common);
    assert!(solve(root.as_bytes(), &moved, None, false).unwrap_err().contains("snapshot is incomplete"));
    assert!("^0.2.3".parse::<solver::Requirement>().unwrap().matches("0.2.9".parse().unwrap()));
    assert!(!"^0.2.3".parse::<solver::Requirement>().unwrap().matches("0.3.0".parse().unwrap()));
    assert!("1.2.3-rc.1".parse::<solver::Requirement>().is_err());
}
