/* INACTIVE WK1: ordinary Win64 graph terminal owner. In the prospective
 * single TU, provide the two original static declarations (task_terminal_fs
 * lines 22,90), types/API/decisions, ONE storage executor and graph, then
 * this file INSTEAD OF task_terminal_fs.inc. Deliberately the same two
 * function names: including both implementations is a composition error.
 *
 * All operations below require G, the real process registry, initialized
 * executor, live graph-owned storage and authentic exclusive handoffs.
 * No captures, caller-provided addresses, TLS guess or public function can
 * create those rights. No allocation, dispatch, callbacks, OS retirement,
 * graph unlock, timer service, FIFO or second set of counters here.
 */
#if !defined(_WIN64) || !defined(_M_X64) || !defined(_MSC_VER) || \
    defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_PRIVATE_SERIAL_I32_V1)
#error "WK1 terminals require one ordinary Win64 x64 MSVC executor"
#endif

/* The slot is an address word, not a declaration of the referenced flag.
 * Only wk_cancel_requested_locked observes stop requests; it invokes the
 * wk_exec_token_read_locked on tokens from that SAME executor. No load,
 * pointer conversion or width detection through the address word here. */
typedef char WkTerminalWord[sizeof(((WkTask *)0)->tok) == 8 ? 1 : -1];
#if defined(WANG_FREESTANDING)
typedef char WkTerminalStorage[sizeof(fs_i64) == 8 ? 1 : -1];
#else
typedef char WkTerminalStorage[(sizeof(LONG) == 4 && sizeof(WkPoolToken) == 4 &&
    sizeof(((WkPoolToken *)0)->marked) == sizeof(LONG)) ? 1 : -1];
#endif

typedef enum {
    WK_TERM_UNRESOLVED, /* no logical transfer, no new debit, retain ownership */
    WK_TERM_DEFERRED,   /* body returned; still has real attached children */
    WK_TERM_PUBLISHED   /* initial body published; may have published ancestors */
} WkTerminalResult;
typedef enum {
    WK_CUT_UNRESOLVED, WK_CUT_NOT_REQUESTED, WK_CUT_DISCARD
} WkTerminalCut;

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

/* Infallible pointer writes only AFTER the joint preflight. For the old
 * cancellation shim only, the target predecessor has already been fixed.
 * Clear both links before reusing next; no stale next_dormant survives. */
static void wk_terminal_unlink_locked(WkFrame *f, int target_cut) {
    if (!target_cut) {
        *f->target_link = f->next;
        if (f->next) f->next->target_link = f->target_link;
    }
    *f->dormant_link = f->next_dormant;
    if (f->next_dormant) f->next_dormant->dormant_link = f->dormant_link;
    f->target_link = 0;
    f->dormant_link = 0;
    f->next_dormant = 0;
    f->next = 0;
}

/* Verify the precise target predecessor while the frame is still in BOTH
 * lists, or the exact repaired gap in the frozen void caller. Never treat
 * an already unindexed frame as another cancellation win. */
static int wk_terminal_position_locked(WkFrame *f, WkTask *target, int target_cut) {
    WkFrame **link = &target->waiters;
    unsigned left = WANG_MAX_RESUMABLE_TASKS;
    int found = 0;
    for (;;) {
        if (link == f->target_link) {
            if (*link != (target_cut ? f->next : f)) return 0;
            found = 1;
        }
        if (!*link) return found;
        if (!left || (*link)->target_link != link || (target_cut && *link == f)) return 0;
        --left;
        link = &(*link)->next;
    }
}

/* Distinct, bounded obligations. A detached ready/discard tail cannot
 * also belong to the other list; two singly linked lists that intersect
 * have the same tail. No known parked or transferred frame can be claimed
 * as an already released body. There may be OTHER tickets, e.g. queued
 * workers. Only the true caller can attest to its own physical return. */
