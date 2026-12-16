//! No invalid declaration is ever installed or called. Only the separate
//! Win64 positive test below may enter real exports.
use std::sync::Arc;

use wang_core::{driver::build_sources, ffi, CheckedProject, Diagnostic, Span};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn refusal(source: &str, fragment: &str, range: &str) {
    let errors = check(source).expect_err("unsupported declaration admitted");
    let [error] = errors.as_slice() else {
        panic!("expected one declaration diagnostic: {source}: {errors:?}");
    };
    assert_eq!(error.code.as_deref(), Some("E_FFI_SIGNATURE"), "{error:?}");
    assert!(error.message.contains(fragment), "{source}: {error:?}");
    let start = source.rfind(range).unwrap();
    assert_eq!(error.span, Some(Span::new(start, start + range.len())));
    assert_eq!(error.file.as_ref().unwrap().text, source);
}

#[test]
fn typed_dll_names_must_reach_the_binder_unchanged() {
    for (literal, reason) in [
        (r#""""#, "must not be empty"),
        (r#""probe\0-not-the-same-library""#, "must not contain NUL"),
        (r#""probe\u{0}-not-the-same-library""#, "must not contain NUL"),
    ] {
        let source = format!("extern {literal} {{ fn first(); fn second(); }} fn main() {{}}");
        let errors = check(&source).expect_err("invalid library name was checked");
        let [error] = errors.as_slice() else {
            panic!("expected one diagnostic on the library token: {errors:?}");
        };
        assert_eq!(error.code.as_deref(), Some("E_FFI_LIBRARY"));
        assert!(error.message.contains(reason), "{error:?}");
        let start = source.find(literal).unwrap();
        assert_eq!(error.span, Some(Span::new(start, start + literal.len())));
    }

    let source = r#"
        extern "donn\u{00e9}es.dll" { fn first(); fn second(); }
        extern fn echo(text:string) -> string;
        fn main() {}
    "#;
    let checked = check(source).unwrap();
    for name in ["first", "second"] {
        let import = &checked.functions[&format!("m0::{name}")];
        assert_eq!(import.dll.as_deref(), Some("donn\u{00e9}es.dll"));
        ffi::validate_dll_signature(import).unwrap();
    }
    assert!(checked.functions["m0::echo"].dll.is_none());
}

#[test]
fn dll_signature_gate_checks_unused_parameters_and_returns_in_a_block() {
    for ty in [
        "string", "bool", "any", "json", "byte[]", "memview", "Ticket", "Shade", "[int32]",
    ] {
        let prefix = r#"// 声明检查
class Ticket { number:int32; }
enum Shade { Light = 1 }
extern "declarations-only" { fn pass(a:ptr); "#;
        let parameter = format!("{prefix}fn store(a:ptr, b:{ty}); }} fn main() {{}}");
        refusal(&parameter, "cannot pass parameter `b`", ty);
        let result = format!("{prefix}fn read() -> {ty}; }} fn main() {{}}");
        refusal(&result, "cannot return", ty);
    }
}

#[test]
fn dll_signature_gate_rejects_erased_imports_and_the_first_excess_slot() {
    refusal(
        r#"extern "declarations-only" { fn read<T>() -> int32; } fn main() {}"#,
        "non-generic",
        "fn read<T>() -> int32",
    );
    for (count, ty, excess, fragment) in [
        (14, "int32", "uint8", "at most 14 parameters"),
        (8, "float64", "float32", "at most 8 floating-point"),
    ] {
        let prefix = (0..count).map(|i| format!("a{i}:{ty},")).collect::<String>();
        let source = format!(
            r#"extern "declarations-only" {{ fn read({prefix}last:{excess}); }} fn main() {{}}"#
        );
        refusal(&source, fragment, excess);
    }
}

#[test]
fn dll_signature_gate_accepts_concrete_slots_and_keeps_host_text_separate() {
    let source = r#"
        extern "declarations-only" {
            fn widths(a:int8,b:int16,c:int32,d:int64,e:uint8,f:uint16,g:uint32,h:uint64)->ptr;
            fn mixed(a:float32,b:int32,c:float64,d:ptr,e:float32,f:int32,g:float64,
                     h:uint32,i:float64,j:ptr,k:float32,l:int8,m:float32,n:float64)->float32;
            fn consume(buffer:ptr);
            fn score()->float64;
        }
        extern fn echo(text:string) -> string;
        fn borrow(buffer:byte[], window:memview) { consume(buffer); consume(window); }
        fn main() {}
    "#;
    let checked = check(source).unwrap();
    for name in ["widths", "mixed", "consume", "score"] {
        let f = &checked.functions[&format!("m0::{name}")];
        assert_eq!(f.dll.as_deref(), Some("declarations-only"));
        ffi::validate_dll_signature(f).unwrap();
    }
    assert!(checked.functions["m0::echo"].dll.is_none());
    assert_eq!(checked.functions["m0::mixed"].params.len(), 14);
}

// Only the following test enters real imports. No unsupported declaration or
// value reaches the loader. The exported signatures are the Win64 ones.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn dll_signature_gate_win64_real_low_arity_exports() {
    use wang_core::Value;

    let project = check(r#"
        extern "kernel32.dll" {
            fn GetCurrentProcessId() -> uint32;
            fn lstrlenA(text: ptr) -> int32;
            fn Sleep(milliseconds: uint32);
        }
        fn main() {}
    "#).unwrap();
    let call = |name: &str, args: &[Value]| {
        let f = &project.functions[&format!("m0::{name}")];
        ffi::call_dll(f, args, f.span).unwrap()
    };
    let pid = call("GetCurrentProcessId", &[]);
    assert!(matches!(pid, Value::UInt(n) if n == u64::from(std::process::id())));
    let text = Value::bytes(b"engine probe\0".to_vec());
    assert!(matches!(call("lstrlenA", &[text]), Value::Int(12)));
    assert!(matches!(call("Sleep", &[Value::UInt(0)]), Value::Void));
}
