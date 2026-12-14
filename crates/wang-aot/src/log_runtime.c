/* Shared log runtime for the Wang Cranelift native backend.
 *
 * Mirrors crates/wang-core/src/logging.rs byte-for-byte on the supported
 * surface: five levels (trace/debug/info/warn/error), `{}` placeholder
 * substitution, pinned clock, pattern + json layouts, count-based rolling
 * file sink with the deterministic `stem-YYYY-MM-DD.N.ext` naming.
 *
 * The Windows self-linker uses kernel32 without a CRT. On POSIX this
 * source follows runtime.c in the same translation unit. Both platforms
 * use the same renderer and serialize configuration, rotation and output.
 */

#if defined(WANG_FREESTANDING)

typedef unsigned char ls_u8;
typedef long long ls_i64;
typedef unsigned long long ls_u64;
typedef void *ls_ptr;
typedef const void *ls_cptr;
typedef unsigned long ls_dword;
typedef ls_u64 ls_size_t;

/* Cross-object symbols defined in runtime.c. */
extern ls_ptr wang_rt_alloc(ls_u64 size);
extern void wang_rt_free(ls_ptr p);
extern void wang_fail(const char *ptr, ls_size_t len);
extern ls_i64 wang_now_ms(void);

/* Minimal kernel32 prototypes (no <windows.h>). */
extern ls_ptr CreateFileA(ls_cptr name, ls_dword access, ls_dword share,
                          ls_ptr sec, ls_dword disp, ls_dword flags, ls_ptr tmpl);
extern int WriteFile(ls_ptr h, ls_cptr buf, ls_dword n, ls_dword *put, ls_ptr ov);
extern int CloseHandle(ls_ptr h);
extern int CreateDirectoryA(ls_cptr path, ls_ptr sec);
extern int DeleteFileA(ls_cptr p);
extern int MoveFileExA(ls_cptr from, ls_cptr to, ls_dword flags);
extern ls_dword GetFileAttributesA(ls_cptr p);
extern int GetFileSizeEx(ls_ptr h, ls_ptr out);
extern ls_ptr GetStdHandle(ls_dword which);

#define LS_STD_OUTPUT 0xFFFFFFF5ul /* STD_OUTPUT_HANDLE (-11) */
#define LS_STD_ERROR   0xFFFFFFF4ul /* STD_ERROR_HANDLE (-12) */

typedef struct WangStrL {
    char *data;
    ls_u64 len;
    ls_u64 cap;
} WangStrL;
extern WangStrL *wang_str_new(const char *data, ls_size_t len);
#define LS_INVALID_ATTR 0xFFFFFFFFul
extern void AcquireSRWLockExclusive(void **);
extern void ReleaseSRWLockExclusive(void **);
static void *ls_mutex;
static void ls_lock(void) { AcquireSRWLockExclusive(&ls_mutex); }
static void ls_unlock(void) { ReleaseSRWLockExclusive(&ls_mutex); }
#define ls_alloc wang_rt_alloc
#define ls_free wang_rt_free
static int ls_sep(char c) { return c == '/' || c == '\\'; }
static int ls_remove(const char *path) { return DeleteFileA(path); }
static int ls_move(const char *src, const char *dst) { return MoveFileExA(src, dst, 1ul); }
static int ls_mkdir(const char *path) { return CreateDirectoryA(path, 0); }
#else
#include <errno.h>
#include <fcntl.h>
#include <sys/stat.h>
typedef unsigned char ls_u8;
typedef int64_t ls_i64;
typedef uint64_t ls_u64;
typedef WangStr WangStrL;
static pthread_mutex_t ls_mutex = PTHREAD_MUTEX_INITIALIZER;
static void ls_lock(void) { pthread_mutex_lock(&ls_mutex); }
static void ls_unlock(void) { pthread_mutex_unlock(&ls_mutex); }
#define ls_alloc malloc
#define ls_free free
static int ls_sep(char c) { return c == '/'; }
static int ls_remove(const char *path) { return unlink(path) == 0; }
static int ls_move(const char *src, const char *dst) { return rename(src, dst) == 0; }
static int ls_mkdir(const char *path) { return mkdir(path, 0777) == 0; }
#endif
#define LS_FAIL(msg) wang_fail("runtime error: " msg, sizeof("runtime error: " msg) - 1)

