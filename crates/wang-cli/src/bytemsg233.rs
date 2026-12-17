//! Bounded adapter for the canonical ByteMsg233 native JSON schema.
//! Bounded flat messages with boolean, 32-/64-bit integers, fixed32/fixed64 floats, UTF-8 string, and bytes fields.
//! Compatibility source: neko233-com/bytemsg233 @ db7f9cf221cc10c3cad22632b0abbb1ba3451d0e.
//! Uses Wang's canonical varint decoder; overlong encodings are refused.
use serde::{de::{self, MapAccess, SeqAccess, Visitor}, Deserialize, Deserializer};
use std::{collections::{BTreeMap, BTreeSet}, fmt::{self, Write as _}, fs::File, io::{self, Read, Write}, path::Path};

const MAX_SCHEMA: usize = 32 * 1024;
const MAX_FIELDS: usize = 32;
const MAX_MESSAGES: usize = 8;
const MAX_ENUMS: usize = 8;
const MAX_ENUM_VALUES: usize = 32;
const MAX_COLLECTION_ITEMS: u16 = 256;
const MAX_MAP_KEY_BYTES: u16 = 2048;
const MAX_CHILD_FIELDS: usize = 4;
const MAX_LIST_LEAF_FIELDS: usize = 4;
// A leaf has only scalar fields: at most five header bytes and ten payload
// bytes per field, strictly bounded by the already validated schema cap.
const MAX_CHILD_BYTES: usize = MAX_FIELDS * 15;
const MAX_TOTAL_FIELDS: usize = 128;
const MAX_TAG: u64 = (1 << 29) - 1;
const RUNTIME: &str = include_str!("../../wang-core/stdlib/bytemsg233.wang");

enum Json {
    Number(u64),
    Signed(i64),
    Text(String),
    Array(Vec<Json>),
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
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<Json, E> { Ok(Json::Signed(n)) }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element()? {
                    if values.len() >= MAX_ENUM_VALUES {
                        return Err(de::Error::custom("too many enum ordinal labels"));
                    }
                    values.push(value);
                }
                Ok(Json::Array(values))
            }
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
enum Repeated { Bool, Signed, Unsigned, Signed64, Unsigned64, Text, Bytes, Float32, Float64, OpenEnum, Child(usize) }

impl Repeated {
    fn parse(name: &str, enums: &BTreeMap<String, i32>, messages: &[String]) -> Result<Self, &'static str> {
        match name.trim() {
            "bool" => Ok(Self::Bool), "int32" => Ok(Self::Signed), "uint32" => Ok(Self::Unsigned),
            "int64" => Ok(Self::Signed64), "uint64" => Ok(Self::Unsigned64),
            "string" => Ok(Self::Text), "bytes" => Ok(Self::Bytes),
            "float32" => Ok(Self::Float32), "float64" => Ok(Self::Float64),
            other if enums.contains_key(other) => Ok(Self::OpenEnum),
            other => messages.binary_search_by(|name| name.as_str().cmp(other))
                .map(Self::Child)
                .map_err(|_| "unsupported ByteMsg233 list item; expected a covered scalar, declared open enum or checked scalar child"),
        }
    }

    fn ty(self) -> &'static str {
        match self {
            Self::Bool => "List<bool>", Self::Signed | Self::OpenEnum => "List<int32>", Self::Unsigned => "List<uint32>",
            Self::Signed64 => "List<int64>", Self::Unsigned64 => "List<uint64>",
            Self::Text => "List<string>", Self::Bytes => "List<bytes>",
            Self::Float32 => "List<float32>", Self::Float64 => "List<float64>",
            Self::Child(_) => unreachable!("nominal list uses list_type"),
        }
    }

    fn is_delimited(self) -> bool { matches!(self, Self::Text | Self::Bytes) }

    fn fixed(self) -> Option<(u8, u8)> {
        match self { Self::Float32 => Some((32, 4)), Self::Float64 => Some((64, 8)), _ => None }
    }
}

#[derive(Clone, Copy)]
enum Kind { Bool, Signed, OpenEnum(i32), Unsigned, Signed64, Unsigned64, Float32, Float64, Text, Bytes, List(Repeated), MapU32I32, MapTextI32, Nested(usize) }

impl Kind {
    fn parse(name: String, enums: &BTreeMap<String, i32>, messages: &[String]) -> Result<Self, &'static str> {
        if let Some(inner) = name.strip_prefix("list<").and_then(|rest| rest.strip_suffix('>')) {
            return Repeated::parse(inner, enums, messages).map(Self::List);
        }
        if let Some(inner) = name.strip_prefix("map<").and_then(|rest| rest.strip_suffix('>')) {
            let (key, value) = inner.split_once(',').ok_or("expected ByteMsg233 map key and value types")?;
            return map_kind(key, value);
        }
        match name.as_str() {
            "bool" => Ok(Self::Bool), "int32" => Ok(Self::Signed), "uint32" => Ok(Self::Unsigned),
            "int64" => Ok(Self::Signed64), "uint64" => Ok(Self::Unsigned64),
            "float32" => Ok(Self::Float32), "float64" => Ok(Self::Float64),
            "string" => Ok(Self::Text), "bytes" => Ok(Self::Bytes),
            _ => {
                if let Some(&default) = enums.get(&name) { return Ok(Self::OpenEnum(default)); }
                messages.binary_search(&name).map(Self::Nested)
                    .map_err(|_| "unsupported ByteMsg233 type (expected a covered scalar, list, named enum or bounded child message)")
            }
        }
    }

    fn ty(self) -> &'static str {
        match self {
            Self::Bool => "bool", Self::Signed | Self::OpenEnum(_) => "int32", Self::Unsigned => "uint32",
            Self::Signed64 => "int64", Self::Unsigned64 => "uint64",
            Self::Float32 => "float32", Self::Float64 => "float64",
            Self::Text => "string", Self::Bytes => "bytes", Self::List(item) => item.ty(),
            Self::MapU32I32 => "Map<uint32, int32>",
            Self::MapTextI32 => "Map<string, int32>",
            Self::Nested(_) => unreachable!("qualified nominal child emitted separately"),
        }
    }

    fn zero(self) -> &'static str {
        match self {
            Self::Bool => "false", Self::Text => "\"\"",
            Self::Bytes => "Bytes.New(0)", Self::Float32 | Self::Float64 => "0.0",
            Self::OpenEnum(_) | Self::List(_) | Self::MapU32I32 | Self::MapTextI32 | Self::Nested(_) =>
                unreachable!("typed default prepared separately"), _ => "0",
        }
    }

    fn is_delimited(self) -> bool { matches!(self, Self::Text | Self::Bytes) }

    fn fixed(self) -> Option<(u64, u8)> {
        match self { Self::Float32 => Some((5, 4)), Self::Float64 => Some((1, 8)), _ => None }
    }

    fn child(self) -> Option<usize> {
        match self { Self::Nested(child) | Self::List(Repeated::Child(child)) => Some(child), _ => None }
    }
}

