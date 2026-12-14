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

static int terminal_case(FsResumeDelivery expected, int register_first) {
    FsTaskRec target = {0}, child = {0}, observer = {0};
    FsResume frame = {0};
    FsResume *ready = 0;
    frame.entry = record_join;
    frame.task = &observer;
    frame.slots[0] = (fs_i64)(fs_size_t)&target;
    frame.pc = frame.sites = 1;
    frame.targets = 1ull << WANG_RESUME_SELECTOR_BITS;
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
    REQUIRE(frame.slots[3] == (expected == FS_RESUME_COMPLETED));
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

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    const FsResumeDelivery states[] = {
        FS_RESUME_COMPLETED, FS_RESUME_CANCELLED, FS_RESUME_FAILED
    };
    for (unsigned i = 0; i != sizeof(states) / sizeof(states[0]); ++i) {
        for (int parked = 0; parked < 2; ++parked) {
            int line = terminal_case(states[i], parked);
            if (line) return line;
        }
    }
    return boundaries();
}
