// Included after the unchanged BlackEngine WGL renderer has been emitted
// into the scratch translation unit. Only drives its existing public methods.
void wgl_probe(WangEngine* vm, uint64_t session, const std::vector<float>& geometry) {
    constexpr int extent = 192;
    const HINSTANCE instance = GetModuleHandleW(nullptr);
    constexpr wchar_t name[] = L"WangHiddenBlackEngineReadback";
    WNDCLASSW wc{};
    wc.style = CS_OWNDC;
    wc.lpfnWndProc = DefWindowProcW;
    wc.hInstance = instance;
    wc.lpszClassName = name;
    require(RegisterClassW(&wc) != 0, "register hidden Win32 class");
    const std::unique_ptr<std::remove_pointer_t<HWND>, decltype(&DestroyWindow)> window(
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name, L"", WS_POPUP,
                        0, 0, extent, extent, nullptr, nullptr, instance, nullptr),
        &DestroyWindow);
    require(window && !IsWindowVisible(window.get()), "create a hidden, non-activating Win32 surface");
    {
        BeWGL presenter(window.get(), true);
        require(geometry.size() >= 54 && (geometry.size() - 21) % 33 == 0 &&
                geometry[21] != -16777216.0F, "expected the base scene without a behavior table");
        const auto mesh = presenter.mesh(geometry.data() + 21, (geometry.size() - 21) * sizeof(float));
        // The ordinary player uses the same neutral RGBA texel when no BE3 is
        // bundled. This probe does not open any project assets or cache.
        constexpr BYTE white[] = {255, 255, 255, 255};
        const auto texture = presenter.texture(1, 1, 1, white);
        require(mesh != 0 && texture != 0, "create actual WGL mesh and texture resources");
        require(presenter.bind(mesh, texture, geometry.data()), "bind base geometry to actual WGL shader");
        const int vertices = static_cast<int>((geometry.size() - 21) / 11);
        const auto render = [&](const Frame& poses) {
            std::array<float, 96> constants{};
            std::copy_n(geometry.begin(), 21, constants.begin());
            constants[21] = 1.0F;  // square viewport
            constants[23] = -1.0F; // use Wang-authored albedo
            std::copy(poses.begin(), poses.end(), constants.begin() + 24);
            constants[93] = 1.0F; // fit a square viewport
            std::vector<BYTE> pixels(extent * extent * 4);
            require(presenter.draw(extent, extent, texture, mesh, vertices, constants.data(),
                                   nullptr, pixels.data()), "real WGL draw and BGRA readback");
            require(!IsWindowVisible(window.get()), "surface became visible");
            return pixels;
        };

        const auto spawn = read_frame(vm, session, 0, 0);
        const auto still = render(spawn);
        // The real template maps bit 32 to camera orbit; poses[0].x is the
        // shared shader's world yaw. No host-synthesized pose or triangle.
        const auto pose = read_frame(vm, session, 8, 32);
        require(std::abs(pose[0] - spawn[0]) > 0.01F, "real simulation did not orbit");
        const auto orbit = render(pose);
        const auto reset = render(read_frame(vm, session, 1, 128));
        size_t drawn = 0, changed = 0;
        for (size_t i = 0; i < still.size(); i += 4) {
            if (still[i] != 56 || still[i + 1] != 33 || still[i + 2] != 21) ++drawn;
            if (!std::equal(still.begin() + i, still.begin() + i + 3, orbit.begin() + i)) ++changed;
        }
        require(drawn > 128 && changed > 128 && reset == still,
                "WGL pixels must show geometry, respond to real Wang poses, and reset byte for byte");
        presenter.dropMesh(mesh);
        presenter.dropTexture(texture);
        std::cout << "BlackEngine hidden WGL GPU readback: " << extent << 'x' << extent
                  << ", vertices=" << vertices << ", non-clear=" << drawn
                  << ", orbit-changed=" << changed << ", reset matched BGRA bytes\n";
    }
}
