use wang_core::driver::build_sources;
use wang_core::source::Diagnostic;

fn reject(source: &str, code: &str) -> Diagnostic {
    let text = format!("{source}\nfn main() {{}}");
    let files = [("main.wang".into(), text)];
    let errors = build_sources("main.wang", &files).err().expect(source);
    assert_eq!(errors.len(), 1, "{source}: {errors:?}");
    let error = errors.into_iter().next().unwrap();
    assert_eq!(error.code.as_deref(), Some(code), "{source}: {error:?}");
    error
}

#[test]
fn verified_calls_include_unannotated_helpers_and_local_mutation() {
    let main = r#"
        import "maths.wang" as m;
        @NoAlloc @NoBlock @Pure @Deterministic @NoPanic
        fn score(n: int32) -> int32 {
            var result = m.Twice(n);
            if (n > 0) { result += m.Twice(1); }
            return result;
        }
        @NoAlloc @NoPanic
        fn first(v: int32x4) -> int32 {
            return Simd.Lane(Simd.Add(v, v), 0);
        }
        @Custom("keep") fn main() { Io.Println(score(5)); }
    "#;
    let helper = "pub fn Twice(x: int32) -> int32 { return x + x; }";
    let files = [
        ("main.wang".into(), main.into()),
        ("maths.wang".into(), helper.into()),
    ];
    build_sources("main.wang", &files).expect("scalar computations must be provable");
}

#[test]
fn ordinary_calls_are_resolved_by_module_not_spelling() {
    let main = r#"import "other.wang" as dep;
fn work() {}
fn middle() { dep.Run(); }
@Pure fn unused() { middle(); }
fn main() {}
"#;
    let other = "pub fn Run() { work(); } fn work() { Io.Println(7); }";
    let files = [
        ("main.wang".into(), main.into()),
        ("other.wang".into(), other.into()),
    ];
    let errors = build_sources("main.wang", &files).err().expect("hidden IO");
    assert_eq!(errors.len(), 1, "{errors:?}");
    let d = &errors[0];
    assert_eq!(d.code.as_deref(), Some("E_EFFECT_UNPROVEN"), "{d:?}");
    assert_eq!(d.span.unwrap().start as usize, main.find("@Pure").unwrap());
    assert!(d.file.as_ref().unwrap().path.ends_with("main.wang"));
    for name in ["unused", "middle", "Run", "work", "Io.Println"] {
        assert!(d.message.contains(name), "{d:?}");
    }
}

#[test]
fn reject_unsupported_promises_targets_and_arguments() {
    for name in ["MainThread", "ThreadSafe", "HotReloadable"] {
        reject(&format!("@{name} fn f() {{}}"), "E_EFFECT_UNSUPPORTED");
    }
    for source in [
        "@Pure var global: int32 = 0;",
        "@NoBlock class C { x: int32; }",
        "class C { @NoPanic x: int32; }",
        "class C { @Pure fn read() -> int32 { return 1; } }",
        "@NoAlloc extern fn foreign() -> int32;",
        "@Pure async fn later() {}",
        "@Pure fn identity<T>(x: T) -> T { return x; }",
    ] {
        reject(source, "E_EFFECT_TARGET");
    }
    reject("@NoAlloc(true) fn f() {}", "E_EFFECT_ARGUMENTS");
}

#[test]
fn hidden_effects_in_arguments_branches_and_cycles_are_not_proofs() {
    for source in [
        r#"@NoAlloc fn f() { let text = "bytes"; }"#,
        "@NoBlock fn f() { if (false) { Time.SleepMs(1); } }",
        "@NoBlock fn f() { while (false) {} }",
        "@Pure fn f() { var n = 0; if (true) { n += 1; } else { Io.Println(n); } }",
        "var x: int32 = 0; @Pure fn f() { x = 1; }",
        "var x: int32 = 0; @Deterministic fn f() -> int32 { return x; }",
        "fn take(x: int64) {} @Deterministic fn f() { take(Time.NowMs()); }",
        "@Deterministic fn f(n: float64) -> float64 { return n; }",
        "@NoPanic fn f(x: int32) -> int32 { return 1 / x; }",
        "@NoPanic fn f(x: int32) { var y = x; y %= x; }",
        "@NoPanic fn f() { g(); } fn g() { f(); }",
        "extern fn foreign(); @Pure fn f() { foreign(); }",
    ] {
        reject(source, "E_EFFECT_UNPROVEN");
    }
}

