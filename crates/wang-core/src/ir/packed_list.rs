//! A packed binary32 list is an owned local place, not a mutable byte handle.
//! Only checked operations below can access an owner. Aliases have no carrier.
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::{executable_body, FunctionBody, Statement};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::source::SourceFile;
use crate::types::{FloatTy, IntTy, Type};
use crate::Span;

pub const PACKED_NEW: &str = "List.NewPackedFloat32";
pub const PACKED_CAP_ERROR: &str = "packed float32 capacity out of range";
pub const PACKED_ROW_ERROR: &str = "packed float32 index out of bounds";

/// The only admitted layout. The count precedes the little-endian lanes.
/// The maximum makes the *entire* backing length fit the byte operator.
pub struct PackedF32;

impl PackedF32 {
    pub const WIDTH: i64 = 4;
    pub const HEADER: i64 = 4;
    pub const MAX: i64 = (i32::MAX as i64 - Self::HEADER) / Self::WIDTH;

    pub fn bytes(capacity: i64) -> Option<i64> {
        (0..=Self::MAX).contains(&capacity)
            .then(|| Self::HEADER + capacity * Self::WIDTH)
    }

    pub fn next(count: i64, capacity: i64) -> Option<i64> {
        Self::bytes(capacity)?;
        if count < 0 || count > capacity || count == Self::MAX {
            return None;
        }
        Some(if count < capacity { capacity } else { (capacity * 2).clamp(1, Self::MAX) })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PackedOp {
    Len,
    Capacity,
    Get,
    Set,
    TryPush,
}

impl PackedOp {
    pub(crate) fn resolve(name: &str) -> Option<Self> {
        match name {
            "Len" => Some(Self::Len),
            "Capacity" => Some(Self::Capacity),
            "Get" => Some(Self::Get),
            "Set" => Some(Self::Set),
            "TryPush" => Some(Self::TryPush),
            _ => None,
        }
    }

    pub(crate) fn signature(self) -> (&'static [Type], Type) {
        const INDEX: Type = Type::Int(IntTy::I32);
        const ELEM: Type = Type::Float(FloatTy::F32);
        static GET: [Type; 1] = [INDEX];
        static SET: [Type; 2] = [INDEX, ELEM];
        static PUSH: [Type; 1] = [ELEM];
        match self {
            Self::Len | Self::Capacity => (&[], INDEX),
            Self::Get => (&GET, ELEM),
            Self::Set => (&SET, Type::Void),
            Self::TryPush => (&PUSH, Type::Bool),
        }
    }
}

/// Checked identity of one constructor in its ordinary synchronous body.
/// Slots are assigned in declaration order, and are local to an activation.
/// The declaration still distinguishes different bodies and alias origins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackedPlace {
    declaration: ExprId,
    slot: usize,
}

impl PackedPlace {
    pub const LIMIT: usize = 2;

    pub(crate) fn new(declaration: ExprId, slot: usize) -> Option<Self> {
        (slot < Self::LIMIT).then_some(Self { declaration, slot })
    }

