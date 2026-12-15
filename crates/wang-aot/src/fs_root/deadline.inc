/* Single consumer of the original sorted queue. The unlinked service
 * claim stays charged until publication, notification and actual handoff. */
/* Producer and service prove the same task. There is no parent Task in
 * this image. The origin check rejects a non-null parent on both paths. */
static int wk_timer_body_locked(WkTask *task, WkTask *parent) {
    return wk_timer_origin_locked(task, parent, task == wk_timer.rejected ? 0 : wk_timer.epoch) &&
        task->parent == parent && !task->entry &&
        !task->thread && !task->ctx && !task->tok && !task->worker_id &&
        !task->children && !task->child_failed && !task->child_cancelled &&
        !task->body_failed && !task->fallible && !task->deadline_reason &&
        wk_terminal_prove_locked(task, 0, 0, 0);
}

static int wk_timer_publish_locked(WkTask *task, WkTask *parent, FsDeadlineReason reason,
                                    WkBatch *batch) {
    if (wk_batch_pending(batch) || !wk_timer_body_locked(task, parent) ||
        wk_terminal_finish_locked(task, &batch->ready, 0, 0, reason != FS_DEADLINE_NONE)
            != WK_TERM_PUBLISHED) return 0;
    /* G still held. The immutable reason and outcome become visible
     * together; failure beats inherited cancellation. No parent reason. */
    task->deadline_reason = reason;
    return 1;
}

/* Before publication, preflight any required auto-reset wake under the
 * SAME G as insertion. An awakened consumer cannot inspect the queue
 * until commit. If SetEvent fails, this NEW task never became a physical
 * ticket: return its own Failed receipt; do not reclaim an older node.
 * No potentially failing operation remains between push and handoff. */
static WkStatus wk_timer_prepare_locked(WkTimerNode *node, WkTask *parent, WkI64 delay) {
    WkStatus status = wk_timer_ensure_locked(fs_root_v1.generation);
    if (status.site != WK_SITE_OK) return status;
    if (!wk_timer_queue_locked(wk_timer.epoch)) return wk_timer_hold_locked(wk_fs_contract());
    WkU64 now = wk_clock_ms(), limit = ~(WkU64)0;
    node->native.link.due_ms = now > limit - (WkU64)delay ? limit : now + (WkU64)delay;
    if (!fs_deadlines || node->native.link.due_ms < fs_deadlines->due_ms ||
        wk_cancel_requested_locked(parent)) {
        status = wk_service_pulse_locked();
        if (status.site != WK_SITE_OK) return wk_timer_note_locked(status);
    }
    return wk_ok();
}

/* Fresh zeroed unpublished allocations. The caller owns task only until
 * registration and node only until physical admission. Neither authority
 * can be reconstructed by passing an arbitrary Task handle. */
static WkFsTimerV2 wk_timer_take_locked(const FsRootGrantV1 *grant, WkI64 site,
                                         WkTask *task, WkTimerNode *node, WkI64 delay,
                                         WkStatus allocation) {
    WkFsTimerV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0};
    int authorized = fsra_can_time_locked(grant, site);
    if (!task || !authorized ||
        wk_timer.rejected || wk_batch_pending(&wk_timer.rejection) ||
        fs_pending_workers || fs_live_resume || fs_dormant_resumes ||
        !wk_deadline_counts_locked() || wk_fs_custody_busy_locked_v2()) return out;

    /* fsra_can_time_locked has just verified current TLS. No worker parent
     * is accepted by this entry. Duration rejection is a real Failed task. */
    FsDeadlineReason reason = wk_timer_admission(delay, node != 0, fs_deadline_active, authorized);
    out.status = allocation;
    if (reason == FS_DEADLINE_NONE) {
        out.status = wk_timer_prepare_locked(node, 0, delay);
        if (wk_timer.state == WK_TIMER_HELD) {
            /* No Task handoff. Do not touch the service's own uncertain
             * event/thread. Caller still owns both unpublished allocations. */
            out.held = 1;
            (void)fsra_hold_locked(out.status);
            return out;
        }
        if (out.status.site != WK_SITE_OK) reason = FS_DEADLINE_UNAVAILABLE;
    }

    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    out.task = task;
    if (!fsra_record_timer_locked(grant, site, task, reason)) {
        /* The registry took T but the node never went to the service.
         * Keep the exact uncharged obligation; do not manufacture Failed. */
        wk_timer.rejected = task;
        out.admission = WK_TAKEN_REJECTED;
        out.held = 1;
        out.status = wk_timer_hold_locked(out.status);
        return out;
    }
    if (reason != FS_DEADLINE_NONE) {
        out.admission = WK_TAKEN_REJECTED;
        wk_timer.rejected = task;
        if (wk_timer_publish_locked(task, 0, reason, &wk_timer.rejection) &&
            fsra_rejected_timer_locked()) {
            wk_timer.rejected = 0;
            wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
        } else {
            out.held = 1;
            out.status = wk_timer_hold_locked(out.status);
        }
        return out;
    }

    node->native.task = task;
    node->parent = 0;
    node->epoch = wk_timer.epoch;
    ++fs_deadline_active;
    ++fs_pending_workers;
    (void)wang_deadline_push(&fs_deadlines, &node->native.link);
    out.epoch = wk_timer.epoch;
    out.admission = WK_TICKET_ADMITTED;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_timer_locked(FRL_T_ADMIT, out.epoch);
