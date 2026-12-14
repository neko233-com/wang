/* One real scheduler ticket, checked-arm stand-in only. The compiler and
 * Wang PE independently exercise match proof, arithmetic and output. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_parity_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define ROUTE ((1ll << 40) | (1ll << 46) | 0x224f0034ll)
#define FOUR (2ll << 41)
#define BITS (ROUTE | FOUR)
#define EDGES 0x602ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)

enum { NORMAL, RIGHT_FIRST, PARK_CANCEL, CANCEL, EARLY, BAD_COUNTER, BAD_CAPTURE, BAD_SUM, FAULT };
static int mode, steps, exits, drops;
static fs_i64 input[4];
static fs_handle gates[4];
static FsResume *ticket;
static void gated(fs_ptr event) { CHECK(WaitForSingleObject(event, 3500) == 0); }

static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s == ticket->slots && ticket->targets == ROUTE && ticket->edges == EDGES);
    for (int i = 0; i < 4; ++i) CHECK(s[i] == input[i]);
    CHECK(!s[7] && !drops && fs_live_resume == 1);
    if (control == 2) {
        ++drops;
        CHECK(s[5] == 1);
        if (mode <= RIGHT_FIRST) {
            CHECK(pc == 3 && s[MASK] == 6 && s[4] == 4 && s[6] == 2);
        } else {
            /* No partial write, even when a rejected callback had already
             * returned a candidate next PC, cursor and spill mask. */
            CHECK(pc == 2 && ticket->remaining == 2 && s[MASK] == 7);
            CHECK(s[4] == 1 && s[6] == -10);
        }
        return 0;
    }
    CHECK(fs_cur_task() == ticket->task && !ticket->task->parent);
    if (pc == 1) {
        CHECK(control == 3 && !s[MASK] && !s[4] && !s[5] && !s[6]);
        s[5] = 1;
        s[MASK] = 7;
        return 2;
    }
    CHECK(s[5] == 1);
    if (pc == 3) {
        CHECK(control == 3 && !exits++ && s[MASK] == 6 && !ticket->remaining);
        CHECK(steps == 4 && s[4] == 4 && s[6] == 2);
        return 0;
    }
    CHECK(pc == 2 && s[MASK] == 7 && s[4] == steps && steps < 4);
    CHECK(ticket->remaining == 3u - steps);
    CHECK(control == ((steps & 1) ? 3 : 4));
    CHECK(s[6] == (steps == 0 ? 0 : steps == 1 ? -10 : steps == 2 ? 1 : -11));
    s[6] += control == 3 ? 10 + steps : -10 - steps;
    ++steps;
    if (steps == 2) {
        if (mode == CANCEL) CHECK(wang_task_cancel(WORD(fs_cur_task())));
        if (mode == EARLY) { s[4] = 4; s[MASK] = 6; return 3; }
        if (mode == BAD_COUNTER) ++s[4];
        if (mode == BAD_CAPTURE) s[1] = s[2];
        if (mode == BAD_SUM) s[6] = 0xffffffffll;
        if (mode == FAULT) {
            CHECK(wang_task_record_panic("division by zero", 16));
            CHECK(wang_task_record_panic("secondary", 9));
            return 0;
        }
    }
    if (++s[4] == 4) { s[MASK] = 6; return 3; }
    return 2;
}

static fs_i64 start(fs_i64 bits, fs_i64 edges, fs_i64 right, fs_i64 last) {
    return wang_task_spawn_resumable(WORD(observe), 3, bits, edges, input[0], input[1], right, last);
}
static void reject(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    fs_i64 r = input[2], z = input[3];
    CHECK(!start(BITS, EDGES, input[1], z));
    CHECK(!start(BITS, EDGES, 0, z));
    CHECK(!start(BITS, EDGES, r, 0));
    CHECK(!start(BITS, EDGES, 17, z));
    CHECK(!start(BITS, EDGES, r, 17));
    CHECK(!start(BITS, 0x402, r, z));
    CHECK(!start(BITS ^ (1ll << 20), EDGES, r, z));
    CHECK(!start(BITS ^ (1ll << 28), EDGES, r, z));
    CHECK(!start(BITS | (3ll << 30), EDGES, r, z));
    CHECK(!start(BITS | (10ll << 30), EDGES, r, z));
    CHECK(!start(ROUTE | (1ll << 41), EDGES, r, 0));
    CHECK(!start(BITS | (1ll << 43), EDGES, r, z));
    CHECK(!start(BITS | (1ll << 44), EDGES, r, z));
    CHECK(!start(BITS | (1ll << 45), EDGES, r, z));
    CHECK(!start(BITS ^ (1ll << 46), EDGES, r, z));
    CHECK(!start(BITS | (1ll << 47), EDGES, r, z));
    CHECK(!start(BITS | (1ll << 48), EDGES, r, z));
    CHECK(!start((1ll << 40) | (1ll << 41) | (1ll << 46) | 0x470024ll, EDGES, r, 0));
    CHECK(head == fs_task_registry && LIVE == live && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!steps && !drops);
}

