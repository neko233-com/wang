//! Versioned read-only package graph command.
use serde::Serialize;
use wang_core::manifest::Project;
use wang_core::package_graph::{self, Graph, Issue};

use crate::inspect::Input;

#[derive(Serialize)]
struct Document {
    format: &'static str,
    ok: bool,
    graph: Option<Graph>,
    diagnostics: Vec<Issue>,
}

pub(crate) fn run(input: Input) {
    let result = Project::discover(&input.path)
        .map_err(|_| vec![Issue::discovery()])
        .and_then(|project| package_graph::query(&project, input.profile.as_deref()));
    let (ok, graph, diagnostics) = match result {
        Ok(graph) => (true, Some(graph), Vec::new()),
        Err(diagnostics) => (false, None, diagnostics),
    };
    let document = Document { format: "wang-package-graph/1", ok, graph, diagnostics };
    let text = if input.json { serde_json::to_string(&document) }
        else { serde_json::to_string_pretty(&document) };
    println!("{}", text.expect("package graph is serializable"));
    if !ok { std::process::exit(1); }
}
