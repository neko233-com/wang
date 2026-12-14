/* No alternate launcher or terminal setters. Probe the original worker,
 * failed allocation boundaries, unmodified channel operations and actual
 * dispatch acknowledgement. Every test wait below has its own limit. */
#define WANG_FREESTANDING 1
#define WANG_FS_OWNED_PACKET_V1 1
#define WANG_FS_CASE_V1 1
#define WANG_FS_CASE_LINKED_V2 1
#define WANG_TEST_PACKET_EVENTS 1
#define WANG_TEST_CASE_EVENTS 1
#define WANG_TEST_LINKED_CASE_EVENTS 1
#define wang_case_begin_v2 actual_begin
#define wang_case_run_v2 actual_run
#include "../../src/runtime.c"
#undef wang_case_begin_v2
#undef wang_case_run_v2

static char mode;
static FsTaskRec *parent_task, *leaf[2], *outside;
static fs_i64 ready_handle;
static fs_u64 parent_batch;
static int opened, drained, sealed, held, release_outside, outside_active;
static int attached, reserved, parked, sent, published, freed, rolled_back;
static int claim_count, leaf_batches, waiting_return, returned_second, late;

static void check(int ok, unsigned code) {
    if (!ok) ExitProcess(code);
}
static void tick(fs_u64 until) {
    check(GetTickCount64() < until, 151);
    Sleep(1);
}
static int missing(void) { return mode == 'K' || mode == 'N'; }
static int refused(void) { return mode == 'D' || mode == 'T'; }
static int closing(void) { return mode == 'A' || mode == 'C'; }
static int sibling_count(void) { return mode == 'B' ? 2 : 1; }
static int active_locked(void) {
    int n = 0;
    for (FsTaskRec *p = fs_case.active; p; p = p->case_next) {
        check(p->case_epoch == 1 && p->case_link && *p->case_link == p && ++n <= 3, 152);
    }
    return n;
}

/* Two distinct linearizations: before reserving a child versus a live
 * reservation that has not been attached. No heap gate across the wait. */
static void pause_for_close(void) {
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        held = 1;
        int stop = fs_case.phase == FS_CASE_CLOSING;
        fs_heap_leave();
        if (stop) return;
        tick(until);
    }
}

static void fs_case_reserved(const FsCaseLease *lease) {
    if (!lease->parent) return;
    fs_heap_enter();
    check(lease->parent == parent_task && lease->parent_id == parent_task->worker_id &&
        lease->epoch == 1 && fs_case.reservations == 1, 153);
    ++reserved;
    fs_heap_leave();
    if (mode == 'C') pause_for_close();
}

static int fs_packet_event(int site, FsTaskRec *t, FsTaskPacketV1 *packet) {
    (void)packet;
    fs_heap_enter();
    int in_parent = parent_task && fs_cur_task() == parent_task;
    if (site == FS_PACKET_ADMIT) {
        check(t && t->case_epoch == 1 && t->case_link && !fs_case.reservations, 154);
        if (t->case_is_child) {
            check(in_parent && t->parent == parent_task && parent_task->children == (fs_size_t)attached + 1 &&
                  attached < sibling_count(), 155);
            /* With two blocked children, the second owns one *additional*
             * contribution to the same parent. */
            leaf[attached++] = t;
        } else {
            check(!parent_task && !in_parent && !t->parent && !!t->tok == (mode != 'R'), 156);
            parent_task = t;
        }
    }
    if (site == FS_PACKET_FREED) {
        if (!t) {
            check(in_parent && !attached && !parent_task->children, 157);
            ++rolled_back;
        } else {
            check(!t->ctx && !t->done && t->case_epoch == 1, 158);
            ++freed;
        }
    }
    if (site == FS_PACKET_PUBLISH) {
        check(t && !t->ctx && !t->thread && !t->done && t->case_link, 159);
        ++published;
    }
    if (site == FS_PACKET_RETIRED) {
        check(t && !t->case_returned && t->case_link && t->case_epoch == 1, 160);
    }
    int fail = (in_parent && site == FS_PACKET_ALLOCATE && mode == 'K') ||
               (in_parent && site == FS_PACKET_RECEIPT && mode == 'N') ||
               (site == FS_PACKET_ADMIT && t->case_is_child && mode == 'D') ||
               (site == FS_PACKET_INSTALL && t->case_is_child && mode == 'T');
    fs_heap_leave();
    if (in_parent && site == FS_PACKET_CREATED && mode == 'A') pause_for_close();
    return fail;
}

