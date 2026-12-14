/* Isolated Win64 v1 mechanism probe. Real scheduler/threads/terminal gate.
 * No stat overrides, fabricated deliveries, public handles to the two leaves,
 * generated-PE claims or private COFF assets. Bound the process externally. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_SERIAL_I32_V1 1
#define __ImageBase wang_serial_lease_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) ExitProcess(1000u + __LINE__); } while (0)
enum { FULL, SPARSE, WRONG_CARRY, WRONG_BOOL, WRONG_I32, WRONG_HOLE,
       NO_ACK, CANCEL_BEFORE, CANCEL_AFTER };
static int scenario, calls;
static fs_i64 token1;
static fs_handle arrived, proceed;
static const fs_i64 sequence[] = { 0, -1, 1, -2, 2 };

#define LIVE 1023
#define KEEP 513 /* retain only 0 and 9 */
#define SHAPE(bits, bools) ((1ll << 20) | ((bools) << 10) | (bits))
#define IDS (71ll << 32) /* zero is a valid first await ID */

static void pause_worker(void) {
    REQUIRE(SetEvent(arrived));
    REQUIRE(WaitForSingleObject(proceed, 2000) == 0);
}

static int sparse(void) {
    return scenario == SPARSE || scenario == WRONG_HOLE;
}

static fs_i64 invoke(fs_i64 raw, fs_i64 pc, fs_i64 operation, fs_i64 token, fs_i64 staged) {
    fs_i64 id = pc == 2 || pc == -2 ? 71 : 0;
    REQUIRE(operation == FS_SERIAL_INVOKE && token);
    REQUIRE(!wang_serial_enter_v1(raw, pc, 2, token, staged, id));
    if (pc == 2) {
        REQUIRE(token1 && token != token1);
        REQUIRE(!wang_serial_enter_v1(raw, pc, operation, token1, staged, id));
        REQUIRE(!wang_serial_enter_v1(raw, pc, operation, token, staged, 0));
    }
    REQUIRE(wang_serial_enter_v1(raw, pc, operation, token, staged, id) == 1);
    REQUIRE(!wang_serial_enter_v1(raw, pc, operation, token, staged, id));
    const fs_i64 *r = (const fs_i64 *)(fs_size_t)raw;
    fs_i64 *draft = (fs_i64 *)(fs_size_t)staged;
    REQUIRE(calls < 5 && pc == sequence[calls]);
    ++calls;
    for (int i = 0; i < 13; ++i) REQUIRE(!draft[i]);
    REQUIRE(!r[17]);
    if (pc == 0) {
        REQUIRE(!r[16] && r[0] == -9);
        for (int i = 0; i < 10; ++i) draft[i] = i == 1 ? 1 : i + 10;
        draft[0] = -2147483648ll;
        draft[9] = 2147483647ll;
        draft[10] = r[0];
        draft[11] = LIVE;
        draft[12] = 2;
        return FS_SERIAL_FIRST;
    }
    if (pc < 0) {
        REQUIRE(!r[16] && r[0] == (pc == -1 ? -9 : 5));
        if (pc == -2 && scenario == CANCEL_AFTER) pause_worker();
        draft[10] = r[0] + 1;
        return FS_SERIAL_VALUE;
    }
    REQUIRE(r[4] == -2147483648ll && r[13] == 2147483647ll);
    REQUIRE(r[14] == (pc == 1 ? -8 : 6) && r[15] == FS_CHILD_READY);
    REQUIRE(!wang_serial_consume_v1(raw, pc, token, id, r[15], r[14] + 1));
    if (pc == 2) REQUIRE(!wang_serial_consume_v1(raw, pc, token1, id, r[15], r[14]));
    if (scenario != NO_ACK) {
        REQUIRE(wang_serial_consume_v1(raw, pc, token, id, r[15], r[14]));
        REQUIRE(!wang_serial_consume_v1(raw, pc, token, id, r[15], r[14]));
    }
    fs_heap_enter();
    FsSerial *s = fs_cur_task()->serial;
    REQUIRE(s->producer && s->producer->i32_pins == 1 && s->producer->done);
    REQUIRE(s->frame->observed_i32 == s->producer && s->frame->slots[14] == r[14]);
    fs_heap_leave();
    if (pc == 2) {
        REQUIRE(r[16] == (sparse() ? KEEP : LIVE));
        for (int i = 1; i <= 8; ++i) REQUIRE(r[4+i] == (sparse() ? 0 : i == 2 ? 1 : -i));
        return 0;
    }
    token1 = token;
    REQUIRE(r[16] == LIVE && r[5] == 1 && r[6] == 12);
    draft[10] = r[14] + r[6] + r[5]; /* all old inputs read before commit */
    draft[0] = r[4];
    draft[9] = r[13];
    if (!sparse()) {
        for (int i = 1; i <= 8; ++i) draft[i] = i == 2 ? 1 : -i;
    }
    draft[11] = sparse() ? KEEP : LIVE;
    draft[12] = sparse() ? 0 : 4;
    if (scenario == WRONG_CARRY) ++draft[0];
    if (scenario == WRONG_BOOL) draft[2] = 2;
    if (scenario == WRONG_I32) draft[1] = 2147483648ll;
    if (scenario == WRONG_HOLE) draft[1] = 1;
    if (scenario == CANCEL_BEFORE) pause_worker();
    return FS_SERIAL_NEXT;
}

