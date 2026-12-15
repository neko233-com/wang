//! Shared checked binding, local access facts and logical range arithmetic for
//! source-only packed spans. There is deliberately no general view ABI.
use super::{Body, PackedF32, PackedOp, PackedPlace, Statement};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::{IntTy, PackedElement, Type};
use crate::Span;

pub const PACKED_F32_PACKET_LANES: i64 = 4;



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

    pub(crate) fn subwindow(self, start: i64, count: i64) -> Option<Self> {
        let local = Self::checked(self.count, start, count)?;
        // The parent and the child bounds together limit the sum to MAX.
        Some(Self { start: self.start + local.start, count: local.count })
    }

    pub(crate) fn copy_bytes(
        self, logical_len: i64, offset: i64, count: i64,
    ) -> Option<std::ops::Range<usize>> {
        let part = self.subwindow(offset, count)?;
        Self::checked(logical_len, part.start, part.count)?;
        let first = PackedF32::bytes(part.start)?;
        let end = PackedF32::bytes(part.start + part.count)?;
        Some(usize::try_from(first).ok()?..usize::try_from(end).ok()?)
    }

    /// Return exactly one complete packet, bounded by both the lexical loan
    /// and the current initialized owner prefix. No byte end is formed first.
    pub fn packet_byte_range(self, logical_len: i64, relative: i64) -> Option<std::ops::Range<usize>> {
        self.copy_bytes(logical_len, relative, PACKED_F32_PACKET_LANES)
    }

    pub fn len(self) -> i64 { self.count }
    pub fn is_empty(self) -> bool { self.count == 0 }

    pub fn index(self, relative: i64) -> Option<i64> {
        (0..self.count).contains(&relative).then(|| self.start + relative)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackedLoanMode {
    Read,
    Write,
}

impl PackedLoanMode {
    pub fn label(self) -> &'static str {
        match self { Self::Read => "packed read span", Self::Write => "packed write span" }
    }

    pub fn bounds_error(self) -> &'static str {
        match self {
            Self::Read => "packed read span outside list length",
            Self::Write => "packed write span outside list length",
        }
    }

    pub fn index_error(self) -> &'static str {
        match self {
            Self::Read => "packed read span index out of bounds",
            Self::Write => "packed write span index out of bounds",
        }
    }

    pub(crate) fn initializer(self) -> &'static str {
        match self { Self::Read => "ReadSpan", Self::Write => "WriteSpan" }
    }

    pub(crate) fn ty(self, element: PackedElement) -> Type {
        match self { Self::Read => element.read(), Self::Write => element.write() }
    }

    pub fn allows_span(self, op: PackedOp) -> bool {
        matches!((self, op), (_, PackedOp::Len | PackedOp::Get) | (Self::Write, PackedOp::Set))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedLoan {
    pub owner: PackedPlace,
    pub view: ExprId,
    pub mode: PackedLoanMode,
}

impl PackedLoan {
    // Whitelist operations on the *canonical owner*, independent of the
    // source alias that named it. A writable span gives that owner no API.
    pub fn conflicts_with_owner(self, owner: PackedPlace, op: PackedOp) -> bool {
        self.owner == owner
            && !matches!((self.mode, op), (PackedLoanMode::Read, PackedOp::Len | PackedOp::Capacity | PackedOp::Get))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackedView {
    pub loan: PackedLoan,
    pub binding: ExprId,
    pub base: ExprId,
    pub start: ExprId,
    pub count: ExprId,
    pub block: Span,
    pub parent: Option<PackedLoan>,
}

#[derive(Clone, Copy, Debug)]
enum CheckedSpanAction {
    Lane { op: PackedOp, operands: [Option<ExprId>; 2] },
    Copy { source: PackedLoan, source_use: ExprId, operands: [ExprId; 3] },
    CopyWithin { operands: [ExprId; 3] },
    FloatPacket { offset: ExprId, value: Option<ExprId> },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackedSpanSite {
    loan: PackedLoan,
    receiver: ExprId,
    action: CheckedSpanAction,
}

impl PackedSpanSite {
    pub(crate) const COPY_METHOD: &str = "CopyFrom";
    pub(crate) const COPY_WITHIN_METHOD: &str = "CopyWithin";
    pub(crate) const LOAD4_METHOD: &str = "Load4";
    pub(crate) const STORE4_METHOD: &str = "Store4";

    pub(crate) fn uses_simd(&self) -> bool {
        matches!(self.action, CheckedSpanAction::FloatPacket { .. })
    }

    pub(crate) fn float_packet(
        loan: PackedLoan, receiver: ExprId, offset: ExprId, value: Option<ExprId>,
    ) -> Self {
        Self { loan, receiver, action: CheckedSpanAction::FloatPacket { offset, value } }
    }

    pub(crate) fn lane(loan: PackedLoan, receiver: ExprId, op: PackedOp, args: &[Expr]) -> Self {
        let operands = [args.first().map(|a| a.id), args.get(1).map(|a| a.id)];
        Self { loan, receiver, action: CheckedSpanAction::Lane { op, operands } }
    }

    pub(crate) fn copy(
        loan: PackedLoan, receiver: ExprId, source: PackedLoan, source_use: ExprId, operands: [ExprId; 3],
    ) -> Self {
        Self { loan, receiver, action: CheckedSpanAction::Copy { source, source_use, operands } }
    }

    pub(crate) fn copy_within(loan: PackedLoan, receiver: ExprId, operands: [ExprId; 3]) -> Self {
        Self { loan, receiver, action: CheckedSpanAction::CopyWithin { operands } }
    }
}

pub struct PackedSpanBinding<'a> {
    pub loan: PackedLoan,
    pub parent: Option<PackedLoan>,
    pub start: &'a Expr,
    pub count: &'a Expr,
}

#[derive(Clone, Copy)]
enum PackedSpanAction<'a> {
    Lane(PackedOp, &'a [Expr]),
    Copy(PackedLoan, [&'a Expr; 3]),
    CopyWithin([&'a Expr; 3]),
    FloatPacket(PackedFloatPacket<'a>),
}

/// An ordinary SIMD128 value may cross the call boundary; the window remains
/// a checked lexical place, accessible only through the exact active loan.
#[derive(Clone, Copy, Debug)]
pub enum PackedFloatPacket<'a> {
    Load { offset: &'a Expr },
    Store { offset: &'a Expr, value: &'a Expr },
}

pub struct PackedSpanCall<'a> {
    pub loan: PackedLoan,
    action: PackedSpanAction<'a>,
}

impl<'a> PackedSpanCall<'a> {
    pub fn lane(&self) -> Option<(PackedOp, &'a [Expr])> {
        match self.action { PackedSpanAction::Lane(op, args) => Some((op, args)), _ => None }
    }

    pub fn float_packet(&self) -> Option<PackedFloatPacket<'a>> {
        match self.action { PackedSpanAction::FloatPacket(packet) => Some(packet), _ => None }
    }

    /// The source is a proved active loan, not an expression/argument value.
    pub fn copy(&self) -> Option<(PackedLoan, [&'a Expr; 3])> {
        match self.action { PackedSpanAction::Copy(source, args) => Some((source, args)), _ => None }
    }

    /// Both relative ranges are in this one proved active write loan.
    pub fn copy_within(&self) -> Option<[&'a Expr; 3]> {
        match self.action { PackedSpanAction::CopyWithin(args) => Some(args), _ => None }
    }
}

fn int32(project: &CheckedProject, e: &Expr) -> bool {
    project.types.get(e.id as usize) == Some(&Type::Int(IntTy::I32))
}

fn place(project: &CheckedProject, e: &Expr, ty: Type) -> bool {
    matches!(e.kind, ExprKind::Ident(_))
        && project.types.get(e.id as usize) == Some(&ty)
        && matches!(project.resolutions.get(e.id as usize), Some(Res::None))
}

// The exact cached initializer is the proof of the place, not just the
// declared type. To reborrow, its original parent must have been bound in
// an ancestor body before execution enters the child's body.
fn binding_parent<'a>(
    body: &'a Body, block: Span, init: &Expr, nested: bool,
    parent: Option<&PackedView>, inherited: Option<&'a Expr>,
) -> Option<Option<&'a Expr>> {
    let mut available = inherited;
    for instruction in body.executable_prefix() {
        let found = match &instruction.op {
            Statement::Bind { init: original, .. } => {
                if nested && body.span == block && std::ptr::eq(original, init)
                    && (parent.is_none() || inherited.is_some())
                {
                    return Some(inherited);
                }
                if parent.is_some_and(|p| p.block == body.span && p.loan.view == original.id) {
                    available = Some(original);
                }
                None
            }
            Statement::Scope(child) | Statement::While { body: child, .. }
            | Statement::Range { body: child, .. } =>
                binding_parent(child, block, init, true, parent, available),
            Statement::Branch { if_true, if_false, .. } =>
                binding_parent(if_true, block, init, true, parent, available).or_else(||
                    if_false.as_ref().and_then(|child| binding_parent(child, block, init, true, parent, available))),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

pub fn packed_span_binding<'a>(project: &CheckedProject, module: usize, init: &'a Expr)
    -> Result<Option<PackedSpanBinding<'a>>, &'static str>
{
    let plans = &project.packed_lists;
    let Some(view) = plans.views.get(&init.id) else {
        return if matches!(project.types.get(init.id as usize),
            Some(Type::PackedFloat32Read | Type::PackedFloat32Write
                | Type::PackedInt32Read | Type::PackedInt32Write
                | Type::PackedUInt32Read | Type::PackedUInt32Write))
        {
            Err("missing checked packed span declaration")
        } else { Ok(None) };
    };
    let loan = view.loan;
    let body = plans.body(project, module, loan.owner).ok_or("missing checked packed span body")?;
    let ExprKind::Call { callee, args } = &init.kind else { return Err("invalid packed span initializer") };
    let (ExprKind::Field { base, name }, [start, count]) = (&callee.kind, args.as_slice())
        else { return Err("invalid packed span operands") };
    let parent = match view.parent {
        None => None,
        Some(identity) => {
            let parent = plans.views.get(&identity.view).filter(|parent|
                parent.loan == identity && parent.parent.is_none() && parent.binding == view.binding
                && parent.block != view.block && identity.owner == loan.owner
                && identity.mode == PackedLoanMode::Write && loan.mode == PackedLoanMode::Write)
                .ok_or("invalid checked packed write span parent")?;
            Some(parent)
        }
    };
    let element = loan.owner.element();
    let base_type = if parent.is_some() { element.write() } else { element.list() };
    let initializer = loan.mode.initializer();
    if loan.view != init.id || plans.bindings.get(&view.binding) != Some(&loan.owner.declaration())
        || name != initializer || base.id != view.base || start.id != view.start || count.id != view.count
        || !place(project, base, base_type) || !int32(project, start) || !int32(project, count)
        || !matches!(project.resolutions.get(init.id as usize), Some(Res::Method { name }) if name == initializer)
        || project.types.get(init.id as usize) != Some(&loan.mode.ty(element))
    {
        return Err("stale packed span declaration");
    }
    let original = binding_parent(body, view.block, init, false, parent, None)
        .ok_or("missing checked lexical packed span binding")?;
    if let Some(expected) = view.parent {
        let original = original.ok_or("missing checked packed write span ancestor")?;
        let checked = packed_span_binding(project, module, original)?
            .ok_or("missing checked packed write span parent")?;
        if checked.loan != expected || checked.parent.is_some() {
            return Err("detached checked packed write span parent");
        }
    }
    Ok(Some(PackedSpanBinding { loan, parent: view.parent, start, count }))
}

pub fn packed_span_call<'a>(project: &CheckedProject, module: usize, expr: &'a Expr)
    -> Result<Option<PackedSpanCall<'a>>, &'static str>
{
    let plans = &project.packed_lists;
    let Some(site) = plans.span_calls.get(&expr.id) else { return Ok(None) };
    let body_of = |loan: PackedLoan| {
        let view = plans.views.get(&loan.view)?;
        if view.loan != loan || plans.bindings.get(&view.binding) != Some(&loan.owner.declaration()) {
            return None;
        }
        plans.body(project, module, loan.owner)
    };
    let loan = site.loan;
    let body = body_of(loan).ok_or("missing checked packed span source")?;
    let ExprKind::Call { callee, args } = &expr.kind else { return Err("invalid packed span call") };
    let ExprKind::Field { base, name } = &callee.kind else { return Err("invalid packed span method") };
    let element = loan.owner.element();
    if base.id != site.receiver || !place(project, base, loan.mode.ty(element))
        || !matches!(project.resolutions.get(expr.id as usize), Some(Res::Method { name: n }) if n == name)
    {
        return Err("stale packed span access");
    }
    // The expression result may be contextually widened. Proofs bind the
    // receiver, source window (if any) and operand types, not a coerced result.
    let action = match site.action {
        CheckedSpanAction::Lane { op, operands } => {
            let (params, _) = op.signature(element);
            let seen = [args.first().map(|a| a.id), args.get(1).map(|a| a.id)];
            if PackedOp::resolve(name) != Some(op) || !loan.mode.allows_span(op)
                || args.len() != params.len() || seen != operands
                || !args.iter().zip(params).all(|(arg, ty)| project.types.get(arg.id as usize) == Some(ty))
            {
                return Err("stale packed span access");
            }
            PackedSpanAction::Lane(op, args)
        }
        CheckedSpanAction::Copy { source, source_use, operands } => {
            let [source_expr, dst_at, src_at, count] = args.as_slice()
                else { return Err("invalid checked packed copy operands") };
            if name != PackedSpanSite::COPY_METHOD || loan.mode != PackedLoanMode::Write
                || source.mode != PackedLoanMode::Read || loan.owner == source.owner
                || loan.owner.slot() == source.owner.slot() || source.owner.element() != element
                || source_expr.id != source_use || !place(project, source_expr, source.mode.ty(element))
                || [dst_at.id, src_at.id, count.id] != operands
                || ![dst_at, src_at, count].into_iter().all(|arg| int32(project, arg))
                || !body_of(source).is_some_and(|other| std::ptr::eq(other, body))
            {
                return Err("stale checked packed copy");
            }
            PackedSpanAction::Copy(source, [dst_at, src_at, count])
        }
        CheckedSpanAction::CopyWithin { operands } => {
            let [dst_at, src_at, count] = args.as_slice()
                else { return Err("invalid checked packed within-copy operands") };
            if name != PackedSpanSite::COPY_WITHIN_METHOD || loan.mode != PackedLoanMode::Write
                || [dst_at.id, src_at.id, count.id] != operands
                || ![dst_at, src_at, count].into_iter().all(|arg| int32(project, arg))
            {
                return Err("stale checked packed within-copy");
            }
            PackedSpanAction::CopyWithin([dst_at, src_at, count])
        }
        CheckedSpanAction::FloatPacket { offset, value } => {
            if element != PackedElement::F32 {
                return Err("invalid packed SIMD element");
            }
            let packet = match (loan.mode, name.as_str(), args.as_slice(), value) {
                (PackedLoanMode::Read, PackedSpanSite::LOAD4_METHOD, [at], None)
                    if at.id == offset && int32(project, at) =>
                    PackedFloatPacket::Load { offset: at },
                (PackedLoanMode::Write, PackedSpanSite::STORE4_METHOD, [at, vector], Some(id))
                    if at.id == offset && int32(project, at) && vector.id == id
                        && project.types.get(vector.id as usize) == Some(&Type::Float32x4) =>
                    PackedFloatPacket::Store { offset: at, value: vector },
                _ => return Err("stale checked packed SIMD access"),
            };
            PackedSpanAction::FloatPacket(packet)
        }
    };
    // Both backends additionally require the exact token(s) to be active.
    Ok(Some(PackedSpanCall { loan, action }))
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
        let binding = packed_span_binding(&project, project.entry, init).unwrap().unwrap();
        assert_eq!(binding.loan.owner, project.packed_lists.place(owner.id).unwrap());
        assert_eq!(binding.loan.view, init.id);
        assert_ne!(binding.start.id, binding.count.id);
        assert!(packed_span_binding(&project, project.entry, &init.clone()).is_err());
        assert!(packed_span_binding(&other, other.entry, init).is_err());
        let Statement::Return(Some(read)) = &block.instructions[1].op else { panic!("value return") };
        let call = packed_span_call(&project, project.entry, read).unwrap().unwrap();
        assert_eq!(call.loan.view, binding.loan.view);
        assert_eq!(call.loan.owner, binding.loan.owner);
        assert_eq!(call.lane().unwrap().0, PackedOp::Get);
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

    #[test]
    fn packed_pair_two_live_loans_do_not_weaken_same_owner_conflicts() {
        let setup = "let positions: PackedList<float32> = List.NewPackedFloat32(1);
            let p = positions;
            let velocities: PackedList<float32> = List.NewPackedFloat32(1);
            let v = velocities;";
        let read = "let r: PackedRead<float32> = v.ReadSpan(0, 0);";
        let write = "let w: PackedWrite<float32> = p.WriteSpan(0, 0);";
        // Compile-time classification only. A loan may end without ending
        // the other token; a later borrower may then reuse just that slot.
        check(&format!("fn main() {{ {setup}
            {{ {read} {{ {write} let count = r.Len() + w.Len(); }}
                let capacity = p.Capacity();
                {{ {write} let count = w.Len() + r.Len(); }}
            }}
        }}")).unwrap();
        for (site, code) in [
            ("let len = p.Len();", "E_PACKED_WRITE_LOAN"),
            ("let ok = positions.TryPush(0.0);", "E_PACKED_WRITE_LOAN"),
            ("let ok = velocities.TryPush(0.0);", "E_PACKED_READ_LOAN"),
            ("v.Set(0, 0.0);", "E_PACKED_READ_LOAN"),
            ("let dup: PackedRead<float32> = positions.ReadSpan(0, 0);", "E_PACKED_WRITE_LOAN"),
            ("let dup: PackedWrite<float32> = velocities.WriteSpan(0, 0);", "E_PACKED_READ_LOAN"),
        ] {
            let src = format!("fn main() {{ {setup} {{ {read} {{ {write} {site} }} }} }}");
            let errors = check(&src).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{src}: {errors:?}");
        }
    }

    #[test]
    fn packed_reborrow_relative_ranges_are_bounded_by_the_parent() {
        for len in 0..=6 {
            for start in 0..=len {
                for count in 0..=len - start {
                    let outer = PackedReadWindow::checked(len, start, count).unwrap();
                    for sub in -1..=len + 1 {
                        for width in -1..=len + 1 {
                            let expected = sub >= 0 && width >= 0 && sub + width <= count;
                            let part = outer.subwindow(sub, width);
                            assert_eq!(part.is_some(), expected, "{len}/{start}/{count}/{sub}/{width}");
                            if let Some(part) = part {
                                assert_eq!(part.len(), width);
                                for i in -1..=len + 1 {
                                    assert_eq!(part.index(i), (0..width).contains(&i).then(|| start + sub + i));
                                }
                            }
                        }
                    }
                }
            }
        }
        let end = PackedF32::MAX;
        let parent = PackedReadWindow::checked(end, end - 3, 3).unwrap();
        assert_eq!(parent.subwindow(2, 1).unwrap().index(0), Some(end - 1));
        assert!(parent.subwindow(3, 0).unwrap().is_empty());
        assert!(parent.subwindow(3, 1).is_none());
        assert!(parent.subwindow(i64::MAX, 1).is_none());
        assert!(parent.subwindow(i64::MIN, 0).is_none());
        assert!(parent.subwindow(1, i64::MAX).is_none());
        assert!(parent.subwindow(1, i64::MIN).is_none());
    }

    #[test]
    fn packed_reborrow_requires_the_exact_cached_parent_and_child() {
        let src = "fn main() {
            let rows: PackedList<float32> = List.NewPackedFloat32(0);
            {
                let parent: PackedWrite<float32> = rows.WriteSpan(0, 0);
                {
                    let child: PackedWrite<float32> = parent.WriteSpan(parent.Len(), 0);
                    let length = child.Len();
                }
                let length = parent.Len();
            }
        }";
        let p = check(src).unwrap();
        let other = check(src).unwrap();
        let body = super::super::executable_body(&p, &p.functions[&p.main_key().unwrap()]).unwrap().unwrap();
        let Statement::Scope(outer) = &body.instructions[1].op else { panic!("outer block") };
        let Statement::Bind { init: parent, .. } = &outer.instructions[0].op else { panic!("parent") };
        let Statement::Scope(inner) = &outer.instructions[1].op else { panic!("inner block") };
        let Statement::Bind { init: child, .. } = &inner.instructions[0].op else { panic!("child") };
        let parent = packed_span_binding(&p, p.entry, parent).unwrap().unwrap();
        let part = packed_span_binding(&p, p.entry, child).unwrap().unwrap();
        assert!(parent.parent.is_none());
        assert_eq!(part.parent, Some(parent.loan));
        assert_eq!(part.loan.owner, parent.loan.owner);
        assert_ne!(part.loan.view, parent.loan.view);
        assert!(packed_span_binding(&p, p.entry, &child.clone()).is_err());
        assert!(packed_span_binding(&other, other.entry, child).is_err());
        let Statement::Bind { init: len, .. } = &inner.instructions[1].op else { panic!("Len") };
        assert_eq!(packed_span_call(&p, p.entry, len).unwrap().unwrap().loan, part.loan);
    }

    #[test]
    fn packed_reborrow_keeps_parent_and_owner_exclusive_at_check_time() {
        let owner = "let row: PackedList<float32> = List.NewPackedFloat32(0); let alias = row;";
        let parent = "let p: PackedWrite<float32> = alias.WriteSpan(0, 0);";
        let child = "let c: PackedWrite<float32> = p.WriteSpan(p.Len(), 0);";
        let reject = |s: String, code: &str| {
            let errors = check(&s).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{s}: {errors:?}");
        };
        reject(format!("fn main() {{ {owner} {{ {parent} {child} }} }}"), "E_PACKED_WRITE_LOAN");
        for (site, code) in [
            ("let n = p.Len();", "E_PACKED_WRITE_LOAN"),
            ("let n = row.Len();", "E_PACKED_WRITE_LOAN"),
            ("let ok = alias.TryPush(2.0);", "E_PACKED_WRITE_LOAN"),
            ("{ let too_deep: PackedWrite<float32> = c.WriteSpan(0, 0); }", "E_PACKED_WRITE_LOAN"),
            ("{ let busy: PackedWrite<float32> = p.WriteSpan(0, 0); }", "E_PACKED_WRITE_LOAN"),
            ("let escaped: any = c;", "E_PACKED_WRITE_USE"),
            ("use_any(c);", "E_PACKED_WRITE_USE"),
        ] {
            reject(format!("fn use_any(value: any) {{}} fn main() {{ {owner} {{ {parent} {{ {child} {site} }} }} }}"), code);
        }
        reject(format!("fn main() {{ {owner} {{ {parent}
            {{ let dst: PackedRead<float32> = p.ReadSpan(0, 0); }} }} }}"), "E_PACKED_READ_INIT");
        reject(format!("fn main() {{ {owner} {{
            let read: PackedRead<float32> = row.ReadSpan(0, 0);
            {{ let dst: PackedWrite<float32> = read.WriteSpan(0, 0); }} }} }}"), "E_PACKED_WRITE_LOAN");
        reject("fn main() { let invented: any = 1;
            { let dst: PackedWrite<float32> = invented.WriteSpan(0, 0); } }".into(), "E_PACKED_WRITE_INIT");
        check(include_str!("../../../../tests/fixtures/packed-float32-write-reborrow.wang")).unwrap();
    }

    #[test]
    fn packed_window_copy_bounded_byte_ranges_are_exact() {
        for len in 0..=9 {
            for base in 0..=len {
                for width in 0..=len - base {
                    let range = PackedReadWindow::checked(len, base, width).unwrap();
                    for start in -1..=len + 1 {
                        for count in -1..=len + 1 {
                            let expected = (start >= 0 && count >= 0 && start + count <= width)
                                .then(|| (4 + 4 * (base + start)) as usize..(4 + 4 * (base + start + count)) as usize);
                            assert_eq!(range.copy_bytes(len, start, count), expected);
                        }
                    }
                }
            }
        }
        let end = PackedF32::MAX;
        let tail = PackedReadWindow::checked(end, end - 2, 2).unwrap();
        assert_eq!(tail.copy_bytes(end, 1, 1), Some(2_147_483_640..2_147_483_644));
        assert_eq!(tail.copy_bytes(end, 2, 0), Some(2_147_483_644..2_147_483_644));
        assert!(tail.copy_bytes(end - 1, 1, 1).is_none()); // absolute logical length
        assert!(tail.copy_bytes(end - 1, 2, 0).is_none()); // an empty range still checks
        for (offset, count) in [(i64::MIN, 0), (i64::MAX, 1), (0, i64::MAX), (0, i64::MIN)] {
            assert!(tail.copy_bytes(end, offset, count).is_none());
        }
    }

    #[test]
    fn packed_window_copy_plan_captures_two_checked_births_in_source_order() {
        let src = "fn main() {
            let left: PackedList<float32> = List.NewPackedFloat32(0);
            let right: PackedList<float32> = List.NewPackedFloat32(0);
            {
                let read: PackedRead<float32> = left.ReadSpan(0, 0);
                let write: PackedWrite<float32> = right.WriteSpan(0, 0);
                let copied = write.CopyFrom(read, 0, 0, 0);
            }
        }";
        let p = check(src).unwrap();
        let body = super::super::executable_body(&p, &p.functions[&p.main_key().unwrap()]).unwrap().unwrap();
        let Statement::Scope(block) = &body.instructions[2].op else { panic!("loan scope") };
        let bind = |index: usize| match &block.instructions[index].op {
            Statement::Bind { init, .. } => init,
            _ => panic!("bound operation"),
        };
        let read = packed_span_binding(&p, p.entry, bind(0)).unwrap().unwrap();
        let write = packed_span_binding(&p, p.entry, bind(1)).unwrap().unwrap();
        let plan = packed_span_call(&p, p.entry, bind(2)).unwrap().unwrap();
        let (source, operands) = plan.copy().unwrap();
        assert_eq!(source, read.loan);
        assert_eq!(plan.loan, write.loan);
        assert_ne!(source.owner, plan.loan.owner);
        assert_ne!(source.owner.slot(), plan.loan.owner.slot());
        assert!(plan.lane().is_none());
        let mut moved = bind(2).clone();
        let ExprKind::Call { args, .. } = &mut moved.kind else { panic!("copy call") };
        assert_eq!(operands.map(|item| item.id), [args[1].id, args[2].id, args[3].id]);
        args.swap(1, 2);
        assert!(packed_span_call(&p, p.entry, &moved).is_err());
    }

    #[test]
    fn packed_within_binds_one_exact_write_birth_and_three_ordered_int32_operands() {
        let src = "fn main() {
            let data: PackedList<float32> = List.NewPackedFloat32(0);
            {
                let write: PackedWrite<float32> = data.WriteSpan(0, 0);
                let copied = write.CopyWithin(0, 0, 0);
            }
        }";
        let p = check(src).unwrap();
        let body = super::super::executable_body(&p, &p.functions[&p.main_key().unwrap()]).unwrap().unwrap();
        let Statement::Scope(block) = &body.instructions[1].op else { panic!("loan scope") };
        let Statement::Bind { init: view, .. } = &block.instructions[0].op else { panic!("view") };
        let Statement::Bind { init: call, .. } = &block.instructions[1].op else { panic!("copy") };
        let loan = packed_span_binding(&p, p.entry, view).unwrap().unwrap().loan;
        let plan = packed_span_call(&p, p.entry, call).unwrap().unwrap();
        assert_eq!(plan.loan, loan);
        assert_eq!(loan.mode, PackedLoanMode::Write);
        assert!(plan.copy().is_none() && plan.lane().is_none());
        let ops = plan.copy_within().unwrap();
        assert!(ops.into_iter().all(|arg| int32(&p, arg)));
        let mut detached = call.clone();
        let ExprKind::Call { args, .. } = &mut detached.kind else { panic!("copy call") };
        assert_eq!(ops.map(|operand| operand.id), [args[0].id, args[1].id, args[2].id]);
        args.swap(0, 1);
        assert!(packed_span_call(&p, p.entry, &detached).is_err());

        check(include_str!("../../../../tests/fixtures/packed-float32-copy-within.wang")).unwrap();
    }

    #[test]
    fn packed_window_copy_rejects_unproved_uses_at_check_time() {
        let owners = "let l: PackedList<float32> = List.NewPackedFloat32(0);
            let r: PackedList<float32> = List.NewPackedFloat32(0);";
        let spans = "let src: PackedRead<float32> = l.ReadSpan(0, 0);
            let dst: PackedWrite<float32> = r.WriteSpan(0, 0);";
        let reject = |s: String, code: &str| {
            let errors = check(&s).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{s}: {errors:?}");
        };
        for (case, code) in [
            ("let n = dst.CopyFrom(dst, 0, 0, 0);", "E_PACKED_WRITE_COPY"),
            ("let n = src.CopyFrom(src, 0, 0, 0);", "E_PACKED_READ_COPY"),
            ("let n = dst.CopyFrom(l, 0, 0, 0);", "E_PACKED_WRITE_COPY"),
            ("let unknown: any = 0; let n = dst.CopyFrom(unknown, 0, 0, 0);", "E_PACKED_WRITE_COPY"),
            ("let n = dst.CopyFrom(src, 0, 0);", "E_PACKED_WRITE_COPY"),
            ("{ let child: PackedWrite<float32> = dst.WriteSpan(0, 0); let n = dst.CopyFrom(src, 0, 0, 0); }",
                "E_PACKED_WRITE_LOAN"),
            ("let same: PackedRead<float32> = r.ReadSpan(0, 0); let n = dst.CopyFrom(same, 0, 0, 0);",
                "E_PACKED_WRITE_LOAN"),
        ] {
            reject(format!("fn main() {{ {owners} {{ {spans} {case} }} }}"), code);
        }
        reject(format!("fn main() {{ {owners}
            {{ let dead: PackedRead<float32> = l.ReadSpan(0, 0); }}
            {{ let dst: PackedWrite<float32> = r.WriteSpan(0, 0); let n = dst.CopyFrom(dead, 0, 0, 0); }}
        }}"), "E_PACKED_WRITE_COPY");
        reject(format!("async fn bad() {{ {owners} {{ {spans} let n = dst.CopyFrom(src, 0, 0, 0); }} }} fn main() {{}}"),
            "E_PACKED_LIST_CONTEXT");
        check(include_str!("../../../../tests/fixtures/packed-float32-cross-window-copy.wang")).unwrap();
    }

    const WRITABLE: &str = include_str!("../../../../tests/fixtures/packed-float32-write-span.wang");

    #[test]
    fn packed_write_loan_matrix_is_owner_and_mode_specific() {
        use PackedOp::*;
        let owner = PackedPlace::new(8, 0).unwrap();
        let other = PackedPlace::new(9, 1).unwrap();
        let loan = PackedLoan { owner, view: 13, mode: PackedLoanMode::Write };
        let read = PackedLoan { mode: PackedLoanMode::Read, ..loan };
        for op in [Len, Capacity, Get, Set, TryPush] {
            assert!(loan.conflicts_with_owner(owner, op), "{op:?}");
            assert!(!loan.conflicts_with_owner(other, op), "{op:?}");
            assert_eq!(read.conflicts_with_owner(owner, op), matches!(op, Set | TryPush));
            assert_eq!(loan.mode.allows_span(op), matches!(op, Len | Get | Set));
            assert_eq!(read.mode.allows_span(op), matches!(op, Len | Get));
        }
        assert_ne!(loan, read);
        assert_ne!(loan, PackedLoan { view: 14, ..loan });
    }

    #[test]
    fn packed_write_uses_exact_nested_binding_and_two_operands() {
        let project = check(WRITABLE).unwrap();
        let other = check(WRITABLE).unwrap();
        let key = format!("m{}::independent", project.entry);
        let f = &project.functions[&key];
        let body = super::super::executable_body(&project, f).unwrap().unwrap();
        let Statement::Bind { init: owner, .. } = &body.instructions[0].op else { panic!("owner") };
        let Statement::Scope(block) = &body.instructions[2].op else { panic!("scope") };
        let Statement::Bind { init, .. } = &block.instructions[0].op else { panic!("span") };
        let binding = packed_span_binding(&project, project.entry, init).unwrap().unwrap();
        let owner = project.packed_lists.place(owner.id).unwrap();
        assert_eq!(binding.loan, PackedLoan { owner, view: init.id, mode: PackedLoanMode::Write });
        assert_ne!(binding.start.id, binding.count.id);
        assert!(packed_span_binding(&project, project.entry, &init.clone()).is_err());
        assert!(packed_span_binding(&other, other.entry, init).is_err());
        let Statement::Evaluate(set) = &block.instructions[1].op else { panic!("set") };
        let call = packed_span_call(&project, project.entry, set).unwrap().unwrap();
        assert_eq!(call.loan, binding.loan);
        assert_eq!(call.lane().unwrap().0, PackedOp::Set);
        assert_eq!(call.lane().unwrap().1.len(), 2);
        let mut detached = set.clone();
        let ExprKind::Call { args, .. } = &mut detached.kind else { panic!("call") };
        args.swap(0, 1);
        assert!(packed_span_call(&project, project.entry, &detached).is_err());
    }

    #[test]
    fn packed_write_scope_rejects_owner_alias_access_and_view_escape() {
        let setup = "let xs: PackedList<float32> = List.NewPackedFloat32(8); let alias = xs;";
        let loan = "let edit: PackedWrite<float32> = alias.WriteSpan(0, 0);";
        let reject = |src: String, expected: &str| {
            let diagnostics = check(&src).unwrap_err();
            assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(expected)), "{src}: {diagnostics:?}");
        };
        for (site, expected) in [
            ("let n = xs.Len();", "E_PACKED_WRITE_LOAN"),
            ("let n = alias.Capacity();", "E_PACKED_WRITE_LOAN"),
            ("let v = alias.Get(0);", "E_PACKED_WRITE_LOAN"),
            ("if (false) { xs.Set(0, 1.0); }", "E_PACKED_WRITE_LOAN"),
            ("let ok = alias.TryPush(1.0);", "E_PACKED_WRITE_LOAN"),
            ("let x: PackedRead<float32> = xs.ReadSpan(0, 0);", "E_PACKED_WRITE_LOAN"),
            ("{ let x: PackedWrite<float32> = alias.WriteSpan(0, 0); }", "E_PACKED_WRITE_LOAN"),
            ("edit.Set(xs.Len(), 1.0);", "E_PACKED_WRITE_LOAN"),
            ("let n = edit.Capacity();", "E_PACKED_WRITE_USE"),
            ("let ok = edit.TryPush(1.0);", "E_PACKED_WRITE_USE"),
            ("let copy = edit;", "E_PACKED_WRITE_USE"),
            ("let erased: any = edit;", "E_PACKED_WRITE_USE"),
            ("let boxed = [edit];", "E_PACKED_WRITE_USE"),
            ("let raw = Bytes.TryGetOption(edit, 0);", "E_PACKED_WRITE_USE"),
            ("consume(edit);", "E_PACKED_WRITE_USE"),
            ("edit[0] = 1.0;", "E_PACKED_WRITE_USE"),
        ] {
            reject(format!("fn consume(x: any) {{}} fn main() {{ {setup} {{ {loan} {site} }} }}"), expected);
        }
        reject(format!("fn main() {{ {setup} {loan} }}"), "E_PACKED_WRITE_SCOPE");
        reject(format!("fn f() -> any {{ {setup} {{ {loan} return edit; }} }} fn main() {{}}"), "E_PACKED_WRITE_USE");
        reject(format!("fn main() {{ {setup} {{ var edit: PackedWrite<float32> = xs.WriteSpan(0, 0); }} }}"),
            "E_PACKED_WRITE_SCOPE");
        reject(format!("fn main() {{ {setup} {{ let edit: PackedWrite<int32> = xs.WriteSpan(0, 0); }} }}"),
            "E_PACKED_WRITE_TYPE");
        reject(format!("fn main() {{ {setup} {{ let edit: PackedWrite<float32> = xs.ReadSpan(0, 0); }} }}"),
            "E_PACKED_WRITE_INIT");
        reject(format!("fn main() {{ {setup} {{ let read: PackedRead<float32> = xs.ReadSpan(0, 0); {loan} }} }}"),
            "E_PACKED_READ_LOAN");
        let out_of_scope = format!("fn main() {{ {setup} {{ {loan} }} let n = edit.Len(); }}");
        assert!(check(&out_of_scope).is_err());
        check(WRITABLE).unwrap(); // independently created owners and lexical loop exits remain legal
    }
}
