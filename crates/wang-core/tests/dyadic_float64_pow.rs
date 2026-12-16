use wang_core::{driver::build_sources, ir::DyadicFloat64Pow, BufferHost, Vm};

#[test]
fn ordinary_pow_reciprocal_overflow_preserves_subnormal_class_and_sign() {
    let source = include_str!("../../../tests/fixtures/checked-dynamic-float64-pow.wang");
    let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    vm.run_function(0, "check_reciprocal_overflow", vec![]).unwrap();
    assert!(vm.host().take_out().is_empty());
}

#[test]
fn exact_dyadic_pow_words_cover_both_signs_and_each_binary64_boundary() {
    // Independent words: 4^-537 is 2^-1074, the minimum positive subnormal.
    let words = [
        (4.0, -536.0, 4),
        (4.0, -537.0, 1),
        (-4.0, -537.0, 0x8000_0000_0000_0001),
        (-2.0, -1075.0, 0x8000_0000_0000_0000), // rounds halfway to even
        (2.0, -1075.0, 0),
        (-2.0, -1076.0, 0),
        (2.0, -1023.0, 0x0008_0000_0000_0000), // top subnormal exponent
        (2.0, -1022.0, 0x0010_0000_0000_0000), // first normal
        (2.0, 1023.0, 0x7fe0_0000_0000_0000),  // last power of two before overflow
        (2.0, 1024.0, 0x7ff0_0000_0000_0000),
        (-2.0, 1025.0, 0xfff0_0000_0000_0000),
        (-2.0, -0.0, 0x3ff0_0000_0000_0000),
        (-0.5, -2048.0, 0x7ff0_0000_0000_0000),
        (-0.5, 2048.0, 0),
        (f64::MIN_POSITIVE, 1.0, 0x0010_0000_0000_0000),
        (f64::from_bits(0x7fe0_0000_0000_0000), 2.0, 0x7ff0_0000_0000_0000),
    ];
    for (base, power, bits) in words {
        assert_eq!(
            DyadicFloat64Pow::evaluate(base, power).map(f64::to_bits),
            Some(bits),
            "{base:?}^{power:?}"
        );
    }
}

#[test]
fn exact_dyadic_pow_leaves_all_out_of_domain_pairs_to_existing_backends() {
    for base in [
        0.0,
        -0.0,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::from_bits(0x3ff0_0000_0000_0001),
        3.0,
        -3.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert!(DyadicFloat64Pow::evaluate(base, 2.0).is_none(), "{base:?}");
    }
    for power in [
        0.5,
        -0.5,
        f64::from_bits(1),
        f64::from_bits(2048.0_f64.to_bits() - 1),
        f64::from_bits(2048.0_f64.to_bits() + 1),
        2049.0,
        -2049.0,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert!(DyadicFloat64Pow::evaluate(2.0, power).is_none(), "{power:?}");
    }
}