/* Level codes, matching logging.rs Level order. */
enum { LS_TRACE = 0, LS_DEBUG = 1, LS_INFO = 2, LS_WARN = 3, LS_ERROR = 4, LS_OFF = 5 };

static const char *ls_level_name(ls_i64 code) {
    switch (code) {
    case LS_TRACE: return "TRACE";
    case LS_DEBUG: return "DEBUG";
    case LS_INFO: return "INFO";
    case LS_WARN: return "WARN";
    case LS_ERROR: return "ERROR";
    default: return "OFF";
    }
}

/* ---- static logger state ------------------------------------------------ */

static char lg_path[2000]; /* reserve room for numbered file suffixes */
static ls_u64 lg_path_len = 0;
static char lg_logger[256] = "app";
static ls_u64 lg_logger_len = 3;
static ls_i64 lg_level = LS_INFO;
static ls_i64 lg_max_bytes = 10485760;
static ls_i64 lg_max_files = 7;
static ls_i64 lg_max_lines = 0;
static ls_i64 lg_format = 0; /* 0 pattern, 1 json */
static ls_i64 lg_appender = 2; /* 0 console, 1 file, 2 both */
static ls_i64 lg_clock = -1; /* <0 => host clock */
static ls_i64 lg_lines = 0;

/* ---- small helpers (no libc) ------------------------------------------- */

static ls_u64 ls_memcpy(void *dst, const void *src, ls_u64 n) {
    ls_u8 *d = (ls_u8 *)dst;
    const ls_u8 *s = (const ls_u8 *)src;
    for (ls_u64 i = 0; i < n; ++i) d[i] = s[i];
    return n;
}

static int ls_eq_ci(const char *a, ls_u64 alen, const char *b) {
    ls_u64 blen = 0;
    while (b[blen] != '\0') ++blen;
    if (alen != blen) return 0;
    for (ls_u64 i = 0; i < alen; ++i) {
        char x = a[i], y = b[i];
        if (x >= 'A' && x <= 'Z') x = (char)(x + 32);
        if (y >= 'A' && y <= 'Z') y = (char)(y + 32);
        if (x != y) return 0;
    }
    return 1;
}

static void ls_copy(char *dst, ls_u64 *dst_len, const WangStrL *src, ls_u64 cap) {
    if (src == 0 || src->data == 0 || src->len == 0) { dst[0] = '\0'; *dst_len = 0; return; }
    ls_u64 n = src->len;
    if (n >= cap) { LS_FAIL("log configuration string too long"); return; }
    ls_memcpy(dst, src->data, n);
    dst[n] = '\0';
    *dst_len = n;
}

static void ls_append(char *out, ls_u64 *pos, ls_u64 cap, const char *in, ls_u64 n) {
    if (*pos + n > cap - 1) n = cap - 1 - *pos;
    ls_memcpy(out + *pos, in, n);
    *pos += n;
    out[*pos] = '\0';
}

static void ls_append_char(char *out, ls_u64 *pos, ls_u64 cap, char c) {
    if (*pos >= cap - 1) return;
    out[*pos] = c;
    *pos += 1;
    out[*pos] = '\0';
}

static ls_u64 ls_strlen(const char *s) {
    ls_u64 n = 0;
    while (s[n] != '\0') ++n;
    return n;
}

static void ls_append_cstr(char *out, ls_u64 *pos, ls_u64 cap, const char *in) {
    ls_append(out, pos, cap, in, ls_strlen(in));
}

static void ls_pad2(char *out, ls_u64 *pos, ls_u64 cap, ls_i64 v) {
    char b[2];
    b[0] = (char)('0' + (v / 10) % 10);
    b[1] = (char)('0' + v % 10);
    ls_append(out, pos, cap, b, 2);
}

static void ls_pad3(char *out, ls_u64 *pos, ls_u64 cap, ls_i64 v) {
    char b[3];
    b[0] = (char)('0' + (v / 100) % 10);
    b[1] = (char)('0' + (v / 10) % 10);
    b[2] = (char)('0' + v % 10);
    ls_append(out, pos, cap, b, 3);
}

static void ls_append_u64(char *out, ls_u64 *pos, ls_u64 cap, ls_u64 u) {
    char b[24];
    ls_u64 i = 24;
    if (u == 0) { b[--i] = '0'; }
    while (u != 0) { b[--i] = (char)('0' + u % 10); u /= 10; }
    ls_append(out, pos, cap, b + i, 24 - i);
}

