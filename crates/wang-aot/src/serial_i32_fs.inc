/* Private Win64 serial-int32 v1. Included only by the isolated freestanding
 * image; no new public task, serialized layout or legacy callback control.
 * All *_locked functions require the existing scheduler heap gate. */
enum {
    FS_SERIAL_INVOKE = 0x5310,
    FS_SERIAL_FIRST = 0x5301, FS_SERIAL_NEXT = 0x5302, FS_SERIAL_VALUE = 0x5303,
    FS_SERIAL_WORDS = 10, FS_SERIAL_MASK = 1023, FS_SERIAL_STAGE = 13
};

typedef fs_i64 (*fs_serial_entry)(fs_i64, fs_i64, fs_i64, fs_i64, fs_i64);
typedef struct {
    fs_i64 raw[WANG_RESUME_FRAME_SLOTS]; /* snapshot, never the committed frame */
    fs_i64 stage[FS_SERIAL_STAGE];
    fs_i64 pc, token, await_id;
    int entered, consumed;
} FsSerialLease;

typedef struct FsSerial {
    fs_serial_entry entry;
    FsResume *frame;            /* vanishes on retirement */
    FsSerialLease *lease;       /* only for the active worker's stack */
    FsTaskRec *owner;           /* leaf only; stable root, not a release right */
    FsTaskRec *producer;        /* parent only, identity of the pinned record */
    fs_u32 shape[2], ids[2];
    unsigned carry, epoch;
    int delivered;
} FsSerial;

/* Keep even the opt-in scheduler's transient allocations inside a reusable
 * size class. The one existing process-lifetime handle is the parent. */
typedef char FsSerialFits[(sizeof(FsTaskRec) <= 256 && sizeof(FsResume) <= 256 &&
                          sizeof(FsSerial) <= 256 && WANG_RESUME_FRAME_SLOTS == 18) ? 1 : -1];

static fs_i64 fs_serial_last_token; /* gate protected, never recycled */

static int fs_serial_i32(fs_i64 n) {
    return n >= -2147483648ll && n <= 2147483647ll;
}

static unsigned fs_serial_live(fs_u32 shape) { return shape & FS_SERIAL_MASK; }
static unsigned fs_serial_bools(fs_u32 shape) { return (shape >> 10) & FS_SERIAL_MASK; }

static int fs_serial_layout(fs_i64 word) {
    if ((fs_u64)word >= (1ull << 22)) return 0;
    fs_u32 shape = (fs_u32)word;
    unsigned count = shape >> 20;
    return (count == 1 || count == 2) &&
           !(fs_serial_bools(shape) & ~fs_serial_live(shape));
}

static int fs_serial_values(const fs_i64 *words, fs_u32 shape) {
    for (unsigned i = 0; i < FS_SERIAL_WORDS; ++i) {
        unsigned bit = 1u << i;
        if (!(fs_serial_live(shape) & bit)) {
            if (words[i]) return 0;
        } else if (fs_serial_bools(shape) & bit) {
            if (words[i] != 0 && words[i] != 1) return 0;
        } else if (!fs_serial_i32(words[i])) return 0;
    }
    return 1;
}

static fs_i64 fs_serial_id(const FsSerial *s) {
    return s->epoch ? s->ids[s->epoch - 1] : 0;
}

/* Valid both at publication (child still linked) and after it (only the
 * observer pin remains). Never look up a task by source name or result. */
static int fs_serial_pair_locked(FsResume *frame, FsTaskRec *child) {
    FsSerial *s = frame->task->serial;
    if (!s || s->owner || s->frame != frame || !child || child != s->producer ||
        child != frame->observed_i32 || s->epoch < 1 || s->epoch > 2 ||
        frame->pc != s->epoch) return 0;
    FsSerial *leaf = child->serial;
    return leaf && leaf->owner == frame->task && leaf->entry == s->entry &&
           leaf->epoch == s->epoch && fs_serial_id(leaf) == fs_serial_id(s);
}

