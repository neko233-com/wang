/* Private Win64 scheduler probe. Callback stands in for generated code;
 * only the unavailable-event case substitutes a Windows primitive. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_timer_image_base
#define CreateEventA probe_event
#include "../../src/runtime.c"
#undef CreateEventA
#undef __ImageBase
extern fs_handle CreateEventA(fs_ptr, fs_bool, fs_bool, const char *);

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define TIMER (0x10000ll | (1ll << 40) | (3ll << 41))
_Static_assert(sizeof(FsTaskRec) == 152, "the private origin uses only Win64 padding");

static int reject_event, deliveries, releases;
static fs_i64 expected, cause, reason, nested;
static fs_i64 held[FS_DEADLINE_MAX_COUNT];

fs_handle probe_event(fs_ptr attributes, fs_bool manual, fs_bool set, const char *name) {
    if (reject_event) { reject_event = 0; return 0; }
    return CreateEventA(attributes, manual, set, name);
}
static fs_i64 observe(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(pc == 1 && *s == expected && !releases);
    for (int i = 1; i < WANG_RESUME_FRAME_SLOTS; ++i) CHECK(!s[i]);
    if (control == 2) {
        CHECK(deliveries == !!cause);
        ++releases;
        return 0;
    }
    CHECK(control == cause && !deliveries++);
    CHECK(fs_cur_task() && !fs_cur_task()->parent && !fs_cur_task()->root_deadline);
    CHECK(wang_task_done(expected) && wang_task_deadline_failure_code(expected) == reason);
    CHECK(wang_task_completed(expected) == (cause == 3));
    CHECK(wang_task_cancelled(expected) == (cause == 4));
    CHECK(wang_task_failed(expected) == (cause == 5));
    return 0;
}
static fs_i64 start(fs_i64 h) {
    return wang_task_spawn_resumable(WORD(observe), 1, TIMER, 0, h, 0, 0, 0);
}
static fs_i64 issue(fs_i64 h, fs_i64 status, fs_i64 code) {
    CHECK(h && TASK(h)->root_deadline && !TASK(h)->unit_observed);
    expected = h;
    cause = status;
    reason = code;
    deliveries = releases = 0;
    fs_i64 observer = start(h);
    CHECK(observer && TASK(h)->unit_observed && !start(h));
    return observer;
}
static void settled(void) {
    wang_task_drain();
    CHECK(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    CHECK(!fs_deadlines && !fs_deadline_active && !fs_deadline_signal && !fs_deadline_thread);
    CHECK(releases == 1 && deliveries == !!cause);
    for (FsTaskRec *t = fs_task_registry; t; t = t->registry_next)
        CHECK(t->done && !t->thread && !t->children && !t->parent && !t->waiters);
}
static void failed(fs_i64 timer, int code) {
    CHECK(wang_task_failed(timer) && !wang_task_join(timer) && !wang_task_cancel(timer));
    CHECK(wang_task_deadline_failure_code(timer) == code);
    fs_i64 result = issue(timer, 5, code);
    CHECK(wang_task_join(result) && wang_task_deadline_failure_code(result) == 0);
    CHECK(wang_task_failed(timer) && wang_task_deadline_failure_code(timer) == code);
}
static void worker(fs_ptr receiver) {
    CHECK(fs_cur_task() && !start(WORD(receiver)));
    nested = wang_task_after_ms(60001);
    CHECK(nested && wang_task_failed(nested));
}
static void origins(void) {
    fs_i64 t = wang_task_after_ms(0);
    CHECK(wang_task_join(t));
    fs_i64 ordinary = wang_task_spawn(WORD(worker), t, 0);
    CHECK(ordinary && !wang_task_join(ordinary) && wang_task_failed(ordinary));
    wang_task_drain();
    CHECK(!TASK(nested)->parent && !TASK(nested)->root_deadline);
    CHECK(!TASK(ordinary)->root_deadline && wang_task_deadline_failure_code(ordinary) == 0);
    CHECK(wang_task_deadline_failure_code(nested) == 1);
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    CHECK(!start(ordinary) && !start(nested) && !start(0) && !start(13));
#define REFUSE(n,bits,edge,pad) CHECK(!wang_task_spawn_resumable(WORD(observe),n,bits,edge,t,pad,0,0))
    REFUSE(1, TIMER, 0, t);
    REFUSE(1, TIMER | (1ll << 43), 0, 0);
    REFUSE(1, TIMER | (1ll << 44), 0, 0);
    REFUSE(1, TIMER ^ (1ll << 41), 0, 0);
    REFUSE(1, TIMER, 2, 0);
    REFUSE(8, TIMER, 0, 0);
    CHECK(head == fs_task_registry && live == LIVE);
    fs_i64 result = issue(t, 3, 0);
    CHECK(wang_task_join(result) && !start(result) && wang_task_join(t));
    settled();
}
static void cancel_long(int cancel_observer) {
    fs_i64 t = wang_task_after_ms(60000);
    fs_i64 before = fs_next_worker_id;
    fs_i64 observer = issue(t, cancel_observer ? 0 : 4, 0);
    fs_heap_enter();
    FsResume *f = fs_dormant_resumes;
    CHECK(f && TASK(t)->waiters == f && f->task == TASK(observer) && !f->task->thread);
    CHECK(f->delivery == FS_RESUME_WAITING && f->pc == 1 && !f->next_dormant);
    CHECK(fs_next_worker_id == before && fs_live_resume == 1 && fs_pending_workers == 2);
    fs_heap_leave();
    if (cancel_observer) {
        CHECK(wang_task_cancel(observer) && !wang_task_join(observer));
        CHECK(!wang_task_done(t) && !wang_task_cancelled(t) && !TASK(t)->waiters);
    }
    CHECK(wang_task_cancel(t) && !wang_task_join(t) && wang_task_cancelled(t));
    CHECK(wang_task_join(observer) == !cancel_observer);
    settled();
    CHECK(fs_next_worker_id == before + !cancel_observer);
}
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    fs_u64 baseline = LIVE;
    origins();
    cancel_long(1);
    cancel_long(0);
    failed(wang_task_after_ms(-1), 1);
    settled();
    failed(wang_task_after_ms(60001), 1);
    settled();
    reject_event = 1;
    failed(wang_task_after_ms(0), 3);
    CHECK(!reject_event);
    settled();
    for (int i = 0; i < FS_DEADLINE_MAX_COUNT; ++i) {
        held[i] = wang_task_after_ms(60000);
        CHECK(held[i] && !wang_task_done(held[i]));
    }
    fs_i64 full = wang_task_after_ms(0);
    for (int i = 0; i < FS_DEADLINE_MAX_COUNT; ++i) CHECK(wang_task_cancel(held[i]));
    failed(full, 2);
    settled();
    for (int i = 0; i < FS_DEADLINE_MAX_COUNT; ++i) CHECK(wang_task_cancelled(held[i]));
    /* Discard: no join. The only barrier is the real process drain. */
    fs_u64 began = GetTickCount64();
    issue(wang_task_after_ms(40), 3, 0);
    settled();
    CHECK(GetTickCount64() - began >= 40);
    fs_u64 records = 0;
    for (FsTaskRec *t = fs_task_registry; t; t = t->registry_next) ++records;
    CHECK(LIVE == baseline + records);
    return 0;
}