    pub fn declaration(self) -> ExprId { self.declaration }
    pub fn slot(self) -> usize { self.slot }
}

#[derive(Clone, Debug)]
pub(crate) struct PackedOwner {
    pub place: PackedPlace,
    pub source: Arc<SourceFile>,
    pub body: FunctionBody,
    pub function: String,
    pub module: usize,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct PackedUse {
    pub binding: ExprId,
    pub receiver: ExprId,
    pub op: PackedOp,
    pub operands: Vec<ExprId>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PackedLists {
    pub owners: BTreeMap<ExprId, PackedOwner>,
    pub bindings: HashMap<ExprId, ExprId>,
    pub methods: HashMap<ExprId, PackedUse>,
    pub views: HashMap<ExprId, super::PackedView>,
    pub span_calls: HashMap<ExprId, super::PackedSpanSite>,
}

impl PackedLists {
    pub(crate) fn place(&self, declaration: ExprId) -> Option<PackedPlace> {
        let place = self.owners.get(&declaration)?.place;
        (place.declaration() == declaration).then_some(place)
    }

    pub(super) fn body<'p>(&self, project: &'p CheckedProject, module: usize, place: PackedPlace)
        -> Option<&'p super::Body>
    {
        let owner = self.owners.get(&place.declaration())?;
        if owner.place != place {
            return None;
        }
        let f = project.functions.get(&owner.function)?;
        if owner.module != module || f.module != module || f.key != owner.function
            || f.is_async || f.is_extern || !f.type_params.is_empty()
            || f.generic_instance.is_some() || !f.annotations.is_empty()
            || !f.statements.same_cache(&owner.body)
            || !Arc::ptr_eq(&owner.source, &project.modules.get(module)?.source)
        {
            return None;
        }
        executable_body(project, f).ok().flatten()
    }
}

pub enum PackedBinding<'a> {
    Allocate { owner: PackedPlace, capacity: &'a Expr },
    Alias { owner: PackedPlace },
}

pub fn packed_binding<'a>(project: &CheckedProject, module: usize, init: &'a Expr)
    -> Result<Option<PackedBinding<'a>>, &'static str>
{
    if project.packed_lists.owners.is_empty() {
        return Ok(None);
    }
    let Some(&declaration) = project.packed_lists.bindings.get(&init.id) else {
        return if project.types.get(init.id as usize) == Some(&Type::PackedFloat32List) {
            Err("missing packed list binding")
        } else { Ok(None) };
    };
    let owner = project.packed_lists.place(declaration).ok_or("missing checked packed list owner")?;
    let body = project.packed_lists.body(project, module, owner)
        .ok_or("missing checked packed list function")?;
    if !body.executable_prefix().iter().any(|i| matches!(&i.op,
        Statement::Bind { init: checked, .. } if std::ptr::eq(checked, init)))
        || project.types.get(init.id as usize) != Some(&Type::PackedFloat32List)
    {
        return Err("detached packed list initializer");
    }
    match (&init.kind, project.resolutions.get(init.id as usize)) {
        (ExprKind::Call { args, .. }, Some(Res::Builtin { name }))
            if init.id == owner.declaration() && name == PACKED_NEW && args.len() == 1
                && project.types.get(args[0].id as usize) == Some(&Type::Int(IntTy::I32)) =>
            Ok(Some(PackedBinding::Allocate { owner, capacity: &args[0] })),
        (ExprKind::Ident(_), Some(Res::None)) if init.id != owner.declaration() =>
            Ok(Some(PackedBinding::Alias { owner })),
        _ => Err("invalid packed list binding"),
    }
}

pub struct PackedCall<'a> {
    pub owner: PackedPlace,
    pub op: PackedOp,
    pub args: &'a [Expr],
}

