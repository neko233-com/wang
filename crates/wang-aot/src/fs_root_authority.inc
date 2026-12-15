/* Checked, single-use Win64 FS authority. Private FS translation unit.
 * One translation unit with the actual captured-Join graph, FS custody v2
 * and deadline service. The caller owns G throughout each *_locked call.
 * No callbacks, handle operations, graph-counter writes or queue replicas.
 * Validation before take is read-only. After a take, a failed receipt is
 * a hard custody fault: the caller must retain its ORIGINAL record.
 */
#if !defined(WANG_FREESTANDING) || !defined(_WIN64) || !defined(_M_X64) || !defined(_MSC_VER)
#error "checked FS entry requires Win64 x64 MSVC"
#endif

extern fs_dword GetCurrentThreadId(void);

/* Immutable compiler data. The linker-selected startup, not an application
 * operand, supplies the anchor. All role IDs, including zero, are legal. */
typedef struct { WkU64 generation; } FsRootGrantV1;
typedef fs_i32 (*FsRootBodyV1)(const FsRootGrantV1 *);
typedef struct {
    WkU32 version, bytes, has_cancel, pc, slot;
    WkU32 roles[10]; /* timer, delay, launch, fn, capture, await, join, target, [cancel, receiver] */
} FsRootSitesV1;
typedef struct {
    FsRootBodyV1 body;
    fs_resume_entry resume;
    FsRootSitesV1 sites;
} FsRootProgramV1;
typedef char FsRootSchemaWidthV1[(sizeof(FsRootSitesV1) == 60 &&
                                  sizeof(FsRootProgramV1) == 80) ? 1 : -1];

typedef enum { FR_FRESH, FR_ARMED, FR_OPEN, FR_SEALED, FR_SETTLED_ONCE } FsRootPhaseV1;
typedef enum { FR_NO_T, FR_REJECTING_T, FR_TIMER, FR_TIMER_PAID } FsRootTimerV1;
typedef enum { FR_NO_F, FR_POST, FR_PARKED, FR_FLIGHT, FR_RELEASED, FR_FRAME_PAID } FsRootFrameV1;
typedef enum { FR_NO_CANCEL, FR_LATE, FR_NOTIFY, FR_NOTIFIED } FsRootCancelV1;
/* Only the trusted synchronous return edge may freeze the source prefix.
 * NONE is unsealed, EMPTY is an authenticated failure before any receipt.
 * The application error is independent of an unresolved custody fault. */
typedef enum { FR_PREFIX_NONE, FR_EMPTY, FR_T, FR_TF, FR_TFC } FsRootPrefixV1;
typedef enum { FR_NO_RETURN, FR_BODY_OK, FR_BODY_ERROR } FsRootReturnV1;

/* Addresses below are only identity checks. No task gets the stack grant.
 * Logical handles are registry-owned for process lifetime. The posting
 * pointers must be cleared before the respective owner can recycle.
 * The receiver's turn and frame pointers never escape. wk_worker
 * retains the only owned worker handle, not a receiver-stack address. */
typedef struct {
    const FsRootProgramV1 *image;
    const FsRootGrantV1 *borrow;
    WkU64 generation, service;
    fs_dword thread;
    FsRootPhaseV1 phase;
    WkTask *timer, *waiter;
    FsRootTimerV1 t;
    FsRootFrameV1 f;
    FsRootCancelV1 c;
    WkAdmission admission;
    WkStampV1 turn;
    const WkBatch *notice, *request;
    WkStatus first;
    FsRootPrefixV1 prefix;
    FsRootReturnV1 returned;
} FsRootAuthorityV1;
typedef char FsRootBoundV1[sizeof(FsRootAuthorityV1) <= 128 ? 1 : -1];
static FsRootAuthorityV1 fs_root_v1;
/* A single durable N-only reservation. Used only if the synchronous body
 * fails with its own timer still live. Never a source-level Cancel site,
 * receiver, allocator object, or substitute for another owner's post. */