fn list_type(item: Repeated, all: &[Message]) -> String {
    match item {
        Repeated::Child(child) => format!("List<ByteMsg_{}>", all[child].name),
        primitive => primitive.ty().to_owned(),
    }
}

struct Field { name: String, kind: Kind, tag: u64 }
struct Message { name: String, packet_id: u64, fields: Vec<Field> }
struct EnumDef { name: String, values: Vec<(String, i32)> }
struct Schema { version: u64, messages: Vec<Message>, enums: Vec<EnumDef> }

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

fn map_kind(key: &str, value: &str) -> Result<Kind, &'static str> {
    match (key.trim(), value.trim()) {
        ("uint32", "int32") => Ok(Kind::MapU32I32),
        ("string", "int32") => Ok(Kind::MapTextI32),
        _ => Err("ByteMsg233 maps currently support map<uint32,int32> and map<string,int32>"),
    }
}

fn structured_map(value: Json) -> Result<Kind, &'static str> {
    let (key, ty) = match value {
        Json::Array(values) => {
            let mut pair = values.into_iter();
            let key = pair.next().ok_or("missing ByteMsg233 map key type")?;
            let ty = pair.next().ok_or("missing ByteMsg233 map value type")?;
            if pair.next().is_some() { return Err("expected exactly two ByteMsg233 map type names"); }
            (name_value(key)?, name_value(ty)?)
        }
        Json::Object(entries) => {
            let mut key = None;
            let mut ty = None;
            for (name, value) in entries {
                match name.as_str() {
                    "key" => key = Some(name_value(value)?),
                    "value" => ty = Some(name_value(value)?),
                    _ => return Err("unknown ByteMsg233 map type key"),
                }
            }
            (key.ok_or("missing ByteMsg233 map key type")?, ty.ok_or("missing ByteMsg233 map value type")?)
        }
        _ => return Err("expected ByteMsg233 map type pair or key/value object"),
    };
    map_kind(&key, &ty)
}

fn field(name: String, value: Json, enums: &BTreeMap<String, i32>, messages: &[String]) -> Result<Field, &'static str> {
    if !identifier(&name) { return Err("unsupported ByteMsg233 field identifier"); }
    let mut tag = 0;
    let kind = match value {
        Json::Text(value) => Kind::parse(value, enums, messages)?,
        Json::Object(members) => {
            let mut kind = None;
            for (key, value) in members {
                match key.as_str() {
                    "type" | "list" | "map" => {
                        if kind.is_some() { return Err("field cannot combine type, list, or map declarations"); }
                        kind = Some(match key.as_str() {
                            "map" => structured_map(value)?,
                            "list" => Kind::List(Repeated::parse(&name_value(value)?, enums, messages)?),
                            _ => Kind::parse(name_value(value)?, enums, messages)?,
                        });
                    }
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

fn enum_number(value: Json) -> Result<i32, &'static str> {
    let bounded = match value {
        Json::Number(value) => i32::try_from(value),
        Json::Signed(value) => i32::try_from(value),
        _ => return Err("enum values must be signed int32 integers"),
    };
    bounded.map_err(|_| "enum value is outside signed int32")
}

fn enum_description(value: Json) -> Result<(), &'static str> {
    let Json::Object(entries) = value else { return Err("invalid enum description"); };
    for (language, content) in entries {
        if !matches!(language.as_str(), "zh" | "en") { return Err("unsupported enum description language"); }
        name_value(content)?;
    }
    Ok(())
}

// Canonical native JSON tries an ordinal array and a direct numeric map
// before interpreting description/comment/values as structured metadata.
fn enum_values(value: Json, metadata: bool) -> Result<Vec<(String, i32)>, &'static str> {
    match value {
        Json::Array(labels) => labels.into_iter().enumerate()
            .map(|(ordinal, label)| Ok((name_value(label)?, ordinal as i32))).collect(),
        Json::Object(rows) => {
            let direct = rows.iter().all(|(_, value)| matches!(value, Json::Number(_) | Json::Signed(_)));
            let mut values = Vec::new();
            let mut wrapped = None;
            for (label, value) in rows {
                match (metadata && !direct, label.as_str()) {
                    (true, "description") => enum_description(value)?,
                    (true, "comment") => { name_value(value)?; }
                    (true, "values") => wrapped = Some(enum_values(value, false)?),
                    _ => values.push((label, enum_number(value)?)),
                }
            }
            if let Some(wrapped) = wrapped {
                if !values.is_empty() { return Err("enum cannot mix wrapped and inline values"); }
                Ok(wrapped)
            } else {
                Ok(values)
            }
        }
        _ => Err("expected an ordinal enum array or explicit value object"),
    }
}

fn enum_symbol(name: &str, label: &str) -> String { format!("Enum_{name}_{label}") }

fn parse_enums(value: Json) -> Result<Vec<EnumDef>, &'static str> {
    let Json::Object(rows) = value else { return Err("expected an enums object"); };
    if rows.len() > MAX_ENUMS { return Err("too many ByteMsg233 enums"); }
    let mut symbols = BTreeSet::new();
    let mut enums = Vec::new();
    for (name, value) in rows {
        if !identifier(&name) || Kind::parse(name.clone(), &BTreeMap::new(), &[]).is_ok() {
            return Err("invalid or reserved ByteMsg233 enum identifier");
        }
        let mut values = enum_values(value, true)?;
        if values.is_empty() || values.len() > MAX_ENUM_VALUES { return Err("invalid number of enum values"); }
        let mut numbers = BTreeSet::new();
        for (label, number) in &values {
            if !identifier(label) || !symbols.insert(enum_symbol(&name, label)) {
                return Err("invalid or colliding ByteMsg233 enum label");
            }
            if !numbers.insert(*number) { return Err("duplicate enum numeric value"); }
        }
        values.sort_unstable_by_key(|(_, number)| *number);
        enums.push(EnumDef { name, values });
    }
    enums.sort_unstable_by(|left, right| left.name.cmp(&right.name));
    Ok(enums)
}

