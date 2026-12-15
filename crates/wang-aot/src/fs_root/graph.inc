/* G protects the original process registry, dormant index, parent debts
 * and counters. Only the checked root entry below requests a new Join. */
static WkWaitKey wk_graph_key(void) {
    WkWaitKey key = {WK_GRAPH};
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

/* Never dereference the integer supplied by the generated code. Only a
 * handle from this graph's process-lifetime registry is a candidate. */
static WkTask *wk_find_task_locked(WkI64 handle) {
    for (WkTask *t = fs_task_registry; t; t = t->registry_next) {
        if ((WkU64)t == (WkU64)handle) return t;
    }
    return 0;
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
    frame->next = target->waiters;
    frame->target_link = &target->waiters;
    if (frame->next) frame->next->target_link = &frame->next;
    target->waiters = frame;
    frame->next_dormant = fs_dormant_resumes;
    frame->dormant_link = &fs_dormant_resumes;
    if (frame->next_dormant) frame->next_dormant->dormant_link = &frame->next_dormant;
    fs_dormant_resumes = frame;
}

/* Only generated ordinary captured Join. Input T/F storage is fresh and
 * zeroed. The caller still owns the captures until registry publication.
 * No W5 start, raw/packet handoff or serial producer can use this path. */
static WkAdmission wk_take_join_locked(WkFrame *frame, WkTask *creator, WkBatch *batch) {
    WkTask *task = frame->task;
    if (creator || !batch || wk_batch_pending(batch) || fs_live_resume < 0 ||
        fs_live_resume > WANG_MAX_RESUMABLE_TASKS || fs_pending_workers < fs_live_resume ||
        fs_pending_workers == 0x7fffffffffffffffll ||
        !task || !frame->entry || frame->pc || frame->admitted || frame->target_link ||
        frame->dormant_link || task->detached || task->parent || task->body_finished ||
        task->done || wk_find_task_locked((WkI64)(WkU64)task) ||
        wk_resume_plan(frame->sites, frame->targets, frame->edges,
                       frame->slots) != WK_CAPTURED_PLAN)
        return WK_CALLER_OWNS;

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
     * caller. No parent/worker launch is authorized by this image. */
    frame->pc = 1;
    frame->remaining = budget;
    frame->delivery = FS_RESUME_WAITING;
    task->fallible = 1;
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

/* TLS is clear and the turn has detached its logical binding. Its OS
 * thread is still running. Only its exclusive frame may reach this point.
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
