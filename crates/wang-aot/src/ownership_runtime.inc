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

/* Only the slot array uses this allocator. The freestanding Wang heap
 * does not recycle large buffers. Keep even the first 16/32 slots on
 * the same heap as their successors; never infer ownership from size. */
#if defined(_WIN64) && defined(WANG_FREESTANDING)
extern void *GetProcessHeap(void);
extern void *HeapAlloc(void *heap, unsigned long flags, uint64_t bytes);
extern int HeapFree(void *heap, unsigned long flags, void *p);

static slot_t *own_slots_new(uint64_t bytes) {
    void *heap = GetProcessHeap();
    return heap ? (slot_t *)HeapAlloc(heap, 0, bytes) : 0;
}

static int own_slots_release(slot_t *p) {
    void *heap = GetProcessHeap();
    return heap && HeapFree(heap, 0, p);
}
#else
static slot_t *own_slots_new(uint64_t bytes) {
    return (slot_t *)t_alloc(bytes);
}

static int own_slots_release(slot_t *p) {
    t_free(p);
    return 1;
}
#endif

/* Bound both signed doubling and byte count before multiplication. */
static int64_t own_slots_next(int64_t cap) {
    const uint64_t max_slots = ((uint64_t)-1 >> 1) / sizeof(slot_t);
    if ((uint64_t)cap > max_slots / 2) return 0;
    return cap ? cap * 2 : 16;
}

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
        if (op == 227 || op == 232 || op == 235) OWN_FAIL("ownership: empty handle");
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
            int64_t cap = own_slots_next(frame->cap);
            if (!cap) { OWN_FAIL("arena: allocation failed"); return 0; }
            slot_t *slots = own_slots_new((uint64_t)cap * sizeof(slot_t));
            if (!slots) { OWN_FAIL("arena: allocation failed"); return 0; }
            /* References hold indices, not element addresses. */
            slot_t *old = frame->slots;
            if (old) t_copy(slots, old, (uint64_t)frame->len * sizeof(slot_t));
            frame->cap = cap;
            frame->slots = slots;
            if (old && !own_slots_release(old)) {
                OWN_FAIL("arena: slot release failed");
                return 0;
            }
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
    if (op == 235) {
        /* Only a live lexical owner may be retained. End changes slot
         * access, not the lifetime of its still-owned descriptor. */
        const int64_t max_owners = (int64_t)(((uint64_t)-1) >> 1);
        if (frame->owners <= 0 || frame->owners == max_owners) {
            OWN_FAIL("arena: owner retain rejected");
            return 0;
        }
        ++frame->owners;
        return a;
    }
    if (op == 232) {
        if (frame->ended) { OWN_FAIL("arena: frame has ended"); return 0; }
        return frame->slots[ref->index];
    }
    if (op == 233) { --frame->refs; t_free(ref); }
    if (op == 234) --frame->owners;
    if (op == 231 || !frame->owners) {
        slot_t *slots = frame->slots;
        frame->ended = 1;
        frame->slots = 0;
        frame->len = frame->cap = 0;
        if (slots && !own_slots_release(slots)) OWN_FAIL("arena: slot release failed");
    }
    if (!frame->owners && !frame->refs) t_free(frame);
    return 0;
}
