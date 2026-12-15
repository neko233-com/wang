/* Future same-TU WK1 direct assertions, not included by a product or a
 * runner. Requires the real graph and executor, never mock worker/TLS calls.
 * One sequence per isolated ordinary (non-case) process; no background
 * traffic other than the named gates. The harness owns the genuine handled
 * tasks, releases its gates and drains even after an assertion failure.
 * Every observation is immediate under G; no sleeps or unbounded waits.
 */
static struct {
    unsigned visits[2], releases;
    int fault;
} wk_join_seen;

/* A private three-argument probe, not a public or generated worker. */
static WkI64 wk_join_probe(void *raw, WkI64 pc, WkI64 delivery) {
    (void)raw;
    WkI64 action = 0;
    wk_exec_lock(wk_graph_key());
    if (delivery == 2) {
        ++wk_join_seen.releases;
    } else if (delivery != 1 || pc < 1 || pc > 2) {
        wk_join_seen.fault = 1;
    } else {
        if (++wk_join_seen.visits[pc - 1] != 1 ||
            (pc == 2 && wk_join_seen.visits[0] != 1)) wk_join_seen.fault = 1;
        action = pc == 1 ? 2 : 0;
    }
    wk_exec_unlock(wk_graph_key());
    return action;
}

static int wk_probe_parked_locked(WkTask *task, WkTask *target, WkI64 pc) {
    WkFrame *f = target->waiters;
    return f && f == fs_dormant_resumes && f->task == task &&
        f->pc == pc && f->admitted && f->delivery == FS_RESUME_WAITING &&
        f->target_link == &target->waiters && f->dormant_link == &fs_dormant_resumes &&
        !f->next && !f->next_dormant && !task->thread && !task->done;
}

/* Run in a live, otherwise childless handled worker, with one independent
 * target blocked by a gate. Refuse a missing secondary capture without
 * transfer. Then actually park a single waiter, cancel only the waiter and
 * flush its unique discard. The real parent returns only after this check. */
static int wk_probe_cancel(WkTask *target) {
    WkTask *parent = 0;
    if (wk_exec_init().site != WK_SITE_OK ||
        wk_exec_current(&parent).site != WK_SITE_OK || !parent || !target) return 0;
    WkI64 captures[4] = {(WkI64)(WkU64)target, 0, 0, 0};
    wk_exec_lock(wk_graph_key());
    WkI64 before = fs_pending_workers;
    int clean = target != parent && !parent->children && !parent->child_cancelled &&
        !target->done && !target->waiters && !fs_live_resume && !fs_dormant_resumes;
    wk_exec_unlock(wk_graph_key());
    if (!clean) return 0;
    if (wk_register_captured(wk_join_probe, 2, 0x30004ull, 2, captures)) return 0;
    WkTask *task = wk_register_captured(wk_join_probe, 1, 0x10000ull, 0, captures);
    if (!task) return 0;
    WkBatch batch = {0};
    wk_exec_lock(wk_graph_key());
    int parked = wk_probe_parked_locked(task, target, 1) && task->parent == parent &&
        parent->children == 1 && fs_live_resume == 1 && fs_pending_workers == before + 1 &&
        !wk_join_seen.releases && !wk_join_seen.visits[0];
    int won = wk_request_locked(task, &batch);
    int taken = won && !wk_request_locked(task, &batch) && batch.discard &&
        batch.discard->task == task && !batch.discard->target_link &&
        !batch.discard->dormant_link && !target->waiters && !fs_dormant_resumes;
    wk_exec_unlock(wk_graph_key());
    wk_flush(&batch);
    wk_exec_lock(wk_graph_key());
    int retired = !batch.discard && !batch.ready && task->done && task->terminal_cancelled &&
        !task->terminal_failed && !task->parent && !parent->children && parent->child_cancelled &&
        !target->done && !target->requested && !fs_live_resume && fs_pending_workers == before &&
        !wk_join_seen.fault && !wk_join_seen.visits[0] && !wk_join_seen.visits[1] &&
        wk_join_seen.releases == 1;
    wk_exec_unlock(wk_graph_key());
    return parked && taken && retired;
}

/* Separate fresh root sequence: two real, independently gated tasks.
 * Snapshot leg 1, release only A, then snapshot leg 2 on the actual park
 * handshake after A retires its worker debt. Release B and join the same
 * waiter, then drain before the final snapshot.
 * No manual transitions, test dispatch, timer, or synthetic completion. */
static WkTask *wk_probe_pair(WkTask *a, WkTask *b) {
    if (!a || !b || a == b) return 0;
    WkI64 captures[4] = {(WkI64)(WkU64)a, (WkI64)(WkU64)b, 0, 0};
    return wk_register_captured(wk_join_probe, 2, 0x30004ull, 2, captures);
}

static int wk_probe_leg(WkTask *task, WkTask *target, WkI64 pc) {
    if (!task || !target || (pc != 1 && pc != 2)) return 0;
    wk_exec_lock(wk_graph_key());
    int ok = wk_probe_parked_locked(task, target, pc) && fs_live_resume == 1 &&
        fs_pending_workers == (pc == 1 ? 3 : 2) && !wk_join_seen.fault && !wk_join_seen.releases &&
        wk_join_seen.visits[0] == (unsigned)(pc - 1) && !wk_join_seen.visits[1];
    wk_exec_unlock(wk_graph_key());
    return ok;
}

static int wk_probe_pair_drained(WkTask *task) {
    if (!task) return 0;
    wk_exec_lock(wk_graph_key());
    int ok = task->done && !task->terminal_failed && !task->terminal_cancelled &&
        !fs_live_resume && !fs_dormant_resumes && !fs_pending_workers &&
        !wk_join_seen.fault && wk_join_seen.visits[0] == 1 &&
        wk_join_seen.visits[1] == 1 && wk_join_seen.releases == 1;
    wk_exec_unlock(wk_graph_key());
    return ok;
}

/* Observation only for an existing capacity test. The caller takes the
 * before snapshot while the registry is stable and every waiter is parked;
 * supply the ACTUAL excess receipt, not a reconstructed task or counter.
 * At root parent is null. If scoped, the held parent must have had no
 * child failure before the attempt. No capacity pressure generated here. */
static int wk_probe_denied(WkTask *receipt, WkI64 before, WkTask *parent, WkU64 children) {
    if (!receipt || wk_exec_init().site != WK_SITE_OK) return 0;
    wk_exec_lock(wk_graph_key());
    int ok = wk_find_task_locked((WkI64)(WkU64)receipt) == receipt &&
        receipt->body_finished && receipt->done && receipt->terminal_failed &&
        !receipt->terminal_cancelled && !receipt->parent && !receipt->thread &&
        (!parent || (parent->child_failed && parent->children == children)) &&
        fs_live_resume == WANG_MAX_RESUMABLE_TASKS && fs_pending_workers == before;
    wk_exec_unlock(wk_graph_key());
    return ok;
}
