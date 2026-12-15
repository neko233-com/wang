/* Only a pre-enrolled FS v2 receiver executes this body. The original
 * notification record follows the ready handoff into submission. */
typedef WkSubmission WkSubmitJoinLocked(WkWork work, WkPrepared *prepared,
                                         const WkBatch *notice);
static WkSubmitJoinLocked wk_exec_submit_locked_v2;

static WkStatus wk_join_contract_v1(void) {
    return wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
}

/* The source of the action matters. A skipped body is not a returned zero.
 * A target's Cancelled/Failed, or an ancestor cycle, is still a real false
 * argument. Only a stopped or already failed waiter skips the claim. */
typedef struct {
    WkPathV1 path;
    WkI64 action; /* meaningful only on AFTER_CLAIM */
} WkInvocationV1;

/* One verified OPEN lease; no locks on entry or return. The FS worker-ID
 * observation itself takes G. Do not attempt either read inside G or use
 * an unmatched TLS value as a task pointer. No read failure is "root". */
static WkInvocationV1 wk_invoke_join_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    WkInvocationV1 call = {WK_V1_NO_HANDOFF, 0};
    if (!wk_turn_matches_v1(r, ref, WK_V1_OPEN)) return call;
    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    WkI64 worker = 0;
    if (status.site == WK_SITE_OK && current == r->work.task)
        worker = wk_exec_worker_id();
    WkInput input = WK_REFUSE;

    wk_exec_lock(wk_graph_key());
    if (!wk_turn_matches_v1(r, ref, WK_V1_OPEN)) {
        wk_exec_unlock(wk_graph_key());
        return call;
    }
    WkTurnV1 *turn = r->live;
    if (status.site != WK_SITE_OK || turn->first.site != WK_SITE_OK ||
        turn->cleanup.site != WK_SITE_OK || worker != r->worker_id ||
        current != r->work.task || wk_find_task_locked((WkI64)(WkU64)current) != current ||
        !wk_turn_record_locked_v1(r, 0, 0) ||
        !wk_ordinary_binding(&turn->lease, current, worker)) {
        status = wk_first_status(status, wk_join_contract_v1());
    } else if (current->body_failed || wk_cancel_requested_locked(current)) {
        call.path = WK_V1_NO_BODY;
    } else if (!wk_turn_claim_locked_v1(r, ref, current, worker)) {
        status = wk_join_contract_v1();
    } else {
        input = wk_claim_join_locked(&turn->lease, current, worker);
        if ((input == WK_JOIN_TRUE || input == WK_JOIN_FALSE) &&
            wk_turn_claimed_locked_v1(r, ref, input))
            call.path = WK_V1_AFTER_CLAIM;
        else
            status = wk_join_contract_v1();
    }
    /* On a fault leave must still run, but cannot turn a partial claim
     * into NO_BODY or transfer the graph. Only the receiver reports the
     * turn's stored first cause and cleanup failures. */
    turn->first = wk_first_status(turn->first, status);
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    if (call.path == WK_V1_AFTER_CLAIM && input == WK_JOIN_TRUE)
        fsrl_worker_locked(FRL_JOIN_TRUE, ref.stamp);
#endif
    wk_exec_unlock(wk_graph_key());

    /* The checked thunk owns PC/mask validation, cancellation at the
     * actual call edge, spills and its real action. No second slot read,
     * direct PC jump, synthetic Stop, or release control on this path. */
    if (call.path == WK_V1_AFTER_CLAIM)
        call.action = r->entry(r->work.frame->slots, r->pc, input == WK_JOIN_TRUE);
    return call;
}
/* One drain for rejected first posts, rearm, terminal notifications and
 * the result of the authentic cancellation sweep. Only the latter can
 * claim DISCARD. On a refusal the original suffix never leaves its batch.
 * Never prepare a cancelled dormant frame or turn it into a delivery. */
static int wk_discard_head_locked(const WkBatch *batch) {
    const WkFrame *f = batch->discard;
    return f && !f->next_dormant && f->delivery == FS_RESUME_WAITING &&
        f->entry && f->pc > 0 && f->pc <= f->sites &&
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) == WK_CAPTURED_PLAN &&
        wk_terminal_inventory_locked(batch->ready, batch->discard, 0, 0) &&
        wk_terminal_chain_locked(f->task) && f->task->fallible &&
        !f->task->thread && !f->task->ctx && !f->task->entry &&
        wk_cancel_requested_locked(f->task);
}

/* One bounded pass. A failure to spend every obligation returns the
 * original live suffix/debt to its owner; no implicit retry, old submit,
 * or stack copy of a pending batch. The caller must check wk_batch_pending. */
