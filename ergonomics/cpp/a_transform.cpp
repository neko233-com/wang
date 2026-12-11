#define _USE_MATH_DEFINES
#include <array>
#include <cmath>
#include <cstdio>

struct Vec3 { double x, y, z; };
struct Mat4 { std::array<double, 16> m; };

Mat4 identity() {
    Mat4 out{};
    out.m[0] = out.m[5] = out.m[10] = out.m[15] = 1.0;
    return out;
}

Mat4 translate(Vec3 t) {
    Mat4 m = identity();
    m.m[12] = t.x;
    m.m[13] = t.y;
    m.m[14] = t.z;
    return m;
}

Mat4 scale(Vec3 s) {
    Mat4 m = identity();
    m.m[0] = s.x;
    m.m[5] = s.y;
    m.m[10] = s.z;
    return m;
}

Mat4 rot_y(double angle) {
    double c = cos(angle);
    double s = sin(angle);
    Mat4 m = identity();
    m.m[0] = c;
    m.m[2] = s;
    m.m[8] = -s;
    m.m[10] = c;
    return m;
}

Mat4 mul(const Mat4& a, const Mat4& b) {
    Mat4 out{};
    for (int row = 0; row < 4; row++) {
        for (int col = 0; col < 4; col++) {
            double acc = 0.0;
            for (int k = 0; k < 4; k++) {
                acc += a.m[k * 4 + row] * b.m[col * 4 + k];
            }
            out.m[col * 4 + row] = acc;
        }
    }
    return out;
}

Vec3 apply(const Mat4& m, Vec3 p) {
    double x = m.m[0] * p.x + m.m[4] * p.y + m.m[8] * p.z + m.m[12];
    double y = m.m[1] * p.x + m.m[5] * p.y + m.m[9] * p.z + m.m[13];
    double z = m.m[2] * p.x + m.m[6] * p.y + m.m[10] * p.z + m.m[14];
    return {x, y, z};
}

int main() {
    Vec3 point{1.0, 2.0, 3.0};
    Mat4 t = translate({10.0, 0.0, 0.0});
    Mat4 r = rot_y(M_PI / 2.0);
    Mat4 s = scale({2.0, 2.0, 2.0});
    Mat4 world = mul(mul(t, r), s);
    Vec3 out = apply(world, point);
    std::printf("result=%g,%g,%g\n", out.x, out.y, out.z);
    return 0;
}
