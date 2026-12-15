/* PRIVATE, generated-image test TU only. Not part of runtime.c, an alternate
 * scheduler, or a new user-language launcher. Only this PE's mainCRTStartup
 * issues the immutable, synchronous entry borrow. The checked program has
 * no pointer/host/indirect call, plugins, initializer or worker launch path
 * other than the projections emitted by linker/wk1_generated.rs.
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

/* All six definitions in the same newly generated object. No callback
 * resolver, command-line switch, bivalent runtime or old launcher. */
extern fs_resume_entry wang_wk1_expected_join_v2(void);
extern WkU64 wang_wk1_sites_v2(void);
extern WkI64 wang_wk1_duration_v2(void);
extern WkI64 wang_wk1_main_v2(const WkFsRootAttestationV2 *);

extern WkU64 wang_wk1_side_sites_v2(void);
extern WkI64 wang_wk1_side_delay_v2(void);

/* Test-only witness values, NOT the state machine and never admission
 * authority. Receipts copy values from completed transitions under G;
 * real tasks stay in the same registry through teardown. */
static struct {
    int parked, denied, released, natural;
    int cancelled, failed, panicked, receiver_rn;
    WkI64 pending_at_release, pending_final;
    WkU64 generation;
    WkStampV1 turn;
    unsigned local_debt, external_debt;
} wk_trace;

static int wk_probe_parked_locked(const WkFsRootAttestationV2 *issuer,
                                  WkTask *target, WkTask *peer) {
    WangDeadline *head = fs_deadlines;
    return wk_root_parked_locked(issuer) && target == wk_image.target.task &&
        wk_root_identity_locked(&wk_image.peer, &wk_image.process, peer, wk_image.target.epoch) &&
        wk_image.peer.site == (WkU32)issuer->side_sites &&
        wk_image.peer.balance == WK_ROOT_ACTIVE && wk_image.process.outstanding == 1 &&
        !wk_image.process.fault && target != peer && !peer->requested &&
        !peer->waiters && !peer->body_finished && fs_live_resume == 1 &&
        fs_pending_workers == 3 && fs_deadline_active == 2 && !wk_fs_custody_busy_locked_v2() &&
        wk_timer.claim.phase == WK_TIMER_EMPTY && wk_timer.first.site == WK_SITE_OK &&
        head && head->next && !head->next->next && ((FsDeadline *)head)->task == peer &&
        ((FsDeadline *)head->next)->task == target &&
        head->due_ms < head->next->due_ms && wk_clock_ms() < head->due_ms;
}

/* The wrong handle is another live AfterMs result in the VERY SAME
 * generation, not a null/recycled pointer or a fake token. Both attempts
 * have the same valid checked Cancel site and actual borrowed issuer.
 * This deliberately calls the lower gateway, not the raw-word guard. */
void wang_wk1_verify_owner_v2(const WkFsRootAttestationV2 *issuer, WkI64 site,
                               WkI64 target_word, WkI64 peer_word) {
    WkFsJoinSourceV2 source = {0};
    source.root = issuer;
    source.root_site = site;
    wk_exec_lock(wk_graph_key());
    WkTask *target = wk_image.target.task, *peer = wk_image.peer.task;
    int parked = !wk_trace.parked && !wk_trace.denied && !wk_image.denied_peer &&
        target_word == (WkI64)(WkU64)target && peer_word == (WkI64)(WkU64)peer &&
        wk_probe_parked_locked(issuer, target, peer) &&
        wk_root_cancel_locked_v2(&source, target) && !wk_root_cancel_locked_v2(&source, peer);
    if (parked) {
        wk_trace.parked = 1;
        wk_trace.generation = wk_image.target.epoch;
    }
    wk_exec_unlock(wk_graph_key());
    if (!parked) return;
    WkCancellation wrong = wk_fs_cancel_v2(&source, peer, 0);
    wk_exec_lock(wk_graph_key());
    wk_trace.denied = wrong.request == WK_REQUEST_REFUSED && !wrong.held &&
        wrong.status.site == WK_SITE_CONTRACT && wk_image.denied_peer == &wk_image.peer &&
        wk_image.denied_epoch == wk_trace.generation && wk_image.denied_site == site &&
        wk_trace.generation == wk_image.target.epoch &&
        wk_probe_parked_locked(issuer, target, peer) && wk_root_cancel_locked_v2(&source, target);
    wk_exec_unlock(wk_graph_key());
}

