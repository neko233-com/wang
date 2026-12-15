/* INACTIVE WK1 ordinary FS. One reactor replaces, never accompanies,
 * deadline_runtime_fs.inc after its existing declarations (including
 * deadline_queue.inc ONCE, FsDeadline, fs_deadlines, active, probe).
 * Include after the single graph + terminal + ready + invoke, FS v2
 * custody and task_wk1_fs_entry_v2.inc. No PC0/W5, Case or Serial.
 *
 * One scheduling right: a genuine synchronous CLAIMED Join worker, or
 * in the isolated generated TU a single process-entry timer site.
 * One completion right: the actual service thread, after the publisher
 * barrier. No worker TLS on it; no retained frame or stack capability.
 */
#if !defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || \
    defined(WANG_FS_CASE_LINKED_V2) || defined(WANG_PRIVATE_SERIAL_I32_V1)
#error "WK1 deadline handoff requires ordinary FS Win64 x64 MSVC"
#endif

/* Admission and diagnosis are independent. A registered receipt cannot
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

#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
static int wk_root_timer_locked_v2(const WkFsJoinSourceV2 *, WkI64);
static void wk_root_record_timer_locked_v2(WkTask *, WkU64);
static int wk_root_target_locked_v2(const WkTask *, WkU64);
static void wk_root_timer_retired_locked_v2(WkTask *, WkU64);
#endif

/* A root has no parent debt. Require the exact registered, process-
 * lifetime timer instead, including its originating service generation.
 * This is also used after unlink, when a worker parent may be terminal. */
static int wk_timer_origin_locked(const WkTask *task, const WkTask *parent, WkU64 epoch) {
    if (!task) return 0;
    if (parent) return 1;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    return wk_root_target_locked_v2(task, epoch);
#else
    (void)epoch;
    return 0;
#endif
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

/* Both producer and service must prove the timer's specific real parent.
 * The body can neither spawn nor wait. The parent may meanwhile have lost
 * its physical worker, been rearmed, or be waiting for this last child. */
static int wk_timer_body_locked(WkTask *task, WkTask *parent) {
    return wk_timer_origin_locked(task, parent, task == wk_timer.rejected ? 0 : wk_timer.epoch) &&
        task->parent == parent && !task->entry &&
        !task->thread && !task->ctx && !task->tok && !task->worker_id &&
        !task->children && !task->child_failed && !task->child_cancelled &&
        !task->body_failed && !task->fallible && !task->deadline_reason &&
        wk_terminal_prove_locked(task, 0, 0, 0);
}

static int wk_timer_publish_locked(WkTask *task, WkTask *parent, FsDeadlineReason reason,
                                    WkBatch *batch) {
    if (wk_batch_pending(batch) || !wk_timer_body_locked(task, parent) ||
        wk_terminal_finish_locked(task, &batch->ready, 0, 0, reason != FS_DEADLINE_NONE)
            != WK_TERM_PUBLISHED) return 0;
    /* G still held. The immutable reason and outcome become visible
     * together; failure beats inherited cancellation. No parent reason. */
    task->deadline_reason = reason;
    return 1;
}

/* Before publication, preflight any required auto-reset wake under the
 * SAME G as insertion. An awakened consumer cannot inspect the queue
 * until commit. If SetEvent fails, this NEW task never became a physical
 * ticket: return its own Failed receipt; do not reclaim an older node.
 * No potentially failing operation remains between push and handoff. */
static WkStatus wk_timer_prepare_locked(WkTimerNode *node, WkTask *parent, WkI64 delay) {
    WkStatus status = wk_timer_ensure_locked();
    if (status.site != WK_SITE_OK) return status;
    if (!wk_timer_queue_locked(wk_timer.epoch)) return wk_timer_hold_locked(wk_fs_contract());
    WkU64 now = wk_clock_ms(), limit = ~(WkU64)0;
    node->native.link.due_ms = now > limit - (WkU64)delay ? limit : now + (WkU64)delay;
    if (!fs_deadlines || node->native.link.due_ms < fs_deadlines->due_ms ||
        wk_cancel_requested_locked(parent)) {
        status = wk_service_pulse_locked();
        if (status.site != WK_SITE_OK) return wk_timer_note_locked(status);
    }
    return wk_ok();
}

/* Fresh zeroed unpublished allocations. The caller owns task only until
 * registration and node only until physical admission. Neither authority
 * can be reconstructed by passing an arbitrary Task handle. */
static WkFsTimerV2 wk_timer_take_locked(const WkFsJoinSourceV2 *source, WkTask *parent,
                                        WkTask *task, WkTimerNode *node, WkI64 delay,
                                        WkStatus allocation) {
    WkFsTimerV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0};
    int authorized = fs_live_resume >= 1 && wk_fs_join_source_locked_v2(source, parent) &&
        wk_terminal_chain_locked(parent) && wk_terminal_debt_locked(parent) &&
        parent->children != ~(WkU64)0;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (source && source->root)
        authorized = !parent && wk_root_timer_locked_v2(source, delay);
#endif
    if (!task || !authorized || wk_fs_quarantine_v2 ||
        wk_timer.state == WK_TIMER_HELD || wk_timer.rejected ||
        wk_batch_pending(&wk_timer.rejection) ||
        fs_pending_workers == 0x7fffffffffffffffll ||
        !wk_deadline_counts_locked() || !wk_terminal_inventory_locked(0, 0, 0, parent ? 1u : 0u) ||
        wk_find_task_locked((WkI64)(WkU64)task)) return out;

    /* Verified issuer with a successful exact TLS read, not guessed
     * startup. A pre-cancelled parent still owns this legitimate timer. */
    FsDeadlineReason reason = wk_timer_admission(delay, node != 0, fs_deadline_active, 1);
    out.status = allocation;
    if (reason == FS_DEADLINE_NONE) {
        out.status = wk_timer_prepare_locked(node, parent, delay);
        if (out.status.site != WK_SITE_OK) reason = FS_DEADLINE_UNAVAILABLE;
    }

    if (parent) ++parent->children;
    task->parent = parent;
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (source->root)
        wk_root_record_timer_locked_v2(task, reason == FS_DEADLINE_NONE ? wk_timer.epoch : 0);
#endif
    out.task = task;
    if (reason != FS_DEADLINE_NONE) {
        /* No intervening unlock: this fresh leaf has no waiters and
         * cannot complete its running parent. Even an unexpected transfer
         * retains its exact uncharged owner instead of a returning stack. */
        out.admission = WK_TAKEN_REJECTED;
        wk_timer.rejected = task;
        if (wk_timer_publish_locked(task, parent, reason, &wk_timer.rejection) &&
            !wk_batch_pending(&wk_timer.rejection)) {
            wk_timer.rejected = 0;
            wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
        } else {
            out.held = 1;
            out.status = wk_timer_hold_locked(out.status);
        }
        return out;
    }

    node->native.task = task;
    node->parent = parent;
    node->epoch = wk_timer.epoch;
    ++fs_deadline_active;
    ++fs_pending_workers;
    (void)wang_deadline_push(&fs_deadlines, &node->native.link);
    out.epoch = wk_timer.epoch;
    out.admission = WK_TICKET_ADMITTED;
    return out;
}

