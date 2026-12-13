import { createInterface } from "node:readline";

switch (process.argv[2]) {
  case "start":
    console.log(6 * 7);
    break;
  case "compute": {
    let s: number = 1;
    for (let i = 0; i < 200_000; i++) s = (s * 31 + i) % 1_000_000_007;
    console.log(s);
    break;
  }
  case "filter":
    createInterface({ input: process.stdin, crlfDelay: Infinity }).on("line", (line: string) => {
      const text = line.trim();
      if (text.startsWith("ERR ")) console.log(text);
    });
    break;
  default:
    throw new Error("invalid workload");
}
