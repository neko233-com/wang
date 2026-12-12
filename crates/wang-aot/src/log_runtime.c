/* Freestanding log runtime for the Wang Cranelift native backend.
 *
 * Mirrors crates/wang-core/src/logging.rs byte-for-byte on the supported
 * surface: five levels (trace/debug/info/warn/error), `{}` placeholder
 * substitution, pinned clock, pattern + json layouts, count-based rolling
 * file sink with the deterministic `stem-YYYY-MM-DD.N.ext` naming.
 *
 * No CRT: no snprintf/fopen/time/localtime. Integer rendering, civil-date
 * conversion and file I/O are hand-written over kernel32. File writes are
 * binary so a literal `\n` never becomes `\r\n`.
 *
 * Only the Windows x86-64 self-linker consumes this object.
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
#define LS_FAIL(msg) wang_fail("runtime error: " msg, sizeof("runtime error: " msg) - 1)

#define LS_INVALID_ATTR 0xFFFFFFFFul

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

void wang_log_configure(WangStrL *path, WangStrL *level, ls_i64 max_bytes, ls_i64 max_files) {
    if (path == 0) { LS_FAIL("missing log path"); return; }
    for (ls_u64 i = 0; i < path->len; ++i) {
        if (!path->data[i] || (ls_u8)path->data[i] >= 128) {
            LS_FAIL("native log path must be ASCII without NUL");
            return;
        }
    }
    ls_copy(lg_path, &lg_path_len, path, sizeof(lg_path));
    lg_level = ls_level_code(level);
    lg_max_bytes = max_bytes <= 0 ? 10485760 : max_bytes;
    lg_max_files = max_files <= 0 ? 7 : max_files;
    lg_format = 0; /* configure resets to pattern, mirroring logging.rs */
    lg_lines = 0;
}

void wang_log_set_clock(ls_i64 ms) { lg_clock = ms < 0 ? -1 : ms; }

void wang_log_set_format(WangStrL *fmt) {
    if (fmt != 0 && ls_eq_ci(fmt->data, fmt->len, "json")) lg_format = 1;
    else if (fmt && (ls_eq_ci(fmt->data, fmt->len, "pattern") || ls_eq_ci(fmt->data, fmt->len, "text"))) lg_format = 0;
    else ls_unknown("format `", fmt, "` (use pattern, text or json)");
}

void wang_log_set_appender(WangStrL *kind) {
    if (kind == 0) { LS_FAIL("missing log appender"); return; }
    if (ls_eq_ci(kind->data, kind->len, "console")) lg_appender = 0;
    else if (ls_eq_ci(kind->data, kind->len, "file")) lg_appender = 1;
    else if (ls_eq_ci(kind->data, kind->len, "both")) lg_appender = 2;
    else ls_unknown("appender `", kind, "` (use console, file or both)");
}

void wang_log_set_logger(WangStrL *name) { ls_copy(lg_logger, &lg_logger_len, name, sizeof(lg_logger)); }

void wang_log_set_max_lines(ls_i64 n) { lg_max_lines = n < 0 ? 0 : n; }

void wang_log_set_level(WangStrL *level) { lg_level = ls_level_code(level); }

ls_i64 wang_log_enabled(ls_i64 level) {
    return lg_level != LS_OFF && level >= lg_level;
}

WangStrL *wang_log_level(void) {
    const char *name = ls_level_name(lg_level);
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
    return GetFileAttributesA(path) != LS_INVALID_ATTR;
}

