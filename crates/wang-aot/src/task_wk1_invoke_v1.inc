/* WK1 Turn v1, INACTIVE. Ordinary compiler-checked captured Join only.
 * Same TU after types, decisions, graph, ready (for wk_dispose_join) and
 * turn_v1. Not a definition of the unanchored wk_run(WkWork, id).
 * Never enter this from raw work, a timer start, a packet or a serial leaf.
 * R here means the physical transfer's one return. N is the actual drain
 * of the original ordinary notification batch. Neither is a private case
 * acknowledgement, a terminal result, or a graph-wide drain.
 */
#if defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_PRIVATE_SERIAL_I32_V1)
#error "WK1 captured Join v1 does not own private-mode leases"
#endif

/* Exactly one real receiver supplies these operations. Successful enter
 * must bind the canonical turn lease and read it back. Leave includes
 * revoke, read, clear and verification. Return includes retire, the actual
 * platform operation, and retired, recording the physical proof even on
 * failure. No substitution of the old mutable lease hooks is sound. */
static WkPhaseV1 wk_exec_enter_v1(const WkReceiverV1 *r, WkBorrowV1 ref);
static WkPhaseV1 wk_exec_leave_v1(const WkReceiverV1 *r, WkBorrowV1 ref);
static WkPhaseV1 wk_exec_return_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                          WkPhysicalV1 *receipt);
/* Function type, not a second definition of the custody adapter's
 * WkJoinSubmitV2 pointer typedef. The C types must match exactly in one
 * TU. Only the statically bound receivers below supply this operation;
 * no user slot, TLS value, dynamic selector or default fallback. */
typedef WkSubmission WkSubmitJoinLocked(WkWork work, WkPrepared *prepared);
static WkSubmission wk_exec_submit_locked_v1(WkWork work, WkPrepared *prepared);
#if defined(WANG_FREESTANDING)
static WkSubmission wk_exec_submit_locked_v2(WkWork work, WkPrepared *prepared);
#else
/* The Hosted owner must provide real bounded supply and admission from the
 * SAME running lifecycle and its own absolute budget, never an old bare
 * queue push. An unaccepted prepared node uses wk_exec_unprepare. */
static WkStatus wk_exec_prepare_join_v1(WkPrepared *prepared);
#endif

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
    wk_exec_unlock(wk_graph_key());

    /* The checked thunk owns PC/mask validation, cancellation at the
     * actual call edge, spills and its real action. No second slot read,
     * direct PC jump, synthetic Stop, or release control on this path. */
    if (call.path == WK_V1_AFTER_CLAIM)
        call.action = r->entry(r->work.frame->slots, r->pc, input == WK_JOIN_TRUE);
    return call;
}

/* Handoff scope: only the original exclusive ready chain produced by
 * rearm or ordinary terminal publication. These operations never collect a
 * cancellation discard chain. Reject an unsupported head BEFORE unlinking
 * it; its original owner must retain the whole suffix, including the
 * charge on every not-yet-transferred frame.
 * G held. Both links and the old dormant traversal pointer must be gone.
 */