static WkFsCustodyV2 fs_root_abort_post;
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
#if (WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3 + 0) != 1 || !defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
#error "abort evidence requires the private FSL2 observation set"
#endif
#endif
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
#if (WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2 + 0) != 1 || \
    !defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) || !defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
#error "cancel evidence requires private observed ENTRY_V1"
#endif
#endif
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
#include "fs_root/ledger.inc"
#endif

static int fsra_hold_locked(WkStatus cause) {
    if (cause.site == WK_SITE_OK) cause = wk_fs_contract();
    fs_root_v1.first = wk_first_status(fs_root_v1.first, cause);
    return 0;
}

static int fsra_schema(const FsRootProgramV1 *image) {
    if (!image || !image->body || !image->resume) return 0;
    const FsRootSitesV1 *s = &image->sites;
    if (s->version != 1 || s->bytes != sizeof(*s) || s->has_cancel > 1 ||
        s->pc != 1 || s->slot || (!s->has_cancel && (s->roles[8] || s->roles[9]))) return 0;
    for (unsigned i = 0; i < 8u + 2u * s->has_cancel; ++i)
        for (unsigned j = 0; j < i; ++j)
            if (s->roles[i] == s->roles[j]) return 0;
    return 1;
}

/* Only pre-main startup of a paired image may call this. No invocation
 * through a task API, no second startup after drain, no epoch reset. */
static int fsra_arm_locked(const FsRootProgramV1 *image) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    fs_dword tid = GetCurrentThreadId();
    if (a->phase != FR_FRESH || a->generation == ~(WkU64)0 || !tid ||
        a->first.site != WK_SITE_OK || !fsra_schema(image)) return 0;
    a->image = image;
    a->thread = tid;
    ++a->generation;
    a->phase = FR_ARMED;
    return 1;
}

/* wk_exec_init must already have succeeded. A live, non-worker thread is
 * necessary but insufficient. Do not treat a failed TLS read as root. */
static int fsra_thread_locked(void) {
    WkTask *current = 0;
    if (fs_root_v1.thread != GetCurrentThreadId()) return 0;
    WkStatus status = wk_exec_current(&current);
    if (status.site != WK_SITE_OK || current) return fsra_hold_locked(status);
    return 1;
}

static int fsra_issue_locked(FsRootBodyV1 body, fs_resume_entry resume,
                              const FsRootSitesV1 *sites, FsRootGrantV1 *local) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (a->phase != FR_ARMED || !local || local->generation || a->borrow ||
        a->prefix != FR_PREFIX_NONE || a->returned != FR_NO_RETURN ||
        a->image->body != body || a->image->resume != resume || &a->image->sites != sites ||
        !fsra_thread_locked() || a->first.site != WK_SITE_OK || fs_task_registry ||
        fs_live_resume || fs_pending_workers || fs_dormant_resumes ||
        wk_fs_custody_busy_locked_v2() || fs_deadlines || fs_deadline_active ||
        wk_timer.state != WK_TIMER_IDLE || wk_timer.epoch || wk_timer.rejected ||
        wk_timer.owner_generation || !wk_worker_unused_locked() ||
        wk_timer.claim.phase != WK_TIMER_EMPTY || wk_timer.first.site != WK_SITE_OK ||
        wk_fs_service_join_uncertain || wk_fs_service_fault.site != WK_SITE_OK ||
        wk_batch_pending(&wk_timer.rejection) ||
        wk_batch_pending(&wk_timer.claim.pending) || fs_deadline_signal || fs_deadline_thread)
        return 0;
    local->generation = a->generation;
    a->borrow = local;
    a->phase = FR_OPEN;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl.generation = a->generation;
#endif
    return 1;
}

static int fsra_member_locked(const WkTask *task);

/* G held. Count actual registry entries, NOT attempted calls or the
 * compiler's expected total. Posting owners may still be active. Do not
 * inspect any foreign frame or in-flight notification contents here. */
