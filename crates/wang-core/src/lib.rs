pub mod ast;
pub mod builtins;
pub mod checker;
pub mod codegen;
pub mod driver;
pub mod host;
pub mod interp;
pub mod lexer;
pub mod loader;
pub mod manifest;
pub mod parser;
pub mod source;
pub mod tasks;
pub mod testing;
pub mod types;
pub mod value;
pub mod wasm_bundle;
pub mod wanglib;

#[cfg(not(target_arch = "wasm32"))]
pub mod net;

pub use checker::{check, CheckedProject, ModuleUnit};
pub use driver::{build, Build};
pub use host::{BufferHost, Host, StdHost};
pub use interp::{RuntimeError, Vm};
pub use source::{Diagnostic, SourceFile, Span};
pub use types::Type;
pub use value::Value;
