/* INACTIVE WK1, ordinary FS captured Join only. After the exact a668f5a
 * custody adapter and 6ca23c2 single invocation/notification kernel.
 * No exported symbol, fallback registration, legacy thread or new TLS.
 *
 * The trusted call edge must carry the actual FS v2 receiver's private
 * stack borrow AND its enrolled original custody record synchronously
 * through the checked callback. Never materialize these from a task ID,
 * captures, TLS, worker ID, a handle or a pointer supplied by Wang.
 * Today's three-argument thunk has no such carrier. No caller is wired.
 * The isolated generated-image TU can additionally issue one checked
 * root. This is a distinct process-entry role, not a worker exception.
 */
#if !defined(WANG_FREESTANDING) || defined(WANG_WK1_HOSTED_X64) || \
    !defined(_WIN64) || !defined(_MSC_VER) || !defined(_M_X64) || \
    defined(WANG_PRIVATE_SERIAL_I32_V1) || defined(WANG_FS_OWNED_PACKET_V1) || \
    defined(WANG_FS_CASE_V1) || defined(WANG_FS_CASE_LINKED_V2)
#error "WK1 FS admission requires ordinary freestanding Win64 x64 MSVC"
#endif

typedef struct WkFsRootAttestationV2 WkFsRootAttestationV2;
typedef struct {
    const WkFsRootAttestationV2 *root; /* only in the explicit generated TU; never mixed */
    const WkReceiverV1 *receiver;
    WkBorrowV1 borrow;
    const WkFsCustodyV2 *incumbent;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    WkI64 root_site; /* direct checked Bind, not an address */
#endif
} WkFsJoinSourceV2;

#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
/* Only the isolated entry issues a grant. No root borrow in T or F. */
static int wk_root_join_locked_v2(const WkFsJoinSourceV2 *, const WkFrame *);
static void wk_root_record_join_locked_v2(WkTask *, WkAdmission);
static int wk_root_cancel_locked_v2(const WkFsJoinSourceV2 *, WkTask *);
static void wk_root_applied_locked_v2(WkTask *);
static void wk_root_record_denial_locked_v2(const WkFsJoinSourceV2 *, WkTask *);
#endif

typedef struct {
    WkAdmission admission; /* only WK_CALLER_OWNS permits caller capture rollback */
    WkTask *task;          /* durable receipt iff taken, including Failed */
    WkStatus status;       /* not the task outcome or authority to retry */
    int cancelled;         /* genuine parent request observed BEFORE take */
    int held;              /* this post retained custody; not a drain predicate */
} WkFsJoinV2;

/* G held. current is a fresh successful read on this same stack with no
 * callback in between. A consumed delivery is now WAITING: require the
 * actual CLAIMED state, not a second claim or a test for a ready frame.
 * The physical owner has already moved work into this receiver; its
 * original R/N record must stay empty and untouched during nested launch.
 */
static int wk_fs_join_source_locked_v2(const WkFsJoinSourceV2 *source, WkTask *current) {
    if (!source || source->root || !current || !source->incumbent ||
        !wk_turn_matches_v1(source->receiver, source->borrow, WK_V1_CLAIMED))
        return 0;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (source->root_site) return 0;
#endif
    const WkReceiverV1 *r = source->receiver;
    const WkFsCustodyV2 *owner = source->incumbent;
    return current == r->work.task &&
        wk_find_task_locked((WkI64)(WkU64)current) == current &&
        r->live->path == WK_V1_AFTER_CLAIM && !r->live->pending &&
        r->live->first.site == WK_SITE_OK && r->live->cleanup.site == WK_SITE_OK &&
        wk_turn_record_locked_v1(r, 1, 0) && current->fallible &&
        !current->body_failed && !current->ctx && !current->entry && !current->tok &&
        wk_fs_outstanding_v2 && owner->kind == WK_FS_V2_IN_FLIGHT && !owner->next &&
        owner->stamp.incarnation == r->worker_id && owner->stamp.ordinal == 1 &&
        r->worker_id < fs_next_worker_id && owner->proof == WK_V1_NO_PROOF &&
        owner->observation == WK_FS_V2_UNCONFIRMED &&
        owner->retained == r->thread && owner->pc == r->pc &&
        owner->delivery == r->delivery && owner->work.kind == WK_NO_WORK &&
        !owner->work.task && !owner->work.frame && !owner->entry &&
        !wk_fs_pending_v1(&owner->pending);
}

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
    if (!wk_fs_outstanding_v2 || wk_fs_pending_v1(&post->pending))
        wk_fs_hold_post_locked_v2(post, status, held);
    else
        --wk_fs_outstanding_v2;
    wk_exec_unlock(wk_graph_key());
}

