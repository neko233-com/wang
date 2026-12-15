//! A checked packed 32-bit list is an owned local place, not a byte handle.
//! Only checked operations below can access an owner. Aliases have no carrier.
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::{executable_body, FunctionBody, Statement};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::source::SourceFile;
use crate::types::{IntTy, PackedElement, Type};
use crate::Span;

pub const PACKED_NEW: &str = "List.NewPackedFloat32";
pub const PACKED_CAP_ERROR: &str = "packed float32 capacity out of range";
pub const PACKED_ROW_ERROR: &str = "packed float32 index out of bounds";

/// The existing 32-bit geometry, shared unchanged by all admitted elements.
/// The count precedes the little-endian lanes.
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

    pub(crate) fn signature(self, element: PackedElement) -> (&'static [Type], Type) {
        const INDEX: Type = Type::Int(IntTy::I32);
        static GET: [Type; 1] = [INDEX];
        static SET_F32: [Type; 2] = [INDEX, PackedElement::F32.scalar()];
        static SET_I32: [Type; 2] = [INDEX, PackedElement::I32.scalar()];
        static SET_U32: [Type; 2] = [INDEX, PackedElement::U32.scalar()];
        static PUSH_F32: [Type; 1] = [PackedElement::F32.scalar()];
        static PUSH_I32: [Type; 1] = [PackedElement::I32.scalar()];
        static PUSH_U32: [Type; 1] = [PackedElement::U32.scalar()];
        match self {
            Self::Len | Self::Capacity => (&[], INDEX),
            Self::Get => (&GET, element.scalar()),
            Self::Set => (match element {
                PackedElement::F32 => &SET_F32,
                PackedElement::I32 => &SET_I32,
                PackedElement::U32 => &SET_U32,
            }, Type::Void),
            Self::TryPush => (match element {
                PackedElement::F32 => &PUSH_F32,
                PackedElement::I32 => &PUSH_I32,
                PackedElement::U32 => &PUSH_U32,
            }, Type::Bool),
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
    element: PackedElement,
}

impl PackedPlace {
    pub const LIMIT: usize = 2;

    #[cfg(test)]
    pub(crate) fn new(declaration: ExprId, slot: usize) -> Option<Self> {
        Self::for_element(declaration, slot, PackedElement::F32)
    }

    pub(crate) fn for_element(declaration: ExprId, slot: usize, element: PackedElement) -> Option<Self> {
        (slot < Self::LIMIT).then_some(Self { declaration, slot, element })
    }

    pub fn declaration(self) -> ExprId { self.declaration }
    pub fn slot(self) -> usize { self.slot }
    pub fn element(self) -> PackedElement { self.element }

    pub fn constructor(self) -> &'static str {
        match self.element {
            PackedElement::F32 => super::PACKED_NEW,
            PackedElement::I32 => "List.NewPackedInt32",
            PackedElement::U32 => "List.NewPackedUInt32",
        }
    }

    pub fn capacity_error(self) -> &'static str {
        match self.element {
            PackedElement::F32 => super::PACKED_CAP_ERROR,
            PackedElement::I32 => "packed int32 capacity out of range",
            PackedElement::U32 => "packed uint32 capacity out of range",
        }
    }

    pub fn index_error(self) -> &'static str {
        match self.element {
            PackedElement::F32 => super::PACKED_ROW_ERROR,
            PackedElement::I32 => "packed int32 index out of bounds",
            PackedElement::U32 => "packed uint32 index out of bounds",
        }
    }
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
        return if matches!(project.types.get(init.id as usize),
            Some(Type::PackedFloat32List | Type::PackedInt32List | Type::PackedUInt32List)) {
            Err("missing packed list binding")
        } else { Ok(None) };
    };
    let owner = project.packed_lists.place(declaration).ok_or("missing checked packed list owner")?;
    let body = project.packed_lists.body(project, module, owner)
        .ok_or("missing checked packed list function")?;
    if !body.executable_prefix().iter().any(|i| matches!(&i.op,
        Statement::Bind { init: checked, .. } if std::ptr::eq(checked, init)))
        || project.types.get(init.id as usize) != Some(&owner.element().list())
    {
        return Err("detached packed list initializer");
    }
    match (&init.kind, project.resolutions.get(init.id as usize)) {
        (ExprKind::Call { args, .. }, Some(Res::Builtin { name }))
            if init.id == owner.declaration() && name == owner.constructor() && args.len() == 1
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
    let (params, _) = site.op.signature(owner.element());
    if base.id != site.receiver || !matches!(base.kind, ExprKind::Ident(_))
        || project.types.get(base.id as usize) != Some(&owner.element().list())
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
    fn packed_integer_owners_keep_exact_birth_types_and_the_shared_slot_limit() {
        let src = include_str!("../../../../tests/fixtures/packed-int32-uint32-owner-views.wang");
        let p = build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap();
        assert_eq!(p.packed_lists.owners.len(), 4);
        for (name, elements) in [
            ("update_entity_rows", [PackedElement::I32, PackedElement::I32]),
            ("update_flags_and_positions", [PackedElement::U32, PackedElement::F32]),
        ] {
            let f = &p.functions[&format!("m{}::{name}", p.entry)];
            let body = executable_body(&p, f).unwrap().unwrap();
            let init = |i: usize| match &body.instructions[i].op {
                Statement::Bind { init, .. } => init,
                _ => panic!("the first three bindings are owner, alias, owner"),
            };
            let place = |i: usize| match packed_binding(&p, p.entry, init(i)).unwrap().unwrap() {
                PackedBinding::Allocate { owner, .. } => owner,
                PackedBinding::Alias { .. } => panic!("expected a new owner"),
            };
            let left = place(0);
            let right = place(2);
            assert_eq!([left.slot(), right.slot()], [0, 1]);
            assert_eq!([left.element(), right.element()], elements);
            assert!(matches!(packed_binding(&p, p.entry, init(1)).unwrap(),
                Some(PackedBinding::Alias { owner }) if owner == left));
            assert_eq!(p.packed_lists.place(left.declaration()), Some(left));
            assert_eq!(p.types[init(0).id as usize], elements[0].list());
            assert_eq!(p.types[init(2).id as usize], elements[1].list());
        }
        let exact_signed = PackedPlace::for_element(5, 0, PackedElement::I32).unwrap();
        let exact_unsigned = PackedPlace::for_element(5, 0, PackedElement::U32).unwrap();
        assert_ne!(exact_signed, exact_unsigned);
        assert_eq!(PackedOp::Get.signature(PackedElement::I32).1, Type::Int(IntTy::I32));
        assert_eq!(PackedOp::Get.signature(PackedElement::U32).1, PackedElement::U32.scalar());
        assert_ne!(PackedElement::I32.read().key(), PackedElement::U32.read().key());

        // These are checker-only controls for ordinary typed collection calls;
        // they are never lowered or executed.
        let owners = "let rows: PackedList<int32> = List.NewPackedInt32(1);
                      let flags: PackedList<uint32> = List.NewPackedUInt32(1);";
        for (body, code) in [
            ("let alias: PackedList<uint32> = rows;", "E_PACKED_LIST_TYPE"),
            ("{ let view: PackedRead<uint32> = rows.ReadSpan(0, 0); }", "E_PACKED_READ_TYPE"),
            ("let third: PackedList<float32> = List.NewPackedFloat32(1);", "E_PACKED_LIST_CONTEXT"),
            ("{ let a: PackedWrite<int32> = rows.WriteSpan(0, 0);
                let b: PackedRead<uint32> = flags.ReadSpan(0, 0);
                let copied = a.CopyFrom(b, 0, 0, 0); }", "E_PACKED_WRITE_COPY"),
            ("let alias = rows;
              { let a: PackedWrite<int32> = rows.WriteSpan(0, 0);
                let added = alias.TryPush(1); }", "E_PACKED_WRITE_LOAN"),
            ("let alias = flags;
              { let a: PackedRead<uint32> = flags.ReadSpan(0, 0);
                let added = alias.TryPush(1); }", "E_PACKED_READ_LOAN"),
        ] {
            let src = format!("fn main() {{ {owners} {body} }}");
            let errors = build_sources("main.wang", &[("main.wang".into(), src.clone())]).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{src}: {errors:?}");
        }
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
