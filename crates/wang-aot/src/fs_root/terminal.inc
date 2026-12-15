/* Graph publication and release. G spans each complete validator and
 * commit. No allocation, OS return, generated callback or second scheduler
 * runs in a terminal commit. Failure to prove an edge retains that owner. */
typedef char WkTerminalWord[sizeof(((WkTask *)0)->tok) == 8 ? 1 : -1];
typedef char WkTerminalStorage[sizeof(fs_i64) == 8 ? 1 : -1];

typedef enum {
    WK_TERM_UNRESOLVED, /* no logical transfer, no new debit, retain ownership */
    WK_TERM_DEFERRED,   /* body returned; still has real attached children */
    WK_TERM_PUBLISHED   /* initial body published; may have published ancestors */
} WkTerminalResult;

/* Each legitimate link points to a strictly older registry member. A
 * forward-only cursor proves the whole ancestry (including nonpublishing
 * parents) without treating the number of live frames as a depth limit.
 * The process registry itself is immutable except for prepending under G. */
static int wk_terminal_chain_locked(const WkTask *first) {
    const WkTask *registered = fs_task_registry;
    for (const WkTask *t = first; t; t = t->parent) {
        while (registered && registered != t) registered = registered->registry_next;
        if (!registered || t->done || t->detached || t->terminal_failed ||
            t->terminal_cancelled || (t != first && !t->children))
            return 0;
        registered = registered->registry_next;
    }
    return first != 0;
}

/* The receiver has not been granted any work while dormant. Check that
 * the old stored link refers to the REAL index and that it can be removed
 * without following a stale backlink. The head owner, not an arbitrary
 * frame's submitted address, is the origin of every walk. */
static int wk_terminal_indexed_locked(const WkFrame *f) {
    if (fs_live_resume <= 0 || fs_live_resume > WANG_MAX_RESUMABLE_TASKS ||
        fs_pending_workers < fs_live_resume) return 0;
    WkFrame **link = &fs_dormant_resumes;
    unsigned left = WANG_MAX_RESUMABLE_TASKS;
    int found = 0;
    while (*link) {
        WkFrame *at = *link;
        if (!left || at->dormant_link != link) return 0;
        --left;
        if (at == f) found = 1;
        link = &at->next_dormant;
    }
    return found && WANG_MAX_RESUMABLE_TASKS - left <= (WkU64)fs_live_resume;
}

/* Ordinary captured Join only. Reprove the current selected slot, not
 * merely the presence of this waiter in some target list. The two arms
 * that can claim it (terminal and cancellation) both run under this G. */
static WkTask *wk_terminal_target_locked(WkFrame *f) {
    if (!f || !f->task || !f->entry || !f->admitted || !f->target_link ||
        !f->dormant_link || f->delivery != FS_RESUME_WAITING ||
        !wk_terminal_chain_locked(f->task) || f->task->body_finished ||
        f->task->thread || f->task->entry || f->task->ctx || !f->task->fallible ||
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) != WK_CAPTURED_PLAN ||
        f->pc < 1 || f->pc > f->sites || !wk_terminal_indexed_locked(f))
        return 0;
    unsigned trips = (unsigned)WANG_RESUME_TRIPS(f->targets);
    if (f->remaining > (trips ? trips - 1 : 0)) return 0;
    unsigned slot = wang_resume_selected_slot(f->targets, (unsigned)f->pc, f->remaining);
    if (slot >= WANG_RESUME_CAPTURES || !(WANG_RESUME_TASK_MASK(f->targets) & (1u << slot)))
        return 0;
    WkTask *target = wk_find_task_locked(f->slots[slot]);
    if (!target || target->done || target->detached) return 0;
    for (const WkTask *p = f->task; p; p = p->parent)
        if (p == target) return 0; /* an ancestor cycle is ready, never parked */
    return target;
}

/* Only called by one of the two winning commits under the SAME G as
 * the joint preflight. Both positions are still authoritative, even
 * when a preceding removal in this commit updated a backlink. */
static void wk_terminal_unlink_locked(WkFrame *f) {
    *f->target_link = f->next;
    if (f->next) f->next->target_link = f->target_link;
    *f->dormant_link = f->next_dormant;
    if (f->next_dormant) f->next_dormant->dormant_link = f->dormant_link;
    f->target_link = 0;
    f->dormant_link = 0;
    f->next_dormant = 0;
    f->next = 0;
}

static int wk_terminal_position_locked(WkFrame *f, WkTask *target) {
    WkFrame **link = &target->waiters;
    unsigned left = WANG_MAX_RESUMABLE_TASKS;
    int found = 0;
    while (*link) {
        if (!left || (*link)->target_link != link) return 0;
        if (*link == f) found = 1;
        --left;
        link = &(*link)->next;
    }
    return found;
}