static int fs_serial_claim_locked(FsResume *frame, FsTaskRec *target) {
    /* Called from fs_task_finish after unindex, before done/unlink/pin drop.
     * The existing terminal operation copies the actual typed payload. */
    if (!fs_serial_pair_locked(frame, target) ||
        frame->delivery != FS_RESUME_WAITING || target->parent != frame->task ||
        target->i32_pins != 2 || target->serial->frame || !target->body_finished ||
        target->children || target->done) return 0;
    FsSerial *s = frame->task->serial;
    if (s->delivered || s->lease) return 0;
    s->delivered = 1;
    return 1;
}

static int fs_serial_delivery_locked(FsResume *f) {
    FsTaskRec *target = f->observed_i32;
    if (!fs_serial_pair_locked(f, target) || !f->task->serial->delivered ||
        !target->done || target->parent || target->i32_pins != 1 ||
        f->delivery != fs_resume_terminal(target)) return 0;
    int kind = target->terminal_failed ? FS_CHILD_FAILED :
               target->terminal_cancelled ? FS_CHILD_CANCELLED : FS_CHILD_READY;
    return f->slots[WANG_RESUME_I32_KIND] == kind &&
           f->slots[WANG_RESUME_I32_VALUE] == (kind == FS_CHILD_READY ? target->i32_value : 0) &&
           (kind != FS_CHILD_READY || target->i32_staged);
}

static int fs_serial_bound_locked(FsTaskRec *task, FsResume *f) {
    FsSerial *s = task->serial;
    if (!s || !f || s->frame != f || f->task != task || !task->thread ||
        !f->admitted || task->done || task->body_finished || task->detached ||
        s->epoch > 2 || f->slots[17] || f->slots[2] || f->slots[3] ||
        !fs_serial_i32(f->slots[0])) return 0;
    if (s->owner) {
        /* A cancelled parent can already have retired its frame. Its actual
         * child retains a scheduler pin and a separate descriptor until done. */
        if (!s->epoch || f->pc != -(fs_i64)s->epoch || task->parent != s->owner ||
            task->i32_pins < 1 || f->slots[1] || s->delivered || f->observed_i32) return 0;
        if (!fs_task_cancel_requested(task)) {
            FsSerial *parent = s->owner->serial;
            if (!parent || !parent->frame || task->i32_pins != 2 ||
                !fs_serial_pair_locked(parent->frame, task)) return 0;
        }
    } else {
        if (f->pc != s->epoch || task->parent || task->i32_pins) return 0;
        if (s->epoch) {
            fs_u32 shape = s->shape[s->epoch - 1];
            return fs_serial_delivery_locked(f) && f->slots[16] == fs_serial_live(shape) &&
                   fs_serial_values(f->slots + WANG_RESUME_CAPTURES, shape);
        }
    }
    return f->delivery == FS_RESUME_START && !f->slots[14] && !f->slots[15] &&
           !f->slots[16] && fs_serial_values(f->slots + WANG_RESUME_CAPTURES, 0);
}

/* Match against trusted TLS state first. A supplied integer is never used
 * to derive a pointer to a task, a frame, a stage or an invocation. */
static int fs_serial_active_locked(FsTaskRec *task, FsSerialLease *lease) {
    FsSerial *s = task->serial;
    if (!s || !lease || s->lease != lease || !fs_serial_bound_locked(task, s->frame) ||
        lease->pc != s->frame->pc || lease->await_id != fs_serial_id(s)) return 0;
    for (unsigned i = 0; i < WANG_RESUME_FRAME_SLOTS; ++i)
        if (lease->raw[i] != s->frame->slots[i]) return 0;
    return 1;
}

