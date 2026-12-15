## Reference and scope

`crates/wang-core/src/builtins.rs::sys_walk` sorts siblings before descending and emits slash-separated relative paths. `crates/wang-core/stdlib/fs.wang::walk` consumes the Sys envelope. `scripts/wang-source-report.script.wang` counts modules, scripts and tests from that list. The focused change is limited to op 26 in `crates/wang-aot/src/runtime_types.c`; do not apply its results to deletion. The existing removal walker and atomic text writer stay byte-for-byte unchanged.

## Traversal and ownership

- After the existing checks, reuse only the pure round-trip conversion of an already resolved narrow root. Descendants come from FindFirstFileW/FindNextFileW, not from interpreting the caller's path as UTF-8. A WIN32_FIND_DATAW has eleven leading DWORDs (including three FILETIMEs) followed by WCHAR[260] and WCHAR[14], per the installed Windows SDK. Convert each valid child strictly to UTF-8; never follow a reparse directory.
- One per-call vector serves as work queue and sort space. Each row owns its immutable Wang string until success. Check the entry count, total byte count and bounded path arithmetic before growth. HeapReAlloc uses a temporary pointer so failure keeps the original vector and previously collected names valid. No outstanding iterator across directories. FindClose is attempted once after every successful search, even on early refusal. Preserve the first error and release scratch state rather than returning a partial array.
- Sort only after a complete scan. Lexicographic comparison ranks end-of-name before slash and slash before any different non-slash byte. This is sibling ordering followed by depth-first subtree output, not flattened path order. In-place heap sort uses bounded child indices and no recursion. On success transfer names to a Wang sequence; free scratch, not the delivered strings.
- The path and output ceilings are admission limits, not a whole-process RAM guarantee. The private search vector uses the process heap, outside general Wang allocation counters; the names and result array use the existing Wang allocator. No assertion of zero allocation, RSS decline, global out-of-memory recovery, stable concurrent mutation or general Unicode I/O.

## Validation and rollback

Use the [focused Windows plan](validation.md) with an independent host tree and the unmodified source-report script. Keep source, Types and CLI matched on rollback. Never infer a deletion result, a broader permission guarantee or cross-platform acceptance from a listing.
