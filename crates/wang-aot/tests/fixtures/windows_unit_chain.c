/* Probe B2 through the ordinary Win64 task registry and one resumption.
 * The opaque capture stands for a receipt only, not for generated Arc code. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_chain_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)
#define UNIT (1ll << 40)
#define WIDTH (2ll << 41)
#define OWNER (1ll << 43)
#define CHAIN (UNIT | WIDTH | 0x70024ll)
#define REVISIT (UNIT | WIDTH | OWNER | 0x30004ll)
#define EDGES 0x402ll

static struct {
    fs_i64 outcomes[3];
    int calls, releases, attempts;
} receipt;

static void gated(fs_ptr gate) {
    if (WaitForSingleObject(gate, 4000) != 0) ExitProcess(249);
}
static void completed(fs_ptr ignored) { (void)ignored; }

static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    if (control == 2) {
        ++receipt.releases;
        return 0;
    }
    ++receipt.attempts;
    if (control < 3 || control > 5 || pc != receipt.calls + 1 || pc > 3) return -1;
    for (int i = 0; i < WANG_RESUME_SPILLS; ++i) {
        if (pc > 1 && slots[4 + i] != 100 * (pc - 1) + i) return -1;
        slots[4 + i] = 100 * pc + i;
    }
    receipt.outcomes[receipt.calls++] = control;
    return pc < 3 ? pc + 1 : 0; /* returned PC 3 is not callback control 3 */
}

static int parked(fs_i64 handle, int pc, fs_i64 expected, fs_i64 next_worker) {
    fs_u64 until = GetTickCount64() + 1500;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && !f->next_dormant && f->pc == pc && f->sites == 3 &&
            f->targets == (UNIT | 0x70024ll) && f->edges == EDGES &&
            f->delivery == FS_RESUME_WAITING && fs_live_resume == 1 &&
            (fs_i64)(fs_size_t)f->task == handle && !f->task->thread &&
            (fs_i64)(fs_size_t)fs_resume_target(f) == expected &&
            fs_next_worker_id == next_worker;
        fs_heap_leave();
        if (ok) return 1;
        Sleep(1);
    } while (GetTickCount64() < until);
    return 0;
}

static int distinct(int cancel_pc) {
    fs_handle gate[3];
    fs_i64 tasks[3];
    wang_memset(&receipt, 0, sizeof(receipt));
    for (int i = 0; i < 3; ++i) {
        gate[i] = CreateEventA(0, 1, 0, 0);
        REQUIRE(gate[i]);
        tasks[i] = wang_task_spawn((fs_i64)(fs_size_t)gated, (fs_i64)(fs_size_t)gate[i], 0);
        REQUIRE(tasks[i]);
    }
    fs_i64 before = fs_next_worker_id;
    fs_i64 handle = wang_task_spawn_resumable((fs_i64)(fs_size_t)observe, 3, CHAIN, EDGES,
        tasks[0], tasks[1], tasks[2], (fs_i64)(fs_size_t)&receipt);
    REQUIRE(handle);
    for (int i = 0; i < 3; ++i) {
        if (!cancel_pc || i < cancel_pc) REQUIRE(parked(handle, i + 1, tasks[i], before + i));
        if (i + 1 == cancel_pc) {
            REQUIRE(wang_task_cancel(handle) && !wang_task_join(handle));
            REQUIRE(wang_task_cancelled(handle) && !wang_task_failed(handle));
            REQUIRE(!wang_task_done(tasks[i]) && !wang_task_cancelled(tasks[i]));
        }
        if (!cancel_pc && i == 2) REQUIRE(wang_task_cancel(tasks[i]));
        SetEvent(gate[i]);
        REQUIRE(wang_task_join(tasks[i]) == (cancel_pc != 0 || i != 2));
        CloseHandle(gate[i]);
    }
    wang_task_drain();
    REQUIRE(wang_task_join(handle) == !cancel_pc);
    REQUIRE(receipt.calls == (cancel_pc ? cancel_pc - 1 : 3) && receipt.releases == 1);
    for (int i = 0; i < receipt.calls; ++i) REQUIRE(receipt.outcomes[i] == (i == 2 ? 4 : 3));
    REQUIRE(fs_next_worker_id == before + receipt.calls);
    REQUIRE(!fs_live_resume && !fs_dormant_resumes && !fs_pending_workers);
    return 0;
}

