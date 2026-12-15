/* INACTIVE, UNLINKABLE x64 MSVC /TC /c only. See hosted-compile.md.
 * No runtime.c, old pool TLS, FS calls, pretend registry seed or main.
 * The test-only projection is reconstructed outside the checkout from
 * exact source spans by New-Wk1HostedLayout.ps1. Never ship it. */
#if !defined(WANG_WK1_HOSTED_COMPILE_ONLY) || WANG_WK1_HOSTED_COMPILE_ONLY != 1 || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64) || defined(__cplusplus) || \
    !defined(_MT) || defined(_DLL) || defined(_DEBUG) || defined(WANG_FREESTANDING) || \
    defined(WANG_WK1_FS_COMPILE_ONLY) || defined(WANG_PRIVATE_SERIAL_I32_V1) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || \
    defined(WANG_FS_CASE_LINKED_V2) || defined(WANG_PRIVATE_TIMER_PROBE) || \
    defined(WANG_PRIVATE_LOCAL_IO_PROBE)
#error "Standalone ordinary Hosted compile-only fixture needs x64 MSVC C /MT"
#endif

#define _CRT_SECURE_NO_WARNINGS 1
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#include <wk1_hosted_projection.inc>
#include "../../src/task_wk1_types.inc"
#include "../../src/task_wk1_api.inc"
#include "../../src/task_wk1_decisions.inc"
#include "../../src/task_exec_pool_win64.inc"
#include "../../src/task_wk1_graph.inc"
#include "../../src/task_wk1_ready.inc"
#include "../../src/task_channel_win64.inc"
#include "../../src/task_wk1_channel_ops.inc"
#include "../../src/task_wk1_channel_owner.inc"
#include "../../src/task_pool_lifecycle_win64.inc"
#include "../../src/task_wk1_turn_v1.inc"
#include "../../src/task_wk1_invoke_v1.inc"
#include "../../src/task_wk1_turn_pool_v1.inc"
#include "../../src/task_wk1_hosted_entry_v1.inc"

/* The graph's i64 token field is an address word, NOT token storage.
 * The assertions pin this private cut, not a public ABI or live mapping. */
typedef char WkProbeWin64[(sizeof(HANDLE) == 8 && sizeof(uintptr_t) == 8 &&
    sizeof(DWORD) == 4 && sizeof(LONG) == 4 && sizeof(SRWLOCK) == 8 &&
    sizeof(CONDITION_VARIABLE) == 8 && sizeof(INIT_ONCE) == 8) ? 1 : -1];
typedef char WkProbeToken[(sizeof(WkPoolToken) == 4 &&
    sizeof(((WkPoolToken *)0)->marked) == sizeof(LONG) &&
    sizeof(((WkTask *)0)->tok) == 8 && offsetof(WkTask, tok) == 48) ? 1 : -1];
typedef char WkProbeGraph[(sizeof(WkTask) == 128 && sizeof(WkFrame) == 240 &&
    offsetof(WkTask, registry_next) == 120 && offsetof(WkFrame, slots) == 48 &&
    offsetof(WkFrame, delivery) == 232 && sizeof(WkBatch) == 16) ? 1 : -1];
typedef char WkProbeTurn[(sizeof(WkWork) == 24 && sizeof(WkActivation) == 56 &&
    sizeof(WkTurnV1) == 112 && offsetof(WkTurnV1, lease) == 8 &&
    sizeof(WkReceiverV1) == 96 && sizeof(WkPhysicalV1) == 56 &&
    offsetof(WkPoolReceiverV1, receiver) == 0 && sizeof(WkPoolCustodyV1) == 136) ? 1 : -1];
typedef char WkProbeOwner[(sizeof(WkPoolGate) == 16 && sizeof(WkPoolChannel) == 40 &&
    offsetof(WkPoolChannel, ring) == 0 && sizeof(WkLifeSlot) == 56 &&
    sizeof(WkHostV1) == 24 && sizeof(WkPostV1) == 24) ? 1 : -1];

/* The authenticated projection declares the two static operations but
 * imports NO terminal bodies. Force real unresolved references to both
 * edges. Do not satisfy these names with FS token reads or fake returns. */
#pragma comment(linker, "/include:wk1_hosted_requires_fs_task_finish")
extern void wk1_hosted_requires_fs_resume_unindex(FsResume *);
extern void wk1_hosted_requires_fs_task_finish(FsTaskRec *, FsResume **);
static void fs_resume_unindex(FsResume *frame) {
    wk1_hosted_requires_fs_resume_unindex(frame);
}
static void fs_task_finish(FsTaskRec *task, FsResume **ready) {
    wk1_hosted_requires_fs_task_finish(task, ready);
}

/* Individually typed roots for COFF relocations only. No dispatch table,
 * invocation, registration, cancellation, receipt or thread is created. */
WkStatus (*const wk1_hosted_start)(WkHostV1 *, WkU64) = wk_hosted_start_v1;
WkHostJoinV1 (*const wk1_hosted_register)(const WkHostV1 *, fs_resume_entry,
    WkI64, WkU64, WkU64, const WkI64 *) = wk_hosted_register_v1;
WkStatus (*const wk1_hosted_block)(const WkHostV1 *) = wk_hosted_before_block_v1;
WkLifeEnd (*const wk1_hosted_shutdown)(const WkHostV1 *, WkU64) = wk_hosted_shutdown_v1;
void (*const wk1_hosted_collect)(WkBatch *) = wk_collect_cancelled_locked;
void (*const wk1_hosted_finish)(WkTask *, WkBatch *) = wk_finish_locked;
WkStatus (*const wk1_hosted_publish)(WkChannelOwner *, WkI64) = wk_channel_publish;
WkChannelResult (*const wk1_hosted_exchange)(WkChannelRef, WkI64, int, int) = wk_published_exchange;
WkStatus (*const wk1_hosted_close)(WkChannelRef) = wk_published_close;
WkStatus (*const wk1_hosted_withdraw)(const WkChannelOwner *, WkChannelRef) = wk_channel_withdraw;
WkStatus (*const wk1_hosted_reap)(WkChannelOwner *, WkChannelRef, int *) = wk_channel_try_reap;
