/* Private Win64 S3 scheduler evidence only. Use the real 256-ticket limit;
 * do not change scheduler counts, inject a delivery or release a busy target.
 * Run only in a before-execution Job with a 10 s process-tree deadline. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_SERIAL_I32_V1 1
#define __ImageBase wang_serial_capacity_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) ExitProcess(1000u + __LINE__); } while (0)
#define WORD(v) ((fs_i64)(fs_size_t)(v))
#define TASK(h) ((FsTaskRec *)(fs_size_t)(h))
enum { RESERVATIONS = 255, ROOT_HANDLES = RESERVATIONS + 2 };
_Static_assert(WANG_MAX_RESUMABLE_TASKS == RESERVATIONS + 1, "review capacity contract");

static fs_handle at_first, allow_second, finish_target;
static fs_i64 target, held[RESERVATIONS];
static fs_ptr releasing;
static int releases, calls;
static const fs_i64 expected_pc[] = { 0, -1, 1, 2 };

/* Timeouts abort the entire isolated probe. Returning from this callback on
 * timeout would publish the target and dispatch all outstanding waiters. */
static void gated(fs_ptr event) {
    REQUIRE(WaitForSingleObject(event, 5000) == 0);
}

static fs_i64 reservation(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    REQUIRE(control == 2 && pc == 1 && !fs_cur_task() && raw && raw == releasing);
    REQUIRE(((const fs_i64 *)raw)[0] == target);
    releasing = 0;
    ++releases;
    return 0;
}

static void await_done(fs_i64 task) {
    fs_u64 start = GetTickCount64();
    while (!wang_task_done(task)) {
        REQUIRE(GetTickCount64() - start < 1500);
        Sleep(1);
    }
}

static fs_i64 consumer(fs_i64 raw, fs_i64 pc, fs_i64 op, fs_i64 token, fs_i64 stage) {
    fs_i64 id = pc == 0 ? 0 : pc == 2 ? 19 : 11;
    REQUIRE(wang_serial_enter_v1(raw, pc, op, token, stage, id) == 1);
    const fs_i64 *r = (const fs_i64 *)(fs_size_t)raw;
    fs_i64 *draft = (fs_i64 *)(fs_size_t)stage;
    fs_heap_enter();
    REQUIRE(calls < 4 && pc == expected_pc[calls]);
    ++calls;
    fs_heap_leave();
    if (pc == 0) {
        REQUIRE(r[0] == 4);
        draft[0] = r[0] + 2;
        draft[10] = r[0] - 1;
        draft[11] = 1;
        return FS_SERIAL_FIRST;
    }
    if (pc == -1) {
        REQUIRE(r[0] == 3);
        draft[10] = 84 / r[0];
        return FS_SERIAL_VALUE;
    }

    REQUIRE((pc == 1 || pc == 2) && r[4] == 6 && r[16] == 1);
    REQUIRE(wang_serial_consume_v1(raw, pc, token, id, r[15], r[14]) == 1);
    fs_heap_enter();
    FsTaskRec *owner = fs_cur_task();
    FsSerial *s = owner->serial;
    FsTaskRec *leaf = s->producer;
    REQUIRE(s->epoch == pc && s->lease->consumed && s->frame->observed_i32 == leaf);
    REQUIRE(leaf && leaf->done && !leaf->parent && !leaf->thread && leaf->i32_pins == 1 &&
            leaf->serial->owner == owner && !leaf->serial->frame && leaf->serial->epoch == pc);
    REQUIRE(!owner->body_failed && !owner->requested && !owner->children && !owner->child_cancelled);
    if (pc == 1) {
        REQUIRE(!owner->child_failed && leaf->i32_staged && leaf->worker_id &&
                r[15] == FS_CHILD_READY && r[14] == 28);
    } else {
        /* A linked but never dispatched child, not a synthetic projection or
         * a TLS-start failure. The first physical pin has already retired. */
        REQUIRE(fs_task_tls != 0xffffffffu && fs_live_resume == WANG_MAX_RESUMABLE_TASKS);
        REQUIRE(owner->child_failed && leaf->body_failed && leaf->terminal_failed &&
                !leaf->terminal_cancelled && !leaf->worker_id && !leaf->i32_staged &&
                r[15] == FS_CHILD_FAILED && !r[14]);
    }
    fs_heap_leave();
    if (pc == 2) return 0;
    draft[0] = r[4];
    draft[10] = r[14] - 7;
    draft[11] = 1;
    REQUIRE(SetEvent(at_first));
    REQUIRE(WaitForSingleObject(allow_second, 3000) == 0);
    return FS_SERIAL_NEXT;
}

/* Inspect a bounded list under the gate: no wait, re-entry or scheduler
 * operation in this region. Both indexes contain exactly the same tickets. */
