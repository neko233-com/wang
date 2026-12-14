/* Test-only COFF image. The generated S3 callback, every argument, result
 * and both actual producer tasks belong to the real checked program. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_SERIAL_I32_V1 1
#define __ImageBase wang_s3_fixture_image_base
#define wang_task_start_serial_i32_v1 s3_real_start
#define wang_serial_enter_v1 s3_real_enter
#define wang_serial_consume_v1 s3_real_consume
#define wang_task_join s3_real_join
#include "../../src/runtime.c"
#undef wang_task_join
#undef wang_serial_consume_v1
#undef wang_serial_enter_v1
#undef wang_task_start_serial_i32_v1
#undef __ImageBase

extern fs_serial_entry wang_s3_expected_thunk(void);
extern fs_i64 wang_s3_mode(void);
#define REQUIRE(expr) do { if (!(expr)) ExitProcess(1000u + __LINE__); } while (0)

enum { FRESH, REGISTERED, STARTED, LEAF1, ENTER1, ACK1, LEAF2, ENTER2, ACK2, JOINED };
static int step;
static fs_i64 mode, first_token, first_id;
static FsTaskRec *owner;

fs_i64 wang_task_start_serial_i32_v1(fs_i64 entry, fs_i64 shape1, fs_i64 shape2,
                                     fs_i64 carry, fs_i64 kill, fs_i64 birth,
                                     fs_i64 a0, fs_i64 a1, fs_i64 ids) {
    fs_i64 selected = wang_s3_mode();
    REQUIRE(selected >= 1 && selected <= 3 && !fs_cur_task());
    REQUIRE(entry && (fs_serial_entry)(fs_size_t)entry == wang_s3_expected_thunk());
    REQUIRE(shape1 == ((2ll << 20) | (2 << 10) | 7) &&
            shape2 == ((2ll << 20) | (4 << 10) | 7) && carry == 1 && kill == 6 && birth == 6);
    REQUIRE(a1 && a0 == (selected == 3 ? 1 : 4));
    fs_heap_enter();
    REQUIRE(step == FRESH && !fs_task_registry && !fs_live_resume && !fs_pending_workers);
    mode = selected;
    step = REGISTERED;
    fs_heap_leave();
    return s3_real_start(entry, shape1, shape2, carry, kill, birth, a0, a1, ids);
}

fs_i64 wang_serial_enter_v1(fs_i64 raw, fs_i64 pc, fs_i64 op, fs_i64 token,
                            fs_i64 stage, fs_i64 id) {
    FsTaskRec *task = fs_cur_task();
    REQUIRE(task && op == FS_SERIAL_INVOKE);
    if (pc == 2) {
        /* Current, valid addresses only. Old lease material is numeric. */
        fs_heap_enter();
        REQUIRE(step == LEAF2 && token != first_token && id != first_id);
        fs_i64 stale = first_token, other = first_id;
        fs_heap_leave();
        REQUIRE(!s3_real_enter(raw, pc, op, stale, stage, id));
        REQUIRE(!s3_real_enter(raw, pc, op, token, stage, other));
    }
    REQUIRE(s3_real_enter(raw, pc, op, token, stage, id) == 1);
    fs_serial_entry exact = wang_s3_expected_thunk();
    fs_heap_enter();
    FsSerial *s = task->serial;
    REQUIRE(s && s->entry == exact && s->lease && s->lease->entered &&
            !s->lease->consumed && !fs_task_cancel_requested(task));
    FsResume *frame = s->frame;
    REQUIRE(frame && frame->task == task && frame->admitted && frame->pc == pc);
    int cancel = 0;
    if (pc == 0) {
        REQUIRE(step == REGISTERED && !owner && task == fs_task_registry && !task->registry_next &&
                !task->children && !s->producer && !s->epoch);
        owner = task;
        step = STARTED;
    } else if (pc == -1 || pc == -2) {
        REQUIRE(step == (pc == -1 ? STARTED : ACK1));
        REQUIRE(task != owner && task->parent == owner && owner->children == 1 &&
                !owner->body_finished && !owner->requested && owner->serial &&
                owner->serial->producer == task && owner->serial->frame == task->waiters &&
                task->waiters == fs_dormant_resumes && task->i32_pins == 2 &&
                fs_task_registry == owner && !owner->registry_next && !task->i32_staged);
        step = pc == -1 ? LEAF1 : LEAF2;
        cancel = pc == (mode == 1 ? -1 : -2);
    } else {
        REQUIRE(task == owner && (pc == 1 || pc == 2) && !task->children);
        REQUIRE(step == (pc == 1 ? LEAF1 : LEAF2));
        FsTaskRec *child = s->producer;
        REQUIRE(child && child == frame->observed_i32 && child->done &&
                child->i32_pins == 1 && !child->parent && !child->serial->frame);
        if (pc == (mode == 1 ? 1 : 2)) {
            REQUIRE(child->requested && child->terminal_cancelled && !child->terminal_failed &&
                    !child->i32_staged && task->child_cancelled);
        } else if (mode == 3) {
            REQUIRE(pc == 1 && child->terminal_failed && task->child_failed);
        } else {
            REQUIRE(!child->terminal_failed && !child->terminal_cancelled && child->i32_staged);
        }
        if (pc == 1) { first_id = id; first_token = token; }
        step = pc == 1 ? ENTER1 : ENTER2;
    }
    fs_heap_leave();
    /* Cancel just the currently executing leaf, after its authentic enter.
     * Generated code handles the stop. Do not synthesize a payload or ack. */
    if (cancel) REQUIRE(wang_task_cancel((fs_i64)(fs_size_t)task) == 1);
    return 1;
}

fs_i64 wang_serial_consume_v1(fs_i64 raw, fs_i64 pc, fs_i64 token, fs_i64 id,
                              fs_i64 kind, fs_i64 value) {
    REQUIRE(pc == 1 || pc == 2);
    REQUIRE(s3_real_consume(raw, pc, token, id, kind, value) == 1);
    REQUIRE(!s3_real_consume(raw, pc, token, id, kind, value));
    fs_heap_enter();
    REQUIRE(owner == fs_cur_task() && step == (pc == 1 ? ENTER1 : ENTER2) &&
            owner->serial->lease->consumed && owner->serial->producer->i32_pins == 1 &&
            owner->serial->producer == owner->serial->frame->observed_i32);
    step = pc == 1 ? ACK1 : ACK2;
    fs_heap_leave();
    return 1;
}

fs_i64 wang_task_join(fs_i64 h) {
    REQUIRE(h && !fs_cur_task());
    fs_i64 joined = s3_real_join(h);
    fs_heap_enter();
    REQUIRE(step == ACK2 && !joined && (FsTaskRec *)(fs_size_t)h == owner &&
            owner->done && !owner->requested && !owner->body_failed &&
            owner->child_cancelled && owner->terminal_cancelled == (mode != 3) &&
            owner->child_failed == (mode == 3) && owner->terminal_failed == (mode == 3) &&
            !owner->children && !owner->serial && !owner->thread && !fs_live_resume &&
            !fs_pending_workers && !fs_dormant_resumes);
    step = JOINED;
    fs_heap_leave();
    fs_write("s3-serial-witness-ok\n", sizeof("s3-serial-witness-ok\n") - 1);
    return joined;
}