static void fs_case_channel_sent(fs_i64 h, fs_i64 value) {
    fs_heap_enter();
    check(fs_cur_task() && fs_cur_task()->case_is_child && value == 1 &&
          (!ready_handle || ready_handle == h), 161);
    ready_handle = h;
    ++sent;
    fs_heap_leave();
}
static void fs_case_channel_blocked(fs_i64 h, int sending) {
    fs_heap_enter();
    FsTaskRec *worker = fs_cur_task();
    check(worker && (worker == leaf[0] || worker == leaf[1]) && ready_handle &&
          ready_handle != h && !sending, 162);
    parked |= worker == leaf[0] ? 1 : 2;
    fs_heap_leave();
}

static void external(fs_ptr ignored) {
    (void)ignored;
    fs_u64 until = GetTickCount64() + 9000;
    for (;;) {
        fs_heap_enter();
        FsTaskRec *t = fs_cur_task();
        check(t && !t->case_epoch && !t->parent && !t->requested && t->tok &&
              t->tok == parent_task->tok && !fs_task_cancel_requested(t), 163);
        outside_active = 1;
        int released = release_outside;
        fs_heap_leave();
        if (released) return;
        tick(until);
    }
}

static void fs_case_before_failure(void) {
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        check(fs_case_root_locked() && fs_case.phase == FS_CASE_BODY, 164);
        int ready = 0;
        if (closing()) {
            ready = held;
            if (ready) check(!attached && !parent_task->children && active_locked() == 1 &&
                  fs_case.reservations == (mode == 'C'), 165);
        } else if (missing() || refused()) {
            ready = parent_task && parent_task->case_returned;
            if (ready) check(parent_task->done && parent_task->terminal_failed &&
                !parent_task->children && fs_case_empty_locked(), 166);
        } else {
            ready = parked == (mode == 'B' ? 3 : 1) &&
                (mode == 'L' ? waiting_return : parent_task->case_returned);
            if (ready) check(parent_task->body_finished && !parent_task->done &&
                !parent_task->thread && !parent_task->ctx &&
                parent_task->children == (fs_size_t)sibling_count() &&
                active_locked() == 1 + sibling_count() &&
                fs_pending_workers == sibling_count() + (mode == 'L'), 167);
        }
        fs_heap_leave();
        if (ready) break;
        tick(until);
    }
    if (!closing() && !missing() && !refused()) {
        for (int i = 0; i < sibling_count(); ++i) check(wang_channel_try_receive(ready_handle) == 1, 168);
    }
    if (mode == 'U') {
        /* This is genuine raw external work with the same immutable token
         * value. It has no parent and owns no case reservation. */
        outside = (FsTaskRec *)(fs_size_t)fs_task_start(
            (fs_i64)(fs_size_t)external, 0, 0, parent_task->tok, 0);
        check(outside != 0, 169);
        for (;;) {
            fs_heap_enter();
            int seen = outside_active;
            fs_heap_leave();
            if (seen) break;
            tick(until);
        }
    }
}

static void fs_case_after_failure(void) {
    fs_heap_enter();
    check(!sealed++ && fs_case.failed && fs_case.first_phase == FS_CASE_BODY, 170);
    fs_u64 deadline = fs_case.until;
    fs_heap_leave();
    check(fs_case_fail("secondary", 9) && fs_case.until == deadline && fs_case.length == 12, 171);
}
static void fs_case_success_drain(void) {
    check(!fs_case.failed, 172);
    ++drained;
}

/* This hook runs after the actual fs_dispatch_resumes call, with no lock
 * held. It can delay acknowledgement, never publish a terminal outcome. */
static void fs_case_notifying(FsTaskRec *t, const FsCaseBatch *batch) {
    fs_heap_enter();
    check(t->body_finished && !t->ctx && !t->thread && !t->case_returned, 173);
    for (FsTaskRec *p = batch->head; p; p = p->case_notify_next) {
        check(batch->epoch == 1 && p->done && !p->parent && p->case_claim == batch->id &&
              !p->case_notified && !fs_case_try_ack_locked(p, 2, batch->id) &&
              !fs_case_try_ack_locked(p, 1, batch->id + 1), 174);
        if (p == parent_task) {
            check(!parent_batch, 175);
            parent_batch = batch->id;
        }
        ++claim_count;
    }
    if (t->case_is_child) ++leaf_batches;
    if (mode == 'L' && t == parent_task) {
        check(!batch->head && !t->done && t->children == 1, 176);
        waiting_return = 1;
    }
    fs_heap_leave();
    fs_u64 until = GetTickCount64() + (mode == 'X' ? 11000 : 4000);
    for (;;) {
        fs_heap_enter();
        int done = 1;
        if (mode == 'L' && t == parent_task) {
            done = t->case_notified;
            if (done) {
                check(t->case_link && !t->case_returned && t->case_epoch == 1 &&
                      !fs_case_try_ack_locked(t, 1, parent_batch), 177);
                returned_second = 1;
            }
        }
        if (mode == 'B' && t->case_is_child) done = leaf_batches == 2;
        if (mode == 'X' && t->case_is_child) done = late;
        fs_heap_leave();
        if (done) break;
        tick(until);
    }
}

