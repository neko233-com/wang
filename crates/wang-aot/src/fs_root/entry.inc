/* The checked root lends its grant only during one synchronous operation.
 * No user raw word, worker TLS value or callback can issue a grant.
 * None of these operations owns startup, grant revocation or the exit code. */
typedef struct {
    WkAdmission admission; /* only WK_CALLER_OWNS permits caller capture rollback */
    WkTask *task;          /* durable receipt iff taken, including Failed */
    WkStatus status;       /* not the task outcome or authority to retry */
    int held;              /* this post retained custody; not a drain predicate */
} WkFsJoinV2;

/* G held. The already charged N-only record keeps the exact original
 * lists. Zero stamp, no retained handle, no work, no physical proof,
 * no attempted turn. Never pass this record to a receiver. The same
 * quarantine latch also blocks any subsequent physical submissions. */
static void wk_fs_hold_post_locked_v2(WkFsCustodyV2 *post, WkStatus *status, int *held) {
    WkStatus fault = wk_fs_contract();
    post->kind = WK_FS_V2_HELD_BATCH;
    post->first = wk_first_status(*status, fault);
    post->next = wk_fs_quarantine_v2;
    wk_fs_quarantine_v2 = post;
    *status = post->first;
    *held = 1;
    wk_exec_note(fault);
}

/* Settle one already enrolled N-only post. No new authorization, no
 * acknowledgement when release/sweep or either list remains unsettled. */
static void wk_fs_end_post_v2(WkFsCustodyV2 *post, WkStatus *status, int *held) {
    wk_exec_lock(wk_graph_key());
    if (!wk_fs_outstanding_v2 || wk_fs_pending_v1(&post->pending) ||
        !fsra_posted_locked(post))
        wk_fs_hold_post_locked_v2(post, status, held);
    else
        --wk_fs_outstanding_v2;
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    /* Only the static error post has this identity. A lost or ambiguous
     * handoff set held above and did not pay the original charge. */
    if (post == &fs_root_abort_post && !*held && !fs_root_v1.request &&
        fs_root_v1.phase == FR_SEALED && fs_root_v1.returned == FR_BODY_ERROR &&
        fs_root_v1.prefix == FR_TF && fs_root_v1.c == FR_NO_CANCEL)
        fsrl_timer_locked(FRL_ABORT_PAID, fs_root_v1.service);
#endif
    wk_exec_unlock(wk_graph_key());
}

typedef enum {
    WK_FS_POST_UNPREPARE, WK_FS_POST_DISPOSE, WK_FS_POST_TRANSFERRED
} WkFsPostV2;

/* Hold an unaccepted transfer's original obligation, even if the record
 * that was just registered cannot be authenticated. No new physical work
 * can have entered under this G yet. Indexed waiters remain indexed. */
static WkFsPostV2 wk_fs_hold_first_locked(WkFsCustodyV2 *post, WkFrame *frame,
                                           WkFsJoinV2 *out) {
    if (!frame->target_link && !frame->dormant_link && !wk_batch_pending(&post->pending)) {
        post->pending.debt.source.frame = frame;
        post->pending.debt.admission = out->admission;
        post->pending.debt.failed = 1;
        post->pending.debt.phase = WK_DEBT_CAPTURED;
    }
    ++wk_fs_outstanding_v2;
    wk_fs_hold_post_locked_v2(post, &out->status, &out->held);
    return WK_FS_POST_UNPREPARE;
}

/* G held throughout registration and any immediate handoff. Reserve room
 * for both a real receiver and an unresolved former post after acceptance.
 * Neither is charged for a parked frame. No allocation on fault.
 * Only DISPOSE transfers the exclusive unlocked release-only right. */
