/* Private scheduler test with a stand-in for compiled checked stores.
 * Arithmetic lowering and stdout are independently checked on the PE. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_writeback_image_base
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
#define THREE (1ll << 41)
#define FOUR (2ll << 41)
#define GUARD (1ll << 45)
#define SIGNED_SUM (1ll << 46)
#define BYTE_SUM (3ll << 46)
#define RANGE (UNIT | 0x470024ll | GUARD)
#define EDGES 0x602ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)
enum { BYTE_FULL, BYTE_BREAK, INT_BREAK, FAULT, CANCEL, BAD_MASK, BYTE_HIGH, BYTE_LOW,
       INT_HIGH, INT_LOW, ALTER_HELD, ALTER_BOOL, UNUSED, READ_ONLY };
static int mode, three, steps, exits, drops, slot, live_mask;
static fs_i64 input[3], arc, route;
static fs_handle gates[3];
static FsResume *ticket;
static void gated(fs_ptr event) { CHECK(WaitForSingleObject(event, 3500) == 0); }

static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s == ticket->slots && ticket->targets == route && ticket->edges == EDGES);
    CHECK(s[0] == input[0] && s[1] == input[1] && s[2] == input[2]);
    CHECK(s[3] == (three ? 0 : arc) && fs_live_resume == 1 && !drops);
    if (control == 2) {
        ++drops;
        CHECK(s[5] == 1);
        if (three) CHECK(!s[7]);
        else {
            CHECK(s[6] == arc && (s[MASK] & 4) && wang_ownership(226, arc, 0) == 3);
            wang_ownership(222, s[6], 0);
            wang_ownership(222, s[3], 0);
        }
        if (mode == READ_ONLY) CHECK(s[7] == 41);
        else if (mode > INT_BREAK) {
            /* The second callback changed a private word but did not
             * commit an epoch. Neither partial value reaches release. */
            CHECK(pc == 2 && s[4] == 1 && s[MASK] == live_mask);
            CHECK(s[slot] == (three ? 1 : 4));
            CHECK(ticket->remaining == (three ? 1 : 2));
        }
        return 0;
    }
    CHECK(control == 3);
    if (pc == 1) {
        CHECK(!s[MASK] && !s[4]);
        s[5] = 1;
        if (!three) s[6] = wang_ownership(221, arc, 0);
        s[slot] = three ? 0 : mode == READ_ONLY ? 41 : 250;
        s[MASK] = live_mask;
        return 2;
    }
    CHECK(s[5] && (three ? s[7] == 0 : s[6] == arc));
    if (pc == 3) {
        CHECK(!exits++ && s[MASK] == live_mask - 1);
        CHECK(s[4] == (mode == BYTE_FULL ? 4 : 1));
        CHECK(s[slot] == (mode == INT_BREAK ? 3 : mode == BYTE_BREAK ? 10 : 34));
        return 0;
    }
    CHECK(pc == 2 && !exits && s[MASK] == live_mask && s[4] == steps);
    CHECK(ticket->remaining == (three ? 2 : 3) - steps);
    if (mode == READ_ONLY) { ++steps; ++s[7]; ++s[4]; return 2; }
    if (three) {
        CHECK(s[6] == (steps ? 1 : 0));
        s[6] += s[4] + 1;
    } else {
        fs_i64 local = wang_ownership(221, s[6], 0);
        CHECK(local == arc && wang_ownership(226, arc, 0) == 4);
        CHECK(s[7] == (steps ? 4 + 10 * (steps - 1) : 250));
        s[7] = (s[7] + 4) & 255;
        s[7] = (s[7] + 2) & 255;
        if (!steps) CHECK(!s[7]);
        wang_ownership(222, local, 0);
    }
    ++steps;
    if (steps == 2) {
        if (mode == FAULT) {
            CHECK(wang_task_record_panic("division by zero", 16));
            CHECK(wang_task_record_panic("secondary", 9));
            return 0;
        }
        if (mode == INT_BREAK || mode == BYTE_BREAK) {
            --s[MASK];
            return 3;
        }
        if (mode == CANCEL) CHECK(wang_task_cancel(WORD(fs_cur_task())));
        if (mode == BAD_MASK) s[MASK] &= ~4ll;
        if (mode == BYTE_HIGH) s[7] = 256;
        if (mode == BYTE_LOW) s[7] = -1;
        if (mode == INT_LOW) s[6] = -2147483649ll;
        if (mode == INT_HIGH) s[6] = 0xffffffffll;
        if (mode == ALTER_HELD) s[6] = s[2];
        if (mode == ALTER_BOOL) s[5] = 0;
        if (mode == UNUSED) s[7] = 23;
    }
    if (!three && (mode == BYTE_FULL || steps != 2)) s[7] = (s[7] + 4) & 255;
    if (++s[4] == 4) { --s[MASK]; return 3; }
    return 2;
}

