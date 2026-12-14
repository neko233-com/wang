// Shared only by the filesystem and sandboxed working-directory primitives.
// Keep the sandbox root fixed across process working-directory changes.
#include <system_error>

namespace wang {
namespace cpp_path {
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
} // namespace cpp_path
} // namespace wang
