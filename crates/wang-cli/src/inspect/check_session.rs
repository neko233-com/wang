//! Synchronous, bounded checks for one trusted local input. The protocol
//! carries no source paths, package settings, commands or program arguments.
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{json, Value};
use wang_core::driver::{Build, SourceWatchSession};
use wang_core::manifest::Project;
use wang_core::Diagnostic;

use super::{check_result, document, Input, CHECK_FORMAT};

const FORMAT: &str = "wang-check-session/1";
const MAX_LINE: usize = 256; // includes LF or CRLF
const MAX_CHECKS: usize = 128;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    format: String,
    op: String,
}

struct Session {
    checker: SourceWatchSession,
    project: Option<(PathBuf, bool)>,
    // The checker's reuse proof is weak. Only keep the last success alive;
    // never read this field to answer a failed or unvalidated request.
    last_success: Option<Build>,
}

impl Session {
    fn new() -> Self {
        Self { checker: SourceWatchSession::local_only(), project: None, last_success: None }
    }

    fn check(&mut self, input: &Input, ownership: bool) -> Result<Value, Vec<Diagnostic>> {
        let plain = |message: String| vec![Diagnostic::error_plain(message)];
        let project = Project::discover(&input.path).map_err(plain)?;
        if project.single_file && !input.path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wang")) {
            return Err(plain("check sessions require a .wang file or package directory".into()));
        }
        let root = project.root.canonicalize().map_err(|e| plain(format!("cannot resolve project root: {e}")))?;
        let current = (root, project.single_file);
        let bound = self.project.get_or_insert_with(|| current.clone());
        if *bound != current {
            return Err(plain("check session project changed; start a new session".into()));
        }
        let profile = input.profile.as_deref();
        project.validate_profile(profile).map_err(plain)?;
        let build = self.checker.build_project(&project, profile)?;
        if build.root != bound.0 {
            return Err(plain("check session project changed during loading".into()));
        }
        let value = check_result(&build.program, ownership)?;
        self.last_success = Some(build);
        Ok(value)
    }
}

fn send(output: &mut impl Write, value: Value) -> io::Result<()> {
    writeln!(output, "{value}")?;
    output.flush()
}

fn refuse(output: &mut impl Write, code: &str) -> io::Result<i32> {
    send(output, json!({"format":FORMAT, "ok":false, "code":code}))?;
    Ok(2)
}

fn serve(
    input: &Input,
    ownership: bool,
    mut reader: impl BufRead,
    mut output: impl Write,
    mut stats: Option<&mut dyn Write>,
) -> io::Result<i32> {
    let mut session = Session::new();
    let mut status = 0;
    let mut count = 0;
    let mut line = Vec::with_capacity(MAX_LINE + 1);
    loop {
        line.clear();
        let n = reader.by_ref().take((MAX_LINE + 1) as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(status);
        }
        // Derived structs can deserialize from a JSON sequence too. Only an
        // object is a frame, with exactly one format and one operation.
        if n > MAX_LINE || line.last() != Some(&b'\n')
            || line.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{')
        {
            return refuse(&mut output, "E_CHECK_SESSION_FRAME");
        }
        let Ok(request) = serde_json::from_slice::<Request>(&line) else {
            return refuse(&mut output, "E_CHECK_SESSION_FRAME");
        };
        if request.format != FORMAT {
            return refuse(&mut output, "E_CHECK_SESSION_VERSION");
        }
        match request.op.as_str() {
            "quit" => return Ok(status),
            "check" if count < MAX_CHECKS => count += 1,
            "check" => return refuse(&mut output, "E_CHECK_SESSION_LIMIT"),
            _ => return refuse(&mut output, "E_CHECK_SESSION_FRAME"),
        }

        let syntax = session.checker.parse_stats();
        let semantic = session.checker.check_stats();
        let result = session.check(input, ownership);
        if result.is_err() {
            status = 1;
        }
        send(&mut output, document(CHECK_FORMAT, result))?;
        if let Some(log) = stats.as_deref_mut() {
            let parsed = session.checker.parse_stats();
            let checked = session.checker.check_stats();
            writeln!(log, "[wang] check-session n={count} syntax_hits={} syntax_misses={} semantic_hits={} checks={}",
                parsed.hits - syntax.hits, parsed.misses - syntax.misses,
                checked.hits - semantic.hits, checked.checks - semantic.checks)?;
        }
    }
}

pub(crate) fn run(input: Input, ownership: bool) -> i32 {
    let trace = std::env::var("WANG_WATCH_STATS").as_deref() == Ok("1");
    let mut stderr = io::stderr();
    let stats = trace.then_some(&mut stderr as &mut dyn Write);
    match serve(&input, ownership, io::stdin().lock(), io::stdout().lock(), stats) {
        Ok(status) => status,
        Err(error) => {
            let _ = writeln!(stderr, "check session I/O failed: {error}");
            2
        }
    }
}

#[cfg(test)]
mod tests;
