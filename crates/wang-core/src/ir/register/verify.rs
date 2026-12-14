use super::*;

/// Forward-only proof: a register is readable at a join only if every
/// incoming path wrote it. Every reachable edge must target checked code.
impl Program {
    pub(super) fn verify(&self, project: &CheckedProject) -> bool {
        self.verify_inner(project).is_some()
    }

    fn verify_inner(&self, project: &CheckedProject) -> Option<()> {
        if self.ops.is_empty()
            || self.ops.len() > MAX_OPS
            || self.kinds.len() > MAX_REGISTERS
            || self.params > MAX_ARGS
            || self.params > self.kinds.len()
        {
            return None;
        }
        let mut incoming = vec![None; self.ops.len()];
        incoming[0] = Some((1u128 << self.params) - 1);
        for (pc, op) in self.ops.iter().enumerate() {
            let mut assigned = incoming[pc]?;
            let kind = |reg: Reg| self.kinds.get(reg.index()).copied();
            let read = |reg: Reg| {
                let ty = kind(reg)?;
                (assigned & (1u128 << reg.index()) != 0).then_some(ty)
            };
            let mut fallthrough = true;
            let mut target = None;
            let wrote = match *op {
                Op::Statement(_) | Op::EndStatement => None,
                Op::Const(dst, bits) => {
                    if kind(dst)? == Kind::Bool && !matches!(bits, 0 | 1) {
                        return None;
                    }
                    Some(dst)
                }
                Op::Copy(dst, src) => {
                    if kind(dst)? != read(src)? {
                        return None;
                    }
                    Some(dst)
                }
                Op::Unary {
                    dst,
                    operator,
                    input,
                } => {
                    let expected = match operator {
                        UnOp::Neg => Kind::Integer,
                        UnOp::Not => Kind::Bool,
                    };
                    if read(input)? != expected || kind(dst)? != expected {
                        return None;
                    }
                    Some(dst)
                }
                Op::Binary {
                    dst,
                    operator,
                    left,
                    right,
                    ..
                } => {
                    let input = read(left)?;
                    if read(right)? != input {
                        return None;
                    }
                    let output = match (operator, input) {
                        (
                            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
                            Kind::Integer,
                        ) => Kind::Integer,
                        (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, Kind::Integer)
                        | (BinOp::Eq | BinOp::Ne, _) => Kind::Bool,
                        _ => return None,
                    };
                    if kind(dst)? != output {
                        return None;
                    }
                    Some(dst)
                }
                Op::If {
                    input,
                    target: next,
                    ..
                } => {
                    if read(input)? != Kind::Bool {
                        return None;
                    }
                    target = Some(next);
                    None
                }
                Op::Jump(next) => {
                    fallthrough = false;
                    target = Some(next);
                    None
                }
                Op::Call {
                    dst,
                    module,
                    ref name,
                    ref args,
                    ..
                } => {
                    let function = project.functions.get(&format!("m{module}::{name}"))?;
                    let (params, returned) = signature(function)?;
                    if params.len() != args.len() || kind(dst)? != returned {
                        return None;
                    }
                    for (&reg, expected) in args.iter().zip(params) {
                        if read(reg)? != expected {
                            return None;
                        }
                    }
                    Some(dst)
                }
                Op::Return(reg) => {
                    if read(reg)? != self.result {
                        return None;
                    }
                    fallthrough = false;
                    None
                }
            };
            if let Some(dst) = wrote {
                assigned |= 1u128 << dst.index();
            }
            for next in target.into_iter().chain(fallthrough.then_some(pc + 1)) {
                if next <= pc {
                    return None;
                }
                let edge = incoming.get_mut(next)?;
                *edge = Some(edge.map_or(assigned, |prior| prior & assigned));
            }
        }
        Some(())
    }
}