/* Proleptic Gregorian civil date from days since 1970-01-01 (UTC). */
static void ls_civil(ls_i64 days, ls_i64 *year, ls_i64 *month, ls_i64 *day) {
    ls_i64 y = 1970 + 400 * (days / 146097);
    days %= 146097;
    for (;;) {
        int leap = (y % 4 == 0 && (y % 100 != 0 || y % 400 == 0));
        ls_i64 yd = leap ? 366 : 365;
        if (days < yd) break;
        days -= yd;
        y += 1;
    }
    static const int md[12] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    ls_i64 m = 0;
    for (;;) {
        ls_i64 dim = md[m];
        if (m == 1 && (y % 4 == 0 && (y % 100 != 0 || y % 400 == 0))) dim = 29;
        if (days < dim) break;
        days -= dim;
        m += 1;
    }
    *year = y;
    *month = m + 1;
    *day = days + 1;
}

static void ls_unknown(const char *prefix, const WangStrL *s, const char *suffix) {
    char msg[512];
    ls_u64 pos = 0;
    ls_append_cstr(msg, &pos, sizeof(msg), "runtime error: unknown log ");
    ls_append_cstr(msg, &pos, sizeof(msg), prefix);
    if (s) ls_append(msg, &pos, sizeof(msg), s->data, s->len);
    ls_append_cstr(msg, &pos, sizeof(msg), suffix);
    wang_fail(msg, pos);
}

static ls_i64 ls_level_code(const WangStrL *s) {
    if (s == 0) { LS_FAIL("missing log level"); return lg_level; }
    if (ls_eq_ci(s->data, s->len, "trace")) return LS_TRACE;
    if (ls_eq_ci(s->data, s->len, "debug")) return LS_DEBUG;
    if (ls_eq_ci(s->data, s->len, "info")) return LS_INFO;
    if (ls_eq_ci(s->data, s->len, "warn") || ls_eq_ci(s->data, s->len, "warning")) return LS_WARN;
    if (ls_eq_ci(s->data, s->len, "error")) return LS_ERROR;
    if (ls_eq_ci(s->data, s->len, "off")) return LS_OFF;
    ls_unknown("level `", s, "`");
    return lg_level;
}

/* ---- public configuration entry points --------------------------------- */

static void ls_configure(WangStrL *path, WangStrL *level, ls_i64 max_bytes, ls_i64 max_files) {
    if (path == 0) { LS_FAIL("missing log path"); return; }
    for (ls_u64 i = 0; i < path->len; ++i) {
        if (!path->data[i]) { LS_FAIL("log path contains NUL"); return; }
#if defined(WANG_FREESTANDING)
        if ((ls_u8)path->data[i] >= 128) {
            LS_FAIL("native log path must be ASCII without NUL");
            return;
        }
#endif
    }
    ls_copy(lg_path, &lg_path_len, path, sizeof(lg_path));
    lg_level = ls_level_code(level);
    lg_max_bytes = max_bytes <= 0 ? 10485760 : max_bytes;
    lg_max_files = max_files <= 0 ? 7 : max_files;
    lg_format = 0; /* configure resets to pattern, mirroring logging.rs */
    lg_lines = 0;
}

void wang_log_set_clock(ls_i64 ms) {
    ls_lock();
    lg_clock = ms < 0 ? -1 : ms;
    ls_unlock();
}

static void ls_set_format(WangStrL *fmt) {
    if (fmt != 0 && ls_eq_ci(fmt->data, fmt->len, "json")) lg_format = 1;
    else if (fmt && (ls_eq_ci(fmt->data, fmt->len, "pattern") || ls_eq_ci(fmt->data, fmt->len, "text"))) lg_format = 0;
    else ls_unknown("format `", fmt, "` (use pattern, text or json)");
}

static void ls_set_appender(WangStrL *kind) {
    if (kind == 0) { LS_FAIL("missing log appender"); return; }
    if (ls_eq_ci(kind->data, kind->len, "console")) lg_appender = 0;
    else if (ls_eq_ci(kind->data, kind->len, "file")) lg_appender = 1;
    else if (ls_eq_ci(kind->data, kind->len, "both")) lg_appender = 2;
    else ls_unknown("appender `", kind, "` (use console, file or both)");
}

