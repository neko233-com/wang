## Why

The game-save path in `fs.write_text_atomic` also serves the order report's `-o` path. On Windows x64 the current native bridge uses a truncating write to a guessed sibling, omits missing parent creation and flushing, then unlinks by pathname on a failed replacement. That does not implement the staged-write contract of stdlib-fs R3/R11/R12. The interpreter already creates parents, uses create-new, writes and syncs before rename.

## What changes

Make only the native Windows atomic text primitive stage exclusively in the checked destination directory and retain its own handle until commit or disposal. Test the public Wang wrapper and the underlying error envelope with local scratch files. Document that a post-commit close error is not a failed replacement.

## Impact

No syntax, API, VM, permission, async, lock or stream-table change. The native bridge requires a matching private Types COFF and default CLI before measurement. This does not sign off all of E04 or R3.
