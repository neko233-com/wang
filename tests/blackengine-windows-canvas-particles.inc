// The existing Wang emitter returns seven scalars, not a renderer packet.
std::vector<float> read_canvas_stream(WangEngine* vm, uint64_t emitter) {
    require(call(vm, "project_vfx_draw", {handle_value(emitter)}).kind == WANG_KIND_ARRAY,
            "actual emitter did not return a draw sequence");
    const auto handle = wang_embed_result_handle(vm);
    size_t n = 0;
    status(wang_embed_value_len(vm, handle, &n), WANG_OK, "particle stream length");
    require(n % 7 == 0 && n <= 4096 * 7, "invalid actual particle stream stride or length");
    std::vector<float> stream;
    stream.reserve(n);
    for (size_t i = 0; i < n; ++i) {
        WangValue scalar{};
        status(wang_embed_value_get_index(vm, handle, i, &scalar), WANG_OK, "particle scalar");
        require(scalar.kind == WANG_KIND_FLOAT && std::isfinite(scalar.f) && std::abs(scalar.f) <= 1e10,
                "invalid particle scalar");
        stream.push_back(static_cast<float>(scalar.f));
    }
    status(wang_embed_value_release(vm, handle), WANG_OK, "release draw sequence");
    return stream;
}

std::unique_ptr<BeParticleBatch> canvas_draw(const std::vector<float>& stream, int width, int height, int64_t rgb) {
    auto batch = std::make_unique<BeParticleBatch>();
    batch->canvas = true;
    for (size_t i = 0; i < stream.size(); i += 7) {
        const auto* a = stream.data() + i;
        require(a[0] == 1 && a[3] == 0 && a[4] > 0 && a[5] == static_cast<float>(rgb) &&
                a[6] >= 0 && a[6] <= 1, "production Canvas row contract");
        // Canvas projection and frustum rule from BlackEngine BePlayerParticles.
        const float p[8]{2 * a[1] / width, -2 * a[2] / height, 0, 1,
                         (std::max)(1.f, a[4]) / width, (std::max)(1.f, a[4]) / height, a[5], a[6]};
        if (std::abs(p[0]) > p[3] + p[4] || std::abs(p[1]) > p[3] + p[5]) continue;
        std::copy_n(p, 8, batch->data + batch->count * 8);
        ++batch->count;
    }
    return batch;
}

