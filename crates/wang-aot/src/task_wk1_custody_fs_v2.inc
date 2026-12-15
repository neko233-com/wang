/* INACTIVE: WK1 FS custody v2, ordinary captured Join only. Same TU
 * after task_wk1_turn_fs_v1.inc. Reuse its actual enter/leave/return
 * primitives, NOT its submitter, stack-only pending batch or receivers.
 * There is no way to recover this record from a V1 pending stack address.
 * The two V1 fault declarations must stay unresolved on that old path.
 *
 * Integration requires the single shared kernel to thread the statically
 * typed submit operation through its ONE ordinary ready flush. No call to
 * the old bare submitter (even for descendants) or separate graph here.
 * The adapter supplies the operation, never a Wang argument or runtime
 * selection. This declaration is a required integration edge, not a stub.
 */
#if !defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64) || \
    defined(WANG_PRIVATE_SERIAL_I32_V1) || defined(WANG_FS_OWNED_PACKET_V1) || \
    defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2)
#error "WK1 custody v2 requires the ordinary freestanding Win64 x64 MSVC TU"
#endif

typedef WkSubmission (*WkJoinSubmitV2)(WkWork work, WkPrepared *prepared);
static WkPhaseV1 wk_run_with_submit_v2(const WkReceiverV1 *r, WkBorrowV1 ref,
                                       WkPhysicalV1 *receipt, WkBatch *pending,
                                       WkJoinSubmitV2 submit_locked);
static WkSubmission wk_exec_submit_locked_v2(WkWork work, WkPrepared *prepared);

/* Provisional private physical budget only. This is NOT a public
 * concurrency promise or a result inferred from the 256 logical frame
 * tickets. Old epilogues can overlap rearm of the SAME frame.
 * One POD is enrolled before each CreateThread. After acceptance the OS
 * start argument is its exclusive transfer; no other access until a
 * permanent fault is published under G. No map or lookup by ID / HANDLE.
 * An occupied record is never lent to a replacement worker.
 */
enum { WK_FS_CUSTODY_LIMIT_V2 = 512 };
typedef enum {
    WK_FS_V2_IN_FLIGHT, WK_FS_V2_HELD_TURN, WK_FS_V2_HELD_BATCH
} WkFsCustodyKindV2;
typedef enum {
    WK_FS_V2_UNCONFIRMED, WK_FS_V2_NOT_DETACHED,
    WK_FS_V2_CLOSE_FAILED, WK_FS_V2_CLOSED
} WkFsPhysicalV2;

typedef struct WkFsCustodyV2 WkFsCustodyV2;
struct WkFsCustodyV2 {
    WkFsCustodyV2 *next;       /* quarantine only; never a ready link */
    WkBatch pending;           /* original, not a copied list or a stack pointer */
    WkStampV1 stamp;
    fs_handle retained;        /* identity evidence only, NEVER close by value */
    WkWork work;               /* start transfer OR unspent fault only */
    fs_resume_entry entry;
    WkI64 pc;
    WkDelivery delivery;
    WkFsCustodyKindV2 kind;
    WkPhaseV1 phase, result;
    WkPathV1 path;
    WkStatus first, cleanup, physical;
    WkFsPhysicalV2 observation;
    WkProofV1 proof;
    int pending_cancel, binding_open;
};
typedef char WkFsCustodyFitsV2[sizeof(WkFsCustodyV2) <= 256 ? 1 : -1];

/* G only. The quarantine has no consume path. It owns unresolved
 * obligations, not permission to retry, drop, publish or alter the graph.
 * A future drain must reject unresolved custody, even if the graph's own
 * counters are zero. An empty custody set does not attest to OS exit.
 * First held record latches future v2 submissions off under this same G;
 * current owners can still settle. No reset, release or recovery owner
 * exists. Observer wiring, an explicit fault policy and a common no-wrap
 * worker ID rule (including old raw writers) still block activation. */
static unsigned wk_fs_outstanding_v2;
static WkFsCustodyV2 *wk_fs_quarantine_v2;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
/* G-only value receipts: publish the association before worker admission
 * and retire by stamp only. Never recover ownership via a spent turn. */
static void wk_root_bound_locked_v2(WkTask *, WkStampV1, WkDelivery);
static void wk_root_returned_locked_v2(WkStampV1);
#endif

static int wk_fs_custody_busy_locked_v2(void) {
    return wk_fs_outstanding_v2 != 0 || wk_fs_quarantine_v2 != 0;
}

