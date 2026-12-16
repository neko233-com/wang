/* Included only by the dedicated typed-deadline object and exact C probes.
 * No public Wang ABI or source authority. Shared custody fields belong to G. */
enum FsTypedProbeStatus {
    FS_TYPED_PROBE_NONE, FS_TYPED_PROBE_COMPLETED, FS_TYPED_PROBE_CANCELLED,
    FS_TYPED_PROBE_FAILED, FS_TYPED_PROBE_INTEGRITY
};
typedef struct {
    int status;
    fs_i32 result;
    FsDeadlineReason reason;
} FsTypedProbePacket;

#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
/* These strong definitions must come from the separately checked authored
 * object. The private runtime never supplies either callback. */
extern fs_u64 FS_AUTHORED_ROLE(pc0)(fs_i32 capture);
extern fs_i32 FS_AUTHORED_ROLE(pc1)(fs_i32 capture);
#endif
static struct {
    FsTaskRec task;
    FsTaskRec *child;
    FsResume *frame;
    fs_dword root_tid;
    fs_i32 capture;
    fs_i32 staged;
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    int consumed, invalid, released;
    /* These are one-shot dispatch/ownership facts, not probe metrics. */
    unsigned starts, ready_claims, bodies;
    fs_u64 start_birth;
#else
    int gate_open, consumed, invalid, released;
    unsigned starts, ready_claims, bodies, legacy_calls;
    fs_u64 start_birth, ready_birth;
    fs_dword start_tid, ready_tid;
#endif
    FsTypedProbePacket terminal;
} fs_typed_probe;

#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
/* Called under G after the pure checked callback returns. Cancellation
 * cannot unlink an active frame, but it can defeat result staging. */
static int fs_typed_authored_still_owns(FsResume *frame, FsResumeWorker *owner,
    fs_u64 birth, fs_dword tid) {
    return !fs_typed_probe.invalid && fs_typed_probe.frame == frame &&
        frame->task == &fs_typed_probe.task && fs_cur_task() == frame->task &&
        frame->worker == owner && owner->birth == birth &&
        fs_resume_owns_frame_locked(owner, frame, tid);
}
#endif
static int fs_typed_probe_attach_locked(FsTaskRec *parent, FsTaskRec *child) {
    if (parent != &fs_typed_probe.task) return 0;
    if (!fs_typed_probe.frame || fs_typed_probe.child || fs_typed_probe.starts != 1 ||
        child->parent != parent || parent->children != 1) {
        fs_typed_probe.invalid = 1;
    } else {
        fs_typed_probe.child = child;
    }
    /* The private child is never attached to the public handle registry. */
    return 1;
}

static int fs_typed_probe_holds_timer_locked(void) {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    /* The shared reactor adapter never holds the production timer. */
    return 0;
#else
    return !fs_typed_probe.gate_open && fs_deadlines &&
        ((FsDeadline *)fs_deadlines)->task == fs_typed_probe.child;
#endif
}

static fs_i64 fs_typed_probe_legacy(fs_ptr slots, fs_i64 pc, fs_i64 result) {
    (void)slots;
    (void)pc;
    (void)result;
    fs_heap_enter();
#if !defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    ++fs_typed_probe.legacy_calls;
#endif
    fs_typed_probe.invalid = 1;
    fs_heap_leave();
    return -1;
}

