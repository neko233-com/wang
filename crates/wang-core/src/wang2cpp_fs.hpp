// App filesystem bridge. Included by wang2cpp only for resolved Sys.Fs calls.
// Keep application policy and public helpers in stdlib/fs.wang.
#include <system_error>
#ifndef _WIN32
#include <dirent.h>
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


struct FileInfo {
    bool directory, regular, link;
    long long size, modified, permissions;
    WValue json() const {
        auto out = WValue::object("Json");
        auto& obj = *out.obj;
        obj["is_dir"] = WValue::boolean(directory && !link);
        obj["is_file"] = WValue::boolean(regular && !link);
        obj["is_symlink"] = WValue::boolean(link);
        obj["size"] = WValue::integer(size);
        obj["modified"] = WValue::integer(modified);
        obj["permissions"] = WValue::integer(permissions);
        return out;
    }
};

enum class Mode { Reader, Writer, Append, Exclusive };

#ifdef _WIN32
[[noreturn]] inline void win_error(DWORD code) {
    io_error(std::error_code(static_cast<int>(code), std::system_category()));
}

using Handle = std::unique_ptr<void, decltype(&CloseHandle)>;

inline Handle checked_open(const fs::path& path, bool directory, Mode mode = Mode::Reader) {
    // Pin directory ancestors against rename. Never truncate a redirected
    // target: validate the handle first, then truncate that same handle.
    const DWORD access = directory ? FILE_READ_ATTRIBUTES :
        mode == Mode::Reader ? GENERIC_READ :
        mode == Mode::Append ? FILE_APPEND_DATA | FILE_READ_ATTRIBUTES : GENERIC_WRITE | FILE_READ_ATTRIBUTES;
    const DWORD disposition = directory || mode == Mode::Reader ? OPEN_EXISTING :
        mode == Mode::Exclusive ? CREATE_NEW : OPEN_ALWAYS;
    HANDLE raw = CreateFileW(path.c_str(), access, FILE_SHARE_READ | FILE_SHARE_WRITE,
        nullptr, disposition, FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS, nullptr);
    if (raw == INVALID_HANDLE_VALUE) win_error(GetLastError());
    Handle file(raw, &CloseHandle);
    BY_HANDLE_FILE_INFORMATION info{};
    if (!GetFileInformationByHandle(raw, &info)) win_error(GetLastError());
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) reject_link();
    if (directory != ((info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0) ||
        GetFileType(raw) != FILE_TYPE_DISK)
        throw Failure{"IoError", "unexpected file type"};
    if (mode == Mode::Writer && !SetEndOfFile(raw)) win_error(GetLastError());
    return file;
}

inline size_t read_some(const Handle& file, char* data, size_t capacity) {
    DWORD n = 0;
    if (!ReadFile(file.get(), data, static_cast<DWORD>(capacity), &n, nullptr)) win_error(GetLastError());
    return n;
}

inline void write_all(const Handle& file, std::string_view data) {
    while (!data.empty()) {
        const DWORD count = static_cast<DWORD>(std::min<size_t>(data.size(), 1u << 20));
        DWORD n = 0;
        if (!WriteFile(file.get(), data.data(), count, &n, nullptr)) win_error(GetLastError());
        if (!n) throw Failure{"IoError", "short write"};
        data.remove_prefix(n);
    }
}

