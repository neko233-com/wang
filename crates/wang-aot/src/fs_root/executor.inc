/* Freestanding primitives, not a launcher. Only the actual service
 * crosses this forward edge, after the same G publication barrier. */
static void wk_deadline_run(void); /* service entry to kernel, no worker TLS */
static WkStatus wk_fs_contract(void) {
    return wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
}

/* Only immediately after an API failure with a LastError contract. */
static WkStatus wk_fs_last(WkSite site) {
    fs_dword code = GetLastError();
    return wk_fault(site, WK_WIN32, (WkU32)code, 1);
}

/* Same intrinsic as the FS clock. Fixed diagnostic slots, NOT a test
 * latch. Read only after an interlocked observation of state == 2. */
extern fs_i64 _InterlockedCompareExchange64(volatile fs_i64 *, fs_i64, fs_i64);
#pragma intrinsic(_InterlockedCompareExchange64)
typedef struct { volatile fs_i64 state; WkStatus fault; } WkFsNote;
static WkFsNote wk_fs_notes[2];

static void wk_exec_note(WkStatus fault) {
    if (fault.site == WK_SITE_OK) return;
    for (unsigned i = 0; i != 2; ++i) {
        WkFsNote *slot = &wk_fs_notes[i];
        if (!_InterlockedCompareExchange64(&slot->state, 1, 0)) {
            slot->fault = fault;
            _InterlockedCompareExchange64(&slot->state, 2, 1);
            return;
        }
    }
}

/* Single-threaded FS bootstrap before exposing ANY concurrent use of the
 * old arena. Serialize first gate construction even among WK callers.
 * Later callers take this bootstrap lock only from outside all gates.
 * One process-lifetime TLS index, still carrying the actual FsTaskRec*.
 * Failure does not prove the current call is a root (including a timer). */
static fs_ptr wk_fs_boot; /* SRWLOCK_INIT */
static WkStatus wk_exec_init(void) {
    WkStatus status = wk_ok();
    AcquireSRWLockExclusive(&wk_fs_boot);
    if (fs_task_tls == 0xffffffffu) {
        fs_heap_enter();
        fs_dword index = TlsAlloc();
        if (index == 0xffffffffu) status = wk_fs_last(WK_SITE_INIT);
        else fs_task_tls = index;
        fs_heap_leave();
    }
    ReleaseSRWLockExclusive(&wk_fs_boot);
    return status;
}

/* Bounded allocations in the shared arena only. */
static WkStatus wk_exec_alloc_zero(WkU64 bytes, void **out) {
    if (!out) return wk_fs_contract();
    *out = 0;
    if (!bytes || bytes > 256u)
        return wk_fault(WK_SITE_ALLOC, WK_INTERNAL, 0, 0);
    void *p = wang_rt_alloc(bytes);
    if (!p) return wk_fault(WK_SITE_ALLOC, WK_WIN32, 0, 0);
    wang_memset(p, 0, bytes);
    *out = p;
    return wk_ok();
}

static void wk_exec_free(void *allocation) {
    if (allocation) wang_rt_free(allocation);
}

/* Borrowed nonzero handles from the same allocator, serialized by G.
 * Only the graph decides which waiters to detach or wake. */
static int wk_exec_token_read_locked(WkI64 token) {
    return *(fs_i64 *)(fs_size_t)token != 0;
}

/* The only nested edge is G -> S for the existing cancellation pulse. */
static int wk_fs_gate(WkWaitKey key) {
    return key.gate == WK_GRAPH || key.gate == WK_SELECTOR;
}

static void wk_exec_lock(WkWaitKey key) {
    if (!wk_fs_gate(key)) wk_exec_note(wk_fs_contract());
    else if (key.gate == WK_GRAPH) fs_heap_enter();
    else AcquireSRWLockExclusive(&fs_channel_select_lock);
}

static void wk_exec_unlock(WkWaitKey key) {
    if (!wk_fs_gate(key)) wk_exec_note(wk_fs_contract());
    else if (key.gate == WK_GRAPH) fs_heap_leave();
    else ReleaseSRWLockExclusive(&fs_channel_select_lock);
}

static WkStatus wk_exec_wake_locked(WkWaitKey key) {
    if (!wk_fs_gate(key)) return wk_fs_contract();
    if (key.gate == WK_SELECTOR) WakeAllConditionVariable(&fs_channel_select_cv);
    return wk_ok(); /* G polls; no sleeping queue to signal */
}

