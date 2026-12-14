/* Only linked into private self-link proofs. The code object contains the
 * real Wang test main and functions. No replacement reporter or task body. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_CASE_OWNER_PROBE 1
static void wang_probe_receive_boundary(void);
#define wang_task_ctx_new probe_alloc
#define wang_task_spawn probe_spawn
#include "../../src/runtime.c"
#undef wang_task_ctx_new
#undef wang_task_spawn

/* B: blocked worker, I: blocked initializer, S: held past the deadline,
 * A/D: injected allocation/dispatch rejection, W: worker-local failure. */
static char mode;
static fs_handle release;
static FsTaskRec *observed;
static fs_ptr rejected;
static int bad, rolled_back;

static int invalid(void) {
    static const char error[] = "private case invariant failed\n";
    fs_write_to(FS_STD_ERROR, error, sizeof(error) - 1);
    return 1;
}

fs_i32 wang_probe_case_begin(void) {
    char arg[2];
    if (GetEnvironmentVariableA("WANG_PRIVATE_CASE_MODE", arg, 2) != 1) return invalid();
    if (!fs_probe_begin(arg[0] == 'S' ? 0 : 5000)) return invalid();
    mode = arg[0];
    observed = 0;
    bad = rolled_back = 0;
    if (mode == 'S') {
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
    if (!handle || !fs_probe_root() || (mode != 'I' && mode != 'B' && mode != 'S')) return handle;
    /* Test rendezvous AFTER real registration, before the source can fail.
     * Do not confuse the generated thunk's entry cancel check with a wait. */
    FsTaskRec *task = (FsTaskRec *)(fs_size_t)handle;
    fs_u64 end = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int parked = observed == task && task->case_epoch == fs_probe_case.epoch && !task->done;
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

/* Only the wrapper's original status is accumulated. The separate stop bit
 * directs the real generated harness to return before resetting the next case. */
fs_i32 wang_probe_case_end(fs_i32 status) {
    fs_u64 epoch = fs_probe_root();
    int result = fs_probe_end(status);
    if (mode == 'S') {
        /* Observation after Stop, not part of the request's deadline. The
         * live worker must not have been manufactured away on expiration. */
        fs_heap_enter();
        int held = result == FS_PROBE_STOP && fs_probe_case.stopped &&
            fs_probe_case.live == 1 && observed && !observed->done;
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
