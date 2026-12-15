use std::{path::PathBuf, sync::Arc};
use wang_core::{
    ast::{Expr, ExprKind, Stmt},
    checker::Res,
    driver::{build_script, build_sources},
    ir::{Call, CallTarget, Fma32},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    types::{FloatTy, Type},
    CheckedProject, Diagnostic,
};

fn words(input: [u32; 3]) -> [f64; 3] {
    input.map(|bits| f64::from(f32::from_bits(bits)))
}

const ONE: u32 = 0x3f80_0000;
const HALF: u32 = 0x3f00_0000;
const ONE_AND_HALF: u32 = 0x3fc0_0000;
const TWO: u32 = 0x4000_0000;
const MAX: u32 = 0x7f7f_ffff;
const INF: u32 = 0x7f80_0000;
const QUIET: u32 = 0x7fc0_0000;
const SIGN: u32 = 0x8000_0000;

#[test]
fn binary32_rounds_the_exact_sum_once() {
    // Exact -2^-46; separated rounding loses the error before the add.
    // The next three exact products are midpoints; a far-away addend tips them.
    // The last pair straddles the nearest-even overflow boundary.
    for (input, expected) in [
        ([ONE + 1, ONE - 2, SIGN | ONE], 0xa880_0000),
        ([ONE + 1, ONE_AND_HALF, 0x8d80_0000], ONE_AND_HALF + 1),
        ([ONE + 3, ONE_AND_HALF, 0x0d80_0000], ONE_AND_HALF + 5),
        ([SIGN | (ONE + 1), ONE_AND_HALF, 0x0d80_0000], SIGN | (ONE_AND_HALF + 1)),
        ([MAX, TWO, SIGN | MAX], MAX),
        ([MAX, ONE, 0x72ff_ffff], MAX),
        ([MAX, ONE, 0x7300_0000], INF),
        ([1, HALF, 0], 0),
        ([SIGN | 1, HALF, 0], SIGN),
        ([3, HALF, 0], 2),
        ([1, HALF, 0x007f_ffff], 0x0080_0000),
        ([1, HALF, 0x007f_fffe], 0x007f_fffe),
    ] {
        let value = Fma32::evaluate(words(input)).expect("exact widened inputs");
        assert_eq!(value.to_bits(), f64::from(f32::from_bits(expected)).to_bits(), "{input:08x?}");
    }
}

#[test]
fn zero_and_nonfinite_cases_are_total_and_have_fixed_words() {
    for (input, expected) in [
        ([ONE, ONE, SIGN | ONE], 0),
        ([SIGN, HALF, SIGN], SIGN),
        ([SIGN, HALF, 0], 0),
        ([0, INF, ONE], QUIET),
        ([INF, ONE, SIGN | INF], QUIET),
        ([0xffc0_0055, ONE, SIGN | INF], QUIET),
        ([INF, ONE, INF], INF),
        ([SIGN | INF, ONE, SIGN | INF], SIGN | INF),
        ([ONE, HALF, SIGN | INF], SIGN | INF),
        ([SIGN | MAX, TWO, 0], SIGN | INF),
    ] {
        let value = Fma32::evaluate(words(input)).expect("exact widened inputs");
        let expected = if expected == QUIET {
            0x7ff8_0000_0000_0000 // no host NaN conversion in the oracle
        } else {
            f64::from(f32::from_bits(expected)).to_bits()
        };
        assert_eq!(value.to_bits(), expected, "{input:08x?}");
    }
    // An internal checked-carrier mismatch, not a user program or runtime test.
    assert!(Fma32::evaluate([1.0 + f64::EPSILON, 1.0, 0.0]).is_none());
}

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn returned<'p>(project: &'p CheckedProject, name: &str) -> &'p Expr {
    let [Stmt::Return { value: Some(expr), .. }] =
        project.functions[&format!("m0::{name}")].body.as_ref().unwrap().stmts.as_slice()
    else {
        panic!("expected a single returned expression");
    };
    expr
}

#[test]
fn descriptor_preserves_binary32_inputs_and_all_three_eager_operands() {
    let project = checked(
        "fn sample(a: float32, b: float32) -> float64 { return Math.Fma32(a, b, 0.5); }",
    ).unwrap();
    let expr = returned(&project, "sample");
    let res = &project.resolutions[expr.id as usize];
    assert!(matches!(res, Res::Fma32 { .. }));
    assert_eq!(project.types[expr.id as usize], Type::Float(FloatTy::F64));
    let call = Call::lower(expr, res).unwrap();
    assert!(matches!(call.target, CallTarget::Fma32));
    let ids: Vec<_> = call.operands().map(|a| a.id).collect();
    assert_eq!(ids, call.arguments().iter().map(|a| a.id).collect::<Vec<_>>());
    assert_eq!(ids.len(), 3);
    for id in ids {
        assert_eq!(project.types[id as usize], Type::Float(FloatTy::F32));
    }

    let mut changed = expr.clone();
    let ExprKind::Call { args, .. } = &mut changed.kind else { panic!("expected call") };
    args.swap(0, 1);
    assert!(Call::lower(&changed, res).is_none());
}

#[test]
fn checked_arity_width_and_math_capability_remain_required() {
    for (source, message) in [
        ("fn f(a: float32) { Math.Fma32(a, a); }", "expects 3 argument(s)"),
        ("fn f(a: float64, b: float32) { Math.Fma32(a, b, b); }", "expected a concrete float32"),
        ("fn f<T>(a: T, b: float32) { Math.Fma32(a, b, b); }", "concrete binary32 body"),
    ] {
        let diagnostic = checked(source).expect_err("must reject statically");
        assert!(diagnostic.iter().any(|d| d.message.contains(message)), "{diagnostic:?}");
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("fma-policy", "main.wang");
    manifest.modules.allow = vec!["Math".into()];
    manifest.modules.deny = vec!["Math".into()];
    let project = Project {
        root: root.clone(),
        entry: root.join("main.wang"),
        manifest,
        single_file: true,
    };
    let source = "fn f(a: float32) -> float32 { return Math.Fma32(a, a, a); } fn main() {}";
    let denied = build_script(&project, None, source.into(), ScriptInput::None)
        .err().expect("Fma32 must require Math");
    assert!(denied.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{denied:?}");
}
