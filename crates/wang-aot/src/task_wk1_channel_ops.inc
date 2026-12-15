/* Inactive WK1. Include once after task_channel_win64.inc, graph and
 * the selected adapter. FS retains ONE selector version, SRW and CV.
 * No old public wrapper, alternate graph or waiter list is installed.
 *
 * Precondition on every non-null input: a same-mode allocation, protected
 * by a real caller-owned lifetime through the LAST unlock, wake, selector
 * pulse and return (including failure). For a scoped operation the owner
 * must first acquire its independent borrow under G and release G; only
 * after return may it re-enter G to settle that borrow and retire a pin.
 * Neither E's value traces, current TLS nor a non-null address confer that
 * permission. These operations never issue, retire or free an owner.
 */

static WkWaitKey wk_channel_key(WkChannel *ring) {
    WkWaitKey key = {WK_CHANNEL, ring};
    return key;
}

static WkStatus wk_channel_wait_status(WkWait wait) {
    if (wait.status.site != WK_SITE_OK) return wait.status;
    if (wait.tag == WK_WOKEN || wait.tag == WK_TIMEOUT) return wk_ok();
    return wk_fault(WK_SITE_WAIT, WK_INTERNAL, 0, 0);
}

#if defined(WANG_FREESTANDING)
static WkWaitKey wk_selector_key(void) {
    WkWaitKey key = {WK_SELECTOR, 0};
    return key;
}

/* Only S, including the cancellation pulse from G. No init, G, C or Q
 * calls from here. Do not let a wrapped version match a prior snapshot. */
static WkStatus wk_pulse_selectors(void) {
    WkWaitKey key = wk_selector_key();
    wk_exec_lock(key);
    if (fs_channel_select_version != ~(WkU64)0) ++fs_channel_select_version;
    WkStatus status = fs_channel_select_version == ~(WkU64)0
        ? wk_fault(WK_SITE_SIGNAL, WK_INTERNAL, 0, 0) : wk_ok();
    WkStatus wake = wk_exec_wake_locked(key);
    wk_exec_unlock(key);
    return wk_first_status(status, wake);
}
#endif

/* Called WITH C, returns WITHOUT it. Commit and wake C together. S may
 * only be taken afterwards. A failed wake is a separate status: neither
 * the tag nor the payload of a committed operation can be retried. */
static WkStatus wk_channel_changed(WkWaitKey key, int gained_readiness) {
    WkStatus status = wk_exec_wake_locked(key);
    wk_exec_unlock(key);
#if defined(WANG_FREESTANDING)
    if (gained_readiness) {
        WkStatus pulse = wk_pulse_selectors();
        if (status.site != WK_SITE_OK && pulse.site != WK_SITE_OK) {
            wk_exec_note(status);
            wk_exec_note(pulse);
        }
        status = wk_first_status(status, pulse);
    }
#else
    (void)gained_readiness;
#endif
    return status;
}

static WkChannelResult wk_channel_failure(WkStatus status) {
    WkChannelResult result = {WK_CHANNEL_FAULT, 0, status};
    return result;
}

/* Only FULL/EMPTY can go round again. There is no peek before a separate
 * pop. In particular a buffered zero on a closed ring wins over CLOSED.
 * Try operations make one attempt; blocking calls check cancellation on
 * the blocked edge, not as a retroactive veto of a committed operation. */
static WkChannelResult wk_channel_exchange(WkChannel *ring, WkI64 word,
                                            int sending, int blocking) {
    WkChannelResult invalid = {WK_INVALID, 0, wk_ok()};
    if (!ring) return invalid;
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return wk_channel_failure(status);
    WkWaitKey key = wk_channel_key(ring);
    int prepared = 0;
    for (;;) {
        wk_exec_lock(key);
        WkChannelResult result = sending ? wk_ring_send_locked(ring, word)
                                         : wk_ring_receive_locked(ring);
        if (result.tag == WK_SENT || result.tag == WK_VALUE) {
            result.status = wk_channel_changed(key, result.tag == WK_SENT);
            return result;
        }
        if (!blocking || result.tag != (sending ? WK_FULL : WK_EMPTY)) {
            wk_exec_unlock(key);
            return result;
        }
        int waited = prepared;
        if (waited) {
            /* Predicate just rechecked under C after the unlocked hint.
             * FS polls one ms; the pool waits on its CV up to five ms.
             * These are cancellation quanta, never user timeouts. */
#if defined(WANG_FREESTANDING)
            WkWait wait = wk_exec_wait_locked(key, 1);
#else
            WkWait wait = wk_exec_wait_locked(key, 5);
#endif
            wk_exec_unlock(key);
            status = wk_channel_wait_status(wait);
            if (status.site != WK_SITE_OK) return wk_channel_failure(status);
            prepared = 0;
        } else {
            wk_exec_unlock(key);
        }
        int cancelled = 0;
        status = wk_should_stop(&cancelled);
        if (status.site != WK_SITE_OK) return wk_channel_failure(status);
        if (cancelled) {
            result.tag = WK_CANCELLED;
            return result;
        }
        /* After a wake, re-probe before another growth request. The first
         * blocked attempt has not waited, so prepare an actual wait now. */
        if (!waited) {
            status = wk_exec_grow_before_block();
            if (status.site != WK_SITE_OK) return wk_channel_failure(status);
            prepared = 1;
        }
    }
}

static WkChannelResult wk_send(WkChannel *ring, WkI64 value, int blocking) {
    return wk_channel_exchange(ring, value, 1, blocking);
}

static WkChannelResult wk_receive(WkChannel *ring, int blocking) {
    return wk_channel_exchange(ring, 0, 0, blocking);
}

