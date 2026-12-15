/* INACTIVE WK1, Hosted x64 only. After task_wk1_turn_pool_v1.inc.
 * One authentic process entry owns startup, external admission and shutdown.
 * It must retain its original, zero-initialized authority until process exit,
 * including after a partial startup or an incomplete join. The address, like
 * a worker's physical receiver, is private: NEVER supplied as a Wang value.
 * No recovery, restart, public ABI, default selector or replacement worker.
 *
 * Assembly requirements: this is the ONLY registration of ordinary checked
 * captured Join. Its first delivery and the existing v1 ready/rearm drain use
 * the same wk_pool_budget_v1 -> prepare_join_v1 -> submit_locked_v1 gates.
 * The caller supplies the genuine checked thunk, evaluated four words and
 * exactly their retained owners. Shape, TLS, user handles or Thread.Id alone
 * cannot grant that authority. No raw, detached, token, packet, serial, timer,
 * alternate register/flush, test root or external observer may enter here.
 * An existing real registered target is required; this does not invent the
 * first target for an empty graph. The host must seal all other producers.
 */
#if defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 supervised entry requires the Hosted Win64 x64 MSVC adapter"
#endif

typedef struct WkHostV1 {
    const struct WkHostV1 *self;
    DWORD thread; /* corroborates the live caller, not a logical ID or a HANDLE */
    WkU64 supply_until;
} WkHostV1;

typedef enum {
    WK_HOST_COLD, WK_HOST_STARTING, WK_HOST_LIVE, WK_HOST_DRAINING,
    WK_HOST_JOINED, WK_HOST_FAILED_BEFORE_START
} WkHostPhaseV1;

/* One synchronous posting scratch per actual producer, bounded even on
 * fault. This is NOT the active receiver's own R/N batch. A nested launch
 * happens before the invoking worker can retire its original turn. Keep
 * those two ownership intervals disjoint. The slot holds the original lists
 * in place, not a copied frame, queryable stack address, or second queue. */
typedef struct {
    int busy, held;
    WkBatch batch;
} WkPostV1;

static struct {
    const WkHostV1 *owner;
    WkHostPhaseV1 phase;
    WkStatus startup;
    WkPostV1 post[1 + WK_LIFE_MAX]; /* host; worker incarnation 2..1025 */
} wk_hosted_v1; /* G. Only the synchronous post owner accesses its busy batch. */

/* G held. The bootstrap caller is independently authenticated, executes
 * on this same live thread throughout, and serializes host operations.
 * Empty TLS (also true on e.g. the supervisor) is never authorization. */
static int wk_hosted_controller_locked_v1(const WkHostV1 *host) {
    return host && host == wk_hosted_v1.owner && host->self == host &&
        host->thread == GetCurrentThreadId() && wang_worker_id == 1 &&
        !wk_pool_turn && !wang_current_task && !wang_cancel_pending &&
        wk_pool_taint.site == WK_SITE_OK;
}

static WkStatus wk_hosted_start_v1(WkHostV1 *host, WkU64 until) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    wk_exec_lock(wk_graph_key());
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (!host || wk_hosted_v1.owner || wk_hosted_v1.phase != WK_HOST_COLD ||
        host->self || host->thread || host->supply_until ||
        wk_life.started || wk_pool_owner_v1.until || wk_life.launching ||
        fs_pending_workers || fs_live_resume || fs_dormant_resumes ||
        wk_pool_turn || wang_worker_id != 1 || wang_current_task ||
        wang_cancel_pending || wk_pool_taint.site != WK_SITE_OK)
        status = wk_join_contract_v1();
    else if (until == ~(WkU64)0 || GetTickCount64() >= until)
        status = wk_pool_error(WK_SITE_WAIT);
    else {
        host->self = host;
        host->thread = GetCurrentThreadId();
        host->supply_until = until;
        wk_hosted_v1.owner = host;
        wk_hosted_v1.phase = WK_HOST_STARTING;
    }
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    wk_exec_unlock(wk_graph_key());
    if (status.site != WK_SITE_OK) return status;

    status = wk_life_start_v1(until); /* real supervisor + real idle consumer */
    wk_exec_lock(wk_graph_key());
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (status.site == WK_SITE_OK && (!wk_hosted_controller_locked_v1(host) ||
        !wk_life.started || !wk_life.open || !wk_life_serving_locked() ||
        wk_pool_owner_v1.until != until || wk_pool.retire != &wk_life.retire ||
        !wk_life.supervisor.handle || wk_life.supervisor.finished ||
        !wk_pool.workers || !wk_pool.idle || wk_pool.queued || wk_pool.active))
        status = wk_first_status(wk_life.failure, wk_join_contract_v1());
    if (status.site == WK_SITE_OK && GetTickCount64() >= until)
        status = wk_pool_error(WK_SITE_WAIT);
    wk_hosted_v1.startup = status;
    if (status.site == WK_SITE_OK) wk_hosted_v1.phase = WK_HOST_LIVE;
    else if (wk_life.started) {
        wk_hosted_v1.phase = WK_HOST_DRAINING;
        if (wk_life.failure.site == WK_SITE_OK) wk_life_trip_locked(status);
    } else wk_hosted_v1.phase = WK_HOST_FAILED_BEFORE_START;
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    wk_exec_unlock(wk_graph_key());
    return status;
}

