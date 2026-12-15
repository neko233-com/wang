/* Same bounded arena records and word sizes as the shared FS declarations.
 * No second FsTaskRec, FsResume, registry, worker count or service handle. */
#define FS_DEADLINE_MAX_COUNT 256
#define FS_DEADLINE_MAX_DELAY 60000

/* Stable Wang int32 result codes shared with ir::DeadlineFailure. */
typedef enum FsDeadlineReason {
    FS_DEADLINE_NONE = 0,
    FS_DEADLINE_OUT_OF_RANGE = 1,
    FS_DEADLINE_CAPACITY = 2,
    FS_DEADLINE_UNAVAILABLE = 3
} FsDeadlineReason;

typedef struct FsDeadline {
    WangDeadline link; /* Must be first for intrusive list projection. */
    FsTaskRec *task;
} FsDeadline;
static WangDeadline *fs_deadlines;
static unsigned fs_deadline_active;

typedef long long WkI64;
typedef unsigned long long WkU64;
typedef unsigned int WkU32;
typedef FsTaskRec WkTask;
typedef FsResume WkFrame;
typedef FsResumeDelivery WkDelivery;

/* Use the same compile-time array checks as the FS packet/serial records;
 * no CRT stddef, Windows declarations, packing directives or pointer math. */
typedef char WkWidths[(sizeof(void *) == 8 && sizeof(WkI64) == 8 &&
    sizeof(WkU64) == 8 && sizeof(WkU32) == 4 && sizeof(WkDelivery) == 4) ? 1 : -1];
typedef char WkLayout[(WANG_RESUME_CAPTURES == 4 && WANG_RESUME_SPILLS == 12 &&
    WANG_RESUME_SITES == 8 && WANG_RESUME_FRAME_SLOTS == 18 &&
    sizeof(((WkFrame *)0)->slots) == 144 && WANG_MAX_RESUMABLE_TASKS == 256) ? 1 : -1];
typedef char WkFrameLayout[sizeof(WkFrame) == 240 ? 1 : -1];
typedef char WkTaskLayout[sizeof(WkTask) == 128 ? 1 : -1];

/* Machine status is not a task outcome, channel value, or public error. */
typedef enum {
    WK_SITE_OK, WK_SITE_INIT, WK_SITE_ALLOC, WK_SITE_QUEUE, WK_SITE_THREAD,
    WK_SITE_TLS_GET, WK_SITE_TLS_SET, WK_SITE_TLS_CLEAR, WK_SITE_WAIT,
    WK_SITE_SIGNAL, WK_SITE_CLOSE, WK_SITE_SERVICE, WK_SITE_CONTRACT
} WkSite;
typedef enum { WK_NONE, WK_WIN32, WK_HRESULT, WK_CRT, WK_INTERNAL } WkSource;
typedef struct {
    WkSite site;
    WkSource source;
    WkU32 code;
    int has_code; /* unknown is not a synthesized GetLastError() == 0 */
} WkStatus;

typedef enum { WK_NO_WORK, WK_RAW, WK_PACKET, WK_RESUME, WK_SERIAL } WkKind;
typedef enum {
    WK_NO_ROLE, WK_ORDINARY, WK_OWNED, WK_JOIN, WK_TIMER_START, WK_TIMER_JOIN,
    WK_SERIAL_PARENT, WK_SERIAL_LEAF
} WkRole;
typedef struct {
    WkKind kind;
    WkTask *task;
    WkFrame *frame; /* only RESUME and SERIAL; never a target handle */
} WkWork;

/* No FIFO or worker pool in this policy; prepared.node must stay null. */
typedef struct {
    WkKind kind;
    void *node; /* null for FS; reset to WK_NO_WORK/null on transfer */
} WkPrepared;
typedef struct {
    int accepted; /* irrevocable even on subsequent cleanup failure */
    WkStatus status;
} WkSubmission;

/* Stack only. Do not copy an open activation, store it in a FIFO, or
 * substitute it for FsCaseLease, FsSerialLease, a token, or root authority. */
typedef struct {
    WkWork work;
    WkRole role;
    WkI64 pc; /* meaningful only for a frame; signed for serial leaves */
    WkI64 worker_id;
    int open;
} WkActivation;

typedef enum {
    WK_CALLER_OWNS,       /* no receipt/debt/release */
    WK_TAKEN_REJECTED,    /* real receipt; run release-only + fail, no charge */
    WK_TICKET_ADMITTED    /* one charge across ALL subsequent re-arms */
} WkAdmission;

/* An owner has one pre-reserved disposition at a time. Not a queue link,
 * retry permit, or extra activation. The tag selects exactly ONE live
 * arm. The frame can only be freed after a proved zero release return;
 * afterwards only the immortal receipt is retained. The token is
 * borrowed, never closed/cancelled again by this record. */
