/* Inactive direct FS fixture, AFTER task_wk1_deadline.inc. Each entry
 * requires its own fresh supervised process, an authentic synchronous
 * CLAIMED FS v2 parent, and an independent outer hard deadline. No mock
 * source, invented first target, raw thread or unproved root launch.
 * The outer harness must treat every false result/time limit as failure.
 * The held case is a non-recovering observation, NEVER a passing drain.
 * The future runner also checks the parent's terminal in healthy runs.
 */
#if !defined(WANG_FREESTANDING) || !defined(WANG_PRIVATE_TIMER_PROBE) || \
    !defined(WANG_PRIVATE_TIMER_HANDOFF_PROBE) || !WANG_PRIVATE_TIMER_HANDOFF_PROBE
#error "Private FS timer probe translation unit only"
#endif

static struct {
    WkTask *parent, *slow, *waiter;
    WkU64 epoch;
    fs_handle seen, proceed; /* fixture-owned, never service handles */
    int armed, diagnostic, notification, signalled, departed, fault;
    int visits, releases;
} wk_timer_probe;

/* Executed only by the real service, OUTSIDE G. Take a synchronized
 * observation of its still-exclusive post, never an F alias past return.
 * The fixed wait can neither acknowledge N nor change the kernel result. */
static void wk_probe_timer_notify(WkU64 epoch, WkTask *task) {
    wk_exec_lock(wk_graph_key());
    if (!wk_timer_probe.armed) {
        wk_exec_unlock(wk_graph_key());
        return;
    }
    WkTimerPost *post = &wk_timer.claim;
    WkFrame *ready = post->pending.ready;
    int match = ++wk_timer_probe.notification == 1 && wk_timer_current_locked(epoch) &&
        epoch == wk_timer_probe.epoch && task == wk_timer_probe.slow && task->done &&
        task->terminal_cancelled && !task->terminal_failed && !task->parent &&
        post->epoch == epoch && post->phase == WK_TIMER_NOTIFY && post->task == task &&
        post->parent == wk_timer_probe.parent && post->reason == FS_DEADLINE_NONE &&
        ready && ready->task == wk_timer_probe.waiter && !ready->next &&
        !ready->target_link && !ready->dormant_link && ready->admitted &&
        ready->delivery == FS_RESUME_CANCELLED && !post->pending.discard &&
        post->pending.debt.phase == WK_DEBT_NONE && fs_deadline_active == 1 &&
        fs_pending_workers == 3 && fs_live_resume == 2 && !fs_deadlines &&
        wk_timer_probe.parent->children == 1 && wk_timer_probe.parent->child_cancelled;
    fs_handle seen = wk_timer_probe.seen, proceed = wk_timer_probe.proceed;
    wk_exec_unlock(wk_graph_key());

    int notified = match && seen && proceed && SetEvent(seen);
    int passed = notified && WaitForSingleObject(proceed, 2000u) == 0;
    wk_exec_lock(wk_graph_key());
    wk_timer_probe.signalled = notified;
    wk_timer_probe.departed = 1;
    if (!passed || !wk_timer_current_locked(epoch)) wk_timer_probe.fault = 1;
    wk_exec_unlock(wk_graph_key());
}

/* Normal: target Cancelled, waiter sees a real false, relinquishes R,
 * then releases once and completes. Diagnostic: the caller cancels the
 * waiter while its delivery is actually detached and before dispatch.
 * Its real release-only callback returns a nonzero diagnostic. No body,
 * no fake close, no synthetic phase, no free or retry on that path. */
