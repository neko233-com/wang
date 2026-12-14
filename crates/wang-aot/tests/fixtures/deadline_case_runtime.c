/* Observations on a single generated, self-linked V2 case image. No
 * failure injection, replacement handles, simulated completions or clocks.
 * The one epoch-zero timer is created and released outside any case. */
#define WANG_FREESTANDING 1
#define WANG_FS_OWNED_PACKET_V1 1
#define WANG_FS_CASE_V1 1
#define WANG_FS_CASE_LINKED_V2 1
#define WANG_TEST_CASE_EVENTS 1
#define WANG_TEST_FRAME_CASE_EVENTS 1
#define wang_case_resume_deadline_v2 actual_frame
#define WANG_PRIVATE_TIMER_PROBE 1
#define wang_case_begin_v2 actual_begin
#define wang_case_run_v2 actual_run
#define wang_case_after_ms_v2 actual_after_ms
#include "../../src/runtime.c"
#undef wang_case_after_ms_v2
#undef wang_case_resume_deadline_v2
#undef wang_case_run_v2
#undef wang_case_begin_v2

static FsTaskRec *root_timer, *worker_timer, *worker, *external_timer;
static fs_u64 external_due;
static int opened, failed, drained, releases;
static FsTaskRec *released_worker;

static void check(int ok, unsigned code) {
    if (!ok) ExitProcess(code);
}
static void tick(fs_u64 until) {
    check(GetTickCount64() < until, 101);
    Sleep(1);
}
static void fs_case_channel_sent(fs_i64 h, fs_i64 v) {
    (void)h; (void)v; ExitProcess(102);
}
static void fs_case_channel_blocked(fs_i64 h, int sending) {
    (void)h; (void)sending; ExitProcess(103);
}

static void external_head_locked(void) {
    check(external_timer && !external_timer->case_epoch && !external_timer->case_link &&
          !external_timer->parent && !external_timer->requested && !external_timer->done &&
          fs_deadlines && ((FsDeadline *)fs_deadlines)->task == external_timer &&
          !((FsDeadline *)fs_deadlines)->owner_epoch &&
          fs_deadlines->due_ms == external_due && GetTickCount64() < external_due, 104);
}

static void start_external(void) {
    fs_heap_enter();
    check(!fs_deadlines && !fs_deadline_signal && !fs_deadline_thread &&
          !fs_pending_workers && !fs_deadline_active && !fs_case_root_locked(), 105);
    fs_u64 before = fs_deadline_test_waits;
    fs_heap_leave();
    external_timer = (FsTaskRec *)(fs_size_t)wang_task_after_ms(30000);
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        check(external_timer && fs_deadlines && fs_deadline_active == 1, 106);
        external_due = fs_deadlines->due_ms;
        external_head_locked();
        /* First wait consumed the initial insertion event. Subsequent tail
         * additions cannot wake this service by changing its earliest due. */
        int ready = fs_deadline_test_waits >= before + 2;
        fs_heap_leave();
        if (ready) return;
        tick(until);
    }
}

fs_i32 wang_case_begin_v2(fs_i64 ordinal) {
    check(ordinal == opened && opened < 8, 107);
    if (ordinal == 2 || ordinal == 6) start_external();
    fs_i32 status = actual_begin(ordinal);
    fs_heap_enter();
    check(!status && fs_case_root_locked() && fs_case.epoch == (fs_u64)ordinal + 1 &&
          fs_case_empty_locked() && !fs_case.failed, 108);
    ++opened;
    root_timer = worker_timer = worker = released_worker = 0;
    releases = 0;
    fs_heap_leave();
    return status;
}

fs_i64 wang_case_after_ms_v2(fs_i64 delay, fs_i64 from_worker) {
    fs_heap_enter();
    FsTaskRec *p = fs_cur_task();
    fs_i64 expected = opened == 2 ? 60001 : opened == 3 ? 60000 : p ? 1 : 0;
    check(fs_case_open_locked() && from_worker == (p != 0) && delay == expected &&
          (p ? fs_case_parent_locked(p) : fs_case_root_locked()), 109);
    fs_heap_leave();
    fs_i64 handle = actual_after_ms(delay, from_worker);
    fs_heap_enter();
    FsTaskRec *t = (FsTaskRec *)(fs_size_t)handle;
    check(t && !t->thread && !t->ctx && !t->tok && t->case_is_child == (p != 0), 110);
    if (p) {
        check(!worker && !worker_timer && opened != 4, 111);
        worker = p;
        worker_timer = t;
    } else {
        check(!root_timer, 112);
        root_timer = t;
    }
    if (opened == 2) {
        check(t->done && t->terminal_failed && !t->terminal_cancelled && !t->case_epoch &&
              t->case_notified && t->case_returned && t->deadline_reason == FS_DEADLINE_OUT_OF_RANGE &&
              !t->case_timer_pending && !fs_deadline_active && !fs_deadline_signal &&
              !fs_deadline_thread && !fs_deadlines && (!p || (!p->children && p->child_failed)), 113);
    }
    if (opened == 3) {
        check(!t->done && t->case_epoch == fs_case.epoch && t->case_timer_pending &&
              t->case_link && *t->case_link == t && t->parent == p, 114);
    }
    fs_heap_leave();
    return handle;
}

