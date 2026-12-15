/* INACTIVE WK1. Checked synchronous entry grants are borrowed, never
 * retained by a worker/service. Durable per-domain tickets tie a real
 * task to one checked callsite and generation. They OBSERVE the existing
 * kernel transfers; they cannot spend, retry or invent graph custody.
 * This first closed shape admits one target and one Join, optionally a
 * separate process-owned timer and a cancellation of the target only.
 * Receiver-side nested spawning still requires the synchronous v2 lease.
 */
#if !defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2) || WANG_PRIVATE_WK1_GENERATED_ROOT_V2 != 1 || \
    !defined(WANG_FREESTANDING) || !defined(_M_X64) || !defined(_MSC_VER) || \
    defined(WANG_WK1_HOSTED_X64) || defined(WANG_PRIVATE_SERIAL_I32_V1) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || \
    defined(WANG_FS_CASE_LINKED_V2) || defined(WANG_PRIVATE_TIMER_PROBE)
#error "isolated generated root only"
#endif

struct WkFsRootAttestationV2 {
    const WkFsRootAttestationV2 *self;
    fs_resume_entry entry;
    WkU64 sites; /* timer, launch; zero is a valid low or high expression ID */
    WkI64 delay;
    WkU64 side_sites; /* process timer, cancel; only when side_delay > 0 */
    WkI64 side_delay;
};

typedef enum {
    WK_PE_FRESH, WK_PE_OPEN, WK_PE_TIMER, WK_PE_PEER, WK_PE_JOIN,
    WK_PE_REQUEST, WK_PE_DRAIN, WK_PE_CLOSED
} WkImagePhase;

typedef struct {
    unsigned outstanding;
    int fault;
} WkRootDomainV2;

typedef enum {
    WK_ROOT_UNUSED, WK_ROOT_UNCHARGED, WK_ROOT_ACTIVE, WK_ROOT_PAID
} WkRootBalanceV2;

typedef struct {
    WkRootDomainV2 *domain;
    WkTask *task; /* stable registry identity; not a frame / stack / HANDLE */
    WkU64 epoch;
    WkU32 site;
    WkRootBalanceV2 balance;
} WkRootTicketV2;

/* All transitions under the original G. No second list, dispatch or wait.
 * The entry borrow is revoked immediately upon return; task records and
 * domains outlive the call. Service and physical return never consult it. */
static struct {
    const WkFsRootAttestationV2 *issuer;
    WkImagePhase phase;
    WkRootDomainV2 local, process;
    WkRootTicketV2 target, peer, waiter;
    WkStampV1 turn;
    WkDelivery delivery;
    int returned;
    int applied, posted, panicked;
    const WkRootTicketV2 *denied_peer; /* audit only; never an owner */
    WkU64 denied_epoch;
    WkI64 denied_site;
} wk_image;

static int wk_image_pristine_locked(void) {
    return !fs_task_registry && !fs_dormant_resumes && !fs_live_resume &&
        !fs_pending_workers && fs_next_worker_id == 2 &&
        !wk_fs_custody_busy_locked_v2() && !fs_deadlines && !fs_deadline_active &&
        !fs_deadline_thread && !fs_deadline_signal && wk_timer.state == WK_TIMER_IDLE &&
        !wk_timer.epoch && !wk_timer.rejected && wk_timer.claim.phase == WK_TIMER_EMPTY &&
        !wk_image.target.task && !wk_image.peer.task && !wk_image.waiter.task &&
        !wk_image.local.outstanding && !wk_image.process.outstanding;
}

static int wk_image_schema(const WkFsRootAttestationV2 *issuer) {
    if (!issuer || issuer->self != issuer || !issuer->entry ||
        issuer->delay < 0 || issuer->delay > FS_DEADLINE_MAX_DELAY) return 0;
    WkU32 t = (WkU32)issuer->sites, w = (WkU32)(issuer->sites >> 32);
    WkU32 p = (WkU32)issuer->side_sites, c = (WkU32)(issuer->side_sites >> 32);
    if (t == w) return 0;
    if (!issuer->side_delay) return !issuer->side_sites && issuer->delay <= 1000;
    return issuer->side_delay > 0 && issuer->side_delay <= 1000 &&
        issuer->side_delay < issuer->delay && p != c && p != t && p != w && c != t && c != w;
}

