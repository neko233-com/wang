use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

const COMMON: &str = r#"
    fn keep<T>(value: T) -> T { return value; }
    async fn increment(value: int32) -> int32 { return value + 1; }
    async fn probe(bytes: byte[]) -> int32 {
        let held = keep(prepare(bytes));
        let step = await increment(1);
        return read(held) + step;
    }
    fn main() { Io.Println(probe(b"ABC")); }
"#;

#[test]
fn synchronous_erasure_and_exact_generic_forwarding_cannot_enter_async() {
    for (producer, witness) in [
        ("fn prepare(b: byte[]) -> any { return b.View().Sub(1, 2); }", "prepare(bytes)"),
        ("fn raw(b: byte[]) -> any { return b.View().Sub(1, 2) as any; }
          fn prepare(b: byte[]) -> any { return keep(raw(b)); }", "prepare(bytes)"),
    ] {
        let source = format!(
            "{producer} fn read(value: any) -> int32 {{ let w: memview = value; return w.Get(0); }} {COMMON}"
        );
        let errors = checked(&source).expect_err("the exact erased view must not enter async code");
        assert_eq!(errors.len(), 1, "{errors:?}");
        let d = &errors[0];
        assert_eq!(d.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
        let file = d.file.as_ref().unwrap();
        let span = d.span.unwrap();
        assert_eq!(&file.text[span.start as usize..span.end as usize], witness);
        // The same checked operations and erasure still work synchronously.
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked(&source.replace("async fn probe", "fn probe")
            .replace("await increment", "increment")).unwrap(), false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "68\n");
    }
}

#[test]
fn copied_bytes_and_unrelated_erased_scalars_still_cross_an_ordinary_await() {
    for source in [
        format!("fn raw(b: byte[]) -> any {{ return b.Slice(1, 2); }}
                 fn prepare(b: byte[]) -> any {{ return keep(raw(b)); }}
                 fn read(value: any) -> int32 {{ let b: byte[] = value; return b.Get(0); }} {COMMON}"),
        format!("fn prepare(b: byte[]) -> any {{ return keep(b.View().Sub(1, 2).Get(0)); }}
                 fn read(value: any) -> int32 {{ let n: int32 = value; return n; }} {COMMON}"),
    ] {
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked(&source).unwrap(), false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "68\n");
    }
}