static FsRootPrefixV1 fsra_prefix_locked(void) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!a->image || a->request) return FR_PREFIX_NONE;
    if (!a->waiter) {
        if (a->f != FR_NO_F || a->notice || a->turn.incarnation || a->turn.ordinal ||
            a->admission != WK_CALLER_OWNS || a->c != FR_NO_CANCEL ||
            !wk_worker_unused_locked() || fs_task_registry != a->timer)
            return FR_PREFIX_NONE;
        if (!a->timer)
            return a->t == FR_NO_T && !a->service ? FR_EMPTY : FR_PREFIX_NONE;
    }
    if (!fsra_member_locked(a->timer) || a->timer->registry_next ||
        (a->t != FR_TIMER && a->t != FR_TIMER_PAID)) return FR_PREFIX_NONE;
    if (!a->waiter) return FR_T;
    if (a->f == FR_NO_F || !fsra_member_locked(a->waiter) ||
        (a->admission != WK_TICKET_ADMITTED && a->admission != WK_TAKEN_REJECTED) ||
        fs_task_registry != a->waiter || a->waiter->registry_next != a->timer)
        return FR_PREFIX_NONE;
    if (a->c == FR_NO_CANCEL) return FR_TF;
    return a->image->sites.has_cancel && (a->c == FR_LATE || a->c == FR_NOTIFIED)
        ? FR_TFC : FR_PREFIX_NONE;
}

/* Every issued borrow is spent before any fallible TLS/ownership
 * recheck. Only its original root stack can take this edge. An ordinary
 * body error allows a SHORTER prefix, never weaker receipts for it. */
static int fsra_seal_locked(FsRootGrantV1 *local, FsRootReturnV1 returned) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (a->phase != FR_OPEN || !local || local != a->borrow ||
        a->thread != GetCurrentThreadId()) return 0;
    a->borrow = 0;
    a->phase = FR_SEALED;
    WkU64 used = local->generation;
    local->generation = 0;
    if (used != a->generation || !fsra_thread_locked() || a->first.site != WK_SITE_OK ||
        a->prefix != FR_PREFIX_NONE || a->returned != FR_NO_RETURN ||
        (returned != FR_BODY_ERROR && returned != FR_BODY_OK) ||
        wk_fs_quarantine_v2 || wk_timer.state == WK_TIMER_HELD)
        return fsra_hold_locked(wk_fs_contract());
    FsRootPrefixV1 prefix = fsra_prefix_locked();
    if (prefix == FR_PREFIX_NONE ||
        (returned == FR_BODY_OK && prefix != (a->image->sites.has_cancel ? FR_TFC : FR_TF)))
        return fsra_hold_locked(wk_fs_contract());
    a->prefix = prefix;
    a->returned = returned;
    return 1;
}

static int fsra_revoke_locked(FsRootGrantV1 *local) {
    return fsra_seal_locked(local, FR_BODY_OK);
}

static int fsra_binding_locked(const FsRootGrantV1 *grant, WkI64 site, unsigned role) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    return a->phase == FR_OPEN && grant && grant == a->borrow &&
        a->first.site == WK_SITE_OK && a->thread == GetCurrentThreadId() &&
        grant->generation == a->generation && !wk_fs_quarantine_v2 &&
        wk_timer.state != WK_TIMER_HELD &&
        role < 8u + 2u * a->image->sites.has_cancel && site == a->image->sites.roles[role];
}

static int fsra_permit_locked(const FsRootGrantV1 *grant, WkI64 site, unsigned role) {
    return fsra_binding_locked(grant, site, role) && fsra_thread_locked();
}

static int fsra_member_locked(const WkTask *task) {
    return task && wk_find_task_locked((WkI64)(WkU64)task) == task &&
        !task->parent && !task->detached && !task->tok && !task->children;
}