static void parked_locked(int owner_live) {
    FsResume *frame = fs_dormant_resumes;
    REQUIRE(frame && TASK(target)->waiters == frame);
    for (int i = RESERVATIONS - 1; i >= 0; --i) {
        REQUIRE(frame && frame->task == TASK(held[i]) && frame->admitted &&
                frame->delivery == FS_RESUME_WAITING && frame->slots[0] == target &&
                !frame->task->done && !frame->task->thread && !frame->task->parent &&
                !frame->task->worker_id && frame->next == frame->next_dormant);
        frame = frame->next;
    }
    REQUIRE(!frame && !TASK(target)->done && TASK(target)->thread);
    REQUIRE(fs_live_resume == RESERVATIONS + owner_live &&
            fs_pending_workers == RESERVATIONS + owner_live + 1);
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    REQUIRE(!fs_cur_task() && !fs_task_registry && !fs_pending_workers && !fs_live_resume);
    fs_u64 live = fs_stat_alloc_n - fs_stat_free_n;
    fs_i64 worker = fs_next_worker_id;
    at_first = CreateEventA(0, 1, 0, 0);
    allow_second = CreateEventA(0, 1, 0, 0);
    finish_target = CreateEventA(0, 1, 0, 0);
    REQUIRE(at_first && allow_second && finish_target);
    const fs_i64 shape = (1ll << 20) | 1; /* one capture, one carried i32 */
    fs_i64 job = wang_task_start_serial_i32_v1(WORD(consumer), shape, shape,
        1, 0, 0, 4, 0, (19ll << 32) | 11);
    REQUIRE(job && WaitForSingleObject(at_first, 2000) == 0);
    target = wang_task_spawn(WORD(gated), WORD(finish_target), 0);
    REQUIRE(target && !fs_cur_task());
    for (int i = 0; i < RESERVATIONS; ++i) {
        held[i] = wang_task_spawn_resumable(WORD(reservation), 1, 0x10000ll, 0, target, 0, 0, 0);
        REQUIRE(held[i]);
    }
    fs_heap_enter();
    parked_locked(1);
    FsTaskRec *owner = TASK(job);
    REQUIRE(owner->serial && owner->serial->epoch == 1 && owner->serial->lease->consumed &&
            owner->serial->producer->i32_pins == 1 && !owner->children && !owner->child_failed);
    REQUIRE(fs_task_tls != 0xffffffffu && calls == 3 && fs_next_worker_id == worker + 4);
    fs_heap_leave();
    REQUIRE(SetEvent(allow_second));
    await_done(job);
    REQUIRE(!wang_task_join(job) && wang_task_failed(job) && !wang_task_cancelled(job));
    fs_heap_enter();
    parked_locked(0);
    REQUIRE(calls == 4 && owner->child_failed && !owner->body_failed && !owner->serial &&
            !owner->children && fs_next_worker_id == worker + 5);
    fs_heap_leave();

    /* Remove each waiter while the independent target is still gated.
     * Its release-only callback must run synchronously, exactly once. */
    for (int i = RESERVATIONS - 1; i >= 0; --i) {
        fs_heap_enter();
        FsResume *f = fs_dormant_resumes;
        REQUIRE(f && f == TASK(target)->waiters && f->task == TASK(held[i]) && !releasing);
        releasing = f->slots;
        fs_heap_leave();
        REQUIRE(wang_task_cancel(held[i]) && !releasing && releases == RESERVATIONS - i);
        REQUIRE(wang_task_done(held[i]) && !wang_task_join(held[i]) &&
                wang_task_cancelled(held[i]) && !wang_task_failed(held[i]));
    }
    fs_heap_enter();
    REQUIRE(releases == RESERVATIONS && !fs_dormant_resumes && !TASK(target)->waiters &&
            !TASK(target)->requested && !TASK(target)->done &&
            !fs_live_resume && fs_pending_workers == 1);
    fs_heap_leave();
    REQUIRE(SetEvent(finish_target));
    await_done(target);
    REQUIRE(wang_task_join(target));
    fs_heap_enter();
    REQUIRE(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes &&
            fs_next_worker_id == worker + 5);
    FsTaskRec *node = fs_task_registry;
    for (int i = 0; i < ROOT_HANDLES; ++i) {
        REQUIRE(node && node->done && !node->thread && !node->serial && !node->i32_pins &&
                !node->parent && !node->children && !node->waiters);
        node = node->registry_next;
    }
    REQUIRE(!node && fs_stat_alloc_n - fs_stat_free_n == live + ROOT_HANDLES);
    fs_heap_leave();
    wang_task_drain();
    REQUIRE(CloseHandle(finish_target) && CloseHandle(allow_second) && CloseHandle(at_first));
    fs_write("s3-capacity-ok\n", sizeof("s3-capacity-ok\n") - 1);
    return 0;
}