/* Distinct, bounded obligations. A detached ready/discard tail cannot
 * also belong to the other list; two singly linked lists that intersect
 * have the same tail. No known parked or transferred frame can be claimed
 * as an already released body. There may be OTHER tickets, e.g. queued
 * workers. This logical inventory never proves OS thread exit. */
static int wk_terminal_inventory_locked(const WkFrame *ready, const WkFrame *discard,
                                         const WkTask *spent, unsigned own) {
    if (!wk_deadline_counts_locked()) return 0;
    if (fs_live_resume < 0 || fs_live_resume > WANG_MAX_RESUMABLE_TASKS ||
        fs_pending_workers < fs_live_resume || own > (unsigned)fs_live_resume)
        return 0;
    unsigned left = (unsigned)fs_live_resume - own;
    const WkFrame *tail = 0;
    for (unsigned i = 0; i != 2; ++i) {
        for (const WkFrame *f = i ? discard : ready; f; f = f->next) {
            if (!left || !f->task || !f->admitted || f->target_link || f->dormant_link ||
                f->task == spent || f->task->done || f->task->body_finished ||
                f == tail) return 0;
            --left;
            if (!i && !f->next) tail = f;
        }
    }
    for (WkFrame **link = &fs_dormant_resumes; *link; link = &(*link)->next_dormant) {
        WkFrame *f = *link;
        if (!left || !f->admitted || !f->task || f->task == spent ||
            f->task->done || f->task->body_finished ||
            f->dormant_link != link || !f->target_link) return 0;
        --left;
    }
    return 1;
}

/* Validate the whole bounded graph snapshot BEFORE the first request
 * write or link removal. No per-frame failure after another was taken.
 * Dormant list membership alone cannot authenticate a target edge. */
static int wk_sweep_valid_locked(const WkBatch *batch) {
    if (!wk_terminal_inventory_locked(batch->ready, batch->discard, 0, 0)) return 0;
    for (WkFrame *f = fs_dormant_resumes; f; f = f->next_dormant) {
        WkTask *target = wk_terminal_target_locked(f);
        if (!target || !wk_terminal_position_locked(f, target)) return 0;
    }
    return 1;
}

static void wk_cancel_wake_locked(void) {
    wk_deadline_cancel_pulse_locked();
    wk_graph_note(wk_pulse_selectors());
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
}

/* The caller owns a pre-enrolled, durable ordinary batch. No other
 * owner can unlink, deliver or republish a waiter until G is released.
 * Every taken node remains charged and moves to DISCARD, not ready. */
static void wk_sweep_commit_locked(WkBatch *batch) {
    WkFrame *f = fs_dormant_resumes;
    while (f) {
        WkFrame *next = f->next_dormant;
        if (wk_cancel_requested_locked(f->task)) {
            wk_terminal_unlink_locked(f);
            f->next = batch->discard;
            batch->discard = f;
        }
        f = next;
    }
    wk_cancel_wake_locked();
}

/* Only a real registered handle supplied by the authenticating owner.
 * Success is independent of the later unlocked drain. On REFUSED
 * neither this request nor a partial cancellation sweep was published. */
static WkRequest wk_request_locked(WkTask *task, WkBatch *batch) {
    if (!task || !batch || batch->debt.phase != WK_DEBT_NONE ||
        wk_find_task_locked((WkI64)(WkU64)task) != task) return WK_REQUEST_REFUSED;
    if (task->done) return WK_REQUEST_UNCHANGED;
    if (!wk_terminal_chain_locked(task)) return WK_REQUEST_REFUSED;
    if (wk_cancel_requested_locked(task)) return WK_REQUEST_UNCHANGED;
    if (!wk_sweep_valid_locked(batch)) return WK_REQUEST_REFUSED;
    task->requested = 1;
    wk_sweep_commit_locked(batch);
    return WK_REQUEST_APPLIED;
}

/* The root plan has no user token or detached/foreign owner. */
static WkRequest wk_request_owned_locked(WkTask *task, WkI64 token, WkBatch *batch) {
    if (!task || task != fs_root_v1.timer || token || !batch ||
        wk_batch_pending(batch)) return WK_REQUEST_REFUSED;
    return wk_request_locked(task, batch);
}

/* In this ordinary-only cut, attachments are registered before the G
 * barrier. Count only actual newer, still-linked records; completed nodes
 * have surrendered their parent pointer. Never let a missing or duplicated
 * charge turn a sibling into the last child. No detach or debt write here. */
