/* Inactive WK1 Hosted x64 adapter. Include only in the reviewed Hosted TU
 * after the shared records, API and decisions. This file selects nothing.
 *
 * This slice has NO launcher. Only real, already-idle consumers count.
 * It cannot replace the live pool yet: cold start, the 32-worker low
 * water mark, growth on blocking (up to 1024), nested/saturated enqueue
 * and immediate rearm need a bounded outside-G registration protocol.
 * A CRT thread handle alone is not registration. Last-consumer loss
 * with accepted jobs also needs a kernel disposer; see wk_pool_depart.
 */
#if defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 pool is private to Hosted Win64 x64 MSVC"
#endif

#include <errno.h>
#include <malloc.h>

typedef struct {
    SRWLOCK lock;
    CONDITION_VARIABLE changed;
} WkPoolGate;

typedef struct {
    WkChannel ring; /* actual first member of the allocation, never WChannel */
    WkPoolGate gate;
} WkPoolChannel;

typedef struct { LONG marked; } WkPoolToken;

/* Write-once slots: state 0 vacant, 1 reserved, 2 published. A later
 * observer must use an interlocked read of state before reading status.
 * These are adapter diagnostics, not the language's first-error latch. */
typedef struct { volatile LONG state; WkStatus status; } WkPoolNote;
static WkPoolNote wk_pool_notes[2];

static void wk_exec_note(WkStatus fault) {
    if (fault.site == WK_SITE_OK) return;
    for (unsigned i = 0; i != 2; ++i) {
        WkPoolNote *slot = &wk_pool_notes[i];
        if (!InterlockedCompareExchange(&slot->state, 1, 0)) {
            slot->status = fault;
            InterlockedExchange(&slot->state, 2);
            return;
        }
    }
}

static WkStatus wk_pool_error(WkSite site) {
    return wk_fault(site, WK_INTERNAL, 0, 0);
}

static void wk_exec_report(const char *bytes, WkU64 len) {
    if (!len) return;
    if (!bytes) {
        wk_exec_note(wk_pool_error(WK_SITE_CONTRACT));
        return;
    }
    /* No synthetic errno or new public exit behavior for a short report. */
    size_t written = fwrite(bytes, 1, (size_t)len, stderr);
    if (fflush(stderr) || written != len)
        wk_exec_note(wk_fault(WK_SITE_CONTRACT, WK_CRT, 0, 0));
}

static WkStatus wk_exec_alloc_zero(WkU64 bytes, void **out) {
    if (!out) return wk_pool_error(WK_SITE_CONTRACT);
    *out = NULL;
    if (!bytes || bytes > _HEAP_MAXREQ) return wk_pool_error(WK_SITE_ALLOC);
    *out = calloc(1, (size_t)bytes);
    if (!*out) {
        int code = errno; /* MSVC calloc: ENOMEM on allocation failure */
        return wk_fault(WK_SITE_ALLOC, WK_CRT, (WkU32)code, code == ENOMEM);
    }
    return wk_ok();
}

static void wk_exec_free(void *allocation) {
    free(allocation);
}

static WkStatus wk_exec_token_new(WkI64 *token) {
    if (!token) return wk_pool_error(WK_SITE_CONTRACT);
    *token = 0;
    void *storage;
    WkStatus status = wk_exec_alloc_zero(sizeof(WkPoolToken), &storage);
    if (status.site == WK_SITE_OK) *token = (WkI64)(intptr_t)storage;
    return status;
}

/* Only real, nonzero borrowed handles from the allocation above. All
 * accesses are under G, not casts of a legacy LONG to an i64 flag. */
static int wk_exec_token_read_locked(WkI64 token) {
    return ((WkPoolToken *)(intptr_t)token)->marked != 0;
}

static int wk_exec_token_set_locked(WkI64 token) {
    WkPoolToken *p = (WkPoolToken *)(intptr_t)token;
    if (p->marked) return 0;
    p->marked = 1;
    return 1;
}

static void wk_pool_init_gate(WkPoolGate *gate) {
    InitializeSRWLock(&gate->lock);
    InitializeConditionVariable(&gate->changed);
}

