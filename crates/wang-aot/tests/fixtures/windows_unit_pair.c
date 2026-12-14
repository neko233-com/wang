/* Exercise both PCs on one real Win64 scheduler ticket. Keep test receipts
 * outside the frame under test. This test does not model Wang Arc cleanup. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_pair_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)
#define PAIR ((1ll << 40) | 0x30004ll)
#define EXTRA(n) ((fs_i64)(n) << 41)
#define OWNER (1ll << 43)

static fs_i64 received;
static fs_i64 record(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw; (void)pc;
    received = control;
    return 0;
}

/* No unknown delivery, duplicate, forged PC or cycle may invoke a body.
 * Controls 0/1 and signed-child payloads keep their existing meanings. */
static int controls(void) {
    FsTaskRec target = {0};
    FsResume f = {0};
    f.entry = record;
    f.pc = 2;
    f.sites = 2;
    f.edges = 2;
    f.targets = PAIR;
    f.slots[0] = f.slots[1] = (fs_i64)(fs_size_t)&target;
    for (int i = 0; i < WANG_RESUME_SPILLS; ++i) f.slots[4 + i] = 700 + i;
    const FsResumeDelivery invalid[] = {
        FS_RESUME_WAITING, FS_RESUME_START, FS_RESUME_CYCLE, (FsResumeDelivery)99
    };
    received = -99;
    for (unsigned i = 0; i < sizeof(invalid) / sizeof(invalid[0]); ++i) {
        f.delivery = invalid[i];
        REQUIRE(fs_resume_invoke(&f) == -1 && received == -99);
    }
    f.pc = 3;
    f.delivery = FS_RESUME_COMPLETED;
    REQUIRE(fs_resume_invoke(&f) == -1 && received == -99);
    f.pc = 2;
    f.targets |= EXTRA(1); /* admission bits must never reach the body */
    f.delivery = FS_RESUME_COMPLETED;
    REQUIRE(fs_resume_invoke(&f) == -1 && received == -99);
    f.targets = PAIR;
    f.edges = 0;
    f.delivery = FS_RESUME_COMPLETED;
    REQUIRE(fs_resume_invoke(&f) == -1 && received == -99);
    f.edges = 2;

    const FsResumeDelivery terminal[] = {FS_RESUME_COMPLETED, FS_RESUME_CANCELLED, FS_RESUME_FAILED};
    for (int pc = 1; pc <= 2; ++pc) {
        f.pc = pc;
        for (int i = 0; i < 3; ++i) {
            f.delivery = terminal[i];
            REQUIRE(!fs_resume_invoke(&f) && received == 3 + i);
            received = -99;
            REQUIRE(fs_resume_invoke(&f) == -1 && received == -99);
        }
    }
    for (int i = 0; i < WANG_RESUME_SPILLS; ++i) REQUIRE(f.slots[4 + i] == 700 + i);

    f.targets = 0x30004;
    f.delivery = FS_RESUME_COMPLETED;
    REQUIRE(!fs_resume_invoke(&f) && received == 1);
    f.delivery = FS_RESUME_FAILED;
    REQUIRE(!fs_resume_invoke(&f) && received == 0);
    f.targets = WANG_RESUME_PRODUCED_I32;
    f.sites = f.pc = 1;
    f.edges = 0;
    f.observed_i32 = &target;
    target.i32_value = -37;
    target.i32_staged = 1;
    fs_heap_enter();
    fs_resume_claim(&f, &target);
    fs_heap_leave();
    received = -99;
    REQUIRE(!fs_resume_invoke(&f) && received == 0);
    REQUIRE(f.slots[WANG_RESUME_I32_VALUE] == -37 && f.slots[WANG_RESUME_I32_KIND] == FS_CHILD_READY);
    return 0;
}

enum { BOTH, SAME, CANCEL_FIRST, CANCEL_SECOND, CANCEL_WAITER, BAD_JUMP };
typedef struct {
    int mode, calls, releases, corrupt;
    fs_i64 outcome[2];
} Receipt;

static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    Receipt *r = (Receipt *)(fs_size_t)slots[2];
    if (control == 2) {
        ++r->releases;
        if (r->calls) {
            for (int i = 0; i < WANG_RESUME_SPILLS; ++i) {
                if (slots[4 + i] != 1900 + i) r->corrupt = 1;
            }
        }
        return 0;
    }
    if (control < 3 || control > 5 || pc != r->calls + 1 || pc > 2) return -1;
    r->outcome[r->calls++] = control;
    if (pc == 1) {
        for (int i = 0; i < WANG_RESUME_SPILLS; ++i) slots[4 + i] = 1900 + i;
        return r->mode == BAD_JUMP ? 3 : 2;
    }
    for (int i = 0; i < WANG_RESUME_SPILLS; ++i) {
        if (slots[4 + i] != 1900 + i) return -1;
    }
    return 0;
}

static void gated(fs_ptr gate) {
    if (WaitForSingleObject(gate, 3000) != 0) ExitProcess(245);
}

