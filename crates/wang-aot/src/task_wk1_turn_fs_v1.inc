/* INACTIVE WK1 Turn v1 FS adapter, ordinary captured Join only.
 * Same TU after task_exec_fs.inc and task_wk1_turn_v1.inc. Do not wire
 * the frozen trampoline or enter/leave/return hooks around these: those
 * hooks do not own this receiver. No raw entry, deadline, case or serial
 * admission; no change to the published ABI, imports, or worker model.
 *
 * The shared kernel owns claim/body, final cancellation, take, rearm,
 * dispose, terminal publication and flushing. Only these physical hooks
 * set/clear the OS binding and retire the HANDLE. All callers must already
 * be initialized. Do not compose with the original ready/submit route.
 */
#if !defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 Turn v1 FS requires the freestanding Win64 x64 MSVC TU"
#endif

static WkPhaseV1 wk_run_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                           WkPhysicalV1 *receipt, WkBatch *pending);

/* Mandatory future synchronous owners, NOT optional callbacks or stubs.
 * A call may return only after the entire outstanding obligation has
 * transferred into actual owner storage. No stack address (including in
 * receipt.ref), turn, authority or permission to repeat a close escapes.
 * Keep first/cleanup and actual close status separately. No note, timeout,
 * thread exit code or empty TLS settles a debt. No activation until these
 * are defined and proved for the same graph and dispatcher.
 *
 * Before take: preserve the original admitted frame, physical evidence,
 * any remaining batch and actual uncertainty. Never treat an unconfirmed
 * resource as free or use a still-attached handle by inference.
 * After take: NO old task/frame/receiver; transfer only the actual remaining
 * chains and value diagnostics, even when the old frame was rearmed.
 */
static void wk_fs_hold_turn_v1(const WkReceiverV1 *r, WkPhaseV1 result,
                               const WkPhysicalV1 *receipt, WkBatch *pending);
static void wk_fs_hold_batch_v1(WkBatch *pending, WkStatus first, WkStatus cleanup,
                                WkStatus physical, WkPhaseV1 result);

/* Called unlocked, only by this receiver's synchronous kernel. No reentry
 * or callback between checking the empty slot, setting it and verifying it.
 * wk_exec_current uses the one real fs_task_tls and distinguishes a failed
 * TlsGetValue from a successful empty read. Never erase a foreign binding. */
static WkPhaseV1 wk_exec_enter_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_ENTERING)) return WK_V1_MISMATCH;
    fs_heap_enter();
    int valid = wk_turn_record_locked_v1(r, 0, 0);
    fs_heap_leave();
    if (!valid) return wk_turn_fault_v1(r, ref, WK_V1_ENTERING, wk_fs_contract(), wk_ok());

    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current)
        return wk_turn_entered_v1(r, ref, WK_V1_UNKNOWN, current, status, wk_ok());

    if (!TlsSetValue(fs_task_tls, r->work.task)) {
        WkStatus failed = wk_fs_last(WK_SITE_TLS_SET);
        WkStatus check = wk_exec_current(&current);
        /* No known installation to roll back. Only an actual clean read
         * permits denial with disposal, still after physical hand-back. */
        if (check.site == WK_SITE_OK && current) check = wk_fs_contract();
        return wk_turn_entered_v1(r, ref, check.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                                  current, failed, check);
    }

    status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK && current == r->work.task)
        return wk_turn_entered_v1(r, ref, WK_V1_BOUND, current, status, wk_ok());
    if (status.site == WK_SITE_OK)
        status = wk_fault(WK_SITE_TLS_SET, WK_INTERNAL, 0, 0);
    if (current) return wk_turn_entered_v1(r, ref, WK_V1_UNKNOWN, current, status, wk_ok());

    /* We installed the only value in an empty slot and have not entered
     * user code. Try exactly one rollback. wk_fs_clear sets null AND
     * checks its readback. Success proves clean denial, not a body. */
    WkStatus rollback = wk_fs_clear();
    return wk_turn_entered_v1(r, ref, rollback.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                              0, status, rollback);
}

/* Every successful entry, including a cancelled pre-claim, passes here.
 * Revoke before clearing. After a possible user callback an unreadable or
 * mismatching binding is not safe to erase. Only the exact current task
 * is sampled for cancellation under G; that sample is not a final vote. */
static WkPhaseV1 wk_exec_leave_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_leave_v1(r, ref)) return WK_V1_MISMATCH;
    WkTask *current = 0;
    WkStatus observed = wk_exec_current(&current);
    if (observed.site != WK_SITE_OK || current != r->work.task)
        return wk_turn_left_v1(r, ref, 0, WK_V1_UNKNOWN, current, observed, wk_ok());

    int pending = 0;
    fs_heap_enter();
    if (!wk_turn_record_locked_v1(r, r->live->path == WK_V1_AFTER_CLAIM, 0))
        observed = wk_fs_contract();
    else
        pending = wk_cancel_requested_locked(current);
    fs_heap_leave();

    WkStatus clear = wk_fs_clear();
    return wk_turn_left_v1(r, ref, pending, clear.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                           0, observed, clear);
}

/* G held continuously through the subsequent kernel take. Only this
 * receiver's original, zeroed receipt is an output. Never detach a
 * replacement worker's handle, never retry an uncertain close. */