static FsSerialLease *fs_serial_lookup_locked(fs_i64 raw, fs_i64 pc, fs_i64 token, fs_i64 id) {
    FsTaskRec *task = fs_cur_task();
    FsSerialLease *lease = task && task->serial ? task->serial->lease : 0;
    if (!lease || !token || lease->token != token || lease->pc != pc ||
        lease->await_id != id || (fs_i64)(fs_size_t)lease->raw != raw ||
        !fs_serial_active_locked(task, lease)) return 0;
    return lease;
}

static int fs_serial_empty_stage(const FsSerialLease *lease) {
    for (unsigned i = 0; i < FS_SERIAL_STAGE; ++i)
        if (lease->stage[i]) return 0;
    return 1;
}

fs_i64 wang_serial_enter_v1(fs_i64 raw, fs_i64 pc, fs_i64 operation, fs_i64 token,
                            fs_i64 stage, fs_i64 await_id) {
    if (operation != FS_SERIAL_INVOKE) return 0;
    fs_heap_enter();
    FsSerialLease *lease = fs_serial_lookup_locked(raw, pc, token, await_id);
    int ok = lease && !lease->entered && (fs_i64)(fs_size_t)lease->stage == stage &&
             fs_serial_empty_stage(lease);
    if (ok) lease->entered = 1;
    fs_heap_leave();
    return ok;
}

fs_i64 wang_serial_consume_v1(fs_i64 raw, fs_i64 pc, fs_i64 token, fs_i64 await_id,
                              fs_i64 kind, fs_i64 value) {
    if (pc != 1 && pc != 2) return 0;
    fs_heap_enter();
    FsSerialLease *lease = fs_serial_lookup_locked(raw, pc, token, await_id);
    int ok = lease && lease->entered && !lease->consumed && fs_serial_empty_stage(lease) &&
             lease->raw[WANG_RESUME_I32_KIND] == kind && lease->raw[WANG_RESUME_I32_VALUE] == value;
    if (ok) lease->consumed = 1; /* close logical delivery; do not drop the observer */
    fs_heap_leave();
    return ok;
}

static FsResume *fs_serial_new_locked(fs_serial_entry entry) {
    FsTaskRec *task = (FsTaskRec *)fs_alloc_raw_unlocked(sizeof(*task), 1);
    if (!task) return 0;
    FsResume *f = (FsResume *)fs_alloc_raw_unlocked(sizeof(*f), 1);
    FsSerial *s = f ? (FsSerial *)fs_alloc_raw_unlocked(sizeof(*s), 1) : 0;
    if (!s) {
        fs_free_unlocked(f);
        fs_free_unlocked(task);
        return 0;
    }
    wang_memset(task, 0, sizeof(*task));
    wang_memset(f, 0, sizeof(*f));
    wang_memset(s, 0, sizeof(*s));
    task->fallible = 1;
    task->serial = s;
    f->task = task;
    f->delivery = FS_RESUME_START;
    s->entry = entry;
    s->frame = f;
    return f;
}

/* No user release callback: the ten supported words are scalars and the
 * optional process-local Channel is borrowed, never closed or freed here. */
static void fs_serial_retire_locked(FsResume *frame, int failed, FsResume **ready) {
    FsTaskRec *task = frame->task;
    FsSerial *s = task->serial;
    int admitted = frame->admitted;
    s->frame = 0;
    if (!s->owner) {
        if (s->producer) fs_release_i32(s->producer);
        fs_free_unlocked(s);
        task->serial = 0;
    } /* child descriptor lives until both scheduler and observer pins retire */
    fs_free_unlocked(frame);
    task->body_failed |= failed;
    if (admitted) --fs_live_resume;
    fs_task_finish(task, ready); /* may free the last pinned leaf */
    if (admitted) --fs_pending_workers;
}

static void fs_serial_offer_locked(FsResume *frame, FsResume **ready) {
    if (fs_live_resume >= WANG_MAX_RESUMABLE_TASKS || fs_task_tls == 0xffffffffu) {
        /* Already linked, so capacity refusal is a genuine Failed task. */
        fs_serial_retire_locked(frame, 1, ready);
        return;
    }
    frame->admitted = 1;
    ++fs_live_resume;
    ++fs_pending_workers;
    frame->next = *ready;
    *ready = frame;
}

