// Only emitted for Sys.Os calls. Wang owns the os package and public API.
#include <optional>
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
