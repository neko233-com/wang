//! A private proof for a synchronous TCP consumer of a local byte owner.
use super::*;
use crate::ast::Stmt;
use crate::types::IntTy;

const SITE: &str = "E_TCP_SEND_WINDOW_SITE";
const OWNER: &str = "E_TCP_SEND_WINDOW_OWNER";

#[derive(Clone, Debug)]
pub(crate) struct TcpSendWindow {
    source: Arc<SourceFile>,
    body: crate::ir::FunctionBody,
    function: String,
    allocation: usize,
    site: usize,
    birth: ExprId,
    operands: [ExprId; 4],
}

impl Proof<'_> {
    pub(super) fn tcp_window_birth(&self, init: &Expr) -> Option<ExprId> {
        (self.is_bytes(init)
            && matches!(self.project.resolutions.get(init.id as usize),
                Some(Res::Builtin { name }) if name == "Bytes.New"))
            .then_some(init.id)
    }

    pub(super) fn observe_direct_tcp_receive(&mut self, call: Call<'_>, state: &mut State) {
        let [socket, owner, offset, length] = call.arguments() else { return };
        self.expression(socket, state);
        match (&owner.kind, self.project.resolutions.get(owner.id as usize)) {
            (ExprKind::Ident(local), Some(Res::None))
                if state.binding(local).is_some_and(|b| b.fresh_for_tcp_window.is_some() && !b.moved) =>
            {
                // This site was a direct immutable Bytes receiver before legacy
                // coercion. Synchronous recv_into calls no Wang code and
                // never retains the owner. Keep only the private Net fact.
                self.read_with_tcp_fact(local, owner, state, true, true);
            }
            _ => self.expression(owner, state),
        }
        self.expression(offset, state);
        self.expression(length, state);
    }

    pub(super) fn verify_tcp_send_window(&mut self, expr: &Expr, call: Call<'_>, state: &mut State) {
        let [socket, owner, start, end] = call.arguments() else {
            self.report(expr, SITE, "missing checked TCP send window operands");
            return;
        };
        self.expression(socket, state);
        self.inspect_base(owner, state);
        self.expression(start, state);
        self.expression(end, state);
        let ExprKind::Ident(local) = &owner.kind else {
            self.report(owner, OWNER, "expected the direct local byte owner");
            return;
        };
        let Some(birth) = state.binding(local).filter(|b| !b.moved)
            .and_then(|b| b.fresh_for_tcp_window)
        else {
            self.report(owner, OWNER,
                "a TCP send window requires its unaliased local allocation from Bytes.New");
            return;
        };
        let f = self.function;
        let Ok(Some(body)) = executable_body(self.project, f) else {
            self.report(expr, SITE, "missing checked TCP send window body");
            return;
        };
        let Some(site) = body.executable_prefix().iter().position(|i|
            matches!(&i.op, Statement::Bind { init, .. } if std::ptr::eq(expr, init)))
        else {
            self.report(expr, SITE, "bind the TCP send count at function scope with let");
            return;
        };
        let Some(allocation) = body.instructions[..site].iter().position(|i|
            matches!(&i.op, Statement::Bind { name, init } if name == local && init.id == birth))
        else {
            self.report(owner, OWNER, "expected the exact local Bytes.New binding");
            return;
        };
        let proof = TcpSendWindow {
            source: Arc::clone(self.file),
            body: f.statements.clone(),
            function: f.key.clone(),
            allocation,
            site,
            birth,
            operands: [socket.id, owner.id, start.id, end.id],
        };
        if !proof.matches(self.project, f.module, expr) {
            self.report(expr, SITE, "bind a TCP send window with let in a plain synchronous free function");
            return;
        }
        self.tcp_send_windows.insert(expr.id, proof);
    }
}

