//! Bounded, explicit host record wire format. Never uses the VM's object
//! image, checked type keys, host handles, hot defaults, or package ABI.

use std::collections::BTreeMap;

use crate::checker::{CheckedProject, StructDef};
use crate::hot_schema::{read_record, valid_id, Schema};
use crate::types::{FloatTy, IntTy, Type, UIntTy};
use crate::value::{Obj, Value};

const MAGIC: &[u8] = b"WNGR\x01";
pub const MAX_RECORD_BYTES: usize = 1_048_576;
pub(crate) const MAX_FIELDS: usize = 1024;

fn select<'a>(
    project: &'a CheckedProject,
    id: &str,
) -> Result<(&'a StructDef, Schema<'a>), String> {
    if !valid_id(id) {
        return Err("invalid expected record schema id".into());
    }
    let mut selected = None;
    for def in project.structs.values() {
        let Some(schema) = read_record(def).map_err(|(_, message)| message)? else {
            continue;
        };
        if schema.id == id {
            if selected.replace((def, schema)).is_some() {
                return Err(format!("ambiguous record schema id `{id}`"));
            }
        }
    }
    selected.ok_or_else(|| format!("record schema `{id}` is not installed"))
}

/// Compare published declarations before releasing a new record writer.
/// Individual record bytes cannot authenticate the producer's schema history.
pub fn verify_evolution(
    previous: &CheckedProject,
    next: &CheckedProject,
    id: &str,
) -> Result<(), String> {
    let (_, old) = select(previous, id)?;
    let (_, new) = select(next, id)?;
    if new.version < old.version {
        return Err("record schema version downgraded".into());
    }
    for id in &old.reserved {
        if !new.reserved.contains(id) {
            return Err(format!(
                "record field id {id} was reused or not kept reserved"
            ));
        }
    }
    for (id, field) in &old.fields {
        if let Some(next) = new.fields.get(id) {
            if field.ty != next.ty {
                return Err(format!("record field id {id} changed type"));
            }
        } else if !new.reserved.contains(id) {
            return Err(format!("removed record field id {id} must become reserved"));
        }
    }
    if new.version == old.version
        && (new.fields.len() != old.fields.len() || new.reserved != old.reserved)
    {
        return Err("record shape changed without increasing its version".into());
    }
    Ok(())
}

fn wire_type(tag: u8) -> Option<Type> {
    Some(match tag {
        1 => Type::Bool,
        2 => Type::Int(IntTy::I8),
        3 => Type::Int(IntTy::I16),
        4 => Type::Int(IntTy::I32),
        5 => Type::Int(IntTy::I64),
        6 => Type::UInt(UIntTy::U8),
        7 => Type::UInt(UIntTy::U16),
        8 => Type::UInt(UIntTy::U32),
        9 => Type::UInt(UIntTy::U64),
        10 => Type::Float(FloatTy::F32),
        11 => Type::Float(FloatTy::F64),
        12 => Type::Str,
        _ => return None,
    })
}

