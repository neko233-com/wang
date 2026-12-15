/* Deliberately UNLINKABLE: FS syntax, COFF and dependency audit only.
 * This fixture must be a standalone /TC /c input. Never include it from
 * a runtime, install its object, or resolve its five missing operations.
 * See docs/win64-private-task-kernel/fs-compile.md for the sign-off gates.
 */
#if !defined(WANG_WK1_FS_COMPILE_ONLY) || WANG_WK1_FS_COMPILE_ONLY != 1 || \
    !defined(_MSC_VER) || !defined(_WIN64) || !defined(_M_X64) || defined(__cplusplus) || \
    defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    defined(WANG_PRIVATE_SERIAL_I32_V1) || defined(WANG_FS_OWNED_PACKET_V1) || \
    defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2) || \
    defined(WANG_PRIVATE_TIMER_PROBE) || defined(WANG_PRIVATE_LOCAL_IO_PROBE)
#error "Private WK1 compile-only fixture: ordinary MSVC x64 C only"
#endif

/* Keep the real FS declarations, registry, terminal cascade, checked
 * decoder and legacy reactor exactly once. No application entry point. */
#define WANG_FREESTANDING 1
#define main wk1_fs_missing_program
#define mainCRTStartup wk1_fs_not_a_startup
#define __ImageBase wk1_fs_not_an_image
#include "../../src/runtime.c"
#undef __ImageBase
#undef mainCRTStartup
#undef main

#include "../../src/task_wk1_types.inc"
#include "../../src/task_wk1_api.inc"
#include "../../src/task_wk1_decisions.inc"
#include "../../src/task_exec_fs.inc"
#include "../../src/task_wk1_graph.inc"
#include "../../src/task_wk1_ready.inc"
#include "../../src/task_channel_win64.inc"
#include "../../src/task_wk1_channel_ops.inc"
#include "../../src/task_wk1_channel_owner.inc"
#include "../../src/task_wk1_turn_v1.inc"
#include "../../src/task_wk1_turn_fs_v1.inc"
#include "../../src/task_wk1_invoke_v1.inc"
#include "../../src/task_wk1_custody_fs_v2.inc"

/* No task_wk1_deadline.inc: replacing the old reactor is a separate cut.
 * Forward only the missing, actually referenced static operations. Nothing
 * consumes arguments, invents a disposition or provides a return value.
 * Force an unresolved link even if unused code is eliminated at link time. */
#pragma comment(linker, "/include:wk1_compile_requires_wk_run_with_submit_v2")
extern void wk1_compile_requires_wk_run(WkWork, WkI64);
extern void wk1_compile_requires_wk_deadline_run(void);
extern void wk1_compile_requires_wk_fs_hold_turn_v1(const WkReceiverV1 *, WkPhaseV1,
                                                     const WkPhysicalV1 *, WkBatch *);
extern void wk1_compile_requires_wk_fs_hold_batch_v1(WkBatch *, WkStatus, WkStatus,
                                                      WkStatus, WkPhaseV1);
extern WkPhaseV1 wk1_compile_requires_wk_run_with_submit_v2(const WkReceiverV1 *, WkBorrowV1,
                                                           WkPhysicalV1 *, WkBatch *, WkJoinSubmitV2);
static void wk_run(WkWork work, WkI64 worker_id) {
    wk1_compile_requires_wk_run(work, worker_id);
}
static void wk_deadline_run(void) {
    wk1_compile_requires_wk_deadline_run();
}
static void wk_fs_hold_turn_v1(const WkReceiverV1 *r, WkPhaseV1 result,
                               const WkPhysicalV1 *receipt, WkBatch *pending) {
    wk1_compile_requires_wk_fs_hold_turn_v1(r, result, receipt, pending);
}
static void wk_fs_hold_batch_v1(WkBatch *pending, WkStatus first, WkStatus cleanup,
                                WkStatus physical, WkPhaseV1 result) {
    wk1_compile_requires_wk_fs_hold_batch_v1(pending, first, cleanup, physical, result);
}
static WkPhaseV1 wk_run_with_submit_v2(const WkReceiverV1 *r, WkBorrowV1 ref,
                                       WkPhysicalV1 *receipt, WkBatch *pending,
                                       WkJoinSubmitV2 submit_locked) {
    return wk1_compile_requires_wk_run_with_submit_v2(r, ref, receipt, pending, submit_locked);
}

/* Typed object roots for the real callers, not the missing operations.
 * No calls or casts. Check relocations, not just the presence of names. */
WkTask *(*const wk1_fs_register)(fs_resume_entry, WkI64, WkU64, WkU64, const WkI64 *) =
    wk_register_captured;
WkStatus (*const wk1_fs_service)(void) = wk_service_start_locked;
WkJoinSubmitV2 const wk1_fs_turn = wk_exec_submit_locked_v1;
WkJoinSubmitV2 const wk1_fs_custody = wk_exec_submit_locked_v2;
WkStatus (*const wk1_fs_publish)(WkChannelOwner *, WkI64) = wk_channel_publish;
WkChannelResult (*const wk1_fs_exchange)(WkChannelRef, WkI64, int, int) = wk_published_exchange;
WkStatus (*const wk1_fs_close)(WkChannelRef) = wk_published_close;
WkPairResult (*const wk1_fs_pair)(WkChannelRef, WkChannelRef, WkTask *, WkU32) =
    wk_published_pair_turn;
WkStatus (*const wk1_fs_withdraw)(const WkChannelOwner *, WkChannelRef) = wk_channel_withdraw;
WkStatus (*const wk1_fs_reap)(WkChannelOwner *, WkChannelRef, int *) = wk_channel_try_reap;