static int wk_image_issuer_locked(const WkFsRootAttestationV2 *issuer, WkImagePhase phase) {
    return issuer && issuer == wk_image.issuer && wk_image.phase == phase && wk_image_schema(issuer);
}

static int wk_image_source_locked(const WkFsJoinSourceV2 *source, WkImagePhase phase) {
    return source && !source->receiver && !source->incumbent && !source->borrow.live &&
        !source->borrow.stamp.incarnation && !source->borrow.stamp.ordinal &&
        wk_image_issuer_locked(source->root, phase);
}

static void wk_root_bind_locked(WkRootTicketV2 *slot, WkRootDomainV2 *owner,
                                WkTask *task, WkU64 epoch, WkU32 site, int admitted) {
    if (slot->balance != WK_ROOT_UNUSED || !task) {
        owner->fault = 1;
        return;
    }
    slot->task = task;
    slot->domain = owner;
    slot->epoch = epoch;
    slot->site = site;
    slot->balance = admitted ? WK_ROOT_ACTIVE : WK_ROOT_UNCHARGED;
    if (admitted) ++owner->outstanding;
}

static int wk_root_identity_locked(const WkRootTicketV2 *slot, const WkRootDomainV2 *owner,
                                    const WkTask *task, WkU64 epoch) {
    return task && slot->task == task && slot->domain == owner &&
        slot->balance != WK_ROOT_UNUSED && slot->epoch == epoch &&
        wk_find_task_locked((WkI64)(WkU64)task) == task && !task->parent && !task->detached;
}

static void wk_root_retire_locked(WkRootTicketV2 *slot, WkRootDomainV2 *owner) {
    if (slot->domain != owner || slot->balance != WK_ROOT_ACTIVE || !owner->outstanding) {
        owner->fault = 1;
        return;
    }
    slot->balance = WK_ROOT_PAID;
    --owner->outstanding;
}

static int wk_root_timer_locked_v2(const WkFsJoinSourceV2 *source, WkI64 delay) {
    if (wk_image_source_locked(source, WK_PE_OPEN))
        return source->root_site == (WkU32)source->root->sites &&
            delay == source->root->delay && wk_image_pristine_locked();
    return wk_image_source_locked(source, WK_PE_TIMER) && source->root->side_delay &&
        source->root_site == (WkU32)source->root->side_sites &&
        delay == source->root->side_delay && !wk_image.peer.task &&
        wk_root_identity_locked(&wk_image.target, &wk_image.local, fs_task_registry, wk_timer.epoch) &&
        wk_image.target.balance == WK_ROOT_ACTIVE && !fs_task_registry->registry_next &&
        !wk_image.local.fault && wk_image.local.outstanding == 1 &&
        wk_timer_queue_locked(wk_timer.epoch) && fs_deadline_active == 1 &&
        !wk_timer.claim.task && fs_deadlines && !fs_deadlines->next &&
        ((FsDeadline *)fs_deadlines)->task == wk_image.target.task;
}

static void wk_root_record_timer_locked_v2(WkTask *task, WkU64 epoch) {
    const WkFsRootAttestationV2 *issuer = wk_image.issuer; /* synchronous take */
    if (wk_image.phase == WK_PE_OPEN) {
        wk_root_bind_locked(&wk_image.target, &wk_image.local, task, epoch,
                            (WkU32)issuer->sites, epoch != 0);
        wk_image.phase = WK_PE_TIMER;
    } else {
        wk_root_bind_locked(&wk_image.peer, &wk_image.process, task, epoch,
                            (WkU32)issuer->side_sites, epoch != 0);
        wk_image.phase = WK_PE_PEER;
    }
}

