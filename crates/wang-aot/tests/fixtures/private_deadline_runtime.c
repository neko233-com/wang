/* Private native foundation probe, not a Wang language/API test. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TIMER_PROBE 1
#include "../../src/runtime.c"

extern fs_bool ReadFile(fs_handle file, fs_ptr buffer, fs_dword size, fs_dword *read, fs_ptr overlapped);
static fs_i64 child;
static fs_i64 late_child;
static fs_i64 successful_child;
static unsigned false_results;
static unsigned other_results;

static int step(void) {
    unsigned char byte;
    fs_dword read = 0;
    return ReadFile(GetStdHandle((fs_dword)0xfffffff6u), &byte, 1, &read, 0) && read == 1;
}

static void owner(fs_ptr ignored) {
    (void)ignored;
    fs_i64 result = fs_deadline_schedule(60000);
    fs_heap_enter();
    child = result;
    fs_heap_leave();
}

static void short_owner(fs_ptr ignored) {
    (void)ignored;
    fs_i64 result = fs_deadline_schedule(0);
    fs_heap_enter();
    successful_child = result;
    fs_heap_leave();
}

/* Schedule after an inherited cancellation's original pulse has already
 * driven the monitor back to an unrelated far-future head. */
static void cancelled_before_registration(fs_ptr ignored) {
    (void)ignored;
    fs_heap_enter();
    fs_u64 before = fs_deadline_test_waits;
    fs_heap_leave();
    if (!wang_task_cancel((fs_i64)(fs_size_t)fs_cur_task())) return;
    fs_u64 until = GetTickCount64() + 5000;
    int reactor_rearmed = 0;
    while (!reactor_rearmed && GetTickCount64() < until) {
        fs_heap_enter();
        reactor_rearmed = fs_deadline_test_waits > before;
        fs_heap_leave();
        if (!reactor_rearmed) Sleep(1); /* only the fixture observes the gate */
    }
    if (!reactor_rearmed) return;
    fs_i64 result = fs_deadline_schedule(60000);
    fs_heap_enter();
    late_child = result;
    fs_heap_leave();
}

static fs_i64 observe_resume(fs_ptr frame, fs_i64 pc, fs_i64 result) {
    (void)frame;
    (void)pc;
    if (result != 2) {
        fs_heap_enter();
        if (result == 0) ++false_results;
        else ++other_results;
        fs_heap_leave();
    }
    return 0;
}

#define EXPECT(result) do { if (!(result)) return __LINE__; } while (0)

/* Pure detached ownership records only. The fake handle values and
 * hypothetical receipts never reach a Windows API or the real scheduler. */
