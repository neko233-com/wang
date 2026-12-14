/* Test-only forwarding adapter, never a production COFF asset. This image
 * contains exactly one S1 caller and no other tasks. Receive the actual
 * generated thunk, not a stand-in producer or a prefilled outcome. */
#include <stddef.h>
#define WANG_FREESTANDING 1
#define __ImageBase wang_s1_fixture_image_base
#define wang_task_spawn_resumable s1_real_spawn
#define wang_task_join s1_real_join
#include "../../src/runtime.c"
#undef wang_task_join
#undef wang_task_spawn_resumable
#undef __ImageBase

/* Emitted for this test object only, from the checked resume FuncId. */
extern fs_resume_entry wang_s1_expected_thunk(void);

#define REQUIRE(expr) do { if (!(expr)) ExitProcess(1000u + __LINE__); } while (0)
enum { FRESH, REGISTERED, STARTED, CANCELLING, RELEASED, OBSERVED, DRAINED, JOINED };

/* Only this test ledger is writable here. Its entries are protected by the
 * scheduler lock. Never hold that lock across a forwarded call or Cancel. */
static int phase;
static fs_resume_entry original;
static FsTaskRec *owner, *produced;
static FsResume *observer;

static fs_i64 s1_forward(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    REQUIRE(raw != 0 && (control == 0 || control == 2));
    FsResume *frame = (FsResume *)((unsigned char *)raw - offsetof(FsResume, slots));
    FsTaskRec *current = fs_cur_task();
    fs_resume_entry exact = wang_s1_expected_thunk();
    fs_heap_enter();
    fs_resume_entry forward = original;
    REQUIRE(forward && forward == exact && frame->entry == s1_forward &&
            frame->targets == WANG_RESUME_PRODUCED_I32 && frame->admitted &&
            frame->pc == pc && !frame->edges && frame->task);
    if (control == 2) {
        /* Release-only callbacks intentionally do not have the worker TLS.
         * Their real drop must run before the corresponding task can finish. */
        REQUIRE(!current);
        if (pc == -1) {
            REQUIRE(phase == CANCELLING && frame->task == produced &&
                    produced->requested && !produced->done && !produced->i32_staged);
            phase = RELEASED;
        } else {
            REQUIRE(pc == 1 && phase == OBSERVED && frame == observer && frame->task == owner);
            REQUIRE(frame->observed_i32 == produced && produced->i32_pins == 1);
            observer = 0;
            produced = 0;
            phase = DRAINED;
        }
        fs_heap_leave();
        return forward(raw, pc, control);
    }

    REQUIRE(current && frame->task == current && !current->done && current->thread &&
            !current->detached && !current->body_failed && !current->requested &&
            frame->delivery == FS_RESUME_WAITING);
    if (pc == 0) {
        REQUIRE(phase == REGISTERED && frame->sites == 1 && !frame->observed_i32 &&
                fs_task_registry == current && !current->registry_next &&
                !current->parent && !current->children && !current->child_cancelled);
        observer = frame;
        owner = current;
        phase = STARTED;
    } else if (pc == -1) {
        /* The typed child is intentionally absent from the public registry.
         * Both directions of the live private ownership edge must agree
         * before the only effectful operation of the adapter. */
        REQUIRE(phase == STARTED && current != owner && current->parent == owner &&
                observer && observer->task == owner && observer->observed_i32 == current &&
                observer->entry == frame->entry && !frame->sites && !frame->observed_i32 &&
                fs_task_registry == owner && !owner->registry_next &&
                owner->children == 1 && !owner->requested && !owner->body_finished &&
                !owner->child_cancelled && !owner->child_failed && current->i32_pins == 2 &&
                !current->i32_staged && !fs_task_cancel_requested(current));
        produced = current;
        phase = CANCELLING;
    } else {
        REQUIRE(pc == 1 && phase == RELEASED && frame == observer && frame->sites == 1 &&
                owner == current && !owner->children && owner->child_cancelled &&
                !owner->child_failed && !fs_task_cancel_requested(owner) &&
                frame->observed_i32 == produced && produced->done && !produced->parent &&
                produced->i32_pins == 1 && produced->terminal_cancelled &&
                !produced->terminal_failed && !produced->i32_staged &&
                frame->slots[WANG_RESUME_I32_KIND] == FS_CHILD_CANCELLED &&
                !frame->slots[WANG_RESUME_I32_VALUE]);
        phase = OBSERVED;
    }
    fs_heap_leave();
    if (pc == -1) {
        REQUIRE(wang_task_cancel((fs_i64)(fs_size_t)current) == 1);
        REQUIRE(fs_cur_task() == current);
    }
    /* The scheduler, not the probe, consumes this exact action, stages or
     * rejects the payload, publishes terminal state and schedules PC1. */
    return forward(raw, pc, control);
}

fs_i64 wang_task_spawn_resumable(fs_i64 entry, fs_i64 sites, fs_i64 targets, fs_i64 edges,
                                fs_i64 a0, fs_i64 a1, fs_i64 a2, fs_i64 a3) {
    fs_resume_entry supplied = (fs_resume_entry)(fs_size_t)entry;
    REQUIRE(supplied && supplied == wang_s1_expected_thunk() && !fs_cur_task() &&
            sites == 1 && (fs_u64)targets == WANG_RESUME_PRODUCED_I32 && !edges);
    fs_heap_enter();
    REQUIRE(phase == FRESH && !original && !fs_task_registry && !fs_live_resume);
    original = supplied;
    phase = REGISTERED;
    fs_heap_leave();
    return s1_real_spawn((fs_i64)(fs_size_t)s1_forward, sites, targets, edges, a0, a1, a2, a3);
}

fs_i64 wang_task_join(fs_i64 h) {
    REQUIRE(h && !fs_cur_task());
    fs_i64 result = s1_real_join(h);
    fs_heap_enter();
    REQUIRE(!result && phase == DRAINED && (FsTaskRec *)(fs_size_t)h == owner &&
            owner->done && owner->terminal_cancelled && owner->child_cancelled &&
            !owner->requested && !owner->terminal_failed && !owner->children &&
            !fs_live_resume && !fs_pending_workers);
    phase = JOINED;
    fs_heap_leave();
    fs_write("s1-child-cancel-ok\n", sizeof("s1-child-cancel-ok\n") - 1);
    return result;
}
