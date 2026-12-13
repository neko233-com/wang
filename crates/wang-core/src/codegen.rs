use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ast::{AnnoArg, Annotation, AssignOp, BinOp, Block, Expr, ExprKind, Stmt, StrSeg, UnOp};
use crate::checker::{CheckedProject, Res};
use crate::driver::Build;
use crate::types::Type;

const RUNTIME: &str = include_str!("wang2cpp_runtime.hpp");
const FS_RUNTIME: &str = include_str!("wang2cpp_fs.hpp");
const OS_RUNTIME: &str = include_str!("wang2cpp_os.hpp");

// Use the same dispatch table for call emission and runtime inclusion.
const SYS_BRIDGES: [(&str, &str, &str); 2] = [
    ("Sys.Fs", "w_fs_builtin", FS_RUNTIME),
    ("Sys.Os", "w_os_builtin", OS_RUNTIME),
];

/// Packaging profile for a native build.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BuildMode {
    /// Backend service: optimized, no console-specific assumptions.
    Server,
    /// Desktop app: optimized, same entry point, app metadata define for
    /// future native UI integration.
    App,
}

impl BuildMode {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "server" => Ok(Self::Server),
            "app" => Ok(Self::App),
            other => Err(format!(
                "unknown build mode `{}` (use server, app or use `build-lib` for lib)",
                other
            )),
        }
    }

    fn define(self) -> &'static str {
        match self {
            Self::Server => "WANG_MODE_SERVER",
            Self::App => "WANG_MODE_APP",
        }
    }
}

pub fn build_native(build: &Build, out: Option<&Path>, emit_cpp: bool) -> Result<(), String> {
    build_native_mode(build, out, emit_cpp, BuildMode::Server)
}

pub fn build_native_mode(
    build: &Build,
    out: Option<&Path>,
    emit_cpp: bool,
    mode: BuildMode,
) -> Result<(), String> {
    build_native_mode_with_plugins(build, out, emit_cpp, mode, true)
}

