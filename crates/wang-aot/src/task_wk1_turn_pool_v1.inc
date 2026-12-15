/* INACTIVE WK1 Turn v1 for the single Hosted x64 CRT pool.
 * TU after task_exec_pool_win64, task_pool_lifecycle_win64, turn_v1 and
 * invoke_v1. No second FIFO, consumer, worker allocator, TLS index or FS
 * trampoline. This is the sole Hosted definition of the wk_run declaration:
 * only the actual stack dequeue in wk_pool_serve can enter it. Work + id
 * are NOT a lease. Never install it alongside a raw/unanchored callback.
 *
 * Assembly preconditions: the authenticated host uses ONLY the start below
 * and wk_life_shutdown; all producers (including initial ready) use the v1
 * handoff. No old bare queue push. On lifecycle failure the existing
 * supervisor owns unclaimed nodes exclusively after sealing Q. Active
 * turns never pass to it. A held obligation bars a clean shutdown; there
 * is no recovery/exit policy here. No default route is selected.
 */
#if defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 turn pool requires Hosted Win64 x64 MSVC"
#endif

/* The controller owns these fixed slots from BEFORE startup until after
 * true physical joins. The only writer after startup is the corresponding
 * real worker. Inspect a slot from outside that worker only after its join.
 * Logical IDs start at 2 and are issued once in this one-shot lifecycle:
 * <= WK_LIFE_MAX successful thread creations, no replacement after fault.
 * ID selects reserved space, not a HANDLE, a launch order or authority.
 *
 * Owner storage, not a graph registry. Never retain a stack address,
 * WkPhysicalV1.ref or a pointer from an already SPENT turn. pending is the
 * original intrusive batch, NEVER a copy. A non-spent work item may have
 * consumed input or lost TLS; retaining it does not permit a second try.
 */
typedef struct {
    WkU64 ordinal;
    WkStampV1 observed; /* unresolved physical evidence, NOT a borrow */
    int active, held;
    WkBatch pending;
    WkWork unspent;
    WkPhaseV1 phase, result;
    WkProofV1 proof;
    WkStatus first, cleanup, physical;
} WkPoolCustodyV1;

static struct {
    WkU64 until; /* Q; assigned once, never renewed by preparation or rearm */
    WkPoolCustodyV1 slot[WK_LIFE_MAX];
} wk_pool_owner_v1;

/* Exclusive real host, not a test of who has empty TLS. One absolute
 * GetTickCount64 budget for cold registration and all later worker supply.
 * Not a wall-clock limit on a Wang body, cancellation or a physical join.
 * Once wk_life.started is set, even a failed open still needs the real
 * lifecycle's shutdown and supervisor join, not a reset or another start. */
static WkStatus wk_life_start_v1(WkU64 until) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_pool_owner_v1.until || wk_life.started || wk_pool_last_id != 1 ||
        wk_life.count || wk_pool.retire || wk_pool_turn || wang_worker_id != 1 ||
        wang_current_task || wang_cancel_pending || wk_pool_taint.site != WK_SITE_OK)
        status = wk_pool_error(WK_SITE_CONTRACT);
    else if (until == ~(WkU64)0 || GetTickCount64() >= until)
        status = wk_pool_error(WK_SITE_WAIT);
    else
        wk_pool_owner_v1.until = until;
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    if (status.site != WK_SITE_OK) return status;
    return wk_life_start(until); /* actual watcher, consumer and idle proof */
}

/* No G on prepare. Submit may call this with G; Q never takes G.
 * An expired supply budget may not mint a new one, retract an acceptance
 * or stand in for the actual Q transfer. A future before-block hint must
 * obtain this same deadline before calling wk_life_before_block. */
