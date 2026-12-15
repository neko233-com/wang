/* WK1 value-only decisions. No mutation of the input, no calls into a
 * scheduler/allocator, no second graph. Read live records only under G or
 * exclusive ownership. The caller, NOT these helpers, authenticates the
 * record, role, source-level plan and admission, and commits a choice once.
 * Requires task_wk1_types.inc and runtime.c's existing checked decoder.
 */

static WkStatus wk_ok(void) {
    WkStatus status = {WK_SITE_OK, WK_NONE, 0, 0};
    return status;
}

static WkStatus wk_fault(WkSite site, WkSource source, WkU32 code, int has_code) {
    WkStatus status = {site, source, has_code ? code : 0, has_code != 0};
    if (site == WK_SITE_OK || source == WK_NONE) {
        status.site = WK_SITE_CONTRACT;
        status.source = WK_INTERNAL;
        status.has_code = 0;
        status.code = 0;
    }
    return status;
}

static WkStatus wk_first_status(WkStatus primary, WkStatus cleanup) {
    return primary.site == WK_SITE_OK ? cleanup : primary;
}

static WkStatus wk_hresult(WkSite site, WkU32 bits) {
    return bits & 0x80000000u ? wk_fault(site, WK_HRESULT, bits, 1) : wk_ok();
}

/* Decide only AFTER updating body_finished or returning one child debt.
 * requested includes the real ancestor/token walk. A frozen record never
 * enters publication a second time, even if cancellation was requested. */
typedef enum {
    WK_ALREADY_PUBLISHED, WK_DEFER, WK_COMPLETE, WK_CANCEL, WK_FAIL
} WkPublication;

static WkPublication wk_publication(const WkTask *task, int requested) {
    if (task->done) return WK_ALREADY_PUBLISHED;
    if (!task->body_finished || task->children) return WK_DEFER;
    if (task->body_failed || task->child_failed) return WK_FAIL;
    if (task->child_cancelled || requested) return WK_CANCEL;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (task->i32_pins && !task->i32_staged) return WK_FAIL;
#endif
    return WK_COMPLETE;
}

/* Captured Join only, including the actual receipt of a local deadline.
 * Do not synthesize a target cancellation when it is the waiter that
 * stopped. The dispatch winner rechecks cancellation before submission.
 * Serial publication requires its separate observer/epoch handshake. */
typedef struct {
    WkDelivery delivery;
    int park;
} WkArm;

static WkArm wk_arm_choice(const WkTask *target, int cycle, int waiter_stopped) {
    WkArm choice;
    if (cycle) choice.delivery = FS_RESUME_CYCLE;
    else if (!target->done) choice.delivery = FS_RESUME_WAITING;
    else if (target->terminal_failed) choice.delivery = FS_RESUME_FAILED;
    else if (target->terminal_cancelled) choice.delivery = FS_RESUME_CANCELLED;
    else choice.delivery = FS_RESUME_COMPLETED;
    choice.park = choice.delivery == FS_RESUME_WAITING && !waiter_stopped;
    return choice;
}

/* Shape check; never a permit. Never dereference captures to determine which
 * slots denote Task handles. Registry membership, checked entry, retention
 * and the private W5 role are additional mandatory proofs under G. */
typedef enum { WK_NO_PLAN, WK_CAPTURED_PLAN, WK_DEADLINE_PLAN } WkPlan;
static WkPlan wk_resume_plan(WkI64 sites, WkU64 targets, WkU64 edges,
                             const WkI64 *captures) {
    if (!captures) return WK_NO_PLAN;
#if defined(WANG_FREESTANDING)
    if (targets == WANG_RESUME_PRODUCED_DEADLINE)
        return sites == 1 && !edges ? WK_DEADLINE_PLAN : WK_NO_PLAN;
#endif
    if (!wang_resume_valid_plan(sites, targets, edges) ||
        !wang_resume_distinct(targets, captures[0], captures[1], captures[2], captures[3]))
        return WK_NO_PLAN;
    return WK_CAPTURED_PLAN;
}

/* This result is not a callback control word. Only the three-argument Join
 * caller projects it, and only AFTER consuming the one-shot delivery.
 * WAITING/replay and the release-only control cannot authorize the body. */
typedef enum { WK_REFUSE, WK_START_TIMER, WK_JOIN_FALSE, WK_JOIN_TRUE } WkInput;
static WkInput wk_join_input(WkPlan plan, WkI64 sites, WkI64 pc, WkDelivery delivery) {
    if (plan != WK_CAPTURED_PLAN) {
#if defined(WANG_FREESTANDING)
        if (plan != WK_DEADLINE_PLAN || sites != 1) return WK_REFUSE;
        if (pc == 0) return delivery == FS_RESUME_START ? WK_START_TIMER : WK_REFUSE;
#else
        return WK_REFUSE;
#endif
    }
    if (sites < 1 || sites > WANG_RESUME_SITES || pc < 1 || pc > sites) return WK_REFUSE;
    switch (delivery) {
    case FS_RESUME_COMPLETED: return WK_JOIN_TRUE;
    case FS_RESUME_FAILED:
    case FS_RESUME_CANCELLED:
    case FS_RESUME_CYCLE: return WK_JOIN_FALSE;
    default: return WK_REFUSE;
    }
}

