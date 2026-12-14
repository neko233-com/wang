/* N1: private Win64 test runner ownership, not a generated Wang test.
 * Compile this translation unit only, with /O2 /Gy /Gw /GS- /Zl /TC.
 * The system linker's image base is not the in-tree linker's data anchor. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_CASE_OWNER_PROBE 1
#define __ImageBase wang_private_image_base
#include "../../src/runtime.c"

#define HANDLE(entry) ((fs_i64)(fs_size_t)(entry))
#define TASK(handle) ((FsTaskRec *)(fs_size_t)(handle))
#define REQUIRE(value) do { if (!(value)) return __LINE__; } while (0)

static fs_i64 empty, full, token, receiver, sender, parent, child;
static fs_i64 leaf, worker, blocked, external, finite;
static fs_handle release_owned, release_external, external_ready, held;
static int inits, bodies, forbidden, admitted_after_close, external_alive;
static fs_u64 deadline;

/* All waits are observable conditions with hard time bounds. A timed-out
 * observation is a fixture failure, never evidence of cancellation. */
static int waiting(fs_i64 handle) {
    if (!handle) return 0;
    fs_u64 end = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int active = !TASK(handle)->done && TASK(handle)->observed_poll;
        fs_heap_leave();
        if (active) return 1;
        if (GetTickCount64() >= end) return 0;
        Sleep(1);
    }
}

static int start(fs_u32 budget) {
    /* The stop decision is before any per-case reset or initialization. */
    if (!fs_probe_begin(budget)) return 0;
    ++inits;
    wang_test_begin();
    return 1;
}

static void bad_body(void) {
    fs_heap_enter();
    ++forbidden;
    fs_heap_leave();
}

static void checked_panic(fs_ptr ctx) {
    (void)ctx;
    wang_task_record_panic("checked leaf", 12);
}

static void local_panic(fs_ptr ctx) {
    (void)ctx;
    wang_fail("worker error", 12);
}

static void success(void) {
    ++bodies;
    leaf = wang_task_spawn_checked_leaf(HANDLE(checked_panic), 0);
    if (!leaf || wang_task_join(leaf)) bad_body();
    worker = wang_task_spawn(HANDLE(local_panic), 0, token);
    if (!worker || wang_task_join(worker) || wang_test_failure_pending()) bad_body();
}

static void receive_worker(fs_ptr ctx) {
    fs_i64 gate = ((fs_i64 *)ctx)[1];
    wang_channel_receive(gate);
    if (!wang_cancel_check()) bad_body();
}

static void send_worker(fs_ptr ctx) {
    fs_i64 gate = ((fs_i64 *)ctx)[1];
    wang_channel_send(gate, 99);
    if (!wang_cancel_check()) bad_body();
}

static void spawn_unlinked(fs_ptr ctx) {
    (void)ctx;
    fs_ptr args = wang_task_ctx_new(1, empty, 0, 0, 0);
    child = args ? wang_task_spawn(HANDLE(receive_worker), HANDLE(args), token) : 0;
    if (args && !child) wang_rt_free(args);
}

static void no_op(fs_ptr ctx) { (void)ctx; }

static void owned_failure(void) {
    ++bodies;
    wang_fail("first body failure", 18);
    deadline = fs_probe_case.until;
    admitted_after_close = wang_task_spawn(HANDLE(no_op), 0, 0) != 0;
    wang_fail("forbidden overwrite", 19);
}

static void recovered(void) {
    ++bodies;
    finite = wang_task_spawn(HANDLE(no_op), 0, 0); /* no explicit join */
    if (wang_test_failure_pending() || !wang_channel_try_send(empty, 42) ||
        wang_channel_receive(empty) != 42 || wang_channel_receive(full) != 55) ++forbidden;
}

/* The explicit detached worker and its unlinked child must both remain
 * independent, even while the root uses the same cancellation token. */
static void independent(fs_ptr ctx) {
    (void)ctx;
    int ownerless = !fs_probe_caller() && !wang_cancel_check();
    SetEvent(external_ready);
    int ok = WaitForSingleObject(release_external, 5000) == 0;
    fs_heap_enter();
    external_alive = ownerless && ok && !fs_cur_task()->requested;
    fs_heap_leave();
}

static void detached(fs_ptr ctx) {
    (void)ctx;
    if (fs_probe_caller()) return;
    fs_i64 separate = wang_task_spawn(HANDLE(independent), 0, token);
    fs_heap_enter();
    external = separate;
    fs_heap_leave();
    if (!separate || !wang_task_join(separate)) return;
    fs_heap_enter();
    if (!fs_cur_task()->requested) ++external_alive;
    fs_heap_leave();
}

static void hold_owned(fs_ptr ctx) {
    (void)ctx;
    SetEvent(held);
    int ok = WaitForSingleObject(release_owned, 5000) == 0;
    if (!ok || !wang_cancel_check() || wang_task_spawn(HANDLE(no_op), 0, 0)) bad_body();
}

static void timeout(void) {
    ++bodies;
    wang_fail("timeout primary", 15);
    deadline = fs_probe_case.until;
    wang_fail("secondary", 9);
}