static WkFsPostV2 wk_fs_first_locked_v2(const FsRootGrantV1 *grant, WkI64 site,
                                          WkFrame *frame, WkFsCustodyV2 *post,
                                          WkPrepared *prepared, WkFsJoinV2 *out) {
    if (!fsra_can_observe_locked(grant, site, frame) ||
        prepared->kind != WK_RESUME || prepared->node ||
        !post || wk_batch_pending(&post->pending) || wk_fs_quarantine_v2 ||
        wk_fs_outstanding_v2 > WK_FS_CUSTODY_LIMIT_V2 - 2u ||
        !wk_deadline_counts_locked() || fs_live_resume != 0 ||
        fs_pending_workers == 0x7fffffffffffffffll) {
        out->status = wk_fs_contract();
        return WK_FS_POST_UNPREPARE;
    }

    WkBatch *pending = &post->pending;
    out->admission = wk_take_join_locked(frame, 0, pending);
    if (out->admission == WK_CALLER_OWNS) {
        out->status = wk_fs_contract();
        return WK_FS_POST_UNPREPARE;
    }
    out->task = frame->task;
    if (!fsra_record_join_locked(grant, site, frame, out->admission, post))
        return wk_fs_hold_first_locked(post, frame, out);
    if (out->admission == WK_TAKEN_REJECTED) {
        ++wk_fs_outstanding_v2; /* no frame ticket, real release/publish debt */
        return WK_FS_POST_DISPOSE;
    }
    if (!wk_fs_pending_v1(pending)) return WK_FS_POST_UNPREPARE; /* parked by wk_take_join_locked */
    if (pending->ready != frame || frame->next || !wk_join_head_locked_v1(pending, 1) ||
        !wk_root_frame_locked(pending, frame))
        return wk_fs_hold_first_locked(post, frame, out);

    pending->ready = 0;
    WkWork work = {WK_RESUME, frame->task, frame};
    WkSubmission sent = wk_exec_submit_locked_v2(work, prepared, pending);
    out->status = sent.status;
    if (sent.accepted) {
        /* An unproved post-accept transfer still owns its actual thread.
         * The receiver retains that obligation; keep the former N as well. */
        if (sent.status.site != WK_SITE_OK) {
            ++wk_fs_outstanding_v2;
            wk_fs_hold_post_locked_v2(post, &out->status, &out->held);
        }
        return WK_FS_POST_TRANSFERRED;
    }
    if (out->status.site == WK_SITE_OK) out->status = wk_fs_contract();
    ++wk_fs_outstanding_v2; /* submit restored its own reservation on refusal */
    return WK_FS_POST_DISPOSE;
}

/* Inspect only the stable registry, never dereference target as an address.
 * The grant and the authenticated claim are rechecked before take. */
static WkFsJoinV2 wk_fs_register_join_v2(const FsRootGrantV1 *grant, WkI64 site,
                                          fs_resume_entry entry, WkI64 target) {
    WkFsJoinV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0};
    wk_exec_lock(wk_graph_key());
    int allowed = fsra_permit_locked(grant, site, 2) && fs_root_v1.f == FR_NO_F &&
        entry == fs_root_v1.image->resume && fsra_member_locked(fs_root_v1.timer) &&
        target == (WkI64)(WkU64)fs_root_v1.timer;
    wk_exec_unlock(wk_graph_key());
    if (!allowed) return out;

    WkPrepared prepared = {WK_NO_WORK, 0}; /* never borrow caller storage */
    out.status = wk_exec_prepare(WK_RESUME, &prepared);
    if (out.status.site != WK_SITE_OK) return out;
    void *record = 0, *storage = 0, *scratch = 0;
    out.status = wk_exec_alloc_zero(sizeof(WkTask), &record);
    if (out.status.site == WK_SITE_OK)
        out.status = wk_exec_alloc_zero(sizeof(WkFrame), &storage);
    if (out.status.site == WK_SITE_OK)
        out.status = wk_exec_alloc_zero(sizeof(WkFsCustodyV2), &scratch);

    WkFsPostV2 action = WK_FS_POST_UNPREPARE;
    WkFrame *frame = storage;
    WkFsCustodyV2 *post = scratch;
    if (out.status.site == WK_SITE_OK) {
        frame->task = record;
        frame->entry = entry;
        frame->sites = 1;
        frame->targets = 1ull << WANG_RESUME_SELECTOR_BITS;
        frame->slots[0] = target;
        wk_exec_lock(wk_graph_key());
        action = wk_fs_first_locked_v2(grant, site, frame, post, &prepared, &out);
        wk_exec_unlock(wk_graph_key());
    }
    if (action != WK_FS_POST_TRANSFERRED) wk_exec_unprepare(&prepared);
    if (out.admission == WK_CALLER_OWNS) {
        if (storage) wk_exec_free(storage);
        if (record) wk_exec_free(record);
    } else if (action == WK_FS_POST_DISPOSE) {
        wk_graph_note(out.status);
        if (wk_dispose_join(frame, out.admission, 1, &post->pending) != WK_TERM_UNRESOLVED)
            wk_drain_join_ready(&post->pending, wk_exec_submit_locked_v2);
        wk_fs_end_post_v2(post, &out.status, &out.held);
    }
    if (scratch && !out.held) wk_exec_free(scratch);
    return out;
}

