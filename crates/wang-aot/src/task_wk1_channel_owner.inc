/* Inactive WK1 ordinary channels only. Include ONCE, after the selected
 * Win64 adapter, graph, ring and task_wk1_channel_ops.inc. No legacy handle
 * conversion, test/serial role, root/worker admission or public entry.
 *
 * A trusted creator supplies unique stable zeroed owner storage. It must
 * outlive withdrawal AND reclamation. Only a copied private ref travels;
 * a Wang i64 alone cannot recover its epoch. There must be no raw access
 * outside this protocol after publication. Neither Close nor a pin count
 * proves the creator has finished: the creator must separately prove no
 * future users are owed admission before beginning withdrawal.
 */
#if !defined(WANG_FS_OWNED_PACKET_V1) && !defined(WANG_FS_CASE_V1) && \
    !defined(WANG_FS_CASE_LINKED_V2) && !defined(WANG_PRIVATE_SERIAL_I32_V1)

typedef struct { WkI64 handle; WkU64 epoch; } WkChannelRef;
typedef struct { WkChannelRef ref; } WkChannelOwner;

/* The only stack record. Never move, copy or overwrite a live use. The
 * registry stores its numeric identity, NEVER a link into the stack. */
typedef struct {
    WkChannelRef ref;
    WkU64 serial;
    WkChannel *ring;
} WkChannelUse;

typedef struct WkChannelPin {
    WkU64 serial, borrower;
    struct WkChannelPin *next;
} WkChannelPin;

typedef enum {
    WK_CH_PUBLISHED, WK_CH_WITHDRAWING, WK_CH_DRAINING, WK_CH_UNCERTAIN
} WkChannelPhase;

typedef struct WkChannelEntry {
    WkChannelRef ref;
    WkU64 creator, last_serial;
    WkChannel *ring;
    WkChannelPhase phase;
    WkChannelPin first;
    struct WkChannelEntry *next;
} WkChannelEntry;

/* One adapter, one G. Never use C data (including closed or len) under G. */
static WkChannelEntry *wk_channel_registry;
static WkU64 wk_channel_epoch;

static WkStatus wk_channel_contract(void) {
    return wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
}

static int wk_channel_same(WkChannelRef a, WkChannelRef b) {
    return a.epoch && a.epoch == b.epoch && a.handle && a.handle == b.handle;
}

static WkChannelEntry *wk_channel_find_locked(WkChannelRef ref) {
    for (WkChannelEntry *e = wk_channel_registry; e; e = e->next)
        if (wk_channel_same(e->ref, ref)) return e;
    return 0;
}

static int wk_channel_owned_locked(WkChannelEntry *e, const WkChannelOwner *owner) {
    return e && owner && e->creator == (WkU64)owner && wk_channel_same(e->ref, owner->ref);
}

/* Always create internally. No registration of an arbitrary old address.
 * The caller may distribute owner->ref only after successful return. */
static WkStatus wk_channel_publish(WkChannelOwner *owner, WkI64 requested) {
    if (!owner) return wk_channel_contract();
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    void *storage;
    status = wk_exec_alloc_zero(sizeof(WkChannelEntry), &storage);
    if (status.site != WK_SITE_OK) return status;
    WkChannelEntry *fresh = (WkChannelEntry *)storage;
    status = wk_exec_channel_new(wk_ring_capacity(requested), &fresh->ring);
    if (status.site != WK_SITE_OK) {
        wk_exec_free(fresh);
        return status;
    }
    fresh->creator = (WkU64)owner;
    fresh->ref.handle = (WkI64)(WkU64)fresh->ring;
    fresh->phase = WK_CH_PUBLISHED;
    wk_exec_lock(wk_graph_key());
    int vacant = !owner->ref.epoch && !owner->ref.handle && wk_channel_epoch != ~(WkU64)0;
    for (WkChannelEntry *e = wk_channel_registry; vacant && e; e = e->next)
        if (e->creator == fresh->creator) vacant = 0;
    if (vacant) {
        fresh->ref.epoch = ++wk_channel_epoch;
        fresh->next = wk_channel_registry;
        wk_channel_registry = fresh;
        owner->ref = fresh->ref;
    }
    wk_exec_unlock(wk_graph_key());
    if (vacant) return wk_ok();
    wk_exec_channel_abandon(fresh->ring); /* never published */
    wk_exec_free(fresh);
    return wk_channel_contract();
}

typedef enum { WK_USE_REFUSED, WK_USE_GROW, WK_USE_HELD } WkChannelTake;

