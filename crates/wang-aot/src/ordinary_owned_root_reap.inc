/* Private Win64 one-shot root/worker custody. Included only by the new probe
 * variant. "Logical" says the typed callback, context and TLS have returned;
 * "reaped" additionally requires this exact thread to signal and our Close
 * to succeed. There is no recovery API, handle reopen, reuse or process claim. */

extern fs_dword GetCurrentProcessId(void);
extern fs_dword GetCurrentThreadId(void);
extern fs_dword GetProcessIdOfThread(fs_handle thread);
extern fs_dword GetThreadId(fs_handle thread);

typedef enum {
    FS_OR_REAP_OK = 0,
    FS_OR_REAP_UNAUTHORIZED,
    FS_OR_REAP_NO_THREAD,
    FS_OR_REAP_DECLINED,
    FS_OR_REAP_HELD
} FsOwnedReapResult;

typedef enum {
    FS_OR_HOLD_NONE = 0,
    FS_OR_HOLD_IDENTITY,
    FS_OR_HOLD_TLS,
    FS_OR_HOLD_GRAPH,
    FS_OR_HOLD_TIMEOUT,
    FS_OR_HOLD_WAIT,
    FS_OR_HOLD_CLOSE
} FsOwnedHoldReason;

typedef struct {
    fs_u64 producer;
    FsTaskRec *task;
    fs_i64 worker_generation;
    fs_handle handle;
    fs_dword worker_tid;
} FsOwnedReapKey;

typedef struct {
    fs_dword root_pid, root_tid;
    FsOwnedReapKey key;
    FsOwnedHoldReason first_hold;
    fs_dword first_os_error;
    int no_thread, controlled_decline;
    int logical, wait_claimed, signaled, close_claimed, closed;
} FsOwnedRootReap;

/* All shared fields are protected by G. The root is the real, initial
 * private host entry, called once; there is no authority renewal via TID. */
static FsOwnedRootReap fs_owned_reap;

static int fs_owned_reap_root_begin(void) {
    fs_dword pid = GetCurrentProcessId(), tid = GetCurrentThreadId();
    fs_heap_enter();
    int ok = pid != 0 && tid != 0 && fs_owned_reap.root_pid == 0;
    if (ok) {
        fs_owned_reap.root_pid = pid;
        fs_owned_reap.root_tid = tid;
    }
    fs_heap_leave();
    return ok;
}

static fs_u64 fs_owned_reap_reserve(void) {
    fs_dword pid = GetCurrentProcessId(), tid = GetCurrentThreadId();
    fs_heap_enter();
    fs_u64 producer = 0;
    if (pid != 0 && tid != 0 && pid == fs_owned_reap.root_pid &&
        tid == fs_owned_reap.root_tid && fs_owned_reap.key.producer == 0) {
        /* One-shot producer identity. Independent of graph worker id and OS
         * tid. Kept even on refusal; this cell has no reusable generation. */
        producer = ++fs_owned_reap.key.producer;
    }
    fs_heap_leave();
    return producer;
}

static void fs_owned_reap_hold_locked(FsOwnedHoldReason why, fs_dword error) {
    if (fs_owned_reap.first_hold == FS_OR_HOLD_NONE) {
        fs_owned_reap.first_hold = why;
        fs_owned_reap.first_os_error = error;
    }
}

static void fs_owned_reap_no_thread(fs_u64 producer, int controlled_decline) {
    fs_heap_enter();
    if (producer != 0 && fs_owned_reap.key.producer == producer &&
        fs_owned_reap.key.handle == 0 && fs_owned_reap.key.task == 0) {
        fs_owned_reap.no_thread = 1;
        fs_owned_reap.controlled_decline = controlled_decline;
    } else {
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
    }
    fs_heap_leave();
}

/* This precheck and adoption straddle the OS creation under the same G. A
 * contradictory cell cannot be overwritten after receiving a second handle. */