pub fn build_native_mode_with_plugins(
    build: &Build,
    out: Option<&Path>,
    emit_cpp: bool,
    mode: BuildMode,
    plugins: bool,
) -> Result<(), String> {
    let cpp = generate_with_plugins(&build.program, plugins)?;
    let dir = out
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| build.root.join("build"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    let stem = sanitize_file(&build.name);
    let cpp_path = dir.join(format!("{}.cpp", stem));
    std::fs::write(&cpp_path, cpp)
        .map_err(|e| format!("cannot write {}: {}", cpp_path.display(), e))?;
    println!("wang2cpp: generated {}", cpp_path.display());
    if emit_cpp {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let exe_path = dir.join(format!("{}.exe", stem));
        let vcvars = find_vcvars().ok_or_else(|| {
            "cannot find Visual Studio vcvars64.bat; install MSVC Build Tools or use --emit-cpp"
                .to_string()
        })?;
        let bat_path = dir.join(format!("{}.build.bat", stem));
        let bat = format!(
            "@echo off\r\ncall \"{}\" >nul\r\ncl /nologo /std:c++17 /EHsc /O2 /DNDEBUG /D{} /utf-8 \"{}\" /Fe:\"{}\" /Fo:\"{}.obj\" /link /OPT:REF /OPT:ICF\r\n",
            plain_path(&vcvars),
            mode.define(),
            plain_path(&cpp_path),
            plain_path(&exe_path),
            stem
        );
        std::fs::write(&bat_path, bat)
            .map_err(|e| format!("cannot write {}: {}", bat_path.display(), e))?;
        let output = Command::new("cmd")
            .arg("/C")
            .arg(plain_path(&bat_path))
            .output()
            .map_err(|e| format!("cannot run MSVC: {}", e))?;
        if !output.status.success() {
            return Err(format!(
                "C++ compilation failed:\n{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        println!("wang2cpp: built {}", exe_path.display());
        if plugins {
            copy_host_runtime(&dir);
        }
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let exe_path = dir.join(stem);
        let compiler = std::env::var("CXX").unwrap_or_else(|_| "c++".to_string());
        let mut command = Command::new(&compiler);
        command
            .arg("-std=c++17")
            .arg("-O2")
            .arg("-DNDEBUG")
            .arg(format!("-D{}", mode.define()))
            .arg("-pthread")
            .arg("-s")
            .arg(&cpp_path)
            .arg("-o")
            .arg(&exe_path);
        if cfg!(target_os = "linux") && plugins {
            command.arg("-ldl");
        }
        let output = command
            .output()
            .map_err(|e| format!("cannot run {}: {}", compiler, e))?;
        if !output.status.success() {
            return Err(format!(
                "C++ compilation failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        println!("wang2cpp: built {}", exe_path.display());
        if plugins {
            copy_host_runtime(&dir);
        }
        Ok(())
    }
}

/// Copy the optional plugin host next to the AOT binary. The AOT executable
/// still runs standalone when `WANG_PLUGIN` is unset; a `.wanglib` can then be
/// installed/replaced without recompiling the native binary.
fn copy_host_runtime(dir: &Path) {
    let file = if cfg!(target_os = "windows") {
        "wang_host.dll"
    } else if cfg!(target_os = "macos") {
        "libwang_host.dylib"
    } else {
        "libwang_host.so"
    };
    let source = std::env::var("WANG_HOST_RUNTIME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|parent| parent.join(file)))
        });
    if let Some(source) = source.filter(|path| path.is_file()) {
        let target = dir.join(file);
        if source != target {
            if let Err(error) = std::fs::copy(&source, &target) {
                eprintln!(
                    "wang2cpp: warning: cannot copy plugin host {}: {}",
                    source.display(),
                    error
                );
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn plain_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', r"\");
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

#[test]
fn msvc_paths_normalize_separators_and_preserve_unc() {
    assert_eq!(plain_path(Path::new("build/app")), r"build\app");
    assert_eq!(plain_path(Path::new(r"\\?\UNC\host\share")), r"\\host\share");
    assert_eq!(plain_path(Path::new(r"\\?\C:\space here")), r"C:\space here");
}

#[cfg(not(target_arch = "wasm32"))]
fn find_vcvars() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for root in [
        std::env::var("ProgramFiles").ok(),
        std::env::var("ProgramFiles(x86)").ok(),
    ]
    .into_iter()
    .flatten()
    {
        for edition in ["Community", "Professional", "Enterprise", "BuildTools"] {
            for year in ["2022", "2019"] {
                candidates.push(
                    PathBuf::from(&root)
                        .join("Microsoft Visual Studio")
                        .join(year)
                        .join(edition)
                        .join("VC/Auxiliary/Build/vcvars64.bat"),
                );
            }
        }
        candidates.push(
            PathBuf::from(&root)
                .join("Microsoft Visual Studio")
                .join("18")
                .join("BuildTools")
                .join("VC/Auxiliary/Build/vcvars64.bat"),
        );
    }
    for path in candidates {
        if path.is_file() {
            return Some(path);
        }
    }
    let vswhere = PathBuf::from(std::env::var("ProgramFiles(x86)").ok()?)
        .join("Microsoft Visual Studio/Installer/vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let output = Command::new(vswhere)
        .args(["-latest", "-property", "installationPath"])
        .output()
        .ok()?;
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if root.is_empty() {
        return None;
    }
    let path = PathBuf::from(root).join("VC/Auxiliary/Build/vcvars64.bat");
    path.is_file().then_some(path)
}

fn sanitize_file(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out.push_str("wang-app");
    }
    out
}

fn sanitize(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
        if i == 0 && c.is_ascii_digit() {
            out.insert(0, '_');
        }
    }
    if out.is_empty() {
        out.push('_');
    }
    out
}

fn local(name: &str) -> String {
    format!("v_{}", sanitize(name))
}

fn global_name(key: &str) -> String {
    format!("g_{}", sanitize(key))
}

fn fn_name(key: &str) -> String {
    format!("fn_{}", sanitize(key))
}

fn interface_helper(interface_key: &str, method: &str) -> String {
    format!("iface_{}_{}", sanitize(interface_key), sanitize(method))
}

/// C++ expression for a field's zero value, used by generated `w_meta_new`.
fn cpp_zero_value(ty: &Type) -> &'static str {
    match ty {
        Type::Bool => "WValue::boolean(false)",
        Type::Int(_) | Type::UInt(_) | Type::LitInt(_) | Type::Enum(_) => "WValue::integer(0)",
        Type::Float(_) | Type::LitFloat(_) => "WValue::floating(0.0)",
        Type::Str => "WValue::str(\"\")",
        Type::Json => "w_json_root(WValue::nil())",
        Type::Array(_)
        | Type::List(_)
        | Type::Map(_, _)
        | Type::Set(_)
        | Type::Queue(_)
        | Type::ReadOnlyList(_)
        | Type::ReadOnlyMap(_, _)
        | Type::ReadOnlySet(_) => "WValue::array()",
        _ => "WValue::nil()",
    }
}

fn cpp_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Gen<'a> {
    program: &'a CheckedProject,
    out: String,
    plugins: bool,
}

pub fn generate(program: &CheckedProject) -> Result<String, String> {
    generate_with_plugins(program, true)
}

pub fn generate_with_plugins(program: &CheckedProject, plugins: bool) -> Result<String, String> {
    let mut gen = Gen {
        program,
        out: String::new(),
        plugins,
    };
    gen.emit()?;
    Ok(gen.out)
}

impl<'a> Gen<'a> {
    fn emit(&mut self) -> Result<(), String> {
        self.out.push_str(RUNTIME);
        for (prefix, _, bridge) in SYS_BRIDGES {
            if self.program.resolutions.iter().any(|res| {
                matches!(res, Res::Builtin { name } if name.starts_with(prefix))
            }) {
                self.out.push('\n');
                self.out.push_str(bridge);
            }
        }
        self.out.push_str("\nusing namespace wang;\n\n");
        self.metadata()?;

        let mut fns: Vec<_> = self.program.functions.values().collect();
        fns.sort_by(|a, b| a.key.cmp(&b.key));
        for f in &fns {
            let _ = writeln!(
                self.out,
                "static WValue {}(WArgs a);",
                fn_name(&f.key)
            );
        }
        self.out.push('\n');
        self.emit_interface_dispatch()?;

        let mut globals: Vec<_> = self.program.globals.values().collect();
        globals.sort_by(|a, b| a.key.cmp(&b.key));
        for g in &globals {
            // Each coroutine runs in its own OS thread with an isolated VM in
            // the interpreter, so generated globals are per-thread too.
            let _ = writeln!(
                self.out,
                "thread_local static WValue {};",
                global_name(&g.key)
            );
        }
        self.out.push('\n');

        let _ = writeln!(self.out, "static void w_init_globals() {{");
        let mut init_order: Vec<_> = globals.clone();
        init_order.sort_by(|a, b| {
            b.module
                .cmp(&a.module)
                .then_with(|| a.span.start.cmp(&b.span.start))
        });
        for g in init_order {
            let value = if let Some(init) = &g.init {
                self.expr(init)?
            } else {
                format!("w_default({})", cpp_string(&g.ty.to_string()))
            };
            let _ = writeln!(self.out, "    {} = {};", global_name(&g.key), value);
        }
        let _ = writeln!(self.out, "}}\n");

        for f in fns {
            self.function(f)?;
        }
        self.main_wrapper()?;
        Ok(())
    }

    fn metadata(&mut self) -> Result<(), String> {
        self.out.push_str("namespace wang {\n");
        self.out
            .push_str("std::string w_meta_kind(const std::string& t) {\n");
        for ty in &self.program.reflection.types {
            let _ = writeln!(
                self.out,
                "    if (t == {}) return \"type\";",
                cpp_string(&ty.name)
            );
        }
        for f in &self.program.reflection.functions {
            let kind = if f.kind == "method" { "method" } else { "fn" };
            let _ = writeln!(
                self.out,
                "    if (t == {}) return \"{}\";",
                cpp_string(&f.name),
                kind
            );
        }
        for g in &self.program.reflection.globals {
            let _ = writeln!(
                self.out,
                "    if (t == {}) return \"global\";",
                cpp_string(&g.name)
            );
        }
        self.out.push_str("    return \"\";\n}\n\n");

        self.out
            .push_str("WValue w_meta_fields(const std::string& t) {\n");
        for ty in &self.program.reflection.types {
            let fields: Vec<String> = ty
                .fields
                .iter()
                .map(|f| format!("WValue::str({})", cpp_string(&f.name)))
                .collect();
            let _ = writeln!(
                self.out,
                "    if (t == {}) return w_array({{{}}});",
                cpp_string(&ty.name),
                fields.join(", ")
            );
        }
        self.out.push_str("    return w_array({});\n}\n\n");

        // reflect.new: zero-initialised instance per class. Field defaults are
        // resolved here so the runtime needs no type table of its own.
        self.out
            .push_str("WValue w_meta_new(const std::string& t) {\n");
        for ty in &self.program.reflection.types {
            let _ = writeln!(
                self.out,
                "    if (t == {}) {{ WValue o = w_object({});",
                cpp_string(&ty.name),
                cpp_string(&ty.name)
            );
            for field in &ty.fields {
                let _ = writeln!(
                    self.out,
                    "        w_field_set(o, {}, {});",
                    cpp_string(&field.name),
                    cpp_zero_value(&field.ty)
                );
            }
            self.out.push_str("        return o; }\n");
        }
        self.out.push_str("    return WValue::nil();\n}\n\n");

        self.out
            .push_str("WValue w_meta_annotations(const std::string& t) {\n");
        for ty in &self.program.reflection.types {
            let _ = writeln!(
                self.out,
                "    if (t == {}) return w_array({{{}}});",
                cpp_string(&ty.name),
                anno_array(&ty.annotations)
            );
        }
        for f in &self.program.reflection.functions {
            let _ = writeln!(
                self.out,
                "    if (t == {}) return w_array({{{}}});",
                cpp_string(&f.name),
                anno_array(&f.annotations)
            );
        }
        for g in &self.program.reflection.globals {
            let _ = writeln!(
                self.out,
                "    if (t == {}) return w_array({{{}}});",
                cpp_string(&g.name),
                anno_array(&g.annotations)
            );
        }
        self.out.push_str("    return w_array({});\n}\n\n");

        self.out
            .push_str("bool w_meta_has(const std::string& t, const std::string& a) {\n");
        for (target, annotations) in self.all_annotations() {
            for anno in annotations {
                let _ = writeln!(
                    self.out,
                    "    if (t == {} && a == {}) return true;",
                    cpp_string(&target),
                    cpp_string(&anno.name)
                );
            }
        }
        self.out.push_str("    return false;\n}\n\n");

        self.out.push_str(
            "std::string w_meta_get(const std::string& t, const std::string& a, const std::string& k) {\n",
        );
        for (target, annotations) in self.all_annotations() {
            for anno in annotations {
                let _ = writeln!(
                    self.out,
                    "    if (t == {} && a == {}) {{",
                    cpp_string(&target),
                    cpp_string(&anno.name)
                );
                for (key, value) in anno_values(&anno) {
                    let _ = writeln!(
                        self.out,
                        "        if (k == {}) return {};",
                        cpp_string(&key),
                        cpp_string(&value)
                    );
                }
                self.out.push_str("    }\n");
            }
        }
        self.out.push_str("    return \"\";\n}\n\n");

        self.out.push_str(
            "std::string w_meta_field_type(const std::string& t, const std::string& f) {\n",
        );
        for ty in &self.program.reflection.types {
            for field in &ty.fields {
                let _ = writeln!(
                    self.out,
                    "    if (t == {} && f == {}) return {};",
                    cpp_string(&ty.name),
                    cpp_string(&field.name),
                    cpp_string(&field.ty.to_string())
                );
            }
        }
        self.out.push_str("    return \"\";\n}\n\n");

        self.out.push_str(
            "WValue w_meta_field_annotations(const std::string& t, const std::string& f) {\n",
        );
        for ty in &self.program.reflection.types {
            for field in &ty.fields {
                let _ = writeln!(
                    self.out,
                    "    if (t == {} && f == {}) return w_array({{{}}});",
                    cpp_string(&ty.name),
                    cpp_string(&field.name),
                    anno_array(&field.annotations)
                );
            }
        }
        self.out.push_str("    return w_array({});\n}\n\n");

        self.out.push_str(
            "std::string w_meta_field_get(const std::string& t, const std::string& f, const std::string& a, const std::string& k) {\n",
        );
        for ty in &self.program.reflection.types {
            for field in &ty.fields {
                for anno in &field.annotations {
                    let _ = writeln!(
                        self.out,
                        "    if (t == {} && f == {} && a == {}) {{",
                        cpp_string(&ty.name),
                        cpp_string(&field.name),
                        cpp_string(&anno.name)
                    );
                    for (key, value) in anno_values(anno) {
                        let _ = writeln!(
                            self.out,
                            "        if (k == {}) return {};",
                            cpp_string(&key),
                            cpp_string(&value)
                        );
                    }
                    self.out.push_str("    }\n");
                }
            }
        }
        self.out.push_str("    return \"\";\n}\n\n");

        self.out.push_str("void w_register_interfaces() {\n");
        for (key, interface) in &self.program.interfaces {
            let classes = self
                .program
                .structs
                .values()
                .filter(|def| def.implements.iter().any(|i| i == key))
                .map(|def| cpp_string(&def.name))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                self.out,
                "    w_iface_table()[{}] = {{{}}};",
                cpp_string(&interface.name),
                classes
            );
        }
        self.out.push_str("}\n\n");

        self.out.push_str("void w_register_readonly_fields() {\n");
        let mut classes: Vec<_> = self.program.structs.values().collect();
        classes.sort_by(|a, b| a.name.cmp(&b.name));
        for class in classes {
            for field in &class.readonly_fields {
                let _ = writeln!(
                    self.out,
                    "    w_readonly_table()[{}][{}] = true;",
                    cpp_string(&class.name),
                    cpp_string(field)
                );
            }
        }
        self.out.push_str("}\n\n");
        self.out.push_str("}  // namespace wang\n\n");
        Ok(())
    }

    fn all_annotations(&self) -> Vec<(String, Vec<crate::ast::Annotation>)> {
        let mut out = Vec::new();
        for ty in &self.program.reflection.types {
            out.push((ty.name.clone(), ty.annotations.clone()));
        }
        for f in &self.program.reflection.functions {
            out.push((f.name.clone(), f.annotations.clone()));
        }
        for g in &self.program.reflection.globals {
            out.push((g.name.clone(), g.annotations.clone()));
        }
        out
    }

    fn function(&mut self, f: &crate::checker::FnDef) -> Result<(), String> {
        let Some(body) = &f.body else {
            let _ = writeln!(
                self.out,
                "static WValue {}(WArgs) {{ throw std::runtime_error(\"extern function `{}` is not supported by wang2cpp\"); }}",
                fn_name(&f.key),
                f.name
            );
            return Ok(());
        };
        let is_method = f
            .key
            .rsplit_once("::")
            .map(|(p, _)| p.contains("::"))
            .unwrap_or(false);
        let _ = writeln!(
            self.out,
            "\nstatic WValue {}(WArgs a) {{",
            fn_name(&f.key)
        );
        let mut arg_offset = 0;
        if is_method {
            self.out
                .push_str("    WValue v_self = a.empty() ? WValue::nil() : a[0];\n");
            arg_offset = 1;
        }
        for (i, (name, _)) in f.params.iter().enumerate() {
            let _ = writeln!(
                self.out,
                "    WValue {} = a.size() > {} ? a[{}] : WValue::nil();",
                local(name),
                i + arg_offset,
                i + arg_offset
            );
        }
        self.block(body, 1)?;
        self.out.push_str("    return WValue::nil();\n}\n");
        Ok(())
    }

    fn main_wrapper(&mut self) -> Result<(), String> {
        let main = self
            .program
            .main_key()
            .ok_or_else(|| "no `fn main()` in the entry module".to_string())?;
        let f = self
            .program
            .functions
            .get(&main)
            .ok_or_else(|| "internal error: main is missing".to_string())?;
        let args = if f.params.len() == 1 {
            "{w_args_array()}"
        } else {
            "{}"
        };
        if self.plugins {
            self.out.push_str(
                r#"
#include <cstdlib>
#ifdef _WIN32
#include <windows.h>
#else
#include <dlfcn.h>
#endif

static int wang_plugin_bootstrap() {
    const char* plugin = std::getenv("WANG_PLUGIN");
    if (plugin == nullptr || *plugin == '\0') {
        return -1;
    }
    const bool once = std::getenv("WANG_PLUGIN_ONCE") != nullptr;
#ifdef _WIN32
    HMODULE handle = LoadLibraryA("wang_host.dll");
    if (handle == nullptr) {
        std::cerr << "wang: cannot load wang_host.dll next to the AOT binary\n";
        return 127;
    }
    using VersionFn = unsigned int (*)();
    using RunFn = int (*)(const char*);
    auto version = reinterpret_cast<VersionFn>(GetProcAddress(handle, "wang_host_abi_version"));
    if (version == nullptr || version() != 1) {
        std::cerr << "wang: wang_host.dll ABI mismatch\n";
        return 127;
    }
    auto run = reinterpret_cast<RunFn>(GetProcAddress(
        handle, once ? "wang_host_run" : "wang_host_run_watch"));
    if (run == nullptr) {
        std::cerr << "wang: wang_host.dll has no plugin entry point\n";
        return 127;
    }
    return run(plugin);
#else
#ifdef __APPLE__
    const char* library = "libwang_host.dylib";
#else
    const char* library = "libwang_host.so";
#endif
    void* handle = dlopen(library, RTLD_NOW | RTLD_LOCAL);
    if (handle == nullptr) {
        std::cerr << "wang: cannot load " << library << " next to the AOT binary\n";
        return 127;
    }
    using VersionFn = unsigned int (*)();
    using RunFn = int (*)(const char*);
    auto version = reinterpret_cast<VersionFn>(dlsym(handle, "wang_host_abi_version"));
    if (version == nullptr || version() != 1) {
        std::cerr << "wang: " << library << " ABI mismatch\n";
        return 127;
    }
    auto run = reinterpret_cast<RunFn>(dlsym(
        handle, once ? "wang_host_run" : "wang_host_run_watch"));
    if (run == nullptr) {
        std::cerr << "wang: " << library << " has no plugin entry point\n";
        return 127;
    }
    return run(plugin);
#endif
}

"#,
            );
        }
        self.out.push_str("\n#ifdef _MSC_VER\nint wmain(int argc, wchar_t** argv) {\n#else\nint main(int argc, char** argv) {\n#endif\n");
        self.out.push_str("    w_register_interfaces();\n");
        self.out.push_str("    w_register_readonly_fields();\n");
        if self.plugins {
            self.out
                .push_str("    int plugin = wang_plugin_bootstrap();\n");
            self.out.push_str("    if (plugin >= 0) return plugin;\n");
        }
        self.out.push_str("    try {\n");
        self.out.push_str("        w_set_args(argc, argv);\n");
        self.out.push_str("        w_init_globals();\n");
        let _ = writeln!(
            self.out,
            "        WValue result = {}({});",
            fn_name(&main),
            args
        );
        self.out.push_str("        w_join_all();\n");
        self.out.push_str(
            "        return result.kind == WValue::Kind::Int ? static_cast<int>(result.i) : 0;\n",
        );
        self.out
            .push_str("    } catch (const std::exception& e) {\n");
        self.out.push_str("        w_join_all();\n");
        self.out
            .push_str("        std::cerr << \"wang: runtime error: \" << e.what() << \"\\n\";\n");
        self.out.push_str("        return 1;\n");
        self.out.push_str("    }\n");
        self.out.push_str("}\n");
        Ok(())
    }

    fn emit_interface_dispatch(&mut self) -> Result<(), String> {
        let mut interfaces: Vec<_> = self.program.interfaces.values().collect();
        interfaces.sort_by(|a, b| a.key.cmp(&b.key));
        for interface in interfaces {
            for method in &interface.methods {
                let helper = interface_helper(&interface.key, &method.name);
                let _ = writeln!(
                    self.out,
                    "static WValue {}(const WValue& recv, std::vector<WValue> args) {{",
                    helper
                );
                let mut classes: Vec<_> = self.program.structs.values().collect();
                classes.sort_by(|a, b| a.key.cmp(&b.key));
                for class in classes {
                    if !class.implements.contains(&interface.key) {
                        continue;
                    }
                    let method_key = format!("{}::{}", class.key, method.name);
                    if !self.program.functions.contains_key(&method_key) {
                        continue;
                    }
                    let _ = writeln!(
                        self.out,
                        "    if (recv.cls == {}) {{",
                        cpp_string(&class.name)
                    );
                    self.out
                        .push_str("        std::vector<WValue> all; all.push_back(recv);\n");
                    self.out
                        .push_str("        for (auto& value : args) all.push_back(value);\n");
                    let _ = writeln!(self.out, "        return {}(all);", fn_name(&method_key));
                    self.out.push_str("    }\n");
                }
                let _ = writeln!(
                    self.out,
                    "    throw std::runtime_error(\"class `\" + recv.cls + \"` does not implement interface method `{}`\");",
                    method.name
                );
                self.out.push_str("}\n");
            }
        }
        Ok(())
    }

    fn block(&mut self, block: &Block, indent: usize) -> Result<(), String> {
        for stmt in &block.stmts {
            self.stmt(stmt, indent)?;
        }
        Ok(())
    }

    fn stmt(&mut self, stmt: &Stmt, indent: usize) -> Result<(), String> {
        let pad = "    ".repeat(indent);
        match stmt {
            Stmt::Let { name, init, .. } => {
                let value = self.expr(init)?;
                let _ = writeln!(self.out, "{}WValue {} = {};", pad, local(name), value);
            }
            Stmt::Assign {
                target, op, value, ..
            } => {
                let rhs = self.expr(value)?;
                match &target.kind {
                    ExprKind::Ident(name) => {
                        let slot = match self.program.resolutions.get(target.id as usize) {
                            Some(Res::Global { module, name }) => {
                                global_name(&format!("m{}::{}", module, name))
                            }
                            _ => local(name),
                        };
                        if *op == AssignOp::Set {
                            let _ = writeln!(self.out, "{}{} = {};", pad, slot, rhs);
                        } else {
                            let _ = writeln!(
                                self.out,
                                "{}{} = w_bin('{}', {}, {});",
                                pad,
                                slot,
                                assign_char(*op),
                                slot,
                                rhs
                            );
                        }
                    }
                    ExprKind::Field { base, name } => {
                        let object = self.expr(base)?;
                        if *op == AssignOp::Set {
                            let _ = writeln!(
                                self.out,
                                "{pad}{{ WValue wang_rhs = {rhs}; w_field_set_checked({object}, {}, wang_rhs); }}",
                                cpp_string(name)
                            );
                        } else {
                            let _ = writeln!(
                                self.out,
                                "{}w_field_set_checked({}, {}, w_bin('{}', w_field({}, {}), {}));",
                                pad,
                                object,
                                cpp_string(name),
                                assign_char(*op),
                                object,
                                cpp_string(name),
                                rhs
                            );
                        }
                    }
                    ExprKind::Index { base, index } => {
                        let object = self.expr(base)?;
                        let at = self.expr(index)?;
                        if *op == AssignOp::Set {
                            let _ = writeln!(
                                self.out,
                                "{pad}{{ WValue wang_rhs = {rhs}; WValue wang_base = {object}; w_index_set(wang_base, {at}, wang_rhs); }}"
                            );
                        } else {
                            let _ = writeln!(
                                self.out,
                                "{}w_index_set({}, {}, w_bin('{}', w_index({}, {}), {}));",
                                pad,
                                object,
                                at,
                                assign_char(*op),
                                object,
                                at,
                                rhs
                            );
                        }
                    }
                    _ => return Err("invalid assignment target".to_string()),
                }
            }
            Stmt::Expr(expr) => {
                let value = self.expr(expr)?;
                let _ = writeln!(self.out, "{}(void)({});", pad, value);
            }
            Stmt::Spawn { call, .. } => {
                let ExprKind::Call { callee, args } = &call.kind else {
                    return Err("`wang func` expects a call".to_string());
                };
                let call_code = self.call(call.id, callee, args)?;
                let _ = writeln!(
                    self.out,
                    "{}w_spawn([=]() {{ w_init_globals(); (void)({}); }});",
                    pad, call_code
                );
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let cond = self.expr(cond)?;
                let _ = writeln!(self.out, "{}if (w_truth({})) {{", pad, cond);
                self.block(then_block, indent + 1)?;
                if let Some(else_block) = else_block {
                    let _ = writeln!(self.out, "{}}} else {{", pad);
                    self.block(else_block, indent + 1)?;
                }
                let _ = writeln!(self.out, "{}}}", pad);
            }
            Stmt::While { cond, body, .. } => {
                let cond = self.expr(cond)?;
                let _ = writeln!(self.out, "{}while (w_truth({})) {{", pad, cond);
                let _ = writeln!(self.out, "{}    w_cancel_check();", pad);
                self.block(body, indent + 1)?;
                let _ = writeln!(self.out, "{}}}", pad);
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let start = self.expr(start)?;
                let end = self.expr(end)?;
                let index = format!("__i_{}", sanitize(var));
                let _ = writeln!(
                    self.out,
                    "{}for (long long {} = w_as_int({}); {} < w_as_int({}); ++{}) {{",
                    pad, index, start, index, end, index
                );
                let _ = writeln!(
                    self.out,
                    "{}    WValue {} = WValue::integer({});",
                    pad,
                    local(var),
                    index
                );
                let _ = writeln!(self.out, "{}    w_cancel_check();", pad);
                self.block(body, indent + 1)?;
                let _ = writeln!(self.out, "{}}}", pad);
            }
            Stmt::Break(_) => {
                let _ = writeln!(self.out, "{}break;", pad);
            }
            Stmt::Continue(_) => {
                let _ = writeln!(self.out, "{}continue;", pad);
            }
            Stmt::Return { value, .. } => match value {
                Some(expr) => {
                    let value = self.expr(expr)?;
                    let _ = writeln!(self.out, "{}return {};", pad, value);
                }
                None => {
                    let _ = writeln!(self.out, "{}return WValue::nil();", pad);
                }
            },
            Stmt::Block(block) => {
                let _ = writeln!(self.out, "{}{{", pad);
                self.block(block, indent + 1)?;
                let _ = writeln!(self.out, "{}}}", pad);
            }
        }
        Ok(())
    }

    /// Lower `list.where(pred)` and friends without first-class function
    /// values in AOT. The predicate must be a named module function.
    fn linq_call(
        &mut self,
        name: &str,
        base: &Expr,
        args: &[Expr],
    ) -> Result<Option<String>, String> {
        if args.is_empty() {
            return Ok(None);
        }
        let predicate = self.fn_ref_key(&args[0])?;
        let recv = self.expr(base)?;
        let pred = fn_name(&predicate);
        let call = format!("{}({{wang_linq_item}})", pred);
        let out = match name {
            "Where" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; WValue wang_linq_out = WValue::array(); \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ if (w_truth({call})) wang_linq_out.arr->push_back(wang_linq_item); }} \
                 return wang_linq_out; }})()"
            ),
            "Map" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; WValue wang_linq_out = WValue::array(); \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ wang_linq_out.arr->push_back({call}); }} \
                 return wang_linq_out; }})()"
            ),
            "Any" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ if (w_truth({call})) return WValue::boolean(true); }} \
                 return WValue::boolean(false); }})()"
            ),
            "All" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ if (!w_truth({call})) return WValue::boolean(false); }} \
                 return WValue::boolean(true); }})()"
            ),
            "Count" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; long long wang_linq_n = 0; \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ if (w_truth({call})) ++wang_linq_n; }} \
                 return WValue::integer(wang_linq_n); }})()"
            ),
            "First" => format!(
                "([&]() {{ WValue wang_linq_src = {recv}; \
                 for (const auto& wang_linq_item : *wang_linq_src.arr) {{ if (w_truth({call})) return wang_linq_item; }} \
                 throw std::runtime_error(\"first found no matching element\"); }})()"
            ),
            _ => return Ok(None),
        };
        Ok(Some(out))
    }

    fn fn_ref_key(&self, arg: &Expr) -> Result<String, String> {
        if let ExprKind::Ident(_) = &arg.kind {
            if let Some(Res::FnRef { module, name }) = self.program.resolutions.get(arg.id as usize)
            {
                return Ok(format!("m{}::{}", module, name));
            }
        }
        Err("AOT LINQ predicates must be named module functions, e.g. `is_adult`".to_string())
    }

    fn call(
        &mut self,
        call_id: crate::ast::ExprId,
        callee: &Expr,
        args: &[Expr],
    ) -> Result<String, String> {
        let resolved = self
            .program
            .resolutions
            .get(call_id as usize)
            .cloned()
            .unwrap_or(Res::None);
        match resolved {
            Res::Fn {
                module: target,
                name,
                ..
            } => {
                let key = format!("m{}::{}", target, name);
                let values = self.args(args)?;
                Ok(format!(
                    "{}({{{}}})",
                    fn_name(&key),
                    values
                ))
            }
            Res::Builtin { name } => {
                if name == "Task.Launch" || name == "Task.LaunchWith" {
                    let fn_pos = if name == "Task.LaunchWith" { 1 } else { 0 };
                    let fn_arg = args.get(fn_pos).ok_or_else(|| {
                        format!("AOT `{}` requires a named function argument", name)
                    })?;
                    let key = self.fn_ref_key(fn_arg)?;
                    let values = self.args(&args[fn_pos + 1..])?;
                    let lambda = format!(
                        "[=]() mutable {{ w_init_globals(); (void){}({{{}}}); }}",
                        fn_name(&key),
                        values
                    );
                    if name == "Task.LaunchWith" {
                        let token = self.expr(
                            args.first().ok_or_else(|| {
                                "AOT `task.launch_with` requires a cancellation token".to_string()
                            })?,
                        )?;
                        return Ok(format!("w_task_launch_with({}, {})", token, lambda));
                    }
                    return Ok(format!("w_task_launch({})", lambda));
                }
                if name == "Http.Serve" {
                    let port = match args.first().map(|arg| &arg.kind) {
                        Some(ExprKind::Int(port)) => *port,
                        _ => {
                            return Err(
                                "AOT `http.serve` requires an integer literal port".to_string()
                            )
                        }
                    };
                    let handler = match args.get(1).map(|arg| &arg.kind) {
                        Some(ExprKind::Str(segs)) => match segs.first() {
                            Some(StrSeg::Text(text)) => text.clone(),
                            _ => {
                                return Err(
                                    "AOT `http.serve` requires a literal handler name".to_string()
                                )
                            }
                        },
                        _ => {
                            return Err(
                                "AOT `http.serve` requires a literal handler name".to_string()
                            )
                        }
                    };
                    let key = self
                        .program
                        .functions
                        .keys()
                        .find(|key| key.rsplit("::").next() == Some(handler.as_str()))
                        .cloned()
                        .ok_or_else(|| {
                            format!(
                                "AOT `http.serve` handler `{}` was not found in this program",
                                handler
                            )
                        })?;
                    return Ok(format!(
                        "w_http_serve({}, [](const std::string& wang_req) {{ return w_display({}({{WValue::str(wang_req)}})); }})",
                        port,
                        fn_name(&key)
                    ));
                }
                if name.starts_with("Mock.") {
                    return Err(format!(
                        "builtin `{}` is not available in the AOT backend yet; use the interpreter or `.wanglib` runtime",
                        name
                    ));
                }
                if name == "Http.Get" || name == "Http.Post" {
                    if let Some(Expr {
                        kind: ExprKind::Str(segs),
                        ..
                    }) = args.first()
                    {
                        if let Some(StrSeg::Text(text)) = segs.first() {
                            if text.trim_start().starts_with("https://") {
                                return Err(format!(
                                    "builtin `{}` does not support https:// in the AOT backend yet; use http:// or the interpreter",
                                    name
                                ));
                            }
                        }
                    }
                }
                let values = self.args(args)?;
                let dispatch = SYS_BRIDGES.into_iter()
                    .find_map(|(prefix, function, _)| name.starts_with(prefix).then_some(function))
                    .unwrap_or("w_builtin");
                let result = format!(
                    "{dispatch}({}, {{{}}})",
                    cpp_string(&name),
                    values
                );
                if self.program.types.get(call_id as usize) == Some(&Type::Json) {
                    Ok(format!("w_json_root({result})"))
                } else {
                    Ok(result)
                }
            }
            Res::Method { name } => {
                let ExprKind::Field { base, .. } = &callee.kind else {
                    return Err("invalid method call".to_string());
                };
                if self.program.types.get(base.id as usize) == Some(&Type::Json) {
                    let method = if name == "TypeName" { "Type" } else { name.as_str() };
                    let receiver = self.expr(base)?;
                    let values = self.args(args)?;
                    let tail = if values.is_empty() { String::new() } else { format!(", {values}") };
                    let call = format!("w_builtin(\"Json.{method}\", {{{receiver}{tail}}})");
                    return Ok(if method == "Get" { format!("w_json_root({call})") } else { call });
                }
                if matches!(
                    name.as_str(),
                    "Where" | "Map" | "Any" | "All" | "Count" | "First"
                ) {
                    if let Some(out) = self.linq_call(&name, base, args)? {
                        return Ok(out);
                    }
                }
                let receiver = self.expr(base)?;
                let values = self.args(args)?;
                // C++ call arguments have unspecified order; the braced list
                // orders the arguments, but the receiver must precede it.
                let key = cpp_string(&name);
                if args.is_empty() {
                    Ok(format!("w_method({receiver}, {key}, {{}})"))
                } else {
                    Ok(format!("([&]() {{ WValue wang_recv = {receiver}; return w_method(wang_recv, {key}, {{{values}}}); }}())"))
                }
            }
            Res::Extension { module, name } => {
                let ExprKind::Field { base, .. } = &callee.kind else {
                    return Err("invalid extension call".to_string());
                };
                let receiver = self.expr(base)?;
                let values = self.args(args)?;
                let all = if values.is_empty() {
                    receiver
                } else {
                    format!("{}, {}", receiver, values)
                };
                Ok(format!(
                    "{}({{{}}})",
                    fn_name(&format!("m{}::{}", module, name)),
                    all
                ))
            }
            Res::UserMethod { key, .. } => {
                let ExprKind::Field { base, .. } = &callee.kind else {
                    return Err("invalid method call".to_string());
                };
                let receiver = self.expr(base)?;
                let values = self.args(args)?;
                let all = if values.is_empty() {
                    receiver
                } else {
                    format!("{}, {}", receiver, values)
                };
                Ok(format!("{}({{{}}})", fn_name(&key), all))
            }
            Res::InterfaceMethod { interface, method } => {
                let ExprKind::Field { base, .. } = &callee.kind else {
                    return Err("invalid interface method call".to_string());
                };
                let receiver = self.expr(base)?;
                let values = self.args(args)?;
                Ok(format!(
                    "([&]() {{ WValue wang_recv = {receiver}; return {}(wang_recv, {{{values}}}); }}())",
                    interface_helper(&interface, &method)
                ))
            }
            _ => Err(format!(
                "cannot resolve call at byte {} in {}",
                callee.span.start as usize,
                self.file_of(callee.span.start as usize)
            )),
        }
    }

    fn args(&mut self, args: &[Expr]) -> Result<String, String> {
        let mut values = Vec::new();
        for arg in args {
            values.push(self.expr(arg)?);
        }
        Ok(values.join(", "))
    }

    fn file_of(&self, offset: usize) -> String {
        self.program
            .modules
            .iter()
            .find(|m| offset <= m.source.text.len())
            .map(|m| m.path.clone())
            .unwrap_or_else(|| "<unknown>".to_string())
    }

    fn expr(&mut self, expr: &Expr) -> Result<String, String> {
        Ok(match &expr.kind {
            ExprKind::Int(v) => format!("WValue::integer({})", v),
            ExprKind::Float(v) => format!("WValue::floating({:?})", v),
            ExprKind::Bool(v) => format!("WValue::boolean({})", v),
            ExprKind::BytesLit(bytes) => {
                let hex: String = bytes.iter().map(|v| format!("{v:02x}")).collect();
                format!("WValue::bytes(w_hex_decode(\"{hex}\"))")
            }
            ExprKind::Str(segments) => {
                if segments.len() == 1 {
                    if let StrSeg::Text(text) = &segments[0] {
                        format!("WValue::str({})", cpp_string(text))
                    } else {
                        self.interpolation(segments)?
                    }
                } else if segments.is_empty() {
                    "WValue::str(\"\")".to_string()
                } else {
                    self.interpolation(segments)?
                }
            }
            ExprKind::Ident(name) => match self.program.resolutions.get(expr.id as usize) {
                Some(Res::Global { module, name }) => {
                    global_name(&format!("m{}::{}", module, name))
                }
                Some(Res::FnRef { .. }) => return Err(
                    "function references are only supported as LINQ arguments in the AOT backend"
                        .to_string(),
                ),
                _ => local(name),
            },
            ExprKind::EnumVariant { value, .. } => format!("WValue::int({})", value),
            ExprKind::Await(inner) => self.expr(inner)?,
            ExprKind::Unary { op, expr: inner } => {
                let value = self.expr(inner)?;
                match op {
                    UnOp::Neg => format!("w_neg({})", value),
                    UnOp::Not => format!("w_not({})", value),
                }
            }
            ExprKind::Binary { op, left, right } => {
                let lhs = self.expr(left)?;
                let rhs = self.expr(right)?;
                match op {
                    BinOp::And => {
                        format!("WValue::boolean(w_truth({}) && w_truth({}))", lhs, rhs)
                    }
                    BinOp::Or => {
                        format!("WValue::boolean(w_truth({}) || w_truth({}))", lhs, rhs)
                    }
                    _ => format!("w_bin('{}', {}, {})", bin_char(*op), lhs, rhs),
                }
            }
            ExprKind::Range { .. } => {
                return Err("range expressions are only allowed in `for` loops".to_string())
            }
            ExprKind::Call { callee, args } => self.call(expr.id, callee, args)?,
            ExprKind::Field { base, name } => {
                match self.program.resolutions.get(expr.id as usize) {
                    Some(Res::Global { module, name }) => {
                        global_name(&format!("m{}::{}", module, name))
                    }
                    _ => {
                        let object = self.expr(base)?;
                        format!("w_field({}, {})", object, cpp_string(name))
                    }
                }
            }
            ExprKind::Index { base, index } => {
                let object = self.expr(base)?;
                let at = self.expr(index)?;
                format!("([&]() {{ WValue wang_base = {object}; return w_index(wang_base, {at}); }}())")
            }
            ExprKind::Array(items) => {
                let values = self.args(items)?;
                format!("w_array({{{}}})", values)
            }
            ExprKind::StructLit { fields, .. } => {
                let key = match self.program.resolutions.get(expr.id as usize) {
                    Some(Res::StructCtor { key }) => key.clone(),
                    _ => return Err("unresolved struct literal".to_string()),
                };
                let name = self
                    .program
                    .structs
                    .get(&key)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| "Object".to_string());
                let mut code = format!("([&]() {{ WValue __o = w_object({}); ", cpp_string(&name));
                for (field, value) in fields {
                    let value = self.expr(value)?;
                    let _ = write!(code, "w_field_set(__o, {}, {}); ", cpp_string(field), value);
                }
                code.push_str("return __o; })()");
                code
            }
            ExprKind::Cast { expr: inner, ty } => {
                let value = self.expr(inner)?;
                let source = self.program.types.get(inner.id as usize).cloned();
                let target = self.program.types.get(expr.id as usize).cloned();
                if matches!(source, Some(crate::types::Type::Any)) {
                    match target {
                        Some(crate::types::Type::Struct(key))
                            if self.program.interfaces.contains_key(&key) =>
                        {
                            let classes = self
                                .program
                                .structs
                                .values()
                                .filter(|def| def.implements.iter().any(|i| i == &key))
                                .map(|def| cpp_string(&def.name))
                                .collect::<Vec<_>>()
                                .join(", ");
                            format!(
                                "w_cast_interface({}, {}, {{{}}})",
                                value,
                                cpp_string(self.program.interfaces[&key].name.as_str()),
                                classes
                            )
                        }
                        Some(crate::types::Type::Struct(key)) => format!(
                            "w_cast_object({}, {})",
                            value,
                            cpp_string(
                                self.program
                                    .structs
                                    .get(&key)
                                    .map(|def| def.name.as_str())
                                    .unwrap_or(key.as_str())
                            )
                        ),
                        _ => format!("w_cast_checked({}, {})", value, cpp_string(&ty_name(ty))),
                    }
                } else {
                    format!("w_cast({}, {})", value, cpp_string(&ty_name(ty)))
                }
            }
        })
    }

    fn interpolation(&mut self, segments: &[StrSeg]) -> Result<String, String> {
        let mut parts = Vec::new();
        for segment in segments {
            match segment {
                StrSeg::Text(text) => parts.push(format!("WValue::str({})", cpp_string(text))),
                StrSeg::Expr(expr) => {
                    let value = self.expr(expr)?;
                    parts.push(format!("w_to_string({})", value));
                }
            }
        }
        Ok(format!("w_concat({{{}}})", parts.join(", ")))
    }
}