/* Idempotent; closing is never an instruction to abandon storage. */
static WkStatus wk_close(WkChannel *ring) {
    if (!ring) return wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    WkWaitKey key = wk_channel_key(ring);
    wk_exec_lock(key);
    status = wk_ring_close_locked(ring);
    if (status.site == WK_SITE_OK) return wk_channel_changed(key, 1);
    wk_exec_unlock(key);
    return status;
}

#if defined(WANG_FREESTANDING) && !defined(WANG_FS_OWNED_PACKET_V1) && \
    !defined(WANG_FS_CASE_V1) && !defined(WANG_FS_CASE_LINKED_V2) && \
    !defined(WANG_PRIVATE_SERIAL_I32_V1)
/* Ordinary FS only. A turn owns no data. No raw result is a public index;
 * in particular REPROBE is not a timeout value, success or a permit. */
typedef enum {
    WK_PAIR_REPROBE, WK_PAIR_LEFT, WK_PAIR_RIGHT, WK_PAIR_INVALID,
    WK_PAIR_REFUSED, WK_PAIR_CANCELLED, WK_PAIR_FAULT
} WkPairTag;
typedef struct { WkPairTag tag; WkStatus status; } WkPairResult;

static WkPairTag wk_pair_probe(WkChannel *left, WkChannel *right) {
    WkChannel *lo = (WkU64)left <= (WkU64)right ? left : right;
    WkChannel *hi = lo == left ? right : left;
    WkWaitKey a = wk_channel_key(lo), b = wk_channel_key(hi);
    wk_exec_lock(a);
    if (lo != hi) wk_exec_lock(b);
    WkChannelTag l = wk_ring_probe_locked(left);
    WkChannelTag r = lo == hi ? l : wk_ring_probe_locked(right);
    if (lo != hi) wk_exec_unlock(b);
    wk_exec_unlock(a);
    if (l == WK_INVALID || r == WK_INVALID) return WK_PAIR_INVALID;
    if (l == WK_VALUE || l == WK_CLOSED) return WK_PAIR_LEFT;
    if (r == WK_VALUE || r == WK_CLOSED) return WK_PAIR_RIGHT;
    return WK_PAIR_REPROBE;
}

/* S generation check and waiter registration form ONE operation. A prior
 * send/close/cancellation cannot be missed between snapshot and CV sleep.
 * Timeout, spurious wake and version change all require a new snapshot. */
static WkWait wk_pair_wait_after(WkU64 observed, WkU32 slice_ms) {
    WkWait wait = {WK_WAIT_FAULT, wk_fault(WK_SITE_WAIT, WK_INTERNAL, 0, 0)};
    if (!slice_ms || slice_ms > 1000u) return wait;
    WkWaitKey key = wk_selector_key();
    wk_exec_lock(key);
    if (fs_channel_select_version == ~(WkU64)0) {
        wait.status = wk_fault(WK_SITE_SIGNAL, WK_INTERNAL, 0, 0);
    } else if (fs_channel_select_version != observed) {
        wait.tag = WK_NOT_WAITED;
        wait.status = wk_ok();
    } else {
        wait = wk_exec_wait_locked(key, slice_ms);
        wait.status = wk_channel_wait_status(wait);
    }
    wk_exec_unlock(key);
    return wait;
}

/* Both checks read the real active task under G, never an expected pointer
 * supplied by the caller. Rejection and cancellation are distinct. */
static WkPairResult wk_pair_guard(WkTask *expected) {
    WkTask *current = 0;
    WkPairResult result = {WK_PAIR_FAULT, wk_exec_current(&current)};
    if (result.status.site != WK_SITE_OK) return result;
    WkWaitKey key = wk_graph_key();
    wk_exec_lock(key);
    if (current != expected || (current && !current->fallible)) result.tag = WK_PAIR_REFUSED;
    else if (wk_cancel_requested_locked(current)) result.tag = WK_PAIR_CANCELLED;
    else result.tag = WK_PAIR_REPROBE;
    wk_exec_unlock(key);
    return result;
}

/* The eventual wrapper must already have proved synchronous root (expected
 * null) or ordinary fallible task and live borrows. No such proof here.
 * At most one finite CV wait plus a full reprobe per turn. */
static WkPairResult wk_pair_turn(WkChannel *left, WkChannel *right,
                                 WkTask *expected, WkU32 slice_ms) {
    WkPairResult result = {WK_PAIR_INVALID, wk_ok()};
    if (!left || !right || !slice_ms || slice_ms > 1000u) return result;
    result.tag = WK_PAIR_FAULT;
    result.status = wk_exec_init();
    if (result.status.site != WK_SITE_OK) return result;

    WkWaitKey key = wk_selector_key();
    for (unsigned pass = 0; ; ++pass) {
        wk_exec_lock(key);
        WkU64 observed = fs_channel_select_version;
        wk_exec_unlock(key);
        if (observed == ~(WkU64)0) {
            result.status = wk_fault(WK_SITE_SIGNAL, WK_INTERNAL, 0, 0);
            return result;
        }
        result = wk_pair_guard(expected);
        if (result.tag != WK_PAIR_REPROBE) return result;
        WkPairTag choice = wk_pair_probe(left, right);
        result = wk_pair_guard(expected);
        if (result.tag != WK_PAIR_REPROBE) return result;
        if (choice != WK_PAIR_REPROBE || pass != 0) {
            result.tag = choice;
            return result;
        }
        result.tag = WK_PAIR_FAULT;
        result.status = wk_exec_grow_before_block();
        if (result.status.site != WK_SITE_OK) return result;
        result.status = wk_pair_wait_after(observed, slice_ms).status;
        if (result.status.site != WK_SITE_OK) return result;
    }
}
#endif