static int fs_serial_result_locked(FsSerial *s, const FsSerialLease *lease, fs_i64 action) {
    const fs_i64 *stage = lease->stage;
    if (!lease->entered || (lease->pc > 0 && !lease->consumed)) return 0;
    if (s->owner || lease->pc == 2) {
        if (s->owner ? action != FS_SERIAL_VALUE : action != 0) return 0;
        for (unsigned i = 0; i < FS_SERIAL_STAGE; ++i) {
            if (i == 10 && s->owner) {
                if (!fs_serial_i32(stage[i])) return 0;
            } else if (stage[i]) return 0;
        }
        return 1;
    }
    if (action != (s->epoch ? FS_SERIAL_NEXT : FS_SERIAL_FIRST)) return 0;
    fs_u32 shape = s->shape[s->epoch];
    if (stage[11] != fs_serial_live(shape) || stage[12] != fs_serial_bools(shape) ||
        !fs_serial_i32(stage[10]) || !fs_serial_values(stage, shape)) return 0;
    if (s->epoch) {
        for (unsigned i = 0; i < FS_SERIAL_WORDS; ++i)
            if ((s->carry & (1u << i)) && stage[i] != lease->raw[WANG_RESUME_CAPTURES + i]) return 0;
    }
    return 1;
}

/* Commit exactly one new generation. Before allocation succeeds, even the
 * physical observer and dead words are still the old generation's. After it
 * succeeds there is no fallible operation until both tickets are bound. */
static int fs_serial_advance_locked(FsResume *caller, const fs_i64 *stage, FsResume **ready) {
    FsTaskRec *owner = caller->task;
    FsSerial *s = owner->serial;
    FsResume *frame = fs_serial_new_locked(s->entry);
    if (!frame) return 0;
    FsTaskRec *previous = s->producer;
    FsTaskRec *child = frame->task;
    FsSerial *leaf = child->serial;
    ++s->epoch;
    s->delivered = 0;
    s->producer = child;
    leaf->owner = owner;
    leaf->epoch = s->epoch;
    leaf->ids[s->epoch - 1] = s->ids[s->epoch - 1];
    frame->pc = -(fs_i64)s->epoch;
    frame->slots[0] = stage[10];
    child->i32_pins = 2;
    child->parent = owner;
    ++owner->children;

    caller->pc = s->epoch;
    caller->observed_i32 = child;
    caller->delivery = FS_RESUME_WAITING;
    for (unsigned i = 0; i < FS_SERIAL_WORDS; ++i)
        caller->slots[WANG_RESUME_CAPTURES + i] = stage[i];
    caller->slots[14] = caller->slots[15] = 0;
    caller->slots[16] = stage[11];
    fs_resume_park_locked(caller, child); /* fresh child, not dispatched yet */
    if (previous) fs_release_i32(previous);
    fs_serial_offer_locked(frame, ready);
    return 1;
}

