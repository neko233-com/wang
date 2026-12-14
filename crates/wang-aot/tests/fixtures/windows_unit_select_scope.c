/* Bounded Win64 scheduler probe. The three input Tasks, parent, observer,
 * handoff, heap lock, target waiters, cancellation and capacity are real;
 * the three functions below stand in for generated callbacks. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_select_scope_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define ROUTE ((1ll << 40) | 0x70024ll)
#define LAYOUT (ROUTE | (2ll << 41) | (1ll << 44))
#define EDGES 0x80806ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)

enum { NORMAL, CANCEL_ARM, INVERT, MUTATE_CHOICE, MUTATE_CAPTURE,
       NO_TAKE, NO_COMMIT, NO_ACK, NO_MARKER, FULL };
static fs_i64 input[3], gate[3], pipe, out, ready, child, held[WANG_MAX_RESUMABLE_TASKS];
static int mode, left, visited, released, fillers;
static void gated(fs_ptr raw) {
    CHECK(wang_channel_send(ready, 1));
    wang_channel_receive(WORD(raw));
}
static fs_i64 filler(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw;
    CHECK(pc == 1 && control == 2);
    ++fillers;
    return 0;
}
static fs_i64 branch(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(slots[0] == input[0] && slots[1] == input[1] && slots[2] == input[2] && slots[3] == out);
    if (control == 2) {
        ++released;
        return 0;
    }
    CHECK(!released && fs_cur_task() && fs_cur_task()->parent);
    visited = visited * 10 + (int)pc;
    if (pc == 1) {
        CHECK(!slots[MASK] && control == (left ? 3 : 4));
        if (mode == NO_MARKER) return 0;
        if (mode == NO_ACK) { CHECK(!wang_channel_try_send(out, 1)); return 0; }
        CHECK(wang_channel_try_send(out, 1));
        slots[MASK] = 1;
        slots[4] = left;
        if (mode == MUTATE_CHOICE) slots[4] = !left;
        if (mode == MUTATE_CAPTURE) slots[1] = slots[2];
        return (left ^ (mode == INVERT)) ? 2 : 3;
    }
    CHECK(slots[MASK] == 1 && slots[4] == left);
    if (pc == 4) {
        CHECK(control == (left ? 3 : 4) && wang_channel_try_send(out, 3));
        return 0;
    }
    CHECK(control == 3 && pc == (left ? 2 : 3));
    CHECK(wang_channel_try_send(out, left ? 2 : -2));
    return 4;
}
static fs_i64 observe(fs_i64 entry, fs_i64 layout, fs_i64 edges, fs_i64 right, fs_i64 sink) {
    return wang_task_spawn_resumable(entry, 4, layout, edges, input[0], input[1], right, sink);
}
static fs_i64 start(void) {
    return observe(WORD(branch), LAYOUT, EDGES, input[2], out);
}
static void parent(fs_ptr raw) {
    FsScopeContext *ctx = raw;
    CHECK(ctx->roles == 0x2019 && ctx->seed == input[2] && ctx->seeded_entry == WORD(branch));
    CHECK(!start() && !wang_channel_try_receive(pipe) && wang_channel_receive_or(pipe, -1) == -1);
    if (mode == NO_TAKE) return;
    CHECK(wang_channel_receive(pipe) == input[2]);
    CHECK(!observe(WORD(filler), LAYOUT, EDGES, input[2], out));
    CHECK(!observe(WORD(branch), LAYOUT ^ (1ll << 41), EDGES, input[2], out));
    CHECK(!observe(WORD(branch), LAYOUT | (1ll << 43), EDGES, input[2], out));
    CHECK(!observe(WORD(branch), LAYOUT, EDGES ^ 2, input[2], out));
    CHECK(!observe(WORD(branch), LAYOUT, EDGES, input[0], out));
    CHECK(!observe(WORD(branch), LAYOUT, EDGES, input[2], ready));
    CHECK(!wang_channel_send(out, 10));
    child = start();
    CHECK(child && !start());
    CHECK(!wang_channel_send(pipe, input[2]) && !wang_channel_try_send(pipe, child));
    if (mode == NO_COMMIT) return;
    CHECK(wang_channel_send(pipe, child) && !wang_channel_send(pipe, child));
    CHECK(!wang_channel_send(out, 1));
    if (mode == NO_ACK) return;
    CHECK(wang_channel_send(out, 10));
}
static fs_i64 launch(fs_i64 seed, fs_i64 entry, fs_i64 roles) {
    FsScopeContext *ctx = wang_task_ctx_new(-1, input[0], input[1], pipe, out);
    CHECK(ctx);
    ctx->roles = roles;
    ctx->seed = seed;
    ctx->seeded_entry = entry;
    return wang_task_spawn_scoped(WORD(parent), WORD(ctx), -1);
}

static void parked(fs_i64 scope, int slot) {
    fs_u64 until = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        int ok = f && !f->next_dormant && fs_live_resume == 1 && f->task == TASK(child) &&
            !f->task->thread && f->task->parent == TASK(scope) && TASK(scope)->children == 1 &&
            f->delivery == FS_RESUME_WAITING && f->targets == ROUTE && f->edges == EDGES &&
            f->pc == slot + 1 && f->slots[MASK] == !!slot && fs_resume_target(f) == TASK(input[slot]);
        for (int i = 0; i < 3; ++i)
            ok = ok && TASK(input[i])->waiters == (i == slot ? f : 0);
        fs_heap_leave();
        if (ok) return;
        Sleep(1);
    } while (GetTickCount64() < until);
    ExitProcess(__LINE__);
}

static void run(int which, int take_left) {
    mode = which;
    left = take_left;
    visited = released = fillers = 0;
    child = 0;
    ready = wang_channel_create(3);
    out = wang_channel_create(3);
    pipe = wang_channel_create(1);
    CHECK(ready && out && pipe);
    for (int i = 0; i < 3; ++i) {
        gate[i] = wang_channel_create(1);
        input[i] = wang_task_spawn(WORD(gated), gate[i], 0);
        CHECK(gate[i] && input[i]);
    }
    for (int i = 0; i < 3; ++i) CHECK(wang_channel_receive(ready) == 1);
    fs_u64 baseline = LIVE;
    CHECK(!start() && !launch(input[2], WORD(branch), 0x2019));
    CHECK(wang_channel_send(pipe, input[2]));
    CHECK(!launch(input[1], WORD(branch), 0x2019));
    CHECK(!launch(input[2], 0, 0x2019));
    CHECK(!launch(input[2], WORD(branch), 0x2119));
    CHECK(LIVE == baseline && wang_channel_len(pipe) == 1 && !fs_chan(pipe)->private_handoff);
    int count = mode == FULL ? WANG_MAX_RESUMABLE_TASKS : 0;
    for (int i = 0; i < count; ++i) {
        held[i] = wang_task_spawn_resumable(WORD(filler), 1, (1ll << 40) | 0x10000ll, 0, input[0], out, 0, 0);
        CHECK(held[i]);
    }
    fs_i64 scope = launch(input[2], WORD(branch), 0x2019);
    CHECK(scope);
    int committed = mode != NO_TAKE && mode != NO_COMMIT;
    int ack = committed && mode != NO_ACK;
    CHECK(wang_channel_receive(out) == (ack ? 10 : 0));
    CHECK(wang_channel_receive(pipe) == (committed ? child : 0));
    CHECK(!committed || (child && child != input[2]));
    CHECK(!wang_channel_len(out));
    fs_i64 before = fs_next_worker_id;
    int active = left ? 1 : 2, idle = left ? 2 : 1;
    if (mode == FULL) {
        CHECK(wang_task_failed(child) && !wang_task_cancelled(child) && released == 1);
        CHECK(wang_channel_closed(out) && !wang_channel_receive(out));
        for (int i = 0; i < count; ++i) CHECK(wang_task_cancel(held[i]));
    }
    if (ack && mode != FULL) {
        parked(scope, 0);
        if (left) CHECK(wang_channel_send(gate[0], 1));
        else CHECK(wang_task_cancel(input[0]));
        CHECK(wang_task_join(input[0]) == left);
        CHECK(wang_channel_receive(out) == (mode == NO_MARKER ? 0 : 1));
    }
    if (mode == NORMAL || mode == CANCEL_ARM) {
        parked(scope, active);
        CHECK(!wang_task_done(input[idle]) && !wang_task_cancelled(input[idle]));
        if (mode == CANCEL_ARM) CHECK(wang_task_cancel(scope));
        else CHECK(wang_channel_send(gate[active], 1));
        CHECK(wang_task_join(scope) == (mode == NORMAL));
        CHECK(wang_task_join(child) == (mode == NORMAL));
        CHECK(!wang_task_failed(scope) && !wang_task_failed(child));
        CHECK(visited == (mode == NORMAL ? (left ? 124 : 134) : 1));
        CHECK(fs_next_worker_id == before + (mode == NORMAL ? 3 : 1));
        if (mode == NORMAL) {
            CHECK(wang_channel_receive(out) == (left ? 2 : -2) && wang_channel_receive(out) == 3);
        } else {
            CHECK(!wang_channel_len(out) && wang_channel_send(gate[active], 1));
        }
        CHECK(!wang_task_done(input[idle]) && !TASK(input[idle])->waiters);
        CHECK(wang_channel_send(gate[idle], 1));
    } else {
        /* Simulate the lowered driver's fault-first cleanup. Do not fire
         * successful markers, cancel input owners or erase a publication. */
        if (mode >= INVERT && mode <= MUTATE_CAPTURE) {
            CHECK(!wang_task_join(scope) && visited == 1 && fs_next_worker_id == before + 1);
            CHECK(!TASK(input[1])->waiters && !TASK(input[2])->waiters);
        }
        if (mode == NO_MARKER) CHECK(wang_channel_closed(out));
        if (mode == NO_ACK) CHECK(!wang_task_cancelled(child));
        wang_test_begin();
        wang_fail("first", 5);
        for (int i = (ack && mode != FULL); i < 3; ++i) {
            CHECK(!wang_task_cancelled(input[i]));
            CHECK(wang_channel_close(gate[i]));
        }
        wang_fail("second", 6);
        CHECK(wang_test_failure_pending() && wang_test_msg[0] == 'f' && !wang_test_msg[5]);
        wang_test_active = 0;
        CHECK(!wang_task_join(scope) && wang_task_failed(scope));
        if (committed) CHECK(!wang_task_join(child) && wang_task_failed(child));
        if (mode == NO_COMMIT) CHECK(wang_task_cancelled(child));
    }
    for (int i = 1; i <= 2; ++i) CHECK(wang_task_join(input[i]));
    wang_task_drain();
    CHECK(!fs_pending_workers && !fs_live_resume && !fs_dormant_resumes && !TASK(scope)->children);
    CHECK(!wang_channel_len(out) && !wang_channel_closed(ready));
    CHECK(released == !!child && fillers == count);
    CHECK(LIVE == baseline + count + 1 + !!child); /* process-lifetime Task records only */
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int mode_index = NORMAL; mode_index <= FULL; ++mode_index) {
        run(mode_index, 1);
        if (mode_index <= CANCEL_ARM) run(mode_index, 0);
    }
    return 0;
}
