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
extern fs_dword GetEnvironmentVariableA(fs_cptr name, fs_ptr buf, fs_dword size);
extern fs_dword GetCurrentDirectoryA(fs_dword size, fs_ptr buf);
extern fs_bool DeleteFileA(fs_cptr name);
extern void GetSystemTimeAsFileTime(fs_ptr ft);
extern void Sleep(fs_dword ms);
extern void ExitProcess(fs_u32 code);

#define FS_STD_OUTPUT ((fs_dword)0xFFFFFFF5) /* -11 */
#define FS_STD_ERROR ((fs_dword)0xFFFFFFF4)  /* -12 */
#define FS_MEM_COMMIT 0x1000
#define FS_MEM_RESERVE 0x2000
#define FS_PAGE_READWRITE 4
#define FS_MEM_RELEASE 0x8000

static fs_ptr fs_arena = 0;
static fs_size_t fs_arena_len = 0;
static fs_size_t fs_arena_used = 0;

/* Runtime allocation statistics. Enabled by WANG_AOT_MEMSTATS=1; reported
 * once at process exit on stderr. Counters are process-global; the
 * freestanding model runs a single main thread (worker tasks are stubs). */
static fs_u64 fs_stat_alloc_n = 0;
static fs_u64 fs_stat_alloc_bytes = 0;
static fs_u64 fs_stat_free_n = 0;
static fs_u64 fs_stat_free_bytes = 0;
static fs_u64 fs_stat_cur = 0;
static fs_u64 fs_stat_peak = 0;

/* MSVC emits a reference to `_fltused` in any object that touches floating
 * point; the freestanding link has no CRT to supply the symbol, so define it
 * here. */
int _fltused = 0;

/* The PE linker normally synthesizes `__ImageBase` as the module-base anchor
 * for absolute/base relocations. The in-tree freestanding link has no linker
 * to emit it, so provide a defined symbol here; internal resolution binds the
 * reference to this address. */
char __ImageBase = 0;

/* `__chkstk`/`_chkstk` (the >4 KiB frame guard-page probe intrinsic) are
 * assembled from `chkstk.asm` and merged into the freestanding runtime
 * object at build time; see that file for the Win64 probe contract. */

static void fs_record_alloc(fs_size_t n) {
    fs_stat_alloc_n += 1;
    fs_stat_alloc_bytes += n;
    fs_stat_cur += n;
    if (fs_stat_peak < fs_stat_cur) {
        fs_stat_peak = fs_stat_cur;
    }
}

static void fs_record_free(fs_size_t n) {
    fs_stat_free_n += 1;
    fs_stat_free_bytes += n;
    if (fs_stat_cur >= n) {
        fs_stat_cur -= n;
    } else {
        fs_stat_cur = 0;
    }
}

/* Per-allocation header kept immediately before the payload. Freed blocks
 * are threaded onto a free-list so storage released when a concat reuses its
 * left operand can be handed back to a later allocation instead of being
 * retained in the bump arena forever. Objects (WangStr) and byte buffers are
 * kept on separate lists: their aligned payload sizes differ (24B struct vs
 * small byte buffers) and mixing them in one size-class bucket let a struct be
 * handed out for a buffer write (or vice versa), writing past the smaller
 * payload and corrupting the neighboring header. The header carries the kind
 * tag so `free` returns the block to the correct list. */
typedef struct FsHdr {
    fs_size_t size; /* aligned payload size */
    int kind;       /* 0 = WangStr object, 1 = byte buffer */
    struct FsHdr *next;
} FsHdr;

#define FS_FREELIST_CLASSES 5
static FsHdr *fs_obj_list = 0;
static FsHdr *fs_buf_list[FS_FREELIST_CLASSES] = {0};
static fs_size_t fs_bucket_max(int c);

static int fs_size_class(fs_size_t n) {
    if (n <= 32u) {
        return 0;
    }
    if (n <= 64u) {
        return 1;
    }
    if (n <= 128u) {
        return 2;
    }
    if (n <= 256u) {
        return 3;
    }
    return 4;
}

