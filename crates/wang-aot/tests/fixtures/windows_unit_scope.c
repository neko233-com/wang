/* C1: substitute only the two OS failure edges and generated thunks.
 * All handles, queues, channel deliveries and cancellation are real. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_scope_image_base
#define TlsSetValue probe_set_tls
#define CreateThread probe_thread
#include "../../src/runtime.c"
#undef CreateThread
#undef TlsSetValue
#undef __ImageBase

extern fs_bool TlsSetValue(fs_dword, fs_ptr);
extern fs_handle CreateThread(fs_ptr, fs_size_t, fs_ptr, fs_ptr, fs_dword, fs_dword *);

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)
#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define ROUTE ((1ll << 40) | 0x10000ll)
#define CHILD (ROUTE | (1ll << 44))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)

enum { READY, CANCEL, NO_TLS, NO_BODY_SEND, NO_SEND_AFTER_BIND, CAPACITY };
static int mode, fail_create, calls, releases, parents, sends, fillers;
static fs_i64 target, effects, issued;
static fs_i64 held[WANG_MAX_RESUMABLE_TASKS];

fs_bool probe_set_tls(fs_dword slot, fs_ptr ptr) {
    if (mode == NO_TLS && ptr && ((FsTaskRec *)ptr)->scope_phase == FS_SCOPE_OPEN) return 0;
    return TlsSetValue(slot, ptr);
}
fs_handle probe_thread(fs_ptr sa, fs_size_t stack, fs_ptr start, fs_ptr arg,
                       fs_dword flags, fs_dword *tid) {
    if (fail_create && start == (fs_ptr)fs_task_tramp) return 0;
    return CreateThread(sa, stack, start, arg, flags, tid);
}

static void gated(fs_ptr gate) {
    if (gate) CHECK(WaitForSingleObject(gate, 5000) == 0);
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(pc == 1 && slots[0] == target && slots[1] == effects && !slots[2] && !slots[3]);
    if (control == 2) ++releases;
    else {
        CHECK(control == 3 && mode == READY);
        ++calls;
    }
    return 0;
}
static fs_i64 filler(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw;
    CHECK(control == 2 && pc == 1);
    ++fillers;
    return 0;
}
static fs_i64 child(fs_i64 route, fs_i64 dependency, fs_i64 output) {
    return wang_task_spawn_resumable(WORD(observe), 1, route, 0, dependency, output, 0, 0);
}

static void parent(fs_ptr raw) {
    fs_i64 *ctx = (fs_i64 *)raw;
    fs_i64 handoff = FS_SCOPE_ROLE(ctx, 2);
    ++parents;
    CHECK(fs_cur_task() && !fs_cur_task()->tok && !fs_cur_task()->detached);
    if (mode == NO_BODY_SEND) return;
    CHECK(!child(ROUTE, target, effects)); /* cannot drop the admission marker */
    CHECK(!child(CHILD, target, handoff));
    CHECK(!child(CHILD | (1ll << 41), target, effects));
    issued = child(CHILD, target, effects);
    CHECK(issued && !child(CHILD, target, effects));
    if (mode == NO_SEND_AFTER_BIND) return;
    CHECK(!wang_channel_send(handoff, target));
    CHECK(!wang_channel_try_send(handoff, issued));
    CHECK(wang_channel_send(handoff, issued));
    CHECK(!wang_channel_send(handoff, issued));
    ++sends;
}
static fs_i64 start(fs_i64 h, fs_i64 roles) {
    fs_ptr ctx = roles == 0x1e /* effects, target, children */
        ? wang_task_ctx_new(3, effects, target, h, roles)
        : wang_task_ctx_new(3, target, h, effects, roles);
    return wang_task_spawn_scoped(WORD(parent), WORD(ctx), -1);
}