/* One valid task TLS index after init, never a stack token or a pool
 * turn. TlsGetValue clears LastError on success even for an unset value.
 * A clean empty read does NOT confer root or worker authority. */
static WkStatus wk_exec_current(WkTask **current) {
    if (!current) return wk_fs_contract();
    *current = 0;
    if (fs_task_tls == 0xffffffffu)
        return wk_fault(WK_SITE_INIT, WK_INTERNAL, 0, 0);
    fs_ptr value = TlsGetValue(fs_task_tls);
    if (!value) {
        fs_dword code = GetLastError();
        if (code) return wk_fault(WK_SITE_TLS_GET, WK_WIN32, (WkU32)code, 1);
    }
    *current = (WkTask *)value;
    return wk_ok();
}

/* A live TLS binding pins T until the unique worker leaves. This ID is
 * only an observation; zero means unreadable, never a valid worker. */
static WkI64 wk_exec_worker_id(void) {
    WkTask *current;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK) {
        wk_exec_note(status);
        return 0;
    }
    if (!current) return 1;
    fs_heap_enter();
    WkI64 id = current->worker_id;
    fs_heap_leave();
    return id;
}

/* All record reads here require G + the trusted caller's sole dispatch
 * right. Never walk a raw user address or infer a role from a TLS value.
 * These checks constrain a known turn; they do NOT mint or renew it. */
static int wk_fs_join_locked(WkWork work) {
    WkTask *t = work.task;
    WkFrame *f = work.frame;
    if (work.kind != WK_RESUME || !t || !f || f->task != t || !f->admitted ||
        f->next || f->next_dormant || f->target_link || f->dormant_link ||
        !f->entry || t->detached || t->body_finished || t->done) return 0;
    return wk_resume_plan(f->sites, f->targets, f->edges, f->slots) == WK_CAPTURED_PLAN &&
           f->pc >= 1 && f->pc <= f->sites;
}

static int wk_fs_delivered_locked(WkWork work) {
    if (!wk_fs_join_locked(work)) return 0;
    WkFrame *f = work.frame;
    WkInput input = wk_join_input(WK_CAPTURED_PLAN, f->sites, f->pc, f->delivery);
    return input == WK_JOIN_TRUE || input == WK_JOIN_FALSE;
}

/* Called only to revoke our own known binding. Any uncertainty prevents
 * another activation, a claim of clean TLS or a normal return path. */
static WkStatus wk_fs_clear(void) {
    if (!TlsSetValue(fs_task_tls, 0)) return wk_fs_last(WK_SITE_TLS_CLEAR);
    WkTask *after;
    WkStatus status = wk_exec_current(&after);
    if (status.site != WK_SITE_OK) return status;
    return after ? wk_fault(WK_SITE_TLS_CLEAR, WK_INTERNAL, 0, 0) : wk_ok();
}

static WkStatus wk_exec_prepare(WkKind kind, WkPrepared *prepared) {
    if (!prepared || prepared->kind != WK_NO_WORK || prepared->node || kind != WK_RESUME)
        return wk_fs_contract();
    WkStatus status = wk_exec_init();
    if (status.site == WK_SITE_OK) prepared->kind = kind;
    return status;
}

static void wk_exec_unprepare(WkPrepared *prepared) {
    if (!prepared || prepared->node || prepared->kind != WK_RESUME) {
        wk_exec_note(wk_fs_contract());
        return;
    }
    prepared->kind = WK_NO_WORK;
}

/* Physical service only. Reuse the one original fs_deadline_signal and
 * fs_deadline_thread. No queue, timer registry, admission or task TLS here.
 * All slot inspection/change holds G. The service alone may clear signal,
 * after its last queue access, immediately before leaving G forever.
 * Sticky uncertain close/join bars all further generations. */
static WkStatus wk_fs_service_fault;
static int wk_fs_service_join_uncertain;

static WkU64 wk_clock_ms(void) {
    return GetTickCount64();
}

static fs_handle wk_service_event_locked(void) {
    return fs_deadline_signal;
}

static WkStatus wk_fs_service_fault_locked(WkStatus fault) {
    wk_exec_note(fault);
    wk_fs_service_fault = wk_first_status(wk_fs_service_fault, fault);
    return wk_fs_service_fault;
}

/* Only for the current generation's private event or a successfully
 * joined service handle. Never used for a Task thread. Detach first:
 * even if CloseHandle fails, another close on a reused HANDLE is unsafe. */
