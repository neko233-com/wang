/* Inactive ordinary captured Join ONLY. After task_wk1_terminal.inc.
 * No launcher and no bare wk_exec_submit_locked: registration belongs to
 * the actual FS v2 / Hosted v1 owner and drain to the one invocation TU.
 * This is NOT a deadline, packet, serial or case-frame disposer.
 *
 * Entry contract: a nonempty transfer with authentic checked entry,
 * exclusive live frame and an available debt slot in the caller's own
 * durable batch. The activation already performed a proved physical
 * return, OR this owner prevented any dispatch/dequeue. An empty thread
 * field by itself never grants authority. No G/Q/C/S held on entry/exit.
 */
static int wk_release_preflight_locked(const WkBatch *batch) {
    const WkJoinDebt *debt = &batch->debt;
    if (debt->phase != WK_DEBT_CAPTURED ||
        (debt->failed != 0 && debt->failed != 1) ||
        (debt->admission != WK_TICKET_ADMITTED && debt->admission != WK_TAKEN_REJECTED))
        return 0;
    WkFrame *f = debt->source.frame;
    unsigned charged = debt->admission == WK_TICKET_ADMITTED;
    if (!f || !f->task || !f->entry || f->admitted != (int)charged ||
        f->target_link || f->dormant_link || f->next || f->next_dormant ||
        f->pc < 1 || f->pc > f->sites ||
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) != WK_CAPTURED_PLAN ||
        !f->task->fallible || (!charged && (!debt->failed || f->task->children ||
                                            f->pc != 1 || f->delivery != FS_RESUME_WAITING)))
        return 0;
    return wk_terminal_prove_locked(f->task, batch->ready, batch->discard, charged);
}

/* The exact generated release control (2) returns zero after releasing
 * retained captures and initialized Arc spills. It is not a second body
 * call. An unproved release cannot be retried or retired. No attempt to
 * recover a dispatch, publish a success or drop under a lock on failure. */
static WkTerminalResult wk_dispose_join(WkFrame *frame, WkAdmission admission,
                                         int failed, WkBatch *batch) {
    if (!batch || batch->debt.phase != WK_DEBT_NONE) return WK_TERM_UNRESOLVED;
    WkJoinDebt *debt = &batch->debt;
    debt->source.frame = frame;
    debt->admission = admission;
    debt->failed = failed;
    debt->phase = WK_DEBT_CAPTURED;
    wk_exec_lock(wk_graph_key());
    int safe = wk_release_preflight_locked(batch);
    wk_exec_unlock(wk_graph_key());
    if (!safe) {
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        return WK_TERM_UNRESOLVED;
    }

    WkTask *task = frame->task;
    debt->phase = WK_DEBT_IN_RELEASE;
    if (frame->entry(frame->slots, frame->pc, 2) != 0) {
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        return WK_TERM_UNRESOLVED;
    }
    debt->source.body = task;
    wk_exec_free(frame);
    debt->phase = WK_DEBT_VERIFYING;
    /* Another worker could have retired a child, registered a new waiter
     * or requested cancellation while G was dropped. Validate again under
     * G; the original receipt, not the old F, survives any refusal. */
    wk_exec_lock(wk_graph_key());
    WkTerminalResult result = wk_terminal_released_join_locked(batch);
    wk_exec_unlock(wk_graph_key());
    if (result == WK_TERM_UNRESOLVED)
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
    return result;
}
