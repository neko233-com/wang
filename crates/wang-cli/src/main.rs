use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{Duration, Instant, SystemTime};

use clap::{Parser, Subcommand};
use wang_core::driver::{build, Build};
use wang_core::host::StdHost;
use wang_core::manifest::{self, Project};
use wang_core::source::render_diagnostics;
use wang_core::Vm;

#[derive(Parser)]
#[command(
    name = "wang",
    version,
    about = "Wang — a game-first programming language with AOT, interpreter, hot reload and Wasm"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a Wang program with the interpreter.
    Run {
        /// File or package directory.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Rebuild and re-run in-process whenever a source file changes.
        #[arg(long, short = 'w')]
        watch: bool,
        /// Arguments passed to the program as `os.args()`.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Type check without running.
    Check {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Build a native executable with wang2cpp.
    BuildBin {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output directory.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
        /// Only emit the generated C++ source, do not compile it.
        #[arg(long)]
        emit_cpp: bool,
    },
    /// Build a hot-reloadable `.wanglib` (source archive, interpreted).
    BuildLib {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output file or directory. Defaults to `build/<name>.wanglib`.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
    },
    /// Build a native executable or a WebAssembly web bundle.
    Build {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// `native` (wang2cpp + C++ compiler) or `wasm`.
        #[arg(long, default_value = "native")]
        target: String,
        /// Output directory.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
        /// Only emit the generated C++ source, do not compile it.
        #[arg(long)]
        emit_cpp: bool,
    },
    /// Run `@test` annotated functions in parallel.
    Test {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Only run tests whose name contains this substring.
        filter: Option<String>,
        /// Number of parallel test workers.
        #[arg(long, short = 'j', default_value_t = 4)]
        jobs: usize,
        /// Print captured output for passing tests too.
        #[arg(long, short = 'v')]
        verbose: bool,
    },
    /// Run a task from wang.tasks.toml (Taskfile-style CI shortcuts).
    Task {
        /// Task name; omit to list tasks.
        name: Option<String>,
        /// Extra arguments appended to commands via `{{args}}`.
        #[arg(last = true)]
        args: Vec<String>,
        #[arg(long)]
        list: bool,
    },
    /// Create a new package.
    New {
        path: PathBuf,
        #[arg(long)]
        lib: bool,
    },
    /// Resolve and download git tag dependencies.
    Get {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Add a git tag dependency to wang.toml.
    Add {
        name: String,
        #[arg(long)]
        git: Option<String>,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long, default_value = ".")]
        project: PathBuf,
    },
    /// Remove build artifacts.
    Clean {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Print version information.
    Version,
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Run { path, watch, args } => cmd_run(&path, watch, args),
        Command::Check { path } => cmd_check(&path),
        Command::BuildBin {
            path,
            out,
            emit_cpp,
        } => cmd_build(&path, "native", out.as_deref(), emit_cpp),
        Command::BuildLib { path, out } => cmd_build_lib(&path, out.as_deref()),
        Command::Build {
            path,
            target,
            out,
            emit_cpp,
        } => cmd_build(&path, &target, out.as_deref(), emit_cpp),
        Command::Test {
            path,
            filter,
            jobs,
            verbose,
        } => cmd_test(&path, filter.as_deref(), jobs, verbose),
        Command::Task { name, args, list } => cmd_task(&path_of("."), name.as_deref(), &args, list),
        Command::New { path, lib } => cmd_new(&path, lib),
        Command::Get { path } => cmd_get(&path),
        Command::Add {
            name,
            git,
            tag,
            path,
            project,
        } => cmd_add(&project, &name, git, tag, path),
        Command::Clean { path } => cmd_clean(&path),
        Command::Version => {
            println!("wang {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    };
    if let Err(message) = result {
        eprintln!("{}", message);
        exit(1);
    }
}

fn path_of(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn print_diagnostics(diags: &[wang_core::Diagnostic]) {
    eprint!("{}", render_diagnostics(diags));
}

fn compile(path: &Path) -> Result<Build, ()> {
    match build(path) {
        Ok(build) => {
            let warnings: Vec<_> = build
                .program
                .modules
                .iter()
                .flat_map(|_| Vec::<wang_core::Diagnostic>::new())
                .collect();
            let _ = warnings;
            Ok(build)
        }
        Err(diags) => {
            print_diagnostics(&diags);
            Err(())
        }
    }
}

fn cmd_run(path: &Path, watch: bool, args: Vec<String>) -> Result<(), String> {
    if path.extension().and_then(|e| e.to_str()) == Some("wanglib") {
        return cmd_run_lib(path, watch, args);
    }
    let first_build = compile(path).map_err(|_| "build failed".to_string())?;
    let mut vm = Vm::new(StdHost::with_args(args));
    vm.load(first_build.program.clone(), false)
        .map_err(|diags| render_diagnostics(&diags))?;
    if watch {
        let slot = vm.reload_slot();
        let watch_path = path.to_path_buf();
        let mut files = first_build.files.clone();
        eprintln!(
            "[wang] watching {} file(s); press Ctrl+C to stop",
            files.len()
        );
        std::thread::spawn(move || {
            let mut last_snapshot = take_snapshot(&files);
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let latest = take_snapshot(&files);
                if latest == last_snapshot {
                    continue;
                }
                let reload_start = Instant::now();
                match build(&watch_path) {
                    Ok(new_build) => {
                        files = new_build.files.clone();
                        let modules = new_build.program.modules.len();
                        Vm::<StdHost>::publish_reload(&slot, new_build.program);
                        eprintln!(
                            "[wang] published new program ({} module(s)) in {} ms",
                            modules,
                            reload_start.elapsed().as_millis()
                        );
                    }
                    Err(diags) => {
                        print_diagnostics(&diags);
                        files = collect_watch_files(&watch_path).unwrap_or(files);
                    }
                }
                last_snapshot = take_snapshot(&files);
            }
        });
    }
    run_vm_once(&mut vm, true)
}

fn cmd_run_lib(path: &Path, watch: bool, args: Vec<String>) -> Result<(), String> {
    let first = wang_core::wanglib::open(path)?;
    eprintln!(
        "[wanglib] installed {} v{} ({} module(s), entry {})",
        first.name,
        first.version,
        first.program.modules.len(),
        first.entry
    );
    let mut vm = Vm::new(StdHost::with_args(args));
    vm.load(first.program.clone(), false)
        .map_err(|diags| render_diagnostics(&diags))?;
    if watch {
        let slot = vm.reload_slot();
        let lib_path = path.to_path_buf();
        std::thread::spawn(move || {
            eprintln!(
                "[wanglib] watching {}; replace it to hot-swap",
                lib_path.display()
            );
            let mut last = file_modified(&lib_path);
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let latest = file_modified(&lib_path);
                if latest == last || latest.is_none() {
                    continue;
                }
                last = latest;
                let started = Instant::now();
                match wang_core::wanglib::open(&lib_path) {
                    Ok(package) => {
                        let modules = package.program.modules.len();
                        Vm::<StdHost>::publish_reload(&slot, package.program);
                        eprintln!(
                            "[wanglib] unload old + install new: {} v{} ({} module(s)) in {} ms",
                            package.name,
                            package.version,
                            modules,
                            started.elapsed().as_millis()
                        );
                    }
                    Err(message) => eprintln!("[wanglib] reload rejected: {}", message),
                }
            }
        });
    }
    run_vm_once(&mut vm, true)
}

fn run_vm_once(vm: &mut Vm<StdHost>, exit_on_error: bool) -> Result<(), String> {
    match vm.run() {
        Ok(code) if code != 0 && exit_on_error => {
            exit(code);
        }
        Ok(_) => Ok(()),
        Err(diags) if exit_on_error => {
            print_diagnostics(&diags);
            Err("runtime error".to_string())
        }
        Err(diags) => {
            print_diagnostics(&diags);
            Ok(())
        }
    }
}

fn file_modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

fn cmd_build_lib(path: &Path, out: Option<&Path>) -> Result<(), String> {
    let build = compile(path).map_err(|_| "build failed".to_string())?;
    wang_core::wanglib::pack(&build, out).map(|_| ())
}

fn take_snapshot(files: &[PathBuf]) -> HashMap<PathBuf, Option<SystemTime>> {
    files
        .iter()
        .map(|path| {
            let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            (path.clone(), modified)
        })
        .collect()
}

fn collect_watch_files(path: &Path) -> Option<Vec<PathBuf>> {
    let project = Project::discover(path).ok()?;
    let loaded = wang_core::loader::load(&project).ok()?;
    Some(loaded.files)
}

fn cmd_check(path: &Path) -> Result<(), String> {
    match build(path) {
        Ok(build) => {
            println!(
                "ok: {} module(s), {} function(s), {} struct(s)",
                build.program.modules.len(),
                build.program.functions.len(),
                build.program.structs.len()
            );
            Ok(())
        }
        Err(diags) => {
            print_diagnostics(&diags);
            Err("check failed".to_string())
        }
    }
}

fn cmd_build(path: &Path, target: &str, out: Option<&Path>, emit_cpp: bool) -> Result<(), String> {
    let build = compile(path).map_err(|_| "build failed".to_string())?;
    match target {
        "native" => wang_core::codegen::build_native(&build, out, emit_cpp),
        "wasm" | "web" => wang_core::wasm_bundle::build_wasm(&build, out),
        other => Err(format!("unknown build target `{}` (use native or wasm)", other)),
    }
}

fn cmd_test(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
) -> Result<(), String> {
    wang_core::testing::run_tests(path, filter, jobs, verbose)
}

fn cmd_task(
    path: &Path,
    name: Option<&str>,
    args: &[String],
    list: bool,
) -> Result<(), String> {
    wang_core::tasks::run(path, name, args, list)
}

fn cmd_new(path: &Path, lib: bool) -> Result<(), String> {
    if path.exists() && path.read_dir().map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("{} already exists and is not empty", path.display()));
    }
    std::fs::create_dir_all(path.join("src"))
        .map_err(|e| format!("cannot create {}: {}", path.display(), e))?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();
    let entry = if lib { "src/lib.wang" } else { "src/main.wang" };
    let manifest = format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nentry = \"{}\"\n\n[dependencies]\n",
        name, entry
    );
    std::fs::write(path.join("wang.toml"), manifest)
        .map_err(|e| format!("cannot write wang.toml: {}", e))?;
    let source = if lib {
        "// Wang library package. Export items with `pub`.\npub fn answer() -> i32 {\n    42\n}\n".to_string()
    } else {
        format!(
            "fn main() {{\n    io.println(\"hello from {}\")\n}}\n",
            name
        )
    };
    std::fs::write(path.join(entry), source)
        .map_err(|e| format!("cannot write {}: {}", entry, e))?;
    std::fs::write(path.join(".gitignore"), "/build/\n/dist/\n/wang.lock\n")
        .map_err(|e| format!("cannot write .gitignore: {}", e))?;
    println!("created {} at {}", if lib { "library" } else { "package" }, path.display());
    Ok(())
}

