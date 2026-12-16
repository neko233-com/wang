//! Private, checked register programs; none of these instructions are a wire ABI.
mod lower;
mod verify;

use crate::ast::{BinOp, UnOp};
use crate::checker::{CheckedProject, FnDef};
use crate::ir::{Body, Integer};
use crate::types::IntTy;
use crate::{Span, Type, Value};

const MAX_REGISTERS: usize = 128;
const MAX_OPS: usize = 512;
const MAX_ARGS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[doc(hidden)]
pub enum Kind {
    /// Source width and signedness, independent of the VM word's storage width.
    Integer(Integer),
    Bool,
}

impl Kind {
    const SIGNED64: Self = Self::Integer(Integer::Signed(IntTy::I64));

    pub(crate) fn of(ty: &Type) -> Option<Self> {
        match ty {
            Type::Int(width) => Some(Self::Integer(Integer::Signed(*width))),
            Type::LitInt(_) => Some(Self::SIGNED64),
            Type::UInt(width) => Some(Self::Integer(Integer::Unsigned(*width))),
            Type::Bool => Some(Self::Bool),
            _ => None,
        }
    }

    pub fn ty(self) -> Type {
        match self {
            Self::Integer(width) => width.ty(),
            Self::Bool => Type::Bool,
        }
    }

    fn integer(self) -> Option<Integer> {
        match self {
            Self::Integer(width) => Some(width),
            Self::Bool => None,
        }
    }

    pub(crate) fn canonical(self, bits: i64) -> bool {
        match self {
            Self::Integer(width) => width.wrap(bits) == bits,
            Self::Bool => matches!(bits, 0 | 1),
        }
    }

    pub(crate) fn bits(self, value: &Value) -> Option<i64> {
        let bits = match (self, value) {
            (Self::Integer(Integer::Signed(_)), Value::Int(n)) => *n,
            (Self::Integer(Integer::Unsigned(_)), Value::UInt(n)) => *n as i64,
            (Self::Bool, Value::Bool(p)) => i64::from(*p),
            _ => return None,
        };
        self.canonical(bits).then_some(bits)
    }

    pub(crate) fn value(self, bits: i64) -> Option<Value> {
        self.canonical(bits).then(|| match self {
            Self::Integer(Integer::Signed(_)) => Value::Int(bits),
            Self::Integer(Integer::Unsigned(_)) => Value::UInt(bits as u64),
            Self::Bool => Value::Bool(bits != 0),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[doc(hidden)]
pub struct Reg(u8);

impl Reg {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Debug)]
#[doc(hidden)]
pub enum Op {
    Statement(Span),
    EndStatement,
    Const(Reg, i64),
    Copy(Reg, Reg),
    /// Explicit integer cast. Both widths and signedness come from the verified
    /// register kinds, not from the containing expression's expected type.
    CastInteger {
        dst: Reg,
        input: Reg,
    },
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
        width: Option<Integer>,
        span: Span,
    },
    If {
        input: Reg,
        equals: bool,
        target: usize,
    },
    Jump(usize),
    RangeStart {
        cursor: Reg,
        limit: Reg,
        start: Reg,
        end: Reg,
    },
    RangeCheck {
        cursor: Reg,
        limit: Reg,
        exit: usize,
        span: Span,
    },
    WhileHead {
        check: usize,
        exit: usize,
        span: Span,
    },
    WhileCheck {
        header: usize,
        input: Reg,
    },
    LoopNext {
        header: usize,
    },
    Call {
        dst: Reg,
        module: usize,
        name: Box<str>,
        args: Box<[Reg]>,
        /// The exact checked caller and direct source-file spelling at this
        /// call site. Other calls keep their existing execution boundaries.
        source_file: Option<(usize, Box<str>)>,
        span: Span,
    },
    Return(Reg),
}

#[derive(Debug)]
pub(crate) struct Program {
    pub(crate) params: usize,
    pub(crate) kinds: Box<[Kind]>,
    pub(crate) ops: Box<[Op]>,
    pub(crate) result: Kind,
    pub(crate) direct_leaf: bool,
}

/// Borrow of the verified cache, with no constructor for downstream code.
#[doc(hidden)]
pub struct ScalarRegisterGraph<'a>(&'a Program);

impl<'a> ScalarRegisterGraph<'a> {
    pub(super) fn new(program: &'a Program) -> Self {
        Self(program)
    }

