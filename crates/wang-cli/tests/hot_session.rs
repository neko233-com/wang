//! These cases exercise the shipped framing and same checked VM in-process.
//! The Windows release gate separately feeds these fixtures to the real CLI.
#[allow(dead_code)]
#[path = "../src/hot_session.rs"]
mod worker;

use std::io::Cursor;

use serde_json::{json, Value};

const FORMAT: &str = "wang-hot-session/1";
const ENTRY: &str = "wsym1:ac724da5873eb93e261b1f5f68c96c77d8ed15d0f71d9675af4d025f7b95d627";
const ELIGIBILITY: &str = "wsym1:fdbf436e917e4928782f80c363fbe9db673ad31be6694c441ce1e6cbd988ba6c";
const CLEAR: &str = "wsym1:1201ec6fadae3ba6e713dc83fc48390cf66d470339fa9a2b5d57fe68aa2df8fa";
const MANIFEST: &str = include_str!("support/hot_preview/manifest.toml");
const BEFORE: &str = include_str!("support/hot_preview/entry-before.wang.txt");
const AFTER: &str = include_str!("support/hot_preview/entry-after.wang.txt");
const WORKER_BEFORE: &str = include_str!("support/hot_preview/worker-before.wang.txt");
const WORKER_AFTER: &str = include_str!("support/hot_preview/worker-after.wang.txt");
const BIAS: &str = include_str!("support/hot_preview/bias.wang.txt");

fn snapshot(entry: &str, worker: &str) -> Value {
    json!({"manifest":MANIFEST, "files":[
        {"name":"src/main.wang", "source":entry},
        {"name":"src/worker.wang", "source":worker},
        {"name":"src/bias.wang", "source":BIAS},
    ]})
}

fn frame(op: &str, mut value: Value) -> Value {
    value["format"] = json!(FORMAT);
    value["op"] = json!(op);
    value
}

fn score(n: &str, bonus: bool) -> Value {
    frame("call", json!({"symbol":ENTRY, "args":[integer(n), {"kind":"bool", "value":bonus}]}))
}

fn integer(n: &str) -> Value {
    json!({"kind":"i64", "value":n})
}

fn decode(out: &[u8]) -> Vec<Value> {
    assert_eq!(out.last(), Some(&b'\n'));
    std::str::from_utf8(out).unwrap().lines().map(|line| {
        let value: Value = serde_json::from_str(line).unwrap();
        assert_eq!(value["format"], FORMAT);
        value
    }).collect()
}

fn exchange(frames: &[Value], crlf: bool) -> Vec<Value> {
    let mut input = String::new();
    for frame in frames {
        input.push_str(&frame.to_string());
        input.push_str(if crlf { "\r\n" } else { "\n" });
    }
    let mut stdout = Vec::new();
    assert_eq!(worker::serve(input.as_bytes(), &mut stdout).unwrap(), 0);
    let rows = decode(&stdout);
    assert_eq!(rows.len(), frames.len());
    for (req, reply) in frames.iter().zip(&rows) {
        assert_eq!(reply["op"], req["op"]);
    }
    rows
}

fn denied(response: &Value, code: &str) {
    assert_eq!(response["ok"], false, "{response}");
    let diagnostics = response["diagnostics"].as_array();
    assert!(response["code"] == code || diagnostics.is_some_and(
        |rows| rows.iter().any(|d| d["code"] == code)), "{response}");
    assert!(response.get("value").is_none(), "{response}");
}

