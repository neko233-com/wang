/* Private Win64 scheduler. Only generated code is replaced; do not infer
 * lexical variable restoration in a compiled PE from this probe. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_lexical_image_base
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
#define OWNER ((1ll << 40) | 0x70a24ll)
#define LAST ((1ll << 40) | 0xf0b24ll)
#define WIDTH (2ll << 41)
#define EIGHT 0x0080404010100c22ll
#define SEVEN 0x0000404010100c22ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)
#define SCALE 0x3ff8000000000000ll /* 1.5, not an owner */

enum { TT, TF, SKIP, BAD_CONDITION, BAD_ARM, CANCEL_INNER, STALE_EXIT, CROSS_ARM,
       WORKERS, CANCEL_MERGE };
static int mode, owner, visited, decisions, drops, locals;
static fs_i64 input[4], arc, value;
static fs_handle gates[4];
static void gated(fs_ptr event) {
    CHECK(WaitForSingleObject(event, 3500) == 0);
}
static void panic(const char *reason) {
    CHECK(wang_task_record_panic(reason, wang_strlen(reason)));
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s[0] == input[0] && s[1] == input[1] && s[2] == input[2]);
    CHECK(s[3] == (owner ? arc : input[3]));
    if (control == 2) {
        CHECK(!drops++);
        if (owner) {
            CHECK((s[MASK] & 2) && s[5] == arc && wang_ownership(226, arc, 0) == 3);
            wang_ownership(222, s[5], 0); /* only held crosses the lexical exit */
            wang_ownership(222, s[3], 0);
        }
        return 0;
    }
    CHECK(!drops && pc >= 1 && pc <= (owner ? 8 : 7));
    visited = visited * 10 + (int)pc;
    int cancelled = (mode == SKIP && (pc == 1 || pc >= 7)) || (mode == TF && pc == 2);
    CHECK(control == (cancelled ? 4 : 3));
    if (pc == 1) {
        CHECK(!s[MASK] && !decisions);
        ++decisions;
        s[4] = control == 3;
        if (owner) {
            s[5] = wang_ownership(221, arc, 0);
            s[6] = wang_ownership(227, s[5], 0);
            CHECK(s[5] && s[6] == value);
        }
        s[MASK] = owner ? 7 : 1;
        return s[4] ? 2 : 6;
    }
    CHECK(s[4] == (mode != SKIP));
    if (owner) CHECK(s[5] == arc && s[6] == value && wang_ownership(226, arc, 0) == 3);
    if (pc == 2) {
        CHECK(decisions == 1 && s[MASK] == (owner ? 7 : 1));
        ++decisions;
        if (mode == BAD_CONDITION) {
            CHECK(value == -5);
            panic("nested condition fault");
            return 0;
        }
        s[owner ? 7 : 5] = control == 3;
        if (owner) {
            s[8] = 100 + s[6];
            s[9] = SCALE;
        } else s[6] = 23;
        s[MASK] = owner ? 63 : 7;
        return control == 3 ? 3 : 4;
    }
    if (pc >= 3 && pc <= 6) {
        if (pc == 6) CHECK(mode == SKIP && s[MASK] == 7 && decisions == 1);
        else {
            CHECK(decisions == 2 && s[MASK] == (owner ? 63 : 7));
            if (owner) CHECK(s[8] == 100 + value && s[9] == SCALE && s[7] == (mode != TF));
            else CHECK(s[6] == 23);
        }
        if (owner) {
            fs_i64 local = wang_ownership(221, s[5], 0);
            ++locals;
            CHECK(local && wang_ownership(226, arc, 0) == 4);
            if (pc == 3 && mode == BAD_ARM) {
                CHECK(wang_ownership(227, local, 0) == -7);
                panic("nested arm fault");
            }
            wang_ownership(222, local, 0);
            if (pc == 3 && mode == BAD_ARM) return 0;
        }
        if (pc == 3 || pc == 4) return mode == CROSS_ARM ? 6 : 5;
        /* Retire scalar bits only. Leave stale words in place: masks, not
         * overwriting slots, determine which bindings can be observed. */
        if (mode != STALE_EXIT) s[MASK] = owner ? 7 : 1;
        return 7;
    }
    CHECK(s[MASK] == (pc == 8 ? 71 : owner ? 7 : 1));
    if (owner && pc == 7) {
        s[10] = control == 3;
        s[MASK] |= 64;
        return 8;
    }
    if (owner) CHECK(s[10] == s[4] && s[6] == wang_ownership(227, s[5], 0));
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
    CHECK(fs_unit_route(WANG_UNIT_GRAPH_OWNER, 8, WANG_UNIT_GRAPH_OWNER_EDGES));
    CHECK(fs_unit_route(WANG_UNIT_GRAPH_LAST, 7, WANG_UNIT_GRAPH_EDGES));
    CHECK(!start(8, OWNER | WIDTH, WANG_UNIT_MAXIMUM_EDGES, arc));
    CHECK(!start(8, WANG_RESUME_CAPTURED_UNIT | WIDTH, EIGHT, arc));
    CHECK(!start(8, WANG_UNIT_GRAPH_OWNER | WIDTH, EIGHT, arc));
    CHECK(!start(7, WANG_UNIT_GRAPH_LAST | WIDTH, SEVEN, input[3]));
    CHECK(!start(8, OWNER | WIDTH, WANG_UNIT_GRAPH_OWNER_EDGES, arc));
    CHECK(!start(7, LAST | WIDTH, WANG_UNIT_GRAPH_EDGES, input[3]));
    CHECK(!start(8, OWNER | (3ll << 41), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH | (1ll << 44), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH | (1ll << 43), EIGHT, arc));
    CHECK(!start(8, OWNER | WIDTH, SEVEN, arc));
    CHECK(!start(7, OWNER | WIDTH, SEVEN, arc));
    CHECK(!start(8, OWNER | WIDTH, EIGHT, input[3]));
    CHECK(!start(7, LAST | WIDTH, SEVEN, arc));
    CHECK(!start(7, LAST | WIDTH, SEVEN | (1ll << 21), input[3]));
    CHECK(!start(7, LAST | WIDTH, SEVEN, 0));
    CHECK(!start(7, (LAST | WIDTH) ^ (1ll << 8), SEVEN, input[3]));
    CHECK(head == fs_task_registry && live == LIVE && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!drops && !visited && wang_ownership(226, arc, 0) == 1);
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

