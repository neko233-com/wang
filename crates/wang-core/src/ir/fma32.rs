//! One exact integer recipe for checked scalar binary32 fused multiply-add.
//! The VM executes it on u64. The native backend instantiates the same
//! recipe with I64 SSA words in a private, interned local function.
use crate::ast::{Expr, ExprId, ExprKind};
use crate::types::{FloatTy, Type};

/// Three original checked binary32 operands, including their source order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fma32 {
    call: ExprId,
    operands: [ExprId; 3],
}

impl Fma32 {
    pub const MODULE: &'static str = "Math";
    pub const NAME: &'static str = "Math.Fma32";

    pub fn ty() -> Type {
        Type::Float(FloatTy::F32)
    }

    pub(crate) fn new(call: ExprId, args: &[Expr; 3]) -> Self {
        Self { call, operands: args.each_ref().map(|arg| arg.id) }
    }

    pub(super) fn binds(self, source: &Expr, args: &[Expr]) -> bool {
        let Ok(args) = <&[Expr; 3]>::try_from(args) else { return false };
        matches!(source.kind, ExprKind::Call { .. })
            && source.id == self.call
            && args.each_ref().map(|arg| arg.id) == self.operands
    }

    /// Checked VM callers carry an exact binary32 value widened to f64.
    pub fn evaluate(args: [f64; 3]) -> Option<f64> {
        let (bits, valid) = fma32_recipe(&mut U64Words, args.map(f64::to_bits));
        (valid == 1).then(|| f64::from_bits(bits))
    }
}

/// Internal scalar integer vocabulary, also used to emit the one native helper.
/// Comparison words are exactly 0 or 1. Arithmetic wraps modulo 2^64;
/// shifts below receive 0..63 and clz(0) is 64.
#[doc(hidden)]
pub trait Fma32Words {
    type Word: Copy;

