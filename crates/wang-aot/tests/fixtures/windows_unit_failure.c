/* C2c: real registrations, worker linking, panic propagation, capacity,
 * channels and cancellation. Stand-ins only for generated code and OS faults. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_failure_image_base
#define TlsSetValue probe_set_tls
#define CreateThread probe_thread
#include "../../src/runtime.c"
#undef CreateThread
#undef TlsSetValue
#undef __ImageBase

extern fs_bool TlsSetValue(fs_dword, fs_ptr);
extern fs_handle CreateThread(fs_ptr, fs_size_t, fs_ptr, fs_ptr, fs_dword, fs_dword *);
#define REQUIRE(v) do { if (!(v)) return __LINE__; } while (0)
#define CHECK(v) do { if (!(v)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define ROUTE ((1ll << 40) | 0x10000ll)
#define LEAF (ROUTE | (1ll << 44) | (3ll << 41))
#define BRANCH (ROUTE | (1ll << 44) | 0x20000ll)
#define ROLES 0x20a1ll
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)

enum { NORMAL, BUFFERED, NO_SCOPE_TLS, NO_FIRST, NO_FIRST_SEND, NO_SECOND,
       NO_THREAD, NO_SECOND_SEND, NO_BRANCH_TLS, NO_SIBLING_TLS, BRANCH_FULL, LEAF_FULL };
static int mode, parent_drops, leaf_drops, panics, fillers, ordinary;
static fs_i64 stable, target, children, siblings, branch, sibling, held[WANG_MAX_RESUMABLE_TASKS];
static fs_handle consumed;

fs_bool probe_set_tls(fs_dword slot, fs_ptr ptr) {
    int phase = ptr ? ((FsTaskRec *)ptr)->scope_phase : 0;
    if ((mode == NO_SCOPE_TLS && phase == FS_SCOPE_OPEN) ||
        (mode == NO_BRANCH_TLS && phase == FS_BRANCH_WAIT) ||
        (mode == NO_SIBLING_TLS && phase == FS_PAIR_SIBLING)) return 0;
    return TlsSetValue(slot, ptr);
}
fs_handle probe_thread(fs_ptr sa, fs_size_t stack, fs_ptr start, fs_ptr arg,
                       fs_dword flags, fs_dword *tid) {
    if (mode == NO_THREAD && start == (fs_ptr)fs_task_tramp &&
        ((FsTaskRec *)arg)->scope_phase == FS_PAIR_SIBLING) return 0;
    return CreateThread(sa, stack, start, arg, flags, tid);
}
static void gated(fs_ptr raw) {
    if (!raw) return;
    FsScopeContext *ctx = (FsScopeContext *)raw;
    CHECK(!fs_cur_task()->parent && !fs_cur_task()->tok);
    CHECK(wang_channel_send(ctx->args[0], 1));
    wang_channel_receive(ctx->args[1]);
}
static void unaffected(fs_ptr raw) {
    fs_i64 *args = (fs_i64 *)raw;
    CHECK(args[0] == 1 && args[1] == siblings && fs_cur_task() && !fs_cur_task()->detached);
    if (!wang_cancel_check()) {
        ++ordinary;
        wang_channel_receive(siblings);
    }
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
    if (control == 2) ++leaf_drops;
    else if (control == 5) CHECK(mode != NORMAL && mode != BUFFERED);
    else {
        CHECK(control == 3 && fs_cur_task()->scope_phase == FS_DRAIN_LEAF);
        const char *reason = "nested-resumable-fault";
        CHECK(wang_task_record_panic(reason, wang_strlen(reason)));
        ++panics;
    }
    return 0;
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(pc == 1 && slots[0] == stable && slots[1] == target && !slots[2] && !slots[3]);
    if (control == 2) {
        ++parent_drops;
        return 0;
    }
    CHECK(control == 3 && fs_cur_task()->active_drain);
    CHECK(!wang_task_spawn_resumable(WORD(leaf), 1, LEAF, 0, stable, 0, 0, 0));
    fs_i64 child = wang_task_spawn_resumable(WORD(leaf), 1, LEAF, 0, target, 0, 0, 0);
    if (mode != NO_FIRST_SEND) CHECK(child);
    if (mode == LEAF_FULL) CHECK(wang_task_failed(child));
    CHECK(!wang_task_spawn_resumable(WORD(leaf), 1, LEAF, 0, target, 0, 0, 0));
    return 0;
}
static fs_i64 start_branch(void) {
    return wang_task_spawn_resumable(WORD(observe), 1, BRANCH, 0, stable, target, 0, 0);
}
static void rejected_sibling(fs_i64 entry, fs_i64 gate) {
    fs_ptr args = wang_task_ctx_new(1, gate, 0, 0, 0);
    CHECK(args && !wang_task_spawn_scoped(entry, WORD(args), 0));
    wang_rt_free(args); /* an unauthorized call never transferred ownership */
}
static void callback(fs_ptr raw) {
    FsScopeContext *ctx = (FsScopeContext *)raw;
    CHECK(ctx->roles == ROLES && ctx->sibling_entry == WORD(unaffected));
    rejected_sibling(WORD(unaffected), siblings);
    CHECK(!wang_task_spawn_resumable(WORD(observe), 1, BRANCH | (1ll << 41), 0, stable, target, siblings, 0));
    CHECK(!wang_task_spawn_resumable(WORD(observe), 1, BRANCH, 0, target, stable, 0, 0));
    if (mode == NO_FIRST) return;
    branch = start_branch();
    CHECK(branch && !start_branch());
    CHECK(!wang_channel_send(children, target) && !wang_channel_try_send(children, branch));
    if (mode == NO_FIRST_SEND) return;
    CHECK(wang_channel_send(children, branch) && !wang_channel_send(children, branch));
    CHECK(!start_branch());
    if (mode == NORMAL) CHECK(WaitForSingleObject(consumed, 2000) == 0);
    rejected_sibling(WORD(gated), siblings);
    rejected_sibling(WORD(unaffected), children);
    if (mode == NO_SECOND) return;
    fs_ptr args = wang_task_ctx_new(1, siblings, 0, 0, 0);
    sibling = wang_task_spawn_scoped(WORD(unaffected), WORD(args), 0);
    if (mode == NO_THREAD) {
        CHECK(!sibling);
        return;
    }
    CHECK(sibling && !wang_channel_send(children, branch));
    rejected_sibling(WORD(unaffected), siblings);
    if (mode == NO_SECOND_SEND) return;
    CHECK(wang_channel_send(children, sibling) && !wang_channel_send(children, sibling));
}
static fs_i64 start(fs_i64 roles, fs_i64 channel, fs_i64 entry) {
    FsScopeContext *ctx = wang_task_ctx_new(-1, stable, target, siblings, channel);
    CHECK(ctx);
    ctx->roles = roles;
    ctx->sibling_entry = entry;
    return wang_task_spawn_scoped(WORD(callback), WORD(ctx), -1);
}
static int run(int which) {
    mode = which;
    parent_drops = leaf_drops = panics = ordinary = fillers = 0;
    branch = sibling = 0;
    stable = wang_task_spawn(WORD(gated), 0, 0);
    REQUIRE(stable && wang_task_join(stable));
    fs_i64 gate = wang_channel_create(1), other = wang_channel_create(1);
    siblings = wang_channel_create(1);
    children = wang_channel_create(2);
    fs_i64 ready = wang_channel_create(1);
    FsScopeContext *ctx = wang_task_ctx_new(-1, ready, gate, 0, 0);
    REQUIRE(ctx && ready);
    ctx->roles = 0x2088;
    target = wang_task_spawn_scoped(WORD(gated), WORD(ctx), -1);
    REQUIRE(target && siblings && gate && other && children && wang_channel_receive(ready) == 1);
    consumed = CreateEventA(0, 1, 0, 0);
    REQUIRE(consumed && !start_branch());
    REQUIRE(!start(ROLES, children, 0) && !start(ROLES, other, WORD(unaffected)));
    REQUIRE(!start(FS_DRAIN_ROLES, children, WORD(unaffected)));
    REQUIRE(!start(ROLES | FS_SCOPE_TOKEN, children, WORD(unaffected)));
    int count = mode == BRANCH_FULL ? 256 : mode == LEAF_FULL ? 255 : 0;
    for (int i = 0; i < count; ++i) {
        held[i] = wang_task_spawn_resumable(WORD(filler), 1, ROUTE, 0, target, other, 0, 0);
        REQUIRE(held[i]);
    }
    fs_u64 baseline = LIVE;
    fs_i64 scope = start(ROLES, children, WORD(unaffected));
    REQUIRE(scope);
    int first = mode < NO_SCOPE_TLS || mode > NO_FIRST_SEND;
    int second = mode < NO_SCOPE_TLS || mode > NO_SECOND_SEND;
    fs_u64 end = GetTickCount64() + 2000;
    if (!second) {
        while (!wang_channel_closed(children) && GetTickCount64() < end) Sleep(1);
        REQUIRE(wang_channel_closed(children) && wang_channel_len(children) == first);
    } else if (mode == BUFFERED) {
        while (wang_channel_len(children) != 2 && GetTickCount64() < end) Sleep(1);
        REQUIRE(wang_channel_len(children) == 2);
    }
    fs_i64 a = wang_channel_receive(children);
    REQUIRE(SetEvent(consumed));
    fs_i64 b = wang_channel_receive(children);
    REQUIRE(a == (first ? branch : 0) && b == (second ? sibling : 0));
    REQUIRE(!wang_channel_len(children) && !wang_task_done(target) && !wang_task_cancelled(target));
    if (first) REQUIRE(!wang_task_cancelled(a));
    if (mode == NORMAL || mode == BUFFERED) {
        REQUIRE(!wang_task_done(a) && !wang_task_done(scope) && !wang_task_done(b));
        REQUIRE(wang_channel_send(gate, 1));
        REQUIRE(!wang_task_join(a) && wang_task_failed(a) && !wang_task_cancelled(a));
        REQUIRE(!wang_task_done(scope) && !wang_task_done(b) && !wang_task_cancelled(b));
        REQUIRE(wang_channel_send(siblings, 1) && wang_task_join(b));
    } else {
        if (count) REQUIRE(!wang_task_join(a) && wang_task_failed(a) && !wang_task_cancelled(a));
        for (int i = 0; i < count; ++i) REQUIRE(wang_task_cancel(held[i]));
        /* Stand-in for the generated root: record primary, close only
         * outstanding gates, never synthesize a successful signal. */
        wang_test_begin();
        wang_fail("primary", 7);
        REQUIRE(wang_channel_close(gate) && wang_channel_close(siblings));
        wang_fail("secondary", 9);
        REQUIRE(wang_test_failure_pending() && wang_test_msg[0] == 'p');
        wang_test_active = 0;
        REQUIRE(!wang_channel_len(gate) && !wang_channel_len(siblings));
    }
    wang_task_drain();
    CloseHandle(consumed);
    int normal = mode == NORMAL || mode == BUFFERED;
    REQUIRE(wang_task_join(target) == normal && wang_task_failed(target) == !normal);
    REQUIRE(!wang_task_cancelled(target) && !wang_channel_closed(other));
    REQUIRE(!wang_task_join(scope) && wang_task_failed(scope) && !wang_task_cancelled(scope));
    if (first) REQUIRE(!wang_task_cancelled(a) && wang_task_failed(a) == (normal || count || mode == NO_BRANCH_TLS));
    if (second) REQUIRE(!wang_task_cancelled(b) && wang_task_failed(b) == !normal);
    if (mode == NO_SECOND_SEND) REQUIRE(wang_task_cancelled(sibling));
    REQUIRE(!fs_pending_workers && !fs_live_resume && !fs_dormant_resumes && !TASK(scope)->children);
    REQUIRE(fillers == count && parent_drops == !!branch && leaf_drops <= 1);
    REQUIRE(panics == normal); /* a closed external gate is not Ready */
    REQUIRE(LIVE + count + 1 == baseline + 1 + !!branch + !!sibling + leaf_drops); /* target context released */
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