#endif
    return out;
}

/* No stack grant or borrowed frame crosses the OS boundary. */
static WkFsTimerV2 wk_fs_after_ms_v2(const FsRootGrantV1 *grant, WkI64 site, WkI64 delay) {
    WkFsTimerV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0};
    wk_exec_lock(wk_graph_key());
    int allowed = fsra_can_time_locked(grant, site);
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return out;
    void *record = 0, *node = 0;
    out.status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (out.status.site != WK_SITE_OK) return out;
    WkStatus allocation = wk_ok();
    if (delay >= 0 && delay <= FS_DEADLINE_MAX_DELAY)
        allocation = wk_exec_alloc_zero(sizeof(WkTimerNode), &node);
    wk_exec_lock(wk_graph_key());
    out = wk_timer_take_locked(grant, site, record, node, delay, allocation);
    wk_exec_unlock(wk_graph_key());
    if (out.admission == WK_CALLER_OWNS) wk_exec_free(record);
    if (out.admission != WK_TICKET_ADMITTED && node) wk_exec_free(node);
    wk_graph_note(out.status);
    return out;
}

/* Sole service, G on entry and return. The link was selected during the
 * current locked queue walk. Before unlock, move only durable identities
 * into the one service post. Every refusal before unlink keeps the original
 * queue. Any refusal after it leaves this phase, charge and N debt intact. */
static int wk_timer_retire_locked(WkU64 epoch, WangDeadline **link) {
    WkTimerPost *post = &wk_timer.claim;
    if (post->phase != WK_TIMER_EMPTY || wk_batch_pending(&post->pending) ||
        !*link || !wk_timer_queue_locked(epoch)) return 0;
    WkTimerNode *node = (WkTimerNode *)(FsDeadline *)*link;
    WkTask *task = node->native.task;
    WkTask *parent = node->parent;
    if (!wk_timer_body_locked(task, parent)) return 0;
    /* The trusted producer creates one distinct task per insertion.
     * Prove this claim cannot also be another queue member. */
    for (WangDeadline *other = fs_deadlines; other; other = other->next)
        if (other != *link && ((FsDeadline *)other)->task == task) return 0;

    (void)wang_deadline_unlink(link);
    post->task = task;
    post->parent = parent;
    post->epoch = epoch;
    post->reason = wk_timer.wait_failed ? FS_DEADLINE_UNAVAILABLE : FS_DEADLINE_NONE;
    post->phase = WK_TIMER_UNLINKED;
    wk_exec_unlock(wk_graph_key());
    wk_exec_free(node);
    wk_exec_lock(wk_graph_key());
    /* No old node access or second free, including on reproof failure. */
    if (post->phase != WK_TIMER_UNLINKED || post->epoch != epoch ||
        post->task != task || post->parent != parent) return 0;
    post->phase = WK_TIMER_RELEASED;
    if (!wk_timer_queue_locked(epoch) ||
        !wk_timer_publish_locked(task, parent, post->reason, &post->pending)) return 0;

    post->phase = WK_TIMER_NOTIFY;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    wk_exec_unlock(wk_graph_key());
    /* Actual transfer or actual paired disposition, including any
     * recursive ready work. The service never impersonates a worker. */
    wk_drain_join_ready(&post->pending, wk_exec_submit_locked_v2);
    wk_exec_lock(wk_graph_key());
    if (post->phase != WK_TIMER_NOTIFY || post->epoch != epoch ||
        post->task != task || post->parent != parent || wk_batch_pending(&post->pending) ||
        !wk_timer_queue_locked(epoch) || !task->done || !task->body_finished ||
        task->parent || task->waiters || task->deadline_reason != (int)post->reason ||
        task->terminal_failed != (post->reason != FS_DEADLINE_NONE)) return 0;

    if (!fsra_timed_locked()) return 0;
    /* Sole timer debit. A ready worker now has its OWN custody; this is
     * not a permission to retire it, or evidence of physical service exit. */
    --fs_deadline_active;
    --fs_pending_workers;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_timer_locked(FRL_T_PAID, epoch);
#endif
    post->task = 0;
    post->parent = 0;
    post->epoch = 0;
    post->reason = FS_DEADLINE_NONE;
    post->phase = WK_TIMER_EMPTY;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    return 1;
}

