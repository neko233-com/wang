//! Lossless recovery from a known integer, never from an untyped word.
use super::Integer;

/// VM integer tag or statically proved literal family, before recovery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntegerPayload {
    Signed(i64),
    Unsigned(u64),
}

impl IntegerPayload {
    /// Unlike an ordinary typed cast, recovery may not wrap. Compare in a
    /// domain that contains both i64::MIN and u64::MAX without reinterpretation.
    pub fn recover(self, target: Integer) -> Option<Self> {
        let n = match self {
            Self::Signed(v) => i128::from(v),
            Self::Unsigned(v) => i128::from(v),
        };
        match target {
            Integer::Signed(width) => {
                let v = i64::try_from(n).ok()?;
                (width.min()..=width.max())
                    .contains(&v)
                    .then_some(Self::Signed(v))
            }
            Integer::Unsigned(width) => {
                let v = u64::try_from(n).ok()?;
                (v <= width.max()).then_some(Self::Unsigned(v))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Integer;
    use super::IntegerPayload::{Signed, Unsigned};
    use crate::types::{IntTy, UIntTy};

    #[test]
    fn any_integer_recovery_requires_an_exact_mathematical_fit() {
        for w in [IntTy::I8, IntTy::I16, IntTy::I32, IntTy::I64] {
            let to = Integer::Signed(w);
            assert_eq!(Signed(w.min()).recover(to), Some(Signed(w.min())));
            assert_eq!(Unsigned(w.max() as u64).recover(to), Some(Signed(w.max())));
            assert_eq!(Unsigned(w.max() as u64 + 1).recover(to), None);
            if let Some(v) = w.min().checked_sub(1) {
                assert_eq!(Signed(v).recover(to), None);
            }
        }
        for w in [UIntTy::U8, UIntTy::U16, UIntTy::U32, UIntTy::U64] {
            let to = Integer::Unsigned(w);
            assert_eq!(Signed(-1).recover(to), None);
            assert_eq!(Signed(0).recover(to), Some(Unsigned(0)));
            assert_eq!(Unsigned(w.max()).recover(to), Some(Unsigned(w.max())));
            if let Some(v) = w.max().checked_add(1) {
                assert_eq!(Signed(i64::try_from(v).unwrap()).recover(to), None);
            }
        }
        assert_eq!(Unsigned(u64::MAX).recover(Integer::Signed(IntTy::I64)), None);
        assert_eq!(Signed(i64::MIN).recover(Integer::Unsigned(UIntTy::U64)), None);
    }
}
