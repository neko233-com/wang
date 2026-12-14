/* Win64-only scheduler probe. The worker callback stands in for generated
 * code; it does not prove the Wang helper bodies or the generated PE. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_counted_image_base
#include "../../src/runtime.c"
#undef __ImageBase

typedef fs_i64 slot_t;
typedef fs_i64 int64_t;
typedef fs_i64 intptr_t;
#define t_alloc wang_rt_alloc
#define t_free wang_rt_free
#define t_zero(p,n) wang_memset(p,0,n)
#define t_copy wang_memcpy
#include "../../src/ownership_runtime.inc"

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define UNIT (1ll << 40)
#define WIDTH (2ll << 41)
#define GUARD (1ll << 45)
#define RANGE(n) (UNIT | 0x70024ll | ((fs_i64)(n) << 20))
#define EDGES 0x602ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)
enum { SINGLE, FULL, EARLY, EXHAUST, CANCEL_TARGET, CANCEL_WAITER, HELPER_FAULT,
       NO_PERMIT, STALE_INDEX, OVERFLOW_INDEX, INVALID_MASK, NO_BUDGET, BAD_BREAK,
       REDIRECT, ROOT_WRITE };
static int mode, trips, prefix, steps, exits, drops;
static fs_i64 input[3], arc, route;
static fs_handle gates[3];
static FsResume *ticket;
static void gated(fs_ptr event) {
    CHECK(WaitForSingleObject(event, 3500) == 0);
}

static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s == ticket->slots && ticket->targets == route && ticket->edges == EDGES);
    CHECK(s[0] == input[0] && s[1] == input[1] && s[2] == input[2]);
    CHECK(s[3] == arc && fs_live_resume == 1 && !drops);
    if (control == 2) {
        ++drops;
        CHECK((s[MASK] & 4) && s[6] == arc && wang_ownership(226, arc, 0) == 3);
        wang_ownership(222, s[6], 0);
        wang_ownership(222, s[3], 0);
        return 0;
    }
    CHECK(control == ((mode == CANCEL_TARGET && pc == 2) ? 4 : 3));
    if (pc == 1) {
        CHECK(!prefix++ && !s[MASK] && ticket->remaining == trips - 1);
        s[4] = 0;
        s[5] = control == 3;
        s[6] = wang_ownership(221, arc, 0);
        s[7] = wang_ownership(227, s[6], 0);
        s[MASK] = 15;
        return 2;
    }
    CHECK(s[5] == 1 && s[6] == arc && s[7] == 41);
    CHECK(wang_ownership(226, arc, 0) == 3);
    if (pc == 3) {
        CHECK(!exits++ && s[MASK] == 14);
        CHECK(s[4] == (mode == EARLY ? 2 : mode == CANCEL_TARGET ? 0 : trips));
        CHECK(ticket->remaining == trips - steps);
        return 0;
    }
    CHECK(pc == 2 && !exits && s[MASK] == 15 && s[4] == steps && steps < trips);
    CHECK(ticket->remaining == trips - 1 - steps);
    ++steps;
    fs_i64 local = wang_ownership(221, s[6], 0);
    CHECK(local && wang_ownership(226, arc, 0) == 4);
    int fault = mode == HELPER_FAULT && s[4] == 2;
    if (fault) {
        const char *reason = "counted iteration fault";
        CHECK(wang_task_record_panic(reason, wang_strlen(reason)));
    }
    wang_ownership(222, local, 0);
    if (fault) return 0;
    if ((mode == EARLY && s[4] == 2) || mode == NO_PERMIT || control == 4) {
        s[MASK] = 14;
        return 3;
    }
    if (mode == STALE_INDEX) return 2;
    if (mode == OVERFLOW_INDEX) { s[4] = 0x7fffffffffffffffll; return 2; }
    if (mode == INVALID_MASK) s[MASK] = 11;
    if (mode == REDIRECT) s[1] = s[2];
    if (mode == ROOT_WRITE) s[7] = s[4];
    ++s[4];
    if (mode == NO_BUDGET) return 2;
    if (s[4] == trips || mode == BAD_BREAK) {
        s[MASK] = 14;
        return 3;
    }
    return 2;
}

static fs_i64 start(fs_i64 n, fs_i64 bits, fs_i64 edges, fs_i64 tail) {
    return wang_task_spawn_resumable(WORD(observe), n, bits, edges,
                                     input[0], input[1], input[2], tail);
}
static void reject(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    fs_i64 bits = RANGE(4) | WIDTH | GUARD;
    CHECK(fs_unit_route(WANG_RESUME_UNIT_CHAIN, 3, 0x402));
    CHECK(fs_unit_route(WANG_UNIT_GRAPH_OWNER, 8, WANG_UNIT_GRAPH_OWNER_EDGES));
    CHECK(wang_resume_valid_plan(3, 0x470024, EDGES));
    CHECK(!start(3, 0x470024 | GUARD, EDGES, arc));
    CHECK(!start(3, RANGE(0) | WIDTH, EDGES, arc));
    CHECK(!start(3, RANGE(9) | WIDTH, EDGES, arc));
    CHECK(!start(3, RANGE(0) | GUARD | WIDTH, 0x402, arc));
    CHECK(!start(3, bits, 0x402, arc));
    CHECK(!start(3, bits, EDGES | 1, arc));
    CHECK(!start(4, bits, EDGES, arc));
    CHECK(!start(3, bits | (1ll << 46), EDGES, arc));
    CHECK(!start(3, bits | (1ll << 44), EDGES, arc));
    CHECK(!start(3, bits | (1ll << 43), EDGES, arc));
    CHECK(!start(3, bits ^ WIDTH, EDGES, arc));
    CHECK(!start(3, bits ^ (1ll << 2), EDGES, arc));
    CHECK(!start(3, bits | (2ll << 24), EDGES, arc));
    CHECK(!start(3, bits, EDGES, input[0]));
    CHECK(!start(3, bits, EDGES, 0));
    CHECK(head == fs_task_registry && live == LIVE && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!prefix && !drops && wang_ownership(226, arc, 0) == 1);
}

static void parked(fs_i64 job, int pc) {
    fs_u64 end = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && !f->next_dormant && fs_live_resume == 1 && f->task == TASK(job) &&
            !f->task->thread && f->delivery == FS_RESUME_WAITING && f->pc == pc &&
            f->targets == route && f->edges == EDGES && fs_counted_epoch(f) &&
            fs_resume_target(f) == TASK(input[pc - 1]);
        for (int i = 0; i < 3; ++i)
            ok = ok && TASK(input[i])->waiters == (i == pc - 1 ? f : 0);
        if (ok && pc == 1) ticket = f;
        fs_heap_leave();
        if (ok) { CHECK(f == ticket); return; }
        Sleep(1);
    } while (GetTickCount64() < end);
    ExitProcess(__LINE__);
}

static void run(int which) {
    mode = which;
    trips = (mode == SINGLE || mode == NO_BUDGET) ? 1 :
            (mode == FULL || mode == HELPER_FAULT) ? 8 : 4;
    int guarded = mode == EARLY || mode == EXHAUST || mode == CANCEL_TARGET || mode == BAD_BREAK;
    route = RANGE(trips) | (guarded ? GUARD : 0);
    prefix = steps = exits = drops = 0;
    ticket = 0;
    for (int i = 0; i < 3; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(input[i]);
    }
    arc = wang_ownership(220, 41, 0);
    CHECK(arc);
    if (mode == SINGLE) reject();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = start(3, route | WIDTH, EDGES, wang_ownership(221, arc, 0));
    CHECK(job);
    parked(job, 1);
    CHECK(SetEvent(gates[0]));
    parked(job, 2);
    CHECK(fs_next_worker_id == before + 1 && !wang_task_done(input[1]));
    if (mode == CANCEL_WAITER) {
        CHECK(wang_task_cancel(job));
        CHECK(!wang_task_done(input[1]) && !wang_task_cancelled(input[1]));
    } else {
        if (mode == CANCEL_TARGET) CHECK(wang_task_cancel(input[1]));
        CHECK(SetEvent(gates[1]));
    }
    int success = mode <= CANCEL_TARGET;
    if (success) {
        parked(job, 3);
        CHECK(!wang_task_done(input[2]));
        CHECK(SetEvent(gates[2]));
    }
    CHECK(wang_task_join(job) == success);
    CHECK(wang_task_cancelled(job) == (mode == CANCEL_WAITER));
    CHECK(wang_task_failed(job) == (!success && mode != CANCEL_WAITER));
    const int expected[] = {1, 8, 3, 4, 1, 0, 3, 1, 1, 1, 1, 1, 1, 1, 1};
    CHECK(prefix == 1 && steps == expected[mode] && exits == success && drops == 1);
    CHECK(fs_next_worker_id == before + prefix + steps + exits);
    CHECK(!fs_live_resume && !fs_dormant_resumes && wang_ownership(226, arc, 0) == 1);
    if (!success) CHECK(!wang_task_done(input[2]) && !wang_task_cancelled(input[2]));
    for (int i = 0; i < 3; ++i) {
        CHECK(!TASK(input[i])->waiters && SetEvent(gates[i]));
        CHECK(wang_task_join(input[i]) == !(i == 1 && mode == CANCEL_TARGET));
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1); /* Task record only */
    wang_ownership(222, arc, 0);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = SINGLE; i <= ROOT_WRITE; ++i) run(i);
    return 0;
}
