// Must be appended to (or include) the emitted unit: fn_m* are TU-local.
// No dependency on the Wang CLI, a plugin loader or the build tree.
#if defined(_WIN32)
#define PROBE_EXPORT __declspec(dllexport)
#else
#define PROBE_EXPORT __attribute__((visibility("default")))
#endif
extern "C" PROBE_EXPORT int wang_probe_player() {
    try {
        w_register_interfaces();
        w_register_readonly_fields();
        w_init_globals();
        auto geometry = fn_m0__player_geometry({});
        if (!geometry.arr || geometry.arr->size() != 2 ||
            !geometry.arr->at(0).is_number() || geometry.arr->at(0).number() != 1.25 ||
            geometry.arr->at(1).number() != -0.5) return 11;
        if (fn_m0__player_yaw({WValue::integer(1250)}).number() != 1.25) return 12;
        auto step = [] {
            return fn_m0__player_step({
                WValue::integer(1), WValue::integer(2), WValue::integer(3), WValue::integer(4),
                WValue::integer(5), WValue::integer(6), WValue::integer(7), WValue::integer(8)});
        };
        auto result = step();
        if (result.kind != WValue::Kind::Int || result.i != 212 || step().i != 214) return 13;

        // No corresponding Reflect call appears in the Wang source.
        if (w_meta_kind("Session") != "type" || w_meta_kind("fn:player_step") != "fn") return 14;
        auto fields = w_meta_fields("Session");
        if (!fields.arr || fields.arr->size() != 2 || fields.arr->at(0).s != "speed" ||
            fields.arr->at(1).s != "title" || w_meta_field_type("Session","speed") != "int64") return 15;
        fields.arr->clear();
        if (w_meta_fields("type:Session").arr->size() != 2) return 16;
        if (!w_meta_has("Session","schema") ||
            w_meta_get("Session","schema","value") != "session" ||
            w_meta_get("Session","schema","+001") != "v1" ||
            w_meta_field_get("Session","speed","wire","value") != "speed_index") return 17;
        return 0;
    } catch (...) {
        return 99;
    }
}
#ifdef WANG_PROBE_MAIN
int main() {
    // A second call must reset the player globals in the same process.
    const int first = wang_probe_player();
    return first ? first : wang_probe_player();
}
#endif