static WkI64 wk_probe_timer_waiter(void *raw, WkI64 pc, WkI64 delivery) {
    WkTask *current = 0;
    WkStatus tls = wk_exec_current(&current);
    wk_exec_lock(wk_graph_key());
    WkTask *waiter = wk_timer_probe.waiter;
    WkTask *target = wk_timer_probe.slow;
    int diagnostic = wk_timer_probe.diagnostic;
    int ok = tls.site == WK_SITE_OK && pc == 1 && raw && waiter && target &&
        ((const WkI64 *)raw)[0] == (WkI64)(WkU64)target && target->done &&
        target->terminal_cancelled && !target->terminal_failed &&
        waiter->parent == wk_timer_probe.parent && !waiter->done &&
        !waiter->body_finished && wk_timer_probe.departed && !wk_timer_probe.fault;
    if (delivery == 2) {
        ++wk_timer_probe.releases;
        ok = ok && !current && !waiter->thread && waiter->requested == diagnostic &&
            wk_timer_probe.releases == 1 && wk_timer_probe.visits == !diagnostic;
    } else {
        ++wk_timer_probe.visits;
        ok = ok && !diagnostic && !delivery && current == waiter &&
            waiter->thread && !waiter->requested && wk_timer_probe.visits == 1;
    }
    if (!ok) wk_timer_probe.fault = 1;
    wk_exec_unlock(wk_graph_key());
    return delivery == 2 && diagnostic ? 1 : 0;
}

static WkTask *wk_probe_timer_origin(const WkFsJoinSourceV2 *source) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK || !current) return 0;
    wk_exec_lock(wk_graph_key());
    int fresh = wk_fs_join_source_locked_v2(source, current) &&
        !current->requested && !current->children && !current->child_cancelled &&
        !current->child_failed && fs_live_resume == 1 && fs_pending_workers == 1 &&
        wk_fs_outstanding_v2 == 1 && !wk_fs_quarantine_v2 &&
        wk_timer.state == WK_TIMER_IDLE && !wk_timer.epoch && !fs_deadline_test_waits &&
        !fs_deadlines && !fs_deadline_active && !fs_deadline_signal && !fs_deadline_thread;
    wk_exec_unlock(wk_graph_key());
    return fresh ? current : 0;
}

/* Fresh process, no admission or OS gate for either range rejection.
 * Both failures are durable and linked. Expect Failed on this parent. */
static int wk_probe_timer_rejected(const WkFsJoinSourceV2 *source) {
    WkTask *parent = wk_probe_timer_origin(source);
    if (!parent) return 0;
    WkFsTimerV2 missing = wk_fs_after_ms_v2(0, 0);
    if (missing.task || missing.admission != WK_CALLER_OWNS ||
        missing.status.site == WK_SITE_OK) return 0;
    WkFsTimerV2 low = wk_fs_after_ms_v2(source, -1);
    WkFsTimerV2 high = wk_fs_after_ms_v2(source, 60001);
    wk_exec_lock(wk_graph_key());
    int ok = low.admission == WK_TAKEN_REJECTED && high.admission == WK_TAKEN_REJECTED &&
        !low.epoch && !high.epoch && !low.held && !high.held &&
        low.status.site == WK_SITE_OK && high.status.site == WK_SITE_OK &&
        low.task && high.task && low.task != high.task && low.task->done && high.task->done &&
        low.task->terminal_failed && high.task->terminal_failed &&
        low.task->deadline_reason == FS_DEADLINE_OUT_OF_RANGE &&
        high.task->deadline_reason == FS_DEADLINE_OUT_OF_RANGE &&
        !low.task->parent && !high.task->parent && parent->child_failed && !parent->children &&
        !fs_deadline_active && !fs_deadlines && fs_pending_workers == 1 &&
        wk_timer.state == WK_TIMER_IDLE && !wk_timer.epoch && !wk_timer.rejected &&
        !wk_batch_pending(&wk_timer.rejection);
    wk_exec_unlock(wk_graph_key());
    return ok;
}

typedef enum {
    WK_PROBE_PARK, WK_PROBE_PREEMPT, WK_PROBE_DONE, WK_PROBE_HELD
} WkTimerObservation;

/* Observe real states, not elapsed time. One budget per observation.
 * Pending is exclusive to the service until HELD/LEFT is published. */
