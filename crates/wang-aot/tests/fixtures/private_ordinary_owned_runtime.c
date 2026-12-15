/* Private outer observer only. Link this TU in place of, never together with,
 * the stock FS object. Selection and observations are not Wang APIs. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_ORDINARY_OWNED_PROBE 1
#define main wang_probe_owned_main
#define wang_task_spawn_ordinary_owned_v1 wang_probe_original_owned_start
#include "../../src/runtime.c"
#undef wang_task_spawn_ordinary_owned_v1
#undef main

extern fs_i32 main(fs_i32, char **);
extern fs_i64 wang_ownership(fs_i64, fs_i64, fs_i64);

static fs_ordinary_owned_entry generated_entry;
static fs_handle released, resume;
static FsTaskRec *admitted;
static int decline, calls, failed, witnessed;
static const fs_dword proof_budget_ms = 3000;

static void proof_fail(void) {
    fs_heap_enter();
    failed = 1;
    fs_heap_leave();
}

static void forward_generated(fs_ptr ctx, fs_i64 mode) {
    /* This exact fixture transfers [count, signed word, Arc, 0, 0]. The
     * real caller's separate Arc survives throughout generated main. */
    const fs_i64 *slots = (const fs_i64 *)ctx;
    fs_i64 arc = slots[2];
    int before = slots[0] == 2 && slots[1] == -5000000003ll
        && slots[3] == 0 && slots[4] == 0 && arc != 0
        && wang_ownership(226, arc, 0) == 2;
    generated_entry(ctx, mode);
    int after = before && wang_ownership(226, arc, 0) == 1
        && wang_ownership(227, arc, 0) == 0;
    fs_heap_enter();
    ++calls;
    if (!after || mode != (decline ? 1 : 0) || calls != 1) failed = 1;
    fs_heap_leave();
    if (!decline) {
        /* The real typed release happened, but the one-shot C recipient
         * has not yet got callback return or freed its base context. */
        if (!SetEvent(released) || WaitForSingleObject(resume, proof_budget_ms) != 0)
            proof_fail();
    }
}

fs_i64 wang_task_spawn_ordinary_owned_v1(fs_ordinary_owned_entry entry, fs_ptr ctx) {
    if (!entry || !ctx) {
        proof_fail();
        return 0; /* no valid pair was transferred */
    }
    if (generated_entry) {
        proof_fail();
        fs_ordinary_owned_consume(entry, ctx, 1); /* valid unexpected pair is still owned */
        return 0;
    }
    generated_entry = entry;
    fs_heap_enter();
    FsTaskRec *registry_before = fs_task_registry;
    fs_i64 pending_before = fs_pending_workers;
    fs_i64 next_before = fs_next_worker_id;
    fs_heap_leave();

    if (decline) {
        fs_i64 h = fs_ordinary_owned_start(forward_generated, ctx, FS_OWNED_REFUSE_BEFORE_THREAD);
        fs_heap_enter();
        if (h == 0 && calls == 1 && pending_before == 0 && !registry_before
            && fs_task_registry == registry_before && fs_pending_workers == pending_before
            && fs_next_worker_id == next_before && !failed) witnessed = 1;
        else failed = 1;
        fs_heap_leave();
        return h;
    }

    fs_i64 h = wang_probe_original_owned_start(forward_generated, ctx);
    if (h == 0 || WaitForSingleObject(released, proof_budget_ms) != 0) {
        proof_fail();
    } else {
        admitted = (FsTaskRec *)(fs_size_t)h;
        fs_heap_enter();
        if (!failed && calls == 1 && pending_before == 0 && !registry_before
            && fs_task_registry == admitted && admitted->registry_next == 0
            && fs_pending_workers == 1 && fs_next_worker_id == next_before + 1
            && admitted->thread && !admitted->done && !admitted->body_finished)
            witnessed = 1;
        else failed = 1;
        fs_heap_leave();
    }
    if (!SetEvent(resume)) proof_fail();
    return h;
}

fs_i32 wang_probe_owned_main(fs_i32 argc, char **argv) {
    char gate[3];
    if (GetEnvironmentVariableA("WANG_PRIVATE_ORDINARY_OWNED_CASE", gate, sizeof(gate)) != 1
        || (gate[0] != 'n' && gate[0] != 'd')) return 2;
    decline = gate[0] == 'd';
    if (!decline) {
        released = CreateEventA(0, 0, 0, 0);
        resume = CreateEventA(0, 0, 0, 0);
        if (!released || !resume) {
            if (released) CloseHandle(released);
            if (resume) CloseHandle(resume);
            return 3;
        }
    }
    fs_i32 rc = main(argc, argv);
    fs_heap_enter();
    int ok = rc == 0 && !failed && witnessed && calls == 1 && fs_pending_workers == 0;
    if (decline) ok = ok && admitted == 0 && fs_task_registry == 0;
    else ok = ok && admitted && fs_task_registry == admitted && admitted->done
        && !admitted->terminal_failed && !admitted->terminal_cancelled && !admitted->thread;
    fs_heap_leave();
    if (!decline) {
        fs_bool a = CloseHandle(released);
        fs_bool b = CloseHandle(resume);
        ok = ok && a && b;
    }
    if (!ok) return 4;
    const char *receipt = decline
        ? "ordinary-owned/1 declined arcs=2:1 mode=1 registry=0 pending=0\n"
        : "ordinary-owned/1 accepted arcs=2:1 mode=0 held=1 terminal=1 pending=0\n";
    fs_write_to(FS_STD_ERROR, receipt, wang_strlen(receipt));
    return 0;
}