/* One pin per distinct channel per operation. Concurrent sends, receives
 * and Close must NOT exclude one another. One inline slot, then recycle
 * slots up to peak simultaneous use; no allocation while holding G.
 * Only wk_channel_borrow supplies a spare; never pass external storage. */
static WkChannelTake wk_channel_take_use_locked(WkChannelRef ref, WkChannelUse *use,
                                                WkChannelPin **spare) {
    WkChannelEntry *e = wk_channel_find_locked(ref);
    if (!e || e->phase != WK_CH_PUBLISHED || e->last_serial == ~(WkU64)0 ||
        !use || use->serial || use->ring || use->ref.epoch || use->ref.handle)
        return WK_USE_REFUSED;
    WkChannelPin *pin = &e->first;
    while (pin && (pin->serial || pin->borrower)) pin = pin->next;
    if (!pin) {
        if (!spare || !*spare) return WK_USE_GROW;
        pin = *spare;
        *spare = 0;
        pin->next = e->first.next;
        e->first.next = pin;
    }
    pin->serial = ++e->last_serial;
    pin->borrower = (WkU64)use;
    use->serial = pin->serial;
    use->ref = e->ref;
    use->ring = e->ring;
    return WK_USE_HELD;
}

/* Only the synchronous caller after the LAST unlock / wake / S pulse.
 * Close or withdrawal never revokes an outstanding borrow. A lost or
 * mismatched ticket cannot remove someone else's pin. No untrusted ring
 * pointer is dereferenced. */
static WkStatus wk_channel_return_use_locked(WkChannelUse *use) {
    if (!use || !use->serial) return wk_channel_contract();
    WkChannelEntry *e = wk_channel_find_locked(use->ref);
    if (!e || e->ring != use->ring) return wk_channel_contract();
    for (WkChannelPin *p = &e->first; p; p = p->next) {
        if (p->serial != use->serial || p->borrower != (WkU64)use) continue;
        p->serial = p->borrower = 0;
        WkChannelUse empty = {0};
        *use = empty;
        return wk_ok();
    }
    return wk_channel_contract();
}

/* No lock on entry. If growth races withdrawal or a return, revalidate in
 * full. Fresh spare is private until consumed by exactly one reservation. */
static WkStatus wk_channel_borrow(WkChannelRef ref, WkChannelUse *use) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    WkChannelPin *spare = 0;
    for (;;) {
        wk_exec_lock(wk_graph_key());
        WkChannelTake take = wk_channel_take_use_locked(ref, use, &spare);
        wk_exec_unlock(wk_graph_key());
        if (take != WK_USE_GROW) {
            if (spare) wk_exec_free(spare);
            return take == WK_USE_HELD ? wk_ok() : wk_channel_contract();
        }
        void *storage;
        status = wk_exec_alloc_zero(sizeof(WkChannelPin), &storage);
        if (status.site != WK_SITE_OK) return status;
        spare = (WkChannelPin *)storage;
    }
}

/* No bare unpin on an unknown return path. This hook is for synchronous
 * completions only, including a reported failure AFTER all gate exits.
 * The failure is never authority to retry a committed operation. */
static WkStatus wk_channel_settle(WkChannelUse *use, WkStatus primary) {
    wk_exec_lock(wk_graph_key());
    WkStatus cleanup = wk_channel_return_use_locked(use);
    wk_exec_unlock(wk_graph_key());
    if (cleanup.site != WK_SITE_OK) wk_exec_note(cleanup);
    return wk_first_status(primary, cleanup);
}

static WkChannelResult wk_published_exchange(WkChannelRef ref, WkI64 word,
                                              int sending, int blocking) {
    WkChannelUse use = {0};
    WkStatus status = wk_channel_borrow(ref, &use);
    if (status.site != WK_SITE_OK) return wk_channel_failure(status);
    WkChannelResult result = sending ? wk_send(use.ring, word, blocking)
                                     : wk_receive(use.ring, blocking);
    result.status = wk_channel_settle(&use, result.status);
    return result;
}

/* Ordinary Close is itself a borrower. It preserves publication so
 * receivers can drain buffered words even after the closer has returned. */
static WkStatus wk_published_close(WkChannelRef ref) {
    WkChannelUse use = {0};
    WkStatus status = wk_channel_borrow(ref, &use);
    if (status.site != WK_SITE_OK) return status;
    status = wk_close(use.ring);
    return wk_channel_settle(&use, status);
}

