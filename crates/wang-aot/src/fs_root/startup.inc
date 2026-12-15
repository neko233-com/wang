/* Exclusive private Win64 FS program edge. The selected code object MUST
 * define one const image and generated main. No weak fallback, dynamic
 * registration, address-table entry, command-line switch or test owner.
 * The linker still has to prove image size, read-only section, role bytes
 * and both function relocations before this pair may be used. */
#if !defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) || defined(WANG_PRIVATE_FS_ROOT_OBJECT_V1)
#error "checked FS startup requires the exclusive private entry selector"
#endif

/* Source identity only: a strong, uncalled text symbol, never a grant.
 * The paired linker also pins the independently measured object bytes. */
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
#if !defined(WANG_FS_ROOT_LEDGER_INPUT_MARKER) || defined(WANG_FS_ROOT_INPUT_MARKER)
#error "observed FS entry requires its own marker and no ordinary marker"
#endif
void WANG_FS_ROOT_LEDGER_INPUT_MARKER(void) {}
#else
#ifndef WANG_FS_ROOT_INPUT_MARKER
#error "private FS entry requires the exact source/selector marker"
#endif
void WANG_FS_ROOT_INPUT_MARKER(void) {}
#endif

extern const FsRootProgramV1 wang_fs_root_image_v1;

/* Process-lifetime, sole root thread. A task failure is NOT an error of
 * main. In particular a registered Failed handle is still a real handle. */
static struct {
    int reported, closed;
    fs_i32 code;
} fs_root_return;

static fs_i32 fs_root_message(const char *ptr, fs_i64 len) {
    fs_write_to(FS_STD_ERROR, "wang: ", 6);
    fs_write_to(FS_STD_ERROR, ptr, (fs_size_t)len);
    fs_write_to(FS_STD_ERROR, "\n", 1);
    return 1;
}

static int fs_root_borrowed_locked(const FsRootGrantV1 *grant) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    return a->phase == FR_OPEN && a->image == &wang_fs_root_image_v1 &&
        grant && grant == a->borrow && a->thread == GetCurrentThreadId() &&
        grant->generation == a->generation;
}

/* Only a compiler-owned synchronous diagnostic slice. No message pointer
 * survives the call. The generated error edge returns the nonzero result
 * directly from body; no process-fatal helper or trapping fall-through. */
fs_i32 wang_fs_root_body_fault_v1(const FsRootGrantV1 *grant, const char *ptr, fs_i64 len) {
    wk_exec_lock(wk_graph_key());
    int first = fs_root_borrowed_locked(grant) && !fs_root_return.reported;
    if (first) fs_root_return.reported = 1;
    wk_exec_unlock(wk_graph_key());
    if (!first) return 1;
    if (!ptr || len < 0 || (fs_u64)len > 0xffffffffu) {
        static const char bad[] = "invalid checked root diagnostic";
        return fs_root_message(bad, sizeof(bad) - 1);
    }
    return fs_root_message(ptr, len);
}

static int fs_root_enabled(const FsRootGrantV1 *grant) {
    wk_exec_lock(wk_graph_key());
    int enabled = fs_root_borrowed_locked(grant) && !fs_root_return.reported;
    wk_exec_unlock(wk_graph_key());
    return enabled;
}

/* The inner operations recheck the exact owner, site, TLS and graph under
 * G. Zero here stops the generated body; it NEVER conveys a rollback right
 * over a handle, notification, frame or an accepted physical transfer. */
fs_i64 wang_fs_root_after_v1(const FsRootGrantV1 *grant, fs_i64 site, fs_i64 ms) {
    if (!fs_root_enabled(grant)) return 0;
    WkFsTimerV2 result = wk_fs_after_ms_v2(grant, site, ms);
    if (result.held) return 0;
    if (result.admission == WK_CALLER_OWNS || !result.task) {
        static const char msg[] = "cannot register deadline Task";
        (void)wang_fs_root_body_fault_v1(grant, msg, sizeof(msg) - 1);
        return 0;
    }
    return (fs_i64)(fs_size_t)result.task;
}

fs_i64 wang_fs_root_observe_v1(const FsRootGrantV1 *grant, fs_i64 site,
                                fs_resume_entry resume, fs_i64 target) {
    if (!fs_root_enabled(grant)) return 0;
    WkFsJoinV2 result = wk_fs_register_join_v2(grant, site, resume, target);
    if (result.held) return 0;
    if (result.admission == WK_CALLER_OWNS || !result.task) {
        static const char msg[] = "cannot register resumable Task";
        (void)wang_fs_root_body_fault_v1(grant, msg, sizeof(msg) - 1);
        return 0;
    }
    return (fs_i64)(fs_size_t)result.task;
}

/* A negative result must branch to the body error return BEFORE conversion
 * to Bool, even if the source discards the expression. Never retry it. */
fs_i64 wang_fs_root_cancel_v1(const FsRootGrantV1 *grant, fs_i64 site, fs_i64 target) {
    if (!fs_root_enabled(grant)) return -1;
    WkCancellation result = wk_fs_cancel_v2(grant, site, target);
    if (result.held) return -1;
    if (result.request == WK_REQUEST_APPLIED) return 1;
    if (result.request == WK_REQUEST_UNCHANGED) return 0;
    static const char msg[] = "cannot request deadline cancellation";
    (void)wang_fs_root_body_fault_v1(grant, msg, sizeof(msg) - 1);
    return -1;
}

