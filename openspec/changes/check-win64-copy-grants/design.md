## Context

`fs.copy` calls `Sys.FsCopy`. The VM in `crates/wang-core/src/builtins.rs` checks read on the original source and write on the original target before resolving either. `crates/wang-cli/tests/sandbox_fs.rs` covers the two decisions in a broader VM/archive test. The Windows x64 dispatcher in `crates/wang-aot/src/lib.rs` routes operation 25 to `wang_win_fs`, where copy and rename share a branch.

## Goals / Non-Goals

Match that sequential VM decision for copy. Do not change the module policy, token lifetime, path projection, rename, ABI or the behavior of allocation failures. No concurrency guarantee or other-platform claim.

## Decisions

- In `runtime_types.c`, inspect the existing read and write flags in order. Report only the first denied role through the existing `t_sys_need` helper. Return a distinct boolean decision. In particular, the error slot's value cannot grant access.
- Run the check before both existing `t_sys_resolve_a` calls. A grant is necessary but never substitutes for path validation. Preserve the original write check on rename.
- Keep the negative oracle free of filesystem calls. Compile only the two exact static functions in a future private fixture with fixed flags and an error recorder. Do not translate the decision into a second implementation. The Wang consumer exercises only an authorized copy.

## Risks / Trade-offs

The isolated control checks role selection and denial independently of envelope allocation. It does not test real allocation failure, race behavior, backend-specific path syntax or native denial with an actual file. The public success control compares bytes, not metadata. No new shipped header or Types input is needed.
