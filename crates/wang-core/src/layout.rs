//! Logical data layout, independent of VM tags and the native calling convention.
use crate::checker::{CheckedProject, StructDef};
use crate::types::{FixedArrayElement, FixedFieldArray, FloatTy, IntTy, Type, UIntTy};
use crate::Diagnostic;
use serde::Serialize;
use sha2::{Digest, Sha256};

const MAX_WORDS: usize = 4;
const MAX_RECORD_DEPTH: usize = 16;
const WORD_BYTES: u32 = 4;

/// Only after the checker has normalized an in-range literal to uint32.
/// Keep computed smaller operands at their original arithmetic width.
pub(crate) fn uint32_operand(ty: &Type) -> bool {
    matches!(ty, Type::UInt(UIntTy::U8 | UIntTy::U16 | UIntTy::U32))
}

#[derive(Debug, Clone, Copy)]
pub enum ValueFieldKind {
    Int32,
    Float32,
    Record,
    FixedArray(FixedFieldArray),
    UInt32,
}

/// A proved interval within the private four-word carrier. Its range is not a
/// byte-storage API; neither backend may reinterpret a different layout here.
#[derive(Debug, Clone, Copy)]
pub struct ValueSlot {
    start: usize,
    end: usize,
    pub kind: ValueFieldKind,
}

impl ValueSlot {
    pub fn words(self) -> std::ops::Range<usize> {
        self.start..self.end
    }

    /// Equal width is not enough: signed and unsigned records use different
    /// projections even when their physical offsets are identical.
    pub(crate) fn matches_type(self, ty: &Type) -> bool {
        match (self.kind, ty) {
            (ValueFieldKind::Int32, Type::Int(IntTy::I32))
            | (ValueFieldKind::UInt32, Type::UInt(UIntTy::U32))
            | (ValueFieldKind::Float32, Type::Float(FloatTy::F32)) => self.words().len() == 1,
            (ValueFieldKind::FixedArray(shape), Type::FixedFieldArray(declared)) => {
                shape == *declared && self.words().len() == shape.count()
            }
            (ValueFieldKind::Record, Type::Struct(_)) => true,
            _ => false,
        }
    }

    pub fn fixed_element(self, index: usize) -> Option<Self> {
        let ValueFieldKind::FixedArray(shape) = self.kind else {
            return None;
        };
        if index >= shape.count() || self.words().len() != shape.count() {
            return None;
        }
        let start = self.start + index;
        let kind = match shape.element {
            FixedArrayElement::Int32 => ValueFieldKind::Int32,
            FixedArrayElement::UInt32 => ValueFieldKind::UInt32,
            FixedArrayElement::Float32 => ValueFieldKind::Float32,
        };
        Some(Self {
            start,
            end: start + 1,
            kind,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldLayout {
    pub name: String,
    pub type_id: String,
    pub offset: u32,
    pub size: u32,
    pub align: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nested_layout_hash: Option<String>,
    #[serde(skip)]
    pub(crate) register: ValueSlot,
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
            // For nested records, hash the child shape instead of the
            // loader-local nominal key. Flat field hashes are unchanged.
            let type_shape = f.nested_layout_hash.as_ref().unwrap_or(&f.type_id);
            for text in [&f.name, type_shape] {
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

fn resolve<'a>(
    project: &'a CheckedProject,
    def: &'a StructDef,
    path: &mut Vec<&'a str>,
) -> Result<ValueLayout, String> {
    if !def.is_value {
        return Err(format!("{} is a class; object layout is opaque", def.name));
    }
    if path.contains(&def.key.as_str()) {
        return Err(format!("recursive value struct layout at {}", def.name));
    }
    if path.len() == MAX_RECORD_DEPTH {
        return Err(format!(
            "nested value structs exceed {MAX_RECORD_DEPTH} levels"
        ));
    }
    if !(1..=MAX_WORDS).contains(&def.fields.len()) {
        return Err("a value struct requires 1 to 4 fields".into());
    }
    path.push(&def.key);
    let mut fields = Vec::with_capacity(def.fields.len());
    let mut next_word = 0;
    for (name, ty, _) in &def.fields {
        let (kind, size, nested_layout_hash) = match ty {
            Type::Int(IntTy::I32) => (ValueFieldKind::Int32, WORD_BYTES, None),
            Type::UInt(UIntTy::U32) => (ValueFieldKind::UInt32, WORD_BYTES, None),
            Type::Float(FloatTy::F32) => (ValueFieldKind::Float32, WORD_BYTES, None),
            Type::FixedFieldArray(shape) => (
                ValueFieldKind::FixedArray(*shape),
                shape.count() as u32 * WORD_BYTES,
                None,
            ),
            Type::Struct(key) if project.structs.get(key).is_some_and(|d| d.is_value) => {
                let child = resolve(project, &project.structs[key], path)?;
                (
                    ValueFieldKind::Record,
                    child.size,
                    Some(child.fingerprint()),
                )
            }
            _ => {
                return Err(format!(
                    "field {name} must be int32, uint32, float32, a fixed array of these, or a value struct"
                ))
            }
        };
        let end_word = next_word + (size / WORD_BYTES) as usize;
        if end_word > MAX_WORDS {
            return Err(format!(
                "value struct {} exceeds 4 scalar leaves at field {name}",
                def.name
            ));
        }
        fields.push(FieldLayout {
            name: name.clone(),
            type_id: ty.key(),
            offset: next_word as u32 * WORD_BYTES,
            size,
            align: WORD_BYTES,
            nested_layout_hash,
            register: ValueSlot {
                start: next_word,
                end: end_word,
                kind,
            },
        });
        next_word = end_word;
    }
    path.pop();
    Ok(ValueLayout {
        size: next_word as u32 * WORD_BYTES,
        align: WORD_BYTES,
        fields,
    })
}

pub(crate) fn check(project: &mut CheckedProject) -> Vec<Diagnostic> {
    let mut defs: Vec<_> = project.structs.values().filter(|d| d.is_value).collect();
    defs.sort_by_key(|d| &d.key);
    let mut diagnostics = Vec::new();
    for def in defs {
        match resolve(project, def, &mut Vec::new()) {
            Ok(layout) => {
                project.value_layouts.insert(def.key.clone(), layout);
            }
            Err(message) => diagnostics.push(Diagnostic::error_code(
                Some(project.modules[def.module].source.clone()),
                def.span,
                "E_VALUE_LAYOUT",
                message,
            )),
        }
    }
    diagnostics
}
