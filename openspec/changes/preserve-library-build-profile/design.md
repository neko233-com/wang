## Context

In the verified Windows baseline a named profile denying Math produced E_MODULE_DENIED in `check`, but the same project and profile passed `build --mode lib` and published both files. `cmd_build_one` validates the profile before lifecycle hooks; `cmd_build_lib_inner` then calls the default-only compiler.

## Goals / Non-Goals

- Ensure identical module authorization when checking and packaging the same source and selected profile.
- Keep output publication after checking. No new CLI argument, archive fields, policy serializer or hook semantics.

## Decisions

Thread `Option<&str>` into the library helper. Use `compile_with`, which rediscovers the input and validates the profile when checking begins, even if the manifest changed during a hook. Do not edit an archive policy after checking: that would neither reject forbidden source nor permit references granted only by the selected profile.

## Risks / Trade-offs

A previously emitted archive might have captured the wrong permissions. Rebuild with the intended profile. A denied build does not revoke or erase an earlier publication. The standalone command retains its default behavior; tests compare both default archive paths.

## Verification

Use an isolated temporary manifest and a pure Math.Round reference or an empty entry. Check the two CLI paths, read the produced archive without running its entry, and compare snapshots before and after profile changes. No native, external or cross-platform execution.