/* Service uses only durable task, role and generation, including when
 * an unticketed rejection must be published with epoch zero. */
static int wk_root_target_locked_v2(const WkTask *task, WkU64 epoch) {
    if (wk_image.phase < WK_PE_TIMER || wk_image.phase > WK_PE_DRAIN) return 0;
    if (task == wk_image.target.task)
        return wk_root_identity_locked(&wk_image.target, &wk_image.local, task, epoch);
    return wk_root_identity_locked(&wk_image.peer, &wk_image.process, task, epoch);
}

static void wk_root_timer_retired_locked_v2(WkTask *task, WkU64 epoch) {
    WkTimerPost *post = &wk_timer.claim;
    if (!epoch || wk_timer.epoch != epoch || post->epoch != epoch ||
        post->phase != WK_TIMER_NOTIFY || post->task != task || post->parent ||
        !wk_root_target_locked_v2(task, epoch) || !task->done ||
        wk_batch_pending(&post->pending)) {
        wk_image.local.fault = wk_image.process.fault = 1;
        return;
    }
    if (task == wk_image.target.task)
        wk_root_retire_locked(&wk_image.target, &wk_image.local);
    else
        wk_root_retire_locked(&wk_image.peer, &wk_image.process);
}

static int wk_root_join_locked_v2(const WkFsJoinSourceV2 *source, const WkFrame *frame) {
    if (!source || !source->root || source->root != wk_image.issuer) return 0;
    int peer = source->root->side_delay != 0;
    WkTask *target = wk_image.target.task;
    WkU64 epoch = wk_image.target.epoch;
    if (!wk_image_source_locked(source, peer ? WK_PE_PEER : WK_PE_TIMER) ||
        source->root_site != (WkU32)(source->root->sites >> 32) ||
        !wk_root_identity_locked(&wk_image.target, &wk_image.local, target, epoch) ||
        target->registry_next || wk_image.target.site != (WkU32)source->root->sites ||
        wk_image.local.fault || wk_image.process.fault) return 0;
    if (peer) {
        if (!epoch || !wk_root_identity_locked(&wk_image.peer, &wk_image.process, fs_task_registry, epoch) ||
            fs_task_registry->registry_next != target ||
            wk_image.peer.site != (WkU32)source->root->side_sites ||
            wk_image.target.balance != WK_ROOT_ACTIVE || wk_image.peer.balance != WK_ROOT_ACTIVE ||
            !wk_timer_queue_locked(epoch) || fs_deadline_active != 2) return 0;
    } else if (fs_task_registry != target || fs_deadline_active > 1) return 0;
    return (epoch ? epoch == wk_timer.epoch :
            (target->done && target->terminal_failed && target->deadline_reason != FS_DEADLINE_NONE)) &&
        !wk_image.waiter.task && !fs_live_resume && !fs_dormant_resumes &&
        fs_pending_workers == (WkI64)fs_deadline_active &&
        wk_timer.state != WK_TIMER_HELD && !wk_fs_custody_busy_locked_v2() &&
        frame && frame->entry == source->root->entry && frame->sites == 1 &&
        frame->targets == (1ull << WANG_RESUME_SELECTOR_BITS) && !frame->edges &&
        frame->slots[0] == (WkI64)(WkU64)target && !frame->slots[1] &&
        !frame->slots[2] && !frame->slots[3];
}

static void wk_root_record_join_locked_v2(WkTask *waiter, WkAdmission admission) {
    wk_root_bind_locked(&wk_image.waiter, &wk_image.local, waiter, wk_image.target.epoch,
                        (WkU32)(wk_image.issuer->sites >> 32), admission == WK_TICKET_ADMITTED);
    wk_image.phase = WK_PE_JOIN;
}

/* Capture the dispatch while its real T/handle are still owned and G
 * excludes the actual worker. Do not convert an arbitrary ready record
 * or a later submission into authority over this waiter. */