fn cmd_get(path: &Path) -> Result<(), String> {
    let project = Project::discover(path)?;
    let packages = manifest::resolve_all(&project)?;
    println!("resolved {} package(s)", packages.len());
    for package in packages {
        println!("  {}", package.display());
    }
    Ok(())
}

fn cmd_add(
    project_path: &Path,
    name: &str,
    git: Option<String>,
    tag: Option<String>,
    path: Option<String>,
) -> Result<(), String> {
    let project = Project::discover(project_path)?;
    let manifest_path = project.root.join("wang.toml");
    let mut text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read wang.toml: {}", e))?;
    let line = if let Some(path) = path {
        format!("{} = {{ path = \"{}\" }}\n", name, path)
    } else {
        let git = git.ok_or_else(|| "pass --git or --path".to_string())?;
        match tag {
            Some(tag) => format!("{} = {{ git = \"{}\", tag = \"{}\" }}\n", name, git, tag),
            None => format!("{} = {{ git = \"{}\" }}\n", name, git),
        }
    };
    if let Some(pos) = text.find("[dependencies]") {
        let insert = text[pos..]
            .find('\n')
            .map(|offset| pos + offset + 1)
            .unwrap_or(text.len());
        text.insert_str(insert, &line);
    } else {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("\n[dependencies]\n");
        text.push_str(&line);
    }
    std::fs::write(&manifest_path, text)
        .map_err(|e| format!("cannot write wang.toml: {}", e))?;
    println!("added dependency `{}`", name);
    Ok(())
}

fn cmd_clean(path: &Path) -> Result<(), String> {
    let project = Project::discover(path)?;
    for dir in ["build", "dist"] {
        let target = project.root.join(dir);
        if target.exists() {
            std::fs::remove_dir_all(&target)
                .map_err(|e| format!("cannot remove {}: {}", target.display(), e))?;
            println!("removed {}", target.display());
        }
    }
    Ok(())
}