static void run_case(int selected) {
    scenario = selected;
    calls = 0;
    token1 = 0;
    int cancel = selected == CANCEL_BEFORE || selected == CANCEL_AFTER;
    if (cancel) {
        arrived = CreateEventA(0, 1, 0, 0);
        proceed = CreateEventA(0, 1, 0, 0);
        REQUIRE(arrived && proceed);
    }
    fs_u64 before = fs_stat_alloc_n - fs_stat_free_n;
    FsTaskRec *previous = fs_task_registry;
    fs_i64 h = wang_task_start_serial_i32_v1((fs_i64)(fs_size_t)invoke,
        SHAPE(LIVE, 2), sparse() ? SHAPE(KEEP, 0) : SHAPE(LIVE, 4),
        KEEP, LIVE - KEEP, sparse() ? 0 : LIVE - KEEP, -9, 0, IDS);
    REQUIRE(h);
    FsTaskRec *parent = (FsTaskRec *)(fs_size_t)h;
    if (cancel) {
        REQUIRE(WaitForSingleObject(arrived, 2000) == 0);
        fs_heap_enter();
        FsSerial *s = parent->serial;
        REQUIRE(s && !parent->requested && !parent->done);
        if (selected == CANCEL_BEFORE) {
            REQUIRE(s->epoch == 1 && s->lease->consumed && !parent->children &&
                    s->frame->slots[5] == 1 && s->frame->slots[6] == 12 &&
                    s->producer->done && s->producer->i32_pins == 1);
        } else {
            REQUIRE(s->epoch == 2 && s->producer->i32_pins == 2 && parent->children == 1 &&
                    fs_dormant_resumes == s->frame && s->producer->waiters == s->frame);
        }
        fs_heap_leave();
        REQUIRE(wang_task_cancel(h) == 1);
        fs_heap_enter();
        REQUIRE(parent->requested && !parent->done && !fs_dormant_resumes);
        if (selected == CANCEL_AFTER) REQUIRE(parent->body_finished && !parent->serial && parent->children == 1);
        else REQUIRE(parent->serial && parent->serial->producer->i32_pins == 1);
        fs_heap_leave();
        REQUIRE(SetEvent(proceed));
    }
    int ok = selected == FULL || selected == SPARSE;
    REQUIRE(wang_task_join(h) == ok);
    wang_task_drain();
    REQUIRE(wang_task_cancelled(h) == cancel && wang_task_failed(h) == (!ok && !cancel));
    REQUIRE(calls == (ok ? 5 : selected == CANCEL_AFTER ? 4 : 3));
    REQUIRE(fs_task_registry == parent && parent->registry_next == previous &&
            !parent->thread && !parent->children && !parent->serial && parent->done);
    REQUIRE(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    REQUIRE(fs_stat_alloc_n - fs_stat_free_n == before + 1); /* retained checked root handle */
    if (cancel) { REQUIRE(CloseHandle(arrived)); REQUIRE(CloseHandle(proceed)); }
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    fs_i64 start = (fs_i64)(fs_size_t)invoke;
    fs_i64 a = SHAPE(LIVE, 2), b = SHAPE(LIVE, 4);
    REQUIRE(!wang_task_start_serial_i32_v1(start, a, b, KEEP, 510, 510, 0, 0, 0));
    REQUIRE(!wang_task_start_serial_i32_v1(start, a, b, KEEP, 510, 510, 2147483648ll, 0, IDS));
    REQUIRE(!wang_task_start_serial_i32_v1(start, a, b, LIVE, 0, 0, 0, 0, IDS));
    REQUIRE(!wang_task_start_serial_i32_v1(start, a, b, KEEP, 510, 509, 0, 0, IDS));
    REQUIRE(!wang_task_start_serial_i32_v1(start, a, b | (1ll << 22), KEEP, 510, 510, 0, 0, IDS));
    REQUIRE(!fs_task_registry && !fs_pending_workers && !calls);
    for (int i = FULL; i <= CANCEL_AFTER; ++i) run_case(i);
    fs_write("s3-lease-ok\n", sizeof("s3-lease-ok\n") - 1);
    return 0;
}