static void run(int which) {
    mode = which;
    owner = which < WORKERS;
    value = mode == BAD_CONDITION ? -5 : mode == BAD_ARM ? -7 :
            mode == SKIP ? 11 : mode == TF ? 7 : 5;
    visited = decisions = drops = locals = 0;
    for (int i = 0; i < 4; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(input[i]);
    }
    arc = wang_ownership(220, value, 0);
    CHECK(arc);
    if (mode == TT) reject();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 job = owner ? start(8, OWNER | WIDTH, EIGHT, wang_ownership(221, arc, 0))
                       : start(7, LAST | WIDTH, SEVEN, input[3]);
    CHECK(job);
    parked(job, 1, 0, 0);
    if (mode == SKIP) CHECK(wang_task_cancel(input[0]));
    CHECK(SetEvent(gates[0]));
    if (mode == SKIP) {
        parked(job, 6, 2, 7);
        CHECK(!wang_task_done(input[1]) && !wang_task_cancelled(input[1]));
        CHECK(SetEvent(gates[2]));
    } else {
        parked(job, 2, 1, owner ? 7 : 1);
        CHECK(fs_next_worker_id == before + 1 && !wang_task_done(input[2]));
        if (mode == TF) CHECK(wang_task_cancel(input[1]));
        CHECK(SetEvent(gates[1]));
        if (mode != BAD_CONDITION) {
            parked(job, mode == TF ? 5 : 3, 2, owner ? 63 : 7);
            CHECK(fs_next_worker_id == before + (mode == TF ? 3 : 2));
            CHECK(wang_ownership(226, arc, 0) == (owner ? 3 : 1));
            if (mode == CANCEL_INNER) CHECK(wang_task_cancel(job));
            else CHECK(SetEvent(gates[2]));
            if (!owner) {
                parked(job, 5, 3, 7);
                CHECK(fs_next_worker_id == before + 3);
                if (mode == CANCEL_MERGE) CHECK(wang_task_cancel(job));
                else CHECK(SetEvent(gates[3]));
            }
        }
    }
    int success = mode <= SKIP || mode == WORKERS;
    int cancelled = mode == CANCEL_MERGE || mode == CANCEL_INNER;
    CHECK(wang_task_join(job) == success);
    CHECK(wang_task_cancelled(job) == cancelled);
    CHECK(wang_task_failed(job) == (!success && !cancelled));
    const int path[] = {123578, 124578, 1678, 12, 123, 12, 1235, 123, 12357, 123};
    const int clones[] = {2, 2, 1, 0, 1, 0, 2, 1, 0, 0};
    int epochs = 0;
    for (int v = path[mode]; v; v /= 10) ++epochs;
    CHECK(visited == path[mode] && decisions == (mode == SKIP ? 1 : 2));
    CHECK(locals == clones[mode] && drops == 1 && fs_next_worker_id == before + epochs);
    if (mode == SKIP) CHECK(!wang_task_done(input[1]) && !wang_task_cancelled(input[1]));
    if (mode == BAD_CONDITION || mode == CANCEL_INNER) CHECK(!wang_task_done(input[2]));
    if (mode == CANCEL_MERGE) CHECK(!wang_task_done(input[3]));
    CHECK(!fs_live_resume && !fs_dormant_resumes && wang_ownership(226, arc, 0) == 1);
    for (int i = 0; i < 4; ++i) {
        CHECK(!TASK(input[i])->waiters && SetEvent(gates[i]));
        int invalid = (i == 0 && mode == SKIP) || (i == 1 && mode == TF);
        CHECK(wang_task_join(input[i]) == !invalid);
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1);
    wang_ownership(222, arc, 0);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = TT; i <= CANCEL_MERGE; ++i) run(i);
    return 0;
}