static int fs_owned_reap_can_create_locked(fs_u64 producer) {
    if (!producer || producer != fs_owned_reap.key.producer ||
        fs_owned_reap.key.handle || fs_owned_reap.key.task ||
        fs_owned_reap.wait_claimed || fs_owned_reap.no_thread || fs_owned_reap.closed) {
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
        return 0;
    }
    return fs_owned_reap.first_hold == FS_OR_HOLD_NONE;
}

/* Under the same G as CreateThread and registry publication. No task record
 * carries an alias of this handle; even a missing out-TID retains the handle. */
static void fs_owned_reap_adopt_locked(fs_u64 producer, FsTaskRec *task,
                                      fs_handle handle, fs_dword worker_tid) {
    fs_owned_reap.key.handle = handle;
    fs_owned_reap.key.task = task;
    fs_owned_reap.key.worker_tid = worker_tid;
    fs_owned_reap.key.worker_generation = task->worker_id;
    if (producer != fs_owned_reap.key.producer || !producer || !handle ||
        !worker_tid || worker_tid == fs_owned_reap.root_tid) {
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
    }
}

static int fs_owned_reap_worker_locked(FsOrdinaryOwnedStart *start,
                                       fs_dword pid, fs_dword tid) {
    const FsOwnedReapKey *key = &fs_owned_reap.key;
    return pid != 0 && pid == fs_owned_reap.root_pid && tid != 0 &&
        tid == key->worker_tid && key->handle != 0 &&
        start->root_ticket != 0 && start->root_ticket == key->producer &&
        start->task == key->task && start->task->worker_id == key->worker_generation;
}

static fs_dword fs_owned_reap_finish_worker(FsOrdinaryOwnedStart *start,
    fs_dword pid, fs_dword tid, int clean, int entry_failed) {
    FsResume *ready = 0;
    FsTaskRec *task = start->task;
    fs_heap_enter();
    if (!fs_owned_reap_worker_locked(start, pid, tid))
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
    else if (!clean)
        fs_owned_reap_hold_locked(FS_OR_HOLD_TLS, 0);
    else if (fs_task_registry != task || task->registry_next || task->thread ||
        task->done || task->body_finished || task->children || task->parent ||
        task->waiters || fs_pending_workers != 1 || fs_owned_reap.logical)
        fs_owned_reap_hold_locked(FS_OR_HOLD_GRAPH, 0);
    if (fs_owned_reap.first_hold != FS_OR_HOLD_NONE) {
        fs_ordinary_owned_hold(start, clean ? FS_OWNED_HANDLE_UNSETTLED : FS_OWNED_TLS_UNSETTLED);
        fs_heap_leave();
        return 1; /* no logical terminal or pending decrement */
    }
    if (entry_failed) task->body_failed = 1;
    /* User callback and base context are gone, and TLS readback is proved.
     * start is private trampoline bookkeeping, not the user base context. */
    fs_task_finish(task, &ready);
    fs_owned_reap.logical = 1;
    --fs_pending_workers;
    fs_heap_leave();
    wang_rt_free(start);
    fs_dispatch_resumes(ready);
    return 0;
}

static int fs_owned_reap_same_locked(const FsOwnedReapKey *snapshot) {
    const FsOwnedReapKey *key = &fs_owned_reap.key;
    return key->producer == snapshot->producer && key->task == snapshot->task &&
        key->worker_generation == snapshot->worker_generation &&
        key->worker_tid == snapshot->worker_tid && key->handle == snapshot->handle;
}

static FsOwnedReapResult fs_owned_reap_record_hold(FsOwnedHoldReason why, fs_dword error) {
    fs_heap_enter();
    fs_owned_reap_hold_locked(why, error);
    fs_heap_leave();
    return FS_OR_REAP_HELD;
}

/* OK is a physical receipt, not the task business outcome. A proved
 * Failed/Cancelled terminal can also have a successfully reaped worker. */
