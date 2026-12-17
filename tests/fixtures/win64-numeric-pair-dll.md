# Win64 typed numeric pair DLL (prospective fixture)

Use the checked-in C and Wang source from the exact candidate. In one fresh
owned Windows stage use the pinned x64 MSVC for an AMD64 C11 DLL:
`/nologo /TC /std:c11 /W4 /WX /O2 /fp:precise /MT /LD`. Nothing is installed.
Keep the object/import library outside the live DLL directory. Measure the
DLL by raw size, identity and SHA-256; require precisely the six named
non-forwarded exports in the C source. Keep a read handle that denies
writes/replacement until all consumers have retired.

Substitute the single quoted template token with the exact held regular-file
DLL's Wang-escaped, absolute local drive path. No UNC path, search fallback,
or separately edited source copy. Use the same pinned rendered source for:

1. The real CLI source VM.
2. An independently generated ABI2 server archive after removing loose source
   and manifest from the fresh execution directory/home.
3. A stock plugin-free self-linked Win64 PE, using the unchanged approved
   native runtime roles, from another source-free execution directory.

One bounded Job per consumer: natural rc0, physical stdout/stderr EOF,
Active=0, exact `win64 numeric pair ffi: ok` plus one LF on stdout, and
empty stderr apart from the ordinary cold archive install notice. Reuse the
held DLL, archive and PE across checks where unchanged; no W152 replay.
Measure exact candidate and same-profile baseline CLI PE total bytes, raw
and virtual `.text` sizes and the deltas, using matching toolchain, profile
and runtime-role inputs. Also compare PE import names/ordinals (including
delay-load, if present) for the CLI and this standalone PE against their
matched prior ordinary shapes. No new OS imports or static dependency on
the fixture DLL is expected. If the matching baseline binary is unavailable,
report that the size/import comparison remains unmeasured, not an estimate.
Do not claim zero size cost from the number of source instantiations.

The calls separate int/float and float/uint positions, binary32 vs binary64
slots, signed zero and the next binary64 step above one, two integer slots
with high unsigned and negative signed bits, a real void result and its
visible side effect. Inert-provider tests exercise all admitted two-slot
type shapes and reject bad first/second values, count and unsupported slots
before lookup. A separate ordinary VM hot test rejects a valid pair call
before binding and proves the old generation survives. These checks do not
authorize three slots, pointer/borrowed pairs, foreign callbacks, C aggregate
layout, variadics, native-worker calls or targets other than Win64 MSVC.
