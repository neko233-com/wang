/* Private native foundation probe, not a Wang language/API test. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TIMER_PROBE 1
#include "../../src/runtime.c"

extern fs_bool ReadFile(fs_handle file, fs_ptr buffer, fs_dword size, fs_dword *read, fs_ptr overlapped);
static fs_i64 child;
static fs_i64 late_child;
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

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    fs_i64 negative = fs_deadline_schedule(-1);
    fs_i64 oversized = fs_deadline_schedule(60001);
    EXPECT(wang_task_failed(negative) && wang_task_deadline_failure_code(negative) == 1);
    EXPECT(wang_task_failed(oversized) && wang_task_deadline_failure_code(oversized) == 1);
    EXPECT(!wang_task_join(negative) && !wang_task_join(oversized));
    EXPECT(fs_deadline_signal == 0 && fs_deadline_thread == 0 && fs_deadline_active == 0);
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

    fs_i64 late = wang_task_spawn_scoped((fs_i64)(fs_size_t)cancelled_before_registration, 0, 0);
    EXPECT(late && !wang_task_join(late) && late_child && wang_task_cancelled(late_child));
    EXPECT(!wang_task_done(holds[1]));

    for (unsigned i = 1; i < 64; ++i) EXPECT(wang_task_cancel(holds[i]) && !wang_task_join(holds[i]));
    wang_task_drain();
    EXPECT(fs_deadline_signal == 0 && fs_deadline_thread == 0 && fs_deadline_active == 0);
    wang_println_int(102);
    EXPECT(step());

    zero = fs_deadline_schedule(0);
    EXPECT(zero && wang_task_join(zero));
    wang_task_drain();
    EXPECT(fs_deadline_thread == 0);
    wang_println_int(103);
    return 0;
}
