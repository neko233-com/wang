/* One checked process owner. Thread resources are independent of the
 * logical graph; neither an empty queue nor an R receipt is an OS wait.
 * Only the selected pre-main owner's synchronous post-revoke call stack
 * may take a wait claim. The immutable image, original root thread, empty
 * worker TLS and generation are checks on that caller, NOT a way to
 * reconstruct authority. No lookup by TID, handle or user-supplied task.
 *
 * G protects every shared field. Only the claim owner drops G to wait.
 * A successful wait still must pass identical ownership checks before
 * the one close attempt. A failed/uncertain wait or close leaves the
 * original value for diagnosis in permanent HELD, never for reuse.
 */
static int wk_worker_matches_locked(WkWorkerPhase phase, WkStampV1 stamp, fs_handle handle) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    return (a->phase == FR_OPEN || a->phase == FR_SEALED) &&
        wk_worker.phase == phase && wk_worker.fault.site == WK_SITE_OK &&
        wk_worker.native_id && wk_worker.native_id != a->thread &&
        a->generation && wk_worker.generation == a->generation &&
        handle && handle == wk_worker.handle && handle != fs_deadline_thread &&
        stamp.incarnation >= 2 && stamp.ordinal == 1 &&
        wk_worker.stamp.incarnation == stamp.incarnation &&
        wk_worker.stamp.ordinal == stamp.ordinal &&
        a->turn.incarnation == stamp.incarnation && a->turn.ordinal == stamp.ordinal;
}

static void wk_worker_hold_locked(WkStatus status) {
    if (status.site == WK_SITE_OK) status = wk_fs_contract();
    wk_worker.phase = WK_WORKER_HELD;
    wk_worker.fault = wk_first_status(wk_worker.fault, status);
    (void)fsra_hold_locked(status);
}

/* An erroneous call by another thread does not spend the owner's right.
 * After a claim, failure to revalidate even one field is sticky. */
static int wk_root_owner_locked(const FsRootProgramV1 *image, WkU64 generation) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!image || a->image != image || !generation || a->generation != generation ||
        a->phase != FR_SEALED || a->borrow || a->thread != GetCurrentThreadId()) return 0;
    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current) return fsra_hold_locked(status);
    return 1;
}

/* G held on entry and return. A short timeout yields the *same* live
 * obligation. No polling deadline is interpreted as a successful exit. */
static WkWait wk_root_wait_locked(fs_handle handle) {
    wk_exec_unlock(wk_graph_key());
    WkWait observed = wk_wait_handle(handle, 1);
    wk_exec_lock(wk_graph_key());
    return observed;
}

/* LEFT was published by the authentic receiver under its last G, after
 * detach, SPENT, F release, N and return of the original posting record.
 * Never dereference a spent frame, task, TLS value or custody pointer. */
static void wk_root_wait_worker_locked(const FsRootProgramV1 *image, WkU64 generation) {
    if (wk_worker.phase != WK_WORKER_LEFT) return;
    fs_handle handle = wk_worker.handle;
    WkStampV1 stamp = wk_worker.stamp;
    if (fs_root_v1.f != FR_FRAME_PAID || fs_root_v1.notice ||
        !wk_worker_matches_locked(WK_WORKER_LEFT, stamp, handle)) {
        wk_worker_hold_locked(wk_fs_contract());
        return;
    }
    wk_worker.phase = WK_WORKER_JOINING;
    WkWait observed = wk_root_wait_locked(handle);
    if (observed.status.site != WK_SITE_OK || !wk_root_owner_locked(image, generation) ||
        !wk_worker_matches_locked(WK_WORKER_JOINING, stamp, handle) ||
        fs_root_v1.f != FR_FRAME_PAID || fs_root_v1.notice) {
        wk_worker_hold_locked(observed.status);
        return;
    }
    if (observed.tag == WK_TIMEOUT) {
        wk_worker.phase = WK_WORKER_LEFT;
        return;
    }
    if (observed.tag != WK_WOKEN) {
        wk_worker_hold_locked(wk_fs_contract());
        return;
    }
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_worker_locked(FRL_WORKER_SIGNAL, stamp);
#endif
    if (!CloseHandle(handle)) {
        wk_worker_hold_locked(wk_fs_last(WK_SITE_CLOSE));
        return;
    }
    wk_worker.handle = 0;
    wk_worker.phase = WK_WORKER_REAPED;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_worker_locked(FRL_WORKER_CLOSE, stamp);
#endif
}

/* A stopped service retains its own original handle. An event wake,
 * a task completion and the service's final graph unlock are NOT exit.
 * No access to an in-flight notification: only inspect after LEFT. */
static int wk_root_service_left_locked(WkTimerState state, WkU64 epoch, fs_handle handle) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    /* A failed first pulse can leave an actual generation to reap even
     * though no timer ticket was admitted. Its failure remains sticky. */
    if (a->t != FR_TIMER_PAID) return 0;
    if (a->service != epoch &&
        (a->service || wk_timer.first.site != WK_SITE_SIGNAL ||
         !fsra_member_locked(a->timer) || !a->timer->done || !a->timer->terminal_failed ||
         a->timer->deadline_reason != FS_DEADLINE_UNAVAILABLE)) return 0;
    return wk_timer.state == state && wk_timer.left_graph &&
        epoch && wk_timer.epoch == epoch && wk_timer.owner_generation == a->generation &&
        handle && handle == fs_deadline_thread && handle == wk_timer.thread &&
        handle != wk_worker.handle && !wk_timer.event && !fs_deadline_signal &&
        !wk_fs_service_join_uncertain && wk_fs_service_fault.site == WK_SITE_OK &&
        !fs_deadline_active && !fs_deadlines && wk_timer.claim.phase == WK_TIMER_EMPTY &&
        !wk_batch_pending(&wk_timer.claim.pending) && !wk_timer.rejected &&
        !wk_batch_pending(&wk_timer.rejection);
}