fn schema(value: Json) -> Result<Schema, &'static str> {
    let Json::Object(mut rows) = value else { return Err("expected one native ByteMsg233 JSON object"); };
    let enums = if let Some(index) = rows.iter().position(|(key, _)| key == "enums") {
        parse_enums(rows.remove(index).1)?
    } else {
        Vec::new()
    };
    // Pinned Go DefaultEnumValue chooses the first numerically sorted
    // declaration, both for reset after decode and for omission on write.
    // parse_enums already rejects empty sets and sorts the declared values.
    let enum_defaults = enums.iter()
        .map(|definition| (definition.name.clone(), definition.values[0].1))
        .collect::<BTreeMap<_, _>>();
    // Use the same stable name order as the final message vector. This is
    // only name admission, not graph acceptance or codec generation.
    let mut message_names: Vec<_> = rows.iter()
        .map(|(key, _)| key)
        .filter(|key| !matches!(key.as_str(), "schema" | "protocolVersion" | "package" | "$schema" | "namespace" | "messages"))
        .cloned().collect();
    message_names.sort_unstable();
    let mut version = 0;
    let mut found_version_tag = false;
    let mut messages = Vec::new();
    let mut total_fields = 0;
    for (key, value) in rows {
        match key.as_str() {
            "schema" => { if name_value(value)? != "bymsg/v1" { return Err("expected schema bymsg/v1"); } found_version_tag = true; }
            "protocolVersion" => version = number(value)?,
            "package" => { name_value(value)?; }
            "$schema" | "namespace" | "messages" => return Err("unsupported schema metadata or layout"),
            _ => {
                if !identifier(&key) || enum_defaults.contains_key(&key)
                    || message_names.len() > 1 && Kind::parse(key.clone(), &BTreeMap::new(), &[]).is_ok()
                {
                    return Err("invalid or colliding ByteMsg233 message identifier");
                }
                if messages.len() >= MAX_MESSAGES { return Err("too many ByteMsg233 messages (maximum 8)"); }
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
                            let field = field(key, value, &enum_defaults, &message_names)?;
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
                total_fields += fields.len();
                if total_fields > MAX_TOTAL_FIELDS { return Err("too many schema fields across messages"); }
                messages.push(Message { name: key, packet_id, fields });
            }
        }
    }
    if !found_version_tag { return Err("missing schema bymsg/v1"); }
    if messages.is_empty() { return Err("missing native message"); }
    if messages.len() > 1 {
        let mut packet_ids = BTreeSet::new();
        if messages.iter().any(|message| message.packet_id == 0) {
            return Err("each message in a multi-message schema requires an explicit nonzero packetId");
        }
        if messages.iter().any(|message| !packet_ids.insert(message.packet_id)) {
            return Err("duplicate packetId in multi-message schema");
        }
        messages.sort_unstable_by(|left, right| left.name.cmp(&right.name));
    }
    for (owner, message) in messages.iter().enumerate() {
        let children: Vec<_> = message.fields.iter()
            .filter_map(|field| field.kind.child().map(|child| (field.kind, child))).collect();
        if children.len() > MAX_CHILD_FIELDS { return Err("too many nested ByteMsg233 fields"); }
        for (kind, child) in children {
            if child == owner { return Err("cyclic ByteMsg233 child"); }
            // An edge into any node with an outgoing edge exceeds depth 1.
            // This also rejects every non-self directed cycle.
            if messages[child].fields.iter().any(|field| field.kind.child().is_some()) {
                return Err("cyclic or deeper-than-one ByteMsg233 child");
            }
            if messages[child].fields.iter().any(|field| matches!(field.kind, Kind::Text | Kind::Bytes | Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32)) {
                return Err("nested ByteMsg233 child must be a scalar-only leaf");
            }
            if matches!(kind, Kind::List(Repeated::Child(_))) && messages[child].fields.len() > MAX_LIST_LEAF_FIELDS {
                return Err("repeated ByteMsg233 leaf has too many scalar fields");
            }
        }
    }
    Ok(Schema { version, messages, enums })
}

fn scalar_write(kind: Kind, field: &str) -> (String, String) {
    match kind {
        Kind::Bool => ("1 as uint64".to_owned(), field.to_owned()),
        Kind::Signed => (format!("bmsg_zigzag({field})"), format!("{field} != 0")),
        Kind::OpenEnum(default) => (format!("bmsg_zigzag({field})"), format!("{field} != {default}")),
        Kind::Unsigned | Kind::Unsigned64 => (format!("{field} as uint64"), format!("{field} != 0")),
        Kind::Signed64 | Kind::Float32 | Kind::Float64 | Kind::Text | Kind::Bytes | Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32 | Kind::Nested(_) =>
            unreachable!("separately lowered field"),
    }
}

