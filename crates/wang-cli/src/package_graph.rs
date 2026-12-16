//! Versioned read-only package graph command.
use serde::Serialize;
use wang_core::manifest::Project;
use wang_core::package_graph::{self, Issue};

use crate::inspect::Input;

#[derive(clap::Args)]
pub(crate) struct Options {
    #[command(flatten)]
    input: Input,
    /// Use checkout-relative stable identities for one explicit local package.
    #[arg(long)]
    portable: bool,
    /// Include declarations from checked packages, even when not selected.
    #[arg(long, conflicts_with = "portable")]
    declarations: bool,
}

#[derive(Serialize)]
struct Document<G> {
    format: &'static str,
    ok: bool,
    graph: Option<G>,
    diagnostics: Vec<Issue>,
}

pub(crate) fn run(options: Options) {
    let Options { input, portable, declarations } = options;
    if portable {
        let result = package_graph::query_portable(&input.path, input.profile.as_deref());
        render("wang-package-graph/portable-1", input.json, result);
        return;
    }
    let result = Project::discover(&input.path)
        .map_err(|_| vec![Issue::discovery()])
        .and_then(|project| {
            if declarations {
                package_graph::query_with_declarations(&project, input.profile.as_deref())
            } else {
                package_graph::query(&project, input.profile.as_deref())
            }
        });
    let format = if declarations { "wang-package-graph/declarations-1" }
        else { "wang-package-graph/1" };
    render(format, input.json, result);
}

fn render<G: Serialize>(format: &'static str, json: bool, result: Result<G, Vec<Issue>>) {
    let (ok, graph, diagnostics) = match result {
        Ok(graph) => (true, Some(graph), Vec::new()),
        Err(diagnostics) => (false, None, diagnostics),
    };
    let document = Document { format, ok, graph, diagnostics };
    let text = if json { serde_json::to_string(&document) }
        else { serde_json::to_string_pretty(&document) };
    println!("{}", text.expect("package graph is serializable"));
    if !ok { std::process::exit(1); }
}
