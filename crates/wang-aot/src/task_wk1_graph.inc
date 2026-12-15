/* Inactive WK1 graph. The only G-owned storage is the original
 * fs_task_registry, fs_dormant_resumes, fs_live_resume and fs_pending_workers.
 * No instance, process startup, or alternative scheduler is defined here.
 *
 * Prerequisites: task_wk1_{types,api,decisions}.inc, those four declarations,
 * and the unindex and terminal cascade from task_terminal_fs.inc ONCE. Before
 * a pool TU can use that cascade, fs_task_cancel_requested there must delegate
 * to wk_cancel_requested_locked: a pool token is NOT an FS i64 flag.
 * No adapter may call a graph operation before successful wk_exec_init().
 */
static WkWaitKey wk_graph_key(void) {
    WkWaitKey key = {WK_GRAPH, 0};
    return key;
}

static void wk_graph_note(WkStatus status) {
    if (status.site != WK_SITE_OK) wk_exec_note(status);
}

/* G is held throughout walks, including each token read. */
static int wk_cancel_requested_locked(const WkTask *task) {
    for (; task; task = task->parent) {
        if (task->requested || (task->tok && wk_exec_token_read_locked(task->tok))) return 1;
    }
    return 0;
}

static WkStatus wk_should_stop(int *requested) {
    WkTask *current = 0;
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK) return status; /* failure is not "root" */
    wk_exec_lock(wk_graph_key());
    *requested = wk_cancel_requested_locked(current);
    wk_exec_unlock(wk_graph_key());
    return status;
}

/* Never dereference the integer supplied by the generated code. Only a
 * handle from this graph's process-lifetime registry is a candidate. */
static WkTask *wk_find_task_locked(WkI64 handle) {
    for (WkTask *t = fs_task_registry; t; t = t->registry_next) {
        if ((WkU64)t == (WkU64)handle) return t;
    }
    return 0;
}

/* The terminal winner owns the detached waiter list. The existing helper
 * performs both unlinks, outcome freezing, parent accounting (including
 * a threadless parent), and, where applicable, the genuine observer claim.
 * After the call even the original leaf may no longer exist. */
static void wk_finish_locked(WkTask *body, WkBatch *batch) {
    if (body->done || body->body_finished) {
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        return;
    }
#if defined(WANG_FS_CASE_LINKED_V2)
    if (body->case_epoch) fs_task_finish_batch(body, &batch->ready, &batch->notify);
    else
#endif
    fs_task_finish(body, &batch->ready);
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
}

/* Only a waiter still on BOTH lists can be taken by the cancellation
 * sweep. A ready, running or already claimed frame has a different owner.
 * Case closure uses its exact membership path, not this general sweep. */
static void wk_collect_cancelled_locked(WkBatch *batch) {
#if defined(WANG_FREESTANDING)
    if (wk_service_event_locked()) wk_graph_note(wk_service_pulse_locked());
    wk_graph_note(wk_pulse_selectors());
#if defined(WANG_PRIVATE_LOCAL_IO_PROBE)
    fs_local_io_cancel_pulse();
#endif
#endif
    WkFrame *frame = fs_dormant_resumes;
    while (frame) {
        WkFrame *next = frame->next_dormant;
        if (wk_cancel_requested_locked(frame->task)) {
            *frame->target_link = frame->next;
            if (frame->next) frame->next->target_link = frame->target_link;
            fs_resume_unindex(frame);
            frame->next_dormant = 0;
            frame->next = batch->discard;
            batch->discard = frame;
        }
        frame = next;
    }
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
}

/* Equivalent to the Task.Cancel transition, not Token.Cancel. Even when a
 * target has waiters, only its own terminal publication delivers its result. */
static int wk_request_locked(WkTask *task, WkBatch *batch) {
    if (task->done || wk_cancel_requested_locked(task)) return 0;
    task->requested = 1;
    wk_collect_cancelled_locked(batch);
    return 1;
}

/* Caller holds an unlinked, admitted frame and an authenticated target.
 * No callback/dispatch while holding G. Always overwrite the prior result.
 * A stopped waiter may have no delivery; ready dispatch checks it again. */
static void wk_arm_locked(WkFrame *frame, WkTask *target, WkBatch *batch) {
    int cycle = 0;
    for (WkTask *p = frame->task; p; p = p->parent) {
        if (p == target) { cycle = 1; break; }
    }
    WkArm arm = wk_arm_choice(target, cycle, wk_cancel_requested_locked(frame->task));
    frame->delivery = arm.delivery;
    if (!arm.park) {
        frame->next = batch->ready;
        batch->ready = frame;
        return;
    }
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    fs_resume_park_locked(frame, target); /* same intrusive links, not serial authorization */
#else
    frame->next = target->waiters;
    frame->target_link = &target->waiters;
    if (frame->next) frame->next->target_link = &frame->next;
    target->waiters = frame;
    frame->next_dormant = fs_dormant_resumes;
    frame->dormant_link = &fs_dormant_resumes;
    if (frame->next_dormant) frame->next_dormant->dormant_link = &frame->next_dormant;
    fs_dormant_resumes = frame;
#endif
}