/* The real adapter calls only after crossing the publication barrier.
 * No reentry or second generation: stop permanently leaves G, and an
 * owner waits on the actual thread. This image cannot start it again. */
static void wk_deadline_run(void) {
    wk_exec_lock(wk_graph_key());
    WkU64 epoch = wk_timer.epoch;
    for (;;) {
        if (!wk_timer_queue_locked(epoch) || wk_timer.claim.phase != WK_TIMER_EMPTY ||
            wk_batch_pending(&wk_timer.claim.pending)) break;
        if (!fs_deadlines) {
            /* Count and generation already rechecked. Detach before close;
             * failure is sticky in the adapter. No retry or slot reuse. */
            WkStatus stopped = wk_service_stop_locked();
            wk_timer.event = 0;
            wk_timer.state = WK_TIMER_LEFT;
            wk_timer.left_graph = 1;
            if (stopped.site != WK_SITE_OK || wk_service_event_locked())
                (void)wk_timer_hold_locked(stopped);
            wk_exec_unlock(wk_graph_key());
            return;
        }

        WangDeadline **link = &fs_deadlines;
        if (!wk_timer.wait_failed) {
            while (*link && !wk_cancel_requested_locked(((FsDeadline *)*link)->task))
                link = &(*link)->next;
        }
        WkU64 now = wk_clock_ms();
        if (!*link && fs_deadlines->due_ms <= now) link = &fs_deadlines;
        if (*link) {
            if (!wk_timer_retire_locked(epoch, link)) break;
            continue;
        }

        WkU64 remaining = fs_deadlines->due_ms - now;
        if (!remaining || remaining > FS_DEADLINE_MAX_DELAY) break;
        fs_handle event = wk_timer.event;
        wk_exec_unlock(wk_graph_key());
        WkWait wait = wk_wait_handle(event, (WkU32)remaining);
        wk_exec_lock(wk_graph_key());
        if (!wk_timer_current_locked(epoch) || wk_timer.event != event) break;
        if (wait.status.site != WK_SITE_OK ||
            (wait.tag != WK_WOKEN && wait.tag != WK_TIMEOUT)) {
            /* Not expiry. Reject new admission to this generation.
             * Only still-proved nodes may be claimed as unavailable. */
            (void)wk_timer_note_locked(wait.status);
            wk_timer.wait_failed = 1;
        }
    }

    /* No authority to close under uncertainty. Keep the exact queue,
     * original claim (including a post-terminal N suffix) and outstanding
     * physical slots. Recovery and process teardown are activation gates. */
    (void)wk_timer_hold_locked(wk_fs_contract());
    wk_timer.left_graph = 1; /* no further access, even to the original N post */
    wk_exec_unlock(wk_graph_key());
}
