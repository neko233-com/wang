//! FFI calling-convention model.
//!
//! Pure, platform-independent description of how each supported C ABI lays
//! out scalar arguments. The interpreter and the AOT thunk both resolve their
//! actual machine call through Rust's / Cranelift's own target ABI; this module
//! only records the slot assignment (register file vs stack, register order) so
//! it can be asserted in unit tests and mirrored in the docs.
//!
//! Supported conventions:
//! - [`Abi::Win64`] — Windows x64 (Microsoft x64 ABI).
//! - [`Abi::SysVAmd64`] — Linux x86_64 (System V AMD64 psABI).
//! - [`Abi::Aarch64`] — Android/Linux/macOS ARM64 (AAPCS64).

/// Argument register class. Integers, unsigned integers and pointers share
/// the integer class; `float64`/`float32` share the float/vector class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegClass {
    Int,
    Float,
}

/// Where a single scalar argument lands under a concrete ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Index into the integer/pointer register file (0-based).
    IntReg(usize),
    /// Index into the float/vector register file (0-based).
    FloatReg(usize),
    /// Stack argument slot (0-based, overflow order).
    Stack(usize),
}

/// Supported C calling conventions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abi {
    /// Windows x64: RCX/RDX/R8/R9 + XMM0–3, 32-byte shadow space.
    Win64,
    /// Linux x86_64 System V: RDI/RSI/RDX/RCX/R8/R9 + XMM0–7, no shadow.
    SysVAmd64,
    /// AAPCS64 (Android/Linux/macOS ARM64): X0–X7 + V0–V7, no shadow.
    Aarch64,
}

impl Abi {
    /// The convention selected for the running host at compile time.
    pub fn host() -> Abi {
        #[cfg(windows)]
        {
            Abi::Win64
        }
        #[cfg(all(unix, target_arch = "x86_64"))]
        {
            Abi::SysVAmd64
        }
        #[cfg(all(unix, target_arch = "aarch64"))]
        {
            Abi::Aarch64
        }
        #[cfg(not(any(windows, all(unix, target_arch = "x86_64"), all(unix, target_arch = "aarch64"))))]
        {
            // wasm32 / other freestanding targets have no dynamic FFI surface.
            Abi::SysVAmd64
        }
    }

    /// Number of integer/pointer argument registers.
    pub fn int_regs(self) -> usize {
        match self {
            Abi::Win64 => 4,
            Abi::SysVAmd64 => 6,
            Abi::Aarch64 => 8,
        }
    }

    /// Number of float/vector argument registers.
    pub fn float_regs(self) -> usize {
        match self {
            Abi::Win64 => 4,
            Abi::SysVAmd64 => 8,
            Abi::Aarch64 => 8,
        }
    }

