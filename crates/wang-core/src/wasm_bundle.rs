use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::driver::Build;

/// The WebAssembly runtime is built from the `wang-wasm` crate. A prebuilt
/// copy is embedded so `wang build --target wasm` can produce a web bundle
/// without a Rust toolchain on the user's machine.
const EMBEDDED_RUNTIME: &[u8] = include_bytes!("../assets/wang_wasm.wasm");

pub fn build_wasm(build: &Build, out: Option<&Path>) -> Result<(), String> {
    let out_dir = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("build").join("wasm"));
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("cannot create {}: {}", out_dir.display(), e))?;

    let bundle = make_bundle(build)?;
    let bundle_text = serde_json::to_string_pretty(&bundle)
        .map_err(|e| format!("cannot serialize wasm bundle: {}", e))?;
    fs::write(out_dir.join("bundle.json"), &bundle_text)
        .map_err(|e| format!("cannot write bundle.json: {}", e))?;

    let runtime = locate_runtime().unwrap_or_else(|| EMBEDDED_RUNTIME.to_vec());
    fs::write(out_dir.join("wang_wasm.wasm"), runtime)
        .map_err(|e| format!("cannot write wang_wasm.wasm: {}", e))?;

    let entry_name = bundle["entry"].as_str().unwrap_or("main.wang");
    let entry_source = bundle["files"]
        .as_array()
        .and_then(|files| {
            files
                .iter()
                .find(|file| file["name"].as_str() == Some(entry_name))
        })
        .and_then(|file| file["source"].as_str())
        .unwrap_or("");

    // Inline the bundle so the page works from any static server without a
    // second fetch. The wasm binary still has to be served over HTTP.
    let inline_bundle = bundle_text.replace("</", "<\\/");
    let initial_source = serde_json::to_string(entry_source)
        .map_err(|e| format!("cannot serialize entry source: {}", e))?
        .replace("</", "<\\/");
    let html = INDEX_HTML
        .replace("__WANG_BUNDLE__", &inline_bundle)
        .replace("__WANG_ENTRY__", entry_name)
        .replace("__WANG_SOURCE__", &initial_source)
        .replace("__WANG_VERSION__", env!("CARGO_PKG_VERSION"));
    fs::write(out_dir.join("index.html"), html)
        .map_err(|e| format!("cannot write index.html: {}", e))?;

    println!(
        "wang wasm: wrote {} (bundle: {} module(s), runtime: {} KB)",
        out_dir.display(),
        build.program.modules.len(),
        runtime_kb()
    );
    println!(
        "wang wasm: serve it with `python -m http.server -d {}` and open http://localhost:8000",
        out_dir.display()
    );
    Ok(())
}

fn runtime_kb() -> usize {
    locate_runtime()
        .map(|bytes| bytes.len() / 1024)
        .unwrap_or(EMBEDDED_RUNTIME.len() / 1024)
}

