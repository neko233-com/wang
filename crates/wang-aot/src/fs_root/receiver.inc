/* One receiver for one accepted ready transfer. A failed stamp/notice
 * proof after CreateThread is a real accepted obligation. Never run its
 * body or route it back through the pre-admission disposal path. */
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
    int begun = slot->kind == WK_FS_V2_IN_FLIGHT && slot->first.site == WK_SITE_OK &&
        fs_root_v1.f == FR_FLIGHT && fs_root_v1.turn.incarnation == issued.incarnation &&
        fs_root_v1.turn.ordinal == issued.ordinal && wk_root_frame_locked(&slot->pending, r.work.frame) &&
        wk_turn_begin_locked_v1(&r, ref);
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
        !wk_fs_pending_v1(&slot->pending) && fsra_returned_locked(slot, &live, result, &receipt)) {
        /* Sole post-accept recycle point, after this exact R AND N. */
        --wk_fs_outstanding_v2;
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
    slot->first = wk_first_status(slot->first, live.first);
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
static WkSubmission wk_exec_submit_locked_v2(WkWork work, WkPrepared *prepared,
                                               const WkBatch *notice) {
    WkSubmission out = {0, wk_fs_contract()};
    if (!prepared || prepared->kind != WK_RESUME || prepared->node ||
        !wk_deadline_counts_locked() || fs_live_resume != 1 ||
        !wk_root_frame_locked(notice, work.frame) || wk_batch_pending(notice) ||
        (fs_root_v1.f != FR_POST && fs_root_v1.f != FR_PARKED) ||
        !fs_root_v1.timer->done || work.frame->delivery != wk_arm_choice(fs_root_v1.timer, 0, 0).delivery ||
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
    prepared->kind = WK_NO_WORK;
    out.accepted = 1;
    if (fsra_dispatched_locked(slot)) {
        out.status = wk_ok();
    } else {
        /* The worker is still behind G. Preserve BOTH owners until the
         * actual receiver can take fault custody, not a new admission. */
        slot->first = out.status;
    }
    return out;
}
