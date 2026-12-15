/* Source-only WK1 contract checks. Not an adapter or a second scheduler.
 * Same-TU access to the actual FS records, constants and checked decoder.
 * No test hook runs a Wang callback, creates work, or fabricates a runtime
 * receipt. All inputs below are local, unregistered decision-table values.
 */
#define WANG_FREESTANDING 1
#define __ImageBase wang_wk1_fixture_image_base
#include "../../src/runtime.c"
#undef __ImageBase
#include "../../src/task_wk1_types.inc"
#include "../../src/task_wk1_api.inc"
#include "../../src/task_wk1_decisions.inc"

#define CHECK_WK(expr) do { if (!(expr)) return __LINE__; } while (0)

static int wk_fixture_layout(void) {
    WkFrame f = {0};
    WkTask t = {0};
    const unsigned char *base = (const unsigned char *)&f;
    CHECK_WK((const unsigned char *)&f.slots[0] - base == 48);
    CHECK_WK((const unsigned char *)&f.slots[16] - base == 48 + 128);
    CHECK_WK((const unsigned char *)&f.slots[17] - base == 48 + 136);
    CHECK_WK((const unsigned char *)&f.delivery - base == 232);
    CHECK_WK((const unsigned char *)&t.registry_next - (const unsigned char *)&t == 120);
#if defined(WANG_PRIVATE_SERIAL_I32_V1)
    CHECK_WK((const unsigned char *)&f.observed_i32 - base == 240);
    CHECK_WK(sizeof(FsSerial) <= 256 && FS_SERIAL_STAGE == 13);
#endif
    return 0;
}

/* A genuine function type, never invoked by the decision helpers. */
static WkI64 wk_fixture_entry(void *data, WkI64 pc, WkI64 input) {
    (void)data; (void)pc; (void)input;
    return -1;
}

static int wk_fixture_delivery(void) {
    WkTask t = {0};
    CHECK_WK(wk_publication(&t, 0) == WK_DEFER);
    t.body_finished = 1;
    t.children = 1;
    CHECK_WK(wk_publication(&t, 1) == WK_DEFER);
    WkArm pending = wk_arm_choice(&t, 0, 0);
    WkArm cancelled_waiter = wk_arm_choice(&t, 0, 1);
    CHECK_WK(pending.park && pending.delivery == FS_RESUME_WAITING);
    CHECK_WK(!cancelled_waiter.park && cancelled_waiter.delivery == FS_RESUME_WAITING);
    CHECK_WK(!t.requested && !t.done && t.children == 1);
    t.children = 0;
    CHECK_WK(wk_publication(&t, 0) == WK_COMPLETE);
    CHECK_WK(wk_publication(&t, 1) == WK_CANCEL);
    t.child_cancelled = 1;
    CHECK_WK(wk_publication(&t, 0) == WK_CANCEL);
    t.child_failed = 1;
    CHECK_WK(wk_publication(&t, 1) == WK_FAIL);
    t.child_cancelled = 0;
    t.child_failed = 0;
    t.done = 1;
    CHECK_WK(wk_publication(&t, 0) == WK_ALREADY_PUBLISHED);
    for (int outcome = 0; outcome != 3; ++outcome) {
        t.terminal_failed = outcome == 2;
        t.terminal_cancelled = outcome == 1;
        WkArm arm = wk_arm_choice(&t, 0, 0);
        CHECK_WK(!arm.park && arm.delivery == fs_resume_terminal(&t));
        CHECK_WK(wk_join_input(WK_CAPTURED_PLAN, 1, 1, arm.delivery) ==
                 (outcome == 0 ? WK_JOIN_TRUE : WK_JOIN_FALSE));
    }
    CHECK_WK(wk_arm_choice(&t, 1, 0).delivery == FS_RESUME_CYCLE);
    CHECK_WK(wk_join_input(WK_CAPTURED_PLAN, 1, 1, FS_RESUME_CYCLE) == WK_JOIN_FALSE);
    CHECK_WK(wk_join_input(WK_CAPTURED_PLAN, 1, 1, FS_RESUME_WAITING) == WK_REFUSE);
    CHECK_WK(wk_join_input(WK_CAPTURED_PLAN, 1, 0, FS_RESUME_START) == WK_REFUSE);
    return 0;
}