/* Only generated ordinary captured Join. Input T/F storage is fresh and
 * zeroed. The caller still owns the captures until registry publication.
 * No W5 start, raw/packet handoff or serial producer can use this path. */
typedef enum {
    WK_CALLER_OWNS,       /* no receipt/debt/release */
    WK_TAKEN_REJECTED,    /* real receipt; run release-only + fail, no charge */
    WK_TICKET_ADMITTED    /* one charge across ALL subsequent re-arms */
} WkAdmission;

static WkAdmission wk_take_join_locked(WkFrame *frame, WkTask *creator, WkBatch *batch) {
    WkTask *task = frame->task;
    if (!task || !frame->entry || frame->pc || frame->admitted || frame->target_link ||
        frame->dormant_link || task->detached || task->parent || task->body_finished ||
        task->done || wk_find_task_locked((WkI64)(WkU64)task) ||
        wk_resume_plan(frame->sites, frame->targets, frame->edges,
                       frame->slots) != WK_CAPTURED_PLAN)
        return WK_CALLER_OWNS;
#if defined(WANG_FS_CASE_LINKED_V2)
    if (creator ? creator->case_epoch != 0 : fs_case_root_locked()) return WK_CALLER_OWNS;
#endif
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (task->serial || (creator && creator->serial)) return WK_CALLER_OWNS;
#endif
    WkTask *parent = creator && !creator->detached ? creator : 0;
    if (parent && (parent == task || parent->body_finished || parent->done ||
                   parent->children == ~(WkU64)0 ||
                   !wk_find_task_locked((WkI64)(WkU64)parent))) return WK_CALLER_OWNS;

    unsigned trips = (unsigned)WANG_RESUME_TRIPS(frame->targets);
    unsigned budget = trips ? trips - 1 : 0;
    unsigned first = wang_resume_selected_slot(frame->targets, 1, budget);
    unsigned mask = (unsigned)WANG_RESUME_TASK_MASK(frame->targets);
    WkTask *target = 0;
    for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i) {
        if (!(mask & (1u << i))) continue;
        WkTask *registered = wk_find_task_locked(frame->slots[i]);
        if (!registered) return WK_CALLER_OWNS;
        if (i == first) target = registered;
    }
    if (!target) return WK_CALLER_OWNS;

    /* Commit. Every remaining failure belongs to the receipt, never to the
     * caller. Link before rejection so the same terminal cascade repays it. */
    frame->pc = 1;
    frame->remaining = budget;
    frame->delivery = FS_RESUME_WAITING;
    task->fallible = 1;
    task->parent = parent;
    if (parent) ++parent->children;
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    if (fs_live_resume >= WANG_MAX_RESUMABLE_TASKS) return WK_TAKEN_REJECTED;
    frame->admitted = 1;
    ++fs_live_resume;
    ++fs_pending_workers;
    wk_arm_locked(frame, target, batch);
    return WK_TICKET_ADMITTED;
}

/* After an actual worker crosses G, successfully enters and reads back
 * the binding, it may claim ONE input. A parked frame cannot be consumed.
 * Caller must project only WK_JOIN_TRUE/FALSE and invoke after releasing G. */
static WkInput wk_claim_join_locked(const WkActivation *lease, const WkTask *current,
                                    WkI64 worker_id) {
    if (!wk_ordinary_binding(lease, current, worker_id) || lease->role != WK_JOIN)
        return WK_REFUSE;
    WkFrame *frame = lease->work.frame;
    if (frame->target_link || frame->dormant_link) return WK_REFUSE;
    WkInput input = wk_join_input(WK_CAPTURED_PLAN, frame->sites, frame->pc, frame->delivery);
    frame->delivery = FS_RESUME_WAITING;
    return input;
}

/* The old activation has left TLS and returned its physical resource
 * successfully. Only its exclusive, consumed frame may reach this point.
 * On REARM, ownership is gone immediately, even for an already-done target.
 * STOP/INVALID leave an ALREADY proven owner responsible for unlocked
 * release. Never take a frame or infer authority from a return value. */
static WkStepKind wk_rearm_join_locked(WkFrame *frame, WkI64 action, WkBatch *batch) {
    if (!frame->admitted || frame->target_link || frame->dormant_link ||
        frame->delivery != FS_RESUME_WAITING || frame->task->body_finished)
        return WK_INVALID_STEP;
    WkStep step = wk_captured_step(frame, action);
    if (step.kind != WK_REARM) return step.kind;
    if (frame->task->body_failed || wk_cancel_requested_locked(frame->task)) return WK_STOP;
    WkTask *target = wk_find_task_locked(frame->slots[step.slot]);
    if (!target) return WK_INVALID_STEP;
    frame->remaining = step.remaining;
    frame->pc = action;
    wk_arm_locked(frame, target, batch);
    return WK_REARM;
}
