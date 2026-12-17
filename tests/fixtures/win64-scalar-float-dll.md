# Win64 typed scalar float DLL (prospective fixture)

Use only the checked-in C and Wang inputs from the same staged source tree.
In a fresh owned local stage compile one AMD64 C11 DLL with the pinned x64
MSVC toolchain, `/nologo /TC /std:c11 /W4 /WX /O2 /fp:precise /MT /LD`.
Keep the object/import library and temporary outputs outside the live DLL
directory; no installation or network. The DLL must have the four exact
named non-forwarded exports in the C file. Record its raw size and SHA-256
and retain a read handle that denies both writes and replacement during all
consumers. No alternate DLL or library search fallback is part of this test.

Replace the one quoted template token with a properly Wang-quoted absolute
local disk path to that exact held DLL (escape the backslashes; no UNC
or relative path). Pin the rendered source and keep it identical for three
ordinary, independent bounded Windows Jobs:

1. Real CLI source VM run.
2. Run a separately built ABI2 server archive in a fresh home with neither
   source nor manifest present, preserving the unchanged absolute DLL path.
3. Build the stock plugin-free self-linked Win64 program, verify the PE
   before execution, and run it from an independent source-free directory
   with the same absolute DLL still held. This is dynamic lookup, not a new
   static import.

Each selected consumer should return 0, empty stderr (apart from the normal
cold archive installation notice), and exactly `win64 scalar float ffi: ok`
plus one LF on stdout. Verify dual EOF and natural final Job Active=0. Stage,
hash and clean only owned inputs and outputs; no rebuild is needed for an
unchanged dependent route.

The four assertions discriminate f32 and f64 zero-argument result widths,
including negative zero, plus f32-to-f64 and f64-to-f32 one-argument
calls. The last passes the next binary64 number above one, so using a
binary32 input loses the condition. Do not infer support for general
mixed/stack arguments, C layouts, NaN payloads, callbacks, or unloading.
