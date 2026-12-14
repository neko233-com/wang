/* Test adapter only. Observe real checked Wang, generated glue, channel
 * parking, packet disposition and domain accounting. The only injected
 * outside work uses an unlinked raw record and has its own finite limit. */
#define WANG_FREESTANDING 1
#define WANG_FS_OWNED_PACKET_V1 1
#define WANG_FS_CASE_V1 1
#define WANG_TEST_CASE_EVENTS 1
#define WANG_TEST_PACKET_EVENTS 1
#define wang_case_begin_v1 actual_case_begin
#define wang_case_run_v1 actual_case_run
#include "../../src/runtime.c"
#undef wang_case_begin_v1
#undef wang_case_run_v1

static char mode;
static int started, drains, duplicates, parked;
static int events[FS_PACKET_RETIRED + 1];
static fs_i64 ready_handle, gate_handle;
static FsTaskRec *owned, *outside;
static int external_started, release_external;
static fs_u64 sealed_deadline;
static void require(int yes, unsigned reason) {
    if (!yes) ExitProcess(reason); /* only the fixture's Job */
}
static int blocking(void) {
    return mode == 'R' || mode == 'S' || mode == 'U' || mode == 'X';
}

static int fs_packet_event(int site, FsTaskRec *t, FsTaskPacketV1 *p) {
    (void)p;
    fs_heap_enter();
    require(++events[site] == 1, 101);
    if (site == FS_PACKET_RECEIPT) require(fs_case.reservations == 1, 102);
    if (site == FS_PACKET_ADMIT) {
        require(t && t->case_epoch == 1 && t == fs_case.active && !fs_case.reservations, 103);
        owned = t;
    }
    if (site >= FS_PACKET_INSTALL) require(t == owned, 104);
    if (site == FS_PACKET_FREED) require(!t || !t->ctx, 105);
    if (site == FS_PACKET_PUBLISH) require(events[FS_PACKET_FREED] && !t->done && t->case_epoch == 1, 106);
    if (site == FS_PACKET_DISPATCHED) require(events[FS_PACKET_PUBLISH] && t->done && t->case_link, 107);
    if (site == FS_PACKET_RETIRED) {
        require(events[FS_PACKET_DISPATCHED] && t->case_link && !t->thread && !t->ctx, 108);
        require(fs_pending_workers == (mode == 'U' ? 1 : 0), 109);
    }
    fs_heap_leave();
    return (mode == 'N' && site == FS_PACKET_RECEIPT) ||
           (mode == 'D' && site == FS_PACKET_ADMIT) ||
           (mode == 'T' && site == FS_PACKET_INSTALL);
}

static void fs_case_channel_sent(fs_i64 h, fs_i64 value) {
    fs_heap_enter();
    require(owned && owned == fs_cur_task() && owned->case_epoch == 1, 110);
    if (value == 1) {
        require(!ready_handle, 111);
        ready_handle = h;
    } else {
        require(mode == 'S' && value == 2 && h != ready_handle, 112);
    }
    fs_heap_leave();
}

/* Unlike sleeping after launch, this notification is after an actual failed
 * send or empty receive. No channel or heap gate is held by the caller. */
static void fs_case_channel_blocked(fs_i64 h, int sending) {
    fs_heap_enter();
    require(blocking() && owned && owned == fs_cur_task() && owned->case_epoch == 1, 113);
    require(ready_handle && ready_handle != h && sending == (mode == 'S'), 114);
    gate_handle = h;
    parked = 1;
    fs_heap_leave();
    if (mode == 'X') {
        /* Exactly one held, real, owned worker; the root's 5s deadline must
         * stop the image before this finite test hold expires. */
        fs_u64 until = GetTickCount64() + 11000;
        while (GetTickCount64() < until) Sleep(1);
        ExitProcess(115);
    }
}

static void fs_case_before_failure(void) {
    if (!blocking()) return;
    fs_u64 until = GetTickCount64() + 3000;
    for (;;) {
        fs_heap_enter();
        int found = parked && (mode != 'U' || external_started);
        fs_heap_leave();
        if (found) break;
        require(GetTickCount64() < until, 116);
        Sleep(1);
    }
    fs_heap_enter();
    require(fs_case_root_locked() && fs_case.phase == FS_CASE_BODY && fs_case.active == owned, 117);
    fs_i64 ready = ready_handle, gate = gate_handle;
    fs_heap_leave();
    require(wang_channel_try_receive(ready) == 1, 118);
    require(wang_channel_capacity(gate) == 1 && wang_channel_len(gate) == (mode == 'S'), 119);
}