    /// Integer/pointer register names, in argument order.
    pub fn int_reg_names(self) -> &'static [&'static str] {
        match self {
            Abi::Win64 => &["RCX", "RDX", "R8", "R9"],
            Abi::SysVAmd64 => &["RDI", "RSI", "RDX", "RCX", "R8", "R9"],
            Abi::Aarch64 => &["X0", "X1", "X2", "X3", "X4", "X5", "X6", "X7"],
        }
    }

    /// Float/vector register names, in argument order.
    pub fn float_reg_names(self) -> &'static [&'static str] {
        match self {
            Abi::Win64 => &["XMM0", "XMM1", "XMM2", "XMM3"],
            Abi::SysVAmd64 => &["XMM0", "XMM1", "XMM2", "XMM3", "XMM4", "XMM5", "XMM6", "XMM7"],
            Abi::Aarch64 => &["V0", "V1", "V2", "V3", "V4", "V5", "V6", "V7"],
        }
    }

    /// Shadow (home) space the caller reserves on the stack before the call,
    /// in bytes. Win64 reserves 32; SysV and AAPCS64 reserve none.
    pub fn shadow_space(self) -> usize {
        match self {
            Abi::Win64 => 32,
            Abi::SysVAmd64 | Abi::Aarch64 => 0,
        }
    }

    /// Required stack alignment at the call site, in bytes.
    pub fn stack_align(self) -> usize {
        16
    }

    /// Return-register class for an integer/pointer result.
    pub fn int_return_reg(self) -> &'static str {
        match self {
            Abi::Win64 | Abi::SysVAmd64 => "RAX",
            Abi::Aarch64 => "X0",
        }
    }

    /// Return-register for a float/vector result.
    pub fn float_return_reg(self) -> &'static str {
        match self {
            Abi::Win64 | Abi::SysVAmd64 => "XMM0",
            Abi::Aarch64 => "V0",
        }
    }

    /// Win64 shares four positional slots. SysV and AAPCS64 allocate each
    /// register class independently.
    pub fn assign(self, classes: &[RegClass]) -> Vec<Slot> {
        if self == Abi::Win64 {
            return classes.iter().enumerate().map(|(i, class)| match class {
                _ if i >= 4 => Slot::Stack(i - 4),
                RegClass::Int => Slot::IntReg(i),
                RegClass::Float => Slot::FloatReg(i),
            }).collect();
        }
        let mut int_i = 0usize;
        let mut float_i = 0usize;
        let mut stack_i = 0usize;
        let mut out = Vec::with_capacity(classes.len());
        for class in classes {
            let slot = match class {
                RegClass::Int => {
                    if int_i < self.int_regs() {
                        let slot = Slot::IntReg(int_i);
                        int_i += 1;
                        slot
                    } else {
                        let slot = Slot::Stack(stack_i);
                        stack_i += 1;
                        slot
                    }
                }
                RegClass::Float => {
                    if float_i < self.float_regs() {
                        let slot = Slot::FloatReg(float_i);
                        float_i += 1;
                        slot
                    } else {
                        let slot = Slot::Stack(stack_i);
                        stack_i += 1;
                        slot
                    }
                }
            };
            out.push(slot);
        }
        out
    }

    /// Human-readable slot name for diagnostics / table rendering.
    pub fn slot_name(self, slot: Slot) -> String {
        match slot {
            Slot::IntReg(i) => self.int_reg_names().get(i).copied().unwrap_or("?").to_string(),
            Slot::FloatReg(i) => self.float_reg_names().get(i).copied().unwrap_or("?").to_string(),
            Slot::Stack(i) => format!("stack[{}]", i),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INT: RegClass = RegClass::Int;
    const FLT: RegClass = RegClass::Float;

    fn ints(n: usize) -> Vec<RegClass> {
        (0..n).map(|_| INT).collect()
    }

    fn slots(a: Abi, classes: &[RegClass]) -> Vec<Slot> {
        a.assign(classes)
    }

    #[test]
    fn win64_int_register_then_stack() {
        let s = slots(Abi::Win64, &ints(6));
        assert_eq!(
            s,
            vec![
                Slot::IntReg(0),
                Slot::IntReg(1),
                Slot::IntReg(2),
                Slot::IntReg(3),
                Slot::Stack(0),
                Slot::Stack(1),
            ]
        );
    }

    #[test]
    fn sysv_int_register_then_stack() {
        let s = slots(Abi::SysVAmd64, &ints(8));
        assert_eq!(
            s,
            vec![
                Slot::IntReg(0),
                Slot::IntReg(1),
                Slot::IntReg(2),
                Slot::IntReg(3),
                Slot::IntReg(4),
                Slot::IntReg(5),
                Slot::Stack(0),
                Slot::Stack(1),
            ]
        );
    }

    #[test]
    fn aarch64_int_register_then_stack() {
        let s = slots(Abi::Aarch64, &ints(10));
        for (i, slot) in s.iter().enumerate() {
            let expected = if i < 8 { Slot::IntReg(i) } else { Slot::Stack(i - 8) };
            assert_eq!(*slot, expected, "arg {}", i);
        }
    }

    #[test]
    fn mixed_6int_4float_layout() {
        // Acceptance layout: six integers followed by four floats.
        let mut classes = ints(6);
        classes.extend((0..4).map(|_| FLT));

        // Win64: four integer registers, then six stack slots.
        let w = slots(Abi::Win64, &classes);
        assert_eq!(
            w,
            vec![
                Slot::IntReg(0),
                Slot::IntReg(1),
                Slot::IntReg(2),
                Slot::IntReg(3),
                Slot::Stack(0),
                Slot::Stack(1),
                Slot::Stack(2),
                Slot::Stack(3),
                Slot::Stack(4),
                Slot::Stack(5),
            ]
        );

        // SysV: 6 int regs, no int stack; 4 of 8 float regs.
        let s = slots(Abi::SysVAmd64, &classes);
        assert_eq!(
            s,
            vec![
                Slot::IntReg(0),
                Slot::IntReg(1),
                Slot::IntReg(2),
                Slot::IntReg(3),
                Slot::IntReg(4),
                Slot::IntReg(5),
                Slot::FloatReg(0),
                Slot::FloatReg(1),
                Slot::FloatReg(2),
                Slot::FloatReg(3),
            ]
        );

        // AArch64: 6 of 8 int regs; 4 of 8 float regs.
        let a = slots(Abi::Aarch64, &classes);
        assert_eq!(
            a,
            vec![
                Slot::IntReg(0),
                Slot::IntReg(1),
                Slot::IntReg(2),
                Slot::IntReg(3),
                Slot::IntReg(4),
                Slot::IntReg(5),
                Slot::FloatReg(0),
                Slot::FloatReg(1),
                Slot::FloatReg(2),
                Slot::FloatReg(3),
            ]
        );
    }

    #[test]
    fn overflow_floats_go_to_stack() {
        // SysV has 8 float regs; the 9th and 10th floats spill.
        let classes: Vec<RegClass> = (0..10).map(|_| FLT).collect();
        let s = slots(Abi::SysVAmd64, &classes);
        assert_eq!(s[8], Slot::Stack(0));
        assert_eq!(s[9], Slot::Stack(1));
    }

    #[test]
    fn slot_names_match_register_files() {
        assert_eq!(Abi::Win64.slot_name(Slot::IntReg(0)), "RCX");
        assert_eq!(Abi::SysVAmd64.slot_name(Slot::IntReg(0)), "RDI");
        assert_eq!(Abi::Aarch64.slot_name(Slot::IntReg(0)), "X0");
        assert_eq!(Abi::Aarch64.slot_name(Slot::FloatReg(0)), "V0");
        assert_eq!(Abi::Win64.slot_name(Slot::Stack(3)), "stack[3]");
    }

    #[test]
    fn zero_arguments_leave_empty_layout() {
        for abi in [Abi::Win64, Abi::SysVAmd64, Abi::Aarch64] {
            assert!(slots(abi, &[]).is_empty());
        }
    }

    #[test]
    fn mixed_alternating_0_to_14_slot_by_slot() {
        // Alternating int/float for arity 0..=14; each slot must match the
        // per-class register file, spilling to stack in overflow order.
        for abi in [Abi::Win64, Abi::SysVAmd64, Abi::Aarch64] {
            for n in 0..=14 {
                let classes: Vec<RegClass> = (0..n)
                    .map(|k| if k % 2 == 0 { RegClass::Int } else { RegClass::Float })
                    .collect();
                let slots = abi.assign(&classes);
                let mut int_i = 0usize;
                let mut float_i = 0usize;
                let mut stack_i = 0usize;
                for (k, slot) in slots.iter().enumerate() {
                    let expect = if abi == Abi::Win64 {
                        match k {
                            0 => Slot::IntReg(0),
                            1 => Slot::FloatReg(1),
                            2 => Slot::IntReg(2),
                            3 => Slot::FloatReg(3),
                            _ => Slot::Stack(k - 4),
                        }
                    } else if k % 2 == 0 {
                        if int_i < abi.int_regs() {
                            let s = Slot::IntReg(int_i);
                            int_i += 1;
                            s
                        } else {
                            let s = Slot::Stack(stack_i);
                            stack_i += 1;
                            s
                        }
                    } else {
                        if float_i < abi.float_regs() {
                            let s = Slot::FloatReg(float_i);
                            float_i += 1;
                            s
                        } else {
                            let s = Slot::Stack(stack_i);
                            stack_i += 1;
                            s
                        }
                    };
                    assert_eq!(*slot, expect, "{:?} arg {}", abi, k);
                }
            }
        }
    }
}