static int wk_terminal_debt_locked(const WkTask *parent) {
    WkU64 debt = parent->children;
    for (const WkTask *t = fs_task_registry; t != parent; t = t->registry_next) {
        if (!t) return 0;
        if (t->parent != parent) continue;
        if (!debt || t->done || t->detached) return 0;
        --debt;
    }
    return debt == 0;
}

/* Count every ticket affected by this publication before changing any
 * link or body bit. Existing ready entries are real, unindexed frames.
 * A final child can publish multiple threadless ancestors, but never more
 * waiter handoffs than the single live-frame limit. No user/OS call can
 * change a validated link between preflight and commit. */
static int wk_terminal_prove_locked(WkTask *body, const WkFrame *ready,
                                    const WkFrame *discard, unsigned own) {
    if (!wk_terminal_chain_locked(body) || body->body_finished ||
        !wk_terminal_inventory_locked(ready, discard, body, own)) return 0;
    unsigned left = (unsigned)fs_live_resume - own;
    for (WkTask *t = body; t; t = t->parent) {
        if (!wk_terminal_debt_locked(t)) return 0;
        /* Only the body owner and parents whose bodies really returned
         * can finish. A still-running parent merely receives one debt. */
        if (t != body && !t->body_finished) break;
        if (t->thread || t->ctx || t->entry) return 0;
        if (t->children != (t == body ? 0u : 1u)) break;
        for (WkFrame **link = &t->waiters; *link; link = &(*link)->next) {
            WkFrame *waiter = *link;
            if (!left || waiter->target_link != link ||
                wk_terminal_target_locked(waiter) != t) return 0;
            --left;
        }
    }
    return 1;
}

/* The one logical algorithm. The authentic return owner must already
 * have discharged body cleanup; an absent handle alone proves nothing.
 * Failure to prove the handoff does NOT release physical ownership. No
 * graph, status, token, PC or batch write on UNRESOLVED. No physical count,
 * disposal or enqueue here, even when a parent has no executing thread. */
static WkTerminalResult wk_terminal_finish_locked(WkTask *body, WkFrame **ready,
                                                   const WkFrame *discard, unsigned own,
                                                   int failed) {
    if ((failed != 0 && failed != 1) || own > 1 ||
        !ready || !wk_terminal_prove_locked(body, *ready, discard, own))
        return WK_TERM_UNRESOLVED;

    body->body_failed |= failed;
    body->body_finished = 1;
    if (body->children) return WK_TERM_DEFERRED;
    WkTask *t = body;
    while (t && t->body_finished && !t->children) {
        /* Same G, no earlier publication. By preflight only COMPLETE,
         * FAIL or CANCEL is possible. Failure wins over cancellation. */
        int requested = !t->body_failed && !t->child_failed &&
                        !t->child_cancelled && wk_cancel_requested_locked(t);
        WkPublication end = wk_publication(t, requested);
        t->terminal_failed = end == WK_FAIL;
        t->terminal_cancelled = end == WK_CANCEL;
        WkDelivery delivery = t->terminal_failed ? FS_RESUME_FAILED :
            t->terminal_cancelled ? FS_RESUME_CANCELLED : FS_RESUME_COMPLETED;
        while (t->waiters) {
            WkFrame *f = t->waiters;
            wk_terminal_unlink_locked(f);
            f->delivery = delivery;
            f->next = *ready;
            *ready = f;
        }
        t->done = 1;
        WkTask *parent = t->parent;
        if (!parent) break;
        --parent->children; /* nonzero and strictly older, proved before commit */
        parent->child_failed |= t->terminal_failed;
        parent->child_cancelled |= t->terminal_cancelled;
        t->parent = 0;
        t = parent;
    }
    return WK_TERM_PUBLISHED;
}

/* No caller supplies a synthetic task, admission or failure to this
 * edge. Only the original post-release receipt can resolve its charge.
 * Committing the graph is irreversible even if a subsequent wake fails.
 * On refusal the owner must keep this exact debt and the original lists;
 * it must NOT retry the release, dereference F or acknowledge N. */
static WkTerminalResult wk_terminal_released_join_locked(WkBatch *batch) {
    if (!batch || batch->debt.phase != WK_DEBT_VERIFYING) return WK_TERM_UNRESOLVED;
    WkJoinDebt *debt = &batch->debt;
    debt->phase = WK_DEBT_RELEASED; /* irreversible; no retry on a repaired graph */
    WkTask *task = debt->source.body;
    WkAdmission admission = debt->admission;
    if (!task || !task->fallible ||
        (admission != WK_TICKET_ADMITTED && admission != WK_TAKEN_REJECTED) ||
        (admission == WK_TICKET_ADMITTED && fs_live_resume <= 0) ||
        (admission == WK_TAKEN_REJECTED && (!debt->failed || task->children)))
        return WK_TERM_UNRESOLVED;
    WkTerminalResult result = wk_terminal_finish_locked(task, &batch->ready, batch->discard,
                                                        admission == WK_TICKET_ADMITTED,
                                                        debt->failed);
    if (result != WK_TERM_PUBLISHED || !fsra_released_locked(batch))
        return WK_TERM_UNRESOLVED; /* RELEASED is retained; never repeat an irreversible commit */
    if (admission == WK_TICKET_ADMITTED) {
        --fs_live_resume;
        --fs_pending_workers;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
        fsrl_hit_locked(FRL_F_PAID);
#endif
    }
    WkJoinDebt empty = {0};
    *debt = empty;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    return result;
}