static WkStatus wk_pool_budget_v1(WkU64 *until) {
    WkStatus status = wk_ok(); /* init precedes entry to G */
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (!wk_life.open || !wk_life_serving_locked() ||
        wk_pool.retire != &wk_life.retire || !wk_pool_owner_v1.until)
        status = wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
    else if (GetTickCount64() >= wk_pool_owner_v1.until)
        status = wk_pool_error(WK_SITE_WAIT);
    else
        *until = wk_pool_owner_v1.until;
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

static WkStatus wk_exec_prepare_join_v1(WkPrepared *prepared) {
    WkU64 until = 0;
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    status = wk_pool_budget_v1(&until);
    if (status.site != WK_SITE_OK) return status;
    return wk_life_prepare_join(until, prepared);
}

/* Same checked class at admission and after crossing the publisher's G. */
static int wk_pool_join_locked_v1(WkWork work) {
    return wk_life_captured_locked(work) && !work.task->thread &&
        work.task->fallible && !work.task->ctx && !work.task->entry;
}

static WkSubmission wk_exec_submit_locked_v1(WkWork work, WkPrepared *prepared) {
    WkU64 until = 0;
    WkSubmission rejected = {0, wk_pool_budget_v1(&until)};
    if (rejected.status.site != WK_SITE_OK) return rejected;
    if (!wk_pool_join_locked_v1(work)) {
        rejected.status = wk_pool_error(WK_SITE_CONTRACT);
        return rejected;
    }
    /* wk_life_submit_locked proves the actual role, and the FIFO checks
     * real unreserved idle capacity, retire and closure at publication.
     * Only its accepted member transfers work. No inline callback. */
    return wk_life_submit_locked(work, prepared);
}

/* The sole call site constructs this holder on the synchronous receiver
 * stack. C first-member projection ONLY after authenticating that in-scope
 * receiver. No reference to the already-freed FIFO node is involved. */
typedef struct {
    WkReceiverV1 receiver;
    WkPoolTurn *dequeued;
    WkPoolCustodyV1 *slot;
} WkPoolReceiverV1;

static WkPoolCustodyV1 *wk_pool_slot_v1(WkI64 id) {
    if (id < 2 || id > WK_LIFE_MAX + 1) return NULL;
    return &wk_pool_owner_v1.slot[id - 2];
}

/* Before every physical operation recheck the exact stack sidecar, not
 * merely its work fields. The initial TLS sidecar belongs to the worker;
 * its binding pointer, unlike the current Task, identifies THIS activation. */
static int wk_pool_anchor_v1(const WkReceiverV1 *r) {
    const WkPoolReceiverV1 *anchor = (const WkPoolReceiverV1 *)r;
    WkPoolCustodyV1 *slot = wk_pool_slot_v1(wang_worker_id);
    return slot && slot == anchor->slot && slot->active && !slot->held &&
        slot->ordinal == r->stamp.ordinal && wang_worker_id == r->worker_id &&
        !r->thread && anchor->dequeued == wk_pool_turn && wk_pool_same_turn(r->work);
}

/* No callbacks, locks or competing erasure between observation and
 * mutation. Unrelated/mismatching TLS is NEVER ours to clear. */
static WkStatus wk_pool_clear_v1(const WkReceiverV1 *r) {
    if (!wk_pool_anchor_v1(r) || !wk_pool_turn->attempted ||
        wk_pool_turn->binding != &r->live->lease || wang_current_task != r->work.task)
        return wk_pool_error(WK_SITE_TLS_CLEAR);
    wk_pool_turn->binding = NULL;
    wang_current_task = NULL;
    wang_cancel_pending = 0;
    WkTask *after = NULL;
    WkStatus read = wk_exec_current(&after);
    if (read.site != WK_SITE_OK) return read;
    if (after || wang_current_task || wang_cancel_pending ||
        !wk_pool_anchor_v1(r) || wk_pool_turn->binding)
        return wk_pool_error(WK_SITE_TLS_CLEAR);
    return read;
}

static WkPhaseV1 wk_exec_enter_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_ENTERING) ||
        !wk_pool_anchor_v1(r) || wk_pool_turn->attempted) return WK_V1_MISMATCH;
    wk_pool_turn->attempted = 1;
    WkTask *current = NULL;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current || wk_pool_turn->binding ||
        wang_current_task || wang_cancel_pending)
        return wk_turn_fault_v1(r, ref, WK_V1_ENTERING,
            wk_first_status(status, wk_pool_error(WK_SITE_TLS_GET)), wk_ok());

    /* This installation is on the actual dequeue thread. Neither the
     * controller nor another worker can perform it by proxy. */
    wang_current_task = r->work.task;
    wk_pool_turn->binding = &r->live->lease;
    status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK && current == r->work.task && !wang_cancel_pending &&
        wk_pool_anchor_v1(r) && wk_pool_turn->binding == &r->live->lease)
        return wk_turn_entered_v1(r, ref, WK_V1_BOUND, current, status, wk_ok());

    /* CRT TLS has no ordinary failed-set receipt. An inconsistent read
     * is not clean denial, even if rollback of our exact binding works. */
    WkStatus cleanup = wk_pool_clear_v1(r);
    return wk_turn_fault_v1(r, ref, WK_V1_ENTERING,
        wk_first_status(status, wk_pool_error(WK_SITE_TLS_SET)), cleanup);
}

