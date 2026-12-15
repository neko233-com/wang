/* Inactive WK1 Hosted x64 physical owner. Requires task_exec_pool_win64,
 * task_wk1_graph and task_wk1_ready in a single reviewed TU. This is not
 * the selector, a second FIFO, an activation, or a public shutdown route.
 *
 * One process-lifetime owner, one CV-blocked non-Wang supervisor, at most
 * 1024 joinable CRT consumers. Never reset addresses, transfer authority
 * through a user handle, or detach a thread. Only the authenticated host
 * may start and eventually seal/join; no TLS value authenticates a host.
 *
 * Required future wiring, NOT performed by this include:
 *  - Hand off only ordinary captured Join; ALL producers use the supply
 *    and submit pair below, including rearm. No raw job enters this FIFO.
 *  - The receiver still requires a reviewed wk_run and physical turn.
 *    Dequeued work is NEVER reclaimed here, even on a worker fault.
 *  - The host closes external producers and drains the actual graph.
 *    Never release this TU or announce Quiet on incomplete return/join.
 */
#if defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 lifecycle requires the Hosted Win64 x64 MSVC adapter"
#endif
#include <process.h>

enum { WK_LIFE_LOW = 32, WK_LIFE_MAX = 1024 };

typedef struct {
    HANDLE handle;      /* reserved storage before start, retained until true join */
    WkStatus outcome;
    int finished;       /* wrapper epilogue; NOT thread exit */
    int joined;         /* WAIT_OBJECT_0 */
    int closed;         /* successful CloseHandle following that wait */
    WkStatus uncertain; /* wait/close failure: never try that handle again */
} WkLifeSlot;

/* Q protects this ledger and the original wk_pool. The controller serializes
 * start and shutdown. No separate lock and no condition wait on the FIFO's
 * notification: a wake intended for its consumer must reach that consumer.
 * After the launch set is sealed, the controller alone owns the physical
 * handle/join fields. No thread creation, joins or generated code under G/Q.
 * Condition waits atomically release Q; no G held on that path. */
static struct {
    CONDITION_VARIABLE changed; /* zero == CONDITION_VARIABLE_INIT */
    CONDITION_VARIABLE alarm;   /* supervisor only */
    volatile LONG retire;       /* the original wk_pool_serve handshake */
    WkLifeSlot supervisor;
    /* Sole watcher, after sealing Q and until a verified physical join.
     * No stack-only orphan owner. On refusal keep both the exact unstarted
     * suffix and any in-progress terminal transfer; never retry either. */
    WkQueueNode *unstarted;
    WkBatch disposition;
    WkLifeSlot slots[WK_LIFE_MAX];
    unsigned count;
    int started, listening, open, launching, sealed, stop;
    WkStatus failure;
} wk_life;

static void wk_life_trip_locked(WkStatus status) {
    if (status.site == WK_SITE_OK) status = wk_pool_error(WK_SITE_CONTRACT);
    wk_exec_note(status);
    wk_life.failure = wk_first_status(wk_life.failure, status);
    wk_life.open = 0;
    if (!wk_pool.closed) {
        /* Prevent acceptance EVEN in the gap before an in-flight submitter
         * rechecks Q. Already dequeued turns remain their worker's duty. */
        wk_pool.unsettled = 1;
        InterlockedExchange(&wk_life.retire, -1);
    }
    WakeAllConditionVariable(&wk_pool_q.changed);
    WakeAllConditionVariable(&wk_life.changed);
    WakeConditionVariable(&wk_life.alarm);
}

/* All caller budgets are absolute GetTickCount64 values. Registration
 * itself has no notification in the frozen receiver; make a bounded
 * observation of REAL workers and unreserved waiters under Q. An expired
 * budget is never a worker acknowledgement. */
