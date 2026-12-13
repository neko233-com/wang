// App filesystem bridge. Included by wang2cpp only for resolved Sys.Fs calls.
// Keep application policy and public helpers in stdlib/fs.wang.
#include <system_error>
#ifndef _WIN32
#include <fcntl.h>
#include <sys/stat.h>
#endif

namespace wang {
namespace cpp_fs {
namespace fs = std::filesystem;

struct Failure {
    const char* kind;
    std::string message;
};

[[noreturn]] inline void reject_link() {
    throw Failure{"SandboxViolation", "redirect in sandbox path"};
}

[[noreturn]] inline void io_error(std::error_code ec) {
    const char* kind = "IoError";
    if (ec == std::errc::no_such_file_or_directory) kind = "NotFound";
    if (ec == std::errc::permission_denied) kind = "PermissionDenied";
    if (ec == std::errc::file_exists) kind = "AlreadyExists";
    if (ec == std::errc::too_many_symbolic_link_levels) reject_link();
    // Native messages may be in a legacy code page; the envelope is UTF-8.
    throw Failure{kind, "filesystem error " + std::to_string(ec.value())};
}

inline const fs::path& root() {
    static const auto base = [] {
#ifdef _WIN32
        const auto* env = _wgetenv(L"WANG_SANDBOX");
#else
        const auto* env = std::getenv("WANG_SANDBOX");
#endif
        const auto dir = env && *env ? fs::path(env) : fs::current_path();
        auto canonical = fs::canonical(dir);
        if (!fs::is_directory(canonical)) throw Failure{"InvalidPath", "invalid sandbox root"};
        return canonical;
    }();
    return base;
}

inline bool same_part(const fs::path& a, const fs::path& b) {
#ifdef _WIN32
    return CompareStringOrdinal(a.c_str(), -1, b.c_str(), -1, TRUE) == CSTR_EQUAL;
#else
    return a == b;
#endif
}

// Only the suffix is used for I/O. Never reopen the user's absolute spelling.
inline std::vector<fs::path> relative_parts(const std::string& input) {
    auto raw = w_trim_copy(input);
#ifdef _WIN32
    if (raw.rfind("\\\\?\\UNC\\", 0) == 0) raw = "\\\\" + raw.substr(8);
    else if (raw.rfind("\\\\?\\", 0) == 0) raw.erase(0, 4);
#endif
    if (raw.empty() || raw.find('\0') != std::string::npos || !w_valid_utf8(raw))
        throw Failure{"InvalidPath", "empty or invalid path"};
    const fs::path path = fs::u8path(raw);
    if (!path.is_absolute() && path.has_root_path())
        throw Failure{"SandboxViolation", "ambiguous rooted path"};
    const auto& base = root();
    const auto full = (path.is_absolute() ? path : base / path).lexically_normal();
    auto it = full.begin();
    for (const auto& component : base) {
        if (it == full.end() || !same_part(*it, component))
            throw Failure{"SandboxViolation", "path escapes the sandbox root"};
        ++it;
    }
    std::vector<fs::path> parts;
    for (; it != full.end(); ++it) {
        if (it->empty() || *it == ".") continue;
        if (*it == ".." || it->has_root_path())
            throw Failure{"SandboxViolation", "invalid relative component"};
#ifdef _WIN32
        const auto& name = it->native();
        if (name.find_first_of(L":*?\"<>|") != std::wstring::npos || name.back() == L'.' || name.back() == L' ')
            throw Failure{"InvalidPath", "invalid Windows path component"};
        auto stem = name.substr(0, name.find(L'.'));
        while (!stem.empty() && stem.back() == L' ') stem.pop_back();
        for (auto& c : stem) if (c >= L'a' && c <= L'z') c -= L'a' - L'A';
        if (stem == L"CON" || stem == L"PRN" || stem == L"AUX" || stem == L"NUL" ||
            stem == L"CONIN$" || stem == L"CONOUT$" ||
            (stem.size() == 4 && (stem.substr(0, 3) == L"COM" || stem.substr(0, 3) == L"LPT") &&
             std::wstring(L"0123456789\u00b9\u00b2\u00b3").find(stem[3]) != std::wstring::npos))
            throw Failure{"InvalidPath", "reserved Windows device name"};
#endif
        parts.push_back(*it);
    }
    return parts;
}

inline std::string temporary_name(unsigned long pid) {
    static std::atomic<unsigned long long> serial{0};
    return ".wang.tmp-" + std::to_string(pid) + "-" + std::to_string(serial.fetch_add(1));
}

#ifdef _WIN32
[[noreturn]] inline void win_error(DWORD code) {
    io_error(std::error_code(static_cast<int>(code), std::system_category()));
}

using Handle = std::unique_ptr<void, decltype(&CloseHandle)>;

inline Handle checked_open(const fs::path& path, bool directory) {
    // No FILE_SHARE_DELETE on directory handles: keep every inspected ancestor
    // pinned until the operation is done. Never follow a reparse point.
    HANDLE raw = CreateFileW(path.c_str(), directory ? FILE_READ_ATTRIBUTES : GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_EXISTING,
        FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS, nullptr);
    if (raw == INVALID_HANDLE_VALUE) win_error(GetLastError());
    Handle file(raw, &CloseHandle);
    BY_HANDLE_FILE_INFORMATION info{};
    if (!GetFileInformationByHandle(raw, &info)) win_error(GetLastError());
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) reject_link();
    if (directory != ((info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0) ||
        GetFileType(raw) != FILE_TYPE_DISK)
        throw Failure{"IoError", "unexpected file type"};
    return file;
}

struct Target {
    std::vector<Handle> pinned;
    fs::path path;

