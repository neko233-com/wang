//! Mandatory checking for explicit compile-time scalar declarations.
use std::collections::HashMap;

use crate::ast::{Annotation, ExprId};
use crate::source::Diagnostic;

use super::{
    result_expression, CheckedProject, ConstantCallReason, ConstantScalar, Evaluator, FnDef, Frame,
    Integer, Span, Type, CONSTANT_CALL_DEPTH_LIMIT, CONSTANT_CALL_STEP_LIMIT,
};

const MARKER: &str = "ConstEval";

pub(crate) fn check(
    project: &CheckedProject,
) -> Result<HashMap<ExprId, ConstantScalar>, Vec<Diagnostic>> {
    let mut pass = Check {
        project,
        values: HashMap::new(),
        diagnostics: Vec::new(),
    };
    for f in project
        .functions
        .values()
        .filter(|f| f.generic_instance.is_none())
    {
        pass.annotations(f.module, &f.annotations, Some(f));
    }
    for g in project.globals.values() {
        pass.annotations(g.module, &g.annotations, None);
    }
    for def in project.structs.values() {
        pass.annotations(def.module, &def.annotations, None);
        for (_, _, annotations) in &def.fields {
            pass.annotations(def.module, annotations, None);
        }
    }
    for def in project.enums.values() {
        pass.annotations(def.module, &def.annotations, None);
    }
    for def in project.interfaces.values() {
        pass.annotations(def.module, &def.annotations, None);
        for method in &def.methods {
            pass.annotations(method.module, &method.annotations, None);
        }
    }
    if pass.diagnostics.is_empty() {
        Ok(pass.values)
    } else {
        pass.diagnostics.sort_by(|a, b| {
            let a_path = a.file.as_ref().map(|f| &f.path);
            let b_path = b.file.as_ref().map(|f| &f.path);
            (a_path, a.span.map(|s| s.start), &a.message).cmp(&(
                b_path,
                b.span.map(|s| s.start),
                &b.message,
            ))
        });
        Err(pass.diagnostics)
    }
}

struct Check<'a> {
    project: &'a CheckedProject,
    values: HashMap<ExprId, ConstantScalar>,
    diagnostics: Vec<Diagnostic>,
}

impl Check<'_> {
    fn annotations(&mut self, module: usize, annos: &[Annotation], target: Option<&FnDef>) {
        let mut marks = annos.iter().filter(|a| a.name == MARKER);
        let Some(mark) = marks.next() else { return };
        if let Some(duplicate) = marks.next() {
            self.error(
                module,
                duplicate.span,
                "E_CONSTEVAL_ANNOTATION",
                "duplicate @ConstEval",
            );
            return;
        }
        if !mark.args.is_empty() {
            self.error(
                module,
                mark.span,
                "E_CONSTEVAL_ANNOTATION",
                "@ConstEval takes no arguments",
            );
            return;
        }
        let Some(f) = target.filter(|f| {
            !f.is_extern
                && !f.is_async
                && f.type_params.is_empty()
                && f.params.is_empty()
                && f.key == format!("m{}::{}", module, f.name)
                && (f.ret == Type::Bool || Integer::of(&f.ret).is_some())
        }) else {
            self.error(
                module, mark.span, "E_CONSTEVAL_TARGET",
                "@ConstEval requires a named synchronous non-generic zero-argument function returning bool or a fixed-width integer",
            );
            return;
        };
        let Some(result) = result_expression(f) else {
            self.error(
                module,
                f.body.as_ref().map_or(f.span, |body| body.span),
                "E_CONSTEVAL_UNSUPPORTED",
                "@ConstEval body must contain exactly one return expression",
            );
            return;
        };
        let mut eval = Evaluator {
            project: self.project,
            remaining: CONSTANT_CALL_STEP_LIMIT,
            require_pure_outer_call: false,
        };
        match eval.expression(Some(module), result, Frame::default(), 0) {
            Ok(value) if value.matches(&f.ret) => {
                self.values.insert(result.id, value);
            }
            Ok(_) => self.error(
                module,
                result.span,
                "E_CONSTEVAL_UNSUPPORTED",
                "@ConstEval result does not match the checked scalar return type",
            ),
            Err(refusal) => {
                let (code, detail) = match refusal.reason {
                    ConstantCallReason::Unsupported => (
                        "E_CONSTEVAL_UNSUPPORTED",
                        "operation is not in the pure scalar subset".into(),
                    ),
                    ConstantCallReason::DepthLimit => (
                        "E_CONSTEVAL_BUDGET",
                        format!(
                            "expression depth exceeds the limit of {CONSTANT_CALL_DEPTH_LIMIT}"
                        ),
                    ),
                    ConstantCallReason::StepLimit => (
                        "E_CONSTEVAL_BUDGET",
                        format!("expression steps exceed the limit of {CONSTANT_CALL_STEP_LIMIT}"),
                    ),
                    ConstantCallReason::Trap(trap) => ("E_CONSTEVAL_TRAP", trap.message().into()),
                };
                self.error(
                    refusal.module.unwrap_or(module),
                    refusal.span,
                    code,
                    format!("@ConstEval on `{}`: {detail}", f.name),
                );
            }
        }
    }

    fn error(&mut self, module: usize, span: Span, code: &str, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::error_code(
            Some(self.project.modules[module].source.clone()),
            span,
            code,
            message,
        ));
    }
}