template<class Render>
void canvas_probe(WangEngine* vm, const SpriteBatch& sprites, int width, int height, Render render) {
    require(number(call(vm, "project_vfx_canvas")) == 1, "actual staged mode is not Canvas");
    require(call(vm, "project_vfx_defaults").kind == WANG_KIND_ARRAY, "missing real emitter defaults");
    const auto defaults = wang_embed_result_handle(vm);
    size_t n = 0;
    status(wang_embed_value_len(vm, defaults, &n), WANG_OK, "emitter defaults length");
    std::array<int64_t, 10> config{};
    require(n == config.size(), "wrong emitter defaults length");
    for (size_t i = 0; i < n; ++i) {
        WangValue scalar{};
        status(wang_embed_value_get_index(vm, defaults, i, &scalar), WANG_OK, "emitter setting");
        config[i] = number(scalar);
    }
    status(wang_embed_value_release(vm, defaults), WANG_OK, "release emitter defaults");
    const auto count = config[3];
    require(config == std::array<int64_t, 10>{1, 1, 233, count, 48, 24, 0, 1000, 0, 0xFFB84D} &&
            count >= 16 && count <= 128, "unexpected bounded production particle settings");
    const auto create = [&]() {
        require(call(vm, "project_vfx_create", {
            integer(config[1]), integer(config[2]), integer(config[3]), integer(config[4]),
            integer(config[5]), integer(config[6]), integer(config[7]), integer(config[8]), integer(config[9])
        }).kind == WANG_KIND_OBJ, "real emitter creation did not return an object");
        return wang_embed_result_handle(vm);
    };
    const auto advance = [&](uint64_t emitter, int ticks) {
        for (int elapsed = 0; elapsed < ticks; elapsed += 8) {
            const auto t = number(call(vm, "project_vfx_advance", {handle_value(emitter), integer(8), integer(0)}));
            require(t >= 8 && t <= 56, "invalid real emitter tick");
        }
        const auto rows = read_canvas_stream(vm, emitter);
        return rows;
    };
    const auto hash = [&](uint64_t emitter) { return number(call(vm, "project_vfx_hash", {handle_value(emitter)})); };
    const auto empty = std::make_unique<BeParticleBatch>();
    const auto background = render(sprites, *empty);
    const auto emitter = create();
    require(read_canvas_stream(vm, emitter).empty(), "new emitter is not empty");

    std::vector<float> first;
    std::vector<BYTE> first_pixels;
    const std::array<int64_t, 3> original_hashes{2065112692, 1725715469, 1977179764}; // t=8/32/56, original Windows test
    std::array<size_t, 3> changes{};
    std::array<int64_t, 3> hashes{};
    for (size_t i = 0; i < changes.size(); ++i) {
        auto rows = advance(emitter, i == 0 ? 8 : 24);
        const auto expected = i == 0 ? count : count * 2;
        require(rows.size() == static_cast<size_t>(expected) * 7, "missing burst, overlap or expiration");
        hashes[i] = hash(emitter);
        if (count == 48) require(hashes[i] == original_hashes[i], "production emitter hash changed");
        const auto fx = canvas_draw(rows, width, height, config[9]);
        const auto pixels = render(sprites, *fx);
        require(pixels.size() == background.size(), "particle readback size changed");
        constexpr int tint[3]{0x4D, 0xB8, 0xFF}; // BGRA
        int peak = 0;
        for (size_t p = 0; p < pixels.size(); p += 4) {
            int delta = 0;
            for (size_t c = 0; c < 3; ++c) {
                const int from = background[p + c], to = pixels[p + c];
                require(to >= (std::min)(from, tint[c]) - 2 && to <= (std::max)(from, tint[c]) + 2,
                        "pixel outside production particle color envelope");
                delta = (std::max)(delta, std::abs(from - to));
            }
            if (delta <= 4) continue;
            ++changes[i];
            peak = (std::max)(peak, delta);
            if (i == 0) {
                const auto x = static_cast<int>(p / 4) % width;
                const auto y = height - 1 - static_cast<int>(p / 4) / width;
                require(std::abs(x - width / 2) <= 63 && y >= height / 2 - 214 && y <= height / 2 - 116,
                        "first Canvas burst escaped stock readback region");
            }
        }
        require(changes[i] >= 24 && peak >= 32, "particle pass did not render a visible localized burst");
        if (i == 0) {
            first = std::move(rows);
            first_pixels = pixels;
        }
    }
    status(wang_embed_value_release(vm, emitter), WANG_OK, "release first emitter");
    const auto replay = create();
    const auto replay_rows = advance(replay, 8);
    require(replay_rows == first && hash(replay) == hashes[0] &&
            render(sprites, *canvas_draw(replay_rows, width, height, config[9])) == first_pixels,
            "real Canvas emitter or rendered burst was not reproducible");
    status(wang_embed_value_release(vm, replay), WANG_OK, "release replay emitter");
    require(render(sprites, *empty) == background, "the particle pass changed subsequent base imagery");
    std::cout << "BlackEngine real Canvas particles: tick=8/32/56, active=" << count << '/'
              << count * 2 << '/' << count * 2 << ", hashes=" << hashes[0] << '/' << hashes[1]
              << '/' << hashes[2] << ", changed-pixels=" << changes[0] << '/' << changes[1]
              << '/' << changes[2] << ", deterministic replay, clean overlay removal\n";
}