impl TcpSendWindow {
    pub(crate) fn matches(&self, p: &CheckedProject, module: usize, expr: &Expr) -> bool {
        let Some(f) = p.functions.get(&self.function) else { return false };
        if f.module != module || f.key != self.function || !self.body.same_cache(&f.statements)
            || f.is_async || f.is_extern || !f.type_params.is_empty() || f.generic_instance.is_some()
            || f.key != format!("m{module}::{}", f.name)
            || !p.modules.get(module).is_some_and(|m| Arc::ptr_eq(&self.source, &m.source))
        {
            return false;
        }
        let Some(ast) = &f.body else { return false };
        let Ok(Some(body)) = executable_body(p, f) else { return false };
        let Some(call) = p.resolutions.get(expr.id as usize).and_then(|r| Call::lower(expr, r))
            else { return false };
        let [socket, owner, start, end] = call.arguments() else { return false };
        let ExprKind::Ident(local) = &owner.kind else { return false };
        self.allocation < self.site
            && matches!(call.target, CallTarget::Builtin("Net.TcpSendWindow"))
            && self.operands == [socket.id, owner.id, start.id, end.id]
            && p.types.get(expr.id as usize) == Some(&Type::Int(IntTy::I32))
            && p.types.get(owner.id as usize) == Some(&Type::Bytes)
            && matches!(p.resolutions.get(owner.id as usize), Some(Res::None))
            && [socket, start, end].iter().all(|e| p.types.get(e.id as usize) == Some(&Type::Int(IntTy::I64)))
            && matches!(body.executable_prefix().get(self.site).map(|i| &i.op),
                Some(Statement::Bind { init, .. }) if std::ptr::eq(expr, init))
            && matches!(ast.stmts.get(self.site),
                Some(Stmt::Let { mutable: false, init, .. }) if init.id == expr.id)
            && matches!(ast.stmts.get(self.allocation),
                Some(Stmt::Let { mutable: false, name, init, .. }) if name == local && init.id == self.birth)
            && matches!(body.instructions.get(self.allocation).map(|i| &i.op),
                Some(Statement::Bind { name, init }) if name == local && init.id == self.birth)
            && p.types.get(self.birth as usize) == Some(&Type::Bytes)
            && matches!(p.resolutions.get(self.birth as usize),
                Some(Res::Builtin { name }) if name == "Bytes.New")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = include_str!("../../../../../tests/fixtures/checked-tcp-send-window.wang");

    #[test]
    fn tcp_send_window_exact_site_is_checked_not_transferable() {
        let check = || crate::driver::build_sources("main.wang",
            &[("main.wang".into(), PROGRAM.into())]).unwrap();
        let mut a = check();
        let b = check();
        assert_eq!(
            a.required_capabilities().collect::<std::collections::BTreeSet<_>>(),
            ["Bytes", "Net"].into_iter().collect::<std::collections::BTreeSet<_>>(),
        );
        let key = a.main_key().unwrap();
        let altered = Arc::make_mut(&mut a);
        let replacement = &b.functions[&key];
        assert!(!altered.functions[&key].statements.same_cache(&replacement.statements));
        altered.functions.insert(key.clone(), replacement.clone());
        let body = executable_body(altered, &altered.functions[&key]).unwrap().unwrap();
        let found = body.instructions.iter().filter_map(|i| match &i.op {
            Statement::Bind { init, .. } if b.is_checked_tcp_send_window(b.entry, init) => Some(init),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(found.len(), 2);
        assert!(found.into_iter().all(|site| !altered.is_checked_tcp_send_window(altered.entry, site)));
    }

    #[test]
    fn tcp_send_window_rejects_aliases_and_uses_only_its_new_receive_fact() {
        for (prefix, statement, code) in [
            ("", "let alias = data; let sent = Net.TcpSendWindow(s, data, 0, 1);", OWNER),
            ("", "let alias = data; let sent = Net.TcpSendWindow(s, alias, 0, 1);", OWNER),
            ("", "{ let alias = data; } let sent = Net.TcpSendWindow(s, data, 0, 1);", OWNER),
            ("", "let alias: any = data; let sent = Net.TcpSendWindow(s, alias, 0, 1);", OWNER),
            ("", "if (true) { let data = Bytes.New(2); let sent = Net.TcpSendWindow(s, data, 0, 1); }", SITE),
            ("", "Net.TcpSendWindow(s, data, 0, 1);", SITE),
            ("", "let received = Net.TcpRecvInto(s, data, 0, 1); let yes = Bytes.TryGrow(data, 3);", "E_BYTES_GROW_OWNER"),
            ("fn reader(view: memview) -> int32 { return view.Len() as int32; }",
             "let received = Net.TcpRecvInto(s, data, 0, 1); let n = Bytes.WithReadWindow(data, 0, 1, reader);",
             "E_READ_WINDOW_OWNER"),
        ] {
            // Check syntax/type/ownership only. No socket operation is run.
            let source = format!("{prefix} fn main() {{ let s: int64 = 7; let data = Bytes.New(2); {statement} }}");
            let errors = crate::driver::build_sources("main.wang", &[("main.wang".into(), source)]).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)),
                "missing {code} for {statement}: {errors:?}");
        }
    }
}
