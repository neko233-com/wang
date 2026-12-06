use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct TaskFile {
    #[serde(default)]
    #[allow(dead_code)]
    version: u32,
    #[serde(default)]
    vars: BTreeMap<String, String>,
    #[serde(default)]
    tasks: BTreeMap<String, Task>,
}

#[derive(Debug, Default, Deserialize)]
struct Task {
    #[serde(default)]
    desc: String,
    #[serde(default)]
    cmds: Vec<String>,
    #[serde(default)]
    deps: Vec<String>,
    #[serde(default)]
    dir: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

fn find_task_file(path: &Path) -> Result<PathBuf, String> {
    let start = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(Path::new(".")).to_path_buf()
    };
    let mut current = std::fs::canonicalize(&start).unwrap_or(start);
    loop {
        let candidate = current.join("wang.tasks.toml");
        if candidate.is_file() {
            return Ok(candidate);
        }
        if !current.pop() {
            break;
        }
    }
    Err(format!(
        "no `wang.tasks.toml` found from {} upwards",
        path.display()
    ))
}

fn load(path: &Path) -> Result<(TaskFile, PathBuf), String> {
    let file = find_task_file(path)?;
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
    let parsed: TaskFile = toml::from_str(&text)
        .map_err(|e| format!("invalid {}: {}", file.display(), e))?;
    let root = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    Ok((parsed, root))
}

fn expand(text: &str, vars: &BTreeMap<String, String>, args: &[String], task: &str) -> String {
    let mut out = text.replace("{{args}}", &args.join(" "));
    out = out.replace("{{name}}", task);
    for (key, value) in vars {
        out = out.replace(&format!("{{{{{}}}}}", key), value);
    }
    out
}

fn run_one(
    name: &str,
    tasks: &BTreeMap<String, Task>,
    vars: &BTreeMap<String, String>,
    root: &Path,
    args: &[String],
    stack: &mut HashSet<String>,
    executed: &mut HashSet<String>,
) -> Result<(), String> {
    if executed.contains(name) {
        return Ok(());
    }
    if !stack.insert(name.to_string()) {
        return Err(format!("task dependency cycle detected at `{}`", name));
    }
    let task = tasks
        .get(name)
        .ok_or_else(|| format!("unknown task `{}`", name))?;
    for dep in &task.deps {
        run_one(dep, tasks, vars, root, args, stack, executed)?;
    }
    let dir = task
        .dir
        .as_ref()
        .map(|d| root.join(expand(d, vars, args, name)))
        .unwrap_or_else(|| root.to_path_buf());
    if !task.desc.is_empty() {
        eprintln!("[task] {} — {}", name, task.desc);
    }
    for cmd in &task.cmds {
        let command = expand(cmd, vars, args, name);
        eprintln!("[task] {}", command);
        #[cfg(target_os = "windows")]
        let mut process = {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(&command);
            c
        };
        #[cfg(not(target_os = "windows"))]
        let mut process = {
            let mut c = Command::new("sh");
            c.arg("-c").arg(&command);
            c
        };
        process.current_dir(&dir);
        for (key, value) in &task.env {
            process.env(key, expand(value, vars, args, name));
        }
        for (key, value) in vars {
            process.env(key, value);
        }
        let status = process
            .status()
            .map_err(|e| format!("cannot start `{}`: {}", command, e))?;
        if !status.success() {
            return Err(format!(
                "task `{}` failed: `{}` exited with {}",
                name, command, status
            ));
        }
    }
    stack.remove(name);
    executed.insert(name.to_string());
    Ok(())
}

pub fn run(
    path: &Path,
    name: Option<&str>,
    args: &[String],
    list: bool,
) -> Result<(), String> {
    let (file, root) = load(path)?;
    if list || name.is_none() {
        if file.tasks.is_empty() {
            println!("no tasks defined in {}", root.join("wang.tasks.toml").display());
            return Ok(());
        }
        println!("tasks in {}:", root.join("wang.tasks.toml").display());
        for (task_name, task) in &file.tasks {
            if task.desc.is_empty() {
                println!("  {}", task_name);
            } else {
                println!("  {:<20} {}", task_name, task.desc);
            }
        }
        return Ok(());
    }
    let name = name.unwrap();
    let mut stack = HashSet::new();
    let mut executed = HashSet::new();
    run_one(
        name,
        &file.tasks,
        &file.vars,
        &root,
        args,
        &mut stack,
        &mut executed,
    )
}
