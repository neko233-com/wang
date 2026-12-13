//! Lower read-only metadata queries from a checked program. Do not treat
//! metadata references as calls or capture the whole project in the binary.
use super::*;
use wang_core::ast::{AnnoArg, Annotation};
use wang_core::checker::MetaField;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    Names(Vec<String>),
    Flag(bool),
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source {
    pub module: usize,
    pub kind: &'static str,
    pub key: String,
}

#[derive(Debug)]
pub struct Row {
    pub selectors: Vec<String>,
    pub answer: Answer,
}

#[derive(Debug)]
pub struct Projection {
    /// Original argument positions, in evaluation order. Even a projection
    /// with zero rows must evaluate these expressions for side effects.
    pub dynamic: Vec<usize>,
    pub normalize_last: bool,
    pub rows: Vec<Row>,
    pub fallback: Answer,
    /// A statically resolved target, or dynamic targets with observable data.
    pub sources: BTreeSet<Source>,
}

impl Projection {
    pub fn constant(&self) -> Option<&Answer> {
        if self.rows.is_empty() {
            Some(&self.fallback)
        } else if self.dynamic.is_empty() {
            Some(&self.rows[0].answer)
        } else {
            None
        }
    }
}

pub fn literal(expr: &Expr) -> Option<String> {
    let ExprKind::Str(segments) = &expr.kind else { return None };
    let mut result = String::new();
    for part in segments {
        let StrSeg::Text(text) = part else { return None };
        result.push_str(text);
    }
    Some(result)
}

struct Target<'a> {
    name: &'a str,
    key: &'a str,
    module: usize,
    kind: &'static str,
    annotations: &'a [Annotation],
    fields: &'a [MetaField],
}

fn names(annotations: &[Annotation]) -> Answer {
    Answer::Names(annotations.iter().map(|a| a.name.clone()).collect())
}

/// Only the first annotation of each name participates in Get, but the
/// annotation list itself includes repetitions. Delegate key precedence,
/// spelling and numeric conversion to the same AST code as the VM.
fn values(annotations: &[Annotation], mut emit: impl FnMut(&str, &str, String)) {
    let mut seen = BTreeSet::new();
    for a in annotations {
        if !seen.insert(&a.name) { continue; }
        let mut keys = BTreeSet::from(["value".to_owned()]);
        let mut pos = 0;
        for arg in &a.args {
            match arg {
                AnnoArg::Pos(_) => {
                    keys.insert(pos.to_string());
                    pos += 1;
                }
                AnnoArg::Named(k, _) => { keys.insert(k.clone()); }
            }
        }
        for k in keys {
            if let Some(value) = a.get_arg(&k) {
                emit(&a.name, &k, value);
            }
        }
    }
}

fn project_target(target: &Target<'_>, op: &str, mut emit: impl FnMut(&[&str], Answer)) {
    match op {
        "Kind" => emit(&[], Answer::Text(target.kind.to_owned())),
        "Fields" => emit(&[], Answer::Names(target.fields.iter().map(|f| f.name.clone()).collect())),
        "Annotations" => emit(&[], names(target.annotations)),
        "Has" => {
            let mut seen = BTreeSet::new();
            for a in target.annotations {
                if seen.insert(&a.name) { emit(&[&a.name], Answer::Flag(true)); }
            }
        }
        "Get" => values(target.annotations, |a, k, v| emit(&[a, k], Answer::Text(v))),
        _ => {
            for f in target.fields {
                match op {
                    "FieldType" => emit(&[&f.name], Answer::Text(f.ty.to_string())),
                    "FieldAnnotations" => emit(&[&f.name], names(&f.annotations)),
                    "FieldGet" => values(&f.annotations, |a, k, v| {
                        emit(&[&f.name, a, k], Answer::Text(v))
                    }),
                    _ => unreachable!(),
                }
            }
        }
    }
}

