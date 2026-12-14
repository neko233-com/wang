/* Only linked into private self-link proofs. The code object contains the
 * real Wang test main and functions. No replacement reporter or task body. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_CASE_OWNER_PROBE 1
static void wang_probe_receive_boundary(void);
#define wang_task_ctx_new probe_alloc
#define wang_task_spawn probe_spawn
#define wang_token_new probe_token_new
#define wang_fail probe_fail
#include "../../src/runtime.c"
#undef wang_fail
#undef wang_token_new
#undef wang_task_ctx_new
#undef wang_task_spawn

/* B: blocked worker, I: blocked initializer, S: held past the deadline,
 * A/D: injected allocation/dispatch rejection, W: worker-local failure.
 * L/X: real linked wait, with an unrelated host worker on the same token;
 * only X holds the owned child past a zero-budget deadline. */
static char mode;
static fs_handle release;
static FsTaskRec *observed;
static fs_ptr rejected;
static int bad, rolled_back;
static FsTaskRec *linked_parent, *outside;
static fs_handle outside_release;
static fs_i64 shared_token;
static int outside_waiting, outside_ack, secondary;

static int linked(void) {
    return mode == 'L' || mode == 'X';
}

/* Independent host control only. No mock, global or case test operations.
 * The generated parent/child bodies themselves remain real Wang code. */
static void outside_entry(fs_ptr unused) {
    (void)unused;
    fs_heap_enter();
    outside_waiting = fs_cur_task() && !fs_cur_task()->case_epoch;
    fs_heap_leave();
    int ok = WaitForSingleObject(outside_release, 10000) == 0 && !fs_task_should_stop();
    fs_heap_enter();
    outside_ack = ok;
    fs_heap_leave();
}

static int outside_live_locked(void) {
    return outside_waiting && !outside_ack && outside && !outside->done &&
        !outside->requested && !outside->case_epoch &&
        outside->tok == shared_token && shared_token && !*(fs_i64 *)(fs_size_t)shared_token &&
        fs_probe_external_workers == 1;
}

fs_i64 wang_token_new(void) {
    return linked() && fs_probe_root() == 1 ? shared_token : probe_token_new();
}

/* Inject a second synchronous cleanup diagnostic in the active failure
 * boundary, not after the wrapper has already printed the first. */
void wang_fail(const char *ptr, fs_size_t len) {
    probe_fail(ptr, len);
    if (!linked() || fs_probe_root() != 1) return;
    const char other[] = "cleanup secondary";
    fs_u64 deadline = fs_probe_case.until;
    probe_fail(other, sizeof(other) - 1);
    secondary = wang_test_active && wang_test_failed && fs_probe_case.closing &&
        deadline && deadline == fs_probe_case.until;
}

static int invalid(void) {
    static const char error[] = "private case invariant failed\n";
    fs_write_to(FS_STD_ERROR, error, sizeof(error) - 1);
    return 1;
}

fs_i32 wang_probe_case_begin(void) {
    char arg[2];
    if (GetEnvironmentVariableA("WANG_PRIVATE_CASE_MODE", arg, 2) != 1) return invalid();
    mode = arg[0];
    if (linked() && !fs_probe_case.epoch) {
        /* No root TLS yet: this handled task is outside the new case. */
        outside_release = CreateEventA(0, 1, 0, 0);
        shared_token = probe_token_new();
        if (!outside_release || !shared_token) return invalid();
        outside = (FsTaskRec *)(fs_size_t)probe_spawn(
            (fs_i64)(fs_size_t)outside_entry, 0, shared_token);
        if (!outside) return invalid();
    }
    if (!fs_probe_begin(mode == 'S' || mode == 'X' ? 0 : 5000)) return invalid();
    observed = 0;
    bad = rolled_back = 0;
    if (mode == 'S' || mode == 'X') {
        release = CreateEventA(0, 1, 0, 0);
        if (!release) return invalid();
    }
    return 0;
}

static void wang_probe_receive_boundary(void) {
    FsTaskRec *task = fs_cur_task();
    if (!task) return;
    fs_heap_enter();
    observed = task;
    fs_heap_leave();
    if (release && WaitForSingleObject(release, 5000) != 0) {
        fs_heap_enter();
        bad = 1;
        fs_heap_leave();
    }
}

fs_ptr wang_task_ctx_new(fs_i64 n, fs_i64 a, fs_i64 b, fs_i64 c, fs_i64 d) {
    if (fs_probe_root() == 1 && mode == 'A') return 0;
    return probe_alloc(n, a, b, c, d);
}