/* Only this original controller, after closing outside producers. Preserve
 * real worker-side descendants while the lifecycle drains. A timeout does
 * not lose an owned handle, renew supply, or authorize unloading the TU. */
static WkLifeEnd wk_hosted_shutdown_v1(const WkHostV1 *host, WkU64 until) {
    WkLifeEnd end = {0};
    end.first = wk_exec_init();
    if (end.first.site != WK_SITE_OK) return end;
    wk_exec_lock(wk_graph_key());
    if (!wk_hosted_controller_locked_v1(host) || wk_hosted_v1.post[0].busy ||
        until == ~(WkU64)0 || (wk_hosted_v1.phase != WK_HOST_LIVE &&
                               wk_hosted_v1.phase != WK_HOST_DRAINING)) {
        end.first = wk_join_contract_v1();
        wk_exec_unlock(wk_graph_key());
        return end;
    }
    wk_hosted_v1.phase = WK_HOST_DRAINING;
    wk_exec_unlock(wk_graph_key());

    end = wk_life_shutdown(until); /* no G/Q: actual drain, wait and close */
    wk_exec_lock(wk_graph_key());
    end.first = wk_first_status(wk_hosted_v1.startup, end.first);
    if (end.quiet) {
        for (unsigned i = 0; i <= WK_LIFE_MAX; ++i) {
            WkPostV1 *post = &wk_hosted_v1.post[i];
            if (post->busy || post->held || wk_batch_pending(&post->batch)) {
                end.first = wk_first_status(end.first, wk_join_contract_v1());
                break;
            }
        }
        if (end.first.site != WK_SITE_OK) end.quiet = 0;
        else wk_hosted_v1.phase = WK_HOST_JOINED;
    }
    wk_exec_unlock(wk_graph_key());
    return end;
}

/* G held. Non-null host means the trusted synchronous root; a worker MUST
 * instead use the active TLS binding of the real claimed callback. This TU
 * permits only wk_exec_enter_v1 to install that binding, always the lease
 * member of the canonical WkTurnV1. The lease is read before recovering its
 * containing turn, never projected from a caller address or a prior borrow.
 * This projection is invalid if the old standalone activation is installed. */
static WkPostV1 *wk_hosted_source_locked_v1(const WkHostV1 *host, WkTask *current) {
    if (host) {
        if (current || wk_hosted_v1.phase != WK_HOST_LIVE ||
            !wk_hosted_controller_locked_v1(host)) return NULL;
        return &wk_hosted_v1.post[0];
    }
    if (!current || !wk_hosted_v1.owner ||
        (wk_hosted_v1.phase != WK_HOST_LIVE && wk_hosted_v1.phase != WK_HOST_DRAINING) ||
        !wk_pool_turn || !wk_pool_turn->attempted || !wk_pool_turn->binding ||
        wk_pool_taint.site != WK_SITE_OK || wang_current_task != current ||
        wk_pool_turn->returned) return NULL;
    WkPoolCustodyV1 *slot = wk_pool_slot_v1(wang_worker_id);
    WkActivation *a = wk_pool_turn->binding;
    if (!slot || !slot->active || slot->held || !a->open ||
        a->role != WK_JOIN || a->worker_id != wang_worker_id ||
        a->work.kind != WK_RESUME || a->work.task != current ||
        !wk_pool_same_turn(a->work) || wk_find_task_locked((WkI64)(WkU64)current) != current)
        return NULL;

    WkTurnV1 *live = CONTAINING_RECORD(a, WkTurnV1, lease);
    const WkReceiverV1 *r = live->owner;
    WkBorrowV1 ref = {live, {wang_worker_id, slot->ordinal}};
    if (!wk_turn_matches_v1(r, ref, WK_V1_CLAIMED) ||
        live->path != WK_V1_AFTER_CLAIM || !wk_pool_anchor_v1(r) ||
        !wk_turn_record_locked_v1(r, 1, 0) || r->work.task != current ||
        current->body_failed) return NULL;
    return &wk_hosted_v1.post[wang_worker_id - 1];
}