static WkStatus wk_exec_channel_new(WkU32 capacity, WkChannel **channel) {
    if (!channel) return wk_pool_error(WK_SITE_CONTRACT);
    *channel = NULL;
    if (!capacity || capacity > 1000000) return wk_pool_error(WK_SITE_CONTRACT);
    void *storage;
    WkStatus status = wk_exec_alloc_zero(sizeof(WkPoolChannel), &storage);
    if (status.site != WK_SITE_OK) return status;
    WkPoolChannel *owner = storage;
    status = wk_exec_alloc_zero((WkU64)capacity * sizeof(WkI64), &storage);
    if (status.site != WK_SITE_OK) {
        wk_exec_free(owner);
        return status;
    }
    owner->ring.data = storage;
    owner->ring.cap = capacity;
    wk_pool_init_gate(&owner->gate);
    *channel = &owner->ring;
    return wk_ok();
}

static void wk_exec_channel_abandon(WkChannel *unpublished) {
    if (!unpublished) return;
    WkPoolChannel *owner = (WkPoolChannel *)unpublished;
    wk_exec_free(owner->ring.data);
    wk_exec_free(owner);
}

static INIT_ONCE wk_pool_once = INIT_ONCE_STATIC_INIT;
static WkPoolGate wk_pool_graph, wk_pool_selector, wk_pool_q;
static WkI64 wk_pool_last_id;
static BOOL CALLBACK wk_pool_init_once(PINIT_ONCE once, PVOID arg, PVOID *context) {
    (void)once; (void)arg; (void)context;
    wk_pool_init_gate(&wk_pool_graph);
    wk_pool_init_gate(&wk_pool_selector);
    wk_pool_init_gate(&wk_pool_q);
    wk_pool_last_id = 1;
    return TRUE;
}

static WkStatus wk_exec_init(void) {
    if (!InitOnceExecuteOnce(&wk_pool_once, wk_pool_init_once, NULL, NULL))
        return wk_fault(WK_SITE_INIT, WK_WIN32, 0, 0);
    return wk_ok();
}

/* As for a mutex pointer, the void lock/unlock API requires a valid
 * internal key and a successful init. Only C for this very allocation
 * may project the ring back to the first member's containing object.
 * Unproven/dynamic lock keys block integration: recording a malformed
 * key in a void hook CANNOT authorize access to any protected data. */
static WkPoolGate *wk_pool_gate(WkWaitKey key) {
    if (key.gate == WK_GRAPH && !key.channel) return &wk_pool_graph;
    if (key.gate == WK_SELECTOR && !key.channel) return &wk_pool_selector;
    if (key.gate == WK_CHANNEL && key.channel)
        return &((WkPoolChannel *)key.channel)->gate;
    return NULL;
}

static void wk_exec_lock(WkWaitKey key) {
    WkPoolGate *gate = wk_pool_gate(key);
    if (gate) AcquireSRWLockExclusive(&gate->lock);
    else wk_exec_note(wk_pool_error(WK_SITE_CONTRACT));
}

static void wk_exec_unlock(WkWaitKey key) {
    WkPoolGate *gate = wk_pool_gate(key);
    if (gate) ReleaseSRWLockExclusive(&gate->lock);
    else wk_exec_note(wk_pool_error(WK_SITE_CONTRACT));
}

static WkWait wk_pool_wait(WkPoolGate *gate, WkU32 ms) {
    WkWait wait = {WK_WOKEN, wk_ok()};
    if (!gate) {
        wait.tag = WK_WAIT_FAULT;
        wait.status = wk_pool_error(WK_SITE_CONTRACT);
    } else if (!SleepConditionVariableSRW(&gate->changed, &gate->lock, ms, 0)) {
        DWORD code = GetLastError();
        if (code == ERROR_TIMEOUT) wait.tag = WK_TIMEOUT;
        else {
            wait.tag = WK_WAIT_FAULT;
            wait.status = wk_fault(WK_SITE_WAIT, WK_WIN32, code, 1);
        }
    }
    return wait;
}

static WkWait wk_exec_wait_locked(WkWaitKey key, WkU32 ms) {
    return wk_pool_wait(wk_pool_gate(key), ms);
}

static WkStatus wk_exec_wake_locked(WkWaitKey key) {
    WkPoolGate *gate = wk_pool_gate(key);
    if (!gate) return wk_pool_error(WK_SITE_CONTRACT);
    WakeAllConditionVariable(&gate->changed);
    return wk_ok();
}

/* A turn is the pool's own receipt for one dequeue, not another Task
 * ticket. Only wk_run may create a graph activation. No TLS slot index or
 * OS TID is involved; the physical worker's logical ID outlives each turn.
 * Preserve the Hosted spellings for the synchronous test hook and the
 * pending observation in the cancellation wrapper (not implemented here). */
typedef struct {
    WkWork work;
    WkActivation *binding;
    int attempted;
    int returned;
} WkPoolTurn;

