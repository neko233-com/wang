// Assert `thread.*` reports the WebAssembly single-thread runtime.
// Usage: node tests/wasm_single_thread_smoke.mjs build/wasm-web-thread
import assert from "node:assert/strict";
import { runBundle } from "./wasm_harness.mjs";

const dir = process.argv[2] ?? "build/wasm-web-thread";
const { code, output, errors, abi } = await runBundle(dir);

assert.equal(code, 0, errors);
assert.equal(
  output,
  [
    "main thread=0 parallel=1",
    "worker 1 thread=0",
    "worker 2 thread=0",
    "main ended",
    "",
  ].join("\n"),
);

console.error(`wang wasm single-thread ok (abi ${abi})`);
