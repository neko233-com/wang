## Why

Unused ELF and Mach-O byte writers and an unimplemented ELF-link stub were
compiled into the native package but never reached a production link. Their
header-only tests and current docs confused demos with supported toolchains.

## What changes

- Remove the two unused private modules and their obsolete header fixtures.
- Make the current Windows x86-64 COFF/PE32+ boundary explicit.
- Verify production ELF/Mach-O relocatable object generation directly.
- Remove an unreferenced C type mapper, with no ABI or routing changes.

## Impact

No user-facing requirement changes. Keep native Windows hosted override,
Linux static musl hosted linking, Darwin hosted linking, cross target selection,
C runtime building, runtime cache, and dependency pruning as-is.
