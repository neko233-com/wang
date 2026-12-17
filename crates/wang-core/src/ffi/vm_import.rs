//! The VM's machine-level subset is narrower than the declaration contract.
//! Never pad a typed DLL call or reinterpret its return register. The raw
//! Ptr.Call* API is separate and does not use this dispatch.
use super::{err, resolve_export, signature, value_ffi_ptr, FnDef, Span, Value, R};
use crate::types::{FloatTy, IntTy, UIntTy};
use signature::Slot;
use std::ffi::c_void;

const WIN64_TYPED_FLOATS: bool = cfg!(all(
    target_os = "windows", target_arch = "x86_64", target_env = "msvc",
));

enum Argument {
    Signed(IntTy, i64),
    Unsigned(UIntTy, u64),
    F32(f32),
    F64(f64),
    Pointer(*mut c_void),
}

enum ResultKind {
    Void,
    Signed(IntTy),
    Unsigned(UIntTy),
    Float(FloatTy),
    Pointer,
}

fn float_name(width: FloatTy) -> &'static str {
    match width {
        FloatTy::F32 => "float32",
        FloatTy::F64 => "float64",
    }
}

// The provider runs last, after both the resolved signature and the actual
// value have passed. Tests can use a provider returning (), never an address.
fn before_bind<T>(
    f: &FnDef,
    args: &[Value],
    span: Span,
    bind: impl FnOnce() -> R<T>,
) -> R<(Option<Argument>, ResultKind, T)> {
    if let Some(reason) = f.dll.as_deref().and_then(signature::library_name_error) {
        return Err(err(f.module, f.span, reason).with_code(signature::LIBRARY_NAME_CODE));
    }
    let signature = signature::binding(f).map_err(|message| err(f.module, f.span, message))?;
    let subset = if WIN64_TYPED_FLOATS {
        "zero or one integer/float/ptr argument and integer/float/ptr/void result"
    } else {
        "zero or one integer/ptr argument and integer/ptr/void result"
    };
    let unsupported = |reason: &str| {
        err(f.module, f.span, format!("VM DLL import {}: {reason}; expected {subset}", f.name))
            .with_code("E_FFI_VM_ABI")
    };
    let parameter = match signature.params.as_slice() {
        [] => None,
        [Slot::Float(width)] if !WIN64_TYPED_FLOATS => {
            return Err(unsupported(&format!("{} argument", float_name(*width))));
        }
        [slot] => Some(*slot),
        _ => return Err(unsupported("multiple arguments")),
    };
    let result = match signature.result {
        None => ResultKind::Void,
        Some(Slot::Signed(width)) => ResultKind::Signed(width),
        Some(Slot::Unsigned(width)) => ResultKind::Unsigned(width),
        Some(Slot::Pointer) => ResultKind::Pointer,
        Some(Slot::Float(width)) if !WIN64_TYPED_FLOATS => {
            return Err(unsupported(&format!("{} result", float_name(width))));
        }
        Some(Slot::Float(width)) => ResultKind::Float(width),
    };
    let argument = match (parameter, args) {
        (None, []) => None,
        (Some(Slot::Pointer), [value]) => {
            let address = value_ffi_ptr(value, f.module, span)?;
            Some(Argument::Pointer(address as *mut c_void))
        }
        (Some(Slot::Float(width)), [value]) => {
            let Value::Float(value) = value else {
                return Err(err(
                    f.module, span, format!("expected a {} DLL argument", float_name(width)),
                ));
            };
            Some(match width {
                FloatTy::F32 => Argument::F32(*value as f32),
                FloatTy::F64 => Argument::F64(*value),
            })
        }
        (Some(slot), [value]) => {
            let bits = match value {
                Value::Int(n) => *n as u64,
                Value::UInt(n) => *n,
                _ => return Err(err(f.module, span, "expected an integer DLL argument")),
            };
            Some(match slot {
                Slot::Signed(width) => Argument::Signed(width, bits as i64),
                Slot::Unsigned(width) => Argument::Unsigned(width, bits),
                _ => return Err(unsupported("unsupported argument class")),
            })
        }
        _ => return Err(err(f.module, span, "wrong DLL argument count")),
    };
    Ok((argument, result, bind()?))
}

