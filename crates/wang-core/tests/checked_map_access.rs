use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Call, CheckedMapAccess, MapAccessOp, Statement};
use wang_core::{BufferHost, Value, Vm};

#[test]
fn checked_map_access_distinguishes_stored_zero_and_preserves_exact_missing_key() {
    for (source, operation, stdout, missing) in [
        (
            include_str!("../../../tests/fixtures/checked-map-present-values.wang"), MapAccessOp::Get,
            "map receiver\nmap key\nmap: checked presence and zero\n", None,
        ),
        (
            include_str!("../../../tests/fixtures/checked-map-missing-get.wang"), MapAccessOp::Get,
            "before missing get\n", Some("key `é\0tail` not found"),
        ),
        (
            include_str!("../../../tests/fixtures/checked-map-missing-remove.wang"), MapAccessOp::Remove,
            "before missing remove\n", Some("key `18446744073709551615` not found"),
        ),
    ] {
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let reader = &checked.functions["m0::read_value"];
        let body = executable_body(&checked, reader).unwrap().unwrap();
        let Statement::Return(Some(expr)) = &body.instructions.last().unwrap().op else {
            panic!("expected the resolved map expression");
        };
        let call = Call::lower(expr, &checked.resolutions[expr.id as usize]).unwrap();
        let access = CheckedMapAccess::checked(call, &checked.types, checked.types.get(expr.id as usize))
            .unwrap().unwrap();
        assert_eq!(access.op, operation);
        assert!(access.native_key_is_proven());

        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked, false).unwrap();
        let run = vm.run();
        if let Some(message) = missing {
            let diagnostics = run.unwrap_err();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].message.as_bytes(), format!("runtime error: {message}").as_bytes());
        } else {
            assert_eq!(run.unwrap(), 0);
        }
        assert_eq!(vm.host().take_out(), stdout);
        if operation == MapAccessOp::Remove {
            let Value::Map(ledger) = &vm.globals()["m0::ledger"] else { panic!("ledger is no longer a Map") };
            let ledger = ledger.borrow();
            assert!(matches!(ledger.as_slice(),
                [(Value::UInt(1), Value::Bool(false)), (Value::UInt(2), Value::Bool(true))]));
        }
    }
}
