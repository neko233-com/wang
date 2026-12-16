/* Standalone test-only Win64 COFF. Pair exclusively with the separate checked
 * expiry-authored entry and an independently measured x64 stack object. */
#if !defined(_MSC_VER) || !defined(_M_X64)
#error native authored expiry probe requires Win64 MSVC
#endif
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE 1
#define WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT 1
#define WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE 1
#define WANG_PRIVATE_AUTHORED_EXPIRY_PROBE 1
#define FS_AUTHORED_ROLE(name) wang_typed_deadline_expiry_fixture_##name
#include "../../src/runtime.c"

static struct {
    fs_handle armed;
    fs_handle worker_handle, timer_handle, timer_event;
    fs_u64 worker_birth, timer_epoch;
    fs_dword worker_tid, timer_tid;
    FsResume *frame;
    FsTaskRec *child;
    int published, worker_closed, timer_closed, bad;
} expiry;

/* These observers run under G only after the real reaper has accepted a
 * receipt from its original waiting and closing of the original handles. */
static void fs_authored_expiry_worker_closed(fs_u64 birth, fs_handle thread, fs_dword tid) {
    if (!expiry.published || birth != expiry.worker_birth) return;
    if (expiry.worker_closed || thread != expiry.worker_handle || tid != expiry.worker_tid)
        expiry.bad = 1;
    else expiry.worker_closed = 1;
}

static void fs_authored_expiry_timer_closed(const FsDeadlineRetirement *claim,
    const FsDeadlinePhysical *fact) {
    if (!expiry.published || claim->epoch != expiry.timer_epoch) return;
    if (expiry.timer_closed || claim->thread != expiry.timer_handle ||
        claim->event != expiry.timer_event || claim->tid != expiry.timer_tid ||
        !fact->signaled || !fact->event_closed || !fact->thread_closed)
        expiry.bad = 1;
    else expiry.timer_closed = 1;
}

static int expiry_dormant_locked(FsResume *frame, FsTaskRec *child) {
    return frame && child && !frame->worker && frame->task == &fs_typed_probe.task &&
        frame->dormant_link == &fs_dormant_resumes && fs_dormant_resumes == frame &&
        !frame->next_dormant && frame->target_link == &child->waiters &&
        child->waiters == frame && !frame->next && !child->done &&
        child->parent == &fs_typed_probe.task && fs_typed_probe.task.children == 1 &&
        !fs_task_cancel_requested(&fs_typed_probe.task) && !fs_typed_probe.invalid &&
        fs_typed_probe.starts == 1 && !fs_typed_probe.ready_claims && !fs_typed_probe.bodies &&
        fs_deadline_active == 1 && fs_deadlines && !fs_deadlines->next &&
        ((FsDeadline *)fs_deadlines)->task == child;
}

/* The worker calls this after publishing TAIL and after giving up its frame.
 * A distinct manual-reset event reports what was observed; it can never
 * consume the real reactor's auto-reset wake. The root is the only waiter. */
static void fs_resume_probe_tail(FsResumeWorker *worker) {
    fs_handle signal = 0;
    fs_heap_enter();
    FsResume *frame = fs_typed_probe.frame;
    FsTaskRec *child = fs_typed_probe.child;
    if (!expiry.published && expiry.armed && expiry_dormant_locked(frame, child) &&
        worker->phase == FS_RESUME_WORKER_TAIL && worker->thread && worker->birth &&
        worker->birth == fs_typed_probe.start_birth && worker->tid == GetCurrentThreadId() &&
        fs_deadline_retirement.thread && fs_deadline_retirement.tid && fs_deadline_retirement.epoch &&
        fs_deadline_signal && !fs_deadline_retirement.fault && !fs_deadline_retirement.claimed &&
        !fs_deadline_retirement.event && worker->tid != fs_deadline_retirement.tid &&
        worker->thread != fs_deadline_retirement.thread) {
        expiry.frame = frame;
        expiry.child = child;
        expiry.worker_handle = worker->thread;
        expiry.worker_tid = worker->tid;
        expiry.worker_birth = worker->birth;
        expiry.timer_handle = fs_deadline_retirement.thread;
        expiry.timer_tid = fs_deadline_retirement.tid;
        expiry.timer_epoch = fs_deadline_retirement.epoch;
        expiry.timer_event = fs_deadline_signal;
        expiry.published = 1;
        signal = expiry.armed;
    }
    fs_heap_leave();
    if (signal && !SetEvent(signal)) {
        fs_heap_enter();
        expiry.bad = 1;
        fs_heap_leave();
    }
}
static void fs_resume_probe_claim(FsResumeWorker *worker, fs_u64 birth, fs_handle h, fs_dword tid) {
    (void)worker; (void)birth; (void)h; (void)tid;
}

static int fs_authored_expiry_prepare(void) {
    expiry.armed = CreateEventA(0, 1, 0, 0);
    return expiry.armed != 0;
}

/* Use a real finite wait and then verify the same graph possession again.
 * A stalled or already-elapsed timer fails the test rather than inventing
 * readiness. The zero observation budget changes no clock or terminal fact. */
static int fs_authored_expiry_arm(void) {
    if (!expiry.armed || WaitForSingleObject(expiry.armed, 5000u) != 0) return 0;
    const fs_u64 now = GetTickCount64();
    fs_heap_enter();
    int ok = expiry.published && !expiry.bad && fs_typed_probe.frame == expiry.frame &&
        fs_typed_probe.child == expiry.child && expiry_dormant_locked(expiry.frame, expiry.child) &&
        fs_deadlines->due_ms > now && fs_deadline_retirement.epoch == expiry.timer_epoch &&
        fs_deadline_retirement.thread == expiry.timer_handle && fs_deadline_retirement.tid == expiry.timer_tid &&
        fs_deadline_signal == expiry.timer_event;
    fs_heap_leave();
    return ok;
}

static int fs_authored_expiry_finish(void) {
    fs_heap_enter();
    int exact = expiry.published && !expiry.bad && expiry.worker_closed && expiry.timer_closed &&
        fs_typed_probe.consumed && !fs_typed_probe.invalid && !fs_typed_probe.frame &&
        !fs_typed_probe.ready_claims && !fs_typed_probe.bodies &&
        fs_typed_probe.terminal.status == FS_TYPED_PROBE_CANCELLED &&
        !fs_deadlines && !fs_deadline_active && fs_deadline_physically_empty_locked() &&
        fs_resume_physically_empty_locked();
    fs_handle event = exact ? expiry.armed : 0;
    if (exact) expiry.armed = 0;
    fs_heap_leave();
    /* No worker can still access this unrelated evidence event after the
     * original wait-and-close receipt above. Close it exactly once. */
    return event && CloseHandle(event);
}

#include "../../src/typed_deadline_authored_entry_fs.inc"
