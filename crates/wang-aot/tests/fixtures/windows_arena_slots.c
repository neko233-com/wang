/* Standalone x64 MSVC control. Intercept the actual slot allocator only in
 * this translation unit; the production object has no counters or hooks. */
#if !defined(_WIN64)
#error This fixture requires Win64
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(ok) do { if (!(ok)) { \
    fprintf(stderr, "arena check failed at %d: %s\n", __LINE__, #ok); \
    exit(1); \
} } while (0)
typedef int64_t slot_t;
extern void AcquireSRWLockExclusive(void *);
extern void ReleaseSRWLockExclusive(void *);
extern void *HeapAlloc(void *, unsigned long, uint64_t);
extern int HeapFree(void *, unsigned long, void *);
static void *t_alloc(uint64_t);
static void t_free(void *);
static void wang_fail(const char *, int64_t);
#define t_copy memcpy
#define t_zero(p, n) memset((p), 0, (n))
#define WANG_FREESTANDING 1
#define HeapAlloc tracked_allocate
#define HeapFree tracked_release
#include "../../src/ownership_runtime.inc"
#undef HeapAlloc
#undef HeapFree

/* The test substitutes only descriptor/ref storage and diagnostics. */
static unsigned descriptors, attempts, allocations, releases, live, failures;
static uint64_t bytes, peak;
static struct { void *ptr; uint64_t size; } blocks[3];
static int refuse;
static const char *expected;

static void *t_alloc(uint64_t n) {
    CHECK(n == sizeof(OwnFrame) || n == sizeof(OwnRef));
    void *p = malloc(n);
    CHECK(p);
    ++descriptors;
    return p;
}
static void t_free(void *p) {
    CHECK(p && descriptors);
    --descriptors;
    free(p);
}
static void wang_fail(const char *message, int64_t len) {
    CHECK(expected && len == (int64_t)strlen(expected));
    CHECK(!memcmp(message, expected, (size_t)len));
    expected = NULL;
    ++failures;
}

void *tracked_allocate(void *heap, unsigned long flags, uint64_t n) {
    CHECK(heap && heap == GetProcessHeap() && !flags);
    ++attempts;
    if (refuse) { refuse = 0; return NULL; }
    CHECK(live < 3 && n && n % sizeof(slot_t) == 0);
    void *p = HeapAlloc(heap, flags, n);
    CHECK(p && (uintptr_t)p % sizeof(slot_t) == 0);
    for (unsigned i = 0; i < live; ++i) CHECK(blocks[i].ptr != p);
    blocks[live].ptr = p;
    blocks[live++].size = n;
    ++allocations;
    bytes += n;
    if (bytes > peak) peak = bytes;
    return p;
}

int tracked_release(void *heap, unsigned long flags, void *p) {
    CHECK(heap && heap == GetProcessHeap() && !flags && p);
    unsigned i = 0;
    while (i < live && blocks[i].ptr != p) ++i;
    CHECK(i < live);
    uint64_t n = blocks[i].size;
    CHECK(HeapFree(heap, flags, p));
    --live;
    if (i != live) blocks[i] = blocks[live];
    blocks[live].ptr = NULL;
    ++releases;
    bytes -= n;
    return 1;
}

static slot_t op(int64_t code, slot_t a) {
    return wang_ownership(code, a, 0);
}

static void boundaries(void) {
    const int64_t last = INT64_MAX / (int64_t)sizeof(slot_t) / 2;
    CHECK(own_slots_next(last) == last * 2);
    CHECK(!own_slots_next(last + 1) && !own_slots_next(INT64_MAX));
    CHECK(!own_slots_next(-1) && !attempts);
    slot_t frame = op(228, 0);
    slot_t refs[65];
    for (int i = 0; i < 65; ++i) {
        if (i == 32) {
            expected = "arena: allocation failed";
            refuse = 1;
            CHECK(!wang_ownership(229, frame, 345));
            CHECK(!expected && !refuse && op(230, frame) == 32);
            CHECK(bytes == 256 && allocations == 2 && releases == 1);
            CHECK(op(232, refs[0]) == -101 && op(232, refs[31]) == -70);
        }
        refs[i] = wang_ownership(229, frame, i - 101);
        CHECK(refs[i] && op(230, frame) == i + 1);
        CHECK(live == 1 && op(232, refs[0]) == -101);
        if (i == 30 || i == 31) CHECK(bytes == 256 && releases == 1);
        if (i == 32 || i == 63) CHECK(bytes == 512 && releases == 2);
        if (i == 64) CHECK(bytes == 1024 && releases == 3);
    }
    for (int i = 0; i < 65; ++i) CHECK(op(232, refs[i]) == i - 101);
    /* An existing reference may still point to the ended descriptor. */
    slot_t alias = refs[0];
    slot_t other = op(228, 0);
    slot_t peer = wang_ownership(229, other, 77);
    CHECK(peer && live == 2 && bytes == 1152);
    op(231, frame);
    op(231, frame);
    CHECK(op(230, frame) == 0 && live == 1 && bytes == 128 && releases == 4);
    expected = "arena: frame has ended";
    CHECK(!op(232, alias) && !expected);
    expected = "arena: frame has ended";
    CHECK(!wang_ownership(229, frame, 1) && !expected);
    op(234, frame);
    for (int i = 0; i < 65; ++i) op(233, refs[i]);
    CHECK(live == 1 && descriptors == 2 && op(232, peer) == 77);
    op(234, other); /* no End: last owner releases backing before last ref */
    CHECK(!live && !bytes && releases == 5);
    /* One dead frame descriptor AND its still-live reference descriptor.
     * Neither keeps the backing alive. Both disappear on the last ref drop. */
    CHECK(descriptors == 2);
    OwnFrame *ended = ((OwnRef *)(intptr_t)peer)->frame;
    CHECK(ended == (OwnFrame *)(intptr_t)other && ended->ended);
    CHECK(!ended->owners && ended->refs == 1);
    CHECK(!ended->slots && !ended->cap && !ended->len);
    expected = "arena: frame has ended";
    CHECK(!op(232, peer) && !expected);
    op(233, peer);
    CHECK(!descriptors && allocations == 5 && releases == 5 && failures == 4);
}

static void alias_lifetime(void) {
    slot_t frame = op(228, 0);
    slot_t ref = wang_ownership(229, frame, 41);
    slot_t alias = op(235, frame);
    OwnFrame *owner = (OwnFrame *)(intptr_t)frame;
    CHECK(ref && alias == frame && owner->owners == 2);
    CHECK(descriptors == 2 && live == 1 && bytes == 128 && allocations == 1);
    op(234, alias);
    CHECK(owner->owners == 1 && !releases && op(232, ref) == 41);
    op(234, frame);
    CHECK(descriptors == 2 && !live && !bytes && releases == 1);
    CHECK(owner->ended && !owner->owners && owner->refs == 1 && !owner->slots);
    expected = "arena: owner retain rejected";
    CHECK(!op(235, frame) && !expected);
    expected = "arena: frame has ended";
    CHECK(!op(232, ref) && !expected);
    op(233, ref);
    CHECK(!descriptors);

    frame = op(228, 0);
    ref = wang_ownership(229, frame, 19);
    alias = op(235, frame);
    CHECK(alias == frame && live == 1 && allocations == 2);
    op(231, alias);
    op(231, frame);
    CHECK(!live && !bytes && releases == 2 && !op(230, frame));
    const slot_t ended_copy = op(235, alias);
    CHECK(ended_copy == frame && descriptors == 2);
    op(233, ref);
    op(234, alias);
    op(234, frame);
    CHECK(descriptors == 1 && !op(230, ended_copy));
    op(234, ended_copy);
    CHECK(!descriptors && !live && releases == 2 && failures == 2);
}

int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "aliases")) {
        alias_lifetime();
        printf("arena aliases: alloc=%u returned=%u live=%u descriptors=%u refusals=%u\n",
               allocations, releases, live, descriptors, failures);
        return 0;
    }
    CHECK(argc == 1);
    boundaries();
    CHECK(peak == 1536);
    for (unsigned pass = 0; pass < 256; ++pass) {
        slot_t frame = op(228, 0);
        for (int i = 0; i < 65; ++i) {
            slot_t ref = wang_ownership(229, frame, i);
            CHECK(ref && op(232, ref) == i);
            op(233, ref);
        }
        if (pass % 2) op(231, frame);
        op(234, frame);
        CHECK(!bytes && !live && !descriptors && peak == 1536);
        CHECK(allocations == 5 + (pass + 1) * 4 && releases == allocations);
    }
    CHECK(attempts == allocations + 1 && failures == 4);
    printf("arena slots: alloc=%u returned=%u live=%u live_bytes=%llu peak_bytes=%llu cycles=256\n",
           allocations, releases, live, (unsigned long long)bytes, (unsigned long long)peak);
    return 0;
}