static int retired(fs_i64 handle) {
    FsTaskRec *task = TASK(handle);
    return task && task->done && !task->case_epoch && !task->thread && !task->ctx &&
        !task->parent && !task->children;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    empty = wang_channel_create(1);
    full = wang_channel_create(1);
    token = wang_token_new();
    REQUIRE(empty && full && token && wang_channel_try_send(full, 55));

    REQUIRE(start(5000));
    REQUIRE(fs_probe_end(wang_test_run("worker_only", success)) == FS_PROBE_OK);
    REQUIRE(retired(leaf) && retired(worker) && wang_task_failed(leaf) && wang_task_failed(worker));
    REQUIRE(!fs_probe_case.live && !fs_pending_workers && !wang_test_failed);

    REQUIRE(start(5000));
    /* This occurs before the wrapper, as a failing global initializer does. */
    parent = wang_task_spawn(HANDLE(spawn_unlinked), 0, 0);
    REQUIRE(parent && wang_task_join(parent) && waiting(child));
    REQUIRE(TASK(child)->case_epoch == 2 && !TASK(child)->parent);
    wang_fail("init primary", 12);
    REQUIRE(wang_test_failure_pending());
    REQUIRE(fs_probe_end(wang_test_run("init", bad_body)) == FS_PROBE_FAILED);
    REQUIRE(retired(parent) && retired(child) && wang_task_cancelled(child));
    REQUIRE(!forbidden && !fs_probe_case.live && !fs_pending_workers);

    REQUIRE(start(5000));
    fs_ptr receive_args = wang_task_ctx_new(1, empty, 0, 0, 0);
    fs_ptr send_args = wang_task_ctx_new(1, full, 0, 0, 0);
    REQUIRE(receive_args && send_args);
    receiver = wang_task_spawn(HANDLE(receive_worker), HANDLE(receive_args), token);
    sender = wang_task_spawn(HANDLE(send_worker), HANDLE(send_args), 0);
    REQUIRE(waiting(receiver) && waiting(sender));
    REQUIRE(TASK(receiver)->case_epoch == 3 && TASK(sender)->case_epoch == 3);
    REQUIRE(fs_probe_end(wang_test_run("body", owned_failure)) == FS_PROBE_FAILED);
    REQUIRE(!admitted_after_close && deadline == fs_probe_case.until);
    REQUIRE(retired(receiver) && retired(sender) && wang_task_cancelled(receiver) && wang_task_cancelled(sender));
    REQUIRE(!fs_probe_case.live && !fs_pending_workers && !wang_token_cancelled(token));
    REQUIRE(!wang_channel_closed(empty) && !wang_channel_closed(full) && !forbidden);

    REQUIRE(start(5000));
    REQUIRE(fs_probe_end(wang_test_run("independent", recovered)) == FS_PROBE_OK);
    REQUIRE(!forbidden && !fs_pending_workers && !fs_probe_case.live);
    REQUIRE(retired(finite) && wang_task_completed(finite));

    REQUIRE(start(0)); /* deterministic expiration while the ticket is held */
    release_owned = CreateEventA(0, 1, 0, 0);
    release_external = CreateEventA(0, 1, 0, 0);
    external_ready = CreateEventA(0, 1, 0, 0);
    held = CreateEventA(0, 1, 0, 0);
    REQUIRE(release_owned && release_external && external_ready && held);
    blocked = wang_task_spawn(HANDLE(hold_owned), 0, token);
    REQUIRE(blocked && wang_task_spawn_detached(HANDLE(detached), 0));
    REQUIRE(WaitForSingleObject(held, 3000) == 0 && WaitForSingleObject(external_ready, 3000) == 0);
    REQUIRE(fs_probe_end(wang_test_run("timeout", timeout)) == FS_PROBE_STOP);
    REQUIRE(deadline == fs_probe_case.until && fs_probe_case.stopped && fs_probe_case.live == 1);
    REQUIRE(!start(5000) && inits == 5 && bodies == 4 && wang_test_failed && !wang_task_done(blocked));
    /* Observation only, after stop. No additional case or global drain. */
    REQUIRE(SetEvent(release_owned));
    fs_u64 end = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int done = !fs_probe_case.live && fs_pending_workers == 2 && external != 0;
        fs_heap_leave();
        if (done) break;
        REQUIRE(GetTickCount64() < end);
        Sleep(1);
    }
    REQUIRE(retired(blocked) && wang_task_cancelled(blocked) && !wang_task_done(external));
    REQUIRE(!TASK(external)->case_epoch && !wang_token_cancelled(token));
    REQUIRE(SetEvent(release_external));
    for (;;) {
        fs_heap_enter();
        int done = !fs_pending_workers;
        fs_heap_leave();
        if (done) break;
        REQUIRE(GetTickCount64() < end);
        Sleep(1);
    }
    REQUIRE(external_alive == 2 && wang_task_completed(external) && !start(5000));
    REQUIRE(!forbidden && inits == 5 && bodies == 4 && !fs_probe_case.live);
    REQUIRE(CloseHandle(release_owned) && CloseHandle(release_external) &&
            CloseHandle(external_ready) && CloseHandle(held));
    wang_println_int(501);
    return 0;
}
