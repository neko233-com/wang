//! Immutable direct local Arena copies on the ordinary self-linked Win64 path.
use super::*;
use wang_core::ast::{Block as SourceBlock, ExprId, Stmt};

const RETAIN: i64 = 235;
pub(super) const RELEASE: i64 = 234;
pub(super) const ESCAPING_ALIAS: &str =
    "AOT local Arena copy only supports a local let copy or an Arena receiver";

#[derive(Clone, Copy)]
enum Source {
    Begin,
    Alias,
}

#[derive(Default)]
pub(super) struct Plan {
    sites: HashMap<ExprId, Source>,
    has_alias: bool,
}

impl Plan {
    pub(super) fn checked(project: &CheckedProject, f: &FnDef) -> Option<Box<Self>> {
        if f.is_async || f.is_extern || f.is_pub || is_method_key(&f.key)
            || !f.annotations.is_empty() || !f.type_params.is_empty() || f.generic_instance.is_some()
            || !f.take_params.is_empty() || !f.mutable_params.is_empty()
            || !f.params.iter().all(|(_, ty)| scalar(ty))
            || !(f.ret == Type::Void || scalar(&f.ret))
        {
            return None;
        }
        let mut plan = Self::default();
        plan.collect(project, f.body.as_ref()?);
        if !plan.has_alias
            || project.resolutions.iter().any(|r| matches!(r, Res::FnRef { .. })
                || matches!(r, Res::Builtin { name } if name.starts_with("Task.Launch")))
            || project.functions.values().any(|f| f.is_async
                || f.body.as_ref().is_some_and(local_strong::spawns))
        {
            return None;
        }
        Some(Box::new(plan))
    }

    fn collect(&mut self, project: &CheckedProject, block: &SourceBlock) {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let { mutable: false, init, .. }
                    if project.types.get(init.id as usize) == Some(&Type::Arena) =>
                {
                    let resolution = project.resolutions.get(init.id as usize);
                    let source = match (&init.kind, resolution) {
                        (ExprKind::Ident(_), Some(Res::None)) => {
                            self.has_alias = true;
                            Source::Alias
                        }
                        (_, Some(resolution)) if Call::lower(init, resolution).is_some_and(|call|
                            matches!(call.target, CallTarget::Builtin("Arena.Begin"))
                                && call.arguments().is_empty()) => Source::Begin,
                        _ => continue,
                    };
                    self.sites.insert(init.id, source);
                }
                Stmt::If { then_block, else_block, .. } => {
                    self.collect(project, then_block);
                    if let Some(other) = else_block { self.collect(project, other); }
                }
                Stmt::While { body, .. } | Stmt::For { body, .. } | Stmt::Block(body) => {
                    self.collect(project, body);
                }
                _ => {}
            }
        }
    }
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_))
}

impl FnState {
    pub(super) fn is_local_arena_alias(&self, variable: Variable) -> bool {
        self.drops.iter().any(|entry| matches!(
            entry, Cleanup::LocalArena { variable: owner, alias: true, .. } if *owner == variable
        ))
    }
}

impl AotCompiler<'_> {
    pub(super) fn local_arena_variable(&self, state: &FnState, source: &Expr) -> Option<Variable> {
        let ExprKind::Ident(name) = &source.kind else { return None };
        if self.program.types.get(source.id as usize) != Some(&Type::Arena)
            || !matches!(self.program.resolutions.get(source.id as usize), Some(Res::None))
            || state.lookup_type(name) != Some(Type::Arena)
        {
            return None;
        }
        state.lookup(name)
    }

    pub(super) fn bind_local_arena(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, name: &str, init: &Expr,
    ) -> Result<bool, String> {
        let Some(site) = state.local_arena.as_ref().and_then(|plan| plan.sites.get(&init.id).copied())
            else { return Ok(false) };
        let (handle, alias) = match site {
            Source::Begin => (self.expr(builder, state, init)?, false),
            Source::Alias => {
                let owner = self.local_arena_variable(state, init).filter(|&variable|
                    state.drops.iter().any(|entry| matches!(
                        entry, Cleanup::LocalArena { variable: current, .. } if *current == variable
                    ))
                ).ok_or("AOT local Arena copy requires a live immutable lexical owner")?;
                let handle = builder.use_var(owner);
                (self.own(builder, RETAIN, handle, None), true)
            }
        };
        let variable = state.bind_typed(builder, name, ClTy::I64, Type::Arena);
        builder.def_var(variable, handle);
        state.drops.push(Cleanup::LocalArena { variable, handle, alias });
        Ok(true)
    }
}

#[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;

    fn lower(source: &str) -> Result<(), String> {
        let build = crate::tests::in_memory_build(source);
        AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false)?
            .compile()
            .map(|_| ())
    }

    #[test]
    fn immutable_local_arena_copies_lower_without_admitting_other_handle_paths() {
        lower(include_str!("../../../tests/fixtures/arena-local-strong-copy.wang")).unwrap();

        let prefix = "fn main() { let frame = Arena.Begin();";
        for tail in [
            "var copy = frame; AssertEq(copy.Len(), 0); }",
            "let ref_: arenaref<int64> = frame.Alloc(5); let copy = ref_; AssertEq(copy.Get(), 5); }",
        ] {
            let error = lower(&format!("{prefix} {tail}")).unwrap_err();
            assert!(error.contains("AOT does not support aliasing this ownership handle"), "{error}");
        }
        let error = lower(r#"
            fn borrowed(other: any) -> int64 { return 0; }
            fn main() {
                let frame = Arena.Begin();
                let copy = frame;
                AssertEq(borrowed(copy), 0);
            }
        "#).unwrap_err();
        assert!(error.contains(ESCAPING_ALIAS), "{error}");
    }
}
