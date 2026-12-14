# Source watch incremental syntax

Source watch reuses successful lexical and parse results within one process.
It reads real source bytes before cache lookup. Warm importers are resolved
and type checked again, so a dependency interface or policy change is not
hidden by cached syntax.

The cache holds at most 256 parsed modules and 16 MiB of source by default,
with least recently used eviction. Oversized inputs and syntax errors are not
retained. File-change detection is still based on metadata. One-shot builds
and archive watch do not retain this cache. This is neither incremental type
checking nor a persistent native artifact cache.

For persistent native object reuse on Windows x64, see the separate
[opt-in object cache](native-object-cache.md).