static int parked(fs_i64 handle, int pc, fs_i64 target) {
    fs_u64 stop = GetTickCount64() + 1500;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && f->pc == pc && f->targets == PAIR && f->edges == 2 && f->sites == 2 &&
            f->delivery == FS_RESUME_WAITING && fs_live_resume == 1 && !f->next_dormant &&
            (fs_i64)(fs_size_t)f->task == handle && !f->task->thread &&
            (fs_i64)(fs_size_t)fs_resume_target(f) == target;
        fs_heap_leave();
        if (ok) return 1;
        Sleep(1);
    } while (GetTickCount64() < stop);
    return 0;
}

static int run_pair(int mode) {
    Receipt r = {0};
    r.mode = mode;
    fs_i64 token = (fs_i64)(fs_size_t)&r;
    fs_i64 callback = (fs_i64)(fs_size_t)observe;
    fs_i64 worker = (fs_i64)(fs_size_t)gated;
    fs_handle g1 = CreateEventA(0, 1, 0, 0), g2 = CreateEventA(0, 1, 0, 0);
    REQUIRE(g1 && g2);
    fs_i64 a = wang_task_spawn(worker, (fs_i64)(fs_size_t)g1, 0);
    fs_i64 b = mode == SAME ? a : wang_task_spawn(worker, (fs_i64)(fs_size_t)g2, 0);
    REQUIRE(a && b);
    fs_i64 shape = PAIR | EXTRA(1);
    fs_i64 last = 0;
    if (mode == BOTH) {
        FsTaskRec *head = fs_task_registry;
#define REJECT(n,word,e,t,u,v) REQUIRE(!wang_task_spawn_resumable(callback, n, word, e, a, t, u, v))
        REJECT(1, shape, 2, b, token, 0);
        REJECT(2, shape, 0, b, token, 0);
        REJECT(2, shape, 3, b, token, 0);
        REJECT(2, shape ^ 4, 2, b, token, 0);
        REJECT(2, shape ^ (1ll << 17), 2, b, token, 0);
        REJECT(2, shape | WANG_RESUME_PRODUCED_I32, 2, b, token, 0);
        REJECT(2, shape, 2, token, token, 0); /* forged second Task */
        REJECT(2, shape, 2, 0, token, 0);
        REJECT(2, PAIR, 2, b, 0, 0);
        REJECT(2, shape, 2, b, 0, 0);
        REJECT(2, shape, 2, b, token, 1);
        REJECT(2, shape | OWNER, 2, b, token, 0);
        REJECT(2, PAIR | EXTRA(2), 2, b, token, 0);
        REJECT(2, PAIR | EXTRA(2) | OWNER, 2, b, 0, 1);
        REJECT(2, PAIR | EXTRA(3), 2, b, token, 0);
#undef REJECT
        REQUIRE(fs_task_registry == head && !fs_live_resume && !r.calls && !r.releases);
        shape = PAIR | EXTRA(2);
        last = token;
    } else if (mode == SAME) {
        shape = PAIR | EXTRA(2) | OWNER; /* a zero final scalar is valid */
    }
    fs_i64 handle = wang_task_spawn_resumable(callback, 2, shape, 2, a, b, token, last);
    REQUIRE(handle && parked(handle, 1, a));
    if (mode == CANCEL_FIRST) REQUIRE(wang_task_cancel(a));
    SetEvent(g1);
    REQUIRE(wang_task_join(a) == (mode != CANCEL_FIRST));
    if (mode != SAME && mode != BAD_JUMP) {
        REQUIRE(parked(handle, 2, b));
        if (mode == CANCEL_SECOND) REQUIRE(wang_task_cancel(b));
        if (mode == CANCEL_WAITER) {
            REQUIRE(wang_task_cancel(handle) && !wang_task_join(handle));
            REQUIRE(wang_task_cancelled(handle) && !wang_task_done(b));
        }
    }
    SetEvent(g2);
    wang_task_drain(); /* drain the dropped observer before querying its status */
    REQUIRE(wang_task_join(b) == (mode != CANCEL_SECOND));
    REQUIRE(wang_task_join(handle) == (mode != CANCEL_WAITER && mode != BAD_JUMP));
    REQUIRE(wang_task_failed(handle) == (mode == BAD_JUMP));
    REQUIRE(r.calls == ((mode == CANCEL_WAITER || mode == BAD_JUMP) ? 1 : 2));
    REQUIRE(r.outcome[0] == (mode == CANCEL_FIRST ? 4 : 3));
    REQUIRE(r.calls == 1 || r.outcome[1] == (mode == CANCEL_SECOND ? 4 : 3));
    REQUIRE(r.releases == 1 && !r.corrupt && !fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    CloseHandle(g1);
    CloseHandle(g2);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    int line = controls();
    if (line) return line;
    for (int mode = BOTH; mode <= BAD_JUMP; ++mode) {
        if ((line = run_pair(mode))) return line;
    }
    return 0;
}