static WkStatus wk_life_recheck_locked(WkU64 until) {
    if (GetTickCount64() >= until) return wk_pool_error(WK_SITE_WAIT);
    if (!SleepConditionVariableSRW(&wk_life.changed, &wk_pool_q.lock, 1, 0)) {
        DWORD code = GetLastError();
        if (code != ERROR_TIMEOUT) return wk_fault(WK_SITE_WAIT, WK_WIN32, code, 1);
    }
    return wk_ok();
}

/* A real worker calls this only AFTER the frozen consumer returned and
 * dropped Q. No handling of a release on a possibly contaminated thread.
 * R7 ID assignment/reuse is exclusively inside wk_pool_serve. */
static unsigned __stdcall wk_life_worker(void *raw) {
    WkLifeSlot *slot = (WkLifeSlot *)raw;
    WkStatus status = wk_pool_serve(&wk_life.retire);
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (status.site == WK_SITE_OK && !wk_pool.closed)
        status = wk_pool_error(WK_SITE_CONTRACT);
    slot->outcome = status;
    slot->finished = 1;
    if (status.site != WK_SITE_OK) wk_life_trip_locked(status);
    WakeAllConditionVariable(&wk_life.changed);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status.site != WK_SITE_OK;
}

/* Admission to this lifecycle is narrower than the bare pool adapter.
 * G held; storage, target, delivery and checked role are guaranteed by
 * the original graph handoff, not inferred from a launcher name. */
static int wk_life_captured_locked(WkWork work) {
    if (work.kind != WK_RESUME || !wk_pool_ready_locked(work)) return 0;
    WkTask *task = work.task;
    WkFrame *frame = work.frame;
    return frame->entry && !task->detached && !task->done && !task->body_finished &&
        wk_find_task_locked((WkI64)(WkU64)task) == task &&
        wk_resume_plan(frame->sites, frame->targets, frame->edges, frame->slots) == WK_CAPTURED_PLAN &&
        wk_join_input(WK_CAPTURED_PLAN, frame->sites, frame->pc, frame->delivery) != WK_REFUSE;
}

/* The last wait-fault can strand already accepted FIFO entries. A trusted
 * non-worker, registered BEFORE the first consumer starts, is the only
 * fallback recipient. On any pool integrity fault seal Q first. Race real
 * dequeues under G -> Q, exclusively claim whatever is STILL queued,
 * and leave active leases to their original receivers. Never enter G
 * while holding Q. No new queue, replay, mock dispatch or body. */
static void wk_flush_join_v1(WkBatch *batch);
static WkStatus wk_life_take_unstarted(void) {
    WkBatch *batch = &wk_life.disposition;
    WkStatus status = wk_ok();
    wk_exec_lock(wk_graph_key());
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_life.unstarted || wk_batch_pending(batch) ||
        wk_life.failure.site == WK_SITE_OK || wk_life.open ||
        (!wk_pool.unsettled && !wk_pool.closed) ||
        wk_pool.queued > WANG_MAX_RESUMABLE_TASKS) {
        status = wk_pool_error(WK_SITE_CONTRACT);
    } else {
        WkQueueNode *at = wk_pool.head, *last = NULL;
        unsigned n = 0;
        while (at && n < wk_pool.queued && wk_life_captured_locked(at->work)) {
            last = at;
            at = at->next;
            ++n;
        }
        if (at || n != wk_pool.queued || last != wk_pool.tail) {
            /* Corruption or unsupported producer: do not guess ownership. */
            status = wk_pool_error(WK_SITE_CONTRACT);
        } else {
            wk_life.unstarted = wk_pool.head;
            wk_pool.head = wk_pool.tail = NULL;
            wk_pool.queued = 0;
            WakeAllConditionVariable(&wk_pool_q.changed);
        }
    }
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    wk_exec_unlock(wk_graph_key());

    if (status.site != WK_SITE_OK) return status;
    while (wk_life.unstarted) {
        WkQueueNode *node = wk_life.unstarted;
        WkFrame *frame = node->work.frame;
        wk_life.unstarted = node->next;
        wk_exec_free(node);
        /* Accepted but never dequeued. No physical R to manufacture.
         * Both locks are dropped and the original remainder is durable. */
        if (wk_dispose_join(frame, WK_TICKET_ADMITTED, 1, batch) == WK_TERM_UNRESOLVED)
            return wk_pool_error(WK_SITE_CONTRACT);
    }
    wk_flush_join_v1(batch); /* sealed supply rejects any cascaded ready */
    if (wk_batch_pending(batch)) status = wk_pool_error(WK_SITE_CONTRACT);
    return status;
}

