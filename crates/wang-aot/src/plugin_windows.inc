/* Win32-only bootstrap for the freestanding PE runtime. The Rust host owns
 * archive validation, execution and replacement. This adapter only locates the
 * packaged host, checks its C ABI and passes a UTF-8 archive path to it. */
typedef unsigned short FsWide;
typedef fs_u32 (*FsHostVersion)(void);
typedef fs_i32 (*FsHostRun)(const char *);

extern fs_dword GetEnvironmentVariableW(const FsWide *, FsWide *, fs_dword);
extern fs_dword GetModuleFileNameW(fs_handle, FsWide *, fs_dword);
extern fs_dword GetTempPathW(fs_dword, FsWide *);
extern unsigned int GetTempFileNameW(const FsWide *, const FsWide *, unsigned int, FsWide *);
extern fs_bool CreateDirectoryW(const FsWide *, fs_ptr);
extern fs_bool RemoveDirectoryW(const FsWide *);
extern fs_bool DeleteFileW(const FsWide *);
extern fs_handle CreateFileW(const FsWide *, fs_dword, fs_dword, fs_ptr, fs_dword, fs_dword, fs_handle);
extern fs_bool ReadFile(fs_handle, fs_ptr, fs_dword, fs_dword *, fs_ptr);
extern fs_bool GetFileSizeEx(fs_handle, fs_i64 *);
extern fs_bool SetFilePointerEx(fs_handle, fs_i64, fs_i64 *, fs_dword);
extern int WideCharToMultiByte(unsigned int, fs_dword, const FsWide *, int, char *, int, const char *, fs_bool *);
extern fs_handle LoadLibraryExW(const FsWide *, fs_handle, fs_dword);

#define FS_HOST_PATH_CAP 32768u
#define FS_HOST_MAX_BYTES (512ull * 1024 * 1024)
#define FS_INVALID_FILE ((fs_handle)(fs_i64)-1)

typedef struct FsHostPaths {
    FsWide player[FS_HOST_PATH_CAP];
    FsWide library[FS_HOST_PATH_CAP];
    FsWide temporary[FS_HOST_PATH_CAP];
    FsWide archive[FS_HOST_PATH_CAP];
    char archive_utf8[FS_HOST_PATH_CAP * 4];
} FsHostPaths;

static int fs_host_child_path(FsWide *path, fs_dword prefix) {
    static const FsWide filename[] = L"wang_host.dll";
    fs_dword cap = sizeof(filename) / sizeof(filename[0]);
    if (prefix == 0 || prefix > FS_HOST_PATH_CAP - cap) return 0;
    for (fs_dword i = 0; i < cap; ++i) path[prefix + i] = filename[i];
    return 1;
}

static int fs_host_diag(const char *text) {
    fs_write_to(FS_STD_ERROR, text, wang_strlen(text));
    return 127;
}

/* 1: extracted bundled host; 0: no trailer, consider only a sibling DLL;
 * -1: malformed trailer or I/O failure. Never fall back on a corrupt bundle. */
static int fs_host_extract(FsHostPaths *p) {
    static const unsigned char magic[] = "WANGHOST";
    fs_handle source = CreateFileW(p->player, 0x80000000u /* GENERIC_READ */,
        5 /* SHARE_READ | SHARE_DELETE */, 0, 3 /* OPEN_EXISTING */, 0x80, 0);
    if (source == FS_INVALID_FILE) return -1;
    fs_handle dest = FS_INVALID_FILE;
    int result = -1;
    fs_i64 size = 0;
    unsigned char tail[16];
    fs_dword count = 0;
    if (!GetFileSizeEx(source, &size) || size < 16 ||
        !SetFilePointerEx(source, size - 16, 0, 0) ||
        !ReadFile(source, tail, sizeof(tail), &count, 0) || count != sizeof(tail)) goto done;
    for (int i = 0; i < 8; ++i) {
        if (tail[i + 8] != magic[i]) { result = 0; goto done; }
    }
    fs_u64 length = 0;
    for (int i = 7; i >= 0; --i) length = (length << 8) | tail[i];
    if (!length || length > FS_HOST_MAX_BYTES || length >= (fs_u64)(size - 16) ||
        !SetFilePointerEx(source, size - 16 - (fs_i64)length, 0, 0)) goto done;

    fs_dword dir = GetTempPathW(FS_HOST_PATH_CAP, p->library);
    /* GetTempFileNameW is limited to MAX_PATH - 14 even with long paths enabled. */
    if (!dir || dir > 246 || !GetTempFileNameW(p->library, L"wgh", 0, p->temporary)) {
        p->temporary[0] = 0;
        goto done;
    }
    if (!DeleteFileW(p->temporary) || !CreateDirectoryW(p->temporary, 0)) {
        p->temporary[0] = 0;
        goto done;
    }
    dir = 0;
    while (p->temporary[dir]) { p->library[dir] = p->temporary[dir]; ++dir; }
    p->library[dir++] = L'\\';
    if (!fs_host_child_path(p->library, dir)) goto done;
    dest = CreateFileW(p->library, 0x40000000u /* GENERIC_WRITE */, 0, 0,
        1 /* CREATE_NEW */, 0x80, 0);
    if (dest == FS_INVALID_FILE) goto done;
    unsigned char buf[8192];
    while (length) {
        fs_dword want = length > sizeof(buf) ? sizeof(buf) : (fs_dword)length;
        fs_dword wrote = 0;
        if (!ReadFile(source, buf, want, &count, 0) || count != want ||
            !WriteFile(dest, buf, want, &wrote, 0) || wrote != want) goto done;
        length -= want;
    }
    result = 1;
done:
    if (dest != FS_INVALID_FILE) {
        if (!CloseHandle(dest)) result = -1;
        if (result != 1) DeleteFileW(p->library);
    }
    CloseHandle(source);
    return result;
}

