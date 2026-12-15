# Win64 reflected field writes use explicit literal routes

The shared checker permits a computed name in `Reflect.FieldSet`. The VM
evaluates the receiver, name and value in order, and uses the receiver's
nominal class to resolve the resulting field name. Win64 AOT does not
implement that dynamic write. The former fallback omitted evaluation of
the name and returned false even if the resulting name was a writable field.

For the Windows x64 target, the native compiler now rejects that call form
with `E_NATIVE_REFLECT_FIELD_NAME` before lowering any of its operands. It
uses the same string-literal predicate as checked reflected writes. This
does not change shared checking, VM execution, existing literal writes,
non-Win64 targets, runtime objects, or ABI. Default native compilation is
uncached; the existing optional Windows native cache binds the actual CLI
image, so a new compiler does not reuse entries keyed to the previous one.

To retain runtime selection on Win64, perform the selection in ordinary
control flow, then use a literal field name or a direct typed assignment.
For an ordinary concrete class, a writable literal still updates the
declared slot and returns true. A missing literal still returns false and
evaluates the receiver and value once in their original order.

## Focused verification

The [W76 local result](windows-w76-validation.md) records one scoped compile-only refusal and exact 27-byte output for source VM, source-absent ABI 2 and a fresh Win64 PE.

- Compile-only: `reflection::field_target_tests::field_set_win64_requires_a_literal_name`
  requires shared checking to accept a normal computed field name and
  in-memory Win64 code generation to refuse it. Do not link or execute
  that variant.
- Healthy parity: stage `crates/wang-aot/tests/support/field_set_literal_dispatch.wang.txt`
  as `main.wang`. Run source VM, a source-absent ABI 2 archive, and a new
  Win64 no-plugins PE with the same ordinary CLI. Each must print the
  following lines and exit 0. The archive installation notice is separate.

```text
1
2
3
true
9
1
2
3
false
9
```

The first three lines of each branch identify selection, receiver and
value respectively. The second branch proves the field remains at 9
after a well-formed missing-literal call. No runtime, compiler or
specification test has been run for this change yet.