static void parked(fs_i64 job, int selected, int count) {
    fs_u64 end = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && !f->next_dormant && fs_live_resume == 1 && f->task == TASK(job) &&
            !f->task->thread && f->delivery == FS_RESUME_WAITING &&
            f->pc == (selected == 0 ? 1 : selected == 3 ? 3 : 2) &&
            f->targets == ROUTE && f->edges == EDGES && fs_counted_epoch(f) &&
            fs_resume_target(f) == TASK(input[selected]) && steps == count;
        for (int i = 0; i < 4; ++i)
            ok = ok && TASK(input[i])->waiters == (i == selected ? f : 0);
        if (ok && selected == 0) ticket = f;
        if (ok && selected == 1 && mode == RIGHT_FIRST && TASK(input[2])->done) {
            /* Stale identity cannot claim this iteration, even by explicitly
             * presenting a genuine terminal from the other arm. */
            FsResume shadow;
            wang_memcpy(&shadow, f, sizeof(shadow));
            fs_resume_claim(&shadow, TASK(input[2]));
            CHECK(shadow.delivery == FS_RESUME_WAITING);
            shadow.remaining = 4;
            CHECK(!fs_counted_epoch(&shadow));
            CHECK(!fs_scope_bind(TASK(input[0]), &shadow, 0, 0));
        }
        fs_heap_leave();
        if (ok) { CHECK(f == ticket); return; }
        Sleep(1);
    } while (GetTickCount64() < end);
    ExitProcess(__LINE__);
}

static void run(int which) {
    mode = which;
    steps = exits = drops = 0;
    ticket = 0;
    for (int i = 0; i < 4; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(input[i]);
    }
    if (mode == NORMAL) reject();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = start(BITS, EDGES, input[2], input[3]);
    CHECK(job);
    parked(job, 0, 0);
    CHECK(SetEvent(gates[0]));
    parked(job, 1, 0);
    if (mode == RIGHT_FIRST) {
        CHECK(SetEvent(gates[2]) && wang_task_join(input[2]));
        parked(job, 1, 0);
    }
    CHECK(fs_next_worker_id == before + 1);
    CHECK(wang_task_cancel(input[1]) && SetEvent(gates[1]));
    CHECK(!wang_task_join(input[1]) && wang_task_cancelled(input[1]));
    if (mode != RIGHT_FIRST) {
        parked(job, 2, 1);
        CHECK(fs_next_worker_id == before + 2 && !wang_task_done(input[2]));
        if (mode == PARK_CANCEL) CHECK(wang_task_cancel(job));
        else CHECK(SetEvent(gates[2]));
    }
    int success = mode <= RIGHT_FIRST;
    int cancelled = mode == CANCEL || mode == PARK_CANCEL;
    if (success) {
        parked(job, 3, 4);
        CHECK(fs_next_worker_id == before + 5 && !wang_task_done(input[3]));
        CHECK(SetEvent(gates[3]));
    }
    CHECK(wang_task_join(job) == success);
    CHECK(wang_task_cancelled(job) == cancelled);
    CHECK(wang_task_failed(job) == (!success && !cancelled));
    CHECK(steps == (success ? 4 : mode == PARK_CANCEL ? 1 : 2));
    CHECK(exits == success && drops == 1 && fs_next_worker_id == before + 1 + steps + exits);
    CHECK(!fs_live_resume && !fs_dormant_resumes);
    if (!success) CHECK(!wang_task_done(input[3]) && !wang_task_cancelled(input[3]));
    if (mode == PARK_CANCEL) CHECK(!wang_task_done(input[2]) && !wang_task_cancelled(input[2]));
    for (int i = 0; i < 4; ++i) {
        CHECK(!TASK(input[i])->waiters && SetEvent(gates[i]));
        CHECK(wang_task_join(input[i]) == (i != 1));
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = NORMAL; i <= FAULT; ++i) run(i);
    return 0;
}