inline long long seek_file(const Handle& file, long long offset, int whence) {
    LARGE_INTEGER delta{}, pos{};
    delta.QuadPart = offset;
    if (!SetFilePointerEx(file.get(), delta, &pos, static_cast<DWORD>(whence))) win_error(GetLastError());
    return pos.QuadPart;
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
        if (!parts.empty()) path /= parts.back();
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

    Handle open(Mode mode) const {
        if (mode != Mode::Exclusive) exists();
        return checked_open(path, false, mode);
    }

    FileInfo info(bool follow) const {
        WIN32_FILE_ATTRIBUTE_DATA data{};
        if (!GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &data)) win_error(GetLastError());
        const auto attr = data.dwFileAttributes;
        const bool link = (attr & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
        const bool dir = (attr & FILE_ATTRIBUTE_DIRECTORY) != 0;
        if (link && follow) reject_link();
        const auto& t = data.ftLastWriteTime;
        const auto ticks = (static_cast<unsigned long long>(t.dwHighDateTime) << 32) | t.dwLowDateTime;
        const auto epoch = 116444736000000000ULL;
        const auto ms = ticks > epoch ? (ticks - epoch) / 10000 : 0;
        const auto size = (static_cast<unsigned long long>(data.nFileSizeHigh) << 32) | data.nFileSizeLow;
        return {dir, !dir, link, static_cast<long long>(size), static_cast<long long>(ms),
                attr & FILE_ATTRIBUTE_READONLY ? 0444 : 0644};
    }

    void mkdir(bool recursive) const {
        if (exists() && recursive && info(true).directory) return;
        if (!CreateDirectoryW(path.c_str(), nullptr)) win_error(GetLastError());
    }

    std::vector<fs::path> children() const {
        auto pin = checked_open(path, true);
        WIN32_FIND_DATAW data{};
        auto search = FindFirstFileW((path / L"*").c_str(), &data);
        if (search == INVALID_HANDLE_VALUE) {
            const auto code = GetLastError();
            if (code == ERROR_FILE_NOT_FOUND) return {};
            win_error(code);
        }
        std::unique_ptr<void, decltype(&FindClose)> guard(search, &FindClose);
        std::vector<fs::path> names;
        do {
            const std::wstring name(data.cFileName);
            if (name == L"." || name == L"..") continue;
            // Win32 aliases trailing dots/spaces and DOS device names.
            // Never let a directory entry redirect a later recursive call.
            const auto full = path / name;
            const auto parts = relative_parts(full.u8string());
            if (parts.empty() || parts.back().native() != name)
                throw Failure{"InvalidPath", "ambiguous directory entry"};
            names.emplace_back(name);
        } while (FindNextFileW(search, &data));
        const auto code = GetLastError();
        if (code != ERROR_NO_MORE_FILES) win_error(code);
        return names;
    }

    void remove(bool directory) const {
        if (!(directory ? RemoveDirectoryW(path.c_str()) : DeleteFileW(path.c_str()))) win_error(GetLastError());
    }

    void rename_to(const Target& dest) const {
        if (!MoveFileExW(path.c_str(), dest.path.c_str(), MOVEFILE_REPLACE_EXISTING)) win_error(GetLastError());
    }

    void symlink(const std::string& target) const {
        const auto raw = fs::u8path(target);
        // Determine directory status only through a sandboxed lookup.
        DWORD flags = 0;
        try {
            const auto parts = relative_parts((path.parent_path() / raw).u8string());
            if (Target(parts, false).info(true).directory) flags = SYMBOLIC_LINK_FLAG_DIRECTORY;
        } catch (const Failure&) { /* dangling links are allowed */ }
        const auto name = raw.wstring();
        if (CreateSymbolicLinkW(path.c_str(), name.c_str(), flags | 0x2)) return;
        const auto code = GetLastError();
        if (code != ERROR_INVALID_PARAMETER) win_error(code);
        if (!CreateSymbolicLinkW(path.c_str(), name.c_str(), flags)) win_error(GetLastError());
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
                write_all(file, data);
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

struct Handle {
    int value;
    explicit Handle(int fd) : value(fd) { if (value < 0) posix_error(errno); }
    Handle(const Handle&) = delete;
    Handle& operator=(const Handle&) = delete;
    Handle(Handle&& other) noexcept : value(std::exchange(other.value, -1)) {}
    ~Handle() { if (value >= 0) ::close(value); }
};

inline size_t read_some(const Handle& file, char* data, size_t capacity) {
    for (;;) {
        auto n = ::read(file.value, data, capacity);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) posix_error(errno);
        return static_cast<size_t>(n);
    }
}

inline void write_all(const Handle& file, std::string_view data) {
    while (!data.empty()) {
        auto n = ::write(file.value, data.data(), std::min<size_t>(data.size(), 1u << 20));
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) posix_error(errno);
        if (!n) throw Failure{"IoError", "short write"};
        data.remove_prefix(static_cast<size_t>(n));
    }
}

