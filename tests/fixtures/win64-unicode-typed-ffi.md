# Typed Win64 Unicode DLL fixture

Compile the C fixture as a single Windows x64 DLL, with one plain named
`wang_ffi_unicode_probe` export. Stage and hold the measured file at
`runtime/wang_w154_<U+6D4B><U+1F680>.dll` (actual characters, not escapes);
no ASCII alias or second DLL may be staged. These arguments exercise both
BMP and supplementary code points. The fixture is local and never downloads
or opens an unrelated library.

Set `WANG_TEST_WIN64_UNICODE_FFI_DIR` to the absolute private parent and
`WANG_TEST_WIN64_UNICODE_FFI_DLL_SHA256` to the independently measured DLL
hash. Run exact opt-in cases in separate roots/processes:

- `checked_vm_calls_the_exact_wide_named_scalar_dll`: actual checked VM
  resolves the single export and checks two signed scalar calls and exact
  host output.
- `checked_native_links_the_exact_wide_loader_for_the_scalar_dll`: ordinary
  Win64 linker emits the isolated `linked-wide` executable without running it.
  Check the typed COFF edge; the actual PE must import `LoadLibraryW` and
  `MultiByteToWideChar`, not `LoadLibraryA`. Run the resulting PE separately,
  from a fresh source-free working directory with the same staged DLL held.

Expected stdout is exactly `win64 typed unicode ffi: ok` followed by LF,
empty stderr and rc0. The test also checks the second call to the same
module/name. Neither case establishes unload, general Unicode export names,
untested platforms, or changes to raw `Ptr.Resolve`.
