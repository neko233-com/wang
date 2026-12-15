/* WK1 Turn v1: checked FS, ordinary captured Join only. Same TU after
 * the common record types. Internal receiver operands:
 *   run / enter / claim_join_locked / leave / return_locked all borrow
 *   (const WkReceiverV1 *actual, WkBorrowV1 ref), NOT just WkWork or TLS.
 * Only these steps update lease.open; old hooks which also mutate it are
 * NOT composable wrappers. These are state transitions only. They
 * never change T/F, call a thunk, touch TLS, detach/close a handle or decide
 * a terminal result. Compare phase results explicitly: neither uncertainty
 * nor an entry refusal authorizes a body, even after a phase change.
 *
 * TRUST BOUNDARY: actual is a const, independent receipt in the exclusive
 * physical receiver's stack frame. FS captures its handle under the first G.
 * A future pool adapter would replace its per-dequeue sidecar,
 * retaining the actual address through return, never the freed FIFO node.
 * Only those receivers can supply actual, not a ref, T/F, or an ID.
 * Capture both addresses and the stamp ONCE. No address may escape the
 * dynamic extent, even to validate a later borrow. No new TLS or registry.
 * A token is not a proof of provenance; C cannot prove these preconditions.
 * The sidecar's owner is an actual pool worker, not an idle/queue count.
 * Raw, packets, serial, deadlines and case leases are outside this model.
 *
 * One synchronous owner; no reentry. Record reads require G. Side effects
 * stay in the future adapter: TLS unlocked, graph claim/return under G,
 * user execution and disposal unlocked. No Q while crossing G. No missed
 * or ambiguous step may be interpreted as a rejected submission, a fresh
 * lease, a free ticket, or permission to run, retry or recycle the worker.
 */
typedef struct WkTurnV1 WkTurnV1;
typedef struct { WkI64 incarnation; WkU64 ordinal; } WkStampV1;
typedef struct { WkTurnV1 *live; WkStampV1 stamp; } WkBorrowV1;

typedef struct WkReceiverV1 {
    const struct WkReceiverV1 *self;
    WkTurnV1 *live;
    WkStampV1 stamp;
    WkWork work;
    fs_resume_entry entry;
    WkI64 pc, worker_id;
    WkDelivery delivery;
    fs_handle thread; /* borrow only, never a right to close */
} WkReceiverV1;

typedef enum {
    WK_V1_MISMATCH = -1, WK_V1_FRESH = 0, WK_V1_ENTERING, WK_V1_OPEN,
    WK_V1_CLAIMING, WK_V1_CLAIMED,
    WK_V1_LEAVING, WK_V1_CLOSED, WK_V1_RETIRING, WK_V1_RETURNED,
    WK_V1_SPENT, WK_V1_TAINTED, WK_V1_RETIRING_TAINTED, WK_V1_UNSETTLED
} WkPhaseV1;

typedef enum {
    WK_V1_NO_HANDOFF, WK_V1_AFTER_CLAIM, WK_V1_NO_BODY, WK_V1_CLEAN_DENIAL
} WkPathV1;

struct WkTurnV1 {
    const WkReceiverV1 *owner; /* fixed after bind; never a lookup key */
    WkActivation lease;       /* fixed address, open only on verified TLS */
    WkPhaseV1 phase;
    WkPathV1 path;
    int pending;              /* not the target outcome or a token write */
    WkStatus first, cleanup;
};

/* Adapter supplies its existing never-recycled physical allocation ordinal,
 * not the OS TID or Task ID. FS starts one thread per transfer. The pool
 * keeps a separate per-worker dequeue count; retire BEFORE another idle
 * registration when exhausted. Zero is not a stamp. No counter lives here. */
static WkStampV1 wk_next_stamp_v1(WkI64 incarnation, WkU64 previous) {
    WkStampV1 stamp = {0};
    if (incarnation < 2 || previous == ~(WkU64)0) return stamp;
    if (previous) return stamp;
    stamp.incarnation = incarnation;
    stamp.ordinal = previous + 1;
    return stamp;
}

/* Inspect only a trusted live receiver. Never dereference a submitted
 * address. Reject stale/copy/wrong-phase operations without changing even
 * the current diagnostic. Check phase before any potential T/F access. */