typedef enum {
    WK_DEBT_NONE,
    WK_DEBT_CAPTURED,    /* preflight did not grant release */
    WK_DEBT_IN_RELEASE,  /* entered; no verified return, NEVER repeat */
    WK_DEBT_VERIFYING,   /* one synchronous handoff under G */
    WK_DEBT_RELEASED,    /* captures and storage gone; terminal unproved */
    WK_DEBT_TOKEN        /* real accepted token; sweep not committed */
} WkDebtPhase;
typedef struct {
    union { WkFrame *frame; WkTask *body; WkI64 token; } source;
    WkDebtPhase phase;
    WkAdmission admission;
    int failed;
} WkJoinDebt;
typedef char WkJoinDebtBound[sizeof(WkJoinDebt) <= 24 ? 1 : -1];

typedef enum {
    WK_REQUEST_REFUSED,   /* no request, no transfer */
    WK_REQUEST_UNCHANGED, /* already terminal/requested */
    WK_REQUEST_APPLIED,   /* request and complete sweep; still drain batch */
    WK_REQUEST_HELD       /* token accepted; outstanding debt retained */
} WkRequest;
typedef struct {
    WkRequest request; /* exactly APPLIED or HELD means a new request won */
    WkStatus status;   /* independent of the acceptance decision */
    int held;          /* retained batch; do NOT retry an accepted request */
} WkCancellation;

/* Each list is single-consumer. These are handoffs, NOT new registrations. */
typedef struct {
    WkFrame *ready;
    WkFrame *discard;
    WkJoinDebt debt;
} WkBatch;

/* Never infer N from an empty list pair alone. Read only the current
 * owner's live record, or after an explicit synchronization handoff. */
static int wk_batch_pending(const WkBatch *batch) {
    return batch->debt.phase != WK_DEBT_NONE || batch->ready || batch->discard;
}

/* Only G and the existing selector pulse. No Channel operation. */
typedef enum { WK_NO_GATE, WK_GRAPH, WK_SELECTOR } WkGate;
typedef struct { WkGate gate; } WkWaitKey;
typedef enum { WK_NOT_WAITED, WK_WOKEN, WK_TIMEOUT, WK_WAIT_FAULT } WkWaitTag;
typedef struct {
    WkWaitTag tag;
    WkStatus status;
} WkWait;

/* WK1 value-only decisions. No mutation of the input, no calls into a
 * scheduler/allocator, no second graph. Read live records only under G or
 * exclusive ownership. The caller, NOT these helpers, authenticates the
 * record, role, source-level plan and admission, and commits a choice once.
 * Requires runtime.c's existing checked decoder.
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
    return WK_COMPLETE;
}

/* Captured Join only, not a PC0 deadline producer.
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
 * and the original posting owner are proved separately under G. */
typedef enum { WK_NO_PLAN, WK_CAPTURED_PLAN } WkPlan;
static WkPlan wk_resume_plan(WkI64 sites, WkU64 targets, WkU64 edges,
                             const WkI64 *captures) {
    if (!captures) return WK_NO_PLAN;
    if (!wang_resume_valid_plan(sites, targets, edges) ||
        !wang_resume_distinct(targets, captures[0], captures[1], captures[2], captures[3]))
        return WK_NO_PLAN;
    return WK_CAPTURED_PLAN;
}

/* This result is not a callback control word. Only the three-argument Join
 * caller projects it, and only AFTER consuming the one-shot delivery.
 * WAITING/replay and the release-only control cannot authorize the body. */
typedef enum { WK_REFUSE, WK_JOIN_FALSE, WK_JOIN_TRUE } WkInput;
static WkInput wk_join_input(WkPlan plan, WkI64 sites, WkI64 pc, WkDelivery delivery) {
    if (plan != WK_CAPTURED_PLAN) return WK_REFUSE;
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
    const WkFrame *f = lease->work.frame;
    if (lease->work.kind != WK_RESUME || !f || f->task != current || !f->admitted ||
        !f->entry || f->pc != lease->pc) return 0;
    WkPlan plan = wk_resume_plan(f->sites, f->targets, f->edges, f->slots);
    WkInput input = wk_join_input(plan, f->sites, f->pc, f->delivery);
    if (input == WK_REFUSE) return 0;
    return plan == WK_CAPTURED_PLAN && lease->role == WK_JOIN;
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

/* After Task allocation: a missing Task is NOT a Failed receipt.
 * Service-start failure can still follow. */
static FsDeadlineReason wk_timer_admission(WkI64 delay, int node_allocated,
                                            unsigned active, int tls_ready) {
    if (delay < 0 || delay > FS_DEADLINE_MAX_DELAY) return FS_DEADLINE_OUT_OF_RANGE;
    if (!node_allocated) return FS_DEADLINE_UNAVAILABLE;
    if (active >= FS_DEADLINE_MAX_COUNT) return FS_DEADLINE_CAPACITY;
    if (!tls_ready) return FS_DEADLINE_UNAVAILABLE;
    return FS_DEADLINE_NONE;
}
