// An independently compiled probe for the real BlackEngine Windows entry.
// Uses only the public Wang Embed ABI; no generated function symbols.
#include "wang_embed.h"

#include <array>
#include <cmath>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <initializer_list>
#include <iostream>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

namespace {
void require(bool condition, const char* description) {
    if (!condition) throw std::runtime_error(description);
}

void status(int32_t actual, int32_t expected, const char* operation) {
    if (actual != expected)
        throw std::runtime_error(std::string(operation) + ": status " + std::to_string(actual));
}

WangValue integer(int64_t value) {
    WangValue result{};
    result.kind = WANG_KIND_INT;
    result.i = value;
    return result;
}

WangValue boolean(bool value) {
    auto result = integer(value ? 1 : 0);
    result.kind = WANG_KIND_BOOL;
    return result;
}

WangValue text(const char* value) {
    WangValue result{};
    result.kind = WANG_KIND_STR;
    result.s = value;
    result.s_len = std::strlen(value);
    return result;
}

WangValue handle_value(uint64_t value) {
    WangValue result{};
    result.kind = WANG_KIND_HANDLE;
    result.u = value;
    return result;
}

WangValue call(WangEngine* vm, const char* name, std::initializer_list<WangValue> args = {}) {
    WangValue result{};
    status(wang_embed_call(vm, nullptr, 0, name, std::strlen(name),
                          args.begin(), args.size(), &result), WANG_OK, name);
    return result;
}

int64_t number(WangValue value) {
    require(value.kind == WANG_KIND_INT, "expected signed integer");
    return value.i;
}

int64_t color(WangEngine* vm, uint64_t state) {
    WangValue out{};
    status(wang_embed_value_get_key(vm, state, "color", 5, &out), WANG_OK, "read state.color");
    return number(out);
}

void update(WangEngine* vm, uint64_t state, const char* data, bool missing) {
    require(call(vm, "windows_update", {handle_value(state), text(data), boolean(missing)}).kind
            == WANG_KIND_VOID, "update must return void");
}

std::vector<uint8_t> read_archive(const std::filesystem::path& file) {
    constexpr size_t limit = 16 * 1024 * 1024; // bounded probe, not a general archive limit
    const auto size = std::filesystem::file_size(file);
    require(size > 1 && size <= limit, "unexpected probe archive size");
    std::ifstream input(file, std::ios::binary);
    std::vector<uint8_t> bytes(static_cast<size_t>(size));
    require(static_cast<bool>(input.read(reinterpret_cast<char*>(bytes.data()),
                                        static_cast<std::streamsize>(size))),
            "could not read the archive");
    return bytes;
}
} // namespace

int wmain(int argc, wchar_t** argv) {
    try {
        require(argc == 2, "pass a BlackEngine windows_player.wanglib");
        require(wang_embed_abi_version() == WANG_EMBED_ABI_VERSION, "wrong Embed ABI");
        const auto archive = read_archive(argv[1]);
        WangConfig settings{};
        settings.single_thread = 1;
        const std::unique_ptr<WangEngine, decltype(&wang_embed_shutdown)> engine(
            wang_embed_init(&settings), &wang_embed_shutdown);
        auto* vm = engine.get();
        require(vm != nullptr, "could not initialize engine");
        status(wang_embed_load_bytecode(vm, archive.data(), archive.size()), WANG_OK, "load player");

        require(call(vm, "windows_init").kind == WANG_KIND_OBJ, "player state must be opaque");
        const auto state = wang_embed_result_handle(vm);
        require(state != 0 && color(vm, state) == -1, "initial color");
        update(vm, state, "1193046", false);
        require(color(vm, state) == 0x123456, "valid RGB24 applied to the same object");
        update(vm, state, "16777216", false);
        update(vm, state, "123g", false);
        require(color(vm, state) == 0x123456, "invalid RGB24 retains the old value");
        update(vm, state, "", true);
        require(color(vm, state) == -1, "a missing override resets the color");

        constexpr int64_t cursor = (2 * 65536 + 5) * int64_t{360} + 10;
        const auto step = number(call(vm, "windows_step", {
            integer(cursor), integer(7), integer(0), integer(8),
            integer(4), integer(7), integer(8), integer(2),
        }));
        // Deadline after 3 ticks: transition to state 4, age 0, phase 10+3*2,
        // and return the 4 unconsumed ticks to the caller.
        constexpr int64_t expected_step = ((4 * 65536) * int64_t{360} + 16) * 256 + 4;
        require(step == expected_step, "deadline transition or remainder changed");
        const auto event = number(call(vm, "windows_step", {
            integer(cursor), integer(0), integer(1), integer(8),
            integer(4), integer(7), integer(8), integer(2),
        }));
        require(event == ((7 * 65536) * int64_t{360} + 10) * 256, "event transition changed");
        const auto yaw = call(vm, "windows_angle", {integer(1500)});
        require(yaw.kind == WANG_KIND_FLOAT && std::abs(yaw.f - 1.5707963267948966) < 1e-6,
                "yaw at 1500 ms changed");

        require(call(vm, "windows_geometry").kind == WANG_KIND_ARRAY, "geometry must be a sequence");
        const auto geometry = wang_embed_result_handle(vm);
        size_t count = 0;
        status(wang_embed_value_len(vm, geometry, &count), WANG_OK, "geometry size");
        // Actual Windows consumer checks 21 header floats plus complete triangles
        // (11 values per vertex); its optional 99-value behavior fits the same bound.
        require(count >= 54 && count <= 21 + 33 * 65536 && (count - 21) % 33 == 0, "geometry size");
        std::vector<float> packet;
        packet.reserve(count);
        for (size_t i = 0; i < count; ++i) {
            WangValue value{};
            status(wang_embed_value_get_index(vm, geometry, i, &value), WANG_OK, "geometry element");
            require(value.kind == WANG_KIND_FLOAT && std::isfinite(value.f)
                    && std::abs(value.f) <= 16777215.0, "invalid geometry scalar");
            packet.push_back(static_cast<float>(value.f));
        }
        require(packet.size() == count && packet[19] > 0.0F, "invalid geometry light header");
        WangValue ignored{};
        status(wang_embed_value_get_index(vm, geometry, count, &ignored), WANG_ERR_INVALID, "bounds");
        status(wang_embed_value_release(vm, geometry), WANG_OK, "release geometry");

        // Reject a broken archive without switching the same Engine's installed
        // Wang code or losing the currently owned state handle.
        update(vm, state, "255", false);
        const std::array<uint8_t, 2> broken{archive[0], archive[1]};
        status(wang_embed_hot_reload(vm, broken.data(), broken.size()), WANG_ERR_COMPILE, "broken archive");
        require(color(vm, state) == 255, "rejected archive lost the old state");
        update(vm, state, "256", false);
        require(color(vm, state) == 256, "old player is not serving");
        status(wang_embed_value_release(vm, state), WANG_OK, "release player state");
        status(wang_embed_value_get_key(vm, state, "color", 5, &ignored),
               WANG_ERR_STALE_HANDLE, "released state must be stale");

        std::cout << "BlackEngine Windows source boundary: RGB24, step=" << step
                  << ", event=" << event << ", geometry=" << count
                  << " floats, bad archive kept old state, handles released\n";
        return 0;
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