static int wk_probe_local_locked(void) {
    if (!wk_root_scope_quiet_locked()) return 0;
    WkTask *target = wk_image.target.task, *waiter = wk_image.waiter.task;
    if (!wk_image.peer.task)
        return !target->requested && !target->terminal_failed && !target->terminal_cancelled &&
            !waiter->terminal_failed && !waiter->terminal_cancelled && !wk_image.panicked &&
            wk_image.delivery == FS_RESUME_COMPLETED;
    /* A real terminal Cancelled delivered false to a healthy waiter. That
     * waiter then failed through its own generated panic edge. No receipt
     * substitutes one status for the other. Observe another owner live. */
    WkTask *peer = wk_image.peer.task;
    return wk_trace.parked && wk_trace.denied && wk_image.applied && wk_image.posted &&
        wk_trace.generation == wk_image.target.epoch && wk_image.panicked &&
        target->requested && target->terminal_cancelled && !target->terminal_failed &&
        !target->body_failed && wk_image.delivery == FS_RESUME_CANCELLED &&
        !waiter->requested && !waiter->terminal_cancelled && waiter->terminal_failed &&
        waiter->body_failed && !wk_fs_custody_busy_locked_v2() &&
        !fs_live_resume && !fs_dormant_resumes && fs_pending_workers == 1 &&
        wk_root_identity_locked(&wk_image.peer, &wk_image.process, peer, wk_trace.generation) &&
        wk_image.process.outstanding == 1 && !wk_image.process.fault &&
        wk_image.peer.balance == WK_ROOT_ACTIVE && !peer->requested && !peer->done &&
        fs_deadline_active == 1 && wk_timer_queue_locked(wk_trace.generation) &&
        wk_timer.claim.phase == WK_TIMER_EMPTY && fs_deadlines && !fs_deadlines->next &&
        ((FsDeadline *)fs_deadlines)->task == peer && wk_clock_ms() < fs_deadlines->due_ms;
}

/* Logical local quiet is checked BEFORE the image-level drain. Never
 * let a lack of progress, a service thread exit or global zero substitute
 * for the local terminal ledger. No recovery authority on any error.
 * The physical receiver's R certifies CloseHandle + N, not a thread join. */
