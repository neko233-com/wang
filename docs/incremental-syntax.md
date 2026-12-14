# Source watch incremental syntax

`wang run --watch` reuses successful lexical and parse results within one
process. It reads real source bytes before cache lookup. Warm importers
are resolved and type checked again, so cached syntax does not hide a
dependency change at the checker.

Every 200 ms, source watch streams content digests for discovered source
and configuration paths (including optional `wang.toml` and `wang.lock`).
Equal-size edits with the original mtime still trigger a rebuild, while
mtime changes alone do not. Successful builds compare subsequent source
samples with the exact bytes used by the compiler, even for newly imported
files. Previously watched configuration paths keep the observation made
*before* the attempt rather than acknowledging later edits. This is not an
atomic snapshot of all filesystem inputs or discovery for missing imports.
When a checked build is offered, the VM installs its program and module
policy together; [live watch can only narrow policy](hot-reload.md#13-cli-文件监听与运行中整工程换入).

Set `WANG_WATCH_STATS=1` to emit per-attempt parse hit/miss counts to stderr:
`[wang] source-watch syntax phase=reload hits=1 misses=1 checked=true`.
`checked` means the build passed checking; it does not claim that a live
VM accepted the candidate. This diagnostic is off by default and does not
change program stdout.

The cache holds at most 256 parsed modules and 16 MiB of source by default,
with least recently used eviction. Oversized inputs and syntax errors are
not retained. One-shot builds and archive watch do not retain this cache.
Neither incremental type checking nor persistent artifacts are involved.
For persistent native object reuse on Windows x64, see the separate
[opt-in object cache](native-object-cache.md).
