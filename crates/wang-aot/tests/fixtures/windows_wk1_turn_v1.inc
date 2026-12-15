/* Inactive ordinary Turn v1 decision-table probe. Future same-TU fixture
 * after task_wk1_{types,decisions,turn_v1}.inc. All T/F records are local
 * and unregistered; the transitions change only stack state. Proposed TLS
 * and retirement inputs are data, NOT evidence of real TLS, OS or scheduler
 * behavior. No Wang execution, no adapter mocks, no synthetic handles.
 * FS harness supplies two distinct live borrowed thread handles, compares
 * them only, and retains both. Pool uses no thread handles. Never include
 * in runtime.c, put this in a dispatch table, or call the entry marker. */
#define WK_TURN_CHECK(expr) do { if (!(expr)) return __LINE__; } while (0)

static WkI64 wk_turn_probe_entry_v1(void *data, WkI64 pc, WkI64 input) {
    (void)data; (void)pc; (void)input;
    return -1;
}

typedef enum {
    WK_PROBE_READY, WK_PROBE_TARGET_FAILED, WK_PROBE_SKIP, WK_PROBE_DENIED,
    WK_PROBE_INSTALL_UNKNOWN, WK_PROBE_CLEAR_UNKNOWN, WK_PROBE_RETURN_UNKNOWN,
    WK_PROBE_NO_PROOF, WK_PROBE_WRONG_PROOF, WK_PROBE_CLAIM_INTERRUPTED
} WkTurnProbeV1;