/* The late path is a real false even if the service has exited. It does
 * not need an allocation. A failed allocation or lost race must recheck
 * the current terminal state before returning a resource error. */
static WkCancellation wk_fs_cancel_v2(const FsRootGrantV1 *grant, WkI64 site,
                                       WkI64 target) {
    WkCancellation out = {WK_REQUEST_REFUSED, wk_fs_contract(), 0};
    wk_exec_lock(wk_graph_key());
    FsRootCancelGateV1 gate = fsra_can_cancel_locked(grant, site, target);
    if (gate == FR_ALREADY) {
        out.request = fsra_cancel_locked(grant, site, target, 0);
        if (out.request == WK_REQUEST_UNCHANGED) out.status = wk_ok();
    }
    wk_exec_unlock(wk_graph_key());
    if (gate != FR_REQUESTABLE) return out;

    void *scratch = 0;
    out.status = wk_exec_alloc_zero(sizeof(WkFsCustodyV2), &scratch);
    WkFsCustodyV2 *post = scratch;
    int enrolled = 0;
    wk_exec_lock(wk_graph_key());
    gate = fsra_can_cancel_locked(grant, site, target);
    if (gate == FR_ALREADY) {
        out.request = fsra_cancel_locked(grant, site, target, 0);
        out.status = out.request == WK_REQUEST_UNCHANGED ? wk_ok() : wk_fs_contract();
    } else if (gate == FR_DENIED) {
        out.status = wk_fs_contract();
    } else if (post) {
        if (wk_fs_outstanding_v2 >= WK_FS_CUSTODY_LIMIT_V2) {
            out.status = wk_fault(WK_SITE_QUEUE, WK_INTERNAL, 0, 0);
        } else {
            ++wk_fs_outstanding_v2;
            out.request = fsra_cancel_locked(grant, site, target, post);
            enrolled = out.request == WK_REQUEST_APPLIED || out.request == WK_REQUEST_HELD;
            if (!enrolled) --wk_fs_outstanding_v2; /* unused reservation only */
            if (out.request == WK_REQUEST_REFUSED || out.request == WK_REQUEST_HELD)
                out.status = wk_fs_contract();
        }
    }
    wk_exec_unlock(wk_graph_key());
    if (enrolled) {
        if (out.request == WK_REQUEST_APPLIED)
            wk_drain_cancelled(&post->pending, out.request);
        wk_fs_end_post_v2(post, &out.status, &out.held);
    }
    if (scratch && !out.held) wk_exec_free(scratch);
    return out;
}

/* Sole failed-body edge. Same trusted root stack, no locks on entry or
 * return. Freeze/revoke first: even an allocation failure must not depend
 * on another allocation to request the timer or retain an unpaid suffix.
 * A successful result means only "sealed", never "drained".
 *
 * The process owner may stop only its registered, uncompleted timer, not
 * the waiter. A timer's Cancelled still delivers the existing Join(false).
 * This uses a distinct N owner, not the optional application Cancel site.
 * After a genuine source request or terminal race there is nothing to
 * submit. No receiver, disposal or wait is invoked while G is held. */
