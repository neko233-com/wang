/* Graph predicate stand-ins, real captures and real Win64 scheduler.
 * The generated predicates themselves are exercised by the Wang fixture. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_graph_image_base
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
#define OWNER ((1ll << 40) | 0x70924ll)
#define LAST ((1ll << 40) | 0xf3924ll)
#define WIDTH (2ll << 41)
#define EIGHT 0x0080404030080806ll
#define SEVEN 0x0000404030080806ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)

enum { NORMAL, CANCEL_SECOND, BAD_JUMP, BAD_EPOCH, FAIL_PREDICATE };
static int owner, left, mode, visited, released, decisions;
static fs_i64 input[4], arc;
static fs_handle gates[4];

static void gated(fs_ptr event) {
    CHECK(WaitForSingleObject(event, 3500) == 0);
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s[0] == input[0] && s[1] == input[1] && s[2] == input[2]);
    CHECK(s[3] == (owner ? arc : input[3]));
    if (control == 2) {
        if (owner) {
            if (mode == FAIL_PREDICATE) CHECK(s[MASK] == 7 && !s[8]);
            if (s[MASK] & 16) wang_ownership(222, s[8], 0);
            if (s[MASK] & 2) wang_ownership(222, s[5], 0);
            wang_ownership(222, s[3], 0);
        }
        ++released;
        return 0;
    }
    CHECK(pc >= 1 && pc <= (owner ? 8 : 7) && !released);
    int first = pc == 1 || pc == 4 || (owner && pc >= 7);
    CHECK(control == (first && !left ? 4 : 3));
    visited = 10 * visited + (int)pc;
    if (pc == 1) {
        CHECK(!decisions && !s[MASK]);
        ++decisions;
        s[4] = control == 3;
        if (owner) {
            s[5] = wang_ownership(221, s[3], 0);
            s[6] = wang_ownership(227, s[5], 0);
            CHECK(s[5] && wang_ownership(226, arc, 0) == 3);
        }
        s[MASK] = owner ? 7 : 1;
        return s[4] ? 2 : 3;
    }
    CHECK(s[4] == left);
    if (pc == 4) {
        CHECK(decisions == 1 && s[MASK] == (owner ? 7 : 1));
        ++decisions;
        fs_i64 b = control == 3;
        if (owner) {
            fs_i64 another = wang_ownership(221, s[3], 0);
            CHECK(another && wang_ownership(226, arc, 0) == 4);
            fs_i64 sum = s[6] + wang_ownership(227, another, 0);
            if (mode == FAIL_PREDICATE) {
                CHECK(s[6] == -7 && sum == -14);
                const char *error = "second predicate fault";
                CHECK(wang_task_record_panic(error, wang_strlen(error)));
                wang_ownership(222, another, 0); /* failed call: no second commit */
                CHECK(wang_ownership(226, arc, 0) == 3);
                return 0;
            }
            s[7] = b;
            s[8] = another;
            s[9] = sum;
        } else s[5] = b;
        s[MASK] = owner ? 63 : 3;
        if (mode == BAD_JUMP) return 7;
        if (mode == BAD_EPOCH) s[MASK] |= 256;
        return !b ? 5 : 6;
    }
    if (pc < 7) {
        CHECK(pc == (decisions == 1 ? (left ? 2 : 3) : (left ? 6 : 5)));
        if (owner) {
            fs_i64 local = wang_ownership(221, s[decisions == 1 ? 5 : 8], 0);
            CHECK(local && wang_ownership(227, local, 0) == s[6]);
            CHECK(wang_ownership(226, arc, 0) == 3 + decisions);
            wang_ownership(222, local, 0);
        }
        return pc <= 3 ? 4 : 7;
    }
    CHECK(decisions == 2 && s[owner ? 7 : 5] == left);
    if (owner) {
        CHECK(s[9] == 82 && wang_ownership(226, arc, 0) == 4);
        if (pc == 7) {
            CHECK(s[MASK] == 63);
            s[10] = control == 3;
            s[MASK] = 127;
            return 8;
        }
        CHECK(s[MASK] == 127 && s[10] == left);
    }
    return 0;
}

