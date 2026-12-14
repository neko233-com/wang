use wang_core::ir::float_remainder;

#[test]
fn float64_remainder_uses_exact_truncation_and_preserves_zero_sign() {
    let smallest = f64::from_bits(1);
    let three_quanta = f64::from_bits(3);
    let seven_quanta = f64::from_bits(7);
    let negative = 1u64 << 63;
    let examples = [
        (-5.5, -2.0, (-1.5f64).to_bits()),
        (-6.0, 3.0, negative),
        (-0.0, f64::INFINITY, negative),
        (0.0, f64::NEG_INFINITY, 0),
        (-1.5, f64::INFINITY, (-1.5f64).to_bits()),
        (f64::MAX, smallest, 0),
        (-f64::MAX, smallest, negative),
        (seven_quanta, three_quanta, 1),
        (1.0, three_quanta, 1),
        (-1.0, three_quanta, negative | 1),
    ];
    for (left, right, expected) in examples {
        assert_eq!(float_remainder(left, right).to_bits(), expected, "{left:e} % {right:e}");
    }
}

#[test]
fn float64_invalid_remainders_are_positive_quiet_nan() {
    let negative_nan = f64::from_bits(0xfff8_0000_0000_1001);
    for (left, right) in [
        (1.0, 0.0),
        (1.0, -0.0),
        (f64::INFINITY, 2.0),
        (f64::NEG_INFINITY, 2.0),
        (negative_nan, 3.0),
        (3.0, negative_nan),
    ] {
        assert_eq!(float_remainder(left, right).to_bits(), 0x7ff8_0000_0000_0000);
    }
}

#[test]
fn float32_remainder_survives_the_binary64_carrier_and_width_boundary() {
    let tiny = f32::from_bits(1);
    let divisor = f32::from_bits(3);
    let single = |left: f32, right: f32| float_remainder(left.into(), right.into()) as f32;
    // 2^149 is two minimum float32 subnormals modulo three.
    assert_eq!(single(1.0, divisor).to_bits(), tiny.to_bits() * 2);
    assert_eq!(single(f32::from_bits(7), divisor).to_bits(), 1);
    assert_eq!(single(-9.0, 3.0).to_bits(), 0x8000_0000);
    assert_eq!(single(1.0, 0.0).to_bits(), 0x7fc0_0000);
}