void wang_log_set_logger(WangStrL *name) {
    ls_lock();
    ls_copy(lg_logger, &lg_logger_len, name, sizeof(lg_logger));
    ls_unlock();
}

void wang_log_set_max_lines(ls_i64 n) {
    ls_lock();
    lg_max_lines = n < 0 ? 0 : n;
    ls_unlock();
}

void wang_log_set_level(WangStrL *level) {
    ls_lock();
    lg_level = ls_level_code(level);
    ls_unlock();
}

static ls_i64 ls_enabled(ls_i64 level) {
    return lg_level != LS_OFF && level >= lg_level;
}

WangStrL *wang_log_level(void) {
    ls_lock();
    const char *name = ls_level_name(lg_level);
    ls_unlock();
    return wang_str_new(name, ls_strlen(name));
}

WangStrL *wang_log_uint(ls_u64 value) {
    char text[21];
    ls_u64 pos = 0;
    ls_append_u64(text, &pos, sizeof(text), value);
    return wang_str_new(text, pos);
}

/* ---- rendering --------------------------------------------------------- */

static ls_i64 ls_now(void) {
    if (lg_clock >= 0) return lg_clock;
    return wang_now_ms();
}

static void ls_stamp(ls_i64 ms, char *stamp, ls_u64 stamp_cap, char *date, ls_u64 date_cap) {
    if (ms < 0) ms = 0;
    ls_i64 sec = ms / 1000;
    ls_i64 milli = ms % 1000;
    ls_i64 days = sec / 86400;
    ls_i64 dsec = sec % 86400;
    ls_i64 year, month, day;
    ls_civil(days, &year, &month, &day);
    ls_i64 hour = dsec / 3600;
    ls_i64 minute = (dsec % 3600) / 60;
    ls_i64 second = dsec % 60;

    ls_u64 p = 0;
    ls_append_u64(stamp, &p, stamp_cap, year);
    ls_append_char(stamp, &p, stamp_cap, '-');
    ls_pad2(stamp, &p, stamp_cap, month);
    ls_append_char(stamp, &p, stamp_cap, '-');
    ls_pad2(stamp, &p, stamp_cap, day);
    ls_append_char(stamp, &p, stamp_cap, 'T');
    ls_pad2(stamp, &p, stamp_cap, hour);
    ls_append_char(stamp, &p, stamp_cap, ':');
    ls_pad2(stamp, &p, stamp_cap, minute);
    ls_append_char(stamp, &p, stamp_cap, ':');
    ls_pad2(stamp, &p, stamp_cap, second);
    ls_append_char(stamp, &p, stamp_cap, '.');
    ls_pad3(stamp, &p, stamp_cap, milli);
    ls_append_char(stamp, &p, stamp_cap, 'Z');

    ls_u64 q = 0;
    ls_append_u64(date, &q, date_cap, year);
    ls_append_char(date, &q, date_cap, '-');
    ls_pad2(date, &q, date_cap, month);
    ls_append_char(date, &q, date_cap, '-');
    ls_pad2(date, &q, date_cap, day);
}

static ls_u64 ls_count_placeholders(const WangStrL *tmpl) {
    ls_u64 n = 0;
    if (tmpl == 0 || tmpl->data == 0) return 0;
    for (ls_u64 i = 0; i + 1 < tmpl->len; ++i) {
        if (tmpl->data[i] == '{' && tmpl->data[i + 1] == '}') { ++n; ++i; }
    }
    return n;
}

static void ls_json_escape(char *out, ls_u64 *pos, ls_u64 cap, const char *in, ls_u64 n) {
    ls_append_char(out, pos, cap, '"');
    for (ls_u64 i = 0; i < n; ++i) {
        ls_u8 c = (ls_u8)in[i];
        if (c == '"' || c == '\\') {
            ls_append_char(out, pos, cap, '\\');
            ls_append_char(out, pos, cap, c);
        } else if (c < 0x20) {
            char code = c == 8 ? 'b' : c == 9 ? 't' : c == 10 ? 'n' :
                        c == 12 ? 'f' : c == 13 ? 'r' : 0;
            if (code) {
                ls_append_char(out, pos, cap, '\\');
                ls_append_char(out, pos, cap, code);
            } else {
                const char *hex = "0123456789abcdef";
                ls_append_cstr(out, pos, cap, "\\u00");
                ls_append_char(out, pos, cap, hex[c >> 4]);
                ls_append_char(out, pos, cap, hex[c & 15]);
            }
        } else {
            ls_append_char(out, pos, cap, c);
        }
    }
    ls_append_char(out, pos, cap, '"');
}