static fs_i64 start(fs_i64 n, fs_i64 bits, fs_i64 edges, fs_i64 tail) {
    return wang_task_spawn_resumable(WORD(observe), n, bits, edges,
                                     input[0], input[1], input[2], tail);
}
static void reject(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    CHECK(fs_unit_route(WANG_RESUME_CAPTURED_UNIT, 8, WANG_UNIT_MAXIMUM_EDGES));
    CHECK(!fs_unit_graph(WANG_RESUME_CAPTURED_UNIT, 8, WANG_UNIT_MAXIMUM_EDGES));
    CHECK(!start(8, OWNER | WIDTH, WANG_UNIT_MAXIMUM_EDGES, arc));
    CHECK(!start(8, WANG_RESUME_CAPTURED_UNIT | WIDTH, EIGHT, arc));
    CHECK(!start(8, OWNER | (3ll << 41), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH | (1ll << 44), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH | (1ll << 43), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH, SEVEN, arc));
    CHECK(!start(7, OWNER | WIDTH, SEVEN, arc));
    CHECK(!start(8, OWNER | WIDTH, EIGHT, input[3]));
    CHECK(!start(7, LAST | WIDTH, SEVEN, arc));
    CHECK(!start(7, LAST | WIDTH, SEVEN | (1ll << 30), input[3]));
    CHECK(!start(7, LAST | WIDTH, SEVEN, 0));
    CHECK(!start(7, (LAST | WIDTH) ^ (1ll << 8), SEVEN, input[3]));
    CHECK(head == fs_task_registry && live == LIVE && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!released && !visited && wang_ownership(226, arc, 0) == 1);
}

static void parked(fs_i64 job, int pc, int slot, int mask) {
    fs_u64 end = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && !f->next_dormant && fs_live_resume == 1 && f->task == TASK(job) &&
            !f->task->thread && f->delivery == FS_RESUME_WAITING && f->pc == pc &&
            f->targets == (owner ? OWNER : LAST) && f->edges == (owner ? EIGHT : SEVEN) &&
            f->slots[MASK] == mask && fs_resume_target(f) == TASK(input[slot]);
        for (int i = 0; i < 4; ++i)
            ok = ok && TASK(input[i])->waiters == (i == slot ? f : 0);
        fs_heap_leave();
        if (ok) return;
        Sleep(1);
    } while (GetTickCount64() < end);
    ExitProcess(__LINE__);
}

static void run(int owns, int first_left, int which) {
    mode = which;
    left = first_left;
    owner = owns;
    visited = released = decisions = 0;
    for (int i = 0; i < 4; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(input[i]);
    }
    arc = wang_ownership(220, mode == FAIL_PREDICATE ? -7 : 41, 0);
    CHECK(arc);
    if (owner && left && mode == NORMAL) reject();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = owner ? start(8, OWNER | WIDTH, EIGHT, wang_ownership(221, arc, 0))
                       : start(7, LAST | WIDTH, SEVEN, input[3]);
    CHECK(job);
    parked(job, 1, 0, 0);
    if (!left) CHECK(wang_task_cancel(input[0]));
    CHECK(SetEvent(gates[0]));
    int first = left ? 1 : 2, second = left ? 2 : 1;
    parked(job, first + 1, first, owner ? 7 : 1);
    CHECK(fs_next_worker_id == before + 1 && !wang_task_done(input[second]));
    CHECK(wang_ownership(226, arc, 0) == (owner ? 3 : 1));
    CHECK(SetEvent(gates[first]));
    if (mode == NORMAL || mode == CANCEL_SECOND) {
        parked(job, second + 4, second, owner ? 63 : 3);
        CHECK(fs_next_worker_id == before + 3 && !wang_task_done(input[3]));
        CHECK(wang_ownership(226, arc, 0) == (owner ? 4 : 1));
        if (mode == CANCEL_SECOND) CHECK(wang_task_cancel(job));
        else {
            CHECK(SetEvent(gates[second]));
            if (!owner) {
                parked(job, 7, 3, 3);
                CHECK(fs_next_worker_id == before + 4);
                CHECK(SetEvent(gates[3]));
            }
        }
    }
    CHECK(wang_task_join(job) == (mode == NORMAL));
    CHECK(wang_task_failed(job) == (mode >= BAD_JUMP));
    CHECK(wang_task_cancelled(job) == (mode == CANCEL_SECOND));
    int path = left ? 124 : 134;
    if (mode == NORMAL) {
        path = path * 100 + (left ? 67 : 57);
        if (owner) path = path * 10 + 8;
    } else CHECK(!wang_task_done(input[second]) && !wang_task_cancelled(input[second]));
    CHECK(visited == path && decisions == 2 && released == 1);
    CHECK(fs_next_worker_id == before + (mode != NORMAL ? 3 : owner ? 6 : 5));
    CHECK(!fs_live_resume && !fs_dormant_resumes && wang_ownership(226, arc, 0) == 1);
    for (int i = 0; i < 4; ++i) {
        CHECK(!TASK(input[i])->waiters && SetEvent(gates[i]));
        CHECK(wang_task_join(input[i]) == (i != 0 || left));
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1);
    wang_ownership(222, arc, 0);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = 0; i <= 1; ++i) {
        for (int j = 0; j <= 1; ++j) {
            run(i, j, NORMAL);
            run(i, j, CANCEL_SECOND);
        }
        run(i, 1, BAD_JUMP);
        run(i, 0, BAD_EPOCH);
    }
    run(1, 1, FAIL_PREDICATE);
    return 0;
}
