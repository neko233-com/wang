/* PRIVATE, generated-image test TU only. Not part of runtime.c, an alternate
 * scheduler, or a new user-language launcher. Only this PE's mainCRTStartup
 * issues the immutable, synchronous entry borrow. The checked program has
 * no pointer/host/indirect call, plugins, initializer or worker launch path
 * other than the two projections emitted by linker/wk1_generated.rs.
 *
 * This TU is a closed, one-shot process image. Identity here is provenance
 * of that direct call edge, not a security boundary against native code.
 * A number, an empty TLS read and a non-null task are NOT a root permit.
 */
#if !defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2) || WANG_PRIVATE_WK1_GENERATED_ROOT_V2 != 1 || \
    !defined(WANG_FREESTANDING) || !defined(_M_X64) || !defined(_MSC_VER) || \
    defined(WANG_WK1_HOSTED_X64) || defined(WANG_PRIVATE_SERIAL_I32_V1) || \
    defined(WANG_FS_OWNED_PACKET_V1) || defined(WANG_FS_CASE_V1) || \
    defined(WANG_FS_CASE_LINKED_V2) || defined(WANG_PRIVATE_TIMER_PROBE)
#error "isolated generated root only"
#endif

/* Four fixed relocations to the SAME freshly generated object. No callback
 * table, runtime name lookup, user argument or function-pointer cast. */
extern fs_resume_entry wang_wk1_expected_join_v2(void);
extern WkU64 wang_wk1_sites_v2(void);
extern WkI64 wang_wk1_duration_v2(void);
extern WkI64 wang_wk1_main_v2(const WkFsRootAttestationV2 *);

struct WkFsRootAttestationV2 {
    const WkFsRootAttestationV2 *self;
    fs_resume_entry entry;
    WkU64 sites; /* low 32: timer call, high 32: launch call; zero is a valid ID */
    WkI64 delay;
};

typedef enum {
    WK_PE_FRESH, WK_PE_OPEN, WK_PE_TIMER, WK_PE_JOIN, WK_PE_DRAIN, WK_PE_CLOSED
} WkImagePhase;

/* G. The stack borrow is unconditionally revoked before any wait; only
 * the two process-lifetime records and service generation survive it. */
static struct {
    const WkFsRootAttestationV2 *issuer;
    WkImagePhase phase;
    WkTask *target, *waiter;
    WkU64 generation;
} wk_image;

static int wk_image_pristine_locked(void) {
    return !fs_task_registry && !fs_dormant_resumes && !fs_live_resume &&
        !fs_pending_workers && fs_next_worker_id == 2 &&
        !wk_fs_custody_busy_locked_v2() && !fs_deadlines && !fs_deadline_active &&
        !fs_deadline_thread && !fs_deadline_signal && wk_timer.state == WK_TIMER_IDLE &&
        !wk_timer.epoch && !wk_timer.rejected && wk_timer.claim.phase == WK_TIMER_EMPTY &&
        !wk_image.target && !wk_image.waiter && !wk_image.generation;
}

static int wk_image_issuer_locked(const WkFsRootAttestationV2 *issuer, WkImagePhase phase) {
    return issuer && issuer == wk_image.issuer && wk_image.phase == phase &&
        issuer->self == issuer && issuer->entry && issuer->delay >= 0 &&
        issuer->delay <= 1000 && (WkU32)issuer->sites != (WkU32)(issuer->sites >> 32);
}

static int wk_image_source_locked(const WkFsJoinSourceV2 *source, WkImagePhase phase) {
    return source && !source->receiver && !source->incumbent && !source->borrow.live &&
        !source->borrow.stamp.incarnation && !source->borrow.stamp.ordinal &&
        wk_image_issuer_locked(source->root, phase);
}

static int wk_root_timer_locked_v2(const WkFsJoinSourceV2 *source, WkI64 delay) {
    return wk_image_source_locked(source, WK_PE_OPEN) &&
        delay == source->root->delay && wk_image_pristine_locked();
}

static void wk_root_record_timer_locked_v2(WkTask *task, WkU64 generation) {
    wk_image.target = task;
    wk_image.generation = generation; /* zero only for an uncharged rejection */
    wk_image.phase = WK_PE_TIMER;
}

