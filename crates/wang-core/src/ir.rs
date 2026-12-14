//! Executable operations shared by the VM and native lowering. The statement
//! graph in `flow` is a read-only projection, not an execution format.
use crate::ast::{Expr, ExprKind};
use crate::types::{IntTy, Type};
use crate::Span;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimdOp {
    Int32x4,
    Add,
    Sub,
    Mul,
    /// The checker validates the literal and stores it here, not in a VM slot.
    Lane(u8),
    SizeOf,
    AlignOf,
    Load,
    Store,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimdEffect {
    Value,
    ReadBytes,
    WriteBytes,
}

impl SimdOp {
    pub const MODULE: &'static str = "Simd";

    pub const fn name(self) -> &'static str {
        match self {
            Self::Int32x4 => "Simd.Int32x4",
            Self::Add => "Simd.Add",
            Self::Sub => "Simd.Sub",
            Self::Mul => "Simd.Mul",
            Self::Lane(_) => "Simd.Lane",
            Self::SizeOf => "Simd.SizeOf",
            Self::AlignOf => "Simd.AlignOf",
            Self::Load => "Simd.Load",
            Self::Store => "Simd.Store",
        }
    }

    pub const fn opcode(self) -> &'static str {
        match self {
            Self::Int32x4 => "simd.int32x4",
            Self::Add => "simd.add",
            Self::Sub => "simd.sub",
            Self::Mul => "simd.mul",
            Self::Lane(_) => "simd.lane",
            Self::SizeOf => "simd.size_of",
            Self::AlignOf => "simd.align_of",
            Self::Load => "simd.load",
            Self::Store => "simd.store",
        }
    }

    pub const fn effect(self) -> SimdEffect {
        match self {
            Self::Load => SimdEffect::ReadBytes,
            Self::Store => SimdEffect::WriteBytes,
            Self::Int32x4 | Self::Add | Self::Sub | Self::Mul
            | Self::Lane(_) | Self::SizeOf | Self::AlignOf => SimdEffect::Value,
        }
    }

    /// Source signature, including the compile-time lane operand.
    pub fn signature(self) -> (&'static [Type], Type) {
        const I: Type = Type::Int(IntTy::I32);
        const V: Type = Type::Int32x4;
        const CONSTRUCT: &[Type] = &[I, I, I, I];
        const BINARY: &[Type] = &[V, V];
        const LANE: &[Type] = &[V, I];
        const QUERY: &[Type] = &[V];
        const LOAD: &[Type] = &[Type::Bytes, I];
        const STORE: &[Type] = &[Type::Bytes, I, V];
        match self {
            Self::Int32x4 => (CONSTRUCT, V),
            Self::Add | Self::Sub | Self::Mul => (BINARY, V),
            Self::Lane(_) => (LANE, I),
            Self::SizeOf | Self::AlignOf => (QUERY, I),
            Self::Load => (LOAD, V),
            Self::Store => (STORE, Type::Void),
        }
    }

    /// Only call after resolving local and import shadowing, and module policy.
    pub(crate) fn resolve(name: &str, args: &[Expr]) -> Result<Option<Self>, Span> {
        if !name.starts_with("Simd.") {
            return Ok(None);
        }
        let op = [
            Self::Int32x4, Self::Add, Self::Sub, Self::Mul, Self::Lane(0),
            Self::SizeOf, Self::AlignOf, Self::Load, Self::Store,
        ].into_iter().find(|op| op.name() == name);
        // Arity errors use the common signature diagnostics in the checker.
        if let (Some(Self::Lane(_)), Some(index)) = (op, args.get(1)) {
            return match index.kind {
                ExprKind::Int(lane @ 0..=3) => Ok(Some(Self::Lane(lane as u8))),
                _ => Err(index.span),
            };
        }
        Ok(op)
    }

    /// Runtime operands after the checker extracted any immediate.
    pub fn operands(self, args: &[Expr]) -> &[Expr] {
        match (self, args) {
            (Self::Lane(_), [_, _]) => &args[..1],
            _ => args,
        }
    }
}
