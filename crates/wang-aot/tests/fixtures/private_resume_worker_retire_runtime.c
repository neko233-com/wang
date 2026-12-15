/* The private host releases only the original claimed generation after a
 * fixed marker. No Windows API is forced to fail or replaced by a stub. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_RESUME_WORKER_RETIRE_PROBE 1
#include "../../src/runtime.c"

extern fs_bool ReadFile(fs_handle file, fs_ptr buffer, fs_dword size, fs_dword *read, fs_ptr overlapped);
#define REQUIRE(x) do { if (!(x)) return __LINE__; } while (0)
#define PROBE_WAIT_MS 8000u

static fs_handle arrived[3], let_return[3], target_started, target_release;
static fs_handle seen_handle[3];
static fs_dword seen_tid[3];
static int steps[2][2], releases[2], claims, claim_mask, bad;

static void probe_bad(void) {
    fs_heap_enter();
    bad = 1;
    fs_heap_leave();
}

static void fs_resume_probe_tail(FsResumeWorker *w) {
    /* Only this real worker runs this hook; it cannot be reaped until return.
     * A concurrent reaper can claim it, but cannot signal/close it yet. */
    fs_heap_enter();
    fs_u64 birth = w->birth;
    int ok = birth >= 1 && birth <= 3 && !w->frame && w->thread && w->tid &&
        (w->phase == FS_RESUME_WORKER_TAIL || w->phase == FS_RESUME_WORKER_CLAIMED);
    int i = ok ? (int)birth - 1 : 0;
    if (ok && !seen_handle[i]) {
        seen_handle[i] = w->thread;
        seen_tid[i] = w->tid;
    } else ok = 0;
    fs_heap_leave();
    if (!ok || !SetEvent(arrived[i]) || WaitForSingleObject(let_return[i], PROBE_WAIT_MS) != 0)
        probe_bad();
}

static void fs_resume_probe_claim(FsResumeWorker *w, fs_u64 birth, fs_handle h, fs_dword tid) {
    fs_heap_enter();
    int ordinal = claims;
    int valid_birth = birth >= 1 && birth <= 3;
    int i = valid_birth ? (int)birth - 1 : 0;
    int ok = ordinal >= 0 && ordinal < 3 && !bad && !fs_pending_workers &&
        fs_resume_worker_claimed == w && w->phase == FS_RESUME_WORKER_CLAIMED && !w->frame &&
        valid_birth && w->birth == birth && w->thread == h && w->tid == tid &&
        seen_handle[i] == h && seen_tid[i] == tid && !(claim_mask & (1 << i)) &&
        (ordinal < 2 ? i < 2 : i == 2) &&
        fs_resume_test_signals == (fs_u64)ordinal && fs_resume_test_closes == (fs_u64)ordinal &&
        fs_resume_worker_debt == (ordinal == 0 ? 2u : 1u);
    if (ok) {
        claim_mask |= 1 << i;
        ++claims;
    } else bad = 1;
    fs_heap_leave();
    /* This timeout is a separate observation while the real tail is gated.
     * It doesn't authorize releasing debt or replace the actual reaper Wait. */
    if (!ok || WaitForSingleObject(h, 0) != 0x102u) {
        probe_bad();
        return;
    }
    wang_println_int(300 + ordinal);
    unsigned char ch = 0;
    fs_dword bytes = 0;
    if (!ReadFile(GetStdHandle((fs_dword)0xfffffff6u), &ch, 1, &bytes, 0) ||
        bytes != 1 || ch != (unsigned char)('a' + ordinal) || !SetEvent(let_return[i]))
        probe_bad();
}

static void finished(fs_ptr unused) { (void)unused; }

static void pending(fs_ptr unused) {
    (void)unused;
    if (!SetEvent(target_started) || WaitForSingleObject(target_release, PROBE_WAIT_MS) != 0)
        probe_bad();
}

/* This is the existing private capture/PC/delivery ABI. A completed first
 * target advances from PC1 to PC2. The release callback is independently
 * counted once after actual completion or removal of a real dormant wait. */
static fs_i64 continuation(fs_ptr raw, fs_i64 pc, fs_i64 delivery) {
    fs_i64 *slots = (fs_i64 *)raw;
    fs_i64 mode = slots[2];
    int ok = mode >= 0 && mode < 2 && pc >= 1 && pc <= 2;
    fs_heap_enter();
    if (!ok) bad = 1;
    else if (delivery == 2) {
        if (pc != 2 || ++releases[mode] != 1) bad = 1;
    } else {
        if (delivery != 1 || (mode == 1 && pc == 2) || ++steps[mode][pc - 1] != 1) bad = 1;
    }
    fs_heap_leave();
    return ok && delivery == 1 && pc == 1 ? 2 : 0;
}