    Target(const std::vector<fs::path>& parts, bool create) : path(root()) {
        pinned.push_back(checked_open(path, true));
        for (size_t i = 0; i + 1 < parts.size(); ++i) {
            path /= parts[i];
            if (create && !CreateDirectoryW(path.c_str(), nullptr)) {
                const auto code = GetLastError();
                if (code != ERROR_ALREADY_EXISTS) win_error(code);
            }
            pinned.push_back(checked_open(path, true));
        }
        path /= parts.back();
    }

    bool exists() const {
        auto attributes = GetFileAttributesW(path.c_str());
        if (attributes == INVALID_FILE_ATTRIBUTES) {
            const auto code = GetLastError();
            if (code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND) return false;
            win_error(code);
        }
        if (attributes & FILE_ATTRIBUTE_REPARSE_POINT) reject_link();
        return true;
    }

    std::string read() const {
        auto file = checked_open(path, false);
        char buffer[16384];
        std::string result;
        for (;;) {
            DWORD n = 0;
            if (!ReadFile(file.get(), buffer, sizeof(buffer), &n, nullptr)) win_error(GetLastError());
            if (n == 0) return result;
            result.append(buffer, n);
        }
    }

    void replace(const std::string& data) const {
        exists(); // reject a link even though replacement itself does not follow it
        for (int attempt = 0; attempt < 128; ++attempt) {
            const auto temp = path.parent_path() / temporary_name(GetCurrentProcessId());
            if (same_part(temp, path)) continue;
            HANDLE raw = CreateFileW(temp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_NEW,
                                     FILE_ATTRIBUTE_NORMAL, nullptr);
            if (raw == INVALID_HANDLE_VALUE) {
                const auto code = GetLastError();
                if (code == ERROR_FILE_EXISTS || code == ERROR_ALREADY_EXISTS) continue;
                win_error(code);
            }
            Handle file(raw, &CloseHandle);
            try {
                size_t pos = 0;
                while (pos < data.size()) {
                    const DWORD count = static_cast<DWORD>(std::min<size_t>(data.size() - pos, 1u << 20));
                    DWORD n = 0;
                    if (!WriteFile(raw, data.data() + pos, count, &n, nullptr)) win_error(GetLastError());
                    if (!n) throw Failure{"IoError", "short write"};
                    pos += n;
                }
                if (!FlushFileBuffers(raw)) win_error(GetLastError());
                if (!CloseHandle(file.release())) win_error(GetLastError());
                if (!MoveFileExW(temp.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH))
                    win_error(GetLastError());
                return;
            } catch (...) {
                file.reset();
                DeleteFileW(temp.c_str());
                throw;
            }
        }
        throw Failure{"AlreadyExists", "cannot allocate temporary file"};
    }
};
#else
[[noreturn]] inline void posix_error(int code) {
    io_error(std::error_code(code, std::generic_category()));
}

struct Fd {
    int value;
    explicit Fd(int fd) : value(fd) { if (value < 0) posix_error(errno); }
    Fd(const Fd&) = delete;
    Fd& operator=(const Fd&) = delete;
    ~Fd() { if (value >= 0) ::close(value); }
};

struct Target {
    Fd dir;
    std::string leaf;