static int wk_turn_fixture_v1(fs_handle kept, fs_handle other) {
#if defined(WANG_FREESTANDING)
    WK_TURN_CHECK(kept && other && kept != other);
    WK_TURN_CHECK(!wk_next_stamp_v1(2, 1).ordinal);
#else
    WK_TURN_CHECK(!kept && !other);
    WK_TURN_CHECK(wk_next_stamp_v1(2, 1).ordinal == 2);
#endif
    WK_TURN_CHECK(!wk_next_stamp_v1(1, 0).ordinal);
    WK_TURN_CHECK(!wk_next_stamp_v1(2, ~(WkU64)0).ordinal);
    WkStatus install = wk_fault(WK_SITE_TLS_SET, WK_WIN32, 0, 0);
    WkStatus clear = wk_fault(WK_SITE_TLS_CLEAR, WK_WIN32, 0, 0);
    WkStatus physical = wk_fault(WK_SITE_CLOSE, WK_WIN32, 0, 0);

    for (unsigned k = WK_PROBE_READY; k <= WK_PROBE_CLAIM_INTERRUPTED; ++k) {
        WkTask t = {0}, unrelated = {0};
        WkFrame f = {0};
        f.task = &t;
        f.entry = wk_turn_probe_entry_v1;
        f.pc = 1;
        f.admitted = 1;
        f.sites = 1;
        f.targets = 0x10000ull;
        f.delivery = k == WK_PROBE_TARGET_FAILED ? FS_RESUME_FAILED : FS_RESUME_COMPLETED;
#if defined(WANG_FREESTANDING)
        WkStampV1 stamp = wk_next_stamp_v1(2 + k, 0);
        t.worker_id = stamp.incarnation;
        t.thread = kept;
#else
        WkStampV1 stamp = wk_next_stamp_v1(2, k); /* same physical worker */
#endif
        WkTurnV1 live = {0}, distinct = {0};
        WkWork work = {WK_RESUME, &t, &f};
        const WkReceiverV1 r = {&r, &live, stamp, work, f.entry, 1,
                                stamp.incarnation, f.delivery, kept};
        const WkReceiverV1 copied = r;
        const WkReceiverV1 different = {&different, &live, stamp, work, f.entry, 1,
                                         stamp.incarnation, f.delivery, kept};
        WkBorrowV1 ref = {&live, stamp}, stale = ref, wrong_worker = ref;
        WkBorrowV1 wrong_address = {&distinct, stamp};
        stale.stamp.ordinal = stamp.ordinal > 1 ? stamp.ordinal - 1 : 2;
        ++wrong_worker.stamp.incarnation;
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&copied, ref));
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, stale));
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, wrong_address));
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, wrong_worker));
        f.target_link = &unrelated.waiters;
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, ref));
        f.target_link = 0;
        f.targets = WANG_RESUME_PRODUCED_DEADLINE;
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, ref));
        f.targets = 0x10000ull;
        WK_TURN_CHECK(wk_turn_begin_locked_v1(&r, ref));
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, ref));
        WK_TURN_CHECK(wk_turn_entered_v1(&different, ref, WK_V1_BOUND, &t, wk_ok(),
                                         wk_ok()) == WK_V1_MISMATCH);
        WK_TURN_CHECK(live.phase == WK_V1_ENTERING && !live.lease.open);
        WK_TURN_CHECK(!wk_turn_leave_v1(&r, ref));

        int tainted = k == WK_PROBE_INSTALL_UNKNOWN || k == WK_PROBE_CLEAR_UNKNOWN ||
                      k == WK_PROBE_CLAIM_INTERRUPTED;
        if (k == WK_PROBE_DENIED || k == WK_PROBE_RETURN_UNKNOWN) {
            WK_TURN_CHECK(wk_turn_entered_v1(&r, ref, WK_V1_EMPTY, 0, install,
                                             wk_ok()) == WK_V1_CLOSED);
            WK_TURN_CHECK(!wk_turn_leave_v1(&r, ref) && live.first.site == WK_SITE_TLS_SET);
        } else if (k == WK_PROBE_INSTALL_UNKNOWN) {
            WK_TURN_CHECK(wk_turn_entered_v1(&r, ref, WK_V1_UNKNOWN, 0, install,
                                             clear) == WK_V1_TAINTED);
            WK_TURN_CHECK(live.first.site == WK_SITE_TLS_SET && live.cleanup.site == WK_SITE_TLS_CLEAR);
            WK_TURN_CHECK(!wk_turn_leave_v1(&r, ref));
        } else {
            WK_TURN_CHECK(wk_turn_entered_v1(&r, ref, WK_V1_BOUND, &t, wk_ok(),
                                             wk_ok()) == WK_V1_OPEN);
            WK_TURN_CHECK(live.lease.open && &live.lease == &r.live->lease);
            WK_TURN_CHECK(wk_turn_retire_locked_v1(&r, ref) == WK_V1_MISMATCH);
            WK_TURN_CHECK(!wk_turn_claim_locked_v1(&r, stale, &t, r.worker_id));
            WK_TURN_CHECK(!wk_turn_claim_locked_v1(&r, ref, &unrelated, r.worker_id));
            WK_TURN_CHECK(!wk_turn_claim_locked_v1(&r, ref, &t, 1));
            if (k != WK_PROBE_SKIP) {
                WK_TURN_CHECK(wk_turn_claim_locked_v1(&r, ref, &t, r.worker_id));
                WK_TURN_CHECK(!wk_turn_claim_locked_v1(&r, ref, &t, r.worker_id));
                WK_TURN_CHECK(!wk_turn_claimed_locked_v1(&r, ref, WK_JOIN_TRUE));
                if (k != WK_PROBE_CLAIM_INTERRUPTED) {
                    /* Only the local decision-table row for a consumed
                     * delivery. Real integration requires the G-locked claim. */
                    f.delivery = FS_RESUME_WAITING;
                    WkInput observed = k == WK_PROBE_TARGET_FAILED ? WK_JOIN_FALSE : WK_JOIN_TRUE;
                    WK_TURN_CHECK(!wk_turn_claimed_locked_v1(&r, ref, WK_REFUSE));
                    WK_TURN_CHECK(wk_turn_claimed_locked_v1(&r, ref, observed));
                    WK_TURN_CHECK(!wk_turn_claimed_locked_v1(&r, ref, observed));
                }
            }
            WK_TURN_CHECK(wk_turn_leave_v1(&r, ref) && !live.lease.open);
            WK_TURN_CHECK(!wk_turn_leave_v1(&r, ref));
            WkStatus cleared = k == WK_PROBE_CLEAR_UNKNOWN ? clear : wk_ok();
            WkPhaseV1 left = wk_turn_left_v1(&r, ref, k == WK_PROBE_SKIP,
                                              WK_V1_EMPTY, 0, wk_ok(), cleared);
            WK_TURN_CHECK(left == (tainted ? WK_V1_TAINTED : WK_V1_CLOSED));
            WK_TURN_CHECK(live.pending == (k == WK_PROBE_SKIP));
        }

        WK_TURN_CHECK(!live.lease.open && !wk_turn_claim_locked_v1(&r, ref, &t, r.worker_id));
        WK_TURN_CHECK(wk_turn_retire_locked_v1(&different, ref) == WK_V1_MISMATCH);
        WK_TURN_CHECK(wk_turn_retire_locked_v1(&r, stale) == WK_V1_MISMATCH);
