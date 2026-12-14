/* C3: real scope registration, self transport, Unit selection, cancellation
 * and parent completion. Callbacks stand in for generated code. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_ancestor_image_base
#define EnterCriticalSection probe_enter
#define LeaveCriticalSection probe_leave
#include "../../src/runtime.c"
#undef EnterCriticalSection
#undef LeaveCriticalSection
#undef __ImageBase

extern void EnterCriticalSection(fs_ptr);
extern void LeaveCriticalSection(fs_ptr);
extern fs_bool TlsFree(fs_dword);
#define CHECK(x) do { if (!(x)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define SCOPE_ROUTE ((1ll << 44) | (1ll << 41) | (1ll << 40) | 0x30000ll)
#define SINGLE ((1ll << 40) | 0x10000ll)
#define PAIR ((1ll << 41) | (1ll << 40) | 0x30004ll)
#define ROLES 0x2119ll

/* Critical sections are recursive. Successful reentry would not prove that
 * a release callback ran outside the heap gate; count per-thread depth. */
static fs_dword depth = 0xffffffffu;
void probe_enter(fs_ptr cs) {
    EnterCriticalSection(cs);
    if (cs == (fs_ptr)fs_heap_cs && depth != 0xffffffffu)
        CHECK(TlsSetValue(depth, (fs_ptr)(WORD(TlsGetValue(depth)) + 1)));
}
void probe_leave(fs_ptr cs) {
    if (cs == (fs_ptr)fs_heap_cs && depth != 0xffffffffu)
        CHECK(TlsSetValue(depth, (fs_ptr)(WORD(TlsGetValue(depth)) - 1)));
    LeaveCriticalSection(cs);
}

