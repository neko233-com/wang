/* Standalone opt-in Win64 MSVC FS fixture object. Never the stock asset.
 * main and the two checked PC callbacks must be supplied by authored
 * Cranelift COFF. No observation below relies on a handwritten user body. */
#if !defined(_MSC_VER) || !defined(_M_X64)
#error private Win64 typed deadline fixture requires MSVC x64
#endif
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE 1
#define WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT 1
#define FS_AUTHORED_ROLE(name) wang_private_deadline_fixture_##name
#include "../../src/runtime.c"
#include "../../src/typed_deadline_authored_entry_fs.inc"