#if defined(WANG_FREESTANDING)
        t.thread = other;
        WK_TURN_CHECK(wk_turn_retire_locked_v1(&r, ref) == WK_V1_MISMATCH);
        t.thread = kept;
#endif
        WkPhaseV1 retiring = wk_turn_retire_locked_v1(&r, ref);
        WK_TURN_CHECK(retiring == (tainted ? WK_V1_RETIRING_TAINTED : WK_V1_RETIRING));
        WK_TURN_CHECK(wk_turn_retire_locked_v1(&r, ref) == WK_V1_MISMATCH);
        WK_TURN_CHECK(wk_turn_take_locked_v1(&r, ref) == WK_V1_NO_HANDOFF);
        t.thread = 0; /* local field only; no handle transfer or close */
        WkPhysicalV1 missing = {ref, WK_V1_NO_PROOF, 0, wk_ok()};
        WkPhysicalV1 failed = {ref, WK_V1_NO_PROOF, kept, physical};
#if defined(WANG_FREESTANDING)
        WkPhysicalV1 confirmed = {ref, WK_V1_HANDLE_CLOSED, kept, wk_ok()};
        WkPhysicalV1 wrong = {ref, WK_V1_HANDLE_CLOSED, other, wk_ok()};
#else
        WkPhysicalV1 confirmed = {ref, WK_V1_DEQUEUE_REVOKED, 0, wk_ok()};
        WkPhysicalV1 wrong = {ref, WK_V1_HANDLE_CLOSED, 0, wk_ok()};
#endif
        WkPhysicalV1 late = confirmed;
        late.ref = stale;
        WK_TURN_CHECK(wk_turn_retired_locked_v1(&r, late) == WK_V1_MISMATCH);
        WkPhysicalV1 result = k == WK_PROBE_RETURN_UNKNOWN ? failed :
                              k == WK_PROBE_NO_PROOF ? missing :
                              k == WK_PROBE_WRONG_PROOF ? wrong : confirmed;
        WkPhaseV1 finished = wk_turn_retired_locked_v1(&r, result);
        WK_TURN_CHECK(wk_turn_retired_locked_v1(&r, confirmed) == WK_V1_MISMATCH);
        int invalid_proof = k == WK_PROBE_NO_PROOF || k == WK_PROBE_WRONG_PROOF;
        if (tainted || k == WK_PROBE_RETURN_UNKNOWN || invalid_proof) {
            WK_TURN_CHECK(finished == WK_V1_UNSETTLED && live.first.site != WK_SITE_OK);
            if (invalid_proof) WK_TURN_CHECK(live.first.site == WK_SITE_CONTRACT);
            if (k == WK_PROBE_RETURN_UNKNOWN)
                WK_TURN_CHECK(live.first.site == WK_SITE_TLS_SET && live.cleanup.site == WK_SITE_CLOSE);
        } else {
            WK_TURN_CHECK(finished == WK_V1_RETURNED);
            WK_TURN_CHECK(wk_turn_take_locked_v1(&r, stale) == WK_V1_NO_HANDOFF);
            WkPathV1 expected = k == WK_PROBE_DENIED ? WK_V1_CLEAN_DENIAL :
                                k == WK_PROBE_SKIP ? WK_V1_NO_BODY : WK_V1_AFTER_CLAIM;
            WK_TURN_CHECK(wk_turn_take_locked_v1(&r, ref) == expected);
            WK_TURN_CHECK(live.phase == WK_V1_SPENT && !live.lease.work.task && !live.lease.work.frame);
        }
        WK_TURN_CHECK(wk_turn_take_locked_v1(&r, ref) == WK_V1_NO_HANDOFF);
        WK_TURN_CHECK(!wk_turn_begin_locked_v1(&r, ref));
        WK_TURN_CHECK(!t.done && !t.body_finished && !t.requested && f.admitted);
    }
    return 0;
}

#undef WK_TURN_CHECK
