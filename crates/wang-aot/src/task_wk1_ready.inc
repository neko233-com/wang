/* Inactive WK1, immediately after task_wk1_graph.inc. Exactly one ready
 * owner, with prepare/unprepare, capture release and storage frees outside G.
 * No public launcher. No worker shell, raw fallback or executor included.
 *
 * REQUIRED later, not implemented here:
 *   - wk_run first crosses G. For captured Join only, enter/read back TLS,
 *     wk_claim_join_locked, invoke the generated callback unlocked, leave,
 *     then wk_exec_return_locked. A proved uninstalled TLS entry invokes
 *     no body. AFTER physical return it takes the same failed release-only
 *     path as dispatch rejection. Only verified leave + physical return
 *     may call wk_rearm_join_locked. Stop/invalid go to wk_dispose_join
 *     with failed=0/1 respectively. Flush after releasing G.
 *   - Unknown TLS/physical return, raw disposer, and final worker slot
 *     retirement remain W47 blockers. No synthetic status or wk_run stub.
 *   - Keep the original FS specialized entry and release paths for deadline,
 *     packet/CaseV2 and serial. Never call the ordinary Join lease on them.
 *     The eventual single ready dispatcher must also receive ready chains
 *     from these existing helpers; do not install two schedulers.
 */

/* Caller owns an unindexed ordinary frame. Neither its prior TLS activation
 * nor its physical worker handle may still be live. The generated control
 * 2 is cleanup only, once, even if the capacity check never admitted it. */
static void wk_dispose_join(WkFrame *frame, int failed, WkBatch *batch) {
    WkTask *task = frame->task;
    int charged = frame->admitted;
    frame->entry(frame->slots, frame->pc, 2);
    wk_exec_free(frame);
    wk_exec_lock(wk_graph_key());
    if (charged) --fs_live_resume;
    task->body_failed |= failed;
    wk_finish_locked(task, batch);
    if (charged) --fs_pending_workers;
    wk_exec_unlock(wk_graph_key());
}

/* Retain the existing typed cleanup and owner-specific accounting. No
 * ordinary three-argument release on a serial lease or case notification. */
static void wk_dispose_ready(WkFrame *frame, int failed, WkBatch *batch) {
#if defined(WANG_FREESTANDING)
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (frame->task->serial) {
        fs_resume_discard(frame, failed, &batch->ready);
        return;
    }
#endif
    if (frame->targets == WANG_RESUME_PRODUCED_DEADLINE) {
        fs_resume_discard(frame, failed, &batch->ready);
        return;
    }
#endif
    wk_dispose_join(frame, failed, batch);
}

/* The ready-list owner retains the frame while the executor prepares its
 * private node. A concurrent cancellation may set requested, but cannot
 * unlink the frame a second time. No call below waits for a worker. */
static void wk_submit_ready(WkFrame *frame, WkBatch *batch) {
    WkWork work = {WK_RESUME, frame->task, frame};
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (work.task->serial) work.kind = WK_SERIAL;
#endif
    WkPrepared prepared = {WK_NO_WORK, 0};
    WkStatus preparation = wk_exec_prepare(work.kind, &prepared);
    WkSubmission submission = {0, preparation};
    wk_exec_lock(wk_graph_key());
    int cancelled = wk_cancel_requested_locked(work.task);
    if (!cancelled && preparation.site == WK_SITE_OK)
        submission = wk_exec_submit_locked(work, &prepared);
    wk_exec_unlock(wk_graph_key());

    /* On acceptance another activation may already have freed the frame.
     * Never turn an accepted cleanup fault into a rejection or a retry. */
    wk_graph_note(submission.status);
    if (submission.accepted) return;
    if (preparation.site == WK_SITE_OK) wk_exec_unprepare(&prepared);
    wk_dispose_ready(frame, !cancelled, batch);
}

/* Every popped frame is removed before releasing or submitting it. A
 * terminal cascade may append more ready items. Stack depth is independent
 * of the number of ordinary dependents. No handoff touches notify: the
 * original CaseV2 publisher alone owns its post-dispatch acknowledgement. */
static void wk_flush(WkBatch *batch) {
    while (batch->discard || batch->ready) {
        int dropping = batch->discard != 0;
        WkFrame **head = dropping ? &batch->discard : &batch->ready;
        WkFrame *frame = *head;
        *head = frame->next;
        frame->next = 0;
        frame->next_dormant = 0;
        if (dropping) wk_dispose_ready(frame, 0, batch);
        else wk_submit_ready(frame, batch);
    }
}

/* Internal ordinary registration handoff only. Called with an already
 * checked exact entry, evaluated captures and retained owners. Return null
 * iff ownership never crossed G. On success this caller may read only the
 * process-lifetime task receipt, not the old frame or a copied owner.
 * The ABI wrapper and private signed/packet/deadline entries are separate. */
static WkTask *wk_register_captured(fs_resume_entry entry, WkI64 sites,
                                    WkU64 targets, WkU64 edges, const WkI64 *captures) {
    if (!entry || wk_resume_plan(sites, targets, edges, captures) != WK_CAPTURED_PLAN)
        return 0;
    WkTask *creator = 0;
    WkStatus status = wk_exec_init();
    if (status.site == WK_SITE_OK) status = wk_exec_current(&creator);
    if (status.site != WK_SITE_OK) {
        wk_graph_note(status);
        return 0;
    }

    void *record = 0, *storage = 0;
    status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (status.site == WK_SITE_OK) status = wk_exec_alloc_zero(sizeof(WkFrame), &storage);
    if (status.site != WK_SITE_OK) {
        wk_graph_note(status);
        if (record) wk_exec_free(record);
        return 0;
    }
    WkTask *task = (WkTask *)record;
    WkFrame *frame = (WkFrame *)storage;
    frame->task = task;
    frame->entry = entry;
    frame->sites = (WkU32)sites;
    frame->targets = targets;
    frame->edges = edges;
    for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i) frame->slots[i] = captures[i];

    WkBatch batch = {0};
    wk_exec_lock(wk_graph_key());
    WkAdmission take = wk_take_join_locked(frame, creator, &batch);
    wk_exec_unlock(wk_graph_key());
    if (take == WK_CALLER_OWNS) {
        wk_exec_free(frame);
        wk_exec_free(task);
        return 0;
    }
    if (take == WK_TAKEN_REJECTED) wk_dispose_join(frame, 1, &batch);
    wk_flush(&batch);
    return task;
}