static void wk_root_bound_locked_v2(WkTask *task, WkStampV1 stamp, WkDelivery delivery) {
    if (task != wk_image.waiter.task) return;
    if (!wk_root_identity_locked(&wk_image.waiter, &wk_image.local, task, wk_image.target.epoch) ||
        wk_image.waiter.balance != WK_ROOT_ACTIVE || wk_image.turn.incarnation ||
        !task->thread || stamp.incarnation != task->worker_id || stamp.ordinal != 1) {
        wk_image.local.fault = 1;
        return;
    }
    wk_image.turn = stamp;
    wk_image.delivery = delivery;
}

/* Exact physical R plus empty N. DO NOT dereference the old task/frame
 * or turn; the stack grant and HANDLE may have been retired already. */
static void wk_root_returned_locked_v2(WkStampV1 stamp) {
    if (!stamp.incarnation || wk_image.turn.incarnation != stamp.incarnation ||
        wk_image.turn.ordinal != stamp.ordinal || wk_image.returned) {
        wk_image.local.fault = 1;
        return;
    }
    /* take revoked the path before disposal. Record only R + N here,
     * not whether a body ran; the checked panic edge proves that itself. */
    wk_image.returned = 1;
    wk_root_retire_locked(&wk_image.waiter, &wk_image.local);
}

/* G. Check the real dormant and selected-target chains. No time window,
 * task count or phase bit alone establishes suspension. No consumption. */
static int wk_root_parked_locked(const WkFsRootAttestationV2 *issuer) {
    WkTask *target = wk_image.target.task, *waiter = wk_image.waiter.task;
    WkFrame *frame = fs_dormant_resumes;
    WkU64 epoch = wk_image.target.epoch;
    return wk_image_issuer_locked(issuer, WK_PE_JOIN) && issuer->side_delay &&
        wk_root_identity_locked(&wk_image.target, &wk_image.local, target, epoch) &&
        wk_root_identity_locked(&wk_image.waiter, &wk_image.local, waiter, epoch) &&
        wk_image.target.balance == WK_ROOT_ACTIVE && wk_image.waiter.balance == WK_ROOT_ACTIVE &&
        wk_image.target.site == (WkU32)issuer->sites &&
        wk_image.waiter.site == (WkU32)(issuer->sites >> 32) &&
        wk_image.local.outstanding == 2 && !wk_image.local.fault &&
        !wk_image.applied && !wk_image.turn.incarnation &&
        !target->requested && !waiter->requested && !waiter->worker_id &&
        frame && frame->pc == 1 && frame->task == waiter && frame->entry == issuer->entry &&
        frame->sites == 1 && frame->targets == (1ull << WANG_RESUME_SELECTOR_BITS) &&
        !frame->edges && !frame->next && !frame->next_dormant &&
        target->waiters == frame && wk_terminal_target_locked(frame) == target &&
        wk_terminal_position_locked(frame, target) && wk_timer_queue_locked(epoch);
}

/* No token, worker or ambient-Task authority. Match the checked operand
 * to this owner's exact registered target BEFORE taking a cancellation
 * post. The distinct process-owned timer is not in this permission set. */
static int wk_root_cancel_locked_v2(const WkFsJoinSourceV2 *source, WkTask *task) {
    return wk_image_source_locked(source, WK_PE_JOIN) &&
        source->root_site == (WkU32)(source->root->side_sites >> 32) &&
        wk_root_parked_locked(source->root) && task == wk_image.target.task;
}

/* An unrelated contract error is not an out-of-domain denial. Observe
 * only when the same TLS read and locked site would have admitted the
 * owner's own target. No counter, link, request, domain or token write. */
static void wk_root_record_denial_locked_v2(const WkFsJoinSourceV2 *source, WkTask *task) {
    if (wk_image.denied_peer || !wk_root_cancel_locked_v2(source, wk_image.target.task) ||
        !wk_root_identity_locked(&wk_image.peer, &wk_image.process, task, wk_image.target.epoch) ||
        wk_image.peer.balance != WK_ROOT_ACTIVE || task->done || task->requested) return;
    wk_image.denied_peer = &wk_image.peer;
    wk_image.denied_epoch = wk_image.peer.epoch;
    wk_image.denied_site = source->root_site;
}

