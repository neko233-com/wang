use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
}

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "int8",
            IntTy::I16 => "int16",
            IntTy::I32 => "int32",
            IntTy::I64 => "int64",
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            IntTy::I8 => 8,
            IntTy::I16 => 16,
            IntTy::I32 => 32,
            IntTy::I64 => 64,
        }
    }

    pub fn min(self) -> i64 {
        match self {
            IntTy::I8 => i8::MIN as i64,
            IntTy::I16 => i16::MIN as i64,
            IntTy::I32 => i32::MIN as i64,
            IntTy::I64 => i64::MIN,
        }
    }

    pub fn max(self) -> i64 {
        match self {
            IntTy::I8 => i8::MAX as i64,
            IntTy::I16 => i16::MAX as i64,
            IntTy::I32 => i32::MAX as i64,
            IntTy::I64 => i64::MAX,
        }
    }

    pub fn wrap(self, value: i64) -> i64 {
        match self {
            IntTy::I8 => value as i8 as i64,
            IntTy::I16 => value as i16 as i64,
            IntTy::I32 => value as i32 as i64,
            IntTy::I64 => value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UIntTy {
    U8,
    U16,
    U32,
    U64,
}

impl UIntTy {
    pub fn name(self) -> &'static str {
        match self {
            UIntTy::U8 => "uint8",
            UIntTy::U16 => "uint16",
            UIntTy::U32 => "uint32",
            UIntTy::U64 => "uint64",
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            UIntTy::U8 => 8,
            UIntTy::U16 => 16,
            UIntTy::U32 => 32,
            UIntTy::U64 => 64,
        }
    }

    pub fn max(self) -> u64 {
        match self {
            UIntTy::U8 => u8::MAX as u64,
            UIntTy::U16 => u16::MAX as u64,
            UIntTy::U32 => u32::MAX as u64,
            UIntTy::U64 => u64::MAX,
        }
    }

    pub fn wrap(self, value: u64) -> u64 {
        match self {
            UIntTy::U8 => value as u8 as u64,
            UIntTy::U16 => value as u16 as u64,
            UIntTy::U32 => value as u32 as u64,
            UIntTy::U64 => value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatTy {
    F32,
    F64,
}

impl FloatTy {
    pub fn name(self) -> &'static str {
        match self {
            FloatTy::F32 => "float32",
            FloatTy::F64 => "float64",
        }
    }
}

/// Semantic type. Literal types only exist while type checking and are
/// resolved before code generation or execution.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Void,
    Bool,
    Int(IntTy),
    UInt(UIntTy),
    Float(FloatTy),
    Str,
    Json,
    /// Owned mutable byte buffer (`byte[]`).
    Bytes,
    /// Zero-copy view over a bytes buffer.
    MemView,
    Array(Box<Type>),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Set(Box<Type>),
    Queue(Box<Type>),
    /// Read-only view of a list or array. Values are still backed by the same
    /// runtime container, but the checker rejects mutating methods.
    ReadOnlyList(Box<Type>),
    ReadOnlyMap(Box<Type>, Box<Type>),
    ReadOnlySet(Box<Type>),
    /// Multi-producer / multi-consumer channel.
    Channel(Box<Type>),
    /// Single-threaded explicit strong reference handle (`rc<T>`).
    Rc(Box<Type>),
    /// Cross-threaded explicit strong reference handle (`arc<T>`).
    Arc(Box<Type>),
    /// Weak handle (`weak<T>`), upgradeable back to the strong handle.
    Weak(Box<Type>),
    /// Frame arena handle: a batch of slots released together on `end()`.
    Arena,
    /// Reference into a slot owned by an arena.
    ArenaRef(Box<Type>),
    /// Kotlin-style structured concurrency handle.
    Task,
    /// Cooperative cancellation token.
    Cancellation,
    /// Raw FFI pointer (`ptr`). Only valid inside an `extern` DLL binding;
    /// the caller owns the pointed-to lifetime.
    Ptr,
    /// Fully qualified struct key, e.g. `m0::Vec2`.
    Struct(String),
    /// Fully qualified enum key, e.g. `m0::Color`. Values are carried as
    /// plain integers; the checker enforces the closed set at the boundary.
    Enum(String),
    /// Function reference: parameter types and return type.
    Fn(Vec<Type>, Box<Type>),
    /// Explicit top type: every value is assignable to `any`, but `any` only
    /// flows back to a concrete type through a checked `as` cast.
    Any,
    /// Internal generic erasure boundary. Unlike `any`, it is intentionally
    /// compatible in both directions so generic code stays ergonomic.
    TypeParam,
    LitInt(i64),
    LitFloat(u64),
    Error,
}

impl Type {
    pub fn from_name(name: &str) -> Option<Type> {
        Some(match name {
            "void" => Type::Void,
            "bool" => Type::Bool,
            // Canonical Go-style names only. Short forms such as `i32` are
            // rejected so the language has one spelling per type.
            "int" => Type::Int(IntTy::I64),
            "int8" => Type::Int(IntTy::I8),
            "int16" => Type::Int(IntTy::I16),
            "int32" => Type::Int(IntTy::I32),
            "int64" => Type::Int(IntTy::I64),
            "uint" => Type::UInt(UIntTy::U64),
            "uint8" => Type::UInt(UIntTy::U8),
            "uint16" => Type::UInt(UIntTy::U16),
            "uint32" => Type::UInt(UIntTy::U32),
            "uint64" => Type::UInt(UIntTy::U64),
            "byte" => Type::UInt(UIntTy::U8),
            "rune" => Type::Int(IntTy::I32),
            "float" => Type::Float(FloatTy::F64),
            "float32" => Type::Float(FloatTy::F32),
            "float64" => Type::Float(FloatTy::F64),
            "string" => Type::Str,
            "json" => Type::Json,
            "byte[]" | "bytes" => Type::Bytes,
            "memview" => Type::MemView,
            "ptr" => Type::Ptr,
            "any" => Type::Any,
            "Task" => Type::Task,
            "Cancellation" | "CancellationToken" => Type::Cancellation,
            _ => return None,
        })
    }

    pub fn is_int(&self) -> bool {
        matches!(self, Type::Int(_) | Type::UInt(_) | Type::LitInt(_))
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Type::Float(_) | Type::LitFloat(_))
    }

    pub fn is_numeric(&self) -> bool {
        self.is_int() || self.is_float()
    }

    pub fn is_literal(&self) -> bool {
        matches!(self, Type::LitInt(_) | Type::LitFloat(_))
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Type::Error)
    }

    /// A stable identifier for the type used in diagnostics and struct keys.
    pub fn key(&self) -> String {
        self.to_string()
    }

    pub fn display_name(&self) -> String {
        match self {
            Type::Struct(key) => key.rsplit("::").next().unwrap_or(key).to_string(),
            other => other.to_string(),
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Void => write!(f, "void"),
            Type::Bool => write!(f, "bool"),
            Type::Int(t) => write!(f, "{}", t.name()),
            Type::UInt(t) => write!(f, "{}", t.name()),
            Type::Float(t) => write!(f, "{}", t.name()),
            Type::Str => write!(f, "string"),
            Type::Json => write!(f, "json"),
            Type::Bytes => write!(f, "byte[]"),
            Type::MemView => write!(f, "memview"),
            Type::Ptr => write!(f, "ptr"),
            Type::Array(inner) => write!(f, "[{}]", inner),
            Type::List(inner) => write!(f, "List<{}>", inner),
            Type::Map(key, value) => write!(f, "Map<{}, {}>", key, value),
            Type::Set(inner) => write!(f, "Set<{}>", inner),
            Type::Queue(inner) => write!(f, "Queue<{}>", inner),
            Type::ReadOnlyList(inner) => write!(f, "ReadOnlyList<{}>", inner),
            Type::ReadOnlyMap(key, value) => write!(f, "ReadOnlyMap<{}, {}>", key, value),
            Type::ReadOnlySet(inner) => write!(f, "ReadOnlySet<{}>", inner),
            Type::Channel(inner) => write!(f, "Channel<{}>", inner),
            Type::Rc(inner) => write!(f, "rc<{}>", inner),
            Type::Arc(inner) => write!(f, "arc<{}>", inner),
            Type::Weak(inner) => write!(f, "weak<{}>", inner),
            Type::Arena => write!(f, "arena"),
            Type::ArenaRef(inner) => write!(f, "arenaref<{}>", inner),
            Type::Task => write!(f, "Task"),
            Type::Cancellation => write!(f, "Cancellation"),
            Type::Struct(key) => write!(f, "{}", key.rsplit("::").next().unwrap_or(key)),
            Type::Enum(key) => write!(f, "enum {}", key.rsplit("::").next().unwrap_or(key)),
            Type::Fn(params, ret) => {
                write!(f, "fn(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", p)?;
                }
                write!(f, ") -> {}", ret)
            }
            Type::Any => write!(f, "any"),
            Type::TypeParam => write!(f, "<generic>"),
            Type::LitInt(v) => write!(f, "{}", v),
            Type::LitFloat(bits) => write!(f, "{}", f64::from_bits(*bits)),
            Type::Error => write!(f, "<error>"),
        }
    }
}

