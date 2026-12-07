// Smoke-test a `wang build --target wasm` bundle without a browser.
// Usage: node tests/wasm_smoke.mjs dist/wasm-hello
import { runBundle } from "./wasm_harness.mjs";

const dir = process.argv[2] ?? "dist/wasm-hello";
const { code, output, errors, abi } = await runBundle(dir);

process.stdout.write(output);
process.stderr.write(errors);
if (code !== 0) {
  console.error(`wang wasm exited with ${code}`);
  process.exit(code);
}

console.error(`wang wasm ok (abi ${abi})`);