typedef struct {
    const WkHostV1 *host;
    WkTask *creator;
    WkPostV1 *post;
    WkU64 until;
} WkHostCallV1;

/* No locks on entry or return. The original checked registration and the
 * before-block edge use the same supervision and absolute supply budget
 * as v1 rearm. Neither a hint nor this reservation admits a task. */
static WkStatus wk_hosted_begin_v1(const WkHostV1 *host, WkHostCallV1 *call) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    status = wk_exec_current(&call->creator);
    if (status.site != WK_SITE_OK) return status;
    wk_exec_lock(wk_graph_key());
    WkPostV1 *post = wk_hosted_source_locked_v1(host, call->creator);
    if (!post || post->busy || post->held || wk_batch_pending(&post->batch))
        status = wk_join_contract_v1();
    else {
        status = wk_pool_budget_v1(&call->until);
        if (status.site == WK_SITE_OK && call->until != wk_hosted_v1.owner->supply_until)
            status = wk_join_contract_v1();
        if (status.site == WK_SITE_OK) {
            post->busy = 1;
            call->host = host;
            call->post = post;
        }
    }
    wk_exec_unlock(wk_graph_key());
    return status;
}

static WkStatus wk_hosted_end_v1(WkHostCallV1 *call, WkStatus status) {
    wk_exec_lock(wk_graph_key());
    WkPostV1 *post = call->post;
    if (!post->busy || post->held || wk_batch_pending(&post->batch)) {
        /* Unknown head is never retried, copied or discarded. Its charge
         * and original list survive the caller. Seal the actual FIFO. */
        WkStatus fault = wk_join_contract_v1();
        post->held = 1;
        AcquireSRWLockExclusive(&wk_pool_q.lock);
        wk_life_trip_locked(fault);
        ReleaseSRWLockExclusive(&wk_pool_q.lock);
        status = wk_first_status(status, fault);
    }
    post->busy = 0;
    wk_exec_unlock(wk_graph_key());
    return status;
}

/* Only on a real pending block, after checking cancellation, and after
 * dropping C/G/S/Q. Recheck the predicate AND cancellation before waiting.
 * No grow from a parked frame. Future channel/Join sites must use this
 * instead of the old eligibility-only hint; no site is switched here. */
static WkStatus wk_hosted_before_block_v1(const WkHostV1 *host) {
    WkHostCallV1 call = {0};
    WkStatus status = wk_hosted_begin_v1(host, &call);
    if (status.site != WK_SITE_OK) return status;
    status = wk_life_before_block(call.until);
    return wk_hosted_end_v1(&call, status);
}

typedef struct {
    WkAdmission admission; /* the only answer to "who owns the captures?" */
    WkTask *task;          /* genuine, process-lifetime iff taken */
    WkStatus status;       /* independent infrastructure observation */
    int cancelled;         /* observed before transfer; no child was created */
} WkHostJoinV1;

/* All masked slots must already be real tasks in this registry. Compute
 * readiness only to decide whether to prepare a node. The graph rechecks
 * every slot and alone computes delivery and publishes under the same G. */