__declspec(thread) static WkI64 wang_worker_id = 1;
__declspec(thread) static WkTask *wang_current_task;
__declspec(thread) static int wang_cancel_pending;
__declspec(thread) static WkPoolTurn *wk_pool_turn;
__declspec(thread) static WkStatus wk_pool_taint;

static WkStatus wk_pool_refuse_reuse(WkSite site) {
    wk_pool_taint = wk_first_status(wk_pool_taint, wk_pool_error(site));
    return wk_pool_taint;
}

static WkI64 wk_exec_worker_id(void) {
    return wang_worker_id;
}

static int wk_pool_same_turn(WkWork work) {
    return wk_pool_turn && !wk_pool_turn->returned &&
        wk_pool_turn->work.kind == work.kind &&
        wk_pool_turn->work.task == work.task &&
        wk_pool_turn->work.frame == work.frame;
}

static WkStatus wk_exec_current(WkTask **current) {
    if (!current) return wk_pool_error(WK_SITE_CONTRACT);
    *current = NULL;
    if (wk_pool_taint.site != WK_SITE_OK) return wk_pool_taint;
    if (wk_pool_turn && wk_pool_turn->binding) {
        if (wk_pool_turn->returned || wang_worker_id < 2 || !wang_current_task ||
            wang_current_task != wk_pool_turn->work.task)
            return wk_pool_refuse_reuse(WK_SITE_TLS_GET);
    } else if (wang_current_task || wang_cancel_pending) {
        return wk_pool_refuse_reuse(WK_SITE_TLS_GET);
    }
    *current = wang_current_task;
    return wk_ok();
}

/* Graph confirms role, delivery and actual record state under G. These
 * unlocked hooks check the TLS binding, never dereference a T/F or call
 * back into the graph. An already-open binding is not ours to erase. */
static WkStatus wk_exec_enter(WkActivation *activation) {
    if (wk_pool_taint.site != WK_SITE_OK) return wk_pool_taint;
    if (!activation || activation->open || !wk_pool_same_turn(activation->work) ||
        wk_pool_turn->attempted || !activation->work.task ||
        activation->worker_id != wang_worker_id || wang_worker_id < 2)
        return wk_pool_error(WK_SITE_CONTRACT);
    wk_pool_turn->attempted = 1;
    if (wk_pool_turn->binding || wang_current_task || wang_cancel_pending)
        return wk_pool_refuse_reuse(WK_SITE_TLS_GET);
    wang_cancel_pending = 0;
    wang_current_task = activation->work.task;
    wk_pool_turn->binding = activation;
    WkTask *current;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current != activation->work.task ||
        wk_pool_turn->binding != activation) {
        wk_pool_turn->binding = NULL;
        wang_current_task = NULL;
        wang_cancel_pending = 0;
        return wk_pool_refuse_reuse(WK_SITE_TLS_SET);
    }
    activation->open = 1;
    return wk_ok();
}

static WkStatus wk_exec_leave(WkActivation *activation, int *cancel_pending) {
    if (cancel_pending) *cancel_pending = 0;
    if (!activation || !wk_pool_turn || wk_pool_turn->binding != activation)
        return wk_pool_refuse_reuse(WK_SITE_TLS_CLEAR);
    int clean = cancel_pending && activation->open && wk_pool_same_turn(activation->work) &&
        wang_worker_id == activation->worker_id && wang_worker_id >= 2 &&
        wang_current_task && wang_current_task == activation->work.task;
    if (cancel_pending && clean) *cancel_pending = wang_cancel_pending != 0;
    activation->open = 0;
    wk_pool_turn->binding = NULL;
    wang_current_task = NULL;
    wang_cancel_pending = 0;
    if (!clean || wk_pool_turn->binding || wang_current_task || wang_cancel_pending)
        return wk_pool_refuse_reuse(WK_SITE_TLS_CLEAR);
    return wk_pool_taint;
}

/* Under G, before a frame or task can be re-exposed. No per-work HANDLE.
 * Entry may have been refused; a successful entry still requires leave. */
static WkStatus wk_exec_return_locked(WkWork work) {
    if (!wk_pool_same_turn(work)) return wk_pool_refuse_reuse(WK_SITE_CONTRACT);
    wk_pool_turn->returned = 1;
    wk_pool_turn->work.task = NULL;
    wk_pool_turn->work.frame = NULL;
    if (wk_pool_turn->binding || wang_current_task || wang_cancel_pending)
        return wk_pool_refuse_reuse(WK_SITE_TLS_CLEAR);
    return wk_pool_taint;
}