static int fs_typed_probe_invoke(FsResume *frame, FsResumeDelivery delivery, fs_i64 *action) {
    fs_heap_enter();
    if (frame != fs_typed_probe.frame) {
        fs_heap_leave();
        return 0;
    }
    *action = -1;
    fs_dword tid = GetCurrentThreadId();
    if (fs_typed_probe.invalid || frame->task != &fs_typed_probe.task ||
        !frame->worker || !fs_resume_owns_frame_locked(frame->worker, frame, tid) ||
        fs_cur_task() != frame->task || frame->sites != 1 || frame->edges != 0 ||
        frame->targets != WANG_RESUME_PRODUCED_DEADLINE ||
        frame->slots[0] != (fs_i64)fs_typed_probe.capture) {
        fs_typed_probe.invalid = 1;
    } else if (frame->pc == 0 && delivery == FS_RESUME_START &&
               !fs_typed_probe.starts && !fs_typed_probe.child) {
        fs_typed_probe.starts = 1;
        fs_typed_probe.start_birth = frame->worker->birth;
#if !defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
        fs_typed_probe.start_tid = tid;
#endif
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
        if (fs_task_cancel_requested(frame->task)) {
            *action = 0;
        } else {
            FsResumeWorker *owner = frame->worker;
            fs_u64 birth = owner->birth;
            fs_i32 capture = fs_typed_probe.capture;
            fs_heap_leave();
            fs_u64 produced = FS_AUTHORED_ROLE(pc0)(capture);
            fs_heap_enter();
            if (!fs_typed_authored_still_owns(frame, owner, birth, tid) ||
                produced != (fs_u64)(fs_u32)capture + 1u) {
                fs_typed_probe.invalid = 1;
            } else {
                *action = (fs_i64)produced;
            }
        }
#else
        *action = (fs_i64)((fs_u64)(fs_u32)fs_typed_probe.capture + 1u);
#endif
    } else if (frame->pc == 1 && fs_typed_probe.starts == 1 &&
               !fs_typed_probe.ready_claims && fs_typed_probe.child &&
               fs_resume_target(frame) == fs_typed_probe.child &&
               fs_typed_probe.child->done &&
               delivery == fs_resume_terminal(fs_typed_probe.child) &&
               frame->worker->birth != fs_typed_probe.start_birth) {
        fs_typed_probe.ready_claims = 1;
#if !defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
        fs_typed_probe.ready_birth = frame->worker->birth;
        fs_typed_probe.ready_tid = tid;
#endif
        *action = 0;
        if (delivery == FS_RESUME_COMPLETED && !fs_task_cancel_requested(frame->task)) {
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
            fs_i32 capture = fs_typed_probe.capture;
            /* Even a contradictory child outcome must never run PC1. */
            if (capture < 0 || capture > FS_DEADLINE_MAX_DELAY) {
                fs_typed_probe.invalid = 1;
            } else {
                FsResumeWorker *owner = frame->worker;
                fs_u64 birth = owner->birth;
                fs_heap_leave();
                fs_i32 result = FS_AUTHORED_ROLE(pc1)(capture);
                fs_heap_enter();
                if (!fs_typed_authored_still_owns(frame, owner, birth, tid) || result != capture) {
                    fs_typed_probe.invalid = 1;
                } else if (!fs_task_cancel_requested(frame->task)) {
                    fs_typed_probe.staged = result;
                    fs_typed_probe.bodies = 1;
                }
            }
#else
            /* Private test body representing exactly a captured int32 return,
             * not a standalone Wang codegen or a Boolean body invocation. */
            fs_typed_probe.staged = (fs_i32)frame->slots[0];
            fs_typed_probe.bodies = 1;
#endif
        }
    } else {
        fs_typed_probe.invalid = 1;
    }
    fs_heap_leave();
    return 1;
}

static int fs_typed_probe_release(FsResume *frame, int failed) {
    fs_heap_enter();
    if (frame != fs_typed_probe.frame) {
        fs_heap_leave();
        return 0;
    }
    FsTaskRec *child = fs_typed_probe.child;
    FsTypedProbePacket result = { FS_TYPED_PROBE_INTEGRITY, 0, FS_DEADLINE_NONE };
    if (!fs_typed_probe.invalid && !fs_typed_probe.released && !frame->worker &&
        !frame->dormant_link && !frame->target_link && fs_cur_task() == 0) {
        if (fs_task_cancel_requested(frame->task)) {
            result.status = FS_TYPED_PROBE_CANCELLED;
        } else if (failed || (child && child->done && child->terminal_failed)) {
            result.status = FS_TYPED_PROBE_FAILED;
            if (child && child->done) result.reason = (FsDeadlineReason)child->deadline_reason;
        } else if (child && child->done && fs_typed_probe.ready_claims == 1 &&
                   fs_typed_probe.bodies == 1) {
            result.status = FS_TYPED_PROBE_COMPLETED;
            result.result = fs_typed_probe.staged;
        }
    }
    /* Stage private outcome only. Decrement and OS close are still owed. */
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
    if (result.status == FS_TYPED_PROBE_INTEGRITY) fs_typed_probe.invalid = 1;
#endif
    fs_typed_probe.terminal = result;
    fs_typed_probe.frame = 0;
    fs_typed_probe.released = 1;
    fs_heap_leave();
    return 1;
}