static unsigned __stdcall wk_life_watch(void *unused) {
    (void)unused;
    WkTask *current = NULL;
    WkStatus status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK &&
        (current || wk_pool_turn || wang_cancel_pending || wk_exec_worker_id() != 1))
        status = wk_pool_error(WK_SITE_TLS_GET);

    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (status.site != WK_SITE_OK) {
        wk_life_trip_locked(status); /* never opened, no disposal authority */
    } else {
        wk_life.listening = 1;
        WakeAllConditionVariable(&wk_life.changed);
        while (!wk_life.stop && wk_life.failure.site == WK_SITE_OK) {
            if (!SleepConditionVariableSRW(&wk_life.alarm, &wk_pool_q.lock, INFINITE, 0)) {
                DWORD code = GetLastError();
                wk_life_trip_locked(wk_fault(WK_SITE_WAIT, WK_WIN32, code, 1));
            }
        }
        wk_life.listening = 0;
        if (wk_life.failure.site != WK_SITE_OK) {
            status = wk_life.failure;
            ReleaseSRWLockExclusive(&wk_pool_q.lock);
            WkStatus cleanup = wk_life_take_unstarted();
            AcquireSRWLockExclusive(&wk_pool_q.lock);
            if (cleanup.site != WK_SITE_OK) wk_life_trip_locked(cleanup);
        }
    }
    wk_life.supervisor.outcome = status;
    wk_life.supervisor.finished = 1;
    WakeAllConditionVariable(&wk_life.changed);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status.site != WK_SITE_OK;
}

/* Q held on entry and return. Storage is reserved before dropping Q, and
 * never recycled after a successful creation. A thread may even finish
 * before the creator returns. Its ledger entry still owns the handle.
 * This is CRT Hosted only; _beginthreadex does not auto-close the handle. */
typedef unsigned (__stdcall *WkLifeEntry)(void *);
static WkStatus wk_life_launch_locked(WkLifeSlot *slot, WkLifeEntry entry) {
    wk_life.launching = 1;
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    uintptr_t handle = _beginthreadex(NULL, 0, entry, slot, 0, NULL);
    int code = handle ? 0 : errno;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    wk_life.launching = 0;
    WakeAllConditionVariable(&wk_life.changed);
    if (!handle) return wk_fault(WK_SITE_THREAD, WK_CRT, (WkU32)code, code != 0);
    slot->handle = (HANDLE)handle;
    return wk_ok();
}

static int wk_life_serving_locked(void) {
    return wk_life.listening && !wk_life.stop && !wk_life.sealed &&
        !wk_pool.closed && !wk_pool.unsettled &&
        wk_life.failure.site == WK_SITE_OK &&
        InterlockedCompareExchange(&wk_life.retire, 0, 0) == 0;
}

/* Q held, no G. Never book a future worker as a consumer. One launcher at
 * a time and at most one unacknowledged registration. Growth is bounded
 * by real owned threads, NOT re-used IDs or pending work. A startup failure
 * owns no queue entry; any already-created handle still belongs to shutdown.
 * Successful supply is an observation, not a reservation. Another producer
 * can take the last idle slot before the definitive G -> Q submit.
 */
