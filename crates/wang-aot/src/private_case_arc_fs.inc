/* Test-only Win64 ordinary capture envelope, shared with the generated
 * private thunk. C supplies only the disposition, never a destructor mask. */
typedef struct {
    fs_i64 count, args[4], run;
} FsCasePacketV1;
/* Serial root only. Each private constructor must be followed immediately
 * by its own consuming spawn. No registry scan, token or slot inspection. */
static FsCasePacketV1 *fs_arc_staged;
enum {
    ARC_ALLOC, ARC_PACKET, ARC_RECEIPT, ARC_ADMIT, ARC_INSTALL,
    ARC_RUN, ARC_SKIP, ARC_FREED, ARC_PUBLISH, ARC_RETIRED
};
/* The private adapter observes transitions / provides bounded rejections.
 * ADMIT, INSTALL, PUBLISH and RETIRED run under the gate: no disposal there. */
static int fs_arc_probe(int site, FsTaskRec *task);
static void fs_dispatch_resumes(FsResume *ready);

fs_ptr wang_probe_case_ctx_v1(fs_i64 n, fs_i64 a, fs_i64 b, fs_i64 c, fs_i64 d) {
    if (!fs_probe_root() || fs_cur_task() || fs_arc_staged || n < 1 || n > 4 ||
        fs_arc_probe(ARC_ALLOC, 0)) return 0;
    FsCasePacketV1 *packet = (FsCasePacketV1 *)wang_rt_alloc(sizeof(*packet));
    if (!packet) return 0;
    packet->count = n;
    packet->args[0] = a;
    packet->args[1] = b;
    packet->args[2] = c;
    packet->args[3] = d;
    packet->run = 0;
    fs_arc_staged = packet;
    fs_arc_probe(ARC_PACKET, 0);
    return packet;
}

fs_i64 wang_probe_case_run_v1(fs_ptr ctx) {
    return ((FsCasePacketV1 *)ctx)->run;
}

/* Caller staging has been transferred even when no receipt is available.
 * The compiler-generated entry has exactly one typed capture-release block.
 * No heap gate here: the final release can itself return a heap block. */
static void fs_arc_consume(fs_task_entry entry, fs_ptr ctx, int run) {
    ((FsCasePacketV1 *)ctx)->run = run != 0;
    fs_arc_probe(run ? ARC_RUN : ARC_SKIP, 0);
    entry(ctx);
    wang_rt_free(ctx);
    fs_arc_probe(ARC_FREED, 0);
}

/* A real initialized but not admitted receipt. A provisional reservation
 * spans destruction, publication and any notifications. Never increment
 * worker pending, attach to a parent, or run the body on this edge. */
static fs_i64 fs_arc_denied(FsTaskRec *t) {
    FsResume *ready = 0;
    fs_u64 epoch = t->case_epoch;
    fs_arc_consume(t->entry, t->ctx, 0);
    t->ctx = 0;
    fs_heap_enter();
    t->body_failed = 1;
    t->registry_next = fs_task_registry;
    fs_task_registry = t;
    fs_arc_probe(ARC_PUBLISH, t);
    fs_task_finish(t, &ready);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    if (epoch) {
        fs_heap_enter();
        fs_probe_return_locked(t, epoch, 1);
        fs_arc_probe(ARC_RETIRED, t);
        fs_heap_leave();
    }
    return (fs_i64)(fs_size_t)t;
}