    pub fn parameter_count(&self) -> usize {
        self.0.params
    }

    pub fn register_kinds(&self) -> &[Kind] {
        &self.0.kinds
    }

    pub fn instructions(&self) -> &[Op] {
        &self.0.ops
    }

    pub fn result(&self) -> Kind {
        self.0.result
    }
}

impl ScalarRegisterGraph<'_> {
    /// Consume only the per-call proof recorded while lowering this exact
    /// graph. Merely importing the same module elsewhere in the caller is
    /// not evidence about this call site.
    pub fn proves_direct_source_file_call(
        &self, project: &CheckedProject, caller: usize, pc: usize,
    ) -> bool {
        let Some(Op::Call { module, name, source_file: Some((owner, alias)), .. }) =
            self.0.ops.get(pc)
        else {
            return false;
        };
        *owner == caller && source_file_call_matches(project, caller, *module, alias, name)
    }
}

fn source_file_call_matches(
    project: &CheckedProject, caller: usize, module: usize, alias: &str, name: &str,
) -> bool {
    let (Some(source), Some(target)) = (project.modules.get(caller), project.modules.get(module)) else {
        return false;
    };
    caller != module
        && source.id == caller && target.id == module
        && !source.is_dep && !target.is_dep
        && !source.ambiguous_link_target && !target.ambiguous_link_target
        && source.package_root == target.package_root
        && source.source_file_aliases.contains(alias)
        && source.aliases.get(alias) == Some(&module)
        && !source.package_imports.iter().any(|(_, id)| *id == module)
        && project.functions.get(&format!("m{module}::{name}")).is_some_and(|f| {
            f.is_pub && f.module == module && f.name == name && signature(f).is_some()
        })
}

fn signature(f: &FnDef) -> Option<(Vec<Kind>, Kind)> {
    if !f.annotations.is_empty() {
        return None;
    }
    scalar_signature(f)
}

fn scalar_signature(f: &FnDef) -> Option<(Vec<Kind>, Kind)> {
    if f.is_extern
        || f.is_async
        || f.body.is_none()
        || f.name == "main"
        || !f.type_params.is_empty()
        || f.generic_instance.is_some()
        || !f.take_params.is_empty()
        || !f.mutable_params.is_empty()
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
    compile_with_signature(project, f, body, signature(f)?)
}

/// Deliberately not cached in the ordinary register slot: annotation support
/// here never changes ordinary dispatch or the native graph query.
pub(crate) fn compile_scalar_replay(
    project: &CheckedProject,
    f: &FnDef,
    body: &Body,
) -> Option<Program> {
    let [annotation] = f.annotations.as_slice() else {
        return None;
    };
    if annotation.name != "Deterministic" || !annotation.args.is_empty() {
        return None;
    }
    let (params, result) = scalar_signature(f)?;
    let i32_kind = Kind::Integer(Integer::Signed(IntTy::I32));
    if params.as_slice() != [i32_kind; 3] || result != i32_kind {
        return None;
    }
    compile_with_signature(project, f, body, (params, result))
}

