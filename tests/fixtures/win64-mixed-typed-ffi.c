/* Owned interoperability fixture: no native callbacks or pointer access.
 * Build as one x64 MSVC C11 DLL; the export names are part of the fixture. */
#include <stdint.h>

#if !defined(_MSC_VER) || !defined(_M_X64)
#error Win64 MSVC DLL fixture only
#endif

__declspec(dllexport) uint32_t wang_ffi_probe_mix(
    int8_t a, float b, uint16_t c, double d,
    uint64_t e, int32_t f, float g, int16_t h)
{
    uint32_t mask = UINT32_C(0xA5C30000);
    if (a == -101) mask |= UINT32_C(1) << 0;
    if (b == 1.25f) mask |= UINT32_C(1) << 1;
    if (c == UINT16_C(53190)) mask |= UINT32_C(1) << 2;
    if (d == -7.5) mask |= UINT32_C(1) << 3;
    if (e == UINT64_C(4328719365)) mask |= UINT32_C(1) << 4;
    if (f == -777777) mask |= UINT32_C(1) << 5;
    if (g == -3.125f) mask |= UINT32_C(1) << 6;
    if (h == -27129) mask |= UINT32_C(1) << 7;
    return mask;
}

__declspec(dllexport) int8_t wang_ffi_probe_return_i8(void)
{
    return -117;
}

__declspec(dllexport) float wang_ffi_probe_return_f32(void)
{
    return -3.25f;
}