#if defined(WANG_FREESTANDING)
/* The caller still owes proof of the actual ordinary role and turn.
 * Hold both pins across the entire bounded observation, even if one side
 * closes before the other is acquired. A true alias shares a single pin. */
static WkPairResult wk_published_pair_turn(WkChannelRef left, WkChannelRef right,
                                           WkTask *expected, WkU32 slice_ms) {
    WkPairResult result = {WK_PAIR_INVALID, wk_ok()};
    if (!slice_ms || slice_ms > 1000u) return result;
    WkChannelUse a = {0}, b = {0};
    result.tag = WK_PAIR_FAULT;
    result.status = wk_channel_borrow(left, &a);
    if (result.status.site != WK_SITE_OK) return result;
    int alias = wk_channel_same(left, right);
    if (!alias) result.status = wk_channel_borrow(right, &b);
    if (result.status.site == WK_SITE_OK) {
        result = wk_pair_turn(a.ring, alias ? a.ring : b.ring, expected, slice_ms);
        if (!alias) result.status = wk_channel_settle(&b, result.status);
    }
    result.status = wk_channel_settle(&a, result.status);
    if (result.status.site != WK_SITE_OK) result.tag = WK_PAIR_FAULT;
    return result;
}
#endif

/* Final creator-only withdrawal is NOT a public Close. The phase itself
 * retains exclusive withdrawal ownership across the unlocked close and
 * final notifications. No new borrower can enter, but every earlier pin
 * may still return. A wake failure quarantines instead of implying quiet. */
static WkStatus wk_channel_withdraw(const WkChannelOwner *owner, WkChannelRef expected) {
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    wk_exec_lock(wk_graph_key());
    WkChannelEntry *e = wk_channel_find_locked(expected);
    if (!wk_channel_owned_locked(e, owner) || e->phase != WK_CH_PUBLISHED) {
        wk_exec_unlock(wk_graph_key());
        return wk_channel_contract();
    }
    e->phase = WK_CH_WITHDRAWING;
    WkChannel *ring = e->ring;
    wk_exec_unlock(wk_graph_key());
    status = wk_close(ring);
    wk_exec_lock(wk_graph_key());
    e = wk_channel_find_locked(expected);
    if (!wk_channel_owned_locked(e, owner) || e->phase != WK_CH_WITHDRAWING) {
        wk_exec_unlock(wk_graph_key());
        return wk_first_status(status, wk_channel_contract());
    }
    e->phase = status.site == WK_SITE_OK ? WK_CH_DRAINING : WK_CH_UNCERTAIN;
    wk_exec_unlock(wk_graph_key());
    return status;
}

/* Owner-only, never waits. Ok + reclaimed=0 means outstanding pins, not
 * permission to reclaim. The unique unlink under G transfers storage to
 * this call. Nothing calls abandon on a published channel. Both current
 * adapters really allocate the ring-first owner and data separately; SRW
 * and CONDITION_VARIABLE have no destructor. No C/S/G held at free. */
static WkStatus wk_channel_try_reap(WkChannelOwner *owner, WkChannelRef expected,
                                    int *reclaimed) {
    if (!reclaimed) return wk_channel_contract();
    *reclaimed = 0;
    WkStatus status = wk_exec_init();
    if (status.site != WK_SITE_OK) return status;
    wk_exec_lock(wk_graph_key());
    WkChannelEntry **link = &wk_channel_registry;
    while (*link && !wk_channel_same((*link)->ref, expected)) link = &(*link)->next;
    WkChannelEntry *e = *link;
    if (!wk_channel_owned_locked(e, owner) || e->phase != WK_CH_DRAINING) {
        wk_exec_unlock(wk_graph_key());
        return wk_channel_contract();
    }
    for (WkChannelPin *p = &e->first; p; p = p->next) {
        if (p->serial || p->borrower) {
            wk_exec_unlock(wk_graph_key());
            return wk_ok();
        }
    }
    *link = e->next;
    owner->ref.handle = 0;
    owner->ref.epoch = 0;
    wk_exec_unlock(wk_graph_key());
    while (e->first.next) {
        WkChannelPin *p = e->first.next;
        e->first.next = p->next;
        wk_exec_free(p);
    }
    wk_exec_free(e->ring->data);
#if defined(WANG_FREESTANDING)
    wk_exec_free((WkFsChannel *)e->ring);
#else
    wk_exec_free((WkPoolChannel *)e->ring);
#endif
    wk_exec_free(e);
    *reclaimed = 1;
    return wk_ok();
}
#endif
