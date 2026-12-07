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
int wang_plugin_bootstrap(void) {
    const char *plugin = getenv("WANG_PLUGIN");
    if (plugin == NULL || *plugin == '\0') {
        return -1;
    }
    int once = getenv("WANG_PLUGIN_ONCE") != NULL;
    HMODULE handle = LoadLibraryA("wang_host.dll");
    if (handle == NULL) {
        fputs("wang: cannot load wang_host.dll next to the AOT binary\n", stderr);
        return 127;
    }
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
}
#else
#include <dlfcn.h>
typedef unsigned int (*WangAbiVersionFn)(void);
typedef int (*WangRunFn)(const char *);
int wang_plugin_bootstrap(void) {
    const char *plugin = getenv("WANG_PLUGIN");
    if (plugin == NULL || *plugin == '\0') {
        return -1;
    }
    int once = getenv("WANG_PLUGIN_ONCE") != NULL;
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
}
#endif
#endif
