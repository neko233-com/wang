//! Executable checked instructions shared by the VM and native lowering.
//! The JSON graph in `flow` is a read-only projection of statement IR.
use crate::ast::{AssignOp, BinOp, Expr, ExprKind, UnOp};
use crate::checker::Res;
use crate::types::{FloatTy, IntTy, Type, UIntTy};
use crate::Span;

#[cfg(test)]
mod sync_source_graph;
mod assertion;
pub use assertion::{Assertion, AssertionFailure, AssertionInput};
mod typed_scope;
pub use typed_scope::{AsyncAncestor, AsyncDrain, AsyncFailure, AsyncLocalDeadline, LocalDeadlineScope, AsyncScheduled, AsyncScope, AsyncSelectScope, AsyncTimerObserver, ScopeLaunch};
pub(crate) use typed_scope::{check_typed_drain, check_typed_scopes};
mod typed_child;
pub use typed_child::{AsyncOutput, AsyncStart, ChildEdge, ChildLive, ChildPolicy, ChildStart, TaskOutcomeCase, UnitAwait, MAX_CHILD_SPILLS, TYPED_ASYNC_ENABLED};
mod async_call;
pub(crate) use async_call::AsyncResult;
mod call;
mod constant_call;
pub(crate) use constant_call::check_required as check_required_const_eval;
mod constructor;
mod field;
mod matching;
mod payload_enum;
pub use payload_enum::{PayloadCase, PayloadLane};
mod numeric;
mod packed_record;
mod propagation;
mod propagation_temps;
pub use propagation::ResultPropagation;
pub use propagation_temps::{
    checked_direct_temporary_call, checked_result_temporary_call, StrongTemporaryCall,
    StrongTemporaryCall as ResultTemporaryCall,
};
mod sequence;
pub(crate) mod register;
mod statement;
mod store;
mod resumable;
pub use resumable::{AlternateTask, ContinuationPlan, DeadlineStart, RESUME_PRODUCED_DEADLINE, RESUME_PRODUCED_I32, ResumeEdge, ResumePc, ResumeRegion, ResumeSite, ResumeSlot, MAX_RESUMABLE_TASKS, MAX_RESUME_SITES, RESUME_SLOTS, RESUME_SPILLS};
mod channel_select;
pub use channel_select::ChannelSelectPair;
mod task_deadline;
pub use task_deadline::{task_delay_ms, DeadlineFailure, MAX_TASK_DELAY_MS};
mod task_await;
pub use task_await::{TaskJoinForm, TaskJoinOperand};
mod text;
pub use text::{BufferText, SignedDecimal, TextOperand, TextPlan};
pub use call::{Call, CallTarget, SpawnTargetError};
pub use constant_call::{
    constant_call, ConstantCallReason, ConstantCallRefusal, ConstantScalar,
    CONSTANT_CALL_DEPTH_LIMIT, CONSTANT_CALL_STEP_LIMIT,
};
pub use constructor::{ConstructorPlan, FieldInitializer};
pub use field::{CheckedMember, FieldPlan, FieldSlot, FixedFieldIndex};
pub use packed_record::{packed_record_init, packed_record_read, PackedRecordInit, PackedRecordLayout, PackedRecordRead, PACKED_INDEX_ERROR};
pub(crate) use packed_record::{PackedDecl, PackedRecords, MAX_PACKED_ROWS};
pub use crate::layout::ValueFieldKind;
pub use matching::{MatchArmPlan, MatchPlan, PatternIndex, PatternLength, PatternPlan, SequencePlan};
pub use numeric::{
    boolean_integer_bits, canonical_f64_bits, float_remainder, Division, DivisionResult, DivisorRepair,
    Float32Arithmetic, Float32Cast, FloatRelation,
    NumericTrap, F64_INFINITY_BITS, F64_MAGNITUDE_BITS, F64_QUIET_NAN_BITS,
};
pub use sequence::{
    IndexKind, IndexPlan, IndexStorage, SequenceEqualityItem, SequenceEqualityPlan, SequenceKind,
    SequenceLiteralPlan, UnsupportedSequenceEquality,
};
pub(crate) use sequence::IndexOutOfBounds;
pub use store::{Place, Store, StoreValue, Update};
pub(crate) use statement::FunctionBody;
pub(crate) use statement::register_program;
pub use statement::{
    executable_body, Body, Instruction, Jump, LoopId, LowerError, RangeBounds, ResultSuccess, Statement,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimdOp {
    Int32x4,
    Float32x4,
    AddFloat32,
    MulFloat32,
    LessFloat32,
    SelectFloat32,
    LaneFloat32(u8),
    Add,
    Sub,
    Mul,
    /// The checker validates the literal and stores it here, not in a VM slot.
    Lane(u8),
    SizeOf,
    AlignOf,
    Load,
    Store,
    LoadFloat32,
    StoreFloat32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimdElement {
    Int32,
    Float32,
}

/// Checked byte operations share one complete-width, little-endian window.
/// The element kind determines the vector ABI, not the byte layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SimdMemory {
    pub element: SimdElement,
    pub writes: bool,
}

impl SimdMemory {
    pub const WIDTH: usize = 16;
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
            Self::Float32x4 => "Simd.Float32x4",
            Self::AddFloat32 => "Simd.AddFloat32",
            Self::MulFloat32 => "Simd.MulFloat32",
            Self::LessFloat32 => "Simd.LessFloat32",
            Self::SelectFloat32 => "Simd.SelectFloat32",
            Self::LaneFloat32(_) => "Simd.LaneFloat32",
            Self::Add => "Simd.Add",
            Self::Sub => "Simd.Sub",
            Self::Mul => "Simd.Mul",
            Self::Lane(_) => "Simd.Lane",
            Self::SizeOf => "Simd.SizeOf",
            Self::AlignOf => "Simd.AlignOf",
            Self::Load => "Simd.Load",
            Self::Store => "Simd.Store",
            Self::LoadFloat32 => "Simd.LoadFloat32",
            Self::StoreFloat32 => "Simd.StoreFloat32",
        }
    }

    pub const fn opcode(self) -> &'static str {
        match self {
            Self::Int32x4 => "simd.int32x4",
            Self::Float32x4 => "simd.float32x4",
            Self::AddFloat32 => "simd.add_f32",
            Self::MulFloat32 => "simd.mul_f32",
            Self::LessFloat32 => "simd.less_f32",
            Self::SelectFloat32 => "simd.select_f32",
            Self::LaneFloat32(_) => "simd.lane_f32",
            Self::Add => "simd.add",
            Self::Sub => "simd.sub",
            Self::Mul => "simd.mul",
            Self::Lane(_) => "simd.lane",
            Self::SizeOf => "simd.size_of",
            Self::AlignOf => "simd.align_of",
            Self::Load => "simd.load",
            Self::Store => "simd.store",
            Self::LoadFloat32 => "simd.load_f32",
            Self::StoreFloat32 => "simd.store_f32",
        }
    }

    pub const fn memory(self) -> Option<SimdMemory> {
        let element = match self {
            Self::Load | Self::Store => SimdElement::Int32,
            Self::LoadFloat32 | Self::StoreFloat32 => SimdElement::Float32,
            _ => return None,
        };
        Some(SimdMemory {
            element,
            writes: matches!(self, Self::Store | Self::StoreFloat32),
        })
    }

    pub const fn effect(self) -> SimdEffect {
        match self.memory() {
            Some(SimdMemory { writes: true, .. }) => SimdEffect::WriteBytes,
            Some(_) => SimdEffect::ReadBytes,
            None => SimdEffect::Value,
        }
    }

    /// Ordered SIMD predicates use the same NaN rule as scalar operators.
    pub const fn ordered_relation(self) -> Option<FloatRelation> {
        match self {
            Self::LessFloat32 => Some(FloatRelation::Less),
            _ => None,
        }
    }

    /// This first slice does not extend annotation or scoped task proofs.
    pub(crate) const fn ordinary_value_only(self) -> bool {
        matches!(self, Self::LessFloat32 | Self::SelectFloat32)
    }

    /// Source signature, including the compile-time lane operand.
    pub fn signature(self) -> (&'static [Type], Type) {
        const I: Type = Type::Int(IntTy::I32);
        const V: Type = Type::Int32x4;
        const F: Type = Type::Float(FloatTy::F32);
        const VF: Type = Type::Float32x4;
        const FLOAT_CONSTRUCT: &[Type] = &[F, F, F, F];
        const FLOAT_BINARY: &[Type] = &[VF, VF];
        const FLOAT_SELECT: &[Type] = &[V, VF, VF];
        const FLOAT_LANE: &[Type] = &[VF, I];
        const CONSTRUCT: &[Type] = &[I, I, I, I];
        const BINARY: &[Type] = &[V, V];
        const LANE: &[Type] = &[V, I];
        const QUERY: &[Type] = &[V];
        const LOAD: &[Type] = &[Type::Bytes, I];
        const STORE: &[Type] = &[Type::Bytes, I, V];
        const STORE_FLOAT: &[Type] = &[Type::Bytes, I, VF];
        match self {
            Self::Int32x4 => (CONSTRUCT, V),
            Self::Float32x4 => (FLOAT_CONSTRUCT, VF),
            Self::AddFloat32 | Self::MulFloat32 => (FLOAT_BINARY, VF),
            Self::LessFloat32 => (FLOAT_BINARY, V),
            Self::SelectFloat32 => (FLOAT_SELECT, VF),
            Self::LaneFloat32(_) => (FLOAT_LANE, F),
            Self::Add | Self::Sub | Self::Mul => (BINARY, V),
            Self::Lane(_) => (LANE, I),
            Self::SizeOf | Self::AlignOf => (QUERY, I),
            Self::Load => (LOAD, V),
            Self::Store => (STORE, Type::Void),
            Self::LoadFloat32 => (LOAD, VF),
            Self::StoreFloat32 => (STORE_FLOAT, Type::Void),
        }
    }

    /// Only call after resolving local and import shadowing, and module policy.
    pub(crate) fn resolve(name: &str, args: &[Expr]) -> Result<Option<Self>, Span> {
        if !name.starts_with("Simd.") {
            return Ok(None);
        }
        let op = [
            Self::Int32x4,
            Self::Float32x4,
            Self::AddFloat32,
            Self::MulFloat32,
            Self::LessFloat32,
            Self::SelectFloat32,
            Self::LaneFloat32(0),
            Self::Add,
            Self::Sub,
            Self::Mul,
            Self::Lane(0),
            Self::SizeOf,
            Self::AlignOf,
            Self::Load,
            Self::Store,
            Self::LoadFloat32,
            Self::StoreFloat32,
        ]
        .into_iter()
        .find(|op| op.name() == name);
        // Arity errors use the common signature diagnostics in the checker.
        if let (Some(op @ (Self::Lane(_) | Self::LaneFloat32(_))), Some(index)) = (op, args.get(1)) {
            return match index.kind {
                ExprKind::Int(lane @ 0..=3) => {
                    let lane = lane as u8;
                    Ok(Some(if matches!(op, Self::Lane(_)) { Self::Lane(lane) } else { Self::LaneFloat32(lane) }))
                }
                _ => Err(index.span),
            };
        }
        Ok(op)
    }

    /// Runtime operands after the checker extracted any immediate.
    pub fn operands(self, args: &[Expr]) -> &[Expr] {
        match (self, args) {
            (Self::Lane(_) | Self::LaneFloat32(_), [_, _]) => &args[..1],
            _ => args,
        }
    }
}

