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
#if defined(WANG_PRIVATE_TIMER_PROBE)
static fs_u64 fs_deadline_test_waits;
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
            CloseHandle(fs_deadline_signal);
            fs_deadline_signal = 0;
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
    fs_heap_enter();
    /* A timer can be the very first Task and captured by a resume. */
    if (fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    if (reason == FS_DEADLINE_NONE && fs_deadline_active >= FS_DEADLINE_MAX_COUNT) {
        reason = FS_DEADLINE_CAPACITY;
    }
    if (reason == FS_DEADLINE_NONE && fs_task_tls == 0xffffffffu) {
        reason = FS_DEADLINE_UNAVAILABLE;
    }
    if (reason == FS_DEADLINE_NONE && fs_deadline_signal == 0) {
        fs_deadline_join_stopped();
        fs_deadline_signal = CreateEventA(0, 0, 0, 0);
        if (fs_deadline_signal != 0) {
            fs_deadline_thread = CreateThread(0, 0, (fs_ptr)fs_deadline_run, 0, 0, 0);
            if (fs_deadline_thread == 0) {
                CloseHandle(fs_deadline_signal);
                fs_deadline_signal = 0;
            }
        }
        if (fs_deadline_signal == 0) reason = FS_DEADLINE_UNAVAILABLE;
    }
    FsTaskRec *parent = fs_cur_task();
    /* Record origin before immediate rejection or asynchronous completion.
     * A detached caller is still a worker, not a lexical root. */
    task->root_deadline = parent == 0;
    if (parent != 0 && !parent->detached) {
        task->parent = parent;
        ++parent->children;
    }
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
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