fs_i32 wang_plugin_bootstrap(void) {
    fs_dword count = GetEnvironmentVariableW(L"WANG_PLUGIN", 0, 0);
    if (count <= 1) return -1; /* Absent or empty: proceed to native main. */
    if (count > FS_HOST_PATH_CAP) return fs_host_diag("wang: plugin path is too long\n");
    FsHostPaths *p = HeapAlloc(GetProcessHeap(), 0, sizeof(FsHostPaths));
    if (!p) return fs_host_diag("wang: cannot allocate plugin paths\n");
    p->temporary[0] = 0;
    fs_handle module = 0;
    fs_i32 result = 127;
    int extracted = 0;
    fs_dword got = GetEnvironmentVariableW(L"WANG_PLUGIN", p->archive, count);
    if (!got || got >= count ||
        !WideCharToMultiByte(65001, 0x80 /* WC_ERR_INVALID_CHARS */, p->archive,
            -1, p->archive_utf8, sizeof(p->archive_utf8), 0, 0)) {
        fs_host_diag("wang: invalid Windows plugin path\n");
        goto done;
    }
    fs_dword chars = GetModuleFileNameW(0, p->player, FS_HOST_PATH_CAP);
    if (!chars || chars >= FS_HOST_PATH_CAP) {
        fs_host_diag("wang: cannot resolve the native player path\n");
        goto done;
    }
    extracted = fs_host_extract(p);
    if (extracted < 0) {
        fs_host_diag("wang: cannot extract the appended plugin host\n");
        goto done;
    }
    if (!extracted) {
        while (chars && p->player[chars - 1] != L'\\' && p->player[chars - 1] != L'/') --chars;
        for (fs_dword i = 0; i < chars; ++i) p->library[i] = p->player[i];
        if (!fs_host_child_path(p->library, chars)) {
            fs_host_diag("wang: cannot resolve the sibling plugin host path\n");
            goto done;
        }
    }
    /* Use the fully qualified package path, never the caller's cwd or PATH. */
    module = LoadLibraryExW(p->library, 0, 0x100 | 0x800 /* DLL_LOAD_DIR | SYSTEM32 */);
    if (!module) {
        fs_host_diag("wang: cannot load the native player plugin host\n");
        goto done;
    }
    FsHostVersion version = (FsHostVersion)GetProcAddress(module, "wang_host_abi_version");
    if (!version || version() != 1) {
        fs_host_diag("wang: Windows plugin host ABI mismatch\n");
        goto done;
    }
    FsWide once_flag[1];
    int once = GetEnvironmentVariableW(L"WANG_PLUGIN_ONCE", once_flag, 1) != 0;
    FsHostRun run = (FsHostRun)GetProcAddress(module, once ? "wang_host_run" : "wang_host_run_watch");
    if (!run) {
        fs_host_diag("wang: Windows plugin host has no entry point\n");
        goto done;
    }
    result = run(p->archive_utf8);
    if (result < 0) result = fs_host_diag("wang: invalid Windows plugin host exit code\n");
done:
    if (module) FreeLibrary(module);
    if (extracted > 0) DeleteFileW(p->library);
    if (p->temporary[0]) RemoveDirectoryW(p->temporary);
    HeapFree(GetProcessHeap(), 0, p);
    return result;
}
