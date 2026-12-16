/* Root-side custody for the two disjoint authored deadline object roles.
 * Include only after the actual freestanding runtime and shared hooks. */
#if !defined(FS_AUTHORED_ROLE)
#error authored deadline root requires an explicit object role
#endif

enum {
    FS_AUTHORED_OFF, FS_AUTHORED_ENTERED, FS_AUTHORED_ACTIVE,
    FS_AUTHORED_REFUSED, FS_AUTHORED_OBSERVED, FS_AUTHORED_HELD
};
typedef enum {
    FS_AUTHORED_DRAINED, FS_AUTHORED_EXPIRED, FS_AUTHORED_UNPROVED
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    , FS_AUTHORED_EXPIRED_RETIRED
#endif
} FsAuthoredDrain;

#define FS_AUTHORED_TICKET 1ull /* one root generation, not a Task handle */
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
#define FS_AUTHORED_WAIT_MS 2000u
#define FS_AUTHORED_DRAIN_MS 2000u
#else
#define FS_AUTHORED_WAIT_MS (FS_DEADLINE_MAX_DELAY + 5000u)
#define FS_AUTHORED_DRAIN_MS (2u * FS_DEADLINE_REAP_WAIT_MS)
#endif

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

#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
static FsAuthoredDrain fs_authored_drain_since(
    FsTypedProbePacket *out, fs_dword limit, fs_u64 began) {
#else
static FsAuthoredDrain fs_authored_drain(FsTypedProbePacket *out, fs_dword limit) {
    fs_u64 began = GetTickCount64();
#endif
    do {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
        if (GetTickCount64() - began >= limit) break;
        if (fs_resume_reap_one(0) == FS_RESUME_REAP_HELD ||
            fs_deadline_reap_authored_poll() == FS_DEADLINE_REAP_HELD) return FS_AUTHORED_UNPROVED;
#else
        if (fs_resume_reap_one(0) == FS_RESUME_REAP_HELD ||
            fs_deadline_reap_idle() == FS_DEADLINE_REAP_HELD) return FS_AUTHORED_UNPROVED;
#endif
        fs_heap_enter();
        int invalid = fs_typed_probe.invalid;
        fs_heap_leave();
        if (invalid) return FS_AUTHORED_UNPROVED;
        if (GetTickCount64() - began >= limit) break;
        if (fs_typed_probe_take(out)) {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
            /* Publication must not carry a completion across the cutoff
             * even if an OS scheduling pause occurred during the take. A
             * physically retired packet does not need a second drain. */
            if (GetTickCount64() - began >= limit) return FS_AUTHORED_EXPIRED_RETIRED;
#endif
            return FS_AUTHORED_DRAINED;
        }
        Sleep(1); /* PE root only. A parked continuation keeps no worker. */
    } while (GetTickCount64() - began < limit);
    return FS_AUTHORED_EXPIRED;
}

#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
static FsAuthoredDrain fs_authored_drain(FsTypedProbePacket *out, fs_dword limit) {
    return fs_authored_drain_since(out, limit, GetTickCount64());
}
#endif

static FsAuthoredDrain fs_authored_cancel_and_drain(void) {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    fs_u64 began = GetTickCount64(); /* cancellation consumes cleanup time */
#endif
    /* This pointer never crosses the authored boundary. The real request
     * wakes the timer and unlinks the exact dormant frame, if still owned. */
    (void)wang_task_cancel((fs_i64)(fs_size_t)&fs_typed_probe.task);
    FsTypedProbePacket unused;
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    FsAuthoredDrain drained = fs_authored_drain_since(&unused, FS_AUTHORED_DRAIN_MS, began);
    /* The original resources are physically retired even if the close
     * crossed its time budget. Nothing can revive a rejected result. */
    return drained == FS_AUTHORED_EXPIRED_RETIRED ? FS_AUTHORED_DRAINED : drained;
#else
    return fs_authored_drain(&unused, FS_AUTHORED_DRAIN_MS);
#endif
}

fs_u64 FS_AUTHORED_ROLE(enter)(void) {
    if (!fs_authored_root() || fs_authored_deadline.phase != FS_AUTHORED_OFF) return 0;
    fs_authored_deadline.phase = FS_AUTHORED_ENTERED;
    return 1;
}

fs_u64 FS_AUTHORED_ROLE(submit)(fs_i32 capture) {
    if (!fs_authored_root() || fs_authored_deadline.phase != FS_AUTHORED_ENTERED) return 0;
    if (!fs_typed_probe_start(capture, 0)) {
        fs_authored_deadline.phase = FS_AUTHORED_REFUSED;
        return 0;
    }
    fs_authored_deadline.phase = FS_AUTHORED_ACTIVE;
    return FS_AUTHORED_TICKET;
}

fs_u64 FS_AUTHORED_ROLE(observe)(fs_u64 ticket) {
    if (!fs_authored_root()) return fs_i32_packet(FS_I32_OWNER, 0);
    if (ticket != FS_AUTHORED_TICKET || fs_authored_deadline.phase != FS_AUTHORED_ACTIVE)
        return fs_i32_packet(FS_I32_STATE, 0);

    FsTypedProbePacket terminal;
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
    if (!fs_authored_expiry_arm()) return fs_i32_packet(FS_I32_STATE, 0);
    FsAuthoredDrain drained = fs_authored_drain(&terminal, 0);
#else
    FsAuthoredDrain drained = fs_authored_drain(&terminal, FS_AUTHORED_WAIT_MS);
#endif
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    if (drained == FS_AUTHORED_EXPIRED_RETIRED) {
        fs_authored_deadline.phase = FS_AUTHORED_OBSERVED;
        fs_authored_deadline.status = FS_I32_TIMEOUT;
        return fs_i32_packet(FS_I32_TIMEOUT, 0);
    }
#endif
    if (drained == FS_AUTHORED_EXPIRED) {
        /* A late completion after this decision cannot become a result, even
         * if cancellation lost a race to the last real worker. */
        drained = fs_authored_cancel_and_drain();
        if (drained == FS_AUTHORED_DRAINED) {
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
            if (!fs_authored_expiry_finish()) {
                fs_authored_deadline.phase = FS_AUTHORED_HELD;
                return fs_i32_packet(FS_I32_STATE, 0);
            }
#endif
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
void FS_AUTHORED_ROLE(fail)(void) {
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

void FS_AUTHORED_ROLE(mainCRTStartup)(void) {
    fs_authored_deadline.startup_tid = GetCurrentThreadId();
#if defined(WANG_PRIVATE_AUTHORED_EXPIRY_PROBE)
    if (!fs_authored_expiry_prepare()) {
        fs_i32_fatal(FS_I32_STATE);
        return;
    }
#endif
    fs_i32 code = main(0, (char **)0);
    if (fs_authored_deadline.phase != FS_AUTHORED_OBSERVED ||
        fs_authored_deadline.status != FS_I32_COMPLETED) {
        FS_AUTHORED_ROLE(fail)();
        return;
    }
    ExitProcess((fs_u32)code);
}
