
# Verification

Windows x64, detached from d60ba4c. The prior checker accepted
`fn first<T,U>(a:T,b:U)->T { return b; }`; an assignment to bool printed
`2718` in source VM. The changed checker rejects the same source with
`E_GENERIC_SLOT` on `b` (columns 36–37, with U and T named).

- `cargo test --locked --offline -p wang-core --test specialized_generics`:
  15 passed, including independent declarations with the same short name,
  per-position substitution, reuse, exact spans, and fail-closed calls.
- `cargo test --locked --offline -p wang-core --test language plain_generic_functions_infer_concrete_arguments`:
  1 passed.
- `cargo test --locked --offline -p wang-aot --lib plain_generic_free_functions_erase_no_reachable_call_abi`:
  1 passed. Real private x64 COFF definitions use F64, I8, and the
  existing I64 string carrier; neither an erased template definition
  nor an erased floating-point adapter is emitted.
- After forcing runtime asset regeneration and rebuilding CLI, source
  VM and the executed standalone native Windows PE for
  `examples/generics.wang` both printed the same four lines:
  `identity int = 42`, `identity string = neko`, `first = 7`,
  `holder = 9`. The class getter remains an older erased form; this
  example explicitly binds its known int32 result before interpolation.
- Fixture formatting and the capability scope agree with the docs.
  No standard-library source required migration. No full or cross gate
  ran in this lane.
