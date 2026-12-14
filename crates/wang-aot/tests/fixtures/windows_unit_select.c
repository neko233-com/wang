/* One real Win64 continuation ticket; generated code is represented by
 * observe(). The compiler and PE tests check the actual source predicate. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_select_image_base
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
#define OWNED ((1ll << 40) | 0x70024ll)
#define FOUR ((1ll << 40) | 0xf00e4ll)
#define WIDTH (2ll << 41)
#define EDGES 0x80806ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)

enum { OK, CANCEL_ARM, SKIP_ARM, CROSS_ARM, BAD_MASK, FAIL_PREDICATE };
static fs_i64 tasks[4], arc, mask;
static fs_handle gates[4];
static int owned, left, mode, visited, drops, choices;

static void gated(fs_ptr gate) {
    CHECK(WaitForSingleObject(gate, 3000) == 0);
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(slots[0] == tasks[0] && slots[1] == tasks[1] && slots[2] == tasks[2]);
    CHECK(slots[3] == (owned ? arc : tasks[3]));
    if (control == 2) {
        if (owned) {
            if (slots[MASK] & 2) wang_ownership(222, slots[5], 0);
            wang_ownership(222, slots[3], 0);
        }
        ++drops;
        return 0;
    }
    CHECK(pc >= 1 && pc <= 4 && !drops);
    CHECK(control == ((!left && (pc == 1 || (owned && pc == 4))) ? 4 : 3));
    visited = 10 * visited + (int)pc;
    if (pc == 1) {
        CHECK(!slots[MASK] && !choices);
        ++choices;
        slots[4] = control == 3;
        if (owned) {
            fs_i64 held = wang_ownership(221, slots[3], 0);
            CHECK(held && wang_ownership(226, arc, 0) == 3);
            if (mode == FAIL_PREDICATE) {
                wang_ownership(222, held, 0); /* not yet committed */
                return -1;
            }
            slots[5] = held;
            slots[6] = wang_ownership(227, held, 0);
        }
        slots[MASK] = mask | (mode == BAD_MASK ? 8 : 0);
        if (mode == SKIP_ARM) return 4;
        return slots[4] ? 2 : 3;
    }
    CHECK(choices == 1 && slots[MASK] == mask && slots[4] == left);
    if (pc == 4) {
        if (owned) CHECK(slots[6] == 77 && wang_ownership(226, arc, 0) == 3);
        return 0;
    }
    CHECK(pc == (left ? 2 : 3));
    if (owned) {
        fs_i64 lexical = wang_ownership(221, slots[5], 0);
        CHECK(wang_ownership(226, arc, 0) == 4 && wang_ownership(227, lexical, 0) == slots[6]);
        wang_ownership(222, lexical, 0);
    }
    return mode == CROSS_ARM ? 3 : 4;
}

static fs_i64 spawn(fs_i64 layout, fs_i64 edges, fs_i64 third, fs_i64 fourth) {
    return wang_task_spawn_resumable(WORD(observe), 4, layout, edges,
                                     tasks[0], tasks[1], third, fourth);
}
static void rejected(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    CHECK(fs_unit_route(OWNED, 3, 0x402)); /* B2, same low selector */
    CHECK(!fs_unit_route(OWNED, 3, EDGES));
    CHECK(!spawn(OWNED | WIDTH, 0x402, tasks[2], arc));
    CHECK(!spawn(OWNED | WIDTH, EDGES | 8, tasks[2], arc));
    CHECK(!spawn(OWNED | WIDTH, EDGES ^ 2, tasks[2], arc));
    CHECK(!spawn(OWNED, EDGES, tasks[2], arc));
    CHECK(!spawn(OWNED | WIDTH | (1ll << 43), EDGES, tasks[2], arc));
    CHECK(!spawn(OWNED | WIDTH | (1ll << 44), EDGES, tasks[2], arc));
    CHECK(!spawn(OWNED | WIDTH, EDGES, tasks[2], 0));
    CHECK(!spawn(OWNED | WIDTH, EDGES, tasks[2], tasks[3]));
    CHECK(!spawn(FOUR | WIDTH, EDGES, tasks[2], arc));
    CHECK(!spawn(FOUR | WIDTH, EDGES, arc, tasks[3]));
    CHECK(!spawn(FOUR | WIDTH, EDGES, 0, tasks[3]));
    CHECK(!spawn((FOUR | WIDTH) ^ (1ll << 6), EDGES, tasks[2], tasks[3]));
    CHECK(LIVE == live && head == fs_task_registry && !fs_live_resume && !fs_dormant_resumes);
    CHECK(wang_ownership(226, arc, 0) == 1 && !choices && !drops);
}
static void parked(fs_i64 handle, int pc, int slot) {
    fs_u64 until = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && f->pc == pc && f->task == TASK(handle) && !f->task->thread &&
            f->targets == (owned ? OWNED : FOUR) && f->edges == EDGES && f->sites == 4 &&
            f->delivery == FS_RESUME_WAITING && !f->next_dormant && fs_live_resume == 1 &&
            f->slots[MASK] == (pc == 1 ? 0 : mask) && fs_resume_target(f) == TASK(tasks[slot]);
        for (int i = 0; i < 4; ++i)
            ok = ok && TASK(tasks[i])->waiters == (i == slot ? f : 0);
        fs_heap_leave();
        if (ok) return;
        Sleep(1);
    } while (GetTickCount64() < until);
    ExitProcess(__LINE__);
}

