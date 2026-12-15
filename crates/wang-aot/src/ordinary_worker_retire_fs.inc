/* Default freestanding Win64 ordinary CreateThread lifetime only.
 * The graph lock owns the lease and its links. Join sees logical terminal,
 * not this queue. Resumable frames and the deadline service have other owners. */
extern fs_dword GetThreadId(fs_handle);
extern fs_dword GetCurrentThreadId(void);

enum {
    FS_ORDINARY_LEASE_RUNNING = 1,
    FS_ORDINARY_LEASE_QUEUED,
    FS_ORDINARY_LEASE_CLAIMED,
    FS_ORDINARY_LEASE_RETIRED
};
#define FS_ORDINARY_WAIT_MS 3000u
#define FS_ORDINARY_REAP_BUDGET 4
typedef enum {
    FS_ORDINARY_REAP_EMPTY,
    FS_ORDINARY_REAP_PROGRESS,
    FS_ORDINARY_REAP_BUSY,
    FS_ORDINARY_REAP_HELD
} FsOrdinaryReap;
typedef enum {
    FS_ORDINARY_RECEIPT_HELD,
    FS_ORDINARY_RECEIPT_REQUEUE,
    FS_ORDINARY_RECEIPT_SETTLED
} FsOrdinaryReceipt;

static FsTaskRec *fs_ordinary_head, *fs_ordinary_tail;
static FsTaskRec *fs_ordinary_claimed;
static fs_size_t fs_ordinary_debt;
static fs_u64 fs_ordinary_last_birth;
static int fs_ordinary_fault;

#if defined(WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE)
/* Test-only synchronization; neither notification authorizes a Close. */
static void fs_ordinary_probe_tail(FsTaskRec *);
static void fs_ordinary_probe_claim(FsTaskRec *, fs_u64, fs_handle, fs_dword);
static fs_u64 fs_ordinary_test_waits, fs_ordinary_test_closes, fs_ordinary_test_detached_frees;
#endif

static int fs_ordinary_physically_empty_locked(void) {
    return !fs_ordinary_debt && !fs_ordinary_head && !fs_ordinary_tail &&
        !fs_ordinary_claimed && !fs_ordinary_fault;
}

static void fs_ordinary_enqueue_locked(FsTaskRec *t) {
    t->ordinary.phase = FS_ORDINARY_LEASE_QUEUED;
    t->ordinary.next = 0;
    if (fs_ordinary_tail) fs_ordinary_tail->ordinary.next = t;
    else fs_ordinary_head = t;
    fs_ordinary_tail = t;
}

/* Pure classification also covers the probe's hypothetical receipts: only
 * a nonblocking, no-close timeout is a reversible observation. */
static FsOrdinaryReceipt fs_ordinary_classify_receipt(fs_dword waited, int attempted,
                                                      int closed, int polled, int own) {
    if (!own) return FS_ORDINARY_RECEIPT_HELD;
    if (waited == 0 && attempted && closed) return FS_ORDINARY_RECEIPT_SETTLED;
    if (waited == 0x102u && !attempted && !closed && polled)
        return FS_ORDINARY_RECEIPT_REQUEUE;
    return FS_ORDINARY_RECEIPT_HELD;
}