/* Match the original owner BEFORE detach/dispatch/release. A post's
 * address is only compared here: the authentic caller still exclusively
 * owns this batch. A sibling, synthetic target or copied batch cannot pay.
 * The worker can present only its own real custody, after a proven take. */
static int wk_root_frame_locked(const WkBatch *batch, const WkFrame *frame) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!batch || batch != a->notice || !frame || !a->image ||
        (a->phase != FR_OPEN && a->phase != FR_SEALED) ||
        (a->f != FR_POST && a->f != FR_PARKED && a->f != FR_FLIGHT) ||
        frame->task != a->waiter || !fsra_member_locked(a->waiter) ||
        frame->entry != a->image->resume || frame->sites != 1 || frame->pc != 1 ||
        frame->targets != (1ull << WANG_RESUME_SELECTOR_BITS) || frame->edges ||
        !fsra_member_locked(a->timer) ||
        frame->slots[0] != (WkI64)(WkU64)a->timer ||
        frame->admitted != (a->admission == WK_TICKET_ADMITTED)) return 0;
    return a->f != FR_FLIGHT || (a->turn.ordinal == 1 &&
        a->turn.incarnation >= 2 && a->waiter->worker_id == a->turn.incarnation);
}

static int wk_release_preflight_locked(const WkBatch *batch) {
    const WkJoinDebt *debt = &batch->debt;
    if (debt->phase != WK_DEBT_CAPTURED ||
        (debt->failed != 0 && debt->failed != 1) ||
        (debt->admission != WK_TICKET_ADMITTED && debt->admission != WK_TAKEN_REJECTED))
        return 0;
    WkFrame *f = debt->source.frame;
    if (!wk_root_frame_locked(batch, f) || debt->admission != fs_root_v1.admission)
        return 0;
    unsigned charged = debt->admission == WK_TICKET_ADMITTED;
    if (!f || !f->task || !f->entry || f->admitted != (int)charged ||
        f->target_link || f->dormant_link || f->next || f->next_dormant ||
        f->pc < 1 || f->pc > f->sites ||
        wk_resume_plan(f->sites, f->targets, f->edges, f->slots) != WK_CAPTURED_PLAN ||
        !f->task->fallible || (!charged && (!debt->failed || f->task->children ||
                                            f->pc != 1 || f->delivery != FS_RESUME_WAITING)))
        return 0;
    return wk_terminal_prove_locked(f->task, batch->ready, batch->discard, charged);
}

/* The generated release control (2) is not a second body call. Even
 * the one-capture, zero-spill plan must return a real zero. Do not
 * replay or retire an unproven disposition. */
static WkTerminalResult wk_dispose_join(WkFrame *frame, WkAdmission admission,
                                         int failed, WkBatch *batch) {
    if (!batch || batch->debt.phase != WK_DEBT_NONE) return WK_TERM_UNRESOLVED;
    WkJoinDebt *debt = &batch->debt;
    debt->source.frame = frame;
    debt->admission = admission;
    debt->failed = failed;
    debt->phase = WK_DEBT_CAPTURED;
    wk_exec_lock(wk_graph_key());
    int safe = wk_release_preflight_locked(batch);
    wk_exec_unlock(wk_graph_key());
    if (!safe) {
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        return WK_TERM_UNRESOLVED;
    }

    WkTask *task = frame->task;
    debt->phase = WK_DEBT_IN_RELEASE;
    if (frame->entry(frame->slots, frame->pc, 2) != 0) {
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
        return WK_TERM_UNRESOLVED;
    }
    debt->source.body = task;
    wk_exec_free(frame);
    debt->phase = WK_DEBT_VERIFYING;
    /* Another worker could have retired a child, registered a new waiter
     * or requested cancellation while G was dropped. Validate again under
     * G; the original receipt, not the old F, survives any refusal. */
    wk_exec_lock(wk_graph_key());
    WkTerminalResult result = wk_terminal_released_join_locked(batch);
    wk_exec_unlock(wk_graph_key());
    if (result == WK_TERM_UNRESOLVED)
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0));
    return result;
}
