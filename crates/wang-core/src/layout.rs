//! Logical data layout, independent of VM tags and the native calling convention.
use crate::checker::{CheckedProject, StructDef};
use crate::types::{FloatTy, IntTy, Type};
use crate::Diagnostic;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize)]
pub struct FieldLayout {
    pub name: String,
    pub type_id: String,
    pub offset: u32,
    pub size: u32,
    pub align: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValueLayout {
    pub size: u32,
    pub align: u32,
    pub fields: Vec<FieldLayout>,
}

impl ValueLayout {
    /// Structural fingerprint, not nominal identity or serialization authority.
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"wang-layout/1:le\0");
        h.update(self.size.to_le_bytes());
        h.update(self.align.to_le_bytes());
        for f in &self.fields {
            for text in [&f.name, &f.type_id] {
                h.update((text.len() as u64).to_le_bytes());
                h.update(text.as_bytes());
            }
            h.update(f.offset.to_le_bytes());
            h.update(f.size.to_le_bytes());
            h.update(f.align.to_le_bytes());
        }
        format!("sha256:{:x}", h.finalize())
    }
}

pub fn value_layout(def: &StructDef) -> Result<ValueLayout, String> {
    if !def.is_value {
        return Err(format!("{} is a class; object layout is opaque", def.name));
    }
    if !(1..=4).contains(&def.fields.len()) {
        return Err("a value struct requires 1 to 4 scalar fields".into());
    }
    let mut fields = Vec::with_capacity(def.fields.len());
    for (name, ty, _) in &def.fields {
        if !matches!(ty, Type::Int(IntTy::I32) | Type::Float(FloatTy::F32)) {
            return Err(format!("field {name} must be int32 or float32"));
        }
        fields.push(FieldLayout {
            name: name.clone(),
            type_id: ty.key(),
            offset: fields.len() as u32 * 4,
            size: 4,
            align: 4,
        });
    }
    Ok(ValueLayout {
        size: fields.len() as u32 * 4,
        align: 4,
        fields,
    })
}

pub fn check(project: &CheckedProject) -> Vec<Diagnostic> {
    let mut defs: Vec<_> = project.structs.values().filter(|d| d.is_value).collect();
    defs.sort_by_key(|d| &d.key);
    defs.into_iter()
        .filter_map(|d| {
            value_layout(d).err().map(|e| {
                Diagnostic::error_code(
                    Some(project.modules[d.module].source.clone()),
                    d.span,
                    "E_VALUE_LAYOUT",
                    e,
                )
            })
        })
        .collect()
}
