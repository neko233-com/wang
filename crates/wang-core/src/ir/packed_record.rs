//! Bounded local POD arrays. Each checked binding is storage, never a Wang
//! array value, reference, or public representation.
use std::{collections::HashMap, ops::Range};

use crate::{
    ast::{Expr, ExprId, ExprKind},
    checker::{CheckedModule, CheckedProject},
    layout::ValueLayout,
    Diagnostic, Span, Type,
};

pub(crate) const MAX_PACKED_ROWS: i64 = 8;
pub const PACKED_INDEX_ERROR: &str = "packed record array index out of bounds";
const WORD_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedRecordLayout {
    rows: u8,
    words: u8,
    alignment: u8,
}

impl PackedRecordLayout {
    /// Maximum independent checked lexical places per ordinary function frame.
    pub const PLACES_PER_FRAME: usize = 2;

    fn new(rows: u8, record: &ValueLayout) -> Option<Self> {
        let size = record.size as usize;
        let align = record.align as usize;
        if !record.is_pod()
            || !matches!(align, 4 | 8)
            || size % align != 0
            || !(1..=4).contains(&(size / WORD_BYTES))
            || !(1..=MAX_PACKED_ROWS).contains(&i64::from(rows))
        {
            return None;
        }
        Some(Self {
            rows,
            words: (size / WORD_BYTES) as u8,
            alignment: align as u8,
        })
    }

    pub fn rows(self) -> usize {
        usize::from(self.rows)
    }
    pub fn row_words(self) -> usize {
        usize::from(self.words)
    }
    pub fn stride(self) -> usize {
        self.row_words() * WORD_BYTES
    }
    pub fn align(self) -> usize {
        usize::from(self.alignment)
    }
    pub fn bytes(self) -> usize {
        self.rows() * self.stride()
    }

    pub(crate) fn word_range(self, index: i64) -> Option<Range<usize>> {
        let index = usize::try_from(index).ok()?;
        if index >= self.rows() {
            return None;
        }
        let start = index * self.row_words();
        Some(start..start + self.row_words())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PackedDecl {
    pub module: usize,
    pub span: Span,
    pub function: String,
    pub record: String,
    pub rows: u8,
    pub mutable: bool,
    pub layout: Option<PackedRecordLayout>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PackedRecords {
    pub declarations: HashMap<ExprId, PackedDecl>,
    pub reads: HashMap<ExprId, ExprId>,
    pub writes: HashMap<ExprId, ExprId>,
}

impl PackedRecords {
    pub(super) fn write_target(
        &self,
        types: &[Type],
        target: &Expr,
        rhs: &Expr,
    ) -> Result<Option<(ExprId, PackedRecordLayout)>, &'static str> {
        let Some(&declaration) = self.writes.get(&target.id) else {
            return Ok(None);
        };
        let decl = self
            .declarations
            .get(&declaration)
            .ok_or("missing packed local binding")?;
        if !decl.mutable
            || !is_checked_row_index(types, target, &decl.record)
            || !is_row_type(types, rhs, &decl.record)
        {
            return Err("invalid checked packed row replacement");
        }
        let layout = decl.layout.ok_or("missing packed local layout")?;
        Ok(Some((declaration, layout)))
    }

    pub(crate) fn finish(
        &mut self,
        layouts: &HashMap<String, ValueLayout>,
        modules: &[CheckedModule],
    ) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        for decl in self.declarations.values_mut() {
            let record = layouts.get(&decl.record);
            decl.layout = record.and_then(|row| PackedRecordLayout::new(decl.rows, row));
            if decl.layout.is_none() {
                errors.push(Diagnostic::error_code(
                    Some(modules[decl.module].source.clone()),
                    decl.span,
                    "E_PACKED_LOCAL_LAYOUT",
                    "packed local rows require a checked POD element with 4- or 8-byte alignment",
                ));
            }
        }
        errors
    }
}

pub struct PackedRecordInit<'a> {
    pub layout: PackedRecordLayout,
    pub items: &'a [Expr],
}

pub struct PackedRecordRead<'a> {
    pub declaration: ExprId,
    pub layout: PackedRecordLayout,
    pub index: &'a Expr,
}

pub fn packed_record_init<'a>(
    project: &CheckedProject,
    expression: &'a Expr,
) -> Result<Option<PackedRecordInit<'a>>, &'static str> {
    let Some(decl) = project.packed_records.declarations.get(&expression.id) else {
        return Ok(None);
    };
    let ExprKind::Array(items) = &expression.kind else {
        return Err("packed local expects a checked literal");
    };
    let layout = decl.layout.ok_or("missing packed local layout")?;
    if items.len() != layout.rows() || items.iter().any(|item| {
        !matches!(project.types.get(item.id as usize), Some(Type::Struct(key)) if key == &decl.record)
    }) {
        return Err("packed local initializer no longer matches its checked element layout");
    }
    Ok(Some(PackedRecordInit { layout, items }))
}

pub fn packed_record_read<'a>(
    project: &CheckedProject,
    expression: &'a Expr,
) -> Result<Option<PackedRecordRead<'a>>, &'static str> {
    let Some(&declaration) = project.packed_records.reads.get(&expression.id) else {
        return Ok(None);
    };
    let decl = project
        .packed_records
        .declarations
        .get(&declaration)
        .ok_or("missing packed local binding")?;
    let ExprKind::Index { index, .. } = &expression.kind else {
        return Err("packed local expects checked indexing");
    };
    if !is_checked_row_index(&project.types, expression, &decl.record) {
        return Err("invalid checked packed local index");
    }
    let layout = decl.layout.ok_or("missing packed local layout")?;
    Ok(Some(PackedRecordRead {
        declaration,
        layout,
        index,
    }))
}

fn is_checked_row_index(types: &[Type], expr: &Expr, record: &str) -> bool {
    matches!(&expr.kind, ExprKind::Index { base, index }
        if matches!(base.kind, ExprKind::Ident(_))
            && matches!(types.get(index.id as usize), Some(Type::Int(_) | Type::LitInt(_))))
        && is_row_type(types, expr, record)
}

fn is_row_type(types: &[Type], expr: &Expr, record: &str) -> bool {
    matches!(types.get(expr.id as usize), Some(Type::Struct(key)) if key == record)
}