/* Lock-free boundary. The genuine receiver lends this source only in
 * its synchronous checked callback; neither TLS alone nor the task pointer
 * is authorization. The service receives no borrow, stack or F pointer. */
static WkFsTimerV2 wk_fs_after_ms_v2(const WkFsJoinSourceV2 *source, WkI64 delay) {
    WkFsTimerV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0};
    if (!source || source->root || !source->incumbent ||
        !wk_turn_matches_v1(source->receiver, source->borrow, WK_V1_CLAIMED))
        return out;
    void *record = 0, *node = 0;
    out.status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (out.status.site != WK_SITE_OK) return out;
    WkStatus allocation = wk_ok();
    if (delay >= 0 && delay <= FS_DEADLINE_MAX_DELAY)
        allocation = wk_exec_alloc_zero(sizeof(WkTimerNode), &node);
    WkTask *parent = 0;
    out.status = wk_exec_current(&parent);
    if (out.status.site == WK_SITE_OK) {
        wk_exec_lock(wk_graph_key());
        out = wk_timer_take_locked(source, parent, record, node, delay, allocation);
        wk_exec_unlock(wk_graph_key());
    }
    if (out.admission == WK_CALLER_OWNS) wk_exec_free(record);
    if (out.admission != WK_TICKET_ADMITTED && node) wk_exec_free(node);
    wk_graph_note(out.status);
    return out;
}

#if defined(WANG_PRIVATE_TIMER_HANDOFF_PROBE) && WANG_PRIVATE_TIMER_HANDOFF_PROBE
/* The isolated fixture supplies a finite observation barrier. No mutation
 * of the queue, owner, task, counters or batch; no result to consume. */
static void wk_probe_timer_notify(WkU64 epoch, WkTask *task);
#endif

/* Sole service, G on entry and return. The link was selected during the
 * current locked queue walk. Before unlock, move only durable identities
 * into the one service post. Every refusal before unlink keeps the original
 * queue. Any refusal after it leaves this phase, charge and N debt intact. */