/* Same synchronous receiver after the kernel has returned. The caller
 * supplies the actual live turn and receipt. Observe ONLY their scalar
 * fields and the address comparison; never copy receipt.ref or read any
 * old T/F here. An attempted but unsuccessful close stays uncertain. */
static WkFsPhysicalV2 wk_fs_observe_v2(const WkFsCustodyV2 *slot,
                                       const WkTurnV1 *live,
                                       const WkPhysicalV1 *receipt) {
    if (receipt->ref.live != live || receipt->ref.stamp.incarnation != slot->stamp.incarnation ||
        receipt->ref.stamp.ordinal != slot->stamp.ordinal || !slot->retained ||
        receipt->thread != slot->retained) return WK_FS_V2_UNCONFIRMED;
    if (receipt->proof == WK_V1_HANDLE_CLOSED && receipt->status.site == WK_SITE_OK &&
        receipt->status.source == WK_NONE && !receipt->status.code && !receipt->status.has_code)
        return WK_FS_V2_CLOSED;
    if (receipt->proof == WK_V1_NO_PROOF && receipt->status.site == WK_SITE_CLOSE)
        return WK_FS_V2_CLOSE_FAILED;
    return WK_FS_V2_UNCONFIRMED;
}

/* Sole receiver of this record, never called directly. The physical
 * submitter holds G through publication. No access to raw before G.
 * The record is kept outside the callback stack, but is NEVER an
 * activation lease and is not usable by another dispatcher. */
static fs_dword wk_fs_receive_v2(fs_ptr raw) {
    WkTurnV1 live = {0};
    WkPhysicalV1 receipt = {0};
    fs_heap_enter();
    WkFsCustodyV2 *slot = raw;
    const WkStampV1 issued = slot->stamp;
    fs_handle retained = slot->retained;
    const WkReceiverV1 r = {&r, &live, issued, slot->work, slot->entry,
                            slot->pc, issued.incarnation, slot->delivery, retained};
    WkBorrowV1 ref = {&live, issued};
    /* Move T/F to the stack while the frame is still exclusively ours.
     * Do not leave stale aliases in the record across take/rearm/free. */
    slot->work.kind = WK_NO_WORK;
    slot->work.task = 0;
    slot->work.frame = 0;
    slot->entry = 0;
    int begun = slot->kind == WK_FS_V2_IN_FLIGHT && wk_turn_begin_locked_v1(&r, ref);
    fs_heap_leave();

    WkPhaseV1 result = begun ?
        wk_run_with_submit_v2(&r, ref, &receipt, &slot->pending, wk_exec_submit_locked_v2) :
        WK_V1_MISMATCH;
    /* No G or Q across the kernel call. It owns exactly this original
     * pending batch while running and returns it without retaining a
     * pointer. Neither publication nor a zero status alone certifies R. */
    WkFsPhysicalV2 physical = wk_fs_observe_v2(slot, &live, &receipt);
    if (live.first.site != WK_SITE_OK) wk_exec_note(live.first);
    if (live.cleanup.site != WK_SITE_OK) wk_exec_note(live.cleanup);
    fs_heap_enter();
    if (begun && live.phase == WK_V1_SPENT && result == WK_V1_SPENT &&
        slot->kind == WK_FS_V2_IN_FLIGHT && wk_fs_outstanding_v2 &&
        issued.incarnation == slot->stamp.incarnation && issued.ordinal == slot->stamp.ordinal &&
        retained == slot->retained && physical == WK_FS_V2_CLOSED &&
        !wk_fs_pending_v1(&slot->pending)) {
        /* Sole post-accept recycle point, after this exact R AND N. */
        --wk_fs_outstanding_v2;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
        wk_root_returned_locked_v2(issued);
#endif
        fs_free_unlocked(slot);
        fs_heap_leave();
        return 0;
    }

    /* The record was already enrolled. No allocation or traversal here.
     * Preserve even an unsupported head, a whole suffix, a discard chain,
     * or an empty batch with an inconsistent acknowledgement. No second
     * dispatcher, no attempt to validate by dereferencing an unknown head. */
    slot->phase = live.phase;
    slot->result = result;
    slot->path = live.path;
    slot->first = live.first;
    slot->cleanup = live.cleanup;
    slot->physical = receipt.status;
    slot->proof = receipt.proof;
    slot->observation = physical;
    slot->pending_cancel = live.pending;
    slot->binding_open = live.lease.open;
    if (live.phase == WK_V1_SPENT || result == WK_V1_SPENT) {
        /* No old r/work, task, frame, entry, TLS, or freed node access.
         * The kernel must attest via both phase and result. Even a
         * disagreement gives no right to recover an old alias.
         * slot->pending is the sole owner of any remaining chains. */
        slot->kind = WK_FS_V2_HELD_BATCH;
    } else {
        /* The kernel guarantees no graph transfer before SPENT. Restore
         * original ownership, not a new lease. Even a confirmed physical
         * close does not pay the frame ticket or the parent's debt. */
        slot->kind = WK_FS_V2_HELD_TURN;
        slot->work = r.work;
        slot->entry = r.entry;
        if (physical == WK_FS_V2_UNCONFIRMED && !receipt.ref.live &&
            !receipt.ref.stamp.incarnation && !receipt.ref.stamp.ordinal &&
            !receipt.thread && receipt.proof == WK_V1_NO_PROOF &&
            receipt.status.site == WK_SITE_OK && receipt.status.source == WK_NONE &&
            !receipt.status.code && !receipt.status.has_code && r.thread && r.work.task &&
            r.work.task->worker_id == r.worker_id && r.work.task->thread == r.thread)
            slot->observation = WK_FS_V2_NOT_DETACHED;
    }
    if (slot->first.site == WK_SITE_OK) {
        slot->first = wk_first_status(receipt.status, wk_fs_contract());
        wk_exec_note(slot->first);
    }
    slot->next = wk_fs_quarantine_v2;
    wk_fs_quarantine_v2 = slot;
    /* Do not decrement outstanding, logical pending or any other charge. */
    fs_heap_leave();
    return 1;
}

