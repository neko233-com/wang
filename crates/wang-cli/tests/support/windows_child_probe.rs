#![windows_subsystem = "console"]

use std::{
    ffi::c_void,
    io::{Read, Write},
    process::ExitCode,
};

type Handle = *mut c_void;
const STD_INPUT_HANDLE: u32 = (-10_i32) as u32;
const STD_OUTPUT_HANDLE: u32 = (-11_i32) as u32;
const STD_ERROR_HANDLE: u32 = (-12_i32) as u32;
const FILE_TYPE_CHAR: u32 = 2;
const FILE_TYPE_PIPE: u32 = 3;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetConsoleWindow() -> Handle;
    fn GetConsoleProcessList(ids: *mut u32, count: u32) -> u32;
    fn GetStdHandle(which: u32) -> Handle;
    fn GetFileType(handle: Handle) -> u32;
    fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn IsWindowVisible(window: Handle) -> i32;
}

fn check_child() -> Result<(bool, u32), &'static str> {
    let mut ids = [0_u32; 4];
    let window = unsafe { GetConsoleWindow() };
    let count = unsafe { GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) };
    let visible = !window.is_null() && unsafe { IsWindowVisible(window) } != 0;
    if visible {
        return Err("console is visible");
    }
    for (which, file_type) in [
        (STD_INPUT_HANDLE, FILE_TYPE_CHAR),
        (STD_OUTPUT_HANDLE, FILE_TYPE_PIPE),
        (STD_ERROR_HANDLE, FILE_TYPE_PIPE),
    ] {
        let handle = unsafe { GetStdHandle(which) };
        let mut mode = 0;
        if unsafe { GetFileType(handle) } != file_type
            || unsafe { GetConsoleMode(handle, &mut mode) } != 0
        {
            return Err("incorrect standard handle type or console mode");
        }
    }
    let mut input = [0_u8];
    if !matches!(std::io::stdin().read(&mut input), Ok(0)) {
        return Err("stdin was not NUL/EOF");
    }

    let expected = ["", "two words", "quote\"tail", "slash\\", "中文"];
    if !std::env::args_os().skip(1).eq(expected) {
        return Err("argv changed");
    }
    let cwd = std::env::current_dir().map_err(|_| "cannot read child cwd")?;
    if !cwd
        .file_name()
        .is_some_and(|name| name == "child working directory")
    {
        return Err("cwd changed");
    }
    Ok((!window.is_null(), count))
}

fn main() -> ExitCode {
    let (window, count) = match check_child() {
        Ok(observed) => observed,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "probe failed: {problem}");
            return ExitCode::from(70);
        }
    };
    if writeln!(
        std::io::stdout(),
        "console-window={window}; visible=false; console-processes={count}; stdin=nul; stdout=pipe; stderr=pipe\nargv=ok; cwd=ok"
    )
    .is_err()
        || std::io::stderr().write_all(b"probe stderr\n").is_err()
    {
        return ExitCode::from(71);
    }
    ExitCode::from(23)
}