/// None means that this builtin is not one of the read-only string queries.
pub fn project(program: &CheckedProject, builtin: &str, args: &[Expr]) -> Option<Projection> {
    let op = builtin.strip_prefix("Reflect.")?;
    let (arity, fallback) = match op {
        "Kind" => (1, Answer::Text(String::new())),
        "Fields" | "Annotations" => (1, Answer::Names(Vec::new())),
        "Has" => (2, Answer::Flag(false)),
        "Get" => (3, Answer::Text(String::new())),
        "FieldType" => (2, Answer::Text(String::new())),
        "FieldAnnotations" => (2, Answer::Names(Vec::new())),
        "FieldGet" => (4, Answer::Text(String::new())),
        _ => return None,
    };
    if args.len() != arity { return None; }
    let mut fixed: Vec<_> = args.iter().map(literal).collect();
    let with_key = matches!(op, "Get" | "FieldGet");
    if with_key {
        if let Some(key) = &mut fixed[arity - 1] {
            if let Ok(index) = key.parse::<usize>() { *key = index.to_string(); }
        }
    }
    let mut plan = Projection {
        dynamic: (0..arity).filter(|&i| fixed[i].is_none()).collect(),
        normalize_last: with_key && fixed[arity - 1].is_none(),
        rows: Vec::new(),
        fallback,
        sources: BTreeSet::new(),
    };
    let mut seen = BTreeSet::new();
    let mut add = |target: Target<'_>, prefix: &str| {
        // Reflection is already ordered by checked key. Resolve shadowing
        // BEFORE dropping empty results; never fall through to a later match.
        for alias in [target.name.to_owned(), target.key.to_owned(),
                      format!("{prefix}:{}", target.name), format!("{prefix}:{}", target.key)] {
            if fixed[0].as_ref().is_some_and(|name| *name != alias) || !seen.insert(alias.clone()) {
                continue;
            }
            let start = plan.rows.len();
            project_target(&target, op, |tail, answer| {
                if answer == plan.fallback { return; }
                let mut selectors = Vec::with_capacity(plan.dynamic.len());
                for (i, s) in std::iter::once(alias.as_str()).chain(tail.iter().copied()).enumerate() {
                    if let Some(filter) = &fixed[i] {
                        if filter != s { return; }
                    } else {
                        selectors.push(s.to_owned());
                    }
                }
                plan.rows.push(Row { selectors, answer });
            });
            if fixed[0].is_some() || plan.rows.len() != start {
                plan.sources.insert(Source {
                    module: target.module, kind: target.kind, key: target.key.to_owned(),
                });
            }
        }
    };
    let metadata = &program.reflection;
    for t in &metadata.types {
        add(Target {
            name: &t.name, key: &t.key, module: program.structs[&t.key].module,
            kind: "type", annotations: &t.annotations, fields: &t.fields,
        }, "type");
    }
    if !op.starts_with("Field") {
        for f in &metadata.functions {
            add(Target {
                name: &f.name, key: &f.key, module: f.module,
                kind: if f.kind == "method" { "method" } else { "fn" },
                annotations: &f.annotations, fields: &[],
            }, "fn");
        }
        for g in &metadata.globals {
            add(Target {
                name: &g.name, key: &g.key, module: program.globals[&g.key].module,
                kind: "global", annotations: &g.annotations, fields: &[],
            }, "global");
        }
    }
    Some(plan)
}

// Binary format shared with wang_meta_find in runtime_types.c:
// width, normalize-key, then rows of width length-prefixed strings and
// one length-prefixed answer. A list payload is a sequence of such strings.
fn field(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "AOT reflection field exceeds 4 GiB")?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn encode(plan: &Projection) -> Result<Vec<u8>, String> {
    let mut bytes = vec![plan.dynamic.len() as u8, u8::from(plan.normalize_last)];
    for row in &plan.rows {
        for name in &row.selectors {
            field(&mut bytes, name.as_bytes())?;
        }
        match &row.answer {
            Answer::Text(s) => field(&mut bytes, s.as_bytes())?,
            Answer::Flag(true) => field(&mut bytes, &[])?,
            Answer::Flag(false) => return Err("unexpected false reflection row".into()),
            Answer::Names(names) => {
                let mut payload = Vec::new();
                for name in names { field(&mut payload, name.as_bytes())?; }
                field(&mut bytes, &payload)?;
            }
        }
    }
    Ok(bytes)
}