static FsOrdinaryReap fs_ordinary_reap_one(fs_dword limit) {
    fs_heap_enter();
    if (fs_ordinary_fault) {
        fs_heap_leave();
        return FS_ORDINARY_REAP_HELD;
    }
    if (fs_ordinary_claimed) {
        fs_heap_leave();
        return FS_ORDINARY_REAP_BUSY;
    }
    FsTaskRec *t = fs_ordinary_head;
    if (!t) {
        FsOrdinaryReap out = fs_ordinary_physically_empty_locked()
            ? FS_ORDINARY_REAP_EMPTY : FS_ORDINARY_REAP_BUSY;
        fs_heap_leave();
        return out;
    }
    fs_handle thread = t->ordinary.thread;
    fs_dword tid = t->ordinary.tid;
    fs_u64 birth = t->ordinary.birth;
    if (!fs_ordinary_debt || !thread || !tid || !birth ||
        t->ordinary.phase != FS_ORDINARY_LEASE_QUEUED ||
        ((t == fs_ordinary_tail) != (t->ordinary.next == 0))) {
        fs_ordinary_fault = 1;
        fs_heap_leave();
        return FS_ORDINARY_REAP_HELD;
    }
    fs_ordinary_head = t->ordinary.next;
    if (!fs_ordinary_head) fs_ordinary_tail = 0;
    t->ordinary.next = 0;
    t->ordinary.phase = FS_ORDINARY_LEASE_CLAIMED;
    fs_ordinary_claimed = t;
    fs_heap_leave();

    /* No heap/graph lock, no reopened thread and no tid alone. If Windows
     * has reused the numeric tid, a zero probe can still prove old exit
     * without ever blocking on this thread. */
    int poll = limit == 0 || tid == GetCurrentThreadId();
    int owns_thread = GetThreadId(thread) == tid;
    fs_dword waited = 0xffffffffu;
    int attempted = 0, closed = 0;
    if (owns_thread) {
#if defined(WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE)
        if (!poll) fs_ordinary_probe_claim(t, birth, thread, tid);
#endif
        waited = WaitForSingleObject(thread, poll ? 0 : limit);
        if (waited == 0) {
            attempted = 1;
            closed = CloseHandle(thread);
        }
    }
    FsOrdinaryReceipt receipt =
        fs_ordinary_classify_receipt(waited, attempted, closed, poll, owns_thread);

    fs_heap_enter();
    if (fs_ordinary_claimed != t || !fs_ordinary_debt ||
        t->ordinary.phase != FS_ORDINARY_LEASE_CLAIMED ||
        t->ordinary.thread != thread || t->ordinary.tid != tid || t->ordinary.birth != birth) {
        /* If the OS returned Close success, even a contradictory ledger must
         * never issue another Close. Keep the claimed slot unusable. */
        fs_ordinary_fault = 1;
        fs_heap_leave();
        return FS_ORDINARY_REAP_HELD;
    }
    if (receipt == FS_ORDINARY_RECEIPT_HELD) {
        fs_ordinary_fault = 1; /* preserve handle, immutable owner and debt */
        fs_heap_leave();
        return FS_ORDINARY_REAP_HELD;
    }
    if (receipt == FS_ORDINARY_RECEIPT_REQUEUE) {
        fs_ordinary_claimed = 0;
        fs_ordinary_enqueue_locked(t);
        FsOrdinaryReap out = fs_ordinary_fault ? FS_ORDINARY_REAP_HELD : FS_ORDINARY_REAP_BUSY;
        fs_heap_leave();
        return out;
    }
    t->ordinary.thread = 0;
    t->ordinary.phase = FS_ORDINARY_LEASE_RETIRED;
    fs_ordinary_claimed = 0;
#if defined(WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE)
    ++fs_ordinary_test_waits;
    ++fs_ordinary_test_closes;
#endif
    if (t->detached) {
        /* Detached t is not in the registry, has no parent/observer, and
         * dispatch is over. No worker can still read it after the signal. */
        fs_free_unlocked(t);
#if defined(WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE)
        ++fs_ordinary_test_detached_frees;
#endif
    }
    --fs_ordinary_debt;
    FsOrdinaryReap out = fs_ordinary_fault ? FS_ORDINARY_REAP_HELD : FS_ORDINARY_REAP_PROGRESS;
    fs_heap_leave();
    return out;
}

static void fs_ordinary_publish_tail(FsTaskRec *t, fs_u64 birth, fs_dword tid) {
    fs_heap_enter();
    if (!birth || !tid || t->ordinary.phase != FS_ORDINARY_LEASE_RUNNING ||
        !t->ordinary.thread || t->ordinary.birth != birth || t->ordinary.tid != tid ||
        !t->body_finished || t->ordinary.next) {
        fs_ordinary_fault = 1;
        fs_heap_leave();
        return;
    }
    fs_ordinary_enqueue_locked(t);
    fs_heap_leave();
#if defined(WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE)
    fs_ordinary_probe_tail(t);
#endif
    /* No production dereference of t or further scheduler work after the handoff. */
}

static void fs_ordinary_fail_drain(void) {
    const char *msg = "wang: ordinary task worker retirement unproved\n";
    fs_write_to(FS_STD_ERROR, msg, wang_strlen(msg));
    ExitProcess(1);
}