typedef enum {
    WK_FS_POST_UNPREPARE, WK_FS_POST_DISPOSE, WK_FS_POST_TRANSFERRED
} WkFsPostV2;

/* G held throughout the first arm and any immediate transfer. Exactly
 * one spare custody credit is required before take. This gate excludes
 * all other writers: that credit can become either the actual receiver
 * record (by submit_v2 itself) OR one outstanding N-only disposition,
 * never both. A parked frame spends neither. No allocation on fault.
 * Only DISPOSE transfers the exclusive unlocked release-only right. */
static WkFsPostV2 wk_fs_first_locked_v2(const WkFsJoinSourceV2 *source, WkTask *current,
                                         WkFrame *frame, WkFsCustodyV2 *post,
                                         WkPrepared *prepared, WkFsJoinV2 *out) {
    int authorized = fs_live_resume >= 1 && wk_fs_join_source_locked_v2(source, current);
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (source && source->root)
        authorized = !current && wk_root_join_locked_v2(source, frame);
#endif
    if (!authorized || prepared->kind != WK_RESUME || prepared->node ||
        fs_live_resume > WANG_MAX_RESUMABLE_TASKS ||
        fs_pending_workers < fs_live_resume || fs_pending_workers == 0x7fffffffffffffffll) {
        out->status = wk_fs_contract();
        return WK_FS_POST_UNPREPARE;
    }
    if (wk_cancel_requested_locked(current)) {
        out->cancelled = 1;
        return WK_FS_POST_UNPREPARE;
    }
    if (wk_fs_quarantine_v2 || wk_fs_outstanding_v2 >= WK_FS_CUSTODY_LIMIT_V2) {
        out->status = wk_fault(WK_SITE_QUEUE, WK_INTERNAL, 0, 0);
        return WK_FS_POST_UNPREPARE;
    }

    WkTask *task = frame->task;
    WkBatch *pending = &post->pending;
    out->admission = wk_take_join_locked(frame, current, pending);
    if (out->admission == WK_CALLER_OWNS) {
        out->status = wk_fs_contract();
        return WK_FS_POST_UNPREPARE;
    }
    out->task = task;
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
    if (source->root) wk_root_record_join_locked_v2(task, out->admission);
#endif
    if (out->admission == WK_TAKEN_REJECTED) {
        ++wk_fs_outstanding_v2; /* no frame ticket, real release/publish debt */
        return WK_FS_POST_DISPOSE;
    }
    if (!wk_fs_pending_v1(pending)) return WK_FS_POST_UNPREPARE; /* parked by wk_take_join_locked */
    if (pending->ready != frame || frame->next || !wk_join_head_locked_v1(pending, 1)) {
        ++wk_fs_outstanding_v2;
        wk_fs_hold_post_locked_v2(post, &out->status, &out->held);
        return WK_FS_POST_UNPREPARE;
    }

    pending->ready = 0;
    WkWork work = {WK_RESUME, task, frame};
    WkSubmission sent = wk_exec_submit_locked_v2(work, prepared);
    out->status = sent.status;
    if (sent.accepted) return WK_FS_POST_TRANSFERRED; /* no further access to T/F or prepared */
    if (out->status.site == WK_SITE_OK) out->status = wk_fs_contract();
    ++wk_fs_outstanding_v2; /* submit restored its own reservation on refusal */
    return WK_FS_POST_DISPOSE;
}

/* No gates on entry/exit. Only a checked ordinary generated entry, four
 * already evaluated words and their genuine retained owners. Shape is
 * necessary, never a substitute for that compiler-side proof. Independently
 * reserve the initial posting scratch before publication: rejection can
 * finish a real task and synchronously produce further notifications.
 * Initial scratch is NOT a physical lease or the parent's R/N record. */
