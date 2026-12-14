/* Exact elapsed QPC conversion shared by the freestanding clock and its
 * arithmetic fixture. The caller has already proved frequency is in
 * 1..=INT64_MAX; ticks is an unsigned elapsed difference. */
static long long wang_qpc_elapsed_us(unsigned long long ticks, unsigned long long frequency) {
    const unsigned long long unit = 1000000ull;
    const unsigned long long limit = 0x7fffffffffffffffull;
    unsigned long long seconds = ticks / frequency;
    if (seconds > limit / unit) return (long long)limit;
    unsigned long long whole = seconds * unit;
    unsigned long long remainder = ticks % frequency;
    unsigned long long fraction = 0;
    if (remainder <= (~0ull) / unit) {
        fraction = remainder * unit / frequency;
    } else {
        /* Binary multiply and divide without a wide integer. After each
         * digit, scaled = fraction * frequency + residual, residual < frequency.
         * Each double/add is bounded by 2*(frequency-1) < 2^64. */
        unsigned long long residual = 0;
        for (unsigned long long bit = 1ull << 19; bit != 0; bit >>= 1) {
            fraction *= 2;
            residual *= 2;
            if (residual >= frequency) {
                residual -= frequency;
                ++fraction;
            }
            if (unit & bit) {
                residual += remainder;
                if (residual >= frequency) {
                    residual -= frequency;
                    ++fraction;
                }
            }
        }
    }
    return whole > limit - fraction ? (long long)limit : (long long)(whole + fraction);
}
