/* Independent bounded C host for the private root-reaper variant. This tests
 * actual thread custody, not generated capture typing. Do not link stock FS
 * alongside this translation unit. It is not a Wang/API entry point. */
#define WANG_FREESTANDING 1
#define WANG_PRIVATE_ORDINARY_OWNED_PROBE 1
#define WANG_PRIVATE_ORDINARY_OWNED_ROOT_REAP 1
#include "../../src/runtime.c"

static int fixture_seen, fixture_mode_ok, fixture_context_ok;

static void reaper_fixture_entry(fs_ptr context, fs_i64 mode) {
    const fs_i64 *words = (const fs_i64 *)context;
    fs_heap_enter();
    ++fixture_seen;
    fixture_mode_ok = (mode == 0 || mode == 1) ? (int)mode + 1 : 0;
    fixture_context_ok = words[0] == 1 && words[1] == -5000000003ll &&
        words[2] == 0 && words[3] == 0 && words[4] == 0;
    fs_heap_leave();
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc;
    (void)argv;
    char gate[3];
    if (GetEnvironmentVariableA("WANG_PRIVATE_ORDINARY_REAP_CASE", gate, sizeof(gate)) != 1 ||
        (gate[0] != 'n' && gate[0] != 'd') || !fs_owned_reap_root_begin()) return 2;
    int decline = gate[0] == 'd';
    fs_i64 *ctx = (fs_i64 *)wang_rt_alloc(5 * sizeof(fs_i64));
    if (!ctx) return 3;
    ctx[0] = 1;
    ctx[1] = -5000000003ll;
    ctx[2] = ctx[3] = ctx[4] = 0;
    fs_i64 handle = fs_ordinary_owned_start(reaper_fixture_entry, ctx,
        decline ? FS_OWNED_REFUSE_BEFORE_THREAD : FS_OWNED_NORMAL);

    /* Deliberately no unbounded graph Join/drain. Unknown worker state must
     * return a distinct failure instead of pretending the process reaped it. */
    FsOwnedReapResult result = fs_owned_reap_once(3000);
    fs_heap_enter();
    int ok = fixture_seen == 1 && fixture_mode_ok == decline + 1 && fixture_context_ok &&
        fs_owned_reap.first_hold == FS_OR_HOLD_NONE && fs_owned_reap.key.producer != 0 &&
        fs_pending_workers == 0 && !fs_owned_reap.key.handle;
    if (decline) {
        ok = ok && result == FS_OR_REAP_DECLINED && !handle && !fs_task_registry &&
            fs_owned_reap.no_thread && !fs_owned_reap.key.task &&
            !fs_owned_reap.key.worker_tid && !fs_owned_reap.key.worker_generation &&
            !fs_owned_reap.logical && !fs_owned_reap.wait_claimed &&
            !fs_owned_reap.signaled && !fs_owned_reap.close_claimed && !fs_owned_reap.closed;
    } else {
        FsTaskRec *task = fs_owned_reap.key.task;
        ok = ok && result == FS_OR_REAP_OK && task && (fs_i64)(fs_size_t)task == handle &&
            task == fs_task_registry && task->worker_id == fs_owned_reap.key.worker_generation &&
            fs_owned_reap.key.worker_tid != 0 && !fs_owned_reap.no_thread &&
            task->done && !task->terminal_failed && !task->terminal_cancelled &&
            fs_owned_reap.logical && fs_owned_reap.wait_claimed && fs_owned_reap.signaled &&
            fs_owned_reap.close_claimed && fs_owned_reap.closed;
    }
    FsOwnedHoldReason held = fs_owned_reap.first_hold;
    fs_heap_leave();
    if (!ok) {
        const char *diagnostic;
        switch (held) {
        case FS_OR_HOLD_IDENTITY: diagnostic = "ordinary-root-reap/1 held identity\n"; break;
        case FS_OR_HOLD_TLS: diagnostic = "ordinary-root-reap/1 held tls\n"; break;
        case FS_OR_HOLD_GRAPH: diagnostic = "ordinary-root-reap/1 held graph\n"; break;
        case FS_OR_HOLD_TIMEOUT: diagnostic = "ordinary-root-reap/1 held timeout\n"; break;
        case FS_OR_HOLD_WAIT: diagnostic = "ordinary-root-reap/1 held wait\n"; break;
        case FS_OR_HOLD_CLOSE: diagnostic = "ordinary-root-reap/1 held close\n"; break;
        default: diagnostic = "ordinary-root-reap/1 unsettled-no-proof\n"; break;
        }
        fs_write_to(FS_STD_ERROR, diagnostic, wang_strlen(diagnostic));
        return 4;
    }
    const char *receipt = decline
        ? "ordinary-root-reap/1 declined producer=1 worker=0 logical=0 signaled=0 closed=0\n"
        : "ordinary-root-reap/1 accepted producer=1 worker=1 logical=1 signaled=1 closed=1\n";
    fs_write_to(FS_STD_ERROR, receipt, wang_strlen(receipt));
    return 0;
}
