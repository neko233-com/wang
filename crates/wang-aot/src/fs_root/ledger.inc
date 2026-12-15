/* Private diagnostics for the one-shot ENTRY kernel only. This file owns
 * no capability, posting address, frame, task, event or thread. All writes
 * occur under the existing graph lock, after the actual checked transition.
 * Stamps are values for correlation only; never print them. A missing,
 * duplicate or mismatched event cannot change any runtime decision. */
#if !defined(WANG_PRIVATE_FS_ROOT_ENTRY_V1) || (WANG_PRIVATE_FS_ROOT_ENTRY_V1 + 0) != 1 || \
    !defined(WANG_PRIVATE_FS_ROOT_LEDGER_V1) || (WANG_PRIVATE_FS_ROOT_LEDGER_V1 + 0) != 1 || \
    defined(WANG_PRIVATE_FS_ROOT_OBJECT_V1)
#error "checked ledger requires the exclusive observed ENTRY_V1 build"
#endif

typedef enum {
    FRL_T_ADMIT, FRL_T_PAID, FRL_F_ADMIT, FRL_F_PAID,
    FRL_R_DISPATCH, FRL_R_TAKE, FRL_N_BEGIN, FRL_N_END,
    FRL_PARK, FRL_JOIN_TRUE, FRL_WORKER_SIGNAL, FRL_WORKER_CLOSE,
    FRL_SERVICE_SIGNAL, FRL_SERVICE_CLOSE,
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
    FRL_APPLIED, FRL_NOTIFIED, FRL_CANCELLED,
#endif
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    FRL_REVOKED_PARKED, FRL_ABORT_APPLIED, FRL_ABORT_PAID,
#endif
    FRL_LEFT_T, FRL_LEFT_F, FRL_LEFT_RECEIVER, FRL_LEFT_NOTICE, FRL_LEFT_PENDING,
    FRL_COUNT
} FsRootFactV1;

static struct {
    WkU64 generation;
    volatile unsigned char count[FRL_COUNT];
    unsigned char snapshotted;
} fsrl;

static void fsrl_hit_locked(FsRootFactV1 fact) {
    if (fsrl.generation && fsrl.generation == fs_root_v1.generation &&
        fsrl.count[fact] < 2)
        ++fsrl.count[fact]; /* 2 means two or more, never wraps to a pass */
}

static void fsrl_timer_locked(FsRootFactV1 fact, WkU64 epoch) {
    if (epoch && epoch == fs_root_v1.service && epoch == wk_timer.epoch &&
        wk_timer.owner_generation == fs_root_v1.generation)
        fsrl_hit_locked(fact);
}

static void fsrl_worker_locked(FsRootFactV1 fact, WkStampV1 stamp) {
    if (stamp.incarnation >= 2 && stamp.ordinal == 1 &&
        stamp.incarnation == fs_root_v1.turn.incarnation &&
        stamp.ordinal == fs_root_v1.turn.ordinal &&
        stamp.incarnation == wk_worker.stamp.incarnation &&
        stamp.ordinal == wk_worker.stamp.ordinal &&
        wk_worker.generation == fs_root_v1.generation)
        fsrl_hit_locked(fact);
}

#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
/* FSL3 snapshots actual residuals only on the authenticated, drained
 * error path. No residual is inferred from event counts. */
#else
/* Snapshot the actual residual indicators only after the normal,
 * authenticated settlement. These are not admission minus release sums.
 * 2 is the unobserved sentinel if the matching snapshot did not occur. */
#endif
static void fsrl_snapshot_locked(void) {
    if (!fsrl.generation || fsrl.generation != fs_root_v1.generation) return;
    fsrl.count[FRL_LEFT_T] = fs_deadline_active != 0;
    fsrl.count[FRL_LEFT_F] = fs_live_resume != 0;
    fsrl.count[FRL_LEFT_RECEIVER] = wk_fs_outstanding_v2 != 0;
    fsrl.count[FRL_LEFT_NOTICE] = fs_root_v1.notice != 0 || fs_root_v1.request != 0;
    fsrl.count[FRL_LEFT_PENDING] = fs_pending_workers != 0;
    fsrl.snapshotted = 1;
}

/* Sole root, outside G after both role exits and checked main return.
 * No retries, additional handle ownership, user contents or exit policy.
 * The external reader rejects missing/short/duplicate/unexpected output. */
static void fsrl_emit(void) {
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2)
#if defined(WANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3)
    char line[] = "FSL3:T=..,F=..,R=..,N=..,P=.,J=.,W=..,S=..,A=.,B=.,C=.,Q=.,X=.,Y=.,D=.....\n";
#else
    char line[] = "FSL2:T=..,F=..,R=..,N=..,P=.,J=.,W=..,S=..,A=.,B=.,C=.,D=.....\n";
#endif
#else
    char line[] = "FSL1:T=..,F=..,R=..,N=..,P=.,J=.,W=..,S=..,D=.....\n";
#endif
    unsigned digit = 0;
    for (unsigned i = 0; i < sizeof(line) - 1; ++i)
        if (line[i] == '.' && digit < FRL_COUNT) {
            line[i] = (digit >= FRL_LEFT_T && !fsrl.snapshotted)
                ? '2' : (char)('0' + fsrl.count[digit]);
            ++digit;
        }
    fs_write_to(FS_STD_ERROR, line, sizeof(line) - 1);
}