#[test]
fn the_cache_does_not_transfer_proofs_between_effects() {
    let text = "@Pure @NoPanic fn f(x: int32) -> int32 { return 10 / x; }";
    let d = reject(text, "E_EFFECT_UNPROVEN");
    assert!(d.message.contains("@NoPanic"));
    assert_eq!(
        d.span.unwrap().start as usize,
        text.find("@NoPanic").unwrap()
    );
}

#[test]
fn call_depth_is_checked_even_for_previously_proven_subtrees() {
    let mut source = String::from("@Pure fn leaf() {}");
    for i in 1..=64 {
        let callee = if i == 1 {
            "leaf".into()
        } else {
            format!("f{}", i - 1)
        };
        source.push_str(&format!("\n@Pure fn f{i}() {{ {callee}(); }}"));
    }
    let d = reject(&source, "E_EFFECT_UNPROVEN");
    assert!(d.message.contains("64 functions"), "{d:?}");
}

#[test]
fn no_panic_uses_proven_integer_divisors_and_rejects_unordered_floats() {
    let source = r#"
        @NoPanic fn divide(n: int32) -> int32 {
            var m = n;
            m /= 1 + 2;
            m %= 5;
            return m + n / 3 + n % 4;
        }
        @NoPanic fn equal(x: float64, y: float64) -> bool { return x == y; }
        fn main() { Io.Println(divide(8)); }
    "#;
    build_sources("main.wang", &[("main.wang".into(), source.into())])
        .expect("known-safe integer divisors");
    for expression in ["n / (2 - 2)", "n % k", "n / (-1)"] {
        let source =
            format!("@NoPanic fn f(n: int32, k: int32) -> int32 {{ return {expression}; }}");
        let error = reject(&source, "E_EFFECT_UNPROVEN");
        assert!(error.message.contains("division or remainder"), "{error:?}");
    }
    for expression in ["a < b", "a <= b", "a > b", "a >= b", "a < 1.0", "1.0 < b"] {
        let source =
            format!("@NoPanic fn f(a: float64, b: float64) -> bool {{ return {expression}; }}");
        let error = reject(&source, "E_EFFECT_UNPROVEN");
        assert!(error.message.contains("NaN"), "{error:?}");
    }
}

#[test]
fn generic_class_registration_cannot_drop_a_member_effect_contract() {
    let source = r#"
        fn clock() -> int64 { return Time.NowMs(); }
        class Hidden<T> {
            @Deterministic readonly payload: T;
            @Deterministic fn sample() -> T { return clock(); }
            @MainThread fn other() -> T { return clock(); }
        }
    "#;
    let errors = build_sources("main.wang", &[
        ("main.wang".into(), "import \"hidden.wang\"; fn main() {}".into()),
        ("hidden.wang".into(), source.into()),
    ]).unwrap_err();
    assert_eq!(errors.len(), 3, "{errors:?}");
    for (pos, expected) in source.match_indices('@')
        .map(|(pos, _)| pos)
        .zip(["E_EFFECT_TARGET", "E_EFFECT_TARGET", "E_EFFECT_UNSUPPORTED"])
    {
        let error = errors.iter().find(|d| d.span.is_some_and(|s| s.start as usize == pos)).unwrap();
        assert_eq!(error.code.as_deref(), Some(expected));
        assert!(error.file.as_ref().unwrap().path.ends_with("hidden.wang"));
        if expected == "E_EFFECT_TARGET" {
            assert_eq!(error.message, "@Deterministic: requires an ordinary synchronous non-generic function");
        }
    }
    reject("class Hidden<T> { @Pure readonly payload:T; }", "E_EFFECT_TARGET");
    reject("class Hidden<T> { @NoPanic fn get() -> T { return self.payload; } readonly payload:T; }",
        "E_EFFECT_TARGET");
    build_sources("main.wang", &[("main.wang".into(), "class Hidden<T> { @Metadata readonly payload:T; }".into())])
        .expect("ordinary metadata is not an effect promise");
}