static int wk_turn_matches_v1(const WkReceiverV1 *r, WkBorrowV1 ref, WkPhaseV1 phase) {
    if (!r || r->self != r || !r->live || r->live != ref.live ||
        r->stamp.incarnation != ref.stamp.incarnation ||
        r->stamp.ordinal != ref.stamp.ordinal || !ref.stamp.ordinal ||
        r->worker_id < 2 || r->worker_id != ref.stamp.incarnation) return 0;
    const WkTurnV1 *t = r->live;
    if (t->phase != phase) return 0;
    const WkActivation *a = &t->lease;
    if (phase == WK_V1_FRESH)
        return !t->owner && !a->open && a->work.kind == WK_NO_WORK &&
            !a->work.task && !a->work.frame && a->role == WK_NO_ROLE &&
            !a->pc && !a->worker_id && !t->pending && t->path == WK_V1_NO_HANDOFF &&
            t->first.site == WK_SITE_OK && t->cleanup.site == WK_SITE_OK;
    if (phase == WK_V1_SPENT || phase == WK_V1_UNSETTLED) return 0;
    return t->owner == r && a->role == WK_JOIN && a->worker_id == r->worker_id &&
        a->pc == r->pc && a->work.kind == WK_RESUME && r->work.kind == WK_RESUME &&
        a->work.task == r->work.task && a->work.frame == r->work.frame &&
        a->open == (phase == WK_V1_OPEN || phase == WK_V1_CLAIMING || phase == WK_V1_CLAIMED);
}

/* Only after matching against the trusted original transfer. The registry,
 * exact generated entry and all captures were independently admitted by
 * the graph. Never reinterpret an ordinary entry as a specialized role. */
static int wk_turn_record_locked_v1(const WkReceiverV1 *r, int consumed, int detached) {
    const WkTask *task = r->work.task;
    const WkFrame *f = r->work.frame;
    if (r->work.kind != WK_RESUME || !task || !f || f->task != task ||
        !r->entry || f->entry != r->entry || f->pc != r->pc || !f->admitted ||
        f->next || f->next_dormant || f->target_link || f->dormant_link ||
        task->detached || task->done || task->body_finished ||
        f->delivery != (consumed ? FS_RESUME_WAITING : r->delivery) ||
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) != WK_CAPTURED_PLAN ||
        wk_join_input(WK_CAPTURED_PLAN, f->sites, r->pc, r->delivery) == WK_REFUSE)
        return 0;
    return r->stamp.ordinal == 1 && r->thread && task->worker_id == r->worker_id &&
           task->thread == (detached ? 0 : r->thread);
}

/* First G barrier, zeroed stack object only. Binding consumes the right to
 * attempt entry even if installation will fail. No second bind/reset. */
static int wk_turn_begin_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_FRESH) ||
        !wk_turn_record_locked_v1(r, 0, 0)) return 0;
    WkTurnV1 *t = r->live;
    t->owner = r;
    t->lease.work = r->work;
    t->lease.role = WK_JOIN;
    t->lease.pc = r->pc;
    t->lease.worker_id = r->worker_id;
    t->phase = WK_V1_ENTERING;
    return 1;
}

/* Guarded fault path. An uncertain TLS binding blocks graph handoff.
 * The receiver must quarantine the actual work. Neither the turn nor
 * the task can use a borrowed handle to wait, close or attest OS exit. */
