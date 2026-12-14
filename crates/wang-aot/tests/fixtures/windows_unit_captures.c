/* Exercise the Win64 admission word and live dispatcher. The opaque payload
 * addresses below are test receipts, not production Arc ownership evidence. */
#define WANG_FREESTANDING 1
#define __ImageBase wang_unit_captures_image_base
#include "../../src/runtime.c"
#undef __ImageBase

#define REQUIRE(expr) do { if (!(expr)) return __LINE__; } while (0)
#define SLOT_ZERO (1ll << 16)
#define UNIT (SLOT_ZERO | (1ll << 40))
#define EXTRA(n) ((fs_i64)(n) << 41)
#define OWNER (1ll << 43)

typedef struct {
    fs_i64 target, second, third, kind, control;
    int calls, releases;
} Receipt;

static void finished(fs_ptr unused) { (void)unused; }

static fs_i64 entry(fs_ptr raw, fs_i64 pc, fs_i64 control) {
    fs_i64 *slots = (fs_i64 *)raw;
    Receipt *r = (Receipt *)(fs_size_t)slots[1];
    if (control == 2) {
        ++r->releases;
        return 0;
    }
    if (pc != 1) return -1;
    ++r->calls;
    r->target = slots[0];
    r->second = slots[2];
    r->third = slots[3];
    r->kind = slots[WANG_RESUME_I32_KIND];
    r->control = control;
    return 0;
}

static int accepted(fs_i64 target, fs_i64 layout, fs_i64 a2, fs_i64 a3) {
    Receipt receipt = {0};
    fs_i64 handle = wang_task_spawn_resumable((fs_i64)(fs_size_t)entry, 1, layout, 0,
        target, (fs_i64)(fs_size_t)&receipt, a2, a3);
    REQUIRE(handle && wang_task_join(handle));
    wang_task_drain();
    REQUIRE(!fs_live_resume && !fs_pending_workers && !fs_dormant_resumes);
    REQUIRE(receipt.calls == 1 && receipt.releases == 1);
    REQUIRE(receipt.target == target && receipt.second == a2 && receipt.third == a3);
    if (layout == SLOT_ZERO) {
        REQUIRE(receipt.control == 1 && receipt.kind == 0); /* ordinary Join */
    } else {
        REQUIRE(!receipt.control && receipt.kind == FS_CHILD_READY);
    }
    return 0;
}

fs_i32 main(fs_i32 argc, char **argv) {
    (void)argc; (void)argv;
    fs_i64 target = wang_task_spawn((fs_i64)(fs_size_t)finished, 0, 0);
    REQUIRE(target && wang_task_join(target));
    wang_task_drain();
    Receipt unused = {0};
    fs_i64 token = (fs_i64)(fs_size_t)&unused;
    fs_i64 callback = (fs_i64)(fs_size_t)entry;
    fs_i64 before = fs_next_worker_id;
    FsTaskRec *head = fs_task_registry;

    /* Reject without registering a worker or consuming any capture. */
#define REJECT(word,b,c,d) REQUIRE(!wang_task_spawn_resumable(callback, 1, word, 0, target, b, c, d))
    REJECT(UNIT, 0, 0, 0);
    REJECT(UNIT, token, 1, 0);
    REJECT(UNIT, token, 0, 1);
    REJECT(UNIT | EXTRA(1), token, 0, 1);
    REJECT(UNIT | EXTRA(1) | OWNER, token, token, -1);
    REJECT(UNIT | EXTRA(3), token, 1, 1);
    REJECT(UNIT | EXTRA(3) | OWNER, token, token, 0);
    REJECT(UNIT | OWNER, token, 0, 0);
    REJECT(UNIT | OWNER, token, token, 0);
    REJECT(UNIT | EXTRA(1) | OWNER, token, 0, 0);
    REJECT(UNIT | EXTRA(2) | OWNER, token, 0, 1);
    REJECT(UNIT | EXTRA(2) | (1ll << 44), token, 0, 0);
    REJECT(UNIT | EXTRA(2) | WANG_RESUME_PRODUCED_I32, token, 0, 0);
    REJECT(UNIT | EXTRA(2) | WANG_RESUME_PRODUCED_DEADLINE, token, 0, 0);
    REJECT(UNIT | EXTRA(2) | (1ll << 17), token, 0, 0);
    REJECT(UNIT | EXTRA(2) | 1, token, 0, 0);
    REJECT(SLOT_ZERO | EXTRA(1), token, 0, 0);
    REJECT(SLOT_ZERO | OWNER, token, 0, 0);
#undef REJECT
    REQUIRE(!unused.calls && !unused.releases);
    REQUIRE(fs_task_registry == head && fs_next_worker_id == before);
    REQUIRE(!fs_pending_workers && !fs_live_resume && !fs_dormant_resumes);

    int line;
    if ((line = accepted(target, UNIT, 0, 0))) return line;
    if ((line = accepted(target, UNIT | EXTRA(1), 0, 0))) return line;
    if ((line = accepted(target, UNIT | EXTRA(1) | OWNER, token, 0))) return line;
    if ((line = accepted(target, UNIT | EXTRA(2), 0, 0))) return line;
    if ((line = accepted(target, UNIT | EXTRA(2), 0x402b800000000000ll, 1))) return line;
    if ((line = accepted(target, UNIT | EXTRA(2) | OWNER, token, -19))) return line;
    return accepted(target, SLOT_ZERO, 0, -19);
}