static WkStatus wk_life_supply_locked(WkU64 until, unsigned ceiling) {
    for (;;) {
        if (!wk_life_serving_locked())
            return wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
        if (GetTickCount64() >= until) return wk_pool_error(WK_SITE_WAIT);
        if (!wk_life.launching && wk_pool.workers && wk_pool.retire == &wk_life.retire &&
            wk_pool.idle > wk_pool.queued) return wk_ok();
        if (wk_life.launching || wk_pool.workers < wk_life.count) {
            WkStatus observed = wk_life_recheck_locked(until);
            if (observed.site != WK_SITE_OK) return observed;
            continue; /* Includes a departing consumer before its epilogue. */
        }
        if (wk_pool.workers != wk_life.count || wk_life.count >= ceiling ||
            wk_life.count >= WK_LIFE_MAX) return wk_pool_error(WK_SITE_QUEUE);
        WkLifeSlot *slot = &wk_life.slots[wk_life.count++];
        WkStatus launched = wk_life_launch_locked(slot, wk_life_worker);
        if (launched.site != WK_SITE_OK) {
            --wk_life.count; /* no created handle or worker */
            return launched;
        }
    }
}

/* Exclusive controller, no locks. The event-blocked supervisor must be
 * healthy before any consumer launch. A real idle consumer, its retire
 * anchor, and an owned handle must all exist before admission opens.
 * Once started, even failed startup requires wk_life_shutdown. */
static WkStatus wk_life_start(WkU64 until) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_pool_turn || wang_current_task || wang_cancel_pending ||
        wang_worker_id != 1 || wk_pool_taint.site != WK_SITE_OK ||
        wk_life.started || wk_pool.workers || wk_pool.queued || wk_pool.active ||
        wk_pool.retire || wk_pool.closed || wk_pool.unsettled) {
        ReleaseSRWLockExclusive(&wk_pool_q.lock);
        return wk_pool_error(WK_SITE_CONTRACT);
    }
    wk_life.started = 1;
    status = GetTickCount64() >= until ? wk_pool_error(WK_SITE_WAIT)
        : wk_life_launch_locked(&wk_life.supervisor, wk_life_watch);
    while (status.site == WK_SITE_OK && !wk_life.listening &&
           wk_life.failure.site == WK_SITE_OK)
        status = wk_life_recheck_locked(until);
    status = wk_first_status(wk_life.failure, status);
    if (status.site == WK_SITE_OK) status = wk_life_supply_locked(until, WK_LIFE_LOW);
    if (status.site == WK_SITE_OK) wk_life.open = 1;
    else wk_life_trip_locked(status);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

/* Nonblocking eligibility here means "never wait for a running Task".
 * Cold/growth registration may take the caller's bounded time away from
 * G. Without an actual unreserved waiter at final commit, REJECT instead
 * of silently parking accepted work. This is narrower than legacy queue
 * saturation, not permission to change the production admission policy.
 */
static WkStatus wk_life_prepare_join(WkU64 until, WkPrepared *prepared) {
    if (!prepared || prepared->kind != WK_NO_WORK || prepared->node)
        return wk_pool_error(WK_SITE_CONTRACT);
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    status = wk_life.open ? wk_life_supply_locked(until, WK_LIFE_LOW)
                          : wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    if (status.site != WK_SITE_OK) return status;
    return wk_exec_prepare(WK_RESUME, prepared);
}

/* G held, authenticated graph owner only. The frozen primitive rechecks
 * Q at the actual handoff. Rejection does not consume prepared; the caller
 * unprepares and runs its original graph disposition OUTSIDE G. */
static WkSubmission wk_life_submit_locked(WkWork work, WkPrepared *prepared) {
    WkSubmission rejected = {0, wk_pool_error(WK_SITE_CONTRACT)};
    if (!wk_life_captured_locked(work)) return rejected;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    int serving = wk_life.open && wk_life_serving_locked();
    if (!serving)
        rejected.status = wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return serving ? wk_exec_submit_locked(work, prepared) : rejected;
}

/* No G/C/Q. Only a real blocked-operation hint and outstanding ready work
 * with no spare consumer justify growth beyond the low-water threshold.
 * Recheck the blocking predicate on return. Not a wake or a commitment. */
