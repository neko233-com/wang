## Nominal and private

A declaration may contain two to sixteen named cases with at least one unit and one int32 payload. Use `enum MoveState { Idle(), Moving(int32) }`; the existing `Tag = signed_int` enum path stays separate. No tokens change. Case syntax in expressions and patterns uses existing call syntax. The pattern checker resolves the subject qualifier to a declared nominal case; only a payload binding or `_` is accepted, without evaluating a constructor during a pattern test. Guarded arms do not add coverage.

A case descriptor contains project-local nominal declaration identity, ordinal and presence of an int32. The private word holds ordinal + 1 above a 32-bit int32 lane; zero tag is invalid and each unit case has zero payload. Existing int32 bit width and sign extension are shared below the nominal distinction. It is not an Option, a source integer, an FFI slot or a persisted format.

The checked match projection retains nominal branch/binder metadata for both execution paths and retention. Only a selected variant decodes its payload; guard order and match result flow use existing execution. Unsupported references, wider declarations and escape contexts fail statically.