/* Before allocation/service preparation and again at the admission gate.
 * Runtime delay validation stays with wk_timer_admission: out of range is
 * a registered Failed task, not a provenance error. */
static int fsra_can_time_locked(const FsRootGrantV1 *grant, WkI64 site) {
    return fsra_permit_locked(grant, site, 0) && fs_root_v1.t == FR_NO_T &&
        !fs_task_registry && !fs_deadline_active && !fs_deadlines &&
        !wk_timer.epoch && wk_timer.state == WK_TIMER_IDLE;
}

/* After registry insertion, before rejection publication or queue insertion
 * and with no intervening unlock. Only a real service can acquire T. */
static int fsra_record_timer_locked(const FsRootGrantV1 *grant, WkI64 site,
                                     WkTask *task, FsDeadlineReason reason) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!fsra_binding_locked(grant, site, 0) || a->t != FR_NO_T || a->timer ||
        !fsra_member_locked(task) || fs_task_registry != task || task->registry_next ||
        task->body_finished || task->done || task->fallible || task->thread ||
        reason < FS_DEADLINE_NONE || reason > FS_DEADLINE_UNAVAILABLE ||
        (reason == FS_DEADLINE_NONE && !wk_timer_current_locked(wk_timer.epoch)))
        return fsra_hold_locked(wk_fs_contract());
    a->timer = task;
    a->service = reason == FS_DEADLINE_NONE ? wk_timer.epoch : 0;
    a->t = a->service ? FR_TIMER : FR_REJECTING_T;
    return 1;
}

/* Used by the timer's origin verifier. Never call wk_timer_queue_locked
 * from here: it walks the owner's queue and calls this verifier itself. */
static int fsra_timer_origin_locked(const WkTask *task, WkU64 epoch) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    return (a->phase == FR_OPEN || a->phase == FR_SEALED) &&
        task == a->timer && epoch == a->service && fsra_member_locked(task) &&
        (epoch ? a->t == FR_TIMER && epoch == wk_timer.epoch :
                 a->t == FR_REJECTING_T && task == wk_timer.rejected);
}

static int fsra_rejected_timer_locked(void) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    WkTask *t = wk_timer.rejected;
    if (!fsra_timer_origin_locked(t, 0) || !t->body_finished || !t->done ||
        !t->terminal_failed || !t->deadline_reason || t->waiters ||
        wk_batch_pending(&wk_timer.rejection)) return fsra_hold_locked(wk_fs_contract());
    a->t = FR_TIMER_PAID; /* no physical service ticket to subtract */
    return 1;
}

/* The checked receiver must match before the graph takes a single capture.
 * An already terminal target needs no live service. Otherwise validate the
 * actual admitted generation (including an in-progress unlink claim). */
static int fsra_can_observe_locked(const FsRootGrantV1 *grant, WkI64 site,
                                    const WkFrame *frame) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!fsra_permit_locked(grant, site, 2) || a->f != FR_NO_F ||
        !fsra_member_locked(a->timer) || fs_task_registry != a->timer ||
        a->timer->registry_next || (a->t != FR_TIMER && a->t != FR_TIMER_PAID) ||
        !frame || frame->entry != a->image->resume || frame->sites != 1 ||
        frame->targets != (1ull << WANG_RESUME_SELECTOR_BITS) || frame->edges ||
        frame->slots[0] != (WkI64)(WkU64)a->timer ||
        frame->slots[1] || frame->slots[2] || frame->slots[3]) return 0;
    if (a->timer->done) return a->timer->body_finished;
    return a->t == FR_TIMER && fs_deadline_active == 1 &&
        wk_timer_queue_locked(a->service);
}

/* Immediately after wk_take_join_locked, before submit, release or unlock.
 * No saved F pointer: its exclusive owner changes during dispatch. Pending
 * addresses are exclusively compared, never read by a competing thread. */
