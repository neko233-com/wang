/* Generated callback stand-ins plus controlled TLS installation failures.
 * All Task handles, scheduler edges and cancellation here are real. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_scheduled_image_base
#define TlsSetValue probe_set_tls
#include "../../src/runtime.c"
#undef TlsSetValue
#undef __ImageBase
extern fs_bool TlsSetValue(fs_dword, fs_ptr);

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define FOUR (2ll << 41)
#define PARITY ((1ll << 40) | (1ll << 46) | FOUR | 0x224f0034ll)
#define DIRECT (PARITY | (3ll << 30))
#define CHILD (DIRECT | (1ll << 44))
#define EDGES 0x602ll
#define MASK (WANG_RESUME_CAPTURES + WANG_RESUME_SPILLS)

enum { PRIOR, ROOT, INHERIT, NO_TLS, BLANK_TLS, BAD_ENTRY, PRE_CANCEL, CAPACITY };
static int mode, bodies, starts, steps, exits, drops, fillers;
static fs_i64 input[4], issued, capacity[WANG_MAX_RESUMABLE_TASKS];
static fs_handle gates[4];

fs_bool probe_set_tls(fs_dword slot, fs_ptr value) {
    if (value && ((FsTaskRec *)value)->scope_phase == FS_SCOPE_OPEN) {
        if (mode == NO_TLS) return 0;
        if (mode == BLANK_TLS) return 1; /* reported success, nothing installed */
    }
    return TlsSetValue(slot, value);
}
static void gated(fs_ptr gate) { CHECK(WaitForSingleObject(gate, 4500) == 0); }
static fs_i64 filler(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw;
    CHECK(control == 2 && pc == 1);
    ++fillers;
    return 0;
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    for (int i = 0; i < 4; ++i) CHECK(s[i] == input[i]);
    CHECK(!s[7] && !drops);
    if (control == 2) {
        ++drops;
        if (mode == INHERIT) CHECK(pc == 2 && s[MASK] == 7 && !s[4] && !s[6]);
        else if (mode == CAPACITY) CHECK(pc == 1 && !s[MASK] && !starts);
        else CHECK(mode <= ROOT && pc == 3 && s[MASK] == 6 && s[4] == 4);
        return 0;
    }
    CHECK(fs_cur_task() && !!fs_cur_task()->parent == (mode == INHERIT));
    if (pc == 1) {
        CHECK(!starts++ && control == 3 && !s[MASK] && !s[4] && !s[6]);
        s[5] = 1;
        s[MASK] = 7;
        return 2;
    }
    CHECK(s[5] == 1 && mode <= ROOT);
    if (pc == 3) {
        CHECK(!exits++ && control == 3 && steps == 4 && s[MASK] == 6);
        CHECK(s[4] == 4 && s[6] == (mode == ROOT ? 4 : 2));
        return 0;
    }
    CHECK(pc == 2 && s[MASK] == 7 && steps < 4 && s[4] == steps);
    int positive = mode == ROOT ? steps >= 2 : steps & 1;
    CHECK(control == (positive ? 3 : 4));
    s[6] += positive ? 10 + steps : -10 - steps;
    ++steps;
    if (++s[4] == 4) { s[MASK] = 6; return 3; }
    return 2;
}
static fs_i64 start(fs_i64 bits) {
    return wang_task_spawn_resumable(WORD(observe), 3, bits, EDGES, input[0], input[1], input[2], input[3]);
}

static void parent(fs_ptr raw) {
    FsScopeContext *ctx = (FsScopeContext *)raw;
    FsTaskRec *t = fs_cur_task();
    CHECK(t && !t->parent && !t->tok && !t->detached && !t->fallible && t->ctx == ctx);
    CHECK(!bodies++ && ctx->roles == 0x2000 && !ctx->child && !ctx->seed);
    CHECK(!start(DIRECT) && !start(PARITY) && !start(PARITY | (1ll << 44)));
    CHECK(!wang_task_spawn_resumable(WORD(observe), 3, CHILD, EDGES, input[3], input[1], input[2], input[0]));
    if (mode == PRE_CANCEL) CHECK(wang_task_cancel(WORD(t)));
    issued = start(CHILD);
    CHECK(!!issued == (mode == INHERIT || mode == CAPACITY));
    CHECK(issued == ctx->child && !start(CHILD));
}

static fs_i64 owner(int bad) {
    FsScopeContext *ctx = wang_task_ctx_new(-1, input[0], input[1], input[2], input[3]);
    CHECK(ctx);
    ctx->roles = 0x2000;
    ctx->seeded_entry = mode == BAD_ENTRY ? WORD(filler) : WORD(observe);
    if (bad == 1) ctx->token = -1;
    if (bad == 2) ctx->seed = input[2];
    if (bad == 3) ctx->args[0] = input[1];
    if (bad == 4) ctx->args[3] = 17;
    if (bad == 5) ctx->roles |= 1;
    if (bad == 6) ctx->seeded_entry = 0;
    if (bad == 7) ctx->sibling_entry = WORD(filler);
    if (bad == 8) ctx->child = input[2];
    if (bad == 9) ctx->release_only = 1;
    if (bad == 10) { ctx->args[0] = input[2]; ctx->args[2] = input[0]; }
    return wang_task_spawn_scoped(WORD(parent), WORD(ctx), -1);
}

