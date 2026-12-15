//! A complete Boolean value selection can supply one local receiver fact.
use crate::ast::{Expr, ExprKind};
use crate::ir::{MatchPlan, PatternPlan};
use crate::Type;

use super::super::{fresh_arguments, known_bool, CheckedProject};
use super::Candidates;
use std::collections::BTreeSet;

pub(super) fn candidates<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<Candidates<'a>> {
    let Type::Struct(interface) = project.types.get(expr.id as usize)? else {
        return None;
    };
    if !project.interfaces.contains_key(interface) {
        return None;
    }
    let plan = MatchPlan::checked(expr, &project.resolutions)?;
    if project.types.get(plan.subject.id as usize) != Some(&Type::Bool) {
        return None;
    }
    let mut arms = plan.arms();
    let first = arms.next()?;
    let second = arms.next()?;
    if arms.next().is_some() || first.guard.is_some() || second.guard.is_some() {
        return None;
    }

    let literal = |pattern: PatternPlan<'_>| {
        let PatternPlan::Constant(test) = pattern else { return None };
        match (&test.kind, project.types.get(test.id as usize)) {
            (ExprKind::Bool(value), Some(Type::Bool)) => Some(*value),
            _ => None,
        }
    };
    let first_truth = literal(first.pattern)?;
    if !matches!(second.pattern, PatternPlan::Any) && literal(second.pattern) != Some(!first_truth) {
        return None;
    }
    let result_type = project.types.get(expr.id as usize);
    if [first.result, second.result]
        .into_iter()
        .any(|arm| project.types.get(arm.id as usize) != result_type)
    {
        return None;
    }

    // Prove every reachable result or supply no new fact. Existing assignment
    // fallback and all expression effects stay with the original walker.
    let known = known_bool(plan.subject);
    let mut classes = BTreeSet::new();
    for (value, result) in [(first_truth, first.result), (!first_truth, second.result)] {
        if known.is_some_and(|actual| actual != value) {
            continue;
        }
        let class = fresh_arguments::class_for(project, result, interface)?;
        classes.insert(class.key.as_str());
    }
    Some(Candidates::Closed(classes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{executable_body, Statement};

    const SOURCE: &str =
        include_str!("../../../../../../tests/fixtures/cold-bool-match-interface.wang");

    fn proven(source: &str) -> bool {
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("pure checker control");
        let worker = &project.functions["m0::select_reader"];
        let body = executable_body(&project, worker).unwrap().unwrap();
        let Statement::Bind { init, .. } = &body.instructions[0].op else {
            panic!("fixture begins with receiver binding")
        };
        candidates(&project, init).is_some()
    }

    #[test]
    fn cold_bool_match_receiver_proof_requires_direct_reachable_arms_and_no_guards() {
        assert!(proven(SOURCE));
        let indirect = SOURCE.replacen("new Alternate { bias: 20 }", "indirect()", 1)
            + "\nfn indirect() -> Reader { return new Alternate { bias: 20 }; }\n";
        assert!(!proven(&indirect));
        let known = indirect.replacen("match (prefer)", "match (!false)", 1);
        assert!(proven(&known));
        let guarded = SOURCE.replacen("true =>", "true if (prefer) =>", 1)
            .replacen("false =>", "_ =>", 1);
        assert!(!proven(&guarded));
    }
}
