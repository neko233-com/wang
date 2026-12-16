use std::{num::NonZeroU64, sync::Arc};

use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

const PROGRAM: &str = r#"
fn int_sample() -> int32 { return Random.Int(-7, 41); }
fn closed_range() -> int32 { return Random.Int(9, 2); }
fn math_sample() -> float64 { return Math.Random(); }
fn random_sample() -> float64 { return Random.Float(); }
fn wall_clock() -> int64 { return Time.NowMs(); }
fn main() {}
"#;

fn project(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

fn seeded(seed: u64, text: Arc<CheckedProject>) -> Vm<BufferHost> {
    let mut host = BufferHost::new();
    host.now_ms = 24_680;
    let mut vm = Vm::with_random_seed(host, NonZeroU64::new(seed).unwrap());
    vm.load(text, false).unwrap();
    vm
}

fn int(vm: &mut Vm<BufferHost>, name: &str) -> i64 {
    let Value::Int(value) = vm.run_function(0, name, vec![]).unwrap() else { panic!("expected integer") };
    value
}

fn bits(vm: &mut Vm<BufferHost>, name: &str) -> u64 {
    let Value::Float(value) = vm.run_function(0, name, vec![]).unwrap() else { panic!("expected float") };
    value.to_bits()
}

#[test]
fn explicit_vm_seed_replays_shared_random_builtins_without_aliasing_even_and_odd_seeds() {
    let text = project(PROGRAM);
    let mut a = seeded(2, text.clone());
    let mut b = seeded(2, text.clone());
    let mut odd = seeded(3, text);
    for vm in [&mut a, &mut b] {
        // Clock and degenerate range are independent of the RNG stream.
        assert_eq!(int(vm, "wall_clock"), 24_680);
        assert_eq!(int(vm, "closed_range"), 9);
        assert_eq!(int(vm, "int_sample"), 11);
        assert_eq!(bits(vm, "math_sample"), 0x3fc0_0041_060c_0014);
        assert_eq!(bits(vm, "random_sample"), 0x3fcb_1ec4_ad6a_8734);
    }
    assert_eq!(int(&mut odd, "int_sample"), -4);
    assert_eq!(bits(&mut odd, "math_sample"), 0x3fc8_0061_850a_009c);
}

#[test]
fn failed_preserving_initializer_does_not_consume_seeded_random_state() {
    let old = project(PROGRAM);
    let mut vm = seeded(2, old.clone());
    let mut control = seeded(2, old.clone());
    assert_eq!(int(&mut vm, "int_sample"), 11);
    assert_eq!(int(&mut control, "int_sample"), 11);
    let bad = project(&format!(r#"
fn fail_after_draw(sample: float64) -> int64 {{
    if (sample >= 0.0) {{ Panic("candidate drew and failed"); }}
    return 0;
}}
let failed: int64 = fail_after_draw(Random.Float());
{PROGRAM}
"#));
    let errors = vm.load(bad, true).unwrap_err();
    assert!(errors[0].message.contains("candidate drew and failed"), "{errors:?}");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.reload_count, 0);

    let after_failure = bits(&mut vm, "math_sample");
    assert_eq!(after_failure, 0x3fc0_0041_060c_0014);
    assert_eq!(after_failure, bits(&mut control, "math_sample"));

    let next = project(&format!("{PROGRAM}\nfn revision() -> int32 {{ return 2; }}"));
    vm.load(next.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &next));
    assert_eq!(vm.reload_count, 1);
    let after_success = bits(&mut vm, "random_sample");
    assert_eq!(after_success, 0x3fcb_1ec4_ad6a_8734);
    assert_eq!(after_success, bits(&mut control, "random_sample"));
}