static WkStatus wk_fs_service_close_locked(fs_handle *owner) {
    fs_handle handle = *owner;
    *owner = 0;
    if (!CloseHandle(handle))
        return wk_fs_service_fault_locked(wk_fs_last(WK_SITE_CLOSE));
    return wk_fs_service_fault;
}

static WkStatus wk_service_join_stopped_locked(void) {
    if (fs_deadline_signal) return wk_fs_contract();
    if (!fs_deadline_thread || wk_fs_service_join_uncertain)
        return wk_fs_service_fault;
    /* The only allowed blocking join under G. The departed service can
     * no longer need G. Failure does not prove exit or authorize close. */
    fs_dword result = WaitForSingleObject(fs_deadline_thread, 0xffffffffu);
    if (result == 0) return wk_fs_service_close_locked(&fs_deadline_thread);
    WkStatus status = result == 0xffffffffu ? wk_fs_last(WK_SITE_WAIT)
        : wk_fault(WK_SITE_WAIT, WK_INTERNAL, (WkU32)result, 1);
    wk_fs_service_join_uncertain = 1;
    return wk_fs_service_fault_locked(status);
}

static fs_dword wk_fs_deadline_thread(fs_ptr unused) {
    (void)unused;
    fs_heap_enter(); /* publication barrier for both slots */
    fs_heap_leave();
    wk_deadline_run();
    return 0; /* do not enter G again, even on a stop/close fault */
}

static WkStatus wk_service_start_locked(void) {
    if (fs_deadline_signal) return wk_fs_contract();
    WkStatus status = wk_service_join_stopped_locked();
    if (status.site != WK_SITE_OK) return status;
    fs_handle event = CreateEventA(0, 0, 0, 0); /* private, auto reset */
    if (!event) return wk_fs_last(WK_SITE_SERVICE);
    fs_handle thread = CreateThread(0, 0, (fs_ptr)wk_fs_deadline_thread, 0, 0, 0);
    if (!thread) {
        status = wk_fs_last(WK_SITE_THREAD);
        wk_exec_note(status);
        (void)wk_fs_service_close_locked(&event);
        return status; /* original error even if event cleanup also failed */
    }
    fs_deadline_signal = event;
    fs_deadline_thread = thread;
    return wk_ok();
}

static WkStatus wk_service_pulse_locked(void) {
    if (!fs_deadline_signal || !fs_deadline_thread) return wk_fs_contract();
    if (!SetEvent(fs_deadline_signal)) return wk_fs_last(WK_SITE_SIGNAL);
    return wk_ok();
}

static WkWait wk_service_wait(fs_handle event, WkU32 ms) {
    /* The service borrows its OWN still-live auto-reset event under G,
     * releases G before this call, and rechecks the queue after every
     * signal or timeout. No other thread may close it during the wait. */
    WkWait wait = {WK_WAIT_FAULT, wk_fs_contract()};
    if (!event) return wait;
    fs_dword result = WaitForSingleObject(event, ms);
    if (result == 0 || result == 258u) { /* WAIT_OBJECT_0 / WAIT_TIMEOUT */
        wait.tag = result == 0 ? WK_WOKEN : WK_TIMEOUT;
        wait.status = wk_ok();
    } else if (result == 0xffffffffu) {
        wait.status = wk_fs_last(WK_SITE_WAIT);
    } else {
        wait.status = wk_fault(WK_SITE_WAIT, WK_INTERNAL, (WkU32)result, 1);
    }
    return wait;
}

static WkStatus wk_service_stop_locked(void) {
    if (!fs_deadline_signal || !fs_deadline_thread) return wk_fs_contract();
    return wk_fs_service_close_locked(&fs_deadline_signal);
}

static WkWaitKey wk_selector_key(void) {
    WkWaitKey key = {WK_SELECTOR};
    return key;
}

/* Only S, including the cancellation pulse from G. No init, G, C or Q
 * calls from here. Do not let a wrapped version match a prior snapshot. */
static WkStatus wk_pulse_selectors(void) {
    WkWaitKey key = wk_selector_key();
    wk_exec_lock(key);
    if (fs_channel_select_version != ~(WkU64)0) ++fs_channel_select_version;
    WkStatus status = fs_channel_select_version == ~(WkU64)0
        ? wk_fault(WK_SITE_SIGNAL, WK_INTERNAL, 0, 0) : wk_ok();
    WkStatus wake = wk_exec_wake_locked(key);
    wk_exec_unlock(key);
    return wk_first_status(status, wake);
}