    fn word(&mut self, value: u64) -> Self::Word;
    fn add(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn sub(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn mul(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn and(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn or(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn xor(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn shl(&mut self, a: Self::Word, n: Self::Word) -> Self::Word;
    fn shr(&mut self, a: Self::Word, n: Self::Word) -> Self::Word;
    fn clz(&mut self, a: Self::Word) -> Self::Word;
    fn eq(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn lt(&mut self, a: Self::Word, b: Self::Word) -> Self::Word;
    fn choose(&mut self, flag: Self::Word, yes: Self::Word, no: Self::Word) -> Self::Word;
}

struct U64Words;

impl Fma32Words for U64Words {
    type Word = u64;

    fn word(&mut self, n: u64) -> u64 { n }
    fn add(&mut self, a: u64, b: u64) -> u64 { a.wrapping_add(b) }
    fn sub(&mut self, a: u64, b: u64) -> u64 { a.wrapping_sub(b) }
    fn mul(&mut self, a: u64, b: u64) -> u64 { a.wrapping_mul(b) }
    fn and(&mut self, a: u64, b: u64) -> u64 { a & b }
    fn or(&mut self, a: u64, b: u64) -> u64 { a | b }
    fn xor(&mut self, a: u64, b: u64) -> u64 { a ^ b }
    fn shl(&mut self, a: u64, n: u64) -> u64 { a << n }
    fn shr(&mut self, a: u64, n: u64) -> u64 { a >> n }
    fn clz(&mut self, a: u64) -> u64 { u64::from(a.leading_zeros()) }
    fn eq(&mut self, a: u64, b: u64) -> u64 { u64::from(a == b) }
    fn lt(&mut self, a: u64, b: u64) -> u64 { u64::from(a < b) }
    fn choose(&mut self, flag: u64, yes: u64, no: u64) -> u64 { if flag != 0 { yes } else { no } }
}

/// Evaluate all primitive operands before the enclosing primitive; this keeps
/// the recipe readable while allowing the SSA emitter to borrow its builder.
macro_rules! w {
    ($o:ident, $f:ident ($($a:tt),+ $(,)?)) => {{
        // Each repetition must yield a distinct temporary, not borrow $o
        // while computing the argument to a second mutable method call.
        w_call!($o, $f; $($a),+)
    }};
    ($o:ident, ($f:ident ($($a:tt),+ $(,)?))) => { w!($o, $f($($a),+)) };
    ($o:ident, ($e:expr)) => { $e };
    ($o:ident, $n:literal) => { $o.word($n) };
    ($o:ident, $v:ident) => { $v };
}

macro_rules! w_call {
    ($o:ident, $f:ident; $a:tt) => {{
        let a = w!($o, $a);
        $o.$f(a)
    }};
    ($o:ident, $f:ident; $a:tt, $b:tt) => {{
        let a = w!($o, $a);
        let b = w!($o, $b);
        $o.$f(a, b)
    }};
    ($o:ident, $f:ident; $a:tt, $b:tt, $c:tt) => {{
        let a = w!($o, $a);
        let b = w!($o, $b);
        let c = w!($o, $c);
        $o.$f(a, b, c)
    }};
}

const WORDS: usize = 9;
const FRACTION64: u64 = 0x000f_ffff_ffff_ffff;
const LEADING64: u64 = 1 << 52;
const FRACTION32: u64 = (1 << 23) - 1;
const INFINITY32: u64 = 0x7f80_0000;
const QUIET32: u64 = 0x7fc0_0000;

struct Part<W> {
    significand: W,
    offset: W, // finite value = significand * 2^(offset - 149)
    sign: W,
    zero: W,
    inf: W,
    nan: W,
    valid: W,
}

fn decode<O: Fma32Words>(o: &mut O, bits: O::Word) -> Part<O::Word> {
    let sign = w!(o, shr(bits, 63));
    let fraction = w!(o, and(bits, (o.word(FRACTION64))));
    let field = w!(o, and((shr(bits, 52)), 2047));
    let special = w!(o, eq(field, 2047));
    let zero_fraction = w!(o, eq(fraction, 0));
    let zero = w!(o, and((eq(field, 0)), zero_fraction));
    let inf = w!(o, and(special, zero_fraction));
    let nan = w!(o, and(special, (xor(zero_fraction, 1))));

    // Binary32 nonzero finite magnitudes have a binary64 exponent field
    // in [874, 1150]. Below 897 they were subnormal in binary32.
    let in_range = w!(o, and((xor((lt(field, 874)), 1)), (lt(field, 1151))));
    let safe_field = w!(o, choose(in_range, field, 874));
    let subnormal = w!(o, lt(safe_field, 897));
    let distance = w!(o, choose(subnormal, (sub(926, safe_field)), 29)); // 29..52
    let full = w!(o, or(fraction, (o.word(LEADING64))));
    let significand = w!(o, shr(full, distance));
    let exact = w!(o, eq((shl(significand, distance)), full));
    let valid = w!(o, or((or(zero, special)), (and(in_range, exact))));
    let offset = w!(o, choose(subnormal, 0, (sub(safe_field, 897))));
    let significand = w!(o, choose(in_range, significand, 0));
    Part { significand, offset, sign, zero, inf, nan, valid }
}

/// Place a ≤48-bit coefficient at its exact position in units of 2^-298.
fn place<O: Fma32Words>(o: &mut O, coefficient: O::Word, position: O::Word) -> [O::Word; WORDS] {
    let word = w!(o, shr(position, 6));
    let next = w!(o, add(word, 1));
    let shift = w!(o, and(position, 63));
    let low = w!(o, shl(coefficient, shift));
    let high = w!(o, choose((eq(shift, 0)), 0, (shr(coefficient, (and((sub(64, shift)), 63))))));
    std::array::from_fn(|i| {
        let ordinal = o.word(i as u64);
        w!(o, choose((eq(ordinal, word)), low, (choose((eq(ordinal, next)), high, 0))))
    })
}

fn magnitude_less<O: Fma32Words>(o: &mut O, a: &[O::Word; WORDS], b: &[O::Word; WORDS]) -> O::Word {
    let mut lower = o.word(0);
    // A differing more-significant word replaces the earlier decision.
    for i in 0..WORDS {
        lower = w!(o, choose((eq((a[i]), (b[i]))), lower, (lt((a[i]), (b[i])))));
    }
    lower
}

fn combine<O: Fma32Words>(
    o: &mut O,
    product: &[O::Word; WORDS],
    addend: &[O::Word; WORDS],
    opposite: O::Word,
    product_lower: O::Word,
) -> [O::Word; WORDS] {
    // For subtraction choose the larger magnitude and add the complement of
    // the smaller plus one. For same signs add the two ordinary magnitudes.
    let negate = w!(o, sub(0, opposite));
    let mut carry = opposite;
    std::array::from_fn(|i| {
        let a = w!(o, choose(product_lower, (addend[i]), (product[i])));
        let b = w!(o, xor((choose(product_lower, (product[i]), (addend[i]))), negate));
        let sum = w!(o, add(a, b));
        let with_carry = w!(o, add(sum, carry));
        carry = w!(o, or((lt(sum, a)), (lt(with_carry, sum))));
        with_carry
    })
}

fn at_word<O: Fma32Words>(o: &mut O, words: &[O::Word; WORDS], index: O::Word) -> O::Word {
    let mut word = o.word(0);
    for (i, lane) in words.iter().copied().enumerate() {
        let ordinal = o.word(i as u64);
        word = w!(o, choose((eq(index, ordinal)), lane, word));
    }
    word
}

fn rounded_magnitude<O: Fma32Words>(o: &mut O, words: &[O::Word; WORDS]) -> (O::Word, O::Word) {
    let mut length = o.word(0);
    for (i, word) in words.iter().copied().enumerate() {
        let top = o.word((i as u64 + 1) * 64);
        length = w!(o, choose((eq(word, 0)), length, (sub(top, (clz(word))))));
    }
    // Minimum normal = 2^-126, or bit 172 relative to 2^-298.
    // Keep 24 bits in a normal; for a subnormal round at 2^-149.
    let normal = w!(o, xor((lt(length, 173)), 1));
    let distance = w!(o, choose(normal, (sub(length, 24)), 149));
    let index = w!(o, shr(distance, 6));
    let shift = w!(o, and(distance, 63));
    let lo = at_word(o, words, index);
    let next = w!(o, add(index, 1));
    let hi = at_word(o, words, next);
    let carry_bits = w!(o, choose((eq(shift, 0)), 0, (shl(hi, (and((sub(64, shift)), 63))))));
    let kept = w!(o, or((shr(lo, shift)), carry_bits));

    let guard_pos = w!(o, sub(distance, 1));
    let guard_index = w!(o, shr(guard_pos, 6));
    let guard_offset = w!(o, and(guard_pos, 63));
    let guard_word = at_word(o, words, guard_index);
    let guard = w!(o, and((shr(guard_word, guard_offset)), 1));
    let below_guard = w!(o, sub((shl(1, guard_offset)), 1));
    let mut sticky = w!(o, xor((eq((and(guard_word, below_guard)), 0)), 1));
    for (i, word) in words.iter().copied().enumerate() {
        let ordinal = o.word(i as u64);
        sticky = w!(o, or(sticky, (and((lt(ordinal, guard_index)), (xor((eq(word, 0)), 1))))));
    }
    let increment = w!(o, and(guard, (or(sticky, (and(kept, 1))))));
    let rounded = w!(o, add(kept, increment));
    // A rounded subnormal can naturally become the minimum normal word.
    // For a normal, a 25th bit carries into the exponent (or infinity).
    let field = w!(o, sub((choose(normal, length, 173)), 172));
    let field = w!(o, add(field, (shr(rounded, 24))));
    let normal_bits = w!(o, or((shl(field, 23)), (and(rounded, (o.word(FRACTION32))))));
    let normal_bits = w!(o, choose((lt(field, 255)), normal_bits, (o.word(INFINITY32))));
    (w!(o, choose(normal, normal_bits, rounded)), w!(o, eq(length, 0)))
}

/// Widen an exact binary32 encoding, including zeros and subnormals, using
/// only integers. All non-finite outputs are already canonical here.
fn widen<O: Fma32Words>(o: &mut O, bits: O::Word) -> O::Word {
    let sign = w!(o, shl((shr(bits, 31)), 63));
    let field = w!(o, and((shr(bits, 23)), 255));
    let fraction = w!(o, and(bits, (o.word(FRACTION32))));
    let zero = w!(o, eq(fraction, 0));
    let nonzero = w!(o, choose(zero, 1, fraction));
    let top = w!(o, sub(63, (clz(nonzero)))); // at most 22
    let tiny_field = w!(o, shl((add(top, 874)), 52));
    let tiny_fraction = w!(o, and((shl(nonzero, (sub(52, top)))), (o.word(FRACTION64))));
    let tiny = w!(o, choose(zero, 0, (or(tiny_field, tiny_fraction))));
    let normal = w!(o, or((shl((add(field, 896)), 52)), (shl(fraction, 29))));
    let finite = w!(o, choose((eq(field, 0)), tiny, normal));
    let infinity = o.word(0x7ff0_0000_0000_0000);
    let quiet = o.word(0x7ff8_0000_0000_0000);
    let magnitude = w!(o, choose((eq(field, 255)), (choose(zero, infinity, quiet)), finite));
    w!(o, or(sign, magnitude))
}

/// Private bit recipe for the two backends. The second word is the proven
/// input-carrier validity, not a public Result tag.
#[doc(hidden)]
pub fn fma32_recipe<O: Fma32Words>(o: &mut O, [a, b, c]: [O::Word; 3]) -> (O::Word, O::Word) {
    let a = decode(o, a);
    let b = decode(o, b);
    let c = decode(o, c);
    let valid = w!(o, and((and((a.valid), (b.valid))), (c.valid)));
    let sign_ab = w!(o, xor((a.sign), (b.sign)));
    let opposite = w!(o, xor(sign_ab, (c.sign)));
    let product_inf = w!(o, or((a.inf), (b.inf)));
    let invalid_product = w!(o, or((and((a.zero), (b.inf))), (and((a.inf), (b.zero)))));
    let invalid_inf_sum = w!(o, and((and(product_inf, (c.inf))), opposite));
    let nan = w!(o, or((or((or((a.nan), (b.nan))), (c.nan))), (or(invalid_product, invalid_inf_sum))));
    let any_inf = w!(o, or(product_inf, (c.inf)));
    let inf_sign = w!(o, choose(product_inf, sign_ab, (c.sign)));

    let coefficient = w!(o, mul((a.significand), (b.significand)));
    let product_pos = w!(o, add((a.offset), (b.offset)));
    let addend_pos = w!(o, add((c.offset), 149));
    let product = place(o, coefficient, product_pos);
    let addend = place(o, c.significand, addend_pos);
    let product_lower = magnitude_less(o, &product, &addend);
    let exact = combine(o, &product, &addend, opposite, product_lower);
    let (magnitude, exact_zero) = rounded_magnitude(o, &exact);
    // Exact cancellation is +0. Two negative zeros are the only -0 exact
    // sum; a nonzero exact result that rounds to zero keeps its own sign.
    let sign = w!(o, choose((and(opposite, product_lower)), (c.sign), sign_ab));
    let sign = w!(o, choose(exact_zero, (and(sign_ab, (c.sign))), sign));
    let finite = w!(o, or((shl(sign, 31)), magnitude));
    let infinite = w!(o, or((shl(inf_sign, 31)), (o.word(INFINITY32))));
    let bits = w!(o, choose(nan, (o.word(QUIET32)), (choose(any_inf, infinite, finite))));
    (widen(o, bits), valid)
}
