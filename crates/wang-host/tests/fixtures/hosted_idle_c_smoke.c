/* The optional grouped controller supplies held ordinary A/B archives with
 * public Tick, hot count=10, increments 1 and 10, and the exact imported DLL.
 * The driver reads only the two bounded inputs; it never writes files,
 * starts processes or handles raw VM values. */
#include "../../../../examples/host/wang_host_session.h"

int wang_host_session_c_smoke(const uint8_t *first, size_t first_len,
                              const uint8_t *second, size_t second_len)
{
    const uint8_t entry[] = {'T', 'i', 'c', 'k'};
    const uint8_t invalid_archive[] = {0};
    wang_host_session token = 0;
    int32_t value = -99;
    int result = 1;
    if (wang_host_session_abi_version() != 1 ||
        wang_host_session_create(invalid_archive, sizeof invalid_archive,
                                 entry, sizeof entry, &token) != WANG_HOST_SESSION_REJECTED ||
        token != 0 ||
        wang_host_session_create(first, first_len, entry, sizeof entry, &token) != WANG_HOST_SESSION_OK)
        return 1;
    if (wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 11 ||
        wang_host_session_apply(token, invalid_archive, sizeof invalid_archive) != WANG_HOST_SESSION_REJECTED ||
        wang_host_session_apply(token, first, first_len) != WANG_HOST_SESSION_UNCHANGED ||
        wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 12 ||
        wang_host_session_apply(token, second, second_len) != WANG_HOST_SESSION_COMMITTED ||
        wang_host_session_tick(token, &value) != WANG_HOST_SESSION_OK || value != 22)
        goto finish;
    result = 0;
finish:
    if (wang_host_session_drop(token) != WANG_HOST_SESSION_OK)
        return 2;
    value = -99;
    if (wang_host_session_tick(token, &value) != WANG_HOST_SESSION_UNAVAILABLE || value != -99)
        return 3;
    return result;
}

#include <windows.h>

static int read_archive(const wchar_t *path, uint8_t *bytes, size_t *length)
{
    const HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                    NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    LARGE_INTEGER size;
    DWORD count = 0;
    DWORD after = 0;
    uint8_t extra;
    int ok;
    if (file == INVALID_HANDLE_VALUE)
        return 0;
    ok = GetFileSizeEx(file, &size) && size.QuadPart > 0 && size.QuadPart <= 4096 &&
         ReadFile(file, bytes, (DWORD)size.QuadPart, &count, NULL) &&
         count == (DWORD)size.QuadPart &&
         ReadFile(file, &extra, 1, &after, NULL) && after == 0;
    if (!CloseHandle(file) || !ok)
        return 0;
    *length = (size_t)count;
    return 1;
}

int wmain(int argc, wchar_t **argv)
{
    static const char marker[] = "hosted-idle-c/1 ticks=11,12,22\n";
    const HMODULE host = GetModuleHandleW(L"wang_host.dll");
    wchar_t loaded[4096];
    uint8_t a[4096], b[4096];
    size_t alen, blen;
    DWORD chars, written;
    int outcome;
    if (argc != 4 || host == NULL)
        return 4;
    chars = GetModuleFileNameW(host, loaded, (DWORD)(sizeof loaded / sizeof loaded[0]));
    if (chars == 0 || chars >= sizeof loaded / sizeof loaded[0] ||
        CompareStringOrdinal(loaded, -1, argv[3], -1, TRUE) != CSTR_EQUAL)
        return 5;
    if (!read_archive(argv[1], a, &alen) || !read_archive(argv[2], b, &blen))
        return 6;
    outcome = wang_host_session_c_smoke(a, alen, b, blen);
    if (outcome != 0)
        return outcome;
    if (!WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), marker, (DWORD)(sizeof marker - 1), &written, NULL) ||
        written != (DWORD)(sizeof marker - 1))
        return 7;
    return 0;
}
