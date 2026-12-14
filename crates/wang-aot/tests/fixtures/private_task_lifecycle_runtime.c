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

static int scope_probe;

static void snapshot_scope(const char *checkpoint) {
    fs_u64 live = 0, terminal = 0;
    fs_heap_enter();
    for (const FsTaskRec *task = fs_task_registry; task != 0; task = task->registry_next) {
        if (task->parent == 0) continue;
        if (task->done) ++terminal;
        else ++live;
    }
    fs_heap_leave();
    char buf[128];
    fs_size_t n = 0;
    append_text(buf, &n, "task-scope/1 ");
    append_text(buf, &n, checkpoint);
    append_text(buf, &n, " live=");
    fs_format_u64(buf, &n, sizeof(buf), live);
    append_text(buf, &n, " terminal=");
    fs_format_u64(buf, &n, sizeof(buf), terminal);
    buf[n++] = '\n';
    fs_write_to(FS_STD_ERROR, buf, n);
}

static int matches_text(const WangStr *text, const char *marker) {
    if (text == 0 || text->len != wang_strlen(marker)) return 0;
    for (fs_size_t i = 0; i < text->len; ++i) {
        if (text->data[i] != marker[i]) return 0;
    }
    return 1;
}

void wang_println_str(const WangStr *text) {
    wang_probe_original_println_str(text);
    if (matches_text(text, "task-lifecycle-held")) {
        snapshot_tasks("held");
    } else if (matches_text(text, "task-scope-held")) {
        scope_probe = 1;
        snapshot_scope("held");
    } else if (matches_text(text, "task-scope-leaf-finished")) {
        snapshot_scope("leaf-finished");
    }
}

fs_i32 wang_probe_task_main(fs_i32 argc, char **argv) {
    fs_i32 code = main(argc, argv);
    if (scope_probe) snapshot_scope("drained");
    else snapshot_tasks("drained");
    return code;
}