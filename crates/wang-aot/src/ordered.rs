//! Native ordered JSON has raw tagged slots, not the VM's Value::Map ABI.
//! Certify *all* uses before object-cache lookup. Only checked calls in the
//! same retained function may consume their own operand certificates.
use super::*;
use wang_core::ir::{PatternPlan, ResultSuccess};

const SOURCE: &str = "E_NATIVE_ORDER_SOURCE: native Json.Order needs a proven ordered value, text or scalar; use a local New/Parse and typed operations, or the VM";
const ESCAPE: &str = "E_NATIVE_ORDER_ESCAPE: native Json.Order values cannot leave their local domain; use Json.Order operations or pass a Stringify snapshot";

/// Encoding is determined by the proof, never by the bit pattern of an I64.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Input {
    Slot,
    Text,
    Integer,
    Float,
    Bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Ticket {
    method: String,
    inputs: Vec<(u32, Input)>,
}

#[derive(Clone, Default)]
pub(super) struct Calls(HashMap<u32, Ticket>);

impl Calls {
    pub(super) fn require(&self, id: u32, method: &str, args: &[Expr]) -> Result<Vec<Input>, String> {
        let ticket = self.0.get(&id).ok_or(SOURCE)?;
        if ticket.method != method
            || !ticket.inputs.iter().map(|(id, _)| *id).eq(args.iter().map(|arg| arg.id))
        {
            return Err(SOURCE.into());
        }
        Ok(ticket.inputs.iter().map(|(_, input)| *input).collect())
    }
}

pub(super) fn prove(compiler: &AotCompiler<'_>) -> Result<HashMap<String, Calls>, String> {
    let program = compiler.program;
    let mut approved = HashMap::new();
    if !program.resolutions.iter().any(|r| {
        matches!(r, Res::Builtin { name } if name.starts_with("Json.Order."))
    }) {
        return Ok(approved);
    }
    // No global/spilled ordered storage or implicit cross-function carriers.
    for g in program.globals_in_initialization_order() {
        if compiler.pruned_modules.contains_key(&g.module) {
            continue;
        }
        if let Some(init) = &g.init {
            Check::new(program, false).ordinary(init)?;
        }
    }
    for f in &compiler.reachable {
        let Some(body) = executable_body(program, f).map_err(|e| e.to_string())? else {
            continue;
        };
        let sync = !f.is_async && program.continuation(&f.key).is_none();
        let mut check = Check::new(program, sync);
        check.collect_writes(body);
        check.block(body, None).map_err(|e| format!("{e} in {}", f.key))?;
        if !check.calls.0.is_empty() {
            approved.insert(f.key.clone(), check.calls);
        }
    }
    Ok(approved)
}

/// Ordered is never inferred from Map/Any. Primitive results lose their proof
/// at ordinary calls, field loads, casts, joins and unproved local updates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Origin {
    Ordinary,
    Ordered,
    Text,
    Number,
    Bool,
}

struct Check<'a> {
    program: &'a CheckedProject,
    sync: bool,
    calls: Calls,
    scopes: Vec<HashMap<String, Origin>>,
    unstable: HashSet<String>,
}

impl<'a> Check<'a> {
    fn new(program: &'a CheckedProject, sync: bool) -> Self {
        Self { program, sync, calls: Calls::default(), scopes: Vec::new(), unstable: HashSet::new() }
    }

