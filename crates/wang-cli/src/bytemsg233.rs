//! Bounded adapter for the canonical ByteMsg233 native JSON schema.
//! First slice: exactly one top-level message with boolean, 32-/64-bit integers, fixed32/fixed64 floats, UTF-8 string, and bytes fields.
//! Compatibility source: neko233-com/bytemsg233 @ db7f9cf221cc10c3cad22632b0abbb1ba3451d0e.
//! Uses Wang's canonical varint decoder; overlong encodings are refused.
use serde::{de::{self, MapAccess, Visitor}, Deserialize, Deserializer};
use std::{collections::BTreeSet, fmt::{self, Write as _}, fs::File, io::{self, Read, Write}, path::Path};

const MAX_SCHEMA: usize = 32 * 1024;
const MAX_FIELDS: usize = 32;
const MAX_TAG: u64 = (1 << 29) - 1;
const RUNTIME: &str = include_str!("../../wang-core/stdlib/bytemsg233.wang");

enum Json {
    Number(u64),
    Text(String),
    Object(Vec<(String, Json)>),
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = Json;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a supported ByteMsg233 schema value")
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Json, E> { Ok(Json::Number(n)) }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Json, E> { Ok(Json::Text(text.into())) }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Json, A::Error> {
                let mut rows = Vec::new();
                let mut names = BTreeSet::new();
                while let Some(key) = m.next_key::<String>()? {
                    if rows.len() == MAX_FIELDS + 6 || !names.insert(key.clone()) {
                        return Err(de::Error::custom("duplicate name or too many schema entries"));
                    }
                    rows.push((key, m.next_value()?));
                }
                Ok(Json::Object(rows))
            }
        }
        d.deserialize_any(Ordered)
    }
}

#[derive(Clone, Copy)]
enum Kind { Bool, Signed, Unsigned, Signed64, Unsigned64, Float32, Float64, Text, Bytes }

impl Kind {
    fn parse(name: String) -> Result<Self, &'static str> {
        match name.as_str() {
            "bool" => Ok(Self::Bool), "int32" => Ok(Self::Signed), "uint32" => Ok(Self::Unsigned),
            "int64" => Ok(Self::Signed64), "uint64" => Ok(Self::Unsigned64),
            "float32" => Ok(Self::Float32), "float64" => Ok(Self::Float64),
            "string" => Ok(Self::Text), "bytes" => Ok(Self::Bytes),
            _ => Err("unsupported ByteMsg233 type (expected bool, 32- or 64-bit ints/floats, string or bytes)"),
        }
    }

    fn ty(self) -> &'static str {
        match self {
            Self::Bool => "bool", Self::Signed => "int32", Self::Unsigned => "uint32",
            Self::Signed64 => "int64", Self::Unsigned64 => "uint64",
            Self::Float32 => "float32", Self::Float64 => "float64",
            Self::Text => "string", Self::Bytes => "bytes",
        }
    }

    fn zero(self) -> &'static str {
        match self {
            Self::Bool => "false", Self::Text => "\"\"",
            Self::Bytes => "Bytes.New(0)", Self::Float32 | Self::Float64 => "0.0", _ => "0",
        }
    }

    fn is_delimited(self) -> bool { matches!(self, Self::Text | Self::Bytes) }

    fn fixed(self) -> Option<(u64, u8)> {
        match self { Self::Float32 => Some((5, 4)), Self::Float64 => Some((1, 8)), _ => None }
    }
}

struct Field { name: String, kind: Kind, tag: u64 }
struct Schema { name: String, version: u64, packet_id: u64, fields: Vec<Field> }

fn identifier(name: &str) -> bool {
    name.len() <= 48 && name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn name_value(value: Json) -> Result<String, &'static str> {
    if let Json::Text(value) = value { Ok(value) } else { Err("expected a string") }
}

fn number(value: Json) -> Result<u64, &'static str> {
    if let Json::Number(value) = value { Ok(value) } else { Err("expected an unsigned integer") }
}

fn field(name: String, value: Json) -> Result<Field, &'static str> {
    if !identifier(&name) { return Err("unsupported ByteMsg233 field identifier"); }
    let mut tag = 0;
    let kind = match value {
        Json::Text(value) => Kind::parse(value)?,
        Json::Object(members) => {
            let mut kind = None;
            for (key, value) in members {
                match key.as_str() {
                    "type" => kind = Some(Kind::parse(name_value(value)?)?),
                    "tag" => {
                        tag = number(value)?;
                        if tag == 0 || tag > MAX_TAG { return Err("invalid explicit field tag"); }
                    }
                    "comment" => { name_value(value)?; }
                    _ => return Err("unsupported field metadata"),
                }
            }
            kind.ok_or("field lacks a type")?
        }
        _ => return Err("invalid field declaration"),
    };
    Ok(Field { name, kind, tag })
}

