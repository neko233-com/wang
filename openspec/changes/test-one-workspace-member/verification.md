# Windows x64 focused verification: one workspace test member

- Tested source `977e5086e554468298d65d95faf577a2df204f39`, tree `c8b13c5fef0f9d61896b0f8659f7d1b01a1a6984`, starting from public `1b323c1622af8df4ea45fed79bf25990a972317d`.
- Exact gate: `wang-cli` / `internal_package_workspace` / `stock_workspace_member_lists_and_runs_only_checked_entry_cases` on Foshan, Windows x64 MSVC. The offline Cargo no-run build took 113.784 s and freshly built both the stock CLI and this integration image. The overall gate receipt SHA-256 is `E96D776029A42E2AFEEA9407D87C22F0519F019C0882A791D3E86704FB402F2E` (not an executable digest).
- The one integration process completed in 2.301 s, naturally with rc0, stdout/stderr EOF, no active owned Job processes and no terminal issues. The nine-file fixture is under 4 KiB. It ran six real stock commands: root and nested member each listed one exact entry case in `wang-tests/1` and ran that same one case successfully under `--strict`. The root case checked the actual imported function returned 42, while the imported failing annotation and the unrelated sibling test were not scheduled.
- The JSON query refused a malformed undeclared nested marker with `E_WORKSPACE_TEST_OWNER` and no cases. The run with a wrong-case member ID refused with `E_WORKSPACE_TEST_MEMBER` and no stdout. The fixture observed no workspace lock or build output, and its private home and temp directories were empty before disposal.
- The opt-in selector does not change default, native, or `--all` test routing and does not automatically execute an affected plan. Permitted import code and initializers are not sandboxed. No strict OpenSpec result, full regression, or formal Windows/Linux sign-off is claimed.

## Tested change scope relative to the starting public source

- `crates/wang-cli/src/main.rs`
- `crates/wang-cli/src/test_list.rs`
- `crates/wang-cli/tests/internal_package_workspace.rs`
- `crates/wang-core/src/loader.rs`
- `crates/wang-core/src/project/local_plan.rs`
- `crates/wang-core/src/project/local_plan/affected.rs`
- `crates/wang-core/src/project/local_plan/member_tests.rs`
- `crates/wang-core/src/testing.rs`
- `crates/wang-core/src/testing/member.rs`
- `docs/project.md`
- `openspec/changes/test-one-workspace-member/.openspec.yaml`
- `openspec/changes/test-one-workspace-member/proposal.md`
- `openspec/changes/test-one-workspace-member/specs/tooling-lsp/spec.md`
- `openspec/changes/test-one-workspace-member/tasks.md`

## OpenSpec projection

Change: `test-one-workspace-member`. Canonical delta: [tooling-lsp spec](specs/tooling-lsp/spec.md).

- Requirement: **Explicit declared-workspace member test selection**.
- Scenarios: **Listing and execution agree on one exact member**; **An uncertain owner or unsupported route cannot execute tests**.