/* Already approved, unlinked, ordinary ready frame under G. This is a
 * physical transfer, not a second logical registration. Check all gates
 * BEFORE starting; no assignment of a task ID, activation or owner from
 * the queue. Refusal leaves Prepared and the original frame to the caller. */
static WkSubmission wk_exec_submit_locked_v2(WkWork work, WkPrepared *prepared) {
    WkSubmission out = {0, wk_fs_contract()};
    if (!prepared || prepared->kind != WK_RESUME || prepared->node ||
        fs_task_tls == 0xffffffffu || !wk_fs_delivered_locked(work) ||
        work.task->thread || fs_next_worker_id < 2 ||
        fs_next_worker_id == 0x7fffffffffffffffll) return out;
    /* A retained fault prevents new admission. Existing owners are not
     * cancelled; the caller must still dispose any unaccepted ready work. */
    if (wk_fs_quarantine_v2 || wk_fs_outstanding_v2 >= WK_FS_CUSTODY_LIMIT_V2) {
        out.status = wk_fault(WK_SITE_QUEUE, WK_INTERNAL, 0, 0);
        return out;
    }

    /* Small POD exception: original FS allocator, already under G. Never
     * use a locking wrapper here or allocate while transferring a fault. */
    WkFsCustodyV2 *slot = fs_alloc_raw_unlocked(sizeof(*slot), 1);
    if (!slot) {
        out.status = wk_fault(WK_SITE_ALLOC, WK_WIN32, 0, 0);
        return out;
    }
    wang_memset(slot, 0, sizeof(*slot));
    ++wk_fs_outstanding_v2;
    slot->work = work;
    slot->entry = work.frame->entry;
    slot->pc = work.frame->pc;
    slot->delivery = work.frame->delivery;
    slot->stamp = wk_next_stamp_v1(fs_next_worker_id, 0);

    /* The original x64 FS CreateThread declaration uses an fs_ptr start
     * slot. Its actual worker receives only the enrolled non-stack POD. */
    fs_handle handle = CreateThread(0, 0, (fs_ptr)wk_fs_receive_v2, slot, 0, 0);
    if (!handle) {
        out.status = wk_fs_last(WK_SITE_THREAD);
        --wk_fs_outstanding_v2;
        fs_free_unlocked(slot);
        return out;
    }
    slot->retained = handle;
    work.task->thread = handle;
    work.task->worker_id = fs_next_worker_id++;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    wk_root_bound_locked_v2(work.task, slot->stamp, slot->delivery);
#endif
    prepared->kind = WK_NO_WORK;
    out.accepted = 1;
    out.status = wk_ok();
    return out;
}
