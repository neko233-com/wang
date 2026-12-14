/* Private Win64 test only. Own no synthetic Task or replacement task body.
 * The types object is built from the same runtime_types.c with one renamed
 * symbol so we can count real retain/drop operations on the generated path. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_CASE_OWNER_PROBE 1
#define WANG_PRIVATE_ARC_HANDOFF_PROBE 1
static void wang_probe_receive_boundary(void) {}
#include "../../src/runtime.c"

extern fs_i64 probe_real_ownership(fs_i64 op, fs_i64 a, fs_i64 b);
static char mode;
static int bad, made, retained, dropped, first_drop, events[ARC_RETIRED + 1];
static fs_i64 weak[2];

/* The independent weak pins keep the counters inspectable after the last
 * real strong drop. They are removed at case end, never used in the program. */
fs_i64 wang_ownership(fs_i64 op, fs_i64 a, fs_i64 b) {
    if (op == 222 && (!a || !probe_real_ownership(226, a, 0))) {
        bad = 1; /* Never underflow a cell even if the program is wrong. */
        return 0;
    }
    fs_i64 result = probe_real_ownership(op, a, b);
    if (op == 220) {
        if (!result || made == 2) bad = 1;
        else weak[made++] = probe_real_ownership(223, result, 0);
    } else if (op == 221) {
        if (!result || result != weak[0]) bad = 1;
        ++retained;
    } else if (op == 222) {
        if (!dropped) first_drop = a == weak[0] ? 1 : a == weak[1] ? 2 : 0;
        ++dropped;
    }
    return result;
}

/* Exactly one generated invocation per first case. Operand staging happens
 * before thread admission. Join orders the final lexical drop after both
 * generated capture drops. No observer calls the ownership API under the gate. */
static int fs_arc_probe(int site, FsTaskRec *task) {
    int failed = mode == 'R' || mode == 'T';
    if (++events[site] != 1) bad = 1;
    switch (site) {
    case ARC_ALLOC:
        if (made != 2 || retained != 1 || dropped) bad = 1;
        return mode == 'C';
    case ARC_PACKET:
        if (!events[ARC_ALLOC]) bad = 1;
        return 0;
    case ARC_RECEIPT:
        if (!events[ARC_PACKET]) bad = 1;
        return mode == 'N';
    case ARC_ADMIT:
        if (!events[ARC_RECEIPT] || !task->entry || !task->ctx || task->done ||
            task->parent || task->children || task->detached || task->tok || task->body_finished ||
            task->body_failed || task->case_epoch != 1 || fs_probe_case.live != 1 ||
            fs_pending_workers) bad = 1;
        return mode == 'R';
    case ARC_INSTALL:
        if (!events[ARC_ADMIT] || !task->thread || task != fs_task_registry ||
            task->case_epoch != 1 || fs_probe_case.live != 1 || fs_pending_workers != 1) bad = 1;
        return mode == 'T';
    case ARC_RUN:
    case ARC_SKIP:
        if (!events[ARC_PACKET] || dropped || (site == ARC_RUN) != (mode == 'O')) bad = 1;
        return 0;
    case ARC_FREED:
        if (events[ARC_RUN] + events[ARC_SKIP] != 1 || dropped != 2 ||
            probe_real_ownership(226, weak[0], 0) != 1 ||
            probe_real_ownership(226, weak[1], 0) != 0) bad = 1;
        return 0;
    case ARC_PUBLISH:
        if (!events[ARC_FREED] || task->ctx || task->thread || task->done ||
            task->body_finished || task->body_failed != failed || task != fs_task_registry ||
            task->case_epoch != 1 || fs_probe_case.live != 1 ||
            fs_pending_workers != (mode == 'R' ? 0 : 1)) bad = 1;
        return 0;
    case ARC_RETIRED:
        if (!events[ARC_PUBLISH] || !task->done || task->terminal_failed != failed ||
            task->terminal_cancelled || task->case_epoch || !task->case_notified ||
            !task->case_returned || fs_probe_case.live || fs_pending_workers) bad = 1;
        return 0;
    }
    bad = 1;
    return 0;
}

static int invalid(void) {
    static const char note[] = "arc handoff invariant failed\n";
    fs_write_to(FS_STD_ERROR, note, sizeof(note) - 1);
    return 1;
}

fs_i32 wang_probe_case_begin(void) {
    char arg[2];
    if (GetEnvironmentVariableA("WANG_PRIVATE_CASE_MODE", arg, 2) != 1 || !fs_probe_begin(5000)) {
        return invalid();
    }
    mode = arg[0];
    bad = made = retained = dropped = first_drop = 0;
    wang_memset(events, 0, sizeof(events));
    wang_memset(weak, 0, sizeof(weak));
    return 0;
}

fs_i32 wang_probe_case_end(fs_i32 status) {
    fs_u64 epoch = fs_probe_root();
    int result = fs_probe_end(status);
    if (!epoch || result == FS_PROBE_STOP) return invalid();
    int first = epoch == 1;
    int staged_exit = mode == 'I' || mode == 'P';
    int packet = first && !staged_exit && mode != 'C';
    int receipt = packet && mode != 'N';
    int worker = receipt && mode != 'R';
    int cells = !first ? 0 : mode == 'P' ? 1 : 2;
    int saves = first && mode != 'I';
    int ok = !bad && !fs_arc_staged && status == (first && !receipt) && result == status &&
        made == cells && retained == saves && dropped == cells + saves &&
        (!first || (mode != 'I' && mode != 'P' && mode != 'C') || first_drop == cells) &&
        events[ARC_ALLOC] == (first && !staged_exit) &&
        events[ARC_PACKET] == packet && events[ARC_RECEIPT] == packet &&
        events[ARC_ADMIT] == receipt && events[ARC_INSTALL] == worker &&
        events[ARC_RUN] == (packet && mode == 'O') && events[ARC_SKIP] == (packet && mode != 'O') &&
        events[ARC_FREED] == packet && events[ARC_PUBLISH] == receipt && events[ARC_RETIRED] == receipt;
    for (int i = 0; i < made; ++i) {
        if (!weak[i] || probe_real_ownership(226, weak[i], 0) != 0) ok = 0;
        probe_real_ownership(224, weak[i], 0);
    }
    return ok ? 0 : invalid();
}
