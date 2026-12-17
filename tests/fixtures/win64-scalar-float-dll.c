/* Private ordinary Win64 C fixture. No callbacks or external inputs. */
#if !defined(_MSC_VER) || !defined(_M_X64)
#error Win64 MSVC fixture only
#endif

__declspec(dllexport) float wang_scalar_f32_zero(void)
{
    return -0.0f;
}

__declspec(dllexport) double wang_scalar_f64_zero(void)
{
    return -0.0;
}

__declspec(dllexport) double wang_scalar_widen(float value)
{
    return (double)value;
}

__declspec(dllexport) float wang_scalar_narrow(double value)
{
    /* 1 + 2^-52 reaches this branch. Rounding the input to f32 does not. */
    return value > 1.0 && value < 1.000000000000001 ? -3.25f : 5.25f;
}
