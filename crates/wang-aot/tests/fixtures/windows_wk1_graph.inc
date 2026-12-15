/* Inactive same-TU direct checks; NOT in a binary or product.
 * Requires the authentic FS v2 synchronous worker source (no FS root)
 * or an actual Hosted v1 controller/claimed worker. No invented initial
 * task, TLS, body activation, token, disposition or terminal result.
 * The fixture entry below exercises the real registration/dispatch/
 * cancellation gateway; it is NOT a generated language callback. The
 * missing first-target authority is still a hard runner prerequisite.
 * Independent bounded processes, no sleeps. Healthy runs release actual
 * gates and drain in the harness. The explicit nonzero diagnostic run
 * must retain its one outstanding owner, NEVER claim a quiet shutdown.
 */
#if defined(WANG_FREESTANDING)
typedef const WkFsJoinSourceV2 *WkProbeOrigin;
typedef WkFsJoinV2 WkProbePost;
#else
typedef const WkHostV1 *WkProbeOrigin;
typedef WkHostJoinV1 WkProbePost;
#endif

static WkProbePost wk_probe_register(WkProbeOrigin source, fs_resume_entry entry,
                                      WkI64 sites, WkU64 targets, WkU64 edges,
                                      const WkI64 *captures) {
#if defined(WANG_FREESTANDING)
    return wk_fs_register_join_v2(source, entry, sites, targets, edges, captures);
#else
    return wk_hosted_register_v1(source, entry, sites, targets, edges, captures);
#endif
}

static WkCancellation wk_probe_request(WkProbeOrigin source, WkTask *task, WkI64 token) {
#if defined(WANG_FREESTANDING)
    return wk_fs_cancel_v2(source, task, token);
#else
    return wk_hosted_cancel_v1(source, task, token);
#endif
}

static struct {
    unsigned visits[2], releases;
    int fault;
    WkTask *releasing, *parent, *target;
    WkFrame *parked; /* borrowed only across the synchronous cancellation */
    WkI64 live, pending;
    int detached_before_release;
} wk_join_seen;