fn assign_char(op: AssignOp) -> char {
    match op {
        AssignOp::Set => '=',
        AssignOp::Add => '+',
        AssignOp::Sub => '-',
        AssignOp::Mul => '*',
        AssignOp::Div => '/',
        AssignOp::Mod => '%',
    }
}

fn bin_char(op: BinOp) -> char {
    match op {
        BinOp::Add => '+',
        BinOp::Sub => '-',
        BinOp::Mul => '*',
        BinOp::Div => '/',
        BinOp::Mod => '%',
        BinOp::Eq => '=',
        BinOp::Ne => '!',
        BinOp::Lt => '<',
        BinOp::Le => 'l',
        BinOp::Gt => '>',
        BinOp::Ge => 'g',
        BinOp::And | BinOp::Or => unreachable!(),
    }
}

fn ty_name(ty: &crate::ast::TypeRef) -> String {
    match &ty.kind {
        crate::ast::TypeRefKind::Named { name, .. } => name.clone(),
        crate::ast::TypeRefKind::Array(_) => "array".to_string(),
    }
}

fn anno_array(annotations: &[Annotation]) -> String {
    annotations
        .iter()
        .map(|a| format!("WValue::str({})", cpp_string(&a.name)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn anno_values(annotation: &Annotation) -> Vec<(String, String)> {
    let mut values = Vec::new();
    let mut positional = 0usize;
    for arg in &annotation.args {
        match arg {
            AnnoArg::Named(name, value) => values.push((name.clone(), value.as_string())),
            AnnoArg::Pos(value) => {
                values.push((positional.to_string(), value.as_string()));
                positional += 1;
            }
        }
    }
    values
}