/* ---- rolling file sink -------------------------------------------------- */

static int ls_exists(const char *path) {
#if defined(WANG_FREESTANDING)
    return GetFileAttributesA(path) != LS_INVALID_ATTR;
#else
    struct stat info;
    return lstat(path, &info) == 0;
#endif
}

/* Split lg_path into parent / stem / ext; fill the numbered slot. */
static void ls_numbered(ls_u64 index, const char *date, char *out, ls_u64 cap) {
    ls_u64 slash = 0;
    for (ls_u64 i = 0; i < lg_path_len; ++i) {
        if (ls_sep(lg_path[i])) slash = i + 1;
    }
    ls_u64 dot = lg_path_len;
    for (ls_u64 i = lg_path_len; i > slash + 1; --i) {
        if (lg_path[i - 1] == '.') { dot = i - 1; break; }
    }
    ls_u64 p = 0;
    ls_append(out, &p, cap, lg_path, slash);                 /* parent + sep */
    ls_append(out, &p, cap, lg_path + slash, dot - slash);   /* stem */
    ls_append_char(out, &p, cap, '-');
    ls_append_cstr(out, &p, cap, date);
    ls_append_char(out, &p, cap, '.');
    ls_append_u64(out, &p, cap, index);
    if (dot < lg_path_len) {
        ls_append_char(out, &p, cap, '.');
        ls_append(out, &p, cap, lg_path + dot + 1, lg_path_len - dot - 1);
    }
}

#if defined(WANG_FREESTANDING)
static int ls_handle_invalid(ls_ptr h) {
    return h == 0 || (ls_u64)h == ~(ls_u64)0;
}

static ls_i64 ls_file_size(const char *path) {
    ls_ptr h = CreateFileA(path, 0x80000000ul, 7ul, 0, 3ul, 0x80ul, 0);
    if (ls_handle_invalid(h)) return 0;
    ls_i64 size = 0;
    GetFileSizeEx(h, &size);
    CloseHandle(h);
    return size;
}

#else
static ls_i64 ls_file_size(const char *path) {
    struct stat info;
    return stat(path, &info) == 0 ? info.st_size : 0;
}
#endif

static int ls_rotate(const char *date) {
    ls_i64 max_files = lg_max_files < 1 ? 1 : lg_max_files;
    char oldest[2048];
    ls_numbered((ls_u64)max_files, date, oldest, sizeof(oldest));
    if (ls_exists(oldest) && !ls_remove(oldest)) { LS_FAIL("cannot remove old log"); return 0; }

    for (ls_i64 idx = max_files - 1; idx >= 1; --idx) {
        char from[2048], to[2048];
        ls_numbered((ls_u64)idx, date, from, sizeof(from));
        ls_numbered((ls_u64)(idx + 1), date, to, sizeof(to));
        if (ls_exists(from) && !ls_move(from, to)) { LS_FAIL("cannot rotate log"); return 0; }
    }
    char first[2048];
    ls_numbered(1, date, first, sizeof(first));
    if (ls_exists(lg_path) && !ls_move(lg_path, first)) { LS_FAIL("cannot rotate log"); return 0; }
    lg_lines = 0;
    return 1;
}

