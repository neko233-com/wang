// Shared Node harness for `wang build --target wasm` bundles.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export async function runBundle(dir) {
  const runtime = readFileSync(join(dir, "wang_wasm.wasm"));
  const bundle = readFileSync(join(dir, "bundle.json"));

  let memory;
  let output = "";
  let errors = "";
  const imports = {
    env: {
      wang_host_print(ptr, len, isErr) {
        const bytes = new Uint8Array(memory.buffer, ptr, len);
        const text = new TextDecoder().decode(bytes);
        if (isErr !== 0) errors += text;
        else output += text;
      },
      wang_host_now_ms() {
        return Date.now();
      },
    },
  };

  const { instance } = await WebAssembly.instantiate(runtime, imports);
  const wasm = instance.exports;
  memory = wasm.memory;
  const pointer = wasm.wang_alloc(bundle.length);
  new Uint8Array(memory.buffer, pointer, bundle.length).set(bundle);
  const code = wasm.wang_run_bundle(pointer, bundle.length);
  wasm.wang_free(pointer, bundle.length);

  return { code, output, errors, abi: wasm.wang_abi_version() };
}
