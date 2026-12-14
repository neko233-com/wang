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