static int wk_probe_timer_observe(WkTimerObservation phase, WkTask *subject) {
    WkU64 start = wk_clock_ms();
    wk_exec_lock(wk_graph_key());
    int ok = 0;
    while (wk_clock_ms() - start < 2000u && !wk_timer_probe.fault) {
        if (phase == WK_PROBE_PARK || phase == WK_PROBE_PREEMPT) {
            ok = wk_timer_current_locked(wk_timer_probe.epoch) && fs_deadline_test_waits &&
                wk_timer.claim.phase == WK_TIMER_EMPTY && fs_deadline_active == 1 &&
                fs_pending_workers == 2 && fs_live_resume == 1 && fs_deadlines &&
                ((FsDeadline *)fs_deadlines)->task == wk_timer_probe.slow &&
                !wk_timer_probe.slow->done && !wk_timer_probe.slow->requested &&
                wk_timer_probe.parent->children == 1 &&
                (phase == WK_PROBE_PARK || (subject && subject->done &&
                 !subject->terminal_cancelled && !subject->terminal_failed && !subject->parent));
        } else if (phase == WK_PROBE_DONE) {
            ok = wk_timer.state == WK_TIMER_LEFT && wk_timer.thread &&
                !wk_timer.event && !fs_deadline_active && !fs_deadlines &&
                wk_timer.claim.phase == WK_TIMER_EMPTY && !wk_batch_pending(&wk_timer.claim.pending) &&
                !wk_fs_quarantine_v2 && wk_fs_outstanding_v2 == 1 &&
                fs_live_resume == 1 && fs_pending_workers == 1 &&
                !wk_timer_probe.parent->children && subject && subject->done &&
                !subject->parent && !subject->terminal_failed && !subject->terminal_cancelled;
        } else {
            /* Expected retained fault only; never let a wait timeout pass. */
            if (wk_timer.state == WK_TIMER_HELD && wk_timer.left_graph) {
                const WkTimerPost *post = &wk_timer.claim;
                const WkJoinDebt *debt = &post->pending.debt;
                ok = wk_timer.first.site == WK_SITE_CONTRACT && !wk_timer.wait_failed &&
                    post->phase == WK_TIMER_NOTIFY && post->epoch == wk_timer_probe.epoch &&
                    post->task == wk_timer_probe.slow && post->task->done &&
                    post->task->terminal_cancelled && post->parent == wk_timer_probe.parent &&
                    !post->pending.ready && !post->pending.discard &&
                    debt->phase == WK_DEBT_IN_RELEASE && debt->admission == WK_TICKET_ADMITTED &&
                    subject && debt->source.frame && debt->source.frame->task == subject &&
                    subject->requested && !subject->thread && !subject->done &&
                    !subject->body_finished && subject->parent == wk_timer_probe.parent &&
                    subject->parent->children == 1 && !wk_fs_quarantine_v2 &&
                    wk_fs_outstanding_v2 == 1 && fs_pending_workers == 3 &&
                    fs_live_resume == 2 && fs_deadline_active == 1 && !fs_deadlines;
                break;
            }
        }
        if (ok || (wk_timer.state == WK_TIMER_HELD && phase != WK_PROBE_HELD)) break;
        if (wk_exec_wait_locked(wk_graph_key(), 1).status.site != WK_SITE_OK) break;
    }
    wk_exec_unlock(wk_graph_key());
    return ok;
}

/* No locks during waits. A missing signal, stale generation, late go,
 * failed close or either timeout is always a test failure. The fixture
 * owns its two handles through BOTH waits. Never close a handle while
 * the service might still borrow it. The bounded outer process retains
 * them on an incomplete handshake; the service owns different handles. */
