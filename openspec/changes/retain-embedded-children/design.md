## Context

The current C getter returns only a kind for a nested class or collection. `wang_embed_result_handle` belongs to call results, not subsequent field reads. The existing registry already owns independent references and rejects stale and foreign tokens.

## Goals / Non-Goals

Cover C03 and the ownership part of the foundation ABI contract. Do not infer ownership from an Array or Obj tag, expose a VM address, change the legacy getters, or treat a retained value as a portable snapshot. This is not a general ownership graph, cycle collection, concurrent use or hot-state migration protocol.

## Decisions

1. Use the existing index/key projection and admit only concrete VM array, list, map, set, queue and class values. In particular JSON is not a class even when a legacy view reports Obj.
2. After successful lookup, register one reference in the issuing engine before writing the output token. No temporary registration is needed on failure. Replacing the parent slot never retargets a previously issued token.
3. Reuse the existing C getter's key conventions, including its legacy NUL-terminated fallback; require a non-null pointer for a positive byte count. Caller-owned storage and thread rules still apply.

## Costs and compatibility

One lookup (ordinal access or a linear key/field search), a reference clone and one registry entry per success; no recursive copy. Release each token on its live owner. Old callers need no changes. Consumers of the new symbols must check availability or deploy a matching build, not rely on the version number alone.