fs_i32 wang_case_begin_v2(fs_i64 ordinal) {
    check(opened++ == ordinal && ordinal < 2 && (!ordinal || mode != 'X'), 178);
    if (!ordinal) {
        char value[2];
        check(GetEnvironmentVariableA("WANG_CASE_V1_PROBE", value, 2) == 1, 179);
        mode = value[0];
    }
    fs_i32 status = actual_begin(ordinal);
    fs_heap_enter();
    check(!status && fs_case_root_locked() && fs_case.epoch == (fs_u64)ordinal + 1, 180);
    if (ordinal) {
        check(parent_batch && !fs_case_try_ack_locked(parent_task, 1, parent_batch) &&
              fs_case_empty_locked() && !fs_case.failed, 181);
        if (mode == 'U') {
            check(outside_active && !outside->requested && !outside->done &&
                  !fs_task_cancel_requested(outside) && fs_pending_workers == 1, 182);
            release_outside = 1;
        }
    }
    fs_heap_leave();
    return status;
}

fs_i32 wang_case_run_v2(const char *name, void (*fn)(void)) {
    fs_i32 result = actual_run(name, fn);
    if (mode == 'X') {
        /* The generated Stop is already returned, with the app deadline
         * met. Only this observer allows and checks late cleanup. No extra
         * wait or recovery path is added to the runtime or generated main. */
        fs_heap_enter();
        check(result == FS_CASE_STOP && fs_case.phase == FS_CASE_STOPPED &&
              GetTickCount64() >= fs_case.until && !drained && opened == 1 &&
              fs_pending_workers == 1 && active_locked() == 2 && parent_batch &&
              parent_task->case_returned && !parent_task->case_notified &&
              parent_task->done && leaf[0]->done && !leaf[0]->case_returned &&
              !leaf[0]->case_notified && parent_task->case_claim == leaf[0]->case_claim, 183);
        late = 1;
        fs_heap_leave();
        fs_u64 until = GetTickCount64() + 2000;
        for (;;) {
            fs_heap_enter();
            int quiet = fs_case_empty_locked();
            fs_heap_leave();
            if (quiet) break;
            tick(until);
        }
    }
    fs_heap_enter();
    check(!fs_case.fault && fs_case_empty_locked() && !fs_case_root_locked() &&
          fs_case.phase == (mode == 'X' ? FS_CASE_STOPPED : FS_CASE_IDLE), 184);
    check(!!sealed == (mode != 'F') && drained == opened - sealed, 185);
    if (opened == 1) {
        int children = missing() || closing() ? 0 : sibling_count();
        check(result == (mode == 'X' ? FS_CASE_STOP : mode != 'F') &&
              parent_task && parent_task->case_returned && parent_task->case_notified &&
              parent_task->done && !parent_task->children && !parent_task->case_epoch &&
              !fs_case_try_ack_locked(parent_task, 1, parent_batch), 186);
        check(!!parent_task->terminal_failed == (missing() || refused()) &&
              !!parent_task->terminal_cancelled == (!missing() && !refused() && mode != 'F'), 187);
        check(!!parent_task->body_failed == missing() && !!parent_task->child_failed == refused(), 188);
        check(attached == children && freed == 1 + children && published == freed &&
              claim_count == freed && leaf_batches == children, 189);
        check(reserved == children + (mode == 'C' || mode == 'N') &&
              rolled_back == (closing() || mode == 'N') && returned_second == (mode == 'L'), 190);
        check(sent == (refused() ? 0 : children), 191);
        for (int i = 0; i < children; ++i) {
            FsTaskRec *c = leaf[i];
            check(c->case_returned && c->case_notified && !c->case_link && !c->case_epoch &&
                  c->done && !c->parent && !c->thread && !c->ctx &&
                  !!c->terminal_failed == refused() &&
                  !!c->terminal_cancelled == (!refused() && mode != 'F'), 192);
        }
        if (mode == 'U') {
            check(fs_pending_workers == 1 && !outside->case_epoch &&
                  !outside->done && !fs_task_cancel_requested(outside), 193);
        } else check(!fs_pending_workers, 194);
    } else if (mode == 'U') {
        check(outside->done && !outside->requested && !fs_task_cancel_requested(outside) &&
              !fs_pending_workers, 195);
    }
    fs_heap_leave();
    return result;
}
