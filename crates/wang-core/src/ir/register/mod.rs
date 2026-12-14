//! Private, checked register programs; none of these instructions are a wire ABI.
mod lower;
mod verify;

use crate::ast::{BinOp, UnOp};
use crate::checker::{CheckedProject, FnDef};
use crate::ir::Body;
use crate::types::IntTy;
use crate::{Span, Type, Value};

const MAX_REGISTERS: usize = 128;
const MAX_OPS: usize = 512;
const MAX_ARGS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Integer,
    Bool,
}

impl Kind {
    pub(crate) fn of(ty: &Type) -> Option<Self> {
        match ty {
            Type::Int(IntTy::I64) | Type::LitInt(_) => Some(Self::Integer),
            Type::Bool => Some(Self::Bool),
            _ => None,
        }
    }

    pub(crate) fn ty(self) -> Type {
        match self {
            Self::Integer => Type::Int(IntTy::I64),
            Self::Bool => Type::Bool,
        }
    }

    pub(crate) fn bits(self, value: &Value) -> Option<i64> {
        match (self, value) {
            (Self::Integer, Value::Int(n)) => Some(*n),
            (Self::Bool, Value::Bool(p)) => Some(i64::from(*p)),
            _ => None,
        }
    }

    pub(crate) fn value(self, bits: i64) -> Value {
        match self {
            Self::Integer => Value::Int(bits),
            Self::Bool => Value::Bool(bits != 0),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Reg(u8);

impl Reg {
    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Debug)]
pub(crate) enum Op {
    Statement(Span),
    EndStatement,
    Const(Reg, i64),
    Copy(Reg, Reg),
    Unary {
        dst: Reg,
        operator: UnOp,
        input: Reg,
    },
    Binary {
        dst: Reg,
        operator: BinOp,
        left: Reg,
        right: Reg,
        span: Span,
    },
    If {
        input: Reg,
        equals: bool,
        target: usize,
    },
    Jump(usize),
    Call {
        dst: Reg,
        module: usize,
        name: Box<str>,
        args: Box<[Reg]>,
        span: Span,
    },
    Return(Reg),
}

#[derive(Debug)]
pub(crate) struct Program {
    pub(crate) params: usize,
    pub(crate) kinds: Box<[Kind]>,
    pub(crate) ops: Box<[Op]>,
    result: Kind,
}

fn signature(f: &FnDef) -> Option<(Vec<Kind>, Kind)> {
    if f.is_extern
        || f.is_async
        || f.body.is_none()
        || f.name == "main"
        || !f.type_params.is_empty()
        || f.generic_instance.is_some()
        || !f.take_params.is_empty()
        || !f.mutable_params.is_empty()
        || !f.annotations.is_empty()
        || f.params.len() > MAX_ARGS
        || f.key != format!("m{}::{}", f.module, f.name)
    {
        return None;
    }
    let params = f
        .params
        .iter()
        .map(|(_, ty)| Kind::of(ty))
        .collect::<Option<Vec<_>>>()?;
    Some((params, Kind::of(&f.ret)?))
}

pub(crate) fn compile(project: &CheckedProject, f: &FnDef, body: &Body) -> Option<Program> {
    let (params, result) = signature(f)?;
    let program = lower::compile(project, f, body, params, result)?;
    program.verify(project).then_some(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;

    #[test]
    fn verifier_rejects_bad_registers_branches_and_incomplete_returns() {
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        let program = |ops, kinds: Vec<Kind>| Program {
            params: 0,
            kinds: kinds.into_boxed_slice(),
            ops,
            result: Kind::Integer,
        };
        let word = Kind::Integer;
        let bool_kind = Kind::Bool;
        assert!(program(
            Box::new([Op::Const(Reg(0), 4), Op::Return(Reg(0))]),
            vec![word]
        )
        .verify(&project));
        assert!(!program(Box::new([Op::Return(Reg(0))]), vec![word]).verify(&project));
        assert!(!program(
            Box::new([Op::Copy(Reg(1), Reg(0)), Op::Return(Reg(1))]),
            vec![word, word]
        )
        .verify(&project));
        assert!(
            !program(Box::new([Op::Const(Reg(0), 1), Op::Jump(0)]), vec![word]).verify(&project)
        );
        assert!(
            !program(Box::new([Op::Const(Reg(0), 1), Op::Jump(2)]), vec![word]).verify(&project)
        );
        assert!(!program(Box::new([Op::Const(Reg(0), 1)]), vec![word]).verify(&project));
        assert!(!program(
            Box::new([
                Op::Const(Reg(0), 1),
                Op::If {
                    input: Reg(0),
                    equals: true,
                    target: 3
                },
                Op::Const(Reg(1), 8),
                Op::Return(Reg(1)),
            ]),
            vec![bool_kind, word]
        )
        .verify(&project));
        assert!(!program(
            Box::new([Op::Const(Reg(0), 2), Op::Return(Reg(0))]),
            vec![bool_kind]
        )
        .verify(&project));
    }
}
