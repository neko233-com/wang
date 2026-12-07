/* Native runtime for the Wang Cranelift AOT backend.
 *
 * The generated object owns control flow and calls these C helpers for
 * strings, printing and optional hot-plugin bootstrap. Keep this file
 * dependency-free so every target only needs a C compiler/linker driver.
 */
#if defined(WANG_FREESTANDING)
/* Freestanding build for the in-tree PE linker: NO CRT headers, no libc
 * references. Only the Win32 kernel32 primitives listed below are imported.
 * This branch covers the hello-scale native subset; unused runtime surface is
 * defined as a no-op stub so the linker can resolve every declared symbol.
 */
typedef unsigned char fs_u8;
typedef unsigned int fs_u32;
typedef int fs_i32;
typedef long long fs_i64;
typedef unsigned long long fs_u64;
typedef fs_u64 fs_size_t;
typedef void *fs_ptr;
typedef const void *fs_cptr;
typedef void *fs_handle;
typedef unsigned long fs_dword;
typedef int fs_bool;

/* Minimal kernel32 prototypes (no <windows.h>). x64 calls ignore convention. */
extern fs_handle GetStdHandle(fs_dword nStdHandle);
extern fs_bool WriteFile(fs_handle h, fs_cptr buf, fs_dword len, fs_dword *written, fs_ptr overlapped);
extern fs_ptr VirtualAlloc(fs_ptr addr, fs_size_t size, fs_dword alloc_type, fs_dword protect);
extern fs_bool VirtualFree(fs_ptr addr, fs_size_t size, fs_dword free_type);
extern void ExitProcess(fs_u32 code);

#define FS_STD_OUTPUT ((fs_dword)0xFFFFFFF5) /* -11 */
#define FS_MEM_COMMIT 0x1000
#define FS_MEM_RESERVE 0x2000
#define FS_PAGE_READWRITE 4
#define FS_MEM_RELEASE 0x8000

static fs_ptr fs_arena = 0;
static fs_size_t fs_arena_len = 0;
static fs_size_t fs_arena_used = 0;

static fs_ptr fs_alloc(fs_size_t n) {
    n = (n + 15u) & ~(fs_size_t)15u;
    if (fs_arena_used + n > fs_arena_len) {
        fs_size_t want = fs_arena_len == 0 ? 65536u : fs_arena_len * 2u;
        while (want < fs_arena_used + n) {
            want *= 2u;
        }
        fs_ptr block = VirtualAlloc(0, want, FS_MEM_COMMIT | FS_MEM_RESERVE, FS_PAGE_READWRITE);
        if (block == 0) {
            return 0;
        }
        fs_arena = block;
        fs_arena_len = want;
        fs_arena_used = 0;
    }
    fs_ptr r = (fs_u8 *)fs_arena + fs_arena_used;
    fs_arena_used += n;
    return r;
}

static void *wang_memcpy(void *dst, const void *src, fs_size_t n) {
    fs_u8 *d = (fs_u8 *)dst;
    const fs_u8 *s = (const fs_u8 *)src;
    for (fs_size_t i = 0; i < n; ++i) {
        d[i] = s[i];
    }
    return dst;
}

static void wang_memset(void *dst, int c, fs_size_t n) {
    fs_u8 *d = (fs_u8 *)dst;
    for (fs_size_t i = 0; i < n; ++i) {
        d[i] = (fs_u8)c;
    }
}

static fs_size_t wang_strlen(const char *s) {
    fs_size_t n = 0;
    while (s[n] != '\0') {
        ++n;
    }
    return n;
}

static void fs_write(const char *ptr, fs_size_t len) {
    if (ptr == 0 || len == 0) {
        return;
    }
    fs_handle h = GetStdHandle(FS_STD_OUTPUT);
    fs_dword written = 0;
    WriteFile(h, ptr, (fs_dword)len, &written, 0);
}

typedef struct WangStr {
    char *data;
    fs_size_t len;
} WangStr;

#else
#define _CRT_SECURE_NO_WARNINGS 1
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#if defined(_WIN32)
#include <windows.h>
#else
#include <pthread.h>
#include <time.h>
#include <unistd.h>
#endif

typedef struct WangStr {
    char *data;
    size_t len;
} WangStr;
#endif

#if defined(WANG_FREESTANDING)
/* ---- freestanding implementation (hello-scale subset) ------------------ */

static WangStr *fs_str_alloc(fs_size_t len) {
    WangStr *s = (WangStr *)fs_alloc(sizeof(WangStr));
    if (s == 0) {
        return 0;
    }
    s->data = (char *)fs_alloc(len + 1u);
    if (s->data == 0) {
        return 0;
    }
    s->len = len;
    s->data[len] = '\0';
    return s;
}

WangStr *wang_str_new(const char *ptr, fs_size_t len) {
    WangStr *s = fs_str_alloc(len);
    if (s == 0) {
        return 0;
    }
    if (len != 0 && ptr != 0) {
        wang_memcpy(s->data, ptr, len);
    }
    return s;
}

WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    WangStr *s = fs_str_alloc(alen + blen);
    if (s == 0) {
        return 0;
    }
    if (alen != 0) {
        wang_memcpy(s->data, a->data, alen);
    }
    if (blen != 0) {
        wang_memcpy(s->data + alen, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(fs_i64 value) {
    char buf[32];
    fs_i64 v = value;
    fs_size_t i = sizeof(buf);
    fs_bool neg = v < 0;
    if (neg) {
        v = -v;
    }
    buf[--i] = '\0';
    if (v == 0) {
        buf[--i] = '0';
    }
    while (v > 0 && i > 0) {
        buf[--i] = (char)('0' + (unsigned)(v % 10));
        v /= 10;
    }
    if (neg && i > 0) {
        buf[--i] = '-';
    }
    return wang_str_new(buf + i, wang_strlen(buf + i));
}

WangStr *wang_str_from_float(double value) {
    (void)value;
    return wang_str_new("0", 1);
}

WangStr *wang_str_from_bool(fs_i64 value) {
    return value != 0 ? wang_str_new("true", 4) : wang_str_new("false", 5);
}

fs_i64 wang_str_eq(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    if (alen != blen) {
        return 0;
    }
    if (alen == 0) {
        return 1;
    }
    for (fs_size_t i = 0; i < alen; ++i) {
        if (a->data[i] != b->data[i]) {
            return 0;
        }
    }
    return 1;
}

fs_i64 wang_str_cmp(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    fs_size_t common = alen < blen ? alen : blen;
    for (fs_size_t i = 0; i < common; ++i) {
        if (a->data[i] < b->data[i]) {
            return -1;
        }
        if (a->data[i] > b->data[i]) {
            return 1;
        }
    }
    if (alen == blen) {
        return 0;
    }
    return alen < blen ? -1 : 1;
}

void wang_print_str(const WangStr *s) {
    if (s != 0 && s->len != 0) {
        fs_write(s->data, s->len);
    }
}

void wang_println_str(const WangStr *s) {
    wang_print_str(s);
    fs_write("\n", 1);
}

void wang_print_int(fs_i64 value) {
    WangStr *s = wang_str_from_int(value);
    wang_print_str(s);
}

void wang_println_int(fs_i64 value) {
    WangStr *s = wang_str_from_int(value);
    wang_println_str(s);
}

void wang_print_float(double value) {
    (void)value;
}

void wang_println_float(double value) {
    fs_write("0.0\n", 4);
}

void wang_print_bool(fs_i64 value) {
    fs_write(value != 0 ? "true" : "false", value != 0 ? 4 : 5);
}

void wang_println_bool(fs_i64 value) {
    fs_write(value != 0 ? "true\n" : "false\n", value != 0 ? 5 : 6);
}

/* Unused in the hello subset: defined as stubs so every declared symbol
 * resolves. Channels/tasks/tokens are not functional under freestanding v1. */
fs_i64 wang_channel_create(fs_i64 c) { (void)c; return 0; }
fs_i64 wang_channel_send(fs_i64 h, fs_i64 v) { (void)h; (void)v; return 0; }
fs_i64 wang_channel_try_send(fs_i64 h, fs_i64 v) { (void)h; (void)v; return 0; }
fs_i64 wang_channel_receive(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_channel_try_receive(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_channel_receive_or(fs_i64 h, fs_i64 fb) { (void)h; return fb; }
fs_i64 wang_channel_close(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_channel_closed(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_channel_len(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_channel_capacity(fs_i64 h) { (void)h; return 0; }
fs_ptr wang_task_ctx_new(fs_i64 n, fs_i64 a0, fs_i64 a1, fs_i64 a2, fs_i64 a3) {
    (void)n; (void)a0; (void)a1; (void)a2; (void)a3; return 0;
}
fs_i64 wang_task_spawn(fs_i64 e, fs_i64 ctx, fs_i64 tok) { (void)e; (void)ctx; (void)tok; return 0; }
fs_i64 wang_task_spawn_detached(fs_i64 e, fs_i64 ctx) { (void)e; (void)ctx; return 0; }
fs_i64 wang_task_cancel(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_task_join(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_task_done(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_task_completed(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_task_cancelled(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_token_new(void) { return 0; }
fs_i64 wang_token_cancel(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_token_cancelled(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_token_check(fs_i64 h) { (void)h; return 0; }
fs_i64 wang_cancel_check(void) { return 0; }
void wang_sleep_ms(fs_i64 ms) { (void)ms; }
fs_i64 wang_now_ms(void) { return 0; }

void wang_fail(const char *ptr, fs_size_t len) {
    fs_write("wang: ", 6);
    fs_write(ptr, len);
    fs_write("\n", 1);
    ExitProcess(1);
}

fs_i64 wang_test_run(const char *name, void (*fn)(void)) {
    (void)name; (void)fn; return 1;
}

WangStr *wang_hex_encode(const WangStr *s) { (void)s; return wang_str_new("", 0); }
WangStr *wang_hex_decode(const WangStr *s) { (void)s; return wang_str_new("", 0); }

/* Plugin host extraction/loading is out of scope for the freestanding slice.
 * The generated wrapper proceeds to `main` only when the bootstrap returns a
 * negative value (no host handled); real host binding lands with the plugin
 * phase of the in-tree linker. */
fs_i32 wang_plugin_bootstrap(void) { return -1; }

/* PE entry stub: call the generated `main` (argc, argv) and exit with its code. */
extern fs_i32 main(fs_i32, char **);
void mainCRTStartup(void) {
    fs_i32 code = main(0, (char **)0);
    ExitProcess((fs_u32)code);
}

#else
static WangStr *wang_str_alloc(size_t len) {
    WangStr *s = (WangStr *)malloc(sizeof(WangStr));
    if (s == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    s->data = (char *)malloc(len + 1);
    if (s->data == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    s->len = len;
    s->data[len] = '\0';
    return s;
}

WangStr *wang_str_new(const char *ptr, size_t len) {
    WangStr *s = wang_str_alloc(len);
    if (len != 0 && ptr != NULL) {
        memcpy(s->data, ptr, len);
    }
    return s;
}

WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    WangStr *s = wang_str_alloc(alen + blen);
    if (alen != 0) {
        memcpy(s->data, a->data, alen);
    }
    if (blen != 0) {
        memcpy(s->data + alen, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(int64_t value) {
    char buf[32];
    int n = snprintf(buf, sizeof(buf), "%lld", (long long)value);
    return wang_str_new(buf, (size_t)(n < 0 ? 0 : n));
}

WangStr *wang_str_from_float(double value) {
    char buf[64];
    int n = snprintf(buf, sizeof(buf), "%.15g", value);
    if (n < 0) {
        n = 0;
    }
    if (strchr(buf, '.') == NULL && strchr(buf, 'e') == NULL &&
        strchr(buf, 'E') == NULL && strcmp(buf, "nan") != 0 &&
        strcmp(buf, "inf") != 0 && strcmp(buf, "-inf") != 0) {
        size_t used = (size_t)n;
        if (used + 3 < sizeof(buf)) {
            buf[used++] = '.';
            buf[used++] = '0';
            buf[used] = '\0';
            n = (int)used;
        }
    }
    return wang_str_new(buf, (size_t)n);
}

WangStr *wang_str_from_bool(int64_t value) {
    return value != 0 ? wang_str_new("true", 4) : wang_str_new("false", 5);
}

static int wang_hex_nibble(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

WangStr *wang_hex_encode(const WangStr *s) {
    size_t len = s == NULL ? 0 : s->len;
    WangStr *out = wang_str_alloc(len * 2);
    static const char digits[] = "0123456789abcdef";
    for (size_t i = 0; i < len; i++) {
        unsigned char b = (unsigned char)s->data[i];
        out->data[2 * i] = digits[b >> 4];
        out->data[2 * i + 1] = digits[b & 15];
    }
    out->data[2 * len] = '\0';
    return out;
}

WangStr *wang_hex_decode(const WangStr *s) {
    size_t len = s == NULL ? 0 : s->len;
    size_t max = len / 2;
    WangStr *out = wang_str_alloc(max);
    size_t n = 0;
    for (size_t i = 0; i + 1 < len; i += 2) {
        int hi = wang_hex_nibble((unsigned char)s->data[i]);
        int lo = wang_hex_nibble((unsigned char)s->data[i + 1]);
        if (hi < 0 || lo < 0) continue;
        out->data[n++] = (char)((hi << 4) | lo);
    }
    out->len = n;
    out->data[n] = '\0';
    return out;
}

int64_t wang_str_eq(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    if (alen != blen) {
        return 0;
    }
    if (alen == 0) {
        return 1;
    }
    return memcmp(a->data, b->data, alen) == 0 ? 1 : 0;
}

int64_t wang_str_cmp(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    size_t common = alen < blen ? alen : blen;
    int cmp = common == 0 ? 0 : memcmp(a->data, b->data, common);
    if (cmp != 0) {
        return cmp < 0 ? -1 : 1;
    }
    if (alen == blen) {
        return 0;
    }
    return alen < blen ? -1 : 1;
}

void wang_print_str(const WangStr *s) {
    if (s != NULL && s->len != 0) {
        fwrite(s->data, 1, s->len, stdout);
    }
    fflush(stdout);
}

void wang_println_str(const WangStr *s) {
    wang_print_str(s);
    fputc('\n', stdout);
    fflush(stdout);
}

void wang_print_int(int64_t value) {
    printf("%lld", (long long)value);
    fflush(stdout);
}

void wang_println_int(int64_t value) {
    printf("%lld\n", (long long)value);
    fflush(stdout);
}

void wang_print_float(double value) {
    WangStr *s = wang_str_from_float(value);
    wang_print_str(s);
    free(s->data);
    free(s);
}

void wang_println_float(double value) {
    WangStr *s = wang_str_from_float(value);
    wang_println_str(s);
    free(s->data);
    free(s);
}

void wang_print_bool(int64_t value) {
    fputs(value != 0 ? "true" : "false", stdout);
    fflush(stdout);
}

void wang_println_bool(int64_t value) {
    fputs(value != 0 ? "true\n" : "false\n", stdout);
    fflush(stdout);
}

void wang_panic(const char *ptr, size_t len) {
    fputs("wang: ", stderr);
    if (ptr != NULL && len != 0) {
        fwrite(ptr, 1, len, stderr);
    }
    fputc('\n', stderr);
    fflush(stderr);
    abort();
}

static volatile int wang_test_active = 0;
static volatile int wang_test_failed = 0;
static char wang_test_msg[1024];

/* Assertion / panic failure entry from compiled Wang code. Inside a test
 * binary the diagnostic and failure flag are recorded; execution returns
 * normally to the harness wrapper (the native model has no exceptions to
 * unwind). Outside a test binary this preserves the historical abort.
 */
void wang_fail(const char *ptr, size_t len) {
    if (wang_test_active) {
        size_t n = len;
        if (n >= sizeof(wang_test_msg)) {
            n = sizeof(wang_test_msg) - 1;
        }
        if (ptr != NULL && n != 0) {
            memcpy(wang_test_msg, ptr, n);
        }
        wang_test_msg[n] = '\0';
        wang_test_failed = 1;
        return;
    }
    fputs("wang: ", stderr);
    if (ptr != NULL && len != 0) {
        fwrite(ptr, 1, len, stderr);
    }
    fputc('\n', stderr);
    fflush(stderr);
    abort();
}

/* Per-case wrapper called from the test harness main. Returns 0 when the
 * case passed, 1 when it recorded a failure.
 */
int wang_test_run(const char *name, void (*fn)(void)) {
    wang_test_msg[0] = '\0';
    wang_test_failed = 0;
    wang_test_active = 1;
    fn();
    wang_test_active = 0;
    if (wang_test_failed) {
        fprintf(stderr, "%s\n", wang_test_msg);
        fflush(stderr);
        printf("test %s ... FAILED\n", name);
        fflush(stdout);
        return 1;
    }
    printf("test %s ... ok\n", name);
    fflush(stdout);
    return 0;
}

#ifdef WANG_PLUGINS
#if defined(_WIN32)
#include <windows.h>
typedef unsigned int (*WangAbiVersionFn)(void);
typedef int (*WangRunFn)(const char *);
#else
#include <dlfcn.h>
#include <fcntl.h>
#include <limits.h>
#include <time.h>
#include <unistd.h>
typedef unsigned int (*WangAbiVersionFn)(void);
typedef int (*WangRunFn)(const char *);
#endif

#ifdef WANG_HOST_APPENDED
/* The CLI appends the matching host runtime to the AOT executable:
 * [host bytes][u64 little-endian length]["WANGHOST"]. Nothing is compiled
 * into the object, so the build cache stays small. The trailer is only read
 * when WANG_PLUGIN is set. */
#include <errno.h>
#if defined(__APPLE__)
#include <mach-o/dyld.h>
#endif

static uint64_t wang_host_le64(const unsigned char *p) {
    uint64_t value = 0;
    for (int i = 7; i >= 0; --i) {
        value = (value << 8) | (uint64_t)p[i];
    }
    return value;
}

static int wang_self_path(char *path, size_t cap) {
#if defined(_WIN32)
    DWORD n = GetModuleFileNameA(NULL, path, (DWORD)cap);
    return (n > 0 && (size_t)n < cap) ? 0 : -1;
#elif defined(__APPLE__)
    uint32_t size = (uint32_t)cap;
    return _NSGetExecutablePath(path, &size) == 0 ? 0 : -1;
#else
    ssize_t n = readlink("/proc/self/exe", path, cap - 1);
    if (n <= 0 || (size_t)n >= cap) {
        return -1;
    }
    path[n] = '\0';
    return 0;
#endif
}

static int wang_host_open(unsigned long long *length, FILE **source) {
    char self[4096];
    if (wang_self_path(self, sizeof(self)) != 0) {
        fprintf(stderr, "wang: cannot resolve the AOT executable: %s\n", strerror(errno));
        return -1;
    }
    FILE *file = fopen(self, "rb");
    if (file == NULL) {
        fprintf(stderr, "wang: cannot open %s: %s\n", self, strerror(errno));
        return -1;
    }
    unsigned char tail[16];
    if (fseek(file, -16L, SEEK_END) != 0 || fread(tail, 1, sizeof(tail), file) != sizeof(tail)) {
        fprintf(stderr, "wang: cannot read the AOT trailer from %s\n", self);
        fclose(file);
        return -1;
    }
    if (memcmp(tail + 8, "WANGHOST", 8) != 0) {
        fputs("wang: no appended plugin host trailer\n", stderr);
        fclose(file);
        return -1;
    }
    unsigned long long len = (unsigned long long)wang_host_le64(tail);
    if (len == 0 || len > 512ULL * 1024ULL * 1024ULL) {
        fprintf(stderr, "wang: invalid appended host length %llu\n", len);
        fclose(file);
        return -1;
    }
    if (fseek(file, -(long)(16 + len), SEEK_END) != 0) {
        fputs("wang: cannot seek to the appended plugin host\n", stderr);
        fclose(file);
        return -1;
    }
    *length = len;
    *source = file;
    return 0;
}

static int wang_host_copy(FILE *source, FILE *target, unsigned long long length) {
    unsigned char buffer[8192];
    unsigned long long left = length;
    while (left > 0) {
        size_t want = left < sizeof(buffer) ? (size_t)left : sizeof(buffer);
        size_t got = fread(buffer, 1, want, source);
        if (got != want || fwrite(buffer, 1, got, target) != got) {
            return -1;
        }
        left -= got;
    }
    return 0;
}

#if defined(_WIN32)
static int wang_host_extract(char *path, size_t cap) {
    unsigned long long length = 0;
    FILE *source = NULL;
    if (wang_host_open(&length, &source) != 0) {
        return -1;
    }
    char dir[MAX_PATH];
    DWORD used = GetTempPathA((DWORD)sizeof(dir), dir);
    if (used == 0 || used >= sizeof(dir) || GetTempFileNameA(dir, "wgh", 0, path) == 0) {
        fclose(source);
        return -1;
    }
    FILE *target = fopen(path, "wb");
    if (target == NULL) {
        fclose(source);
        DeleteFileA(path);
        return -1;
    }
    int failed = wang_host_copy(source, target, length) != 0;
    failed = fclose(target) != 0 || failed;
    fclose(source);
    if (failed) {
        DeleteFileA(path);
        return -1;
    }
    (void)cap;
    return 0;
}
#else
static int wang_host_extract(char *path, size_t cap) {
    unsigned long long length = 0;
    FILE *source = NULL;
    if (wang_host_open(&length, &source) != 0) {
        return -1;
    }
    const char *dir = getenv("TMPDIR");
    if (dir == NULL || *dir == '\0') {
        dir = "/tmp";
    }
#if defined(__APPLE__)
    const char *suffix = ".dylib";
#else
    const char *suffix = ".so";
#endif
    int fd = -1;
    for (unsigned int attempt = 0; attempt < 100; ++attempt) {
        int n = snprintf(
            path,
            cap,
            "%s/wang-host-%ld-%lu%s",
            dir,
            (long)getpid(),
            (unsigned long)time(NULL) + attempt,
            suffix);
        if (n < 0 || (size_t)n >= cap) {
            fputs("wang: plugin host path is too long\n", stderr);
            fclose(source);
            return -1;
        }
        fd = open(path, O_CREAT | O_EXCL | O_WRONLY, 0700);
        if (fd >= 0) {
            break;
        }
    }
    if (fd < 0) {
        fprintf(stderr, "wang: cannot create plugin host in %s: %s\n", dir, strerror(errno));
        fclose(source);
        return -1;
    }
    FILE *target = fdopen(fd, "wb");
    if (target == NULL) {
        fprintf(stderr, "wang: cannot open plugin host stream: %s\n", strerror(errno));
        close(fd);
        fclose(source);
        unlink(path);
        return -1;
    }
    int failed = wang_host_copy(source, target, length) != 0;
    failed = fclose(target) != 0 || failed;
    fclose(source);
    if (failed) {
        fprintf(stderr, "wang: cannot write plugin host %s: %s\n", path, strerror(errno));
        unlink(path);
        return -1;
    }
    return 0;
}
#endif
#endif

int wang_plugin_bootstrap(void) {
    const char *plugin = getenv("WANG_PLUGIN");
    if (plugin == NULL || *plugin == '\0') {
        return -1;
    }
    int once = getenv("WANG_PLUGIN_ONCE") != NULL;

#if defined(_WIN32)
#ifdef WANG_HOST_APPENDED
    char path[1024];
    if (wang_host_extract(path, sizeof(path)) != 0) {
        fputs("wang: cannot extract the appended plugin host\n", stderr);
        return 127;
    }
    HMODULE handle = LoadLibraryA(path);
    if (handle == NULL) {
        fprintf(stderr, "wang: cannot load the appended plugin host (error %lu)\n", (unsigned long)GetLastError());
        DeleteFileA(path);
        return 127;
    }
    (void)MoveFileExA(path, NULL, MOVEFILE_DELAY_UNTIL_REBOOT);
#else
    HMODULE handle = LoadLibraryA("wang_host.dll");
    if (handle == NULL) {
        fputs("wang: cannot load wang_host.dll next to the AOT binary\n", stderr);
        return 127;
    }
#endif
    WangAbiVersionFn version = (WangAbiVersionFn)(void *)GetProcAddress(handle, "wang_host_abi_version");
    if (version == NULL || version() != 1) {
        fputs("wang: wang_host.dll ABI mismatch\n", stderr);
        return 127;
    }
    WangRunFn run = (WangRunFn)(void *)GetProcAddress(handle, once ? "wang_host_run" : "wang_host_run_watch");
    if (run == NULL) {
        fputs("wang: wang_host.dll has no plugin entry point\n", stderr);
        return 127;
    }
    return run(plugin);
#else
#ifdef WANG_HOST_APPENDED
    char path[1024];
    if (wang_host_extract(path, sizeof(path)) != 0) {
        fputs("wang: cannot extract the appended plugin host\n", stderr);
        return 127;
    }
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fprintf(stderr, "wang: cannot load the appended plugin host: %s\n", dlerror());
        unlink(path);
        return 127;
    }
    unlink(path);
#else
#if defined(__APPLE__)
    const char *library = "libwang_host.dylib";
#else
    const char *library = "libwang_host.so";
#endif
    void *handle = dlopen(library, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fputs("wang: cannot load libwang_host next to the AOT binary\n", stderr);
        return 127;
    }
#endif
    WangAbiVersionFn version = (WangAbiVersionFn)dlsym(handle, "wang_host_abi_version");
    if (version == NULL || version() != 1) {
        fputs("wang: libwang_host ABI mismatch\n", stderr);
        return 127;
    }
    WangRunFn run = (WangRunFn)dlsym(handle, once ? "wang_host_run" : "wang_host_run_watch");
    if (run == NULL) {
        fputs("wang: libwang_host has no plugin entry point\n", stderr);
        return 127;
    }
    return run(plugin);
#endif
}
#endif

/* ---- Native channels, tasks and cooperative cancellation -----------------
 * These are AOT primitives: handles are pointers widened to int64_t. The
 * generated code calls them directly; no VM or interpreter is involved.
 */
typedef struct WToken {
    volatile int flag;
} WToken;

#if defined(_WIN32)
typedef CRITICAL_SECTION WMutex;
typedef CONDITION_VARIABLE WCond;
static void w_mutex_init(WMutex *m) { InitializeCriticalSection(m); }
static void w_mutex_lock(WMutex *m) { EnterCriticalSection(m); }
static void w_mutex_unlock(WMutex *m) { LeaveCriticalSection(m); }
static void w_cond_init(WCond *c) { InitializeConditionVariable(c); }
static void w_cond_wait(WCond *c, WMutex *m, int ms) {
    SleepConditionVariableCS(c, m, (DWORD)ms);
}
static void w_cond_broadcast(WCond *c) { WakeAllConditionVariable(c); }
#else
typedef pthread_mutex_t WMutex;
typedef pthread_cond_t WCond;
static void w_mutex_init(WMutex *m) { pthread_mutex_init(m, NULL); }
static void w_mutex_lock(WMutex *m) { pthread_mutex_lock(m); }
static void w_mutex_unlock(WMutex *m) { pthread_mutex_unlock(m); }
static void w_cond_init(WCond *c) { pthread_cond_init(c, NULL); }
static void w_cond_wait(WCond *c, WMutex *m, int ms) {
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    ts.tv_sec += ms / 1000;
    ts.tv_nsec += (long)(ms % 1000) * 1000000L;
    if (ts.tv_nsec >= 1000000000L) {
        ts.tv_sec += 1;
        ts.tv_nsec -= 1000000000L;
    }
    pthread_cond_timedwait(c, m, &ts);
}
static void w_cond_broadcast(WCond *c) { pthread_cond_broadcast(c); }
#endif

typedef struct WChannel {
    WMutex mu;
    WCond cv;
    int64_t *data;
    size_t cap;
    size_t len;
    size_t head;
    int closed;
} WChannel;

typedef struct WTask {
    WMutex mu;
    WCond cv;
    WToken *token;
    volatile int done;
    volatile int cancelled;
    void (*entry)(void *);
    void *ctx;
} WTask;

#if defined(_WIN32)
__declspec(thread) static WTask *wang_current_task = NULL;
__declspec(thread) static int wang_cancel_pending = 0;
#else
static _Thread_local WTask *wang_current_task = NULL;
static _Thread_local int wang_cancel_pending = 0;
#endif

static void wang_pool_grow_if_blocked(void);

static void wang_runtime_error(const char *message) {
    fprintf(stderr, "wang: runtime error: %s\n", message);
    fflush(stderr);
    abort();
}

double wang_bits_f64(int64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof(value));
    return value;
}

int64_t wang_channel_create(int64_t capacity) {
    if (capacity < 1) capacity = 1;
    if (capacity > 1000000) capacity = 1000000;
    WChannel *ch = (WChannel *)calloc(1, sizeof(WChannel));
    if (ch == NULL) wang_runtime_error("out of memory creating channel");
    ch->cap = (size_t)capacity;
    ch->data = (int64_t *)calloc(ch->cap, sizeof(int64_t));
    if (ch->data == NULL) wang_runtime_error("out of memory creating channel buffer");
    w_mutex_init(&ch->mu);
    w_cond_init(&ch->cv);
    return (int64_t)(intptr_t)ch;
}

static WChannel *wang_channel(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid channel handle");
    return (WChannel *)(intptr_t)handle;
}

int64_t wang_cancel_check(void) {
    WTask *task = wang_current_task;
    if (task != NULL && task->token != NULL && task->token->flag) {
        wang_cancel_pending = 1;
        return 1;
    }
    return 0;
}

int64_t wang_channel_send(int64_t handle, int64_t value) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    while (ch->len >= ch->cap) {
        if (ch->closed) {
            w_mutex_unlock(&ch->mu);
            wang_runtime_error("send on closed channel");
        }
        if (wang_cancel_check()) {
            w_mutex_unlock(&ch->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&ch->cv, &ch->mu, 5);
    }
    if (ch->closed) {
        w_mutex_unlock(&ch->mu);
        wang_runtime_error("send on closed channel");
    }
    size_t tail = (ch->head + ch->len) % ch->cap;
    ch->data[tail] = value;
    ch->len += 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_try_send(int64_t handle, int64_t value) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->closed || ch->len >= ch->cap) {
        w_mutex_unlock(&ch->mu);
        return 0;
    }
    size_t tail = (ch->head + ch->len) % ch->cap;
    ch->data[tail] = value;
    ch->len += 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_receive(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    while (ch->len == 0) {
        if (ch->closed) {
            w_mutex_unlock(&ch->mu);
            wang_runtime_error("receive from closed channel");
        }
        if (wang_cancel_check()) {
            w_mutex_unlock(&ch->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&ch->cv, &ch->mu, 5);
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_try_receive(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->len == 0) {
        w_mutex_unlock(&ch->mu);
        return 0;
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_receive_or(int64_t handle, int64_t fallback) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    if (ch->len == 0) {
        w_mutex_unlock(&ch->mu);
        return fallback;
    }
    int64_t value = ch->data[ch->head];
    ch->head = (ch->head + 1) % ch->cap;
    ch->len -= 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return value;
}

int64_t wang_channel_close(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    ch->closed = 1;
    w_cond_broadcast(&ch->cv);
    w_mutex_unlock(&ch->mu);
    return 1;
}

int64_t wang_channel_closed(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    int closed = ch->closed;
    w_mutex_unlock(&ch->mu);
    return closed ? 1 : 0;
}

int64_t wang_channel_len(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    w_mutex_lock(&ch->mu);
    int64_t len = (int64_t)ch->len;
    w_mutex_unlock(&ch->mu);
    return len;
}

int64_t wang_channel_capacity(int64_t handle) {
    WChannel *ch = wang_channel(handle);
    return (int64_t)ch->cap;
}

int64_t wang_token_new(void) {
    WToken *token = (WToken *)calloc(1, sizeof(WToken));
    if (token == NULL) wang_runtime_error("out of memory creating cancellation token");
    return (int64_t)(intptr_t)token;
}

static WToken *wang_token(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid cancellation token");
    return (WToken *)(intptr_t)handle;
}

int64_t wang_token_cancel(int64_t handle) {
    WToken *token = wang_token(handle);
    int was = token->flag;
    token->flag = 1;
    return was ? 0 : 1;
}

int64_t wang_token_cancelled(int64_t handle) {
    return wang_token(handle)->flag ? 1 : 0;
}

int64_t wang_token_check(int64_t handle) {
    if (wang_token(handle)->flag) return wang_cancel_check();
    return 0;
}

static void wang_task_run(WTask *task) {
    wang_current_task = task;
    wang_cancel_pending = 0;
    if (task->token != NULL && task->token->flag) {
        task->cancelled = 1;
    } else {
        task->entry(task->ctx);
        if (wang_cancel_pending) task->cancelled = 1;
    }
    wang_current_task = NULL;
    wang_cancel_pending = 0;
    w_mutex_lock(&task->mu);
    task->done = 1;
    w_cond_broadcast(&task->cv);
    w_mutex_unlock(&task->mu);
}

typedef struct WPoolNode {
    WTask *task;
    struct WPoolNode *next;
} WPoolNode;

typedef struct WPool {
    WMutex mu;
    WCond cv;
    WPoolNode *head;
    WPoolNode *tail;
    int idle;
    int threads;
    int queued;
} WPool;

static WPool wang_pool;

#if defined(_WIN32)
static INIT_ONCE wang_pool_once = INIT_ONCE_STATIC_INIT;
static BOOL CALLBACK wang_pool_init_cb(PINIT_ONCE once, PVOID param, PVOID *context) {
    (void)once;
    (void)param;
    (void)context;
    w_mutex_init(&wang_pool.mu);
    w_cond_init(&wang_pool.cv);
    return TRUE;
}
static void wang_pool_init(void) {
    InitOnceExecuteOnce(&wang_pool_once, wang_pool_init_cb, NULL, NULL);
}
#else
static pthread_once_t wang_pool_once = PTHREAD_ONCE_INIT;
static void wang_pool_init_cb(void) {
    w_mutex_init(&wang_pool.mu);
    w_cond_init(&wang_pool.cv);
}
static void wang_pool_init(void) {
    pthread_once(&wang_pool_once, wang_pool_init_cb);
}
#endif

#if defined(_WIN32)
static DWORD WINAPI wang_pool_worker(LPVOID raw);
#else
static void *wang_pool_worker(void *raw);
#endif

static void wang_pool_spawn_worker_locked(void) {
    if (wang_pool.threads >= 1024) return;
    wang_pool.threads += 1;
#if defined(_WIN32)
    HANDLE thread = CreateThread(NULL, 0, wang_pool_worker, NULL, 0, NULL);
    if (thread == NULL) {
        wang_pool.threads -= 1;
        return;
    }
    CloseHandle(thread);
#else
    pthread_t thread;
    if (pthread_create(&thread, NULL, wang_pool_worker, NULL) != 0) {
        wang_pool.threads -= 1;
        return;
    }
    pthread_detach(thread);
#endif
}

#if defined(_WIN32)
static DWORD WINAPI wang_pool_worker(LPVOID raw) {
    (void)raw;
    for (;;) {
        w_mutex_lock(&wang_pool.mu);
        while (wang_pool.head == NULL) {
            wang_pool.idle += 1;
            w_cond_wait(&wang_pool.cv, &wang_pool.mu, 1000);
            wang_pool.idle -= 1;
        }
        WPoolNode *node = wang_pool.head;
        wang_pool.head = node->next;
        if (wang_pool.head == NULL) wang_pool.tail = NULL;
        wang_pool.queued -= 1;
        w_mutex_unlock(&wang_pool.mu);
        wang_task_run(node->task);
        free(node);
    }
    return 0;
}
#else
static void *wang_pool_worker(void *raw) {
    (void)raw;
    for (;;) {
        w_mutex_lock(&wang_pool.mu);
        while (wang_pool.head == NULL) {
            wang_pool.idle += 1;
            w_cond_wait(&wang_pool.cv, &wang_pool.mu, 1000);
            wang_pool.idle -= 1;
        }
        WPoolNode *node = wang_pool.head;
        wang_pool.head = node->next;
        if (wang_pool.head == NULL) wang_pool.tail = NULL;
        wang_pool.queued -= 1;
        w_mutex_unlock(&wang_pool.mu);
        wang_task_run(node->task);
        free(node);
    }
    return NULL;
}
#endif

static void wang_pool_submit(WTask *task) {
    wang_pool_init();
    WPoolNode *node = (WPoolNode *)calloc(1, sizeof(WPoolNode));
    if (node == NULL) wang_runtime_error("out of memory queueing task");
    node->task = task;
    w_mutex_lock(&wang_pool.mu);
    if (wang_pool.tail == NULL) {
        wang_pool.head = node;
    } else {
        wang_pool.tail->next = node;
    }
    wang_pool.tail = node;
    wang_pool.queued += 1;
    if (wang_pool.idle == 0 && wang_pool.threads < 32) {
        wang_pool_spawn_worker_locked();
    } else {
        w_cond_broadcast(&wang_pool.cv);
    }
    w_mutex_unlock(&wang_pool.mu);
}

static void wang_pool_grow_if_blocked(void) {
    wang_pool_init();
    w_mutex_lock(&wang_pool.mu);
    if (wang_pool.idle == 0 && wang_pool.queued > 0) {
        wang_pool_spawn_worker_locked();
    }
    w_mutex_unlock(&wang_pool.mu);
}

int64_t wang_task_ctx_new(int64_t n, int64_t a0, int64_t a1, int64_t a2, int64_t a3) {
    int64_t *ctx = (int64_t *)calloc(5, sizeof(int64_t));
    if (ctx == NULL) wang_runtime_error("out of memory creating task arguments");
    ctx[0] = n;
    ctx[1] = a0;
    ctx[2] = a1;
    ctx[3] = a2;
    ctx[4] = a3;
    return (int64_t)(intptr_t)ctx;
}

int64_t wang_task_spawn(int64_t entry, int64_t ctx, int64_t token_handle) {
    WTask *task = (WTask *)calloc(1, sizeof(WTask));
    if (task == NULL) wang_runtime_error("out of memory creating task");
    w_mutex_init(&task->mu);
    w_cond_init(&task->cv);
    task->token = token_handle == 0 ? (WToken *)calloc(1, sizeof(WToken)) : wang_token(token_handle);
    task->entry = (void (*)(void *))(intptr_t)entry;
    task->ctx = (void *)(intptr_t)ctx;
    wang_pool_submit(task);
    return (int64_t)(intptr_t)task;
}

int64_t wang_task_spawn_detached(int64_t entry, int64_t ctx) {
    return wang_task_spawn(entry, ctx, 0);
}

static WTask *wang_task(int64_t handle) {
    if (handle == 0) wang_runtime_error("invalid task handle");
    return (WTask *)(intptr_t)handle;
}

int64_t wang_task_cancel(int64_t handle) {
    WTask *task = wang_task(handle);
    if (task->token == NULL) return 0;
    int was = task->token->flag;
    task->token->flag = 1;
    return was ? 0 : 1;
}

int64_t wang_task_join(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    while (!task->done) {
        if (wang_cancel_check()) {
            w_mutex_unlock(&task->mu);
            return 0;
        }
        wang_pool_grow_if_blocked();
        w_cond_wait(&task->cv, &task->mu, 5);
    }
    int ok = !task->cancelled;
    w_mutex_unlock(&task->mu);
    return ok ? 1 : 0;
}

int64_t wang_task_done(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int done = task->done;
    w_mutex_unlock(&task->mu);
    return done ? 1 : 0;
}

int64_t wang_task_completed(int64_t handle) {
    WTask *task = wang_task(handle);
    w_mutex_lock(&task->mu);
    int done = task->done && !task->cancelled;
    w_mutex_unlock(&task->mu);
    return done ? 1 : 0;
}

int64_t wang_task_cancelled(int64_t handle) {
    WTask *task = wang_task(handle);
    return (task->token != NULL && task->token->flag) ? 1 : 0;
}

void wang_sleep_ms(int64_t ms) {
    while (ms > 0) {
        if (wang_cancel_check()) return;
        int64_t step = ms > 10 ? 10 : ms;
#if defined(_WIN32)
        Sleep((DWORD)step);
#else
        usleep((useconds_t)(step * 1000));
#endif
        ms -= step;
    }
}

int64_t wang_now_ms(void) {
#if defined(_WIN32)
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER value;
    value.LowPart = ft.dwLowDateTime;
    value.HighPart = ft.dwHighDateTime;
    return (int64_t)(value.QuadPart / 10000ULL - 11644473600000ULL);
#else
    struct timespec ts;
    clock_gettime(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
#endif
}
#endif /* !defined(WANG_FREESTANDING) */
