/* Native runtime for the Wang Cranelift AOT backend.
 *
 * The generated object owns control flow and calls these C helpers for
 * strings, printing and optional hot-plugin bootstrap. Keep this file
 * dependency-free so every target only needs a C compiler/linker driver.
 */
#define _CRT_SECURE_NO_WARNINGS 1
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>

typedef struct WangStr {
    char *data;
    size_t len;
} WangStr;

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