/* Everything below in wk_pool is protected by Q. active counts physical
 * calls to wk_run, including their epilogues, never dormant frames or the
 * graph's pending count. Inactive proof bound: at most one ready node for
 * each actual unreserved waiter. No reservation for a future thread. */
static struct {
    WkQueueNode *head, *tail;
    unsigned workers, idle, queued, active;
    volatile LONG *retire;
    int closed, unsettled;
} wk_pool;

static WkStatus wk_exec_prepare(WkKind kind, WkPrepared *prepared) {
    if (!prepared || prepared->node || prepared->kind != WK_NO_WORK ||
        (kind != WK_RAW && kind != WK_RESUME)) return wk_pool_error(WK_SITE_CONTRACT);
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    void *storage;
    status = wk_exec_alloc_zero(sizeof(WkQueueNode), &storage);
    if (status.site == WK_SITE_OK) {
        prepared->kind = kind;
        prepared->node = storage;
    }
    return status;
}

static void wk_exec_unprepare(WkPrepared *prepared) {
    if (!prepared) return;
    WkQueueNode *node = prepared->node;
    prepared->node = NULL;
    prepared->kind = WK_NO_WORK;
    wk_exec_free(node);
}

/* G held, trusted kernel records only. The graph already proved the
 * target and role. This guard never turns a parked waiter into ready. */
static int wk_pool_ready_locked(WkWork work) {
    if (!work.task) return 0;
    if (work.kind == WK_RAW) return !work.frame;
    WkFrame *f = work.frame;
    return work.kind == WK_RESUME && f && f->task == work.task && f->admitted &&
        !f->next && !f->next_dormant && !f->target_link && !f->dormant_link &&
        (f->delivery == FS_RESUME_COMPLETED || f->delivery == FS_RESUME_CANCELLED ||
         f->delivery == FS_RESUME_FAILED || f->delivery == FS_RESUME_CYCLE);
}

static WkSubmission wk_exec_submit_locked(WkWork work, WkPrepared *prepared) {
    WkSubmission result = {0, wk_pool_error(WK_SITE_CONTRACT)};
    if (!prepared || prepared->kind != work.kind || !prepared->node ||
        !wk_pool_ready_locked(work)) return result;

    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_pool.closed || wk_pool.unsettled || !wk_pool.workers ||
        !wk_pool.retire || InterlockedCompareExchange(wk_pool.retire, 0, 0) != 0) {
        result.status = wk_pool_error(WK_SITE_THREAD);
    } else if (wk_pool.queued >= wk_pool.idle) {
        result.status = wk_pool_error(WK_SITE_QUEUE);
    } else {
        WkQueueNode *node = prepared->node;
        node->work = work;
        node->next = NULL;
        if (wk_pool.tail) wk_pool.tail->next = node;
        else wk_pool.head = node;
        wk_pool.tail = node;
        ++wk_pool.queued;
        prepared->node = NULL;
        prepared->kind = WK_NO_WORK;
        result.accepted = 1;
        result.status = wk_ok();
        WakeConditionVariable(&wk_pool_q.changed);
    }
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return result;
}

static WkStatus wk_exec_grow_before_block(void) {
    /* A hint cannot allocate a worker under this frozen contract.
     * No success for a deficit and no extrapolation to saturated paths. */
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_pool.closed || wk_pool.unsettled || !wk_pool.workers || wk_pool.queued > wk_pool.idle)
        status = wk_pool_error(WK_SITE_THREAD);
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

/* Q held by a real consumer, only between turns. Owner storage is shared
 * by the entire pool and must outlive the final physical thread join.
 * The future owner must first close outer admission and drain the graph.
 * Its interlocked request 0 -> 1 does not assert drain. Q confirms no
 * owned nodes or active leases; -1 refuses (caller must acknowledge and
 * recheck), 2 closes this FIFO only. Neither means a physical join. */
static void wk_pool_poll_retire(void) {
    if (wk_pool.closed || InterlockedCompareExchange(wk_pool.retire, 0, 0) != 1) return;
    if (wk_pool.queued || wk_pool.active || wk_pool.unsettled) {
        InterlockedCompareExchange(wk_pool.retire, -1, 1);
        wk_exec_note(wk_pool_error(WK_SITE_QUEUE));
        return;
    }
    if (InterlockedCompareExchange(wk_pool.retire, 2, 1) == 1) {
        wk_pool.closed = 1;
        WakeAllConditionVariable(&wk_pool_q.changed);
    }
}

