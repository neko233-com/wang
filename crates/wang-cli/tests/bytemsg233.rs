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
    fs::write(&schema, r#"{"schema":"bymsg/v1","Legacy":{"Tick":"uint32","MapA":{"map":{"key":"string","value":"int32"}},"MapB":"map<string,int32>"}}"#).unwrap();
    let legacy = fixture.call("bytemsg233 move.bmsg.json");
    assert_eq!(legacy.status.and_then(|status| status.code()), Some(0));
    let legacy = String::from_utf8(legacy.stdout).unwrap();
    assert!(legacy.contains("pub fn Append(") && legacy.contains("pub fn Decode(")
        && legacy.contains("pub fn PacketId() -> uint32 { return 0; }")
        && legacy.contains("pub class Decoded {"));
    assert!(!legacy.contains("Append_Legacy") && !legacy.contains("Decode_Legacy"));

    fs::write(&schema, r#"{
      "schema":"bymsg/v1","package":"demo","protocolVersion":7,
      "PlayerMove":{"packetId":9,"Delta":"int32","Moving":{"type":"bool","tag":1},"Tick":"uint32","Name":"string","Blob":"bytes","Wide":"int64","Serial":"uint64","Single":"float32","Double":"float64"},
      "Ping":{"packetId":5,"Sequence":"uint32","Phase":"Phase","Result":"Result",
          "Flags":"list<bool>","Samples":{"list":"uint32"},"Deltas":{"type":"list<int32>"},
          "Stage":"PositiveOnly","Stats":{"map":["uint32","int32"]}
      },
      "Labels":{"packetId":14,"Values":{"map":["string","int32"]}},
      "Batch":{"packetId":16,"Deltas":"list<int64>","Ids":{"list":"uint64"},"Labels":{"type":"list<string>"},"Chunks":"list<bytes>"},
      "FixedBatch":{"packetId":17,"Singles":"list<float32>","Doubles":{"list":"float64"},"Codes":{"type":"list<Bounds>"}},
      "Stamp":{"packetId":12,"Tick":"uint32","Rate":"float32"},
      "Snapshot":{"packetId":18,"Entries":{"list":"Stamp"},"Tick":"uint32","Marks":"list<uint32>","Payload":"bytes"},
      "Wrapped":{"packetId":13,"Child":"Stamp","Nonce":"uint32"},
      "enums":{
          "Bounds":{"MIN":-2147483648,"FAILED":-7,"MAX":2147483647},
          "Phase":["START","MOVING"],
          "Result":{"OK":0,"TRANSIENT":-3,"DENIED":-7},
          "PositiveOnly":{"RUNNING":6,"READY":4},
          "Damage":{"comment":"wrapped ordinal form","values":["NONE","HIT"]}
      }
    }"#).unwrap();
    let generated = fixture.call("bytemsg233 move.bmsg.json");
    assert_eq!(generated.status.and_then(|status| status.code()), Some(0), "{}", String::from_utf8_lossy(&generated.stderr));
    assert!(generated.stderr.is_empty() && !generated.stdout.is_empty());
    fs::write(fixture.0.join("codec.wang"), generated.stdout).unwrap();
    fs::write(fixture.0.join("wang.toml"),
        "[package]\nname='bytemsg-fixture'\nentry='main.wang'\n[modules]\nallow=['binary','codec','Io','Crypto','Panic','Bytes','List','Simd','Math','Map']\n").unwrap();
    // Source-derived Go goldens, not generated with Wang: upstream db7f9cf
    // file_parser.go reserves tag 1 then assigns Delta=2 and Tick=3;
    // Go SortedFieldNames visits tags 1/2/3 and omits scalar zero values.
    // encoder.go yields (08 01) (10 81 01) (18 ac 02); all-default is empty.
    fs::write(fixture.0.join("main.wang"), r#"
import "codec.wang" as codec;

fn main() {
    if (codec.ProtocolVersion() != 7 || codec.PacketId_PlayerMove() != 9 || codec.PacketId_Ping() != 5) { Panic("metadata"); }
    let flags: List<bool> = List.New();
    let samples: List<uint32> = List.New();
    let deltas: List<int32> = List.New();
    let stats: Map<uint32, int32> = Map.New();
    let ping = new codec.ByteMsg_Ping {
        v_Sequence: 300, v_Phase: 0, v_Result: codec.Enum_Result_DENIED,
        v_Flags: flags, v_Samples: samples, v_Deltas: deltas, v_Stage: codec.Enum_PositiveOnly_READY, v_Stats: stats
    };
    let tiny = Bytes.New(3);
    if (codec.Append_Ping(tiny, 0, ping) != 3 || Crypto.HexEncode(tiny) != "08ac02") { Panic("second message vector"); }
    let pong = codec.Decode_Ping(tiny, 0, tiny.Len());
    if (!pong.ok || pong.value.v_Sequence != 300 || pong.value.v_Phase != 0
        || pong.value.v_Result != -7 || pong.value.v_Stage != 4) { Panic("second message typed decode and enum defaults"); }
    if (codec.Enum_Phase_START != 0 || codec.Enum_Damage_HIT != 1 || codec.Enum_Result_OK != 0) { Panic("enum ordinals"); }
    ping.v_Phase = codec.Enum_Phase_MOVING;
    ping.v_Result = codec.Enum_Result_OK;
    let enumOut = Bytes.New(7);
    // Pinned Go omits the smallest declared enum value, not numeric zero.
    // Phase=1 -> 02; Result=0 -> 00 because the declared default is -7.
    if (codec.Append_Ping(enumOut, 0, ping) != 7 || Crypto.HexEncode(enumOut) != "08ac0210021800") { Panic("explicit zero enum wire"); }
    let enumRead = codec.Decode_Ping(enumOut, 0, enumOut.Len());
    if (!enumRead.ok || enumRead.value.v_Phase != 1 || enumRead.value.v_Result != 0
        || enumRead.value.v_Stage != 4) { Panic("explicit zero decode"); }
    ping.v_Result = codec.Enum_Result_TRANSIENT;
    if (codec.Append_Ping(enumOut, 0, ping) != 7 || Crypto.HexEncode(enumOut) != "08ac0210021805") { Panic("negative nondefault enum wire"); }
    let negative = codec.Decode_Ping(enumOut, 0, enumOut.Len());
    if (!negative.ok || negative.value.v_Result != -3) { Panic("negative enum decode"); }
    let unknown = Crypto.HexDecodeBytes("1051");
    let unknownRead = codec.Decode_Ping(unknown, 0, unknown.Len());
    let retained = Bytes.New(2);
    if (!unknownRead.ok || unknownRead.value.v_Phase != -41 || unknownRead.value.v_Result != -7
        || codec.Append_Ping(retained, 0, unknownRead.value) != 2
        || Crypto.HexEncode(retained) != "1051") { Panic("unknown enum lost"); }

    // The Go generated list form is wire 2 around [count, varint items],
    // not the low-level optimized block grammar or protobuf packed data.
    flags.Push(true);
    flags.Push(false);
    flags.Push(true);
    samples.Push(0);
    samples.Push(300);
    samples.Push(4294967295);
    deltas.Push(-65);
    deltas.Push(0);
    deltas.Push(1);
    ping.v_Sequence = 0;
    ping.v_Phase = 0;
    ping.v_Result = codec.Enum_Result_DENIED;
    let lists = Bytes.New(24);
    if (codec.Append_Ping(lists, 0, ping) != 24
        || Crypto.HexEncode(lists) != "2204030100012a090300ac02ffffffff0f32050381010002") { Panic("counted lists wire"); }
    let reread = codec.Decode_Ping(lists, 0, lists.Len());
    if (!reread.ok || reread.value.v_Flags.Len() != 3 || !reread.value.v_Flags.Get(0) || reread.value.v_Flags.Get(1)
        || reread.value.v_Samples.Len() != 3 || reread.value.v_Samples.Get(2) != 4294967295
        || reread.value.v_Deltas.Len() != 3 || reread.value.v_Deltas.Get(0) != -65) { Panic("counted list values"); }
    let duplicate = Crypto.HexDecodeBytes("22040301000122020100");
    let replace = codec.Decode_Ping(duplicate, 0, duplicate.Len());
    if (!replace.ok || replace.value.v_Flags.Len() != 1 || replace.value.v_Flags.Get(0)) { Panic("last list occurrence wins"); }
    let trailing = Crypto.HexDecodeBytes("2203010100");
    let truncated = Crypto.HexDecodeBytes("320502810100");
    let unpacked = Crypto.HexDecodeBytes("2001");
    if (codec.Decode_Ping(trailing, 0, trailing.Len()).ok || codec.Decode_Ping(truncated, 0, truncated.Len()).ok
        || codec.Decode_Ping(unpacked, 0, unpacked.Len()).ok) { Panic("malformed list window"); }

    // A complete 257-item payload, not just a count exceeding its bytes.
    let tooMany = Bytes.New(262);
    tooMany[0] = 34;
    tooMany[1] = 131;
    tooMany[2] = 2;
    tooMany[3] = 129;
    tooMany[4] = 2;
    if (codec.Decode_Ping(tooMany, 0, tooMany.Len()).ok) { Panic("list count bound"); }
    while (flags.Len() < 256) { flags.Push(false); }
    let plenty = Bytes.New(1024);
    plenty[0] = 99;
    if (codec.Append_Ping(plenty, 0, ping) != -1 || plenty[0] != 99) { Panic("aggregate list preflight output"); }

    flags.Clear();
    samples.Clear();
    deltas.Clear();
    // Insert high, zero, low. Go's numeric sort emits zero, 2, u32::MAX.
    // Outer key 42 and length 0b; then count 03 and three key/value pairs.
    stats.Set(4294967295, 7);
    stats.Set(0, 0);
    stats.Set(2, -3);
    let mapOut = Bytes.New(13);
    if (codec.Append_Ping(mapOut, 0, ping) != 13
        || Crypto.HexEncode(mapOut) != "420b0300000205ffffffff0f0e") { Panic("canonical sorted map wire"); }
    let mapRead = codec.Decode_Ping(mapOut, 0, mapOut.Len());
    if (!mapRead.ok || mapRead.value.v_Stats.Len() != 3 || !mapRead.value.v_Stats.Has(0)
        || mapRead.value.v_Stats.Get(0) != 0 || mapRead.value.v_Stats.Get(2) != -3
        || mapRead.value.v_Stats.Get(4294967295) != 7) { Panic("typed map values"); }
    let repeatedMap = Crypto.HexDecodeBytes("420502010201044203010200");
    let firstMap = codec.Decode_Ping(repeatedMap, 0, 7);
    let nextMap = codec.Decode_Ping(repeatedMap, 0, repeatedMap.Len());
    if (!firstMap.ok || firstMap.value.v_Stats.Len() != 1 || firstMap.value.v_Stats.Get(1) != 2
        || !nextMap.ok || nextMap.value.v_Stats.Len() != 1 || nextMap.value.v_Stats.Has(1)
        || !nextMap.value.v_Stats.Has(2) || nextMap.value.v_Stats.Get(2) != 0) { Panic("Go duplicate map policy"); }

    let mapTrailing = Crypto.HexDecodeBytes("420401010000");
    let mapShort = Crypto.HexDecodeBytes("42030101ac");
    let mapWrong = Crypto.HexDecodeBytes("4001");
    let mapWide = Crypto.HexDecodeBytes("420701808080801000");
    if (codec.Decode_Ping(mapTrailing, 0, mapTrailing.Len()).ok || codec.Decode_Ping(mapShort, 0, mapShort.Len()).ok
        || codec.Decode_Ping(mapWrong, 0, mapWrong.Len()).ok || codec.Decode_Ping(mapWide, 0, mapWide.Len()).ok) { Panic("malformed map window"); }
    // Fully present 257 pairs (all zero), not a count larger than its bytes.
    let tooManyPairs = Bytes.New(519);
    tooManyPairs[0] = 66;
    tooManyPairs[1] = 132;
    tooManyPairs[2] = 4;
    tooManyPairs[3] = 129;
    tooManyPairs[4] = 2;
    if (codec.Decode_Ping(tooManyPairs, 0, tooManyPairs.Len()).ok) { Panic("map raw pair bound"); }
    while (flags.Len() < 254) { flags.Push(false); }
    plenty[0] = 99;
    if (codec.Append_Ping(plenty, 0, ping) != -1 || plenty[0] != 99) { Panic("map and list aggregate preflight"); }
    let movement = new codec.ByteMsg_PlayerMove { v_Delta: -65, v_Moving: true, v_Tick: 300, v_Name: "", v_Blob: Bytes.New(0), v_Wide: 0, v_Serial: 0, v_Single: 0.0, v_Double: 0.0 };
    let output = Crypto.HexDecodeBytes("ee0000000000000000ff");
    if (codec.Append_PlayerMove(output, 1, movement) != 9) { Panic("append size"); }
    if (Crypto.HexEncode(output) != "ee080110810118ac02ff") { Panic("nondefault vector"); }
    let defaultMove = new codec.ByteMsg_PlayerMove { v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "", v_Blob: Bytes.New(0), v_Wide: 0, v_Serial: 0, v_Single: 0.0, v_Double: 0.0 };
    if (codec.Append_PlayerMove(output, 10, defaultMove) != 10) { Panic("default vector"); }
    let shortDest = Crypto.HexDecodeBytes("eeee");
    if (codec.Append_PlayerMove(shortDest, 0, movement) != -1 || Crypto.HexEncode(shortDest) != "eeee") { Panic("partial write"); }

    // Unknown wires: tag 10 length-delimited, tag 11 fixed64, tag 12
    // fixed32, tag 13 varint; these must not prevent decoding known values.
    let input = Crypto.HexDecodeBytes("5202dead0801590102030405060708108101650102030418ac026801");
    let read = codec.Decode_PlayerMove(input, 0, input.Len());
    if (!read.ok || !read.value.v_Moving || read.value.v_Delta != -65 || read.value.v_Tick != 300) { Panic("unknown"); }
    let empty = codec.Decode_PlayerMove(output, output.Len(), 0);
    if (!empty.ok || empty.value.v_Moving || empty.value.v_Delta != 0 || empty.value.v_Tick != 0) { Panic("empty"); }
    if (codec.Decode_PlayerMove(output, 1, 6).ok) { Panic("borrowed outside window"); }
    let over = Crypto.HexDecodeBytes("188080808010");
    if (codec.Decode_PlayerMove(over, 0, over.Len()).ok) { Panic("uint32 overflow"); }
    let wrong = Crypto.HexDecodeBytes("0a0101");
    if (codec.Decode_PlayerMove(wrong, 0, wrong.Len()).ok) { Panic("wrong wire"); }

    // Pinned Go source emits keys 22/2a, lengths in bytes, and raw payload.
    // The non-ASCII character U+738B occupies e7 8e 8b, not one byte.
    let labeled = new codec.ByteMsg_PlayerMove {
        v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "王",
        v_Blob: Crypto.HexDecodeBytes("00ff80"), v_Wide: 0, v_Serial: 0, v_Single: 0.0, v_Double: 0.0
    };
    let encoded = Bytes.New(10);
    if (codec.Append_PlayerMove(encoded, 0, labeled) != 10 || Crypto.HexEncode(encoded) != "2203e78e8b2a0300ff80") { Panic("wire2 exact bytes"); }
    let message = codec.Decode_PlayerMove(encoded, 0, encoded.Len());
    if (!message.ok || message.value.v_Name != "王" || Crypto.HexEncode(message.value.v_Blob) != "00ff80") { Panic("wire2 decode"); }
    encoded[8] = 12;
    if (Crypto.HexEncode(message.value.v_Blob) != "00ff80") { Panic("decoded bytes must be owned"); }
    if (codec.Decode_PlayerMove(encoded, 0, encoded.Len() - 1).ok) { Panic("wire2 short declared window"); }
    let badUtf8 = Crypto.HexDecodeBytes("2202c0af");
    if (codec.Decode_PlayerMove(badUtf8, 0, badUtf8.Len()).ok) { Panic("invalid UTF-8"); }
    let opaque = Crypto.HexDecodeBytes("2a02c0af");
    let opaqueMessage = codec.Decode_PlayerMove(opaque, 0, opaque.Len());
    if (!opaqueMessage.ok || Crypto.HexEncode(opaqueMessage.value.v_Blob) != "c0af") { Panic("opaque bytes lost"); }
    let hugePrefix = Crypto.HexDecodeBytes("2affffffffffffffffff01");
    if (codec.Decode_PlayerMove(hugePrefix, 0, hugePrefix.Len()).ok) { Panic("huge prefix"); }
    let bounded = new codec.ByteMsg_PlayerMove {
        v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "", v_Blob: Bytes.New(16384), v_Wide: 0, v_Serial: 0, v_Single: 0.0, v_Double: 0.0
    };
    let largeDest = Bytes.New(16390);
    largeDest[0] = 99;
    if (codec.Append_PlayerMove(largeDest, 0, bounded) != -1 || largeDest[0] != 99) { Panic("packet cap wrote output"); }
    let shortWire2 = Crypto.HexDecodeBytes("eeee");
    if (codec.Append_PlayerMove(shortWire2, 0, labeled) != -1 || Crypto.HexEncode(shortWire2) != "eeee") { Panic("wire2 partial write"); }

    // Tags 6/7 encode ZigZag(min int64)/max uint64 as the same ten bytes.
    // Tags 8/9 encode -12.5 binary32 and 1.5 binary64 as raw little endian.
    let wide = new codec.ByteMsg_PlayerMove {
        v_Delta: 0, v_Moving: false, v_Tick: 0, v_Name: "", v_Blob: Bytes.New(0),
        v_Wide: -9223372036854775807 - 1, v_Serial: 18446744073709551615,
        v_Single: -12.5, v_Double: 1.5
    };
    let wideOut = Bytes.New(36);
    if (codec.Append_PlayerMove(wideOut, 0, wide) != 36
        || Crypto.HexEncode(wideOut) != "30ffffffffffffffffff0138ffffffffffffffffff0145000048c149000000000000f83f") { Panic("wide and fixed exact bytes"); }
    let wideRead = codec.Decode_PlayerMove(wideOut, 0, wideOut.Len());
    if (!wideRead.ok || wideRead.value.v_Wide != -9223372036854775807 - 1
        || wideRead.value.v_Serial != 18446744073709551615
        || wideRead.value.v_Single != -12.5 || wideRead.value.v_Double != 1.5) { Panic("wide and fixed decode"); }
    if (codec.Decode_PlayerMove(wideOut, 0, wideOut.Len() - 1).ok) { Panic("fixed width truncation"); }
    let negativeZero = Crypto.HexDecodeBytes("4500000080490000000000000080");
    let zeros = codec.Decode_PlayerMove(negativeZero, 0, negativeZero.Len());
    if (!zeros.ok || Math.Float32ToBits(zeros.value.v_Single) != 2147483648
        || Math.Float64ToBits(zeros.value.v_Double) != 9223372036854775808
        || codec.Append_PlayerMove(wideOut, 0, zeros.value) != 0) { Panic("negative zero read and omission"); }
    let positiveInfinity = Crypto.HexDecodeBytes("450000807f49000000000000f07f");
    let infinities = codec.Decode_PlayerMove(positiveInfinity, 0, positiveInfinity.Len());
    let infinityOut = Bytes.New(14);
    if (!infinities.ok || codec.Append_PlayerMove(infinityOut, 0, infinities.value) != 14
        || Crypto.HexEncode(infinityOut) != "450000807f49000000000000f07f") { Panic("infinity round trip"); }
    let nan32 = Crypto.HexDecodeBytes("450100c07f");
    let nan64 = Crypto.HexDecodeBytes("49010000000000f87f");
    if (codec.Decode_PlayerMove(nan32, 0, nan32.Len()).ok || codec.Decode_PlayerMove(nan64, 0, nan64.Len()).ok) { Panic("NaN payload must be refused"); }
    let nanOut = Bytes.New(64);
    nanOut[0] = 99;
    wide.v_Single = Math.Float32FromBits(2143289344);
    if (codec.Append_PlayerMove(nanOut, 0, wide) != -1 || nanOut[0] != 99) { Panic("NaN must refuse before writes"); }

    if (codec.PacketId_Stamp() != 12 || codec.PacketId_Wrapped() != 13) { Panic("child metadata"); }
    let stamp = new codec.ByteMsg_Stamp { v_Tick: 300, v_Rate: 0.0 };
    let wrapped = new codec.ByteMsg_Wrapped { Has_Child: true, v_Child: stamp, v_Nonce: 5 };
    // Go generated message: child body [08 ac 02] is written after tag 1
    // wire 2 and length 3, before the parent's tag 2 varint.
    let nestedOut = Bytes.New(7);
    if (codec.Append_Wrapped(nestedOut, 0, wrapped) != 7
        || Crypto.HexEncode(nestedOut) != "0a0308ac021005") { Panic("nested exact wire"); }
    let nestedRead = codec.Decode_Wrapped(nestedOut, 0, nestedOut.Len());
    if (!nestedRead.ok || !nestedRead.value.Has_Child || nestedRead.value.v_Child.v_Tick != 300
        || nestedRead.value.v_Nonce != 5) { Panic("nested decode"); }
    let childUnknown = Crypto.HexDecodeBytes("0a0508ac0218011005");
    let skipped = codec.Decode_Wrapped(childUnknown, 0, childUnknown.Len());
    if (!skipped.ok || !skipped.value.Has_Child || skipped.value.v_Child.v_Tick != 300
        || skipped.value.v_Nonce != 5) { Panic("nested unknown wire"); }

    let explicitEmpty = Crypto.HexDecodeBytes("0a001005");
    let emptyChild = codec.Decode_Wrapped(explicitEmpty, 0, explicitEmpty.Len());
    let absentBytes = Crypto.HexDecodeBytes("1005");
    let absent = codec.Decode_Wrapped(absentBytes, 0, absentBytes.Len());
    let omitted = Bytes.New(2);
    if (!emptyChild.ok || !emptyChild.value.Has_Child || emptyChild.value.v_Child.v_Tick != 0
        || !absent.ok || absent.value.Has_Child
        || codec.Append_Wrapped(omitted, 0, emptyChild.value) != 2
        || Crypto.HexEncode(omitted) != "1005") { Panic("explicit empty vs absent"); }
    wrapped.Has_Child = false;
    if (codec.Append_Wrapped(omitted, 0, wrapped) != 2
        || Crypto.HexEncode(omitted) != "1005") { Panic("absent child does not emit retained value"); }

    let childShort = Crypto.HexDecodeBytes("0a0208ac1005");
    let duplicateChild = Crypto.HexDecodeBytes("0a000a00");
    if (codec.Decode_Wrapped(childShort, 0, childShort.Len()).ok
        || codec.Decode_Wrapped(duplicateChild, 0, duplicateChild.Len()).ok) { Panic("nested exact window and duplicate"); }
    wrapped.Has_Child = true;
    let tooShort = Crypto.HexDecodeBytes("eeee");
    if (codec.Append_Wrapped(tooShort, 0, wrapped) != -1
        || Crypto.HexEncode(tooShort) != "eeee") { Panic("short nested write"); }
    wrapped.v_Child.v_Rate = Math.Float32FromBits(2143289344);
    let invalidChildDest = Bytes.New(64);
    invalidChildDest[0] = 99;
    if (codec.Append_Wrapped(invalidChildDest, 0, wrapped) != -1
        || invalidChildDest[0] != 99) { Panic("nested NaN staged before writes"); }

    let strMap: Map<string, int32> = Map.New();
    let nulKey = Crypto.HexDecodeBytes("6100").AsString();
    strMap.Set("王", 300);
    strMap.Set("é", -3);
    strMap.Set(nulKey, 2);
    strMap.Set("a", -1);
    strMap.Set("", 0);
    let labels = new codec.ByteMsg_Labels { v_Values: strMap };
    let labelOut = Bytes.New(22);
    // Go source-derived raw byte order: empty, 61, 6100, c3a9, e78e8b,
    // with a prefixed byte length for every string and zigzag int32 values.
    if (codec.Append_Labels(labelOut, 0, labels) != 22
        || Crypto.HexEncode(labelOut) != "0a140500000161010261000402c3a90503e78e8bd804") { Panic("bytewise string map wire"); }
    let labelRead = codec.Decode_Labels(labelOut, 0, labelOut.Len());
    if (!labelRead.ok || labelRead.value.v_Values.Len() != 5 || !labelRead.value.v_Values.Has("")
        || labelRead.value.v_Values.Get("") != 0 || labelRead.value.v_Values.Get("a") != -1
        || labelRead.value.v_Values.Get(nulKey) != 2 || labelRead.value.v_Values.Get("é") != -3
        || labelRead.value.v_Values.Get("王") != 300 || labelRead.value.v_Values.Has("missing")) { Panic("UTF-8 map keys and presence"); }

    let duplicateLabel = Crypto.HexDecodeBytes("0a07020161020161040a03010000");
    let firstLabel = codec.Decode_Labels(duplicateLabel, 0, 9);
    let secondLabel = codec.Decode_Labels(duplicateLabel, 0, duplicateLabel.Len());
    if (!firstLabel.ok || firstLabel.value.v_Values.Len() != 1 || firstLabel.value.v_Values.Get("a") != 2
        || !secondLabel.ok || secondLabel.value.v_Values.Has("a") || !secondLabel.value.v_Values.Has("")
        || secondLabel.value.v_Values.Get("") != 0) { Panic("string map duplicate and replacement"); }
    let badKey = Crypto.HexDecodeBytes("0a050102c0af00");
    let shortKey = Crypto.HexDecodeBytes("0a0401036100");
    if (codec.Decode_Labels(badKey, 0, badKey.Len()).ok
        || codec.Decode_Labels(shortKey, 0, shortKey.Len()).ok) { Panic("invalid or truncated map key"); }
    let keyAtLimit = Bytes.New(2048).AsString();
    let keyTooBig = Bytes.New(2049).AsString();
    strMap.Clear();
    strMap.Set(keyAtLimit, 0);
    let keyBounded = Bytes.New(2056);
    if (codec.Append_Labels(keyBounded, 0, labels) != 2055
        || !codec.Decode_Labels(keyBounded, 0, 2055).ok) { Panic("exact map key limit"); }
    strMap.Set(keyTooBig, 0);
    let guard = Bytes.New(8192);
    guard[0] = 99;
    if (codec.Append_Labels(guard, 0, labels) != -1 || guard[0] != 99) { Panic("map key cap before writes"); }
    // Complete excessive packet (1 + 2 outer prefix; count 1 + key length
    // prefix 2 + 2049 key bytes + one zero value = 2053 child bytes).
    let overKey = Bytes.New(2056);
    overKey[0] = 10;
    overKey[1] = 133;
    overKey[2] = 16;
    overKey[3] = 1;
    overKey[4] = 129;
    overKey[5] = 16;
    if (codec.Decode_Labels(overKey, 0, overKey.Len()).ok) { Panic("oversize string key decoded"); }

    // Pinned Go's counted list format: outer wire 2, item count, then ordered
    // full ZigZag/UVarint or individually byte-length-prefixed UTF-8/data.
    let deltas64: List<int64> = List.New();
    deltas64.Push(-9223372036854775807 - 1);
    deltas64.Push(0);
    deltas64.Push(9223372036854775807);
    let ids64: List<uint64> = List.New();
    ids64.Push(0);
    ids64.Push(18446744073709551615);
    let names: List<string> = List.New();
    names.Push("");
    names.Push(Crypto.HexDecodeBytes("e78e8b00").AsString());
    let chunks: List<bytes> = List.New();
    chunks.Push(Bytes.New(0));
    chunks.Push(Crypto.HexDecodeBytes("00ff"));
    let batch = new codec.ByteMsg_Batch { v_Deltas: deltas64, v_Ids: ids64, v_Labels: names, v_Chunks: chunks };
    let batchOut = Bytes.New(54);
    if (codec.Append_Batch(batchOut, 0, batch) != 54
        || Crypto.HexEncode(batchOut) != "0a1603ffffffffffffffffff0100feffffffffffffffff01120c0200ffffffffffffffffff011a07020004e78e8b00220502000200ff") { Panic("counted wide/text/bytes wire"); }
    let batchRead = codec.Decode_Batch(batchOut, 0, batchOut.Len());
    if (!batchRead.ok || batchRead.value.v_Deltas.Len() != 3
        || batchRead.value.v_Deltas.Get(0) != -9223372036854775807 - 1
        || batchRead.value.v_Deltas.Get(1) != 0 || batchRead.value.v_Deltas.Get(2) != 9223372036854775807
        || batchRead.value.v_Ids.Len() != 2 || batchRead.value.v_Ids.Get(1) != 18446744073709551615
        || batchRead.value.v_Labels.Len() != 2 || batchRead.value.v_Labels.Get(0) != ""
        || Crypto.HexEncode(batchRead.value.v_Labels.Get(1).AsBytes()) != "e78e8b00"
        || batchRead.value.v_Chunks.Len() != 2 || batchRead.value.v_Chunks.Get(0).Len() != 0
        || Crypto.HexEncode(batchRead.value.v_Chunks.Get(1)) != "00ff") { Panic("counted wide/text/bytes values"); }
    batchOut[53] = 0;
    if (Crypto.HexEncode(batchRead.value.v_Chunks.Get(1)) != "00ff") { Panic("decoded blobs must be owned"); }
    let malformedUtf8 = Crypto.HexDecodeBytes("1a040102c0af");
    let malformedLength = Crypto.HexDecodeBytes("220502000300ff");
    let batch_trailing = Crypto.HexDecodeBytes("2203010000");
    let wideOverflow = Crypto.HexDecodeBytes("120b01ffffffffffffffffff02");
    if (codec.Decode_Batch(malformedUtf8, 0, malformedUtf8.Len()).ok
        || codec.Decode_Batch(malformedLength, 0, malformedLength.Len()).ok
        || codec.Decode_Batch(batch_trailing, 0, batch_trailing.Len()).ok
        || codec.Decode_Batch(wideOverflow, 0, wideOverflow.Len()).ok) { Panic("list refuses malformed item/child"); }
    let batch_duplicate = Crypto.HexDecodeBytes("1a0201001a0100");
    let replacement = codec.Decode_Batch(batch_duplicate, 0, batch_duplicate.Len());
    if (!replacement.ok || replacement.value.v_Labels.Len() != 0
        || codec.Append_Batch(batchOut, 0, replacement.value) != 0) { Panic("last empty occurrence replaces; omit empty collection"); }
    deltas64.Clear();
    ids64.Clear();
    names.Clear();
    chunks.Clear();
    let sameOwner = Crypto.HexDecodeBytes("998877");
    chunks.Push(sameOwner);
    if (codec.Append_Batch(sameOwner, 0, batch) != -1
        || Crypto.HexEncode(sameOwner) != "998877") { Panic("too-short alias must not write"); }
    chunks.Clear();
    chunks.Push(Bytes.New(16378));
    let edge = Bytes.New(16384);
    if (codec.Append_Batch(edge, 0, batch) != 16384) { Panic("blob list packet cap accepted size"); }
    chunks.Clear();
    chunks.Push(Bytes.New(16379));
    edge[0] = 99;
    if (codec.Append_Batch(edge, 0, batch) != -1 || edge[0] != 99) { Panic("blob list cap before writes"); }
    chunks.Clear();
    names.Push(Bytes.New(4100).AsString());
    if (codec.Append_Batch(edge, 0, batch) != 4106) { Panic("long text item bounded UTF-8 measurement"); }
    names.Push("");
    while (ids64.Len() < 255) { ids64.Push(0); }
    edge[0] = 99;
    if (codec.Append_Batch(edge, 0, batch) != -1 || edge[0] != 99) { Panic("all list types share count cap"); }

    let wireAggregate = Bytes.New(265);
    wireAggregate[0] = 18;
    wireAggregate[1] = 130;
    wireAggregate[2] = 2;
    wireAggregate[3] = 128;
    wireAggregate[4] = 2;
    // 256 zero IDs are followed by a 257th item (empty UTF-8 string).
    wireAggregate[261] = 26;
    wireAggregate[262] = 2;
    wireAggregate[263] = 1;
    if (codec.Decode_Batch(wireAggregate, 0, 265).ok) { Panic("all decoded list types share count cap"); }

    // Go's counted wire keeps both signed zeros. Finite/infinite IEEE lanes
    // must round-trip exact raw bits, not just compare mathematically equal.
    let fixedSingles: List<float32> = List.New();
    fixedSingles.Push(Math.Float32FromBits(0));
    fixedSingles.Push(Math.Float32FromBits(2147483648));
    fixedSingles.Push(Math.Float32FromBits(2139095040));
    fixedSingles.Push(Math.Float32FromBits(4286578688));
    let fixedDoubles: List<float64> = List.New();
    fixedDoubles.Push(Math.Float64FromBits(0));
    fixedDoubles.Push(Math.Float64FromBits(9223372036854775808));
    fixedDoubles.Push(Math.Float64FromBits(9218868437227405312));
    fixedDoubles.Push(Math.Float64FromBits(18442240474082181120));
    let fixedCodes: List<int32> = List.New();
    fixedCodes.Push(codec.Enum_Bounds_MIN);
    fixedCodes.Push(0);
    fixedCodes.Push(42);
    fixedCodes.Push(codec.Enum_Bounds_MAX);
    fixedCodes.Push(codec.Enum_Bounds_FAILED);
    let fixedBatch = new codec.ByteMsg_FixedBatch { v_Singles: fixedSingles, v_Doubles: fixedDoubles, v_Codes: fixedCodes };
    let fixedListOut = Bytes.New(70);
    if (codec.Append_FixedBatch(fixedListOut, 0, fixedBatch) != 70
        || Crypto.HexEncode(fixedListOut) != "0a110400000000000000800000807f000080ff12210400000000000000000000000000000080000000000000f07f000000000000f0ff1a0e05ffffffff0f0054feffffff0f0d") { Panic("fixed and enum list exact bytes"); }
    let fixedListRead = codec.Decode_FixedBatch(fixedListOut, 0, 70);
    if (!fixedListRead.ok || fixedListRead.value.v_Singles.Len() != 4 || fixedListRead.value.v_Doubles.Len() != 4
        || Math.Float32ToBits(fixedListRead.value.v_Singles.Get(0)) != 0
        || Math.Float32ToBits(fixedListRead.value.v_Singles.Get(1)) != 2147483648
        || Math.Float32ToBits(fixedListRead.value.v_Singles.Get(2)) != 2139095040
        || Math.Float32ToBits(fixedListRead.value.v_Singles.Get(3)) != 4286578688
        || Math.Float64ToBits(fixedListRead.value.v_Doubles.Get(0)) != 0
        || Math.Float64ToBits(fixedListRead.value.v_Doubles.Get(1)) != 9223372036854775808
        || Math.Float64ToBits(fixedListRead.value.v_Doubles.Get(2)) != 9218868437227405312
        || Math.Float64ToBits(fixedListRead.value.v_Doubles.Get(3)) != 18442240474082181120
        || fixedListRead.value.v_Codes.Len() != 5 || fixedListRead.value.v_Codes.Get(0) != -2147483648
        || fixedListRead.value.v_Codes.Get(1) != 0 || fixedListRead.value.v_Codes.Get(2) != 42
        || fixedListRead.value.v_Codes.Get(3) != 2147483647 || fixedListRead.value.v_Codes.Get(4) != -7) { Panic("fixed and enum list raw values"); }
    if (codec.Append_FixedBatch(fixedListOut, 0, fixedListRead.value) != 70
        || Crypto.HexEncode(fixedListOut) != "0a110400000000000000800000807f000080ff12210400000000000000000000000000000080000000000000f07f000000000000f0ff1a0e05ffffffff0f0054feffffff0f0d") { Panic("fixed and enum list canonical re-encode"); }

    let replaceFixed = Crypto.HexDecodeBytes("0a05010000807f0a0501000000801a02010d1a020100");
    let replaceFixedRead = codec.Decode_FixedBatch(replaceFixed, 0, replaceFixed.Len());
    if (!replaceFixedRead.ok || replaceFixedRead.value.v_Singles.Len() != 1
        || Math.Float32ToBits(replaceFixedRead.value.v_Singles.Get(0)) != 2147483648
        || replaceFixedRead.value.v_Codes.Len() != 1 || replaceFixedRead.value.v_Codes.Get(0) != 0
        || codec.Append_FixedBatch(fixedListOut, 0, replaceFixedRead.value) != 11
        || Crypto.HexEncode(fixedListOut.Slice(0, 11)) != "0a0501000000801a020100") { Panic("last fixed/enum list replaces earlier list"); }

    let shape32 = Crypto.HexDecodeBytes("0a050200000000");
    let shape64 = Crypto.HexDecodeBytes("120a01000000000000000000");
    let unpackedFixed = Crypto.HexDecodeBytes("0d00000000");
    let rawListNan32 = Crypto.HexDecodeBytes("0a05010100c0ff");
    let rawListNan64 = Crypto.HexDecodeBytes("120901010000000000f87f");
    let rawEnumOverflow = Crypto.HexDecodeBytes("1a06018080808010");
    if (codec.Decode_FixedBatch(shape32, 0, shape32.Len()).ok || codec.Decode_FixedBatch(shape64, 0, shape64.Len()).ok
        || codec.Decode_FixedBatch(unpackedFixed, 0, unpackedFixed.Len()).ok
        || codec.Decode_FixedBatch(rawListNan32, 0, rawListNan32.Len()).ok
        || codec.Decode_FixedBatch(rawListNan64, 0, rawListNan64.Len()).ok
        || codec.Decode_FixedBatch(rawEnumOverflow, 0, rawEnumOverflow.Len()).ok) { Panic("invalid fixed or enum list accepted"); }
    let overFixedCount = Bytes.New(1033);
    overFixedCount[0] = 10;
    overFixedCount[1] = 134;
    overFixedCount[2] = 8;
    overFixedCount[3] = 129;
    overFixedCount[4] = 2;
    if (codec.Decode_FixedBatch(overFixedCount, 0, overFixedCount.Len()).ok) { Panic("257 exact fixed lanes must refuse"); }

    let fixedGuard = Crypto.HexDecodeBytes("99aabb");
    if (codec.Append_FixedBatch(fixedGuard, 0, fixedBatch) != -1
        || Crypto.HexEncode(fixedGuard) != "99aabb") { Panic("short caller buffer mutated"); }
    fixedListOut[0] = 99;
    fixedSingles.Set(0, Math.Float32FromBits(2143289344));
    if (codec.Append_FixedBatch(fixedListOut, 0, fixedBatch) != -1 || fixedListOut[0] != 99) { Panic("float32 NaN wrote output"); }
    fixedSingles.Set(0, Math.Float32FromBits(0));
    fixedDoubles.Set(0, Math.Float64FromBits(9221120237041090560));
    if (codec.Append_FixedBatch(fixedListOut, 0, fixedBatch) != -1 || fixedListOut[0] != 99) { Panic("float64 NaN wrote output"); }
    fixedDoubles.Clear();
    fixedCodes.Clear();
    while (fixedSingles.Len() < 255) { fixedSingles.Push(Math.Float32FromBits(0)); }
    fixedCodes.Push(0);
    fixedCodes.Push(42);
    let fixedCountGuard = Bytes.New(2048);
    fixedCountGuard[0] = 99;
    if (codec.Append_FixedBatch(fixedCountGuard, 0, fixedBatch) != -1 || fixedCountGuard[0] != 99) { Panic("fixed and enum share total count"); }


    // One bounded replication packet: scalar-leaf records, including an
    // explicit empty in the middle. A record never includes a list envelope.
    let snapshotRows: List<codec.ByteMsg_Stamp> = List.New();
    let snapshotFirst = new codec.ByteMsg_Stamp { v_Tick: 7, v_Rate: 0.0 };
    snapshotRows.Push(snapshotFirst);
    snapshotRows.Push(new codec.ByteMsg_Stamp { v_Tick: 0, v_Rate: 0.0 });
    snapshotRows.Push(new codec.ByteMsg_Stamp { v_Tick: 127, v_Rate: 1.0 });
    let snapshotMarks: List<uint32> = List.New();
    let snapshot = new codec.ByteMsg_Snapshot { v_Entries: snapshotRows, v_Tick: 42, v_Marks: snapshotMarks, v_Payload: Bytes.New(0) };
    let snapshotOut = Bytes.New(17);
    if (codec.PacketId_Snapshot() != 18 || codec.Append_Snapshot(snapshotOut, 0, snapshot) != 17
        || Crypto.HexEncode(snapshotOut) != "0a0d030208070007087f150000803f102a") { Panic("counted record list exact bytes"); }
    let snapshotRead = codec.Decode_Snapshot(snapshotOut, 0, 17);
    if (!snapshotRead.ok || snapshotRead.value.v_Tick != 42 || snapshotRead.value.v_Entries.Len() != 3
        || snapshotRead.value.v_Entries.Get(0).v_Tick != 7
        || snapshotRead.value.v_Entries.Get(1).v_Tick != 0 || snapshotRead.value.v_Entries.Get(1).v_Rate != 0.0
        || snapshotRead.value.v_Entries.Get(2).v_Tick != 127 || snapshotRead.value.v_Entries.Get(2).v_Rate != 1.0) { Panic("counted record list values/order"); }
    let alteredRow = snapshotRead.value.v_Entries.Get(0);
    snapshotOut[4] = 0;
    alteredRow.v_Tick = 22;
    if (snapshotFirst.v_Tick != 7 || snapshotRead.value.v_Entries.Get(1).v_Tick != 0
        || snapshotRead.value.v_Entries.Get(2).v_Tick != 127) { Panic("fresh independent decoded child owners"); }
    let replacedRows = Crypto.HexDecodeBytes("0a04010208070a020100");
    let rowsRead = codec.Decode_Snapshot(replacedRows, 0, replacedRows.Len());
    if (!rowsRead.ok || rowsRead.value.v_Entries.Len() != 1 || rowsRead.value.v_Entries.Get(0).v_Tick != 0
        || codec.Append_Snapshot(snapshotOut, 0, rowsRead.value) != 4
        || Crypto.HexEncode(snapshotOut.Slice(0, 4)) != "0a020100") { Panic("last record list preserves empty item"); }
    let missingRows = Crypto.HexDecodeBytes("0a04010208070a0100");
    let noRowsRead = codec.Decode_Snapshot(missingRows, 0, missingRows.Len());
    if (!noRowsRead.ok || noRowsRead.value.v_Entries.Len() != 0
        || codec.Append_Snapshot(snapshotOut, 0, noRowsRead.value) != 0) { Panic("explicit empty list replaces and writes nothing"); }
    let truncatedChildList = Crypto.HexDecodeBytes("0a03010308");
    let badChildList = Crypto.HexDecodeBytes("0a0401020a00");
    let trailingChildList = Crypto.HexDecodeBytes("0a03010000");
    if (codec.Decode_Snapshot(truncatedChildList, 0, truncatedChildList.Len()).ok
        || codec.Decode_Snapshot(badChildList, 0, badChildList.Len()).ok
        || codec.Decode_Snapshot(trailingChildList, 0, trailingChildList.Len()).ok) { Panic("record list child/outer boundaries"); }
    let overChildCount = Bytes.New(262);
    overChildCount[0] = 10;
    overChildCount[1] = 131;
    overChildCount[2] = 2;
    overChildCount[3] = 129;
    overChildCount[4] = 2;
    if (codec.Decode_Snapshot(overChildCount, 0, overChildCount.Len()).ok) { Panic("257 empty child items count separately"); }
    let snapshotShort = Crypto.HexDecodeBytes("9988776655");
    if (codec.Append_Snapshot(snapshotShort, 0, snapshot) != -1
        || Crypto.HexEncode(snapshotShort) != "9988776655") { Panic("short record list caller buffer modified"); }

    let snapBudget = Bytes.New(16384);
    snapshot.v_Payload = Bytes.New(16364);
    if (codec.Append_Snapshot(snapBudget, 0, snapshot) != 16384) { Panic("snapshot exact total packet cap"); }
    snapshot.v_Payload = Bytes.New(16365);
    snapBudget[0] = 99;
    if (codec.Append_Snapshot(snapBudget, 0, snapshot) != -1 || snapBudget[0] != 99) { Panic("over-budget snapshot wrote output"); }
    snapshot.v_Payload = Bytes.New(0);
    while (snapshotRows.Len() < 255) { snapshotRows.Push(snapshotFirst); }
    snapshotMarks.Push(0);
    snapshotMarks.Push(1);
    if (codec.Append_Snapshot(snapBudget, 0, snapshot) != -1 || snapBudget[0] != 99) { Panic("scalar and named list item budgets must be shared"); }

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

    for invalid in [
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"int32"},"B":{"packetId":1,"N":"uint32"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"int32"},"B":{"N":"uint32"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"B"},"B":{"packetId":2,"N":"A"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"A"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"B"},"B":{"packetId":2,"N":"C"},"C":{"packetId":3,"N":"uint32"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"N":"B"},"B":{"packetId":2,"N":"string"}}"#,
        r#"{"schema":"bymsg/v1","enums":{"State":["A","A"]},"Reply":{"State":"State"}}"#,
        r#"{"schema":"bymsg/v1","enums":{"State":{"A":0,"B":0}},"Reply":{"State":"State"}}"#,
        r#"{"schema":"bymsg/v1","enums":{"A_B":{"C":1},"A":{"B_C":2}},"Reply":{"State":"A"}}"#,
        r#"{"schema":"bymsg/v1","Reply":{"Items":"list<list<uint32>>"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"Items":"list<A>"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"Items":"list<B>"},"B":{"packetId":2,"Link":"A"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"Items":"list<B>"},"B":{"packetId":2,"Items":"list<uint32>"}}"#,
        r#"{"schema":"bymsg/v1","A":{"packetId":1,"Items":"list<B>"},"B":{"packetId":2,"A":"bool","B":"bool","C":"bool","D":"bool","E":"bool"}}"#,
        r#"{"schema":"bymsg/v1","Reply":{"Items":{"list":"uint32","type":"int32"}}}"#,
        r#"{"schema":"bymsg/v1","Reply":{"Stats":"map<string,uint32>"}}"#,
        r#"{"schema":"bymsg/v1","Reply":{"Stats":{"map":{"key":"uint32","value":"int32","extra":"bool"}}}}"#,
    ] {
        fs::write(&schema, invalid).unwrap();
        let refused = fixture.call("bytemsg233 move.bmsg.json");
        assert_eq!(refused.status.and_then(|status| status.code()), Some(1));
        assert!(String::from_utf8_lossy(&refused.stderr).contains("E_BYTEMSG233"));
        assert!(refused.stdout.is_empty());
    }
    if native { return; }

    fs::write(&schema, r#"{"schema":"bymsg/v1","Broken":{"A":"int32","A":"uint32"}}"#).unwrap();
    let refused = fixture.call("bytemsg233 move.bmsg.json");
    assert_eq!(refused.status.and_then(|status| status.code()), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_BYTEMSG233"));
    assert!(refused.stdout.is_empty());
}
