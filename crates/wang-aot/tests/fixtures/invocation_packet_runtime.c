/* Private observer; no replacement launch, worker, disposer or receipt.
 * Generated Wang calls the real test begin and global success/failure drain.
 * The wrappers add one post-drain check, bounded fault injection and weak pins. */
#define WANG_FREESTANDING 1
#define WANG_FS_OWNED_PACKET_V1 1
#define WANG_TEST_PACKET_EVENTS 1
#define wang_test_begin observed_test_begin
#define wang_task_drain observed_task_drain
#include "../../src/runtime.c"
#undef wang_test_begin
#undef wang_task_drain

extern fs_i64 probe_real_ownership(fs_i64, fs_i64, fs_i64);
static char mode;
static int events[FS_PACKET_RETIRED + 1];
static int bad, made, retained, dropped, first_drop;
static fs_i64 weak[2];
static fs_size_t first_address;
static fs_i64 first_value;
typedef struct { FsTaskRec *task; int stage; } Seen;
static Seen seen[2];

void wang_test_begin(void) {
    char arg[2];
    if (mode || GetEnvironmentVariableA("WANG_PACKET_TEST_MODE", arg, 2) != 1) ExitProcess(92);
    mode = arg[0];
    observed_test_begin();
}

/* Only the deliberately overlapping scalar workers run concurrently.
 * All Arc sources join before creating another owner. */