/* Q held. A faulted consumer retires its own physical worker; it cannot
 * replay, free or mark accepted work complete. There is NO supported
 * recovery from a stranded queue here. In particular do not install this
 * adapter without the reviewed terminal/disposer path for that case. */
static WkStatus wk_pool_depart(WkStatus status) {
    --wk_pool.workers;
    if (status.site != WK_SITE_OK) wk_exec_note(status);
    if (wk_pool.head) {
        if (!wk_pool.workers) {
            wk_pool.unsettled = 1;
            wk_exec_note(wk_pool_error(WK_SITE_QUEUE));
        } else {
            WakeAllConditionVariable(&wk_pool_q.changed);
        }
    }
    if (!wk_pool.workers) {
        if (!wk_pool.closed) InterlockedExchange(wk_pool.retire, -1);
        wk_pool.retire = NULL;
    }
    ReleaseSRWLockExclusive(&wk_pool_q.lock);
    return status;
}

/* Sole prospective entry: called directly on a dedicated, already owned
 * physical thread, never by main, a callback, or a submitter. Its owner
 * must observe the returned status and join this thread even after fault.
 * No creator, registration by proxy, detached thread, or shutdown policy.
 * Successful init and an empty TLS readback precede actual Q registration. */
static WkStatus wk_pool_serve(volatile LONG *retire) {
    if (!retire || wang_worker_id != 1 || wk_pool_turn ||
        wang_current_task || wang_cancel_pending || wk_pool_taint.site != WK_SITE_OK)
        return wk_pool_error(WK_SITE_CONTRACT);
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    AcquireSRWLockExclusive(&wk_pool_q.lock);
    if (wk_pool.closed || wk_pool.unsettled || wk_pool.workers >= 1024 ||
        wk_pool_last_id == INT64_MAX || (wk_pool.retire && wk_pool.retire != retire) ||
        InterlockedCompareExchange(retire, 0, 0) != 0) {
        ReleaseSRWLockExclusive(&wk_pool_q.lock);
        return wk_pool_error(WK_SITE_THREAD);
    }
    WkI64 id = ++wk_pool_last_id;
    wang_worker_id = id;
    if (wk_exec_worker_id() != id) {
        ReleaseSRWLockExclusive(&wk_pool_q.lock);
        return wk_pool_refuse_reuse(WK_SITE_TLS_SET);
    }
    wk_pool.retire = retire;
    ++wk_pool.workers;
    for (;;) {
        wk_pool_poll_retire();
        if (wk_pool.closed) return wk_pool_depart(wk_ok());
        if (wk_pool.unsettled && !wk_pool.head)
            return wk_pool_depart(wk_pool_error(WK_SITE_CONTRACT));
        if (!wk_pool.head) {
            ++wk_pool.idle;
            WkWait wait = wk_pool_wait(&wk_pool_q, 1000);
            --wk_pool.idle;
            if (wait.tag == WK_WAIT_FAULT) return wk_pool_depart(wait.status);
            continue; /* timed and spurious wakes are not receipts */
        }

        WkQueueNode *node = wk_pool.head;
        wk_pool.head = node->next;
        if (!wk_pool.head) wk_pool.tail = NULL;
        --wk_pool.queued;
        ++wk_pool.active;
        WkPoolTurn turn = {0};
        turn.work = node->work;
        ReleaseSRWLockExclusive(&wk_pool_q.lock);

        wk_exec_free(node);
        wk_pool_turn = &turn;
        wk_run(turn.work, id); /* starts with the graph publication barrier */
        /* Never read the old T or F after handing work to the kernel. */
        wk_pool_turn = NULL;
        if (wang_cancel_pending || wang_worker_id != id)
            wk_pool_refuse_reuse(WK_SITE_TLS_CLEAR);
        if (!turn.returned) wk_pool_refuse_reuse(WK_SITE_CONTRACT);
        AcquireSRWLockExclusive(&wk_pool_q.lock);
        --wk_pool.active;
        if (wk_pool_taint.site != WK_SITE_OK) {
            /* We cannot attest to that lease's cleanup. Let only healthy
             * peers take already accepted work and return a fault, never a
             * clean retirement or a fabricated recovery. */
            wk_pool.unsettled = 1;
            InterlockedExchange(wk_pool.retire, -1);
            WakeAllConditionVariable(&wk_pool_q.changed);
            return wk_pool_depart(wk_pool_taint);
        }
    }
}
