//! All operations after racing the independent trigger and parent
//! cancellation. No third task can be released before the scope drains.
use super::*;

pub(super) struct Observation<'a> {
    pub(super) owner: &'a str,
    pub(super) observer: &'a str,
    pub(super) armed: &'a str,
    pub(super) choice: &'a str,
    pub(super) out: &'a str,
    pub(super) left: &'a str,
    pub(super) right: &'a str,
    pub(super) gl: &'a str,
    pub(super) gr: &'a str,
}

impl Observation<'_> {
    pub(super) fn prove(&self, p: &CheckedProject, ops: &[&Instruction]) -> Option<[Signal; 2]> {
        let [cancel, armed, scope, child, parent_failed, child_failed, exclusive, success, count, bound, complete, arm, merge, loser, done_left, done_right] =
            ops
        else {
            return None;
        };
        fn task<'a>(
            p: &CheckedProject,
            op: &'a Instruction,
            owner: &str,
            name: &str,
        ) -> Option<&'a str> {
            let (flag, call) = binding(op)?;
            let (source, []) = method(p, call, name)? else {
                return None;
            };
            (local_name(p, source, &Type::Task)? == owner
                && p.types.get(call.id as usize) == Some(&Type::Bool))
            .then_some(flag)
        }
        let accepted = task(p, cancel, self.owner, "Cancel")?;
        task_assertion(p, armed, self.armed, "Join", true)?;
        let scope = task(p, scope, self.owner, "Join")?;
        let child = task(p, child, self.observer, "Join")?;
        task_assertion(p, parent_failed, self.owner, "IsFailed", false)?;
        task_assertion(p, child_failed, self.observer, "IsFailed", false)?;
        let (a, b) = binary(
            p,
            assertion(p, exclusive, "Assert")?,
            BinOp::Ne,
            &Type::Bool,
        )?;
        let (ok, [check]) = guard(success)? else {
            return None;
        };
        if local_name(p, a, &Type::Bool)? != accepted
            || local_name(p, b, &Type::Bool)? != scope
            || local_name(p, ok, &Type::Bool)? != scope
            || local_name(p, assertion(p, check, "Assert")?, &Type::Bool)? != child
        {
            return None;
        }

        let (count, len) = binding(count)?;
        let (sink, []) = method(p, len, "Len")? else {
            return None;
        };
        if local_name(p, sink, &signal_type())? != self.out
            || p.types.get(len.id as usize) != Some(&WORD)
        {
            return None;
        }
        let compare = |e: &Expr, op: BinOp, n: i64| {
            let (value, k) = binary(p, e, op, &Type::Bool)?;
            (local_name(p, value, &WORD)? == count && number(p, k, n)).then_some(())
        };
        compare(assertion(p, bound, "Assert")?, BinOp::Le, 2)?;
        let (complete, [full]) = guard(complete)? else {
            return None;
        };
        if local_name(p, complete, &Type::Bool)? != child
            || local_name(p, equality(p, full, 2)?, &WORD)? != count
        {
            return None;
        }
        let (some, [read]) = guard(arm)? else {
            return None;
        };
        compare(some, BinOp::Gt, 0)?;
        let (choice, [yes], [no]) = fork(read)? else {
            return None;
        };
        if local_name(p, choice, &Type::Bool)? != self.choice {
            return None;
        }
        receive(p, equality(p, yes, 2)?, self.out)?;
        receive(p, equality(p, no, -2)?, self.out)?;
        let (both, [read]) = guard(merge)? else {
            return None;
        };
        compare(both, BinOp::Eq, 2)?;
        receive(p, equality(p, read, 3)?, self.out)?;

        // A scoped cancel must never propagate into either captured gate.
        let (choice, [pending_r, open_r], [pending_l, open_l]) = fork(loser)? else {
            return None;
        };
        if local_name(p, choice, &Type::Bool)? != self.choice {
            return None;
        }
        task_assertion(p, pending_r, self.right, "IsDone", false)?;
        task_assertion(p, pending_l, self.left, "IsDone", false)?;
        let right = send_one(p, evaluate(open_r)?, "Send", self.gr)?;
        let left = send_one(p, evaluate(open_l)?, "Send", self.gl)?;
        task_assertion(p, done_left, self.left, "Join", true)?;
        task_assertion(p, done_right, self.right, "Join", true)?;
        Some([right, left])
    }
}
