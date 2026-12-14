use wang_core::driver::build_sources;

fn source(code: &str) -> [(String, String); 1] {
    [("main.wang".into(), code.into())]
}

#[test]
fn scoped_workers_are_checked_with_their_real_signatures() {
    let src = r#"
        fn child(negative: int16, positive: uint32, wide: float64) {}
        fn main() { Task.LaunchScoped(child, -1, 2, 3.5); }
    "#;
    build_sources("main.wang", &source(src)).unwrap();
}

#[test]
fn scoped_worker_rejections_happen_before_backend_selection() {
    let cases = [
        ("fn main() { Task.LaunchScoped(); }", "expects a function"),
        ("fn main() { Task.LaunchScoped(1); }", "requires a named synchronous"),
        ("extern fn foreign(); fn main() { Task.LaunchScoped(foreign); }", "requires a named synchronous"),
        ("async fn later() {} fn main() { Task.LaunchScoped(later); }", "requires a named synchronous"),
        ("fn inner() -> int { return 1; } fn main() { Task.LaunchScoped(inner); }", "requires a named synchronous"),
        ("fn work<T>(n: T) {} fn main() { Task.LaunchScoped(work, 1); }", "requires a named synchronous"),
        ("fn take(x: int) {} fn main() { Task.LaunchScoped(take); }", "expects 1 argument(s)"),
        ("fn take(x: int) {} fn main() { Task.LaunchScoped(take, false); }", "expected"),
        ("fn five(a: int, b: int, c: int, d: int, e: int) {} fn main() { Task.LaunchScoped(five, 1, 2, 3, 4, 5); }", "at most four arguments"),
    ];
    for (src, fragment) in cases {
        let errors = build_sources("main.wang", &source(src)).err().expect(src);
        assert!(
            errors.iter().any(|e| e.message.contains(fragment)),
            "{src}: {errors:?}"
        );
    }
}
