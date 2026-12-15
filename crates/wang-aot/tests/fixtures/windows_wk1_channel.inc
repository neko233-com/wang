/* Local-only WK1 ring assertions. Include after task_channel_win64.inc
 * in a future isolated fixture TU. No entry point or platform hook.
 * Exclusive stack storage stands in for C ownership, not for a live
 * adapter, published handle, selector registration, or a waiter.
 */
#define WK_RING_CHECK(cond) do { if (!(cond)) return __LINE__; } while (0)

static int wk_ring_fixture(void) {
    WK_RING_CHECK(wk_ring_capacity(-1) == 1 && wk_ring_capacity(0) == 1);
    WK_RING_CHECK(wk_ring_capacity(1) == 1 && wk_ring_capacity(3) == 3);
    WK_RING_CHECK(wk_ring_capacity(1000000) == 1000000);
    WK_RING_CHECK(wk_ring_capacity(1000001) == 1000000);
    WK_RING_CHECK(wk_ring_capacity(0x100000001ll) == 1000000);

    WkI64 words[3] = {11, 22, 33};
    WkChannel ring = {words, 3, 0, 0, 0};
    WK_RING_CHECK(wk_ring_probe_locked(&ring) == WK_EMPTY);
    WkChannelResult r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_EMPTY && r.status.site == WK_SITE_OK);
    WK_RING_CHECK(!ring.len && !ring.head && !ring.closed);
    WK_RING_CHECK(words[0] == 11 && words[1] == 22 && words[2] == 33);

    WK_RING_CHECK(wk_ring_send_locked(&ring, -7).tag == WK_SENT);
    WK_RING_CHECK(wk_ring_send_locked(&ring, 0).tag == WK_SENT);
    WK_RING_CHECK(wk_ring_send_locked(&ring, 31).tag == WK_SENT);
    r = wk_ring_send_locked(&ring, 90);
    WK_RING_CHECK(r.tag == WK_FULL && r.status.site == WK_SITE_OK);
    WK_RING_CHECK(ring.len == 3 && !ring.head && !ring.closed);
    WK_RING_CHECK(words[0] == -7 && !words[1] && words[2] == 31);

    r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_VALUE && r.value == -7);
    WK_RING_CHECK(ring.len == 2 && ring.head == 1);
    WK_RING_CHECK(wk_ring_send_locked(&ring, 0x100000001ll).tag == WK_SENT);
    WK_RING_CHECK(wk_ring_close_locked(&ring).site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_close_locked(&ring).site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_probe_locked(&ring) == WK_VALUE);
    WK_RING_CHECK(wk_ring_probe_locked(&ring) == WK_VALUE);
    r = wk_ring_send_locked(&ring, 91);
    WK_RING_CHECK(r.tag == WK_CLOSED && r.status.site == WK_SITE_OK);
    WK_RING_CHECK(ring.closed && ring.data == words && ring.cap == 3);
    WK_RING_CHECK(ring.len == 3 && ring.head == 1);
    WK_RING_CHECK(words[0] == 0x100000001ll && !words[1] && words[2] == 31);

    r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_VALUE && r.value == 0 && r.status.site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_send_locked(&ring, 92).tag == WK_CLOSED);
    r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_VALUE && r.value == 31 && !ring.head);
    r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_VALUE && r.value == 0x100000001ll);
    WK_RING_CHECK(wk_ring_probe_locked(&ring) == WK_CLOSED);
    r = wk_ring_receive_locked(&ring);
    WK_RING_CHECK(r.tag == WK_CLOSED && r.status.site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_close_locked(&ring).site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_send_locked(&ring, 93).tag == WK_CLOSED);
    WK_RING_CHECK(ring.closed && !ring.len && ring.head == 1 && ring.data == words);
    WK_RING_CHECK(words[0] == 0x100000001ll && !words[1] && words[2] == 31);

    WkI64 one = 5;
    WkChannel other = {&one, 1, 0, 0, 0};
    WK_RING_CHECK(wk_ring_send_locked(&other, 0).tag == WK_SENT);
    WK_RING_CHECK(wk_ring_send_locked(&other, 1).tag == WK_FULL);
    WK_RING_CHECK(!one && !other.head && other.len == 1);
    r = wk_ring_receive_locked(&other);
    WK_RING_CHECK(r.tag == WK_VALUE && !r.value && !other.head && !other.len);
    WK_RING_CHECK(wk_ring_close_locked(&other).site == WK_SITE_OK);
    WK_RING_CHECK(wk_ring_probe_locked(&other) == WK_CLOSED);
    WK_RING_CHECK(ring.closed && !ring.len && ring.head == 1);
    return 0;
}

#undef WK_RING_CHECK