/* A private three-argument probe, not a public or generated worker. */
static WkI64 wk_join_probe(void *raw, WkI64 pc, WkI64 delivery) {
    WkI64 action = 0;
    wk_exec_lock(wk_graph_key());
    if (delivery == 2) {
        ++wk_join_seen.releases;
        WkTask *t = wk_join_seen.releasing;
        if (t) {
            WkTask *target = wk_join_seen.target;
            WkFrame *f = wk_join_seen.parked;
            wk_join_seen.parked = 0; /* never retain this alias past release */
            wk_join_seen.detached_before_release =
                f && f->slots == raw && f->task == t && !f->target_link && !f->dormant_link &&
                !f->next_dormant && !f->next && f->delivery == FS_RESUME_WAITING &&
                pc == 1 && t->requested && !t->done && !t->body_finished &&
                t->parent == wk_join_seen.parent && t->parent && t->parent->children == 1 &&
                target && !target->done && !target->requested && !target->waiters &&
                !fs_dormant_resumes && fs_live_resume == wk_join_seen.live + 1 &&
                fs_pending_workers == wk_join_seen.pending + 1;
        }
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

/* The nonzero probe performs the SAME real single release observation,
 * then explicitly reports an unconfirmed cleanup. It does not fabricate a
 * cancellation, publication, OS failure or physical return. No Arc inputs. */
static WkI64 wk_probe_release_error(void *raw, WkI64 pc, WkI64 delivery) {
    WkI64 action = wk_join_probe(raw, pc, delivery);
    return delivery == 2 ? -1 : action;
}

/* Read the actual sealed record, not a local copy or manufactured debt.
 * A cancelled worker owns no fresh physical lease for this disposition. */
static const WkBatch *wk_probe_hold_locked(WkI64 id) {
#if defined(WANG_FREESTANDING)
    (void)id;
    const WkFsCustodyV2 *post = wk_fs_quarantine_v2;
    if (post && post->kind == WK_FS_V2_HELD_BATCH && !post->stamp.ordinal &&
        !post->retained && wk_fs_custody_busy_locked_v2()) return &post->pending;
#else
    if (id >= 2 && id <= WK_LIFE_MAX + 1) {
        WkPostV1 *post = &wk_hosted_v1.post[id - 1];
        if (post->held && !post->busy) return &post->batch;
    }
#endif
    return 0;
}

/* Run in a childless, actively CLAIMED parent against a distinct real
 * target held by a gate. First refuse an absent second capture. Preserve
 * the already charged parent (and other real baselines) throughout.
 * Fresh owner/process for each value of release_error. */
static int wk_probe_cancel(WkProbeOrigin source, WkTask *target, int release_error) {
    WkTask *parent = 0;
    if (wk_exec_init().site != WK_SITE_OK ||
        wk_exec_current(&parent).site != WK_SITE_OK || !parent || !target) return 0;
    WkI64 id = wk_exec_worker_id();
    WkI64 captures[4] = {(WkI64)(WkU64)target, 0, 0, 0};
    wk_exec_lock(wk_graph_key());
    WkI64 before = fs_pending_workers, live = fs_live_resume;
    int clean = target != parent && !parent->children && !parent->child_cancelled &&
        !target->done && !target->waiters && !target->requested && !fs_dormant_resumes &&
        live > 0 && live < WANG_MAX_RESUMABLE_TASKS && id >= 2 &&
        !wk_join_seen.releases && !wk_join_seen.visits[0];
    wk_exec_unlock(wk_graph_key());
    if (!clean) return 0;
    WkProbePost bad = wk_probe_register(source, wk_join_probe, 2, 0x30004ull, 2, captures);
    if (bad.task || bad.admission != WK_CALLER_OWNS || bad.status.site == WK_SITE_OK)
        return 0;
    WkProbePost made = wk_probe_register(source,
        release_error ? wk_probe_release_error : wk_join_probe, 1, 0x10000ull, 0, captures);
    WkTask *task = made.task;
    if (!task || made.admission != WK_TICKET_ADMITTED || made.status.site != WK_SITE_OK)
        return 0;
    WkCancellation invalid = wk_probe_request(source, 0, 0); /* no authority */
    wk_exec_lock(wk_graph_key());
    int parked = invalid.request == WK_REQUEST_REFUSED && !invalid.held &&
        wk_probe_parked_locked(task, target, 1) && task->parent == parent &&
        !task->requested && parent->children == 1 && fs_live_resume == live + 1 &&
        fs_pending_workers == before + 1 && !wk_join_seen.releases && !wk_join_seen.visits[0];
    wk_join_seen.releasing = task;
    wk_join_seen.parked = parked ? target->waiters : 0;
    wk_join_seen.target = target;
    wk_join_seen.parent = parent;
    wk_join_seen.live = live;
    wk_join_seen.pending = before;
    wk_exec_unlock(wk_graph_key());
    WkCancellation won = wk_probe_request(source, task, 0);
    int transferred = won.request == WK_REQUEST_APPLIED;
    if (!release_error) {
        WkCancellation again = wk_probe_request(source, task, 0);
        transferred = transferred && !won.held && won.status.site == WK_SITE_OK &&
            !again.held && again.status.site == WK_SITE_OK && again.request == WK_REQUEST_UNCHANGED;
    }
    wk_exec_lock(wk_graph_key());
    wk_join_seen.parked = 0;
    int common = !target->done && !target->requested && !target->waiters &&
        !fs_dormant_resumes && wk_join_seen.detached_before_release &&
        !wk_join_seen.fault && !wk_join_seen.visits[0] && !wk_join_seen.visits[1] &&
        wk_join_seen.releases == 1;
    int observed;
    if (release_error) {
        const WkBatch *held = wk_probe_hold_locked(id);
        observed = won.held && won.status.site != WK_SITE_OK && held &&
            !held->ready && !held->discard && wk_batch_pending(held) &&
            held->debt.phase == WK_DEBT_IN_RELEASE &&
            held->debt.admission == WK_TICKET_ADMITTED && held->debt.source.frame &&
            held->debt.source.frame->task == task && !task->done && !task->body_finished &&
            task->parent == parent && parent->children == 1 && !parent->child_cancelled &&
            fs_live_resume == live + 1 && fs_pending_workers == before + 1;
    } else {
        observed = task->done && task->terminal_cancelled && !task->terminal_failed &&
            !task->parent && !parent->children && parent->child_cancelled &&
            fs_live_resume == live && fs_pending_workers == before;
    }
    wk_exec_unlock(wk_graph_key());
    return parked && transferred && common && observed;
}

/* An actually allocated private token with no tasks, first writer only.
 * Verifies the selected LONG vs i64 token path, not a forged bad index. */
static int wk_probe_cancel_token(WkProbeOrigin source) {
    WkI64 token = 0;
    if (wk_exec_token_new(&token).site != WK_SITE_OK || !token) return 0;
    WkCancellation first = wk_probe_request(source, 0, token);
    WkCancellation next = wk_probe_request(source, 0, token);
    wk_exec_lock(wk_graph_key());
    int changed = wk_exec_token_read_locked(token);
    wk_exec_unlock(wk_graph_key());
    return first.request == WK_REQUEST_APPLIED && !first.held &&
        first.status.site == WK_SITE_OK && changed &&
        next.request == WK_REQUEST_UNCHANGED && !next.held && next.status.site == WK_SITE_OK;
}

/* Separate fresh root sequence: two real, independently gated tasks.
 * Snapshot leg 1, release only A, then snapshot leg 2 on the actual park
 * handshake after A retires its worker debt. Release B and join the same
 * waiter, then drain before the final snapshot. The exact historical
 * root-only counts below require a real controller; FS root is blocked.
 * No manual transitions, test dispatch, timer, or synthetic completion. */
static WkTask *wk_probe_pair(WkProbeOrigin source, WkTask *a, WkTask *b) {
    if (!a || !b || a == b) return 0;
    WkI64 captures[4] = {(WkI64)(WkU64)a, (WkI64)(WkU64)b, 0, 0};
    WkProbePost pair = wk_probe_register(source, wk_join_probe, 2, 0x30004ull, 2, captures);
    return pair.task;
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