static fs_dword fs_serial_worker(FsResume *frame) {
    FsTaskRec *task = frame->task;
    FsSerial *s = task->serial;
    FsSerialLease lease;
    wang_memset(&lease, 0, sizeof(lease));
    int tls = TlsSetValue(fs_task_tls, (fs_ptr)task);
    fs_heap_enter();
    if (tls && fs_cur_task() == task && !s->lease && !fs_task_cancel_requested(task) &&
        fs_serial_last_token < 0x7fffffffffffffffll && fs_serial_bound_locked(task, frame)) {
        lease.pc = frame->pc;
        lease.await_id = fs_serial_id(s);
        lease.token = ++fs_serial_last_token;
        wang_memcpy(lease.raw, frame->slots, sizeof(lease.raw));
        s->lease = &lease;
    }
    fs_heap_leave();

    /* Only this worker can retire or rearm this unindexed frame. No Wang
     * call executes in the commit region; all writes target the local stage. */
    fs_i64 action = lease.token ? s->entry((fs_i64)(fs_size_t)lease.raw, lease.pc, FS_SERIAL_INVOKE,
                                           lease.token, (fs_i64)(fs_size_t)lease.stage) : 0;
    FsResume *ready = 0;
    fs_heap_enter();
    int cancelled = fs_task_cancel_requested(task);
    int valid = lease.token && fs_cur_task() == task && fs_serial_active_locked(task, &lease);
    s->lease = 0;
    if (tls && !TlsSetValue(fs_task_tls, 0)) valid = 0;
    CloseHandle(task->thread);
    task->thread = 0;

    int suspended = 0, failed = 0;
    if (!valid) failed = !cancelled;
    else if (action < 0) failed = 1;
    else if (!cancelled && !task->body_failed) {
        if (!fs_serial_result_locked(s, &lease, action)) failed = 1;
        else if (s->owner) {
            task->i32_value = (fs_i32)lease.stage[10];
            task->i32_staged = 1; /* fs_task_finish alone publishes it */
        } else if (lease.pc != 2) {
            suspended = fs_serial_advance_locked(frame, lease.stage, &ready);
            failed = !suspended;
        }
    }
    if (!suspended) fs_serial_retire_locked(frame, failed, &ready);
    fs_heap_leave();
    /* The former owner frame may already be cancelled and retired here. */
    fs_dispatch_resumes(ready);
    return 0;
}

/* Generated calls only, from a checked root. All machine words are private;
 * neither a preexisting resume bit nor a legacy thunk selects this protocol. */
fs_i64 wang_task_start_serial_i32_v1(fs_i64 entry, fs_i64 shape1, fs_i64 shape2,
                                     fs_i64 carry, fs_i64 kill, fs_i64 birth,
                                     fs_i64 a0, fs_i64 a1, fs_i64 packed_await_ids) {
    fs_u32 first = (fs_u32)packed_await_ids, second = (fs_u32)((fs_u64)packed_await_ids >> 32);
    if (!entry || first == second || !fs_serial_i32(a0) ||
        !fs_serial_layout(shape1) || !fs_serial_layout(shape2) ||
        (shape1 >> 20) != (shape2 >> 20) || ((shape1 >> 20) == 2) != (a1 != 0) ||
        (fs_u64)(carry | kill | birth) > FS_SERIAL_MASK || (carry & (kill | birth)) ||
        (carry | kill) != fs_serial_live((fs_u32)shape1) ||
        (carry | birth) != fs_serial_live((fs_u32)shape2) ||
        (carry & (fs_serial_bools((fs_u32)shape1) ^ fs_serial_bools((fs_u32)shape2)))) return 0;

    FsResume *ready = 0;
    fs_heap_enter();
    if (fs_cur_task()) {
        fs_heap_leave();
        return 0;
    }
    FsResume *f = fs_serial_new_locked((fs_serial_entry)(fs_size_t)entry);
    if (!f) {
        fs_heap_leave();
        return 0;
    }
    FsTaskRec *task = f->task;
    FsSerial *s = task->serial;
    s->ids[0] = first;
    s->ids[1] = second;
    s->shape[0] = (fs_u32)shape1;
    s->shape[1] = (fs_u32)shape2;
    s->carry = (unsigned)carry;
    f->slots[0] = a0;
    f->slots[1] = a1;
    task->registry_next = fs_task_registry;
    fs_task_registry = task;
    if (fs_task_tls == 0xffffffffu) fs_task_tls = TlsAlloc();
    fs_serial_offer_locked(f, &ready);
    fs_heap_leave();
    fs_dispatch_resumes(ready);
    return (fs_i64)(fs_size_t)task;
}