static fs_i64 start(fs_i64 bits, fs_i64 edges, fs_i64 tail) {
    return wang_task_spawn_resumable(WORD(observe), 3, bits, edges, input[0], input[1], input[2], tail);
}
static void reject(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    fs_i64 bytes = RANGE | FOUR | BYTE_SUM;
    fs_i64 ints = RANGE | THREE | SIGNED_SUM;
    CHECK(!start(RANGE | FOUR | (2ll << 46), EDGES, arc));
    CHECK(!start(RANGE | THREE | (2ll << 46), EDGES, 0));
    CHECK(!start(RANGE | FOUR | SIGNED_SUM, EDGES, arc));
    CHECK(!start(RANGE | THREE | BYTE_SUM, EDGES, 0));
    CHECK(!start(RANGE | THREE, EDGES, 0));
    CHECK(!start(bytes ^ GUARD, EDGES, arc));
    CHECK(!start(ints ^ GUARD, EDGES, 0));
    CHECK(!start(bytes | (1ll << 48), EDGES, arc));
    CHECK(!start(bytes | (1ll << 44), EDGES, arc));
    CHECK(!start(ints | (1ll << 43), EDGES, 0));
    CHECK(!start(ints, EDGES, arc));
    CHECK(!start(bytes, EDGES, 0));
    CHECK(!start(bytes, EDGES, input[1]));
    CHECK(!start(bytes, 0x402, arc));
    CHECK(!start(ints ^ UNIT, EDGES, 0));
    CHECK(head == fs_task_registry && LIVE == live && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!steps && !drops && wang_ownership(226, arc, 0) == 1);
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
    three = mode == INT_BREAK || mode == INT_LOW || mode == INT_HIGH || mode == UNUSED;
    slot = three ? 6 : 7;
    live_mask = three ? 7 : 15;
    route = three ? (UNIT | GUARD | SIGNED_SUM | 0x370024ll) :
            mode == READ_ONLY ? RANGE : RANGE | BYTE_SUM;
    steps = exits = drops = 0;
    ticket = 0;
    for (int i = 0; i < 3; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(input[i]);
    }
    arc = three ? 0 : wang_ownership(220, 41, 0);
    if (!three) CHECK(arc);
    if (mode == BYTE_FULL) reject();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = start(route | (three ? THREE : FOUR), EDGES, three ? 0 : wang_ownership(221, arc, 0));
    CHECK(job);
    parked(job, 1);
    CHECK(SetEvent(gates[0]));
    parked(job, 2);
    CHECK(fs_next_worker_id == before + 1 && !wang_task_done(input[1]));
    CHECK(SetEvent(gates[1]));
    int success = mode <= INT_BREAK;
    if (success) {
        parked(job, 3);
        CHECK(!wang_task_done(input[2]) && SetEvent(gates[2]));
    }
    CHECK(wang_task_join(job) == success);
    CHECK(wang_task_cancelled(job) == (mode == CANCEL));
    CHECK(wang_task_failed(job) == (!success && mode != CANCEL));
    CHECK(steps == (mode == BYTE_FULL ? 4 : mode == READ_ONLY ? 1 : 2));
    CHECK(exits == success && drops == 1 && fs_next_worker_id == before + 1 + steps + exits);
    CHECK(!fs_live_resume && !fs_dormant_resumes);
    if (!three) CHECK(wang_ownership(226, arc, 0) == 1);
    if (!success) CHECK(!wang_task_done(input[2]) && !wang_task_cancelled(input[2]));
    for (int i = 0; i < 3; ++i) {
        CHECK(!TASK(input[i])->waiters && SetEvent(gates[i]));
        CHECK(wang_task_join(input[i]));
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1);
    if (!three) wang_ownership(222, arc, 0);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = BYTE_FULL; i <= READ_ONLY; ++i) run(i);
    return 0;
}
