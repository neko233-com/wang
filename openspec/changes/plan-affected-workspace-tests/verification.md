# Windows x64 focused verification: affected workspace plan

- Tested source `05393aca6678232a5754ca2ef80ebedcff5d7e69`, tree `271ccc76a9a39c884d8889c13800835922d85b32`; starting public source `7c1638c184289aa3c3d6cfdfb5e89971a19b3bc6`.
- Exact scope `wang-cli` / `internal_package_workspace` / `stock_workspace_affected_prioritizes_transitive_canonical_owners_without_running_tests`. Final offline Cargo build took 5.894 s and rebuilt only the integration target. The exact stock Wang binary was marked fresh and its full digest, NTFS identity and literal identity were unchanged. First build was 85.632 s on the preceding fixture candidate, which early-refused before any planning call because the fixture had an empty default module allowlist. These are observations for these two controlled builds, not a general build-time or CLI throughput comparison.
- The final integration process completed once in 0.825 s with natural rc0, actual EOF on both streams and no active owned Job children. The tiny fixture contains 12 input files, under 4 KiB in total. Its nine stock CLI calls ran the ordinary source VM once (output `42`), confirmed the old `wang-workspace-plan/1` format with four members, and verified the opt-in `wang-workspace-affected/1` advisory labels in nested core → façade → root order. Duplicate aliases and repeated paths were deduplicated, the literal `--private` profile was preserved as data, and a member manifest change returned a full plan. Escape, missing, case-mismatched, undeclared nested-owner and unknown-kind inputs refused without a partial plan.
- The plan did not run Wang tests, Git or hooks and did not write a workspace lock, cache or build output. Labels are not executable selectors, and do not make unlisted tests safe to skip. No strict OpenSpec result is recorded here; no full regression or formal Windows/Linux platform sign-off occurred.

## Tested change scope relative to the starting public source

- `crates/wang-cli/src/main.rs`
- `crates/wang-cli/src/workspace_plan.rs`
- `crates/wang-cli/tests/internal_package_workspace.rs`
- `crates/wang-core/src/project/local_plan.rs`
- `crates/wang-core/src/project/local_plan/affected.rs`
- `docs/project.md`
- `.openspec.yaml`, `proposal.md`, `specs/tooling-lsp/spec.md`, and `tasks.md` under this change folder.

## OpenSpec projection

Change `plan-affected-workspace-tests`, canonical delta [tooling-lsp spec](specs/tooling-lsp/spec.md):

- Requirement: **Bounded declared-workspace affected test plan**.
- Scenarios: **A local source change reaches dependents only**; **A configuration change or uncertainty cannot produce a skinny plan**.
