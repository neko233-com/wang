//! The body result belongs to the resolved declaration, not to its caller's
//! contextual type (an int32 call can currently be widened to int64).
//! This projects existing checked calls; it does not choose an execution mode.
use std::collections::HashMap;

use super::{Call, CallTarget};
use crate::{checker::FnDef, Type};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AsyncResult<'a> {
    Unit,
    Value(&'a Type),
}

impl<'a> AsyncResult<'a> {
    pub(crate) fn of(worker: &'a FnDef) -> Option<Self> {
        if !worker.is_async {
            return None;
        }
        Some(match &worker.ret {
            Type::Void => Self::Unit,
            result => Self::Value(result),
        })
    }
}

impl Call<'_> {
    /// Only named direct Wang calls have a worker identity here. Keep using
    /// this call's original operand list: module aliases are not arguments.
    pub(crate) fn async_result<'a>(
        self,
        functions: &'a HashMap<String, FnDef>,
    ) -> Option<AsyncResult<'a>> {
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = self.target
        else {
            return None;
        };
        AsyncResult::of(functions.get(&format!("m{module}::{name}"))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;
    use crate::ir::{executable_body, Statement};
    use crate::types::IntTy;

    #[test]
    fn result_is_declared_before_widening_and_arguments_stay_in_source_order() {
        let main = r#"import "worker.wang" as remote;
            fn score(x:int32, y:int32) -> int32 { return x - y; }
            async fn unit() {}
            fn main() {
                let wide:int64 = remote.score(9, 4);
                unit();
                score(7, 1);
            }"#;
        let project = build_sources(
            "main.wang",
            &[
                ("main.wang".into(), main.into()),
                (
                    "worker.wang".into(),
                    "pub async fn score(x:int32, y:int32) -> int32 { return x - y; }".into(),
                ),
            ],
        )
        .unwrap();
        let entry = &project.functions[&format!("m{}::main", project.entry)];
        let body = executable_body(&project, entry).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[0].op else {
            panic!()
        };
        assert_eq!(project.types[init.id as usize], Type::Int(IntTy::I64));
        let call = Call::lower(init, &project.resolutions[init.id as usize]).unwrap();
        assert_eq!(
            call.async_result(&project.functions),
            Some(AsyncResult::Value(&Type::Int(IntTy::I32)))
        );
        let operands = call
            .operands()
            .map(|arg| &main[arg.span.start as usize..arg.span.end as usize])
            .collect::<Vec<_>>();
        assert_eq!(operands, ["9", "4"]);
        for (i, expected) in [(1, Some(AsyncResult::Unit)), (2, None)] {
            let Statement::Evaluate(expr) = &body.instructions[i].op else {
                panic!()
            };
            let call = Call::lower(expr, &project.resolutions[expr.id as usize]).unwrap();
            assert_eq!(call.async_result(&project.functions), expected);
        }
    }
}
