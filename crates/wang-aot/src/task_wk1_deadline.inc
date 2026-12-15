/* Inactive WK1 kernel side, ordinary FS timers only. Never include both
 * this and the legacy reactor. Requires the original deadline_runtime_fs.inc
 * declarations through fs_deadline_test_waits (including deadline_queue.inc
 * ONCE), wk_timer_admission, graph/ready and the matching FS executor.
 * No new public entry, OS resource ownership or task graph lives here. */
#if defined(WANG_FREESTANDING) && !defined(WANG_FS_OWNED_PACKET_V1) && \
    !defined(WANG_FS_CASE_V1) && !defined(WANG_FS_CASE_LINKED_V2) && \
    !defined(WANG_PRIVATE_SERIAL_I32_V1)

/* Unlocked. The unique unlink winner owns the node and exactly one
 * admission. The timer's charge survives storage release, the whole
 * terminal cascade and the transfer of each detached waiter. */
static void wk_deadline_retire_claim(WangDeadline *claim, FsDeadlineReason reason) {
    FsDeadline *node = (FsDeadline *)claim; /* leading WangDeadline link */
    WkTask *task = node->task;
    wk_exec_free(node);
    WkBatch batch = {0};
    wk_exec_lock(wk_graph_key());
    if (reason != FS_DEADLINE_NONE) {
        task->deadline_reason = reason;
        task->body_failed = 1;
    }
    wk_finish_locked(task, &batch);
    wk_exec_unlock(wk_graph_key());
    wk_flush(&batch);
    wk_exec_lock(wk_graph_key());
    --fs_deadline_active;
    --fs_pending_workers;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    wk_exec_unlock(wk_graph_key());
}

/* Consumes G. Internal continuation of the authenticating owner, not an
 * entry for a task handle. The owner alone has just registered this fresh
 * process-lifetime timer and any real parent debt, without dropping G.
 * Node is private zeroed storage or null. tls_ready is the owner's actual
 * initialization result, NOT permission to assume an unbound root.
 * No task allocation / unproved owner: do not cross this boundary at all.
 * No service or ticket failure beyond this point can revoke the receipt. */
static void wk_deadline_submit_under_graph(WkTask *task, FsDeadline *node,
                                           WkI64 ms, int tls_ready) {
    FsDeadlineReason reason = wk_timer_admission(ms, node != 0, fs_deadline_active, tls_ready);
    if (reason == FS_DEADLINE_NONE &&
        (fs_pending_workers < 0 || fs_pending_workers == 0x7fffffffffffffffll)) {
        wk_graph_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        reason = FS_DEADLINE_UNAVAILABLE;
    }
    if (reason == FS_DEADLINE_NONE && !wk_service_event_locked()) {
        /* The FS adapter joins only a generation that permanently left G,
         * then publishes the new generation behind this same barrier. */
        WkStatus start = wk_service_start_locked();
        if (start.site == WK_SITE_OK && !wk_service_event_locked())
            start = wk_fault(WK_SITE_SERVICE, WK_INTERNAL, 0, 0);
        if (start.site != WK_SITE_OK) {
            wk_graph_note(start);
            reason = FS_DEADLINE_UNAVAILABLE;
        }
    }
    if (reason != FS_DEADLINE_NONE) {
        /* Already registered, never queued: repay through the real terminal
         * path, with neither a transient charge nor a compensating debit. */
        WkBatch batch = {0};
        task->deadline_reason = reason;
        task->body_failed = 1;
        wk_finish_locked(task, &batch);
        wk_exec_unlock(wk_graph_key());
        if (node) wk_exec_free(node);
        wk_flush(&batch);
        return;
    }

    WkU64 now = wk_clock_ms(), limit = ~(WkU64)0;
    node->task = task;
    node->link.due_ms = now > limit - (WkU64)ms ? limit : now + (WkU64)ms;
    ++fs_deadline_active;
    ++fs_pending_workers;
    int first = wang_deadline_push(&fs_deadlines, &node->link);
    if (first || wk_cancel_requested_locked(task)) {
        WkStatus pulse = wk_service_pulse_locked();
        if (pulse.site != WK_SITE_OK) {
            /* No unlock since push, so this link is still ours to claim.
             * A pre-cancelled tail need not be the head. Never evict a
             * neighbour, issue a second start, or close the service event. */
            wk_graph_note(pulse);
            WangDeadline **link = &fs_deadlines;
            while (*link && *link != &node->link) link = &(*link)->next;
            if (!*link) {
                /* Impossible with a non-reentrant pulse under G. No claim,
                 * hence no guessed free, debit or terminal on a broken graph. */
                wk_graph_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
                wk_exec_unlock(wk_graph_key());
                return;
            }
            WangDeadline *claim = wang_deadline_unlink(link);
            wk_exec_unlock(wk_graph_key());
            wk_deadline_retire_claim(claim, FS_DEADLINE_UNAVAILABLE);
            return;
        }
    }
    wk_exec_unlock(wk_graph_key()); /* no node access after handoff */
}

/* Only the adapter's live service calls this, without G and without
 * worker TLS. This generation alone may clear its event. A wait fault
 * drains every remaining receipt as unavailable, never as a timeout. */
static void wk_deadline_run(void) {
    wk_exec_lock(wk_graph_key());
    fs_handle generation = wk_service_event_locked();
    int broken = 0;
    for (;;) {
        if (!generation || generation != wk_service_event_locked()) {
            wk_graph_note(wk_fault(WK_SITE_SERVICE, WK_INTERNAL, 0, 0));
            wk_exec_unlock(wk_graph_key());
            return; /* no authority over another generation */
        }
        if (!fs_deadlines) {
            wk_graph_note(wk_service_stop_locked());
            wk_exec_unlock(wk_graph_key());
            return; /* no further graph access, including on close failure */
        }
        WangDeadline **link = &fs_deadlines;
        if (!broken) {
            while (*link && !wk_cancel_requested_locked(((FsDeadline *)*link)->task))
                link = &(*link)->next;
        }
        WangDeadline *claim = wang_deadline_unlink(link);
        WkU64 now = wk_clock_ms();
        if (!claim) claim = wang_deadline_pop_due(&fs_deadlines, now);
        if (claim) {
            wk_exec_unlock(wk_graph_key());
            wk_deadline_retire_claim(claim, broken ? FS_DEADLINE_UNAVAILABLE : FS_DEADLINE_NONE);
            wk_exec_lock(wk_graph_key());
            continue;
        }
        /* Same now as pop_due. The remaining head is strictly in the
         * future, at most 60000 ms away by the monotonic admission bound. */
        WkU32 remaining = (WkU32)(fs_deadlines->due_ms - now);
#if defined(WANG_PRIVATE_TIMER_PROBE)
        ++fs_deadline_test_waits;
#endif
        wk_exec_unlock(wk_graph_key());
        WkWait wait = wk_service_wait(generation, remaining);
        wk_exec_lock(wk_graph_key());
        if (wait.status.site != WK_SITE_OK ||
            (wait.tag != WK_WOKEN && wait.tag != WK_TIMEOUT)) {
            wk_graph_note(wait.status.site != WK_SITE_OK ? wait.status :
                          wk_fault(WK_SITE_WAIT, WK_INTERNAL, 0, 0));
            broken = 1;
        }
    }
}
#endif