static int wk_image_drain_locked(WkI64 result, int scoped) {
    int issued = wk_image.phase == (scoped ? WK_PE_REQUEST : WK_PE_JOIN) &&
        wk_image.waiter.task && result == (WkI64)(WkU64)wk_image.waiter.task;
    wk_image.issuer = 0; /* retire borrow even on a failed admission */
    wk_image.phase = WK_PE_DRAIN;
    WkU64 start = wk_clock_ms();
    for (;;) {
        if (wk_timer.state == WK_TIMER_HELD || wk_fs_quarantine_v2 ||
            wk_clock_ms() - start >= 4000) return 0;
        if (!wk_trace.released && wk_root_scope_quiet_locked()) {
            if (!issued || !wk_probe_local_locked()) return 0;
            wk_trace.pending_at_release = fs_pending_workers;
            /* Only independently verified registry records, under G.
             * Never inspect the old worker's transferred T/F aliases. */
            wk_trace.cancelled = wk_image.target.task->terminal_cancelled;
            wk_trace.failed = wk_image.waiter.task->terminal_failed;
            wk_trace.panicked = wk_image.panicked;
            wk_trace.receiver_rn = wk_image.returned;
            wk_trace.turn = wk_image.turn;
            wk_trace.local_debt = wk_image.local.outstanding;
            wk_trace.external_debt = wk_image.process.outstanding;
            wk_trace.released = 1;
        }
        if (wk_timer.state == WK_TIMER_LEFT) {
            if (!wk_timer.left_graph || !wk_timer.thread ||
                wk_timer.thread != fs_deadline_thread || wk_timer.epoch != wk_image.target.epoch)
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
    WkTask *target = wk_image.target.task, *peer = wk_image.peer.task, *waiter = wk_image.waiter.task;
    if (!issued || !wk_trace.released || !wk_root_scope_quiet_locked() ||
        wk_image.target.epoch != wk_timer.epoch || waiter != fs_task_registry ||
        waiter->registry_next != (scoped ? peer : target) || target->registry_next ||
        waiter->worker_id != 2 || fs_next_worker_id != 3 || wk_timer.first.site != WK_SITE_OK ||
        wk_timer.rejected || wk_timer.claim.phase != WK_TIMER_EMPTY ||
        wk_batch_pending(&wk_timer.claim.pending) || wk_batch_pending(&wk_timer.rejection) ||
        _InterlockedCompareExchange64(&wk_fs_notes[0].state, 0, 0) ||
        wk_image.process.outstanding || wk_image.process.fault) return 0;
    if (scoped) {
        wk_trace.natural = wk_root_paid_locked(&wk_image.peer, &wk_image.process, wk_trace.generation) &&
            peer->registry_next == target && !peer->requested && !peer->terminal_failed &&
            !peer->terminal_cancelled && !peer->body_failed && !peer->worker_id;
        if (!wk_trace.natural) return 0;
    }
    wk_trace.pending_final = fs_pending_workers;
    wk_image.phase = WK_PE_CLOSED;
    return 1;
}

/* Output after G release. Every value is from an observed predicate or
 * a completed authoritative receipt, never a predicted status string. */
#define WK_PRINT_OBSERVATION(label, value) do { \
    fs_write(label "=", sizeof(label)); wang_println_int((fs_i64)(value)); \
} while (0)
static void wk_print_observation(void) {
    WK_PRINT_OBSERVATION("service", wk_trace.generation);
    WK_PRINT_OBSERVATION("parked", wk_trace.parked);
    WK_PRINT_OBSERVATION("other_refused", wk_trace.denied);
    WK_PRINT_OBSERVATION("applied", wk_image.applied);
    WK_PRINT_OBSERVATION("cancel_post", wk_image.posted);
    WK_PRINT_OBSERVATION("cancelled", wk_trace.cancelled);
    WK_PRINT_OBSERVATION("panic", wk_trace.panicked);
    WK_PRINT_OBSERVATION("failed", wk_trace.failed);
    WK_PRINT_OBSERVATION("receiver", wk_trace.turn.incarnation);
    WK_PRINT_OBSERVATION("turn", wk_trace.turn.ordinal);
    WK_PRINT_OBSERVATION("receiver_rn", wk_trace.receiver_rn);
    WK_PRINT_OBSERVATION("scope_debt", wk_trace.local_debt);
    WK_PRINT_OBSERVATION("peer_debt", wk_trace.external_debt);
    WK_PRINT_OBSERVATION("pending_at_release", wk_trace.pending_at_release);
    WK_PRINT_OBSERVATION("peer_natural", wk_trace.natural);
    WK_PRINT_OBSERVATION("peer_final_debt", wk_image.process.outstanding);
    WK_PRINT_OBSERVATION("pending_final", wk_trace.pending_final);
}
#undef WK_PRINT_OBSERVATION

void mainCRTStartup(void) {
    const WkFsRootAttestationV2 issuer = {
        &issuer, wang_wk1_expected_join_v2(), wang_wk1_sites_v2(), wang_wk1_duration_v2(),
        wang_wk1_side_sites_v2(), wang_wk1_side_delay_v2()
    };
    WkTask *current = 0;
    if (wk_exec_init().site != WK_SITE_OK ||
        wk_exec_current(&current).site != WK_SITE_OK || current) {
        ExitProcess(2);
        return;
    }
    wk_exec_lock(wk_graph_key());
    int open = wk_image.phase == WK_PE_FRESH && !wk_image.issuer &&
        wk_image_pristine_locked() && wk_image_schema(&issuer);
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
    int complete = wk_image_drain_locked(result, issuer.side_delay != 0);
    wk_exec_unlock(wk_graph_key());
    if (complete && issuer.side_delay) wk_print_observation();
    ExitProcess(complete ? 0u : 3u);
}
