/* Private Win64 timer reactor used only by the in-tree PE runtime. */
#include "deadline_queue.inc"

#define FS_DEADLINE_MAX_COUNT 256
#define FS_DEADLINE_MAX_DELAY 60000

/* Stable Wang int32 result codes shared with ir::DeadlineFailure. */
typedef enum FsDeadlineReason {
    FS_DEADLINE_NONE = 0,
    FS_DEADLINE_OUT_OF_RANGE = 1,
    FS_DEADLINE_CAPACITY = 2,
    FS_DEADLINE_UNAVAILABLE = 3
} FsDeadlineReason;

typedef struct FsDeadline {
    WangDeadline link; /* Must be first for intrusive list projection. */
    FsTaskRec *task;
} FsDeadline;
static WangDeadline *fs_deadlines;
static unsigned fs_deadline_active;

extern fs_dword GetThreadId(fs_handle thread);

typedef enum {
    FS_DEADLINE_RETIRE_OK = 0,
    FS_DEADLINE_RETIRE_IDENTITY,
    FS_DEADLINE_RETIRE_WAIT_TIMEOUT,
    FS_DEADLINE_RETIRE_WAIT_FAILED,
    FS_DEADLINE_RETIRE_EVENT_CLOSE,
    FS_DEADLINE_RETIRE_THREAD_CLOSE
} FsDeadlineRetireFault;

typedef struct {
    fs_handle event;  /* owned, inactive event; never signaled again */
    fs_handle thread; /* exclusive original handle, never reopened */
    fs_dword tid;     /* from CreateThread, not ownership on its own */
    fs_u64 epoch;     /* consumed on each real event allocation; no wrap */
    int claimed;
    FsDeadlineRetireFault fault;
    fs_dword os_error;
} FsDeadlineRetirement;

typedef struct {
    int signaled, event_closed, thread_closed;
    FsDeadlineRetireFault fault;
    fs_dword os_error;
} FsDeadlinePhysical;
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
static void fs_authored_expiry_timer_closed(const FsDeadlineRetirement *,
    const FsDeadlinePhysical *);
#endif

/* Protected by G. An active service holds only its thread here, with the
 * event in fs_deadline_signal. On quiescence the event moves here under G
 * before any lock release; no newer generation can start until reaped. */
static FsDeadlineRetirement fs_deadline_retirement;

static int fs_deadline_owner_empty(const FsDeadlineRetirement *owner) {
    return !owner->event && !owner->thread && !owner->claimed && !owner->fault;
}
static int fs_deadline_can_open(const FsDeadlineRetirement *owner) {
    return fs_deadline_owner_empty(owner) && owner->epoch != ~(fs_u64)0;
}
static int fs_deadline_can_claim(const FsDeadlineRetirement *owner) {
    return !owner->claimed && !owner->fault && owner->event && owner->epoch &&
        (!owner->thread || owner->tid);
}
static int fs_deadline_physically_empty_locked(void) {
    return !fs_deadline_signal && fs_deadline_owner_empty(&fs_deadline_retirement);
}

#if defined(WANG_PRIVATE_TIMER_PROBE)
static fs_u64 fs_deadline_test_waits;
static fs_u64 fs_deadline_test_signaled, fs_deadline_test_event_closes, fs_deadline_test_thread_closes;
#endif

/* Pure receipt application. Tests supply detached records and never pass
 * synthetic handles or fault results through a Win32 call. In production
 * the reaper holds G, and every true bit is a completed operation. */
static FsDeadlineReap fs_deadline_apply_retirement(FsDeadlineRetirement *owner,
    const FsDeadlineRetirement *claim, const FsDeadlinePhysical *fact) {
    if (!owner->claimed || !claim->claimed || owner->fault || claim->epoch != owner->epoch ||
        claim->thread != owner->thread || claim->tid != owner->tid ||
        claim->event != owner->event) return FS_DEADLINE_REAP_HELD;

    if ((fact->signaled && !claim->thread) ||
        (fact->event_closed && (!claim->event || (claim->thread && !fact->signaled))) ||
        (fact->thread_closed && (!claim->thread || !fact->signaled ||
                                 (claim->event && !fact->event_closed)))) {
        owner->fault = FS_DEADLINE_RETIRE_IDENTITY;
        return FS_DEADLINE_REAP_HELD;
    }
    if (fact->event_closed) owner->event = 0;
    if (fact->thread_closed) {
        owner->thread = 0;
        owner->tid = 0;
    }
    if (fact->fault || owner->event || owner->thread) {
        owner->fault = fact->fault ? fact->fault : FS_DEADLINE_RETIRE_IDENTITY;
        owner->os_error = fact->os_error;
        return FS_DEADLINE_REAP_HELD; /* claimed is sticky; no retry */
    }
    owner->claimed = 0;
    return FS_DEADLINE_REAP_CLEAR;
}

