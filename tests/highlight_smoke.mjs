#!/usr/bin/env node
// Smoke test for the zero-dependency Wang web highlighter. No external deps.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const hl = require(join(root, "site", "assets", "wang-highlight.js"));

let failed = 0;
const fail = (msg) => { console.error(msg); failed++; };
const ok = (cond, msg) => { if (!cond) fail(msg); };

const sample = `@component(priority = 10)
class Player implements Combat {
    readonly id: int;
    hp: int = 100;

    @command("buff")
    fn buff(mult: int) -> int {
        // 热重载后字段值保留
        return self.hp * mult;
    }
}

async fn main() {
    let p = new Player { id: 1, hp: 120 };
    io.println("player={p.name} hp={p.hp}");
    let raw = r#"{"hp":100}"#;
    for i in 1..4 { p.hp += i; }
}`;

ok(hl.version, "missing version");
ok(hl.defaultTheme === "vscode", "default theme must be vscode");
ok(Array.isArray(hl.themes) && hl.themes.length >= 3, "expected at least 3 themes");
for (const id of ["vscode", "jetbrains", "monokai", "github"]) {
  ok(hl.themes.some((t) => t.id === id), `missing theme: ${id}`);
}

ok(hl.looksLikeWang(sample) === true, "Wang sample not detected");
ok(hl.looksLikeWang("$ wang run player.wang\nhello wang\ntotal=42") === false, "shell transcript detected as Wang");
ok(hl.looksLikeWang("curl -fsSL https://wang.neko233.com/install.sh | sh") === false, "install command detected as Wang");
ok(hl.looksLikeWang('{"hp":100,"name":"Neko"}') === false, "JSON detected as Wang");
ok(hl.looksLikeWang("wang build-cpp examples/hello.wang -o build") === false, "CLI command detected as Wang");

const html = hl.highlight(sample, { lineNumbers: true });
ok(html.startsWith('<span class="ln">1</span>'), "line numbers must start at 1");
const opens = (html.match(/<span/g) || []).length;
const closes = (html.match(/<\/span>/g) || []).length;
ok(opens === closes, `unbalanced spans: ${opens} open / ${closes} close`);
for (const cls of ["hl-ann", "hl-kw", "hl-cls", "hl-type", "hl-fn", "hl-com", "hl-self", "hl-num", "hl-str", "hl-prop", "hl-op"]) {
  ok(html.includes(`class="${cls}"`), `missing token class: ${cls}`);
}
ok(html.includes('<span class="hl-kw">class</span>'), "class keyword not highlighted");
ok(html.includes('<span class="hl-ann">@component</span>'), "annotation not highlighted");
ok(html.includes('<span class="hl-str">r#&quot;{&quot;hp&quot;:100}&quot;#</span>'), "raw string not highlighted");
ok(html.includes('<span class="hl-self">self</span>'), "self not highlighted");
ok(hl.highlight("list.new()").includes('<span class="hl-fn">new</span>'), "method call after dot not highlighted as function");

const annotated = hl.highlight('@a(x = 1)\nfn main() {\n    io.println("y");\n}\nclass B { }');
const parenAt = annotated.indexOf('<span class="hl-punc">)</span>');
const fnAt = annotated.indexOf('<span class="hl-kw">fn</span>');
ok(parenAt > 0 && fnAt > parenAt, "annotation arguments swallowed the rest of the code");
ok(!annotated.endsWith('<span class="hl-punc">)</span>'), "annotation left a stray closing paren at the end");

const escaped = hl.highlight('<img src=x onerror="alert(1)"> and </span><script>');
ok(!escaped.includes("<img"), "raw <img> leaked into highlighted output");
ok(!escaped.includes("<script"), "raw <script> leaked into highlighted output");
ok(escaped.includes("&lt;"), "expected escaped markup");

const plain = hl.highlight("fn main() {}");
ok(!plain.includes('class="ln"'), "line numbers should be opt-in");

function decodeEntities(text) {
  return text
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, "&");
}

function stripTags(text) {
  return decodeEntities(text.replace(/<[^>]*>/g, ""));
}

const docsPath = join(root, "site", "docs", "index.html");
const docs = readFileSync(docsPath, "utf8");
let checked = 0;
for (const match of docs.matchAll(/<pre([^>]*)>([\s\S]*?)<\/pre>/g)) {
  const attrs = match[1] || "";
  const text = stripTags(match[2]);
  const isWangShaped = /\bfn\s+[A-Za-z_]\w*\s*\(|\bclass\s+[A-Za-z_]\w*|\binterface\s+[A-Za-z_]\w*|\b(hot\s+)?var\s+[A-Za-z_]\w*/.test(text);
  const isTerm = /\bterm\b/.test(attrs) || /^\s*\$ /m.test(text) || /^\s*# 一行安装/m.test(text);
  if (isTerm) {
    ok(!hl.looksLikeWang(text), `terminal/shell block must not be highlighted: ${text.slice(0, 40).replace(/\n/g, " ")}`);
    continue;
  }
  if (isWangShaped) {
    checked++;
    ok(hl.looksLikeWang(text), `Wang block skipped by auto-detect: ${text.slice(0, 48).replace(/\n/g, " ")}`);
  }
}
ok(checked >= 10, `expected >=10 Wang blocks in docs, checked ${checked}`);

if (failed) {
  console.error(`highlight smoke failed: ${failed} issue(s)`);
  process.exit(1);
}
console.log(`highlight smoke ok: ${hl.themes.length} themes, ${checked} docs blocks detected`);
