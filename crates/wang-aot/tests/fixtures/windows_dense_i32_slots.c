/* Standalone allocator-lifecycle fixture for the production dense list body.
 * Only this translation unit substitutes allocator entry points. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(x) do { if (!(x)) abort(); } while (0)
static void *t_alloc(uint64_t bytes);
static void t_free(void *p);
static void wang_fail(const char *message, int64_t size);
#define GetProcessHeap probe_heap
#define HeapAlloc probe_heap_new
#define HeapReAlloc probe_heap_resize
#define HeapFree probe_heap_release
#include "../../src/dense_list_runtime.inc"
#undef GetProcessHeap
#undef HeapAlloc
#undef HeapReAlloc
#undef HeapFree

static void *descriptor, *backing;
static uint64_t live_bytes;
static unsigned allocs, moves, frees, failures, refuse_resize;
static int heap_marker;

static void *t_alloc(uint64_t bytes) {
    CHECK(bytes == sizeof(TDenseI32) && !descriptor);
    descriptor = malloc((size_t)bytes);
    CHECK(descriptor);
    return descriptor;
}
static void t_free(void *p) {
    CHECK(p && p == descriptor);
    free(p);
    descriptor = NULL;
}
static void wang_fail(const char *message, int64_t size) {
    const char expected[] = "collection allocation failed";
    CHECK(size == sizeof(expected) - 1 && !memcmp(message, expected, (size_t)size));
    ++failures;
}
void *probe_heap(void) { return &heap_marker; }
void *probe_heap_new(void *heap, unsigned long flags, uint64_t bytes) {
    CHECK(heap == &heap_marker && !flags && !backing && bytes == 16);
    backing = malloc((size_t)bytes);
    CHECK(backing);
    live_bytes = bytes;
    ++allocs;
    return backing;
}
void *probe_heap_resize(void *heap, unsigned long flags, void *p, uint64_t bytes) {
    CHECK(heap == &heap_marker && !flags && p && p == backing && bytes == 2 * live_bytes);
    if (refuse_resize) {
        refuse_resize = 0;
        return NULL;
    }
    void *next = malloc((size_t)bytes);
    CHECK(next);
    memcpy(next, p, (size_t)live_bytes);
    free(p); /* force a move and retire the prior block */
    backing = next;
    live_bytes = bytes;
    ++moves;
    return next;
}
int probe_heap_release(void *heap, unsigned long flags, void *p) {
    CHECK(heap == &heap_marker && !flags && p && p == backing);
    free(p);
    backing = NULL;
    live_bytes = 0;
    ++frees;
    return 1;
}

int main(void) {
    wang_dense_i32_drop(wang_dense_i32_new()); /* empty: descriptor only */
    CHECK(!descriptor && !allocs && !moves && !frees);
    for (int pass = 0; pass < 2; ++pass) {
        int64_t h = wang_dense_i32_new();
        for (int i = 0; i < 1024; ++i) wang_dense_i32_push(h, i - 512);
        CHECK(live_bytes == 4096 && wang_dense_i32_len(h) == 1024);
        void *old = backing;
        refuse_resize = 1;
        wang_dense_i32_push(h, 77);
        CHECK(!refuse_resize && failures == (unsigned)pass + 1);
        CHECK(backing == old && live_bytes == 4096 && wang_dense_i32_len(h) == 1024);
        wang_dense_i32_push(h, 77);
        CHECK(live_bytes == 8192 && wang_dense_i32_len(h) == 1025);
        for (int i = 0; i < 1024; ++i) CHECK(wang_dense_i32_get(h, i) == i - 512);
        CHECK(wang_dense_i32_get(h, 1024) == 77);
        wang_dense_i32_drop(h);
        CHECK(!descriptor && !backing && !live_bytes);
    }
    CHECK(allocs == 2 && moves == 18 && frees == 2 && failures == 2);
    return 0;
}