static int wk_fixture_rearm(void) {
    WkTask t = {0}, other = {0};
    WkFrame f = {0};
    f.task = &t;
    f.entry = wk_fixture_entry;
    f.admitted = 1;
    f.sites = 3;
    f.pc = 2;
    f.delivery = FS_RESUME_COMPLETED;
    /* 1 -> 2; 2 -> 2 or 3. Two iterations, alternate slot at PC2.
     * Captures are merely distinct scalar inputs to the shape proof. */
    f.targets = (3ull << WANG_RESUME_SELECTOR_BITS) |
                (2ull << (WANG_RESUME_SELECTOR_BITS + WANG_RESUME_CAPTURES)) |
                (2ull << WANG_RESUME_ALT_PC_SHIFT) | (1ull << WANG_RESUME_ALT_SLOT_SHIFT);
    f.edges = (1ull << 1) | (1ull << 9) | (1ull << 10);
    f.slots[0] = 11;
    f.slots[1] = 22;
    f.remaining = 1;
    CHECK_WK(wk_resume_plan(f.sites, f.targets, f.edges, f.slots) == WK_CAPTURED_PLAN);
    WkActivation lease = {{WK_RESUME, &t, &f}, WK_JOIN, 2, 5, 1};
    CHECK_WK(wk_ordinary_binding(&lease, &t, 5));
    CHECK_WK(!wk_ordinary_binding(&lease, &other, 5));
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 1));
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 6));
    lease.role = WK_TIMER_JOIN;
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 5));
    lease.role = WK_JOIN;
    lease.open = 0;
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 5));
    lease.open = 1;
    lease.pc = 1;
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 5));
    lease.pc = 2;
    f.delivery = FS_RESUME_WAITING;
    CHECK_WK(!wk_ordinary_binding(&lease, &t, 5));
    CHECK_WK(wang_resume_selected_slot(f.targets, 2, f.remaining) == 0);
    WkStep repeat = wk_captured_step(&f, 2);
    CHECK_WK(repeat.kind == WK_REARM && !repeat.remaining && repeat.slot == 1);
    CHECK_WK(f.remaining == 1 && f.pc == 2 && !f.target_link && !f.dormant_link);
    f.remaining = repeat.remaining;
    CHECK_WK(wk_captured_step(&f, 2).kind == WK_INVALID_STEP);
    CHECK_WK(wk_captured_step(&f, 1).kind == WK_INVALID_STEP);
    CHECK_WK(wk_captured_step(&f, 3).kind == WK_REARM);
    CHECK_WK(wk_captured_step(&f, 0).kind == WK_STOP);
    f.slots[1] = f.slots[0];
    CHECK_WK(wk_resume_plan(f.sites, f.targets, f.edges, f.slots) == WK_NO_PLAN);
    return 0;
}

static int wk_fixture_deadline(void) {
    WkI64 args[WANG_RESUME_CAPTURES] = {0};
    WkPlan plan = wk_resume_plan(1, WANG_RESUME_PRODUCED_DEADLINE, 0, args);
    CHECK_WK(plan == WK_DEADLINE_PLAN);
    CHECK_WK(wk_resume_plan(2, WANG_RESUME_PRODUCED_DEADLINE, 0, args) == WK_NO_PLAN);
    CHECK_WK(wk_join_input(plan, 1, 0, FS_RESUME_START) == WK_START_TIMER);
    CHECK_WK(wk_join_input(plan, 1, 1, FS_RESUME_START) == WK_REFUSE);
    CHECK_WK(wk_join_input(plan, 1, 0, FS_RESUME_COMPLETED) == WK_REFUSE);
    CHECK_WK(wk_join_input(plan, 1, 1, FS_RESUME_FAILED) == WK_JOIN_FALSE);
    CHECK_WK(wk_duration(0).tag == WK_NO_TIMER);
    CHECK_WK(wk_duration(1).tag == WK_TIMER_REQUEST && !wk_duration(1).ms);
    CHECK_WK(wk_duration(0x80000001ll).ms == -2147483648ll);
    CHECK_WK(wk_duration(0x100000000ll).ms == -1);
    CHECK_WK(wk_duration(-1).tag == WK_BAD_DURATION);
    CHECK_WK(wk_duration(0x100000001ll).tag == WK_BAD_DURATION);
    CHECK_WK(wk_timer_admission(-1, 0, 0, 1) == FS_DEADLINE_OUT_OF_RANGE);
    CHECK_WK(wk_timer_admission(60000, 1, 255, 1) == FS_DEADLINE_NONE);
    CHECK_WK(wk_timer_admission(60001, 0, 256, 0) == FS_DEADLINE_OUT_OF_RANGE);
    CHECK_WK(wk_timer_admission(0, 0, 256, 0) == FS_DEADLINE_UNAVAILABLE);
    CHECK_WK(wk_timer_admission(0, 1, 256, 0) == FS_DEADLINE_CAPACITY);
    CHECK_WK(wk_timer_admission(0, 1, 0, 0) == FS_DEADLINE_UNAVAILABLE);
    return 0;
}

static int wk_fixture_status(void) {
    WkI64 zero = 0;
    WkChannel ring = {&zero, 1, 1, 0, 1};
    WkChannelResult result = wk_read_choice(&ring);
    CHECK_WK(result.tag == WK_VALUE && !result.value && ring.len == 1);
    ring.len = 0;
    CHECK_WK(wk_read_choice(&ring).tag == WK_CLOSED);
    ring.closed = 0;
    CHECK_WK(wk_read_choice(&ring).tag == WK_EMPTY);
    CHECK_WK(wk_read_choice(0).tag == WK_INVALID);
    CHECK_WK(wk_hresult(WK_SITE_INIT, 1u).site == WK_SITE_OK);
    WkStatus original = wk_hresult(WK_SITE_INIT, 0x80004005u);
    WkStatus close = wk_fault(WK_SITE_CLOSE, WK_WIN32, 0, 0);
    WkStatus first = wk_first_status(original, close);
    CHECK_WK(first.site == WK_SITE_INIT && first.source == WK_HRESULT);
    CHECK_WK(first.has_code && first.code == 0x80004005u);
    CHECK_WK(wk_first_status(wk_ok(), close).site == WK_SITE_CLOSE && !close.has_code);
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    int line = wk_fixture_layout();
    if (!line) line = wk_fixture_delivery();
    if (!line) line = wk_fixture_rearm();
    if (!line) line = wk_fixture_deadline();
    if (!line) line = wk_fixture_status();
    return line;
}