/* Called only from the checked single-shot body of the active resume
 * thunk, NEVER its release control. A foreign thread cannot contaminate
 * an outstanding turn. For the actual physical receiver a TLS fault is
 * sticky custody, not an empty binding, cancellation or task failure. */
static WkTask *fs_root_worker_locked(void) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (wk_worker.phase != WK_WORKER_ATTACHED ||
        wk_worker.native_id != GetCurrentThreadId()) return 0;
    WkTask *current = 0;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || !current || current != a->waiter ||
        a->image != &wang_fs_root_image_v1 || a->f != FR_FLIGHT || !a->notice ||
        !wk_worker_matches_locked(WK_WORKER_ATTACHED, a->turn, wk_worker.handle) ||
        !fsra_member_locked(current) || current->worker_id != a->turn.incarnation ||
        current->thread != wk_worker.handle || !current->fallible ||
        current->body_finished || current->done) {
        wk_worker_hold_locked(status);
        return 0;
    }
    return current;
}

/* 0 continue, 1 unwind the real task, -1 stop on rejected/uncertain entry.
 * A worker error and a cancellation both unwind through generated cleanup;
 * the existing terminal commit, not this bit, determines the outcome. */
fs_i64 wang_fs_root_worker_stop_v1(void) {
    wk_exec_lock(wk_graph_key());
    WkTask *task = fs_root_worker_locked();
    int stop = task ? task->body_failed || wk_cancel_requested_locked(task) : -1;
    wk_exec_unlock(wk_graph_key());
    return stop;
}

/* Accept a checked Panic/guard message and unwind unconditionally. Never
 * forward a denied record to wang_fail or emit a second worker diagnostic. */
fs_i64 wang_fs_root_worker_fault_v1(const char *ptr, fs_i64 len) {
    wk_exec_lock(wk_graph_key());
    WkTask *task = fs_root_worker_locked();
    if (task && (len < 0 || (fs_u64)len > 0xffffffffu || (!ptr && len))) {
        wk_worker_hold_locked(wk_fs_contract());
        task = 0;
    }
    int first = task && !task->body_failed;
    if (first) task->body_failed = 1;
    wk_exec_unlock(wk_graph_key());
    if (!task) return -1;
    if (first) {
        fs_write_to(FS_STD_ERROR, "wang: task panic: ", 18);
        fs_write_to(FS_STD_ERROR, ptr, (fs_size_t)len);
        fs_write_to(FS_STD_ERROR, "\n", 1);
    }
    return 1;
}

/* Generated main must pass separately relocated function references and
 * &image.sites. The only strong anchor is the one armed before main. */
fs_i32 wang_fs_root_run_v1(FsRootBodyV1 body, fs_resume_entry resume,
                            const FsRootSitesV1 *sites) {
    FsRootGrantV1 local = {0};
    wk_exec_lock(wk_graph_key());
    int issued = fs_root_v1.image == &wang_fs_root_image_v1 &&
                 fsra_issue_locked(body, resume, sites, &local);
    wk_exec_unlock(wk_graph_key());
    if (!issued) return 1;

    fs_i32 code = body(&local);
    if (code && !fs_root_return.reported) {
        static const char failed[] = "checked task root body failed";
        (void)wang_fs_root_body_fault_v1(&local, failed, sizeof(failed) - 1);
    }
    int sealed;
    if (code || fs_root_return.reported) {
        if (!code) code = 1;
        sealed = wk_fs_revoke_error_v1(&local);
    } else {
        wk_exec_lock(wk_graph_key());
        sealed = fsra_revoke_locked(&local);
        wk_exec_unlock(wk_graph_key());
    }
    if (!sealed) return 1;

    FsRootBalanceV1 balance;
    do {
        balance = wk_root_reap_step_v1(&wang_fs_root_image_v1);
        if (balance == FR_WAIT) Sleep(1); /* outside G; no implicit time limit */
    } while (balance == FR_WAIT);
    if (balance != (code ? FR_ABORT_DRAINED : FR_SETTLED)) return 1;
    fs_root_return.code = code;
    fs_root_return.closed = 1;
    return code;
}

static fs_i32 fs_root_process_v1(void) {
    static const char init[] = "cannot initialize checked task root";
    static const char fault[] = "checked task root did not close";
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return fs_root_message(init, sizeof(init) - 1);
    wk_exec_lock(wk_graph_key());
    int armed = fsra_arm_locked(&wang_fs_root_image_v1);
    wk_exec_unlock(wk_graph_key());
    if (!armed) return fs_root_message(init, sizeof(init) - 1);

    /* The Win64 FS ABI is unchanged. Os.Args reads GetCommandLineW via
     * runtime_types.c, not these CRT placeholders. Only a matching
     * checked main can return the one verified result of this process. */
    fs_i32 code = main(0, (char **)0);
    if (!fs_root_return.closed || code != fs_root_return.code)
        return fs_root_message(fault, sizeof(fault) - 1);
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    /* closed + matching nonzero code already required FR_ABORT_DRAINED.
     * Only the intended fully drained prefix produced a snapshot. This
     * observation never selects the process result or the revoke path. */
    if (code == 1 && fs_root_return.reported && fsrl.snapshotted) fsrl_emit();
#else
    if (!code) fsrl_emit();
#endif
#endif
    return code;
}
