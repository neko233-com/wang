# Source watch incremental checking

`wang run --watch` keeps a process-local syntax cache and can reuse one
still-live checked program. Every rebuild reads actual source bytes,
loads and validates configuration and locks, resolves imports and
rechecks import authorization. The checker can be skipped only when the
entry, ordered module graph, source bytes and origins, import aliases,
selected profile, effective allowed/pruned module sets, and consumed lock
digests match its last successful proof. A changed dependency interface,
active authorization or exact lock content invalidates that proof.
An edit confined to an unselected profile can hit if none of those
inputs changes. A hit still offers a candidate to the same VM; it does
not suppress reload or bypass policy checks at installation.

Every 200 ms, source watch streams content digests for discovered source
and configuration paths (including optional `wang.toml` and `wang.lock`).
Equal-size edits with the original mtime still trigger a rebuild, while
mtime changes alone do not. Successful builds compare subsequent source
samples with the exact bytes used by the compiler, even for newly imported
files. The CLI records each consumed `wang.lock` at its canonical package
root using the digest validated during that load, or an explicit not-found
observation. This applies on first build, reload and checker rejection.
Creating, replacing or deleting a lock before snapshot capture still
triggers a retry on the next poll. A failed lock read is not a validated
absence; loader failures do not introduce new external package probes.
Previously observed manifest paths keep the pre-attempt sample. This is
not an atomic snapshot of all filesystem inputs.

If an ordinary relative `.wang` leaf in the importing file's own directory
is missing, watch can retry after the file is saved without touching the
importer. This applies only within the canonical local project root. The
initial missing observation comes from the failed resolver; until the
path is a regular file, the extra probe only reads metadata. Missing
directories, package entries, and paths outside the scoped local root are
not discovered this way. If the first read of an ordinary local sibling
file fails UTF-8 decoding, the watcher keeps a digest of those rejected
bytes. Repairing just that file triggers a checked retry even if its size
and mtime are unchanged. Invalid bytes never become a syntax-cache entry,
and an unchanged error does not trigger repeated attempts.

Failed attempts supply the input observations
they actually reached, with no separate recovery parse pass. The last
checked graph remains live until a complete retry succeeds.
When a checked build is offered, the VM installs its program and module
policy together; [live watch can only narrow policy](hot-reload.md#13-cli-文件监听与运行中整工程换入).

Set `WANG_WATCH_STATS=1` to emit per-attempt counts to stderr. On a
checked hit, for example:

```text
[wang] source-watch syntax phase=reload hits=2 misses=0 checked=true
[wang] source-watch semantic phase=reload hits=1 checks=0 checked=true
```

`checks` counts actual checker invocations, including failed ones. If
loading or import authorization fails, no semantic hit or check is counted.
`checked=true` means the build passed validation or reused an equivalent
checked result; it does not mean the live VM accepted the candidate.
These diagnostics are off by default and do not change program stdout.

The syntax cache holds at most 256 parsed modules and 16 MiB of source by
default, with least recently used eviction. Oversized inputs and syntax errors
are not retained. The semantic cache holds only a weak reference to one
checked generation; it cannot keep an old program alive. One-shot builds
and archive watch do not retain the session. This is whole-program equality,
not per-module type checking, a compiler daemon, or a persistent artifact.
For persistent native object reuse on Windows x64, see the separate
[opt-in object cache](native-object-cache.md). Windows source watch also
offers a separate [opt-in closed scalar body replay](watch-scalar-body-windows.md)
after narrowly verified leaf edits; it still performs a fresh whole-program check.
