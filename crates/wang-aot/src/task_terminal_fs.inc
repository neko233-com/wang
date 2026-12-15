/* The heap lock protects ancestor links through terminal publication. */
static int fs_task_cancel_requested(FsTaskRec *t) {
    for (; t != 0; t = t->parent) {
        if (t->requested || (t->tok != 0 && *(fs_i64 *)(fs_size_t)t->tok != 0)) return 1;
    }
    return 0;
}

/* Target terminal publication and the dormancy claim share this heap lock. */
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
static void fs_resume_park_locked(FsResume *frame, FsTaskRec *target) {
    frame->next = target->waiters;
    frame->target_link = &target->waiters;
    if (frame->next != 0) frame->next->target_link = &frame->next;
    target->waiters = frame;
    frame->next_dormant = fs_dormant_resumes;
    frame->dormant_link = &fs_dormant_resumes;
    if (frame->next_dormant != 0) frame->next_dormant->dormant_link = &frame->next_dormant;
    fs_dormant_resumes = frame;
}
#endif
static void fs_resume_unindex(FsResume *frame) {
    *frame->dormant_link = frame->next_dormant;
    if (frame->next_dormant != 0) frame->next_dormant->dormant_link = frame->dormant_link;
    frame->dormant_link = 0;
    frame->target_link = 0;
}

static FsResume *fs_resume_collect_cancelled(void) {
    if (fs_deadline_signal != 0) SetEvent(fs_deadline_signal);
    fs_channel_notify_selectors();
#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
    fs_local_io_cancel_pulse();
#endif
    FsResume *discard = 0;
    for (FsResume *frame = fs_dormant_resumes; frame != 0;) {
        FsResume *next = frame->next_dormant;
        if (fs_task_cancel_requested(frame->task)) {
            *frame->target_link = frame->next;
            if (frame->next != 0) frame->next->target_link = frame->target_link;
            fs_resume_unindex(frame);
            frame->next = discard;
            discard = frame;
        }
        frame = next;
    }
    return discard;
}

/* Called under the heap gate, after final child drain and failure precedence.
 * Both registration orders must copy the same frozen outcome into the ticket. */
static FsResumeDelivery fs_resume_terminal(const FsTaskRec *target) {
    if (target->terminal_failed) return FS_RESUME_FAILED;
    if (target->terminal_cancelled) return FS_RESUME_CANCELLED;
    return FS_RESUME_COMPLETED;
}

#if defined(WANG_PRIVATE_SERIAL_I32_V1)
/* No case membership here: retirement needs only the scheduler and
 * observer pins. Both releases happen under the existing heap gate. */
static void fs_release_i32(FsTaskRec *child) {
    if (--child->i32_pins == 0) {
        fs_free_unlocked(child->serial);
        fs_free_unlocked(child);
    }
}

static int fs_serial_claim_locked(FsResume *frame, FsTaskRec *target);
static void fs_serial_retire_locked(FsResume *frame, int failed, FsResume **ready);

static void fs_serial_publish_locked(FsResume *frame, FsTaskRec *target) {
    /* The terminal winner owns this waiter. On mismatch leave WAITING;
     * the worker refuses it before reading any snapshot or running Wang. */
    if (!fs_serial_claim_locked(frame, target)) return;
    frame->delivery = fs_resume_terminal(target);
    if (frame->delivery == FS_RESUME_COMPLETED) {
        frame->slots[WANG_RESUME_I32_KIND] = FS_CHILD_READY;
        frame->slots[WANG_RESUME_I32_VALUE] = target->i32_value;
    } else {
        frame->slots[WANG_RESUME_I32_KIND] =
            frame->delivery == FS_RESUME_CANCELLED ? FS_CHILD_CANCELLED : FS_CHILD_FAILED;
        frame->slots[WANG_RESUME_I32_VALUE] = 0;
    }
}
#endif

#if defined(WANG_FS_CASE_LINKED_V2)
static void fs_task_finish_batch(FsTaskRec *t, FsResume **ready, FsCaseBatch *batch) {
#else
static void fs_task_finish(FsTaskRec *t, FsResume **ready) {
#endif
    t->body_finished = 1;
    while (t->body_finished && t->children == 0) {
        t->terminal_failed = t->body_failed || t->child_failed;
        t->terminal_cancelled = !t->terminal_failed && (t->child_cancelled || fs_task_cancel_requested(t));
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
        if (t->i32_pins && !t->terminal_cancelled && !t->i32_staged) t->terminal_failed = 1;
#endif
        FsResume *waiter = t->waiters;
        t->waiters = 0;
        while (waiter != 0) {
            FsResume *next = waiter->next;
            fs_resume_unindex(waiter);
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
            if (waiter->task->serial) fs_serial_publish_locked(waiter, t);
            else
#endif
            waiter->delivery = fs_resume_terminal(t);
            waiter->next = *ready;
            *ready = waiter;
            waiter = next;
        }
        t->done = 1;
#if defined(WANG_FS_CASE_LINKED_V2)
        if (batch) fs_case_claim_locked(batch, t);
#endif
        FsTaskRec *parent = t->parent;
        if (parent == 0) return;
        parent->children--;
        parent->child_cancelled |= t->terminal_cancelled;
        parent->child_failed |= t->terminal_failed;
        t->parent = 0;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
        if (t->i32_pins) fs_release_i32(t); /* scheduler, after last descendant */
#endif
        t = parent;
    }
}

#if defined(WANG_FS_CASE_LINKED_V2)
static void fs_task_finish(FsTaskRec *t, FsResume **ready) {
    fs_task_finish_batch(t, ready, 0);
}
#endif
