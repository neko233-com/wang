#!/usr/bin/env node
// Static smoke test for the Wang website. No external dependencies.
import { existsSync, readFileSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "site");
const required = [
  "index.html",
  "styles.css",
  "app.js",
  "docs/index.html",
  "docs/docs.css",
  "tutorial/index.html",
  "playground/index.html",
  "playground/wang_wasm.wasm",
  "playground/bundle.json",
  "releases.json",
  "install.ps1",
  "install.sh",
  "assets/favicon.svg",
  "assets/og.svg",
  "404.html",
  "robots.txt",
  "sitemap.xml",
];
let failed = 0;
for (const rel of required) {
  const path = join(root, rel);
  if (!existsSync(path)) {
    console.error(`missing: site/${rel}`);
    failed++;
  }
}

const pages = ["index.html", "docs/index.html", "tutorial/index.html", "404.html"];
for (const page of pages) {
  const path = join(root, page);
  if (!existsSync(path)) continue;
  const html = readFileSync(path, "utf8");
  const local = [...html.matchAll(/(?:href|src)="(\/(?!\/)[^"#?]*)/g)].map((m) => m[1]);
  for (const link of new Set(local)) {
    if (link === "/") continue;
    let target = join(root, link);
    if (link.endsWith("/")) target = join(target, "index.html");
    if (!existsSync(target)) {
      console.error(`broken local link in ${page}: ${link}`);
      failed++;
    }
  }
  if (!html.includes("<title>")) {
    console.error(`missing title in ${page}`);
    failed++;
  }
}

const app = readFileSync(join(root, "app.js"), "utf8");
for (const probe of ["api.github.com", "releases.json", "ghfast.top", "gh-proxy.com", "versionSelect"]) {
  if (!app.includes(probe)) {
    console.error(`app.js missing expected download logic: ${probe}`);
    failed++;
  }
}

try {
  const releases = JSON.parse(readFileSync(join(root, "releases.json"), "utf8"));
  if (!Array.isArray(releases) || releases.length === 0) {
    console.error("releases.json must be a non-empty array");
    failed++;
  }
} catch (err) {
  console.error(`releases.json is not valid JSON: ${err.message}`);
  failed++;
}

const wasm = statSync(join(root, "playground", "wang_wasm.wasm")).size;
if (wasm < 100_000) {
  console.error(`playground wasm looks wrong: ${wasm} bytes`);
  failed++;
}

if (failed) {
  console.error(`site smoke failed: ${failed} issue(s)`);
  process.exit(1);
}
console.log(`site smoke ok: ${pages.length} pages, wasm ${(wasm / 1024).toFixed(0)} KB`);