static int wk_hosted_immediate_locked_v1(WkFrame *f, WkTask *creator) {
    unsigned trips = (unsigned)WANG_RESUME_TRIPS(f->targets);
    unsigned first = wang_resume_selected_slot(f->targets, 1, trips ? trips - 1 : 0);
    unsigned mask = (unsigned)WANG_RESUME_TASK_MASK(f->targets);
    WkTask *target = NULL;
    for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i) {
        if (!(mask & (1u << i))) continue;
        WkTask *task = wk_find_task_locked(f->slots[i]);
        if (!task) return -1;
        if (i == first) target = task;
    }
    if (!target) return -1;
    if (target->done) return 1;
    for (WkTask *at = creator; at; at = at->parent)
        if (at == target) return 1; /* ordinary cycle: genuine false */
    return 0;
}

/* G held; no init, allocation or growth under G. Q spans the actual graph
 * registration: a concurrently closing supervisor cannot slip between an
 * optimistic budget check and the registry, parent or dormant-list write.
 * A full frame table still gets the authentic taken/Failed disposition.
 * No queue sidecar is needed for capacity rejection or a parked frame. */
static WkStatus wk_hosted_take_locked_v1(WkHostCallV1 *call, WkFrame *f,
                                         int prepared, WkAdmission *take) {
    WkStatus status = wk_ok();
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (!wk_life.started || !wk_life.open || !wk_life_serving_locked() ||
        wk_pool.retire != &wk_life.retire || !wk_life.supervisor.handle ||
        wk_life.supervisor.finished || !wk_pool.workers ||
        wk_pool_owner_v1.until != call->until)
        status = wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
    else if (GetTickCount64() >= call->until)
        status = wk_pool_error(WK_SITE_WAIT);
    else if (prepared && fs_live_resume < WANG_MAX_RESUMABLE_TASKS &&
             (wk_life.launching || wk_pool.workers != wk_life.count ||
              wk_pool.idle <= wk_pool.queued))
        status = wk_pool_error(WK_SITE_QUEUE);
    else {
        *take = wk_take_join_locked(f, call->creator, &call->post->batch);
        if (*take == WK_CALLER_OWNS) status = wk_join_contract_v1();
    }
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

/* Unlocked caller, exclusively owned, zeroed task/frame. At most one
 * unlocked preparation; neither the snapshot nor a spare consumer is a
 * reservation. G stays held from the final proof through the first arm
 * and, only for an immediately ready delivery, until actual FIFO transfer.
 * The same receiver and the same invocation handle all later PCs. */
static WkHostJoinV1 wk_hosted_post_v1(WkHostCallV1 *call, WkFrame *f) {
    WkHostJoinV1 result = {WK_CALLER_OWNS, NULL, wk_ok(), 0};
    WkBatch *batch = &call->post->batch;
    WkPrepared prepared = {WK_NO_WORK, NULL};
    int reserved = 0, dispose = 0;
    for (;;) {
        WkTask *current = NULL;
        result.status = wk_exec_current(&current);
        if (result.status.site != WK_SITE_OK) break;
        wk_exec_lock(wk_graph_key());
        if (current != call->creator ||
            wk_hosted_source_locked_v1(call->host, current) != call->post ||
            !call->post->busy || call->post->held || wk_batch_pending(batch)) {
            result.status = wk_join_contract_v1();
            wk_exec_unlock(wk_graph_key());
            break;
        }
        if (wang_cancel_pending || wk_cancel_requested_locked(current)) {
            /* No registration: never put WAITING on a ready queue. */
            result.cancelled = 1;
            wk_exec_unlock(wk_graph_key());
            break;
        }

        int ready = wk_hosted_immediate_locked_v1(f, current);
        if (ready < 0) {
            result.status = wk_join_contract_v1();
            wk_exec_unlock(wk_graph_key());
            break;
        }
        if (ready && !reserved && fs_live_resume < WANG_MAX_RESUMABLE_TASKS) {
            wk_exec_unlock(wk_graph_key());
            result.status = wk_exec_prepare_join_v1(&prepared);
            if (result.status.site != WK_SITE_OK) break;
            reserved = 1;
            continue; /* re-prove creator, target, capacity, watcher and deadline */
        }

        WkTask *task = f->task;
        result.status = wk_hosted_take_locked_v1(call, f, reserved, &result.admission);
        if (result.admission != WK_CALLER_OWNS) result.task = task;
        if (result.admission == WK_TAKEN_REJECTED) {
            dispose = 1; /* no live/pending charge */
        } else if (result.admission == WK_TICKET_ADMITTED && batch->ready) {
            /* Only THIS unlinked first head can be sent. On an unknown
             * head retain the entire untouched batch in producer custody.
             * No graph cancellation or target notification can interrupt
             * registration-to-submit while this caller owns G. */
            if (!reserved || batch->ready != f || f->next ||
                !wk_join_head_locked_v1(batch, 1)) {
                result.status = wk_join_contract_v1();
            } else {
                WkWork work = {WK_RESUME, task, f};
                batch->ready = NULL;
                WkSubmission sent = wk_exec_submit_locked_v1(work, &prepared);
                result.status = sent.status;
                if (sent.accepted) reserved = 0; /* NEVER consult f again */
                else {
                    dispose = 1; /* receipt survives rejection, release first */
                    if (result.status.site == WK_SITE_OK)
                        result.status = wk_join_contract_v1();
                }
            }
        }
        /* No ready head on successful registration: the target owns both
         * links. The next terminal/cancel winner, not this caller, owns F. */
        wk_exec_unlock(wk_graph_key());
        break;
    }
    if (reserved) wk_exec_unprepare(&prepared);
    if (dispose) {
        if (wk_dispose_join(f, result.admission, 1, batch) != WK_TERM_UNRESOLVED)
            wk_flush_join_v1(batch); /* end_v1 checks both heads AND debt */
    }
    return result;
}

/* The existing generated call site must preserve exactly this ownership
 * split: no task => caller rolls back retained captures; real task =>
 * original captured frame owns even a failed dispatch. Never retry a
 * non-null result because its machine status is not OK. */
static WkHostJoinV1 wk_hosted_register_v1(const WkHostV1 *host, fs_resume_entry entry,
                                          WkI64 sites, WkU64 targets, WkU64 edges,
                                          const WkI64 *captures) {
    WkHostJoinV1 result = {WK_CALLER_OWNS, NULL, wk_join_contract_v1(), 0};
    if (!entry || wk_resume_plan(sites, targets, edges, captures) != WK_CAPTURED_PLAN)
        return result;
    WkHostCallV1 call = {0};
    result.status = wk_hosted_begin_v1(host, &call);
    if (result.status.site != WK_SITE_OK) return result;
    void *record = NULL, *storage = NULL;
    result.status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (result.status.site == WK_SITE_OK)
        result.status = wk_exec_alloc_zero(sizeof(WkFrame), &storage);
    if (result.status.site == WK_SITE_OK) {
        WkFrame *f = storage;
        f->task = record;
        f->entry = entry;
        f->sites = (WkU32)sites;
        f->targets = targets;
        f->edges = edges;
        for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i)
            f->slots[i] = captures[i];
        result = wk_hosted_post_v1(&call, f);
    }
    if (result.admission == WK_CALLER_OWNS) {
        if (storage) wk_exec_free(storage);
        if (record) wk_exec_free(record);
    }
    result.status = wk_hosted_end_v1(&call, result.status);
    return result;
}

