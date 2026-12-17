//! Exercise the installed command shape, not only the parser.
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "wang-script-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Sandbox(dir)
    }
    fn put(&self, path: &str, source: &str) {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, source).unwrap();
    }
    fn cli(&self, args: &[&str], stdin: &str, code: i32) -> (String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Drain stdout while feeding longer pipelines, including on Windows.
        let mut writer = child.stdin.take().unwrap();
        let data = stdin.to_owned();
        let send = std::thread::spawn(move || writer.write_all(data.as_bytes()));
        let result = child.wait_with_output().unwrap();
        let sent = send.join().unwrap();
        if code == 0 {
            sent.unwrap();
        }
        let stdout = String::from_utf8(result.stdout)
            .unwrap()
            .replace("\r\n", "\n");
        let stderr = String::from_utf8(result.stderr)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(
            result.status.code(),
            Some(code),
            "{args:?}\n{stdout}\n{stderr}"
        );
        (stdout, stderr)
    }
    fn script(&self, args: &[&str], stdin: &str, code: i32) -> (String, String) {
        let mut command = vec!["script"];
        command.extend_from_slice(args);
        self.cli(&command, stdin, code)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

macro_rules! eval {
    ($name:ident,$src:expr,$out:expr) => {
        #[test]
        fn $name() {
            let s = Sandbox::new();
            let (stdout, stderr) = s.script(&["-e", $src], "", 0);
            assert_eq!(stdout, $out);
            assert!(stderr.is_empty(), "{stderr}");
            assert_eq!(fs::read_dir(&s.0).unwrap().count(), 0);
        }
    };
}

eval!(empty, "", "");
eval!(only_comments, "// fn main() { }\n/* no output */", "");
eval!(arithmetic, "6 * 7", "42\n");
eval!(negative, "-3 + 1", "-2\n");
eval!(float, "1.25 * 2.0", "2.5\n");
eval!(boolean, "!false", "true\n");
eval!(array, "[1, 2, 3]", "[1, 2, 3]\n");
eval!(unicode, "\"你好 🐾\"", "你好 🐾\n");
eval!(suppressed, "1 + 2; // quiet", "");
eval!(void_not_echoed, "Io.Println(\"hello\")", "hello\n");
eval!(interpolation, "let a = 4\nlet b = 2\n\"{a}{b}\"", "42\n");
eval!(multiline, "let n = (2 +\n 5) * 6\nn // comment", "42\n");
eval!(
    raw_string,
    "r#\"fn main() {}; // }\"#",
    "fn main() {}; // }\n"
);
eval!(condition, "if (true) { Io.Println(42) }", "42\n");
eval!(
    loop_local,
    "var n = 0\nwhile (n < 3) {\n n += 1\n}\nn",
    "3\n"
);
eval!(empty_return, "Io.Println(1)\nreturn\nIo.Println(2)", "1\n");
eval!(
    helper,
    "fn twice(x: int) -> int { return x * 2; }\ntwice(21)",
    "42\n"
);
eval!(
    any_result,
    "fn compute() -> any { return 7 * 6; }\ncompute()",
    "42\n"
);
eval!(
    explicit_global,
    "let x = 42; fn main() { Io.Println(x); }",
    "42\n"
);
eval!(class_method,"class Cell { x: int; fn get() -> int { return self.x; } }\nlet c = new Cell { x: 42 }\nc.get()","42\n");
eval!(
    import_datetime,
    "import datetime\ndatetime.is_leap_year(2000)",
    "true\n"
);
eval!(
    import_cron,
    "import cron; cron.matches(\"* * * * *\", 0)",
    "true\n"
);
eval!(
    import_cli,
    "import cli; cli.red(\"message\").Contains(\"message\")",
    "true\n"
);
eval!(import_os, "import os; os.args().Len()", "0\n");
eval!(
    import_stopwatch,
    "import stopwatch; stopwatch.create().is_running()",
    "false\n"
);
eval!(
    import_sync,
    "import sync; let v = sync.atomic_i64(42); v.load(\"seq_cst\")",
    "42\n"
);
eval!(
    import_server,
    "import server; server.unpack_i64(server.pack_i64(-9, 20))",
    "-9\n"
);

#[test]
fn files_args_and_relative_imports() {
    let s = Sandbox::new();
    s.put(
        "tools/math.wang",
        "pub fn double(n: int) -> int { return n * 2; }",
    );
    s.put("tools/有 空格.script.wang","\u{feff}#!/usr/bin/env -S wang script\r\nimport \"math.wang\" as m\r\nlet n = m.double(21)\r\nIo.Println(args[0])\r\nIo.Println(Os.Args()[1])\r\nn");
    for prefix in [vec![], vec!["-f"], vec!["--file"]] {
        let mut args = prefix;
        args.extend(["tools/有 空格.script.wang", "--", "a b", "--flag"]);
        assert_eq!(s.script(&args, "", 0).0, "a b\n--flag\n42\n");
    }
}

#[test]
fn stdin_source_and_inline_base() {
    let s = Sandbox::new();
    s.put("helper.wang", "pub fn name() -> string { return \"ok\"; }");
    let source = "import \"helper.wang\"\nhelper.name()";
    for args in [vec![], vec!["-"]] {
        assert_eq!(s.script(&args, source, 0).0, "ok\n");
    }
    assert_eq!(s.script(&["-c", source], "", 0).0, "ok\n");
    assert_eq!(
        s.script(&["--eval", "Io.ReadLine()"], "test\n", 0).0,
        "test\n"
    );
}

#[test]
fn explicit_main_keeps_args_and_status() {
    let s = Sandbox::new();
    let program = "fn main(argv: [string]) -> int { Io.Println(argv[0]); return 6; }";
    assert_eq!(s.script(&["-e", program, "--", "arg"], "", 6).0, "arg\n");
    s.script(&["-e", "if (true) { return 23 }"], "", 23);
}

#[test]
fn check_never_runs_side_effects() {
    let s = Sandbox::new();
    let program = "import fs\nfs.write_text(\"data.txt\", \"ok\")";
    assert!(s.script(&["-e", program, "--check"], "", 0).0.is_empty());
    assert!(!s.0.join("data.txt").exists());
    s.script(&["-e", program], "", 0);
    assert_eq!(
        s.script(&["-e", "import io; io.read_all(\"data.txt\")"], "", 0)
            .0,
        "ok\n"
    );
    s.script(&["-e", "missing", "--check"], "", 1);
}

#[test]
fn check_skips_global_initializers() {
    let s = Sandbox::new();
    let program = "let bad = 4 / 0; fn main() { Io.Println(bad); }";
    s.script(&["--check", "-e", program], "", 0);
    s.script(&["-e", program], "", 1);
}

#[test]
fn line_records_are_fresh_and_numbered() {
    let s = Sandbox::new();
    let program = "var n = 0\nn += 1\n\"{lineNo}:{line}:{n}\"";
    assert_eq!(
        s.script(&["-e", program, "--each"], "  a \r\n\n汉字", 0).0,
        "1:  a :1\n2::1\n3:汉字:1\n"
    );
    assert_eq!(s.script(&["-e", program, "--each"], "", 0).0, "");
}

#[test]
fn streamed_file_stops_at_first_nonzero_exit() {
    let s = Sandbox::new();
    s.put(
        "filter.script.wang",
        "if (line == args[0]) { return 7 }\nIo.Println(line)",
    );
    assert_eq!(
        s.script(
            &["--each", "filter.script.wang", "--", "stop"],
            "a\nstop\nb\n",
            7
        )
        .0,
        "a\n"
    );
}

#[test]
fn long_pipeline_is_ordered() {
    let s = Sandbox::new();
    let expected = (1..=10000).map(|i| format!("{i}:x\n")).collect::<String>();
    assert_eq!(
        s.script(
            &["--each", "-e", "\"{lineNo}:{line}\""],
            &"x\n".repeat(10000),
            0
        )
        .0,
        expected
    );
}

#[test]
fn rejects_ambiguous_sources_and_each_main() {
    let s = Sandbox::new();
    for args in [
        vec!["-e", "1", "test.wang"],
        vec!["-e", "1", "-f", "test.wang"],
        vec!["test.wang", "-f", "second.wang"],
    ] {
        s.script(&args, "", 2);
    }
    for args in [
        vec!["--each", "-"],
        vec!["--each", "-e", "fn main() {}"],
        vec!["missing.wang"],
        vec!["."],
    ] {
        s.script(&args, "", 1);
    }
}

#[test]
fn malformed_sources_and_imports_stay_strict() {
    let s = Sandbox::new();
    s.put("not_module.wang", "Io.Println(1)");
    for source in [
        "import \"not_module.wang\"",
        "let x = 1 let y = 2",
        "return \"no\"",
        "fn main() {} Io.Println(1)",
        "let x = ;",
        "fn f() { Io.Println(1) }\nf()",
        "extern \"bad\" { ??? }",
    ] {
        s.script(&["-e", source], "", 1);
    }
    s.cli(&["check", "not_module.wang"], "", 1);
    s.cli(&["run", "not_module.wang"], "", 1);
}

#[test]
fn json_diagnostics_have_source_positions() {
    let s = Sandbox::new();
    s.put(
        "input.script.wang",
        "#!/usr/bin/env -S wang script\nlet n = 1\nmissing + n",
    );
    for (args, line) in [
        (vec!["input.script.wang"], 3),
        (vec!["-e", "let n = 0\n4 / n"], 2),
        (vec!["-e", "let x =\n;"], 2),
    ] {
        let mut args = args;
        args.extend(["--error-format", "json"]);
        let (out, err) = s.script(&args, "", 1);
        assert!(out.is_empty());
        let diagnostics: Vec<serde_json::Value> = err
            .lines()
            .map(|x| serde_json::from_str(x).unwrap())
            .collect();
        assert_eq!(diagnostics[0]["line"], line, "{err}");
        assert!(diagnostics[0]["column"].as_u64().unwrap() > 0);
    }
}

#[test]
fn profile_and_manifest_apply_to_all_inputs() {
    let s = Sandbox::new();
    s.put("wang.toml","[package]\nname=\"demo\"\nversion=\"1.0.0\"\n[modules]\nallow=[\"Io\"]\n[modules.profiles.locked]\nallow=[\"Math\"]\n");
    let src = "Io.Println(1)";
    s.put("sub/run.script.wang", src);
    for mut args in [vec!["-e", src], vec!["sub/run.script.wang"], vec!["-"]] {
        let data = if args[0] == "-" { src } else { "" };
        assert_eq!(s.script(&args, data, 0).0, "1\n");
        args.extend(["--profile", "locked", "--error-format", "json"]);
        assert!(s.script(&args, data, 1).1.contains("E_MODULE_DENIED"));
    }
    s.script(&["-e", "1", "--profile", "absent"], "", 1);
    s.put("wang.toml", "[broken");
    s.script(&["-e", src], "", 1);
}

#[test]
fn record_diagnostic_does_not_swallow_previous_output() {
    let s = Sandbox::new();
    let (stdout, stderr) = s.script(
        &[
            "--each",
            "-e",
            "42 / line.ToInt()",
            "--error-format",
            "json",
        ],
        "2\n0\n3\n",
        1,
    );
    assert_eq!(stdout, "21\n");
    let diagnostic: serde_json::Value = serde_json::from_str(stderr.trim()).unwrap();
    assert!(diagnostic["notes"].to_string().contains("stdin record 2"));
}

#[test]
fn bad_main_signature_rejected_even_when_only_checking() {
    Sandbox::new().script(&["-e", "fn main(n: int) {}", "--check"], "", 1);
}

#[test]
fn pipeline_extracts_typed_json_and_reports_missing_fields() {
    let s = Sandbox::new();
    s.put(
        "field.script.wang",
        include_str!("../../../scripts/json-field.script.wang"),
    );
    let (stdout, stderr) = s.script(
        &["--each", "field.script.wang", "--", "a.b"],
        "{\"a.b\":1}\n\n{\"a.b\":true}\n{\"a.b\":\"abc\"}\n{}\n",
        1,
    );
    assert_eq!(stdout, "1\ntrue\n\"abc\"\n");
    assert!(stderr.contains("record 5: missing field a.b"));
}

#[test]
fn source_report_checks_input_and_counts_file_types() {
    let s = Sandbox::new();
    s.put(
        "report.script.wang",
        include_str!("../../../scripts/wang-source-report.script.wang"),
    );
    s.put("src/a.wang", "fn a() {}");
    s.put("src/tests/a.test.wang", "@Test fn t() {}");
    s.put("src/a.script.wang", "42");
    s.put("src/not.wang.txt", "unrelated");
    s.script(&["report.script.wang"], "", 2);
    s.script(&["report.script.wang", "--", "missing"], "", 1);
    assert_eq!(
        s.script(&["report.script.wang", "--", "src"], "", 0).0,
        "modules=1 scripts=1 tests=1\n"
    );
}

#[test]
fn path_dependencies_follow_the_nearest_project() {
    let s = Sandbox::new();
    s.put("app/wang.toml","[package]\nname=\"scriptapp\"\nversion=\"1.0.0\"\n[dependencies]\nutil={path=\"../util\"}\n");
    s.put(
        "util/wang.toml",
        "[package]\nname=\"util\"\nversion=\"1.0.0\"\nentry=\"src/lib.wang\"\n",
    );
    s.put("util/src/lib.wang", "pub fn value() -> int { return 42; }");
    s.put("app/sub/test.script.wang", "import util\nutil.value()");
    assert_eq!(s.script(&["app/sub/test.script.wang"], "", 0).0, "42\n");
}

#[test]
fn input_preserves_crlf_and_untrusted_text() {
    let s = Sandbox::new();
    let code = "input.Replace(\"\\r\", \"R\").Replace(\"\\n\", \"N\")";
    let text = "你好\r\n\n\"; return 7; //\n";
    assert_eq!(
        s.script(&["--input", "-e", code], text, 0).0,
        "你好RNN\"; return 7; //N\n"
    );
}

#[test]
fn input_file_and_arguments() {
    let s = Sandbox::new();
    s.put(
        "提取 data.script.wang",
        "Json.Order.Get(Json.Order.Parse(input), args[0])",
    );
    let args = ["--input", "提取 data.script.wang", "--", "a.b"];
    assert_eq!(s.script(&args, "{\n \"a.b\": 42\n}", 0).0, "42\n");
}

#[test]
fn input_empty() {
    assert_eq!(
        Sandbox::new()
            .script(&["--input", "-e", "input.Len()"], "", 0)
            .0,
        "0\n"
    );
}

#[test]
fn input_check_only() {
    Sandbox::new().script(
        &["--input", "--check", "-e", "Json.Order.Parse(input)"],
        "",
        0,
    );
}

#[test]
fn input_bad_json_has_location() {
    let (_, err) = Sandbox::new().script(
        &[
            "--input",
            "--error-format",
            "json",
            "-e",
            "Json.Order.Parse(input)",
        ],
        "{",
        1,
    );
    let diag: serde_json::Value = serde_json::from_str(err.trim()).unwrap();
    assert!(diag["message"].as_str().unwrap().contains("invalid json"));
    assert_eq!(diag["line"], 1);
}

#[test]
fn input_conflicting_sources() {
    let s = Sandbox::new();
    s.script(&["--input", "-"], "", 1);
    s.script(&["--input"], "", 1);
    s.script(&["--input", "--each", "-e", "input"], "", 2);
    s.script(&["--input", "-e", "fn main() {}"], "", 1);
}

#[test]
fn input_not_in_ordinary_scope() {
    Sandbox::new().script(&["-e", "input"], "", 1);
}

#[test]
fn format_is_script_aware_and_idempotent() {
    let s = Sandbox::new();
    s.put("a.script.wang", "if (true) {\nIo.Println(1)\n}\n");
    s.cli(&["format", "a.script.wang", "--check"], "", 1);
    s.cli(&["format", "a.script.wang"], "", 0);
    s.cli(&["format", "a.script.wang", "--check"], "", 0);
    assert_eq!(s.script(&["a.script.wang"], "", 0).0, "1\n");
    s.put("a.script.wang", "let = ?");
    s.cli(&["format", "a.script.wang"], "", 1);
}