fn locate_runtime() -> Option<Vec<u8>> {
    if let Ok(path) = std::env::var("WANG_WASM_RUNTIME") {
        if let Ok(bytes) = fs::read(path) {
            return Some(bytes);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("wang_wasm.wasm"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(
            cwd.join("target")
                .join("wasm32-unknown-unknown")
                .join("release")
                .join("wang_wasm.wasm"),
        );
    }
    candidates
        .into_iter()
        .find_map(|path| fs::read(path).ok())
}

fn make_bundle(build: &Build) -> Result<serde_json::Value, String> {
    let root = build
        .root
        .canonicalize()
        .unwrap_or_else(|_| build.root.clone());
    let entry = module_name(&build.program.modules[build.program.entry], &root);
    let mut files = Vec::new();
    for module in &build.program.modules {
        let name = module_name(module, &root);
        files.push(json!({
            "name": name,
            "source": module.source.text,
        }));
    }
    Ok(json!({
        "format": "wang-bundle/1",
        "entry": entry,
        "files": files,
    }))
}

fn module_name(module: &crate::checker::CheckedModule, root: &Path) -> String {
    let path = &module.source.path;
    if let Ok(relative) = path.strip_prefix(root) {
        let name = relative.to_string_lossy().replace('\\', "/");
        if !name.is_empty() && !name.starts_with("../") {
            return name;
        }
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&module.path)
        .to_string()
}

const INDEX_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Wang · WebAssembly playground</title>
<style>
  :root {
    --bg: #0b0e14;
    --panel: #121722;
    --line: #1e2635;
    --text: #d7dee9;
    --muted: #7d8aa0;
    --accent: #7ee787;
    --accent-2: #79c0ff;
    --danger: #ff7b72;
  }
  * { box-sizing: border-box; }
  body {
    margin: 0; min-height: 100vh;
    background: radial-gradient(1200px 600px at 15% -10%, #16324a 0%, transparent 55%),
                radial-gradient(900px 500px at 100% 0%, #2d1b4e 0%, transparent 50%),
                var(--bg);
    color: var(--text);
    font: 14px/1.55 ui-monospace, SFMono-Regular, "Cascadia Code", Menlo, Consolas, monospace;
  }
  header {
    display: flex; align-items: center; gap: 14px;
    padding: 18px 24px; border-bottom: 1px solid var(--line);
    background: rgba(11, 14, 20, .72); backdrop-filter: blur(10px);
    position: sticky; top: 0; z-index: 2;
  }
  .logo {
    display: grid; place-items: center; width: 34px; height: 34px;
    border: 1px solid #2f6f4f; border-radius: 9px;
    color: var(--accent); font-weight: 700; font-size: 18px;
    box-shadow: 0 0 24px rgba(126, 231, 135, .12) inset;
  }
  h1 { font-size: 15px; margin: 0; letter-spacing: .08em; font-weight: 600; }
  .sub { color: var(--muted); font-size: 12px; }
  .spacer { flex: 1; }
  .chip {
    border: 1px solid var(--line); color: var(--muted);
    padding: 4px 9px; border-radius: 999px; font-size: 11px;
  }
  main {
    display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 16px; padding: 16px; max-width: 1500px; margin: 0 auto;
    height: calc(100vh - 71px);
  }
  @media (max-width: 900px) {
    main { grid-template-columns: 1fr; height: auto; }
  }
  @media (max-width: 700px) {
    header { padding: 12px 14px; gap: 10px; }
    header .chip { display: none; }
    header .sub { display: none; }
    main { padding: 10px; gap: 10px; }
    .panel { border-radius: 10px; }
    .panel-head { padding: 9px 11px; }
    .editor-wrap { min-height: 42vh; }
    .editor-wrap #highlight,
    .editor-wrap textarea { padding: 12px; font-size: 12px; line-height: 1.55; }
    pre { min-height: 220px; padding: 12px; }
    .toolbar { padding: 9px 11px; }
    button { padding: 8px 14px; }
  }
  .panel {
    background: linear-gradient(180deg, rgba(24, 31, 44, .92), rgba(15, 20, 30, .92));
    border: 1px solid var(--line); border-radius: 14px;
    overflow: hidden; display: flex; flex-direction: column; min-height: 0;
    box-shadow: 0 18px 50px rgba(0, 0, 0, .28);
  }
  .panel-head {
    display: flex; align-items: center; gap: 10px;
    padding: 10px 12px; border-bottom: 1px solid var(--line);
    color: var(--muted); font-size: 12px;
  }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: #2f3b4f; }
  .dot.green { background: var(--accent); box-shadow: 0 0 10px var(--accent); }
  textarea {
    flex: 1; width: 100%; min-height: 320px; resize: none;
    border: 0; outline: 0; padding: 16px; background: transparent; color: var(--text);
    font: inherit; line-height: 1.6; tab-size: 4;
  }
  .editor-wrap { position: relative; flex: 1; min-height: 320px; }
  .editor-wrap #highlight,
  .editor-wrap textarea {
    position: absolute; inset: 0; width: 100%; height: 100%;
    margin: 0; padding: 16px; font: inherit; line-height: 1.6; tab-size: 4;
    white-space: pre-wrap; word-break: break-word; overflow: auto;
  }
  .editor-wrap #highlight {
    z-index: 1; background: transparent; color: var(--text);
    pointer-events: none; overflow: hidden;
  }
  .editor-wrap textarea {
    z-index: 2; min-height: 0; background: transparent; color: transparent;
    caret-color: var(--text); border: 0; outline: 0; resize: none;
  }
  .editor-wrap textarea::selection { background: rgba(121, 192, 255, .26); }
  .toolbar {
    display: flex; gap: 8px; align-items: center;
    padding: 10px 12px; border-top: 1px solid var(--line);
  }
  button {
    appearance: none; border: 1px solid #2f6f4f; border-radius: 8px;
    background: #173225; color: var(--accent); font: inherit;
    padding: 7px 14px; cursor: pointer; transition: .15s ease;
  }
  button:hover { background: #1d4230; transform: translateY(-1px); }
  button.secondary { border-color: var(--line); background: transparent; color: var(--muted); }
  kbd {
    border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 5px;
    padding: 1px 5px; color: var(--muted); font-size: 11px;
  }
  pre {
    margin: 0; padding: 16px; min-height: 320px; overflow: auto;
    white-space: pre-wrap; word-break: break-word; flex: 1;
  }
  .out { color: var(--text); }
  .err { color: var(--danger); }
  .ok { color: var(--accent); }
  .status { margin-left: auto; font-size: 11px; }
  .status.running { color: var(--accent-2); }
  .status.failed { color: var(--danger); }
</style>
<link rel="stylesheet" href="/assets/wang-highlight.css">
</head>
<body>
<header>
  <div class="logo">W</div>
  <div>
    <h1>WANG</h1>
    <div class="sub">game-first language · WebAssembly interpreter</div>
  </div>
  <div class="spacer"></div>
  <span class="chip">wang __WANG_VERSION__</span>
  <span class="chip">wasm32 · no native codegen</span>
</header>
<main>
  <section class="panel">
    <div class="panel-head"><span class="dot green"></span><span>__WANG_ENTRY__</span><span class="status" id="status">ready</span></div>
    <div class="editor-wrap">
      <pre id="highlight" class="hl-wang" aria-hidden="true" data-hl="off"></pre>
      <textarea id="editor" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="Wang source editor"></textarea>
    </div>
    <div class="toolbar">
      <button id="run">Run</button>
      <button id="reset" class="secondary">Reset</button>
      <span class="sub"><kbd>Ctrl</kbd> + <kbd>Enter</kbd></span>
    </div>
  </section>
  <section class="panel">
    <div class="panel-head"><span class="dot"></span><span>stdout / stderr</span><span class="status" id="exit"></span></div>
    <pre id="output" class="out">Press Run to execute this bundle inside the WebAssembly runtime.
Coroutines run cooperatively on the page thread; sockets and files are unavailable in the browser sandbox.</pre>
  </section>
</main>
<script src="/assets/wang-highlight.js"></script>
<script>
const bundle = __WANG_BUNDLE__;
const entry = "__WANG_ENTRY__";
const initialSource = __WANG_SOURCE__;
const editor = document.getElementById('editor');
const highlightEl = document.getElementById('highlight');
const output = document.getElementById('output');
const status = document.getElementById('status');
const exitLabel = document.getElementById('exit');
editor.value = initialSource;

function paintEditor() {
  if (!window.WangHighlight) return;
  highlightEl.innerHTML = WangHighlight.highlight(editor.value);
}
function syncEditorScroll() {
  highlightEl.scrollTop = editor.scrollTop;
  highlightEl.scrollLeft = editor.scrollLeft;
}
paintEditor();
editor.addEventListener('input', paintEditor);
editor.addEventListener('scroll', syncEditorScroll, { passive: true });
window.addEventListener('resize', syncEditorScroll);

let wasm = null;
let memory = null;
let decoder = new TextDecoder();
let encoder = new TextEncoder();

function append(text, isErr) {
  const span = document.createElement('span');
  span.className = isErr ? 'err' : 'out';
  span.textContent = text;
  output.appendChild(span);
  output.scrollTop = output.scrollHeight;
}

function setStatus(text, cls) {
  status.textContent = text;
  status.className = 'status ' + (cls || '');
}

async function load() {
  setStatus('loading runtime', 'running');
  try {
    const response = await fetch('wang_wasm.wasm');
    if (!response.ok) throw new Error('HTTP ' + response.status + ' loading wang_wasm.wasm');
    const imports = {
      env: {
        wang_host_print(ptr, len, isErr) {
          const bytes = new Uint8Array(memory.buffer, ptr, len);
          append(decoder.decode(bytes), isErr !== 0);
        },
        wang_host_now_ms() { return Date.now(); }
      }
    };
    const result = await WebAssembly.instantiateStreaming(response, imports);
    wasm = result.instance.exports;
    memory = wasm.memory;
    setStatus('ready', 'ok');
  } catch (error) {
    setStatus('runtime failed', 'failed');
    append('Cannot load the Wang wasm runtime: ' + error.message + '\nServe this directory over HTTP (file:// is blocked by browsers).\n', true);
  }
}

function run() {
  if (!wasm) return;
  output.textContent = '';
  exitLabel.textContent = '';
  const files = bundle.files.map(file => file.name === entry
    ? { name: file.name, source: editor.value }
    : file);
  const payload = JSON.stringify({ entry, files });
  const bytes = encoder.encode(payload);
  const ptr = wasm.wang_alloc(bytes.length);
  new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
  setStatus('running', 'running');
  const started = performance.now();
  let code = 70;
  try {
    code = wasm.wang_run_bundle(ptr, bytes.length);
  } catch (error) {
    append('runtime trap: ' + error.message + '\n', true);
    code = 70;
  } finally {
    wasm.wang_free(ptr, bytes.length);
  }
  const elapsed = (performance.now() - started).toFixed(1);
  exitLabel.textContent = 'exit ' + code + ' · ' + elapsed + ' ms';
  exitLabel.className = 'status ' + (code === 0 ? 'ok' : 'failed');
  setStatus(code === 0 ? 'done' : 'failed', code === 0 ? 'ok' : 'failed');
}

document.getElementById('run').addEventListener('click', run);
document.getElementById('reset').addEventListener('click', () => {
  editor.value = initialSource;
  paintEditor();
  output.textContent = 'Reset. Press Run to execute again.\n';
  exitLabel.textContent = '';
  setStatus('ready', 'ok');
});
editor.addEventListener('keydown', event => {
  if (event.key === 'Tab') {
    event.preventDefault();
    const start = editor.selectionStart;
    editor.setRangeText('    ', start, editor.selectionEnd, 'end');
  }
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault();
    run();
  }
});
load();
</script>
</body>
</html>
"##;
