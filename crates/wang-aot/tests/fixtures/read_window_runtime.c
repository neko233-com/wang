/* Run against the production byte-op source with an allocator that must never
 * be entered while a caller-stack read window is constructed. */
#include <assert.h>
#include <stdint.h>
#include <stddef.h>
#undef _WIN32

typedef uint64_t t_u64;
typedef struct TWangStr { char *data; uint64_t len, cap; } TWangStr;
static unsigned allocations, failures;

static void *t_alloc(size_t n) { (void)n; ++allocations; return NULL; }
static TWangStr *t_wstr_new(const char *s, int64_t n) {
    (void)s; (void)n; ++allocations; return NULL;
}
static int t_sys_hex_dec(const char *s, t_u64 n, unsigned char *out) {
    (void)s; (void)n; (void)out; return 1;
}
static void wang_fail(const char *msg, size_t n) { (void)msg; (void)n; ++failures; }
#include "../../src/bytes_runtime.inc"

int main(void) {
    char marker[] = "abcd";
    TWangStr owner = { marker, 4, 4 };
    TWangStr view = { NULL, 0, 0 };
    int64_t owner_ptr = (intptr_t)&owner, view_ptr = (intptr_t)&view;
    assert(wang_bytes_op(12, owner_ptr, 1, 3, view_ptr) == view_ptr);
    assert(view.data == marker + 1 && view.len == 2 && view.cap == 2);
    marker[1] = 'X';
    assert(wang_bytes_op(2, view_ptr, 0, 0, 0) == 'X');
    assert(wang_bytes_op(12, owner_ptr, 4, 4, view_ptr) == view_ptr);
    assert(view.data == marker + 4 && view.len == 0);
    assert(wang_bytes_op(12, owner_ptr, -1, 4, view_ptr) == 0);
    assert(wang_bytes_op(12, owner_ptr, 2, INT64_MAX, view_ptr) == 0);
    assert(failures == 2 && allocations == 0);

    const int64_t some_u8 = 1 << 8;
    marker[0] = 0;
    ((unsigned char *)marker)[1] = 255;
    assert(wang_bytes_op(13, owner_ptr, 0, some_u8, 0) == some_u8);
    assert(wang_bytes_op(13, owner_ptr, 1, some_u8, 0) == (some_u8 | 255));
    assert(wang_bytes_op(13, owner_ptr, INT64_MIN, some_u8, 0) == 0);
    assert(wang_bytes_op(13, owner_ptr, INT64_MAX, some_u8, 0) == 0);
    assert(wang_bytes_op(13, owner_ptr, 4, some_u8, 0) == 0);
    TWangStr empty = { NULL, 0, 0 };
    assert(wang_bytes_op(13, (intptr_t)&empty, 0, some_u8, 0) == 0);
    assert(failures == 2 && allocations == 0);
    return 0;
}
