---
trigger: always_on
---

## OpenSpec

- Read `openspec/project.md` and the relevant `openspec/specs/<capability>/spec.md` first.
- Use `openspec new change <id>`, `openspec status --change <id>` and `openspec instructions <artifact> --change <id>` for proposals, designs, deltas and tasks. Keep ownership and dependencies explicit.
- Run `openspec validate --all --strict` and the repository gates. Archive with `openspec archive <id>` only after verification. Never depend on the CLI at build or runtime.