static void foreign(fs_ptr unused) {
    (void)unused;
    CHECK(!child(CHILD, target, effects));
}
static int rejected(void) {
    target = wang_task_spawn(WORD(gated), 0, 0);
    effects = wang_channel_create(2);
    fs_i64 h = wang_channel_create(1);
    REQUIRE(target && wang_task_join(target) && h && effects);
    wang_task_drain();
    fs_u64 baseline = LIVE;
    FsTaskRec *head = fs_task_registry;
    REQUIRE(!child(CHILD, target, effects));
    REQUIRE(!wang_task_spawn_scoped(WORD(parent), 0, -1));
    REQUIRE(!start(h, 0x35) && !start(h, 0x79)); /* duplicate and high role bits */
    REQUIRE(!start(effects, 0x39)); /* not exclusive */
    REQUIRE(wang_channel_try_send(h, 9) && !start(h, 0x39) && wang_channel_receive(h) == 9);
    fail_create = 1;
    REQUIRE(!start(h, 0x39));
    fail_create = 0;
    REQUIRE(!fs_chan(h)->private_handoff && !wang_channel_closed(h));
    REQUIRE(head == fs_task_registry && LIVE == baseline && !parents && !sends);
    REQUIRE(wang_task_spawn_detached(WORD(foreign), WORD(wang_task_ctx_new(0,0,0,0,0))));
    wang_task_drain();
    REQUIRE(LIVE == baseline && head == fs_task_registry);
    fs_i64 token = wang_token_new();
    REQUIRE(token && token != -1);
    fs_i64 ordinary = wang_task_spawn_scoped(WORD(foreign), 0, token);
    REQUIRE(ordinary && wang_task_join(ordinary) && TASK(ordinary)->tok == token);
    REQUIRE(!wang_token_cancelled(token));
    REQUIRE(wang_channel_send(h, 19) && wang_channel_receive(h) == 19);
    return 0;
}
static int waiting(fs_i64 owner, fs_i64 observer, fs_i64 before) {
    fs_u64 end = GetTickCount64() + 1500;
    do {
        fs_heap_enter();
        FsTaskRec *p = TASK(owner), *c = TASK(observer);
        FsResume *f = fs_dormant_resumes;
        int ok = p->body_finished && !p->done && !p->ctx && !p->thread &&
            p->children == 1 && c->parent == p && !c->detached && !c->thread &&
            f && f->task == c && f->targets == ROUTE && !f->next_dormant &&
            fs_resume_target(f) == TASK(target) && TASK(target)->waiters == f &&
            fs_live_resume == 1 && fs_next_worker_id == before + 1;
        fs_heap_leave();
        if (ok) return 1;
        Sleep(1);
    } while (GetTickCount64() < end);
    return 0;
}
static int run(int kind) {
    mode = kind;
    parents = calls = releases = sends = fillers = 0;
    issued = 0;
    fs_handle gate = CreateEventA(0, 1, 0, 0);
    target = wang_task_spawn(WORD(gated), WORD(gate), 0);
    effects = wang_channel_create(2);
    fs_i64 h = wang_channel_create(1);
    REQUIRE(gate && target && effects && h);
    if (kind == CAPACITY) {
        for (int i = 0; i < WANG_MAX_RESUMABLE_TASKS; ++i) {
            held[i] = wang_task_spawn_resumable(WORD(filler), 1, ROUTE, 0, target, effects, 0, 0);
            REQUIRE(held[i]);
        }
        REQUIRE(fs_live_resume == WANG_MAX_RESUMABLE_TASKS);
    }
    fs_u64 baseline = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 owner = start(h, kind == CANCEL ? 0x1e : 0x39);
    REQUIRE(owner);
    fs_i64 observer = wang_channel_receive(h); /* bounded by process watchdog */
    int missing = kind == NO_TLS || kind == NO_BODY_SEND || kind == NO_SEND_AFTER_BIND;
    REQUIRE((observer == 0) == missing);
    REQUIRE(wang_channel_closed(h) == missing && !wang_channel_closed(effects));
    if (kind == READY || kind == CANCEL) {
        REQUIRE(waiting(owner, observer, before));
        if (kind == CANCEL) {
            REQUIRE(wang_task_cancel(owner) && !wang_task_join(owner));
            REQUIRE(wang_task_cancelled(observer) && !wang_task_done(target));
        }
    } else {
        REQUIRE(!wang_task_join(owner) && wang_task_failed(owner));
        if (kind == CAPACITY) {
            REQUIRE(observer && wang_task_failed(observer));
            for (int i = 0; i < WANG_MAX_RESUMABLE_TASKS; ++i) REQUIRE(wang_task_cancel(held[i]));
            REQUIRE(fillers == WANG_MAX_RESUMABLE_TASKS);
        }
        if (kind == NO_SEND_AFTER_BIND) REQUIRE(issued && wang_task_cancelled(issued));
    }
    REQUIRE(!wang_task_cancelled(target) && !wang_task_done(target));
    REQUIRE(SetEvent(gate));
    wang_task_drain();
    CloseHandle(gate);
    REQUIRE(wang_task_join(target) && wang_task_join(owner) == (kind == READY));
    REQUIRE(parents == (kind != NO_TLS) && sends == !missing && calls == (kind == READY));
    REQUIRE(releases == !!issued && (!observer || observer == issued));
    REQUIRE(!TASK(owner)->children && !TASK(owner)->ctx && !TASK(target)->waiters);
    REQUIRE(!fs_live_resume && !fs_dormant_resumes && !fs_pending_workers);
    /* Only task registry records survive; all private contexts and frames left.
     * The capacity run also retires the 256 preexisting filler frames. */
    REQUIRE(LIVE + fillers == baseline + 1 + !!issued);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    int line = rejected();
    if (line) return line;
    for (int kind = READY; kind <= CAPACITY; ++kind) {
        if ((line = run(kind))) return line;
    }
    return 0;
}