pub fn packed_call<'a>(project: &CheckedProject, module: usize, expr: &'a Expr)
    -> Result<Option<PackedCall<'a>>, &'static str>
{
    if project.packed_lists.methods.is_empty() {
        return Ok(None);
    }
    let Some(site) = project.packed_lists.methods.get(&expr.id) else { return Ok(None) };
    let owner = project.packed_lists.bindings.get(&site.binding)
        .and_then(|&declaration| project.packed_lists.place(declaration))
        .ok_or("missing packed list receiver")?;
    let ExprKind::Call { callee, args } = &expr.kind else { return Err("invalid packed call") };
    let ExprKind::Field { base, name } = &callee.kind else { return Err("invalid packed method") };
    let (params, _) = site.op.signature();
    if base.id != site.receiver || !matches!(base.kind, ExprKind::Ident(_))
        || project.types.get(base.id as usize) != Some(&Type::PackedFloat32List)
        || !matches!(project.resolutions.get(base.id as usize), Some(Res::None))
        || !matches!(project.resolutions.get(expr.id as usize), Some(Res::Method { name: n }) if n == name)
        || PackedOp::resolve(name) != Some(site.op)
        || !args.iter().map(|a| a.id).eq(site.operands.iter().copied())
        || args.len() != params.len()
        || !args.iter().zip(params).all(|(a, t)| project.types.get(a.id as usize) == Some(t))
        || project.packed_lists.body(project, module, owner).is_none()
    {
        return Err("stale packed list operation");
    }
    Ok(Some(PackedCall { owner, op: site.op, args }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::{build_sources, check_snapshot};

    const POSITIVE: &str = include_str!("../../../../tests/fixtures/packed-float32-list.wang");

    #[test]
    fn packed_float32_only_admits_the_exact_owner_and_local_aliases() {
        let sources = [("main.wang".to_owned(), POSITIVE.to_owned())];
        let p = build_sources("main.wang", &sources).unwrap();
        let other = build_sources("main.wang", &sources).unwrap();
        let function = &p.functions[&p.main_key().unwrap()];
        let body = executable_body(&p, function).unwrap().unwrap();
        let init = |index: usize| {
            let Statement::Bind { init, .. } = &body.instructions[index].op else {
                panic!("expected a local let");
            };
            init
        };
        let owner = p.packed_lists.place(init(0).id).unwrap();
        assert_eq!(owner.slot(), 0);
        assert!(matches!(packed_binding(&p, p.entry, init(0)),
            Ok(Some(PackedBinding::Allocate { owner: id, .. })) if id == owner));
        for i in [1, 2] {
            assert!(matches!(packed_binding(&p, p.entry, init(i)),
                Ok(Some(PackedBinding::Alias { owner: id })) if id == owner));
        }
        assert!(packed_binding(&p, p.entry, init(3)).unwrap().is_none()); // ordinary List
        assert!(packed_binding(&p, p.entry, &init(0).clone()).is_err());
        assert!(packed_binding(&other, other.entry, init(0)).is_err());
        for i in 0..3 {
            assert_eq!(p.types[init(i).id as usize], Type::PackedFloat32List);
        }
        assert!(matches!(p.types[init(3).id as usize], Type::List(_)));
        let keys = p.required_capabilities().collect::<Vec<_>>();
        assert!(keys.contains(&"Bytes") && keys.contains(&"List"));
    }

    #[test]
    fn packed_float32_owner_is_not_a_general_list_or_erasable_value() {
        let local = "let xs: PackedList<float32> = List.NewPackedFloat32(1);";
        let reject = |source: String, code: &str| {
            let errors = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{source}: {errors:?}");
        };
        for (fragment, code) in [
            ("let y: any = xs;", "E_PACKED_LIST_TYPE"),
            ("let y: List<float32> = xs;", "E_PACKED_LIST_TYPE"),
            ("let y: PackedList<int32> = xs;", "E_PACKED_LIST_TYPE"),
            ("let y: PackedList<float32> = List.NewPackedFloat32(1); let z: PackedList<float32> = List.NewPackedFloat32(1);",
             "E_PACKED_LIST_CONTEXT"),
            ("var y = xs;", "E_PACKED_LIST_CONTEXT"),
            ("if (true) { let hidden = xs; }", "E_PACKED_LIST_CONTEXT"),
            ("let y = xs; consume(y);", "E_PACKED_LIST_USE"),
            ("let boxed = [xs];", "E_PACKED_LIST_USE"),
            ("let b = Bytes.TryGetOption(xs, 0);", "E_PACKED_LIST_USE"),
            ("xs = xs;", "E_PACKED_LIST_USE"),
            ("xs[0] = 3.0;", "E_PACKED_LIST_USE"),
            ("xs.Push(3.0);", "E_PACKED_LIST_USE"),
            ("xs.Set(1);", "E_PACKED_LIST_ARGUMENTS"),
        ] {
            reject(format!("fn consume(v: any) {{}} fn main() {{ {local} {fragment} }}"), code);
        }
        reject(format!("fn bad() -> any {{ {local} return xs; }} fn main() {{}}"), "E_PACKED_LIST_USE");
        reject(format!("async fn bad() {{ {local} }} fn main() {{}}"), "E_PACKED_LIST_CONTEXT");
        reject("fn main() { let xs: PackedList<float64> = List.NewPackedFloat32(1); }".into(),
            "E_PACKED_LIST_TYPE");
        reject("fn main() { let xs: PackedList<float32> = List.New(); }".into(), "E_PACKED_LIST_INIT");
    }

    #[test]
    fn packed_pair_owner_slots_distinguish_binding_identity() {
        const PAIR: &str = include_str!("../../../../tests/fixtures/packed-float32-paired-frame.wang");
        let sources = [("main.wang".to_owned(), PAIR.to_owned())];
        let p = build_sources("main.wang", &sources).unwrap();
        let f = &p.functions[&p.main_key().unwrap()];
        let body = executable_body(&p, f).unwrap().unwrap();
        let init = |index: usize| {
            let Statement::Bind { init, .. } = &body.instructions[index].op else { panic!("bind") };
            init
        };
        let allocated = |i| match packed_binding(&p, p.entry, init(i)).unwrap().unwrap() {
            PackedBinding::Allocate { owner, .. } => owner,
            PackedBinding::Alias { .. } => panic!("expected an independently allocated owner"),
        };
        let (left, right) = (allocated(0), allocated(2));
        assert_eq!((left.slot(), right.slot()), (0, 1));
        assert_eq!(left.declaration(), init(0).id);
        assert_eq!(right.declaration(), init(2).id);
        assert_ne!(left, right);
        assert!(p.packed_lists.body(&p, p.entry,
            PackedPlace::new(left.declaration(), right.slot()).unwrap()).is_none());
        for (alias, expected) in [(init(1), left), (init(3), right)] {
            assert!(matches!(packed_binding(&p, p.entry, alias),
                Ok(Some(PackedBinding::Alias { owner })) if owner == expected));
        }
    }

    #[test]
    fn packed_float32_snapshot_requires_both_capabilities() {
        let sources = [("main.wang".into(),
            "fn main() { let xs: PackedList<float32> = List.NewPackedFloat32(0); }".into())];
        for single in ["List", "Bytes"] {
            let allowed = [single.to_string()].into_iter().collect();
            let errors = check_snapshot("main.wang", &sources, Some(&allowed)).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{errors:?}");
        }
        let both = ["List".to_string(), "Bytes".to_string()].into_iter().collect();
        check_snapshot("main.wang", &sources, Some(&both)).unwrap();
    }
}