fn schema(value: Json) -> Result<Schema, &'static str> {
    let Json::Object(rows) = value else { return Err("expected one native ByteMsg233 JSON object"); };
    let mut version = 0;
    let mut found_version_tag = false;
    let mut selected = None;
    for (key, value) in rows {
        match key.as_str() {
            "schema" => { if name_value(value)? != "bymsg/v1" { return Err("expected schema bymsg/v1"); } found_version_tag = true; }
            "protocolVersion" => version = number(value)?,
            "package" => { name_value(value)?; }
            "$schema" | "namespace" | "enums" | "messages" => return Err("unsupported schema metadata or layout"),
            _ => {
                if selected.is_some() || !identifier(&key) { return Err("expected one supported message identifier"); }
                let Json::Object(members) = value else { return Err("expected a native message object"); };
                let mut packet_id = 0;
                let mut fields = Vec::new();
                let mut used = BTreeSet::new();
                for (key, value) in members {
                    match key.as_str() {
                        "packetId" => {
                            packet_id = number(value)?;
                            if packet_id > u32::MAX as u64 { return Err("packetId is outside the first slice"); }
                        }
                        "comment" => { name_value(value)?; }
                        "description" | "fields" => return Err("unsupported message metadata or layout"),
                        _ => {
                            let field = field(key, value)?;
                            if fields.len() >= MAX_FIELDS || field.tag != 0 && !used.insert(field.tag) {
                                return Err("duplicate field tag or too many fields");
                            }
                            fields.push(field);
                        }
                    }
                }
                if fields.is_empty() { return Err("at least one field is required"); }
                // Reserve all explicit tags before assigning missing ones in
                // original JSON field order. Emit in Go's numeric tag order.
                let mut next = 1;
                for field in &mut fields {
                    if field.tag != 0 { continue; }
                    while used.contains(&next) { next += 1; }
                    field.tag = next;
                    used.insert(next);
                }
                fields.sort_unstable_by_key(|field| field.tag);
                selected = Some((key, packet_id, fields));
            }
        }
    }
    if !found_version_tag { return Err("missing schema bymsg/v1"); }
    let (name, packet_id, fields) = selected.ok_or("missing native message")?;
    Ok(Schema { name, version, packet_id, fields })
}

fn scalar_write(kind: Kind, field: &str) -> (String, String) {
    match kind {
        Kind::Bool => ("1 as uint64".to_owned(), field.to_owned()),
        Kind::Signed => (format!("bmsg_zigzag({field})"), format!("{field} != 0")),
        Kind::Unsigned | Kind::Unsigned64 => (format!("{field} as uint64"), format!("{field} != 0")),
        Kind::Signed64 | Kind::Float32 | Kind::Float64 | Kind::Text | Kind::Bytes =>
            unreachable!("separately lowered field"),
    }
}