/// Truncate an integer to the given signed type (two's complement wrap).
pub fn wrap_signed(ty: IntTy, value: i64) -> i64 {
    ty.wrap(value)
}

pub fn wrap_unsigned(ty: UIntTy, value: u64) -> u64 {
    ty.wrap(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_style_type_aliases_resolve() {
        assert_eq!(Type::from_name("int"), Some(Type::Int(IntTy::I64)));
        assert_eq!(Type::from_name("int32"), Some(Type::Int(IntTy::I32)));
        assert_eq!(Type::from_name("int64"), Some(Type::Int(IntTy::I64)));
        assert_eq!(Type::from_name("uint"), Some(Type::UInt(UIntTy::U64)));
        assert_eq!(Type::from_name("byte"), Some(Type::UInt(UIntTy::U8)));
        assert_eq!(Type::from_name("rune"), Some(Type::Int(IntTy::I32)));
        assert_eq!(Type::from_name("float"), Some(Type::Float(FloatTy::F64)));
        assert_eq!(Type::from_name("float64"), Some(Type::Float(FloatTy::F64)));
    }

    #[test]
    fn short_names_are_rejected() {
        assert_eq!(Type::from_name("i32"), None);
        assert_eq!(Type::from_name("i64"), None);
        assert_eq!(Type::from_name("f64"), None);
        assert_eq!(Type::from_name("u32"), None);
    }
}