/* Split lg_path into parent / stem / ext; fill the numbered slot. */
static void ls_numbered(ls_u64 index, const char *date, char *out, ls_u64 cap) {
    ls_u64 slash = 0;
    for (ls_u64 i = 0; i < lg_path_len; ++i) {
        if (lg_path[i] == '/' || lg_path[i] == '\\') slash = i + 1;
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

static void ls_rotate(const char *date) {
    ls_i64 max_files = lg_max_files < 1 ? 1 : lg_max_files;
    char oldest[2048];
    ls_numbered((ls_u64)max_files, date, oldest, sizeof(oldest));
    if (ls_exists(oldest) && !DeleteFileA(oldest)) { LS_FAIL("cannot remove old log"); return; }

    for (ls_i64 idx = max_files - 1; idx >= 1; --idx) {
        char from[2048], to[2048];
        ls_numbered((ls_u64)idx, date, from, sizeof(from));
        ls_numbered((ls_u64)(idx + 1), date, to, sizeof(to));
        if (ls_exists(from) && !MoveFileExA(from, to, 1ul)) { LS_FAIL("cannot rotate log"); return; }
    }
    char first[2048];
    ls_numbered(1, date, first, sizeof(first));
    if (ls_exists(lg_path) && !MoveFileExA(lg_path, first, 1ul)) { LS_FAIL("cannot rotate log"); return; }
    lg_lines = 0;
}

static void ls_append_file(const char *line, ls_u64 len, const char *date) {
    if (lg_path_len == 0) return;
    char parent[sizeof(lg_path)];
    ls_memcpy(parent, lg_path, lg_path_len + 1);
    for (ls_u64 i = 1; i < lg_path_len; ++i) {
        if (parent[i] != '/' && parent[i] != '\\') continue;
        if (parent[i - 1] == ':') continue;
        parent[i] = 0;
        if (!ls_exists(parent) && !CreateDirectoryA(parent, 0) && !ls_exists(parent)) {
            LS_FAIL("cannot create log directory");
            return;
        }
        parent[i] = lg_path[i];
    }
    ls_i64 size_roll = 0;
    ls_i64 cur = ls_file_size(lg_path);
    if (cur > 0 && cur + (ls_i64)len > lg_max_bytes) size_roll = 1;
    ls_i64 count_roll = (lg_max_lines > 0 && lg_lines >= lg_max_lines) ? 1 : 0;
    if (size_roll || count_roll) ls_rotate(date);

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
    if (off < len) { LS_FAIL("cannot write log file"); return; }
    lg_lines += 1;
}

/* Mirror a finished record to stdout/stderr. Binary write: a literal `\n`
 * never becomes `\r\n`. warn/error go to stderr, debug/info/trace to stdout,
 * matching logging.rs `emit_log`. */
static void ls_write_console(const char *line, ls_u64 len, ls_i64 level) {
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
}

/* ---- record entry point ------------------------------------------------- */

void wang_log_record(ls_i64 level, WangStrL *tmpl, WangStrL *const *args, ls_i64 argc) {
    if (!wang_log_enabled(level)) return;
    if (tmpl == 0) { LS_FAIL("missing log template"); return; }
    ls_u64 placeholders = ls_count_placeholders(tmpl);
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

    /* Every string is already resident in the bounded freestanding heap;
     * size for the actual substitutions and worst-case JSON escaping. */
    ls_u64 msg_cap = tmpl->len - 2 * placeholders + 1;
    for (ls_i64 i = 0; i < argc; ++i) {
        if (!args[i]) { LS_FAIL("missing log argument"); return; }
        msg_cap += args[i]->len;
    }
    ls_u64 line_cap = 256 + (lg_logger_len + msg_cap) * (lg_format == 1 ? 6 : 1);
    char *msg = (char *)wang_rt_alloc(msg_cap);
    char *line = (char *)wang_rt_alloc(line_cap);
    if (!msg || !line) {
        if (msg) wang_rt_free(msg);
        if (line) wang_rt_free(line);
        LS_FAIL("log record allocation failed");
        return;
    }
    ls_u64 mp = 0, ai = 0;
    for (ls_u64 i = 0; i < tmpl->len; ++i) {
        if (i + 1 < tmpl->len && tmpl->data[i] == '{' && tmpl->data[i + 1] == '}') {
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
        ls_append_cstr(line, &lp, line_cap, ",\"fields\":null,\"stack\":null,\"code\":null,\"span\":null");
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
    }
    ls_append_char(line, &lp, line_cap, '\n');

    if (lg_appender == 1 || lg_appender == 2) {
        ls_append_file(line, lp, date);
    }
    if (lg_appender == 0 || lg_appender == 2) {
        ls_write_console(line, lp, level);
    }
    wang_rt_free(line);
    wang_rt_free(msg);
}

#endif