static int fsra_record_join_locked(const FsRootGrantV1 *grant, WkI64 site,
                                    WkFrame *frame, WkAdmission admission, WkFsCustodyV2 *post) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!post || !frame || !frame->task || !fsra_binding_locked(grant, site, 2) || a->f != FR_NO_F ||
        a->waiter || !a->timer || fs_task_registry != frame->task ||
        frame->task->registry_next != a->timer || !fsra_member_locked(frame->task) ||
        frame->task->thread || !frame->task->fallible || frame->pc != 1 ||
        frame->entry != a->image->resume || frame->slots[0] != (WkI64)(WkU64)a->timer ||
        (admission != WK_TICKET_ADMITTED && admission != WK_TAKEN_REJECTED) ||
        frame->admitted != (admission == WK_TICKET_ADMITTED))
        return fsra_hold_locked(wk_fs_contract());

    const WkBatch *pending = &post->pending;
    int parked = frame->admitted && !a->timer->done;
    if (parked) {
        if (a->t != FR_TIMER || !wk_timer_queue_locked(a->service) ||
            frame->delivery != FS_RESUME_WAITING || wk_batch_pending(pending) ||
            a->timer->waiters != frame || frame->target_link != &a->timer->waiters ||
            fs_dormant_resumes != frame || frame->dormant_link != &fs_dormant_resumes ||
            frame->next || frame->next_dormant)
            return fsra_hold_locked(wk_fs_contract());
        /* A parked frame has no receiver. This sole timer's original
         * notification will own its first ready transfer or disposition. */
        pending = &wk_timer.claim.pending;
    } else if (frame->admitted ? pending->ready != frame || !wk_join_head_locked_v1(pending, 1)
                               : wk_batch_pending(pending)) {
        return fsra_hold_locked(wk_fs_contract());
    }
    a->waiter = frame->task;
    a->admission = admission;
    a->notice = pending;
    a->f = parked ? FR_PARKED : FR_POST;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    if (admission == WK_TICKET_ADMITTED) {
        fsrl_hit_locked(FRL_F_ADMIT);
        fsrl_hit_locked(FRL_N_BEGIN); /* original notice, not a second ticket */
        if (parked) fsrl_timer_locked(FRL_PARK, a->service);
    }
#endif
    return 1;
}

/* At the authenticated submitter, with the publisher barrier still closed,
 * AFTER successful CreateThread + handle/ID binding. A refusal leaves the
 * original posting owner intact; there is no compensating "return". */
static int fsra_dispatched_locked(const WkFsCustodyV2 *slot) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!slot || (a->f != FR_POST && a->f != FR_PARKED) ||
        a->admission != WK_TICKET_ADMITTED || !a->notice ||
        !wk_fs_outstanding_v2 || slot->kind != WK_FS_V2_IN_FLIGHT ||
        !slot->retained || slot->work.kind != WK_RESUME ||
        slot->work.task != a->waiter || !fsra_member_locked(a->waiter) ||
        !a->timer->done || !slot->work.frame || slot->work.frame->task != a->waiter ||
        slot->work.frame->slots[0] != (WkI64)(WkU64)a->timer ||
        slot->delivery != wk_arm_choice(a->timer, 0, 0).delivery ||
        slot->work.frame->delivery != slot->delivery || slot->work.frame->entry != slot->entry ||
        slot->entry != a->image->resume || slot->pc != 1 || !slot->work.frame->admitted ||
        slot->work.frame->target_link || slot->work.frame->dormant_link ||
        a->waiter->thread != slot->retained || slot->stamp.incarnation < 2 ||
        a->waiter->worker_id != slot->stamp.incarnation || slot->stamp.ordinal != 1 ||
        a->turn.incarnation || wk_batch_pending(&slot->pending))
        return fsra_hold_locked(wk_fs_contract());
    a->turn = slot->stamp;
    a->notice = &slot->pending;
    a->f = FR_FLIGHT;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
    fsrl_worker_locked(FRL_R_DISPATCH, a->turn);
#endif
    return 1;
}