#[test]
fn checks_publishes_and_calls_the_same_symbol_with_latest_live_state() {
    let v2 = snapshot(AFTER, WORKER_AFTER);
    let incompatible = AFTER.replace(
        "pub fn eligible(score: int64) -> bool { return score > 10; }",
        "pub fn eligible(score: int64) -> int64 { return score; }",
    );
    assert_ne!(incompatible, AFTER);
    let reply = exchange(&[
        frame("open", json!({"snapshot":snapshot(BEFORE, WORKER_BEFORE)})),
        score("1", false),
        frame("prepare", json!({"snapshot":v2.clone()})),
        frame("prepare", json!({"snapshot":v2.clone()})),
        score("2", true),
        frame("commit", json!({"ticket":2})),
        frame("commit", json!({"ticket":1})),
        score("2", true),
        frame("commit", json!({"ticket":1})),
        score("+1", false),
        frame("prepare", json!({"snapshot":snapshot(&incompatible, WORKER_AFTER)})),
        frame("prepare", json!({"snapshot":v2})),
        frame("discard", json!({"ticket":2})),
        frame("commit", json!({"ticket":2})),
        score("1", false),
        frame("call", json!({"symbol":ELIGIBILITY, "args":[integer("28")]})),
        frame("call", json!({"symbol":CLEAR,"args":[{"kind":"bool","value":true}]})),
        score("1", false),
        frame("quit", json!({})),
    ], true);
    assert!(reply[0]["symbols"].as_array().unwrap().contains(&json!(ENTRY)));
    assert_eq!(reply[0]["symbols"].as_array().unwrap().len(), 3);
    assert_eq!(reply[0]["generation"]["number"], 1);
    assert_eq!(reply[0]["generation"]["revision"].as_str().unwrap().len(), 64);
    assert_eq!(reply[1]["value"], integer("11"));
    assert_eq!(reply[2], json!({"format":FORMAT, "op":"prepare", "ok":true, "ticket":1}));
    denied(&reply[3], "E_HOT_SESSION_PENDING");
    assert_eq!(reply[4]["value"], integer("16"));
    assert_eq!(reply[4]["generation"], reply[0]["generation"]);
    denied(&reply[5], "E_HOT_SESSION_TICKET");
    assert_eq!(reply[6]["symbols"], reply[0]["symbols"]);
    assert_eq!(reply[6]["generation"]["number"], 2);
    assert_ne!(reply[6]["generation"]["revision"], reply[0]["generation"]["revision"]);
    assert_eq!(reply[7]["value"], integer("26"));
    denied(&reply[8], "E_HOT_SESSION_TICKET");
    denied(&reply[9], "E_SESSION_ARGUMENT");
    denied(&reply[10], "E_SESSION_EXPORT");
    assert_eq!(reply[11]["ticket"], 2);
    assert_eq!(reply[12]["ok"], true);
    denied(&reply[13], "E_HOT_SESSION_TICKET");
    assert_eq!(reply[14]["value"], integer("28"));
    assert_eq!(reply[14]["generation"], reply[6]["generation"]);
    assert_eq!(reply[15]["value"], json!({"kind":"bool", "value":true}));
    assert_eq!(reply[16]["ok"], true);
    assert!(reply[16]["value"].is_null());
    assert_eq!(reply[17]["value"], integer("2"));
}

#[test]
fn only_exact_checked_scalar_channels_reach_calls() {
    let text = r#"
@WangSymbol(id = "entrypoint")
pub fn echo(value: int64, enabled: bool) -> int64 {
    if (enabled) { return value; }
    return 0;
}
"#;
    let snap = json!({"manifest":MANIFEST, "files":[{"name":"src/main.wang","source":text}]});
    let rows = exchange(&[
        score("1", true),
        frame("open", json!({"snapshot":snap.clone()})),
        frame("open", json!({"snapshot":snap})),
        score("9223372036854775807", true),
        score("-9223372036854775808", true),
        score("9223372036854775808", true),
        frame("call", json!({"symbol":ENTRY,"args":[{"kind":"i32","value":"7"},{"kind":"bool","value":true}]})),
        frame("call", json!({"symbol":ENTRY,"args":[{"kind":"i64","value":7},{"kind":"bool","value":true}]})),
        frame("call", json!({"symbol":"echo","args":[integer("7"),{"kind":"bool","value":true}]})),
        score("2", false),
    ], false); // Clean EOF, not just an explicit quit.
    denied(&rows[0], "E_HOT_SESSION_NOT_OPEN");
    assert_eq!(rows[1]["ok"], true, "{}", rows[1]);
    denied(&rows[2], "E_HOT_SESSION_ALREADY_OPEN");
    assert_eq!(rows[3]["value"], integer("9223372036854775807"));
    assert_eq!(rows[4]["value"], integer("-9223372036854775808"));
    for row in &rows[5..8] {
        denied(row, "E_SESSION_ARGUMENT");
    }
    denied(&rows[8], "E_SESSION_EXPORT");
    assert_eq!(rows[9]["value"], integer("0"));
}