/* Stack lease consistency only. 'current' is the checked TLS result at
 * the worker, not a lookup by ID. Compare BEFORE consuming the delivery
 * or retiring the work. Does not validate user handles, grant case entry,
 * authenticate a thunk, or replace serial's token/observer proof.
 * In particular the ordinary executor must not run a serial activation. */
static int wk_ordinary_binding(const WkActivation *lease, const WkTask *current,
                               WkI64 worker_id) {
    if (!lease || !lease->open || !current || current != lease->work.task ||
        worker_id < 2 || worker_id != lease->worker_id ||
        current->body_finished || current->done) return 0;
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (current->serial) return 0;
#endif
    const WkFrame *f = lease->work.frame;
    if (lease->work.kind == WK_RAW)
        return !f && lease->role == WK_ORDINARY && current->entry != 0;
#if defined(WANG_FS_OWNED_PACKET_V1)
    if (lease->work.kind == WK_PACKET)
        return !f && lease->role == WK_OWNED && current->ctx && !current->entry;
#endif
    if (lease->work.kind != WK_RESUME || !f || f->task != current || !f->admitted ||
        !f->entry || f->pc != lease->pc) return 0;
    WkPlan plan = wk_resume_plan(f->sites, f->targets, f->edges, f->slots);
    WkInput input = wk_join_input(plan, f->sites, f->pc, f->delivery);
    if (input == WK_REFUSE) return 0;
    if (plan == WK_CAPTURED_PLAN) return lease->role == WK_JOIN;
    return lease->role == (input == WK_START_TIMER ? WK_TIMER_START : WK_TIMER_JOIN);
}

/* Given an already authenticated CAPTURED plan, project a possible rearm
 * using a private budget copy. No target read, consume or index operation.
 * A Stop has no target. On a back edge the winner commits next.remaining
 * only when it installs the selected PC, never while evaluating a retry. */
typedef enum { WK_INVALID_STEP, WK_STOP, WK_REARM } WkStepKind;
typedef struct {
    WkStepKind kind;
    unsigned remaining;
    unsigned slot; /* only meaningful on WK_REARM */
} WkStep;
static WkStep wk_captured_step(const WkFrame *frame, WkI64 action) {
    WkStep step = {WK_INVALID_STEP, frame->remaining, WANG_RESUME_CAPTURES};
    if (!wang_resume_valid_plan(frame->sites, frame->targets, frame->edges) ||
        frame->pc < 1 || frame->pc > frame->sites) return step;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS(frame->targets);
    if (frame->remaining > (trips ? trips - 1 : 0)) return step;
    if (!action) {
        step.kind = WK_STOP;
    } else if (wang_resume_can_park(frame->edges, frame->sites, frame->pc,
                                    action, &step.remaining)) {
        step.kind = WK_REARM;
        step.slot = wang_resume_selected_slot(frame->targets, (unsigned)action, step.remaining);
    }
    return step;
}

/* Only a read decision under C: an actual zero word remains a value even
 * after close. The kernel alone commits a pop and the appropriate wake. */
static WkChannelResult wk_read_choice(const WkChannel *ring) {
    WkChannelResult result;
    result.tag = WK_INVALID;
    result.value = 0;
    result.status = wk_ok();
    if (!ring || !ring->data || !ring->cap || ring->cap > 1000000 || ring->len > ring->cap ||
        ring->head >= ring->cap) return result;
    if (!ring->len) result.tag = ring->closed ? WK_CLOSED : WK_EMPTY;
    else {
        result.tag = WK_VALUE;
        result.value = ring->data[ring->head];
    }
    return result;
}

#if defined(WANG_FREESTANDING)
/* Only PC0 of the single checked local deadline. Encoded signed int32 is
 * a duration, never a handle. A representable negative delay is still an
 * authentic request: it goes through the normal failed-receipt path. */
typedef enum { WK_BAD_DURATION, WK_NO_TIMER, WK_TIMER_REQUEST } WkDurationTag;
typedef struct { WkDurationTag tag; WkI64 ms; } WkDuration;
static WkDuration wk_duration(WkI64 action) {
    WkDuration choice = {WK_BAD_DURATION, 0};
    if (!action) choice.tag = WK_NO_TIMER;
    else if (action > 0 && (WkU64)action <= 0x100000000ull) {
        WkI64 bits = action - 1;
        choice.tag = WK_TIMER_REQUEST;
        choice.ms = bits > 0x7fffffffll ? bits - 0x100000000ll : bits;
    }
    return choice;
}

/* Requires the existing limits and FsDeadlineReason declaration from
 * deadline_runtime_fs.inc:4-13. Called after Task allocation; a missing
 * Task is NOT a Failed receipt. Service-start failure can still follow. */
static FsDeadlineReason wk_timer_admission(WkI64 delay, int node_allocated,
                                            unsigned active, int tls_ready) {
    if (delay < 0 || delay > FS_DEADLINE_MAX_DELAY) return FS_DEADLINE_OUT_OF_RANGE;
    if (!node_allocated) return FS_DEADLINE_UNAVAILABLE;
    if (active >= FS_DEADLINE_MAX_COUNT) return FS_DEADLINE_CAPACITY;
    if (!tls_ready) return FS_DEADLINE_UNAVAILABLE;
    return FS_DEADLINE_NONE;
}
#endif
