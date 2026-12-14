// Invoke the exported C boundary from a separate host, not the generated main.
#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

int main() {
    using Probe = int (*)();
#ifdef _WIN32
    auto module = LoadLibraryW(L".\\player.dll");
    if (!module) return 31;
    auto probe = reinterpret_cast<Probe>(GetProcAddress(module, "wang_probe_player"));
#else
#ifdef __APPLE__
    auto module = dlopen("./libplayer.dylib", RTLD_NOW | RTLD_LOCAL);
#else
    auto module = dlopen("./libplayer.so", RTLD_NOW | RTLD_LOCAL);
#endif
    if (!module) return 31;
    auto probe = reinterpret_cast<Probe>(dlsym(module, "wang_probe_player"));
#endif
    if (!probe) return 32;
    int code = probe();
    if (!code) code = probe();
#ifdef _WIN32
    if (!FreeLibrary(module)) return 33;
#else
    if (dlclose(module) != 0) return 33;
#endif
    return code;
}