fn generate_append(out: &mut String, append: &str, name: &str, fields: &[Field], all: &[Message]) {
    writeln!(out, "\npub fn {append}(data: bytes, offset: int32, value: {name}) -> int32 {{").unwrap();
    out.push_str("    if (offset < 0 || offset > data.Len()) { return -1; }\n    var size: int32 = 0;\n");
    if fields.iter().any(|field| matches!(field.kind, Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32)) {
        out.push_str("    var bmsg_total_items: int32 = 0;\n");
    }
    for (i, f) in fields.iter().enumerate() {
        let field = format!("value.v_{}", f.name);
        if let Kind::Nested(child) = f.kind {
            let leaf = &all[child].name;
            writeln!(out, "    var bmsg_child_{i} = Bytes.New(0);\n    var bmsg_child_len_{i}: int32 = 0;\n    if (value.Has_{0}) {{\n        bmsg_child_{i} = Bytes.New({MAX_CHILD_BYTES});\n        bmsg_child_len_{i} = Append_{leaf}(bmsg_child_{i}, 0, {field});\n        if (bmsg_child_len_{i} < 0) {{ return -1; }}\n        if (bmsg_child_len_{i} != 0) {{ size += bmsg_width({1} as uint64) + bmsg_width(bmsg_child_len_{i} as uint64) + bmsg_child_len_{i}; }}\n    }}", f.name, f.tag * 8 + 2).unwrap();
        } else if matches!(f.kind, Kind::MapTextI32) {
            // Bound count before snapshotting keys. String.Len() counts
            // scalars, so also cap and validate the actual raw UTF-8 bytes.
            // Capture each value once. Keep all allocations and sorting
            // strictly before any write to the caller's destination.
            writeln!(out, "    let bmsg_n_{i} = {field}.Len();\n    if (bmsg_n_{i} > {MAX_COLLECTION_ITEMS} - bmsg_total_items) {{ return -1; }}\n    bmsg_total_items += bmsg_n_{i};\n    let bmsg_keys_{i} = {field}.Keys();\n    if (bmsg_keys_{i}.Len() != bmsg_n_{i}) {{ return -1; }}\n    let bmsg_raw_keys_{i}: List<bytes> = List.New();\n    let bmsg_values_{i}: List<int32> = List.New();\n    var bmsg_body_{i} = bmsg_width(bmsg_n_{i} as uint64);\n    var bmsg_m_{i}: int32 = 0;\n    while (bmsg_m_{i} < bmsg_n_{i}) {{\n        let logical_key = bmsg_keys_{i}.Get(bmsg_m_{i});\n        if (logical_key.Len() > {MAX_MAP_KEY_BYTES}) {{ return -1; }}\n        let key = logical_key.AsBytes();\n        if (key.Len() > {MAX_MAP_KEY_BYTES} || !Bytes.IsValidUtf8(key)) {{ return -1; }}\n        let item = {field}.Get(logical_key);\n        bmsg_body_{i} += bmsg_width(key.Len() as uint64) + key.Len() + bmsg_width(bmsg_zigzag(item));\n        if (bmsg_body_{i} > 16384 - size) {{ return -1; }}\n        bmsg_raw_keys_{i}.Push(key);\n        bmsg_values_{i}.Push(item);\n        bmsg_m_{i} += 1;\n    }}\n    let bmsg_order_{i} = bmsg_sorted_key_indices(bmsg_raw_keys_{i});\n    if (bmsg_n_{i} != 0) {{ size += bmsg_width({} as uint64) + bmsg_width(bmsg_body_{i} as uint64) + bmsg_body_{i}; }}", f.tag * 8 + 2).unwrap();
        } else if matches!(f.kind, Kind::MapU32I32) {
            // Bound count before generating the key array; sort numerically
            // in-place, then freeze values. No destination mutation in sizing.
            writeln!(out, "    let bmsg_n_{i} = {field}.Len();\n    if (bmsg_n_{i} > {MAX_COLLECTION_ITEMS} - bmsg_total_items) {{ return -1; }}\n    bmsg_total_items += bmsg_n_{i};\n    let bmsg_keys_{i} = {field}.Keys();\n    if (bmsg_keys_{i}.Len() != bmsg_n_{i}) {{ return -1; }}\n    var bmsg_j_{i}: int32 = 1;\n    while (bmsg_j_{i} < bmsg_n_{i}) {{\n        let key = bmsg_keys_{i}.Get(bmsg_j_{i});\n        var rank = bmsg_j_{i};\n        while (rank > 0 && (bmsg_keys_{i}.Get(rank - 1) as int64) > (key as int64)) {{\n            bmsg_keys_{i}.Set(rank, bmsg_keys_{i}.Get(rank - 1));\n            rank -= 1;\n        }}\n        bmsg_keys_{i}.Set(rank, key);\n        bmsg_j_{i} += 1;\n    }}\n    let bmsg_values_{i}: List<int32> = List.New();\n    var bmsg_body_{i} = bmsg_width(bmsg_n_{i} as uint64);\n    var bmsg_m_{i}: int32 = 0;\n    while (bmsg_m_{i} < bmsg_n_{i}) {{\n        let key = bmsg_keys_{i}.Get(bmsg_m_{i});\n        let item = {field}.Get(key);\n        bmsg_values_{i}.Push(item);\n        bmsg_body_{i} += bmsg_width(key as uint64) + bmsg_width(bmsg_zigzag(item));\n        bmsg_m_{i} += 1;\n    }}\n    if (bmsg_n_{i} != 0) {{ size += bmsg_width({} as uint64) + bmsg_width(bmsg_body_{i} as uint64) + bmsg_body_{i}; }}", f.tag * 8 + 2).unwrap();
        } else if let Kind::List(item) = f.kind {
            writeln!(out, "    let bmsg_list_{i} = {field};\n    let bmsg_n_{i} = bmsg_list_{i}.Len();\n    if (bmsg_n_{i} > {MAX_COLLECTION_ITEMS} - bmsg_total_items) {{ return -1; }}\n    bmsg_total_items += bmsg_n_{i};\n    var bmsg_body_{i} = bmsg_width(bmsg_n_{i} as uint64);").unwrap();
            if let Repeated::Child(child) = item {
                let leaf = &all[child].name;
                let header = f.tag * 8 + 2;
                // Copy each exact scalar-child result before reusing the
                // bounded scratch; never stage a nominal pointer for output.
                writeln!(out, "    let bmsg_payloads_{i}: List<bytes> = List.New();\n    if (bmsg_n_{i} != 0) {{\n        let scratch = Bytes.New({MAX_CHILD_BYTES});\n        var j: int32 = 0;\n        while (j < bmsg_n_{i}) {{\n            let len = Append_{leaf}(scratch, 0, bmsg_list_{i}.Get(j));\n            if (len < 0 || len > {MAX_CHILD_BYTES}) {{ return -1; }}\n            let new_body = bmsg_body_{i} + bmsg_width(len as uint64) + len;\n            if (new_body + bmsg_width({header} as uint64) + bmsg_width(new_body as uint64) > 16384 - size) {{ return -1; }}\n            bmsg_body_{i} = new_body;\n            bmsg_payloads_{i}.Push(bmsg_copy_payload(scratch, 0, len));\n            j += 1;\n        }}\n    }}").unwrap();
            } else if matches!(item, Repeated::Bool) {
                writeln!(out, "    bmsg_body_{i} += bmsg_n_{i};").unwrap();
            } else if let Some((bits, width)) = item.fixed() {
                // Every list entry is present. Preserve signed zero and
                // infinity, but refuse NaN before any caller-buffer writes.
                let header = f.tag * 8 + 2;
                writeln!(out, "    bmsg_body_{i} += bmsg_n_{i} * {width};\n    if (bmsg_n_{i} != 0 && bmsg_body_{i} + bmsg_width({header} as uint64) + bmsg_width(bmsg_body_{i} as uint64) > 16384 - size) {{ return -1; }}\n    let bmsg_fixed_{i}: List<uint{bits}> = List.New();\n    var j_{i}: int32 = 0;\n    while (j_{i} < bmsg_n_{i}) {{\n        let raw = Math.Float{bits}ToBits(bmsg_list_{i}.Get(j_{i}));\n        if (bmsg_nan{bits}(raw)) {{ return -1; }}\n        bmsg_fixed_{i}.Push(raw);\n        j_{i} += 1;\n    }}").unwrap();
            } else if item.is_delimited() {
                // Charge the complete field's byte budget before capturing each
                // item. Blob elements can alias the caller's output or siblings.
                let header = f.tag * 8 + 2;
                let measure = if matches!(item, Repeated::Text) { "bmsg_bounded_utf8_width(item, left - 1)" } else { "item.Len()" };
                let capture = if matches!(item, Repeated::Text) { "item.AsBytes()" } else { "bmsg_copy_payload(item, 0, len)" };
                let validate = if matches!(item, Repeated::Text) {
                    "        if (captured.Len() != len || !Bytes.IsValidUtf8(captured)) { return -1; }\n"
                } else { "" };
                writeln!(out, "    let bmsg_payloads_{i}: List<bytes> = List.New();\n    var j_{i}: int32 = 0;\n    while (j_{i} < bmsg_n_{i}) {{\n        let left = 16384 - size - bmsg_body_{i};\n        if (left < 1) {{ return -1; }}\n        let item = bmsg_list_{i}.Get(j_{i});\n        let len = {measure};\n        if (len < 0 || len >= left) {{ return -1; }}\n        let new_body = bmsg_body_{i} + bmsg_width(len as uint64) + len;\n        if (new_body + bmsg_width({header} as uint64) + bmsg_width(new_body as uint64) > 16384 - size) {{ return -1; }}\n        bmsg_body_{i} = new_body;\n        let captured = {capture};\n{validate}        bmsg_payloads_{i}.Push(captured);\n        j_{i} += 1;\n    }}").unwrap();
            } else {
                let width = match item {
                    Repeated::Signed | Repeated::OpenEnum => format!("bmsg_width(bmsg_zigzag(bmsg_list_{i}.Get(j)))"),
                    Repeated::Signed64 => format!("bmsg_zigzag64_width(bmsg_list_{i}.Get(j))"),
                    _ => format!("bmsg_width(bmsg_list_{i}.Get(j) as uint64)"),
                };
                writeln!(out, "    var j_{i}: int32 = 0;\n    while (j_{i} < bmsg_n_{i}) {{\n        let j = j_{i};\n        bmsg_body_{i} += {width};\n        j_{i} += 1;\n    }}").unwrap();
            }
            writeln!(out, "    if (bmsg_n_{i} != 0) {{ size += bmsg_width({} as uint64) + bmsg_width(bmsg_body_{i} as uint64) + bmsg_body_{i}; }}", f.tag * 8 + 2).unwrap();
        } else if f.kind.is_delimited() {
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
        if let Kind::Nested(_) = f.kind {
            writeln!(out, "    if (bmsg_child_len_{i} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_child_len_{i} as uint64);\n        bmsg_store_prefix(data, pos, bmsg_child_{i}, bmsg_child_len_{i});\n        pos += bmsg_child_len_{i};\n    }}", f.tag * 8 + 2).unwrap();
        } else if matches!(f.kind, Kind::MapTextI32) {
            writeln!(out, "    if (bmsg_n_{i} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_body_{i} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_n_{i} as uint64);\n        var j: int32 = 0;\n        while (j < bmsg_n_{i}) {{\n            let rank = bmsg_order_{i}.Get(j);\n            let key = bmsg_raw_keys_{i}.Get(rank);\n            pos += binary.put_uvarint(data, pos, key.Len() as uint64);\n            bmsg_store_payload(data, pos, key);\n            pos += key.Len();\n            pos += binary.put_uvarint(data, pos, bmsg_zigzag(bmsg_values_{i}.Get(rank)));\n            j += 1;\n        }}\n    }}", f.tag * 8 + 2).unwrap();
        } else if matches!(f.kind, Kind::MapU32I32) {
            writeln!(out, "    if (bmsg_n_{i} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_body_{i} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_n_{i} as uint64);\n        var j: int32 = 0;\n        while (j < bmsg_n_{i}) {{\n            pos += binary.put_uvarint(data, pos, bmsg_keys_{i}.Get(j) as uint64);\n            pos += binary.put_uvarint(data, pos, bmsg_zigzag(bmsg_values_{i}.Get(j)));\n            j += 1;\n        }}\n    }}", f.tag * 8 + 2).unwrap();
        } else if let Kind::List(item) = f.kind {
            let value = format!("bmsg_list_{i}.Get(j)");
            let write_item = match item {
                Repeated::Bool => format!("            pos += binary.put_uvarint(data, pos, bmsg_bool_word({value}));\n"),
                Repeated::Signed | Repeated::OpenEnum => format!("            pos += binary.put_uvarint(data, pos, bmsg_zigzag({value}));\n"),
                Repeated::Float32 => format!("            binary.write_le(data, pos, 4, bmsg_fixed_{i}.Get(j) as int64);\n            pos += 4;\n"),
                Repeated::Float64 => format!("            binary.write_uint64_le(data, pos, bmsg_fixed_{i}.Get(j));\n            pos += 8;\n"),
                Repeated::Unsigned => format!("            pos += binary.put_uvarint(data, pos, {value} as uint64);\n"),
                Repeated::Signed64 => format!("            pos += binary.put_varint(data, pos, {value});\n"),
                Repeated::Unsigned64 => format!("            pos += binary.put_uvarint(data, pos, {value});\n"),
                Repeated::Text | Repeated::Bytes | Repeated::Child(_) => format!(
                    "            let payload = bmsg_payloads_{i}.Get(j);\n            pos += binary.put_uvarint(data, pos, payload.Len() as uint64);\n            bmsg_store_payload(data, pos, payload);\n            pos += payload.Len();\n"
                ),
            };
            writeln!(out, "    if (bmsg_n_{i} != 0) {{\n        pos += binary.put_uvarint(data, pos, {} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_body_{i} as uint64);\n        pos += binary.put_uvarint(data, pos, bmsg_n_{i} as uint64);\n        var j: int32 = 0;\n        while (j < bmsg_n_{i}) {{\n{write_item}            j += 1;\n        }}\n    }}", f.tag * 8 + 2).unwrap();
        } else if f.kind.is_delimited() {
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
    let mut out = String::from("// Generated by Wang from ByteMsg233 bymsg/v1. Do not edit.\n");
    out.push_str(RUNTIME);
    writeln!(out, "\npub fn ProtocolVersion() -> uint64 {{ return {}; }}", schema.version).unwrap();
    for definition in &schema.enums {
        for (label, number) in &definition.values {
            writeln!(out, "pub let {}: int32 = {number};", enum_symbol(&definition.name, label)).unwrap();
        }
    }
    let named = schema.messages.len() > 1;
    // Emit leaves before parents so nominal fields never rely on the
    // declaration order of the input JSON. Field/tag order stays intact.
    for nested in [false, true] {
        for message in &schema.messages {
            if message.fields.iter().any(|field| field.kind.child().is_some()) == nested {
                generate_message(&mut out, message, named, &schema.messages);
            }
        }
    }
    out
}

fn generate_message(out: &mut String, message: &Message, named: bool, all: &[Message]) {
    let name = format!("ByteMsg_{}", message.name);
    let suffix = if named { format!("_{}", message.name) } else { String::new() };
    let decoded = format!("Decoded{suffix}");
    let empty = format!("empty_message{suffix}");
    let bad = format!("bad_message{suffix}");
    writeln!(out, "pub fn PacketId{suffix}() -> uint32 {{ return {}; }}", message.packet_id).unwrap();
    writeln!(out, "pub class {name} {{").unwrap();
    for f in &message.fields {
        if let Kind::Nested(child) = f.kind {
            writeln!(out, "    Has_{0}: bool;\n    v_{0}: ByteMsg_{1};", f.name, all[child].name).unwrap();
        } else if let Kind::List(item) = f.kind {
            writeln!(out, "    v_{}: {};", f.name, list_type(item, all)).unwrap();
        } else {
            writeln!(out, "    v_{}: {};", f.name, f.kind.ty()).unwrap();
        }
    }
    writeln!(out, "}}\npub class {decoded} {{\n    ok: bool;\n    value: {name};\n}}").unwrap();
    writeln!(out, "\nfn {empty}() -> {name} {{").unwrap();
    for (i, f) in message.fields.iter().enumerate() {
        if let Kind::List(item) = f.kind {
            writeln!(out, "    let bmsg_default_{i}: {} = List.New();", list_type(item, all)).unwrap();
        } else if matches!(f.kind, Kind::MapU32I32 | Kind::MapTextI32) {
            writeln!(out, "    let bmsg_default_{i}: {} = Map.New();", f.kind.ty()).unwrap();
        }
    }
    writeln!(out, "    return new {name} {{").unwrap();
    for (i, f) in message.fields.iter().enumerate() {
        let default = match f.kind {
            Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32 => format!("bmsg_default_{i}"),
            Kind::Nested(child) => {
                writeln!(out, "        Has_{}: false,", f.name).unwrap();
                format!("empty_message_{}()", all[child].name)
            }
            Kind::OpenEnum(default) => default.to_string(),
            _ => f.kind.zero().to_owned(),
        };
        writeln!(out, "        v_{}: {default},", f.name).unwrap();
    }
    writeln!(out, "    }};\n}}\n\nfn {bad}() -> {decoded} {{ return new {decoded} {{ ok: false, value: {empty}() }}; }}").unwrap();
    generate_append(out, &format!("Append{suffix}"), &name, &message.fields, all);
    writeln!(out, "\npub fn Decode{suffix}(data: bytes, offset: int32, count: int32) -> {decoded} {{").unwrap();
    if message.fields.iter().any(|field| matches!(field.kind, Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32)) {
        out.push_str("    var bmsg_total_items: int32 = 0;\n");
    }
    writeln!(out, "    if (offset < 0 || count < 0 || count > 16384 || offset > data.Len() || count > data.Len() - offset) {{ return {bad}(); }}\n    let stop = offset + count;\n    var pos = offset;\n    let value = {empty}();\n    while (pos < stop) {{\n        let header = binary.read_uvarint_window(data, pos, stop - pos);\n        if (!header.ok || header.value < 8 || header.value > 4294967295) {{ return {bad}(); }}\n        pos += header.size;\n        let key = header.value as int64;\n        let tag = key / 8;\n        let wire = key % 8;").unwrap();
    for (i, f) in message.fields.iter().enumerate() {
        let lead = if i == 0 { "if" } else { "} else if" };
        if let Kind::Nested(child) = f.kind {
            let leaf = &all[child].name;
            writeln!(out, "        {lead} (tag == {0}) {{\n            if (wire != 2 || value.Has_{1}) {{ return {bad}(); }}\n            let span = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!span.ok || span.value > {MAX_CHILD_BYTES} || span.value > ((stop - pos - span.size) as uint64)) {{ return {bad}(); }}\n            pos += span.size;\n            let child_size = span.value as int32;\n            let child = Decode_{leaf}(data, pos, child_size);\n            if (!child.ok) {{ return {bad}(); }}\n            value.Has_{1} = true;\n            value.v_{1} = child.value;\n            pos += child_size;", f.tag, f.name).unwrap();
            continue;
        }
        if matches!(f.kind, Kind::MapTextI32) {
            // Bound every raw pair and each key window before allocation;
            // identity is its exact valid UTF-8 bytes, never normalized.
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return {bad}(); }}\n            let span = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!span.ok || span.value > ((stop - pos - span.size) as uint64)) {{ return {bad}(); }}\n            pos += span.size;\n            let sub_end = pos + (span.value as int32);\n            let pairs = binary.read_uvarint_window(data, pos, sub_end - pos);\n            if (!pairs.ok || pairs.value > (({MAX_COLLECTION_ITEMS} - bmsg_total_items) as uint64) || pairs.value > (((sub_end - pos - pairs.size) / 2) as uint64)) {{ return {bad}(); }}\n            pos += pairs.size;\n            let count = pairs.value as int32;\n            bmsg_total_items += count;\n            let map: Map<string, int32> = Map.New();\n            var j: int32 = 0;\n            while (j < count) {{\n                let len = binary.read_uvarint_window(data, pos, sub_end - pos);\n                if (!len.ok || len.value > {MAX_MAP_KEY_BYTES} || len.value > ((sub_end - pos - len.size) as uint64)) {{ return {bad}(); }}\n                pos += len.size;\n                let key = bmsg_copy_payload(data, pos, len.value as int32);\n                if (!Bytes.IsValidUtf8(key)) {{ return {bad}(); }}\n                pos += len.value as int32;\n                let item = binary.read_varint_window(data, pos, sub_end - pos);\n                if (!item.ok || item.value < -2147483648 || item.value > 2147483647) {{ return {bad}(); }}\n                pos += item.size;\n                map.Set(key.AsString(), item.value as int32);\n                j += 1;\n            }}\n            if (pos != sub_end) {{ return {bad}(); }}\n            value.v_{} = map;", f.tag, f.name).unwrap();
            continue;
        }
        if matches!(f.kind, Kind::MapU32I32) {
            // Exact counted pairs in a bounded wire-2 region. Every pair,
            // including duplicates, is charged before any map allocation.
            // Go updates the last value for duplicate keys and replaces
            // the whole map when another field occurrence arrives.
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return {bad}(); }}\n            let span = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!span.ok || span.value > ((stop - pos - span.size) as uint64)) {{ return {bad}(); }}\n            pos += span.size;\n            let sub_end = pos + (span.value as int32);\n            let pairs = binary.read_uvarint_window(data, pos, sub_end - pos);\n            if (!pairs.ok || pairs.value > (({MAX_COLLECTION_ITEMS} - bmsg_total_items) as uint64) || pairs.value > (((sub_end - pos - pairs.size) / 2) as uint64)) {{ return {bad}(); }}\n            pos += pairs.size;\n            let count = pairs.value as int32;\n            bmsg_total_items += count;\n            let map: Map<uint32, int32> = Map.New();\n            var j: int32 = 0;\n            while (j < count) {{\n                let key = binary.read_uvarint_window(data, pos, sub_end - pos);\n                if (!key.ok || key.value > 4294967295) {{ return {bad}(); }}\n                pos += key.size;\n                let item = binary.read_varint_window(data, pos, sub_end - pos);\n                if (!item.ok || item.value < -2147483648 || item.value > 2147483647) {{ return {bad}(); }}\n                pos += item.size;\n                map.Set(key.value as uint32, item.value as int32);\n                j += 1;\n            }}\n            if (pos != sub_end) {{ return {bad}(); }}\n            value.v_{} = map;", f.tag, f.name).unwrap();
            continue;
        }
        if let Kind::List(Repeated::Child(child)) = f.kind {
            let leaf = &all[child].name;
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return {bad}(); }}\n            let span = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!span.ok || span.value > ((stop - pos - span.size) as uint64)) {{ return {bad}(); }}\n            pos += span.size;\n            let sub_end = pos + (span.value as int32);\n            let items = binary.read_uvarint_window(data, pos, sub_end - pos);\n            if (!items.ok || items.value > (({MAX_COLLECTION_ITEMS} - bmsg_total_items) as uint64) || items.value > ((sub_end - pos - items.size) as uint64)) {{ return {bad}(); }}\n            pos += items.size;\n            let count = items.value as int32;\n            bmsg_total_items += count;\n            let list: List<ByteMsg_{leaf}> = List.New();\n            var j: int32 = 0;\n            while (j < count) {{\n                let span = binary.read_uvarint_window(data, pos, sub_end - pos);\n                if (!span.ok || span.value > {MAX_CHILD_BYTES} || span.value > ((sub_end - pos - span.size) as uint64)) {{ return {bad}(); }}\n                pos += span.size;\n                let len = span.value as int32;\n                let child = Decode_{leaf}(data, pos, len);\n                if (!child.ok) {{ return {bad}(); }}\n                list.Push(child.value);\n                pos += len;\n                j += 1;\n            }}\n            if (pos != sub_end) {{ return {bad}(); }}\n            value.v_{} = list;", f.tag, f.name).unwrap();
            continue;
        }
        if let Kind::List(item) = f.kind {
            let fixed_window = item.fixed().map_or_else(String::new, |(_, width)|
                format!("            if (sub_end - pos != count * {width}) {{ return {bad}(); }}\n")
            );
            let read_item = if let Some((bits, width)) = item.fixed() {
                let reader = if width == 4 { "binary.read_le(data, pos, 4) as uint32" }
                    else { "binary.read_uint64_le(data, pos)" };
                format!("                let raw = {reader};\n                if (bmsg_nan{bits}(raw)) {{ return {bad}(); }}\n                list.Push(Math.Float{bits}FromBits(raw));\n                pos += {width};\n")
            } else if item.is_delimited() {
                let push = if matches!(item, Repeated::Text) {
                    format!("                if (!Bytes.IsValidUtf8(payload)) {{ return {bad}(); }}\n                list.Push(payload.AsString());\n")
                } else { "                list.Push(payload);\n".to_owned() };
                format!("                let len = binary.read_uvarint_window(data, pos, sub_end - pos);\n                if (!len.ok || len.value > ((sub_end - pos - len.size) as uint64)) {{ return {bad}(); }}\n                pos += len.size;\n                let payload = bmsg_copy_payload(data, pos, len.value as int32);\n                pos += len.value as int32;\n{push}")
            } else {
                let (reader, limit, value) = match item {
                    Repeated::Bool => ("read_uvarint_window", "", "item.value != 0"),
                    Repeated::Signed | Repeated::OpenEnum => ("read_varint_window", " || item.value < -2147483648 || item.value > 2147483647", "item.value as int32"),
                    Repeated::Unsigned => ("read_uvarint_window", " || item.value > 4294967295", "item.value as uint32"),
                    Repeated::Signed64 => ("read_varint_window", "", "item.value"),
                    Repeated::Unsigned64 => ("read_uvarint_window", "", "item.value"),
                    Repeated::Text | Repeated::Bytes | Repeated::Float32 | Repeated::Float64 | Repeated::Child(_) => unreachable!("handled above"),
                };
                format!("                let item = binary.{reader}(data, pos, sub_end - pos);\n                if (!item.ok{limit}) {{ return {bad}(); }}\n                pos += item.size;\n                list.Push({value});\n")
            };
            // Count and every item stay inside the proved child window. A
            // repeated occurrence replaces the previous list, as pinned Go
            // does; all occurrences share the same aggregate item budget.
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return {bad}(); }}\n            let span = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!span.ok || span.value > ((stop - pos - span.size) as uint64)) {{ return {bad}(); }}\n            pos += span.size;\n            let sub_end = pos + (span.value as int32);\n            let items = binary.read_uvarint_window(data, pos, sub_end - pos);\n            if (!items.ok || items.value > (({MAX_COLLECTION_ITEMS} - bmsg_total_items) as uint64) || items.value > ((sub_end - pos - items.size) as uint64)) {{ return {bad}(); }}\n            pos += items.size;\n            let count = items.value as int32;\n            bmsg_total_items += count;\n{fixed_window}            let list: {} = List.New();\n            var j: int32 = 0;\n            while (j < count) {{\n{read_item}                j += 1;\n            }}\n            if (pos != sub_end) {{ return {bad}(); }}\n            value.v_{} = list;", f.tag, item.ty(), f.name).unwrap();
            continue;
        }
        if f.kind.is_delimited() {
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 2) {{ return {bad}(); }}\n            let item = binary.read_uvarint_window(data, pos, stop - pos);\n            if (!item.ok || item.value > ((stop - pos - item.size) as uint64)) {{ return {bad}(); }}\n            pos += item.size;\n            let count = item.value as int32;\n            let payload = bmsg_copy_payload(data, pos, count);\n            pos += count;", f.tag).unwrap();
            if matches!(f.kind, Kind::Text) {
                writeln!(out, "            if (!Bytes.IsValidUtf8(payload)) {{ return {bad}(); }}\n            value.v_{} = payload.AsString();", f.name).unwrap();
            } else {
                writeln!(out, "            value.v_{} = payload;", f.name).unwrap();
            }
            continue;
        }
        if let Some((wire, width)) = f.kind.fixed() {
            let (bits, reader) = if width == 4 { (32, "binary.read_le(data, pos, 4) as uint32") }
                else { (64, "binary.read_uint64_le(data, pos)") };
            writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != {wire} || stop - pos < {width}) {{ return {bad}(); }}\n            let raw = {reader};\n            if (bmsg_nan{bits}(raw)) {{ return {bad}(); }}\n            value.v_{} = Math.Float{bits}FromBits(raw);\n            pos += {width};", f.tag, f.name).unwrap();
            continue;
        }
        let (reader, limit, result) = match f.kind {
            Kind::Bool => ("read_uvarint_window", "", "item.value != 0"),
            Kind::Signed | Kind::OpenEnum(_) => ("read_varint_window", " || item.value < -2147483648 || item.value > 2147483647", "item.value as int32"),
            Kind::Unsigned => ("read_uvarint_window", " || item.value > 4294967295", "item.value as uint32"),
            Kind::Signed64 => ("read_varint_window", "", "item.value"),
            Kind::Unsigned64 => ("read_uvarint_window", "", "item.value"),
            Kind::Float32 | Kind::Float64 | Kind::Text | Kind::Bytes | Kind::List(_) | Kind::MapU32I32 | Kind::MapTextI32 | Kind::Nested(_) =>
                unreachable!("separately lowered field"),
        };
        writeln!(out, "        {lead} (tag == {}) {{\n            if (wire != 0) {{ return {bad}(); }}\n            let item = binary.{reader}(data, pos, stop - pos);\n            if (!item.ok{limit}) {{ return {bad}(); }}\n            pos += item.size;\n            value.v_{} = {result};", f.tag, f.name).unwrap();
    }
    writeln!(out, "        }} else {{\n            pos = bmsg_skip(data, pos, stop, wire);\n            if (pos < 0) {{ return {bad}(); }}\n        }}\n    }}\n    return new {decoded} {{ ok: true, value: value }};\n}}").unwrap();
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
