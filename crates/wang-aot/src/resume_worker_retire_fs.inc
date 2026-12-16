/* One physical lease per accepted freestanding resume CreateThread. The frame
 * has its existing logical lifetime; a retired stage need not still own it.
 * Only the graph lock owns these phase/link fields. The OS owns thread exit. */
struct FsResumeWorker {
    FsResume *frame;
    FsResumeWorker *next;
    fs_handle thread;
    fs_u64 birth;
    fs_dword tid;
    int phase;
};

enum { FS_RESUME_WORKER_RUNNING = 1, FS_RESUME_WORKER_TAIL, FS_RESUME_WORKER_CLAIMED,
       FS_RESUME_WORKER_HELD };
#define FS_RESUME_REAP_WAIT_MS 3000u
#define FS_RESUME_REAP_BUDGET 4

typedef enum {
    FS_RESUME_REAP_EMPTY,
    FS_RESUME_REAP_BUSY,
    FS_RESUME_REAP_ROTATED,
    FS_RESUME_REAP_PROGRESS,
    FS_RESUME_REAP_HELD
} FsResumeReap;

static FsResumeWorker *fs_resume_worker_head, *fs_resume_worker_tail;
static FsResumeWorker *fs_resume_worker_claimed, *fs_resume_worker_held;
static fs_size_t fs_resume_worker_debt;
static fs_u64 fs_resume_worker_birth;
static int fs_resume_worker_fault, fs_resume_owner_fault;

#if defined(WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE)
static void fs_resume_probe_tail(FsResumeWorker *);
static void fs_resume_probe_claim(FsResumeWorker *, fs_u64, fs_handle, fs_dword);
static fs_u64 fs_resume_test_signals, fs_resume_test_closes;
#endif
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
static void fs_authored_expiry_worker_closed(fs_u64, fs_handle, fs_dword);
#endif

static int fs_resume_physically_empty_locked(void) {
    return !fs_resume_worker_debt && !fs_resume_worker_fault && !fs_resume_owner_fault &&
        !fs_resume_worker_head && !fs_resume_worker_tail &&
        !fs_resume_worker_claimed && !fs_resume_worker_held;
}

static void fs_resume_quarantine_worker_locked(FsResumeWorker *w) {
    if (w && w->phase == FS_RESUME_WORKER_RUNNING) {
        w->phase = FS_RESUME_WORKER_HELD;
        w->next = fs_resume_worker_held;
        fs_resume_worker_held = w;
    }
}

/* An unproved worker/frame handoff retains logical pending debt. Never
 * release through a guessed TLS or frame owner. */
static void fs_resume_hold_owner_locked(FsResumeWorker *w) {
    fs_resume_owner_fault = 1;
    fs_resume_quarantine_worker_locked(w);
}

static int fs_resume_owns_frame_locked(FsResumeWorker *w, FsResume *frame, fs_dword tid) {
    return w->phase == FS_RESUME_WORKER_RUNNING && w->thread && w->birth &&
        tid && w->tid == tid && w->frame == frame && frame && frame->worker == w;
}

static void fs_resume_queue_tail_locked(FsResumeWorker *w) {
    w->phase = FS_RESUME_WORKER_TAIL;
    w->next = 0;
    if (fs_resume_worker_tail) fs_resume_worker_tail->next = w;
    else fs_resume_worker_head = w;
    fs_resume_worker_tail = w;
}

static void fs_resume_publish_tail(FsResumeWorker *w, fs_u64 birth, fs_dword tid) {
    fs_heap_enter();
    if (w->phase != FS_RESUME_WORKER_RUNNING || w->frame || w->next ||
        !w->thread || !birth || w->birth != birth || !tid || w->tid != tid) {
        fs_resume_worker_fault = 1;
        if (w->frame) fs_resume_owner_fault = 1;
        fs_resume_quarantine_worker_locked(w);
        fs_heap_leave();
        return;
    }
    fs_resume_queue_tail_locked(w);
    fs_heap_leave();
#if defined(WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE)
    fs_resume_probe_tail(w);
#endif
    /* No production reads of either the lease or its former frame after publication. */
}

