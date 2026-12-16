/* Private freestanding custody witness. No source VM, shell or network. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TIMER_PROBE 1
#define WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE 1
#define WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE 1
#include "../../src/runtime.c"

#define REQUIRE(ok) do { if (!(ok)) return __LINE__; } while (0)
#define PROBE_BOUND 8000u

/* Existing worker reaper counters are sufficient. Do not hold workers in
 * these test hooks; even the fixture parks only a frame. */
static void fs_resume_probe_tail(FsResumeWorker *w) { (void)w; }
static void fs_resume_probe_claim(FsResumeWorker *w, fs_u64 birth, fs_handle h, fs_dword tid) {
    (void)w; (void)birth; (void)h; (void)tid;
}

static int expect_parked(fs_u64 first_birth, fs_u64 first_signal, fs_u64 first_close) {
    fs_u64 begin = GetTickCount64();
    do {
        if (fs_resume_reap_one(0) == FS_RESUME_REAP_HELD) return 0;
        fs_heap_enter();
        FsResume *f = fs_typed_probe.frame;
        FsTaskRec *child = fs_typed_probe.child;
        int parked = f && child && !f->worker && f->pc == 1 &&
            f->delivery == FS_RESUME_WAITING && f->dormant_link && f->target_link &&
            fs_dormant_resumes == f && child->waiters == f && !child->done &&
            child->parent == &fs_typed_probe.task && fs_task_registry == 0 &&
            !fs_typed_probe.gate_open && fs_deadline_active == 1 && fs_pending_workers == 2 &&
            fs_typed_probe.starts == 1 && fs_typed_probe.start_birth == first_birth &&
            fs_typed_probe.start_tid && fs_typed_probe.start_tid != GetCurrentThreadId() &&
            !fs_typed_probe.ready_claims && !fs_typed_probe.bodies &&
            fs_resume_physically_empty_locked() && fs_resume_test_signals == first_signal &&
            fs_resume_test_closes == first_close;
        fs_heap_leave();
        if (parked) return 1;
        Sleep(1); /* Root fixture only; no worker or continuation waits here. */
    } while (GetTickCount64() - begin < PROBE_BOUND);
    return 0;
}

static int expect_released_with_debt(void) {
    fs_u64 begin = GetTickCount64();
    do {
        fs_heap_enter();
        int released = fs_typed_probe.released && !fs_typed_probe.frame &&
            (!fs_resume_physically_empty_locked() || !fs_deadline_physically_empty_locked());
        fs_heap_leave();
        if (released) return 1;
        Sleep(1);
    } while (GetTickCount64() - begin < PROBE_BOUND);
    return 0;
}

static int retire_exact_probe(void) {
    fs_u64 begin = GetTickCount64();
    do {
        if (fs_resume_reap_one(0) == FS_RESUME_REAP_HELD ||
            fs_deadline_reap_idle() == FS_DEADLINE_REAP_HELD) return 0;
        fs_heap_enter();
        int quiet = !fs_pending_workers && !fs_dormant_resumes && !fs_live_resume &&
            !fs_deadline_active && fs_resume_physically_empty_locked() &&
            fs_deadline_physically_empty_locked();
        fs_heap_leave();
        if (quiet) return 1;
        Sleep(1);
    } while (GetTickCount64() - begin < PROBE_BOUND);
    return 0;
}

static int exercise(fs_i32 capture, int cancel, int status, FsDeadlineReason reason) {
    fs_u64 birth = fs_resume_worker_birth, epoch = fs_deadline_retirement.epoch;
    fs_u64 worker_signals = fs_resume_test_signals, worker_closes = fs_resume_test_closes;
    fs_u64 timer_signals = fs_deadline_test_signaled, events = fs_deadline_test_event_closes;
    fs_u64 timer_closes = fs_deadline_test_thread_closes;
    int armed = capture >= 0;
    REQUIRE(fs_typed_probe_start(capture, armed));
    if (armed) {
        REQUIRE(expect_parked(birth + 1, worker_signals + 1, worker_closes + 1));
        if (cancel) {
            /* Exact root is owned by this fixture and never exported to Wang.
             * Exercise the existing graph-gated request and dormant unlink. */
            REQUIRE(wang_task_cancel((fs_i64)(fs_size_t)&fs_typed_probe.task) == 1);
        }
        REQUIRE(fs_typed_probe_open_gate());
    }
    REQUIRE(expect_released_with_debt());
    FsTypedProbePacket out = { -9, -111, FS_DEADLINE_CAPACITY };
    REQUIRE(!fs_typed_probe_take(&out));
    REQUIRE(out.status == -9 && out.result == -111 && out.reason == FS_DEADLINE_CAPACITY);
    REQUIRE(retire_exact_probe());

    fs_u64 workers = cancel ? 1u : 2u;
    REQUIRE(fs_resume_worker_birth == birth + workers);
    REQUIRE(fs_resume_test_signals == worker_signals + workers);
    REQUIRE(fs_resume_test_closes == worker_closes + workers);
    REQUIRE(fs_deadline_retirement.epoch == epoch + (fs_u64)armed);
    REQUIRE(fs_deadline_test_signaled == timer_signals + (fs_u64)armed);
    REQUIRE(fs_deadline_test_event_closes == events + (fs_u64)armed);
    REQUIRE(fs_deadline_test_thread_closes == timer_closes + (fs_u64)armed);
    REQUIRE(!fs_task_registry && !fs_typed_probe.legacy_calls && !fs_typed_probe.invalid);
    REQUIRE(fs_typed_probe.starts == 1 && fs_typed_probe.ready_claims == !cancel);
    if (!cancel) {
        REQUIRE(fs_typed_probe.ready_birth == birth + 2);
        REQUIRE(fs_typed_probe.ready_tid && fs_typed_probe.ready_tid != GetCurrentThreadId());
    }
    REQUIRE(fs_typed_probe.bodies == (status == FS_TYPED_PROBE_COMPLETED));
    REQUIRE(fs_typed_probe_take(&out));
    REQUIRE(out.status == status && out.reason == reason);
    REQUIRE(out.result == (status == FS_TYPED_PROBE_COMPLETED ? capture : 0));
    REQUIRE(!fs_typed_probe.child && !fs_typed_probe_take(&out));
    return 0;
}

int main(int argc, char **argv) {
    (void)argc; (void)argv;
    int result = exercise(17, 0, FS_TYPED_PROBE_COMPLETED, FS_DEADLINE_NONE);
    if (result) return result;
    result = exercise(19, 1, FS_TYPED_PROBE_CANCELLED, FS_DEADLINE_NONE);
    if (result) return result;
    result = exercise(-1, 0, FS_TYPED_PROBE_FAILED, FS_DEADLINE_OUT_OF_RANGE);
    if (result) return result;
    const char *ok = "typed deadline custody: complete, cancel, range; exact worker and timer closes\n";
    fs_write(ok, wang_strlen(ok));
    return 0;
}
