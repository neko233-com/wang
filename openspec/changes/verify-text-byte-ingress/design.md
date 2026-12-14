## Context

The strict conversion from a byte buffer or view to a string is not the same as the text returned by a legacy decoder. A binary file may also be invalid as text and still be a valid asset. Existing R2 in stdlib-platform, R12 and R7 in stdlib-fs and B5 in stdlib-bytes apply.

## Goals / Non-Goals

One entry covers valid input and nonfatal failures. One independent process per fatal spelling proves the program did not proceed, without relying on a native test harness to catch a trap. Do not add an input mode, Unicode normalization, a new CSV rule, or an alternative to the incremental decoder.

## Decisions

Check literal expected UTF-8 hex to expose NUL and replacement grouping. Pass ASCII case names rather than Unicode command-line data. Keep malformed spellings in source. Use named scratch files under the ordinary sandbox; do not change grants. Close readers before inspecting the invalid handle. Reuse the same payload for the strict result, byte buffer, lowercase hex and independent chunk tests.

## Risks / Trade-offs

The CLI may report different detailed messages by backend; check the stable operation prefix, exit code and absence of program output. The file error envelope also checks original path and null value. Byte-buffer open errors, OS path/argument code pages, permissions, other platforms and full Unicode text processing require separate evidence. No claim is made about them.

## Migration Plan

No source migration for valid inputs. Use the binary API when replacement would discard information. For a corrected native artifact rebuild from the accepted runtime objects and rerun just this group. Revert the grouped change to roll back.

## Windows x64 build boundary

The runtime script compiles each lane on every run, with or without `-Force`. It writes distinct files, then merges the stack probe into FS. A pull can leave old generated types beside the new tracked FS, and an interrupted rebuild is not an atomic update. Rebuild from one checkout and wait for the whole script to succeed before Cargo.

Share the exact first-prefix selector over the same sorted asset names with the linker. Validate only the selected FS and types for this ownership change using the existing locked object reader. Reject a misplaced, missing, duplicate, weak or non-code definition; an import cannot satisfy the check. A missing companion still produces the existing partial-build warning. This detects the hex owner transition, **not** general object freshness, concurrent writes, a compiler version mismatch or every interrupted build.
