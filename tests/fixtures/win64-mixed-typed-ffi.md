# Win64 typed mixed-width FFI witness (source only)

This private fixture verifies the normal Win64 native typed extern adapter
against a locally authored, independently compiled C DLL. It neither changes
the language/ABI nor admits the native subset in the interpreter.

- Fixture inputs: tests/fixtures/win64-mixed-typed-ffi.c and .wang.
- VM test: wang-aot integration target win64_mixed_ffi, exact
  checked_vm_refuses_mixed_width_dll_before_binding. In-process only, no
  DLL, linking, subprocess, or stdout. It binds the authored template to an
  absent absolute path and requires E_FFI_VM_ABI for the multi-argument
  signature, not a resolver/missing-library error.
- Native LinkOnly: same integration target, ignored exact
  checked_native_mixed_width_dll_links_one_ordinary_win64_image.
  It checks the held producer DLL and emits a COFF and PE using the public
  checked source builder and the ordinary in-tree no-plugin Win64 linker.
  It neither imports the fixture DLL statically nor executes that DLL or PE.

## Prospective local Windows validation

Use a fresh owned FOSHAN receipt bank and the pinned x64 MSVC C11 toolchain.
After fixture source admission, one bounded compiler/linker Job builds the
C DLL with /nologo /TC /std:c11 /W4 /WX /O2 /MT /LD /Brepro to its exact absolute
path in the fresh bank's runtime directory. Use /Fo and /link /IMPLIB:... for
object and import library outputs in a separate compile directory. The
runtime directory contains only wang_w152_mixed_ffi.dll. Require the three
exact exports and binary receipt, not an installed library, shim, or fallback.

Build only the wang-aot integration harness with Cargo --no-run; do not
rebuild or use the stock CLI for this witness. After the actual DLL and
Rust receipts qualify, use the owned Job runner with one exact scope per
process. The ignored LinkOnly scope receives two explicit fixture inputs:
WANG_TEST_WIN64_MIXED_FFI_LINK_DIR (the fresh parent of runtime and linked)
and WANG_TEST_WIN64_MIXED_FFI_DLL_SHA256 (the approved real C DLL's SHA-256).
It emits one win64-mixed-ffi-link/1 marker binding raw template, rendered
source, actual DLL, authored COFF and PE. The ordinary resolver edges are
measured in the COFF; LoadLibraryA, GetProcAddress and WriteFile must be
actual PE imports. The fixture's DLL is not a PE import.

A separately authorized native run then holds the exact approved DLL and
PE against replacement. Run the physical PE once without args or stdin
in a fresh directory containing no Wang source and no alternate DLL. The
absolute DLL literal in the linked image must point to that same held DLL.
Require native exit 0, empty stderr, both EOF, natural zero active Job
members, and exactly one LF-terminated line:

    win64 mixed-width ffi: 8 slots, signed/float returns

The mask checks eight distinct signed, unsigned and floating arguments in
register and stack positions; separate returns check sign extension from
int8 and promotion from float32. This does not qualify arbitrary DLLs,
callbacks, pointer layouts, loader-cache unloading, or other targets.