static void run(int owner, int take_left, int which) {
    mode = which;
    owned = owner;
    left = take_left;
    mask = owned ? 7 : 1;
    visited = drops = choices = 0;
    for (int i = 0; i < 4; ++i) {
        gates[i] = CreateEventA(0, 1, 0, 0);
        CHECK(gates[i]);
        tasks[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
        CHECK(tasks[i]);
    }
    arc = wang_ownership(220, 77, 0);
    CHECK(arc);
    if (owned && left && mode == OK) rejected();
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 fourth = owned ? wang_ownership(221, arc, 0) : tasks[3];
    fs_i64 worker = spawn((owned ? OWNED : FOUR) | WIDTH, EDGES, tasks[2], fourth);
    CHECK(worker);
    parked(worker, 1, 0);
    if (!left) CHECK(wang_task_cancel(tasks[0]));
    CHECK(SetEvent(gates[0]));
    int active = left ? 1 : 2, idle = left ? 2 : 1;
    if (mode == OK || mode == CANCEL_ARM || mode == CROSS_ARM) {
        parked(worker, active + 1, active);
        CHECK(!wang_task_done(tasks[idle]) && !wang_task_cancelled(tasks[idle]));
        if (mode == CANCEL_ARM) CHECK(wang_task_cancel(worker));
        else CHECK(SetEvent(gates[active]));
        if (!owned && mode == OK) {
            parked(worker, 4, 3);
            CHECK(SetEvent(gates[3]));
        }
    }
    CHECK(wang_task_join(worker) == (mode == OK));
    CHECK(wang_task_failed(worker) == (mode != OK && mode != CANCEL_ARM));
    CHECK(wang_task_cancelled(worker) == (mode == CANCEL_ARM));
    CHECK(!wang_task_done(tasks[idle]) && !wang_task_cancelled(tasks[idle]));
    int count = mode == OK ? 3 : mode == CROSS_ARM ? 2 : 1;
    CHECK(fs_next_worker_id == before + count && choices == 1 && drops == 1);
    CHECK(visited == (count == 3 ? (left ? 124 : 134) : count == 2 ? 12 : 1));
    CHECK(wang_ownership(226, arc, 0) == 1 && !fs_live_resume && !fs_dormant_resumes);
    for (int i = 0; i < 4; ++i) {
        CHECK(!TASK(tasks[i])->waiters && SetEvent(gates[i]));
        CHECK(wang_task_join(tasks[i]) == (i != 0 || left));
        CHECK(CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(!fs_pending_workers && LIVE == live + 1); /* observer record only */
    wang_ownership(222, arc, 0);
}
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = 0; i <= 1; ++i) {
        run(i, 1, OK);
        run(i, 0, OK);
        run(i, 0, CANCEL_ARM);
    }
    for (int mode_index = SKIP_ARM; mode_index <= FAIL_PREDICATE; ++mode_index)
        run(1, 1, mode_index);
    return 0;
}