/// The computation width is captured *before* an enclosing numeric promotion.
/// Bits are carried as i64 on both paths, even when interpreted as unsigned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Integer {
    Signed(IntTy),
    Unsigned(UIntTy),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IntegerArithmeticError {
    Trap(NumericTrap),
    InvalidOperator,
}

impl IntegerArithmeticError {
    fn message(self) -> &'static str {
        match self {
            Self::Trap(trap) => trap.message(),
            Self::InvalidOperator => "invalid integer operation",
        }
    }
}

impl Integer {
    pub fn of(ty: &Type) -> Option<Self> {
        match ty {
            Type::Int(i) => Some(Self::Signed(*i)),
            Type::UInt(u) => Some(Self::Unsigned(*u)),
            _ => None,
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            Self::Signed(i) => i.bits(),
            Self::Unsigned(u) => u.bits(),
        }
    }

    pub fn ty(self) -> Type {
        match self {
            Self::Signed(i) => Type::Int(i),
            Self::Unsigned(u) => Type::UInt(u),
        }
    }

    pub fn wrap(self, value: i64) -> i64 {
        match self {
            Self::Signed(i) => i.wrap(value),
            Self::Unsigned(u) => u.wrap(value as u64) as i64,
        }
    }

    /// The VM and constant folder deliberately share the fallible operation.
    pub fn arithmetic(self, op: BinOp, a: i64, b: i64) -> Result<i64, &'static str> {
        self.checked_arithmetic(op, a, b).map_err(IntegerArithmeticError::message)
    }

    pub(crate) fn checked_arithmetic(
        self, op: BinOp, a: i64, b: i64,
    ) -> Result<i64, IntegerArithmeticError> {
        use BinOp::*;
        let bits = if let Some(division) = Division::lower(op, matches!(self, Self::Unsigned(_))) {
            division.evaluate(a, b).map_err(IntegerArithmeticError::Trap)?
        } else {
            match op {
                Add => a.wrapping_add(b),
                Sub => a.wrapping_sub(b),
                Mul => a.wrapping_mul(b),
                _ => return Err(IntegerArithmeticError::InvalidOperator),
            }
        };
        Ok(self.wrap(bits))
    }
}