static void wk_drain_captured(WkBatch *batch, WkSubmitJoinLocked *submit_locked,
                              int swept) {
    int fresh = 1;
    for (unsigned n = 0; n < WANG_MAX_RESUMABLE_TASKS && wk_batch_pending(batch); ++n) {
        if (batch->debt.phase != WK_DEBT_NONE) return;
        wk_exec_lock(wk_graph_key());
        if (batch->discard) {
            if (!swept || !wk_discard_head_locked(batch) ||
                !wk_root_frame_locked(batch, batch->discard)) {
                wk_exec_unlock(wk_graph_key());
                wk_exec_note(wk_join_contract_v1());
                return;
            }
            WkFrame *discard = batch->discard;
            batch->discard = discard->next;
            discard->next = 0;
            wk_exec_unlock(wk_graph_key());
            if (wk_dispose_join(discard, WK_TICKET_ADMITTED, 0, batch) == WK_TERM_UNRESOLVED)
                return;
            fresh = 1;
            continue;
        }
        int known = wk_join_head_locked_v1(batch, fresh) &&
                    wk_root_frame_locked(batch, batch->ready);
        WkFrame *frame = batch->ready;
        int stopped = known && wk_cancel_requested_locked(frame->task);
        wk_exec_unlock(wk_graph_key());
        if (!known) {
            wk_exec_note(wk_join_contract_v1());
            return;
        }

        WkPrepared prepared = {WK_NO_WORK, 0};
        WkStatus prep = wk_ok();
        if (!stopped) {
            prep = wk_exec_prepare(WK_RESUME, &prepared);
        }
        int reserved = !stopped && prep.site == WK_SITE_OK;
        wk_exec_lock(wk_graph_key());
        if (batch->ready != frame || !wk_join_head_locked_v1(batch, 0) ||
            !wk_root_frame_locked(batch, frame) ||
            (stopped && !wk_cancel_requested_locked(frame->task))) {
            wk_exec_unlock(wk_graph_key());
            if (reserved) wk_exec_unprepare(&prepared);
            wk_graph_note(prep);
            wk_exec_note(wk_join_contract_v1());
            return;
        }

        /* The current owner, not the preparation observation, decides
         * cancellation. No later failure can retract acceptance. */
        int cancelled = wk_cancel_requested_locked(frame->task);
        WkWork work = {WK_RESUME, frame->task, frame};
        batch->ready = frame->next;
        frame->next = 0;
        frame->next_dormant = 0;
        WkSubmission sent = {0, prep};
        if (!cancelled && reserved)
            sent = submit_locked(work, &prepared, batch);
        wk_exec_unlock(wk_graph_key());

        wk_graph_note(sent.status);
        fresh = !sent.accepted; /* only a disposal can prepend waiters */
        if (sent.accepted) continue; /* never touch this work or prepared again */
        if (reserved) wk_exec_unprepare(&prepared);
        if (!cancelled && sent.status.site == WK_SITE_OK) wk_exec_note(wk_join_contract_v1());
        /* Cancellation is NOT a failed start. Rejection of an uncancelled
         * admitted frame IS a failed start with a real release and receipt.
         * Its terminal cascade can add more ready nodes to this same batch. */
        if (wk_dispose_join(frame, WK_TICKET_ADMITTED, !cancelled, batch) == WK_TERM_UNRESOLVED)
            return;
    }
}

static void wk_drain_join_ready(WkBatch *batch, WkSubmitJoinLocked *submit_locked) {
    wk_drain_captured(batch, submit_locked, 0);
}

/* Outside all gates; same exclusive durable posting record as the sweep.
 * REFUSED authorizes nothing. No caller may project a request to N. */
static int wk_drain_cancelled(WkBatch *batch, WkRequest request) {
    if (!batch || request != WK_REQUEST_APPLIED || batch->debt.phase != WK_DEBT_NONE)
        return 0;
    wk_drain_captured(batch, wk_exec_submit_locked_v2, 1);
    return !wk_batch_pending(batch);
}

/* G held, same physical receiver that began this one turn. R requires the
 * canonical adapter's real borrow return and committed turn transition.
 * Never take an acknowledgement from return status, pointer equality alone
 * or a previous invocation. The entry/leave first cause remains intact. */
static int wk_join_returned_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                     const WkTurnReturnV1 *receipt, WkPathV1 path) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_RETURNED) ||
        receipt->status.site != WK_SITE_OK || receipt->ref.live != ref.live ||
        receipt->ref.stamp.incarnation != ref.stamp.incarnation ||
        receipt->ref.stamp.ordinal != ref.stamp.ordinal) return 0;
    if (receipt->proof != WK_V1_BORROW_RETURNED || receipt->thread != r->thread ||
        !wk_worker_matches_locked(WK_WORKER_DETACHED, ref.stamp, r->thread)) return 0;
    const WkTurnV1 *turn = r->live;
    if (turn->path != path || turn->cleanup.site != WK_SITE_OK ||
        !wk_turn_record_locked_v1(r, path == WK_V1_AFTER_CLAIM, 1)) return 0;
    if (path == WK_V1_CLEAN_DENIAL)
        return !turn->pending && turn->first.site != WK_SITE_OK;
    if (turn->first.site != WK_SITE_OK) return 0;
    /* Pending is a worker-local observation, not the target outcome or
     * permission to write a token. Requests are monotonic on a live chain. */
    const WkTask *current = r->work.task;
    int stopped = wk_cancel_requested_locked(current);
    if (turn->pending && !stopped) return 0;
    return path == WK_V1_AFTER_CLAIM ||
           (path == WK_V1_NO_BODY && (current->body_failed || stopped));
}