static WkPhaseV1 wk_turn_fault_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                  WkPhaseV1 phase, WkStatus cause, WkStatus cleanup) {
    int returning = phase == WK_V1_RETIRING || phase == WK_V1_RETIRING_TAINTED;
    if ((!returning && phase != WK_V1_ENTERING && phase != WK_V1_LEAVING) ||
        !wk_turn_matches_v1(r, ref, phase)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
    if (cause.site == WK_SITE_OK) cause = wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
    if (t->first.site == WK_SITE_OK) t->first = cause;
    else t->cleanup = wk_first_status(t->cleanup, cause);
    t->cleanup = wk_first_status(t->cleanup, cleanup);
    t->path = WK_V1_NO_HANDOFF;
    t->phase = returning ? WK_V1_UNSETTLED : WK_V1_TAINTED;
    return t->phase;
}

/* Evidence is supplied only after the adapter actually read the slot back.
 * A null value without a successful read is UNKNOWN. A refused installation
 * never earns leave. Roll back only the binding installed by this owner. */
typedef enum { WK_V1_UNKNOWN, WK_V1_EMPTY, WK_V1_BOUND } WkReadbackV1;
static WkPhaseV1 wk_turn_entered_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                     WkReadbackV1 readback, const WkTask *current,
                                     WkStatus install, WkStatus rollback) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_ENTERING)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
    if (readback == WK_V1_BOUND && current == r->work.task &&
        install.site == WK_SITE_OK && rollback.site == WK_SITE_OK) {
        t->lease.open = 1;
        t->phase = WK_V1_OPEN;
    } else if (readback == WK_V1_EMPTY && !current &&
               install.site != WK_SITE_OK && rollback.site == WK_SITE_OK) {
        t->first = install;
        t->path = WK_V1_CLEAN_DENIAL;
        t->phase = WK_V1_CLOSED;
    } else {
        return wk_turn_fault_v1(r, ref, WK_V1_ENTERING, install, rollback);
    }
    return t->phase;
}

/* Surround the ONE actual graph claim in the SAME G interval. The input
 * stays internal. The owner still checks cancellation and exact generated
 * permissions. No body before both transitions and the real claim. */
static int wk_turn_claim_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                   const WkTask *current, WkI64 worker_id) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_OPEN) ||
        !wk_turn_record_locked_v1(r, 0, 0) ||
        !wk_ordinary_binding(&r->live->lease, current, worker_id)) return 0;
    r->live->phase = WK_V1_CLAIMING;
    return 1;
}

static int wk_turn_claimed_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref, WkInput actual) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_CLAIMING) ||
        !wk_turn_record_locked_v1(r, 1, 0) ||
        actual != wk_join_input(WK_CAPTURED_PLAN, r->work.frame->sites, r->pc, r->delivery))
        return 0;
    r->live->path = WK_V1_AFTER_CLAIM;
    r->live->phase = WK_V1_CLAIMED;
    return 1;
}

/* Revoke before clear. A successful install, even one cancelled before a
 * claim, still requires exactly one leave. A failure to finish an in-flight
 * claim cannot be promoted to a skipped body or a normal release. */
static int wk_turn_leave_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (wk_turn_matches_v1(r, ref, WK_V1_OPEN))
        r->live->path = WK_V1_NO_BODY;
    else if (wk_turn_matches_v1(r, ref, WK_V1_CLAIMING))
        r->live->first = wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
    else if (!wk_turn_matches_v1(r, ref, WK_V1_CLAIMED))
        return 0;
    r->live->lease.open = 0;
    r->live->phase = WK_V1_LEAVING;
    return 1;
}

static WkPhaseV1 wk_turn_left_v1(const WkReceiverV1 *r, WkBorrowV1 ref, int pending,
                                  WkReadbackV1 readback, const WkTask *current,
                                  WkStatus observed, WkStatus clear) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_LEAVING)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
    if ((pending != 0 && pending != 1) || readback != WK_V1_EMPTY || current ||
        observed.site != WK_SITE_OK || clear.site != WK_SITE_OK) {
        return wk_turn_fault_v1(r, ref, WK_V1_LEAVING, wk_first_status(observed, clear),
                                observed.site == WK_SITE_OK ? wk_ok() : clear);
    }
    t->pending = pending;
    t->phase = t->first.site == WK_SITE_OK ? WK_V1_CLOSED : WK_V1_TAINTED;
    return t->phase;
}

/* G from here through take. Verify the still-attached physical anchor and
 * spend the one return attempt BEFORE any detachment. Adapter responsibility:
 * FS detaches the task's borrow. The only owned handle stays at root.
 * A missing proof of ownership or settlement blocks reuse and handoff. */
static WkPhaseV1 wk_turn_retire_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    int tainted = wk_turn_matches_v1(r, ref, WK_V1_TAINTED);
    if (!tainted && !wk_turn_matches_v1(r, ref, WK_V1_CLOSED)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
    /* On uncertain TLS the claim may or may not have committed. Either
     * graph state still requires our exact retained physical anchor. */
    if (!wk_turn_record_locked_v1(r, t->path == WK_V1_AFTER_CLAIM, 0) &&
        !(tainted && wk_turn_record_locked_v1(r, 1, 0))) return WK_V1_MISMATCH;
    t->phase = tainted ? WK_V1_RETIRING_TAINTED : WK_V1_RETIRING;
    return t->phase;
}