static int wk_join_head_locked_v1(const WkBatch *batch, int fresh) {
    const WkFrame *f = batch->ready;
    if (batch->debt.phase != WK_DEBT_NONE || batch->discard || !f ||
        !f->task || !f->entry || !f->admitted ||
        f->target_link || f->dormant_link || f->next_dormant ||
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) != WK_CAPTURED_PLAN ||
        wk_join_input(WK_CAPTURED_PLAN, f->sites, f->pc, f->delivery) == WK_REFUSE)
        return 0;
    const WkTask *t = f->task;
    if (wk_find_task_locked((WkI64)(WkU64)t) != t || t->done || t->body_finished ||
        t->detached || !t->fallible || t->thread || t->ctx || t->entry) return 0;

    /* Live graph nodes, NOT arbitrary caller addresses. A cycle, even a
     * self-link, cannot be handed off and then observed after a free. */
    if (!fresh) return 1; /* suffix of the already bounded list */
    const WkFrame *at = f;
    unsigned count = 0;
    while (at && count < WANG_MAX_RESUMABLE_TASKS) {
        ++count;
        at = at->next;
    }
    return !at;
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
            if (!swept || !wk_discard_head_locked(batch)) {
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
        int known = wk_join_head_locked_v1(batch, fresh);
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
#if defined(WANG_FREESTANDING)
            prep = wk_exec_prepare(WK_RESUME, &prepared);
#else
            prep = wk_exec_prepare_join_v1(&prepared);
#endif
        }
        int reserved = !stopped && prep.site == WK_SITE_OK;
        wk_exec_lock(wk_graph_key());
        if (batch->ready != frame || !wk_join_head_locked_v1(batch, 0) ||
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
            sent = submit_locked(work, &prepared);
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
 * REFUSED authorizes nothing. An accepted token with an incomplete sweep
 * stays HELD even if both heads are null. No caller can project the
 * request result itself to N. */
static int wk_drain_cancelled(WkBatch *batch, WkRequest request) {
    if (!batch || request != WK_REQUEST_APPLIED || batch->debt.phase != WK_DEBT_NONE)
        return 0;
#if defined(WANG_FREESTANDING)
    wk_drain_captured(batch, wk_exec_submit_locked_v2, 1);
#else
    wk_drain_captured(batch, wk_exec_submit_locked_v1, 1);
#endif
    return !wk_batch_pending(batch);
}

#if !defined(WANG_FREESTANDING)
/* Hosted registration may itself publish after rejected initial dispatch.
 * No FS custody record may ever enter this v1-only convenience edge. */
static void wk_flush_join_v1(WkBatch *batch) {
    wk_drain_join_ready(batch, wk_exec_submit_locked_v1);
}
#endif

/* G held, same physical receiver that began this one turn. R requires the
 * canonical adapter's real proof as well as its committed turn transition.
 * Never take an acknowledgement from return status, pointer equality alone
 * or a previous invocation. The entry/leave first cause remains intact. */
static int wk_join_returned_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                     const WkPhysicalV1 *receipt, WkPathV1 path) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_RETURNED) ||
        receipt->status.site != WK_SITE_OK || receipt->ref.live != ref.live ||
        receipt->ref.stamp.incarnation != ref.stamp.incarnation ||
        receipt->ref.stamp.ordinal != ref.stamp.ordinal) return 0;
#if defined(WANG_FREESTANDING)
    if (receipt->proof != WK_V1_HANDLE_CLOSED || receipt->thread != r->thread) return 0;
#else
    if (receipt->proof != WK_V1_DEQUEUE_REVOKED || receipt->thread) return 0;
#endif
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
 * including the real physical receipt; no retry, synthetic release or reuse.
 * SPENT: NEVER inspect T/F through the old turn again. Independently inspect
 * pending: if a list or debt remains, the real receiver must hand that whole
 * original batch to a trusted owner before its stack expires. No completion
 * claim, replay, old-path flush, or worker reuse on an unresolved obligation.
 * A physical return or SPENT alone does not certify an empty batch.
 */
static WkPhaseV1 wk_run_join_bound(const WkReceiverV1 *r, WkBorrowV1 ref,
                                   WkPhysicalV1 *receipt, WkBatch *pending,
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
#if !defined(WANG_FREESTANDING)
    int pending_request = r->live->pending;
#endif
    WkPathV1 path = wk_turn_take_locked_v1(r, ref);
    if (path == WK_V1_NO_HANDOFF) {
        wk_exec_unlock(wk_graph_key());
        wk_exec_note(wk_join_contract_v1());
        return WK_V1_MISMATCH;
    }
#if !defined(WANG_FREESTANDING)
    /* Preserve the old pool's completed pending check on THIS waiter. */
    if (pending_request) frame->task->requested = 1;
#endif
    WkStepKind step = path == WK_V1_AFTER_CLAIM
        ? wk_rearm_join_locked(frame, call.action, pending) : WK_STOP;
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

/* Original four-argument receiver. Hosted uses only this edge. The
 * historical FS turn keeps its own separate unresolved fault obligations. */
static WkPhaseV1 wk_run_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                           WkPhysicalV1 *receipt, WkBatch *pending) {
    return wk_run_join_bound(r, ref, receipt, pending, wk_exec_submit_locked_v1);
}

#if defined(WANG_FREESTANDING)
/* Only the physical receiver owning the enrolled FS v2 record may pass
 * its original pending member. Reject before touching the lease/outputs;
 * an old submitter, even with an identical signature, cannot release or
 * requeue work on behalf of this receiver. No alternate graph or R/N. */
static WkPhaseV1 wk_run_with_submit_v2(const WkReceiverV1 *r, WkBorrowV1 ref,
                                       WkPhysicalV1 *receipt, WkBatch *pending,
                                       WkSubmitJoinLocked *submit_locked) {
    if (submit_locked != wk_exec_submit_locked_v2) return WK_V1_MISMATCH;
    return wk_run_join_bound(r, ref, receipt, pending, submit_locked);
}
#endif
