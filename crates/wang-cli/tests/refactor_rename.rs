#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

// Gate this real CLI fixture inside its independently owned outer Job too.
#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{fs, path::{Path, PathBuf}, time::Duration};
use windows_job::{Capture, Image};

use serde_json::Value;
use sha2::{Digest, Sha256};

const MANIFEST: &str = "[package]\nname = \"refactor-fixture\"\nentry = \"main.wang\"\n";
const MAIN: &str = concat!(
    "import \"util.wang\" as logic;\r\nimport \"other.wang\" as other;\r\n",
    "// 🌱 Refresh is not a use\r\n",
    "fn main() { let label = \"é🌱 Refresh\"; Io.Println(logic.Refresh() + other.Refresh()); }\r\n",
);
const UTIL: &str = "fn Refresh() -> int32 { return 7; }\r\nfn again() -> int32 { return Refresh(); }\r\n";
const OTHER: &str = "fn Refresh() -> int32 { return 8; }\r\n";

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        for relative in ["wang.toml", "wang.lock", "main.wang", "util.wang", "a_util.wang", "other.wang",
            "Provider.wang", "Spectator.wang", "Hints.wangnav"] {
            let _ = fs::remove_file(self.0.join(relative));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn run(fixture: &Fixture, from: &str, offset: usize, name: &str, pin: Option<&str>) -> Capture {
    run_rename(fixture, "rename", from, offset, name, pin)
}

fn run_rename(fixture: &Fixture, verb: &str, from: &str, offset: usize, name: &str, pin: Option<&str>) -> Capture {
    run_rename_mode(fixture, verb, from, offset, name, pin, false)
}

fn run_rename_mode(
    fixture: &Fixture, verb: &str, from: &str, offset: usize, name: &str, pin: Option<&str>, multi_file: bool,
) -> Capture {
    run_rename_checked(fixture, verb, from, offset, name, pin, None, multi_file)
}

fn run_rename_checked(
    fixture: &Fixture, verb: &str, from: &str, offset: usize, name: &str,
    pin: Option<&str>, plan: Option<&str>, multi_file: bool,
) -> Capture {
    // The Windows Job helper takes an argument tail. All fixture arguments
    // are exact safe ASCII words (file/name/digest), never arbitrary paths.
    let safe_word = |word: &str| !word.is_empty() && word.bytes().all(|byte|
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_')
    );
    assert!(safe_word(from) && safe_word(name) && pin.is_none_or(safe_word));
    assert!(matches!(verb, "rename" | "rename-patch"));
    let mut tail = format!("refactor {verb} . --file {from} --at-byte {offset} --to {name}");
    if multi_file {
        assert_eq!(verb, "rename-patch");
        tail.push_str(" --multi-file");
    }
    if let Some(pin) = pin {
        tail.push_str(" --expect-snapshot ");
        tail.push_str(pin);
    }
    if let Some(plan) = plan {
        assert_eq!(verb, "rename-patch");
        assert!(pin.is_some() && safe_word(plan));
        tail.push_str(" --expect-plan ");
        tail.push_str(plan);
    }
    run_refactor(fixture, &tail)
}

fn run_refactor(fixture: &Fixture, tail: &str) -> Capture {
    let mut invocation = Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
    invocation.cwd = Some(&fixture.0);
    invocation.tail = tail;
    invocation.capture_native_test(Duration::from_secs(20)).expect("owned refactor CLI")
}

fn parse(out: Capture, code: i32) -> Value {
    assert!(out.issues.is_empty(), "refactor CLI ownership issues: {:?}", out.issues);
    assert_eq!(
        out.status.and_then(|status| status.code()),
        Some(code),
        "stdout: {}; stderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(out.stderr.is_empty(), "stderr: {:?}", out.stderr);
    let output = String::from_utf8(out.stdout).unwrap();
    assert_eq!(output.lines().count(), 1);
    serde_json::from_str(&output).unwrap()
}

#[test]
fn navigation_site_rechecks_only_the_explicit_held_declaration_leaf() {
    const PROVIDER: &str = "fn Refresh() -> int32 { return 7; }\r\n";
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-nav-site"));
    let leaf = fixture.0.join("Provider.wang");
    fs::write(fixture.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(&leaf, PROVIDER).unwrap();

    let site = |file: &str, start: u32, end: u32| {
        let response = parse(run_refactor(&fixture, &format!(
            "refactor nav-site . --file {file} --start-byte {start} --end-byte {end} --name Refresh",
        )), 0);
        assert_eq!(response["format"], "wang-refactor-nav-site/1");
        assert_eq!(response["current"], false);
        assert_eq!(response["complete"], false);
        assert_eq!(response["resolved"], false);
        response
    };
    let present = |value: Value, start: u32, end: u32| {
        assert_eq!(value["status"], "site_present");
        assert_eq!(value["site"], serde_json::json!({
            "path": "Provider.wang", "start": start, "end": end,
        }));
    };
    let unknown = |value: Value| {
        assert_eq!(value["status"], "unknown");
        assert!(value["site"].is_null());
    };

    // Deliberately no entry file, index packet or any other source. Ordinary
    // checked find-usages cannot use this incomplete source graph.
    present(site("Provider.wang", 3, 10), 3, 10);
    unknown(site("../Provider.wang", 3, 10));
    unknown(site("Provider.wang:alternate.wang", 3, 10));
    unknown(site("Provider.wang", 1_048_574, 1_048_581));
    assert_eq!(fs::read(&leaf).unwrap(), PROVIDER.as_bytes());

    let moved = format!("// moved 😺\r\n{PROVIDER}");
    fs::write(&leaf, &moved).unwrap();
    assert_eq!(moved.find("Refresh"), Some(18));
    unknown(site("Provider.wang", 3, 10));
    present(site("Provider.wang", 18, 25), 18, 25);
    assert_eq!(fs::read(&leaf).unwrap(), moved.as_bytes());

    let duplicate = format!("{moved}{PROVIDER}");
    fs::write(&leaf, &duplicate).unwrap();
    unknown(site("Provider.wang", 18, 25));
    assert_eq!(fs::read(&leaf).unwrap(), duplicate.as_bytes());
    assert_eq!(fs::read(fixture.0.join("wang.toml")).unwrap(), MANIFEST.as_bytes());
    assert!(!fixture.0.join("main.wang").exists());
    assert!(!fixture.0.join("Spectator.wang").exists());
    assert!(!fixture.0.join("Hints.wangnav").exists());
}

#[test]
fn portable_navigation_queries_without_checkout_sources_or_edit_authority() {
    const MAIN: &str = concat!(
        "import \"Provider.wang\" as provider;\r\n",
        "import \"Spectator.wang\" as spare;\r\n",
        "fn main() { Io.Println(provider.Refresh() + spare.Other()); }\r\n",
    );
    const PROVIDER: &str = "fn Refresh() -> int32 { return 7; }\r\n";
    const SPECTATOR: &str = "fn Other() -> int32 { return 8; }\r\n";
    let source = Fixture(support::exclusive_temp_dir("checked-refactor-nav-source"));
    let clone = Fixture(support::exclusive_temp_dir("checked-refactor-nav-clone"));
    for (p, text) in [("wang.toml", MANIFEST), ("main.wang", MAIN),
        ("Provider.wang", PROVIDER), ("Spectator.wang", SPECTATOR)] {
        fs::write(source.0.join(p), text).unwrap();
    }

    // Lexically invalid local device spelling; no remote host or share.
    let refused = run_refactor(&source, r"refactor index-export \\.\NUL");
    assert!(refused.issues.is_empty());
    assert_eq!(refused.status.and_then(|status| status.code()), Some(1));
    assert!(refused.stdout.is_empty() && refused.stderr.starts_with(b"E_REFACTOR_INPUT:"));

    let exported = run_refactor(&source, "refactor index-export .");
    assert!(exported.issues.is_empty());
    assert_eq!(exported.status.and_then(|status| status.code()), Some(0));
    assert!(exported.stderr.is_empty() && exported.stdout.starts_with(b"WANGNV01"));
    assert!(exported.stdout.len() < 1024);

    // Physically different, config-only checkout; no .wang source was copied.
    fs::write(clone.0.join("wang.toml"), MANIFEST).unwrap();
    let packet = clone.0.join("Hints.wangnav");
    fs::write(&packet, &exported.stdout).unwrap();
    let held_name = fs::canonicalize(&packet).unwrap();
    let held_name = held_name.to_str().unwrap();
    assert!(!held_name.chars().any(|c| c == '"' || c.is_control()));
    let query = |name: &str| parse(run_refactor(&clone,
        &format!("refactor nav-hints . --index \"{held_name}\" --name {name}")), 0);
    let unknown = |value: Value| {
        assert_eq!(value["format"], "wang-refactor-nav-hints/1");
        assert_eq!(value["status"], "unknown");
        assert_eq!(value["complete"], false);
        assert_eq!(value["current"], false);
        assert!(value["hints"].is_null());
    };
    let valid = query("Refresh");
    assert_eq!(valid["format"], "wang-refactor-nav-hints/1");
    assert_eq!(valid["status"], "hint");
    assert_eq!(valid["complete"], false);
    assert_eq!(valid["current"], false);
    assert_eq!(valid["hints"]["candidates"], serde_json::json!([{
        "path": "Provider.wang", "start": 3, "end": 10,
    }]));
    assert_eq!(valid["hints"]["limit_reached"], false);
    assert_eq!(fs::read(&packet).unwrap(), exported.stdout);
    unknown(query("Absent"));
    unknown(parse(run_refactor(&clone, &format!(
        r#"refactor nav-hints \\.\NUL --index "{held_name}" --name Refresh"#)), 0));


    fs::write(clone.0.join("wang.toml"), format!("{MANIFEST}\n# changed\n")).unwrap();
    unknown(query("Refresh"));
    fs::write(clone.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(clone.0.join("wang.lock"), b"changed lock bytes").unwrap();
    unknown(query("Refresh"));
    fs::remove_file(clone.0.join("wang.lock")).unwrap();

    // A corrupt packet stays unknown. Then construct a correctly checksummed
    // traversal-shaped path as pure bytes; the canonical reader must refuse it.
    let mut forged = exported.stdout.clone();
    *forged.last_mut().unwrap() ^= 1;
    fs::write(&packet, &forged).unwrap();
    unknown(query("Refresh"));
    let first_path = 8 + 32 + 1 + 2 + 2;
    assert_eq!(&forged[first_path..first_path+13], b"Provider.wang");
    forged[first_path..first_path+13].copy_from_slice(b"../../xx.wang");
    let footer = forged.len() - 32;
    let sum = Sha256::digest(&forged[..footer]);
    forged[footer..].copy_from_slice(&sum);
    fs::write(&packet, &forged).unwrap();
    unknown(query("Refresh"));
    assert_eq!(fs::read(&packet).unwrap(), forged);
    assert_eq!(fs::read(clone.0.join("wang.toml")).unwrap(), MANIFEST.as_bytes());
    assert!(!clone.0.join("main.wang").exists());
    assert!(!clone.0.join("Provider.wang").exists());
    assert!(!clone.0.join("Spectator.wang").exists());
    for (p, text) in [("wang.toml", MANIFEST), ("main.wang", MAIN), ("Provider.wang", PROVIDER),
        ("Spectator.wang", SPECTATOR)] {
        assert_eq!(fs::read(source.0.join(p)).unwrap(), text.as_bytes());
    }
}

#[test]
fn checked_rename_plan_keeps_aliases_and_unrelated_bindings_across_raw_byte_files() {
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-rename"));
    for (path, bytes) in [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)] {
        fs::write(fixture.0.join(path), bytes).unwrap();
    }
    let position = MAIN.find("logic.Refresh").unwrap() + "logic.".len();
    let result = parse(run(&fixture, "main.wang", position, "Reload", None), 0);
    assert_eq!(result["format"], "wang-refactor-rename/1");
    assert_eq!(result["ok"], true);
    let plan = &result["plan"];
    assert_eq!(plan["scope"], "checked-local-file-import-graph");
    assert_eq!(plan["declaration_file"], "util.wang");
    assert_eq!(plan["declaration_start"], 3);
    assert_eq!(plan["declaration_end"], 10);
    let pin = plan["snapshot_sha256"].as_str().unwrap();
    assert_eq!(pin.len(), 64);
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for (row, path, source, starts) in [
        (&files[0], "main.wang", MAIN, vec![position]),
        (&files[1], "util.wang", UTIL, vec![3, UTIL.rfind("Refresh").unwrap()]),
    ] {
        assert_eq!(row["path"], path);
        assert_eq!(row["base_sha256"], format!("{:x}", Sha256::digest(source.as_bytes())));
        let edits = row["edits"].as_array().unwrap();
        assert_eq!(edits.len(), starts.len());
        let mut patched = source.to_owned();
        for (edit, start) in edits.iter().zip(starts).rev() {
            assert_eq!(edit["start"], start);
            assert_eq!(edit["end"], start + "Refresh".len());
            assert_eq!(edit["old"], "Refresh");
            assert_eq!(edit["replacement"], "Reload");
            patched.replace_range(start..start + "Refresh".len(), "Reload");
        }
        assert_eq!(row["result_sha256"], format!("{:x}", Sha256::digest(patched.as_bytes())));
        if path == "main.wang" {
            assert!(patched.contains("logic.Reload() + other.Refresh()") && patched.contains("é🌱 Refresh"));
        }
    }
    assert_eq!(parse(run(&fixture, "util.wang", 3, "Reload", Some(pin)), 0), result);
    let occupied = parse(run(&fixture, "main.wang", position, "again", Some(pin)), 1);
    assert!(occupied["plan"].is_null());
    assert_eq!(occupied["diagnostics"][0]["code"], "E_REFACTOR_NAME");
    let split = MAIN.find('🌱').unwrap() + 1;
    assert_eq!(parse(run(&fixture, "main.wang", split, "Reload", None), 1)["diagnostics"][0]["code"], "E_REFACTOR_SITE");
    for (path, source) in [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)] {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), source.as_bytes());
    }

    let changed_visibility = parse(run(&fixture, "main.wang", position, "reload", Some(pin)), 1);
    assert!(changed_visibility["plan"].is_null());
    assert_eq!(changed_visibility["diagnostics"][0]["code"], "E_REFACTOR_OVERLAY");

    fs::write(fixture.0.join("util.wang"), format!("{UTIL}fn value() {{ let callback = Refresh; }}\r\n")).unwrap();
    let indirect = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(indirect["plan"].is_null());
    assert_eq!(indirect["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("util.wang"), UTIL.as_bytes()).unwrap();

    // The checker does not register uninstantiated generic class methods.
    // Their possible old binding still prevents a partial rename plan.
    fs::write(fixture.0.join("util.wang"), format!(
        "{UTIL}class Dormant<T> {{ readonly item: T; fn Use() -> int32 {{ return Refresh(); }} }}\r\n"
    )).unwrap();
    let dormant = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(dormant["plan"].is_null());
    assert_eq!(dormant["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("util.wang"), UTIL.as_bytes()).unwrap();

    fs::write(fixture.0.join("main.wang"), format!(
        "{MAIN}class Dormant<T> {{ readonly item: T; fn Use() -> int32 {{ return logic.Refresh(); }} }}\r\n"
    )).unwrap();
    let dormant_alias = parse(run(&fixture, "main.wang", position, "Reload", None), 1);
    assert!(dormant_alias["plan"].is_null());
    assert_eq!(dormant_alias["diagnostics"][0]["code"], "E_REFACTOR_SCOPE");
    fs::write(fixture.0.join("main.wang"), MAIN.as_bytes()).unwrap();

    fs::write(fixture.0.join("other.wang"), format!("{OTHER}// unrelated edit\r\n")).unwrap();
    let stale = parse(run(&fixture, "main.wang", position, "Reload", Some(pin)), 1);
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
    assert!(stale["plan"].is_null());
}

#[test]
fn find_usages_symbol_pins_a_read_only_rename_preview() {
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-symbol-pin"));
    let original = [("wang.toml", MANIFEST), ("main.wang", MAIN), ("util.wang", UTIL), ("other.wang", OTHER)];
    for (file, source) in original {
        fs::write(fixture.0.join(file), source).unwrap();
    }
    let call = MAIN.find("logic.Refresh").unwrap() + "logic.".len();
    let usage = parse(run_refactor(&fixture, &format!(
        "refactor find-usages . --file main.wang --at-byte {call}",
    )), 0);
    let report = &usage["report"];
    let snapshot = report["snapshot_sha256"].as_str().unwrap();
    let symbol = report["snapshot_symbol_id"].as_str().unwrap();
    let declaration = &report["declaration"];
    let file = declaration["path"].as_str().unwrap();
    let position = declaration["start"].as_u64().unwrap();
    assert_eq!(file, "util.wang");
    assert_eq!(position, 3);
    let digest = |s: &str| s.len() == 64 && s.bytes().all(|b|
        b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    assert!(digest(snapshot) && symbol.strip_prefix("wref1:").is_some_and(digest));
    let preview = |file: &str, position: u64, expected: i32| {
        assert!(matches!(file, "util.wang" | "other.wang"));
        parse(run_refactor(&fixture, &format!(
            "refactor rename . --file {file} --at-byte {position} --to Reload --expect-snapshot {snapshot} --expect-symbol {symbol}",
        )), expected)
    };
    let planned = preview(file, position, 0);
    assert_eq!(planned["plan"]["snapshot_symbol_id"], symbol);
    assert_eq!(planned["plan"]["snapshot_sha256"], snapshot);
    assert_eq!(planned["plan"]["files"].as_array().unwrap().len(), 2);
    assert!(planned["plan"]["files"].as_array().unwrap().iter()
        .any(|file| file["path"] == "util.wang"));
    assert!(!planned["plan"]["files"].as_array().unwrap().iter()
        .any(|file| file["path"] == "other.wang"));

    let refused = preview("other.wang", 3, 1);
    assert_eq!(refused["diagnostics"][0]["code"], "E_REFACTOR_SYMBOL_MISMATCH");
    assert!(refused["plan"].is_null());
    assert!(!refused.to_string().contains(symbol));

    let missing_snapshot = run_refactor(&fixture, &format!(
        "refactor rename . --file util.wang --at-byte 3 --to Reload --expect-symbol {symbol}",
    ));
    assert!(missing_snapshot.issues.is_empty());
    assert_eq!(missing_snapshot.status.and_then(|status| status.code()), Some(2));
    assert!(missing_snapshot.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing_snapshot.stderr).contains("--expect-snapshot"));

    // Keep the declaration at the same offset; even so the old report cannot
    // authorize a plan for the modified checked snapshot.
    let changed = format!("{OTHER}// changed snapshot\r\n");
    fs::write(fixture.0.join("other.wang"), &changed).unwrap();
    let stale = preview(file, position, 1);
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
    assert!(stale["plan"].is_null());
    assert!(!stale.to_string().contains(symbol));
    for (file, source) in original {
        let expected = if file == "other.wang" { changed.as_bytes() } else { source.as_bytes() };
        assert_eq!(fs::read(fixture.0.join(file)).unwrap(), expected);
    }
    assert!(!fixture.0.join("wang.lock").exists());
}

#[test]
fn checked_rename_patch_hands_off_exact_bytes_without_touching_sources() {
    const SOURCE: &str = concat!(
        "// é🌱 Paint stays\r\n", "fn paint() -> int32 { return 7; }\r\n",
        "\r\n", "fn main() { Io.Println(paint()); }\r\n",
    );
    let fixture = Fixture(support::exclusive_temp_dir("checked-refactor-patch"));
    fs::write(fixture.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(fixture.0.join("main.wang"), SOURCE).unwrap();
    let pos = SOURCE.find("fn paint").unwrap() + 3;
    let preview = parse(run(&fixture, "main.wang", pos, "draw", None), 0);
    let pin = preview["plan"]["snapshot_sha256"].as_str().unwrap();
    let handed_off = run_rename(&fixture, "rename-patch", "main.wang", pos, "draw", Some(pin));
    assert!(handed_off.issues.is_empty());
    assert_eq!(handed_off.status.and_then(|status| status.code()), Some(0));
    assert!(handed_off.stderr.is_empty());
    assert_eq!(handed_off.stdout, concat!(
        "diff --git a/main.wang b/main.wang\n--- a/main.wang\n+++ b/main.wang\n",
        "@@ -1,4 +1,4 @@\n // é🌱 Paint stays\r\n",
        "-fn paint() -> int32 { return 7; }\r\n+fn draw() -> int32 { return 7; }\r\n \r\n",
        "-fn main() { Io.Println(paint()); }\r\n+fn main() { Io.Println(draw()); }\r\n",
    ).as_bytes());
    assert_eq!(fs::read(fixture.0.join("main.wang")).unwrap(), SOURCE.as_bytes());

    let changed = format!("{SOURCE}// stale\r\n");
    fs::write(fixture.0.join("main.wang"), &changed).unwrap();
    let prior_plan = preview["plan"]["plan_sha256"].as_str().unwrap();
    let stale = run_rename_checked(&fixture, "rename-patch", "main.wang", pos, "draw",
        Some(pin), Some(prior_plan), false);
    assert!(stale.issues.is_empty());
    assert_eq!(stale.status.and_then(|status| status.code()), Some(1));
    assert!(stale.stdout.is_empty());
    assert!(stale.stderr.starts_with(b"E_REFACTOR_STALE:"));
    assert_eq!(fs::read(fixture.0.join("main.wang")).unwrap(), changed.as_bytes());

    // The imported file's name sorts before the entry file, independent of
    // load order. The other file deliberately defines the same name.
    let main = MAIN.replacen("util.wang", "a_util.wang", 1);
    let original = [("wang.toml", MANIFEST), ("main.wang", main.as_str()), ("a_util.wang", UTIL), ("other.wang", OTHER)];
    for (path, source) in original {
        fs::write(fixture.0.join(path), source).unwrap();
    }
    let pos = main.find("logic.Refresh").unwrap() + "logic.".len();
    let preview = parse(run(&fixture, "main.wang", pos, "Reload", None), 0);
    let pin = preview["plan"]["snapshot_sha256"].as_str().unwrap();

    let refused = run_rename(&fixture, "rename-patch", "main.wang", pos, "Reload", Some(pin));
    assert!(refused.issues.is_empty());
    assert_eq!(refused.status.and_then(|status| status.code()), Some(1));
    assert!(refused.stdout.is_empty());
    assert!(refused.stderr.starts_with(b"E_REFACTOR_PATCH_HANDOFF:"));

    let symbol_id = preview["plan"]["snapshot_symbol_id"].as_str().unwrap();
    assert_eq!(symbol_id.strip_prefix("wref1:").unwrap().len(), 64);
    let plan_pin = preview["plan"]["plan_sha256"].as_str().unwrap();
    assert_eq!(plan_pin.len(), 64);
    let usages = parse(run_refactor(&fixture,
        "refactor find-usages . --file a_util.wang --at-byte 3"), 0);
    assert_eq!(usages["format"], "wang-refactor-usages/1");
    assert_eq!(usages["report"]["snapshot_sha256"].as_str(), Some(pin));
    assert_eq!(usages["report"]["snapshot_symbol_id"].as_str(), Some(symbol_id));
    assert_eq!(usages["report"]["declaration"]["path"], "a_util.wang");

    // Identical display names in two owners share this snapshot, not an identity.
    let other = parse(run(&fixture, "other.wang", 3, "Reload", Some(pin)), 0);
    assert_eq!(other["plan"]["snapshot_sha256"].as_str(), Some(pin));
    assert_ne!(other["plan"]["snapshot_symbol_id"].as_str().unwrap(), symbol_id);
    assert_ne!(other["plan"]["plan_sha256"].as_str().unwrap(), plan_pin);
    for (file, at, replacement) in [("other.wang", 3, "Reload"), ("main.wang", pos, "Rerender")] {
        let mismatch = run_rename_checked(&fixture, "rename-patch", file, at, replacement,
            Some(pin), Some(plan_pin), true);
        assert!(mismatch.issues.is_empty());
        assert_eq!(mismatch.status.and_then(|status| status.code()), Some(1));
        assert!(mismatch.stdout.is_empty());
        assert!(mismatch.stderr.starts_with(b"E_REFACTOR_PLAN_MISMATCH:"));
    }

    // The same checked change can be pinned from its declaration rather
    // than the alias call used to construct the preview.
    let multi = run_rename_checked(&fixture, "rename-patch", "a_util.wang", 3, "Reload",
        Some(pin), Some(plan_pin), true);
    assert!(multi.issues.is_empty());
    assert_eq!(multi.status.and_then(|status| status.code()), Some(0));
    assert!(multi.stderr.is_empty());
    assert_eq!(multi.stdout, concat!(
        "diff --git a/a_util.wang b/a_util.wang\n--- a/a_util.wang\n+++ b/a_util.wang\n",
        "@@ -1,2 +1,2 @@\n",
        "-fn Refresh() -> int32 { return 7; }\r\n-fn again() -> int32 { return Refresh(); }\r\n",
        "+fn Reload() -> int32 { return 7; }\r\n+fn again() -> int32 { return Reload(); }\r\n",
        "diff --git a/main.wang b/main.wang\n--- a/main.wang\n+++ b/main.wang\n",
        "@@ -1,4 +1,4 @@\n import \"a_util.wang\" as logic;\r\n import \"other.wang\" as other;\r\n",
        " // 🌱 Refresh is not a use\r\n",
        "-fn main() { let label = \"é🌱 Refresh\"; Io.Println(logic.Refresh() + other.Refresh()); }\r\n",
        "+fn main() { let label = \"é🌱 Refresh\"; Io.Println(logic.Reload() + other.Refresh()); }\r\n",
    ).as_bytes());
    for (path, source) in original {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), source.as_bytes());
    }

    // The second changed file still checks and receives a fresh preview. Its
    // missing final CRLF makes the patch unsupported, not stale; no bytes
    // from the first already rendered file may reach stdout.
    let no_final_crlf = main.strip_suffix("\r\n").unwrap();
    fs::write(fixture.0.join("main.wang"), no_final_crlf).unwrap();
    let fresh = parse(run(&fixture, "main.wang", pos, "Reload", None), 0);
    let fresh_pin = fresh["plan"]["snapshot_sha256"].as_str().unwrap();
    assert_ne!(fresh_pin, pin);
    assert_eq!(fresh["plan"]["files"].as_array().unwrap().len(), 2);
    let late = run_rename_mode(&fixture, "rename-patch", "main.wang", pos, "Reload", Some(fresh_pin), true);
    assert!(late.issues.is_empty());
    assert_eq!(late.status.and_then(|status| status.code()), Some(1));
    assert!(late.stdout.is_empty());
    assert!(late.stderr.starts_with(b"E_REFACTOR_PATCH_HANDOFF:"));
    for (path, source) in original {
        let expected = if path == "main.wang" { no_final_crlf } else { source };
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), expected.as_bytes());
    }
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 4);
}
