## Design

Represent ABI-2 deployment as `ArchiveTarget` (`app`, `server`, `android`, `ios`). Keep existing wire fields and Rust string adapters. Only the existing public build-lib parser normalizes case and excludes the internal bundled-app role. Archive destination remains separate from an architecture or toolchain triple.

Select admission through `ArchiveConsumer::{Interpreter, NativePlugin, Exact}`. The physical mobile policy is checked first, and general desktop VM/Embed may inspect and load known tags; a desktop plugin requires server. Validate archive ABI and typed role before scanning imports or checking any Wang code. Derive mobile intrinsic restrictions from the same type at write and read. Host classification preserves existing fallbacks without claiming operation on another platform.

SDK/backend integration is deliberately outside the archive policy: a future target provider must explicitly choose support and deployment checks rather than deriving them from an unknown string. Do not add any implementations or wire IDs here.
