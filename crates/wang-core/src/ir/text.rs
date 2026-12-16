//! Ordered text operands and deterministic formatting of buffer snapshots.
use crate::ast::{BinOp, Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, Res};
use crate::Type;

/// Exact signed result width of a resolved decimal text conversion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignedDecimal {
    I32,
    I64,
}

impl SignedDecimal {
    pub fn builtin(name: &str) -> Option<Self> {
        match name {
            "ParseI32" => Some(Self::I32),
            "ParseI64" => Some(Self::I64),
            _ => None,
        }
    }

    pub fn method(name: &str) -> Option<Self> {
        match name {
            "ToInt" => Some(Self::I32),
            "ToI64" => Some(Self::I64),
            _ => None,
        }
    }

    pub(crate) fn parse(self, text: &str) -> Result<i64, std::num::ParseIntError> {
        match self {
            Self::I32 => text.trim().parse::<i32>().map(i64::from),
            Self::I64 => text.trim().parse::<i64>(),
        }
    }

    pub(crate) const fn error_type(self) -> &'static str {
        match self {
            Self::I32 => "i32",
            Self::I64 => "i64",
        }
    }
}

pub struct TextPlan<'a> {
    parts: &'a [StrSeg],
}

pub enum TextOperand<'a> {
    Literal(&'a str),
    Display(&'a Expr),
}

impl<'a> TextPlan<'a> {
    pub fn lower(expr: &'a Expr) -> Option<Self> {
        let ExprKind::Str(parts) = &expr.kind else {
            return None;
        };
        Some(Self { parts })
    }

    /// Exact checked producers whose text storage is fresh. This is only
    /// evidence about the producer: native lowering must also hold the SSA
    /// temporary receipt before it may release or transfer the allocation.
    pub fn materializes_temporary(project: &CheckedProject, expr: &Expr) -> bool {
        let ty = |e: &Expr| project.types.get(e.id as usize);
        if ty(expr) != Some(&Type::Str) {
            return false;
        }
        match (&expr.kind, project.resolutions.get(expr.id as usize)) {
            (ExprKind::Str(_), Some(Res::None)) => true,
            (ExprKind::Binary { op: BinOp::Add, left, right }, Some(Res::Compute { op })) => {
                ty(left) == Some(&Type::Str) && ty(right) == Some(&Type::Str)
                    && matches!(op.bind(expr), Ok(super::Inputs::Binary(BinOp::Add, _, _)))
            }
            _ => false,
        }
    }

    pub fn operands(&self) -> impl Iterator<Item = TextOperand<'a>> {
        self.parts.iter().map(|part| match part {
            StrSeg::Text(text) => TextOperand::Literal(text),
            StrSeg::Expr(expr) => TextOperand::Display(expr),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BufferText {
    Bytes,
    View,
}

impl BufferText {
    pub fn for_type(ty: &Type) -> Option<Self> {
        match ty {
            Type::Bytes => Some(Self::Bytes),
            Type::MemView => Some(Self::View),
            _ => None,
        }
    }

    /// Views print a decimal length before payload; byte arrays print no length.
    pub const fn before_length(self) -> Option<&'static str> {
        match self {
            Self::Bytes => None,
            Self::View => Some("memview("),
        }
    }

    pub const fn before_payload(self) -> &'static str {
        match self {
            Self::Bytes => "b\"",
            Self::View => ") b\"",
        }
    }

    pub const fn after_payload(self) -> &'static str {
        "\""
    }

    pub fn render(self, data: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::new();
        if let Some(prefix) = self.before_length() {
            out.push_str(prefix);
            out.push_str(&data.len().to_string());
        }
        out.push_str(self.before_payload());
        for &byte in data {
            out.push(HEX[usize::from(byte >> 4)] as char);
            out.push(HEX[usize::from(byte & 15)] as char);
        }
        out.push_str(self.after_payload());
        out
    }
}