static WkStatus wk_life_before_block(WkU64 until) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (!wk_life.open || !wk_life_serving_locked() || !wk_pool.workers)
        status = wk_first_status(wk_life.failure, wk_pool_error(WK_SITE_THREAD));
    else if (wk_pool.queued && wk_pool.idle <= wk_pool.queued)
        status = wk_life_supply_locked(until, WK_LIFE_MAX);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

/* Exclusive host after sealing *external* entry. Still allow descendants
 * and rearm while waiting for healthy graph drain. Inspect G -> Q together:
 * an empty graph alone does not authorize FIFO retirement. On internal
 * failure no new admission is possible; join known physical receivers
 * but do NOT require, invent or report logical quiescence. */
static WkStatus wk_life_seal(WkU64 until) {
    for (;;) {
        wk_exec_lock(wk_graph_key());
        AcquireSRWLockExclusive(&wk_pool_q.lock);
        int settled = !fs_pending_workers && !fs_live_resume && !fs_dormant_resumes &&
            !wk_pool.head && !wk_pool.tail && !wk_pool.queued && !wk_pool.active;
        if (!wk_life.sealed && !wk_life.launching) {
            if (wk_life.failure.site != WK_SITE_OK) {
                wk_life.sealed = 1;
            } else if (settled && wk_life.open && wk_life_serving_locked() &&
                       wk_pool.workers && wk_pool.workers == wk_life.count &&
                       wk_pool.retire == &wk_life.retire) {
                if (!InterlockedCompareExchange(&wk_life.retire, 1, 0)) {
                    wk_life.open = 0;
                    wk_life.sealed = 1;
                    WakeAllConditionVariable(&wk_pool_q.changed);
                }
            }
        }
        int sealed = wk_life.sealed;
        ReleaseSRWLockExclusive(&wk_pool_q.lock);
        wk_exec_unlock(wk_graph_key());
        if (sealed) return wk_ok();
        if (GetTickCount64() >= until) return wk_pool_error(WK_SITE_WAIT);
        /* The frozen worker epilogue does not signal physical inactivity.
         * No G or Q while polling; never substitute elapsed time for drain. */
        Sleep(1);
    }
}

/* Only after the launch set is frozen. Single host, no G or Q. A timeout
 * preserves the exact handle for an explicit later wait. An uncertain
 * wait or close never permits handle reuse, retry-close or a success.
 * All waits share the one absolute budget, including the supervisor. */
static WkStatus wk_life_join_slot(WkLifeSlot *slot, WkU64 until) {
    if (slot->uncertain.site != WK_SITE_OK) return slot->uncertain;
    if (slot->closed) return slot->finished ? slot->outcome : wk_pool_error(WK_SITE_CONTRACT);
    if (!slot->handle) return wk_pool_error(WK_SITE_CONTRACT);
    WkU64 now = GetTickCount64();
    WkU64 left = until > now ? until - now : 0;
    DWORD ms = left >= INFINITE ? INFINITE - 1 : (DWORD)left;
    DWORD result = WaitForSingleObject(slot->handle, ms);
    if (result == WAIT_TIMEOUT) return wk_pool_error(WK_SITE_WAIT);
    if (result != WAIT_OBJECT_0) {
        DWORD code = result == WAIT_FAILED ? GetLastError() : result;
        slot->uncertain = wk_fault(WK_SITE_WAIT,
            result == WAIT_FAILED ? WK_WIN32 : WK_INTERNAL, code, 1);
        return slot->uncertain;
    }

    slot->joined = 1;
    HANDLE handle = slot->handle;
    slot->handle = NULL;
    if (!CloseHandle(handle)) {
        DWORD code = GetLastError();
        slot->uncertain = wk_fault(WK_SITE_CLOSE, WK_WIN32, code, 1);
        return slot->uncertain;
    }
    slot->closed = 1;
    /* Signalled physical thread and expected wrapper epilogue are distinct. */
    return slot->finished ? slot->outcome : wk_pool_error(WK_SITE_CONTRACT);
}

