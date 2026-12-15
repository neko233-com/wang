## Identity and error order

In the Windows x64 self-linked runtime, the public source is `crates/wang-core/stdlib/fs.wang`; the canonical dispatch is `sys_op` and then `wang_win_fs` (op 63: `wang_win_read_buffer`). The interpreter reference is `crates/wang-core/src/builtins.rs`. A returned Wang string owns UTF-8 bytes; its validity does not depend on what the console can display. The previously measured process cwd function supplies a fresh, strictly converted GetCurrentDirectoryW value with bounded sizing retries. Its failure is sticky until an explicit, successful test-root installation. Do not synthesize a root, cache a clipped prefix or use the Windows file code page to decode Wang bytes.

After existing capability checks, read the full typed path and reject NUL, invalid UTF-8 or excess length. Keep lexical normalization and ASCII-insensitive prefix comparison on UTF-8. Resolve against the frozen drive root, not a subsequently changed process directory. Check traverse before probing ancestors and the selected leaf with GetFileAttributesW. Only lstat and deletion skip the leaf; root deletion remains forbidden. A missing child is not an unsupported path. Keep the usual false-on-resolution-failure convention of Sys.FsExists; no successful string is returned by that predicate. The test-only setter validates an existing ordinary drive-absolute directory before changing state. The guest cannot infer a broad path policy from these platform checks.

## Input and output inventory

| Opcodes | Boundary |
|---|---|
| 1–5 | Normalize and join produce UTF-8; join is lexical, not authorization. Root and the test hook publish only a complete UTF-8 root. The absolute predicate has no file side effects. |
| 18–19, 26, 39 | Metadata and existence, read-only enumeration and set-cwd take strict UTF-16 after containment. The inventory root replaces the interim narrow conversion in `enumerate-win64-walk-components`. Stat failure carries the normalized UTF-8 spelling, not a narrow file buffer. |
| 27–28 | Check write, prefix, traverse, parent and complete stamped names first. CreateDirectoryW and CreateFileW (CREATE_NEW) cannot replace a collision. Do not infer rollback of the parent on later host failure. A close failure can leave a created file. |
| 6–14, 30, 63 | Whole reads, writes, stream open and lock use a projected physical name only. Re-project the fixed root for the atomic-write prefix boundary; its UTF-8 length is not a Windows byte offset. Keep existing handle, contention, close and failure conventions including op 63. |
| 20–25, 29 | Project the operation paths before a narrow mutation. Both sides of a rename/copy must pass. For a link, validate both paths and project the original target text separately so a relative target is not silently rewritten as absolute. Descendant discovery in recursive removal is the old private narrow walker, not the public inventory. |
| 62 | Existing Fs.Exists process-path predicate already uses wide APIs; it is separate from the Sys sandbox. |

The conversion takes the active file API encoding via AreFileApisANSI, encodes a complete wide path, decodes strictly and compares every UTF-16 unit. Reject NUL and extra slash/backslash bytes (including a DBCS trail byte) before byte-based prefix processing. Conversion deliberately does not consult or change locale, console settings or the process code page. No contract for concurrent changes to those settings or the filesystem.

## Limits and rollback

The path buffer holds 1,024 bytes including termination; normalization reserves one extra byte for ordinary final segments. Windows may reject shorter names. The inventory has separate UTF-16 and output limits. Not a general UNC, device, extended-path, short-name or long-path implementation. The old non-dispatched mkdir helper, internal process NUL stream, plugins, logs and DLL paths are outside this dispatcher. Do not infer a guarantee for every descendant encountered during recursive deletion or all possible device aliases. Revert the source and matching private Types/CLI together; never mix the interim narrow-root inventory with the new resolver.
