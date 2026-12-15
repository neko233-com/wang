/* Inactive WK1 freestanding adapter. No headers, CRT, selector or new OS
 * imports. Include ONCE after the original kernel32 declarations, arena,
 * graph/TLS/service storage, and task_wk1_{types,api,decisions}.inc.
 * Not the pool adapter. No code here authorizes a public launch.
 *
 * The sole prospective submission is an ordinary, already admitted,
 * captured Join. Do not install on the shared ready route until its
 * specialized deadline, W5 and serial transfers have been separately
 * connected. Raw work lacks a proved entry-refusal disposer.
 *
 * Integration blockers are intentional: no wk_run, no implementation of
 * wk_exec_return_locked(WkWork) here. After leave the same T and F may be
 * used at the next PC; even a matching PC, empty TLS and a non-null T.thread
 * do not authorize closing it. The worker shell must retain and present the
 * exact physical turn through both entry refusal and successful leave. No
 * re-exposure, release, publication or ticket return without that proof.
 * A future reviewed interface can pass the receiver's non-copyable stack
 * turn (T/F, unique logical ID, retained HANDLE and binding identity) to
 * both entry and return and consume it once under G, BEFORE rearm. Not a
 * task flag, additional TLS slot, globally searchable map or ABI change.
 */
#if !defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64)
#error "WK1 FS requires the freestanding Win64 x64 MSVC translation unit"
#endif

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