static int retirement_receipts(void) {
    FsDeadlineRetirement claim = { (fs_handle)(fs_size_t)1, (fs_handle)(fs_size_t)2,
        3, 7, 1, FS_DEADLINE_RETIRE_OK, 0 };
    FsDeadlineRetirement owner = claim;
    FsDeadlinePhysical outcome = {0, 0, 0, FS_DEADLINE_RETIRE_WAIT_TIMEOUT, 0};
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    EXPECT(owner.event == claim.event && owner.thread == claim.thread && owner.epoch == 7);
    EXPECT(!fs_deadline_can_open(&owner) && !fs_deadline_can_claim(&owner));
    owner = claim;
    outcome.fault = FS_DEADLINE_RETIRE_WAIT_FAILED;
    outcome.os_error = 6; /* hypothetical category, not an observed Win32 failure */
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    EXPECT(owner.os_error == 6 && owner.thread == claim.thread && owner.event == claim.event);
    EXPECT(!fs_deadline_can_open(&owner) && !fs_deadline_can_claim(&owner));
    owner = claim;
    outcome = (FsDeadlinePhysical){1, 0, 0, FS_DEADLINE_RETIRE_EVENT_CLOSE, 0};
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    EXPECT(owner.event == claim.event && owner.thread == claim.thread);
    EXPECT(!fs_deadline_can_open(&owner) && !fs_deadline_can_claim(&owner));
    owner = claim;
    outcome = (FsDeadlinePhysical){1, 1, 0, FS_DEADLINE_RETIRE_THREAD_CLOSE, 0};
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    EXPECT(!owner.event && owner.thread == claim.thread);
    EXPECT(!fs_deadline_can_open(&owner) && !fs_deadline_can_claim(&owner));
    outcome = (FsDeadlinePhysical){1, 1, 1, FS_DEADLINE_RETIRE_OK, 0};
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    EXPECT(!owner.event && owner.thread == claim.thread); /* no second Close */
    owner = claim;
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_CLEAR);
    EXPECT(fs_deadline_can_open(&owner) && !fs_deadline_can_claim(&owner) && owner.epoch == 7);
    EXPECT(fs_deadline_apply_retirement(&owner, &claim, &outcome) == FS_DEADLINE_REAP_HELD);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    int receipt_error = retirement_receipts();
    if (receipt_error) return receipt_error;
    fs_i64 negative = fs_deadline_schedule(-1);
    fs_i64 oversized = fs_deadline_schedule(60001);
    EXPECT(wang_task_failed(negative) && wang_task_deadline_failure_code(negative) == 1);
    EXPECT(wang_task_failed(oversized) && wang_task_deadline_failure_code(oversized) == 1);
    EXPECT(!wang_task_join(negative) && !wang_task_join(oversized));
    EXPECT(fs_deadline_physically_empty_locked() && fs_deadline_active == 0);
    wang_println_int(100);
    EXPECT(step());

    fs_i64 holds[64];
    for (unsigned i = 0; i < 64; ++i) {
        holds[i] = fs_deadline_schedule(60000);
        EXPECT(holds[i] != 0 && !wang_task_done(holds[i]));
    }
    fs_i64 waiting = wang_task_spawn_resumable(
        (fs_i64)(fs_size_t)observe_resume, 1, 1 << 16, 0, holds[0], 0, 0, 0);
    EXPECT(waiting != 0 && !wang_task_done(waiting));
    wang_println_int(101);
    EXPECT(step());

    fs_i64 zero = fs_deadline_schedule(0);
    EXPECT(zero && wang_task_join(zero) && !wang_task_done(holds[0]));
    fs_u64 start = GetTickCount64();
    fs_i64 short_timer = fs_deadline_schedule(40);
    EXPECT(short_timer && wang_task_join(short_timer) && GetTickCount64() - start >= 40);
    EXPECT(!wang_task_done(holds[0]));
    EXPECT(wang_task_cancel(holds[0]) && !wang_task_join(holds[0]));
    EXPECT(wang_task_join(waiting) && false_results == 1 && other_results == 0);
    EXPECT(!wang_task_cancel(holds[0]));

    fs_i64 parent = wang_task_spawn_scoped((fs_i64)(fs_size_t)owner, 0, 0);
    EXPECT(parent);
    fs_u64 until = GetTickCount64() + 5000;
    int body_returned = 0;
    while (!body_returned && GetTickCount64() < until) {
        fs_heap_enter();
        body_returned = ((FsTaskRec *)(fs_size_t)parent)->body_finished;
        fs_heap_leave();
        if (!body_returned) Sleep(1); /* observation; timer itself never polls */
    }
    EXPECT(body_returned && child && !wang_task_done(parent) && !wang_task_done(child));
    EXPECT(wang_task_cancel(parent) && !wang_task_join(parent) && !wang_task_join(child));
    EXPECT(wang_task_cancelled(parent) && wang_task_cancelled(child));
    fs_heap_enter();
    int cancelled_edge_retired = !((FsTaskRec *)(fs_size_t)child)->parent &&
        !((FsTaskRec *)(fs_size_t)parent)->children;
    fs_heap_leave();
    EXPECT(cancelled_edge_retired);

    fs_i64 good_parent = wang_task_spawn_scoped((fs_i64)(fs_size_t)short_owner, 0, 0);
    EXPECT(good_parent && wang_task_join(good_parent));
    fs_heap_enter();
    FsTaskRec *good_child = (FsTaskRec *)(fs_size_t)successful_child;
    int successful_edge_retired = good_child && good_child->done &&
        !good_child->parent && !good_child->terminal_failed && !good_child->terminal_cancelled &&
        !((FsTaskRec *)(fs_size_t)good_parent)->children;
    fs_heap_leave();
    EXPECT(successful_edge_retired);

    fs_i64 late = wang_task_spawn_scoped((fs_i64)(fs_size_t)cancelled_before_registration, 0, 0);
    EXPECT(late && !wang_task_join(late) && late_child && wang_task_cancelled(late_child));
    EXPECT(!wang_task_done(holds[1]));

    for (unsigned i = 1; i < 64; ++i) EXPECT(wang_task_cancel(holds[i]) && !wang_task_join(holds[i]));
    wang_task_drain();
    EXPECT(fs_deadline_physically_empty_locked() && fs_deadline_active == 0);
    EXPECT(fs_deadline_retirement.epoch == 1 && fs_deadline_test_signaled == 1 &&
        fs_deadline_test_event_closes == 1 && fs_deadline_test_thread_closes == 1);
    wang_println_int(102);
    EXPECT(step());

    zero = fs_deadline_schedule(0);
    EXPECT(zero && wang_task_join(zero));
    /* Require observed logical idle with a still-owned predecessor. No
     * elapsed-time claim and no explicit root reap before the next submit. */
    fs_u64 started_idle = GetTickCount64();
    int predecessor = 0;
    do {
        fs_heap_enter();
        predecessor = !fs_deadline_signal && fs_deadline_retirement.epoch == 2 &&
            fs_deadline_retirement.event && fs_deadline_retirement.thread &&
            !fs_deadline_retirement.claimed && fs_deadline_test_thread_closes == 1;
        fs_heap_leave();
        if (!predecessor) Sleep(1);
    } while (!predecessor && GetTickCount64() - started_idle < 3000);
    EXPECT(predecessor);
    zero = fs_deadline_schedule(0); /* this admission, not the root, reaps epoch 2 */
    EXPECT(zero && wang_task_join(zero));
    wang_task_drain();
    EXPECT(fs_deadline_physically_empty_locked() && !fs_deadline_active && !fs_pending_workers);
    EXPECT(fs_deadline_retirement.epoch == 3 && fs_deadline_test_signaled == 3 &&
        fs_deadline_test_event_closes == 3 && fs_deadline_test_thread_closes == 3);
    wang_println_int(103);
    return 0;
}