/* Same authenticated synchronous post as first registration. The
 * controller or current claimed worker exclusively owns the posting slot;
 * the invoking worker's physical turn is not borrowed for cleanup. */
static WkCancellation wk_hosted_cancel_v1(const WkHostV1 *host, WkTask *task, WkI64 token) {
    WkCancellation out = {WK_REQUEST_REFUSED, wk_ok(), 0};
    WkHostCallV1 call = {0};
    out.status = wk_hosted_begin_v1(host, &call);
    if (out.status.site != WK_SITE_OK) return out;
    WkBatch *batch = &call.post->batch;
    WkTask *current = 0;
    out.status = wk_exec_current(&current);
    if (out.status.site == WK_SITE_OK) {
        wk_exec_lock(wk_graph_key());
        if (current == call.creator && call.post->busy && !call.post->held &&
            wk_hosted_source_locked_v1(host, current) == call.post)
            out.request = wk_request_owned_locked(task, token, batch);
        if (out.request == WK_REQUEST_REFUSED || out.request == WK_REQUEST_HELD)
            out.status = wk_join_contract_v1();
        wk_exec_unlock(wk_graph_key());
    }
    if (out.request == WK_REQUEST_APPLIED) wk_drain_cancelled(batch, out.request);
    out.held = wk_batch_pending(batch);
    out.status = wk_hosted_end_v1(&call, out.status);
    return out;
}
