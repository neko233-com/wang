//! Fixed two-argument numeric calls for the Win64 MSVC VM. This module is
//! not a pointer ABI or a fallback for unsupported signatures.
use super::{err, float_name, FloatTy, IntTy, Slot, Span, UIntTy, Value, R};

#[derive(Clone, Copy)]
enum Numeric {
    I32, U32, I64, U64, F32, F64,
}

impl Numeric {
    fn admit(slot: Slot) -> Option<Self> {
        Some(match slot {
            Slot::Signed(IntTy::I32) => Self::I32,
            Slot::Unsigned(UIntTy::U32) => Self::U32,
            Slot::Signed(IntTy::I64) => Self::I64,
            Slot::Unsigned(UIntTy::U64) => Self::U64,
            Slot::Float(FloatTy::F32) => Self::F32,
            Slot::Float(FloatTy::F64) => Self::F64,
            _ => return None,
        })
    }

    fn value(self, value: &Value, module: usize, span: Span) -> R<Scalar> {
        let int = || match value {
            Value::Int(value) => Ok(*value as u64),
            Value::UInt(value) => Ok(*value),
            _ => Err(err(module, span, "expected an integer DLL argument")),
        };
        let float = |width| match value {
            Value::Float(value) => Ok(*value),
            _ => Err(err(module, span, format!("expected a {} DLL argument", float_name(width)))),
        };
        Ok(match self {
            Self::I32 => Scalar::I32(int()? as i32),
            Self::U32 => Scalar::U32(int()? as u32),
            Self::I64 => Scalar::I64(int()? as i64),
            Self::U64 => Scalar::U64(int()?),
            Self::F32 => Scalar::F32(float(FloatTy::F32)? as f32),
            Self::F64 => Scalar::F64(float(FloatTy::F64)?),
        })
    }
}

enum Scalar {
    I32(i32), U32(u32), I64(i64), U64(u64), F32(f32), F64(f64),
}

pub(super) struct Shape {
    parameters: [Numeric; 2],
    result: Option<Numeric>,
}

impl Shape {
    pub(super) fn new(parameters: [Slot; 2], result: Option<Slot>) -> Result<Self, &'static str> {
        let parameter = |slot| Numeric::admit(slot).ok_or("unsupported two-argument parameter type");
        let [first, second] = parameters;
        let parameters = [parameter(first)?, parameter(second)?];
        let result = result
            .map(|slot| Numeric::admit(slot).ok_or("unsupported two-argument result type"))
            .transpose()?;
        Ok(Self { parameters, result })
    }

    pub(super) fn prepare(self, args: &[Value], module: usize, span: Span) -> R<Prepared> {
        let [first, second] = args else {
            return Err(err(module, span, "wrong DLL argument count"));
        };
        Ok(Prepared {
            first: self.parameters[0].value(first, module, span)?,
            second: self.parameters[1].value(second, module, span)?,
            result: self.result,
        })
    }
}

pub(super) struct Prepared {
    first: Scalar,
    second: Scalar,
    result: Option<Numeric>,
}

impl Prepared {
    pub(super) unsafe fn invoke(self, address: usize) -> Value {
        let Self { first, second, result } = self;
        unsafe {
            match result {
                None => {
                    call::<()>(address, first, second);
                    Value::Void
                }
                Some(Numeric::I32) => Value::Int(i64::from(call::<i32>(address, first, second))),
                Some(Numeric::U32) => Value::UInt(u64::from(call::<u32>(address, first, second))),
                Some(Numeric::I64) => Value::Int(call::<i64>(address, first, second)),
                Some(Numeric::U64) => Value::UInt(call::<u64>(address, first, second)),
                Some(Numeric::F32) => Value::Float(f64::from(call::<f32>(address, first, second))),
                Some(Numeric::F64) => Value::Float(call::<f64>(address, first, second)),
            }
        }
    }
}

macro_rules! dispatch_scalar {
    ($slot:expr, $target:ident($($arg:expr,)*)) => {
        match $slot {
            Scalar::I32(value) => $target($($arg,)* value),
            Scalar::U32(value) => $target($($arg,)* value),
            Scalar::I64(value) => $target($($arg,)* value),
            Scalar::U64(value) => $target($($arg,)* value),
            Scalar::F32(value) => $target($($arg,)* value),
            Scalar::F64(value) => $target($($arg,)* value),
        }
    };
}

unsafe fn call<Ret>(address: usize, first: Scalar, second: Scalar) -> Ret {
    unsafe { dispatch_scalar!(first, bind_second(address, second,)) }
}

unsafe fn bind_second<A, Ret>(address: usize, second: Scalar, first: A) -> Ret {
    unsafe { dispatch_scalar!(second, invoke_exact(address, first,)) }
}

unsafe fn invoke_exact<A, B, Ret>(address: usize, first: A, second: B) -> Ret {
    // Only the closed numeric dispatch and explicit result types above can
    // instantiate this signature. Slot position, return class, shadow space
    // and call sequence are emitted by the compiler, not a padded raw thunk.
    let export: unsafe extern "system" fn(A, B) -> Ret = unsafe { std::mem::transmute(address) };
    unsafe { export(first, second) }
}
