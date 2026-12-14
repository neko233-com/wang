/* Freestanding scheduler only. A receipt substitutes for the retained
 * owner and this callback substitutes for compiler-generated Wang code. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_local_unit_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define CHECK(expr) do { if (!(expr)) ExitProcess(__LINE__); } while (0)
#define WORD(x) ((fs_i64)(fs_size_t)(x))
#define TASK(x) ((FsTaskRec *)(fs_size_t)(x))
#define LIVE (fs_stat_alloc_n - fs_stat_free_n)
#define OLD (1ll << 38)
#define LOCAL (OLD | (1ll << 40))

enum { NORMAL, LEGACY, CANCEL_PARENT, CANCEL_TIMER, BAD_ACTION };
static fs_i64 signals;
static struct {
    int mode, starts, bodies, drops;
    fs_i64 ms, control, child;
} receipt;

static fs_i64 unexpected(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    (void)raw; (void)pc; (void)control;
    ExitProcess(__LINE__);
    return -1;
}
static fs_i64 body(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *s = (fs_i64 *)raw;
    CHECK(s[0] == receipt.ms && s[1] == signals && s[2] == WORD(&receipt) && !s[3]);
    CHECK(!receipt.drops);
    if (control == 2) {
        CHECK(!receipt.drops++);
        return 0;
    }
    CHECK(fs_cur_task() && !fs_cur_task()->parent);
    if (!pc) {
        CHECK(!control && !receipt.starts++ && !s[WANG_RESUME_DEADLINE_SLOT]);
        if (receipt.mode != LEGACY) {
            FsResume wrong = {0};
            wrong.entry = unexpected;
            wrong.sites = wrong.admitted = 1;
            wrong.task = fs_cur_task();
            wrong.targets = LOCAL;
            wrong.delivery = FS_RESUME_COMPLETED;
            CHECK(fs_resume_invoke(&wrong) == -1); /* PC0 is not completion */
            CHECK(!wang_task_spawn_resumable(WORD(unexpected), 1, LOCAL, 0, 0, signals, WORD(&receipt), 0));
        }
        return (fs_i64)(fs_u32)s[0] + 1 + (receipt.mode == BAD_ACTION);
    }
    CHECK(pc == 1 && receipt.starts == 1 && !receipt.bodies++);
    CHECK(control == receipt.control && receipt.mode != CANCEL_PARENT && receipt.mode != BAD_ACTION);
    fs_i64 child = s[WANG_RESUME_DEADLINE_SLOT];
    CHECK(child && !TASK(child)->root_deadline && wang_task_done(child));
    CHECK(wang_task_deadline_failure_code(child) == (receipt.ms < 0 || receipt.ms > 60000));
    if (receipt.mode != LEGACY) {
        FsResume wrong = {0};
        wrong.entry = unexpected;
        wrong.sites = wrong.admitted = 1;
        wrong.task = fs_cur_task();
        wrong.targets = LOCAL;
        wrong.pc = 1;
        wrong.slots[WANG_RESUME_DEADLINE_SLOT] = child;
        wrong.delivery = FS_RESUME_START;
        CHECK(fs_resume_invoke(&wrong) == -1); /* PC1 cannot restart */
        CHECK(fs_resume_invoke(&wrong) == -1); /* consumed ticket */
        wrong.delivery = FS_RESUME_CYCLE;
        CHECK(fs_resume_invoke(&wrong) == -1); /* no invented terminal */
    }
    CHECK(wang_channel_try_send(signals, control == 3 || control == 1 ? 233 : -1));
    return 0;
}
static void reject(void) {
    FsTaskRec *head = fs_task_registry;
    fs_u64 live = LIVE;
    fs_i64 before = fs_next_worker_id;
#define BAD(n, bits, edge, ms, a1, a2, pad) \
    CHECK(!wang_task_spawn_resumable(WORD(unexpected), n, bits, edge, ms, a1, a2, pad))
    BAD(2, LOCAL, 0, 0, signals, WORD(&receipt), 0);
    BAD(1, LOCAL, 2, 0, signals, WORD(&receipt), 0);
    BAD(1, LOCAL | (1ll << 44), 0, 0, signals, WORD(&receipt), 0);
    BAD(1, LOCAL | (1ll << 16), 0, 1, signals, WORD(&receipt), 0);
    BAD(1, LOCAL | (1ll << 39), 0, 1, signals, WORD(&receipt), 0);
    BAD(1, LOCAL | (1ll << 41), 0, 1, signals, WORD(&receipt), 0);
    BAD(1, LOCAL, 0, 0, 0, WORD(&receipt), 0);
    BAD(1, LOCAL, 0, 0, signals, 0, 0);
    BAD(1, LOCAL, 0, 0, signals, signals, 0);
    BAD(1, LOCAL, 0, 0, signals, WORD(&receipt), 1);
    BAD(1, LOCAL, 0, 2147483648ll, signals, WORD(&receipt), 0);
    BAD(1, LOCAL, 0, -2147483649ll, signals, WORD(&receipt), 0);
    BAD(1, LOCAL, 0, 0, signals, WORD(head), 0);
    CHECK(head == fs_task_registry && live == LIVE && before == fs_next_worker_id);
}
static void run(int mode, fs_i64 ms, fs_i64 control) {
    wang_memset(&receipt, 0, sizeof(receipt));
    receipt.mode = mode;
    receipt.ms = ms;
    receipt.control = control;
    fs_i64 independent = 0;
    if (mode == CANCEL_PARENT || mode == CANCEL_TIMER) {
        independent = wang_task_after_ms(60000);
        CHECK(independent && !wang_task_done(independent));
    }
    fs_i64 before = fs_next_worker_id;
    fs_i64 task = wang_task_spawn_resumable(WORD(body), 1, mode == LEGACY ? OLD : LOCAL, 0,
                                           ms, signals, WORD(&receipt), 0);
    CHECK(task);
    if (independent) {
        fs_u64 end = GetTickCount64() + 1200;
        while (!receipt.child && GetTickCount64() < end) {
            fs_heap_enter();
            FsResume *f = fs_dormant_resumes;
            if (f && f->task == TASK(task) && !f->task->thread) {
                CHECK(f->pc == 1 && f->delivery == FS_RESUME_WAITING && !f->next_dormant);
                FsTaskRec *timer = fs_resume_target(f);
                CHECK(timer && timer->parent == f->task && timer->waiters == f && !timer->root_deadline);
                CHECK(fs_live_resume == 1 && fs_pending_workers == 3 && fs_deadline_active == 2);
                CHECK(fs_next_worker_id == before + 1 && !TASK(independent)->waiters);
                receipt.child = WORD(timer);
            }
            fs_heap_leave();
            if (!receipt.child) Sleep(1);
        }
        CHECK(receipt.child && wang_task_cancel(mode == CANCEL_PARENT ? task : receipt.child));
    }
    int bad = mode == BAD_ACTION || ms < 0 || ms > 60000;
    int emits = mode != CANCEL_PARENT && mode != BAD_ACTION;
    CHECK(wang_task_join(task) == (!bad && !independent));
    CHECK(wang_task_failed(task) == bad && wang_task_cancelled(task) == !!independent);
    CHECK(!wang_task_deadline_failure_code(task));
    CHECK(receipt.starts == 1 && receipt.bodies == emits && receipt.drops == 1);
    CHECK(fs_next_worker_id == before + 1 + emits);
    CHECK(wang_channel_len(signals) == emits);
    if (emits) CHECK(wang_channel_try_receive(signals) == (control == 3 || control == 1 ? 233 : -1));
    if (independent) {
        CHECK(wang_task_cancelled(receipt.child) && !TASK(receipt.child)->parent);
        CHECK(!wang_task_done(independent) && !wang_task_cancelled(independent));
        CHECK(wang_task_cancel(independent) && !wang_task_join(independent));
    }
    wang_task_drain();
    CHECK(!fs_live_resume && !fs_dormant_resumes && !fs_pending_workers);
    CHECK(!fs_deadline_active && !fs_deadlines && !fs_deadline_signal && !fs_deadline_thread);
}
fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    signals = wang_channel_create(1);
    CHECK(signals);
    fs_u64 baseline = LIVE;
    run(NORMAL, 0, 3);
    reject();
    run(NORMAL, 40, 3);
    run(NORMAL, 60001, 5);
    run(NORMAL, -1, 5);
    run(CANCEL_PARENT, 60000, 0);
    run(CANCEL_TIMER, 60000, 4);
    run(BAD_ACTION, 0, 0);
    run(LEGACY, 0, 1);
    run(LEGACY, 60001, 0);
    fs_u64 records = 0;
    for (FsTaskRec *t = fs_task_registry; t; t = t->registry_next) {
        CHECK(t->done && !t->thread && !t->waiters && !t->children && !t->parent);
        ++records;
    }
    CHECK(records == 19 && LIVE == baseline + records);
    return 0;
}
