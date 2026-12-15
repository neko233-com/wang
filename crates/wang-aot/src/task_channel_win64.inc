/* Inactive WK1 ring transitions, after task_wk1_{types,decisions}.inc.
 *
 * A real caller owns the same-mode channel's C gate throughout ONE step.
 * The adapter owns the ring and cap words of storage for its lifetime.
 * Neither this code nor close releases that storage or interprets a word
 * as an owner. Bounds checks do not authenticate a handle or its extent.
 *
 * These are NOT wk_send, wk_receive or wk_close. Still required: current
 * task cancellation outside C, recheck around growth and atomic waits,
 * wake under C after a commit and selector notification after releasing C.
 * None of that may replay a committed push/pop on a later wake fault.
 * No public Closed/error projection or cross-mode capability follows.
 */

/* Native bound before adapter allocation. Never clamp live metadata. */
static WkU32 wk_ring_capacity(WkI64 requested) {
    if (requested < 1) return 1;
    if (requested > 1000000) return 1000000;
    return (WkU32)requested;
}

/* One-ring metadata only. VALUE and CLOSED both mean read-ready. This is
 * not a pair selector: that separately requires a simultaneous snapshot
 * (ascending C order, same C once), left bias and the S-version protocol. */
static WkChannelTag wk_ring_probe_locked(const WkChannel *ring) {
    if (!ring || !ring->data || ring->cap != wk_ring_capacity(ring->cap) ||
        ring->len > ring->cap || ring->head >= ring->cap ||
        (ring->closed != 0 && ring->closed != 1)) return WK_INVALID;
    if (ring->len) return WK_VALUE;
    return ring->closed ? WK_CLOSED : WK_EMPTY;
}

static WkChannelResult wk_ring_send_locked(WkChannel *ring, WkI64 value) {
    WkChannelResult result = {WK_INVALID, 0, wk_ok()};
    if (wk_ring_probe_locked(ring) == WK_INVALID) return result;
    if (ring->closed) {
        result.tag = WK_CLOSED;
    } else if (ring->len == ring->cap) {
        result.tag = WK_FULL;
    } else {
        /* Both addends < cap <= 1,000,000. One wrap at most. */
        WkU32 tail = ring->head + ring->len;
        if (tail >= ring->cap) tail -= ring->cap;
        ring->data[tail] = value;
        ++ring->len;
        result.tag = WK_SENT;
    }
    return result;
}

static WkChannelResult wk_ring_receive_locked(WkChannel *ring) {
    WkChannelResult result = {WK_INVALID, 0, wk_ok()};
    if (wk_ring_probe_locked(ring) == WK_INVALID) return result;
    result = wk_read_choice(ring);
    if (result.tag == WK_VALUE) {
        if (++ring->head == ring->cap) ring->head = 0;
        --ring->len;
    }
    return result;
}

/* Repeated close is successful and preserves every buffered word. */
static WkStatus wk_ring_close_locked(WkChannel *ring) {
    if (wk_ring_probe_locked(ring) == WK_INVALID)
        return wk_fault(WK_SITE_CONTRACT, WK_INTERNAL, 0, 0);
    if (!ring->closed) ring->closed = 1;
    return wk_ok();
}