static void wk_exec_report(const char *bytes, WkU64 len) {
    if (!len) return;
    if (!bytes) {
        wk_exec_note(wk_fs_contract());
        return;
    }
    fs_handle err = GetStdHandle(FS_STD_ERROR); /* borrowed */
    if (err == (fs_handle)(fs_size_t)-1) {
        wk_exec_note(wk_fs_last(WK_SITE_SIGNAL));
        return;
    }
    if (!err) {
        wk_exec_note(wk_fault(WK_SITE_SIGNAL, WK_WIN32, 0, 0));
        return;
    }
    while (len) {
        fs_dword count = len > 65536u ? 65536u : (fs_dword)len;
        fs_dword written = 0;
        if (!WriteFile(err, bytes, count, &written, 0)) {
            wk_exec_note(wk_fs_last(WK_SITE_SIGNAL));
            return;
        }
        if (!written || written > count) {
            wk_exec_note(wk_fault(WK_SITE_SIGNAL, WK_WIN32, 0, 0));
            return;
        }
        bytes += written;
        len -= written;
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

/* Same arena as the retained record/terminal helpers. The largest WK1
 * allocation is the clamped Channel ring; no large unbounded requests
 * enter the arena's alignment and size-class arithmetic. */
static WkStatus wk_exec_alloc_zero(WkU64 bytes, void **out) {
    if (!out) return wk_fs_contract();
    *out = 0;
    if (!bytes || bytes > 1000000ull * sizeof(WkI64))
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

static WkStatus wk_exec_token_new(WkI64 *token) {
    if (!token) return wk_fs_contract();
    *token = 0;
    void *storage;
    WkStatus status = wk_exec_alloc_zero(sizeof(fs_i64), &storage);
    if (status.site == WK_SITE_OK) *token = (WkI64)(fs_size_t)storage;
    return status;
}

/* Borrowed nonzero handles from the same allocator, serialized by G.
 * Only the graph decides which waiters to detach or wake. */
static int wk_exec_token_read_locked(WkI64 token) {
    return *(fs_i64 *)(fs_size_t)token != 0;
}

static int wk_exec_token_set_locked(WkI64 token) {
    fs_i64 *flag = (fs_i64 *)(fs_size_t)token;
    if (*flag) return 0;
    *flag = 1;
    return 1;
}

/* Lifetime of primitive storage only. The real SRW uses the same FS
 * pointer-sized declaration as the selector; zero is SRWLOCK_INIT. No
 * cast from FsChan, no variable-sized opaque critical section. */
typedef struct {
    WkChannel ring;
    fs_ptr lock;
} WkFsChannel;

static WkStatus wk_exec_channel_new(WkU32 capacity, WkChannel **channel) {
    if (!channel) return wk_fs_contract();
    *channel = 0;
    if (!capacity || capacity > 1000000) return wk_fs_contract();
    void *storage;
    WkStatus status = wk_exec_alloc_zero(sizeof(WkFsChannel), &storage);
    if (status.site != WK_SITE_OK) return status;
    WkFsChannel *owner = (WkFsChannel *)storage;
    status = wk_exec_alloc_zero((WkU64)capacity * sizeof(WkI64), &storage);
    if (status.site != WK_SITE_OK) {
        wk_exec_free(owner);
        return status;
    }
    owner->ring.data = (WkI64 *)storage;
    owner->ring.cap = capacity;
    *channel = &owner->ring;
    return wk_ok();
}

static void wk_exec_channel_abandon(WkChannel *unpublished) {
    if (!unpublished) return;
    WkFsChannel *owner = (WkFsChannel *)unpublished;
    wk_exec_free(owner->ring.data);
    wk_exec_free(owner);
}

/* Internal, statically valid keys and successful init required. The
 * void hooks cannot authorize access with a bad key. C never nests with
 * G or S. G -> S is the only permitted nested cancellation pulse.
 * The channel owner, not this adapter, controls selector generations. */
static int wk_fs_gate(WkWaitKey key) {
    if (key.gate == WK_CHANNEL) return key.channel != 0;
    return !key.channel && (key.gate == WK_GRAPH || key.gate == WK_SELECTOR);
}

static void wk_exec_lock(WkWaitKey key) {
    if (!wk_fs_gate(key)) wk_exec_note(wk_fs_contract());
    else if (key.gate == WK_GRAPH) fs_heap_enter();
    else if (key.gate == WK_SELECTOR) AcquireSRWLockExclusive(&fs_channel_select_lock);
    else AcquireSRWLockExclusive(&((WkFsChannel *)key.channel)->lock);
}

static void wk_exec_unlock(WkWaitKey key) {
    if (!wk_fs_gate(key)) wk_exec_note(wk_fs_contract());
    else if (key.gate == WK_GRAPH) fs_heap_leave();
    else if (key.gate == WK_SELECTOR) ReleaseSRWLockExclusive(&fs_channel_select_lock);
    else ReleaseSRWLockExclusive(&((WkFsChannel *)key.channel)->lock);
}

static WkWait wk_exec_wait_locked(WkWaitKey key, WkU32 ms) {
    WkWait wait = {WK_WAIT_FAULT, wk_fs_contract()};
    if (!wk_fs_gate(key)) return wait;
    wait.status = wk_ok();
    if (key.gate == WK_SELECTOR) {
        if (SleepConditionVariableSRW(&fs_channel_select_cv, &fs_channel_select_lock, ms, 0)) {
            wait.tag = WK_WOKEN;
        } else {
            fs_dword code = GetLastError();
            if (code == 1460u) wait.tag = WK_TIMEOUT; /* ERROR_TIMEOUT */
            else wait.status = wk_fault(WK_SITE_WAIT, WK_WIN32, (WkU32)code, 1);
        }
    } else {
        /* A single G or C acquisition, never paired C, never recursive G.
         * One FS polling quantum, not a user timeout or a notification. */
        wk_exec_unlock(key);
        if (ms) Sleep(1);
        wk_exec_lock(key);
        wait.tag = WK_TIMEOUT;
    }
    return wait;
}

static WkStatus wk_exec_wake_locked(WkWaitKey key) {
    if (!wk_fs_gate(key)) return wk_fs_contract();
    if (key.gate == WK_SELECTOR) WakeAllConditionVariable(&fs_channel_select_cv);
    return wk_ok(); /* G and C poll; no sleeping queue to signal */
}

static WkStatus wk_exec_grow_before_block(void) {
    /* One physical thread per ready dispatch; no pool or queue. */
    return wk_exec_init();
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
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    if (t->serial || f->observed_i32) return 0;
#endif
#if defined(WANG_FS_CASE_V1)
    if (t->case_epoch) return 0;
#endif
    return wk_resume_plan(f->sites, f->targets, f->edges, f->slots) == WK_CAPTURED_PLAN &&
           f->pc >= 1 && f->pc <= f->sites;
}

static int wk_fs_delivered_locked(WkWork work) {
    if (!wk_fs_join_locked(work)) return 0;
    WkFrame *f = work.frame;
    WkInput input = wk_join_input(WK_CAPTURED_PLAN, f->sites, f->pc, f->delivery);
    return input == WK_JOIN_TRUE || input == WK_JOIN_FALSE;
}

/* The exact activation and the physical HANDLE saved at initial G
 * acquisition must be held by the caller through leave, including faults.
 * This frozen signature cannot itself authenticate that HANDLE or detect
 * replay of a copied activation. No new TLS slot, global physical list,
 * use of T.ctx, or reinterpretation of a return as proof of retirement. */
static int wk_fs_lease_locked(const WkActivation *activation) {
    return activation->role == WK_JOIN && activation->worker_id >= 2 &&
        wk_fs_join_locked(activation->work) &&
        activation->work.task->thread &&
        activation->work.task->worker_id == activation->worker_id &&
        activation->work.frame->pc == activation->pc;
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

static WkStatus wk_exec_enter(WkActivation *activation) {
    if (!activation || activation->open) return wk_fs_contract();
    WkTask *current;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK) return status;
    if (current) return wk_fs_contract(); /* never clear somebody else's TLS */

    fs_heap_enter();
    int valid = wk_fs_lease_locked(activation) && wk_fs_delivered_locked(activation->work);
    fs_heap_leave();
    if (!valid) return wk_fs_contract();

    WkTask *expected = activation->work.task;
    if (!TlsSetValue(fs_task_tls, expected)) return wk_fs_last(WK_SITE_TLS_SET);
    status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK && current == expected) {
        activation->open = 1;
        return status;
    }

    /* The slot was empty and we installed it. Preserve a read failure
     * before secondary rollback failure. Never call leave on failed enter.
     * Failure is NOT proof of a successful rollback. A later shell needs
     * positive evidence of clean TLS before any release-only path. */
    if (status.site == WK_SITE_OK) status = wk_fault(WK_SITE_TLS_SET, WK_INTERNAL, 0, 0);
    wk_exec_note(status);
    WkStatus cleanup = wk_fs_clear();
    if (cleanup.site != WK_SITE_OK) wk_exec_note(cleanup);
    return status;
}

static WkStatus wk_exec_leave(WkActivation *activation, int *cancel_pending) {
    if (cancel_pending) *cancel_pending = 0;
    if (!activation || !activation->open) return wk_fs_contract();
    activation->open = 0;
    WkTask *current;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK) return status;
    if (!current || current != activation->work.task) return wk_fs_contract();

    fs_heap_enter();
    /* A consumed delivery is WAITING now. Do not consume again, re-arm,
     * detach, mutate the shared token or synthesize a cancellation from a
     * TLS fault. Resample under G at the eventual terminal/re-arm decision. */
    if (!cancel_pending || !wk_fs_lease_locked(activation))
        status = wk_fs_contract();
    else
        *cancel_pending = wk_cancel_requested_locked(current);
    fs_heap_leave();

    WkStatus cleanup = wk_fs_clear();
    if (status.site != WK_SITE_OK && cleanup.site != WK_SITE_OK) {
        wk_exec_note(status);
        wk_exec_note(cleanup);
    }
    return wk_first_status(status, cleanup);
}

/* Future worker shell prerequisite: this is the sole physical receiver,
 * not a public entry. The caller of CreateThread holds G until publishing
 * HANDLE and logical ID. The receiver crosses that G BEFORE touching F.
 * wk_run must authenticate the transfer and retain its own exact HANDLE
 * and unique stack lease under G before entry. It is intentionally not
 * defined by this adapter. After transfer neither pointer is safe to use. */
static fs_dword wk_fs_join_thread(fs_ptr raw) {
    fs_heap_enter();
    WkFrame *frame = (WkFrame *)raw;
    WkWork work = {WK_RESUME, frame->task, frame};
    WkI64 id = work.task->worker_id;
    fs_heap_leave();
    wk_run(work, id);
    return 0;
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

/* Single ready handoff, G held. No queue, no TLS installation by proxy.
 * If CreateThread fails no OS handle or execution right was obtained.
 * Only the submitter of a rejected handoff still owns F and Prepared. */
static WkSubmission wk_exec_submit_locked(WkWork work, WkPrepared *prepared) {
    WkSubmission out = {0, wk_fs_contract()};
    if (!prepared || prepared->kind != WK_RESUME || prepared->node ||
        fs_task_tls == 0xffffffffu || !wk_fs_delivered_locked(work) ||
        work.task->thread || fs_next_worker_id < 2 ||
        fs_next_worker_id == 0x7fffffffffffffffll) return out;

    fs_handle handle = CreateThread(0, 0, (fs_ptr)wk_fs_join_thread, work.frame, 0, 0);
    if (!handle) {
        out.status = wk_fs_last(WK_SITE_THREAD);
        return out;
    }
    /* No fallible step after transfer. An accepted HANDLE is not a
     * license to close it here; the graph still owns its logical ticket. */
    work.task->thread = handle;
    work.task->worker_id = fs_next_worker_id++;
    prepared->kind = WK_NO_WORK;
    out.accepted = 1;
    out.status = wk_ok();
    return out;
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
