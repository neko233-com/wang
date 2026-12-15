//! Shared numeric decisions for the VM, folder, and native guards.
use crate::ast::BinOp;
use crate::types::{FloatTy, Type};
use crate::value::Value;

/// Materialize a contextually typed integer literal in the shared f64 carrier.
/// Near a binary32 midpoint, first converting the integer to f64 can erase the
/// deciding low bit. Widen only *after* rounding to the checked width.
pub fn integer_literal_as_float(value: i64, width: FloatTy) -> f64 {
    match width {
        FloatTy::F32 => f64::from(value as f32),
        FloatTy::F64 => value as f64,
    }
}

/// The operand family of a checked explicit cast to binary32. It is fixed
/// before a surrounding binary64 context can replace the expression type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Float32Cast {
    Signed,
    Unsigned,
    Floating,
}

impl Float32Cast {
    pub(crate) fn lower(from: &Type, to: &Type) -> Option<Self> {
        if *to != Type::Float(FloatTy::F32) {
            return None;
        }
        match from {
            Type::Int(_) | Type::LitInt(_) => Some(Self::Signed),
            Type::UInt(_) => Some(Self::Unsigned),
            Type::Float(_) | Type::LitFloat(_) => Some(Self::Floating),
            _ => None,
        }
    }

    pub(crate) fn evaluate(self, value: &Value) -> Option<f64> {
        let rounded = match (self, value) {
            (Self::Signed, Value::Int(n)) => *n as f32,
            (Self::Unsigned, Value::UInt(n)) => *n as f32,
            (Self::Floating, Value::Float(n)) => *n as f32,
            _ => return None,
        };
        // Preserve the existing F64 scalar carrier, but only after rounding.
        Some(f64::from(rounded))
    }
}

/// A checked scalar operator whose result is rounded in binary32 before it
/// enters the existing binary64 value carrier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Float32Arithmetic {
    Add,
    Sub,
    Mul,
    Div,
}

impl Float32Arithmetic {
    pub(crate) fn for_operator(op: BinOp) -> Option<Self> {
        Some(match op {
            BinOp::Add => Self::Add,
            BinOp::Sub => Self::Sub,
            BinOp::Mul => Self::Mul,
            BinOp::Div => Self::Div,
            _ => return None,
        })
    }

    pub(crate) fn opcode(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Mul => "mul",
            Self::Div => "div",
        }
    }

    pub(crate) fn evaluate(self, left: f64, right: f64) -> f64 {
        let (a, b) = (left as f32, right as f32);
        let rounded = match self {
            Self::Add => a + b,
            Self::Sub => a - b,
            Self::Mul => a * b,
            Self::Div => a / b,
        };
        f64::from(rounded)
    }
}

/// Both bit patterns fit without alteration in every fixed integer width.
pub const fn boolean_integer_bits(value: bool) -> i64 {
    value as i64
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumericTrap {
    ZeroDivisor,
    UnorderedComparison,
}

impl NumericTrap {
    pub const fn message(self) -> &'static str {
        match self {
            Self::ZeroDivisor => "division by zero",
            Self::UnorderedComparison => "cannot compare NaN",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DivisionResult {
    Quotient,
    Remainder,
}

/// Values use a sign- or zero-extended i64 carrier. The checked result
/// width is applied by the caller after executing the operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Division {
    pub result: DivisionResult,
    pub unsigned: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DivisorRepair {
    pub dividend: i64,
    pub divisor: i64,
    pub replacement: i64,
}

impl Division {
    pub fn lower(op: BinOp, unsigned: bool) -> Option<Self> {
        let result = match op {
            BinOp::Div => DivisionResult::Quotient,
            BinOp::Mod => DivisionResult::Remainder,
            _ => return None,
        };
        Some(Self { result, unsigned })
    }

    pub const fn zero_trap(self) -> NumericTrap {
        NumericTrap::ZeroDivisor
    }

    /// MIN / +1 and MIN % +1 give the Wang results for MIN and -1.
    pub fn repair(self) -> Option<DivisorRepair> {
        (!self.unsigned).then_some(DivisorRepair {
            dividend: i64::MIN,
            divisor: -1,
            replacement: 1,
        })
    }

    pub fn evaluate(self, left: i64, mut right: i64) -> Result<i64, NumericTrap> {
        if right == 0 {
            return Err(self.zero_trap());
        }
        if let Some(repair) = self.repair() {
            if left == repair.dividend && right == repair.divisor {
                right = repair.replacement;
            }
        }
        Ok(match (self.result, self.unsigned) {
            (DivisionResult::Quotient, true) => ((left as u64) / (right as u64)) as i64,
            (DivisionResult::Remainder, true) => ((left as u64) % (right as u64)) as i64,
            (DivisionResult::Quotient, false) => left / right,
            (DivisionResult::Remainder, false) => left % right,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatRelation {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl FloatRelation {
    pub fn lower(op: BinOp) -> Option<Self> {
        Some(match op {
            BinOp::Eq => Self::Equal,
            BinOp::Ne => Self::NotEqual,
            BinOp::Lt => Self::Less,
            BinOp::Le => Self::LessEqual,
            BinOp::Gt => Self::Greater,
            BinOp::Ge => Self::GreaterEqual,
            _ => return None,
        })
    }

    pub const fn unordered_trap(self) -> Option<NumericTrap> {
        match self {
            Self::Equal | Self::NotEqual => None,
            Self::Less | Self::LessEqual | Self::Greater | Self::GreaterEqual => {
                Some(NumericTrap::UnorderedComparison)
            }
        }
    }

    pub fn evaluate(self, left: f64, right: f64) -> Result<bool, NumericTrap> {
        if let Some(trap) = self.unordered_trap() {
            if left.is_nan() || right.is_nan() {
                return Err(trap);
            }
        }
        Ok(match self {
            Self::Equal => left == right,
            Self::NotEqual => left != right,
            Self::Less => left < right,
            Self::LessEqual => left <= right,
            Self::Greater => left > right,
            Self::GreaterEqual => left >= right,
        })
    }
}

/// Canonical numeric binary64 encoding shared with native bitcast lowering.
pub const F64_MAGNITUDE_BITS: u64 = 0x7fff_ffff_ffff_ffff;
pub const F64_INFINITY_BITS: u64 = 0x7ff0_0000_0000_0000;
pub const F64_QUIET_NAN_BITS: u64 = 0x7ff8_0000_0000_0000;

pub const fn canonical_f64_bits(bits: u64) -> u64 {
    if (bits & F64_MAGNITUDE_BITS) > F64_INFINITY_BITS {
        F64_QUIET_NAN_BITS
    } else {
        bits
    }
}

/// Rust's binary64 remainder is the VM oracle. Normalize only NaN payloads
/// so native and VM agree when the resulting bits are observed.
pub fn float_remainder(dividend: f64, divisor: f64) -> f64 {
    f64::from_bits(canonical_f64_bits((dividend % divisor).to_bits()))
}
