//! Shared checked binding, local access facts and logical range arithmetic for
//! a source-only packed read span. There is deliberately no general view ABI.
use super::{Body, PackedF32, PackedOp, Statement};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::{IntTy, Type};
use crate::Span;

pub(crate) const PACKED_READ_NEW: &str = "ReadSpan";
pub const PACKED_READ_BOUNDS: &str = "packed read span outside list length";
pub const PACKED_READ_INDEX: &str = "packed read span index out of bounds";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedReadWindow {
    start: i64,
    count: i64,
}

impl PackedReadWindow {
    pub fn checked(len: i64, start: i64, count: i64) -> Option<Self> {
        if !(0..=PackedF32::MAX).contains(&len) || !(0..=len).contains(&start)
            || !(0..=len - start).contains(&count)
        {
            return None;
        }
        Some(Self { start, count })
    }

    pub fn len(self) -> i64 { self.count }
    pub fn is_empty(self) -> bool { self.count == 0 }

    pub fn index(self, relative: i64) -> Option<i64> {
        (0..self.count).contains(&relative).then(|| self.start + relative)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum PackedReadOp { Len, Get }

impl PackedReadOp {
    pub(crate) fn resolve(name: &str) -> Option<Self> {
        match name { "Len" => Some(Self::Len), "Get" => Some(Self::Get), _ => None }
    }

    pub(crate) fn operation(self) -> PackedOp {
        match self { Self::Len => PackedOp::Len, Self::Get => PackedOp::Get }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackedView {
    pub binding: ExprId,
    pub base: ExprId,
    pub start: ExprId,
    pub count: ExprId,
    pub block: Span,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackedReadSite {
    pub view: ExprId,
    pub receiver: ExprId,
    pub op: PackedReadOp,
    pub index: Option<ExprId>,
}

pub struct PackedReadBinding<'a> {
    pub owner: ExprId,
    pub view: ExprId,
    pub start: &'a Expr,
    pub count: &'a Expr,
}

pub struct PackedReadCall<'a> {
    pub owner: ExprId,
    pub view: ExprId,
    pub op: PackedReadOp,
    pub args: &'a [Expr],
}

fn int32(project: &CheckedProject, e: &Expr) -> bool {
    project.types.get(e.id as usize) == Some(&Type::Int(IntTy::I32))
}

fn place(project: &CheckedProject, e: &Expr, ty: Type) -> bool {
    matches!(e.kind, ExprKind::Ident(_))
        && project.types.get(e.id as usize) == Some(&ty)
        && matches!(project.resolutions.get(e.id as usize), Some(Res::None))
}

// A numeric ID or matching source span alone is not proof. Require the
// binding instruction itself in the exact cached lexical subtree.
fn has_binding(body: &Body, block: Span, init: &Expr, nested: bool) -> bool {
    body.executable_prefix().iter().any(|ins| match &ins.op {
        Statement::Bind { init: original, .. } =>
            nested && body.span == block && std::ptr::eq(original, init),
        Statement::Scope(child) | Statement::While { body: child, .. }
        | Statement::Range { body: child, .. } => has_binding(child, block, init, true),
        Statement::Branch { if_true, if_false, .. } => has_binding(if_true, block, init, true)
            || if_false.as_ref().is_some_and(|child| has_binding(child, block, init, true)),
        _ => false,
    })
}

pub fn packed_read_binding<'a>(project: &CheckedProject, module: usize, init: &'a Expr)
    -> Result<Option<PackedReadBinding<'a>>, &'static str>
{
    let plans = &project.packed_lists;
    let Some(view) = plans.views.get(&init.id) else {
        return if project.types.get(init.id as usize) == Some(&Type::PackedFloat32Read) {
            Err("missing checked packed read declaration")
        } else { Ok(None) };
    };
    let &owner = plans.bindings.get(&view.binding).ok_or("missing packed read owner")?;
    let body = plans.body(project, module, owner).ok_or("missing checked packed read body")?;
    let ExprKind::Call { callee, args } = &init.kind else { return Err("invalid packed read initializer") };
    let (ExprKind::Field { base, name }, [start, count]) = (&callee.kind, args.as_slice())
        else { return Err("invalid packed read operands") };
    if name != PACKED_READ_NEW || base.id != view.base || start.id != view.start || count.id != view.count
        || !place(project, base, Type::PackedFloat32List) || !int32(project, start) || !int32(project, count)
        || !matches!(project.resolutions.get(init.id as usize), Some(Res::Method { name }) if name == PACKED_READ_NEW)
        || project.types.get(init.id as usize) != Some(&Type::PackedFloat32Read)
        || !has_binding(body, view.block, init, false)
    {
        return Err("stale packed read declaration");
    }
    Ok(Some(PackedReadBinding { owner, view: init.id, start, count }))
}

pub fn packed_read_call<'a>(project: &CheckedProject, module: usize, expr: &'a Expr)
    -> Result<Option<PackedReadCall<'a>>, &'static str>
{
    let plans = &project.packed_lists;
    let Some(site) = plans.reads.get(&expr.id) else { return Ok(None) };
    let view = plans.views.get(&site.view).ok_or("missing checked packed read span")?;
    let &owner = plans.bindings.get(&view.binding).ok_or("missing packed read owner")?;
    let ExprKind::Call { callee, args } = &expr.kind else { return Err("invalid packed read call") };
    let ExprKind::Field { base, name } = &callee.kind else { return Err("invalid packed read method") };
    let operands = match (site.op, args.as_slice()) {
        (PackedReadOp::Len, []) => site.index.is_none(),
        (PackedReadOp::Get, [i]) => site.index == Some(i.id) && int32(project, i),
        _ => false,
    };
    if base.id != site.receiver || !place(project, base, Type::PackedFloat32Read)
        || !matches!(project.resolutions.get(expr.id as usize), Some(Res::Method { name: n }) if n == name)
        || PackedReadOp::resolve(name).map(PackedReadOp::operation) != Some(site.op.operation())
        || !operands || plans.body(project, module, owner).is_none()
    {
        return Err("stale packed read access");
    }
    // Both backends additionally require this exact view to be active in
    // the current owner activation, not just to have a checker side table.
    Ok(Some(PackedReadCall { owner, view: site.view, op: site.op, args }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;

    const POSITIVE: &str = include_str!("../../../../tests/fixtures/packed-float32-read-span.wang");

    fn check(s: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<crate::Diagnostic>> {
        build_sources("main.wang", &[("main.wang".into(), s.into())])
    }

    #[test]
    fn packed_read_window_range_and_relative_index_fence() {
        for n in 0..=9 {
            for start in -2..=12 {
                for count in -2..=12 {
                    let expected = start >= 0 && count >= 0 && start + count <= n;
                    let view = PackedReadWindow::checked(n, start, count);
                    assert_eq!(view.is_some(), expected, "{n}/{start}/{count}");
                    if let Some(view) = view {
                        assert_eq!(view.len(), count);
                        for i in -1..=10 {
                            assert_eq!(view.index(i), (i >= 0 && i < count).then(|| start + i));
                        }
                    }
                }
            }
        }
        let n = PackedF32::MAX;
        assert_eq!(PackedReadWindow::checked(n, n - 1, 1).unwrap().index(0), Some(n - 1));
        assert!(PackedReadWindow::checked(n, n, 0).unwrap().is_empty());
        for (len, start, count) in [
            (0, 0, 1), (n, n, 1), (n, 1, i64::MAX), (n, -1, i64::MAX),
            (n, i64::MAX, 1), (n, i64::MIN, 1), (n, 1, i64::MIN), (n + 1, 0, 0),
        ] {
            assert_eq!(PackedReadWindow::checked(len, start, count), None);
        }
    }

    #[test]
    fn packed_read_binding_uses_the_exact_nested_ir_and_owner() {
        let project = check(POSITIVE).unwrap();
        let other = check(POSITIVE).unwrap();
        let key = format!("m{}::independent", project.entry);
        let f = &project.functions[&key];
        let body = super::super::executable_body(&project, f).unwrap().unwrap();
        let Statement::Bind { init: owner, .. } = &body.instructions[0].op else { panic!("owner") };
        let Statement::Scope(block) = &body.instructions[2].op else { panic!("scope") };
        let Statement::Bind { init, .. } = &block.instructions[0].op else { panic!("span") };
        let binding = packed_read_binding(&project, project.entry, init).unwrap().unwrap();
        assert_eq!(binding.owner, owner.id);
        assert_eq!(binding.view, init.id);
        assert_ne!(binding.start.id, binding.count.id);
        assert!(packed_read_binding(&project, project.entry, &init.clone()).is_err());
        assert!(packed_read_binding(&other, other.entry, init).is_err());
        let Statement::Return(Some(read)) = &block.instructions[1].op else { panic!("value return") };
        let call = packed_read_call(&project, project.entry, read).unwrap().unwrap();
        assert_eq!(call.view, binding.view);
        assert_eq!(call.owner, owner.id);
        assert!(matches!(call.op, PackedReadOp::Get));
    }

    #[test]
    fn packed_read_scope_rejects_same_owner_writes_and_value_use_before_runtime() {
        let setup = "let xs: PackedList<float32> = List.NewPackedFloat32(8); let alias = xs;";
        let loan = "let span: PackedRead<float32> = alias.ReadSpan(0, 0);";
        let reject = |src: String, expected: &str| {
            let diagnostics = check(&src).unwrap_err();
            assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(expected)), "{src}: {diagnostics:?}");
        };
        for (use_site, expected) in [
            ("alias.Set(0, 1.0);", "E_PACKED_READ_LOAN"),
            ("let pushed = xs.TryPush(0.0);", "E_PACKED_READ_LOAN"),
            ("if (false) { let ignored = alias.TryPush(0.0); }", "E_PACKED_READ_LOAN"),
            ("{ let again: PackedRead<float32> = xs.ReadSpan(0, 0); }", "E_PACKED_READ_LOAN"),
            ("let saved = span;", "E_PACKED_READ_USE"),
            ("let erased: any = span;", "E_PACKED_READ_USE"),
            ("consume(span);", "E_PACKED_READ_USE"),
            ("let boxed = [span];", "E_PACKED_READ_USE"),
            ("let raw = Bytes.TryGetOption(span, 0);", "E_PACKED_READ_USE"),
            ("span.Set(0, 1.0);", "E_PACKED_READ_USE"),
            ("span[0] = 1.0;", "E_PACKED_READ_USE"),
        ] {
            reject(format!("fn consume(x: any) {{}} fn main() {{ {setup} {{ {loan} {use_site} }} }}"), expected);
        }
        reject(format!("fn main() {{ {setup} {loan} }}"), "E_PACKED_READ_SCOPE");
        reject(format!("fn f() -> any {{ {setup} {{ {loan} return span; }} }} fn main() {{}}"), "E_PACKED_READ_USE");
        reject(format!("fn main() {{ {setup} {{ var span: PackedRead<float32> = xs.ReadSpan(0, 0); }} }}"), "E_PACKED_READ_SCOPE");
        reject(format!("fn main() {{ {setup} {{ let span: PackedRead<int32> = xs.ReadSpan(0, 0); }} }}"), "E_PACKED_READ_TYPE");
        check(POSITIVE).unwrap(); // two allocations in distinct ordinary functions, not one escaped owner
    }
}