static fs_i64 begin(fs_i64 first, fs_i64 second, int mode) {
    return wang_task_spawn_resumable((fs_i64)(fs_size_t)continuation, 2,
        (3u << WANG_RESUME_SELECTOR_BITS) | (1u << 2), 1u << 1, first, second, mode, 0);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    for (int i = 0; i < 3; ++i) {
        arrived[i] = CreateEventA(0, 1, 0, 0);
        let_return[i] = CreateEventA(0, 1, 0, 0);
        REQUIRE(arrived[i] && let_return[i]);
    }
    target_started = CreateEventA(0, 1, 0, 0);
    target_release = CreateEventA(0, 1, 0, 0);
    REQUIRE(target_started && target_release);
    fs_i64 first = wang_task_spawn((fs_i64)(fs_size_t)finished, 0, 0);
    fs_i64 second = wang_task_spawn((fs_i64)(fs_size_t)finished, 0, 0);
    REQUIRE(first && second && wang_task_join(first) && wang_task_join(second));

    fs_i64 fast = begin(first, second, 0);
    REQUIRE(fast && WaitForSingleObject(arrived[0], PROBE_WAIT_MS) == 0 &&
        WaitForSingleObject(arrived[1], PROBE_WAIT_MS) == 0);
    REQUIRE(wang_task_join(fast) && wang_task_join(fast) && wang_task_completed(fast));
    fs_heap_enter();
    int two_live = !bad && !fs_pending_workers && fs_resume_worker_debt == 2 &&
        fs_resume_worker_birth == 2 && !fs_resume_test_signals && !fs_resume_test_closes &&
        steps[0][0] == 1 && steps[0][1] == 1 && releases[0] == 1 &&
        seen_handle[0] && seen_handle[1] && seen_handle[0] != seen_handle[1] &&
        seen_tid[0] && seen_tid[1] && seen_tid[0] != seen_tid[1];
    fs_heap_leave();
    REQUIRE(two_live && WaitForSingleObject(seen_handle[0], 0) == 0x102u &&
        WaitForSingleObject(seen_handle[1], 0) == 0x102u);
    wang_task_drain();

    fs_i64 target = wang_task_spawn((fs_i64)(fs_size_t)pending, 0, 0);
    REQUIRE(target && WaitForSingleObject(target_started, PROBE_WAIT_MS) == 0);
    fs_i64 stopped = begin(first, target, 1);
    REQUIRE(stopped && WaitForSingleObject(arrived[2], PROBE_WAIT_MS) == 0);
    fs_heap_enter();
    FsTaskRec *upstream = (FsTaskRec *)(fs_size_t)target;
    FsResume *frame = upstream->waiters;
    int dormant = !bad && !upstream->done && frame && !frame->worker && frame->pc == 2 &&
        frame->task == (FsTaskRec *)(fs_size_t)stopped && frame->target_link == &upstream->waiters &&
        frame->dormant_link && *frame->dormant_link == frame && fs_resume_worker_debt == 1 &&
        fs_resume_test_signals == 2 && fs_resume_test_closes == 2;
    fs_heap_leave();
    REQUIRE(dormant && WaitForSingleObject(seen_handle[2], 0) == 0x102u);
    REQUIRE(wang_task_cancel(stopped) && !wang_task_join(stopped) &&
        wang_task_cancelled(stopped) && !wang_task_failed(stopped));
    REQUIRE(!wang_task_done(target) && !wang_task_cancelled(target));
    fs_heap_enter();
    int cancelled_released = !bad && !upstream->waiters && !fs_dormant_resumes &&
        steps[1][0] == 1 && steps[1][1] == 0 && releases[1] == 1 &&
        fs_resume_worker_debt == 1 && fs_resume_worker_birth == 3;
    fs_heap_leave();
    REQUIRE(cancelled_released && SetEvent(target_release) && wang_task_join(target));
    wang_task_drain();
    fs_heap_enter();
    int drained = !bad && !fs_pending_workers && !fs_live_resume &&
        fs_resume_physically_empty_locked() && claims == 3 && claim_mask == 7 &&
        fs_resume_test_signals == 3 && fs_resume_test_closes == 3;
    fs_heap_leave();
    REQUIRE(drained && wang_task_join(fast) && !wang_task_join(stopped));
    for (int i = 0; i < 3; ++i) REQUIRE(CloseHandle(arrived[i]) && CloseHandle(let_return[i]));
    REQUIRE(CloseHandle(target_started) && CloseHandle(target_release));
    wang_println_int(303);
    return 0;
}
