/* C2b: the generated callbacks and OS refusal edges are the only doubles.
 * Real tasks, TLS, channels, reservations, capacity, cancellation and drain. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_drain_image_base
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
#define LEAF (CHILD | (3ll << 41))
#define PARENT (CHILD | (1ll << 41) | 0x20000ll)
#define ROLES 0x2099ll
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)

enum { NORMAL, CANCEL, NO_SCOPE_TLS, NO_PARENT, NO_PARENT_THREAD, NO_PARENT_TLS,
       NO_LEAF, NO_ANNOUNCE, PARENT_FULL, LEAF_FULL };
static int mode, refuse_scope, parent_drops, leaf_drops, leaves, fillers;
static fs_i64 first, target, announced, other, observer, held[WANG_MAX_RESUMABLE_TASKS];

fs_bool probe_set_tls(fs_dword slot, fs_ptr ptr) {
    if (ptr && ((mode == NO_SCOPE_TLS && ((FsTaskRec *)ptr)->scope_phase == FS_SCOPE_OPEN) ||
                (mode == NO_PARENT_TLS && ((FsTaskRec *)ptr)->scope_phase == FS_DRAIN_WAIT))) return 0;
    return TlsSetValue(slot, ptr);
}
fs_handle probe_thread(fs_ptr sa, fs_size_t stack, fs_ptr start, fs_ptr arg,
                       fs_dword flags, fs_dword *tid) {
    if ((refuse_scope && start == (fs_ptr)fs_task_tramp) ||
        (mode == NO_PARENT_THREAD && start == (fs_ptr)fs_resume_tramp)) return 0;
    return CreateThread(sa, stack, start, arg, flags, tid);
}
static void gated(fs_ptr gate) {
    if (gate) wang_channel_receive(WORD(gate));
}
static fs_i64 filler(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw;
    CHECK(pc == 1 && control == 2);
    ++fillers;
    return 0;
}
static fs_i64 leaf(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(pc == 1 && slots[0] == target && !slots[1] && !slots[2] && !slots[3]);
    CHECK(!wang_channel_try_send(announced, 1));
    if (control == 2) ++leaf_drops;
    else {
        CHECK(control == 3 && mode == NORMAL);
        ++leaves;
    }
    return 0;
}
static fs_i64 start_leaf(fs_i64 route, fs_i64 dependency) {
    return wang_task_spawn_resumable(WORD(leaf), 1, route, 0, dependency, 0, 0, 0);
}
static fs_i64 parent(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(pc == 1 && slots[0] == first && slots[1] == target && slots[2] == announced && !slots[3]);
    if (control == 2) {
        CHECK(!start_leaf(LEAF, target) && !wang_channel_try_send(announced, 1));
        ++parent_drops;
        return 0;
    }
    CHECK(control == 3 && fs_cur_task()->active_drain && fs_cur_task()->active_drain->task == fs_cur_task());
    CHECK(!wang_channel_try_send(announced, 1) && !wang_channel_send(announced, 1));
    CHECK(!start_leaf(LEAF, first)); /* must bind slot one */
    CHECK(!start_leaf(LEAF ^ (1ll << 44), target));
    CHECK(!wang_task_spawn_resumable(WORD(leaf), 1, LEAF, 0, target, announced, 0, 0));
    CHECK(!wang_task_spawn_resumable(WORD(leaf), 8, LEAF, WANG_UNIT_MAXIMUM_EDGES, target, 0, 0, 0));
    CHECK(!wang_task_spawn_resumable(WORD(leaf), 1, ROUTE, 0, target, other, 0, 0));
    if (mode == NO_LEAF) return 0;
    fs_i64 child = start_leaf(LEAF, target);
    CHECK(child && !start_leaf(LEAF, target));
    if (mode == LEAF_FULL) CHECK(wang_task_failed(child));
    if (mode == NO_ANNOUNCE) return 0;
    CHECK(!wang_channel_try_send(announced, child) && !wang_channel_try_send(announced, 0));
    CHECK(wang_channel_try_send(announced, 1));
    CHECK(!wang_channel_try_send(announced, 1));
    return 0;
}
static fs_i64 issue(fs_i64 a, fs_i64 b, fs_i64 c) {
    return wang_task_spawn_resumable(WORD(parent), 1, PARENT, 0, a, b, c, 0);
}
static void callback(fs_ptr raw) {
    FsScopeContext *ctx = (FsScopeContext *)raw;
    CHECK(ctx->roles == ROLES && ctx->args[0] == first && ctx->args[1] == target && ctx->args[2] == announced);
    CHECK(!start_leaf(LEAF, target) && !issue(target, first, announced));
    CHECK(!issue(first, target, other) && !issue(first, first, announced));
    CHECK(!wang_task_spawn_resumable(WORD(parent), 1, PARENT ^ (1ll << 44), 0, first, target, announced, 0));
    if (mode == NO_PARENT) return;
    observer = issue(first, target, announced);
    CHECK(observer && !issue(first, target, announced));
    CHECK(!wang_channel_try_send(announced, 1));
}
static fs_i64 start(fs_i64 roles, fs_i64 a, fs_i64 b, fs_i64 ch) {
    FsScopeContext *ctx = wang_task_ctx_new(-1, a, b, ch, 0);
    CHECK(ctx);
    ctx->roles = roles;
    return wang_task_spawn_scoped(WORD(callback), WORD(ctx), -1);
}
static int waiting(fs_i64 scope, fs_i64 before) {
    fs_u64 end = GetTickCount64() + 1500;
    do {
        fs_heap_enter();
        FsTaskRec *s = TASK(scope);
        FsResume *f = fs_dormant_resumes;
        int ok = s->body_finished && !s->done && !s->thread && !s->ctx &&
            s->children == 1 && observer && TASK(observer)->body_finished && !TASK(observer)->done &&
            !TASK(observer)->thread && !TASK(observer)->active_drain &&
            TASK(observer)->parent == s && TASK(observer)->children == 1 &&
            f && !f->next_dormant && f->task->parent == TASK(observer) &&
            !f->task->detached && !f->task->thread && f->targets == ROUTE &&
            TASK(target)->waiters == f && fs_resume_target(f) == TASK(target) &&
            fs_live_resume == 1 && fs_next_worker_id == before + 2;
        fs_heap_leave();
        if (ok) return 1;
        Sleep(1);
    } while (GetTickCount64() < end);
    return 0;
}
static int run(int which) {
    mode = which;
    parent_drops = leaf_drops = leaves = fillers = 0;
    observer = 0;
    first = wang_task_spawn(WORD(gated), 0, 0);
    REQUIRE(first && wang_task_join(first));
    fs_i64 gate = wang_channel_create(1);
    target = wang_task_spawn(WORD(gated), gate, 0);
    announced = wang_channel_create(1);
    other = wang_channel_create(2);
    REQUIRE(gate && announced && other && target);
    REQUIRE(!start_leaf(LEAF, target) && !issue(first, target, announced));
    REQUIRE(!start(ROLES | FS_SCOPE_TOKEN, first, target, announced));
    REQUIRE(!start(ROLES, target, first, announced) && !start(ROLES, first, first, announced));
    REQUIRE(!start(ROLES, first, other, announced) && !start(ROLES, first, target, other));
    refuse_scope = 1;
    REQUIRE(!start(ROLES, first, target, announced));
    refuse_scope = 0;
    REQUIRE(!fs_chan(announced)->private_handoff && !wang_channel_closed(announced));
    int count = mode == PARENT_FULL ? 256 : mode == LEAF_FULL ? 255 : 0;
    for (int i = 0; i < count; ++i) {
        held[i] = wang_task_spawn_resumable(WORD(filler), 1, ROUTE, 0, target, other, 0, 0);
        REQUIRE(held[i]);
    }
    fs_u64 baseline = LIVE;
    fs_i64 before = fs_next_worker_id;
    fs_i64 scope = start(ROLES, first, target, announced);
    REQUIRE(scope);
    fs_i64 notice = wang_channel_receive(announced);
    int published = mode == NORMAL || mode == CANCEL || mode == LEAF_FULL;
    REQUIRE(notice == published && wang_channel_closed(announced) == !published);
    REQUIRE(!wang_channel_try_send(announced, 1) && !wang_channel_len(announced));
    REQUIRE(!wang_task_done(target) && !wang_task_cancelled(target) && !wang_channel_closed(other));
    if (mode == NORMAL || mode == CANCEL) {
        REQUIRE(waiting(scope, before));
        if (mode == CANCEL) {
            REQUIRE(wang_task_cancel(scope) && !wang_task_join(scope) && wang_task_cancelled(scope));
            REQUIRE(!wang_task_cancelled(target) && !wang_task_done(target));
        }
    } else {
        REQUIRE(!wang_task_join(scope) && wang_task_failed(scope));
        if (observer) REQUIRE(wang_task_failed(observer));
    }
    for (int i = 0; i < count; ++i) REQUIRE(wang_task_cancel(held[i]));
    REQUIRE(fillers == count && !wang_task_done(target));
    /* Stand-in for the compiler root: only the gate it just created. */
    if (published) REQUIRE(wang_channel_send(gate, 1));
    else REQUIRE(wang_channel_close(gate));
    wang_task_drain();
    REQUIRE(wang_task_join(target) && wang_task_join(scope) == (mode == NORMAL));
    REQUIRE(!fs_pending_workers && !fs_dormant_resumes && !fs_live_resume && !TASK(target)->waiters);
    REQUIRE(!TASK(scope)->children && !TASK(scope)->ctx);
    REQUIRE(parent_drops == !!observer && leaf_drops == (published || mode == NO_ANNOUNCE));
    REQUIRE(leaves == (mode == NORMAL));
    REQUIRE(LIVE + count == baseline + 1 + parent_drops + leaf_drops);
    return 0;
}
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    for (int i = NORMAL; i <= LEAF_FULL; ++i) {
        int line = run(i);
        if (line) return line;
    }
    return 0;
}
