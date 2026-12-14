use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Case {
    root: PathBuf,
    names: Vec<&'static str>,
}

impl Case {
    fn new(files: &[(&'static str, &str)]) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("wang-f5-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for (file, source) in files {
            fs::write(root.join(file), source).unwrap();
        }
        Self {
            root,
            names: files.iter().map(|(name, _)| *name).collect(),
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap()
    }

    fn rejected_query(&self, args: &[&str]) -> Output {
        let out = self.run(args);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        out
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        for name in &self.names {
            let _ = fs::remove_file(self.root.join(name));
        }
        let _ = fs::remove_dir(&self.root);
    }
}

#[test]
fn query_orders_modules_and_locations_and_uses_original_utf8_bytes() {
    // CRLF, a two-byte scalar and a four-byte non-BMP scalar make the
    // distinction between byte offset, character column and UTF-16 visible.
    let main = concat!(
        "import \"z.wang\" as z;\r\nimport \"a.wang\" as a;\r\n",
        "fn zebra() { let label = \"é🌱\"; let broken: bool = 17; }\r\n",
        "fn alpha() { let broken: bool = 49; }\r\n",
    );
    let alpha = "fn hidden() { let broken: bool = 23; }\n";
    let zulu = "fn hidden() { let broken: bool = 65; }\n";
    let fixture = Case::new(&[("main.wang", main), ("z.wang", zulu), ("a.wang", alpha)]);
    let args = ["check", "main.wang", "--json"];
    let out = fixture.rejected_query(&args);
    assert_eq!(out.stdout, fixture.rejected_query(&args).stdout);
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["format"], "wang-check/1");
    assert_eq!(doc["ok"], false);
    let diagnostics = doc["diagnostics"].as_array().unwrap();
    let expected = [
        ("a.wang", alpha, "23", 1),
        ("main.wang", main, "17", 3),
        ("main.wang", main, "49", 4),
        ("z.wang", zulu, "65", 1),
    ];
    assert_eq!(diagnostics.len(), expected.len());
    for (diagnostic, (file, source, token, line)) in diagnostics.iter().zip(expected) {
        let reported_file = Path::new(diagnostic["file"].as_str().unwrap());
        assert_eq!(reported_file.file_name().unwrap(), file);
        assert_eq!(diagnostic["line"], line);
        let start = source.find(token).unwrap();
        assert_eq!(
            diagnostic["span"],
            json!({"start": start, "end": start + token.len()})
        );
        let span = &diagnostic["span"];
        let a = span["start"].as_u64().unwrap() as usize;
        let b = span["end"].as_u64().unwrap() as usize;
        assert_eq!(&source[a..b], token);
    }
    let unicode = &diagnostics[1];
    let prefix = &main[..main.find("17").unwrap()];
    let columns = prefix.rsplit_once('\n').unwrap().1.chars().count() + 1;
    assert_eq!(unicode["column"], columns);
}

#[test]
fn unlocated_errors_have_null_span_and_legacy_jsonl_is_unchanged() {
    let fixture = Case::new(&[("main.wang", "fn main() { let bad: bool = 42; }")]);
    let absent = fixture.rejected_query(&["check", "missing.wang", "--json"]);
    let absent: Value = serde_json::from_slice(&absent.stdout).unwrap();
    let unknown = &absent["diagnostics"][0];
    assert_eq!(unknown["file"], Value::Null);
    assert_eq!(unknown["line"], Value::Null);
    assert_eq!(unknown.get("span"), Some(&Value::Null));

    let legacy = fixture.run(&["check", "main.wang", "--error-format", "json"]);
    assert_eq!(legacy.status.code(), Some(1), "{legacy:?}");
    assert!(legacy.stdout.is_empty(), "{legacy:?}");
    let stderr = String::from_utf8(legacy.stderr).unwrap();
    let row: Value =
        serde_json::from_str(stderr.lines().find(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(row["line"], 1);
    assert!(row.get("span").is_none(), "{row:?}");
    assert!(row.get("format").is_none(), "{row:?}");
}
