/* Private freestanding case-owner proof. Included by runtime.c only in the
 * dedicated C fixture, not the default runtime object. Serial cases, ordinary
 * handled jobs (including a direct scoped child), scalar/channel contexts
 * only. No generated Arc cleanup or production AOT ABI. */
static struct {
    fs_u64 epoch, live, until;
    fs_u32 budget_ms;
    int open, closing, stopped;
} fs_probe_case;
static fs_dword fs_probe_tls = 0xffffffffu;
/* Same gate and interval as physical pending; ordinary host work only.
 * Unknown/detached service work remains a veto, not a cancellation target. */
static fs_i64 fs_probe_external_workers;

static fs_u64 fs_probe_root(void) {
    return fs_probe_tls == 0xffffffffu ? 0 : (fs_u64)(fs_size_t)TlsGetValue(fs_probe_tls);
}

static fs_u64 fs_probe_caller(void) {
    FsTaskRec *caller = fs_cur_task();
    return caller != 0 ? caller->case_epoch : fs_probe_root();
}

/* Called before initialization and before resetting any shared case state.
 * A stopped scope cannot be recycled, even if an old worker later returns. */
static int fs_probe_begin(fs_u32 budget_ms) {
    fs_heap_enter();
    if (fs_cur_task() || fs_probe_case.open || fs_probe_case.stopped ||
        fs_probe_case.epoch == ~(fs_u64)0) {
        fs_heap_leave();
        return 0;
    }
    if (fs_probe_tls == 0xffffffffu) fs_probe_tls = TlsAlloc();
    fs_u64 next = fs_probe_case.epoch + 1;
    if (fs_probe_tls == 0xffffffffu || !TlsSetValue(fs_probe_tls, (fs_ptr)(fs_size_t)next)) {
        fs_probe_case.stopped = 1;
        fs_heap_leave();
        return 0;
    }
    fs_probe_case.epoch = next;
    fs_probe_case.budget_ms = budget_ms;
    fs_probe_case.until = 0;
    fs_probe_case.closing = 0;
    fs_probe_case.open = 1;
    fs_heap_leave();
    return 1;
}

/* All ticket operations share the task publication gate. No historical task
 * registry traversal, task parent, token or observed handle defines ownership. */
static int fs_probe_reserve_locked(FsTaskRec *task) {
    fs_u64 epoch = fs_probe_caller();
    task->case_epoch = 0;
    task->case_returned = task->case_notified = 0;
    task->case_notify_parent = 0;
    if (epoch == 0) return 1;
    if (epoch != fs_probe_case.epoch || !fs_probe_case.open || fs_probe_case.closing) return 0;
    if (task->parent && (task->parent != fs_cur_task() || task->parent->case_epoch != epoch ||
            task->parent->body_finished || task->parent->done)) return 0;
    if (!task->detached) {
        task->case_epoch = epoch;
        ++fs_probe_case.live;
    }
    return 1;
}

static void fs_probe_retire_locked(fs_u64 epoch) {
    if (epoch == 0) return;
    if (!fs_probe_case.live || epoch != fs_probe_case.epoch) {
        fs_probe_case.stopped = 1;
        return;
    }
    --fs_probe_case.live;
}

/* A worker may return without publishing, or publish before returning from
 * its final dispatch. Neither fact alone releases its invocation ticket.
 * The links are only the terminals published by THIS batch, not a traversal
 * of live parents. All callbacks finished before we reacquired the gate. */
static void fs_probe_return_locked(FsTaskRec *task, fs_u64 epoch, int published_here) {
    if (task->case_returned || !epoch || task->case_epoch != epoch) {
        fs_probe_case.stopped = 1;
        return;
    }
    task->case_returned = 1;
    while (task) {
        FsTaskRec *next = 0;
        if (published_here) {
            if (!task->done || task->case_notified || task->case_epoch != epoch) {
                fs_probe_case.stopped = 1;
                return;
            }
            next = task->case_notify_parent;
            task->case_notify_parent = 0;
            task->case_notified = 1;
        }
        if (task->done && task->case_returned && task->case_notified) {
            task->case_epoch = 0;
            fs_probe_retire_locked(epoch);
        }
        task = next;
    }
}

static int fs_probe_cancelled_locked(const FsTaskRec *task) {
    return task->case_epoch != 0 &&
        (task->case_epoch != fs_probe_case.epoch || fs_probe_case.closing);
}

/* First synchronous failure seals admission immediately, not at test return.
 * The worker's own bit and any externally supplied token are untouched. */
static void fs_probe_seal_locked(void) {
    if (!fs_probe_case.closing) {
        fs_probe_case.closing = 1;
        fs_probe_case.until = GetTickCount64() + fs_probe_case.budget_ms;
    }
}

/* Do not read or write the synchronous case's diagnostic from a worker.
 * A test worker that calls the non-checked failure hook still fails locally.
 * Ordinary non-test programs have no active private scope. */
static int fs_probe_worker_error(const char *ptr, fs_size_t len) {
    FsTaskRec *task = fs_cur_task();
    if (!task) return 0;
    fs_heap_enter();
    int test = fs_probe_case.open;
    int first = test && !task->body_failed;
    if (first) task->body_failed = 1;
    fs_heap_leave();
    if (first) {
        fs_write_to(FS_STD_ERROR, "wang: task panic: ", 18);
        fs_write_to(FS_STD_ERROR, ptr, len);
        fs_write_to(FS_STD_ERROR, "\n", 1);
    }
    return test;
}

enum { FS_PROBE_OK, FS_PROBE_FAILED, FS_PROBE_STOP };

/* Called after the actual test wrapper has reported the case exactly once.
 * Successful cases keep normal global drain. On error wait only for tickets
 * belonging to this epoch. Unisolated residual work vetoes reuse, never
 * becomes ours and is never cancelled or waited out here. */
static int fs_probe_end(int status) {
    fs_u64 epoch = fs_probe_root();
    if (!epoch) return FS_PROBE_STOP;
    if (status == 0) wang_task_drain();
    for (;;) {
        fs_heap_enter();
        int quiet = fs_probe_case.live == 0;
        int invalid = !fs_probe_case.open || epoch != fs_probe_case.epoch ||
            (status != 0) != fs_probe_case.closing || fs_probe_case.stopped;
        int expired = status && !quiet && GetTickCount64() >= fs_probe_case.until;
        if (invalid || quiet || expired) {
            /* Only a quiet epoch can have residual unknown work. Pending
             * ordinary epoch-zero workers are neither debt nor a veto. */
            int residual = quiet && (fs_pending_workers != fs_probe_external_workers ||
                fs_deadline_signal != 0 || fs_deadline_thread != 0);
            int unsafe = invalid || expired || residual;
            if (!TlsSetValue(fs_probe_tls, (fs_ptr)0)) unsafe = 1;
            fs_probe_case.stopped = unsafe;
            if (!unsafe) fs_probe_case.open = 0;
            fs_heap_leave();
            if (!unsafe) return status;
            const char *note = expired ? "case cleanup timed out; stopped\n" : "case not isolated; stopped\n";
            fs_write_to(FS_STD_ERROR, note, wang_strlen(note));
            return FS_PROBE_STOP;
        }
        fs_heap_leave();
        Sleep(1);
    }
}