pub(super) fn call(f: &FnDef, dll: &str, args: &[Value], span: Span) -> R<Value> {
    let (argument, result, address) = before_bind(f, args, span, || resolve_export(dll, &f.name))?;
    // As for native imports, the caller must supply a matching library and
    // export. The arguments (including any buffer owner) stay live throughout.
    unsafe {
        Ok(match result {
            ResultKind::Void => {
                invoke::<()>(address, argument);
                Value::Void
            }
            ResultKind::Pointer => Value::ptr(invoke::<*mut c_void>(address, argument) as u64),
            ResultKind::Float(FloatTy::F32) => Value::Float(f64::from(invoke::<f32>(address, argument))),
            ResultKind::Float(FloatTy::F64) => Value::Float(invoke::<f64>(address, argument)),
            ResultKind::Signed(IntTy::I8) => Value::Int(invoke::<i8>(address, argument) as i64),
            ResultKind::Signed(IntTy::I16) => Value::Int(invoke::<i16>(address, argument) as i64),
            ResultKind::Signed(IntTy::I32) => Value::Int(invoke::<i32>(address, argument) as i64),
            ResultKind::Signed(IntTy::I64) => Value::Int(invoke::<i64>(address, argument)),
            ResultKind::Unsigned(UIntTy::U8) => Value::UInt(invoke::<u8>(address, argument) as u64),
            ResultKind::Unsigned(UIntTy::U16) => Value::UInt(invoke::<u16>(address, argument) as u64),
            ResultKind::Unsigned(UIntTy::U32) => Value::UInt(invoke::<u32>(address, argument) as u64),
            ResultKind::Unsigned(UIntTy::U64) => Value::UInt(invoke::<u64>(address, argument)),
        })
    }
}