static int wk_fs_revoke_error_v1(FsRootGrantV1 *local) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    WkFsCustodyV2 *post = &fs_root_abort_post;
    wk_exec_lock(wk_graph_key());
    if (!fsra_seal_locked(local, FR_BODY_ERROR)) {
        wk_exec_unlock(wk_graph_key());
        return 0;
    }
    if (!a->timer || a->timer->done || a->c == FR_NOTIFIED) {
        wk_exec_unlock(wk_graph_key());
        return 1;
    }
    if ((a->prefix != FR_T && a->prefix != FR_TF) ||
        a->c != FR_NO_CANCEL || a->request || a->timer->requested ||
        !fsra_timer_origin_locked(a->timer, a->service) ||
        !wk_timer_queue_locked(a->service) ||
        wk_fs_outstanding_v2 >= WK_FS_CUSTODY_LIMIT_V2 ||
        post->kind != WK_FS_V2_IN_FLIGHT || post->next ||
        post->work.kind != WK_NO_WORK || post->retained || wk_batch_pending(&post->pending)) {
        (void)fsra_hold_locked(wk_fs_contract());
        wk_exec_unlock(wk_graph_key());
        return 0;
    }

#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    /* Same G from seal through the service/registry checks and request.
     * Require the already authenticated double index to still have its
     * single common head. No turn, claimed timer or physical worker yet.
     * Do not retain or dereference a frame to observe this boundary. */
    if (a->returned == FR_BODY_ERROR && a->prefix == FR_TF &&
        a->phase == FR_SEALED && !a->borrow && !local->generation &&
        !a->image->sites.has_cancel && a->admission == WK_TICKET_ADMITTED &&
        a->f == FR_PARKED && a->t == FR_TIMER &&
        a->notice == &wk_timer.claim.pending && wk_timer.claim.phase == WK_TIMER_EMPTY &&
        fs_deadline_active == 1 && fs_deadlines && fs_live_resume == 1 &&
        fs_pending_workers == 2 && !wk_fs_outstanding_v2 &&
        a->timer->waiters && a->timer->waiters == fs_dormant_resumes &&
        !a->turn.incarnation && !a->turn.ordinal && wk_worker_unused_locked())
        fsrl_timer_locked(FRL_REVOKED_PARKED, a->service);
#endif
    ++wk_fs_outstanding_v2;
    WkRequest request = wk_request_owned_locked(a->timer, 0, &post->pending);
    if (request == WK_REQUEST_REFUSED || request == WK_REQUEST_UNCHANGED) {
        /* Prechecked under the same G; inconsistent refusal did not take
         * the request and consumed no post. Never retry via a different owner. */
        --wk_fs_outstanding_v2;
        (void)fsra_hold_locked(wk_fs_contract());
        wk_exec_unlock(wk_graph_key());
        return 0;
    }
    a->request = &post->pending;
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    /* Not an application Cancel. G still protects this exact request. */
    if (request == WK_REQUEST_APPLIED && a->timer->requested && a->prefix == FR_TF &&
        a->request == &fs_root_abort_post.pending && a->c == FR_NO_CANCEL)
        fsrl_timer_locked(FRL_ABORT_APPLIED, a->service);
#endif
    wk_exec_unlock(wk_graph_key());

    int held = 0;
    WkStatus status = wk_ok();
    if (request == WK_REQUEST_APPLIED && wk_drain_cancelled(&post->pending, request)) {
        wk_fs_end_post_v2(post, &status, &held);
    } else {
        wk_exec_lock(wk_graph_key());
        (void)fsra_hold_locked(wk_fs_contract());
        wk_fs_hold_post_locked_v2(post, &status, &held);
        wk_exec_unlock(wk_graph_key());
    }
    return !held;
}