static WkPhaseV1 wk_exec_leave_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_leave_v1(r, ref)) return WK_V1_MISMATCH;
    WkTask *current = NULL;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || !wk_pool_anchor_v1(r) ||
        wk_pool_turn->binding != &r->live->lease || !wk_pool_turn->attempted ||
        current != r->work.task)
        return wk_turn_left_v1(r, ref, 0, WK_V1_UNKNOWN, current,
            wk_first_status(status, wk_pool_error(WK_SITE_TLS_GET)), wk_ok());

    int pending = wang_cancel_pending;
    wk_exec_lock(wk_graph_key());
    if (!wk_turn_record_locked_v1(r, r->live->path == WK_V1_AFTER_CLAIM, 0))
        status = wk_pool_error(WK_SITE_CONTRACT);
    wk_exec_unlock(wk_graph_key());
    WkStatus clear = wk_pool_clear_v1(r);
    return wk_turn_left_v1(r, ref, pending,
        clear.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN, NULL, status, clear);
}

/* G held until the kernel consumes the result. This is NOT a thread
 * return: revoke the exact dequeue while its worker is still active.
 * Only wk_pool_serve may decrement active after this entire call; only
 * the physical controller can join/close that worker at shutdown. */
static WkPhaseV1 wk_exec_return_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                          WkPhysicalV1 *receipt) {
    if ((!wk_turn_matches_v1(r, ref, WK_V1_CLOSED) &&
         !wk_turn_matches_v1(r, ref, WK_V1_TAINTED)) ||
        !wk_pool_anchor_v1(r) || !wk_pool_turn->attempted ||
        !receipt || receipt->ref.live || receipt->ref.stamp.incarnation ||
        receipt->ref.stamp.ordinal || receipt->proof != WK_V1_NO_PROOF ||
        receipt->thread || receipt->status.site != WK_SITE_OK ||
        receipt->status.source != WK_NONE || receipt->status.code || receipt->status.has_code)
        return WK_V1_MISMATCH;

    WkPhaseV1 phase = wk_turn_retire_locked_v1(r, ref);
    if (phase != WK_V1_RETIRING && phase != WK_V1_RETIRING_TAINTED)
        return WK_V1_MISMATCH;
    receipt->ref = ref;
    WkPoolTurn *dequeued = wk_pool_turn;
    WkTask *current = NULL;
    receipt->status = wk_exec_current(&current);
    if (receipt->status.site == WK_SITE_OK) {
        if (current || dequeued->binding || wang_current_task || wang_cancel_pending) {
            receipt->status = wk_pool_error(WK_SITE_TLS_CLEAR);
        } else {
            dequeued->work.task = NULL;
            dequeued->work.frame = NULL;
            dequeued->work.kind = WK_NO_WORK;
            dequeued->returned = 1;
            if (wk_pool_turn == dequeued && dequeued->returned && !dequeued->binding &&
                dequeued->work.kind == WK_NO_WORK && !dequeued->work.task &&
                !dequeued->work.frame && wang_worker_id == r->worker_id)
                receipt->proof = WK_V1_DEQUEUE_REVOKED;
            else
                receipt->status = wk_pool_error(WK_SITE_CONTRACT);
        }
    }
    return wk_turn_retired_locked_v1(r, *receipt);
}

/* No locks. Stop further acceptance and notify the EXISTING supervisor.
 * The caller already retains its own unsettled items. Never return a
 * contaminated worker to idle, never mark queued/active work successful
 * to make a budget, and never close a worker's physical handle here. */
static void wk_pool_stop_turn_v1(WkStatus reason) {
    if (reason.site == WK_SITE_OK) reason = wk_pool_error(WK_SITE_CONTRACT);
    wk_pool_taint = wk_first_status(wk_pool_taint, reason);
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    wk_life_trip_locked(wk_pool_taint);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
}

/* Sole synchronous call from wk_pool_serve immediately after its real
 * dequeue and release of Q. The OS worker is already registered; the
 * FIFO node has been freed. No use of a proposed ID to create a worker,
 * no callback from main, no interleaving between turns on that worker.
 * The ordinary receiver's sidecar and active charge last until we return.
 */
