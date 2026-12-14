//! Checked named case descriptor and internal machine-word codec.
use std::sync::Arc;

use crate::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayloadCase {
    owner_module: usize,
    enum_key: Arc<str>,
    ordinal: u8,
    carries_int32: bool,
}

impl PayloadCase {
    pub const SHIFT: i64 = 32;
    pub const LANE_MASK: u64 = u32::MAX as u64;
    pub(crate) const MAX_CASES: usize = 16;

    pub(crate) fn new(owner_module: usize, enum_key: &str, ordinal: usize, carries_int32: bool) -> Option<Self> {
        if ordinal >= Self::MAX_CASES {
            return None;
        }
        Some(Self {
            owner_module,
            enum_key: Arc::from(enum_key),
            ordinal: ordinal as u8,
            carries_int32,
        })
    }

    pub fn owner_module(&self) -> usize {
        self.owner_module
    }

    pub fn enum_key(&self) -> &str {
        &self.enum_key
    }

    pub fn ordinal(&self) -> u8 {
        self.ordinal
    }

    pub fn carries_int32(&self) -> bool {
        self.carries_int32
    }

    pub fn tag_word(&self) -> u64 {
        (u64::from(self.ordinal) + 1) << Self::SHIFT
    }

    pub(crate) fn encode(&self, payload: Option<Value>) -> Option<Value> {
        let lane = match (self.carries_int32, payload) {
            (false, None) => 0,
            (true, Some(Value::Int(value))) => i32::try_from(value).ok()? as u32,
            _ => return None,
        };
        Some(Value::PayloadEnum(
            self.enum_key.clone(),
            self.tag_word() | u64::from(lane),
        ))
    }

    pub(crate) fn matches(&self, value: &Value) -> bool {
        matches!(value, Value::PayloadEnum(key, word) if key == &self.enum_key
            && *word & !Self::LANE_MASK == self.tag_word()
            && (self.carries_int32 || *word & Self::LANE_MASK == 0))
    }

    pub(crate) fn payload(&self, value: &Value) -> Option<Value> {
        let Value::PayloadEnum(_, word) = value else {
            return None;
        };
        (self.carries_int32 && self.matches(value)).then(|| Value::Int(*word as i32 as i64))
    }
}
