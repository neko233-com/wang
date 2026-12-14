# Wang agent entry point

[AGENTS.md](AGENTS.md) is the shared contribution contract for all agents. Read the [implementation policy](docs/implementation-policy.md), [foundation matrix](docs/foundation.md), [plan](PLAN.md), [spec index](openspec/project.md) and [validation runbook](docs/developer-gates.md) before editing.

Do not maintain a separate set of language rules here. Distinguish planned architecture from executable support. Never infer ABI or schema compatibility from display names, layout hashes or successful compilation. Use versioned inspection commands; require VM and strict native evidence for language changes. During foundation work, develop and test directly on local `main`. Commit only after the local batch passes. No remote sync, PR actions or CI polling until stabilization and explicit user approval.
