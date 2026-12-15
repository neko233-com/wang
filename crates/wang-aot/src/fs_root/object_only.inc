/* MSVC /c only. No startup, body, grant, invocation, PE export or route
 * into this table. Use C external linkage to request concrete COFF address
 * relocations; inspect all 13 under /O2 /Gy /Gw. Never package this object.
 *
 * These are internal signatures, not callable ABI adapters. In particular
 * the status-bearing TLS read is NOT the compatibility fs_cur_task reader;
 * reap_step enters and returns unlocked; balance is G-only. A later
 * root driver must own startup, error policy and any further step.
 */
#if !defined(WANG_PRIVATE_FS_ROOT_OBJECT_V1) || (WANG_PRIVATE_FS_ROOT_OBJECT_V1 + 0) != 1
#error "private FS root object selector required"
#endif
#include "kernel.inc"

typedef struct {
    WkStatus (*init)(void);
    WkStatus (*current)(WkTask **);
    WkWaitKey (*graph)(void);
    void (*lock)(WkWaitKey);
    void (*unlock)(WkWaitKey);
    int (*arm)(const FsRootProgramV1 *);
    int (*issue)(FsRootBodyV1, fs_resume_entry, const FsRootSitesV1 *, FsRootGrantV1 *);
    int (*revoke)(FsRootGrantV1 *);
    FsRootBalanceV1 (*reap_step)(const FsRootProgramV1 *);
    FsRootBalanceV1 (*balance)(void);
    WkFsTimerV2 (*after_ms)(const FsRootGrantV1 *, WkI64, WkI64);
    WkFsJoinV2 (*register_join)(const FsRootGrantV1 *, WkI64, fs_resume_entry, WkI64);
    WkCancellation (*cancel)(const FsRootGrantV1 *, WkI64, WkI64);
} FsRootObjectRefsV1;

typedef char FsRootObjectRefsWidthV1[sizeof(FsRootObjectRefsV1) == 13 * 8 ? 1 : -1];
const FsRootObjectRefsV1 wang_private_fs_root_object_v1 = {
    wk_exec_init, wk_exec_current, wk_graph_key, wk_exec_lock, wk_exec_unlock,
    fsra_arm_locked, fsra_issue_locked, fsra_revoke_locked,
    wk_root_reap_step_v1, fsra_balance_locked,
    wk_fs_after_ms_v2, wk_fs_register_join_v2, wk_fs_cancel_v2
};
