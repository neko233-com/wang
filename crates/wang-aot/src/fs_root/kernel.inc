/* Private object-only FS translation unit, after
 * the existing decoder, arena, Task/Resume records, registry, TLS and
 * service handle slots. Replaces (does not accompany) the old scheduler.
 * No process entry, root grant issuance, public symbol or object selection.
 * See openspec/changes/guard-checked-fs-root-entry/kernel.md for provenance. */
#if defined(FS_DEADLINE_MAX_COUNT) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_M_X64) || \
    !defined(_MSC_VER) || defined(__cplusplus) || defined(WANG_PRIVATE_SERIAL_I32_V1) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || \
    defined(WANG_FS_CASE_LINKED_V2) || defined(WANG_PRIVATE_LOCAL_IO_PROBE)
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