enum { NORMAL, ABORT_SELF, NO_START, FIRST_CYCLE, NEXT_CYCLE, CANCEL_FIRST, LEGACY };
static int mode, drops, calls;
static fs_i64 stable, selves, children, answer, child;
static void empty(fs_ptr p) { (void)p; }
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    CHECK(!TlsGetValue(depth));
    if (control == 2) {
        CHECK(pc == (mode == NEXT_CYCLE ? 2 : 1));
        ++drops;
        return 0;
    }
    ++calls;
    CHECK(pc == 1 && fs_cur_task() && fs_cur_task()->parent);
    if (mode == LEGACY) {
        CHECK(control == 0);
        return 0;
    }
    CHECK(control == 3 && slots[0] == stable && slots[1] == WORD(fs_cur_task()->parent));
    if (mode == NEXT_CYCLE) return 2;
    CHECK(mode == NORMAL && slots[2] == answer && !slots[3]);
    CHECK(fs_cur_task()->scope_phase == FS_ANCESTOR_CHILD && !fs_cur_task()->active_drain);
    CHECK(!wang_task_spawn_resumable(WORD(observe), 1, SINGLE | (1ll << 44) | (3ll << 41),
                                     0, slots[1], 0, 0, 0));
    CHECK(!wang_task_done(slots[1]) && !wang_task_join(slots[1]));
    CHECK(wang_channel_try_send(answer, 1));
    return 0;
}
static fs_i64 start(fs_i64 ready, fs_i64 own, fs_i64 out) {
    return wang_task_spawn_resumable(WORD(observe), 1, SCOPE_ROUTE, 0, ready, own, out, 0);
}
static void callback(fs_ptr raw) {
    FsScopeContext *ctx = (FsScopeContext *)raw;
    fs_i64 own = WORD(fs_cur_task());
    CHECK(ctx->roles == ROLES && !ctx->token && fs_cur_task()->scope_phase == FS_SCOPE_OPEN);
    CHECK(!start(stable, own, answer)); /* TLS alone cannot substitute for the receive */
    CHECK(!wang_channel_send(selves, own));
    fs_i64 value = wang_channel_receive(selves);
    if (mode == ABORT_SELF) {
        CHECK(!value && !start(stable, own, answer));
        return;
    }
    CHECK(own == value && fs_cur_task()->scope_phase == FS_SELF_ACCEPTED);
    CHECK(!start(own, stable, answer) && !start(stable, stable, answer));
    CHECK(!start(stable, own, children) && !start(stable, own, selves));
    if (mode == NO_START) return;
    child = start(stable, value, answer);
    CHECK(child && !start(stable, value, answer));
    CHECK(!wang_channel_send(children, own) && wang_channel_send(children, child));
    CHECK(!wang_channel_send(children, child));
}
static fs_i64 parent(fs_i64 roles, fs_i64 self, fs_i64 receiver, fs_i64 out) {
    FsScopeContext *ctx = wang_task_ctx_new(-1, stable, self, receiver, out);
    CHECK(ctx);
    ctx->roles = roles;
    return wang_task_spawn_scoped(WORD(callback), WORD(ctx), -1);
}
static void dynamic_cycle(fs_ptr raw) {
    (void)raw;
    fs_i64 own = WORD(fs_cur_task());
    if (mode == CANCEL_FIRST) CHECK(wang_task_cancel(own));
    if (mode == NEXT_CYCLE)
        child = wang_task_spawn_resumable(WORD(observe), 2, PAIR, 2, stable, own, answer, 0);
    else
        child = wang_task_spawn_resumable(WORD(observe), 1, mode == LEGACY ? 0x10000 : SINGLE,
                                           0, own, answer, 0, 0);
    CHECK(child);
    if (mode == FIRST_CYCLE || mode == CANCEL_FIRST) {
        CHECK(wang_task_done(child) && !TASK(child)->worker_id && !TASK(child)->thread);
        CHECK(!fs_cur_task()->waiters && !fs_dormant_resumes && !fs_live_resume);
    }
}
static void run(int which) {
    mode = which;
    calls = drops = 0;
    child = 0;
    selves = wang_channel_create(1);
    children = wang_channel_create(1);
    answer = wang_channel_create(1);
    CHECK(selves && children && answer && !start(stable, stable, answer));
    fs_u64 baseline = LIVE;
    fs_i64 before = fs_next_worker_id, scope;
    if (mode <= NO_START) {
        CHECK(!parent(ROLES | FS_SCOPE_TOKEN, selves, children, answer));
        CHECK(!parent(ROLES, selves, selves, answer));
        CHECK(!parent(ROLES, selves, children, selves));
        CHECK(!parent(FS_DRAIN_ROLES, selves, children, answer));
        scope = parent(ROLES, selves, children, answer);
        CHECK(scope && !wang_channel_send(selves, stable));
        CHECK(!wang_channel_try_send(selves, scope));
        if (mode == ABORT_SELF) CHECK(wang_channel_close(selves));
        else CHECK(wang_channel_send(selves, scope) && !wang_channel_send(selves, scope));
        fs_i64 observed = wang_channel_receive(children);
        if (mode == NORMAL) {
            CHECK(observed && observed == child && wang_task_join(scope) && wang_task_join(observed));
            CHECK(!wang_channel_send(selves, scope) && wang_channel_receive(answer) == 1);
        } else CHECK(!observed && wang_channel_closed(children) && !wang_task_join(scope));
    } else scope = wang_task_spawn(WORD(dynamic_cycle), 0, 0);
    CHECK(scope);
    wang_task_drain();
    int success = mode == NORMAL || mode == LEGACY;
    int cancelled = mode == CANCEL_FIRST;
    CHECK(wang_task_completed(scope) == success && wang_task_cancelled(scope) == cancelled);
    CHECK(wang_task_failed(scope) == (!success && !cancelled));
    CHECK(!TASK(scope)->children && !TASK(scope)->waiters && !fs_live_resume);
    CHECK(!fs_pending_workers && !fs_dormant_resumes && !wang_channel_closed(answer));
    CHECK(!wang_channel_len(answer) && !wang_channel_len(children) && wang_task_completed(stable));
    CHECK(!!child == (mode != ABORT_SELF && mode != NO_START));
    if (child) {
        CHECK(wang_task_completed(child) == success && wang_task_cancelled(child) == cancelled);
        CHECK(wang_task_failed(child) == (!success && !cancelled));
    }
    CHECK(calls == (mode == NORMAL || mode == NEXT_CYCLE || mode == LEGACY));
    CHECK(drops == !!child && fs_next_worker_id == before + 1 + calls);
    CHECK(LIVE == baseline + 1 + !!child); /* only process-lifetime task records */
}
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    depth = TlsAlloc();
    CHECK(depth != 0xffffffffu);
    stable = wang_task_spawn(WORD(empty), 0, 0);
    CHECK(stable && wang_task_join(stable));
    for (int i = NORMAL; i <= LEGACY; ++i) run(i);
    CHECK(TlsFree(depth));
    return 0;
}
