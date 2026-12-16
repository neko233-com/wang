use wang_core::{driver::build_sources, BufferHost, Diagnostic, Vm};

fn fixture(body: &str) -> String {
    format!(
        "class Data {{ n: int32; }}
         var flag: bool = true;
         fn limit() -> int32 {{ return 1; }}
         fn bound() -> int32 {{ return later.n; }}
         fn guard() -> bool {{ return later.n == 9; }}
         fn boot() -> int32 {{ {body} }}
         let observed = boot();
         let later: Data = new Data {{ n: 9 }};
         fn main() {{ Io.Println(observed); }}"
    )
}

fn check(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn definite_first_loop_return_does_not_read_the_unreachable_global() {
    for body in [
        "for i in 0..1 { return 7; } return later.n;",
        "for i in 2147483648..2147483649 { return 7; } return later.n;",
        "while (true) { return 7; } return later.n;",
        "while (false) { return later.n; } return 7;",
    ] {
        let program = check(&fixture(body)).unwrap_or_else(|errors| panic!("{body}: {errors:?}"));
        let mut vm = Vm::new(BufferHost::new());
        vm.load(program, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0, "{body}");
        assert_eq!(vm.host().take_out(), "7\n", "{body}");
        assert!(vm.host().take_err().is_empty(), "{body}");
    }
}

#[test]
fn unproved_loop_exit_and_reached_operands_still_require_ready_globals() {
    for body in [
        "for i in 0..0 { return 7; } return later.n;",
        "for i in 0..limit() { return 7; } return later.n;",
        "for i in 0..1 { break; } return later.n;",
        "for i in 0..1 { continue; } return later.n;",
        "while (false) { return 7; } return later.n;",
        "while (flag) { return 7; } return later.n;",
        "while (true) { break; } return later.n;",
        "for i in 0..bound() { return 7; } return 0;",
        "while (guard()) { return 7; } return 0;",
        "for i in 0..1 { return later.n; } return 7;",
        "while (true) { return later.n; } return 7;",
    ] {
        let text = fixture(body);
        let errors = check(&text).expect_err(body);
        let [issue] = errors.as_slice() else { panic!("{body}: {errors:?}") };
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{body}: {issue:?}");
        let span = issue.span.unwrap();
        assert_eq!(&text[span.start as usize..span.end as usize], "boot()", "{body}");
        assert!(issue.message.contains("later"), "{body}: {issue:?}");
    }
}

#[test]
fn unreachable_loop_suffix_still_typechecks() {
    for body in [
        "for i in 0..1 { return 7; } return false;",
        "while (true) { return 7; } return false;",
    ] {
        let errors = check(&fixture(body)).expect_err(body);
        assert!(
            errors.iter().any(|issue| issue.message.contains("type mismatch")),
            "{body}: {errors:?}"
        );
    }
}

#[test]
fn first_iteration_return_proof_preserves_nested_effects_and_reachable_loop_suffixes() {
    for body in [
        "while (true) { { return 7; } } return later.n;",
        "for i in 0..1 { if (flag) { return 7; } else { return 8; } } return later.n;",
        "while (true) { if (true) { return 7; } else { break; } } return later.n;",
        "for i in 0..1 { var x: int32 = 6; if (flag) { x += 1; } return x; } return later.n;",
    ] {
        let program = check(&fixture(body)).unwrap_or_else(|errors| panic!("{body}: {errors:?}"));
        let mut vm = Vm::new(BufferHost::new());
        vm.load(program, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0, "{body}");
        assert_eq!(vm.host().take_out(), "7\n", "{body}");
    }

    for body in [
        "while (true) { if (flag) { return 7; } else { break; } } return later.n;",
        "for i in 0..1 { if (flag) { continue; } return 7; } return later.n;",
        "for i in 0..0 { { return 7; } } return later.n;",
        "while (true) { if (guard()) { return 7; } else { return 8; } } return 0;",
        "for i in 0..1 { let x = later.n; { return x; } } return 7;",
    ] {
        let text = fixture(body);
        let errors = check(&text).expect_err(body);
        let [issue] = errors.as_slice() else { panic!("{body}: {errors:?}") };
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{body}: {issue:?}");
        assert!(issue.message.contains("later"), "{body}: {issue:?}");
    }
}
