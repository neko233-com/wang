Read [AGENTS.md](AGENTS.md), [implementation policy](docs/implementation-policy.md) and [PLAN.md](PLAN.md) first. Prioritize business needs. In this project, “自托管” (formerly “自举”) means writing libraries and apps in Wang, not rewriting the compiler or runtime.

## OpenSpec

- Read `openspec/project.md` and the relevant `openspec/specs/<capability>/spec.md` first.
- Use `openspec new change <id>`, `openspec status --change <id>` and `openspec instructions <artifact> --change <id>` for proposals, designs, deltas and tasks. Keep ownership and dependencies explicit.
- Run `openspec validate --all --strict` and the repository gates. Archive with `openspec archive <id>` only after verification. Never depend on the CLI at build or runtime.
