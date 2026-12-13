use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use wang_core::host::StdHost;
use wang_core::manifest::{Manifest, Project};
use wang_core::parser::{ScriptEntry, ScriptInput};
use wang_core::{Diagnostic, Value, Vm};

#[derive(clap::Args)]
#[command(
    after_help = "Examples:\n  wang script -e '6 * 7'\n  wang script report.script.wang -- input.txt\n  wang script --each -e 'line.Trim()'"
)]
pub(super) struct Options {
    /// UTF-8 script file, or - for standard input. Defaults to piped stdin.
    #[arg(conflicts_with_all = ["eval", "file"])]
    path: Option<PathBuf>,
    /// Evaluate Wang code directly; a final expression without a semicolon is displayed.
    #[arg(
        short,
        long,
        visible_short_alias = 'c',
        allow_hyphen_values = true,
        conflicts_with = "file"
    )]
    eval: Option<String>,
    /// Explicit script file (same as positional PATH).
    #[arg(short, long)]
    file: Option<PathBuf>,
    /// Compile once, then run for each stdin line with line and lineNo.
    #[arg(long)]
    each: bool,
    /// Read stdin once as the UTF-8 string input (including line terminators).
    #[arg(long, conflicts_with = "each")]
    input: bool,
    /// Parse and type check without executing.
    #[arg(long)]
    check: bool,
    /// Select a module policy profile from wang.toml.
    #[arg(long)]
    profile: Option<String>,
    /// Render compiler and VM diagnostics as text or JSON lines.
    #[arg(long, value_parser = ["text", "json"], default_value = "text")]
    error_format: String,
    /// Strings passed as args and Os.Args() after --.
    #[arg(last = true)]
    args: Vec<String>,
}

pub(super) fn run(options: Options) -> i32 {
    match execute(&options) {
        Ok(code) => code,
        Err(diags) => {
            super::emit_diagnostics(&diags, &options.error_format);
            1
        }
    }
}

fn input(options: &Options) -> Result<(Project, String), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let path = options.path.as_ref().or(options.file.as_ref());
    let (entry, text) = if let Some(code) = &options.eval {
        (cwd.join("<eval>"), code.clone())
    } else if let Some(path) = path.filter(|p| p.as_os_str() != "-") {
        let entry = path
            .canonicalize()
            .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        if !entry.is_file() {
            return Err(format!("not a script file: {}", path.display()));
        }
        let text = std::fs::read_to_string(&entry)
            .map_err(|e| format!("cannot read {} as UTF-8: {e}", path.display()))?;
        (entry, text)
    } else {
        if options.each {
            return Err("--each needs -e CODE or a file; stdin supplies the data".into());
        }
        if options.input {
            return Err("--input needs -e CODE or a file; stdin supplies the data".into());
        }
        if path.is_none() && io::stdin().is_terminal() {
            return Err("expected -e CODE, a script file or - for stdin".into());
        }
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("cannot read stdin: {e}"))?;
        (cwd.join("<stdin>"), text)
    };
    let base = entry.parent().unwrap_or(Path::new("."));
    // Inline code has no file on disk. Resolve the same nearest package for
    // every input mode and never treat an invalid manifest as unrestricted.
    let mut root = base.to_owned();
    let mut manifest = Manifest::synthetic("script", "script.wang");
    for dir in base.ancestors() {
        let file = dir.join("wang.toml");
        if file
            .try_exists()
            .map_err(|e| format!("cannot inspect {}: {e}", file.display()))?
        {
            manifest = Manifest::load(dir)?;
            root = dir.to_owned();
            break;
        }
    }
    Ok((
        Project {
            root,
            entry,
            manifest,
            single_file: true,
        },
        text,
    ))
}

fn error(message: String) -> Vec<Diagnostic> {
    vec![Diagnostic::error_plain(message)]
}

fn execute(options: &Options) -> Result<i32, Vec<Diagnostic>> {
    let (project, text) = input(options).map_err(error)?;
    let profile = options.profile.as_deref();
    super::validate_profile(&project, profile).map_err(error)?;
    let mode = if options.each {
        ScriptInput::Lines
    } else if options.input {
        ScriptInput::Whole
    } else {
        ScriptInput::None
    };
    let (build, entry) = wang_core::driver::build_script(&project, profile, text, mode)?;
    if options.check {
        return Ok(0);
    }

    // Read after checking but before any module initializer can consume stdin.
    let mut data = None;
    if options.input {
        let mut raw = String::new();
        io::stdin()
            .read_to_string(&mut raw)
            .map_err(|e| error(format!("cannot read stdin as UTF-8: {e}")))?;
        data = Some(Value::str(raw));
    }
    let mut vm = Vm::new(StdHost::with_args(options.args.clone()));
    vm.set_allowed_modules(build.allowed_modules.as_ref());
    let module = build.program.entry;
    vm.load(build.program, false)?;
    if entry == ScriptEntry::ExplicitMain {
        return vm.run();
    }

    let mut invoke = |record: Option<(String, i64)>| -> Result<i32, Vec<Diagnostic>> {
        let mut params = vec![Value::array(
            options.args.iter().cloned().map(Value::str).collect(),
        )];
        if let Some(value) = data.take() {
            params.push(value);
        }
        if let Some((line, number)) = record {
            params.push(Value::str(line));
            params.push(Value::Int(number));
        }
        let result = vm.run_function(module, "main", params)?;
        match (entry, result) {
            (ScriptEntry::Statements, Value::Int(code)) => Ok(code as i32),
            (ScriptEntry::Echo, Value::Void) => Ok(0),
            (ScriptEntry::Echo, value) => {
                writeln!(io::stdout(), "{}", value.display()).map_err(|e| error(e.to_string()))?;
                Ok(0)
            }
            _ => Err(error("script must return an integer exit code".into())),
        }
    };
    if !options.each {
        return invoke(None);
    }

    let mut number = 0;
    loop {
        let mut line = String::new();
        if io::stdin()
            .read_line(&mut line)
            .map_err(|e| error(format!("cannot read stdin: {e}")))?
            == 0
        {
            return Ok(0);
        }
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }
        number += 1;
        let code = invoke(Some((line, number))).map_err(|mut diagnostics| {
            for diagnostic in &mut diagnostics {
                diagnostic
                    .notes
                    .push(format!("while processing stdin record {number}"));
            }
            diagnostics
        })?;
        if code != 0 {
            return Ok(code);
        }
    }
}