/* After the real APPLIED transition and before the first unlock. Neither
 * a request nor its pulse establishes terminal publication or N. */
static void wk_root_applied_locked_v2(WkTask *task) {
    if (task != wk_image.target.task || !task->requested || wk_image.applied) {
        wk_image.local.fault = 1;
        return;
    }
    ++wk_image.local.outstanding;
    wk_image.applied = 1;
    wk_image.phase = WK_PE_REQUEST;
}

/* First generated Bind. Check the real TLS read and issuer separately;
 * before take, no other generated edge has the grant. Recheck all state
 * in the same G as take. Never return a synthetic task on refusal. */
WkI64 wang_wk1_after_v2(const WkFsRootAttestationV2 *issuer, WkI64 site, WkI64 delay) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK || current) return 0;
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
    source.root_site = site;
    wk_exec_lock(wk_graph_key());
    int allowed = wk_root_timer_locked_v2(&source, delay);
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return 0;

    void *record = 0, *node = 0;
    WkStatus status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (status.site != WK_SITE_OK) { wk_exec_note(status); return 0; }
    WkStatus allocation = wk_exec_alloc_zero(sizeof(WkTimerNode), &node);
    WkFsTimerV2 out = { WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0 };
    status = wk_exec_current(&current);
    if (status.site == WK_SITE_OK && !current) {
        wk_exec_lock(wk_graph_key());
        out = wk_timer_take_locked(&source, current, record, node, delay, allocation);
        wk_exec_unlock(wk_graph_key());
    }
    if (out.admission == WK_CALLER_OWNS) wk_exec_free(record);
    if (out.admission != WK_TICKET_ADMITTED && node) wk_exec_free(node);
    wk_graph_note(wk_first_status(status, out.status));
    return out.held ? 0 : (WkI64)(WkU64)out.task;
}

/* Captured Join. No lookup by a caller-selected address: compare the
 * generated local's word with the unique receipt before registration. */
WkI64 wang_wk1_launch_v2(const WkFsRootAttestationV2 *issuer, WkI64 site,
                         WkI64 target, fs_resume_entry entry) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK || current) return 0;
    wk_exec_lock(wk_graph_key());
    int allowed = issuer && issuer == wk_image.issuer &&
        wk_image_issuer_locked(issuer, issuer->side_delay ? WK_PE_PEER : WK_PE_TIMER) &&
        site == (WkU32)(issuer->sites >> 32) && issuer->entry == entry &&
        wk_image.target.task && target == (WkI64)(WkU64)wk_image.target.task;
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return 0;
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
    source.root_site = site;
    const WkI64 slots[WANG_RESUME_CAPTURES] = {target, 0, 0, 0};
    WkFsJoinV2 out = wk_fs_register_join_v2(&source, entry, 1,
        (1ull << WANG_RESUME_SELECTOR_BITS), 0, slots);
    wk_graph_note(out.status);
    return out.held ? 0 : (WkI64)(WkU64)out.task;
}

/* Read-only stop checks for the actual generated worker, never a launch
 * capability. The v2 receiver alone installed and proved its TLS before
 * entering this thunk. No notes are converted into successful completion. */
static WkI64 wk_image_worker_check(int failure) {
    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    wk_exec_lock(wk_graph_key());
    int bound = status.site == WK_SITE_OK && current && current == wk_image.waiter.task &&
        (wk_image.phase == WK_PE_JOIN || wk_image.phase == WK_PE_REQUEST || wk_image.phase == WK_PE_DRAIN) &&
        wk_image.waiter.balance == WK_ROOT_ACTIVE &&
        wk_image.turn.incarnation == current->worker_id && wk_image.turn.ordinal == 1 &&
        current->thread && current->worker_id >= 2 && !current->done &&
        !current->body_finished && current->fallible && wk_fs_outstanding_v2 &&
        wk_find_task_locked((WkI64)(WkU64)current) == current;
    int stop = !bound || (failure ? current->body_failed : wk_cancel_requested_locked(current));
    wk_exec_unlock(wk_graph_key());
    if (!bound) wk_exec_note(wk_first_status(status, wk_fs_contract()));
    return stop;
}