static void ls_append_file(const char *line, ls_u64 len, const char *date) {
    if (lg_path_len == 0) return;
    char parent[sizeof(lg_path)];
    ls_memcpy(parent, lg_path, lg_path_len + 1);
    for (ls_u64 i = 1; i < lg_path_len; ++i) {
        if (!ls_sep(parent[i])) continue;
#if defined(WANG_FREESTANDING)
        if (parent[i - 1] == ':') continue;
#endif
        parent[i] = 0;
        if (!ls_exists(parent) && !ls_mkdir(parent) && !ls_exists(parent)) {
            LS_FAIL("cannot create log directory");
            return;
        }
        parent[i] = lg_path[i];
    }
    ls_i64 size_roll = 0;
    ls_i64 cur = ls_file_size(lg_path);
    if (cur > 0 && (ls_i64)len > lg_max_bytes - cur) size_roll = 1;
    ls_i64 count_roll = (lg_max_lines > 0 && lg_lines >= lg_max_lines) ? 1 : 0;
    if ((size_roll || count_roll) && !ls_rotate(date)) return;
#if defined(WANG_FREESTANDING)

    ls_ptr h = CreateFileA(lg_path, 0x4ul, 7ul, 0, 4ul, 0x80ul, 0);
    if (ls_handle_invalid(h)) { LS_FAIL("cannot open log file"); return; }
    ls_u64 off = 0;
    while (off < len) {
        ls_dword put = 0;
        ls_dword chunk = (ls_dword)(len - off > 65536 ? 65536 : len - off);
        if (!WriteFile(h, line + off, chunk, &put, 0) || put == 0) break;
        off += put;
    }
    CloseHandle(h);
#else
    int fd = open(lg_path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC | O_NOFOLLOW, 0666);
    if (fd < 0) { LS_FAIL("cannot open log file"); return; }
    ls_u64 off = 0;
    while (off < len) {
        ssize_t n = write(fd, line + off, len - off);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        off += (ls_u64)n;
    }
    if (close(fd) != 0) { LS_FAIL("cannot close log file"); return; }
#endif
    if (off < len) { LS_FAIL("cannot write log file"); return; }
    lg_lines += 1;
}

/* Mirror a finished record to stdout/stderr. Binary write: a literal `\n`
 * never becomes `\r\n`. warn/error go to stderr, debug/info/trace to stdout,
 * matching logging.rs `emit_log`. */
static void ls_write_console(const char *line, ls_u64 len, ls_i64 level) {
#if defined(WANG_FREESTANDING)
    ls_dword which = (level >= LS_WARN) ? LS_STD_ERROR : LS_STD_OUTPUT;
    ls_ptr h = GetStdHandle(which);
    ls_dword written = 0;
    if (h == 0 || (ls_u64)h == ~(ls_u64)0) return;
    while (len) {
        ls_dword chunk = (ls_dword)(len > 65536 ? 65536 : len);
        if (!WriteFile(h, line, chunk, &written, 0) || !written) {
            LS_FAIL("cannot write log console");
            return;
        }
        line += written;
        len -= written;
    }
#else
    FILE *stream = level >= LS_WARN ? stderr : stdout;
    if (fwrite(line, 1, len, stream) != len || fflush(stream) != 0)
        LS_FAIL("cannot write log console");
#endif
}

/* ---- record entry point ------------------------------------------------- */