static int controls(void) {
    fs_i64 target = wang_task_spawn((fs_i64)(fs_size_t)completed, 0, 0);
    REQUIRE(target && wang_task_join(target));
    wang_task_drain();
    fs_i64 token = (fs_i64)(fs_size_t)&receipt;
    fs_i64 entry = (fs_i64)(fs_size_t)observe;
    FsTaskRec *head = fs_task_registry;
    fs_i64 before = fs_next_worker_id;
#define REJECT(n,word,edges,c,d) REQUIRE(!wang_task_spawn_resumable(entry,n,word,edges,target,target,c,d))
    REJECT(2, CHAIN, EDGES, target, token);
    REJECT(3, CHAIN, 2, target, token);
    REJECT(3, REVISIT, 2, token, 0);
    REJECT(3, CHAIN ^ (1ll << 18), EDGES, target, token);
    REJECT(3, CHAIN ^ (1ll << 4), EDGES, target, token);
    REJECT(3, CHAIN ^ WIDTH, EDGES, target, token);
    REJECT(3, CHAIN | OWNER, EDGES, target, token);
    REJECT(3, CHAIN, EDGES, 0, token);
    REJECT(3, CHAIN, EDGES, token, token); /* unregistered third Task */
    REJECT(3, CHAIN, EDGES, target, 0);
    REJECT(3, REVISIT ^ OWNER, EDGES, token, 1);
    REJECT(3, REVISIT, EDGES, 0, 1);
    REJECT(3, REVISIT, EDGES, token, 2);
    REJECT(3, REVISIT, EDGES, token, -1);
#undef REJECT
    REQUIRE(!receipt.calls && !receipt.releases && fs_task_registry == head && fs_next_worker_id == before);

    /* A refused PC3 dependency cannot be delivered as a target failure. */
    FsTaskRec observer = {0}, third = {0};
    FsResume f = {0}, *ready = 0;
    observer.parent = &third;
    f.task = &observer;
    f.entry = observe;
    f.targets = UNIT | 0x70024ll;
    f.sites = f.pc = 3;
    f.edges = EDGES;
    f.slots[0] = f.slots[1] = target;
    f.slots[2] = (fs_i64)(fs_size_t)&third;
    fs_heap_enter();
    fs_resume_arm(&f, &ready);
    fs_heap_leave();
    REQUIRE(ready == &f && f.delivery == FS_RESUME_CYCLE);
    REQUIRE(fs_resume_invoke(&f) == -1 && !receipt.attempts && !receipt.releases);
    REQUIRE(fs_resume_invoke(&f) == -1 && !receipt.attempts && !receipt.releases);

    fs_i64 all = wang_task_spawn_resumable(entry, 3, CHAIN, EDGES, target, target, target, token);
    REQUIRE(all && wang_task_join(all));
    REQUIRE(receipt.calls == 3 && receipt.releases == 1);
    REQUIRE(receipt.outcomes[0] == 3 && receipt.outcomes[1] == 3 && receipt.outcomes[2] == 3);
    /* PC3 observes the first Task again, not the just-cancelled second
     * Task or an owner address. Test both legal Bool encodings. */
    fs_handle gate = CreateEventA(0, 1, 0, 0);
    REQUIRE(gate);
    fs_i64 other = wang_task_spawn((fs_i64)(fs_size_t)gated, (fs_i64)(fs_size_t)gate, 0);
    REQUIRE(other && wang_task_cancel(other));
    SetEvent(gate);
    REQUIRE(!wang_task_join(other) && wang_task_cancelled(other));
    CloseHandle(gate);
    for (int value = 0; value <= 1; ++value) {
        wang_memset(&receipt, 0, sizeof(receipt));
        fs_i64 job = wang_task_spawn_resumable(entry, 3, REVISIT, EDGES, target, other, token, value);
        REQUIRE(job && wang_task_join(job));
        REQUIRE(receipt.calls == 3 && receipt.releases == 1);
        REQUIRE(receipt.outcomes[0] == 3 && receipt.outcomes[1] == 4 && receipt.outcomes[2] == 3);
    }
    wang_task_drain();
    REQUIRE(!fs_live_resume && !fs_dormant_resumes && !fs_pending_workers);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    int line = controls();
    if (line) return line;
    for (int cancel = 0; cancel <= 3; ++cancel) {
        if ((line = distinct(cancel))) return line;
    }
    return 0;
}