/* Sole logical F receipt: inside wk_terminal_released_join_locked AFTER
 * the real release callback, free, debt reproof and terminal commit, BEFORE
 * the original debt is cleared. No access to the former frame or HANDLE.
 * On a failed cross-check keep RELEASED and quarantine; never repeat drop. */
static int fsra_released_locked(const WkBatch *pending) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!pending || pending != a->notice || pending->debt.phase != WK_DEBT_RELEASED ||
        pending->debt.source.body != a->waiter || pending->debt.admission != a->admission ||
        !fsra_member_locked(a->waiter) || !a->waiter->body_finished ||
        !a->waiter->done || a->waiter->thread || a->waiter->waiters)
        return fsra_hold_locked(wk_fs_contract());
    if (a->f == FR_FLIGHT) {
        if (!a->turn.incarnation || a->turn.incarnation != a->waiter->worker_id)
            return fsra_hold_locked(wk_fs_contract());
    } else if ((a->f != FR_POST && a->f != FR_PARKED) || a->turn.incarnation ||
               !pending->debt.failed || !a->waiter->terminal_failed) {
        return fsra_hold_locked(wk_fs_contract());
    }
    a->f = FR_RELEASED; /* N and, if dispatched, R still outstanding */
    return 1;
}

/* AFTER the authentic V2 take, still inside the receiver's own lifetime.
 * Only live value evidence and the original posting record survive SPENT.
 * No access through any old work, lease, handle, task or frame. */
static int fsra_returned_locked(const WkFsCustodyV2 *slot, const WkTurnV1 *live,
                                 WkPhaseV1 result, const WkTurnReturnV1 *handoff) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!slot || !live || !handoff || a->f != FR_RELEASED ||
        slot->kind != WK_FS_V2_IN_FLIGHT || !wk_fs_outstanding_v2 ||
        a->notice != &slot->pending || wk_batch_pending(&slot->pending) ||
        !a->turn.incarnation || a->turn.incarnation != slot->stamp.incarnation ||
        a->turn.ordinal != slot->stamp.ordinal ||
        live->phase != WK_V1_SPENT || result != WK_V1_SPENT || live->cleanup.site != WK_SITE_OK ||
        !wk_worker_matches_locked(WK_WORKER_DETACHED, slot->stamp, slot->retained) ||
        wk_fs_observe_v2(slot, live, handoff) != WK_FS_V2_DETACHED)
        return fsra_hold_locked(wk_fs_contract());
    a->notice = 0;
    a->f = FR_FRAME_PAID;
    return 1;
}

/* Sole service publisher. After draining its real ready suffix but before
 * changing the active count, clearing the claim or losing the generation.
 * A refused dispatch here owes release + Failed + N but never owes R. */
static int fsra_timed_locked(void) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    const WkTimerPost *p = &wk_timer.claim;
    if (!a->service || !fsra_timer_origin_locked(p->task, p->epoch) || p->parent ||
        p->phase != WK_TIMER_NOTIFY || wk_batch_pending(&p->pending) ||
        !wk_timer_queue_locked(p->epoch) || fs_deadline_active != 1 ||
        !p->task->done || !p->task->body_finished || p->task->waiters ||
        p->task->deadline_reason != (int)p->reason ||
        p->task->terminal_failed != (p->reason != FS_DEADLINE_NONE))
        return fsra_hold_locked(wk_fs_contract());
    if (a->notice == &p->pending) {
        if (a->f != FR_RELEASED || a->turn.incarnation)
            return fsra_hold_locked(wk_fs_contract());
        a->notice = 0;
        a->f = FR_FRAME_PAID;
    }
    a->t = FR_TIMER_PAID;
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
    /* The live service claim has just proved original object, epoch,
     * terminal publication and drain. Not a Join(false) inference. */
    if (p->task->requested && p->task->terminal_cancelled &&
        !p->task->terminal_failed && p->reason == FS_DEADLINE_NONE)
        fsrl_timer_locked(FRL_CANCELLED, p->epoch);