/* Zeroed storage / WK_SITE_OK is NOT evidence of a successful return.
 * The receiver keeps the original anchor alive through this comparison.
 * This records detachment only, never a signalled OS thread. */
typedef enum {
    WK_V1_NO_PROOF, WK_V1_BORROW_RETURNED
} WkProofV1;
typedef struct {
    WkBorrowV1 ref; /* same in-scope borrow as retire, not a reusable success bit */
    WkProofV1 proof;
    fs_handle thread;
    WkStatus status;
} WkTurnReturnV1;

static WkPhaseV1 wk_turn_retired_locked_v1(const WkReceiverV1 *r, WkTurnReturnV1 handoff) {
    WkBorrowV1 ref = handoff.ref;
    if (!wk_turn_matches_v1(r, ref, WK_V1_RETIRING)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
    int proved = handoff.proof == WK_V1_BORROW_RETURNED && handoff.thread == r->thread;
    if (!proved || handoff.status.site != WK_SITE_OK ||
        !wk_turn_record_locked_v1(r, t->path == WK_V1_AFTER_CLAIM, 1))
        return wk_turn_fault_v1(r, ref, t->phase, handoff.status, wk_ok());
    t->phase = WK_V1_RETURNED;
    return t->phase;
}

/* Exclusive graph owner only. Never save a result for replay: take and
 * decide rearm vs unlocked disposition in this same G interval. Only
 * AFTER_CLAIM can even consider rearm; recheck failure and cancellation
 * independently. CLEAN_DENIAL and NO_BODY are disposal-only. No T/F access
 * via this receipt after take, even for a parent still awaiting children.
 * Neither a handle return nor a stack state proves OS exit, drain or Quiet. */
static WkPathV1 wk_turn_take_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_RETURNED)) return WK_V1_NO_HANDOFF;
    WkTurnV1 *t = r->live;
    WkPathV1 path = t->path;
    if ((path != WK_V1_AFTER_CLAIM && path != WK_V1_NO_BODY && path != WK_V1_CLEAN_DENIAL) ||
        !wk_turn_record_locked_v1(r, path == WK_V1_AFTER_CLAIM, 1)) return WK_V1_NO_HANDOFF;
    t->phase = WK_V1_SPENT;
    t->path = WK_V1_NO_HANDOFF;
    t->lease.work.task = 0;
    t->lease.work.frame = 0;
    return path;
}

/* Called unlocked, only by this receiver's synchronous kernel. No reentry
 * or callback between checking the empty slot, setting it and verifying it.
 * wk_exec_current uses the one real fs_task_tls and distinguishes a failed
 * TlsGetValue from a successful empty read. Never erase a foreign binding. */
static WkPhaseV1 wk_exec_enter_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_ENTERING)) return WK_V1_MISMATCH;
    fs_heap_enter();
    int valid = wk_turn_record_locked_v1(r, 0, 0);
    fs_heap_leave();
    if (!valid) return wk_turn_fault_v1(r, ref, WK_V1_ENTERING, wk_fs_contract(), wk_ok());

    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current)
        return wk_turn_entered_v1(r, ref, WK_V1_UNKNOWN, current, status, wk_ok());

    if (!TlsSetValue(fs_task_tls, r->work.task)) {
        WkStatus failed = wk_fs_last(WK_SITE_TLS_SET);
        WkStatus check = wk_exec_current(&current);
        /* No known installation to roll back. Only an actual clean read
         * permits denial with disposal, still after logical hand-back. */
        if (check.site == WK_SITE_OK && current) check = wk_fs_contract();
        return wk_turn_entered_v1(r, ref, check.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                                  current, failed, check);
    }

    status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK && current == r->work.task)
        return wk_turn_entered_v1(r, ref, WK_V1_BOUND, current, status, wk_ok());
    if (status.site == WK_SITE_OK)
        status = wk_fault(WK_SITE_TLS_SET, WK_INTERNAL, 0, 0);
    if (current) return wk_turn_entered_v1(r, ref, WK_V1_UNKNOWN, current, status, wk_ok());

    /* We installed the only value in an empty slot and have not entered
     * user code. Try exactly one rollback. wk_fs_clear sets null AND
     * checks its readback. Success proves clean denial, not a body. */
    WkStatus rollback = wk_fs_clear();
    return wk_turn_entered_v1(r, ref, rollback.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                              0, status, rollback);
}