typedef struct {
    WkStatus first, shutdown;
    unsigned owned, joined, closed; /* actual handles, including supervisor */
    int launching, quiet;
} WkLifeEnd;

static void wk_life_collect(WkLifeEnd *end, WkLifeSlot *slot, WkU64 until) {
    WkStatus status = wk_life_join_slot(slot, until);
    ++end->owned;
    end->joined += slot->joined != 0;
    end->closed += slot->closed != 0;
    end->shutdown = wk_first_status(end->shutdown, status);
    if (status.site != WK_SITE_OK) {
        if (slot->uncertain.site != WK_SITE_OK || (slot->joined && !slot->finished)) {
            /* A confirmed controller-side integrity fault also wakes the
             * supervisor. Mere expiry preserves the outstanding wait. */
            AcquireSRWLockExclusive(&wk_pool_q.lock);
            wk_life_trip_locked(status);
            ReleaseSRWLockExclusive(&wk_pool_q.lock);
        } else wk_exec_note(status);
    }
}

static WkLifeEnd wk_life_shutdown(WkU64 until) {
    WkLifeEnd end = {0};
    end.first = wk_exec_init();
    if (end.first.site != WK_SITE_OK) return end;
    /* Caller must independently hold host authority, not just empty TLS. */
    if (!wk_life.started || wk_pool_turn || wang_current_task ||
        wang_worker_id != 1 || wang_cancel_pending || wk_pool_taint.site != WK_SITE_OK) {
        end.first = wk_pool_error(WK_SITE_CONTRACT);
        return end;
    }
    end.shutdown = wk_life_seal(until);
    if (end.shutdown.site == WK_SITE_OK) {
        for (unsigned i = 0; i < wk_life.count; ++i)
            wk_life_collect(&end, &wk_life.slots[i], until);

        /* Never lose the watcher while any worker can still retire.
         * A failed pool has already woken it to take unstarted entries. */
        if (end.joined == wk_life.count) {
            AcquireSRWLockExclusive(&wk_pool_q.lock);
            wk_life.stop = 1;
            WakeConditionVariable(&wk_life.alarm);
            ReleaseSRWLockExclusive(&wk_pool_q.lock);
        }
        if (wk_life.supervisor.handle || wk_life.supervisor.joined)
            wk_life_collect(&end, &wk_life.supervisor, until);
    }

    wk_exec_lock(wk_graph_key());
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    end.launching = wk_life.launching;
    if (!wk_life.sealed) {
        /* Drain budget expired before the owner could freeze the set.
         * These counts are a snapshot, not admission or exit receipts. */
        for (unsigned i = 0; i < wk_life.count; ++i)
            end.owned += wk_life.slots[i].handle != NULL;
        end.owned += wk_life.supervisor.handle != NULL;
    }
    if (end.shutdown.site == WK_SITE_OK && GetTickCount64() >= until)
        end.shutdown = wk_pool_error(WK_SITE_WAIT);
    end.first = wk_first_status(wk_life.failure, end.shutdown);
    end.quiet = end.first.site == WK_SITE_OK && wk_life.sealed && wk_life.stop &&
        !wk_life.listening && !wk_life.launching && wk_life.supervisor.closed &&
        end.owned == wk_life.count + 1 && end.joined == end.owned && end.closed == end.owned &&
        InterlockedCompareExchange(&wk_life.retire, 0, 0) == 2 &&
        wk_pool.closed && !wk_pool.unsettled && !wk_pool.retire && !wk_pool.workers &&
        !wk_pool.idle && !wk_pool.active && !wk_pool.queued && !wk_pool.head && !wk_pool.tail &&
        !wk_life.unstarted && !wk_batch_pending(&wk_life.disposition) &&
        !fs_pending_workers && !fs_live_resume && !fs_dormant_resumes;
    if (!end.quiet && end.first.site == WK_SITE_OK) end.first = wk_pool_error(WK_SITE_CONTRACT);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    wk_exec_unlock(wk_graph_key());
    return end;
}