static WkFsJoinV2 wk_fs_register_join_v2(const WkFsJoinSourceV2 *source,
                                          fs_resume_entry entry, WkI64 sites,
                                          WkU64 targets, WkU64 edges, const WkI64 *captures) {
    WkFsJoinV2 out = {WK_CALLER_OWNS, 0, wk_fs_contract(), 0, 0};
    if (!source || !entry || !captures) return out;
    if (source->root) {
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
        if (source->incumbent || source->receiver || source->borrow.live ||
            source->borrow.stamp.incarnation || source->borrow.stamp.ordinal) return out;
        /* The exact live issuer, grant, target and entry are all checked
         * under G immediately before take, NOT inferred from this shape. */
#else
        return out;
#endif
    } else if (!source->incumbent ||
               !wk_turn_matches_v1(source->receiver, source->borrow, WK_V1_CLAIMED))
        return out;

    if (wk_resume_plan(sites, targets, edges, captures) != WK_CAPTURED_PLAN) return out;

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
        frame->sites = (WkU32)sites;
        frame->targets = targets;
        frame->edges = edges;
        for (unsigned i = 0; i < WANG_RESUME_CAPTURES; ++i)
            frame->slots[i] = captures[i];
        WkTask *current = 0;
        out.status = wk_exec_current(&current);
        if (out.status.site == WK_SITE_OK) {
            wk_exec_lock(wk_graph_key());
            action = wk_fs_first_locked_v2(source, current, frame, post, &prepared, &out);
            wk_exec_unlock(wk_graph_key());
        }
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

/* Same synchronous checked callback as registration. Requires a genuine
 * registered task OR borrowed, executor-issued same-mode token. Reserve
 * N-only custody BEFORE accepting cancellation, independently of parent R.
 * No root authority, physical transfer or token ownership is inferred. */
static WkCancellation wk_fs_cancel_v2(const WkFsJoinSourceV2 *source,
                                      WkTask *task, WkI64 token) {
    WkCancellation out = {WK_REQUEST_REFUSED, wk_fs_contract(), 0};
    if (!source) return out;
    if (source->root) {
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
        if (!task || token || source->incumbent || source->receiver || source->borrow.live ||
            source->borrow.stamp.incarnation || source->borrow.stamp.ordinal) return out;
#else
        return out;
#endif
    } else if (!source->incumbent ||
        !wk_turn_matches_v1(source->receiver, source->borrow, WK_V1_CLAIMED))
        return out;
    void *scratch = 0;
    out.status = wk_exec_alloc_zero(sizeof(WkFsCustodyV2), &scratch);
    if (out.status.site != WK_SITE_OK) return out;
    WkFsCustodyV2 *post = scratch;
    WkTask *current = 0;
    int enrolled = 0;
    out.status = wk_exec_current(&current);
    if (out.status.site == WK_SITE_OK) {
        wk_exec_lock(wk_graph_key());
        int authorized = wk_fs_join_source_locked_v2(source, current);
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
        if (source->root && !current) {
            authorized = wk_root_cancel_locked_v2(source, task);
            if (!authorized) wk_root_record_denial_locked_v2(source, task);
        }
#endif
        if (!authorized)
            out.status = wk_fs_contract();
        else if (wk_fs_quarantine_v2 || wk_fs_outstanding_v2 >= WK_FS_CUSTODY_LIMIT_V2)
            out.status = wk_fault(WK_SITE_QUEUE, WK_INTERNAL, 0, 0);
        else {
            ++wk_fs_outstanding_v2;
            enrolled = 1;
            out.request = wk_request_owned_locked(task, token, &post->pending);
#if defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2)
            if (source->root && out.request == WK_REQUEST_APPLIED)
                wk_root_applied_locked_v2(task);
#endif
            if (out.request == WK_REQUEST_REFUSED || out.request == WK_REQUEST_HELD)
                out.status = wk_fs_contract();
        }
        wk_exec_unlock(wk_graph_key());
    }
    if (enrolled) {
        if (out.request == WK_REQUEST_APPLIED)
            wk_drain_cancelled(&post->pending, out.request);
        wk_fs_end_post_v2(post, &out.status, &out.held);
    }
    if (!out.held) wk_exec_free(scratch);
    return out;
}
