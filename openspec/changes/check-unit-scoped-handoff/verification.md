## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scoped-handoff/verify-source.ps1`. It verifies the normalized original source hash and exact direct child + nominal terminal substitutions. No gate, cancellation, assertion, scope call, receive or observer join is added or removed.

## Directed checks, not receipts

- In the isolated typed build, `cargo test -j 2 -p wang-core --test checked_unit_await --lib unit_scope` checks roles and edge/identity rejection. Cold tests should also shift expression IDs and permute the parent arguments together with their bindings. Refuse a mismatched builtin, worker, receiver, stale certificate, an extra reference and a second transport use before install or dispatch.
- Test parent refusal without relying on a second worker blocked at an unreleased gate. Distinguish zero/invalid submission, lost pre-send authority, a real capacity-failed child, and cancellation after commit. Verify exactly one registration and release, receiver wake-up and scope terminal order. No ordinary channel or unrelated task may be closed by this path.
- Use the single scoped input, not the whole Windows script. The reference is the `scope_race` case of `scripts/verify-windows-resumable-tasks.ps1`. Preserve all 100 races, including the independent external target and release worker. Exact stdout is one line `100 scoped cancellation races`; stderr must be empty. An accepted scope cancellation excludes scope success. Scope success implies child success, not conversely. Effect count is at most one, and exactly one on child success.
- Record source VM, cold ABI3 with loose sources unavailable and default self-linked PE separately. Authenticate the matching runtime object. Check the prior control under the flag-off compiler, ABI2 marker refusal and a previous B3 reader's semantic rejection. Use deadlines, owned-process cleanup and a final wait even on failure.
