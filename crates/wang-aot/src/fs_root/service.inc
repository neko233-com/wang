/* Generation and queue ownership. No service handle belongs to the graph.
 * Only the single registered root timer has a valid origin here.
 * Admission and diagnosis are independent. A registered receipt cannot
 * revert to CALLER_OWNS. Held never authorizes a retry or forged failure. */
typedef struct {
    WkAdmission admission;
    WkTask *task;
    WkStatus status;
    WkU64 epoch; /* admitted only */
    int held;
} WkFsTimerV2;

typedef struct {
    FsDeadline native; /* native.link first, the ONLY queue node */
    WkTask *parent;    /* durable task, not the dispatch that created it */
    WkU64 epoch;
} WkTimerNode;

typedef enum {
    WK_TIMER_EMPTY, WK_TIMER_UNLINKED, WK_TIMER_RELEASED, WK_TIMER_NOTIFY
} WkTimerPhase;
typedef struct {
    WkTimerPhase phase;
    WkTask *task, *parent;
    WkU64 epoch;
    FsDeadlineReason reason;
    WkBatch pending;
} WkTimerPost;

/* One nonreusable identity per service generation. The two handles are
 * observations of the adapter's original slots, NEVER owners to close.
 * G protects this entire record except the exclusive pending batch while
 * the actual service is draining (NOTIFY). No other thread reads it then.
 * The separate, G-only, immediate rejection slot has no physical charge.
 * No allocation to remember a fault; none of this is a second scheduler. */
typedef enum {
    WK_TIMER_IDLE, WK_TIMER_RUNNING, WK_TIMER_LEFT, WK_TIMER_HELD
} WkTimerState;
typedef struct {
    WkTimerState state;
    WkU64 epoch;
    fs_handle event, thread;
    WkStatus first;
    int wait_failed, left_graph; /* only the real service publishes left_graph */
    WkTimerPost claim;
    WkTask *rejected;
    WkBatch rejection;
} WkTimerService;
static WkTimerService wk_timer;

/* A timer remains charged across terminal publication and the whole
 * unlocked notification handoff. A Join may never borrow that charge
 * just because the queue no longer contains the timer's node. */
static int wk_deadline_counts_locked(void) {
    return fs_deadline_active <= FS_DEADLINE_MAX_COUNT &&
        fs_live_resume >= 0 && fs_live_resume <= WANG_MAX_RESUMABLE_TASKS &&
        fs_pending_workers >= fs_live_resume + (WkI64)fs_deadline_active;
}

static int fsra_timer_origin_locked(const WkTask *task, WkU64 epoch);
static int wk_timer_origin_locked(const WkTask *task, const WkTask *parent, WkU64 epoch) {
    return !parent && fsra_timer_origin_locked(task, epoch);
}

typedef char WkTimerNodeFits[(sizeof(WkTimerNode) <= 256 &&
    FS_DEADLINE_MAX_COUNT == 256 && FS_DEADLINE_MAX_DELAY == 60000) ? 1 : -1];

/* G. No cleanup/recovery authority on a fault. Keep outstanding
 * nodes, post, exact debt and adapter state, including uncertain
 * physical retirement. Subsequent admissions and joins fail closed. */
static WkStatus wk_timer_note_locked(WkStatus cause) {
    if (cause.site == WK_SITE_OK) cause = wk_fs_contract();
    wk_graph_note(cause);
    wk_timer.first = wk_first_status(wk_timer.first, cause);
    return wk_timer.first;
}

static WkStatus wk_timer_hold_locked(WkStatus cause) {
    wk_timer.state = WK_TIMER_HELD;
    return wk_timer_note_locked(cause);
}

static int wk_timer_current_locked(WkU64 epoch) {
    return wk_timer.state == WK_TIMER_RUNNING && epoch && epoch == wk_timer.epoch &&
        wk_timer.event && wk_timer.thread &&
        wk_timer.event == wk_service_event_locked() && wk_timer.thread == fs_deadline_thread &&
        !wk_fs_service_join_uncertain && wk_fs_service_fault.site == WK_SITE_OK;
}

/* An automatic event is a wake hint, NOT authority to unlink anything.
 * Preserve an accepted cancellation on SetEvent failure. Stop admitting
 * to this generation; on the existing bounded wait the sole consumer
 * must still verify cancellation or due time (or genuine wait failure).
 * No spuriously failed siblings merely because a pulse was lost. */
static void wk_deadline_cancel_pulse_locked(void) {
    if (wk_timer.state == WK_TIMER_HELD) return;
    if (wk_timer.state != WK_TIMER_RUNNING) {
        if (fs_deadline_active || fs_deadlines || wk_service_event_locked())
            (void)wk_timer_hold_locked(wk_fs_contract());
        return;
    }
    if (!wk_timer_current_locked(wk_timer.epoch)) {
        (void)wk_timer_hold_locked(wk_fs_contract());
        return;
    }
    WkStatus pulse = wk_service_pulse_locked();
    if (pulse.site != WK_SITE_OK) (void)wk_timer_note_locked(pulse);
}

