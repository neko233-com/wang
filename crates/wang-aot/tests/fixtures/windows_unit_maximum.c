/* Probe the single-capture eight-PC route against the actual Win64 registry.
 * Only the generated callback is replaced. The scheduler and tickets are real. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_maximum_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)
#define ROUTE ((1ll << 40) | 0x10000ll)
#define EXTRA(n) ((fs_i64)(n) << 41)
#define MAXIMUM (ROUTE | EXTRA(3))
#define EDGES 0x0080402010080402ll
#define ENTRY ((fs_i64)(fs_size_t)observe)

static struct {
    fs_i64 target, expected;
    int calls, releases, bad_jump;
} receipt;
static const fs_i64 masks[] = {0, 7, 31, 127, 511, 1023, 2047, 4095, 4095};

static void gated(fs_ptr gate) {
    if (gate && WaitForSingleObject(gate, 4000) != 0) ExitProcess(249);
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    if (control == 2) {
        ++receipt.releases;
        return 0;
    }
    if (pc != receipt.calls + 1 || pc > 8 || control != receipt.expected ||
        slots[0] != receipt.target || slots[1] || slots[2] || slots[3]) return -1;
    if (slots[16] != masks[pc - 1]) return -1;
    for (int i = 0; i < 12; ++i) {
        fs_i64 value = 0x12340000 + i;
        if (slots[4 + i] != ((masks[pc - 1] & (1 << i)) ? value : 0)) return -1;
        if (masks[pc] & (1 << i)) slots[4 + i] = value;
    }
    slots[16] = masks[pc];
    ++receipt.calls;
    if (pc == 7 && receipt.bad_jump) return 9;
    return pc < 8 ? pc + 1 : 0;
}

static int rejected(fs_i64 target) {
    FsTaskRec *head = fs_task_registry;
    fs_i64 before = fs_next_worker_id;
#define REJECT(n,w,e,a,b,c,d) REQUIRE(!wang_task_spawn_resumable(ENTRY,n,w,e,a,b,c,d))
    REJECT(1, MAXIMUM, 0, target, target, 0, 0); /* same selector word as A */
    REJECT(7, MAXIMUM, EDGES, target, 0, 0, 0);
    REJECT(8, MAXIMUM, EDGES ^ (1ll << 55), target, 0, 0, 0); /* PC7->8 missing */
    REJECT(8, MAXIMUM, EDGES | 4, target, 0, 0, 0); /* extra reachable PC1->3 */
    REJECT(8, MAXIMUM | (1ll << 14), EDGES, target, 0, 0, 0);
    REJECT(8, MAXIMUM | (1ll << 17), EDGES, target, 0, 0, 0);
    REJECT(8, MAXIMUM | (1ll << 43), EDGES, target, 0, 0, 0);
    REJECT(8, MAXIMUM | WANG_RESUME_PRODUCED_I32, EDGES, target, 0, 0, 0);
    REJECT(8, MAXIMUM | WANG_RESUME_PRODUCED_DEADLINE, EDGES, target, 0, 0, 0);
    for (int i = 0; i < 3; ++i) {
        REJECT(8, ROUTE | EXTRA(i), EDGES, target, 0, 0, 0);
        REJECT(8, ROUTE | EXTRA(i), EDGES, target, target, 0, 0);
    }
    REJECT(8, MAXIMUM, EDGES, 0, 0, 0, 0);
    REJECT(8, MAXIMUM, EDGES, (fs_i64)(fs_size_t)&receipt, 0, 0, 0);
    REJECT(8, MAXIMUM, EDGES, target, target, 0, 0);
    REJECT(8, MAXIMUM, EDGES, target, 0, target, 0);
    REJECT(8, MAXIMUM, EDGES, target, 0, 0, target);
#undef REJECT
    REQUIRE(fs_task_registry == head && !receipt.calls && !receipt.releases);
    REQUIRE(fs_next_worker_id == before && !fs_live_resume && !fs_pending_workers);
    return 0;
}

/* No slot other than zero is legal. Once its target closes, all later
 * observations are immediate; only PC1 can be genuinely dormant. */
enum { READY, PARKED, CANCEL_TARGET, CANCEL_WAITER, BAD_JUMP, FAILED_TARGET };
static int run(int mode, fs_i64 *prior) {
    fs_handle gate = 0;
    fs_i64 target = *prior;
    if (mode >= PARKED && mode <= CANCEL_WAITER) {
        gate = CreateEventA(0, 1, 0, 0);
        REQUIRE(gate);
        target = wang_task_spawn((fs_i64)(fs_size_t)gated, (fs_i64)(fs_size_t)gate, 0);
        REQUIRE(target);
    }
    wang_memset(&receipt, 0, sizeof(receipt));
    receipt.expected = mode == CANCEL_TARGET ? 4 : mode == FAILED_TARGET ? 5 : 3;
    receipt.target = target;
    receipt.bad_jump = mode == BAD_JUMP;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = wang_task_spawn_resumable(ENTRY, 8, MAXIMUM, EDGES, target, 0, 0, 0);
    REQUIRE(job);
    if (gate) {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int parked = f && !f->next_dormant && f->pc == 1 && f->sites == 8 &&
            f->edges == EDGES && f->targets == ROUTE && f->delivery == FS_RESUME_WAITING &&
            (fs_i64)(fs_size_t)f->task == job && !f->task->thread && fs_live_resume == 1 &&
            (fs_i64)(fs_size_t)fs_resume_target(f) == target && fs_next_worker_id == before;
        fs_heap_leave();
        REQUIRE(parked);
        if (mode == CANCEL_TARGET) REQUIRE(wang_task_cancel(target));
        if (mode == CANCEL_WAITER) {
            REQUIRE(wang_task_cancel(job) && !wang_task_join(job) && wang_task_cancelled(job));
            REQUIRE(!wang_task_done(target) && !wang_task_cancelled(target));
        }
        REQUIRE(SetEvent(gate));
        REQUIRE(wang_task_join(target) == (mode != CANCEL_TARGET));
        CloseHandle(gate);
    }
    wang_task_drain(); /* a dropped observation must still drain */
    REQUIRE(wang_task_join(job) == (mode != CANCEL_WAITER && mode != BAD_JUMP));
    REQUIRE(wang_task_failed(job) == (mode == BAD_JUMP));
    REQUIRE(receipt.calls == (mode == CANCEL_WAITER ? 0 : mode == BAD_JUMP ? 7 : 8));
    REQUIRE(receipt.releases == 1 && fs_next_worker_id == before + receipt.calls);
    REQUIRE(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    if (mode == BAD_JUMP) *prior = job; /* real failed dependency for the next observer */
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    fs_i64 target = wang_task_spawn((fs_i64)(fs_size_t)gated, 0, 0);
    REQUIRE(target && wang_task_join(target));
    wang_task_drain();
    int line = rejected(target);
    if (line) return line;
    for (int mode = READY; mode <= FAILED_TARGET; ++mode) {
        if ((line = run(mode, &target))) return line;
    }
    return 0;
}
