/* Closed Win64 production-object role. This alternate TU is never selected
 * by the normal FS manifest or any public build path. No defined main. */
#if !defined(_MSC_VER) || !defined(_M_X64)
#error private deadline FS object requires MSVC x64
#endif
#if defined(WANG_PRIVATE_TIMER_PROBE) || defined(WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE) || \
    defined(WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE) || defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
#error compile the production object without external test-probe defines
#endif
#define WANG_FREESTANDING 1
#define WANG_WIN64_TYPED_DEADLINE_FS_OBJECT 1
/* TU-local names for the exact existing resume/retire/child integration.
 * They do not enable the timer latch, old C body or probe counters. */
#define WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE 1
#define WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT 1
#define FS_AUTHORED_ROLE(name) wang_typed_deadline_win64_##name
#include "runtime.c"
#include "typed_deadline_authored_entry_fs.inc"
