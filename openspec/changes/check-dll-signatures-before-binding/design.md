## Decisions

Use the resolved parameter and return types, not source spellings. An explicit
DLL descriptor classifies its slots once per check or use. The declaration
check has type spans; existing record, SIMD and sum errors take precedence.
The VM uses a second, narrower gate before library or symbol lookup. It
accepts zero or one integer/ptr argument and integer/ptr/void returns. Each
admitted import uses its declared arity and widths, never a padded integer
thunk or a discarded integer in place of void. A declaration may therefore be
valid for native lowering and still get E_FFI_VM_ABI at a VM call. The native
adapter rechecks the declaration contract and retains its independent target
and scalar ABI checks. Ptr.Call* is not a typed DLL import.

Host callbacks are **not** DLL imports. Complete the existing borrowed argument
conversion before dispatch. Opaque container classifications are permitted,
but an Unsupported slot terminates conversion. No change to callback result
conversion or the Rust Host fallback.

## Boundaries

Type checking does not validate an export's machine signature or prove exact
mixed floating register assignment, all float widths, caller-owned buffer
lifetimes or unload safety. Do not infer general foreign-call safety from
these checks. Negative declaration tests use only in-memory checker inputs,
without lookup, linking, loading or execution. Negative VM shape tests use an
inert provider with no address. Only correctly declared positive Windows calls
may enter a real export.