#endif
    return 1;
}

/* Read-only even for a bad or foreign handle. Call before reserving a
 * cancellation post; repeat in the commit critical section. No allocation
 * or notification is needed for a legitimate late false. */
typedef enum { FR_DENIED, FR_ALREADY, FR_REQUESTABLE } FsRootCancelGateV1;
static FsRootCancelGateV1 fsra_can_cancel_locked(const FsRootGrantV1 *grant,
                                                  WkI64 site, WkI64 target) {
    const FsRootAuthorityV1 *a = &fs_root_v1;
    if (!fsra_permit_locked(grant, site, 8) || a->c != FR_NO_CANCEL ||
        a->f == FR_NO_F || !fsra_member_locked(a->waiter) ||
        target != (WkI64)(WkU64)a->timer || !fsra_member_locked(a->timer))
        return FR_DENIED;
    if (a->timer->done || wk_cancel_requested_locked(a->timer)) return FR_ALREADY;
    if (!fsra_timer_origin_locked(a->timer, a->service) ||
        !wk_timer_queue_locked(a->service)) return FR_DENIED;
    return FR_REQUESTABLE;
}

/* The caller lends a fresh, already charged N-only record for a live
 * target. Return an unused reservation on a late race; no second request.
 * This is the normal graph sweep, not a token write or a new wake path. */
static WkRequest fsra_cancel_locked(const FsRootGrantV1 *grant, WkI64 site,
                                     WkI64 target, WkFsCustodyV2 *post) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    FsRootCancelGateV1 gate = fsra_can_cancel_locked(grant, site, target);
    if (gate == FR_DENIED) return WK_REQUEST_REFUSED;
    if (gate == FR_ALREADY) {
        a->c = FR_LATE;
        return WK_REQUEST_UNCHANGED;
    }
    if (!post || !wk_fs_outstanding_v2 || post->retained || post->stamp.incarnation ||
        post->stamp.ordinal || post->kind != WK_FS_V2_IN_FLIGHT || post->next ||
        post->work.kind != WK_NO_WORK || &post->pending == a->notice ||
        wk_batch_pending(&post->pending)) return WK_REQUEST_REFUSED;
    WkRequest decision = wk_request_owned_locked(a->timer, 0, &post->pending);
    if (decision == WK_REQUEST_REFUSED) return decision;
    if (decision == WK_REQUEST_UNCHANGED) {
        a->c = FR_LATE;
        return decision;
    }
    a->request = &post->pending;
    a->c = FR_NOTIFY;
    if (decision != WK_REQUEST_APPLIED) fsra_hold_locked(wk_fs_contract());
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
    /* Only the checked source site reaches this transition. Neither
     * late/unchanged nor the abort reservation is a source request. */
    if (decision == WK_REQUEST_APPLIED && a->timer->requested)
        fsrl_timer_locked(FRL_APPLIED, a->service);
#endif
    return decision;
}

/* Only wk_fs_end_post_v2's owner may present the live, still charged
 * record after its own unlocked drain. Never pay a receiver by this path. */
static int fsra_posted_locked(const WkFsCustodyV2 *post) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (!post || !wk_fs_outstanding_v2 || post->retained || post->stamp.incarnation ||
        post->stamp.ordinal || post->kind != WK_FS_V2_IN_FLIGHT || post->next ||
        wk_batch_pending(&post->pending)) return fsra_hold_locked(wk_fs_contract());
    if (post == &fs_root_abort_post) {
        if (a->phase != FR_SEALED || a->returned != FR_BODY_ERROR ||
            (a->prefix != FR_T && a->prefix != FR_TF) ||
            a->request != &post->pending || a->c != FR_NO_CANCEL ||
            !fsra_member_locked(a->timer) || !a->timer->requested ||
            wk_timer.first.site != WK_SITE_OK || !fsra_thread_locked())
            return fsra_hold_locked(wk_fs_contract());
        a->request = 0; /* no source Cancel was performed */
        return 1;
    }
    if (a->request == &post->pending && a->c == FR_NOTIFY && a->timer->requested &&
        wk_timer.first.site == WK_SITE_OK) {
        a->request = 0;
        a->c = FR_NOTIFIED;
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
        /* Authenticated original request, empty lists, FR_NOTIFIED.
         * This is not the later debit, free or an OS thread exit. */
        fsrl_timer_locked(FRL_NOTIFIED, a->service);
#endif
        return 1;
    }
    if (a->notice == &post->pending && a->f == FR_RELEASED && !a->turn.incarnation) {
        a->notice = 0;
        a->f = FR_FRAME_PAID;
        return 1;
    }
    return fsra_hold_locked(wk_fs_contract());
}

