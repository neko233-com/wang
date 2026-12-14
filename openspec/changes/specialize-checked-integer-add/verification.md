# Verification

Windows x64 baseline f7bd9e8 rebuilt with the pre-change checker:
`@Specialize fn add<T>(a:T,b:T)->T { return a+b; }` was rejected with
`E_GENERIC_DECL`.

- `cargo test --locked --offline -p wang-core --test specialized_generics`:
  13 passed. Signed and unsigned concrete instances carry checked
  `Compute::Binary(Add)` with the exact width; unsupported types, erased
  callers, forwarding and body shapes fail closed.
- `cargo test --locked --offline -p wang-aot --lib integer_add_instances_emit_private_concrete_windows_definitions`:
  1 passed. The x64 COFF object has two real private definitions with
  concrete integer parameter/result types using the established i64 carrier,
  and no erased template declaration.
- After `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force` and
  rebuilding the CLI, `wang format tests/b04-specialized-integer-add.test.wang --check`
  passed. `wang test tests/b04-specialized-integer-add.test.wang --strict --verbose`
  and the same command with `--native` both passed (1/1, no unsupported).
  Both printed `-128`, `0`, `1` for int8, uint8 and uint64 respectively.
- The capability remains partial and matches the foundation table. Editor
  syntax surfaces are unchanged. Only focused Windows checks ran here.