/* No callback replacement: the compiler-supplied thunk is handed directly
 * to the actual scheduler. Completion may beat the caller's return. */
fs_i64 wang_case_resume_deadline_v2(fs_i64 entry, fs_i64 ms) {
    fs_heap_enter();
    check(fs_case_root_locked() && fs_case_open_locked() && opened >= 5 && opened <= 7 &&
          entry && ms == (opened == 5 ? 0 : opened == 6 ? 60001 : 60000), 130);
    fs_heap_leave();
    fs_i64 receipt = actual_frame(entry, ms);
    fs_heap_enter();
    check(receipt && !worker && !root_timer, 131);
    worker = (FsTaskRec *)(fs_size_t)receipt;
    check(!worker->case_is_child && (!released_worker || worker == released_worker), 132);
    fs_heap_leave();
    return receipt;
}

static void fs_case_frame_released(FsTaskRec *t, FsTaskRec *target, fs_i64 pc) {
    fs_heap_enter();
    check(opened >= 5 && opened <= 7 && !releases++ && pc == 1 &&
          (!worker || t == worker) && !released_worker && !worker_timer &&
          !t->thread && !t->case_frame && !t->case_target && !t->body_finished &&
          !t->done && !t->case_returned && t->case_link && t->case_epoch == fs_case.epoch &&
          target && target->case_is_child && !target->waiters && !fs_dormant_resumes &&
          fs_live_resume == 1, 133);
    released_worker = t;
    worker_timer = target;
    fs_heap_leave();
}

static void wait_for_frame(void) {
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        check(opened == 7 && worker && !releases && fs_case_root_locked() &&
              fs_case.phase == FS_CASE_BODY, 134);
        FsResume *f = worker->case_frame;
        int ready = f && f->dormant_link;
        if (ready) {
            external_head_locked();
            FsTaskRec *t = worker->case_target;
            check(t && t->parent == worker && t->case_is_child && t->case_timer_pending &&
                  t->case_epoch == fs_case.epoch && worker->case_epoch == fs_case.epoch &&
                  t->case_link && worker->case_link && !t->requested && !worker->requested &&
                  !worker->body_finished && !worker->thread && worker->children == 1 &&
                  f->task == worker && f->admitted && f->pc == 1 && f->delivery == FS_RESUME_WAITING &&
                  t->waiters == f && f->target_link == &t->waiters && fs_dormant_resumes == f &&
                  !f->next_dormant && f->slots[WANG_RESUME_DEADLINE_SLOT] == (fs_i64)(fs_size_t)t &&
                  !fs_case.reservations && fs_pending_workers == 3 &&
                  fs_live_resume == 1 && fs_deadline_active == 2, 135);
            WangDeadline *node = fs_deadlines->next;
            check(node && !node->next && ((FsDeadline *)node)->task == t &&
                  ((FsDeadline *)node)->owner_epoch == fs_case.epoch && node->due_ms > external_due, 136);
        }
        fs_heap_leave();
        if (ready) return;
        tick(until);
    }
}