static int wk_timer_retire_locked(WkU64 epoch, WangDeadline **link) {
    WkTimerPost *post = &wk_timer.claim;
    if (post->phase != WK_TIMER_EMPTY || wk_batch_pending(&post->pending) ||
        !*link || !wk_timer_queue_locked(epoch)) return 0;
    WkTimerNode *node = (WkTimerNode *)(FsDeadline *)*link;
    WkTask *task = node->native.task;
    WkTask *parent = node->parent;
    if (!wk_timer_body_locked(task, parent)) return 0;
    /* The trusted producer creates one distinct task per insertion.
     * Prove this claim cannot also be another queue member. */
    for (WangDeadline *other = fs_deadlines; other; other = other->next)
        if (other != *link && ((FsDeadline *)other)->task == task) return 0;

    (void)wang_deadline_unlink(link);
    post->task = task;
    post->parent = parent;
    post->epoch = epoch;
    post->reason = wk_timer.wait_failed ? FS_DEADLINE_UNAVAILABLE : FS_DEADLINE_NONE;
    post->phase = WK_TIMER_UNLINKED;
    wk_exec_unlock(wk_graph_key());
    wk_exec_free(node);
    wk_exec_lock(wk_graph_key());
    /* No old node access or second free, including on reproof failure. */
    if (post->phase != WK_TIMER_UNLINKED || post->epoch != epoch ||
        post->task != task || post->parent != parent) return 0;
    post->phase = WK_TIMER_RELEASED;
    if (!wk_timer_queue_locked(epoch) ||
        !wk_timer_publish_locked(task, parent, post->reason, &post->pending)) return 0;

    post->phase = WK_TIMER_NOTIFY;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    wk_exec_unlock(wk_graph_key());
#if defined(WANG_PRIVATE_TIMER_HANDOFF_PROBE) && WANG_PRIVATE_TIMER_HANDOFF_PROBE
    wk_probe_timer_notify(epoch, task);
#endif
    /* Actual transfer or actual paired disposition, including any
     * recursive ready work. The service never impersonates a worker. */
    wk_drain_join_ready(&post->pending, wk_exec_submit_locked_v2);
    wk_exec_lock(wk_graph_key());
    if (post->phase != WK_TIMER_NOTIFY || post->epoch != epoch ||
        post->task != task || post->parent != parent || wk_batch_pending(&post->pending) ||
        !wk_timer_queue_locked(epoch) || !task->done || !task->body_finished ||
        task->parent || task->waiters || task->deadline_reason != (int)post->reason ||
        task->terminal_failed != (post->reason != FS_DEADLINE_NONE)) return 0;

    /* Sole timer debit. A ready worker now has its OWN custody; this is
     * not a permission to retire it, or evidence of physical service exit. */
    --fs_deadline_active;
    --fs_pending_workers;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (!parent) wk_root_timer_retired_locked_v2(task, epoch);
#endif
    post->task = 0;
    post->parent = 0;
    post->epoch = 0;
    post->reason = FS_DEADLINE_NONE;
    post->phase = WK_TIMER_EMPTY;
    wk_graph_note(wk_exec_wake_locked(wk_graph_key()));
    return 1;
}

/* The real adapter calls only after crossing the publication barrier.
 * No reentry or second generation: stop permanently leaves G, and an
 * authenticated new launch must join that thread before advancing epoch. */
static void wk_deadline_run(void) {
    wk_exec_lock(wk_graph_key());
    WkU64 epoch = wk_timer.epoch;
    for (;;) {
        if (!wk_timer_queue_locked(epoch) || wk_timer.claim.phase != WK_TIMER_EMPTY ||
            wk_batch_pending(&wk_timer.claim.pending)) break;
        if (!fs_deadlines) {
            /* Count and generation already rechecked. Detach before close;
             * failure is sticky in the adapter. No retry or slot reuse. */
            WkStatus stopped = wk_service_stop_locked();
            wk_timer.event = 0;
            wk_timer.state = WK_TIMER_LEFT;
            wk_timer.left_graph = 1;
            if (stopped.site != WK_SITE_OK || wk_service_event_locked())
                (void)wk_timer_hold_locked(stopped);
            wk_exec_unlock(wk_graph_key());
            return;
        }

        WangDeadline **link = &fs_deadlines;
        if (!wk_timer.wait_failed) {
            while (*link && !wk_cancel_requested_locked(((FsDeadline *)*link)->task))
                link = &(*link)->next;
        }
        WkU64 now = wk_clock_ms();
        if (!*link && fs_deadlines->due_ms <= now) link = &fs_deadlines;
        if (*link) {
            if (!wk_timer_retire_locked(epoch, link)) break;
            continue;
        }

        WkU64 remaining = fs_deadlines->due_ms - now;
        if (!remaining || remaining > FS_DEADLINE_MAX_DELAY) break;
        fs_handle event = wk_timer.event;
#if defined(WANG_PRIVATE_TIMER_PROBE)
        ++fs_deadline_test_waits;
#endif
        wk_exec_unlock(wk_graph_key());
        WkWait wait = wk_service_wait(event, (WkU32)remaining);
        wk_exec_lock(wk_graph_key());
        if (!wk_timer_current_locked(epoch) || wk_timer.event != event) break;
        if (wait.status.site != WK_SITE_OK ||
            (wait.tag != WK_WOKEN && wait.tag != WK_TIMEOUT)) {
            /* Not expiry. Reject new admission to this generation.
             * Only still-proved nodes may be claimed as unavailable. */
            (void)wk_timer_note_locked(wait.status);
            wk_timer.wait_failed = 1;
        }
    }

    /* No authority to close under uncertainty. Keep the exact queue,
     * original claim (including a post-terminal N suffix) and outstanding
     * physical slots. Recovery and process teardown are activation gates. */
    (void)wk_timer_hold_locked(wk_fs_contract());
    wk_timer.left_graph = 1; /* no further access, even to the original N post */
    wk_exec_unlock(wk_graph_key());
}
