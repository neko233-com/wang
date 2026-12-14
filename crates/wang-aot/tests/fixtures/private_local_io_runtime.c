/* Private PE probe: builds the real freestanding Task runtime with test-only I/O. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_LOCAL_IO_PROBE 1
#include "../../src/runtime.c"

extern fs_dword GetFileAttributesA(const char *name);
extern fs_bool GetProcessHandleCount(fs_handle process, fs_dword *count);

static int private_idle(void) {
    return fs_local_io_port == 0 && fs_local_io_thread == 0 && fs_local_reads == 0
        && fs_local_read_count == 0 && fs_local_owned_handles == 0 && fs_pending_workers == 0;
}

static FsLocalEvidence evidence[32];
static fs_i64 children[31];
static unsigned ready_result, cancel_result, unexpected;

static int gate(const char *name) {
    fs_u64 until = GetTickCount64() + 5000;
    while (GetFileAttributesA(name) == 0xffffffffu) {
        if (GetTickCount64() >= until) return 0;
        Sleep(1); /* fixture coordination, not the I/O service */
    }
    return 1;
}

static void owner(fs_ptr unused) {
    (void)unused;
    for (unsigned i = 0; i < 31; ++i) {
        children[i] = fs_local_read(&evidence[i]);
    }
}

static fs_i64 success(fs_ptr unused, fs_i64 pc, fs_i64 value) {
    (void)unused;
    (void)pc;
    fs_heap_enter();
    if (value == 1) ++ready_result;
    else if (value != 2) ++unexpected;
    fs_heap_leave();
    return 0;
}

static fs_i64 cancelled(fs_ptr unused, fs_i64 pc, fs_i64 value) {
    (void)unused;
    (void)pc;
    fs_heap_enter();
    if (value == 0) ++cancel_result;
    else if (value != 2) ++unexpected;
    fs_heap_leave();
    return 0;
}

#define EXPECT(result) do { if (!(result)) return __LINE__; } while (0)
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    /* The first identical cohort warms native crypto + task machinery.
     * Private owner counts still must be exact during BOTH cohorts. */
    fs_dword handles_before = 0, handles_after = 0;
    for (unsigned cohort = 0; cohort < 2; ++cohort) {
        wang_memset(evidence, 0, sizeof(evidence));
        ready_result = cancel_result = unexpected = 0;
        if (cohort) {
            EXPECT(GetProcessHandleCount(GetCurrentProcess(), &handles_before));
            wang_println_int(400);
            EXPECT(gate("begin"));
        }

        fs_i64 parent = wang_task_spawn_scoped((fs_i64)(fs_size_t)owner, 0, 0);
        EXPECT(parent);
        FsTaskRec *parent_record = (FsTaskRec *)(fs_size_t)parent;
        fs_u64 until = GetTickCount64() + 5000;
        int parked = 0;
        while (!parked && GetTickCount64() < until) {
            fs_heap_enter();
            parked = parent_record->body_finished;
            fs_heap_leave();
            if (!parked) Sleep(1);
        }
        EXPECT(parked && !wang_task_done(parent));
        for (unsigned i = 0; i < 31; ++i) EXPECT(children[i] && evidence[i].was_pending);
        fs_i64 positive = fs_local_read(&evidence[31]);
        EXPECT(positive && evidence[31].was_pending && !wang_task_done(positive));
        FsLocalEvidence excess = {0};
        EXPECT(fs_local_read(&excess) == 0);

        fs_i64 first = wang_task_spawn_resumable(
            (fs_i64)(fs_size_t)success, 1, 1 << 16, 0, positive, 0, 0, 0);
        fs_i64 second = wang_task_spawn_resumable(
            (fs_i64)(fs_size_t)cancelled, 1, 1 << 16, 0, children[0], 0, 0, 0);
        EXPECT(first && second && !wang_task_done(first) && !wang_task_done(second));
        EXPECT(fs_local_owned_handles == 2 + 2 * FS_LOCAL_IO_CAPACITY);
        if (cohort) {
            wang_println_int(401);
            EXPECT(gate("release"));
        }

        EXPECT(fs_local_test_write(positive, 73));
        EXPECT(wang_task_join(positive));
        EXPECT(evidence[31].status == 0 && evidence[31].bytes == 1 && evidence[31].value == 73);
        EXPECT(wang_task_join(first) && ready_result == 1);
        EXPECT(wang_task_cancel(parent) && !wang_task_join(parent) && wang_task_cancelled(parent));
        EXPECT(wang_task_join(second) && cancel_result == 1 && unexpected == 0);
        for (unsigned i = 0; i < 31; ++i) {
            EXPECT(!wang_task_join(children[i]) && wang_task_cancelled(children[i]));
            EXPECT(evidence[i].status == FS_IO_ABORTED && evidence[i].bytes == 0 && evidence[i].value == -1);
        }
        wang_task_drain();
        EXPECT(private_idle());
    }
    EXPECT(GetProcessHandleCount(GetCurrentProcess(), &handles_after) && handles_before == handles_after);
    wang_println_int(402);
    EXPECT(gate("restart"));

    FsLocalEvidence won_cancel = {0};
    fs_i64 race = fs_local_read(&won_cancel);
    EXPECT(race && won_cancel.was_pending);
    fs_handle acknowledge = fs_local_own_handle(CreateEventA(0, 1, 0, 0));
    fs_handle publish = fs_local_own_handle(CreateEventA(0, 1, 0, 0));
    EXPECT(acknowledge && publish);
    fs_heap_enter();
    fs_local_hold_ack_task = (FsTaskRec *)(fs_size_t)race;
    fs_local_acknowledged = acknowledge;
    fs_local_publish = publish;
    fs_heap_leave();
    EXPECT(fs_local_test_write(race, 51) && WaitForSingleObject(acknowledge, 5000) == 0);
    EXPECT(fs_local_owned_handles == 4); /* IOCP, reactor, and both fixture gates; no endpoints. */
    EXPECT(!wang_task_done(race) && wang_task_cancel(race));
    EXPECT(SetEvent(publish) && !wang_task_join(race) && wang_task_cancelled(race));
    EXPECT(won_cancel.status == 0 && won_cancel.bytes == 1 && won_cancel.value == -1);
    wang_task_drain();
    fs_local_close_handle(acknowledge);
    fs_local_close_handle(publish);
    EXPECT(private_idle());

    FsLocalEvidence restart = {0};
    fs_i64 restarted = fs_local_read(&restart);
    EXPECT(restarted && restart.was_pending && fs_local_test_write(restarted, 0));
    EXPECT(wang_task_join(restarted) && restart.value == 0 && restart.bytes == 1);
    wang_task_drain();
    EXPECT(private_idle());
    EXPECT(GetProcessHandleCount(GetCurrentProcess(), &handles_after) && handles_before == handles_after);
    wang_println_int(403);
    return 0;
}
