## Decisions

Use the resolved parameter and return types, not source spellings. An explicit
DLL descriptor classifies its slots once per check or use. The declaration
check has type spans; existing record, SIMD and sum errors take precedence.
The VM checks argument count and marshals before symbol lookup. Its result
match covers only admitted classes, using the declared signed or unsigned
width for integer returns. The native adapter rechecks before lowering and
retains target capability and scalar ABI checks.

Host callbacks are **not** DLL imports. Complete the existing borrowed argument
conversion before dispatch. Opaque container classifications are permitted,
but an Unsupported slot terminates conversion. No change to callback result
conversion or the Rust Host fallback.

## Boundaries

Type checking does not validate an export's machine signature or prove exact
mixed floating register assignment, all float widths, caller-owned buffer
lifetimes or unload safety. Do not infer general foreign-call safety from
these checks. Negative declaration tests use only in-memory checker inputs,
without lookup, linking, loading or execution.