static void ls_record(ls_i64 level, WangStrL *tmpl, WangStrL *const *args, ls_i64 argc,
                      const char *fields, ls_u64 fields_len) {
    if (!ls_enabled(level)) return;
    if (tmpl == 0) { LS_FAIL("missing log template"); return; }
    /* Structured events take a literal message, not a format template. */
    ls_u64 placeholders = fields ? 0 : ls_count_placeholders(tmpl);
    if ((ls_i64)placeholders != argc) {
        char msg[512];
        ls_u64 p = 0;
        ls_append_cstr(msg, &p, sizeof(msg), "runtime error: log message has ");
        ls_append_u64(msg, &p, sizeof(msg), placeholders);
        ls_append_cstr(msg, &p, sizeof(msg), " placeholder(s) `{}` but ");
        ls_append_u64(msg, &p, sizeof(msg), argc);
        ls_append_cstr(msg, &p, sizeof(msg), " argument(s)");
        wang_fail(msg, p);
        return;
    }

    /* Size for the actual substitutions and worst-case JSON escaping. */
    ls_u64 msg_cap = tmpl->len - 2 * placeholders + 1;
    for (ls_i64 i = 0; i < argc; ++i) {
        if (!args[i]) { LS_FAIL("missing log argument"); return; }
        msg_cap += args[i]->len;
    }
    ls_u64 line_cap = 256 + fields_len + (lg_logger_len + msg_cap) * (lg_format == 1 ? 6 : 1);
    char *msg = (char *)ls_alloc(msg_cap);
    char *line = (char *)ls_alloc(line_cap);
    if (!msg || !line) {
        if (msg) ls_free(msg);
        if (line) ls_free(line);
        LS_FAIL("log record allocation failed");
        return;
    }
    ls_u64 mp = 0, ai = 0;
    for (ls_u64 i = 0; i < tmpl->len; ++i) {
        if (placeholders && i + 1 < tmpl->len && tmpl->data[i] == '{' && tmpl->data[i + 1] == '}') {
            ls_append(msg, &mp, msg_cap, args[ai]->data, args[ai]->len);
            ++ai;
            ++i;
        } else {
            ls_append_char(msg, &mp, msg_cap, tmpl->data[i]);
        }
    }
    ls_i64 ms = ls_now();
    char stamp[32], date[16];
    ls_stamp(ms, stamp, sizeof(stamp), date, sizeof(date));

    ls_u64 lp = 0;
    const char *lv = ls_level_name(level);
    ls_u64 lvlen = ls_strlen(lv);
    if (lg_format == 1) {
        ls_append_char(line, &lp, line_cap, '{');
        ls_append_cstr(line, &lp, line_cap, "\"timestamp\":");
        ls_json_escape(line, &lp, line_cap, stamp, ls_strlen(stamp));
        ls_append_char(line, &lp, line_cap, ',');
        ls_append_cstr(line, &lp, line_cap, "\"level\":");
        ls_json_escape(line, &lp, line_cap, lv, lvlen);
        ls_append_char(line, &lp, line_cap, ',');
        ls_append_cstr(line, &lp, line_cap, "\"logger\":");
        ls_json_escape(line, &lp, line_cap, lg_logger, lg_logger_len);
        ls_append_char(line, &lp, line_cap, ',');
        ls_append_cstr(line, &lp, line_cap, "\"message\":");
        ls_json_escape(line, &lp, line_cap, msg, mp);
        ls_append_cstr(line, &lp, line_cap, ",\"fields\":");
        if (fields) ls_append(line, &lp, line_cap, fields, fields_len);
        else ls_append_cstr(line, &lp, line_cap, "null");
        ls_append_cstr(line, &lp, line_cap, ",\"stack\":null,\"code\":null,\"span\":null");
        ls_append_char(line, &lp, line_cap, '}');
    } else {
        ls_append(line, &lp, line_cap, stamp, ls_strlen(stamp));
        ls_append_char(line, &lp, line_cap, ' ');
        ls_append(line, &lp, line_cap, lv, lvlen);
        for (ls_u64 k = lvlen; k < 5; ++k) ls_append_char(line, &lp, line_cap, ' ');
        ls_append_cstr(line, &lp, line_cap, " [");
        ls_append(line, &lp, line_cap, lg_logger, lg_logger_len);
        ls_append_cstr(line, &lp, line_cap, "] ");
        ls_append(line, &lp, line_cap, msg, mp);
        if (fields_len) {
            ls_append_char(line, &lp, line_cap, ' ');
            ls_append(line, &lp, line_cap, fields, fields_len);
        }
    }
    ls_append_char(line, &lp, line_cap, '\n');

    if (lg_appender == 1 || lg_appender == 2) {
        ls_append_file(line, lp, date);
    }
    if (lg_appender == 0 || lg_appender == 2) {
        ls_write_console(line, lp, level);
    }
    ls_free(line);
    ls_free(msg);
}

/* Keep early returns, including test-mode failures, inside the lock. */
void wang_log_configure(WangStrL *path, WangStrL *level, ls_i64 bytes, ls_i64 files) {
    ls_lock();
    ls_configure(path, level, bytes, files);
    ls_unlock();
}

void wang_log_set_format(WangStrL *fmt) {
    ls_lock();
    ls_set_format(fmt);
    ls_unlock();
}

void wang_log_set_appender(WangStrL *kind) {
    ls_lock();
    ls_set_appender(kind);
    ls_unlock();
}

ls_i64 wang_log_enabled(ls_i64 level) {
    ls_lock();
    ls_i64 result = ls_enabled(level);
    ls_unlock();
    return result;
}

void wang_log_record(ls_i64 level, WangStrL *tmpl, WangStrL *const *args, ls_i64 argc) {
    ls_lock();
    ls_record(level, tmpl, args, argc, 0, 0);
    ls_unlock();
}

extern char *wang_log_render_fields(ls_i64 root, ls_i64 as_json, ls_i64 *len);

void wang_log_event(WangStrL *severity, WangStrL *message, ls_i64 root) {
    ls_lock();
    ls_i64 level = severity ? ls_level_code(severity) : LS_INFO;
    if (ls_enabled(level)) {
        ls_i64 len = 0;
        char *fields = wang_log_render_fields(root, lg_format, &len);
        ls_record(level, message, 0, 0, fields, (ls_u64)len);
        ls_free(fields);
    }
    ls_unlock();
}
