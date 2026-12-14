/* Windows scheduler white-box test. Share the actual implementation without
 * adding a production probe, a public handle or a second scheduler. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_fixture_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)

static fs_i64 record_join(fs_ptr raw, fs_i64 pc, fs_i64 result) {
    fs_i64 *slots = (fs_i64 *)raw;
    ++slots[1];
    slots[2] = pc;
    slots[3] = result;
    return 0;
}

static int terminal_case(FsResumeDelivery expected, int register_first, int unit) {
    FsTaskRec target = {0}, child = {0}, observer = {0};
    FsResume frame = {0};
    FsResume *ready = 0;
    frame.entry = record_join;
    frame.task = &observer;
    frame.slots[0] = (fs_i64)(fs_size_t)&target;
    frame.pc = frame.sites = 1;
    frame.targets = 1ull << WANG_RESUME_SELECTOR_BITS;
    if (unit) frame.targets |= WANG_RESUME_UNIT_FLAG;
    target.children = 1;
    child.parent = &target;
    /* Both cancellation and failure are requested in the Failed case. */
    child.requested = expected != FS_RESUME_COMPLETED;
    child.body_failed = expected == FS_RESUME_FAILED;
    target.requested = expected == FS_RESUME_FAILED;

    fs_heap_enter();
    if (register_first) {
        fs_resume_arm(&frame, &ready);
        REQUIRE(!ready && target.waiters == &frame && fs_dormant_resumes == &frame);
    }
    fs_task_finish(&target, &ready);
    REQUIRE(target.body_finished && !target.done && !ready && target.children == 1);
    REQUIRE(frame.delivery == FS_RESUME_WAITING && !frame.slots[1]);
    fs_task_finish(&child, &ready);
    REQUIRE(target.done && child.done && !target.children && !child.parent);
    REQUIRE(target.terminal_failed == (expected == FS_RESUME_FAILED));
    REQUIRE(target.terminal_cancelled == (expected == FS_RESUME_CANCELLED));
    if (!register_first) {
        REQUIRE(!ready);
        fs_resume_arm(&frame, &ready);
    }
    REQUIRE(ready == &frame && !frame.next && frame.delivery == expected);
    REQUIRE(!fs_dormant_resumes && !target.waiters && !frame.target_link && !frame.dormant_link);
    fs_heap_leave();

    REQUIRE(fs_resume_invoke(ready) == 0);
    REQUIRE(frame.slots[1] == 1 && frame.slots[2] == 1);
    if (unit) {
        int kind = expected == FS_RESUME_COMPLETED ? FS_CHILD_READY
            : expected == FS_RESUME_CANCELLED ? FS_CHILD_CANCELLED : FS_CHILD_FAILED;
        REQUIRE(!frame.slots[3] && frame.slots[WANG_RESUME_I32_KIND] == kind);
    } else {
        REQUIRE(frame.slots[3] == (expected == FS_RESUME_COMPLETED));
        REQUIRE(!frame.slots[WANG_RESUME_I32_KIND]);
    }
    REQUIRE(fs_resume_invoke(ready) == -1 && frame.slots[1] == 1);
    return 0;
}

static int boundaries(void) {
    FsTaskRec target = {0}, observer = {0};
    FsResume frame = {0};
    FsResume *ready = 0;
    frame.task = &observer;
    frame.entry = record_join;
    frame.slots[0] = (fs_i64)(fs_size_t)&target;
    frame.targets = 1ull << WANG_RESUME_SELECTOR_BITS;
    frame.pc = frame.sites = 1;
    observer.parent = &target;
    target.children = 1;
    fs_heap_enter();
    fs_resume_arm(&frame, &ready);
    REQUIRE(ready == &frame && frame.delivery == FS_RESUME_CYCLE);
    REQUIRE(!target.done && !target.waiters && !fs_dormant_resumes);
    fs_heap_leave();
    REQUIRE(fs_resume_invoke(ready) == 0 && frame.slots[1] == 1 && !frame.slots[3]);

    /* A cycle still produces false for legacy Join above. It must not be
     * projected into any of the three nominal Unit cases. */
    ready = 0;
    frame.targets = WANG_RESUME_CAPTURED_UNIT;
    fs_heap_enter();
    fs_resume_arm(&frame, &ready);
    REQUIRE(ready == &frame && frame.delivery == FS_RESUME_CYCLE);
    REQUIRE(!target.done && !target.waiters && !fs_dormant_resumes);
    fs_heap_leave();
    REQUIRE(fs_resume_invoke(ready) == -1 && frame.slots[1] == 1);
    REQUIRE(!frame.slots[WANG_RESUME_I32_KIND]);
    frame.targets = 1ull << WANG_RESUME_SELECTOR_BITS;

    /* No target cancellation is fabricated for a cancelled waiter. */
    observer.parent = 0;
    observer.requested = 1;
    ready = 0;
    fs_heap_enter();
    fs_resume_arm(&frame, &ready);
    REQUIRE(ready == &frame && frame.delivery == FS_RESUME_WAITING);
    REQUIRE(!target.done && !target.requested && !target.waiters && !fs_dormant_resumes);
    fs_heap_leave();
    REQUIRE(fs_resume_invoke(ready) == -1 && frame.slots[1] == 1);

    frame.delivery = FS_RESUME_START;
    REQUIRE(fs_resume_invoke(&frame) == -1 && frame.slots[1] == 1);
    frame.pc = 0;
    frame.targets = WANG_RESUME_PRODUCED_DEADLINE;
    frame.delivery = FS_RESUME_COMPLETED;
    REQUIRE(fs_resume_invoke(&frame) == -1 && frame.slots[1] == 1);
    frame.delivery = FS_RESUME_START;
    REQUIRE(fs_resume_invoke(&frame) == 0 && frame.slots[1] == 2);
    REQUIRE(!frame.slots[2] && !frame.slots[3]);
    REQUIRE(fs_resume_invoke(&frame) == -1 && frame.slots[1] == 2);
    return 0;
}

