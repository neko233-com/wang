/* Run this self-linked Win64 FS fixture once per stdin selector.
 * The harness should assert stdout 404 for a passing branch and real exit.
 * 'm','x','f','c','t','w' exercise min, max, failure, cancel, timeout, width;
 * 'p' observes a terminal committed before the zero budget;
 * 's' deliberately skips observe (expect E_TYPED_TASK_STATE + exit 1).
 */
#define WANG_FREESTANDING 1
/* Use /ENTRY:wang_typed_mainCRTStartup with link.exe, or select that same
 * symbol explicitly in a custom PE linker. Ordinary startup must refuse. */
#if defined(_MSC_VER)
#pragma comment(linker, "/entry:wang_typed_mainCRTStartup")
#endif
#include "../../src/runtime.c"

extern fs_bool ReadFile(fs_handle file, fs_ptr buffer, fs_dword size,
    fs_dword *read, fs_ptr overlapped);

static unsigned char mode;
static fs_dword body_tid;
static unsigned body_count;
static fs_u64 worker_observation;

static fs_i64 leaf(fs_i64 capture) {
    body_tid = GetCurrentThreadId();
    ++body_count;
    worker_observation = wang_task_i32_observe(FS_I32_TICKET);
    if (mode == 'f') {
        if (!wang_task_record_panic("private fixture", 15)) return 2147483648LL;
        return 0; /* fallible stub's placeholder must never mean success */
    }
    if (mode == 'c') {
        fs_heap_enter();
        fs_typed_i32.task.requested = 1; /* private cancellation injection */
        fs_heap_leave();
    }
    if (mode == 't') {
        fs_u64 start = GetTickCount64();
        while (!wang_cancel_check() && GetTickCount64() - start < 2000u) Sleep(1);
    }
    if (mode == 'w') return 2147483648LL;
    return capture;
}

#define REQUIRE(check) do { if (!(check)) return __LINE__; } while (0)
int main(int argc, char **argv) {
    (void)argc; (void)argv;
    fs_dword size = 0;
    REQUIRE(ReadFile(GetStdHandle((fs_dword)0xfffffff6u), &mode, 1, &size, 0) && size == 1);
    REQUIRE(wang_task_i32_submit((fs_u64)(fs_size_t)leaf, 7) == 0);
    REQUIRE(wang_task_i32_root_enter() == 1 && wang_task_i32_root_enter() == 0);
    fs_i32 capture = mode == 'm' ? (-2147483647 - 1) : 2147483647;
    fs_u64 ticket = wang_task_i32_submit((fs_u64)(fs_size_t)leaf, capture);
    REQUIRE(ticket != 0);
    if (mode == 's') return 0;
    REQUIRE(wang_task_i32_submit((fs_u64)(fs_size_t)leaf, 7) == 0);
    REQUIRE(wang_task_i32_observe(ticket + 1) == fs_i32_packet(FS_I32_STATE, 0));
    if (mode == 'p') REQUIRE(WaitForSingleObject(fs_typed_i32.worker, 2000) == 0);
    fs_u64 packet = mode == 't' ? fs_i32_observe(ticket, 1, 2000)
        : mode == 'p' ? fs_i32_observe(ticket, 0, 2000) : wang_task_i32_observe(ticket);
    unsigned expected = mode == 'f' ? FS_I32_FAILED : mode == 'c' ? FS_I32_CANCELLED
        : mode == 't' ? FS_I32_TIMEOUT : mode == 'w' ? FS_I32_STATE : FS_I32_COMPLETED;
    REQUIRE(packet == fs_i32_packet(expected, capture));
    REQUIRE(fs_typed_i32.phase == FS_I32_RETIRED && !fs_typed_i32.worker);
    REQUIRE(!fs_pending_workers && !fs_ordinary_debt && !fs_task_registry);
    if (mode != 't') {
        REQUIRE(body_count == 1 && body_tid && body_tid != GetCurrentThreadId());
        REQUIRE(worker_observation == fs_i32_packet(FS_I32_OWNER, 0));
    }
    REQUIRE(wang_task_i32_observe(ticket) == fs_i32_packet(FS_I32_STATE, 0));
    wang_println_int(404);
    return 0;
}