fn compile_with_signature(
    project: &CheckedProject,
    f: &FnDef,
    body: &Body,
    (params, result): (Vec<Kind>, Kind),
) -> Option<Program> {
    let mut program = lower::compile(project, f, body, params, result)?;
    if !program.verify(project) {
        return None;
    }
    // Cache only a local property of verified code. Resolving bodies here
    // would re-enter the OnceLock for a self or mutually recursive call.
    // Keep casts on the regular scalar invocation in this first tier.
    program.direct_leaf = !program.ops.iter()
        .any(|op| matches!(op, Op::Call { .. } | Op::CastInteger { .. }));
    Some(program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;

    #[test]
    fn native_scalar_cfg_view_requires_this_checked_body_instance() {
        let source = "fn scalar(a: int) -> int { return a; } fn main() {}";
        let inputs = [("main.wang".into(), source.into())];
        let first = build_sources("main.wang", &inputs).unwrap();
        let next = build_sources("main.wang", &inputs).unwrap();
        let f = &first.functions["m0::scalar"];
        let current = crate::ir::checked_scalar_register_graph(&first, &f.clone()).unwrap();
        let cached = crate::ir::register_program(&first, f).unwrap();
        assert!(std::ptr::eq(current.instructions(), cached.ops.as_ref()));
        assert!(crate::ir::checked_scalar_register_graph(&next, f).is_none());
        assert!(crate::ir::checked_scalar_register_graph(&first, &next.functions["m0::scalar"]).is_none());
        assert!(crate::ir::checked_scalar_register_graph(&next, &next.functions["m0::scalar"]).is_some());
    }

    #[test]
    fn verifier_rejects_bad_registers_branches_and_incomplete_returns() {
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        let program = |ops, kinds: Vec<Kind>| Program {
            direct_leaf: false,
            params: 0,
            kinds: kinds.into_boxed_slice(),
            ops,
            result: Kind::SIGNED64,
        };
        let word = Kind::SIGNED64;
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
    #[test]
    fn match_join_rejects_a_missing_write_from_every_individual_arm() {
        let source = r#"
            fn choose(action: int, allowed: bool) -> int {
                return match (action) {
                    1 if (allowed) => 8,
                    1 => 20,
                    _ => 34,
                };
            }
            fn main() {}
        "#;
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let function = &project.functions["m0::choose"];
        let body = crate::ir::executable_body(&project, function).unwrap().unwrap();
        let make = || {
            let (params, result) = signature(function).unwrap();
            lower::compile(&project, function, body, params, result).unwrap()
        };
        let valid = make();
        assert!(valid.verify(&project));
        let Some(Op::Return(join)) = valid.ops.last() else {
            panic!("the checked match result must be returned");
        };
        let writes: Vec<_> = valid
            .ops
            .iter()
            .enumerate()
            .filter_map(|(pc, op)| match op {
                Op::Copy(dst, src) if dst == join => Some((pc, *src)),
                _ => None,
            })
            .collect();
        assert_eq!(writes.len(), 3);
        for (pc, initialized) in writes {
            let mut bad = make();
            // Keep the CFG and kinds valid; only remove definite assignment on
            // this predecessor. Includes the final unconditional wildcard.
            bad.ops[pc] = Op::Copy(initialized, initialized);
            assert!(!bad.verify(&project));
        }
    }

    #[test]
    fn range_verification_rejects_unguarded_edges_and_missing_incoming_writes() {
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        let make = || {
            let mut kinds = vec![Kind::SIGNED64; 7];
            kinds[0] = Kind::Bool;
            Program {
                direct_leaf: false,
                params: 1,
                kinds: kinds.into_boxed_slice(),
                ops: Box::new([
                    Op::Const(Reg(1), 0),
                    Op::Const(Reg(2), 3),
                    Op::RangeStart {
                        cursor: Reg(3),
                        limit: Reg(4),
                        start: Reg(1),
                        end: Reg(2),
                    },
                    Op::RangeCheck {
                        cursor: Reg(3),
                        limit: Reg(4),
                        exit: 8,
                        span: Span::default(),
                    },
                    Op::If {
                        input: Reg(0),
                        equals: true,
                        target: 7,
                    },
                    Op::Const(Reg(5), 21),
                    Op::Copy(Reg(6), Reg(5)),
                    Op::LoopNext { header: 3 },
                    Op::Return(Reg(1)),
                ]),
                result: Kind::SIGNED64,
            }
        };
        assert!(make().verify(&project));

        let mut missing_entry = make();
        // The zero-iteration edge reaches the return without this write.
        missing_entry.ops[8] = Op::Return(Reg(5));
        assert!(!missing_entry.verify(&project));

        let mut missing_join = make();
        // Enter the copy without the write in the other arm.
        missing_join.ops[4] = Op::If {
            input: Reg(0),
            equals: true,
            target: 6,
        };
        assert!(!missing_join.verify(&project));

        let mut bypass = make();
        bypass.ops[1] = Op::If {
            input: Reg(0),
            equals: true,
            target: 7,
        };
        assert!(!bypass.verify(&project));

        let mut wrong_step = make();
        wrong_step.ops[7] = Op::LoopNext { header: 4 };
        assert!(!wrong_step.verify(&project));

        let mut reset = make();
        reset.ops[5] = Op::Const(Reg(3), 0);
        reset.ops[6] = Op::Copy(Reg(6), Reg(3));
        assert!(!reset.verify(&project));
    }
    #[test]
    fn while_proof_rejects_stale_results_and_bypassed_or_mismatched_guards() {
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        let make = || Program {
            direct_leaf: false,
            params: 2,
            kinds: Box::new([Kind::SIGNED64, Kind::Bool, Kind::Bool]),
            result: Kind::SIGNED64,
            ops: Box::new([
                Op::Const(Reg(2), 0),
                Op::WhileHead {
                    check: 4,
                    exit: 7,
                    span: Span::default(),
                },
                Op::If {
                    input: Reg(1),
                    equals: true,
                    target: 3,
                },
                Op::Copy(Reg(2), Reg(1)),
                Op::WhileCheck {
                    header: 1,
                    input: Reg(2),
                },
                Op::Copy(Reg(0), Reg(0)),
                Op::LoopNext { header: 1 },
                Op::Return(Reg(0)),
            ]),
        };
        assert!(make().verify(&project));

        let mut stale = make();
        // The result was initialized before entering the loop, but this
        // guard path may not use the previous conclusion as a fresh one.
        stale.ops[2] = Op::If {
            input: Reg(1),
            equals: true,
            target: 4,
        };
        assert!(!stale.verify(&project));

        let mut bypass = make();
        bypass.ops[2] = Op::If {
            input: Reg(1),
            equals: true,
            target: 5,
        };
        assert!(!bypass.verify(&project));

        let mut illicit_entry = make();
        illicit_entry.ops[0] = Op::If {
            input: Reg(1),
            equals: false,
            target: 2,
        };
        assert!(!illicit_entry.verify(&project));

        let mut non_scalar_guard = make();
        non_scalar_guard.ops[3] = Op::Return(Reg(0));
        assert!(!non_scalar_guard.verify(&project));

        let mut wrong_latch = make();
        wrong_latch.ops[6] = Op::LoopNext { header: 2 };
        assert!(!wrong_latch.verify(&project));
    }
    #[test]
    fn unsigned_widths_verify_constants_operations_calls_and_value_boundaries() {
        use crate::types::UIntTy::{U16, U64, U8};
        let project = build_sources(
            "main.wang",
            &[(
                "main.wang".into(),
                "fn pass(value: uint8) -> uint8 { return value; } fn main() {}".into(),
            )],
        )
        .unwrap();
        let width = Integer::Unsigned(U8);
        let small = Kind::Integer(width);
        let wide = Kind::Integer(Integer::Unsigned(U64));
        let make = || Program {
            direct_leaf: false,
            params: 0,
            kinds: Box::new([small; 4]),
            ops: Box::new([
                Op::Const(Reg(0), 255),
                Op::Const(Reg(1), 2),
                Op::Binary {
                    dst: Reg(2),
                    operator: BinOp::Add,
                    left: Reg(0),
                    right: Reg(1),
                    width: Some(width),
                    span: Span::default(),
                },
                Op::Call {
                    dst: Reg(3),
                    module: 0,
                    name: "pass".into(),
                    args: Box::new([Reg(2)]),
                    source_file: None,
                    span: Span::default(),
                },
                Op::Return(Reg(3)),
            ]),
            result: small,
        };
        assert!(make().verify(&project));
        let mut too_large = make();
        too_large.ops[0] = Op::Const(Reg(0), 256);
        assert!(!too_large.verify(&project));
        let mut wrong_width = make();
        if let Op::Binary { width, .. } = &mut wrong_width.ops[2] {
            *width = Some(Integer::Unsigned(U16));
        }
        assert!(!wrong_width.verify(&project));
        let mut different_operand = make();
        different_operand.kinds[1] = wide;
        assert!(!different_operand.verify(&project));
        let mut different_call_result = make();
        different_call_result.kinds[3] = wide;
        different_call_result.result = wide;
        assert!(!different_call_result.verify(&project));
        let mut different_return = make();
        different_return.result = wide;
        assert!(!different_return.verify(&project));

        assert_eq!(small.bits(&Value::UInt(255)), Some(255));
        assert!(small.bits(&Value::Int(255)).is_none());
        assert!(small.bits(&Value::UInt(256)).is_none());
        assert!(small.value(-1).is_none());
        assert!(small.value(256).is_none());
        assert!(matches!(small.value(255), Some(Value::UInt(255))));
        assert_eq!(wide.bits(&Value::UInt(u64::MAX)), Some(-1));
        assert!(matches!(wide.value(-1), Some(Value::UInt(u64::MAX))));
    }
    #[test]
    fn scalar_integer_cast_verifier_demands_assigned_integer_registers() {
        use crate::types::UIntTy;
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        let input = Kind::Integer(Integer::Unsigned(UIntTy::U64));
        let result = Kind::Integer(Integer::Signed(IntTy::I8));
        let check = |params, from, result| {
            Program {
                direct_leaf: false,
                params,
                kinds: Box::new([from, result]),
                ops: Box::new([
                    Op::CastInteger { dst: Reg(1), input: Reg(0) },
                    Op::Return(Reg(1)),
                ]),
                result,
            }.verify(&project)
        };
        assert!(check(1, input, result));
        assert!(!check(0, input, result), "an uninitialized source is not a cast operand");
        assert!(!check(1, Kind::Bool, result), "Bool is not an integer source");
        assert!(!check(1, input, Kind::Bool), "Bool is not an integer destination");
    }

    #[test]
    fn narrow_signed_register_words_require_canonical_sign_extension() {
        let project =
            build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
        for width in [IntTy::I8, IntTy::I16, IntTy::I32] {
            let integer = Integer::Signed(width);
            let kind = Kind::Integer(integer);
            let mut program = Program {
                direct_leaf: false,
                params: 0,
                kinds: Box::new([kind; 3]),
                result: kind,
                ops: Box::new([
                    Op::Const(Reg(0), width.min()),
                    Op::Const(Reg(1), -1),
                    Op::Binary {
                        dst: Reg(2),
                        operator: BinOp::Div,
                        left: Reg(0),
                        right: Reg(1),
                        width: Some(integer),
                        span: Span::default(),
                    },
                    Op::Return(Reg(2)),
                ]),
            };
            assert!(program.verify(&project));
            program.ops[0] = Op::Const(Reg(0), width.max() + 1);
            assert!(!program.verify(&project));
            assert!(kind.value(width.max() + 1).is_none());
            assert!(kind.value(width.min() - 1).is_none());
            assert!(kind.bits(&Value::UInt(width.max() as u64)).is_none());
            assert!(kind.bits(&Value::Int(width.min() - 1)).is_none());
            assert!(matches!(kind.value(width.min()), Some(Value::Int(n)) if n == width.min()));
        }
    }
}
