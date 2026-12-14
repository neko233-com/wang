/* Local integer handles. Strong and weak owners share one control block.
 * Operations serialized by a shared lock are atomic across task workers. */
typedef struct OwnCell {
    int64_t strong, weak;
    slot_t value;
} OwnCell;
typedef struct OwnFrame {
    int64_t owners, refs, len, cap;
    slot_t *slots;
    int ended;
} OwnFrame;
typedef struct OwnRef {
    OwnFrame *frame;
    int64_t index;
} OwnRef;
#if defined(_WIN32)
static void *own_lock;
static void own_enter(void) { AcquireSRWLockExclusive(&own_lock); }
static void own_leave(void) { ReleaseSRWLockExclusive(&own_lock); }
#else
static pthread_mutex_t own_lock = PTHREAD_MUTEX_INITIALIZER;
static void own_enter(void) { pthread_mutex_lock(&own_lock); }
static void own_leave(void) { pthread_mutex_unlock(&own_lock); }
#endif
#define OWN_FAIL(msg) wang_fail(msg, sizeof(msg) - 1)

slot_t wang_ownership(int64_t op, slot_t a, slot_t b) {
    if (op == 220) {
        OwnCell *cell = (OwnCell *)t_alloc(sizeof(OwnCell));
        if (!cell) { OWN_FAIL("ownership: allocation failed"); return 0; }
        cell->strong = 1;
        cell->weak = 0;
        cell->value = a;
        return (intptr_t)cell;
    }
    if (op == 228) {
        OwnFrame *frame = (OwnFrame *)t_alloc(sizeof(OwnFrame));
        if (!frame) { OWN_FAIL("arena: allocation failed"); return 0; }
        t_zero(frame, sizeof(*frame));
        frame->owners = 1;
        return (intptr_t)frame;
    }
    if (!a) {
        if (op == 227 || op == 232) OWN_FAIL("ownership: empty handle");
        return 0;
    }
    if (op < 228) {
        OwnCell *cell = (OwnCell *)(intptr_t)a;
        slot_t result = 0;
        own_enter();
        switch (op) {
            case 221: case 225: /* clone / weak upgrade */
                if (cell->strong) { ++cell->strong; result = a; }
                break;
            case 222: if (!--cell->strong) cell->value = 0; break;
            case 223: ++cell->weak; result = a; break;
            case 224: --cell->weak; break;
            case 226: result = cell->strong; break;
            case 227: result = cell->value; break;
        }
        int dead = !cell->strong && !cell->weak;
        own_leave();
        if (dead) t_free(cell);
        return result;
    }

    /* Frames do not cross threads. End frees all slots at once; outstanding
     * references retain only the dead frame descriptor, never freed data. */
    OwnRef *ref = (OwnRef *)(intptr_t)a;
    OwnFrame *frame = (op == 232 || op == 233) ? ref->frame : (OwnFrame *)(intptr_t)a;
    if (op == 229) {
        if (frame->ended) { OWN_FAIL("arena: frame has ended"); return 0; }
        if (frame->len == frame->cap) {
            int64_t cap = frame->cap ? frame->cap * 2 : 16;
            slot_t *slots = (slot_t *)t_alloc(cap * sizeof(slot_t));
            if (!slots) { OWN_FAIL("arena: allocation failed"); return 0; }
            if (frame->slots) {
                t_copy(slots, frame->slots, frame->len * sizeof(slot_t));
                t_free(frame->slots);
            }
            frame->cap = cap;
            frame->slots = slots;
        }
        ref = (OwnRef *)t_alloc(sizeof(OwnRef));
        if (!ref) { OWN_FAIL("arena: allocation failed"); return 0; }
        ref->frame = frame;
        ref->index = frame->len;
        frame->slots[frame->len++] = b;
        ++frame->refs;
        return (intptr_t)ref;
    }
    if (op == 230) return frame->len;
    if (op == 232) {
        if (frame->ended) { OWN_FAIL("arena: frame has ended"); return 0; }
        return frame->slots[ref->index];
    }
    if (op == 233) { --frame->refs; t_free(ref); }
    if (op == 234) --frame->owners;
    if (op == 231 || !frame->owners) {
        frame->ended = 1;
        if (frame->slots) t_free(frame->slots);
        frame->slots = 0;
        frame->len = frame->cap = 0;
    }
    if (!frame->owners && !frame->refs) t_free(frame);
    return 0;
}
