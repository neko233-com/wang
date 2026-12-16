/* Local acceptance DLL. Build as C11 with the Unicode DLL output name.
 * No foreign product, process entry callback, pointer, or library input. */
#include <stdint.h>

__declspec(dllexport) int32_t wang_ffi_unicode_probe(int32_t input)
{
    return input == INT32_C(37) ? -INT32_C(117) : INT32_C(41);
}