    Target(const std::vector<fs::path>& parts, bool create)
        : dir(::open(root().c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW)),
          leaf(parts.back().native()) {
        for (size_t i = 0; i + 1 < parts.size(); ++i) {
            const auto* name = parts[i].c_str();
            if (create && ::mkdirat(dir.value, name, 0777) < 0 && errno != EEXIST)
                posix_error(errno);
            const int next = ::openat(dir.value, name, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
            if (next < 0) {
                const int code = errno;
                // O_NOFOLLOW | O_DIRECTORY can report ENOTDIR instead of ELOOP.
                struct stat st{};
                if (::fstatat(dir.value, name, &st, AT_SYMLINK_NOFOLLOW) == 0 && S_ISLNK(st.st_mode))
                    reject_link();
                posix_error(code);
            }
            ::close(dir.value);
            dir.value = next;
        }
    }

    bool exists() const {
        struct stat st{};
        if (::fstatat(dir.value, leaf.c_str(), &st, AT_SYMLINK_NOFOLLOW) < 0) {
            if (errno == ENOENT) return false;
            posix_error(errno);
        }
        if (S_ISLNK(st.st_mode)) reject_link();
        return true;
    }

    std::string read() const {
        Fd file(::openat(dir.value, leaf.c_str(), O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK));
        struct stat st{};
        if (::fstat(file.value, &st) < 0) posix_error(errno);
        if (!S_ISREG(st.st_mode)) throw Failure{"IoError", "expected a regular file"};
        std::string result;
        char buffer[16384];
        for (;;) {
            auto n = ::read(file.value, buffer, sizeof(buffer));
            if (n < 0 && errno == EINTR) continue;
            if (n < 0) posix_error(errno);
            if (n == 0) return result;
            result.append(buffer, static_cast<size_t>(n));
        }
    }

    void replace(const std::string& data) const {
        exists();
        for (int attempt = 0; attempt < 128; ++attempt) {
            const auto temp = temporary_name(::getpid());
            if (temp == leaf) continue;
            const int fd = ::openat(dir.value, temp.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0600);
            if (fd < 0 && errno == EEXIST) continue;
            Fd file(fd);
            try {
                size_t pos = 0;
                while (pos < data.size()) {
                    auto n = ::write(fd, data.data() + pos, std::min<size_t>(data.size() - pos, 1u << 20));
                    if (n < 0 && errno == EINTR) continue;
                    if (n < 0) posix_error(errno);
                    if (!n) throw Failure{"IoError", "short write"};
                    pos += static_cast<size_t>(n);
                }
                while (::fsync(fd) < 0) if (errno != EINTR) posix_error(errno);
                file.value = -1;
                if (::close(fd) < 0) posix_error(errno);
                if (::renameat(dir.value, temp.c_str(), dir.value, leaf.c_str()) < 0) posix_error(errno);
                return;
            } catch (...) {
                ::unlinkat(dir.value, temp.c_str(), 0);
                throw;
            }
        }
        throw Failure{"AlreadyExists", "cannot allocate temporary file"};
    }
};
#endif

enum Cap : unsigned { Read = 1, Write = 2, Delete = 4, Traverse = 8, All = 15 };
inline std::atomic<unsigned> grants{Read | Write | Traverse};
inline constexpr const char* caps[] = {"read", "write", "delete", "traverse"};

inline WValue capabilities(const std::string& op, WArgs const& args) {
    if (op == "Sys.FsCaps") {
        auto result = WValue::array();
        const auto snapshot = grants.load();
        for (unsigned i = 0; i < 4; ++i)
            if (snapshot & (1u << i)) result.arr->push_back(WValue::str(caps[i]));
        return w_sys_result(std::move(result));
    }
    const auto& cap = args[0].s;
    unsigned mask = cap == "all" ? All : 0;
    for (unsigned i = 0; i < 4; ++i) if (cap == caps[i]) mask = 1u << i;
    if (!mask) return w_sys_result(WValue::nil(), "InvalidPath", "unknown capability `" + cap + "`");
    if (op == "Sys.FsGrant") grants.fetch_or(mask);
    else grants.fetch_and(~mask);
    return w_sys_result(WValue::nil());
}
} // namespace cpp_fs

inline WValue w_fs_builtin(const std::string& op, WArgs args) {
    using namespace cpp_fs;
    if (op == "Sys.FsCaps" || op == "Sys.FsGrant" || op == "Sys.FsRevoke")
        return capabilities(op, args);
    const bool query = op == "Sys.FsExists";
    const bool write = op == "Sys.FsWriteTextAtomic";
    if (!query && !write && op != "Sys.FsReadText")
        throw std::runtime_error("builtin `" + op + "` is not implemented by the wang2cpp runtime yet");
    const auto& input = args[0].s;
    if (!(grants.load() & (write ? Write : Read)))
        return w_sys_result(WValue::nil(), "PermissionDenied", write ? "write capability required" : "read capability required", input);
    try {
        const auto parts = relative_parts(input);
        if (parts.empty()) {
            if (query) return w_sys_result(WValue::boolean(true));
            throw Failure{"IoError", "expected a file below the sandbox root"};
        }
        Target target(parts, write);
        if (query) return w_sys_result(WValue::boolean(target.exists()));
        if (write) {
            target.replace(args[1].s);
            return w_sys_result(WValue::nil());
        }
        auto text = target.read();
        if (!w_valid_utf8(text)) throw Failure{"IoError", "file contains invalid UTF-8"};
        return w_sys_result(WValue::str(std::move(text)));
    } catch (const Failure& err) {
        if (query) return w_sys_result(WValue::boolean(false));
        return w_sys_result(WValue::nil(), err.kind, err.message, input);
    } catch (const std::system_error& err) {
        if (query) return w_sys_result(WValue::boolean(false));
        return w_sys_result(WValue::nil(), "IoError", "sandbox error " + std::to_string(err.code().value()), input);
    }
}
} // namespace wang
