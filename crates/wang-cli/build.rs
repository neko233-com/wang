fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // MSVC defaults to a 1 MiB main stack. Debug interpreter frames overflow
    // that while parsing the Wang parser itself. Reserve VA, not committed RAM.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && std::env::var("CARGO_CFG_TARGET_POINTER_WIDTH").as_deref() == Ok("64")
    {
        println!("cargo:rustc-link-arg-bin=wang=/STACK:67108864");
    }
}
