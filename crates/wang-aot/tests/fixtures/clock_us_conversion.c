#include "../../src/clock_us.h"

int main(void) {
    static const struct {
        unsigned long long ticks;
        unsigned long long freq;
        long long expected;
    } cases[] = {
        {0, 10000000, 0},
        {9, 10000000, 0},
        {10, 10000000, 1},
        {12345678, 10000000, 1234567},
        {2, 3, 666666},
        {23, 3, 7666666},
        {18446744073709ull, 18446744073710ull, 999999},
        {18446744073710ull, 18446744073711ull, 999999},
        {4611686018427387905ull, 9223372036854775807ull, 500000},
        {9223372036854775806ull, 9223372036854775807ull, 999999},
        {18446744073709551615ull, 9223372036854775807ull, 2000000},
        {9223372036854775806ull, 1000000, 9223372036854775806ll},
        {9223372036854775808ull, 1000000, 9223372036854775807ll},
        {18446744073709551615ull, 1, 9223372036854775807ll},
    };
    for (unsigned i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
        if (wang_qpc_elapsed_us(cases[i].ticks, cases[i].freq) != cases[i].expected) {
            return (int)i + 1;
        }
    }
    return 0;
}
