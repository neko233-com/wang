// Adapter for cc-rs. Zig uses different target names from Clang/Rust.
use std::{env, process::Command};

fn main() {
    let mut cmd = Command::new(env::var_os("WANG_ZIG").expect("WANG_ZIG"));
    let mut args = env::args_os().skip(1);
    if env::current_exe().unwrap().file_stem().unwrap() == "zig-ar" {
        cmd.arg("ar").args(args);
    } else {
        cmd.args(["cc", "-target", &env::var("WANG_ZIG_TARGET").unwrap()]);
        while let Some(arg) = args.next() {
            let flag = arg.to_string_lossy();
            if flag == "-target" || flag == "--target" {
                args.next();
            } else if !flag.starts_with("--target=") && !flag.starts_with("-mmacosx-version-min=") {
                cmd.arg(arg);
            }
        }
    }
    std::process::exit(cmd.status().expect("cannot run zig").code().unwrap_or(1));
}
