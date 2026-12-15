//! Source census only, not authority for lowering or execution.
//! The input is one successful, unmodified check. Neither linkage nor
//! incoming calls from a native image can be inferred from these tables.
//! See docs/sync-source-graph.md.
use std::collections::{BTreeMap, BTreeSet};

use super::{Call, CallTarget};
use crate::{
    ast::{Expr, ExprId, ExprKind, Stmt},
    checker::{CheckedProject, FnDef, Res},
    types::{IntTy, Type},
};

const MAX_FUNCTIONS: usize = 16;
const MAX_IDS: usize = 256;
const MAX_NESTING: usize = 12;

struct Edge<'p> {
    caller: &'p FnDef,
    call: &'p Expr,
    target: &'p FnDef,
}

struct Observation<'p> {
    owner: &'p FnDef,
    call: &'p Expr,
    receiver: &'p Expr,
    method: &'p str,
}

struct SourceGraph<'p> {
    project: &'p CheckedProject,
    root: &'p FnDef,
    inbound: BTreeMap<&'p str, Edge<'p>>,
    observations: BTreeMap<ExprId, Observation<'p>>,
}

struct Census<'p> {
    graph: SourceGraph<'p>,
    pending: Vec<&'p FnDef>,
    seen: BTreeSet<ExprId>,
}

fn channel(ty: &Type) -> bool {
    matches!(ty, Type::Channel(inner) if **inner == Type::Int(IntTy::I32))
}

fn slot(ty: &Type) -> bool {
    channel(ty) || matches!(ty, Type::Cancellation | Type::Int(IntTy::I32) | Type::Bool)
}

type Locals<'p> = BTreeMap<&'p str, &'p Type>;

fn inventory(p: &CheckedProject) -> Option<SourceGraph<'_>> {
    let [module] = p.modules.as_slice() else { return None };
    if p.entry != 0 || module.id != p.entry || module.is_dep
        || !module.aliases.is_empty() || !module.package_imports.is_empty()
        || !p.globals.is_empty() || !p.interfaces.is_empty()
        || !p.structs.is_empty() || !p.enums.is_empty()
        || p.functions.len() > MAX_FUNCTIONS || p.types.len() > MAX_IDS
        || p.types.len() != p.resolutions.len() || p.uses_resumable_tasks()
    {
        return None;
    }
    let root = p.functions.get(&p.main_key()?)?;
    if root.name != "main" || !root.params.is_empty() || root.ret != Type::Void {
        return None;
    }
    let mut scan = Census {
        graph: SourceGraph {
            project: p, root,
            inbound: BTreeMap::new(), observations: BTreeMap::new(),
        },
        pending: vec![root],
        seen: BTreeSet::new(),
    };
    while let Some(f) = scan.pending.pop() {
        scan.body(f)?;
    }
    // Do not silently prune unused functions, unreachable callers, or syntax IDs.
    (scan.graph.inbound.len() + 1 == p.functions.len() && scan.seen.len() == p.types.len())
        .then_some(scan.graph)
}

impl<'p> Census<'p> {
    fn body(&mut self, f: &'p FnDef) -> Option<()> {
        let p = self.graph.project;
        if f.module != p.entry || f.key != format!("m{}::{}", f.module, f.name)
            || !std::ptr::eq(f, p.functions.get(&f.key)?)
            || f.is_pub || f.is_async || f.is_extern || f.dll.is_some()
            || !f.annotations.is_empty() || !f.type_params.is_empty()
            || !f.take_params.is_empty() || !f.mutable_params.is_empty()
            || f.generic_instance.is_some() || p.may_unwind_fallible_task(&f.key)
            || !matches!(f.ret, Type::Void | Type::Int(IntTy::I32)) || f.params.len() > 4
        {
            return None;
        }
        let mut locals = Locals::new();
        for (name, ty) in &f.params {
            if !slot(ty) || locals.insert(name, ty).is_some() {
                return None;
            }
        }
        // Walk checked source, not the retained executable prefix. Transfers
        // and scopes outside this small straight-line grammar refuse.
        let body = &f.body.as_ref()?.stmts;
        if body.len() > MAX_IDS {
            return None;
        }
        for (i, stmt) in body.iter().enumerate() {
            match stmt {
                Stmt::Let { name, init, mutable: false, .. } => {
                    let ty = self.expr(f, &locals, init, 0)?;
                    if !slot(ty) || locals.insert(name, ty).is_some() {
                        return None;
                    }
                }
                Stmt::Expr(call) if matches!(call.kind, ExprKind::Call { .. }) => {
                    self.expr(f, &locals, call, 0)?;
                }
                Stmt::Return { value: Some(value), .. } if i + 1 == body.len() => {
                    return (f.ret == Type::Int(IntTy::I32)
                        && *self.expr(f, &locals, value, 0)? == f.ret).then_some(());
                }
                _ => return None,
            }
        }
        (f.ret == Type::Void).then_some(())
    }

    fn claim(&mut self, e: &Expr) -> Option<(&'p Type, &'p Res)> {
        let p = self.graph.project;
        self.seen.insert(e.id).then_some(())?;
        Some((p.types.get(e.id as usize)?, p.resolutions.get(e.id as usize)?))
    }

