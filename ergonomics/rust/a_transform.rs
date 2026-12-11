use std::f64::consts::PI;

#[derive(Clone, Copy)]
struct Vec3 {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Clone, Copy)]
struct Mat4 {
    m: [f64; 16],
}

fn identity() -> Mat4 {
    let mut m = Mat4 { m: [0.0; 16] };
    m.m[0] = 1.0;
    m.m[5] = 1.0;
    m.m[10] = 1.0;
    m.m[15] = 1.0;
    m
}

fn translate(t: Vec3) -> Mat4 {
    let mut m = identity();
    m.m[12] = t.x;
    m.m[13] = t.y;
    m.m[14] = t.z;
    m
}

fn scale(s: Vec3) -> Mat4 {
    let mut m = identity();
    m.m[0] = s.x;
    m.m[5] = s.y;
    m.m[10] = s.z;
    m
}

fn rot_y(angle: f64) -> Mat4 {
    let c = angle.cos();
    let s = angle.sin();
    let mut m = identity();
    m.m[0] = c;
    m.m[2] = s;
    m.m[8] = -s;
    m.m[10] = c;
    m
}

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = identity();
    for row in 0..4 {
        for col in 0..4 {
            let mut acc = 0.0;
            for k in 0..4 {
                acc += a.m[k * 4 + row] * b.m[col * 4 + k];
            }
            out.m[col * 4 + row] = acc;
        }
    }
    out
}

fn apply(m: &Mat4, p: Vec3) -> Vec3 {
    let x = m.m[0] * p.x + m.m[4] * p.y + m.m[8] * p.z + m.m[12];
    let y = m.m[1] * p.x + m.m[5] * p.y + m.m[9] * p.z + m.m[13];
    let z = m.m[2] * p.x + m.m[6] * p.y + m.m[10] * p.z + m.m[14];
    Vec3 { x, y, z }
}

fn main() {
    let point = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
    let t = translate(Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    let r = rot_y(PI / 2.0);
    let s = scale(Vec3 { x: 2.0, y: 2.0, z: 2.0 });
    let world = mul(&mul(&t, &r), &s);
    let out = apply(&world, point);
    println!("result={},{},{}", out.x, out.y, out.z);
}
