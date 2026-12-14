//! Ordered text operands and deterministic formatting of buffer snapshots.
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::Type;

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
