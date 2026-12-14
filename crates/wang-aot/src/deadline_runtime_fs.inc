/* Private Win64 timer reactor used only by the in-tree PE runtime. */
#include "deadline_queue.inc"

#define FS_DEADLINE_MAX_COUNT 256
#define FS_DEADLINE_MAX_DELAY 60000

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
    if (delay < 0 || delay > FS_DEADLINE_MAX_DELAY) return 0;
    FsTaskRec *task = (FsTaskRec *)wang_rt_alloc(sizeof(FsTaskRec));
    if (task == 0) return 0;
    FsDeadline *deadline = (FsDeadline *)wang_rt_alloc(sizeof(FsDeadline));
    if (deadline == 0) {
        wang_rt_free(task);
        return 0;
    }
    wang_memset(task, 0, sizeof(*task));
    deadline->task = task;
    fs_heap_enter();
    /* A timer can be the very first Task and captured by a resume. */
    if (fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    if (fs_task_tls == 0xffffffffu) goto refuse;
    fs_u64 now = GetTickCount64();
    int admitted = fs_deadline_active < FS_DEADLINE_MAX_COUNT;
    if (admitted && fs_deadline_signal == 0) {
        fs_deadline_join_stopped();
        fs_deadline_signal = CreateEventA(0, 0, 0, 0);
        if (fs_deadline_signal != 0) {
            fs_deadline_thread = CreateThread(0, 0, (fs_ptr)fs_deadline_run, 0, 0, 0);
            if (fs_deadline_thread == 0) {
                CloseHandle(fs_deadline_signal);
                fs_deadline_signal = 0;
            }
        }
        admitted = fs_deadline_signal != 0;
    }
    fs_u64 max = ~(fs_u64)0;
    deadline->link.due_ms = now > max - (fs_u64)delay ? max : now + (fs_u64)delay;
    FsTaskRec *parent = fs_cur_task();
    if (parent != 0 && !parent->detached) {
        task->parent = parent;
        ++parent->children;
    }
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    if (!admitted) {
        /* Publish a failed task, not a zero/forged handle or a worker lease.
         * This record remains joinable exactly like VM admission failure. */
        task->body_failed = 1;
        FsResume *ready = 0;
        fs_task_finish(task, &ready);
        fs_heap_leave();
        wang_rt_free(deadline);
        fs_dispatch_resumes(ready);
        return (fs_i64)(fs_size_t)task;
    }
    ++fs_deadline_active;
    ++fs_pending_workers;
    int changed = wang_deadline_push(&fs_deadlines, &deadline->link);
    /* Inherited cancellation may already have notified the previous queue
     * state; even a newly cancelled tail must now wake the reactor. */
    if (changed || fs_task_cancel_requested(task)) SetEvent(fs_deadline_signal);
    fs_heap_leave();
    return (fs_i64)(fs_size_t)task;
refuse:
    fs_heap_leave();
    wang_rt_free(deadline);
    wang_rt_free(task);
    return 0;
}
