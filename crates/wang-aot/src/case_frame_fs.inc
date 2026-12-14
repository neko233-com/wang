/* V2 owned local deadline: one logical ticket from PC0 admission through
 * dormant PC1 and release. No expiry callback borrows the caller's stack. */
static fs_i64 fs_case_frame_timer(FsResume *, fs_i64);
#if defined(WANG_TEST_FRAME_CASE_EVENTS)
static void fs_case_frame_released(FsTaskRec *, FsTaskRec *, fs_i64);
#endif

static int fs_case_frame_valid_locked(FsTaskRec *t, FsResume *f) {
    return fs_case_creator_locked(t) && t->case_frame == f && f->task == t &&
        f->targets == WANG_RESUME_PRODUCED_DEADLINE && f->sites == 1 && !f->edges;
}

/* The predecessor, ready-list owner or worker retains a non-dormant frame.
 * Only a still-indexed ticket can be claimed by Closing. No foreign sweep. */
static void fs_case_unpark_locked(FsTaskRec *t, FsResume **discard) {
    FsResume *f = t->case_frame;
    if (!f->dormant_link) return;
    FsTaskRec *target = t->case_target;
    if (!fs_case_frame_valid_locked(t, f) || t->thread || f->pc != 1 ||
        f->delivery != FS_RESUME_WAITING || !f->admitted ||
        *f->dormant_link != f || !f->target_link || *f->target_link != f ||
        !target || target->parent != t || target->case_epoch != t->case_epoch ||
        !target->case_timer_pending || target->done ||
        (fs_i64)(fs_size_t)target != f->slots[WANG_RESUME_DEADLINE_SLOT]) {
        fs_case.fault = 1;
        return;
    }
    *f->target_link = f->next;
    if (f->next) f->next->target_link = f->target_link;
    fs_resume_unindex(f);
    f->next = *discard;
    *discard = f;
}

/* Cross the publishing gate even if CreateThread entered immediately.
 * The worker must have exactly the Start or real timer terminal it owns. */
static int fs_case_frame_entry(FsTaskRec *t, FsResume *f) {
    fs_heap_enter();
    int valid = fs_case_frame_valid_locked(t, f) && f->admitted && t->thread &&
        !f->dormant_link && !f->target_link;
    if (valid && f->pc == 0) {
        valid = f->delivery == FS_RESUME_START && !t->case_target;
    } else if (valid) {
        FsTaskRec *target = t->case_target;
        valid = f->pc == 1 && target && target->done && !target->parent &&
            (fs_i64)(fs_size_t)target == f->slots[WANG_RESUME_DEADLINE_SLOT] &&
            f->delivery == fs_resume_terminal(target);
    }
    if (!valid) fs_case.fault = 1;
    fs_heap_leave();
    return valid;
}

/* The unique unindexed owner clears the live pointer before invoking the
 * generated release-only callback. Keep membership through free, terminal
 * publication, waiter dispatch, physical accounting and both N/R edges.
 * A pending timer can be the last publisher of this threadless parent. */
static void fs_case_frame_discard(FsResume *f, int failed) {
    FsTaskRec *t = f->task;
    fs_heap_enter();
    if (!fs_case_frame_valid_locked(t, f) || t->thread || f->dormant_link || f->target_link) {
        fs_case.fault = 1;
        fs_heap_leave();
        return;
    }
#if defined(WANG_TEST_FRAME_CASE_EVENTS)
    FsTaskRec *target = t->case_target;
#endif
    t->case_frame = 0;
    t->case_target = 0;
    int admitted = f->admitted;
    fs_heap_leave();
    fs_i64 released = f->entry(f->slots, f->pc, 2);
#if defined(WANG_TEST_FRAME_CASE_EVENTS)
    fs_case_frame_released(t, target, f->pc);
#endif
    wang_rt_free(f);
    FsResume *ready = 0;
    FsCaseBatch batch = { 0, 0, 0 };
    fs_heap_enter();
    if (released) fs_case.fault = 1;
    t->body_failed |= failed || released;
    if (admitted) --fs_live_resume;
    fs_task_finish_batch(t, &ready, &batch);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    fs_heap_enter();
    if (admitted) --fs_pending_workers;
    fs_case_complete_locked(&batch, t);
    fs_heap_leave();
}