static fs_ptr fs_alloc_raw(fs_size_t n, int kind) {
    n = (n + 15u) & ~(fs_size_t)15u;
    int c0 = fs_size_class(n);
    if (kind == 1 && c0 < FS_FREELIST_CLASSES - 1) {
        n = fs_bucket_max(c0);
    }
    FsHdr *h = 0;
    if (kind == 0) {
        h = fs_obj_list;
        if (h != 0) {
            fs_obj_list = h->next;
            fs_record_alloc(n);
            return (fs_ptr)(h + 1);
        }
    } else {
        int c = fs_size_class(n);
        h = fs_buf_list[c];
        if (h != 0) {
            fs_buf_list[c] = h->next;
            fs_record_alloc(n);
            return (fs_ptr)(h + 1);
        }
    }
    fs_size_t need = sizeof(FsHdr) + n;
    if (fs_arena_used + need > fs_arena_len) {
        fs_size_t want = fs_arena_len == 0 ? 65536u : fs_arena_len * 2u;
        while (want < fs_arena_used + need) {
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
    h = (FsHdr *)((fs_u8 *)fs_arena + fs_arena_used);
    fs_arena_used += need;
    h->size = n;
    h->kind = kind;
    h->next = 0;
    fs_record_alloc(need);
    return (fs_ptr)(h + 1);
}

static void fs_free(fs_ptr ptr) {
    if (ptr == 0) {
        return;
    }
    FsHdr *h = ((FsHdr *)ptr) - 1;
    if (h->kind == 0) {
        h->next = fs_obj_list;
        fs_obj_list = h;
    } else {
        int c = fs_size_class(h->size);
        /* Bucket 4 holds unbounded large buffers; those are not recycled. */
        if (c < FS_FREELIST_CLASSES - 1) {
            h->next = fs_buf_list[c];
            fs_buf_list[c] = h;
        }
    }
    fs_record_free(sizeof(FsHdr) + h->size);
}

/* Shared heap entry points used by runtime_types.c: the types-side strings
 * and containers allocate on the same free-list arena as the fs side, so
 * temporaries released back here are recycled by a later allocation instead
 * of being retained in a second bump arena forever. */
void *wang_rt_alloc(fs_size_t size) {
    return fs_alloc_raw(size, 1);
}

void wang_rt_free(void *ptr) {
    fs_free(ptr);
}

/* Release a string handle back to the shared free-list: a string owns two
 * blocks (the WangStr/TWangStr header and its separate byte buffer), so both
 * must be returned or the buffer leaks for every released temporary. Layout
 * on both sides is data@0, len@8, cap@16, so the first slot reads the buffer.
 * Container handles (WangObj/Seq/Map) must NOT go through this path. */
void wang_rt_free_str(void *ptr) {
    if (ptr == 0) {
        return;
    }
    char **slot = (char **)ptr;
    char *data = *slot;
    if (data != 0) {
        fs_free(data);
    }
    fs_free(ptr);
}


/* Payload size every recycled buffer in bucket `c` is trimmed up to: all
 * blocks in a bucket then share one size, so a reused block can never hand
 * out a payload smaller than the next allocation writes into. Bucket 4 has
 * no fixed max and is bump-only. */
static fs_size_t fs_bucket_max(int c) {
    switch (c) {
        case 0: return 32u;
        case 1: return 64u;
        case 2: return 128u;
        case 3: return 256u;
        default: return 0u;
    }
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

static void fs_write_to(fs_dword handle, const char *ptr, fs_size_t len) {
    if (ptr == 0 || len == 0) {
        return;
    }
    fs_handle h = GetStdHandle(handle);
    fs_dword written = 0;
    WriteFile(h, ptr, (fs_dword)len, &written, 0);
}

static void fs_write(const char *ptr, fs_size_t len) {
    fs_write_to(FS_STD_OUTPUT, ptr, len);
}

static void fs_format_u64(char *buf, fs_size_t *pos, fs_size_t cap, fs_u64 v) {
    char tmp[24];
    fs_size_t t = 0;
    if (v == 0) {
        tmp[t++] = '0';
    }
    while (v > 0 && t < sizeof(tmp)) {
        tmp[t++] = (char)('0' + (unsigned)(v % 10));
        v /= 10;
    }
    while (t > 0 && *pos < cap) {
        buf[(*pos)++] = tmp[--t];
    }
}

static void fs_report_memstats(void) {
    char buf[320];
    fs_size_t pos = 0;
    static const char *const kAllocN = "wang-memstats alloc_n=";
    static const char *const kAllocB = " alloc_bytes=";
    static const char *const kFreeN = " free_n=";
    static const char *const kFreeB = " free_bytes=";
    static const char *const kCur = " cur_bytes=";
    static const char *const kPeak = " peak_bytes=";
    for (const char *p = kAllocN; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_alloc_n);
    for (const char *p = kAllocB; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_alloc_bytes);
    for (const char *p = kFreeN; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_free_n);
    for (const char *p = kFreeB; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_free_bytes);
    for (const char *p = kCur; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_cur);
    for (const char *p = kPeak; *p && pos < sizeof(buf);) buf[pos++] = *p++;
    fs_format_u64(buf, &pos, sizeof(buf), fs_stat_peak);
    if (pos < sizeof(buf)) buf[pos++] = '\n';
    fs_write_to(FS_STD_ERROR, buf, pos);
}

typedef struct WangStr {
    char *data;
    fs_size_t len;
    fs_size_t cap; /* usable bytes in `data`, excluding the trailing NUL */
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
#include <fcntl.h>
#include <io.h>
#else
#include <pthread.h>
#include <time.h>
#include <unistd.h>
#endif

/* stdout/stderr are put in binary mode once so a literal `\n` reaches the
 * pipe/console as LF bytes instead of being translated to CRLF by the C
 * runtime text mode, matching the interpreter's raw-byte output. */
#if defined(_WIN32)
static int rt_std_mode_set = 0;
static void rt_set_std_binary(void) {
    if (rt_std_mode_set) {
        return;
    }
    rt_std_mode_set = 1;
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stderr), _O_BINARY);
}
#else
static void rt_set_std_binary(void) {}
#endif

typedef struct WangStr {
    char *data;
    size_t len;
    size_t cap; /* usable bytes in `data`, excluding the trailing NUL */
} WangStr;

/* Runtime allocation statistics (CRT branch). Reported at exit on stderr when
 * WANG_AOT_MEMSTATS=1. Counters are guarded by the runtime's own mutexes on
 * the channel/task paths; string values in the current single-threaded main
 * flow need no extra lock. */
static uint64_t rt_stat_alloc_n = 0;
static uint64_t rt_stat_alloc_bytes = 0;
static uint64_t rt_stat_free_n = 0;
static uint64_t rt_stat_free_bytes = 0;
static uint64_t rt_stat_cur = 0;
static uint64_t rt_stat_peak = 0;
static int rt_atexit_registered = 0;
static void rt_report_memstats(void);

static void rt_record_alloc(size_t n) {
    rt_stat_alloc_n += 1;
    rt_stat_alloc_bytes += n;
    rt_stat_cur += n;
    if (rt_stat_peak < rt_stat_cur) {
        rt_stat_peak = rt_stat_cur;
    }
    if (!rt_atexit_registered) {
        rt_atexit_registered = 1;
        atexit(rt_report_memstats);
    }
}

static void rt_record_free(size_t n) {
    rt_stat_free_n += 1;
    rt_stat_free_bytes += n;
    if (rt_stat_cur >= n) {
        rt_stat_cur -= n;
    } else {
        rt_stat_cur = 0;
    }
}

static void rt_report_memstats(void) {
    if (getenv("WANG_AOT_MEMSTATS") == NULL) {
        return;
    }
    fprintf(stderr,
            "wang-memstats alloc_n=%llu alloc_bytes=%llu free_n=%llu "
            "free_bytes=%llu cur_bytes=%llu peak_bytes=%llu\n",
            (unsigned long long)rt_stat_alloc_n,
            (unsigned long long)rt_stat_alloc_bytes,
            (unsigned long long)rt_stat_free_n,
            (unsigned long long)rt_stat_free_bytes,
            (unsigned long long)rt_stat_cur,
            (unsigned long long)rt_stat_peak);
}
#endif

/* ---------------------------------------------------------------------
 * float -> string. This mirrors the interpreter's `format_float`
 * (crates/wang-core/src/value.rs) byte for byte, because AOT output must
 * match the interpreter verbatim:
 *
 *   NaN                -> "NaN"
 *   +/-Inf             -> "Inf" / "-Inf"
 *   integral, |v|<1e16 -> one fractional digit ("1.0", "-0.0")
 *   otherwise          -> shortest decimal that round-trips to the same
 *                         double, never exponential notation
 *
 * The freestanding lane has no CRT, so no snprintf("%g"): the exact decimal
 * expansion is built with a small big-integer and the shortest round-tripping
 * digit string is searched directly.
 * --------------------------------------------------------------------- */

#define RT_DEC_CAP 1024 /* max exact decimal digits of a finite double: 768 */
#define RT_BIG_LIMBS 96 /* 96*32 = 3072 bits > 5^1076 * 2^55 */

typedef struct {
    int n;
    unsigned int w[RT_BIG_LIMBS];
} rt_big;

static void rt_big_clear(rt_big *b) {
    int i;
    for (i = 0; i < RT_BIG_LIMBS; ++i) {
        b->w[i] = 0;
    }
    b->n = 0;
}

static void rt_big_set(rt_big *b, unsigned long long v) {
    rt_big_clear(b);
    b->w[0] = (unsigned int)(v & 0xFFFFFFFFu);
    b->w[1] = (unsigned int)(v >> 32);
    b->n = b->w[1] != 0 ? 2 : (b->w[0] != 0 ? 1 : 0);
}

static void rt_big_mul5(rt_big *b) {
    unsigned long long c = 0;
    int i;
    for (i = 0; i < b->n; ++i) {
        unsigned long long t = (unsigned long long)b->w[i] * 5u + c;
        b->w[i] = (unsigned int)(t & 0xFFFFFFFFu);
        c = t >> 32;
    }
    if (c != 0 && b->n < RT_BIG_LIMBS) {
        b->w[b->n++] = (unsigned int)c;
    }
}

static void rt_big_shl(rt_big *b, int bits) {
    int words, rem, i;
    if (bits <= 0 || b->n == 0) {
        return;
    }
    words = bits / 32;
    rem = bits % 32;
    if (words != 0) {
        if (b->n + words > RT_BIG_LIMBS) {
            return;
        }
        for (i = b->n - 1; i >= 0; --i) {
            b->w[i + words] = b->w[i];
        }
        for (i = 0; i < words; ++i) {
            b->w[i] = 0;
        }
        b->n += words;
    }
    if (rem != 0) {
        unsigned long long c = 0;
        for (i = 0; i < b->n; ++i) {
            unsigned long long t = ((unsigned long long)b->w[i] << rem) | c;
            b->w[i] = (unsigned int)(t & 0xFFFFFFFFu);
            c = t >> 32;
        }
        if (c != 0 && b->n < RT_BIG_LIMBS) {
            b->w[b->n++] = (unsigned int)c;
        }
    }
}

/* Base-10^9 long division; returns the digit count written to out[]. */
static int rt_big_dec(const rt_big *b, char *out) {
    rt_big t = *b;
    int len = 0;
    int i;
    if (t.n == 0) {
        out[0] = '0';
        return 1;
    }
    while (t.n > 0) {
        unsigned long long r = 0;
        for (i = t.n - 1; i >= 0; --i) {
            unsigned long long cur = (r << 32) | (unsigned long long)t.w[i];
            t.w[i] = (unsigned int)(cur / 1000000000u);
            r = cur % 1000000000u;
        }
        for (i = 0; i < 9; ++i) {
            out[len++] = (char)('0' + (int)(r % 10));
            r /= 10;
        }
        while (t.n > 0 && t.w[t.n - 1] == 0) {
            --t.n;
        }
    }
    /* digits came out least-significant-first; flip and drop leading zeros */
    for (i = 0; i < len / 2; ++i) {
        char c = out[i];
        out[i] = out[len - 1 - i];
        out[len - 1 - i] = c;
    }
    i = 0;
    while (i < len - 1 && out[i] == '0') {
        ++i;
    }
    if (i != 0) {
        int k;
        for (k = 0; k < len - i; ++k) {
            out[k] = out[k + i];
        }
        len -= i;
    }
    return len;
}

/* Exact decimal of `mant * 2^e` (mant > 0) as value = 0.<digits> * 10^exp,
 * with no trailing zeros in digits. */
static void rt_exact(unsigned long long mant, int e, char *digits, int *dlen, int *exp) {
    rt_big b;
    char raw[RT_DEC_CAP];
    int len, i;
    rt_big_set(&b, mant);
    if (e < 0) {
        for (i = 0; i < -e; ++i) {
            rt_big_mul5(&b);
        }
    } else if (e > 0) {
        rt_big_shl(&b, e);
    }
    len = rt_big_dec(&b, raw);
    i = len;
    while (i > 1 && raw[i - 1] == '0') {
        --i;
    }
    *exp = len + (e < 0 ? e : 0);
    *dlen = i;
    for (len = 0; len < i; ++len) {
        digits[len] = raw[len];
    }
}

/* Round exact digits to p significant digits (half-even), writing exactly
 * p digits. The decimal point position only moves when the rounding carries
 * all the way out (999...9 -> 10^p). */
static void rt_round_p(const char *vd, int vn, int ve, int p, char *out, int *exp) {
    int i;
    int up;
    if (vn <= p) {
        for (i = 0; i < vn; ++i) {
            out[i] = vd[i];
        }
        for (; i < p; ++i) {
            out[i] = '0';
        }
        *exp = ve;
        return;
    }
    if (vd[p] > '5') {
        up = 1;
    } else if (vd[p] < '5') {
        up = 0;
    } else {
        int any = 0;
        for (i = p + 1; i < vn; ++i) {
            if (vd[i] != '0') {
                any = 1;
                break;
            }
        }
        if (any) {
            up = 1;
        } else {
            up = ((vd[p - 1] - '0') & 1) != 0;
        }
    }
    for (i = 0; i < p; ++i) {
        out[i] = vd[i];
    }
    *exp = ve;
    if (!up) {
        return;
    }
    for (i = p - 1; i >= 0; --i) {
        if (out[i] == '9') {
            out[i] = '0';
        } else {
            out[i] = (char)(out[i] + 1);
            return;
        }
    }
    out[0] = '1';
    for (i = 1; i < p; ++i) {
        out[i] = '0';
    }
    *exp = ve + 1;
}

/* Compare two values written as 0.<digits> * 10^exp. */
static int rt_dec_cmp(const char *a, int alen, int aexp, const char *b, int blen, int bexp) {
    int n, i;
    if (aexp != bexp) {
        return aexp < bexp ? -1 : 1;
    }
    n = alen > blen ? alen : blen;
    for (i = 0; i < n; ++i) {
        char ca = i < alen ? a[i] : '0';
        char cb = i < blen ? b[i] : '0';
        if (ca != cb) {
            return ca < cb ? -1 : 1;
        }
    }
    return 0;
}

/* Shortest round-tripping decimal for a finite, non-integral fast-path
 * double. Writes into out and returns the length. */
/* format_float() from crates/wang-core/src/value.rs, in three cases. */
static int rt_fmt_decimal(double value, char *out, int cap);

static int rt_fmt_float(double value, char *buf, int cap) {
    union {
        double f;
        unsigned long long u;
    } cv;
    unsigned long long raw;
    int neg, i, len;

    cv.f = value;
    raw = cv.u;
    neg = (int)(raw >> 63);
    if ((raw & 0x7FF0000000000000ULL) == 0x7FF0000000000000ULL) {
        const char *text;
        if ((raw & 0xFFFFFFFFFFFFFULL) != 0) {
            text = "NaN";
        } else {
            text = neg ? "-Inf" : "Inf";
        }
        len = 0;
        while (text[len] != '\0' && len + 1 < cap) {
            buf[len] = text[len];
            ++len;
        }
        buf[len] = '\0';
        return len;
    }
    /* Integral magnitudes below 1e16 always keep one fractional digit. */
    if (value > -1e16 && value < 1e16) {
        char itmp[24];
        int n = 0;
        unsigned long long mag;
        cv.u = raw & 0x7FFFFFFFFFFFFFFFULL;
        if (cv.f == (double)(long long)cv.f) {
            mag = (unsigned long long)cv.f;
            if (mag == 0) {
                itmp[n++] = '0';
            }
            while (mag > 0) {
                itmp[n++] = (char)('0' + (int)(mag % 10));
                mag /= 10;
            }
            len = 0;
            if (neg && len + 1 < cap) {
                buf[len++] = '-';
            }
            for (i = n - 1; i >= 0 && len + 1 < cap; --i) {
                buf[len++] = itmp[i];
            }
            if (len + 2 < cap) {
                buf[len++] = '.';
                buf[len++] = '0';
            }
            buf[len] = '\0';
            return len;
        }
    }
    return rt_fmt_decimal(value, buf, cap);
}

static int rt_fmt_decimal(double value, char *out, int cap) {
    union {
        double f;
        unsigned long long u;
    } cv;
    char vd[RT_DEC_CAP];
    char lod[RT_DEC_CAP];
    char hid[RT_DEC_CAP];
    char trial[24];
    char best[24];
    int vn, ve, lon, loe, hin, hie;
    int p, k, i;
    int neg;
    unsigned long long m, lo_mant, hi_mant;
    int e, lo_e, hi_e, m_even, bestdexp;
    unsigned long long raw;

    cv.f = value;
    raw = cv.u;
    neg = (int)(raw >> 63);
    p = (int)((raw >> 52) & 0x7FF);
    m = raw & 0xFFFFFFFFFFFFFULL;
    if (p == 0) {
        e = -1074; /* subnormal */
    } else {
        m |= (unsigned long long)1 << 52;
        e = p - 1075;
    }

    rt_exact(m, e, vd, &vn, &ve);

    /* Rounding interval around |v|: a candidate round-trips exactly when it
     * lands in (v - h_lo, v + h_hi). Landing on a bound is an IEEE tie, which
     * keeps the even mantissa. */
    if (m == ((unsigned long long)1 << 52) && e >= -1073) {
        lo_mant = 4 * m - 1;
        lo_e = e - 2;
    } else {
        lo_mant = 2 * m - 1;
        lo_e = e - 1;
    }
    hi_mant = 2 * m + 1;
    hi_e = e - 1;
    m_even = (m & 1) == 0;
    rt_exact(lo_mant, lo_e, lod, &lon, &loe);
    rt_exact(hi_mant, hi_e, hid, &hin, &hie);

    for (p = 1; p <= 17; ++p) {
        int cexp = 0;
        int found = 0;
        rt_round_p(vd, vn, ve, p, trial, &cexp);
        /* M0 is the p-digit value nearest |v|; when it misses the interval,
         * walk outward - at most three grid points fit, so five steps cover
         * every case. */
        for (k = 0; k < 5 && !found; ++k) {
            int off = k == 0 ? 0 : ((k & 1) ? (k + 1) / 2 : -(k / 2));
            int dexp = cexp;
            int usable = 1;
            int c;
            for (i = 0; i < p; ++i) {
                best[i] = trial[i];
            }
            if (off > 0) {
                for (i = p - 1; i >= 0; --i) {
                    if (best[i] == '9') {
                        best[i] = '0';
                    } else {
                        best[i] = (char)(best[i] + 1);
                        break;
                    }
                }
                if (i < 0) {
                    best[0] = '1';
                    for (i = 1; i < p; ++i) {
                        best[i] = '0';
                    }
                    dexp = cexp + 1;
                }
            } else if (off < 0) {
                for (i = p - 1; i >= 0; --i) {
                    if (best[i] == '0') {
                        best[i] = '9';
                    } else {
                        best[i] = (char)(best[i] - 1);
                        break;
                    }
                }
                if (i < 0) {
                    usable = 0;
                }
            }
            if (!usable) {
                continue;
            }
            c = rt_dec_cmp(best, p, dexp, lod, lon, loe);
            if (c < 0 || (c == 0 && !m_even)) {
                continue;
            }
            c = rt_dec_cmp(best, p, dexp, hid, hin, hie);
            if (c > 0 || (c == 0 && !m_even)) {
                continue;
            }
            bestdexp = dexp;
            found = 1;
        }
        if (found) {
            int len = 0;
            int n = p;
            while (n > 1 && best[n - 1] == '0') {
                --n;
            }
            if (neg) {
                out[len++] = '-';
            }
            if (bestdexp <= 0) {
                if (len + 3 >= cap) {
                    break;
                }
                out[len++] = '0';
                out[len++] = '.';
                for (i = 0; i < -bestdexp && len + 1 < cap; ++i) {
                    out[len++] = '0';
                }
                for (i = 0; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
            } else if (bestdexp >= n) {
                for (i = 0; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
                for (i = 0; i < bestdexp - n && len + 1 < cap; ++i) {
                    out[len++] = '0';
                }
            } else {
                for (i = 0; i < bestdexp && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
                if (len + 1 < cap) {
                    out[len++] = '.';
                }
                for (; i < n && len + 1 < cap; ++i) {
                    out[len++] = best[i];
                }
            }
            if (len < cap) {
                out[len] = '\0';
                return len;
            }
            break;
        }
    }
    /* Unreachable for finite doubles (17 digits always round-trips), but
     * never hand back an empty string. */
    out[0] = '0';
    out[1] = '\0';
    return 1;
}


#if defined(WANG_FREESTANDING)
/* ---- freestanding implementation (hello-scale subset) ------------------ */

static WangStr *fs_str_alloc_cap(fs_size_t len, fs_size_t cap) {
    WangStr *s = (WangStr *)fs_alloc_raw(sizeof(WangStr), 0);
    if (s == 0) {
        return 0;
    }
    s->data = (char *)fs_alloc_raw(cap + 1u, 1);
    if (s->data == 0) {
        return 0;
    }
    s->len = len;
    s->cap = cap;
    s->data[len] = '\0';
    return s;
}

static WangStr *fs_str_alloc(fs_size_t len) {
    return fs_str_alloc_cap(len, len);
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

static fs_size_t fs_capacity_for(fs_size_t need) {
    if (need < 8u) {
        return 8u;
    }
    fs_size_t p = 8u;
    while (p < need) {
        p *= 2u;
    }
    return p;
}

/* String concatenation.
 *
 * Lifecycle contract relied on here: the AOT lowering passes the previous
 * binding as `a`; once this call returns that local is overwritten and `a`
 * is never referenced again. No other value aliases it in the scalar/string
 * lowering (eq/cmp are const readers and retain nothing). When the left
 * buffer has spare capacity we append in place; otherwise we allocate a
 * fresh doubling-capacity string and release the previous left operand back
 * to the free-list. Bytes are copied out of `a` before either free, so a
 * self-alias (`a == b`) cannot read freed memory. */
WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    fs_size_t alen = a == 0 ? 0 : a->len;
    fs_size_t blen = b == 0 ? 0 : b->len;
    fs_size_t need = alen + blen;
    if (a != 0) {
        WangStr *ma = (WangStr *)a;
        if (ma->cap >= need) {
            if (blen != 0) {
                wang_memcpy(ma->data + alen, b->data, blen);
            }
            ma->len = need;
            ma->data[need] = '\0';
            return ma;
        }
        WangStr *s = fs_str_alloc_cap(need, fs_capacity_for(need));
        if (s == 0) {
            return 0;
        }
        if (alen != 0) {
            wang_memcpy(s->data, a->data, alen);
        }
        if (blen != 0) {
            wang_memcpy(s->data + alen, b->data, blen);
        }
        fs_free(a->data);
        fs_free((void *)a);
        return s;
    }
    WangStr *s = fs_str_alloc_cap(need, fs_capacity_for(need));
    if (s == 0) {
        return 0;
    }
    if (blen != 0) {
        wang_memcpy(s->data, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(fs_i64 value) {
    char buf[32];
    fs_u64 v;
    fs_size_t i = sizeof(buf);
    fs_bool neg = value < 0;
    // Negate in unsigned space. `v = -v` is undefined for i64::MIN and MSVC
    // leaves v negative, so the digit loop never ran and -9223372036854775808
    // formatted as a bare "-". The cast to i64 of -inf produces exactly that
    // value, so the bug was reachable from ordinary Wang source.
    if (neg) {
        v = 0u - (fs_u64)value;
    } else {
        v = (fs_u64)value;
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
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    return wang_str_new(buf, (fs_size_t)n);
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
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    if (n > 0) {
        fs_write(buf, (fs_size_t)n);
    }
}

void wang_println_float(double value) {
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    if (n > 0) {
        fs_write(buf, (fs_size_t)n);
    }
    fs_write("\n", 1);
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
/* Real wall clock and sleep. These used to be no-op stubs, so every AOT
 * program that timed its own work printed `ms=0` and every `time.sleep_ms`
 * returned immediately. GetSystemTimeAsFileTime is a VDSO-fast kernel32 call
 * and needs no CRT import. */
void wang_sleep_ms(fs_i64 ms) {
    while (ms > 0) {
        fs_i64 step = ms > 10 ? 10 : ms;
        Sleep((fs_dword)step);
        ms -= step;
    }
}

fs_i64 wang_now_ms(void) {
    unsigned int ft[2];
    GetSystemTimeAsFileTime(ft);
    fs_u64 v = ((fs_u64)ft[1] << 32) | (fs_u64)ft[0];
    return (fs_i64)(v / 10000ULL - 11644473600000ULL);
}

/* Test-harness state, mirroring the hosted runtime below. Inside a test the
 * failure is recorded and control returns to the wrapper (the native model has
 * no exceptions to unwind); outside a test the historical abort stands. */
static volatile int wang_test_active = 0;
static volatile int wang_test_failed = 0;
static char wang_test_msg[1024];

void wang_fail(const char *ptr, fs_size_t len) {
    if (wang_test_active) {
        fs_size_t n = len;
        if (n >= sizeof(wang_test_msg)) {
            n = sizeof(wang_test_msg) - 1;
        }
        if (ptr != 0 && n != 0) {
            wang_memcpy(wang_test_msg, ptr, n);
        }
        wang_test_msg[n] = '\0';
        wang_test_failed = 1;
        return;
    }
    fs_write("wang: ", 6);
    fs_write(ptr, len);
    fs_write("\n", 1);
    ExitProcess(1);
}

/* Per-case wrapper called from the test harness main. Returns 0 when the
 * case passed, 1 when it recorded a failure -- the return type is fs_i32 to
 * match the I32 the Cranelift harness declares for `wang_test_run`.
 *
 * Output goes through the freestanding WriteFile helpers rather than stdio:
 * this object is compiled /Zl /DWANG_FREESTANDING with no C runtime, so the
 * hosted `printf` / `fprintf` paths below are not even in the image. The
 * split is deliberate and matches the hosted runtime: the diagnostic rides
 * stderr, the `test <name> ...` line rides stdout, which is what
 * `wang test --native` parses to count ok / FAILED. */
fs_i32 wang_test_run(const char *name, void (*fn)(void)) {
    fs_size_t nlen = wang_strlen(name);

    wang_test_msg[0] = '\0';
    wang_test_failed = 0;
    wang_test_active = 1;
    fn();
    wang_test_active = 0;

    if (wang_test_failed) {
        fs_size_t mlen = 0;
        while (wang_test_msg[mlen] != '\0' && mlen < sizeof(wang_test_msg)) {
            mlen++;
        }
        fs_write_to(FS_STD_ERROR, wang_test_msg, mlen);
        fs_write_to(FS_STD_ERROR, "\n", 1);
        fs_write("test ", 5);
        fs_write(name, nlen);
        fs_write(" ... FAILED\n", 12);
        return 1;
    }
    fs_write("test ", 5);
    fs_write(name, nlen);
    fs_write(" ... ok\n", 8);
    return 0;
}

/* crypto.hex_encode / crypto.hex_decode.
 *
 * These were stubs returning "", which is not merely "unsupported": an empty
 * result silently changes program behaviour. `csv.parse` strips a UTF-8 BOM
 * with `source.starts_with(crypto.hex_decode("efbbbf"))`, and
 * `starts_with("")` is always true, so every parse dropped its first
 * character. Real implementations, byte-for-byte identical to the hosted
 * pair below. */
static int fs_hex_nibble(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

WangStr *wang_hex_encode(const WangStr *s) {
    static const char digits[] = "0123456789abcdef";
    fs_size_t len = s == 0 ? 0 : s->len;
    WangStr *out = fs_str_alloc(len * 2u);
    if (out == 0) {
        return 0;
    }
    for (fs_size_t i = 0; i < len; i++) {
        unsigned char b = (unsigned char)s->data[i];
        out->data[2 * i] = digits[b >> 4];
        out->data[2 * i + 1] = digits[b & 15];
    }
    out->data[2 * len] = '\0';
    return out;
}

WangStr *wang_hex_decode(const WangStr *s) {
    fs_size_t len = s == 0 ? 0 : s->len;
    WangStr *out = fs_str_alloc(len / 2u);
    if (out == 0) {
        return 0;
    }
    fs_size_t n = 0;
    for (fs_size_t i = 0; i + 1 < len; i += 2) {
        int hi = fs_hex_nibble((unsigned char)s->data[i]);
        int lo = fs_hex_nibble((unsigned char)s->data[i + 1]);
        if (hi < 0 || lo < 0) {
            continue;
        }
        out->data[n++] = (char)((hi << 4) | lo);
    }
    out->len = n;
    out->data[n] = '\0';
    return out;
}

/* Hot-plugin bootstrap for the freestanding slice.
 *
 * `WANG_PLUGIN` unset/empty -> return -1 so the wrapper proceeds to `main`.
 * The real `LoadLibraryA`/`GetProcAddress`/ABI-check host branch is deferred:
 * the freestanding object emits no `.pdata` unwind tables the linker carries,
 * and appended-host trailer extraction needs file I/O this slice does not
 * expose yet. Until that lands the freestanding default path only honors
 * "no plugin -> run main".
 */
fs_i32 wang_plugin_bootstrap(void) { return -1; }

/* PE entry stub: call the generated `main` (argc, argv) and exit with its code. */
extern fs_i32 main(fs_i32, char **);
void mainCRTStartup(void) {
    fs_i32 code = main(0, (char **)0);
    char gate[8];
    if (GetEnvironmentVariableA("WANG_AOT_MEMSTATS", gate, sizeof(gate)) > 0 &&
        gate[0] == '1') {
        fs_report_memstats();
    }
    ExitProcess((fs_u32)code);
}

#else
static size_t rt_capacity_for(size_t need) {
    if (need < 8) {
        return 8;
    }
    size_t p = 8;
    while (p < need) {
        p *= 2;
    }
    return p;
}

static WangStr *wang_str_alloc_cap(size_t len, size_t cap) {
    WangStr *s = (WangStr *)malloc(sizeof(WangStr));
    if (s == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    rt_record_alloc(sizeof(WangStr));
    s->data = (char *)malloc(cap + 1);
    if (s->data == NULL) {
        fputs("wang: out of memory\n", stderr);
        abort();
    }
    rt_record_alloc(cap + 1);
    s->len = len;
    s->cap = cap;
    s->data[len] = '\0';
    return s;
}

static WangStr *wang_str_alloc(size_t len) {
    return wang_str_alloc_cap(len, len);
}

WangStr *wang_str_new(const char *ptr, size_t len) {
    WangStr *s = wang_str_alloc(len);
    if (len != 0 && ptr != NULL) {
        memcpy(s->data, ptr, len);
    }
    return s;
}

/* Concatenation mirrors the freestanding lifecycle contract: the previous
 * binding passed as `a` is dead after this call. Append in place when spare
 * capacity exists; otherwise allocate a doubling-capacity string and release
 * the previous left operand. Bytes are copied out before freeing, so an
 * `a == b` self-alias cannot read freed memory. */
WangStr *wang_str_concat(const WangStr *a, const WangStr *b) {
    size_t alen = a == NULL ? 0 : a->len;
    size_t blen = b == NULL ? 0 : b->len;
    size_t need = alen + blen;
    if (a != NULL) {
        WangStr *ma = (WangStr *)a;
        if (ma->cap >= need) {
            if (blen != 0) {
                memcpy(ma->data + alen, b->data, blen);
            }
            ma->len = need;
            ma->data[need] = '\0';
            return ma;
        }
        WangStr *s = wang_str_alloc_cap(need, rt_capacity_for(need));
        if (alen != 0) {
            memcpy(s->data, a->data, alen);
        }
        if (blen != 0) {
            memcpy(s->data + alen, b->data, blen);
        }
        rt_record_free(a->len + 1);
        free(a->data);
        rt_record_free(sizeof(WangStr));
        free((void *)a);
        return s;
    }
    WangStr *s = wang_str_alloc_cap(need, rt_capacity_for(need));
    if (blen != 0) {
        memcpy(s->data, b->data, blen);
    }
    return s;
}

WangStr *wang_str_from_int(int64_t value) {
    char buf[32];
    int n = snprintf(buf, sizeof(buf), "%lld", (long long)value);
    return wang_str_new(buf, (size_t)(n < 0 ? 0 : n));
}

WangStr *wang_str_from_float(double value) {
    /* Same formatter as the freestanding lane, so every backend prints the
     * interpreter's shortest round-tripping decimal (never %.15g, which
     * truncates and spells Inf/NaN differently). */
    char buf[512];
    int n = rt_fmt_float(value, buf, (int)sizeof(buf));
    return wang_str_new(buf, (size_t)(n < 0 ? 0 : n));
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
    rt_set_std_binary();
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
    rt_record_free(s->len + 1);
    free(s->data);
    rt_record_free(sizeof(WangStr));
    free(s);
}

void wang_println_float(double value) {
    WangStr *s = wang_str_from_float(value);
    wang_println_str(s);
    rt_record_free(s->len + 1);
    free(s->data);
    rt_record_free(sizeof(WangStr));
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
    rt_set_std_binary();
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