static int wk_probe_timer_handshake(const WkFsJoinSourceV2 *source, int diagnostic) {
    fs_handle seen = CreateEventA(0, 0, 0, 0);
    if (!seen) return 0;
    fs_handle proceed = CreateEventA(0, 0, 0, 0);
    if (!proceed) {
        (void)CloseHandle(seen);
        return 0;
    }
    wk_exec_lock(wk_graph_key());
    wk_timer_probe.seen = seen;
    wk_timer_probe.proceed = proceed;
    wk_timer_probe.diagnostic = diagnostic;
    wk_timer_probe.armed = 1;
    wk_exec_unlock(wk_graph_key());

    WkCancellation cancel = wk_fs_cancel_v2(source, wk_timer_probe.slow, 0);
    int ok = cancel.request == WK_REQUEST_APPLIED && !cancel.held &&
        cancel.status.site == WK_SITE_OK && WaitForSingleObject(seen, 2000u) == 0;
    if (ok && diagnostic) {
        WkCancellation late = wk_fs_cancel_v2(source, wk_timer_probe.waiter, 0);
        ok = late.request == WK_REQUEST_APPLIED && !late.held && late.status.site == WK_SITE_OK;
    }
    if (!SetEvent(proceed) || !ok) return 0;
    if (!wk_probe_timer_observe(diagnostic ? WK_PROBE_HELD : WK_PROBE_DONE,
                                wk_timer_probe.waiter)) return 0;
    wk_exec_lock(wk_graph_key());
    int departed = wk_timer_probe.departed;
    ok = departed && wk_timer_probe.signalled && wk_timer_probe.notification == 1 &&
        !wk_timer_probe.fault && wk_timer_probe.visits == !diagnostic &&
        wk_timer_probe.releases == 1 && wk_timer_probe.parent->child_cancelled &&
        !wk_timer_probe.parent->child_failed && !wk_timer_probe.parent->requested;
    if (departed) {
        wk_timer_probe.armed = 0;
        wk_timer_probe.seen = 0;
        wk_timer_probe.proceed = 0;
    }
    wk_exec_unlock(wk_graph_key());
    if (!departed) return 0;
    if (!CloseHandle(proceed)) ok = 0;
    if (!CloseHandle(seen)) ok = 0;
    return ok;
}

static int wk_probe_timer_reap(const WkFsJoinSourceV2 *source, WkU64 epoch) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK) return 0;
    wk_exec_lock(wk_graph_key());
    int ok = wk_fs_join_source_locked_v2(source, current) &&
        wk_timer.state == WK_TIMER_LEFT && epoch == wk_timer.epoch &&
        wk_timer_reap_locked().site == WK_SITE_OK && wk_timer.state == WK_TIMER_IDLE &&
        !fs_deadline_thread && !fs_deadline_signal && !wk_timer.thread && !wk_timer.event;
    wk_exec_unlock(wk_graph_key());
    return ok;
}

/* Fresh process per case. A real 60s timer stays queued only until the
 * earlier zero deadline and the owner's explicit cancellation. Never
 * wait out that timer. Healthy: verify next generation, then expect
 * aggregate Cancelled on the parent. Diagnostic: observe held custody
 * without even asking to close the live service slots. */
static int wk_probe_timer_handoff(const WkFsJoinSourceV2 *source, int diagnostic) {
    WkTask *parent = wk_probe_timer_origin(source);
    if (!parent || (diagnostic != 0 && diagnostic != 1)) return 0;
    WkFsTimerV2 slow = wk_fs_after_ms_v2(source, 60000);
    if (!slow.task || slow.admission != WK_TICKET_ADMITTED || slow.held ||
        slow.status.site != WK_SITE_OK || !slow.epoch) return 0;
    wk_exec_lock(wk_graph_key());
    wk_timer_probe.parent = parent;
    wk_timer_probe.slow = slow.task;
    wk_timer_probe.epoch = slow.epoch;
    wk_exec_unlock(wk_graph_key());
    if (!wk_probe_timer_observe(WK_PROBE_PARK, 0)) return 0;

    WkFsTimerV2 first = wk_fs_after_ms_v2(source, 0);
    if (!first.task || first.task == slow.task || first.admission != WK_TICKET_ADMITTED ||
        first.status.site != WK_SITE_OK || first.held || first.epoch != slow.epoch ||
        !wk_probe_timer_observe(WK_PROBE_PREEMPT, first.task)) return 0;
    WkI64 captures[4] = {(WkI64)(WkU64)slow.task, 0, 0, 0};
    WkFsJoinV2 join = wk_fs_register_join_v2(source, wk_probe_timer_waiter,
                                             1, 0x10000ull, 0, captures);
    if (!join.task || join.admission != WK_TICKET_ADMITTED || join.held ||
        join.status.site != WK_SITE_OK) return 0;
    wk_exec_lock(wk_graph_key());
    wk_timer_probe.waiter = join.task;
    int parked = slow.task->waiters && slow.task->waiters->task == join.task &&
        wk_terminal_target_locked(slow.task->waiters) == slow.task &&
        join.task->parent == parent && parent->children == 2 &&
        fs_pending_workers == 3 && fs_live_resume == 2;
    wk_exec_unlock(wk_graph_key());
    if (!parked || !wk_probe_timer_handshake(source, diagnostic)) return 0;
    if (diagnostic) {
        WkFsTimerV2 sealed = wk_fs_after_ms_v2(source, 0);
        return sealed.admission == WK_CALLER_OWNS && !sealed.task &&
            sealed.status.site != WK_SITE_OK && wk_probe_timer_observe(WK_PROBE_HELD, join.task);
    }
    if (!wk_probe_timer_reap(source, slow.epoch)) return 0;
    WkFsTimerV2 next = wk_fs_after_ms_v2(source, 0);
    return next.admission == WK_TICKET_ADMITTED && next.task &&
        next.status.site == WK_SITE_OK && !next.held && next.epoch == slow.epoch + 1 &&
        wk_probe_timer_observe(WK_PROBE_DONE, next.task) &&
        wk_probe_timer_reap(source, next.epoch);
}