static int wk_terminal_inventory_locked(const WkFrame *ready, const WkFrame *discard,
                                         const WkTask *spent, unsigned own) {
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

/* Future fallible sweep point. Call BEFORE cutting either link, retaining
 * the traversal successor separately. Only DISCARD transfers this frame.
 * The whole original batch and graph are unchanged on any refusal. No
 * cancellation or ownership change on the target or any borrowed token. */
static WkTerminalCut wk_terminal_cancel_locked(WkFrame *f, WkBatch *batch) {
    if (!batch || !wk_terminal_inventory_locked(batch->ready, batch->discard, 0, 0))
        return WK_CUT_UNRESOLVED;
    WkTask *target = wk_terminal_target_locked(f);
    if (!target || !wk_terminal_position_locked(f, target, 0))
        return WK_CUT_UNRESOLVED;
    if (!wk_cancel_requested_locked(f->task)) return WK_CUT_NOT_REQUESTED;
    wk_terminal_unlink_locked(f, 0);
    f->next = batch->discard;
    batch->discard = f;
    return WK_CUT_DISCARD;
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
static int wk_terminal_prove_locked(WkTask *body, WkFrame **ready,
                                    const WkFrame *discard, unsigned own) {
    if (!ready || !wk_terminal_chain_locked(body) || body->body_finished ||
        !wk_terminal_inventory_locked(*ready, discard, body, own)) return 0;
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
        !wk_terminal_prove_locked(body, ready, discard, own))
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
            wk_terminal_unlink_locked(f, 0);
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

/* Narrow FUTURE call site replacing the old wk_dispose_join tail. Only
 * after an authentic exclusive Join owner has saved the original admission
 * and T, proved physical return or non-dispatch, released the captures
 * once and freed its F outside G. No access through that old F. The caller
 * must retain its receipt and original batch on UNRESOLVED; it may neither
 * repeat release nor infer a new disposition from a scalar assertion.
 * Timer, raw, detached and unowned paths have no transfer here. */
static WkTerminalResult wk_terminal_released_join_locked(WkTask *task, WkAdmission admission,
                                                         int failed, WkBatch *batch) {
    if (!batch || !task || !task->fallible ||
        (admission != WK_TICKET_ADMITTED && admission != WK_TAKEN_REJECTED) ||
        (admission == WK_TICKET_ADMITTED && fs_live_resume <= 0) ||
        (admission == WK_TAKEN_REJECTED && (!failed || task->children)))
        return WK_TERM_UNRESOLVED;
    WkTerminalResult result = wk_terminal_finish_locked(task, &batch->ready, batch->discard,
                                                        admission == WK_TICKET_ADMITTED, failed);
    if (result == WK_TERM_UNRESOLVED) return result;
    /* This returned body, not its children, is done with one charge.
     * All detached waiters still have their OWN charges. Never replay on
     * wake failure. The caller still owes the actual unlocked batch drain. */
    if (admission == WK_TICKET_ADMITTED) {
        --fs_live_resume;
        --fs_pending_workers;
    }
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    return result;
}

/* Old private void declarations only. NOT a product bridge. The frozen
 * callers cannot propagate UNRESOLVED: one has already removed the target
 * edge, the other may already have debited capacity. Returning from either
 * on uncertainty would falsely grant discard or a pending decrement.
 *
 * HARD MISSING PORT. Its only permissible entry is the original G owner
 * with the real outstanding obligation. No drop, wait, callback, process
 * exit, invented receipt or release of G to an unproved owner. No returning
 * implementation suffices. A future compile-only witness must preserve a
 * genuine unresolved edge. For activation remove these shims and propagate
 * fallibility at the original sites BEFORE either destructive step. */
static __declspec(noreturn) void wk_terminal_custody_required_locked(
    WkTask *unsettled_body, WkFrame **original_ready, WkFrame *partially_cut);

static void fs_resume_unindex(FsResume *frame) {
    WkTask *target = wk_terminal_target_locked(frame);
    if (!target || !wk_terminal_position_locked(frame, target, 1) ||
        !wk_cancel_requested_locked(frame->task))
        wk_terminal_custody_required_locked(0, 0, frame);
    wk_terminal_unlink_locked(frame, 1);
}

static void fs_task_finish(FsTaskRec *task, FsResume **ready) {
    if (wk_terminal_finish_locked(task, ready, 0, 0, 0) == WK_TERM_UNRESOLVED)
        wk_terminal_custody_required_locked(task, ready, 0);
}