    // Direct callee syntax and builtin qualifiers have IDs but are not
    // evaluated values. Never ignore a resolved reference in these positions.
    fn syntax(&mut self, e: &Expr) -> Option<()> {
        matches!(self.claim(e)?, (Type::Void, Res::None)).then_some(())
    }

    fn expr(
        &mut self, owner: &'p FnDef, locals: &Locals<'p>, e: &'p Expr, depth: usize,
    ) -> Option<&'p Type> {
        if depth > MAX_NESTING {
            return None;
        }
        let (ty, res) = self.claim(e)?;
        let callee = match (&e.kind, res) {
            (ExprKind::Int(n), Res::None) if i32::try_from(*n).is_ok()
                && *ty == Type::Int(IntTy::I32) => return Some(ty),
            (ExprKind::Ident(name), Res::None) if *locals.get(name.as_str())? == ty => {
                return Some(ty);
            }
            (ExprKind::Call { callee, .. }, _) => callee,
            _ => return None,
        };
        self.syntax(callee)?;
        let call = Call::lower(e, res)?;
        let args = call.arguments();
        let next = depth + 1;
        let int = Type::Int(IntTy::I32);
        match (&callee.kind, call.target) {
            (ExprKind::Ident(source), CallTarget::Function { module, name, is_extern: false })
                if source.as_str() == name && module == owner.module =>
            {
                let Res::Fn { dll: None, take_params, mutable_params, .. } = res else {
                    return None;
                };
                let target = self.graph.project.functions.get(&format!("m{module}::{name}"))?;
                if target.name != name || target.ret != *ty || target.params.len() != args.len()
                    || target.params.len() > 4 || !take_params.is_empty() || !mutable_params.is_empty()
                    || std::ptr::eq(target, self.graph.root)
                {
                    return None;
                }
                for (arg, (_, param)) in args.iter().zip(&target.params) {
                    if !slot(param) || self.expr(owner, locals, arg, next)? != param {
                        return None;
                    }
                }
                let edge = Edge { caller: owner, call: e, target };
                // One static incoming direct call per non-root body. Reject
                // second uses, recursion and cycles, including indirect ones.
                if self.graph.inbound.insert(&target.key, edge).is_some() {
                    return None;
                }
                self.pending.push(target);
            }
            (ExprKind::Field { base, name }, CallTarget::Builtin(symbol)) => {
                self.syntax(base)?;
                let ExprKind::Ident(namespace) = &base.kind else { return None };
                if locals.contains_key(namespace.as_str()) || format!("{namespace}.{name}") != symbol {
                    return None;
                }
                match (symbol, args) {
                    ("Channel.Create", [n]) if channel(ty) => {
                        (self.expr(owner, locals, n, next)? == &int).then_some(())?;
                    }
                    ("Cancel.Token", []) if *ty == Type::Cancellation => {}
                    ("Io.Println", [value]) if *ty == Type::Void => {
                        let arg = self.expr(owner, locals, value, next)?;
                        matches!(arg, Type::Int(IntTy::I32) | Type::Bool).then_some(())?;
                    }
                    _ => return None,
                }
            }
            (ExprKind::Field { name, .. }, CallTarget::BuiltinMethod { name: method, receiver })
                if name.as_str() == method =>
            {
                let recv = self.expr(owner, locals, receiver, next)?;
                let observe = match (method, args) {
                    ("Receive" | "Recv", []) if channel(recv) && *ty == int => true,
                    ("ThrowIfCancelled", []) if *recv == Type::Cancellation && *ty == Type::Void => true,
                    ("Close", []) if channel(recv) && *ty == Type::Void => false,
                    ("TrySend", [v]) if channel(recv) && *ty == Type::Bool => {
                        (self.expr(owner, locals, v, next)? == &int).then_some(())?;
                        false
                    }
                    ("Cancel", []) if *recv == Type::Cancellation && *ty == Type::Void => false,
                    ("IsCancelled", []) if *recv == Type::Cancellation && *ty == Type::Bool => false,
                    _ => return None,
                };
                if observe {
                    self.graph.observations.insert(e.id, Observation { owner, call: e, receiver, method });
                }
            }
            _ => return None,
        }
        Some(ty)
    }
}

mod tests {
    use super::*;
    use crate::driver::build_sources;
    use std::sync::Arc;

    // Check text only. No VM, AOT backend or runnable Build.
    fn check(src: &str) -> Arc<CheckedProject> {
        build_sources("main.wang", &[("main.wang".into(), src.into())]).unwrap()
    }