static void fs_case_after_failure(void) {
    require(!duplicates++ && fs_case_root_locked() && fs_case.phase == FS_CASE_CLOSING, 120);
    require(fs_case.first_phase == (mode == 'I' ? FS_CASE_INIT : FS_CASE_BODY), 121);
    sealed_deadline = fs_case.until;
    fs_size_t length = fs_case.length;
    require(!fs_case_reserve() && fs_case_fail("secondary", 9), 122);
    require(fs_case.until == sealed_deadline && fs_case.length == length && fs_case.failed, 123);
    if (mode == 'L') {
        require(length == 1105 && fs_case.saved == 1023 && !fs_case.primary[4] &&
                fs_case.primary[5] == 'x' && fs_case.primary[1022] == 'x', 124);
    }
}

static void fs_case_success_drain(void) {
    require(!fs_case.failed && fs_case.phase == FS_CASE_BODY, 125);
    ++drains;
}

static void external_worker(fs_ptr ignored) {
    (void)ignored;
    fs_u64 until = GetTickCount64() + 10000;
    for (;;) {
        fs_heap_enter();
        FsTaskRec *t = fs_cur_task();
        require(t && !t->case_epoch && !t->requested && !t->tok && !t->parent, 126);
        external_started = 1;
        int done = release_external;
        fs_heap_leave();
        if (done) return;
        require(GetTickCount64() < until, 127);
        Sleep(1);
    }
}

fs_i32 wang_case_begin_v1(fs_i64 ordinal) {
    require(started++ == ordinal && ordinal < 2, 128);
    if (ordinal == 0) {
        char arg[2];
        require(GetEnvironmentVariableA("WANG_CASE_V1_PROBE", arg, 2) == 1, 129);
        mode = arg[0];
        if (mode == 'A') fs_case.epoch = ~(fs_u64)0; /* no legal new epoch */
        if (mode == 'U') {
            outside = (FsTaskRec *)(fs_size_t)fs_task_start(
                (fs_i64)(fs_size_t)external_worker, 0, 0, 0, 0);
            require(outside != 0, 130);
        }
    } else {
        require(mode != 'A' && mode != 'X' && mode != 'I' && mode != 'L', 131);
    }
    fs_i32 status = actual_case_begin(ordinal);
    if (mode == 'A') {
        require(status == FS_CASE_STOP && !fs_case.rows && fs_case.phase == FS_CASE_STOPPED, 132);
        return status;
    }
    fs_heap_enter();
    require(!status && fs_case.phase == FS_CASE_INIT && fs_case_root_locked() &&
            fs_case.epoch == (fs_u64)ordinal + 1 && !fs_case.failed && !fs_case.until, 133);
    if (ordinal == 1 && mode == 'U') {
        /* Independent release before the next successful global drain. */
        require(!outside->done && !outside->requested && fs_pending_workers == 1, 134);
        release_external = 1;
    }
    fs_heap_leave();
    return status;
}

fs_i32 wang_case_run_v1(const char *name, void (*entry)(void)) {
    fs_i32 status = actual_case_run(name, entry);
    fs_heap_enter();
    int first = fs_case.ordinal == 0;
    int failed = first && (blocking() || mode == 'N' || mode == 'L' || mode == 'I');
    require(status == (mode == 'X' ? FS_CASE_STOP : failed) &&
            fs_case.failed == failed && fs_case.rows == (fs_u64)started, 135);
    require(!fs_case_root_locked() && !fs_case.fault && !fs_case.reservations, 136);
    if (mode == 'X') {
        require(owned && fs_case.active == owned && owned->requested && !owned->done &&
                fs_pending_workers == 1 && !events[FS_PACKET_RETIRED], 137);
        require(fs_case.phase == FS_CASE_STOPPED && !drains &&
                GetTickCount64() >= sealed_deadline && duplicates == 1, 138);
    } else {
        require(fs_case_empty_locked() && fs_case.phase == FS_CASE_IDLE, 139);
        require(drains == started - duplicates, 140);
        if (first && mode == 'U') {
            require(fs_pending_workers == 1 && !outside->done && !outside->requested, 141);
        } else {
            require(!fs_pending_workers, 142);
        }
        if (first && mode == 'N') {
            require(!owned && events[FS_PACKET_SKIP] && events[FS_PACKET_FREED] &&
                    !events[FS_PACKET_PUBLISH] && !events[FS_PACKET_RETIRED], 143);
        } else if (first && mode != 'L' && mode != 'I') {
            int rejected = mode == 'D' || mode == 'T';
            require(owned && !owned->case_epoch && !owned->case_link &&
                    owned->done && events[FS_PACKET_RETIRED], 144);
            require(owned->terminal_cancelled == blocking() && owned->terminal_failed == rejected, 145);
            require(events[FS_PACKET_CALL] == !rejected && events[FS_PACKET_SKIP] == rejected, 146);
            if (blocking()) require(parked && owned->requested, 147);
            else require((ready_handle != 0) == !rejected, 148);
        }
        if (!first && mode == 'U') require(outside->done && !outside->terminal_cancelled, 149);
    }
    fs_heap_leave();
    return status;
}