fn generate_append(out: &mut String, name: &str, fields: &[Field]) {
    writeln!(out, "\npub fn Append(data: bytes, offset: int32, value: {name}) -> int32 {{").unwrap();
    out.push_str("    if (offset < 0 || offset > data.Len()) { return -1; }\n    var size: int32 = 0;\n");
    for (i, f) in fields.iter().enumerate() {
        let field = format!("value.v_{}", f.name);
        if f.kind.is_delimited() {
            if matches!(f.kind, Kind::Text) {
                // Wang string.Len() counts Unicode scalars. This first guard
                // bounds any .AsBytes() allocation to at most 4 * 16384.
                writeln!(out, "    if ({field}.Len() > 16384) {{ return -1; }}\n    let bmsg_input_{i} = {field}.AsBytes();").unwrap();
            } else {
                writeln!(out, "    let bmsg_input_{i} = {field};").unwrap();
            }
            writeln!(out, "    let bmsg_len_{i} = bmsg_input_{i}.Len();\n    if (bmsg_len_{i} > 16384) {{ return -1; }}\n    if (bmsg_len_{i} != 0) {{ size += bmsg_width({} as uint64) + bmsg_width(bmsg_len_{i} as uint64) + bmsg_len_{i}; }}", f.tag * 8 + 2).unwrap();
        } else if let Some((wire, width)) = f.kind.fixed() {
            let (bits, sign) = if width == 4 { (32, 2147483648u64) } else { (64, 9223372036854775808) };
            writeln!(out, "    let bmsg_bits_{i} = Math.Float{bits}ToBits({field});\n    if (bmsg_nan{bits}(bmsg_bits_{i})) {{ return -1; }}\n    let bmsg_emit_{i} = bmsg_bits_{i} != 0 && bmsg_bits_{i} != {sign};\n    if (bmsg_emit_{i}) {{ size += bmsg_width({} as uint64) + {width}; }}", f.tag * 8 + wire).unwrap();
        } else if matches!(f.kind, Kind::Signed64) {
            writeln!(out, "    if ({field} != 0) {{ size += bmsg_width({} as uint64) + bmsg_zigzag64_width({field}); }}", f.tag * 8).unwrap();
        } else {
            let (raw, test) = scalar_write(f.kind, &field);
            writeln!(out, "    if ({test}) {{ size += bmsg_width({} as uint64) + bmsg_width({raw}); }}", f.tag * 8).unwrap();
        }
        out.push_str("    if (size > 16384) { return -1; }\n");
    }
    out.push_str("    if (size > data.Len() - offset) { return -1; }\n");
    // Opaque values may share the exact destination owner or alias another
    // field. Capture each before writing *any* headers or payloads.
    for (i, f) in fields.iter().enumerate() {
        if matches!(f.kind, Kind::Bytes) {
            writeln!(out, "    let bmsg_owned_{i} = bmsg_copy_payload(bmsg_input_{i}, 0, bmsg_len_{i});").unwrap();
        }
    }
    out.push_str("    var pos = offset;\n");
    for (i, f) in fields.iter().enumerate() {
        if f.kind.is_delimited() {
            let storage = if matches!(f.kind, Kind::Bytes) { "owned" } else { "input" };
            writeln!(out, "    if (bmsg_len_{i} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_len_{i} as uint64);\n        bmsg_store_payload(data, pos, bmsg_{storage}_{i});\n        pos += bmsg_len_{i};\n    }}", f.tag * 8 + 2).unwrap();
        } else if let Some((wire, width)) = f.kind.fixed() {
            let store = if width == 4 { format!("binary.write_le(data, pos, 4, bmsg_bits_{i} as int64)") }
                else { format!("binary.write_uint64_le(data, pos, bmsg_bits_{i})") };
            writeln!(out, "    if (bmsg_emit_{i}) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        {store};\n        pos += {width};\n    }}", f.tag * 8 + wire).unwrap();
        } else if matches!(f.kind, Kind::Signed64) {
            let field = format!("value.v_{}", f.name);
            writeln!(out, "    if ({field} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_varint(data, pos, {field});\n    }}", f.tag * 8).unwrap();
        } else {
            let field = format!("value.v_{}", f.name);
            let (raw, test) = scalar_write(f.kind, &field);
            writeln!(out, "    if ({test}) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, {raw});\n    }}", f.tag * 8).unwrap();
        }
    }
    out.push_str("    return pos;\n}\n");
}