    #[test]
    fn edges_and_sites_belong_to_this_check_not_to_a_linked_entry() {
        let p = check(r#"
            fn pull(c: Channel<int32>) -> int32 { return c.Recv(); }
            fn show(c: Channel<int32>) { Io.Println(pull(c)); }
            fn observe(t: CancellationToken) { t.ThrowIfCancelled(); }
            fn main() {
                let queue: Channel<int32> = Channel.Create(2);
                queue.TrySend(0);
                queue.TrySend(7);
                queue.Close();
                show(queue);
                Io.Println(queue.Receive());
                let token = Cancel.Token();
                observe(token);
            }
        "#);
        let g = inventory(&p).unwrap();
        assert!(std::ptr::eq(g.project, p.as_ref()));
        assert!(std::ptr::eq(g.root, &p.functions["m0::main"]));
        let source = &p.modules[0].source.text;
        let text = |expr: &Expr| &source[expr.span.start as usize..expr.span.end as usize];
        assert_eq!(g.inbound.len(), 3);
        for (from, to, expected) in [
            ("m0::main", "m0::show", "show(queue);"),
            ("m0::show", "m0::pull", "pull(c)"),
            ("m0::main", "m0::observe", "observe(token);"),
        ] {
            let edge = &g.inbound[to];
            assert!(std::ptr::eq(edge.caller, &p.functions[from]));
            assert!(std::ptr::eq(edge.target, &p.functions[to]));
            assert_eq!(text(edge.call), expected);
            assert!(matches!(&p.resolutions[edge.call.id as usize],
                Res::Fn { module: 0, name, .. } if name == &edge.target.name));
        }
        assert_eq!(g.observations.len(), 3);
        // Only a direct expression statement owns its semicolon.
        for (owner, method, receiver, expected) in [
            ("m0::main", "Receive", "queue", "queue.Receive()"),
            ("m0::pull", "Recv", "c", "c.Recv()"),
            ("m0::observe", "ThrowIfCancelled", "t", "t.ThrowIfCancelled();"),
        ] {
            let site = g.observations.values().find(|s| s.method == method).unwrap();
            assert!(std::ptr::eq(site.owner, &p.functions[owner]));
            assert!(std::ptr::eq(site, &g.observations[&site.call.id]));
            assert_eq!(text(site.call), expected);
            assert_eq!(text(site.receiver), receiver);
            assert_ne!(site.receiver.id, site.call.id);
        }
    }

    #[test]
    fn other_well_typed_programs_are_not_closed_trees() {
        // The typed dialect rejects this bare start before a checked graph exists.
        let bare = "async fn f() {} fn main() { f(); }";
        if crate::ir::TYPED_ASYNC_ENABLED {
            let errors = build_sources("main.wang", &[("main.wang".into(), bare.into())]).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
        } else {
            assert!(inventory(&check(bare)).is_none(), "{bare}");
        }
        for src in [
            "pub fn f() {} fn main() { f(); }",
            "fn Visible() {} fn main() { Visible(); }",
            "extern fn foreign(); fn main() { foreign(); }",
            "fn f() {} fn main() { let callback = f; f(); }",
            "fn f() {} fn main() { wang func f(); }",
            "fn f() {} fn main() { let job = Task.Launch(f); }",
            "fn f() {} fn main() { f(); f(); }",
            "fn f() {} fn other() { f(); } fn main() { f(); }",
            "fn f() -> int32 { return 1; } fn main() { f(); Io.Println(f()); }",
            "let n: int32 = 1; fn main() { Io.Println(n); }",
            "fn main() { if (true) { Cancel.Token(); } }",
            "fn main() { Time.NowMs(); }",
            "interface Shape { fn area() -> float64; }
             class Circle implements Shape { r: float64; fn area() -> float64 { return self.r; } }
             fn main() { let s: Shape = new Circle { r: 2.0 }; Io.Println(s.area()); }",
        ] {
            assert!(inventory(&check(src)).is_none(), "{src}");
        }
    }

    #[test]
    fn bounds_refuse_rather_than_truncate() {
        fn chain(count: usize) -> String {
            let mut src = String::new();
            for n in 0..count {
                src.push_str(&format!("fn step{n}() {{}} "));
            }
            src.push_str("fn main() {");
            for n in 0..count {
                src.push_str(&format!("step{n}();"));
            }
            src + "}"
        }
        fn nested(count: usize) -> String {
            let mut src = String::new();
            let mut value = "1".to_string();
            for n in 0..count {
                src.push_str(&format!("fn id{n}(x: int32) -> int32 {{ return x; }} "));
                value = format!("id{n}({value})");
            }
            src + &format!("fn main() {{ {value}; }}")
        }
        assert!(inventory(&check(&chain(MAX_FUNCTIONS - 1))).is_some());
        assert!(inventory(&check(&chain(MAX_FUNCTIONS))).is_none());
        assert!(inventory(&check(&nested(MAX_NESTING))).is_some());
        assert!(inventory(&check(&nested(MAX_NESTING + 1))).is_none());

        // Each token creation has three IDs: call, field and namespace.
        let body = format!("let t = Cancel.Token(); {} let a = t;", "Cancel.Token();".repeat(84));
        let limit = check(&format!("fn main() {{ {body} }}"));
        assert_eq!(limit.types.len(), MAX_IDS);
        assert!(inventory(&limit).is_some());
        let past = check(&format!("fn main() {{ {body} let b = t; }}"));
        assert_eq!(past.types.len(), MAX_IDS + 1);
        assert!(inventory(&past).is_none());
    }
}