static void wk_root_hold_service_locked(WkStatus status) {
    if (status.site == WK_SITE_OK) status = wk_fs_contract();
    wk_fs_service_join_uncertain = 1;
    (void)wk_fs_service_fault_locked(status);
    (void)fsra_hold_locked(wk_timer_hold_locked(status));
}

static void wk_root_wait_service_locked(const FsRootProgramV1 *image, WkU64 generation) {
    if (wk_timer.state != WK_TIMER_LEFT) return;
    fs_handle handle = fs_deadline_thread;
    WkU64 epoch = wk_timer.epoch;
    if (!wk_root_service_left_locked(WK_TIMER_LEFT, epoch, handle)) {
        wk_root_hold_service_locked(wk_fs_contract());
        return;
    }
    wk_timer.state = WK_TIMER_JOINING;
    WkWait observed = wk_root_wait_locked(handle);
    if (observed.status.site != WK_SITE_OK || !wk_root_owner_locked(image, generation) ||
        !wk_root_service_left_locked(WK_TIMER_JOINING, epoch, handle)) {
        wk_root_hold_service_locked(observed.status);
        return;
    }
    if (observed.tag == WK_TIMEOUT) {
        wk_timer.state = WK_TIMER_LEFT;
        return;
    }
    if (observed.tag != WK_WOKEN) {
        wk_root_hold_service_locked(wk_fs_contract());
        return;
    }
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_timer_locked(FRL_SERVICE_SIGNAL, epoch);
#endif
    if (!CloseHandle(handle)) {
        wk_root_hold_service_locked(wk_fs_last(WK_SITE_CLOSE));
        return;
    }
    fs_deadline_thread = 0;
    wk_timer.thread = 0;
    wk_timer.state = WK_TIMER_REAPED; /* first service fault, if any, is still sticky */
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_timer_locked(FRL_SERVICE_CLOSE, epoch);
#endif
}

/* Called only by the authority's unique final transition after checking
 * the durable registry. A role that never acquired an OS thread needs a
 * real failed task; a blank slot is NOT a fabricated return. */
static int wk_root_exits_paid_locked(void) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!a->generation || !a->image || wk_worker.handle ||
        wk_worker.fault.site != WK_SITE_OK || fs_deadline_thread || wk_timer.thread ||
        wk_timer.event || fs_deadline_signal) return 0;
    /* An omitted stage needs no dummy Task, generation or
     * physical receipt. In contrast, any REGISTERED task without a
     * physical worker/service must still prove its own actual failure. */
    if (!a->waiter) {
        if (a->returned != FR_BODY_ERROR || (a->prefix != FR_EMPTY && a->prefix != FR_T) ||
            !wk_worker_unused_locked() || a->turn.incarnation || a->turn.ordinal)
            return 0;
    } else if (a->waiter->thread) {
        return 0;
    } else if (a->turn.incarnation) {
        if (wk_worker.phase != WK_WORKER_REAPED || wk_worker.generation != a->generation ||
            a->admission != WK_TICKET_ADMITTED || a->turn.incarnation < 2 ||
            wk_worker.stamp.incarnation != a->turn.incarnation || a->turn.ordinal != 1 ||
            wk_worker.stamp.ordinal != a->turn.ordinal ||
            a->waiter->worker_id != a->turn.incarnation) return 0;
    } else if (a->turn.ordinal || !wk_worker_unused_locked() ||
               (a->admission != WK_TAKEN_REJECTED && a->admission != WK_TICKET_ADMITTED) ||
               a->waiter->worker_id || !a->waiter->terminal_failed) return 0;
    if (!a->timer)
        return a->returned == FR_BODY_ERROR && a->prefix == FR_EMPTY &&
            !a->service && wk_timer.state == WK_TIMER_IDLE && !wk_timer.epoch &&
            !wk_timer.owner_generation && !wk_timer.left_graph;
    if (a->service)
        return wk_timer.state == WK_TIMER_REAPED && wk_timer.left_graph &&
            wk_timer.epoch == a->service && wk_timer.owner_generation == a->generation;
    return wk_timer.state == WK_TIMER_IDLE && !wk_timer.epoch && !wk_timer.owner_generation &&
        !wk_timer.left_graph && a->timer->terminal_failed && a->timer->deadline_reason;
}

/* No locks on entry or return. No callback here, no reset or replacement
 * worker. Each independent stopped role gets at most one wait per step.
 * FR_WAIT is not final. FR_HOLD is not a grant to retry an uncertain exit.
 * Only the authority can set SETTLED_ONCE, never the wait or close. */
static FsRootBalanceV1 wk_root_reap_step_v1(const FsRootProgramV1 *image) {
    wk_exec_lock(wk_graph_key());
    WkU64 generation = fs_root_v1.generation;
    FsRootBalanceV1 result = FR_HOLD;
    if (wk_root_owner_locked(image, generation)) {
        wk_root_wait_service_locked(image, generation);
        if (wk_root_owner_locked(image, generation)) {
            wk_root_wait_worker_locked(image, generation);
            result = fsra_balance_locked();
        }
    }
    wk_exec_unlock(wk_graph_key());
    return result;
}
