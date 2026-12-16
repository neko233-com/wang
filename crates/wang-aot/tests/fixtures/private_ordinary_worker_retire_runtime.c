/* A bounded external driver sends a/b only after the matching marker.
 * The worker remains a real live thread until that release. No fake Windows
 * failure or alternate allocator; the only fabricated facts are pure decisions. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_ORDINARY_WORKER_RETIRE_PROBE 1
#include "../../src/runtime.c"

extern fs_bool ReadFile(fs_handle file, fs_ptr buffer, fs_dword size, fs_dword *read, fs_ptr overlapped);
static int handled_body, detached_body, tail_replies;
static fs_u64 first_claim_birth, second_claim_birth;
static int claim_count, invalid_observation;

static void foo_handled(fs_ptr unused) {
    (void)unused;
    fs_heap_enter();
    ++handled_body;
    fs_heap_leave();
}
static void foo_detached(fs_ptr unused) {
    (void)unused;
    fs_heap_enter();
    ++detached_body;
    fs_heap_leave();
}

static void fs_ordinary_probe_tail(FsOrdinaryThreadTask *worker) {
    int detached = worker->task.detached;
    unsigned char ch = 0;
    fs_dword size = 0;
    int ok = ReadFile(GetStdHandle((fs_dword)0xfffffff6u), &ch, 1, &size, 0) &&
        size == 1 && ch == (detached ? 'b' : 'a');
    fs_heap_enter();
    if (ok) ++tail_replies;
    else invalid_observation = 1;
    fs_heap_leave();
}

static void fs_ordinary_probe_claim(FsOrdinaryThreadTask *worker, fs_u64 birth,
                                    fs_handle thread, fs_dword tid) {
    const FsTaskRec *t = &worker->task;
    fs_heap_enter();
    int expected = !fs_pending_workers && fs_ordinary_debt == 1 &&
        fs_ordinary_claimed == worker && worker->lease.birth == birth &&
        worker->lease.thread == thread && worker->lease.tid == tid &&
        worker->lease.phase == FS_ORDINARY_LEASE_CLAIMED &&
        t->body_finished && t->done && claim_count == tail_replies &&
        ((claim_count == 0 && !t->detached && handled_body == 1 &&
          !fs_ordinary_test_waits && !fs_ordinary_test_closes) ||
         (claim_count == 1 && t->detached && detached_body == 1 &&
          fs_ordinary_test_waits == 1 && fs_ordinary_test_closes == 1));
    int stage = claim_count++;
    if (stage == 0) first_claim_birth = birth;
    else if (stage == 1) second_claim_birth = birth;
    if (!expected) invalid_observation = 1;
    fs_heap_leave();
    if (expected) wang_println_int(stage == 0 ? 200 : 201);
}

static void wait_through_fault(fs_ptr event) {
    /* Leave the real worker pending while the harness injects only the
     * quarantine bit. Bounded fallback detects a missing Join fail-stop. */
    WaitForSingleObject(event, 2500);
}

#define REQUIRE(x) do { if (!(x)) return __LINE__; } while (0)
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    char fault_case[4] = {0};
    if (GetEnvironmentVariableA("WANG_TEST_ORDINARY_JOIN_QUARANTINE", fault_case,
                               sizeof(fault_case)) == 1 && fault_case[0] == '1') {
        fs_handle event = CreateEventA(0, 1, 0, 0);
        REQUIRE(event);
        fs_i64 pending = wang_task_spawn((fs_i64)(fs_size_t)wait_through_fault,
            (fs_i64)(fs_size_t)event, 0);
        REQUIRE(pending);
        fs_heap_enter();
        FsTaskRec *task = (FsTaskRec *)(fs_size_t)pending;
        int owes_pending = !task->done && fs_pending_workers == 1 && fs_ordinary_debt == 1;
        fs_ordinary_fault = 1; /* Test-only injection, no fabricated OS receipt. */
        fs_heap_leave();
        REQUIRE(owes_pending);
        wang_println_int(203);
        (void)wang_task_join(pending);
        return __LINE__; /* expected ExitProcess(1) instead */
    }
    /* Detached pure receipts, never passed to any real handle API. */
    REQUIRE(fs_ordinary_classify_receipt(0xffffffffu, 0, 0, 0, 1) == FS_ORDINARY_RECEIPT_HELD);
    REQUIRE(fs_ordinary_classify_receipt(0x102u, 0, 0, 0, 1) == FS_ORDINARY_RECEIPT_HELD);
    REQUIRE(fs_ordinary_classify_receipt(0x102u, 0, 0, 1, 1) == FS_ORDINARY_RECEIPT_REQUEUE);
    REQUIRE(fs_ordinary_classify_receipt(0, 1, 0, 0, 1) == FS_ORDINARY_RECEIPT_HELD);
    REQUIRE(fs_ordinary_classify_receipt(0, 1, 1, 0, 0) == FS_ORDINARY_RECEIPT_HELD);
    REQUIRE(fs_ordinary_classify_receipt(0, 1, 1, 0, 1) == FS_ORDINARY_RECEIPT_SETTLED);
    fs_i64 handle = wang_task_spawn((fs_i64)(fs_size_t)foo_handled, 0, 0);
    REQUIRE(handle && wang_task_join(handle) && wang_task_join(handle));
    fs_heap_enter();
    int logical_not_physical =
        fs_ordinary_debt == 1 && !fs_pending_workers && !fs_ordinary_test_waits;
    fs_heap_leave();
    REQUIRE(logical_not_physical && wang_task_completed(handle));
    wang_task_drain(); /* driver releases a only inside its verified wait claim */
    REQUIRE(!invalid_observation && tail_replies == 1 && claim_count == 1 &&
            fs_ordinary_test_waits == 1 && fs_ordinary_test_closes == 1 &&
            fs_ordinary_test_detached_frees == 0 && wang_task_join(handle));
    REQUIRE(wang_task_spawn_detached((fs_i64)(fs_size_t)foo_detached, 0));
    wang_task_drain(); /* driver releases b only inside its verified wait claim */
    fs_heap_enter();
    int drained = fs_ordinary_physically_empty_locked() && !fs_pending_workers &&
        fs_ordinary_test_waits == 2 && fs_ordinary_test_closes == 2 &&
        fs_ordinary_test_detached_frees == 1 && !invalid_observation && tail_replies == 2 &&
        claim_count == 2 && first_claim_birth && second_claim_birth > first_claim_birth &&
        handled_body == 1 && detached_body == 1;
    fs_heap_leave();
    REQUIRE(drained && wang_task_join(handle)); /* no detached t is read after free */
    fs_heap_enter();
    fs_ordinary_fault = 1; /* Test-only terminal-compatible quarantine. */
    fs_heap_leave();
    REQUIRE(wang_task_join(handle) && wang_task_completed(handle));
    REQUIRE(!wang_task_spawn((fs_i64)(fs_size_t)foo_handled, 0, 0));
    REQUIRE(!wang_task_spawn_detached((fs_i64)(fs_size_t)foo_detached, 0));
    fs_heap_enter();
    int still_quarantined = fs_ordinary_fault && !fs_ordinary_debt && !fs_pending_workers &&
        fs_ordinary_last_birth == second_claim_birth && fs_ordinary_test_closes == 2 &&
        handled_body == 1 && detached_body == 1;
    fs_heap_leave();
    REQUIRE(still_quarantined);
    wang_println_int(202);
    return 0;
}
