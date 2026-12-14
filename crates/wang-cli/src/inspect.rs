//! Read-only project queries. Never run entry points, lifecycle hooks or plugins.
use super::{build_project, validate_profile, Project};
use serde_json::{json, Value};
use std::path::PathBuf;
use wang_core::checker::CheckedProject;
use wang_core::layout::{value_layout, ValueLayout};
use wang_core::types::Type;
use wang_core::Diagnostic;

#[derive(clap::Args)]
pub struct Input {
    #[arg(default_value = ".")]
    pub path: PathBuf,
    #[arg(long)]
    pub profile: Option<String>,
    /// Compact machine-readable output. The default is pretty JSON.
    #[arg(long)]
    pub json: bool,
}

pub enum View {
    Check(bool),
    Layout(Option<String>),
    Symbols,
    Ir,
}

fn output(value: Value, compact: bool) {
    if compact {
        println!("{value}");
    } else {
        println!("{value:#}");
    }
}

pub fn capabilities(compact: bool) {
    output(
        json!({
            "format":"wang-capabilities/1", "version":env!("CARGO_PKG_VERSION"),
            "reference":"vm", "native":"cranelift", "native_fallback":false,
            "scope":"compiler-contracts-not-host-probes",
            "contracts":wang_core::foundation::CONTRACTS,
        }),
        compact,
    );
}

fn layouts(p: &CheckedProject, selector: Option<&str>) -> Result<Value, String> {
    let mut rows = vec![];
    let mut defs: Vec<_> = p
        .structs
        .values()
        .filter(|d| selector.map_or(d.is_value, |s| d.key == s || d.name == s))
        .collect();
    defs.sort_by_key(|d| &d.key);
    if selector.is_none() || selector == Some("int32x4") {
        use wang_core::value::Int32x4;
        let layout = ValueLayout {
            size: std::mem::size_of::<Int32x4>() as u32,
            align: std::mem::align_of::<Int32x4>() as u32,
            fields: vec![],
        };
        rows.push(json!({"name":"int32x4","type_id":Type::Int32x4.key(),"size":layout.size,
            "align":layout.align,"layout_hash":layout.fingerprint(),"fields":[],"lanes":4,"element":"int32"}));
    }
    if let Some(s) = selector {
        if defs.len() + rows.len() > 1 {
            return Err(format!(
                "ambiguous type {s}; qualify with a key from wang symbols"
            ));
        }
        if defs.is_empty() && rows.is_empty() {
            return Err(format!("unknown or opaque type {s}"));
        }
    }
    for d in defs {
        let layout = value_layout(d)?;
        rows.push(json!({"name":d.name,"qualified_name":d.key,"type_id":Type::Struct(d.key.clone()).key(),
            "size":layout.size,"align":layout.align,"layout_hash":layout.fingerprint(),"fields":layout.fields}));
    }
    Ok(json!({"scope":"logical-value-data","types":rows}))
}

fn symbols(p: &CheckedProject) -> Value {
    let mut rows = Vec::new();
    let mut add = |kind: &str, key: &str, name: &str, ty: Option<String>, span: wang_core::Span| {
        rows.push(json!({"kind":kind, "symbol_id":format!("{kind}:{key}"),
            "qualified_name":key, "name":name, "type_id":ty, "start":span.start, "end":span.end}));
    };
    for d in p.structs.values() {
        add(
            if d.is_value { "struct" } else { "class" },
            &d.key,
            &d.name,
            Some(Type::Struct(d.key.clone()).key()),
            d.span,
        );
    }
    for d in p.interfaces.values() {
        add(
            "interface",
            &d.key,
            &d.name,
            Some(Type::Struct(d.key.clone()).key()),
            d.span,
        );
    }
    for e in p.enums.values() {
        add(
            "enum",
            &e.key,
            &e.name,
            Some(Type::Enum(e.key.clone()).key()),
            e.span,
        );
    }
    for f in p.functions.values() {
        let ty = Type::Fn(
            f.params.iter().map(|(_, t)| t.clone()).collect(),
            Box::new(f.ret.clone()),
        );
        add("fn", &f.key, &f.name, Some(ty.key()), f.span);
    }
    for g in p.globals.values() {
        add("global", &g.key, &g.name, Some(g.ty.key()), g.span);
    }
    rows.sort_by(|a, b| a["symbol_id"].as_str().cmp(&b["symbol_id"].as_str()));
    let modules: Vec<_> = p
        .modules
        .iter()
        .map(|m| {
            json!({
                "id":format!("m{}",m.id), "file":m.source.display_path()
            })
        })
        .collect();
    json!({"scope":"checked-project","modules":modules,"symbols":rows})
}

fn inspect(input: &Input, view: View) -> Result<Value, Vec<Diagnostic>> {
    let plain = |e: String| vec![Diagnostic::error_plain(e)];
    let project = Project::discover(&input.path).map_err(plain)?;
    validate_profile(&project, input.profile.as_deref()).map_err(plain)?;
    let build = build_project(&project, input.profile.as_deref())?;
    let p = &build.program;
    Ok(match view {
        View::Check(ownership) => {
            if ownership {
                let diags = wang_core::ownership::check(p);
                if !diags.is_empty() {
                    return Err(diags);
                }
            }
            json!({"modules":p.modules.len(),"functions":p.functions.len(),"ownership":ownership})
        }
        View::Layout(selector) => layouts(p, selector.as_deref()).map_err(plain)?,
        View::Symbols => symbols(p),
        View::Ir => {
            let graphs: std::collections::BTreeMap<_, _> = p
                .functions
                .values()
                .filter_map(|f| {
                    f.body
                        .as_ref()
                        .map(|body| (&f.key, wang_core::flow::lower(p, body)))
                })
                .collect();
            json!({"stage":"checked-statement-cfg","executable":false,"functions":graphs})
        }
    })
}

pub fn query(input: Input, view: View) {
    let format = match view {
        View::Check(_) => "wang-check/1",
        View::Layout(_) => "wang-layout/1",
        View::Symbols => "wang-symbols/1",
        View::Ir => "wang-ir/1",
    };
    match inspect(&input, view) {
        Ok(mut value) => {
            value["format"] = json!(format);
            value["ok"] = json!(true);
            value["diagnostics"] = json!([]);
            output(value, input.json);
        }
        Err(errors) => {
            let diags: Vec<Value> = errors
                .iter()
                .map(|d| {
                    serde_json::from_str(&d.json_line())
                        .expect("diagnostics must encode valid JSON")
                })
                .collect();
            output(
                json!({"format":format,"ok":false,"diagnostics":diags}),
                input.json,
            );
            std::process::exit(1);
        }
    }
}