    // A later iteration may reach an earlier use. Collect invalidations before
    // proving any use. Same-spelled shadows may cost a scalar proof, never
    // grant one. Only s += s on the *same typed string local* is inductive.
    fn collect_writes(&mut self, body: &Body) {
        for ins in body.executable_prefix() {
            match &ins.op {
                Statement::Assign(store) => {
                    if let Place::Local(name) = store.destination() {
                        let append = store.ty == Type::Str
                            && matches!(store.value_plan(), StoreValue::Compound { operator: BinOp::Add, .. })
                            && matches!(&store.rhs.kind, ExprKind::Ident(n) if n == name)
                            && self.checked_local(&store.rhs)
                            && self.ty(&store.rhs) == Some(&Type::Str);
                        if !append {
                            self.unstable.insert(name.to_owned());
                        }
                    }
                }
                Statement::Scope(child) | Statement::While { body: child, .. }
                | Statement::Range { body: child, .. } => self.collect_writes(child),
                Statement::Branch { if_true, if_false, .. } => {
                    self.collect_writes(if_true);
                    if let Some(child) = if_false {
                        self.collect_writes(child);
                    }
                }
                Statement::Bind { .. } | Statement::PropagateResult { .. } | Statement::Evaluate(_)
                | Statement::Spawn(_) | Statement::Jump(_) | Statement::Return(_) => {}
            }
        }
    }

    fn ty(&self, expr: &Expr) -> Option<&Type> {
        self.program.types.get(expr.id as usize)
    }

    // Identifiers checked as lexical reads retain Res::None; imported/global
    // names and function references are resolved explicitly. Neither an empty
    // resolution alone nor a lexical name alone establishes slot provenance.
    fn checked_local(&self, expr: &Expr) -> bool {
        matches!(self.program.resolutions.get(expr.id as usize), Some(Res::None))
    }

    fn bind(&mut self, name: &str, mut origin: Origin) {
        if origin != Origin::Ordered && self.unstable.contains(name) {
            origin = Origin::Ordinary;
        }
        self.scopes.last_mut().expect("lexical region").insert(name.to_owned(), origin);
    }

    fn local(&self, name: &str) -> Origin {
        self.scopes.iter().rev().find_map(|scope| scope.get(name).copied()).unwrap_or(Origin::Ordinary)
    }

    fn block(&mut self, body: &Body, binding: Option<&str>) -> Result<(), String> {
        self.scopes.push(HashMap::new());
        if let Some(name) = binding {
            self.bind(name, Origin::Ordinary);
        }
        for ins in body.executable_prefix() {
            match &ins.op {
                Statement::Bind { name, init } => {
                    let origin = self.inspect(init)?;
                    self.bind(name, origin);
                }
                Statement::PropagateResult { success, operand, .. } => {
                    self.ordinary(operand)?;
                    if let ResultSuccess::Bind(name) = success {
                        self.bind(name, Origin::Ordinary);
                    }
                }
                Statement::Assign(store) => {
                    if matches!(store.destination(), Place::Local(name) if self.local(name) == Origin::Ordered) {
                        return Err(ESCAPE.into());
                    }
                    for arg in store.operands() {
                        self.ordinary(arg)?;
                    }
                }
                Statement::Evaluate(e) | Statement::Spawn(e) | Statement::Return(Some(e)) => { self.ordinary(e)?; }
                Statement::Scope(child) => self.block(child, None)?,
                Statement::Branch { condition, if_true, if_false } => {
                    self.ordinary(condition)?;
                    self.block(if_true, None)?;
                    if let Some(child) = if_false {
                        self.block(child, None)?;
                    }
                }
                Statement::While { condition, body, .. } => {
                    self.ordinary(condition)?;
                    self.block(body, None)?;
                }
                Statement::Range { binding, bounds, body, .. } => {
                    self.ordinary(&bounds.start)?;
                    self.ordinary(&bounds.end)?;
                    self.block(body, Some(binding))?;
                }
                Statement::Jump(_) | Statement::Return(None) => {}
            }
        }
        self.scopes.pop();
        Ok(())
    }

    fn ordinary(&mut self, expr: &Expr) -> Result<Origin, String> {
        match self.inspect(expr)? {
            Origin::Ordered => Err(ESCAPE.into()),
            other => Ok(other),
        }
    }

