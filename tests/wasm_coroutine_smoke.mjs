// Assert the WebAssembly single-thread FIFO coroutine scheduler.
// Usage: node tests/wasm_coroutine_smoke.mjs build/wasm-coroutine
import assert from "node:assert/strict";
import { runBundle } from "./wasm_harness.mjs";

const dir = process.argv[2] ?? "build/wasm-coroutine";
const { code, output, errors, abi } = await runBundle(dir);

assert.equal(code, 0, errors);
assert.equal(
  output,
  [
    "main start",
    "main spawned 2 coroutines",
    "worker 1 tick 0",
    "worker 1 tick 1",
    "worker 1 tick 2",
    "worker 1 done",
    "worker 2 tick 0",
    "worker 2 tick 1",
    "worker 2 tick 2",
    "worker 2 done",
    "main end",
    "",
  ].join("\n"),
);

console.error(`wang wasm coroutine ok (abi ${abi})`);