static void fs_case_before_failure(void) {
    if (opened == 7) { wait_for_frame(); return; }
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        check(opened == 3 && fs_case_root_locked() && fs_case.phase == FS_CASE_BODY, 115);
        int ready = worker && worker->case_returned;
        if (ready) {
            external_head_locked();
            check(root_timer && worker_timer && root_timer != worker_timer &&
                  !root_timer->parent && worker_timer->parent == worker && worker->children == 1 &&
                  worker->body_finished && !worker->thread && !worker->ctx &&
                  !worker->done && !worker->case_notified && worker->tok &&
                  !fs_task_cancel_requested(worker) && !fs_case.reservations &&
                  fs_pending_workers == 3 && fs_deadline_active == 3, 116);
            int active = 0;
            for (FsTaskRec *t = fs_case.active; t; t = t->case_next) {
                check((t == worker || t == root_timer || t == worker_timer) &&
                      !t->done && !t->requested && t->case_epoch == fs_case.epoch &&
                      t->case_timer_pending == (t != worker) && ++active <= 3, 117);
            }
            check(active == 3, 118);
            int seen = 0;
            for (WangDeadline *link = fs_deadlines->next; link; link = link->next) {
                FsDeadline *d = (FsDeadline *)link;
                int bit = d->task == root_timer ? 1 : d->task == worker_timer ? 2 : 0;
                check(bit && !(seen & bit) && d->owner_epoch == fs_case.epoch &&
                      link->due_ms > external_due, 119);
                seen |= bit;
            }
            check(seen == 3, 120);
        }
        fs_heap_leave();
        if (ready) return;
        tick(until);
    }
}

static void fs_case_after_failure(void) {
    fs_heap_enter();
    check((opened == 3 || opened == 7) && failed == (opened == 7) &&
          fs_case.failed && fs_case.first_phase == FS_CASE_BODY &&
          fs_case.length == (opened == 3 ? sizeof("deadline primary") - 1 : sizeof("frame primary") - 1), 121);
    ++failed;
    external_head_locked();
    fs_heap_leave();
}

static void fs_case_success_drain(void) {
    check(!fs_case.failed && opened != 3 && opened != 7, 122);
    ++drained;
}

static void receipt_locked(FsTaskRec *t, int is_timer) {
    check(t && t->done && t->body_finished && !t->parent && !t->children &&
          !t->thread && !t->ctx && !t->waiters && !t->case_epoch && !t->case_link &&
          !t->case_claim && !t->case_notify_next && !t->case_timer_pending &&
          t->case_returned && t->case_notified, 123);
    int refused = opened == 2 || opened == 6;
    check(!!t->terminal_failed == refused && !!t->terminal_cancelled == (opened == 3 || opened == 7) &&
          !!t->body_failed == (refused && is_timer) &&
          !!t->child_failed == (refused && !is_timer) &&
          !t->case_frame && !t->case_target &&
          t->deadline_reason == (refused && is_timer ? FS_DEADLINE_OUT_OF_RANGE : 0), 124);
}

fs_i32 wang_case_run_v2(const char *name, void (*fn)(void)) {
    fs_i32 status = actual_run(name, fn);
    fs_heap_enter();
    int cancelled = opened == 3 || opened == 7;
    check(status == cancelled && !fs_case.fault && fs_case_empty_locked() &&
          !fs_case_root_locked() && fs_case.phase == FS_CASE_IDLE &&
          fs_case.rows == (fs_u64)opened && drained == opened - failed, 125);
    if (opened <= 4) receipt_locked(root_timer, 1);
    if (opened % 4) {
        receipt_locked(worker_timer, 1);
        receipt_locked(worker, 0);
    }
    check(!fs_live_resume && !fs_dormant_resumes &&
          releases == (opened >= 5 && opened <= 7) &&
          (!releases || (worker == released_worker && !root_timer)), 137);
    if (cancelled) {
        external_head_locked();
        check(failed == (opened == 3 ? 1 : 2) && fs_case.retired <= fs_case.until &&
              fs_pending_workers == 1 && fs_deadline_active == 1 && !fs_deadlines->next &&
              (opened == 3 ? worker->tok && !*(fs_i64 *)(fs_size_t)worker->tok : !worker->tok) &&
              worker->child_cancelled, 126);
    } else {
        check(!fs_pending_workers && !fs_deadline_active && !fs_deadlines &&
              !fs_deadline_signal && !fs_deadline_thread, 127);
        if (opened == 4 || opened == 8) {
            check(!worker && !worker_timer && external_timer && external_timer->done &&
                  external_timer->terminal_cancelled && !external_timer->terminal_failed &&
                  !external_timer->case_epoch && !external_timer->case_link, 128);
        }
    }
    fs_heap_leave();
    /* The independent creator releases its timer only after proving it
     * survived the entire failing case. The last success drains normally. */
    if (cancelled) check(wang_task_cancel((fs_i64)(fs_size_t)external_timer) == 1, 129);
    if (opened == 4) fs_write("deadline-case-clean\n", sizeof("deadline-case-clean\n") - 1);
    if (opened == 8) fs_write("deadline-frame-clean\n", sizeof("deadline-frame-clean\n") - 1);
    return status;
}
