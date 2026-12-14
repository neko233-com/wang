// Only emitted for Sys.Os calls. Wang owns the os package and public API.
#include <optional>
#if defined(WANG_CPP_OS_SET_CWD) && !defined(_WIN32)
#include <fcntl.h>
#include <sys/stat.h>
#endif
#ifdef _WIN32
#include <cwchar>
#elif defined(__APPLE__)
#include <crt_externs.h>
#else
extern char** environ;
#endif

namespace wang {
namespace cpp_os {

inline std::optional<std::string> env(const std::string& key) {
    if (key.empty() || key.find('=') != std::string::npos || key.find('\0') != std::string::npos)
        return std::nullopt;
#ifdef _WIN32
    const int size = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, key.c_str(), -1, nullptr, 0);
    if (size == 0) return std::nullopt;
    std::wstring name(static_cast<size_t>(size), L'\0');
    if (!MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, key.c_str(), -1, name.data(), size))
        return std::nullopt;
    const auto* value = _wgetenv(name.c_str());
    if (value) return w_utf8_from_wide(value);
#else
    const char* value = std::getenv(key.c_str());
    if (value && w_valid_utf8(value)) return std::string(value);
#endif
    return std::nullopt;
}

inline WValue env_pairs() {
    auto result = WValue::array();
    const auto append = [&](const std::string& item) {
        const auto eq = item.find('=');
        // Skip Windows drive-current-directory pseudo-variables (=C:=...).
        if (eq == std::string::npos || eq == 0) return;
        if (!w_valid_utf8(item)) throw std::runtime_error("invalid UTF-8 in environment");
        auto pair = WValue::array();
        pair.arr->push_back(WValue::str(item.substr(0, eq)));
        pair.arr->push_back(WValue::str(item.substr(eq + 1)));
        result.arr->push_back(std::move(pair));
    };
#ifdef _WIN32
    std::unique_ptr<wchar_t, decltype(&FreeEnvironmentStringsW)> block(GetEnvironmentStringsW(), &FreeEnvironmentStringsW);
    if (!block) throw std::runtime_error("cannot enumerate environment");
    for (auto p = block.get(); *p; p += std::wcslen(p) + 1) append(w_utf8_from_wide(p));
#else
#ifdef __APPLE__
    auto entries = *_NSGetEnviron();
#else
    auto entries = ::environ;
#endif
    if (entries) for (auto p = entries; *p; ++p) append(*p);
#endif
    return result;
}

#ifdef WANG_CPP_OS_SET_CWD
// This changes the process cwd, never the sandbox root. Open the checked
// suffix from the fixed root and keep the target pinned until the switch.
inline void enter(const std::vector<std::filesystem::path>& parts) {
    using namespace cpp_path;
#ifdef _WIN32
    const auto fail = [](DWORD code) {
        if (code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND)
            throw Failure{"NotFound", "directory not found"};
        if (code == ERROR_ACCESS_DENIED)
            throw Failure{"PermissionDenied", "access to directory denied"};
        io_error(std::error_code(static_cast<int>(code), std::system_category()));
    };
    using Handle = std::unique_ptr<void, decltype(&CloseHandle)>;
    std::vector<Handle> pinned;
    auto path = root();
    pinned.reserve(parts.size() + 1);
    for (size_t i = 0; ; ++i) {
        HANDLE raw = CreateFileW(path.c_str(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
            nullptr, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, nullptr);
        if (raw == INVALID_HANDLE_VALUE) fail(GetLastError());
        pinned.emplace_back(raw, &CloseHandle);
        BY_HANDLE_FILE_INFORMATION info{};
        if (!GetFileInformationByHandle(raw, &info)) fail(GetLastError());
        if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) reject_link();
        if (!(info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) || GetFileType(raw) != FILE_TYPE_DISK)
            throw Failure{"IoError", "expected a directory"};
        if (i == parts.size()) break;
        path /= parts[i];
    }
    if (!SetCurrentDirectoryW(path.c_str())) fail(GetLastError());
#else
    // Prefer search-only access: changing directory need not grant listing.
#if defined(__linux__) && defined(O_PATH)
    constexpr int access_mode = O_PATH;
#elif defined(O_SEARCH)
    constexpr int access_mode = O_SEARCH;
#else
    constexpr int access_mode = O_RDONLY;
#endif
    constexpr int flags = access_mode | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC;
    struct Directory {
        int fd;
        ~Directory() { if (fd >= 0) ::close(fd); }
    } dir{::open(root().c_str(), flags)};
    if (dir.fd < 0) io_error(std::error_code(errno, std::generic_category()));
    for (const auto& part : parts) {
        const int next = ::openat(dir.fd, part.c_str(), flags);
        if (next < 0) {
            const int code = errno;
            // Linux may return ENOTDIR for an O_NOFOLLOW symlink.
            struct stat st{};
            if (::fstatat(dir.fd, part.c_str(), &st, AT_SYMLINK_NOFOLLOW) == 0 && S_ISLNK(st.st_mode))
                reject_link();
            io_error(std::error_code(code, std::generic_category()));
        }
        ::close(dir.fd);
        dir.fd = next;
    }
    if (::fchdir(dir.fd) != 0) io_error(std::error_code(errno, std::generic_category()));
#endif
}