fs_i64 wang_task_spawn(fs_i64 entry, fs_i64 ctx, fs_i64 token) {
    if (fs_probe_root() == 1 && mode == 'D') {
        rejected = (fs_ptr)(fs_size_t)ctx;
        return 0;
    }
    fs_i64 handle = probe_spawn(entry, ctx, token);
    if (!handle || !fs_probe_root() ||
            (mode != 'I' && mode != 'B' && mode != 'S' && !linked())) return handle;
    /* Test rendezvous AFTER real registration, before the source can fail.
     * Do not confuse the generated thunk's entry cancel check with a wait. */
    FsTaskRec *task = (FsTaskRec *)(fs_size_t)handle;
    fs_u64 end = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int parked = observed == task && task->case_epoch == fs_probe_case.epoch && !task->done;
        if (linked()) {
            /* Parent's OS execution and callbacks have ended, but the
             * child's terminal publication still owes BOTH tickets. */
            parked = observed && observed->parent == task && !observed->done &&
                observed->case_epoch == 1 && task->case_epoch == 1 && task->tok == shared_token &&
                !task->done && task->children == 1 && task->body_finished && task->case_returned &&
                !task->case_notified && !task->thread && !task->ctx && fs_probe_case.live == 2 &&
                fs_pending_workers == 2 && outside_live_locked();
            if (parked) linked_parent = task;
        }
        int abort = task->done || GetTickCount64() >= end;
        if (!parked && abort) bad = 1;
        fs_heap_leave();
        if (parked || abort) return handle;
        Sleep(1);
    }
}

void wang_probe_case_rollback(fs_i64 ctx) {
    fs_ptr ptr = (fs_ptr)(fs_size_t)ctx;
    if (mode == 'D') {
        if (!ptr || rejected != ptr || rolled_back) {
            bad = 1;
            return;
        }
        rejected = 0;
        rolled_back = 1;
    }
    wang_rt_free(ptr);
}

/* At L's return the outside worker must still be live: waiting for or
 * cancelling it to get to the next case is a test failure. X also requires
 * an actual timeout of the OWNED child, checked before that child's release. */
static int finish_linked(int status, int result) {
    fs_heap_enter();
    FsTaskRec *parent = linked_parent, *child = observed;
    int clean = status == 1 && !bad && secondary && parent && child &&
        outside_live_locked() && !parent->case_epoch && !child->case_epoch &&
        parent->case_returned && child->case_returned && parent->case_notified &&
        child->case_notified && !child->case_notify_parent && !parent->children &&
        parent->child_cancelled && !child->parent && !parent->thread && !child->thread &&
        !parent->ctx && !child->ctx && parent->done && child->done &&
        parent->terminal_cancelled && child->terminal_cancelled &&
        !parent->terminal_failed && !child->terminal_failed &&
        !fs_probe_case.live && fs_pending_workers == 1 &&
        (mode == 'L' ? result == FS_PROBE_FAILED && !fs_probe_case.stopped
                     : result == FS_PROBE_STOP && fs_probe_case.stopped);
    fs_heap_leave();
    if (!clean || !SetEvent(outside_release)) return 0;
    fs_u64 end = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int done = outside->done;
        int ok = done && outside_ack && !outside->thread && !outside->terminal_failed &&
            !outside->terminal_cancelled && !outside->requested && !fs_probe_external_workers &&
            !fs_pending_workers && !*(fs_i64 *)(fs_size_t)shared_token;
        fs_heap_leave();
        if (done) return ok && CloseHandle(outside_release);
        if (GetTickCount64() >= end) return 0;
        Sleep(1);
    }
}

/* Only the wrapper's original status is accumulated. The separate stop bit
 * directs the real generated harness to return before resetting the next case. */
fs_i32 wang_probe_case_end(fs_i32 status) {
    fs_u64 epoch = fs_probe_root();
    int result = fs_probe_end(status);
    if (mode == 'S' || mode == 'X') {
        /* Observation after Stop, not part of the request's deadline. The
         * live worker must not have been manufactured away on expiration. */
        fs_heap_enter();
        int held = result == FS_PROBE_STOP && fs_probe_case.stopped &&
            fs_probe_case.live == (mode == 'X' ? 2 : 1) && observed && !observed->done;
        if (mode == 'X') {
            held = held && linked_parent && !linked_parent->done && observed->parent == linked_parent &&
                observed->case_epoch == epoch && linked_parent->case_epoch == epoch &&
                fs_probe_case.closing && fs_probe_case.budget_ms == 0 && outside_live_locked();
        }
        fs_heap_leave();
        if (!held || !SetEvent(release)) return invalid();
        fs_u64 end = GetTickCount64() + 3000;
        for (;;) {
            fs_heap_enter();
            int quiet = fs_probe_case.live == 0;
            fs_heap_leave();
            if (quiet) break;
            if (GetTickCount64() >= end) return invalid();
            Sleep(1);
        }
        if (!CloseHandle(release)) return invalid();
        release = 0;
    } else if (result == FS_PROBE_STOP) {
        return 1;
    }
    if (linked() && epoch == 1 && !finish_linked(status, result)) return invalid();
    fs_heap_enter();
    int ok = epoch != 0 && !bad && !rejected && !fs_probe_case.live && !fs_pending_workers;
    if (mode == 'I' || ((mode == 'B' || mode == 'S') && epoch == 1)) {
        ok = ok && observed && observed->done && observed->terminal_cancelled &&
            !observed->thread && !observed->case_epoch && !observed->ctx && !observed->parent &&
            (!observed->tok || !*(fs_i64 *)(fs_size_t)observed->tok);
    }
    if (mode == 'D' && epoch == 1) ok = ok && rolled_back;
    fs_heap_leave();
    if (!ok) return invalid();
    return result == FS_PROBE_STOP;
}
