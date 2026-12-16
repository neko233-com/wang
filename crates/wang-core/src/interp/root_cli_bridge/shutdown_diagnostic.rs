//! Diagnose the already consumed ordinary CLI owner's actual retirement
//! result. Never poll, terminate, or join additional work here.
use super::{Diagnostic, FreshCliFailure};

pub(super) fn ordinary_result(
    result: Result<i32, FreshCliFailure>,
    owner_scope: Option<u64>,
    retirement: Option<(usize, usize)>,
) -> Result<i32, FreshCliFailure> {
    // The earlier Wang failure and its own error-drain diagnostics have
    // precedence. No workerless/borrowed owner is fabricated from None.
    let code = result?;
    let Some(scope) = owner_scope else { return Ok(code) };
    let (tag, message) = match retirement {
        None => (
            "E_ROOT_WORKER_SHUTDOWN_UNPROVEN",
            format!("ordinary CLI scheduler scope {scope}: no owned worker retirement receipt (main returned {code})"),
        ),
        Some((_, 0)) => return Ok(code),
        Some((joined, panicked)) => (
            "E_ROOT_WORKER_SHUTDOWN_PANICKED",
            format!("ordinary CLI scheduler scope {scope}: joined {joined} owned workers, {panicked} panicked (main returned {code})"),
        ),
    };
    Err(FreshCliFailure::Run(vec![Diagnostic::error_code(
        None, crate::Span::default(), tag, message,
    )]))
}

#[cfg(test)]
#[test]
fn ordinary_shutdown_diagnostic_keeps_exact_owner_and_original_failure() {
    assert_eq!(ordinary_result(Ok(17), None, None).unwrap(), 17);
    assert_eq!(ordinary_result(Ok(17), Some(541), Some((2, 0))).unwrap(), 17);

    for (receipt, code, detail) in [
        (None, "E_ROOT_WORKER_SHUTDOWN_UNPROVEN", "no owned worker retirement receipt"),
        (Some((3, 1)), "E_ROOT_WORKER_SHUTDOWN_PANICKED", "joined 3 owned workers, 1 panicked"),
    ] {
        let Err(FreshCliFailure::Run(diagnostics)) = ordinary_result(Ok(17), Some(541), receipt)
        else { panic!("an actual owner without clean retirement is not a clean CLI result") };
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code.as_deref(), Some(code));
        assert!(diagnostics[0].message.contains("scheduler scope 541"));
        assert!(diagnostics[0].message.contains(detail));
        assert!(diagnostics[0].message.contains("main returned 17"));
    }

    let earlier = FreshCliFailure::Run(vec![Diagnostic::error_code(
        None, crate::Span::default(), "E_ORIGINAL", "preserve the original error",
    )]);
    let Err(FreshCliFailure::Run(kept)) = ordinary_result(Err(earlier), Some(541), None)
    else { panic!("primary Wang diagnostic must retain precedence") };
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].code.as_deref(), Some("E_ORIGINAL"));
}