static int fs_typed_probe_start(fs_i32 capture, int hold) {
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    if (hold) return 0;
#endif
    FsResume *frame = (FsResume *)wang_rt_alloc(sizeof(FsResume));
    if (!frame) return 0;
    wang_memset(frame, 0, sizeof(*frame));
    fs_heap_enter();
    if ((fs_typed_probe.root_tid && !fs_typed_probe.consumed) || fs_task_registry ||
        fs_cur_task() || fs_pending_workers || fs_live_resume || fs_dormant_resumes ||
        !fs_resume_physically_empty_locked() || !fs_ordinary_physically_empty_locked() ||
        !fs_deadline_physically_empty_locked() || fs_deadline_active || fs_deadlines) {
        fs_heap_leave();
        wang_rt_free(frame);
        return 0;
    }
    if (fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    if (fs_task_tls == 0xffffffffu) {
        fs_heap_leave();
        wang_rt_free(frame);
        return 0;
    }
    wang_memset(&fs_typed_probe, 0, sizeof(fs_typed_probe));
    fs_typed_probe.root_tid = GetCurrentThreadId();
    fs_typed_probe.capture = capture;
#if !defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
    fs_typed_probe.gate_open = !hold;
#endif
    fs_typed_probe.frame = frame;
    fs_typed_probe.task.worker_id = fs_next_worker_id++;
    fs_typed_probe.task.fallible = 1;
    frame->task = &fs_typed_probe.task;
    frame->entry = fs_typed_probe_legacy;
    frame->delivery = FS_RESUME_START;
    frame->sites = 1;
    frame->targets = WANG_RESUME_PRODUCED_DEADLINE;
    frame->slots[0] = capture;
    frame->admitted = 1;
    ++fs_pending_workers;
    ++fs_live_resume;
    fs_heap_leave();
    fs_dispatch_resumes(frame);
    return 1;
}

#if !defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
static int fs_typed_probe_open_gate(void) {
    fs_heap_enter();
    int opened = fs_typed_probe.root_tid == GetCurrentThreadId() &&
        !fs_typed_probe.gate_open && fs_deadline_signal && fs_typed_probe.child;
    if (opened) {
        fs_typed_probe.gate_open = 1;
        opened = SetEvent(fs_deadline_signal) != 0;
        if (!opened) fs_typed_probe.invalid = 1;
    }
    fs_heap_leave();
    return opened;
}
#endif

static int fs_typed_probe_take(FsTypedProbePacket *out) {
    fs_heap_enter();
    FsTaskRec *child = fs_typed_probe.child;
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
    /* Before-start worker refusal, TLS failure or allocation failure may
     * leave no child. It can never be a completed typed result. */
    int child_owed = child ? !child->done || child->parent || child->waiters
        : fs_typed_probe.terminal.status == FS_TYPED_PROBE_COMPLETED;
#endif
    if (!out || fs_typed_probe.root_tid != GetCurrentThreadId() || fs_cur_task() ||
        fs_typed_probe.consumed || fs_typed_probe.invalid || !fs_typed_probe.released ||
#if defined(WANG_WIN64_TYPED_DEADLINE_FS_OBJECT)
        fs_typed_probe.frame || fs_pending_workers ||
#else
        fs_typed_probe.frame || fs_typed_probe.legacy_calls || fs_pending_workers ||
#endif
        fs_live_resume || fs_dormant_resumes || fs_task_registry ||
        !fs_typed_probe.task.done || fs_typed_probe.task.children ||
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
        child_owed ||
#else
        !child || !child->done || child->parent || child->waiters ||
#endif
        fs_deadline_active || fs_deadlines || !fs_deadline_physically_empty_locked() ||
        !fs_resume_physically_empty_locked() || !fs_ordinary_physically_empty_locked()) {
        fs_heap_leave();
        return 0;
    }
    FsTypedProbePacket terminal = fs_typed_probe.terminal;
    if (terminal.status != FS_TYPED_PROBE_COMPLETED &&
        terminal.status != FS_TYPED_PROBE_CANCELLED &&
        terminal.status != FS_TYPED_PROBE_FAILED) {
        fs_heap_leave();
        return 0;
    }
    fs_typed_probe.consumed = 1;
    fs_typed_probe.child = 0;
#if defined(WANG_PRIVATE_TYPED_DEADLINE_AUTHORED_OBJECT)
    if (child) fs_free_unlocked(child);
#else
    fs_free_unlocked(child);
#endif
    *out = terminal;
    fs_heap_leave();
    return 1;
}
