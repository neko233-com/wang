# Dynamic field-write identity — Windows x64 VM

Based on `5b7e7da874339edcfa04708467669c1f8cd80a10`. Scope: PLAN B06, dynamic VM dispatch only. The existing native literal-name path is unchanged. This does **not** establish dynamic field-type validation, native dynamic support, or production sign-off.

## Reproduction and controls

- On the unmodified source, both new cases failed. An ordinary Wang function using a dynamic name wrote a readonly field despite a homonymous mutable class in another module. An embedding receiver with an unknown class key also reported successful mutation.
- Both ordinary classes appear in one loaded program. A lookup by just the display name necessarily makes one of the two permission decisions wrong, independent of map iteration order.
- After the change the writable member receives 42, the readonly write fails, and an absent member returns false with the old field preserved. Unknown, reordered and incomplete embedding shapes are rejected before the original value can change.

## Scoped checks

```pwsh
cargo +stable test --locked --offline -j 2 -p wang-core --test dynamic_reflection_identity --test f2_reflected_field_writes --test reflected_constructor_defaults --test generic_classes --quiet
rustfmt +stable --edition 2021 --check crates/wang-core/tests/dynamic_reflection_identity.rs
openspec validate resolve-dynamic-field-write-identity --strict
git diff --cached --check
```

12 tests passed, 0 failed or ignored. Tests use the in-process source VM and builtin adapter; no Wang executable, service or watcher was left running. No whole-repository suite, external CI or cross-platform tests were used.