inline long long seek_file(const Handle& file, long long offset, int whence) {
    const auto pos = ::lseek(file.value, offset, whence == 0 ? SEEK_SET : whence == 1 ? SEEK_CUR : SEEK_END);
    if (pos < 0) posix_error(errno);
    return pos;
}

struct Target {
    Handle dir;
    std::string leaf;

    Target(const std::vector<fs::path>& parts, bool create)
        : dir(::open(root().c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW)),
          leaf(parts.empty() ? "." : parts.back().native()) {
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

    Handle open(Mode mode) const {
        int flags = O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK;
        flags |= mode == Mode::Reader ? O_RDONLY : O_WRONLY | O_CREAT;
        if (mode == Mode::Append) flags |= O_APPEND;
        if (mode == Mode::Exclusive) flags |= O_EXCL;
        Handle file(::openat(dir.value, leaf.c_str(), flags, 0666));
        struct stat st{};
        if (::fstat(file.value, &st) < 0) posix_error(errno);
        if (!S_ISREG(st.st_mode)) throw Failure{"IoError", "expected a regular file"};
        if (mode == Mode::Writer && ::ftruncate(file.value, 0) < 0) posix_error(errno);
        return file;
    }

    FileInfo info(bool follow) const {
        struct stat st{};
        if (::fstatat(dir.value, leaf.c_str(), &st, AT_SYMLINK_NOFOLLOW) < 0) posix_error(errno);
        const bool link = S_ISLNK(st.st_mode);
        if (link && follow) reject_link();
#ifdef __APPLE__
        const auto t = st.st_mtimespec;
#else
        const auto t = st.st_mtim;
#endif
        const auto ms = t.tv_sec < 0 ? 0LL : static_cast<long long>(t.tv_sec) * 1000 + t.tv_nsec / 1000000;
        return {S_ISDIR(st.st_mode) != 0, S_ISREG(st.st_mode) != 0, link, st.st_size, ms, st.st_mode};
    }

    void mkdir(bool recursive) const {
        if (::mkdirat(dir.value, leaf.c_str(), 0777) == 0) return;
        const int code = errno;
        if (code == EEXIST && info(true).directory && recursive) return;
        posix_error(code);
    }

    std::vector<fs::path> children() const {
        Handle fd(::openat(dir.value, leaf.c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW));
        auto raw = ::fdopendir(fd.value);
        if (!raw) posix_error(errno);
        fd.value = -1;
        std::unique_ptr<DIR, decltype(&::closedir)> guard(raw, &::closedir);
        std::vector<fs::path> names;
        for (;;) {
            errno = 0;
            auto entry = ::readdir(raw);
            if (!entry) {
                if (errno != 0) posix_error(errno);
                return names;
            }
            std::string name(entry->d_name);
            if (name != "." && name != "..") names.emplace_back(std::move(name));
        }
    }

    void remove(bool directory) const {
        if (::unlinkat(dir.value, leaf.c_str(), directory ? AT_REMOVEDIR : 0) < 0) posix_error(errno);
    }

    void rename_to(const Target& dest) const {
        if (::renameat(dir.value, leaf.c_str(), dest.dir.value, dest.leaf.c_str()) < 0) posix_error(errno);
    }

    void symlink(const std::string& target) const {
        if (::symlinkat(target.c_str(), dir.value, leaf.c_str()) < 0) posix_error(errno);
    }

    void replace(const std::string& data) const {
        exists();
        for (int attempt = 0; attempt < 128; ++attempt) {
            const auto temp = temporary_name(::getpid());
            if (temp == leaf) continue;
            const int fd = ::openat(dir.value, temp.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0600);
            if (fd < 0 && errno == EEXIST) continue;
            Handle file(fd);
            try {
                write_all(file, data);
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

using Parts = std::vector<fs::path>;

inline fs::path full_path(const Parts& parts) {
    auto path = root();
    for (const auto& part : parts) path /= part;
    return path;
}

inline fs::path joined(const std::string& prefix, const std::string& suffix) {
    // Pure path composition: the result still needs containment on access.
    auto path = (root() / fs::u8path(prefix) / fs::u8path(suffix)).lexically_normal();
    if (!path.has_filename() && path.has_relative_path()) path = path.parent_path();
    return path.make_preferred();
}

inline std::string read_all(const Target& target) {
    auto file = target.open(Mode::Reader);
    char block[16384];
    std::string result;
    while (auto n = read_some(file, block, sizeof(block))) result.append(block, n);
    return result;
}

// Decode each chunk independently like String::from_utf8_lossy: a truncated
// prefix at the end of a chunk yields a single replacement character.
inline std::string chunk_text(std::string data) {
    if (w_valid_utf8(data)) return data;
    std::string out;
    for (size_t i = 0; i < data.size();) {
        const size_t start = i;
        const unsigned char lead = data[i++];
        if (lead < 0x80) { out.push_back(static_cast<char>(lead)); continue; }
        const size_t width = lead < 0xc2 || lead > 0xf4 ? 0 : lead < 0xe0 ? 2 : lead < 0xf0 ? 3 : 4;
        while (i < data.size() && i - start < width) {
            const unsigned char c = data[i];
            if ((c & 0xc0) != 0x80) break;
            if (i == start + 1 && ((lead == 0xe0 && c < 0xa0) || (lead == 0xed && c >= 0xa0) ||
                (lead == 0xf0 && c < 0x90) || (lead == 0xf4 && c >= 0x90))) break;
            ++i;
        }
        if (i - start == width) out.append(data, start, width);
        else out += "\xef\xbf\xbd";
    }
    return out;
}

// Resolve every child under the same root rather than recursively following
// user paths through std::filesystem. Only a leaf link itself may be removed.
inline void visit_tree(Parts& parts, const Target& dir, const std::string& prefix, WValue* listing) {
    auto names = dir.children();
    std::sort(names.begin(), names.end(), [](const fs::path& a, const fs::path& b) {
        return a.u8string() < b.u8string();
    });
    for (const auto& name : names) {
        parts.push_back(name);
        Target child(parts, false);
        const auto meta = child.info(false);
        std::string rel;
        if (listing) {
            rel = prefix + chunk_text(name.u8string());
            std::replace(rel.begin(), rel.end(), '\\', '/');
            listing->arr->push_back(WValue::str(rel));
        }
        if (meta.directory && !meta.link)
            visit_tree(parts, child, listing ? rel + "/" : "", listing);
        if (!listing) child.remove(meta.directory);
        parts.pop_back();
    }
}

inline WValue create_temp(const std::string& prefix, bool directory) {
    if (prefix.find_first_of("/\\") != std::string::npos || prefix.find('\0') != std::string::npos)
        throw Failure{"InvalidPath", "invalid temp prefix"};
    for (int attempt = 0; attempt < 128; ++attempt) {
        const auto stamp = std::chrono::system_clock::now().time_since_epoch().count();
        const auto name = ".wang-tmp/" + prefix + "-" + std::to_string(stamp) +
            "-" + temporary_name(static_cast<unsigned long>(stamp));
        auto parts = relative_parts(name);
        try {
            Target target(parts, true);
            if (directory) target.mkdir(false);
            else target.open(Mode::Exclusive);
            return w_sys_result(WValue::str(full_path(parts).u8string()));
        } catch (const Failure& failure) {
            if (std::string_view(failure.kind) != "AlreadyExists") throw;
        }
    }
    throw Failure{"AlreadyExists", "cannot allocate a temporary path"};
}

struct Stream {
    Handle file;
    bool reader;
    std::string lock_path;
};

struct Streams {
    std::mutex mu;
    std::map<long long, Stream> entries;
    long long next = 1;
};

inline Streams& streams() {
    static Streams table;
    return table;
}

inline WValue open_stream(const Target& target, Mode mode, std::string lock_path = {}) {
    auto& table = streams();
    std::lock_guard<std::mutex> guard(table.mu);
    if (!lock_path.empty()) {
        for (const auto& entry : table.entries)
            if (entry.second.lock_path == lock_path)
                throw Failure{"AlreadyExists", "path is already locked"};
    }
    auto file = target.open(mode);
    const auto id = table.next++;
    table.entries.emplace(id, Stream{std::move(file), mode == Mode::Reader, std::move(lock_path)});
    return w_sys_result(WValue::integer(id));
}

inline WValue stream_call(const std::string& op, const WArgs& args) {
    auto& table = streams();
    std::lock_guard<std::mutex> guard(table.mu);
    auto it = table.entries.find(w_as_int(args[0]));
    if (op == "Sys.FsClose" || op == "Sys.FsUnlock") {
        if (it != table.entries.end() && (it->second.lock_path.empty() == (op == "Sys.FsClose")))
            table.entries.erase(it);
        return w_sys_result(WValue::nil());
    }
    if (it == table.entries.end() || !it->second.lock_path.empty())
        throw Failure{"InvalidPath", "unknown reader/writer handle"};
    auto& stream = it->second;
    if (op == "Sys.FsSeek") {
        const auto whence = w_as_int(args[2]);
        if (whence < 0 || whence > 2) throw Failure{"InvalidPath", "invalid seek whence"};
        return w_sys_result(WValue::integer(seek_file(stream.file, w_as_int(args[1]), static_cast<int>(whence))));
    }
    if (op == "Sys.FsWriteChunk") {
        if (stream.reader) throw Failure{"InvalidPath", "handle is not a writer"};
        write_all(stream.file, args[1].s);
        return w_sys_result(WValue::integer(static_cast<long long>(args[1].s.size())));
    }
    if (!stream.reader) throw Failure{"InvalidPath", "handle is not a reader"};
    const auto limit = std::clamp<long long>(w_as_int(args[1]), 1, 1 << 20);
    std::string data(static_cast<size_t>(limit), '\0');
    data.resize(read_some(stream.file, data.data(), data.size()));
    auto obj = WValue::object("Json");
    (*obj.obj)["eof"] = WValue::boolean(data.empty());
    (*obj.obj)["data"] = WValue::str(chunk_text(std::move(data)));
    return w_sys_result(std::move(obj));
}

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

inline void require(unsigned snapshot, Cap cap, const char* name) {
    if (!(snapshot & cap)) throw Failure{"PermissionDenied", std::string(name) + " capability required"};
}

inline Parts named_parts(const std::string& input) {
    auto parts = relative_parts(input);
    if (parts.empty()) throw Failure{"SandboxViolation", "cannot modify the sandbox root"};
    return parts;
}
} // namespace cpp_fs

inline WValue w_fs_builtin(const std::string& op, WArgs args) {
    using namespace cpp_fs;
    // Direct Sys calls, unlike the public Wang wrappers, can supply a
    // malformed argument list. Never index a missing slot or truncate a
    // destination because a non-string value has an empty .s field.
    const bool pair = op == "Sys.FsJoin" || op == "Sys.FsCopy" || op == "Sys.FsRename" ||
        op == "Sys.FsSymlink" || op == "Sys.FsWriteTextAtomic" || op == "Sys.FsWriteText" ||
        op == "Sys.FsWriteBytes" || op == "Sys.FsAppendText" || op == "Sys.FsWriteChunk";
    const bool stream = op == "Sys.FsClose" || op == "Sys.FsReadChunk" || op == "Sys.FsWriteChunk" ||
        op == "Sys.FsSeek" || op == "Sys.FsUnlock";
    const size_t arity = op == "Sys.FsRoot" || op == "Sys.FsCaps" ? 0 : op == "Sys.FsSeek" ? 3 :
        pair || op == "Sys.FsReadChunk" || op == "Sys.FsWriteByteBuf" || op == "Sys.FsStat" ? 2 : 1;
    if (args.size() != arity ||
        (arity && args[0].kind != (stream ? WValue::Kind::Int : WValue::Kind::Str)) ||
        (pair && args[1].kind != WValue::Kind::Str) ||
        (op == "Sys.FsStat" && args[1].kind != WValue::Kind::Bool) ||
        (op == "Sys.FsReadChunk" && args[1].kind != WValue::Kind::Int) ||
        (op == "Sys.FsSeek" && (args[1].kind != WValue::Kind::Int || args[2].kind != WValue::Kind::Int)))
        return w_sys_result(WValue::nil(), "InvalidPath", "invalid filesystem arguments");
    if (op == "Sys.FsCaps" || op == "Sys.FsGrant" || op == "Sys.FsRevoke")
        return capabilities(op, args);
    const bool query = op == "Sys.FsExists";
    const auto snapshot = grants.load();
    std::string input;
    try {
        if (op == "Sys.FsRoot") return w_sys_result(WValue::str(root().u8string()));
        if (stream) return stream_call(op, args);
        const auto& path = args[0].s;
        input = path;
        if (op == "Sys.FsJoin") return w_sys_result(WValue::str(joined(path, args[1].s).u8string()));
        if (op == "Sys.FsIsAbsolute") return w_sys_result(WValue::boolean(fs::u8path(path).is_absolute()));
        if (op == "Sys.FsNormalize") {
            const auto parts = relative_parts(path);
            try { Target(parts, false).exists(); }
            catch (const Failure& failure) {
                if (std::string_view(failure.kind) != "NotFound") throw;
            }
            return w_sys_result(WValue::str(full_path(parts).u8string()));
        }
        if (op == "Sys.FsTempDir" || op == "Sys.FsCreateTemp") {
            input.clear();
            require(snapshot, Write, "write");
            input = path;
            return create_temp(path, op == "Sys.FsTempDir");
        }
        if (op == "Sys.FsCopy" || op == "Sys.FsRename") {
            const bool copy = op == "Sys.FsCopy";
            if (copy) require(snapshot, Read, "read");
            if (copy) input = args[1].s;
            require(snapshot, Write, "write");
            input = path;
            const Target source(named_parts(path), false);
            if (copy) source.exists();
            input = args[1].s;
            const Target dest(named_parts(input), false);
            dest.exists();
            input = path;
            if (copy) {
                const auto bytes = read_all(source);
                write_all(dest.open(Mode::Writer), bytes);
            } else {
                source.rename_to(dest);
            }
            return w_sys_result(WValue::nil());
        }
        if (op == "Sys.FsSymlink") {
            input = args[1].s;
            require(snapshot, Write, "write");
            if (path.find('\0') != std::string::npos) throw Failure{"InvalidPath", "invalid link target"};
            Target(named_parts(input), false).symlink(path);
            return w_sys_result(WValue::nil());
        }
        if (op == "Sys.FsWalk") {
            require(snapshot, Traverse, "traverse");
            auto parts = relative_parts(path);
            const Target target(parts, false);
            if (!target.info(true).directory) throw Failure{"IoError", "expected directory"};
            auto out = WValue::array();
            visit_tree(parts, target, "", &out);
            return w_sys_result(std::move(out));
        }
        if (op == "Sys.FsRemove" || op == "Sys.FsRemoveAll") {
            require(snapshot, Delete, "delete");
            auto parts = named_parts(path);
            const Target target(parts, false);
            const auto info = target.info(false);
            if (op == "Sys.FsRemoveAll" && info.directory && !info.link)
                visit_tree(parts, target, "", nullptr);
            target.remove(info.directory);
            return w_sys_result(WValue::nil());
        }
        if (query || op == "Sys.FsStat" || op == "Sys.FsReadText" || op == "Sys.FsReadBytes" ||
            op == "Sys.FsReadByteBuf" || op == "Sys.FsOpenReader") {
            require(snapshot, Read, "read");
            const Target target(relative_parts(path), false);
            if (query) return w_sys_result(WValue::boolean(target.exists()));
            if (op == "Sys.FsStat") return w_sys_result(target.info(w_truth(args[1])).json());
            if (op == "Sys.FsOpenReader") return open_stream(target, Mode::Reader);
            auto text = read_all(target);
            if (op == "Sys.FsReadByteBuf") return WValue::bytes(std::move(text));
            if (op == "Sys.FsReadBytes") return w_sys_result(WValue::str(w_hex_lower(text)));
            if (!w_valid_utf8(text)) throw Failure{"IoError", "file contains invalid UTF-8"};
            return w_sys_result(WValue::str(std::move(text)));
        }
        if (op == "Sys.FsMkdir" || op == "Sys.FsMkdirAll") {
            require(snapshot, Write, "write");
            const bool recursive = op == "Sys.FsMkdirAll";
            Target(relative_parts(path), recursive).mkdir(recursive);
            return w_sys_result(WValue::nil());
        }
        if (op == "Sys.FsWriteTextAtomic" || op == "Sys.FsWriteText" || op == "Sys.FsAppendText" ||
            op == "Sys.FsWriteBytes" || op == "Sys.FsWriteByteBuf" || op == "Sys.FsOpenWriter" ||
            op == "Sys.FsOpenAppend" || op == "Sys.FsLockExclusive") {
            require(snapshot, Write, "write");
            std::string decoded;
            if (op == "Sys.FsWriteBytes") {
                try { decoded = w_hex_decode(w_trim_copy(args[1].s)); }
                catch (const std::runtime_error&) { throw Failure{"InvalidPath", "invalid hex payload"}; }
            }
            const bool atomic = op == "Sys.FsWriteTextAtomic";
            const Target target(named_parts(path), atomic);
            if (op == "Sys.FsOpenWriter") return open_stream(target, Mode::Writer);
            if (op == "Sys.FsOpenAppend") return open_stream(target, Mode::Append);
            if (op == "Sys.FsLockExclusive") return open_stream(target, Mode::Writer, path);
            if (atomic) {
                target.replace(args[1].s);
            } else {
                std::string_view bytes(args[1].s);
                if (op == "Sys.FsWriteBytes") bytes = decoded;
                if (op == "Sys.FsWriteByteBuf") {
                    if (!args[1].buf) throw Failure{"InvalidPath", "expected a byte[] payload"};
                    bytes = args[1].buf->view();
                }
                write_all(target.open(op == "Sys.FsAppendText" ? Mode::Append : Mode::Writer), bytes);
            }
            return w_sys_result(WValue::nil());
        }
        throw std::runtime_error("builtin " + op + " is not implemented by the wang2cpp runtime yet");
    } catch (const Failure& err) {
        if (query && (snapshot & Read)) return w_sys_result(WValue::boolean(false));
        return w_sys_result(WValue::nil(), err.kind, err.message, input);
    } catch (const std::system_error& err) {
        if (query && (snapshot & Read)) return w_sys_result(WValue::boolean(false));
        return w_sys_result(WValue::nil(), "IoError", "sandbox error " + std::to_string(err.code().value()), input);
    }
}
} // namespace wang