impl AotCompiler<'_> {
    pub(super) fn require_metadata(&self, module: usize, key: &str, op: &str, target: &Expr)
        -> Result<(), String>
    {
        if let Some(excluded) = self.pruned_modules.get(&module) {
            return Err(format!(
                "E_TRIM_REFLECTION: {op} at bytes {}..{} requires {key} in pruned module `{excluded}`",
                target.span.start, target.span.end
            ));
        }
        Ok(())
    }

    fn static_answer(&mut self, builder: &mut FunctionBuilder, answer: &Answer) -> Result<Value, String> {
        match answer {
            Answer::Text(text) => self.make_string(builder, text.as_bytes()),
            Answer::Flag(value) => Ok(builder.ins().iconst(types::I8, i64::from(*value))),
            Answer::Names(names) => {
                let list = self.call_runtime(builder, self.runtime.list_new, &[])
                    .ok_or("AOT list_new returned no handle")?;
                for name in names {
                    let text = self.make_string(builder, name.as_bytes())?;
                    self.call_runtime(builder, self.runtime.list_push, &[list, text]);
                }
                Ok(list)
            }
        }
    }

    pub(super) fn metadata_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        op: &str,
        args: &[Expr],
        plan: Projection,
    ) -> Result<Value, String> {
        for source in &plan.sources {
            self.require_metadata(source.module, &source.key, op, &args[0])?;
            self.metadata.targets.insert(format!("{}:{}", source.kind, source.key));
        }
        let mut values = Vec::with_capacity(4);
        for &index in &plan.dynamic {
            values.push(self.expr(builder, state, &args[index])?);
        }
        if let Some(answer) = plan.constant() {
            self.metadata.folded_calls += 1;
            return self.static_answer(builder, answer);
        }

        self.metadata.dynamic_calls += 1;
        let bytes = encode(&plan)?;
        let len = bytes.len();
        let id = if let Some(&id) = self.meta_tables.get(&bytes) {
            id
        } else {
            let name = format!(".wang.meta.{}", self.meta_tables.len());
            let id = self.module.declare_data(&name, Linkage::Local, false, false)
                .map_err(|e| format!("cannot declare metadata projection: {e}"))?;
            let mut data = DataDescription::new();
            data.define(bytes.clone().into_boxed_slice());
            self.module.define_data(id, &data)
                .map_err(|e| format!("cannot emit metadata projection: {e}"))?;
            self.meta_tables.insert(bytes, id);
            self.metadata.table_bytes += len;
            self.metadata.rows += plan.rows.len();
            id
        };
        let global = self.module.declare_data_in_func(id, builder.func);
        let ptr = self.module.target_config().pointer_type();
        let table = builder.ins().symbol_value(ptr, global);
        let size = builder.ins().iconst(types::I64, len as i64);
        values.resize_with(4, || builder.ins().iconst(ptr, 0));
        let hit = self.call_runtime(builder, self.runtime.meta_find,
            &[table, size, values[0], values[1], values[2], values[3]])
            .ok_or("AOT metadata lookup returned no value")?;
        let decode = match plan.fallback {
            Answer::Flag(_) => return Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, hit, 0)),
            Answer::Text(_) => self.runtime.meta_text,
            Answer::Names(_) => self.runtime.meta_names,
        };
        self.call_runtime(builder, decode, &[hit]).ok_or_else(|| "AOT metadata decode failed".into())
    }
}