/* Never consult a root stack or a worker's TLS from the service. */
static int wk_root_target_locked_v2(const WkTask *task, WkU64 epoch) {
    return wk_image.phase >= WK_PE_TIMER && wk_image.phase <= WK_PE_DRAIN &&
        task && task == wk_image.target && epoch == wk_image.generation &&
        !task->parent && wk_find_task_locked((WkI64)(WkU64)task) == task;
}

static int wk_root_join_locked_v2(const WkFsJoinSourceV2 *source, const WkFrame *frame) {
    return wk_image_source_locked(source, WK_PE_TIMER) &&
        wk_root_target_locked_v2(wk_image.target, wk_image.generation) &&
        (wk_image.generation ? wk_image.generation == wk_timer.epoch :
            (wk_image.target->done && wk_image.target->terminal_failed &&
             wk_image.target->deadline_reason != FS_DEADLINE_NONE)) &&
        fs_task_registry == wk_image.target && !wk_image.target->registry_next &&
        !wk_image.waiter && !fs_live_resume && !fs_dormant_resumes &&
        fs_pending_workers == (WkI64)fs_deadline_active && fs_deadline_active <= 1 &&
        wk_timer.state != WK_TIMER_HELD && !wk_fs_custody_busy_locked_v2() &&
        frame && frame->entry == source->root->entry && frame->sites == 1 &&
        frame->targets == (1ull << WANG_RESUME_SELECTOR_BITS) && !frame->edges &&
        frame->slots[0] == (WkI64)(WkU64)wk_image.target && !frame->slots[1] &&
        !frame->slots[2] && !frame->slots[3];
}

static void wk_root_record_join_locked_v2(WkTask *waiter) {
    wk_image.waiter = waiter;
    wk_image.phase = WK_PE_JOIN; /* before dispatch and before dropping G */
}

/* First generated Bind. Check the real TLS read and issuer separately;
 * before take, no other generated edge has the grant. Recheck all state
 * in the same G as take. Never return a synthetic task on refusal. */
WkI64 wang_wk1_after_v2(const WkFsRootAttestationV2 *issuer, WkI64 site, WkI64 delay) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK || current) return 0;
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
    wk_exec_lock(wk_graph_key());
    int allowed = wk_root_timer_locked_v2(&source, delay) && site == (WkU32)issuer->sites;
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

/* Second Bind. No lookup by a caller-selected address: compare the
 * generated local's word with the unique receipt before registration. */
