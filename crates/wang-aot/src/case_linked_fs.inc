/* CaseV2 builds on the same serial W3a.1 root. Only direct ordinary
 * parents and their certified, non-spawning children can take a lease. */
typedef struct {
    fs_u64 epoch;
    FsTaskRec *parent;
    fs_i64 parent_id;
    FsResume *producer; /* nonzero only for the single checked PC0 timer */
} FsCaseLease;

#if defined(WANG_TEST_LINKED_CASE_EVENTS)
static void fs_case_reserved(const FsCaseLease *);
static void fs_case_notifying(FsTaskRec *, const FsCaseBatch *);
#endif

fs_i32 wang_case_begin_v2(fs_i64 ordinal) { return wang_case_begin_v1(ordinal); }
fs_i32 wang_case_run_v2(const char *name, void (*fn)(void)) { return wang_case_run_v1(name, fn); }

static int fs_case_creator_locked(FsTaskRec *p) {
    return p && p->case_link && *p->case_link == p &&
        p->case_epoch == fs_case.epoch && !p->case_is_child && !p->detached &&
        !p->body_finished && !p->done && !p->case_returned;
}

static int fs_case_parent_locked(FsTaskRec *p) {
    return fs_case_creator_locked(p) && !p->case_frame;
}

static int fs_case_producer_locked(FsTaskRec *p, FsResume *frame) {
    return fs_case_creator_locked(p) && frame && p->case_frame == frame &&
        !p->case_target && !p->children && p->thread && frame->task == p &&
        frame->admitted && !frame->pc && frame->delivery == FS_RESUME_WAITING &&
        frame->targets == WANG_RESUME_PRODUCED_DEADLINE && frame->sites == 1 && !frame->edges;
}

/* Until transfer or rollback the caller itself is a live root / parent.
 * This stack-only permit cannot escape to the worker or be reused. */
static fs_u64 fs_case_take(FsCaseLease *lease, int scoped) {
    lease->parent = 0;
    lease->parent_id = 0;
    lease->producer = 0;
    if (!scoped) return lease->epoch = fs_case_reserve();
    fs_heap_enter();
    FsTaskRec *p = fs_cur_task();
    lease->epoch = 0;
    if (fs_case_parent_locked(p) && fs_case_open_locked() && !fs_case.fault &&
        !fs_task_cancel_requested(p) && fs_case.reservations != ~(fs_size_t)0) {
        ++fs_case.reservations;
        lease->epoch = fs_case.epoch;
        lease->parent = p;
        lease->parent_id = p->worker_id;
    }
    fs_heap_leave();
    return lease->epoch;
}

/* Recheck identity and the closing edge before either execution or any
 * parent debt is visible. A loss here has no Task and no physical worker.
 * A win charges the child even if CreateThread subsequently fails: its
 * real Failed receipt then propagates through the usual finish cascade. */
static int fs_case_transfer_locked(FsTaskRec *t, const FsCaseLease *lease) {
    FsTaskRec *p = lease->parent;
    if (!lease->epoch || lease->epoch != fs_case.epoch || !fs_case.reservations ||
        t->detached || t->parent != p || (p ? (
        !(lease->producer ? fs_case_producer_locked(p, lease->producer) : fs_case_parent_locked(p)) ||
        fs_cur_task() != p || p->worker_id != lease->parent_id || t->tok ||
        p->children == ~(fs_size_t)0) : (lease->producer || !fs_case_root_locked()))) {
        fs_case.fault = 1;
        return 0;
    }
    if (fs_case.fault || !fs_case_open_locked() || (p && fs_task_cancel_requested(p))) return 0;
    t->case_is_child = p != 0;
    t->case_returned = t->case_notified = t->case_timer_pending = 0;
    t->case_claim = 0;
    t->case_notify_next = 0;
    t->case_frame = 0;
    t->case_target = 0;
    if (p) ++p->children;
    if (lease->producer) p->case_target = t;
    fs_case_attach_locked(t, lease->epoch);
    return 1;
}

/* Invoked only by the generated child launcher's missing-value edge.
 * A genuine parent allocation failure must not touch the root diagnostic.
 * If closure won instead, unwind as cancellation, not Failed. */
void wang_case_child_error_v2(void) {
    fs_heap_enter();
    FsTaskRec *p = fs_cur_task();
    if (!fs_case_parent_locked(p)) fs_case.fault = 1;
    else if (fs_case_open_locked() && !fs_task_cancel_requested(p)) p->body_failed = 1;
    fs_heap_leave();
}

/* Intrusive claim list distinct from the parent link and membership list.
 * The handled records have process lifetime; neither the stack batch nor
 * packet storage is retained by the records. Only the winner publishing
 * done may claim each notification, including a threadless parent. */
static fs_u64 fs_case_next_claim;
static void fs_case_claim_locked(FsCaseBatch *batch, FsTaskRec *t) {
    if (!batch->id) {
        if (fs_case_next_claim == ~(fs_u64)0) { fs_case.fault = 1; return; }
        batch->id = ++fs_case_next_claim;
        batch->epoch = fs_case.epoch;
    }
    if (!t->case_epoch || t->case_epoch != batch->epoch || !t->case_link ||
        t->case_claim || t->case_notified || !t->done) {
        fs_case.fault = 1;
        return;
    }
    t->case_claim = batch->id;
    t->case_notify_next = batch->head;
    batch->head = t;
}

static int fs_case_try_ack_locked(FsTaskRec *t, fs_u64 epoch, fs_u64 id) {
    if (!epoch || !id || epoch != fs_case.epoch || t->case_epoch != epoch ||
        !t->case_link || *t->case_link != t || t->case_claim != id ||
        t->case_notified || !t->done || t->children || t->parent) return 0;
    t->case_notify_next = 0;
    t->case_claim = 0;
    t->case_notified = 1;
    if (t->case_returned) fs_case_retire_locked(t);
    return 1;
}

/* Dispatch happened outside the gate. Return notification debt only
 * for the exact batch, then R for this physical / denied disposition.
 * A sibling finishing concurrently can never donate its own callback. */
static void fs_case_complete_locked(FsCaseBatch *batch, FsTaskRec *executed) {
    while (batch->head) {
        FsTaskRec *t = batch->head;
        batch->head = t->case_notify_next;
        if (!fs_case_try_ack_locked(t, batch->epoch, batch->id)) {
            fs_case.fault = 1;
            break;
        }
    }
    if (executed->case_epoch != fs_case.epoch || !executed->case_link ||
        executed->case_returned || !executed->body_finished || executed->thread || executed->ctx) {
        fs_case.fault = 1;
        return;
    }
    executed->case_returned = 1;
    if (executed->case_notified) fs_case_retire_locked(executed);
}
