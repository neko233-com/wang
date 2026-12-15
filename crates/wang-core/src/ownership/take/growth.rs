//! In-place byte growth needs more than a fresh window owner: literals and
//! rebindings are not allocation proofs. Restrict both sites to root lets.
use super::*;
use crate::ast::Stmt;
use crate::types::IntTy;

#[derive(Debug, Clone)]
pub(crate) struct ByteGrowth {
    source: Arc<SourceFile>,
    body: crate::ir::FunctionBody,
    function: String,
    allocation: usize,
    binding: usize,
    new_id: ExprId,
    owner_id: ExprId,
    length_id: ExprId,
}

impl Proof<'_> {
    pub(super) fn verify_growth(&mut self, expr: &Expr, state: &mut State) {
        let ExprKind::Call { args, .. } = &expr.kind else {
            self.report(expr, "E_BYTES_GROW_SITE", "missing checked growth call");
            return;
        };
        let [owner, length] = args.as_slice() else {
            self.report(expr, "E_BYTES_GROW_SITE", "missing checked growth operands");
            return;
        };
        self.inspect_base(owner, state);
        self.expression(length, state);
        let ExprKind::Ident(local) = &owner.kind else {
            self.report(owner, "E_BYTES_GROW_OWNER", "expected a direct local byte owner");
            return;
        };
        // fresh_bytes is intersected at joins, including loop backedges. An
        // exposure anywhere on a reaching path ends this allocation's proof,
        // even if the other binding has already gone out of lexical scope.
        if !state.binding(local).is_some_and(|b| b.fresh_bytes && !b.moved) {
            self.report(owner, "E_BYTES_GROW_OWNER",
                "growth requires an unexposed local allocation from Bytes.New");
            return;
        }
        let f = self.function;
        let Some(body) = executable_body(self.project, f).ok().flatten() else {
            self.report(expr, "E_BYTES_GROW_SITE", "missing checked growth body");
            return;
        };
        let Some(binding) = body.executable_prefix().iter().position(|i|
            matches!(&i.op, Statement::Bind { init, .. } if std::ptr::eq(expr, init)))
        else {
            self.report(expr, "E_BYTES_GROW_SITE", "bind growth at function scope with let");
            return;
        };
        let Some((allocation, new_id)) = body.instructions[..binding].iter().enumerate()
            .find_map(|(i, statement)| match &statement.op {
                Statement::Bind { name, init } if name == local
                    && matches!(self.project.resolutions.get(init.id as usize),
                        Some(Res::Builtin { name }) if name == "Bytes.New") => Some((i, init.id)),
                _ => None,
            })
        else {
            self.report(owner, "E_BYTES_GROW_OWNER", "the owner must be bound directly from Bytes.New");
            return;
        };
        let proof = ByteGrowth {
            source: Arc::clone(self.file),
            body: f.statements.clone(),
            function: f.key.clone(),
            allocation,
            binding,
            new_id,
            owner_id: owner.id,
            length_id: length.id,
        };
        if !proof.matches(self.project, f.module, expr) {
            self.report(expr, "E_BYTES_GROW_SITE",
                "bind growth with let as a bool in a synchronous non-generic free function");
            return;
        }
        self.byte_growth.insert(expr.id, proof);
    }
}

impl ByteGrowth {
    pub(crate) fn matches(&self, p: &CheckedProject, module: usize, expr: &Expr) -> bool {
        let Some(f) = p.functions.get(&self.function) else { return false };
        if f.module != module || f.key != self.function || !self.body.same_cache(&f.statements)
            || f.is_async || f.is_extern
            || !f.type_params.is_empty() || f.generic_instance.is_some()
            || f.key != format!("m{module}::{}", f.name)
            || !p.modules.get(module).is_some_and(|m| Arc::ptr_eq(&self.source, &m.source))
        {
            return false;
        }
        let Some(ast) = &f.body else { return false };
        let Ok(Some(body)) = executable_body(p, f) else { return false };
        let Some(call) = p.resolutions.get(expr.id as usize).and_then(|r| Call::lower(expr, r))
            else { return false };
        let [owner, length] = call.arguments() else { return false };
        let ExprKind::Ident(local) = &owner.kind else { return false };
        // The checked VM and the native lowering both take references to this
        // shared, cached statement body. A detached expression with identical
        // local names, source offsets or numeric IDs is not this permission.
        matches!(call.target, CallTarget::Builtin("Bytes.TryGrow"))
            && owner.id == self.owner_id && length.id == self.length_id
            && p.types.get(expr.id as usize) == Some(&Type::Bool)
            && p.types.get(owner.id as usize) == Some(&Type::Bytes)
            && p.types.get(length.id as usize) == Some(&Type::Int(IntTy::I32))
            && matches!(p.resolutions.get(owner.id as usize), Some(Res::None))
            && matches!(p.resolutions.get(length.id as usize), Some(Res::None))
            && matches!(length.kind, ExprKind::Int(_) | ExprKind::Ident(_))
            && matches!(body.executable_prefix().get(self.binding).map(|i| &i.op),
                Some(Statement::Bind { init, .. }) if std::ptr::eq(init, expr))
            && matches!(ast.stmts.get(self.binding),
                Some(Stmt::Let { mutable: false, init, .. }) if init.id == expr.id)
            && matches!(ast.stmts.get(self.allocation),
                Some(Stmt::Let { mutable: false, name, init, .. })
                    if name == local && init.id == self.new_id)
            && matches!(body.instructions.get(self.allocation).map(|i| &i.op),
                Some(Statement::Bind { name, init }) if name == local && init.id == self.new_id)
            && p.types.get(self.new_id as usize) == Some(&Type::Bytes)
            && matches!(p.resolutions.get(self.new_id as usize),
                Some(Res::Builtin { name }) if name == "Bytes.New")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_does_not_authorize_a_replaced_body_with_identical_source_and_ids() {
        let check = || crate::driver::build_sources("main.wang", &[(
            "main.wang".into(),
            "fn main() { let b = Bytes.New(2); let ok = Bytes.TryGrow(b, 4); }".into(),
        )]).unwrap();
        let mut a = check();
        let b = check();
        let key = a.main_key().unwrap();
        let owner = Arc::make_mut(&mut a);
        let original = &owner.functions[&key];
        let replacement = &b.functions[&key];
        assert!(original.statements.same_cache(&original.clone().statements));
        assert!(!original.statements.same_cache(&replacement.statements));
        owner.functions.insert(key.clone(), replacement.clone());
        let body = executable_body(owner, &owner.functions[&key]).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[1].op else { panic!("growth let") };
        assert!(b.is_checked_byte_grow(b.entry, init));
        assert!(!owner.is_checked_byte_grow(owner.entry, init));
    }
}