#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
static FsDeadlineReap fs_deadline_reap_mode(int poll) {
#else
static FsDeadlineReap fs_deadline_reap_idle(void) {
#endif
    fs_heap_enter();
    if (fs_deadline_retirement.fault) {
        fs_heap_leave();
        return FS_DEADLINE_REAP_HELD;
    }
    if (fs_deadline_signal || fs_deadline_retirement.claimed) {
        fs_heap_leave();
        return FS_DEADLINE_REAP_BUSY;
    }
    if (!fs_deadline_retirement.event && !fs_deadline_retirement.thread) {
        fs_heap_leave();
        return FS_DEADLINE_REAP_CLEAR;
    }
    if (!fs_deadline_can_claim(&fs_deadline_retirement)) {
        fs_deadline_retirement.fault = FS_DEADLINE_RETIRE_IDENTITY;
        fs_heap_leave();
        return FS_DEADLINE_REAP_HELD;
    }
    fs_deadline_retirement.claimed = 1;
    FsDeadlineRetirement claim = fs_deadline_retirement;
    fs_heap_leave();

    /* Only this claimant can touch the inactive pair. Wait and both closes
     * are outside G; in particular a real timeout cannot hold the graph. */
    FsDeadlinePhysical fact = {0};
    if (claim.thread) {
        fs_dword actual = GetThreadId(claim.thread);
        if (!actual || actual != claim.tid) {
            fact.fault = FS_DEADLINE_RETIRE_IDENTITY;
            if (!actual) fact.os_error = GetLastError();
        } else {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
            fs_dword waited = WaitForSingleObject(claim.thread, poll ? 0 : FS_DEADLINE_REAP_WAIT_MS);
            if (poll && waited == 0x102u) {
                /* A zero-time sample is not an integrity failure. Nothing
                 * closed: release only the exact matching claim, leaving its
                 * event, thread, TID and generation on the same owner. */
                fs_heap_enter();
                FsDeadlineRetirement *owner = &fs_deadline_retirement;
                int same = !fs_deadline_signal && owner->claimed && !owner->fault &&
                    owner->epoch == claim.epoch && owner->event == claim.event &&
                    owner->thread == claim.thread && owner->tid == claim.tid;
                if (same) owner->claimed = 0;
                else if (!owner->fault) owner->fault = FS_DEADLINE_RETIRE_IDENTITY;
                fs_heap_leave();
                return same ? FS_DEADLINE_REAP_BUSY : FS_DEADLINE_REAP_HELD;
            }
#else
            fs_dword waited = WaitForSingleObject(claim.thread, FS_DEADLINE_REAP_WAIT_MS);
#endif
            if (!waited) fact.signaled = 1;
            else if (waited == 0x102u) fact.fault = FS_DEADLINE_RETIRE_WAIT_TIMEOUT;
            else {
                fact.fault = FS_DEADLINE_RETIRE_WAIT_FAILED;
                if (waited == 0xffffffffu) fact.os_error = GetLastError();
            }
        }
    }
    if (!fact.fault) {
        if (CloseHandle(claim.event)) fact.event_closed = 1;
        else {
            fact.fault = FS_DEADLINE_RETIRE_EVENT_CLOSE;
            fact.os_error = GetLastError();
        }
    }
    if (!fact.fault && claim.thread) {
        if (CloseHandle(claim.thread)) fact.thread_closed = 1;
        else {
            fact.fault = FS_DEADLINE_RETIRE_THREAD_CLOSE;
            fact.os_error = GetLastError();
        }
    }

    fs_heap_enter();
    FsDeadlineReap result = fs_deadline_apply_retirement(&fs_deadline_retirement, &claim, &fact);
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
    if (result == FS_DEADLINE_REAP_CLEAR) fs_authored_expiry_timer_closed(&claim, &fact);
#endif
#if defined(WANG_PRIVATE_TIMER_PROBE)
    if (result == FS_DEADLINE_REAP_CLEAR) {
        fs_deadline_test_signaled += fact.signaled != 0;
        fs_deadline_test_event_closes += fact.event_closed != 0;
        fs_deadline_test_thread_closes += fact.thread_closed != 0;
    }
#endif
    fs_heap_leave();
    return result;
}

#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
/* All ordinary call sites retain the established owned-wait policy. The
 * production authored root alone performs nonblocking retirement polls. */
static FsDeadlineReap fs_deadline_reap_idle(void) { return fs_deadline_reap_mode(0); }
static FsDeadlineReap fs_deadline_reap_authored_poll(void) { return fs_deadline_reap_mode(1); }
#endif

static void fs_deadline_retire(WangDeadline *node, int failed) {
    FsDeadline *deadline = (FsDeadline *)node;
    FsTaskRec *task = deadline->task;
    wang_rt_free(deadline);
    FsResume *ready = 0;
    fs_heap_enter();
    task->body_failed |= failed;
    if (failed) task->deadline_reason = FS_DEADLINE_UNAVAILABLE;
    fs_task_finish(task, &ready);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    fs_heap_enter();
    --fs_deadline_active;
    --fs_pending_workers;
    fs_heap_leave();
}

static fs_dword fs_deadline_run(fs_ptr raw) {
    int failed = 0;
    (void)raw;
    for (;;) {
        fs_heap_enter();
#if defined(WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE)
        if (!failed && fs_typed_probe_holds_timer_locked()) {
            /* Gate only the real reactor, never a resume worker. An expired
             * gate is a probe failure, not a fabricated timer delivery. */
            fs_handle event = fs_deadline_signal;
            fs_heap_leave();
            failed = WaitForSingleObject(event, 5000u) != 0;
            continue;
        }
#endif
        WangDeadline **link = &fs_deadlines;
        if (!failed) {
            while (*link != 0 && !fs_task_cancel_requested(((FsDeadline *)*link)->task)) {
                link = &(*link)->next;
            }
        }
        WangDeadline *claimed = wang_deadline_unlink(link);
        fs_u64 now = GetTickCount64();
        if (claimed == 0) claimed = wang_deadline_pop_due(&fs_deadlines, now);
        if (claimed != 0) {
            fs_heap_leave();
            fs_deadline_retire(claimed, failed);
            continue;
        }
        if (fs_deadlines == 0) {
            /* Logical idle, not physical exit. Stop all producers from
             * using this event before a separate claimant waits/closes. */
            if (fs_deadline_signal) {
                fs_deadline_retirement.event = fs_deadline_signal;
                fs_deadline_signal = 0;
            }
            fs_heap_leave();
            return 0;
        }
        fs_handle event = fs_deadline_signal;
        fs_dword remaining = (fs_dword)(fs_deadlines->due_ms - now);
#if defined(WANG_PRIVATE_TIMER_PROBE)
        ++fs_deadline_test_waits;
#endif
        fs_heap_leave();
        /* Auto-reset signal records an insertion/cancel even in the gap
         * before the WAIT call. A newly earlier deadline never polls. */
        failed = WaitForSingleObject(event, remaining) == 0xffffffffu;
    }
}

static fs_i64 fs_deadline_schedule(fs_i64 delay) {
    FsDeadlineReason reason = delay < 0 || delay > FS_DEADLINE_MAX_DELAY
        ? FS_DEADLINE_OUT_OF_RANGE : FS_DEADLINE_NONE;
    FsTaskRec *task = (FsTaskRec *)wang_rt_alloc(sizeof(FsTaskRec));
    if (task == 0) return 0;
    FsDeadline *deadline = 0;
    if (reason == FS_DEADLINE_NONE) {
        deadline = (FsDeadline *)wang_rt_alloc(sizeof(FsDeadline));
        if (deadline == 0) reason = FS_DEADLINE_UNAVAILABLE;
    }
    wang_memset(task, 0, sizeof(*task));
    int first = 1, rollback_event = 0;
    fs_u64 began = GetTickCount64();
    for (;;) {
        fs_heap_enter();
        /* A timer can be the very first Task and captured by a resume. */
        if (first && fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
        first = 0;
        if (reason == FS_DEADLINE_NONE && fs_deadline_active >= FS_DEADLINE_MAX_COUNT)
            reason = FS_DEADLINE_CAPACITY;
        if (reason == FS_DEADLINE_NONE && fs_task_tls == 0xffffffffu)
            reason = FS_DEADLINE_UNAVAILABLE;
        if (reason != FS_DEADLINE_NONE || fs_deadline_signal) break;
        if (fs_deadline_retirement.fault) {
            reason = FS_DEADLINE_UNAVAILABLE;
            break;
        }
        if (fs_deadline_retirement.event || fs_deadline_retirement.thread ||
            fs_deadline_retirement.claimed) {
            /* This task has no registry/scope/pending ticket yet. A second
             * caller observing the sole reaper may wait only outside G. */
            fs_heap_leave();
            FsDeadlineReap reaped = fs_deadline_reap_idle();
            if (reaped == FS_DEADLINE_REAP_HELD ||
                (reaped == FS_DEADLINE_REAP_BUSY &&
                 GetTickCount64() - began >= 2u * FS_DEADLINE_REAP_WAIT_MS)) {
                reason = FS_DEADLINE_UNAVAILABLE;
            } else if (reaped == FS_DEADLINE_REAP_BUSY) {
                Sleep(1);
            }
            continue;
        }
        if (!fs_deadline_can_open(&fs_deadline_retirement)) {
            reason = FS_DEADLINE_UNAVAILABLE;
            break;
        }
        fs_handle event = CreateEventA(0, 0, 0, 0);
        if (!event) {
            reason = FS_DEADLINE_UNAVAILABLE;
            break;
        }
        ++fs_deadline_retirement.epoch;
        fs_deadline_retirement.tid = 0;
        fs_deadline_retirement.thread = CreateThread(0, 0, (fs_ptr)fs_deadline_run, 0, 0,
                                                     &fs_deadline_retirement.tid);
        if (!fs_deadline_retirement.thread || !fs_deadline_retirement.tid) {
            if (!fs_deadline_retirement.thread) fs_deadline_retirement.tid = 0;
            /* No deadline was admitted. Preserve even a real thread with
             * unproved identity, and let the same path own event rollback. */
            fs_deadline_retirement.event = event;
            rollback_event = 1;
            reason = FS_DEADLINE_UNAVAILABLE;
        } else {
            fs_deadline_signal = event;
        }
        break; /* still under G: publish exactly this task, or its failure */
    }
    FsTaskRec *parent = fs_cur_task();
    if (parent != 0 && !parent->detached) {
        task->parent = parent;
        ++parent->children;
    }
#if defined(WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE)
    if (!fs_typed_probe_attach_locked(parent, task))
#endif
    {
        task->registry_next = fs_task_registry;
        fs_task_registry = task;
    }
    if (reason != FS_DEADLINE_NONE) {
        /* A proper failed Task, with no queued deadline or started worker.
         * Its own reason is stable; the scope only aggregates failure. */
        task->deadline_reason = reason;
        task->body_failed = 1;
        FsResume *ready = 0;
        fs_task_finish(task, &ready);
        fs_heap_leave();
        wang_rt_free(deadline);
        fs_dispatch_resumes(ready);
        if (rollback_event) (void)fs_deadline_reap_idle();
        return (fs_i64)(fs_size_t)task;
    }
    fs_u64 now = GetTickCount64();
    fs_u64 max = ~(fs_u64)0;
    deadline->task = task;
    deadline->link.due_ms = now > max - (fs_u64)delay ? max : now + (fs_u64)delay;
    ++fs_deadline_active;
    ++fs_pending_workers;
    int changed = wang_deadline_push(&fs_deadlines, &deadline->link);
    /* Inherited cancellation may already have notified the previous queue
     * state; even a newly cancelled tail must now wake the reactor. */
    if (changed || fs_task_cancel_requested(task)) SetEvent(fs_deadline_signal);
    fs_heap_leave();
    return (fs_i64)(fs_size_t)task;
}
