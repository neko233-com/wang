/* Private Win64 handoff, enabled only in a separately built matching object.
 * Prefix is the unchanged count + four i64 slots. The compiler binds the
 * capture destructor by passing a typed (packet, run) entry for this call.
 * Never inspect the words to infer Arc ownership or recover a task domain. */
enum { FS_TASK_PACKET_V1 = 4 };
typedef void (*FsPacketEntryV1)(fs_ptr, fs_i32);
typedef struct {
    fs_i64 count;
    fs_i64 slots[4];
    FsPacketEntryV1 entry;
} FsTaskPacketV1;
typedef char FsPacketLayoutV1[sizeof(FsTaskPacketV1) == 48 ? 1 : -1];

static fs_i64 fs_task_start(fs_i64, fs_ptr, fs_i32, fs_i64, int);
static void fs_dispatch_resumes(FsResume *ready);

/* Test objects may reject one allocation/admission or observe accounting.
 * Nothing in the production image defines or exports these probes. */
enum {
    FS_PACKET_ALLOCATE, FS_PACKET_CREATED, FS_PACKET_RECEIPT, FS_PACKET_ADMIT,
    FS_PACKET_INSTALL, FS_PACKET_CALL, FS_PACKET_SKIP, FS_PACKET_FREED,
    FS_PACKET_PUBLISH, FS_PACKET_DISPATCHED, FS_PACKET_RETIRED
};
#if defined(WANG_TEST_PACKET_EVENTS)
static int fs_packet_event(int site, FsTaskRec *task, FsTaskPacketV1 *packet);
#else
static int fs_packet_event(int site, FsTaskRec *task, FsTaskPacketV1 *packet) {
    (void)site; (void)task; (void)packet;
    return 0;
}
#endif

fs_ptr wang_task_packet_new_v1(fs_i64 n, fs_i64 a, fs_i64 b, fs_i64 c, fs_i64 d, fs_i64 entry) {
    if (n < 0 || n > 4 || !entry || fs_packet_event(FS_PACKET_ALLOCATE, 0, 0)) return 0;
    FsTaskPacketV1 *p = (FsTaskPacketV1 *)wang_rt_alloc(sizeof(*p));
    if (!p) return 0;
    p->count = n;
    p->slots[0] = a;
    p->slots[1] = b;
    p->slots[2] = c;
    p->slots[3] = d;
    p->entry = (FsPacketEntryV1)(fs_size_t)entry;
    fs_packet_event(FS_PACKET_CREATED, 0, p);
    return p;
}

/* The handoff consumes even when the task receipt cannot be allocated.
 * No caller-side rollback after this point. */
fs_i64 wang_task_consume_v1(fs_ptr packet) {
    if (!packet) return 0;
    return fs_task_start(0, packet, 0, 0, FS_TASK_PACKET_V1);
}

static void fs_packet_dispose(FsTaskRec *t, FsTaskPacketV1 *p, fs_i32 run) {
    fs_packet_event(run ? FS_PACKET_CALL : FS_PACKET_SKIP, t, p);
    p->entry(p, run);
    wang_rt_free(p);
    if (t) t->ctx = 0;
    fs_packet_event(FS_PACKET_FREED, t, 0);
}

#if defined(WANG_FS_CASE_LINKED_V2)
/* One consumer for every certified V2 site, same packet and typed thunk.
 * Missing or unexpected token and crossing the root/worker boundary all
 * consume their argument without invoking the worker. */
fs_i64 wang_case_consume_v2(fs_ptr packet, fs_i64 edge, fs_i64 token) {
    if (!packet) return 0;
    if (edge < 0 || edge > 2 || ((edge == 1) != (token != 0)) ||
        ((edge == 2) != (fs_cur_task() != 0))) {
        fs_packet_dispose(0, (FsTaskPacketV1 *)packet, 0);
        return 0;
    }
    int mode = FS_TASK_PACKET_V1 | (edge == 2 ? FS_TASK_LINKED : 0);
    return fs_task_start(0, packet, 0, token, mode);
}
#endif

/* Pending counts only physical workers here, never descendant tickets. */
static void fs_packet_publish(FsTaskRec *t, int admitted, int failed) {
    FsResume *ready = 0;
    fs_heap_enter();
    if (admitted) {
        CloseHandle(t->thread);
        t->thread = 0;
    } else {
        t->registry_next = fs_task_registry;
        fs_task_registry = t;
    }
    if (failed) t->body_failed = 1;
    fs_packet_event(FS_PACKET_PUBLISH, t, 0);
#if defined(WANG_FS_CASE_LINKED_V2)
    FsCaseBatch batch = { 0, 0, 0 };
    fs_task_finish_batch(t, &ready, &batch);
#else
    fs_task_finish(t, &ready);
#endif
    fs_heap_leave();
    fs_dispatch_resumes(ready);
#if defined(WANG_TEST_LINKED_CASE_EVENTS)
    fs_case_notifying(t, &batch);
#endif
    fs_heap_enter();
    fs_packet_event(FS_PACKET_DISPATCHED, t, 0);
    if (admitted) --fs_pending_workers;
    fs_packet_event(FS_PACKET_RETIRED, t, 0);
#if defined(WANG_FS_CASE_LINKED_V2)
    fs_case_complete_locked(&batch, t);
#elif defined(WANG_FS_CASE_V1)
    fs_case_retire_locked(t);
#endif
    fs_heap_leave();
}

static fs_i64 fs_packet_denied(FsTaskRec *t) {
    fs_packet_dispose(t, (FsTaskPacketV1 *)t->ctx, 0);
    fs_packet_publish(t, 0, 1);
    return (fs_i64)(fs_size_t)t;
}

static fs_dword fs_packet_tramp(fs_ptr raw) {
    FsTaskRec *t = (FsTaskRec *)raw;
    /* CreateThread can enter before fs_task_start has recorded the worker.
     * Cross the same gate before TLS, user code or cleanup-only dispatch. */
    fs_heap_enter();
    fs_dword slot = fs_task_tls;
    int allow = !fs_packet_event(FS_PACKET_INSTALL, t, (FsTaskPacketV1 *)t->ctx);
    fs_heap_leave();
    int installed = allow && slot != 0xFFFFFFFFu && TlsSetValue(slot, raw);
    fs_packet_dispose(t, (FsTaskPacketV1 *)t->ctx, installed);
    if (installed) TlsSetValue(slot, 0);
    fs_packet_publish(t, 1, !installed);
    return 0;
}