typedef struct {
    int calls;
    int releases;
    fs_i64 kind;
} UnitReceipt;

static void gated_target(fs_ptr gate) {
    if (WaitForSingleObject(gate, 3000) != 0) ExitProcess(199);
}

static fs_i64 unit_entry(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    UnitReceipt *receipt = (UnitReceipt *)(fs_size_t)slots[1];
    if (control == 2) {
        ++receipt->releases;
        return 0;
    }
    if (pc != 1 || control != 0) return -1;
    if (!fs_task_should_stop()) {
        ++receipt->calls;
        receipt->kind = slots[WANG_RESUME_I32_KIND];
    }
    return 0;
}

/* Real admission, worker dispatch, completion/cancellation and release. */
static int unit_admission(int cancel) {
    UnitReceipt receipt = {0};
    fs_handle gate = CreateEventA(0, 1, 0, 0);
    REQUIRE(gate);
    fs_i64 target = wang_task_spawn((fs_i64)(fs_size_t)gated_target, (fs_i64)(fs_size_t)gate, 0);
    REQUIRE(target);
    fs_i64 entry = (fs_i64)(fs_size_t)unit_entry;
    fs_i64 output = (fs_i64)(fs_size_t)&receipt;
    const fs_i64 layout = WANG_RESUME_CAPTURED_UNIT;
    REQUIRE(!wang_task_spawn_resumable(entry, 1, WANG_RESUME_UNIT_FLAG, 0, target, output, 0, 0));
    REQUIRE(!wang_task_spawn_resumable(entry, 1, layout | 1, 0, target, output, 0, 0));
    REQUIRE(!wang_task_spawn_resumable(entry, 1, layout | WANG_RESUME_PRODUCED_I32, 0, target, output, 0, 0));
    REQUIRE(!wang_task_spawn_resumable(entry, 2, layout, 0, target, output, 0, 0));
    REQUIRE(!wang_task_spawn_resumable(entry, 1, layout, 1, target, output, 0, 0));
    REQUIRE(!wang_task_spawn_resumable(entry, 1, layout, 0, target, output, 0, 1));
    REQUIRE(!wang_task_spawn_resumable(entry, 1, layout, 0, output, output, 0, 0));
    REQUIRE(!receipt.releases && !receipt.calls);
    fs_i64 before = fs_next_worker_id;
    fs_i64 handle = wang_task_spawn_resumable(entry, 1, layout, 0, target, output, 0, 0);
    REQUIRE(handle);
    FsTaskRec *waiter = (FsTaskRec *)(fs_size_t)handle;
    fs_heap_enter();
    REQUIRE(fs_dormant_resumes && fs_dormant_resumes->task == waiter && !fs_dormant_resumes->next_dormant);
    REQUIRE(!waiter->thread && !waiter->worker_id && fs_next_worker_id == before);
    REQUIRE(fs_live_resume == 1 && fs_pending_workers == 2);
    fs_heap_leave();
    if (cancel == 1) {
        REQUIRE(wang_task_cancel(handle) && !wang_task_join(handle));
        REQUIRE(receipt.releases == 1 && !receipt.calls && !wang_task_done(target));
    }
    SetEvent(gate);
    if (cancel == 2) wang_task_cancel(handle);
    REQUIRE(wang_task_join(target));
    int joined = (int)wang_task_join(handle);
    wang_task_drain();
    CloseHandle(gate);
    REQUIRE(!wang_task_failed(handle) && joined == !wang_task_cancelled(handle));
    REQUIRE(receipt.releases == 1 && receipt.calls <= 1);
    REQUIRE(!joined || (receipt.calls == 1 && receipt.kind == FS_CHILD_READY));
    REQUIRE(!receipt.calls || receipt.kind == FS_CHILD_READY);
    REQUIRE(cancel != 0 || joined);
    REQUIRE(cancel != 1 || (!joined && fs_next_worker_id == before));
    REQUIRE(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    const FsResumeDelivery states[] = {
        FS_RESUME_COMPLETED, FS_RESUME_CANCELLED, FS_RESUME_FAILED
    };
    for (unsigned i = 0; i != sizeof(states) / sizeof(states[0]); ++i) {
        for (int parked = 0; parked < 2; ++parked) {
            for (int unit = 0; unit < 2; ++unit) {
                int line = terminal_case(states[i], parked, unit);
                if (line) return line;
            }
        }
    }
    int line = boundaries();
    if (line) return line;
    if ((line = unit_admission(0))) return line;
    if ((line = unit_admission(1))) return line;
    for (int i = 0; i < 8; ++i) {
        if ((line = unit_admission(2))) return line;
    }
    return 0;
}
