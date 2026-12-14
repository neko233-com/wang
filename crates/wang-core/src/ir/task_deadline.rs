//! Shared range and stable observable failure codes for checked timer Tasks.

pub const MAX_TASK_DELAY_MS: i64 = 60_000;

pub fn task_delay_ms(value: i64) -> Option<u64> {
    u64::try_from(value)
        .ok()
        .filter(|value| *value <= MAX_TASK_DELAY_MS as u64)
}

/// Same values as the private Win64 native runtime. Zero is reserved for a
/// Task with no own deadline failure, not a success or terminal predicate.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeadlineFailure {
    OutOfRange = 1,
    Capacity = 2,
    ServiceUnavailable = 3,
}