static void parked(fs_i64 handle, int slot, int count, fs_i64 before) {
    fs_u64 end = GetTickCount64() + 1200;
    do {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        FsTaskRec *p = TASK(handle);
        int inherited = mode == INHERIT;
        int ok = f && !f->next_dormant && !f->task->thread &&
            f->pc == (!slot ? 1 : slot == 3 ? 3 : 2) && fs_counted_epoch(f) &&
            f->targets == ((mode == PRIOR ? PARITY : DIRECT) ^ FOUR) &&
            fs_resume_target(f) == TASK(input[slot]) && fs_live_resume == 1;
        if (inherited) {
            ok = ok && p->body_finished && !p->ctx && !p->thread && !p->done &&
                p->children == 1 && f->task->parent == p && f->task == TASK(issued);
        } else ok = ok && f->task == p && !p->parent;
        for (int i = 0; i < 4; ++i)
            ok = ok && TASK(input[i])->waiters == (i == slot ? f : 0);
        if (ok) CHECK(steps == count && fs_next_worker_id == before + inherited + starts + steps);
        fs_heap_leave();
        if (ok) return;
        Sleep(1);
    } while (GetTickCount64() < end);
    ExitProcess(__LINE__);
}
static void launch_gate(int i) {
    gates[i] = CreateEventA(0, 1, 0, 0);
    CHECK(gates[i]);
    input[i] = wang_task_spawn(WORD(gated), WORD(gates[i]), 0);
    CHECK(input[i]);
}
static void direct(int kind) {
    mode = kind;
    starts = steps = exits = drops = 0;
    for (int i = 0; i < 4; ++i) launch_gate(i);
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 pending = start(kind == ROOT ? DIRECT : PARITY);
    CHECK(pending);
    int negative = kind == ROOT ? 2 : 1;
    int positive = 3 - negative;
    parked(pending, 0, 0, before);
    CHECK(SetEvent(gates[0]));
    parked(pending, negative, 0, before);
    CHECK(wang_task_cancel(input[negative]) && SetEvent(gates[negative]));
    parked(pending, positive, kind == ROOT ? 2 : 1, before);
    CHECK(!wang_task_done(input[positive]) && SetEvent(gates[positive]));
    parked(pending, 3, 4, before);
    CHECK(SetEvent(gates[3]) && wang_task_join(pending));
    for (int i = 0; i < 4; ++i) {
        CHECK(wang_task_join(input[i]) == (i != negative));
        CHECK(!TASK(input[i])->waiters && CloseHandle(gates[i]));
    }
    wang_task_drain();
    CHECK(starts == 1 && steps == 4 && exits == 1 && drops == 1);
    CHECK(!fs_pending_workers && !fs_live_resume && !fs_dormant_resumes && LIVE == live + 1);
}

static void delegated(int kind) {
    mode = kind;
    bodies = starts = steps = exits = drops = fillers = 0;
    issued = 0;
    launch_gate(2);
    fs_i64 held = input[2];
    if (kind == INHERIT) {
        FsTaskRec *head = fs_task_registry;
        fs_u64 live = LIVE;
        for (int i = 1; i <= 10; ++i) CHECK(!owner(i));
        CHECK(!start(CHILD) && !start(DIRECT | (1ll << 45)) && !start(DIRECT ^ (1ll << 30)));
        CHECK(!wang_task_spawn_resumable(WORD(observe), 3, DIRECT, EDGES, input[0], input[1], held, held));
        CHECK(head == fs_task_registry && LIVE == live && !bodies && !starts);
    }
    if (kind == CAPACITY) {
        for (int i = 0; i < WANG_MAX_RESUMABLE_TASKS; ++i) {
            capacity[i] = wang_task_spawn_resumable(WORD(filler), 1, 0x10000, 0, held, 0, 0, 0);
            CHECK(capacity[i]);
        }
        CHECK(fs_live_resume == WANG_MAX_RESUMABLE_TASKS);
    }
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 handle = owner(0);
    CHECK(handle);
    if (kind == INHERIT) {
        parked(handle, 2, 0, before);
        CHECK(issued && starts == 1 && !steps && !drops && !wang_task_done(held));
        CHECK(wang_task_cancel(handle));
    }
    CHECK(!wang_task_join(handle));
    int cancelled = kind == INHERIT || kind == PRE_CANCEL;
    CHECK(wang_task_cancelled(handle) == cancelled && wang_task_failed(handle) == !cancelled);
    CHECK(!TASK(handle)->ctx && !TASK(handle)->children && !TASK(handle)->thread);
    CHECK(bodies == (kind != NO_TLS && kind != BLANK_TLS));
    CHECK(starts == (kind == INHERIT) && !steps && !exits && drops == !!issued);
    if (kind == INHERIT) CHECK(wang_task_cancelled(issued));
    if (kind == CAPACITY) {
        CHECK(issued && wang_task_failed(issued) && TASK(handle)->child_failed);
        for (int i = 0; i < WANG_MAX_RESUMABLE_TASKS; ++i) CHECK(wang_task_cancel(capacity[i]));
        CHECK(fillers == WANG_MAX_RESUMABLE_TASKS);
    }
    CHECK(fs_next_worker_id == before + 1 + starts && !fs_live_resume && !fs_dormant_resumes);
    CHECK(!TASK(held)->waiters && !wang_task_done(held) && !wang_task_cancelled(held));
    CHECK(SetEvent(gates[2]) && wang_task_join(held) && CloseHandle(gates[2]));
    wang_task_drain();
    for (int i = 0; i < 4; ++i) CHECK(wang_task_completed(input[i]));
    CHECK(!fs_pending_workers && LIVE + fillers == live + 1 + !!issued);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    direct(PRIOR);
    direct(ROOT);
    CHECK(!owner(0)); /* already cancelled right is not an active operand */
    for (int kind = INHERIT; kind <= CAPACITY; ++kind) delegated(kind);
    return 0;
}
