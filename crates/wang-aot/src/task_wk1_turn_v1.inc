/* WK1 Turn v1: INACTIVE, ordinary captured Join only. Same TU after
 * task_wk1_{types,decisions}.inc. Proposed internal replacement operands:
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
    fs_handle thread; /* FS retained HANDLE; pool always null */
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
#if defined(WANG_FREESTANDING)
    if (previous) return stamp;
#endif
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
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (task->serial || f->observed_i32) return 0;
#endif
#if defined(WANG_FS_CASE_V1)
    if (task->case_epoch) return 0;
#endif
#if defined(WANG_FREESTANDING)
    return r->stamp.ordinal == 1 && r->thread && task->worker_id == r->worker_id &&
           task->thread == (detached ? 0 : r->thread);
#else
    (void)detached; /* no per-work handle; exact live pool sidecar required */
    return !r->thread && !task->thread;
#endif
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

/* Guarded fault path. TLS uncertainty allows only the genuine receiver's
 * one physical retirement under G, never a graph handoff. A close failure
 * is sticky; no second attempt. The owner must account for unresolved work
 * outside this model before its stack expires. This is an activation gate. */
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
 * FS detaches exactly r->thread, closes it once and records the status.
 * Hosted checks the exact still-current sidecar and no residual binding.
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
 * Only the future adapter can attest to the matching platform operation. */
typedef enum {
    WK_V1_NO_PROOF, WK_V1_HANDLE_CLOSED, WK_V1_DEQUEUE_REVOKED
} WkProofV1;
typedef struct {
    WkBorrowV1 ref; /* same in-scope borrow as retire, not a reusable success bit */
    WkProofV1 proof;
    fs_handle thread;
    WkStatus status;
} WkPhysicalV1;

static WkPhaseV1 wk_turn_retired_locked_v1(const WkReceiverV1 *r, WkPhysicalV1 physical) {
    WkBorrowV1 ref = physical.ref;
    int tainted = wk_turn_matches_v1(r, ref, WK_V1_RETIRING_TAINTED);
    if (!tainted && !wk_turn_matches_v1(r, ref, WK_V1_RETIRING)) return WK_V1_MISMATCH;
    WkTurnV1 *t = r->live;
#if defined(WANG_FREESTANDING)
    int proved = physical.proof == WK_V1_HANDLE_CLOSED && physical.thread == r->thread;
#else
    int proved = physical.proof == WK_V1_DEQUEUE_REVOKED && !physical.thread;
#endif
    if (!proved || physical.status.site != WK_SITE_OK ||
        (!wk_turn_record_locked_v1(r, t->path == WK_V1_AFTER_CLAIM, 1) &&
         !(tainted && wk_turn_record_locked_v1(r, 1, 1))))
        return wk_turn_fault_v1(r, ref, t->phase, physical.status, wk_ok());
    t->phase = tainted ? WK_V1_UNSETTLED : WK_V1_RETURNED;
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