    fn inspect(&mut self, expr: &Expr) -> Result<Origin, String> {
        use Origin::*;
        let program = self.program;
        match &expr.kind {
            ExprKind::Ident(name) => {
                let origin = self.local(name);
                if origin != Ordinary && !self.checked_local(expr) {
                    // Codegen consults locals before globals. Never substitute
                    // either representation on a disagreement with the checker.
                    return Err(SOURCE.into());
                }
                return Ok(origin);
            }
            ExprKind::Int(_) | ExprKind::Float(_) => return Ok(Number),
            ExprKind::Bool(_) => return Ok(Bool),
            ExprKind::WideInt(_) | ExprKind::BytesLit(_) | ExprKind::EnumVariant { .. } => {}
            ExprKind::Str(parts) => {
                let mut literal = true;
                for part in parts {
                    if let StrSeg::Expr(e) = part {
                        self.ordinary(e)?;
                        literal = false;
                    }
                }
                if literal {
                    return Ok(Text);
                }
            }
            ExprKind::Call { callee, args } => {
                let plan = program.resolutions.get(expr.id as usize)
                    .and_then(|r| Call::lower(expr, r));
                if let Some(call) = plan {
                    if let CallTarget::Builtin(name) = call.target {
                        if let Some(method) = name.strip_prefix("Json.Order.") {
                            return self.order(expr.id, method, call.arguments());
                        }
                    }
                    for operand in call.operands() {
                        self.ordinary(operand)?;
                    }
                } else {
                    // A non-lowerable call cannot issue a ticket.
                    self.ordinary(callee)?;
                    for arg in args {
                        self.ordinary(arg)?;
                    }
                }
            }
            ExprKind::Unary { op, expr } => {
                if self.ordinary(expr)? == Number && *op == UnOp::Neg {
                    return Ok(Number);
                }
            }
            ExprKind::Await(child) | ExprKind::Field { base: child, .. } => { self.ordinary(child)?; }
            ExprKind::Cast { expr: child, .. } => {
                if self.inspect(child)? == Ordered {
                    if self.ty(child) == Some(&Type::Any) && self.ty(expr) == Some(&Type::Str) {
                        return Err(ANY_STRING_ERROR.into());
                    }
                    return Err(ESCAPE.into());
                }
            }
            ExprKind::Binary { op, left, right } => {
                let l = self.ordinary(left)?;
                let r = self.ordinary(right)?;
                if *op == BinOp::Add && l == Text && r == Text
                    && self.ty(left) == Some(&Type::Str) && self.ty(right) == Some(&Type::Str)
                {
                    return Ok(Text);
                }
            }
            ExprKind::Range { start, end } | ExprKind::Index { base: start, index: end } => {
                self.ordinary(start)?;
                self.ordinary(end)?;
            }
            ExprKind::Array(items) => {
                for e in items {
                    self.ordinary(e)?;
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, e) in fields {
                    self.ordinary(e)?;
                }
            }
            ExprKind::Match { .. } => {
                let plan = MatchPlan::checked(expr, &program.resolutions).ok_or(SOURCE)?;
                self.ordinary(plan.subject)?;
                for arm in plan.arms() {
                    let mut constants = Ok(());
                    arm.pattern.visit_constants(&mut |e| {
                        if constants.is_ok() {
                            constants = self.ordinary(e).map(|_| ());
                        }
                    });
                    constants?;
                    self.scopes.push(HashMap::new());
                    if let PatternPlan::InlineSum(_, Some(name)) | PatternPlan::PayloadCase(_, Some(name)) = arm.pattern {
                        self.bind(name, Ordinary);
                    }
                    if let Some(guard) = arm.guard {
                        self.ordinary(guard)?;
                    }
                    self.ordinary(arm.result)?;
                    self.scopes.pop();
                }
            }
        }
        Ok(Ordinary)
    }

