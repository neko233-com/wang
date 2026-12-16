use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Call, CheckedQueueRead, QueueReadOp, Statement};
use wang_core::{BufferHost, Type, Vm};

#[test]
fn checked_queue_reads_distinguish_empty_from_zero_without_evaluating_later_operands() {
    for (source, reader, op, stdout, failure) in [
        (
            include_str!("../../../tests/fixtures/checked-queue-fifo.wang"),
            "front", QueueReadOp::Peek, "queue receiver\nqueue: FIFO and present zero\n", None,
        ),
        (
            include_str!("../../../tests/fixtures/checked-queue-empty-dequeue.wang"),
            "empty_read", QueueReadOp::Pop, "before empty dequeue\n", Some("pop from empty queue"),
        ),
        (
            include_str!("../../../tests/fixtures/checked-queue-empty-peek.wang"),
            "empty_read", QueueReadOp::Peek, "before empty peek\n", Some("peek on empty queue"),
        ),
    ] {
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let function = &checked.functions[&format!("m0::{reader}")];
        let body = executable_body(&checked, function).unwrap().unwrap();
        let Statement::Return(Some(expr)) = &body.instructions.last().unwrap().op else {
            panic!("{reader} must return the checked queue read");
        };
        let result = &checked.types[expr.id as usize];
        let call = Call::lower(expr, &checked.resolutions[expr.id as usize]).unwrap();
        let read = CheckedQueueRead::checked(call, &checked.types, Some(result)).unwrap().unwrap();
        assert_eq!(read.op, op);
        assert!(matches!(&checked.types[read.receiver.id as usize], Type::Queue(element)
            if element.as_ref() == result));
        assert!(CheckedQueueRead::checked(call, &checked.types, Some(&Type::Void)).is_err());

        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked, false).unwrap();
        let run = vm.run();
        if let Some(message) = failure {
            let diagnostics = run.unwrap_err();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].message, format!("runtime error: {message}"));
        } else {
            assert_eq!(run.unwrap(), 0);
        }
        assert_eq!(vm.host().take_out(), stdout);
    }
}