#[test]
fn closed_checked_graph_rejects_capability_spawn_dynamic_method_and_virtual_escape() {
    let extras = [
        ("fn uncalled() { Io.Println(\"not a protocol reply\"); }", "E_MODULE_DENIED"),
        ("fn scalar_helper() {} fn uncalled() { if (false) { wang func scalar_helper(); } }",
            "E_SESSION_WORKER_SHAPE"),
        ("fn uncalled() -> bool { return \"preview\".StartsWith(\"pre\"); }", "E_SESSION_WORKER_SHAPE"),
    ];
    let mut frames = vec![frame("open", json!({"snapshot":snapshot(BEFORE, WORKER_BEFORE)}))];
    frames.extend(extras.iter().map(|(extra, _)| frame("prepare", json!({
        "snapshot":snapshot(&format!("{BEFORE}\n{extra}"), WORKER_BEFORE)
    }))));
    let mut path = snapshot(BEFORE, WORKER_BEFORE);
    path["files"][0]["name"] = json!("../outside.wang");
    frames.push(frame("prepare", json!({"snapshot":path})));
    frames.push(score("1", false));
    let rows = exchange(&frames, false);
    for (reply, (_, code)) in rows[1..4].iter().zip(extras) {
        denied(reply, code);
        assert!(reply.get("ticket").is_none());
    }
    denied(&rows[4], "E_SESSION_SNAPSHOT");
    assert_eq!(rows[5]["generation"], rows[0]["generation"]);
    assert_eq!(rows[5]["value"], integer("11"));
}

#[test]
fn malformed_or_oversized_frames_stop_before_any_following_frame() {
    let control = format!("{}\n", frame("quit", json!({})));
    for (input, code) in [
        (format!("[]\n{control}"), "E_HOT_SESSION_FRAME"),
        (format!("{{\"format\":\"{FORMAT}\",\"op\":\"open\",\"snapshot\":[\"\",[]]}}\n{control}"), "E_HOT_SESSION_FRAME"),
        (format!("{{\"format\":\"{FORMAT}\",\"op\":\"quit\",\"extra\":true}}\n{control}"), "E_HOT_SESSION_FRAME"),
        (format!("{{\"format\":\"{FORMAT}\",\"format\":\"{FORMAT}\",\"op\":\"quit\"}}\n{control}"), "E_HOT_SESSION_FRAME"),
        (format!("{{\"format\":\"wang-hot-session/2\",\"op\":\"quit\"}}\n{control}"), "E_HOT_SESSION_VERSION"),
        (control.trim_end_matches('\n').into(), "E_HOT_SESSION_FRAME"),
    ] {
        let mut output = Vec::new();
        assert_eq!(worker::serve(input.as_bytes(), &mut output).unwrap(), 2);
        assert_eq!(decode(&output), [json!({"format":FORMAT,"ok":false,"code":code})]);
    }

    const CAP: usize = 1024 * 1024;
    let input = format!("{}\n{control}", " ".repeat(CAP));
    let mut cursor = Cursor::new(input.as_bytes());
    let mut output = Vec::new();
    assert_eq!(worker::serve(&mut cursor, &mut output).unwrap(), 2);
    assert_eq!(cursor.position(), CAP as u64);
    assert_eq!(decode(&output), [json!({"format":FORMAT,"ok":false,"code":"E_HOT_SESSION_FRAME"})]);

    let valid = format!("{}{control}", " ".repeat(CAP - control.len()));
    output.clear();
    assert_eq!(worker::serve(valid.as_bytes(), &mut output).unwrap(), 0);
    assert_eq!(decode(&output), [json!({"format":FORMAT,"ok":true,"op":"quit"})]);
}

#[test]
fn refuses_one_extra_frame_without_dispatching_it() {
    let request = format!("{}\n", score("1", false));
    let quit = format!("{}\n", frame("quit", json!({})));
    let input = format!("{}{quit}", request.repeat(128));
    let mut output = Vec::new();
    assert_eq!(worker::serve(input.as_bytes(), &mut output).unwrap(), 2);
    let replies = decode(&output);
    assert_eq!(replies.len(), 129);
    for one in &replies[..128] { denied(one, "E_HOT_SESSION_NOT_OPEN"); }
    assert_eq!(replies[128], json!({"format":FORMAT,"ok":false,"code":"E_HOT_SESSION_LIMIT"}));
}