    fn order(&mut self, id: u32, method: &str, args: &[Expr]) -> Result<Origin, String> {
        use Origin::*;
        if !self.sync {
            return Err(ESCAPE.into());
        }
        let (arity, result) = match method {
            "New" => (0, Ordered),
            "Parse" => (1, Ordered),
            "Get" => (2, Ordered),
            "Set" => (3, Ordinary),
            "Has" => (2, Bool),
            "Remove" => (2, Ordinary),
            "Keys" => (1, Ordinary),
            "AsString" | "Stringify" => (1, Text),
            "AsI64" | "AsF64" => (1, Number),
            "AsBool" => (1, Bool),
            _ => return Err(SOURCE.into()),
        };
        if args.len() != arity {
            return Err(SOURCE.into());
        }
        let mut inputs = Vec::with_capacity(arity);
        for (i, arg) in args.iter().enumerate() {
            let origin = self.inspect(arg)?;
            let input = match (i, origin, self.ty(arg)) {
                (0, Ordered, Some(Type::Any)) if method != "Parse" => Input::Slot,
                (0, Ordered, Some(Type::Map(k, v))) if method != "Parse"
                    && **k == Type::Str && **v == Type::Any => Input::Slot,
                (0, Text, Some(Type::Str)) if method == "Parse" => Input::Text,
                (1 | 2, Text, Some(Type::Str)) => Input::Text,
                (2, Bool, Some(Type::Bool)) => Input::Bool,
                (2, Number, Some(Type::Int(_) | Type::LitInt(_))) => Input::Integer,
                (2, Number, Some(Type::Float(_) | Type::LitFloat(_))) => Input::Float,
                _ => return Err(SOURCE.into()),
            };
            inputs.push((arg.id, input));
        }
        let ticket = Ticket { method: method.to_owned(), inputs };
        if self.calls.0.get(&id).is_some_and(|old| old != &ticket) {
            return Err(SOURCE.into());
        }
        self.calls.0.insert(id, ticket);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::in_memory_build;

    fn refuse(source: &str, expected: &str) {
        let build = in_memory_build(source);
        // Rejection must precede codegen/cache, not depend on the linker. No
        // malformed carrier reaches emitted or executable code in these tests.
        let error = match AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), vec![], false) {
            Ok(_) => panic!("unproved source accepted: {source}"),
            Err(e) => e,
        };
        assert!(error.contains(expected), "{source}: {error}");
    }

    #[test]
    fn native_order_rejects_both_directions_before_codegen() {
        for action in [
            r#"view.Get("k");"#,
            r#"view.GetOr("k", 0);"#,
            "view.Values();",
            "view.Keys();",
            r#"view.Set("k", 1);"#,
            r#"view.Remove("k");"#,
            "view.Clear();",
            "let ro: ReadOnlyMap<string, any> = view; ro.Values();",
            r#"let array = [view];"#,
            r#"let m: Map<string, any> = Map.New(); m.Set("x", view);"#,
            "let value = new Boxed { item: view };",
            "let values: List<any> = []; values.Push(view);",
            "let holder = new Boxed { item: 1 }; holder.item = view;",
            "sink(view);",
            "generic(view);",
            "var item: any = 0; if (false) { item = view; }",
            "var local = view; while (false) { local = Json.Order.New(); }",
            r#"let item = Json.Order.Get(view, "k"); sink(item);"#,
            r#"let slot = Json.Order.Get(view, "k"); let alias = slot; let list = [alias];"#,
        ] {
            refuse(&format!(
                "class Boxed {{ item: any; }} fn sink(x: any) {{}} fn generic<T>(x: T) {{}} \
                 fn main() {{ let o = Json.Order.New(); let view = o; {action} }}"
            ), ESCAPE);
        }
        for source in [
            "fn value() -> any { return Json.Order.New(); } fn main() { let v = value(); }",
            "let root = Json.Order.New(); fn main() {}",
            "async fn worker() -> int32 { let d = Json.Order.New(); return 1; } fn main() { let t: int32 = worker(); }",
        ] {
            refuse(source, ESCAPE);
        }
        for source in [
            "fn main() { let m: Map<string, any> = Map.New(); Json.Order.Keys(m); }",
            "fn bad(x: any) { Json.Order.AsString(x); } fn main() { bad(42); }",
            "fn read(text: string) { let doc = Json.Order.Parse(text); } fn main() { read(\"[]\"); }",
            r#"fn main() { let o = Json.Order.New(); let a: any = 1; Json.Order.Set(o, "k", a); }"#,
            r#"fn main() { let o = Json.Order.New(); Json.Order.Set(o, "k", o); }"#,
            r#"fn main() { let o = Json.Order.New(); if (true) { let o: Map<string, any> = Map.New(); Json.Order.Keys(o); } }"#,
            r#"fn main() { var s = "[]"; while (false) { let o = Json.Order.Parse(s); s = "[]"; } }"#,
            r#"let text = "[]"; fn main() {
                if (true) { let text = "[]"; let ok = Json.Order.Parse(text); }
                let bad = Json.Order.Parse(text);
            }"#,
            r#"class Doc { text: string; fn read() {
                let text = "[]"; let d = Json.Order.Parse(self.text);
            } }
            fn main() { let item = new Doc { text: "[]" }; item.read(); }"#,
            r#"class Cell { text: string; }
            fn change(var c: Cell) { c.text = "[1]"; }
            fn main() {
                let text = "[]"; let cell = new Cell { text: text };
                change(cell);
                let d = Json.Order.Parse(cell.text);
            }"#,
        ] {
            refuse(source, SOURCE);
        }
        refuse(r#"fn main() { let o = Json.Order.New(); let s = Json.Order.Get(o, "k") as string; }"#,
            ANY_STRING_ERROR);
    }

    #[test]
    fn checked_origins_do_not_grant_a_scalar_var_or_a_same_named_global() {
        // The write prepass relies on class-only direct var loans. Make a
        // future expansion of the language revisit that assumption explicitly.
        for ty in ["string", "int32", "float64", "bool", "any", "Map<string, any>"] {
            let source = format!("fn edit(var item: {ty}) {{}} fn main() {{}}");
            let errors = wang_core::driver::build_sources("main.wang", &[("main.wang".into(), source)])
                .expect_err("scalar or map var suddenly became legal");
            assert!(errors.iter().any(|e| e.code.as_deref() == Some("E_VAR_SIGNATURE")), "{ty}: {errors:?}");
        }

        // Feed a real checked global ID into a deliberately conflicting
        // lexical proof environment; don't forge a type or a Res entry.
        let build = in_memory_build(r#"let text = "[]"; fn main() { let x = text; }"#);
        let project = build.program.as_ref();
        let main = &project.functions[&project.main_key().unwrap()];
        let body = executable_body(project, main).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.executable_prefix()[0].op else { panic!("expected read") };
        assert!(matches!(project.resolutions.get(init.id as usize), Some(Res::Global { .. })));
        let mut check = Check::new(project, true);
        check.scopes.push(HashMap::new());
        assert_eq!(check.inspect(init).unwrap(), Origin::Ordinary);
        for origin in [Origin::Text, Origin::Number, Origin::Bool, Origin::Ordered] {
            check.bind("text", origin);
            assert_eq!(check.inspect(init).unwrap_err(), SOURCE);
        }
    }

    #[test]
    fn native_order_codegen_requires_its_own_ticket() {
        let build = in_memory_build(r#"
            fn main() {
                let m: Map<string, int> = Map.New();
                m.Set("k", 3);
                let o = Json.Order.New();
                let copy = o;
                var s = "abc";
                var i = 0;
                while (i < 3) { s += s; i += 1; }
                Json.Order.Set(copy, "k", s);
                Io.Println(Json.Order.AsString(Json.Order.Get(o, "k")));
                Io.Println(m.Get("k"));
            }
        "#);
        let compiler = || AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), vec![], false).unwrap();
        compiler().compile().unwrap();
        let mut unproven = compiler();
        unproven.order_proofs.clear();
        let Err(message) = unproven.compile() else { panic!("missing ticket emitted code") };
        assert!(message.contains(SOURCE), "{message}");
    }
}
