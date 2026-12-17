#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::{fs, path::{Path, PathBuf}, time::Duration};
use windows_job::{Capture, Image};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

impl Fixture {
    fn call(&self, tail: &str) -> Capture {
        self.run(Path::new(env!("CARGO_BIN_EXE_wang")), tail)
    }

    fn run(&self, executable: &Path, tail: &str) -> Capture {
        let mut child = Image::new(executable);
        child.cwd = Some(&self.0);
        child.tail = tail;
        let result = child.capture_native_test(Duration::from_secs(25)).expect("owned Wang process");
        assert!(result.issues.is_empty(), "{tail}: {:?}", result.issues);
        result
    }
}

#[test]
fn explicit_bytemsg233_generator_and_wire_vectors() {
    run_vectors(false);
}

#[test]
fn win64_native_bytemsg233_generated_wire_vectors() {
    run_vectors(true);
}

fn run_vectors(native: bool) {
    let fixture = Fixture(support::exclusive_temp_dir("bytemsg233"));
    let schema = fixture.0.join("move.bmsg.json");
    fs::write(&schema, r#"{
      "schema":"bymsg/v1","package":"demo","protocolVersion":7,
      "PlayerMove":{"packetId":9,"Delta":"int32","Moving":{"type":"bool","tag":1},"Tick":"uint32","Name":"string","Blob":"bytes"}
    }"#).unwrap();
    let generated = fixture.call("bytemsg233 move.bmsg.json");
    assert_eq!(generated.status.and_then(|status| status.code()), Some(0), "{}", String::from_utf8_lossy(&generated.stderr));
    assert!(generated.stderr.is_empty() && !generated.stdout.is_empty());
    fs::write(fixture.0.join("codec.wang"), generated.stdout).unwrap();
    fs::write(fixture.0.join("wang.toml"),
        "[package]\nname='bytemsg-fixture'\nentry='main.wang'\n[modules]\nallow=['binary','codec','Io','Crypto','Panic','Bytes','List','Simd']\n").unwrap();
    // Source-derived Go goldens, not generated with Wang: upstream db7f9cf
    // file_parser.go reserves tag 1 then assigns Delta=2 and Tick=3;
    // Go SortedFieldNames visits tags 1/2/3 and omits scalar zero values.
    // encoder.go yields (08 01) (10 81 01) (18 ac 02); all-default is empty.
    fs::write(fixture.0.join("main.wang"), r#"
import "codec.wang" as codec;

fn main() {
    if (codec.ProtocolVersion() != 7 || codec.PacketId() != 9) { Panic("metadata"); }
    let movement = new codec.ByteMsg_PlayerMove { v_Delta: -65, v_Moving: true, v_Tick: 300, v_Name: "", v_Blob: Bytes.New(0) };
    let output = Crypto.HexDecodeBytes("ee0000000000000000ff");
    if (codec.Append(output, 1, movement) != 9) { Panic("append size"); }
    if (Crypto.HexEncode(output) != "ee080110810118ac02ff") { Panic("nondefault vector"); }
    let defaultMove = new codec.ByteMsg_PlayerMove { v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "", v_Blob: Bytes.New(0) };
    if (codec.Append(output, 10, defaultMove) != 10) { Panic("default vector"); }
    let shortDest = Crypto.HexDecodeBytes("eeee");
    if (codec.Append(shortDest, 0, movement) != -1 || Crypto.HexEncode(shortDest) != "eeee") { Panic("partial write"); }

    // Unknown wires: tag 6 length-delimited, tag 7 fixed64, tag 8
    // fixed32, tag 9 varint; these must not prevent decoding known values.
    let input = Crypto.HexDecodeBytes("3202dead0801390102030405060708108101450102030418ac024801");
    let read = codec.Decode(input, 0, input.Len());
    if (!read.ok || !read.value.v_Moving || read.value.v_Delta != -65 || read.value.v_Tick != 300) { Panic("unknown"); }
    let empty = codec.Decode(output, output.Len(), 0);
    if (!empty.ok || empty.value.v_Moving || empty.value.v_Delta != 0 || empty.value.v_Tick != 0) { Panic("empty"); }
    if (codec.Decode(output, 1, 6).ok) { Panic("borrowed outside window"); }
    let over = Crypto.HexDecodeBytes("188080808010");
    if (codec.Decode(over, 0, over.Len()).ok) { Panic("uint32 overflow"); }
    let wrong = Crypto.HexDecodeBytes("0a0101");
    if (codec.Decode(wrong, 0, wrong.Len()).ok) { Panic("wrong wire"); }

    // Pinned Go source emits keys 22/2a, lengths in bytes, and raw payload.
    // The non-ASCII character U+738B occupies e7 8e 8b, not one byte.
    let labeled = new codec.ByteMsg_PlayerMove {
        v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "王",
        v_Blob: Crypto.HexDecodeBytes("00ff80")
    };
    let encoded = Bytes.New(10);
    if (codec.Append(encoded, 0, labeled) != 10 || Crypto.HexEncode(encoded) != "2203e78e8b2a0300ff80") { Panic("wire2 exact bytes"); }
    let message = codec.Decode(encoded, 0, encoded.Len());
    if (!message.ok || message.value.v_Name != "王" || Crypto.HexEncode(message.value.v_Blob) != "00ff80") { Panic("wire2 decode"); }
    encoded[8] = 12;
    if (Crypto.HexEncode(message.value.v_Blob) != "00ff80") { Panic("decoded bytes must be owned"); }
    if (codec.Decode(encoded, 0, encoded.Len() - 1).ok) { Panic("wire2 short declared window"); }
    let badUtf8 = Crypto.HexDecodeBytes("2202c0af");
    if (codec.Decode(badUtf8, 0, badUtf8.Len()).ok) { Panic("invalid UTF-8"); }
    let opaque = Crypto.HexDecodeBytes("2a02c0af");
    let opaqueMessage = codec.Decode(opaque, 0, opaque.Len());
    if (!opaqueMessage.ok || Crypto.HexEncode(opaqueMessage.value.v_Blob) != "c0af") { Panic("opaque bytes lost"); }
    let hugePrefix = Crypto.HexDecodeBytes("2affffffffffffffffff01");
    if (codec.Decode(hugePrefix, 0, hugePrefix.Len()).ok) { Panic("huge prefix"); }
    let bounded = new codec.ByteMsg_PlayerMove {
        v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "", v_Blob: Bytes.New(16384)
    };
    let largeDest = Bytes.New(16390);
    largeDest[0] = 99;
    if (codec.Append(largeDest, 0, bounded) != -1 || largeDest[0] != 99) { Panic("packet cap wrote output"); }
    let shortWire2 = Crypto.HexDecodeBytes("eeee");
    if (codec.Append(shortWire2, 0, labeled) != -1 || Crypto.HexEncode(shortWire2) != "eeee") { Panic("wire2 partial write"); }
    Io.Println("bytemsg233-ok");
}
"#).unwrap();
    let run = if native {
        let build = fixture.call("build-bin . --backend native --mode server --no-plugins -o out");
        assert_eq!(build.status.and_then(|status| status.code()), Some(0), "{}", String::from_utf8_lossy(&build.stderr));
        let package = fixture.0.join("out");
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(package.join("wang.pack.json")).unwrap()).unwrap();
        assert_eq!(manifest["target"], "bin-aot");
        let executable = package.join("bytemsg-fixture.exe");
        assert_eq!(&fs::read(&executable).unwrap()[..2], b"MZ");
        fixture.run(&executable, "")
    } else {
        fixture.call("run .")
    };
    assert_eq!(run.status.and_then(|status| status.code()), Some(0), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(run.stdout, b"bytemsg233-ok\n");
    assert!(run.stderr.is_empty());

    if native { return; }

    fs::write(&schema, r#"{"schema":"bymsg/v1","Broken":{"A":"int32","A":"uint32"}}"#).unwrap();
    let refused = fixture.call("bytemsg233 move.bmsg.json");
    assert_eq!(refused.status.and_then(|status| status.code()), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_BYTEMSG233"));
    assert!(refused.stdout.is_empty());
}