/* Called exactly once after the receiver's successful init, authenticated
 * publisher barrier + begin_locked, with NO locks held. Both output objects
 * are disjoint, freshly zeroed, and owned by that receiver throughout.
 * Only the actual in-scope receiver may supply this live anchor and borrow.
 *
 * Non-SPENT: no graph transfer. Receiver MUST retain fault ownership,
 * including the actual handoff receipt; no retry, synthetic release or reuse.
 * SPENT: NEVER inspect T/F through the old turn again. Independently inspect
 * pending: if a list or debt remains, the real receiver must hand that whole
 * original batch to a trusted owner before its stack expires. No completion
 * claim, replay, old-path flush, or worker reuse on an unresolved obligation.
 * A detached borrow or SPENT alone certifies neither empty N nor exit.
 */
static WkPhaseV1 wk_run_join_bound(const WkReceiverV1 *r, WkBorrowV1 ref,
                                   WkTurnReturnV1 *receipt, WkBatch *pending,
                                   WkSubmitJoinLocked *submit_locked) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_ENTERING) || !receipt ||
        receipt->ref.live || receipt->ref.stamp.incarnation || receipt->ref.stamp.ordinal ||
        receipt->proof != WK_V1_NO_PROOF || receipt->thread ||
        receipt->status.site != WK_SITE_OK || receipt->status.source != WK_NONE ||
        receipt->status.code || receipt->status.has_code ||
        !pending || wk_batch_pending(pending))
        return WK_V1_MISMATCH;

    WkInvocationV1 call = {WK_V1_NO_HANDOFF, 0};
    WkPhaseV1 phase = wk_exec_enter_v1(r, ref);
    if (phase == WK_V1_OPEN) {
        call = wk_invoke_join_v1(r, ref);
        phase = wk_exec_leave_v1(r, ref); /* once, including pre-claim cancellation */
    } else if (phase == WK_V1_CLOSED) {
        call.path = WK_V1_CLEAN_DENIAL; /* no leave after failed installation */
    }
    if (phase != WK_V1_CLOSED && phase != WK_V1_TAINTED) return WK_V1_MISMATCH;

    wk_exec_lock(wk_graph_key());
    WkPhaseV1 returned = wk_exec_return_locked_v1(r, ref, receipt);
    if (returned != WK_V1_RETURNED ||
        !wk_join_returned_locked_v1(r, ref, receipt, call.path)) {
        wk_exec_unlock(wk_graph_key());
        if (returned != WK_V1_UNSETTLED) wk_exec_note(wk_join_contract_v1());
        return returned == WK_V1_UNSETTLED ? returned : WK_V1_MISMATCH;
    }

    /* Take, validate the action and commit any rearm under this SAME G.
     * No receiver, TLS or physical-resource access through the spent turn.
     * A saved F is exclusively ours only until rearm or disposal. */
    WkFrame *frame = r->work.frame;
    WkPathV1 path = wk_turn_take_locked_v1(r, ref);
    if (path == WK_V1_NO_HANDOFF) {
        wk_exec_unlock(wk_graph_key());
        wk_exec_note(wk_join_contract_v1());
        return WK_V1_MISMATCH;
    }
    WkStepKind step = path == WK_V1_AFTER_CLAIM
        ? wk_rearm_join_locked(frame, call.action, pending) : WK_STOP;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_worker_locked(FRL_R_TAKE, ref.stamp); /* value only; no old T/F */
#endif
    wk_exec_unlock(wk_graph_key());

    /* INVALID always fails, even if concurrent cancellation also won.
     * Existing body/child failure and cancellation are resolved by the
     * original terminal cascade, never by projecting the target result. */
    if (step != WK_REARM &&
        wk_dispose_join(frame, WK_TICKET_ADMITTED,
                        path == WK_V1_CLEAN_DENIAL || step == WK_INVALID_STEP,
                        pending) == WK_TERM_UNRESOLVED)
        return WK_V1_SPENT; /* the real R was taken; pending still owns the debt */
    wk_drain_join_ready(pending, submit_locked);
    return WK_V1_SPENT;
}

/* Only the physical receiver owning the enrolled FS v2 record may pass
 * its original pending member. Reject before touching the lease/outputs;
 * an old submitter, even with an identical signature, cannot release or
 * requeue work on behalf of this receiver. No alternate graph or R/N. */
static WkPhaseV1 wk_run_with_submit_v2(const WkReceiverV1 *r, WkBorrowV1 ref,
                                       WkTurnReturnV1 *receipt, WkBatch *pending,
                                       WkSubmitJoinLocked *submit_locked) {
    if (submit_locked != wk_exec_submit_locked_v2) return WK_V1_MISMATCH;
    return wk_run_join_bound(r, ref, receipt, pending, submit_locked);
}