/* Every successful entry, including a cancelled pre-claim, passes here.
 * Revoke before clearing. After a possible user callback an unreadable or
 * mismatching binding is not safe to erase. Only the exact current task
 * is sampled for cancellation under G; that sample is not a final vote. */
static WkPhaseV1 wk_exec_leave_v1(const WkReceiverV1 *r, WkBorrowV1 ref) {
    if (!wk_turn_leave_v1(r, ref)) return WK_V1_MISMATCH;
    WkTask *current = 0;
    WkStatus observed = wk_exec_current(&current);
    if (observed.site != WK_SITE_OK || current != r->work.task)
        return wk_turn_left_v1(r, ref, 0, WK_V1_UNKNOWN, current, observed, wk_ok());

    int pending = 0;
    fs_heap_enter();
    if (!wk_turn_record_locked_v1(r, r->live->path == WK_V1_AFTER_CLAIM, 0))
        observed = wk_fs_contract();
    else
        pending = wk_cancel_requested_locked(current);
    fs_heap_leave();

    WkStatus clear = wk_fs_clear();
    return wk_turn_left_v1(r, ref, pending, clear.site == WK_SITE_OK ? WK_V1_EMPTY : WK_V1_UNKNOWN,
                           0, observed, clear);
}

/* Exactly one possible worker for this one-site graph. The handle returned
 * by CreateThread is rooted here under G before any fallible handoff.
 * Worker, task and custody record retain comparison-only borrows.
 * HELD is permanent: a possibly closed numeric value is NOT a retry key. */
typedef enum {
    WK_WORKER_NONE, WK_WORKER_ATTACHED, WK_WORKER_DETACHED,
    WK_WORKER_LEFT, WK_WORKER_JOINING, WK_WORKER_REAPED, WK_WORKER_HELD
} WkWorkerPhase;
typedef struct {
    WkWorkerPhase phase;
    fs_dword native_id; /* extra comparison until LEFT; never a wait/close authority */
    WkU64 generation;
    WkStampV1 stamp;
    fs_handle handle;
    WkStatus fault;
} WkWorkerOwner;
typedef char WkWorkerOwnerBound[sizeof(WkWorkerOwner) <= 64 ? 1 : -1];
static WkWorkerOwner wk_worker;

static int wk_worker_unused_locked(void) {
    return wk_worker.phase == WK_WORKER_NONE && !wk_worker.handle && !wk_worker.native_id &&
        !wk_worker.generation && !wk_worker.stamp.incarnation && !wk_worker.stamp.ordinal &&
        wk_worker.fault.site == WK_SITE_OK;
}

static int wk_worker_matches_locked(WkWorkerPhase phase, WkStampV1 stamp, fs_handle handle);

/* G held continuously through the subsequent kernel take. Detach only
 * this exact borrow. The root's original handle remains live. */
static WkPhaseV1 wk_exec_return_locked_v1(const WkReceiverV1 *r, WkBorrowV1 ref,
                                          WkTurnReturnV1 *receipt) {
    if (!wk_turn_matches_v1(r, ref, WK_V1_CLOSED) &&
        !wk_turn_matches_v1(r, ref, WK_V1_TAINTED)) return WK_V1_MISMATCH;
    if (!receipt || receipt->ref.live || receipt->ref.stamp.incarnation ||
        receipt->ref.stamp.ordinal || receipt->thread || receipt->proof != WK_V1_NO_PROOF ||
        receipt->status.site != WK_SITE_OK || receipt->status.source != WK_NONE ||
        receipt->status.code || receipt->status.has_code) return WK_V1_MISMATCH;
    WkPhaseV1 phase = wk_turn_retire_locked_v1(r, ref);
    if (phase != WK_V1_RETIRING && phase != WK_V1_RETIRING_TAINTED)
        return WK_V1_MISMATCH;

    /* The attempt is spent. An uncertain binding must not grant a
     * detachment even when the task and the OS handle still compare. */
    if (phase != WK_V1_RETIRING ||
        !wk_worker_matches_locked(WK_WORKER_ATTACHED, ref.stamp, r->thread))
        return wk_turn_fault_v1(r, ref, phase, wk_fs_contract(), wk_ok());
    receipt->ref = ref;
    receipt->thread = r->thread;
    r->work.task->thread = 0;
    wk_worker.phase = WK_WORKER_DETACHED;
    receipt->proof = WK_V1_BORROW_RETURNED;
    return wk_turn_retired_locked_v1(r, *receipt);
}