pub fn compound(op: AssignOp) -> Option<BinOp> {
    Some(match op {
        AssignOp::Set => return None,
        AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
        AssignOp::Mod => BinOp::Mod,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compute {
    pub code: Code,
    pub integer: Option<Integer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Constant(i64),
    Unary(UnOp),
    Binary(BinOp),
    Float32Arithmetic(Float32Arithmetic),
    /// If the first value equals this flag, return it and skip the second.
    StopOn(bool),
    Cast,
    BooleanToInteger,
    ToFloat32(Float32Cast),
    AwaitSync,
    AwaitChildI32,
    AwaitUnit,
    AwaitTaskJoin(TaskJoinForm),
}

/// Borrow the checked operand trees, without cloning them into a second AST.
/// Only this projection interprets the source shape; the operation is fixed.
pub enum Inputs<'a> {
    Constant(i64),
    Unary(UnOp, &'a Expr),
    Binary(BinOp, &'a Expr, &'a Expr),
    Float32Arithmetic(Float32Arithmetic, &'a Expr, &'a Expr),
    StopOn(bool, &'a Expr, &'a Expr),
    Cast(&'a Expr),
    BooleanToInteger(&'a Expr),
    ToFloat32(Float32Cast, &'a Expr),
    AwaitSync(&'a Expr),
    AwaitChildI32(&'a Expr),
    AwaitUnit(&'a Expr),
    AwaitTaskJoin(TaskJoinOperand<'a>),
}

impl Compute {
    pub(crate) fn lower(
        expr: &Expr,
        ty: &Type,
        types: &[Type],
        resolutions: &[Res],
    ) -> Option<Self> {
        let integer = Integer::of(ty);
        let constant = |e: &Expr| match &e.kind {
            ExprKind::Int(n) => Some(*n),
            _ => match resolutions.get(e.id as usize) {
                Some(Res::Compute {
                    op:
                        Compute {
                            code: Code::Constant(bits),
                            ..
                        },
                }) => Some(*bits),
                _ => None,
            },
        };
        let code = match &expr.kind {
            ExprKind::WideInt(bits) if integer == Some(Integer::Unsigned(UIntTy::U64)) => {
                Code::Constant(*bits as i64)
            }
            ExprKind::Unary { op, .. } => Code::Unary(*op),
            ExprKind::Await(_) if TYPED_ASYNC_ENABLED
                && matches!(ty, Type::PayloadEnum(key) if key == TaskOutcomeCase::KEY) =>
            {
                Code::AwaitChildI32
            }
            ExprKind::Await(_) if TYPED_ASYNC_ENABLED
                && matches!(ty, Type::PayloadEnum(key) if key == TaskOutcomeCase::UNIT_KEY) =>
            {
                Code::AwaitUnit
            }
            ExprKind::Await(inner) => TaskJoinForm::classify(inner, types, resolutions)
                .map_or(Code::AwaitSync, Code::AwaitTaskJoin),
            ExprKind::Cast { expr, .. } if integer.is_some()
                && types.get(expr.id as usize) == Some(&Type::Bool) =>
            {
                Code::BooleanToInteger
            }
            ExprKind::Cast { expr, .. } => types
                .get(expr.id as usize)
                .and_then(|source| Float32Cast::lower(source, ty))
                .map_or(Code::Cast, Code::ToFloat32),
            ExprKind::Binary { op: BinOp::And, .. } => Code::StopOn(false),
            ExprKind::Binary { op: BinOp::Or, .. } => Code::StopOn(true),
            ExprKind::Binary { op, left, right } => {
                if let Some(binary32) = (*ty == Type::Float(FloatTy::F32))
                    .then(|| Float32Arithmetic::for_operator(*op))
                    .flatten()
                {
                    Code::Float32Arithmetic(binary32)
                } else {
                    let folded =
                        integer.and_then(|i| i.arithmetic(*op, constant(left)?, constant(right)?).ok());
                    folded.map_or(Code::Binary(*op), Code::Constant)
                }
            }
            _ => return None,
        };
        Some(Self { code, integer })
    }

    pub fn bind(self, expr: &Expr) -> Result<Inputs<'_>, &'static str> {
        Ok(match (self.code, &expr.kind) {
            (Code::Constant(bits), ExprKind::Binary { .. } | ExprKind::WideInt(_)) => {
                Inputs::Constant(bits)
            }
            (Code::Unary(op), ExprKind::Unary { expr, .. }) => Inputs::Unary(op, expr),
            (Code::Binary(op), ExprKind::Binary { left, right, .. }) => {
                Inputs::Binary(op, left, right)
            }
            (Code::Float32Arithmetic(op), ExprKind::Binary { left, right, .. }) => {
                Inputs::Float32Arithmetic(op, left, right)
            }
            (Code::StopOn(stop), ExprKind::Binary { left, right, .. }) => {
                Inputs::StopOn(stop, left, right)
            }
            (Code::Cast, ExprKind::Cast { expr, .. }) => Inputs::Cast(expr),
            (Code::BooleanToInteger, ExprKind::Cast { expr, .. }) if self.integer.is_some() => {
                Inputs::BooleanToInteger(expr)
            }
            (Code::ToFloat32(cast), ExprKind::Cast { expr, .. }) => {
                Inputs::ToFloat32(cast, expr)
            }
            (Code::AwaitSync, ExprKind::Await(inner)) => Inputs::AwaitSync(inner),
            (Code::AwaitChildI32, ExprKind::Await(inner)) => Inputs::AwaitChildI32(inner),
            (Code::AwaitUnit, ExprKind::Await(inner)) => Inputs::AwaitUnit(inner),
            (Code::AwaitTaskJoin(form), ExprKind::Await(inner)) => {
                Inputs::AwaitTaskJoin(form.bind(inner).ok_or("invalid checked Task join operand")?)
            }
            _ => return Err("invalid checked instruction operands"),
        })
    }

    pub fn opcode(self) -> &'static str {
        use BinOp::*;
        match self.code {
            Code::Constant(_) => "const.integer",
            Code::Unary(UnOp::Not) => "not",
            Code::Unary(UnOp::Neg) => "neg",
            Code::StopOn(false) => "and.short",
            Code::StopOn(true) => "or.short",
            Code::Cast | Code::BooleanToInteger | Code::ToFloat32(_) => "cast",
            Code::AwaitSync => "await.sync",
            Code::AwaitChildI32 => "await.child.int32",
            Code::AwaitUnit => "await.unit",
            Code::AwaitTaskJoin(_) => "await.task.join.sync",
            Code::Float32Arithmetic(op) => op.opcode(),
            Code::Binary(op) => match op {
                Add => "add",
                Sub => "sub",
                Mul => "mul",
                Div => "div",
                Mod => "rem",
                Eq => "eq",
                Ne => "ne",
                Lt => "lt",
                Le => "le",
                Gt => "gt",
                Ge => "ge",
                And => "and",
                Or => "or",
            },
        }
    }
}
