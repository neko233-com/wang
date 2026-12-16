/* Standalone opt-in Win64 MSVC FS fixture object. Never the stock asset.
 * main and the two checked PC callbacks must be supplied by authored
 * Cranelift COFF. No observation below relies on a handwritten user body. */
#if !defined(_MSC_VER) || !defined(_M_X64)
#error private Win64 typed deadline fixture requires MSVC x64
#endif
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_TYPED_DEADLINE_CUSTODY_PROBE 1
#define WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT 1
#include "../../src/runtime.c"

enum {
    FS_AUTHORED_OFF, FS_AUTHORED_ENTERED, FS_AUTHORED_ACTIVE,
    FS_AUTHORED_REFUSED, FS_AUTHORED_OBSERVED, FS_AUTHORED_HELD
};
typedef enum {
    FS_AUTHORED_DRAINED, FS_AUTHORED_EXPIRED, FS_AUTHORED_UNPROVED
} FsAuthoredDrain;

#define FS_AUTHORED_TICKET 1ull /* one root generation, not a Task handle */
#define FS_AUTHORED_WAIT_MS (FS_DEADLINE_MAX_DELAY + 5000u)
#define FS_AUTHORED_DRAIN_MS (2u * FS_DEADLINE_REAP_WAIT_MS)

static struct {
    /* Only the PE startup thread reads/writes this phase after the initial
     * identity check. Workers use the existing G-protected custody state. */
    fs_dword startup_tid;
    unsigned phase;
    unsigned status;
} fs_authored_deadline;

static int fs_authored_root(void) {
    return fs_authored_deadline.startup_tid &&
        fs_authored_deadline.startup_tid == GetCurrentThreadId() && fs_cur_task() == 0;
}

static FsAuthoredDrain fs_authored_drain(FsTypedProbePacket *out, fs_dword limit) {
    fs_u64 began = GetTickCount64();
    do {
        if (fs_resume_reap_one(0) == FS_RESUME_REAP_HELD ||
            fs_deadline_reap_idle() == FS_DEADLINE_REAP_HELD) return FS_AUTHORED_UNPROVED;
        fs_heap_enter();
        int invalid = fs_typed_probe.invalid;
        fs_heap_leave();
        if (invalid) return FS_AUTHORED_UNPROVED;
        if (GetTickCount64() - began >= limit) break;
        if (fs_typed_probe_take(out)) return FS_AUTHORED_DRAINED;
        Sleep(1); /* PE root only. A parked continuation keeps no worker. */
    } while (GetTickCount64() - began < limit);
    return FS_AUTHORED_EXPIRED;
}

static FsAuthoredDrain fs_authored_cancel_and_drain(void) {
    /* This pointer never crosses the authored boundary. The real request
     * wakes the timer and unlinks the exact dormant frame, if still owned. */
    (void)wang_task_cancel((fs_i64)(fs_size_t)&fs_typed_probe.task);
    FsTypedProbePacket unused;
    return fs_authored_drain(&unused, FS_AUTHORED_DRAIN_MS);
}

fs_u64 wang_private_deadline_fixture_enter(void) {
    if (!fs_authored_root() || fs_authored_deadline.phase != FS_AUTHORED_OFF) return 0;
    fs_authored_deadline.phase = FS_AUTHORED_ENTERED;
    return 1;
}

fs_u64 wang_private_deadline_fixture_submit(fs_i32 capture) {
    if (!fs_authored_root() || fs_authored_deadline.phase != FS_AUTHORED_ENTERED) return 0;
    if (!fs_typed_probe_start(capture, 0)) {
        fs_authored_deadline.phase = FS_AUTHORED_REFUSED;
        return 0;
    }
    fs_authored_deadline.phase = FS_AUTHORED_ACTIVE;
    return FS_AUTHORED_TICKET;
}

fs_u64 wang_private_deadline_fixture_observe(fs_u64 ticket) {
    if (!fs_authored_root()) return fs_i32_packet(FS_I32_OWNER, 0);
    if (ticket != FS_AUTHORED_TICKET || fs_authored_deadline.phase != FS_AUTHORED_ACTIVE)
        return fs_i32_packet(FS_I32_STATE, 0);

    FsTypedProbePacket terminal;
    FsAuthoredDrain drained = fs_authored_drain(&terminal, FS_AUTHORED_WAIT_MS);
    if (drained == FS_AUTHORED_EXPIRED) {
        /* A late completion after this decision cannot become a result, even
         * if cancellation lost a race to the last real worker. */
        drained = fs_authored_cancel_and_drain();
        if (drained == FS_AUTHORED_DRAINED) {
            fs_authored_deadline.phase = FS_AUTHORED_OBSERVED;
            fs_authored_deadline.status = FS_I32_TIMEOUT;
            return fs_i32_packet(FS_I32_TIMEOUT, 0);
        }
    } else if (drained == FS_AUTHORED_DRAINED) {
        unsigned status = terminal.status == FS_TYPED_PROBE_COMPLETED ? FS_I32_COMPLETED
            : terminal.status == FS_TYPED_PROBE_CANCELLED ? FS_I32_CANCELLED : FS_I32_FAILED;
        fs_authored_deadline.phase = FS_AUTHORED_OBSERVED;
        fs_authored_deadline.status = status;
        return fs_i32_packet(status, terminal.result);
    }
    /* Lost physical identity or exhausted drain cannot produce a typed
     * outcome. Its exact debt remains sticky, even if the root exits. */
    fs_authored_deadline.phase = FS_AUTHORED_HELD;
    return fs_i32_packet(FS_I32_STATE, 0);
}

/* The emitter cannot tell C what happened by handing in a status. */
void wang_private_deadline_fixture_fail(void) {
    if (!fs_authored_root()) {
        fs_i32_fatal(FS_I32_OWNER);
        return;
    }
    unsigned phase = fs_authored_deadline.phase;
    unsigned status = FS_I32_STATE;
    if (phase == FS_AUTHORED_ACTIVE) {
        if (fs_authored_cancel_and_drain() != FS_AUTHORED_DRAINED)
            fs_authored_deadline.phase = FS_AUTHORED_HELD;
    } else if (phase == FS_AUTHORED_REFUSED) {
        status = FS_I32_ADMISSION;
    } else if (phase == FS_AUTHORED_OBSERVED && fs_authored_deadline.status != FS_I32_COMPLETED) {
        status = fs_authored_deadline.status;
    }
    fs_i32_fatal(status);
}

void wang_private_deadline_fixture_mainCRTStartup(void) {
    fs_authored_deadline.startup_tid = GetCurrentThreadId();
    fs_i32 code = main(0, (char **)0);
    if (fs_authored_deadline.phase != FS_AUTHORED_OBSERVED ||
        fs_authored_deadline.status != FS_I32_COMPLETED) {
        wang_private_deadline_fixture_fail();
        return;
    }
    ExitProcess((fs_u32)code);
}
