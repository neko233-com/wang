/* Private observation adapter for the same Cranelift object as the default PE.
 * It provides no Wang API and deliberately does not perform an additional drain. */
#define WANG_FREESTANDING 1
#define main wang_probe_task_main
#define wang_println_str wang_probe_original_println_str
#include "../../src/runtime.c"
#undef wang_println_str
#undef main

extern fs_i32 main(fs_i32, char **);

static void append_text(char *buf, fs_size_t *n, const char *text) {
    while (*text != '\0') {
        buf[(*n)++] = *text++;
    }
}

static void snapshot_tasks(const char *checkpoint) {
    fs_u64 running = 0, terminal = 0;
    fs_heap_enter();
    fs_u64 pending = (fs_u64)fs_pending_workers;
    for (const FsTaskRec *task = fs_task_registry; task != 0; task = task->registry_next) {
        if (task->done) ++terminal;
        else ++running;
    }
    fs_heap_leave();

    char buf[160];
    fs_size_t n = 0;
    append_text(buf, &n, "task-lifecycle/1 ");
    append_text(buf, &n, checkpoint);
    append_text(buf, &n, " pending=");
    fs_format_u64(buf, &n, sizeof(buf), pending);
    append_text(buf, &n, " running=");
    fs_format_u64(buf, &n, sizeof(buf), running);
    append_text(buf, &n, " terminal=");
    fs_format_u64(buf, &n, sizeof(buf), terminal);
    buf[n++] = '\n';
    fs_write_to(FS_STD_ERROR, buf, n);
}

void wang_println_str(const WangStr *text) {
    wang_probe_original_println_str(text);
    static const char marker[] = "task-lifecycle-held";
    if (text == 0 || text->len != sizeof(marker) - 1) return;
    for (fs_size_t i = 0; i < sizeof(marker) - 1; ++i) {
        if (text->data[i] != marker[i]) return;
    }
    snapshot_tasks("held");
}

fs_i32 wang_probe_task_main(fs_i32 argc, char **argv) {
    fs_i32 code = main(argc, argv);
    snapshot_tasks("drained");
    return code;
}