fn generate(schema: Schema) -> String {
    let name = format!("ByteMsg_{}", schema.name);
    let mut out = String::from("// Generated by Wang from ByteMsg233 bymsg/v1. Do not edit.\n");
    out.push_str(RUNTIME);
    writeln!(out, "\npub fn ProtocolVersion() -> uint64 {{ return {}; }}", schema.version).unwrap();
    writeln!(out, "pub fn PacketId() -> uint32 {{ return {}; }}", schema.packet_id).unwrap();
    writeln!(out, "pub class {name} {{").unwrap();
    for f in &schema.fields { writeln!(out, "    v_{}: {};", f.name, f.kind.ty()).unwrap(); }
    writeln!(out, "}}\npub class Decoded {{\n    ok: bool;\n    value: {name};\n}}").unwrap();
    writeln!(out, "\nfn empty_message() -> {name} {{\n    return new {name} {{").unwrap();
    for f in &schema.fields { writeln!(out, "        v_{}: {},", f.name, f.kind.zero()).unwrap(); }
    out.push_str("    };\n}\n\nfn bad_message() -> Decoded { return new Decoded { ok: false, value: empty_message() }; }\n");
    generate_append(&mut out, &name, &schema.fields);
    out.push_str("\npub fn Decode(data: bytes, offset: int32, count: int32) -> Decoded {\n");
    out.push_str("    if (offset < 0 || count < 0 || count > 16384 || offset > data.Len() || count > data.Len() - offset) { return bad_message(); }\n    let stop = offset + count;\n    var pos = offset;\n    let value = empty_message();\n    while (pos < stop) {\n        let header = binary.read_uvarint_window(data, pos, stop - pos);\n        if (!header.ok || header.value < 8 || header.value > 4294967295) { return bad_message(); }\n        pos += header.size;\n        let key = header.value as int64;\n        let tag = key / 8;\n        let wire = key % 8;\n");
    for (i, f) in schema.fields.iter().enumerate() {
        let lead = if i == 0 { "if" } else { "} else if" };
        if f.kind.is_delimited() {
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return bad_message(); }}\n            let item = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!item.ok || item.value > ((stop - pos - item.size) as uint64)) {{ return bad_message(); }}\n            pos += item.size;\n            let count = item.value as int32;\n            let payload = bmsg_copy_payload(data, pos, count);\n            pos += count;", f.tag).unwrap();
            if matches!(f.kind, Kind::Text) {
                writeln!(out, "            if (!Bytes.IsValidUtf8(payload)) {{ return bad_message(); }}\n            value.v_{} = payload.AsString();", f.name).unwrap();
            } else {
                writeln!(out, "            value.v_{} = payload;", f.name).unwrap();
            }
            continue;
        }
        if let Some((wire, width)) = f.kind.fixed() {
            let (bits, reader) = if width == 4 { (32, "binary.read_le(data, pos, 4) as uint32") }
                else { (64, "binary.read_uint64_le(data, pos)") };
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != {wire} || stop - pos < {width}) {{ return bad_message(); }}\n            let raw = {reader};\n            if (bmsg_nan{bits}(raw)) {{ return bad_message(); }}\n            value.v_{} = Math.Float{bits}FromBits(raw);\n            pos += {width};", f.tag, f.name).unwrap();
            continue;
        }
        let (reader, limit, result) = match f.kind {
            Kind::Bool => ("read_uvarint_window", "", "item.value != 0"),
            Kind::Signed => ("read_varint_window", " || item.value < -2147483648 || item.value > 2147483647", "item.value as int32"),
            Kind::Unsigned => ("read_uvarint_window", " || item.value > 4294967295", "item.value as uint32"),
            Kind::Signed64 => ("read_varint_window", "", "item.value"),
            Kind::Unsigned64 => ("read_uvarint_window", "", "item.value"),
            Kind::Float32 | Kind::Float64 | Kind::Text | Kind::Bytes => unreachable!("separately lowered field"),
        };
        writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 0) {{ return bad_message(); }}\n            let item = binary.{reader}(data, pos, stop - pos);\n            if (!item.ok{limit}) {{ return bad_message(); }}\n            pos += item.size;\n            value.v_{} = {result};", f.tag, f.name).unwrap();
    }
    out.push_str("        } else {\n            pos = bmsg_skip(data, pos, stop, wire);\n            if (pos < 0) { return bad_message(); }\n        }\n    }\n    return new Decoded { ok: true, value: value };\n}\n");
    out
}

pub(super) fn run(path: &Path) -> Result<(), String> {
    let refused = |detail: &str| format!("E_BYTEMSG233: {detail}");
    if !path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(".bmsg.json")) {
        return Err(refused("expected one explicit .bmsg.json path"));
    }
    let pending = path.symlink_metadata().map_err(|_| refused("cannot inspect schema input"))?;
    if !pending.is_file() || pending.len() > MAX_SCHEMA as u64 { return Err(refused("expected a small regular schema file")); }
    let file = File::open(path).map_err(|_| refused("cannot open schema input"))?;
    let opened = file.metadata().map_err(|_| refused("cannot inspect opened schema input"))?;
    if !opened.is_file() || opened.len() != pending.len() { return Err(refused("schema changed before reading")); }
    let mut bytes = Vec::new();
    file.take(MAX_SCHEMA as u64 + 1).read_to_end(&mut bytes).map_err(|_| refused("cannot read schema input"))?;
    if bytes.len() as u64 != opened.len() || bytes.len() > MAX_SCHEMA { return Err(refused("schema changed while reading")); }
    let value: Json = serde_json::from_slice(&bytes).map_err(|e| refused(&e.to_string()))?;
    let source = generate(schema(value).map_err(refused)?);
    io::stdout().lock().write_all(source.as_bytes()).map_err(|_| refused("cannot write generated Wang source"))
}