/* This ordinary receiver must not own a case notification, even an
 * apparently empty claim. Preserve any unexpected batch for its owner. */
static int wk_fs_pending_v1(const WkBatch *pending) {
    return wk_batch_pending(pending);
}

/* Provisional private physical budget only. This is NOT a public
 * concurrency promise or a result inferred from the 256 logical frame
 * tickets. Only one worker is permitted; N-only posts are separate.
 * One POD is enrolled before each CreateThread. After acceptance the OS
 * start argument is its exclusive transfer; no other access until a
 * permanent fault is published under G. No map or lookup by ID / HANDLE.
 * An occupied record is never lent to a replacement worker.
 */
enum { WK_FS_CUSTODY_LIMIT_V2 = 512 };
typedef enum {
    WK_FS_V2_IN_FLIGHT, WK_FS_V2_HELD_TURN, WK_FS_V2_HELD_BATCH
} WkFsCustodyKindV2;
typedef enum {
    WK_FS_V2_UNCONFIRMED, WK_FS_V2_NOT_DETACHED,
    WK_FS_V2_DETACHED
} WkFsDetachV2;

typedef struct WkFsCustodyV2 WkFsCustodyV2;
struct WkFsCustodyV2 {
    WkFsCustodyV2 *next;       /* quarantine only; never a ready link */
    WkBatch pending;           /* original, not a copied list or a stack pointer */
    WkStampV1 stamp;
    fs_handle retained;        /* identity evidence only, NEVER close by value */
    WkWork work;               /* start transfer OR unspent fault only */
    fs_resume_entry entry;
    WkI64 pc;
    WkDelivery delivery;
    WkFsCustodyKindV2 kind;
    WkPhaseV1 phase, result;
    WkPathV1 path;
    WkStatus first, cleanup, handoff;
    WkFsDetachV2 observation;
    WkProofV1 proof;
    int pending_cancel, binding_open;
};
typedef char WkFsCustodyFitsV2[sizeof(WkFsCustodyV2) <= 256 ? 1 : -1];

/* G only. The quarantine has no consume path. It owns unresolved
 * obligations, not permission to retry, drop, publish or alter the graph.
 * A future drain must reject unresolved custody, even if the graph's own
 * counters are zero. An empty custody set does not attest to OS exit.
 * First held record latches future v2 submissions off under this same G;
 * current owners can still settle. No reset, release or recovery owner
 * exists. Root startup and fault policy still block activation. */
static unsigned wk_fs_outstanding_v2;
static WkFsCustodyV2 *wk_fs_quarantine_v2;
static int wk_fs_custody_busy_locked_v2(void) {
    return wk_fs_outstanding_v2 != 0 || wk_fs_quarantine_v2 != 0;
}

/* Same synchronous receiver after the kernel has returned. The caller
 * supplies the actual live turn and receipt. Observe ONLY their scalar
 * fields and the address comparison; never copy receipt.ref or read any
 * old T/F here. Returning a borrow is not a kernel wait or close. */
static WkFsDetachV2 wk_fs_observe_v2(const WkFsCustodyV2 *slot,
                                       const WkTurnV1 *live,
                                       const WkTurnReturnV1 *receipt) {
    if (receipt->ref.live != live || receipt->ref.stamp.incarnation != slot->stamp.incarnation ||
        receipt->ref.stamp.ordinal != slot->stamp.ordinal || !slot->retained ||
        receipt->thread != slot->retained) return WK_FS_V2_UNCONFIRMED;
    if (receipt->proof == WK_V1_BORROW_RETURNED && receipt->status.site == WK_SITE_OK &&
        receipt->status.source == WK_NONE && !receipt->status.code && !receipt->status.has_code)
        return WK_FS_V2_DETACHED;
    return WK_FS_V2_UNCONFIRMED;
}
