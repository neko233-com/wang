/* C1/C2: substitute only the two OS failure edges and generated thunks.
 * All handles, queues, channel deliveries and cancellation are real. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_scope_image_base
#define TlsSetValue probe_set_tls
#define CreateThread probe_thread
#include "../../src/runtime.c"
#undef CreateThread
#undef TlsSetValue
#undef __ImageBase

/* Exercise the same synchronized owner cells as the generated PE. */
typedef fs_i64 slot_t;
typedef fs_i64 int64_t;
typedef fs_i64 intptr_t;
#define t_alloc wang_rt_alloc
#define t_free wang_rt_free
#define t_zero(p,n) wang_memset(p,0,n)
#define t_copy wang_memcpy
#include "../../src/ownership_runtime.inc"

#define INLINE_ROLES 0xd1ll
#define SWAPPED_ROLES 0x5all
#define OWNED_ROLES 0x4e1ll
#define OWNED_CHILD (CHILD | (1ll << 41))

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
static fs_i64 target, effects, issued, arc, bound_token;
static int drop_arms;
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
    CHECK(pc == 1 && slots[0] == target && !slots[3]);
    if (arc) CHECK(slots[1] == arc && slots[2] == effects);
    else CHECK(slots[1] == effects && !slots[2]);
    if (control == 2) {
        if (arc) wang_ownership(222, slots[1], 0);
        ++releases;
    }
    else {
        CHECK(control == 3 && mode == READY);
        if (arc) CHECK(wang_ownership(227, slots[1], 0) == 77);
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
    FsScopeContext *ctx = (FsScopeContext *)raw;
    fs_i64 handoff = fs_scope_role(ctx, FS_ROLE_HANDOFF);
    ++parents;
    CHECK(fs_cur_task() && fs_cur_task()->tok == bound_token && !fs_cur_task()->detached);
    if (mode == NO_BODY_SEND) return;
    CHECK(!child(ROUTE, target, effects)); /* cannot drop the admission marker */
    CHECK(!child(CHILD, target, handoff));
    CHECK(!child(CHILD | (1ll << 41), target, effects));
    if (arc) {
        CHECK(!child(CHILD, target, effects));
        CHECK(!wang_task_spawn_resumable(WORD(observe), 1, OWNED_CHILD, 0, target, arc, handoff, 0));
        CHECK(!wang_task_spawn_resumable(WORD(observe), 1, OWNED_CHILD, 0, target, effects, arc, 0));
        CHECK(!wang_task_spawn_resumable(WORD(observe), 1, CHILD, 0, target, arc, effects, 0));
        fs_i64 retained = wang_ownership(221, arc, 0);
        issued = wang_task_spawn_resumable(WORD(observe), 1, OWNED_CHILD, 0, target, retained, effects, 0);
        if (!issued) wang_ownership(222, retained, 0);
        CHECK(!wang_task_spawn_resumable(WORD(observe), 1, OWNED_CHILD, 0, target, arc, effects, 0));
    } else {
        CHECK(!wang_task_spawn_resumable(WORD(observe), 1, OWNED_CHILD, 0, target, effects, handoff, 0));
        issued = child(CHILD, target, effects);
    }
    CHECK(issued && !child(CHILD, target, effects));
    if (mode == NO_SEND_AFTER_BIND) return;
    CHECK(!wang_channel_send(handoff, target));
    CHECK(!wang_channel_try_send(handoff, issued));
    CHECK(wang_channel_send(handoff, issued));
    CHECK(!wang_channel_send(handoff, issued));
    ++sends;
}
static void thunk(fs_ptr raw) {
    FsScopeContext *ctx = (FsScopeContext *)raw;
    if (!ctx->release_only && !wang_cancel_check()) parent(raw);
    else ++drop_arms;
    if (arc) wang_ownership(222, fs_scope_role(ctx, FS_ROLE_OWNER), 0);
}
static fs_i64 start(fs_i64 h, fs_i64 roles) {
    FsScopeContext *ctx = arc ? wang_task_ctx_new(-1, target, arc, effects, h)
        : roles == SWAPPED_ROLES ? wang_task_ctx_new(-1, effects, target, h, 0)
        : wang_task_ctx_new(-1, target, h, effects, 0);
    CHECK(ctx);
    ctx->roles = roles;
    ctx->token = bound_token;
    if (arc) wang_ownership(221, arc, 0);
    fs_i64 result = wang_task_spawn_scoped(WORD(thunk), WORD(ctx), -1);
    if (!result && arc) wang_ownership(222, arc, 0);
    return result;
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
    REQUIRE(!start(h, 0xc9) && !start(h, INLINE_ROLES | (1ll << 13)));
    REQUIRE(!start(h, INLINE_ROLES | FS_SCOPE_TOKEN));
    REQUIRE(!wang_task_spawn_scoped(WORD(thunk), WORD(wang_task_ctx_new(3, target, h, effects, 0x39)), -1));
    REQUIRE(!start(effects, INLINE_ROLES)); /* not exclusive */
    REQUIRE(wang_channel_try_send(h, 9) && !start(h, INLINE_ROLES) && wang_channel_receive(h) == 9);
    fail_create = 1;
    REQUIRE(!start(h, INLINE_ROLES));
    fail_create = 0;
    arc = wang_ownership(220, 77, 0);
    REQUIRE(!start(h, OWNED_ROLES | FS_SCOPE_TOKEN)); /* missing token */
    bound_token = -1;
    REQUIRE(!start(h, OWNED_ROLES | FS_SCOPE_TOKEN)); /* descriptor tag is not a token */
    bound_token = target;
    REQUIRE(!start(h, OWNED_ROLES)); /* non-token mode cannot carry one */
    bound_token = 0;
    fail_create = 1;
    REQUIRE(!start(h, OWNED_ROLES));
    fail_create = 0;
    REQUIRE(wang_ownership(226, arc, 0) == 1 && !drop_arms);
    wang_ownership(222, arc, 0);
    arc = 0;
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
static int run(int kind, int owned, int tokenized) {
    mode = kind;
    parents = calls = releases = sends = fillers = drop_arms = 0;
    arc = owned ? wang_ownership(220, 77, 0) : 0;
    bound_token = tokenized ? wang_token_new() : 0;
    REQUIRE(!!arc == owned && !!bound_token == tokenized);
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
    fs_i64 roles = owned ? OWNED_ROLES : kind == CANCEL ? SWAPPED_ROLES : INLINE_ROLES;
    fs_i64 owner = start(h, roles | (tokenized ? FS_SCOPE_TOKEN : 0));
    REQUIRE(owner);
    fs_i64 observer = wang_channel_receive(h); /* bounded by process watchdog */
    int missing = kind == NO_TLS || kind == NO_BODY_SEND || kind == NO_SEND_AFTER_BIND;
    REQUIRE((observer == 0) == missing);
    REQUIRE(wang_channel_closed(h) == missing && !wang_channel_closed(effects));
    if (kind == READY || kind == CANCEL) {
        REQUIRE(waiting(owner, observer, before));
        if (owned) REQUIRE(wang_ownership(226, arc, 0) == 2);
        if (kind == CANCEL) {
            REQUIRE(tokenized ? wang_token_cancel(bound_token) : wang_task_cancel(owner));
            REQUIRE(!wang_task_join(owner));
            if (tokenized) REQUIRE(!TASK(owner)->requested && wang_token_cancelled(bound_token));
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
    REQUIRE(drop_arms == (owned && kind == NO_TLS));
    if (owned) {
        REQUIRE(wang_ownership(226, arc, 0) == 1);
        wang_ownership(222, arc, 0);
    }
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    int line = rejected();
    if (line) return line;
    for (int kind = READY; kind <= CAPACITY; ++kind) {
        if ((line = run(kind, 0, 0))) return line;
        if ((line = run(kind, 1, 0))) return line;
    }
    return run(CANCEL, 1, 1);
}
