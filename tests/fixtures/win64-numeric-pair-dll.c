/* Owned ordinary Win64 C fixture. No I/O, callbacks, or pointer exports. */
#include <stdint.h>

#if !defined(_MSC_VER) || !defined(_M_X64)
#error Win64 MSVC fixture only
#endif

__declspec(dllexport) double wang_pair_int_float(int32_t a, float b)
{
    return a == -42 && b == -3.125f ? -0.0 : 1.0;
}

__declspec(dllexport) float wang_pair_float_uint(double a, uint64_t b)
{
    return a > 1.0 && a < 1.000000000000001
        && b == UINT64_C(0xfedcba9876543210) ? -0.0f : 1.0f;
}

__declspec(dllexport) double wang_pair_float_float(float a, double b)
{
    return a == -3.125f ? b : 0.0;
}

__declspec(dllexport) uint64_t wang_pair_uint_int(uint64_t a, int64_t b)
{
    return b == -INT64_C(0x123456789abc) ? a : UINT64_C(0);
}

static uint32_t observed;

__declspec(dllexport) void wang_pair_record(uint32_t a, double b)
{
    observed = b == -2.5 ? a : UINT32_C(0);
}

__declspec(dllexport) uint32_t wang_pair_observed(void)
{
    return observed;
}