/* Reap ONLY this stopped generation, after the service has permanently
 * left G. The adapter alone waits and closes. A failed wait/close cannot
 * clear the owner proof, authorize a second close or permit restart.
 * This timer-only predicate is not an invocation or process drain. */
static WkStatus wk_timer_reap_locked(void) {
    if (wk_timer.state == WK_TIMER_HELD) return wk_timer.first;
    if (wk_timer.state == WK_TIMER_RUNNING) return wk_fs_contract();
    if (wk_timer.event || wk_service_event_locked() || fs_deadline_active || fs_deadlines ||
        wk_timer.claim.phase != WK_TIMER_EMPTY || wk_batch_pending(&wk_timer.claim.pending) ||
        wk_timer.rejected || wk_batch_pending(&wk_timer.rejection) ||
        wk_timer.thread != fs_deadline_thread)
        return wk_timer_hold_locked(wk_fs_contract());
    if (wk_fs_service_fault.site != WK_SITE_OK || wk_fs_service_join_uncertain)
        return wk_timer_hold_locked(wk_fs_service_fault);
    if (wk_timer.state == WK_TIMER_IDLE && !wk_timer.thread) return wk_ok();
    if (wk_timer.state != WK_TIMER_LEFT || !wk_timer.left_graph || !wk_timer.epoch || !wk_timer.thread)
        return wk_timer_hold_locked(wk_fs_contract());
    WkStatus joined = wk_service_join_stopped_locked();
    if (joined.site != WK_SITE_OK || fs_deadline_thread)
        return wk_timer_hold_locked(joined);
    wk_timer.thread = 0;
    if (wk_timer.first.site != WK_SITE_OK) {
        wk_timer.state = WK_TIMER_HELD; /* known physical exit, unresolved fault policy */
        return wk_timer.first;
    }
    wk_timer.state = WK_TIMER_IDLE;
    return wk_ok();
}

static WkStatus wk_timer_ensure_locked(void) {
    if (wk_timer.state == WK_TIMER_RUNNING) {
        if (!wk_timer_current_locked(wk_timer.epoch))
            return wk_timer_hold_locked(wk_fs_contract());
        return wk_timer.first;
    }
    WkStatus prior = wk_timer_reap_locked();
    if (prior.site != WK_SITE_OK) return prior;
    if (wk_timer.epoch == ~(WkU64)0) return wk_timer_hold_locked(wk_fs_contract());
    WkStatus started = wk_service_start_locked();
    if (started.site != WK_SITE_OK) {
        if (wk_service_event_locked() || fs_deadline_thread ||
            wk_fs_service_fault.site != WK_SITE_OK || wk_fs_service_join_uncertain)
            return wk_timer_hold_locked(started);
        return started; /* no live thread or uncertain cleanup */
    }
    /* Real thread waits for the same G. Never publish half a generation. */
    wk_timer.event = wk_service_event_locked();
    wk_timer.thread = fs_deadline_thread;
    wk_timer.left_graph = 0;
    ++wk_timer.epoch;
    wk_timer.state = WK_TIMER_RUNNING;
    return wk_timer_current_locked(wk_timer.epoch) ? wk_ok() :
        wk_timer_hold_locked(wk_fs_contract());
}

/* Validate the authoritative queue, including the one ticket which may
 * have been unlinked. Never read the outstanding notification batch here.
 * Only the private timer gateway inserts a native.link into this queue. */
static int wk_timer_queue_locked(WkU64 epoch) {
    const WkTimerPost *post = &wk_timer.claim;
    if (!wk_timer_current_locked(epoch) || !wk_deadline_counts_locked() ||
        post->phase < WK_TIMER_EMPTY || post->phase > WK_TIMER_NOTIFY) return 0;
    unsigned left = fs_deadline_active;
    if (post->phase != WK_TIMER_EMPTY) {
        if (!left || post->epoch != epoch ||
            !wk_timer_origin_locked(post->task, post->parent, epoch)) return 0;
        --left;
    }
    WkU64 previous = 0;
    for (WangDeadline *link = fs_deadlines; link; link = link->next) {
        WkTimerNode *node = (WkTimerNode *)(FsDeadline *)link;
        WkTask *task = node->native.task;
        if (!left || link->due_ms < previous || node->epoch != epoch ||
            !wk_timer_origin_locked(task, node->parent, epoch) ||
            task == post->task || task->parent != node->parent ||
            task->body_finished || task->done || task->children || task->thread ||
            task->entry || task->ctx || task->tok || task->detached || task->fallible ||
            (node->parent && (!node->parent->children || node->parent->done))) return 0;
        --left;
        previous = link->due_ms;
    }
    return !left;
}