WkI64 wang_wk1_launch_v2(const WkFsRootAttestationV2 *issuer, WkI64 site,
                         WkI64 target, fs_resume_entry entry) {
    WkTask *current = 0;
    if (wk_exec_current(&current).site != WK_SITE_OK || current) return 0;
    wk_exec_lock(wk_graph_key());
    int allowed = wk_image_issuer_locked(issuer, WK_PE_TIMER) &&
        site == (WkU32)(issuer->sites >> 32) && issuer->entry == entry &&
        wk_image.target && target == (WkI64)(WkU64)wk_image.target;
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return 0;
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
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
    int bound = status.site == WK_SITE_OK && current && current == wk_image.waiter &&
        (wk_image.phase == WK_PE_JOIN || wk_image.phase == WK_PE_DRAIN) &&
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

static int wk_image_completed_locked(const WkTask *task) {
    return task && task->done && task->body_finished && !task->terminal_failed &&
        !task->terminal_cancelled && !task->thread && !task->waiters && !task->children &&
        !task->parent && !task->deadline_reason && !task->detached;
}

/* One bounded, non-reusable test image. Logical completion alone is not
 * enough: a real timer service exit AND empty v2 physical/N custody are
 * required. An unresolved obligation or timeout fails this image; neither
 * grants disposal, retry, reclamation or an assertion of process quiet.
 * Worker return means the enrolled CloseHandle + N, not a thread join. */
static int wk_image_drain_locked(WkI64 result) {
    int issued = wk_image.phase == WK_PE_JOIN && wk_image.waiter &&
        result == (WkI64)(WkU64)wk_image.waiter;
    wk_image.issuer = 0;
    wk_image.phase = WK_PE_DRAIN;
    WkU64 start = wk_clock_ms();
    for (;;) {
        if (wk_timer.state == WK_TIMER_HELD || wk_fs_quarantine_v2 ||
            wk_clock_ms() - start >= 4000) return 0;
        if (wk_timer.state == WK_TIMER_LEFT) {
            if (!wk_timer.left_graph || !wk_timer.thread ||
                wk_timer.thread != fs_deadline_thread || wk_timer.epoch != wk_image.generation)
                return 0;
            /* Nonblocking observation of the original retained handle.
             * Only after it is signalled may the existing sole reaper
             * perform its normal join/CloseHandle under the same G. */
            fs_dword wait = WaitForSingleObject(wk_timer.thread, 0);
            if (wait == 0) {
                if (wk_timer_reap_locked().site != WK_SITE_OK) return 0;
            } else if (wait != 258u) {
                (void)wk_timer_hold_locked(wait == 0xffffffffu ?
                    wk_fs_last(WK_SITE_WAIT) : wk_fs_contract());
                return 0;
            }
        }
        if (!fs_pending_workers && !fs_live_resume && !fs_dormant_resumes &&
            !wk_fs_custody_busy_locked_v2() && !fs_deadline_active && !fs_deadlines &&
            wk_timer.state == WK_TIMER_IDLE && !fs_deadline_thread && !fs_deadline_signal)
            break;
        if (wk_exec_wait_locked(wk_graph_key(), 1).status.site != WK_SITE_OK) return 0;
    }
    int complete = issued && wk_image.generation && wk_image.generation == wk_timer.epoch &&
        wk_image.waiter == fs_task_registry && wk_image.waiter->registry_next == wk_image.target &&
        wk_image_completed_locked(wk_image.waiter) && wk_image_completed_locked(wk_image.target) &&
        !wk_image.target->registry_next && wk_image.waiter->worker_id == 2 &&
        fs_next_worker_id == 3 && wk_timer.first.site == WK_SITE_OK &&
        !wk_timer.rejected && wk_timer.claim.phase == WK_TIMER_EMPTY &&
        !wk_batch_pending(&wk_timer.claim.pending) && !wk_batch_pending(&wk_timer.rejection) &&
        !_InterlockedCompareExchange64(&wk_fs_notes[0].state, 0, 0);
    wk_image.phase = WK_PE_CLOSED;
    return complete;
}

void mainCRTStartup(void) {
    const WkFsRootAttestationV2 issuer = {
        &issuer, wang_wk1_expected_join_v2(), wang_wk1_sites_v2(), wang_wk1_duration_v2()
    };
    WkTask *current = 0;
    if (wk_exec_init().site != WK_SITE_OK ||
        wk_exec_current(&current).site != WK_SITE_OK || current) {
        ExitProcess(2);
        return;
    }
    wk_exec_lock(wk_graph_key());
    int open = wk_image.phase == WK_PE_FRESH && !wk_image.issuer &&
        wk_image_pristine_locked() && issuer.delay >= 0 && issuer.delay <= 1000 &&
        issuer.entry && (WkU32)issuer.sites != (WkU32)(issuer.sites >> 32);
    if (open) {
        wk_image.issuer = &issuer;
        wk_image.phase = WK_PE_OPEN;
    }
    wk_exec_unlock(wk_graph_key());
    if (!open) { ExitProcess(2); return; }
    /* Negative entry controls use no fabricated capability. Try missing
     * provenance and the OTHER real checked site while the registry is
     * empty. Require rejection and unchanged graph/service accounting. */
    int refused = !wang_wk1_after_v2(0, (WkU32)issuer.sites, issuer.delay) &&
        !wang_wk1_after_v2(&issuer, (WkU32)(issuer.sites >> 32), issuer.delay);
    wk_exec_lock(wk_graph_key());
    int unchanged = wk_image_issuer_locked(&issuer, WK_PE_OPEN) && wk_image_pristine_locked();
    wk_exec_unlock(wk_graph_key());
    WkI64 result = refused && unchanged ? wang_wk1_main_v2(&issuer) : 0;
    wk_exec_lock(wk_graph_key());
    int complete = wk_image_drain_locked(result);
    wk_exec_unlock(wk_graph_key());
    ExitProcess(complete ? 0u : 3u);
}