fs_i64 wang_ownership(fs_i64 op, fs_i64 a, fs_i64 b) {
    if (op == 222 && (!a || !probe_real_ownership(226, a, 0))) {
        bad = 1;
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

static void step(FsTaskRec *task, int before, int after) {
    for (int i = 0; i < 2; ++i) {
        if (!seen[i].task && !before) seen[i].task = task;
        if (seen[i].task == task) {
            if (!task || seen[i].stage != before) bad = 1;
            seen[i].stage = after;
            return;
        }
    }
    bad = 1;
}

static int fs_packet_event(int site, FsTaskRec *task, FsTaskPacketV1 *p) {
    int gate = site == FS_PACKET_ADMIT || site == FS_PACKET_INSTALL ||
        site == FS_PACKET_PUBLISH || site == FS_PACKET_DISPATCHED || site == FS_PACKET_RETIRED;
    int admitted = mode != 'R';
    int failed = mode == 'R' || mode == 'T';
    int cancel = mode == 'K';
    int single_arc = mode != 'D' && mode != 'Z' && mode != 'M';
    int reject = 0;
    if (site == FS_PACKET_FREED && single_arc) {
        if (dropped != 2 || probe_real_ownership(226, weak[0], 0) != 1 ||
            probe_real_ownership(226, weak[1], 0) != 0) bad = 1;
    }
    if (!gate) fs_heap_enter();
    int count = ++events[site];
    if (count > ((mode == 'D' || mode == 'M') ? 2 : 1)) bad = 1;
    switch (site) {
    case FS_PACKET_ALLOCATE:
        if (single_arc && (made != 2 || retained != 1 || dropped)) bad = 1;
        reject = mode == 'C';
        break;
    case FS_PACKET_CREATED:
        if (events[FS_PACKET_ALLOCATE] < count || !p || !p->entry ||
            p->count != (mode == 'D' ? 1 : mode == 'Z' ? 0 : mode == 'M' ? 2 : 4)) bad = 1;
        if (single_arc && (p->slots[0] != weak[0] || p->slots[1] != weak[1])) bad = 1;
        break;
    case FS_PACKET_RECEIPT:
        if (events[FS_PACKET_CREATED] < count) bad = 1;
        reject = mode == 'N';
        break;
    case FS_PACKET_ADMIT:
        if (events[FS_PACKET_RECEIPT] < count || !task || task->ctx != p || task->thread ||
            task->done || task->parent || task->children || task->detached || task->tok ||
            task->body_failed || task->body_finished) bad = 1;
        step(task, 0, 1);
        reject = !admitted;
        break;
    case FS_PACKET_INSTALL:
        if (!task->thread || task->ctx != p || !fs_pending_workers) bad = 1;
        step(task, 1, 2);
        reject = mode == 'T';
        break;
    case FS_PACKET_CALL:
    case FS_PACKET_SKIP:
        if ((site == FS_PACKET_SKIP) != (failed || mode == 'N')) bad = 1;
        if (mode == 'N') {
            if (task) bad = 1;
        } else {
            step(task, admitted ? 2 : 1, 3);
        }
        if (mode == 'D') {
            if (count == 1) {
                first_address = (fs_size_t)p;
                first_value = p->slots[0];
            } else if (first_address == (fs_size_t)p || first_value == p->slots[0] ||
                       first_value + p->slots[0] != 46) bad = 1;
        }
        break;
    case FS_PACKET_FREED:
        if (mode != 'N') {
            if (task->ctx || task->done) bad = 1;
            step(task, 3, 4);
        }
        break;
    case FS_PACKET_PUBLISH:
        if (task->ctx || task->thread || task->done || task->body_finished ||
            task->body_failed != failed || (single_arc && fs_pending_workers != admitted)) bad = 1;
        step(task, 4, 5);
        break;
    case FS_PACKET_DISPATCHED:
        if (!task->done || task->terminal_failed != failed || task->terminal_cancelled != cancel ||
            (single_arc && fs_pending_workers != admitted)) bad = 1;
        step(task, 5, 6);
        break;
    case FS_PACKET_RETIRED:
        if (single_arc && fs_pending_workers) bad = 1;
        step(task, 6, 7);
        break;
    }
    if (!gate) fs_heap_leave();
    if (site == FS_PACKET_CALL && cancel && !wang_task_cancel((fs_i64)(fs_size_t)task)) bad = 1;
    if (site == FS_PACKET_CALL && mode == 'D') {
        /* Hold the first packet until a distinct worker has both its own
         * live packet and its own pending ticket. No gate held while waiting. */
        fs_u64 limit = GetTickCount64() + 4000;
        for (;;) {
            fs_heap_enter();
            int both = events[FS_PACKET_CALL] == 2;
            fs_heap_leave();
            if (both) break;
            if (GetTickCount64() >= limit) ExitProcess(94);
            Sleep(1);
        }
    }
    return reject;
}

void wang_task_drain(void) {
    observed_task_drain();
    int prefix = mode == 'I' || mode == 'P';
    int cells = mode == 'D' || mode == 'Z' ? 0 : mode == 'M' || mode == 'P' ? 1 : 2;
    int refs = mode == 'I' || !cells ? 0 : mode == 'M' ? 4 : 1;
    int wanted = mode == 'M' || mode == 'D' ? 2 : 1;
    int packets = prefix || mode == 'C' ? 0 : wanted;
    int receipts = mode == 'N' ? 0 : packets;
    int workers = mode == 'R' ? 0 : receipts;
    int skip = mode == 'R' || mode == 'N' || mode == 'T';
    int ok = !bad && !fs_pending_workers && made == cells && retained == refs &&
        dropped == cells + refs && (!(prefix || mode == 'C') || first_drop == cells) &&
        events[FS_PACKET_ALLOCATE] == (prefix ? 0 : wanted) &&
        events[FS_PACKET_CREATED] == packets && events[FS_PACKET_RECEIPT] == packets &&
        events[FS_PACKET_ADMIT] == receipts && events[FS_PACKET_INSTALL] == workers &&
        events[FS_PACKET_CALL] == packets - skip && events[FS_PACKET_SKIP] == skip &&
        events[FS_PACKET_FREED] == packets && events[FS_PACKET_PUBLISH] == receipts &&
        events[FS_PACKET_DISPATCHED] == receipts && events[FS_PACKET_RETIRED] == receipts;
    for (int i = 0; i < receipts; ++i) {
        FsTaskRec *cursor = fs_task_registry;
        while (cursor && cursor != seen[i].task) cursor = cursor->registry_next;
        if (!cursor || seen[i].stage != 7) ok = 0;
    }
    for (int i = 0; i < made; ++i) {
        if (!weak[i] || probe_real_ownership(226, weak[i], 0)) ok = 0;
        probe_real_ownership(224, weak[i], 0);
    }
    if (!ok) ExitProcess(93);
    static const char proof[] = "packet proof ok\n";
    fs_write_to(FS_STD_ERROR, proof, sizeof(proof) - 1);
}