static WkPhaseV1 wk_exec_return_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                          WkPhysicalV1 *receipt) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_CLOSED) &&
        !wk_turn_matches_v1(r, ref, WK_V1_TAINTED)) return WK_V1_MISMATCH;
    if (!receipt || receipt->ref.live || receipt->ref.stamp.incarnation ||
        receipt->ref.stamp.ordinal || receipt->thread || receipt->proof != WK_V1_NO_PROOF ||
        receipt->status.site != WK_SITE_OK || receipt->status.source != WK_NONE ||
        receipt->status.code || receipt->status.has_code) return WK_V1_MISMATCH;
    WkPhaseV1 phase = wk_turn_retire_locked_v1(r, ref);
    if (phase != WK_V1_RETIRING && phase != WK_V1_RETIRING_TAINTED)
        return WK_V1_MISMATCH;

    /* retire verified live address, stamp, activation, task->worker_id
     * and task->thread == r->thread under this G, and spent the attempt. */
    receipt->ref = ref;
    receipt->thread = r->thread;
    r->work.task->thread = 0;
    if (!CloseHandle(receipt->thread))
        receipt->status = wk_fs_last(WK_SITE_CLOSE);
    else
        receipt->proof = WK_V1_HANDLE_CLOSED;
    return wk_turn_retired_locked_v1(r, *receipt);
}

/* This ordinary receiver must not own a case notification, even an
 * apparently empty claim. Preserve any unexpected batch for its owner. */
static int wk_fs_pending_v1(const WkBatch *pending) {
#if defined(WANG_FS_CASE_LINKED_V2)
    if (pending->notify.head || pending->notify.epoch || pending->notify.id) return 1;
#endif
    return pending->ready || pending->discard;
}

/* Sole receiving end of the CreateThread below. No direct invocation.
 * The submitter holds G across creation AND publication. No dereference
 * of the transferred frame or TLS operation before crossing that barrier.
 * No other thread may rearm this frame before the exclusive take. */
static fs_dword wk_fs_receive_v1(fs_ptr raw) {
    WkTurnV1 live = {0};
    WkPhysicalV1 receipt = {0};
    WkBatch pending = {0};
    fs_heap_enter();
    WkFrame *frame = raw;
    WkTask *task = frame->task;
    WkWork work = {WK_RESUME, task, frame};
    WkStampV1 stamp = wk_next_stamp_v1(task->worker_id, 0);
    fs_handle retained = task->thread;
    const WkReceiverV1 r = {&r, &live, stamp, work, frame->entry, frame->pc,
                            task->worker_id, frame->delivery, retained};
    WkBorrowV1 ref = {&live, stamp};
    int begun = wk_turn_begin_locked_v1(&r, ref);
    fs_heap_leave();

    WkPhaseV1 result = begun ? wk_run_v1(&r, ref, &receipt, &pending) : WK_V1_MISMATCH;
    if (!begun) wk_exec_note(wk_fs_contract());
    if (live.first.site != WK_SITE_OK) wk_exec_note(live.first);
    if (live.cleanup.site != WK_SITE_OK) wk_exec_note(live.cleanup);

    /* After SPENT the old F may have been rearmed or freed. Do not read
     * it, pass the old anchor to a disposer, or use TLS for recovery. */
    if (live.phase != WK_V1_SPENT) {
        wk_fs_hold_turn_v1(&r, result, &receipt, &pending);
        return 1;
    }
    /* Recheck the original output storage, not a copied status returned
     * by the kernel. The retained handle is now a comparison value only. */
    if (receipt.ref.live != &live || receipt.ref.stamp.incarnation != stamp.incarnation ||
        receipt.ref.stamp.ordinal != stamp.ordinal || receipt.thread != retained ||
        receipt.proof != WK_V1_HANDLE_CLOSED || receipt.status.site != WK_SITE_OK) {
        wk_exec_note(wk_fs_contract());
        result = WK_V1_UNSETTLED;
    }
    if (result != WK_V1_SPENT || wk_fs_pending_v1(&pending)) {
        wk_fs_hold_batch_v1(&pending, live.first, live.cleanup, receipt.status, result);
        return 1;
    }
    return 0; /* this turn handed off; NOT proof of OS exit or graph drain */
}

/* Only a G-locked, checked, exclusively transferred ready owner may submit.
 * No registration or ticket changes. Reject BEFORE launch, preserving
 * Prepared. There is no fallible operation between acceptance and handoff.
 * Like the frozen adapter, use the native FS declaration of CreateThread
 * (the start slot is fs_ptr). Its sole target here has the exact x64 worker
 * signature; no Wang function or different worker ABI is reinterpreted.
 * All writers of the shared physical-ID counter must obey the same no-wrap
 * rule before activation; in particular, legacy raw writers are not proof. */
static WkSubmission wk_exec_submit_locked_v1(WkWork work, WkPrepared *prepared) {
    WkSubmission out = {0, wk_fs_contract()};
    if (!prepared || prepared->kind != WK_RESUME || prepared->node ||
        fs_task_tls == 0xffffffffu || !wk_fs_delivered_locked(work) ||
        work.task->thread || fs_next_worker_id < 2 ||
        fs_next_worker_id == 0x7fffffffffffffffll) return out;

    fs_handle handle = CreateThread(0, 0, (fs_ptr)wk_fs_receive_v1, work.frame, 0, 0);
    if (!handle) {
        out.status = wk_fs_last(WK_SITE_THREAD);
        return out;
    }
    work.task->thread = handle;
    work.task->worker_id = fs_next_worker_id++;
    prepared->kind = WK_NO_WORK;
    out.accepted = 1;
    out.status = wk_ok();
    return out;
}