static FsResumeReap fs_resume_reap_one(fs_dword limit) {
    fs_heap_enter();
    if (fs_resume_worker_fault || fs_resume_owner_fault) {
        fs_heap_leave();
        return FS_RESUME_REAP_HELD;
    }
    if (fs_resume_worker_claimed) {
        fs_heap_leave();
        return FS_RESUME_REAP_BUSY;
    }
    FsResumeWorker *w = fs_resume_worker_head;
    if (!w) {
        FsResumeReap out = fs_resume_physically_empty_locked()
            ? FS_RESUME_REAP_EMPTY : FS_RESUME_REAP_BUSY;
        fs_heap_leave();
        return out;
    }
    fs_handle h = w->thread;
    fs_dword tid = w->tid;
    fs_u64 birth = w->birth;
    if (!h || !tid || !birth || !fs_resume_worker_debt || w->frame ||
        w->phase != FS_RESUME_WORKER_TAIL || ((w == fs_resume_worker_tail) != (w->next == 0))) {
        fs_resume_worker_fault = 1;
        fs_heap_leave();
        return FS_RESUME_REAP_HELD;
    }
    fs_resume_worker_head = w->next;
    if (!fs_resume_worker_head) fs_resume_worker_tail = 0;
    w->next = 0;
    w->phase = FS_RESUME_WORKER_CLAIMED;
    fs_resume_worker_claimed = w;
    fs_heap_leave();

    /* A reused TID cannot authorize reopening or waiting on this thread.
     * The original held handle is the authority. No graph lock over Win32. */
    int poll = !limit || tid == GetCurrentThreadId();
    int owns_thread = GetThreadId(h) == tid;
    fs_dword wait = 0xffffffffu;
    int closed = 0;
    if (owns_thread) {
#if defined(WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE)
        if (!poll) fs_resume_probe_claim(w, birth, h, tid);
#endif
        wait = WaitForSingleObject(h, poll ? 0 : limit);
        if (wait == 0) closed = CloseHandle(h);
    }
    FsOrdinaryReceipt receipt =
        fs_ordinary_classify_receipt(wait, wait == 0, closed, poll, owns_thread);

    fs_heap_enter();
    if (fs_resume_worker_claimed != w || w->phase != FS_RESUME_WORKER_CLAIMED ||
        w->frame || w->next || w->thread != h || w->tid != tid || w->birth != birth ||
        !fs_resume_worker_debt || receipt == FS_ORDINARY_RECEIPT_HELD) {
        /* Preserve the original claim and debt, even if Windows returned
         * Close success but ledger identity contradicted it. Never try again. */
        fs_resume_worker_fault = 1;
        fs_heap_leave();
        return FS_RESUME_REAP_HELD;
    }
    fs_resume_worker_claimed = 0;
    if (receipt == FS_ORDINARY_RECEIPT_REQUEUE) {
        fs_resume_queue_tail_locked(w); /* timeout without a Close: rotate only */
        fs_heap_leave();
        return FS_RESUME_REAP_ROTATED;
    }
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
    fs_authored_expiry_worker_closed(birth, h, tid);
#endif
#if defined(WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE)
    ++fs_resume_test_signals;
    ++fs_resume_test_closes;
#endif
    --fs_resume_worker_debt;
    fs_free_unlocked(w); /* actual signal excludes any original callback still reading it */
    fs_heap_leave();
    return FS_RESUME_REAP_PROGRESS;
}

static void fs_resume_reap_at_dispatch(void) {
    for (int i = 0; i < FS_RESUME_REAP_BUDGET; ++i) {
        FsResumeReap out = fs_resume_reap_one(0);
        if (out != FS_RESUME_REAP_ROTATED && out != FS_RESUME_REAP_PROGRESS) break;
    }
}

static void fs_resume_fail_integrity(void) {
    const char *message = "wang: resumable task worker retirement unproved\n";
    fs_write_to(FS_STD_ERROR, message, wang_strlen(message));
    ExitProcess(1);
}