static FsOwnedReapResult fs_owned_reap_once(fs_dword budget_ms) {
    fs_dword pid = GetCurrentProcessId(), tid = GetCurrentThreadId();
    fs_heap_enter();
    if (!pid || !tid || pid != fs_owned_reap.root_pid || tid != fs_owned_reap.root_tid ||
        !fs_owned_reap.key.producer || fs_owned_reap.wait_claimed || fs_owned_reap.closed ||
        !budget_ms || budget_ms > 3000) {
        fs_heap_leave();
        return FS_OR_REAP_UNAUTHORIZED;
    }
    if (fs_owned_reap.first_hold != FS_OR_HOLD_NONE) {
        fs_heap_leave();
        return FS_OR_REAP_HELD;
    }
    if (fs_owned_reap.no_thread) {
        FsOwnedReapResult outcome = fs_owned_reap.controlled_decline
            ? FS_OR_REAP_DECLINED : FS_OR_REAP_NO_THREAD;
        fs_heap_leave();
        return outcome; /* no OS wait or close */
    }
    FsOwnedReapKey snapshot = fs_owned_reap.key;
    if (!snapshot.task || !snapshot.handle || !snapshot.worker_tid) {
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
        fs_heap_leave();
        return FS_OR_REAP_HELD;
    }
    fs_owned_reap.wait_claimed = 1;
    fs_heap_leave();

    /* The CreateThread handle has stayed in our one root-owned cell. Never
     * reopen by id. Authenticate the same held object outside G. */
    fs_dword actual_pid = GetProcessIdOfThread(snapshot.handle);
    if (actual_pid == 0) return fs_owned_reap_record_hold(FS_OR_HOLD_IDENTITY, GetLastError());
    fs_dword actual_tid = GetThreadId(snapshot.handle);
    if (actual_tid == 0) return fs_owned_reap_record_hold(FS_OR_HOLD_IDENTITY, GetLastError());
    if (actual_pid != pid || actual_tid != snapshot.worker_tid)
        return fs_owned_reap_record_hold(FS_OR_HOLD_IDENTITY, 0);
    fs_dword wait = WaitForSingleObject(snapshot.handle, budget_ms);
    if (wait == 0x102u) return fs_owned_reap_record_hold(FS_OR_HOLD_TIMEOUT, 0);
    if (wait != 0) return fs_owned_reap_record_hold(
        FS_OR_HOLD_WAIT, wait == 0xffffffffu ? GetLastError() : 0);

    fs_heap_enter();
    if (!fs_owned_reap_same_locked(&snapshot)) {
        fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
    } else {
        fs_owned_reap.signaled = 1; /* distinct from logical completion or Close */
        if (!fs_owned_reap.logical || !snapshot.task->done ||
            !snapshot.task->body_finished || fs_pending_workers != 0)
            fs_owned_reap_hold_locked(FS_OR_HOLD_GRAPH, 0);
    }
    if (fs_owned_reap.first_hold != FS_OR_HOLD_NONE) {
        fs_heap_leave();
        return FS_OR_REAP_HELD;
    }
    fs_owned_reap.close_claimed = 1;
    fs_heap_leave();

    /* Sole one-time Close. An ambiguous failure keeps the debt and cannot
     * trigger a blind retry, even if a handle value is later recycled. */
    if (!CloseHandle(snapshot.handle))
        return fs_owned_reap_record_hold(FS_OR_HOLD_CLOSE, GetLastError());
    fs_heap_enter();
    if (fs_owned_reap_same_locked(&snapshot) && fs_owned_reap.close_claimed &&
        fs_owned_reap.first_hold == FS_OR_HOLD_NONE) {
        fs_owned_reap.closed = 1;
        fs_owned_reap.key.handle = 0;
        fs_heap_leave();
        return FS_OR_REAP_OK;
    }
    fs_owned_reap_hold_locked(FS_OR_HOLD_IDENTITY, 0);
    fs_heap_leave();
    return FS_OR_REAP_HELD;
}
