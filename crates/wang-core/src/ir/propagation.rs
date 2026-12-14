//! A checked, function-local success/failure edge for an inline Result.
use crate::types::{InlineSum, SumPayload};

/// The returned error keeps the source payload, but not necessarily the source
/// tag position: the enclosing Result can have a differently sized Ok lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultPropagation {
    input: InlineSum,
    output: InlineSum,
    success: SumPayload,
    error: SumPayload,
}

impl ResultPropagation {
    pub(crate) fn checked(input: InlineSum, output: InlineSum) -> Option<Self> {
        let (InlineSum::Result(success, error), InlineSum::Result(_, ret_error)) = (input, output)
        else {
            return None;
        };
        (error == ret_error).then_some(Self {
            input,
            output,
            success,
            error,
        })
    }

    pub fn input(self) -> InlineSum {
        self.input
    }

    pub fn output(self) -> InlineSum {
        self.output
    }

    pub fn success(self) -> SumPayload {
        self.success
    }

    pub fn returned_success(self) -> SumPayload {
        let InlineSum::Result(success, _) = self.output else {
            unreachable!("checked Result propagation has a Result return layout")
        };
        success
    }

    pub fn error(self) -> SumPayload {
        self.error
    }
}
