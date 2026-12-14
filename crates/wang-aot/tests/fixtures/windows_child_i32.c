/* White-box checks for the checked Win64 one-child plan. No production probe,
 * public task API or test-only path in the scheduler. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_child_fixture_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)

enum { PASS, FAIL, CANCEL_TARGET, CAPACITY, HOLD, CANCEL_WAITER };
static int mode, starts, bodies, deliveries, leaf_releases, caller_releases;
static fs_i64 kind, payload;
static fs_handle gate;

/* This is the existing checked thunk ABI. The tests below also use the actual
 * dispatcher, TLS, terminal gate and both cleanup callbacks. */
static fs_i64 entry(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    if (control == 2) {
        if (pc == -1) ++leaf_releases;
        else ++caller_releases;
        return 0;
    }
    if (control != 0) return -1;
    if (pc == 0) {
        ++starts;
        slots[WANG_RESUME_I32_VALUE] = slots[0];
        return 1;
    }
    if (pc == -1) {
        ++bodies;
        if ((mode == HOLD || mode == CANCEL_WAITER) && WaitForSingleObject(gate, 3000) != 0) return -1;
        FsTaskRec *child = fs_cur_task();
        if (!child) return -1;
        if (mode == CANCEL_TARGET) wang_task_cancel((fs_i64)(fs_size_t)child);
        if (mode == FAIL) return -1;
        slots[WANG_RESUME_I32_VALUE] = slots[0];
        return 1;
    }
    if (pc != 1) return -1;
    ++deliveries;
    kind = slots[WANG_RESUME_I32_KIND];
    payload = slots[WANG_RESUME_I32_VALUE];
    return 0;
}

static void reset(int scenario) {
    mode = scenario;
    starts = bodies = deliveries = leaf_releases = caller_releases = 0;
    kind = payload = 0;
}

static int queued(int scenario, fs_i64 argument, int expected) {
    reset(scenario);
    fs_u64 baseline = fs_stat_alloc_n - fs_stat_free_n;
    FsTaskRec *registry = fs_task_registry;
    int before = scenario == CAPACITY ? WANG_MAX_RESUMABLE_TASKS - 1 : 0;
    fs_live_resume = before;
    int held = scenario == HOLD || scenario == CANCEL_WAITER;
    if (held) {
        gate = CreateEventA(0, 1, 0, 0);
        REQUIRE(gate);
    }
    fs_i64 job = wang_task_spawn_resumable((fs_i64)(fs_size_t)entry, 1,
        WANG_RESUME_PRODUCED_I32, 0, argument, 0, 0, 0);
    REQUIRE(job);
    FsTaskRec *caller = (FsTaskRec *)(fs_size_t)job;
    if (held) {
        fs_u64 limit = GetTickCount64() + 2000;
        int parked = 0;
        while (!parked && GetTickCount64() < limit) {
            fs_heap_enter();
            parked = fs_dormant_resumes && fs_dormant_resumes->task == caller;
            fs_heap_leave();
            if (!parked) Sleep(1);
        }
        REQUIRE(parked);
        if (scenario == CANCEL_WAITER) {
            REQUIRE(wang_task_cancel(job));
            fs_heap_enter();
            REQUIRE(!fs_dormant_resumes && caller->body_finished && !caller->done);
            REQUIRE(caller->children == 1);
            fs_heap_leave();
        }
        SetEvent(gate);
    }
    int ok = (int)wang_task_join(job);
    wang_task_drain();
    if (held) CloseHandle(gate);
    REQUIRE(ok == (expected == FS_CHILD_READY));
    REQUIRE(wang_task_failed(job) == (expected == FS_CHILD_FAILED));
    REQUIRE(wang_task_cancelled(job) == (expected == FS_CHILD_CANCELLED || scenario == CANCEL_WAITER));
    REQUIRE(starts == 1 && bodies == (scenario != CAPACITY));
    REQUIRE(leaf_releases == 1 && caller_releases == 1);
    REQUIRE(deliveries == (scenario != CANCEL_WAITER) && kind == expected);
    REQUIRE(payload == (expected == FS_CHILD_READY ? argument : 0));
    REQUIRE(!fs_pending_workers && fs_live_resume == before && !fs_dormant_resumes);
    fs_live_resume = 0;
    /* Only the ordinary caller handle is retained by the existing registry. */
    REQUIRE(fs_task_registry == caller && caller->registry_next == registry);
    REQUIRE(fs_stat_alloc_n - fs_stat_free_n == baseline + 1);
    return 0;
}

