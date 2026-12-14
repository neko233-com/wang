/* Private CaseV2: one admission gate, the same ordered service and the same
 * Task receipt. This hook is not selected by the public compiler or the
 * ordinary timer entry. No borrowed stack lease survives registration. */
static fs_i64 fs_deadline_schedule_inner(fs_i64, const FsCaseLease *);

static fs_i64 fs_deadline_schedule(fs_i64 delay) {
    /* Raw/outside callers keep epoch zero. A missing certificate on a live
     * case root/worker must not silently produce an unowned deadline. */
    fs_heap_enter();
    FsTaskRec *p = fs_cur_task();
    int inside = p ? p->case_epoch != 0 : fs_case_root_locked();
    fs_heap_leave();
    return inside ? 0 : fs_deadline_schedule_inner(delay, 0);
}

fs_i64 wang_case_after_ms_v2(fs_i64 delay, fs_i64 from_worker) {
    FsCaseLease lease;
    if ((from_worker != 0 && from_worker != 1) ||
        !fs_case_take(&lease, (int)from_worker)) return 0;
    return fs_deadline_schedule_inner(delay, &lease);
}

/* PC0 has its own role, not ordinary packet authority. Transfer repeats
 * the exact current frame/worker check before charging a real child. */
static fs_i64 fs_case_frame_timer(FsResume *frame, fs_i64 delay) {
    fs_heap_enter();
    FsTaskRec *p = fs_cur_task();
    if (!fs_case_producer_locked(p, frame) || !fs_case_open_locked() ||
        fs_case.fault || fs_task_cancel_requested(p) || fs_case.reservations == ~(fs_size_t)0) {
        fs_heap_leave();
        return 0;
    }
    FsCaseLease lease = { fs_case.epoch, p, p->worker_id, frame };
    ++fs_case.reservations;
    fs_heap_leave();
    return fs_deadline_schedule_inner(delay, &lease);
}

/* Node storage is gone. The single unlink winner (or the synchronous
 * registration rejection) holds this task until waiter dispatch and all
 * local accounting have returned. Publishing a threadless parent here
 * participates in the same exclusive N batch as an ordinary packet. */
static void fs_case_deadline_complete(
    FsTaskRec *t, fs_u64 epoch, FsDeadlineReason reason, int queued
) {
    FsResume *ready = 0;
    FsCaseBatch batch = { 0, 0, 0 };
    fs_heap_enter();
    if (!epoch || epoch != fs_case.epoch || t->case_epoch != epoch ||
        !t->case_link || *t->case_link != t || t->body_finished ||
        t->case_timer_pending != queued || (!queued && !reason)) {
        fs_case.fault = 1;
        fs_heap_leave();
        return;
    }
    if (reason != FS_DEADLINE_NONE) {
        t->body_failed = 1;
        t->deadline_reason = reason;
    }
    fs_task_finish_batch(t, &ready, &batch);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    fs_heap_enter();
    if (queued) {
        --fs_deadline_active;
        --fs_pending_workers;
        t->case_timer_pending = 0;
    }
    fs_case_complete_locked(&batch, t);
    fs_heap_leave();
}
