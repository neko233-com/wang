## Decisions

Reuse the checked symbol, exact source token ranges, overlay checker and
snapshot reread already required for single-file patch output. Sort changed
files by their exact portable package-relative paths. Use the same per-file
render checks and one shared 256 KiB private buffer. Publish only a complete
buffer after every file succeeds and the final graph and snapshot pass.
A stdout I/O failure does not imply atomic delivery to the receiver.

## Compatibility

Without the option, a multi-file rename still refuses patch export; the
existing single-file bytes and diagnostic contract do not change. JSON plan,
find-usages and single-document editor operations keep their existing APIs.