static void wk_run(WkWork work, WkI64 worker_id) {
    WkPoolTurn *dequeued = wk_pool_turn;
    WkPoolCustodyV1 *slot = wk_pool_slot_v1(wang_worker_id);
    if (!dequeued || dequeued->attempted || dequeued->returned ||
        !wk_pool_same_turn(work) || worker_id != wang_worker_id) {
        /* A naked call or replay has no authority over a real turn. */
        wk_exec_note(wk_pool_error(WK_SITE_CONTRACT));
        return;
    }
    if (!slot || slot->active || slot->held || slot->pending.ready || slot->pending.discard) {
        /* Not reachable from a correctly registered consumer. Never
         * overwrite prior custody or claim a bare worker ID is a receipt. */
        wk_pool_stop_turn_v1(wk_pool_error(WK_SITE_CONTRACT));
        return;
    }

    slot->active = 1;
    WkStampV1 stamp = wk_next_stamp_v1(worker_id, slot->ordinal);
    if (stamp.ordinal) slot->ordinal = stamp.ordinal;
    WkTurnV1 live = {0};
    WkPhysicalV1 receipt = {0};
    wk_exec_lock(wk_graph_key()); /* publisher barrier before ANY T/F read */
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    /* An already accepted turn can race sealing. Do not steal it, wait
     * for its own controller or retroactively apply the cold-start budget. */
    int owned = wk_pool_owner_v1.until && wk_life.started && !wk_pool.closed &&
        wk_pool.retire == &wk_life.retire && wk_pool.workers && wk_pool.active &&
        worker_id <= wk_pool_last_id && worker_id - 1 <= (WkI64)wk_life.count;
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    int valid = owned && stamp.ordinal && wk_pool_join_locked_v1(work);
    const WkPoolReceiverV1 here = {
        {&here.receiver, &live, stamp, work, valid ? work.frame->entry : 0,
         valid ? work.frame->pc : 0, worker_id,
         valid ? work.frame->delivery : FS_RESUME_WAITING, NULL},
        dequeued, slot
    };
    WkBorrowV1 ref = {&live, stamp};
    int begun = valid && wk_pool_anchor_v1(&here.receiver) &&
        wk_turn_begin_locked_v1(&here.receiver, ref);
    wk_exec_unlock(wk_graph_key());

    WkPhaseV1 result = begun
        ? wk_run_v1(&here.receiver, ref, &receipt, &slot->pending) : WK_V1_MISMATCH;
    /* SPENT forbids even looking up the old frame through the anchor.
     * Check only the physical proof, worker-local sidecar and pending
     * custody here. N is NOT inferred from the callback or the TLS clear. */
    int spent = live.phase == WK_V1_SPENT;
    int returned = spent && result == WK_V1_SPENT &&
        receipt.ref.live == &live && receipt.ref.stamp.incarnation == worker_id &&
        receipt.ref.stamp.ordinal == stamp.ordinal && receipt.proof == WK_V1_DEQUEUE_REVOKED &&
        receipt.status.site == WK_SITE_OK && !receipt.thread && wk_pool_turn == dequeued &&
        dequeued->attempted && dequeued->returned && !dequeued->binding &&
        worker_id == wang_worker_id && !wang_current_task && !wang_cancel_pending &&
        wk_pool_taint.site == WK_SITE_OK;

    if (!returned || slot->pending.ready || slot->pending.discard) {
        /* Fault ownership: zero or one unspent graph transfer, the actual
         * residual batch in place and value-only physical evidence. No
         * close, replay, second dispatch or synthetic terminal notice.
         * Drop only an internal reference to OUR dying stack, never a
         * foreign binding. This operation is NOT evidence of revocation. */
        if (!spent) slot->unspent = work;
        slot->phase = live.phase;
        slot->result = result;
        slot->observed = receipt.ref.stamp;
        slot->proof = receipt.ref.live == &live &&
            receipt.ref.stamp.incarnation == worker_id && receipt.ref.stamp.ordinal == stamp.ordinal
            ? receipt.proof : WK_V1_NO_PROOF;
        slot->physical = receipt.status;
        slot->first = wk_first_status(live.first,
            wk_first_status(receipt.status,
                wk_first_status(wk_pool_taint, wk_pool_error(WK_SITE_CONTRACT))));
        slot->cleanup = live.cleanup;
        slot->held = 1;
        if (dequeued->binding == &live.lease) dequeued->binding = NULL;
        wk_pool_stop_turn_v1(slot->first);
        if (slot->cleanup.site != WK_SITE_OK) wk_exec_note(slot->cleanup);
        return;
    }

    /* Empty original batch AND exact return. The worker is not yet idle,
     * joined or closed. Only its next dequeue may advance this ordinal.
     * Never let the same incarnation wrap and reuse an old stamp. */
    if (live.first.site != WK_SITE_OK) wk_exec_note(live.first);
    slot->active = 0;
    if (stamp.ordinal == ~(WkU64)0)
        wk_pool_stop_turn_v1(wk_pool_error(WK_SITE_THREAD));
}