#[test]
fn deterministic_direct_proof_still_follows_qualified_ambient_leaves() {
    let main = r#"
        import "helper.wang" as h;
        fn read() -> int64 { return 7; }
        @Deterministic fn replay() -> int64 { return h.Read(); }
        fn main() {}
    "#;
    for leaf in ["Time.NowMs()", "Random.Int(1, 8)"] {
        let helper = format!("pub fn Read() -> int64 {{ return read(); }} fn read() -> int64 {{ return {leaf}; }}");
        let errors = build_sources("main.wang", &[
            ("main.wang".into(), main.into()),
            ("helper.wang".into(), helper),
        ]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        let d = &errors[0];
        assert_eq!(d.code.as_deref(), Some("E_EFFECT_UNPROVEN"));
        assert_eq!(d.span.unwrap().start as usize, main.find("@Deterministic").unwrap());
        for name in ["replay", "Read", "read", leaf.split('(').next().unwrap()] {
            assert!(d.message.contains(name), "{d:?}");
        }
    }
}

#[test]
fn deterministic_kernel_is_allowed_inside_a_cancellable_task() {
    let body = r#"
        @Deterministic fn step(n: int64) -> int64 {
            var result = n;
            for i in 0..4 { result = result * 13 + 7; }
            return result;
        }
        fn worker(n: int64, out: Channel<int64>) { out.Send(step(n)); }
        fn main() {
            let out: Channel<int64> = Channel.Buffered(1);
            let handle = Task.LaunchFallible(worker, 9, out);
            handle.Join();
        }
    "#;
    build_sources("main.wang", &[("main.wang".into(), body.into())])
        .expect("external cancellation does not invalidate a determinism proof for completed results");
}

#[test]
fn noalloc_still_rejects_transitive_simd_memory_ops() {
    for operation in [
        r#"Simd.LoadFloat32(b"0000000000000000", 0);"#,
        r#"Simd.StoreFloat32(b"0000000000000000", 0, input);"#,
    ] {
        let source = format!(
            "fn with_buffer(input: float32x4) -> float32x4 {{ {operation} return input; }}\n\
             @NoAlloc fn pipeline(input: float32x4) -> float32x4 {{ return with_buffer(input); }}"
        );
        let error = reject(&source, "E_EFFECT_UNPROVEN");
        assert!(error.message.contains("pipeline -> m0::with_buffer"), "{error:?}");
        assert!(error.message.contains("aggregate construction"), "{error:?}");
    }
}

#[test]
fn float32x4_noalloc_does_not_establish_determinism() {
    let source = r#"
        @NoAlloc @Deterministic
        fn doubled(input: float32x4) -> float32x4 {
            return Simd.AddFloat32(input, input);
        }
    "#;
    let error = reject(source, "E_EFFECT_UNPROVEN");
    assert!(error.message.contains("@Deterministic"), "{error:?}");
    assert!(error.message.contains("float32x4"), "{error:?}");
}

#[test]
fn no_panic_float_divrem_does_not_skip_operand_or_callee_effects() {
    let source = r#"
        fn observe(value: float32) -> float32 {
            Io.Println(value);
            return value;
        }
        @NoPanic fn ratio(a: float32, b: float32) -> float32 {
            return a / observe(b);
        }
    "#;
    let error = reject(source, "E_EFFECT_UNPROVEN");
    assert!(error.message.contains("ratio -> m0::observe"), "{error:?}");
    assert!(error.message.contains("Io.Println"), "{error:?}");
}

#[test]
fn no_panic_float_divrem_does_not_widen_other_numeric_proofs() {
    for (source, reason) in [
        (
            "@NoPanic fn f(a: int64, b: int64) -> int64 { var n = a; n /= b; return n; }",
            "division or remainder",
        ),
        (
            "@NoPanic fn f(a: int64) -> int64 { var n = a; n %= 1 - 1; return n; }",
            "division or remainder",
        ),
        (
            "@NoPanic fn f(a: float32, b: float32) -> bool { return (a / b) < 0.0; }",
            "ordered floating comparison may fail on NaN",
        ),
        (
            "@NoPanic fn f(a: float32, b: float64) -> float64 { return (a as float64) / b; }",
            "unverified index, range, match or cast",
        ),
        (
            "@NoPanic fn f(a: any, b: float64) -> float64 { return b / b; }",
            "type `any` is outside the verified subset",
        ),
    ] {
        let error = reject(source, "E_EFFECT_UNPROVEN");
        assert!(error.message.contains(reason), "{error:?}");
    }
}

#[test]
fn deterministic_int_record_follows_the_checked_module_and_all_signed_results() {
    let entry = r#"
        import "tile.wang" as tiles;
        class Draw { x: int32; }
        @Deterministic fn choose(seed: int32) -> tiles.Draw {
            let sample = tiles.build_tile(seed as int64);
            return sample;
        }
        @Deterministic fn position(seed: int32) -> int64 {
            return choose(seed).x as int64;
        }
        fn main() {}
    "#;
    let helper = r#"
        pub struct Draw { x: int32; y: int32; z: int32; id: int32; }
        pub fn build_tile(seed: int64) -> Draw {
            return new Draw { id: 1, z: 0, x: seed as int32, y: -7 };
        }
    "#;
    build_sources("main.wang", &[
        ("main.wang".into(), entry.into()),
        ("tile.wang".into(), helper.into()),
    ]).expect("checked imported int32 value, not the local class with the same name");
}

#[test]
fn deterministic_int_record_checks_unread_fields_cast_inputs_and_producers() {
    for (body, cause) in [
        (
            "let p = new Pair { x: 1, y: Time.NowMs() as int32 }; return p.x;",
            "Time.NowMs",
        ),
        ("return source().x;", "Io.Println"),
        ("return tick() as int32;", "Time.NowMs"),
        ("return hidden;", "global access"),
    ] {
        let source = format!(r#"
            struct Pair {{ x: int32; y: int32; }}
            var hidden: int32 = 3;
            fn source() -> Pair {{ Io.Println(0); return new Pair {{ x: 1, y: 2 }}; }}
            fn tick() -> int64 {{ return Time.NowMs(); }}
            @Deterministic fn choose() -> int32 {{ {body} }}
        "#);
        let error = reject(&source, "E_EFFECT_UNPROVEN");
        assert!(error.message.contains(cause), "{source}: {error:?}");
        assert_eq!(error.span.unwrap().start as usize, source.find("@Deterministic").unwrap());
    }
}

#[test]
fn deterministic_int_record_keeps_references_nested_values_and_parameters_out() {
    for source in [
        "class P { x: int32; } @Deterministic fn f() -> P { return new P { x: 1 }; }",
        "struct P { x: float32; } @Deterministic fn f() -> P { return new P { x: 1.0 }; }",
        "struct P { x: uint32; } @Deterministic fn f() -> P { return new P { x: 1 }; }",
        "struct P { x: int32; } struct N { p: P; } @Deterministic fn f() -> N { return new N { p: new P { x: 1 } }; }",
        "struct P { x: int32; } @Deterministic fn f(p: P) -> int32 { return p.x; }",
    ] {
        reject(source, "E_EFFECT_UNPROVEN");
    }
    let entry = r#"
        import "alias.wang" as other;
        struct Draw { x: int32; }
        @Deterministic fn choose() -> int32 { return other.sample().x; }
        fn main() {}
    "#;
    let helper = "pub class Draw { x: int32; } pub fn sample() -> Draw { return new Draw { x: 9 }; }";
    let errors = build_sources("main.wang", &[
        ("main.wang".into(), entry.into()),
        ("alias.wang".into(), helper.into()),
    ]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some("E_EFFECT_UNPROVEN"));
    assert!(errors[0].message.contains("unverified record field owner"), "{errors:?}");

    // Field writes fail in the ordinary checker before an effect is proved.
    let write = r#"
        struct P { n: int32; }
        @Deterministic fn change() { var v = new P { n: 1 }; v.n = 4; }
        fn main() {}
    "#;
    let errors = build_sources("main.wang", &[("main.wang".into(), write.into())]).unwrap_err();
    assert!(errors.iter().any(|d| d.message.contains("readonly")), "{errors:?}");
}

#[test]
fn deterministic_int_record_does_not_expand_casts_or_other_effects() {
    for source in [
        "@Deterministic fn f(x: bool) -> int32 { return x as int32; }",
        "@Deterministic fn f(x: int16) -> int32 { return x as int32; }",
        "@Deterministic fn f(x: uint32) -> int64 { return x as int64; }",
        "@Deterministic fn f(x: int32) -> float64 { return x as float64; }",
        "@Deterministic fn f(x: int32) -> int64 { return x as int16; }",
        "@Deterministic fn f(x: int32) -> int64 { return (x as int16) as int64; }",
    ] {
        reject(source, "E_EFFECT_UNPROVEN");
    }
    for effect in ["NoAlloc", "Pure", "NoPanic", "NoBlock"] {
        let cast = format!("@{effect} fn f(n: int32) -> int64 {{ return n as int64; }}");
        reject(&cast, "E_EFFECT_UNPROVEN");
        let record = format!(
            "struct P {{ n: int32; }} @{effect} fn f() -> P {{ return new P {{ n: 1 }}; }}"
        );
        reject(&record, "E_EFFECT_UNPROVEN");
    }
}