WkI64 wang_wk1_cancel_check_v2(void) { return wk_image_worker_check(0); }
WkI64 wang_wk1_failure_check_v2(void) { return wk_image_worker_check(1); }

WkI64 wang_wk1_cancel_v2(const WkFsRootAttestationV2 *issuer, WkI64 site, WkI64 raw) {
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
    source.root_site = site;
    wk_exec_lock(wk_graph_key());
    WkTask *target = wk_image.target.task;
    int allowed = target && raw == (WkI64)(WkU64)target &&
        wk_root_cancel_locked_v2(&source, target);
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return 0;
    /* The common cancel path re-proves the site, target and owner inside
     * G, after a fresh TLS read. Its end_post, NOT task.done, certifies N. */
    WkCancellation out = wk_fs_cancel_v2(&source, target, 0);
    if (out.request != WK_REQUEST_APPLIED) return 0;
    wk_exec_lock(wk_graph_key());
    if (out.held || out.status.site != WK_SITE_OK ||
        !wk_image_issuer_locked(issuer, WK_PE_REQUEST) || !wk_image.applied ||
        wk_image.posted || !wk_image.local.outstanding ||
        !wk_root_identity_locked(&wk_image.target, &wk_image.local, target, wk_timer.epoch))
        wk_image.local.fault = 1;
    else {
        wk_image.posted = 1;
        --wk_image.local.outstanding;
    }
    wk_exec_unlock(wk_graph_key());
    return 1; /* applied != quiet */
}

/* Only the actual generated failure edge, with its real current task,
 * may report the error through the existing fallible FS panic routine. */
void wang_wk1_panic_v2(const WangStr *text) {
    if (!text || wk_image_worker_check(0) ||
        !wang_task_record_panic(text->data, (fs_i64)text->len)) {
        wk_exec_note(wk_fs_contract());
        return;
    }
    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    wk_exec_lock(wk_graph_key());
    if (status.site != WK_SITE_OK || !current || current != wk_image.waiter.task ||
        !current->body_failed || wk_image.waiter.balance != WK_ROOT_ACTIVE ||
        wk_image.turn.incarnation != current->worker_id || wk_image.panicked)
        wk_image.local.fault = 1;
    else
        wk_image.panicked = 1;
    wk_exec_unlock(wk_graph_key());
}

static int wk_root_paid_locked(const WkRootTicketV2 *slot, const WkRootDomainV2 *domain,
                                WkU64 epoch) {
    const WkTask *t = slot->task;
    return epoch && slot->balance == WK_ROOT_PAID && !domain->fault &&
        wk_root_identity_locked(slot, domain, t, epoch) && t->done && t->body_finished &&
        !t->thread && !t->waiters && !t->children && !t->deadline_reason &&
        !t->child_failed && !t->child_cancelled;
}

/* The local owner can finish independently of service/other work. All
 * charges must be repaid by the authentic transfer points above. Keep
 * quiescence distinct from the caller's desired terminal result. */
static int wk_root_scope_quiet_locked(void) {
    WkU64 epoch = wk_image.target.epoch;
    return wk_image.phase == WK_PE_DRAIN && !wk_image.issuer &&
        !wk_image.local.outstanding && wk_image.posted == wk_image.applied &&
        wk_root_paid_locked(&wk_image.target, &wk_image.local, epoch) &&
        wk_root_paid_locked(&wk_image.waiter, &wk_image.local, epoch) &&
        wk_image.returned && wk_image.turn.ordinal == 1 &&
        wk_image.turn.incarnation == wk_image.waiter.task->worker_id;
}
