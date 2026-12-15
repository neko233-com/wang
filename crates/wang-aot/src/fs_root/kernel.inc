/* Single-graph FS translation unit, after
 * the existing decoder, arena, Task/Resume records, registry, TLS and
 * service handle slots. Replaces (does not accompany) the old scheduler.
 * No process entry, root grant issuance, public symbol or object selection.
 * Only the checked startup can issue this kernel an authority. */
#if !defined(WANG_FS_ROOT_ENTRY_V1) || defined(FS_DEADLINE_MAX_COUNT) || \
    !defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_M_X64) || \
    !defined(_MSC_VER) || defined(__cplusplus)
#error "checked FS kernel requires exclusive ordinary Win64 x64 C storage"
#endif

#include "../deadline_queue.inc"
#include "types.inc"
#include "executor.inc"
#include "graph.inc"
#include "turn.inc"
#include "service.inc"
static WkRequest wk_request_owned_locked(WkTask *task, WkI64 token, WkBatch *batch);
static int wk_root_exits_paid_locked(void);
#include "../fs_root_authority.inc"
#include "exit.inc"
#include "terminal.inc"
#include "invoke.inc"
#include "receiver.inc"
#include "entry.inc"
#include "deadline.inc"
