/* Inactive, single-threaded internal assertions, not a runner. Include
 * after task_wk1_channel_ops.inc. The future isolated harness must be the
 * verified synchronous root, with no other traffic. It retains exclusive
 * ownership of the actual adapter allocations throughout; no publication,
 * synthetic task, callback, case grant, sleep or unbounded channel wait.
 */
#define WK_CHANNEL_CHECK(expr) do { if (!(expr)) { failure = __LINE__; goto done; } } while (0)

#if defined(WANG_FREESTANDING) && !defined(WANG_FS_OWNED_PACKET_V1) && \
    !defined(WANG_FS_CASE_V1) && !defined(WANG_FS_CASE_LINKED_V2) && \
    !defined(WANG_PRIVATE_SERIAL_I32_V1)
static WkU64 wk_channel_fixture_version(void) {
    WkWaitKey key = wk_selector_key();
    wk_exec_lock(key);
    WkU64 version = fs_channel_select_version;
    wk_exec_unlock(key);
    return version;
}

static int wk_channel_pair_fixture(WkChannel *left, WkChannel *right) {
    int failure = 0;
    WkPairResult pair;
    WkChannelResult value;
    WkWait wait;
    WkU64 before;
    WK_CHANNEL_CHECK(wk_pair_turn(left, right, 0, 0).tag == WK_PAIR_INVALID);
    WK_CHANNEL_CHECK(wk_pair_turn(left, right, 0, 0xffffffffu).tag == WK_PAIR_INVALID);
    pair = wk_pair_turn(left, right, 0, 1);
    WK_CHANNEL_CHECK(pair.status.site == WK_SITE_OK && pair.tag == WK_PAIR_REPROBE);

    /* Deterministic pulse inside the snapshot/registration gap. No wall
     * clock inference. Also check alias ordering and reversed arguments. */
    before = wk_channel_fixture_version();
    WK_CHANNEL_CHECK(wk_pair_probe(left, right) == WK_PAIR_REPROBE);
    value = wk_send(right, 0, 0);
    WK_CHANNEL_CHECK(value.status.site == WK_SITE_OK && value.tag == WK_SENT);
    wait = wk_pair_wait_after(before, 1);
    WK_CHANNEL_CHECK(wait.status.site == WK_SITE_OK && wait.tag == WK_NOT_WAITED);
    WK_CHANNEL_CHECK(wk_pair_turn(left, right, 0, 1).tag == WK_PAIR_RIGHT);
    WK_CHANNEL_CHECK(wk_pair_turn(right, left, 0, 1).tag == WK_PAIR_LEFT);
    WK_CHANNEL_CHECK(wk_pair_turn(right, right, 0, 1).tag == WK_PAIR_LEFT);
    value = wk_send(left, -7, 0);
    WK_CHANNEL_CHECK(value.status.site == WK_SITE_OK && value.tag == WK_SENT);
    WK_CHANNEL_CHECK(wk_pair_turn(left, right, 0, 1).tag == WK_PAIR_LEFT);
    WK_CHANNEL_CHECK(wk_pair_turn(right, left, 0, 1).tag == WK_PAIR_LEFT);
    value = wk_receive(left, 0);
    WK_CHANNEL_CHECK(value.status.site == WK_SITE_OK && value.tag == WK_VALUE && value.value == -7);
    value = wk_receive(right, 0);
    WK_CHANNEL_CHECK(value.status.site == WK_SITE_OK && value.tag == WK_VALUE && !value.value);

    before = wk_channel_fixture_version();
    WK_CHANNEL_CHECK(wk_pair_probe(left, right) == WK_PAIR_REPROBE);
    WK_CHANNEL_CHECK(wk_close(right).site == WK_SITE_OK);
    wait = wk_pair_wait_after(before, 1);
    WK_CHANNEL_CHECK(wait.status.site == WK_SITE_OK && wait.tag == WK_NOT_WAITED);
    WK_CHANNEL_CHECK(wk_pair_turn(left, right, 0, 1).tag == WK_PAIR_RIGHT);
    WK_CHANNEL_CHECK(wk_receive(right, 0).tag == WK_CLOSED);
done:
    return failure;
}
#endif

static int wk_channel_ops_fixture(void) {
    WkChannel *left = 0, *right = 0;
    WkChannelResult r;
    int failure = 0;
    WK_CHANNEL_CHECK(wk_exec_init().site == WK_SITE_OK);
    WK_CHANNEL_CHECK(wk_exec_channel_new(1, &left).site == WK_SITE_OK && left);
    WK_CHANNEL_CHECK(wk_exec_channel_new(1, &right).site == WK_SITE_OK && right);
#if defined(WANG_FREESTANDING) && !defined(WANG_FS_OWNED_PACKET_V1) && \
    !defined(WANG_FS_CASE_V1) && !defined(WANG_FS_CASE_LINKED_V2) && \
    !defined(WANG_PRIVATE_SERIAL_I32_V1)
    failure = wk_channel_pair_fixture(left, right);
    if (failure) goto done;
#endif
    WK_CHANNEL_CHECK(wk_receive(0, 0).tag == WK_INVALID);
    WK_CHANNEL_CHECK(wk_receive(left, 0).tag == WK_EMPTY);
    r = wk_send(left, 0, 0);
    WK_CHANNEL_CHECK(r.tag == WK_SENT && r.status.site == WK_SITE_OK);
    WK_CHANNEL_CHECK(wk_send(left, 11, 0).tag == WK_FULL);
    WK_CHANNEL_CHECK(wk_close(left).site == WK_SITE_OK);
    WK_CHANNEL_CHECK(wk_close(left).site == WK_SITE_OK);
    WK_CHANNEL_CHECK(wk_send(left, 4, 0).tag == WK_CLOSED);
    r = wk_receive(left, 0);
    WK_CHANNEL_CHECK(r.tag == WK_VALUE && !r.value && r.status.site == WK_SITE_OK);
    r = wk_receive(left, 0);
    WK_CHANNEL_CHECK(r.tag == WK_CLOSED && r.status.site == WK_SITE_OK);
done:
    if (right) wk_exec_channel_abandon(right);
    if (left) wk_exec_channel_abandon(left);
    return failure;
}

#undef WK_CHANNEL_CHECK
