## Context

A failing extern can return normally during a global initializer. The VM already reports the source location and reverts publication, but the previous untyped diagnostics alone cannot communicate whether evaluation started.

## Goals / Non-Goals

Distinguish checked evaluation from admission for cold embedding only. Do not change hot replacement, undo arbitrary callback effects, catch panics, or expose Wang ownership types through C.

## Decisions

- Partition the existing VM loader at its staging boundary. Preparation errors carry diagnostics tagged Preflight; only the failed initializer evaluation carries Initialization. The ordinary VM loader still returns the original diagnostic vector.
- Classify both embedding calls once before reporting diagnostics. Preserve early resource refusals and the existing main-function path. A rejected load cannot publish a replacement value or token.
- Use one checked Wang source and its ordinary in-memory server archive in separate, serially owned engines. A configured host can first decline and then accept. Observe an old counter and explicitly held array across rejection. After recovery a local Rc clone spans a normal Result.Try early return; only its checked scalar projection is exposed.

## Risks / Trade-offs

Hosts previously treating all cold failures as compilation errors must also handle status 4. Failed VM publication is not transactional rollback of already completed host effects. This is not a general C unwind, cleanup or process-isolation guarantee.
