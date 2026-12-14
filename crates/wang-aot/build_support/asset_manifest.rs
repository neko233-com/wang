use std::{fs, io, path::Path};

const WINDOWS_OBJECTS: [&str; 4] = [
    "runtime-fs-x64-windows.obj",
    "runtime-log-x64-windows.obj",
    "runtime-sync-x64-windows.obj",
    "runtime-types-x64-windows.obj",
];

pub fn discover(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if !matches!(path.extension().and_then(|s| s.to_str()), Some("obj" | "o"))
            || !path.metadata()?.is_file()
        {
            continue;
        }
        let name = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 AOT object filename")
        })?;
        names.push(name.to_owned());
    }
    // The linker uses first-prefix matches. A backup must not displace a
    // standard runtime object simply because it sorts first on this machine.
    names.sort_unstable_by(|a, b| {
        let canonical = |s: &String| WINDOWS_OBJECTS.contains(&s.as_str());
        canonical(b).cmp(&canonical(a)).then_with(|| a.cmp(b))
    });
    Ok(names)
}

pub fn missing_windows_objects(names: &[String]) -> Vec<&'static str> {
    WINDOWS_OBJECTS
        .into_iter()
        .filter(|name| !names.iter().any(|n| n == name))
        .collect()
}

pub fn render(names: &[String]) -> String {
    let mut code = String::from("pub static EMBEDDED_ASSETS: &[(&str, &[u8])] = &[\n");
    for name in names {
        code.push_str(&format!(
            "    ({name:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/assets/\", {name:?}))),\n"
        ));
    }
    code.push_str("];\n");
    code
}