/* Sole settlement. Never wait under G. Exact physical receipts for both
 * roles are required IN ADDITION to logical accounting below. A graph
 * count, an empty post or a closed handle can never establish either. */
typedef enum { FR_HOLD, FR_WAIT, FR_SETTLED, FR_ABORT_DRAINED } FsRootBalanceV1;
static FsRootBalanceV1 fsra_balance_locked(void) {
    FsRootAuthorityV1 *a = &fs_root_v1;
    if (a->phase != FR_SEALED || a->borrow || a->first.site != WK_SITE_OK ||
        (a->returned != FR_BODY_OK && a->returned != FR_BODY_ERROR) ||
        a->prefix == FR_PREFIX_NONE || !a->image ||
        !fsra_thread_locked() || wk_fs_quarantine_v2 || wk_timer.state == WK_TIMER_HELD ||
        wk_fs_service_join_uncertain || wk_fs_service_fault.site != WK_SITE_OK ||
        wk_worker.phase == WK_WORKER_HELD || wk_worker.fault.site != WK_SITE_OK)
        return FR_HOLD;
    if (wk_fs_outstanding_v2 || fs_deadline_active || wk_timer.state == WK_TIMER_RUNNING ||
        wk_timer.state == WK_TIMER_LEFT || wk_timer.state == WK_TIMER_JOINING ||
        wk_worker.phase == WK_WORKER_LEFT || wk_worker.phase == WK_WORKER_JOINING)
        return FR_WAIT;
    if (fsra_prefix_locked() != a->prefix ||
        (a->returned == FR_BODY_OK &&
         a->prefix != (a->image->sites.has_cancel ? FR_TFC : FR_TF)) ||
        (a->timer && (a->t != FR_TIMER_PAID || !a->timer->done || a->timer->waiters)) ||
        (a->waiter && (a->f != FR_FRAME_PAID || !a->waiter->done || a->waiter->waiters)) ||
        a->notice || wk_batch_pending(&fs_root_abort_post.pending) ||
        fs_live_resume || fs_dormant_resumes || fs_pending_workers || fs_deadlines ||
        fs_deadline_thread || fs_deadline_signal || !wk_root_exits_paid_locked() ||
        wk_timer.first.site != WK_SITE_OK || wk_timer.claim.phase != WK_TIMER_EMPTY ||
        wk_timer.rejected || wk_batch_pending(&wk_timer.rejection) ||
        wk_batch_pending(&wk_timer.claim.pending)) return FR_HOLD;
    a->phase = FR_SETTLED_ONCE;
#if defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) && defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1)
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    /* The original error is still an error. Only a verified, drained
     * T+F prefix is eligible for this private error-only snapshot. */
    if (a->returned == FR_BODY_ERROR && a->prefix == FR_TF &&
        !a->image->sites.has_cancel && a->c == FR_NO_CANCEL)
        fsrl_snapshot_locked();
#else
    if (a->returned == FR_BODY_OK) fsrl_snapshot_locked();
#endif
#endif
    return a->returned == FR_BODY_OK ? FR_SETTLED : FR_ABORT_DRAINED;
}