// Every instantiation above uses the exact result width/class or ().
// No synthetic arguments and no discarded integer result for a void export.
unsafe fn invoke<Ret>(address: usize, argument: Option<Argument>) -> Ret {
    unsafe fn one<Arg, Ret>(address: usize, value: Arg) -> Ret {
        let export: unsafe extern "system" fn(Arg) -> Ret = unsafe { std::mem::transmute(address) };
        unsafe { export(value) }
    }
    unsafe {
        match argument {
            None => {
                let export: unsafe extern "system" fn() -> Ret = std::mem::transmute(address);
                export()
            }
            Some(Argument::Pointer(p)) => one(address, p),
            Some(Argument::F32(v)) => one(address, v),
            Some(Argument::F64(v)) => one(address, v),
            Some(Argument::Signed(IntTy::I8, v)) => one(address, v as i8),
            Some(Argument::Signed(IntTy::I16, v)) => one(address, v as i16),
            Some(Argument::Signed(IntTy::I32, v)) => one(address, v as i32),
            Some(Argument::Signed(IntTy::I64, v)) => one(address, v),
            Some(Argument::Unsigned(UIntTy::U8, v)) => one(address, v as u8),
            Some(Argument::Unsigned(UIntTy::U16, v)) => one(address, v as u16),
            Some(Argument::Unsigned(UIntTy::U32, v)) => one(address, v as u32),
            Some(Argument::Unsigned(UIntTy::U64, v)) => one(address, v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;

    #[test]
    fn typed_dll_name_gate_refuses_before_the_vm_or_native_binder() {
        let source = r#"extern "declarations-only" { fn permit(x:int32); } fn main() {}"#;
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut import = checked.functions["m0::permit"].clone();
        for (invalid_name, expected) in [
            ("", "extern DLL library name must not be empty"),
            ("probe\0-not-the-same-library", "extern DLL library name must not contain NUL"),
        ] {
            import.dll = Some(invalid_name.into());
            let error = before_bind(&import, &[Value::Int(2)], import.span, || -> R<()> {
                panic!("invalid typed library name reached the provider");
            }).err().unwrap();
            let diag = error.diagnostic(&checked);
            assert_eq!(diag.code.as_deref(), Some(signature::LIBRARY_NAME_CODE));
            assert_eq!(diag.span, Some(import.span));
            // The AOT adapter invokes this contract before emitting its resolver.
            let native = super::super::validate_dll_signature(&import).unwrap_err();
            assert_eq!(native, expected);
            assert_eq!(diag.message, format!("runtime error: {expected}"));
        }
    }

    #[test]
    fn dll_signature_gate_d4_refuses_before_provider() {
        let source = r#"
            extern "declarations-only" {
                fn first(x:float32);
                fn second(x:float64);
                fn single()->float32;
                fn double_result(x:int32)->float64;
                fn pair(x:int32, y:uint32);
                fn mixed(x:int32, y:float32);
                fn permit(x:int32);
            }
            fn main() {}
        "#;
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut cases = vec![
            ("pair", vec![Value::Int(1), Value::UInt(2)], "multiple arguments"),
            ("mixed", vec![Value::Int(1), Value::Float(2.0)], "multiple arguments"),
        ];
        if !WIN64_TYPED_FLOATS {
            cases.extend([
                ("first", vec![Value::Float(1.0)], "float32 argument"),
                ("second", vec![Value::Float(1.0)], "float64 argument"),
                ("single", vec![], "float32 result"),
                ("double_result", vec![Value::Int(1)], "float64 result"),
            ]);
        }
        for (name, args, reason) in cases {
            let f = &checked.functions[&format!("m0::{name}")];
            super::super::validate_dll_signature(f).unwrap();
            let error = before_bind(f, &args, f.span, || -> R<()> {
                panic!("unsupported VM signature reached the provider")
            }).err().unwrap();
            let diag = error.diagnostic(&checked);
            assert_eq!(diag.code.as_deref(), Some("E_FFI_VM_ABI"));
            assert_eq!(diag.span, Some(f.span));
            assert!(diag.message.contains(reason), "{diag:?}");
        }
        let f = &checked.functions["m0::permit"];
        for args in [vec![], vec![Value::Float(1.0)]] {
            assert!(before_bind(f, &args, f.span, || -> R<()> {
                panic!("invalid arguments reached the provider")
            }).is_err());
        }
        // The same gate does reach the inert provider for a valid argument.
        let mut visits = 0;
        let (_, kind, ()) = before_bind(f, &[Value::Int(2)], f.span, || {
            visits += 1;
            Ok(())
        }).unwrap();
        assert_eq!(visits, 1);
        assert!(matches!(kind, ResultKind::Void));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn win64_typed_float_slots_validate_values_before_the_provider() {
        let source = r#"
            extern "declarations-only" {
                fn zero32()->float32;
                fn zero64()->float64;
                fn widen(x:float32)->float64;
                fn narrow(x:float64)->float32;
            }
            fn main() {}
        "#;
        let checked = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut visits = 0;
        let mut admit = |name: &str, args: &[Value]| {
            let f = &checked.functions[&format!("m0::{name}")];
            super::super::validate_dll_signature(f).unwrap();
            before_bind(f, args, f.span, || {
                visits += 1;
                Ok(())
            }).unwrap()
        };
        let (arg, ret, ()) = admit("zero32", &[]);
        assert!(matches!((arg, ret), (None, ResultKind::Float(FloatTy::F32))));
        let (arg, ret, ()) = admit("zero64", &[]);
        assert!(matches!((arg, ret), (None, ResultKind::Float(FloatTy::F64))));
        let (arg, ret, ()) = admit("widen", &[Value::Float(-0.0)]);
        assert!(matches!((arg, ret), (Some(Argument::F32(value)), ResultKind::Float(FloatTy::F64))
            if value.to_bits() == 0x8000_0000));
        let next = 0x3ff0_0000_0000_0001;
        let (arg, ret, ()) = admit("narrow", &[Value::Float(f64::from_bits(next))]);
        assert!(matches!((arg, ret), (Some(Argument::F64(value)), ResultKind::Float(FloatTy::F32))
            if value.to_bits() == next));
        assert_eq!(visits, 4);

        for (name, width) in [("widen", "float32"), ("narrow", "float64")] {
            let f = &checked.functions[&format!("m0::{name}")];
            for bad in [Value::Int(1), Value::UInt(1), Value::Bool(false)] {
                let issue = before_bind(f, &[bad], f.span, || -> R<()> {
                    panic!("an unrelated value class reached the provider")
                }).err().unwrap().diagnostic(&checked);
                assert!(issue.message.ends_with(&format!("expected a {width} DLL argument")));
            }
            for bad in [vec![], vec![Value::Float(1.0), Value::Float(2.0)]] {
                let issue = before_bind(f, &bad, f.span, || -> R<()> {
                    panic!("wrong arity reached the provider")
                }).err().unwrap().diagnostic(&checked);
                assert!(issue.message.ends_with("wrong DLL argument count"));
            }
        }
    }
}