inline WValue set_cwd(const std::string& input) {
    try {
        enter(cpp_path::relative_parts(input));
        return w_sys_result(WValue::nil());
    } catch (const cpp_path::Failure& err) {
        return w_sys_result(WValue::nil(), err.kind, err.message, input);
    } catch (const std::system_error& err) {
        return w_sys_result(WValue::nil(), "IoError",
            "sandbox error " + std::to_string(err.code().value()), input);
    }
}
#endif

} // namespace cpp_os

inline WValue w_os_builtin(const std::string& op, WArgs args) {
    using namespace std::chrono;
    if (op == "Sys.OsArgs") return w_sys_result(w_args_array());
    if (op == "Sys.OsStdioWrite") {
        if (!w_write_raw(args[0].s == "stderr" ? 2 : 1, args[1].s))
            return w_sys_result(WValue::nil(), "IoError", "cannot write standard stream");
        return w_sys_result(WValue::nil());
    }
    if (op == "Sys.OsExit") std::exit(static_cast<int>(w_as_int(args[0])));
    if (op == "Sys.OsPlatform") return w_sys_result(w_builtin("Os.Platform", {}));
    if (op == "Sys.OsNowMs") {
        const auto ms = duration_cast<milliseconds>(system_clock::now().time_since_epoch());
        return w_sys_result(WValue::integer(ms.count()));
    }
    if (op == "Sys.OsMonotonicMs") {
        static const auto origin = steady_clock::now();
        const auto ms = duration_cast<milliseconds>(steady_clock::now() - origin);
        return w_sys_result(WValue::integer(ms.count()));
    }
    try {
#ifdef WANG_CPP_OS_SET_CWD
        if (op == "Sys.OsSetCwd") {
            if (args.empty() || args[0].kind != WValue::Kind::Str)
                return w_sys_result(WValue::nil(), "InvalidPath", "expected a directory path");
            return cpp_os::set_cwd(args[0].s);
        }
#endif
        if (op == "Sys.OsCwd") {
            auto cwd = std::filesystem::current_path().u8string();
            if (!w_valid_utf8(cwd)) return w_sys_result(WValue::nil(), "InvalidPath", "invalid UTF-8 in cwd");
            return w_sys_result(WValue::str(std::move(cwd)));
        }
        if (op == "Sys.OsEnv") return w_sys_result(WValue::str(cpp_os::env(args[0].s).value_or("")));
        if (op == "Sys.OsEnvAll") return w_sys_result(cpp_os::env_pairs());
        if (op == "Sys.OsLocale") {
            for (const auto* key : {"LC_ALL", "LC_MESSAGES", "LANG"})
                if (auto value = cpp_os::env(key)) return w_sys_result(WValue::str(*value));
            return w_sys_result(WValue::str("C"));
        }
    } catch (const std::runtime_error&) {
        return w_sys_result(WValue::nil(), "IoError", "cannot read process state");
    }
    throw std::runtime_error("builtin `" + op + "` is not implemented by the wang2cpp runtime yet");
}
} // namespace wang
#ifdef WANG_CPP_OS_SET_CWD
#undef WANG_CPP_OS_SET_CWD
#endif