static int ordered(int first, int failed) {
    reset(PASS);
    fs_u64 baseline = fs_stat_alloc_n - fs_stat_free_n;
    FsTaskRec caller = {0}, descendant = {0};
    FsTaskRec *child = (FsTaskRec *)wang_rt_alloc(sizeof(*child));
    FsResume *frame = (FsResume *)wang_rt_alloc(sizeof(*frame));
    REQUIRE(frame && child);
    wang_memset(frame, 0, sizeof(*frame));
    wang_memset(child, 0, sizeof(*child));
    caller.children = 1;
    child->parent = &caller;
    child->i32_pins = 2;
    child->i32_staged = 1;
    child->i32_value = -2147483647 - 1;
    child->children = 1;
    descendant.parent = child;
    descendant.requested = failed;
    descendant.body_failed = failed;
    child->requested = failed;
    frame->task = &caller;
    frame->observed_i32 = child;
    frame->targets = WANG_RESUME_PRODUCED_I32;
    frame->entry = entry;
    frame->pc = frame->sites = 1;
    FsResume *ready = 0;
    fs_heap_enter();
    if (first) fs_resume_arm(frame, &ready);
    fs_task_finish(child, &ready);
    REQUIRE(!child->done && !ready && !frame->slots[WANG_RESUME_I32_KIND]);
    REQUIRE(child->i32_pins == 2 && !frame->slots[WANG_RESUME_I32_VALUE]);
    fs_task_finish(&descendant, &ready);
    REQUIRE(child->done && child->i32_pins == 1 && !caller.children);
    if (!first) {
        REQUIRE(!ready);
        fs_resume_arm(frame, &ready);
    }
    REQUIRE(ready == frame && !ready->next && !fs_dormant_resumes);
    fs_heap_leave();
    REQUIRE(fs_resume_invoke(frame) == 0);
    REQUIRE(kind == (failed ? FS_CHILD_FAILED : FS_CHILD_READY));
    REQUIRE(payload == (failed ? 0 : -2147483648ll));
    REQUIRE(fs_resume_invoke(frame) == -1 && deliveries == 1);
    ready = 0;
    fs_resume_discard(frame, 0, &ready);
    REQUIRE(!ready && caller.done && caller.terminal_failed == failed);
    REQUIRE(caller_releases == 1 && fs_stat_alloc_n - fs_stat_free_n == baseline);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    int line;
    for (int before = 0; before < 2; ++before) {
        for (int failed = 0; failed < 2; ++failed) {
            if ((line = ordered(before, failed))) return line;
        }
    }
    const fs_i64 numbers[] = {-2147483648ll, -1, 0, 2147483647ll};
    for (unsigned i = 0; i < sizeof(numbers) / sizeof(numbers[0]); ++i) {
        if ((line = queued(PASS, numbers[i], FS_CHILD_READY))) return line;
    }
    if ((line = queued(HOLD, -42, FS_CHILD_READY))) return line;
    if ((line = queued(FAIL, 8, FS_CHILD_FAILED))) return line;
    if ((line = queued(CANCEL_TARGET, 9, FS_CHILD_CANCELLED))) return line;
    if ((line = queued(CANCEL_WAITER, 10, 0))) return line;
    if ((line = queued(CAPACITY, 11, FS_CHILD_FAILED))) return line;
    REQUIRE(!wang_task_spawn_resumable((fs_i64)(fs_size_t)entry, 2, WANG_RESUME_PRODUCED_I32, 0, 0, 0, 0, 0));
    REQUIRE(!wang_task_spawn_resumable((fs_i64)(fs_size_t)entry, 1, WANG_RESUME_PRODUCED_I32, 0, 0, 0, 1, 0));
    REQUIRE(!wang_task_spawn_resumable((fs_i64)(fs_size_t)entry, 1, WANG_RESUME_PRODUCED_I32, 0, 2147483648ll, 0, 0, 0));
    return 0;
}