/* Separate fresh process. A real worker creates the timer by
 * wk_fs_after_ms_v2(source, 60000), posts the two durable task handles
 * and epoch through a synchronized fixture handoff, then actually returns
 * Stop. A DIFFERENT genuine worker (the only other physical dispatch)
 * runs this observation. Never borrow the original worker's source.
 * Exercise threadless parent publication, not just a running parent. */
static int wk_probe_timer_deferred(const WkFsJoinSourceV2 *other, WkTask *parent,
                                    WkFsTimerV2 timer) {
    WkTask *observer = 0;
    if (!parent || !timer.task || timer.admission != WK_TICKET_ADMITTED ||
        !timer.epoch || timer.status.site != WK_SITE_OK || timer.held ||
        wk_exec_current(&observer).site != WK_SITE_OK || !observer ||
        observer == parent || observer == timer.task) return 0;

    int parked = 0;
    WkU64 start = wk_clock_ms();
    wk_exec_lock(wk_graph_key());
    while (wk_clock_ms() - start < 2000u && wk_timer_current_locked(timer.epoch)) {
        parked = wk_fs_join_source_locked_v2(other, observer) &&
            wk_find_task_locked((WkI64)(WkU64)parent) == parent &&
            wk_find_task_locked((WkI64)(WkU64)timer.task) == timer.task &&
            timer.task->parent == parent && !timer.task->done && !timer.task->requested &&
            parent->body_finished && !parent->done && !parent->thread &&
            parent->children == 1 &&
            !parent->body_failed && !parent->child_failed && !parent->child_cancelled &&
            !parent->requested && !parent->waiters && !timer.task->waiters &&
            fs_deadline_active == 1 && fs_pending_workers == 2 &&
            fs_live_resume == 1 && wk_fs_outstanding_v2 == 1 && !wk_fs_quarantine_v2;
        if (parked || wk_exec_wait_locked(wk_graph_key(), 1).status.site != WK_SITE_OK) break;
    }
    wk_exec_unlock(wk_graph_key());
    if (!parked) return 0;
    WkCancellation cancel = wk_fs_cancel_v2(other, timer.task, 0);
    if (cancel.request != WK_REQUEST_APPLIED || cancel.held ||
        cancel.status.site != WK_SITE_OK) return 0;

    int done = 0;
    wk_exec_lock(wk_graph_key());
    while (wk_clock_ms() - start < 3000u && wk_timer.state != WK_TIMER_HELD) {
        done = wk_timer.state == WK_TIMER_LEFT && !fs_deadline_active && !fs_deadlines &&
            timer.task->done && timer.task->terminal_cancelled &&
            !timer.task->terminal_failed && !timer.task->parent &&
            parent->done && !parent->children && parent->child_cancelled &&
            parent->terminal_cancelled && !parent->terminal_failed && !parent->parent &&
            !parent->requested && !observer->requested && !observer->done &&
            !observer->body_finished && fs_pending_workers == 1 && fs_live_resume == 1;
        if (done || wk_exec_wait_locked(wk_graph_key(), 1).status.site != WK_SITE_OK) break;
    }
    wk_exec_unlock(wk_graph_key());
    return done && wk_probe_timer_reap(other, timer.epoch);
}
