/* Verification-only observation of actual checked ENTRY_V1 transitions.
 * G protects facts. This record owns no task, frame, handle, callback or
 * capability. Generation, epoch and turns are values, never emitted. */
#if !defined(WANG_FS_ROOT_ENTRY_V1) || (WANG_FS_ROOT_ENTRY_V1 + 0) != 1 || \
    !defined(WANG_PRIVATE_FS_ROOT_RETIRE_WITNESS_V1) || \
    (WANG_PRIVATE_FS_ROOT_RETIRE_WITNESS_V1 + 0) != 1
#error "root retirement witness requires exclusive checked ENTRY V1"
#endif

static struct {
    WkU64 generation, service;
    WkStampV1 worker;
    FsRootReturnV1 returned;
    unsigned char t_admit, f_admit, w_wait, w_close, s_wait, s_close;
    unsigned char t_debt, f_debt, r_debt, n_debt;
    unsigned char settled, inconsistent;
} fsrw;

static void fsrw_seal_locked(const FsRootAuthorityV1 *a) {
    if (fsrw.generation) {
        fsrw.inconsistent = 1;
        return;
    }
    if (a->phase != FR_SEALED || !a->generation || !a->image || a->borrow ||
        a->prefix != FR_TF || a->image->sites.has_cancel ||
        (a->returned != FR_BODY_OK && a->returned != FR_BODY_ERROR)) return;
    fsrw.generation = a->generation;
    fsrw.returned = a->returned;
    fsrw.t_admit = a->timer && a->service && a->service == wk_timer.epoch &&
        wk_timer.owner_generation == a->generation &&
        (a->t == FR_TIMER || a->t == FR_TIMER_PAID);
    fsrw.service = fsrw.t_admit ? a->service : 0;
    fsrw.f_admit = a->waiter && a->admission == WK_TICKET_ADMITTED &&
        a->f != FR_NO_F;
}

static int fsrw_same_turn(WkStampV1 a, WkStampV1 b) {
    return a.incarnation >= 2 && a.ordinal == 1 && a.incarnation == b.incarnation &&
        a.ordinal == b.ordinal;
}

/* Called only at the actual post-WK_WOKEN and successful Close edges,
 * after the original same-handle validation. The supplied stamp is a
 * checked value and does not carry a receiver or frame pointer. */
static void fsrw_worker_locked(WkU64 generation, WkStampV1 stamp, int closed) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!fsrw.generation) return;
    if (a->phase != FR_SEALED || generation != fsrw.generation ||
        a->generation != generation || wk_worker.generation != generation ||
        !fsrw_same_turn(stamp, a->turn) || !fsrw_same_turn(stamp, wk_worker.stamp) ||
        (!closed && (wk_worker.phase != WK_WORKER_JOINING || fsrw.w_wait)) ||
        (closed && (wk_worker.phase != WK_WORKER_REAPED || wk_worker.handle ||
            !fsrw.w_wait || fsrw.w_close || !fsrw_same_turn(stamp, fsrw.worker)))) {
        fsrw.inconsistent = 1;
        return;
    }
    if (closed) fsrw.w_close = 1;
    else {
        fsrw.worker = stamp;
        fsrw.w_wait = 1;
    }
}

/* A service event, timer delivery or inactive queue is not a physical
 * process-thread witness. These edges use only the already validated
 * current service epoch and actual owned wait/close results. */
static void fsrw_service_locked(WkU64 generation, WkU64 epoch, int closed) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!fsrw.generation) return;
    if (a->phase != FR_SEALED || generation != fsrw.generation ||
        a->generation != generation || !epoch || epoch != fsrw.service ||
        epoch != a->service || epoch != wk_timer.epoch ||
        wk_timer.owner_generation != generation ||
        (!closed && (wk_timer.state != WK_TIMER_JOINING || fsrw.s_wait)) ||
        (closed && (wk_timer.state != WK_TIMER_REAPED || wk_timer.thread ||
            fs_deadline_thread || !fsrw.s_wait || fsrw.s_close))) {
        fsrw.inconsistent = 1;
        return;
    }
    if (closed) fsrw.s_close = 1;
    else fsrw.s_wait = 1;
}

/* Snapshot live residual indicators, not a difference of event counts.
 * This call is behind the existing sole successful balance transition. */
static void fsrw_settled_locked(const FsRootAuthorityV1 *a) {
    if (!fsrw.generation || fsrw.inconsistent ||
        a->phase != FR_SETTLED_ONCE || a->generation != fsrw.generation ||
        a->returned != fsrw.returned || fsrw.settled) return;
    fsrw.t_debt = a->t != FR_TIMER_PAID || fs_deadline_active || fs_deadlines ||
        wk_timer.claim.phase != WK_TIMER_EMPTY || wk_timer.rejected;
    fsrw.f_debt = a->f != FR_FRAME_PAID || fs_live_resume || fs_dormant_resumes;
    fsrw.r_debt = wk_fs_outstanding_v2 || fs_pending_workers || wk_worker.handle;
    fsrw.n_debt = a->notice || a->request || wk_batch_pending(&fs_root_abort_post.pending) ||
        wk_batch_pending(&wk_timer.claim.pending) || wk_batch_pending(&wk_timer.rejection);
    fsrw.settled = 1;
}

/* Sole root outside G, after verified main/return agreement and settlement.
 * Missing observer facts cannot extend a wait, change cleanup, alter the
 * diagnostic or change an exit code. The harness, not the runtime, judges. */
static void fsrw_emit(void) {
    if (!fsrw.settled || fsrw.inconsistent) return;
    char line[] = "FRW1:A=..,W=..,S=..,D=....,E=.\n";
    const unsigned char facts[] = {
        fsrw.t_admit, fsrw.f_admit, fsrw.w_wait, fsrw.w_close,
        fsrw.s_wait, fsrw.s_close, fsrw.t_debt, fsrw.f_debt,
        fsrw.r_debt, fsrw.n_debt, fsrw.returned == FR_BODY_ERROR ? 2 : 1,
    };
    unsigned j = 0;
    for (unsigned i = 0; i < sizeof(line) - 1; ++i)
        if (line[i] == '.' && j < sizeof(facts)) line[i] = (char)('0' + facts[j++]);
    fs_write_to(FS_STD_ERROR, line, sizeof(line) - 1);
}