fn encode_field(out: &mut Vec<u8>, id: u32, ty: &Type, value: &Value) -> Result<(), String> {
    let fixed;
    let (tag, bytes): (u8, &[u8]) = match (ty, value) {
        (Type::Bool, Value::Bool(v)) => {
            fixed = u64::from(*v).to_le_bytes();
            (1, &fixed[..1])
        }
        (Type::Int(width), Value::Int(v)) if width.wrap(*v) == *v => {
            fixed = v.to_le_bytes();
            let len = width.bits() as usize / 8;
            (2 + len.ilog2() as u8, &fixed[..len])
        }
        (Type::UInt(width), Value::UInt(v)) if width.wrap(*v) == *v => {
            fixed = v.to_le_bytes();
            let len = width.bits() as usize / 8;
            (6 + len.ilog2() as u8, &fixed[..len])
        }
        (Type::Float(FloatTy::F32), Value::Float(v))
            if v.is_finite() && f64::from(*v as f32) == *v =>
        {
            fixed = u64::from((*v as f32).to_bits()).to_le_bytes();
            (10, &fixed[..4])
        }
        (Type::Float(FloatTy::F64), Value::Float(v)) if v.is_finite() => {
            fixed = v.to_bits().to_le_bytes();
            (11, &fixed)
        }
        (Type::Str, Value::Str(v)) => (12, v.as_bytes()),
        _ => return Err(format!("record field id {id}: invalid value for {ty}")),
    };
    if bytes.len() > MAX_RECORD_BYTES.saturating_sub(out.len()).saturating_sub(9)
        || out.len() > MAX_RECORD_BYTES - 9
    {
        return Err("record exceeds the byte limit".into());
    }
    out.extend_from_slice(&id.to_le_bytes());
    out.push(tag);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn decode_field(id: u32, ty: &Type, payload: &[u8]) -> Result<Value, String> {
    let invalid = || format!("record field id {id}: invalid payload for {ty}");
    match ty {
        Type::Bool => match payload {
            [0] => Ok(Value::Bool(false)),
            [1] => Ok(Value::Bool(true)),
            _ => Err(invalid()),
        },
        Type::Int(width) if payload.len() == width.bits() as usize / 8 => {
            // The supported widths are all positive. Sign-extend the narrow payload.
            let mut bytes = [if payload[payload.len() - 1] & 0x80 != 0 {
                0xff
            } else {
                0
            }; 8];
            bytes[..payload.len()].copy_from_slice(payload);
            Ok(Value::Int(i64::from_le_bytes(bytes)))
        }
        Type::UInt(width) if payload.len() == width.bits() as usize / 8 => {
            let mut bytes = [0; 8];
            bytes[..payload.len()].copy_from_slice(payload);
            Ok(Value::UInt(u64::from_le_bytes(bytes)))
        }
        Type::Float(FloatTy::F32) => {
            let value = f32::from_le_bytes(payload.try_into().map_err(|_| invalid())?);
            if !value.is_finite() {
                return Err(invalid());
            }
            Ok(Value::Float(f64::from(value)))
        }
        Type::Float(FloatTy::F64) => {
            let value = f64::from_le_bytes(payload.try_into().map_err(|_| invalid())?);
            if !value.is_finite() {
                return Err(invalid());
            }
            Ok(Value::Float(value))
        }
        Type::Str => Ok(Value::str(
            std::str::from_utf8(payload).map_err(|_| invalid())?,
        )),
        _ => Err(invalid()),
    }
}

/// Export one initialized typed global. Empty module refers to the entry
/// module; otherwise use an exact checked module path, never a short name.
pub fn export_global(
    project: &CheckedProject,
    globals: &std::collections::HashMap<String, Value>,
    module: &str,
    name: &str,
) -> Result<Vec<u8>, String> {
    let module = if module.is_empty() {
        project.entry
    } else {
        project
            .modules
            .iter()
            .find(|m| m.path == module)
            .ok_or_else(|| format!("record module `{module}` is not installed"))?
            .id
    };
    let key = format!("m{module}::{name}");
    let global = project
        .globals
        .get(&key)
        .ok_or_else(|| format!("record global `{name}` is not installed"))?;
    let Type::Struct(class) = &global.ty else {
        return Err("record global must be a marked class".into());
    };
    let def = project
        .structs
        .get(class)
        .ok_or("record global class is not installed")?;
    let schema = read_record(def)
        .map_err(|(_, message)| message)?
        .ok_or("record global class requires @WangRecord")?;
    let Some(Value::Obj(value)) = globals.get(&key) else {
        return Err("record global has no initialized class value".into());
    };
    let value = value
        .try_borrow()
        .map_err(|_| "record global is currently being modified")?;
    if value.key != def.key || value.name != def.name || value.fields.len() != schema.fields.len() {
        return Err("record global does not match its checked class".into());
    }
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(schema.id.len() as u8);
    out.extend_from_slice(schema.id.as_bytes());
    out.extend_from_slice(&schema.version.to_le_bytes());
    out.extend_from_slice(&(schema.fields.len() as u16).to_le_bytes());
    for (id, field) in &schema.fields {
        let value = value
            .get(field.name)
            .ok_or_else(|| format!("record field id {id} is not initialized"))?;
        encode_field(&mut out, *id, field.ty, value)?;
    }
    Ok(out)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], String> {
        let (result, remaining) = self.0.split_at_checked(len).ok_or("truncated record")?;
        self.0 = remaining;
        Ok(result)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?
            .try_into()
            .map_err(|_| "truncated record".into())
    }
}

/// Read a complete record into a detached instance of the current schema.
/// No globals, hooks, defaults, initializers or host handles are touched.
pub fn import(project: &CheckedProject, expected_id: &str, bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > MAX_RECORD_BYTES {
        return Err("record exceeds the byte limit".into());
    }
    let (def, schema) = select(project, expected_id)?;
    let mut reader = Reader(bytes);
    if reader.take(MAGIC.len())? != MAGIC {
        return Err("unknown record format".into());
    }
    let [id_len] = reader.fixed::<1>()?;
    let id = reader.take(id_len.into())?;
    if id != schema.id.as_bytes() {
        return Err("unexpected record schema id".into());
    }
    let writer_version = u32::from_le_bytes(reader.fixed()?);
    if writer_version == 0 || writer_version > schema.version {
        return Err("unsupported writer schema version (future or zero)".into());
    }
    let count = usize::from(u16::from_le_bytes(reader.fixed()?));
    if count > MAX_FIELDS {
        return Err("record exceeds the field count limit".into());
    }
    let mut fields = BTreeMap::new();
    let mut prior = 0;
    for _ in 0..count {
        let id = u32::from_le_bytes(reader.fixed()?);
        if id <= prior {
            return Err("record field ids must be positive, unique and sorted".into());
        }
        prior = id;
        let [tag] = reader.fixed::<1>()?;
        let ty = wire_type(tag).ok_or_else(|| format!("record field id {id}: unknown type tag"))?;
        let len = u32::from_le_bytes(reader.fixed()?) as usize;
        let payload = reader.take(len)?;
        if let Some(field) = schema.fields.get(&id) {
            if *field.ty != ty {
                return Err(format!("record field id {id} has the wrong type"));
            }
            fields.insert(field.name, decode_field(id, &ty, payload)?);
        } else if writer_version < schema.version && schema.reserved.contains(&id) {
            // An older writer may still own this field. Validate even retired
            // payloads; current-version writers must never emit tombstones.
            decode_field(id, &ty, payload)?;
        } else {
            return Err(format!("unknown or reserved record field id {id}"));
        }
    }
    if !reader.0.is_empty() {
        return Err("trailing bytes after record".into());
    }
    let mut values = Vec::with_capacity(def.fields.len());
    for (name, _, _) in &def.fields {
        let value = fields
            .remove(name.as_str())
            .ok_or_else(|| format!("missing required record field `{name}`"))?;
        values.push((name.clone(), value));
    }
    Ok(Value::obj(Obj {
        key: def.key.clone(),
        name: def.name.clone(),
        fields: values,
    }))
}
