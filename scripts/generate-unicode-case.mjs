// Generate Wang's pinned Unicode 17.0 default casing from Node's UCD-backed
// scalar casing and ECMAScript Unicode binary properties, without downloads.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

if (process.versions.unicode !== "17.0") {
    throw new Error("Unicode 17.0 Node is required, found " + process.versions.unicode);
}
const mode = process.argv.slice(2);
if (mode.length > 1 || (mode.length === 1 && mode[0] !== "--check")) {
    throw new Error("usage: node scripts/generate-unicode-case.mjs [--check]");
}

const path = new URL("../crates/wang-core/src/unicode_case17.bin", import.meta.url);
const upper = [];
const lower = [];
const ranges = [];
const ignorable = /^\p{Case_Ignorable}$/u;
const cased = /^\p{Cased}$/u;

function addMapping(out, cp, input, mapping) {
    if (mapping === input) return;
    const scalars = Array.from(mapping, (s) => s.codePointAt(0));
    if (!scalars.length || scalars.length > 3 || scalars.includes(0)) {
        throw new Error("invalid packed casing for code point " + cp);
    }
    let row = 0n;
    for (let i = 0; i < scalars.length; ++i) {
        row |= BigInt(scalars[i]) << BigInt(21 * i);
    }
    out.push([cp, row]);
}

for (let cp = 0; cp <= 0x10ffff; ++cp) {
    if (cp >= 0xd800 && cp <= 0xdfff) continue;
    const ch = String.fromCodePoint(cp);
    addMapping(upper, cp, ch, ch.toUpperCase());
    addMapping(lower, cp, ch, ch.toLowerCase());
    // Unicode's final sigma rule skips Case_Ignorable before checking Cased.
    const kind = ignorable.test(ch) ? 2 : cased.test(ch) ? 1 : 0;
    if (mode[0] === "--check") {
        const before = (ch + "Σ").toLowerCase().endsWith("ς");
        const after = ("AΣ" + ch + "A").toLowerCase()[1] === "ς";
        if (before !== (kind === 1) || after !== (kind === 0)) {
            throw new Error("default sigma context disagrees with UCD class at U+" + cp.toString(16));
        }
    }
    if (kind !== 0) {
        const previous = ranges.at(-1);
        if (previous && previous[1] + 1 === cp && previous[2] === kind) {
            previous[1] = cp;
        } else {
            ranges.push([cp, cp, kind]);
        }
    }
}

const bytes = Buffer.alloc(16 + 12 * (upper.length + lower.length) + 8 * ranges.length);
bytes.write("WC17", 0, "ascii");
bytes.writeUInt32LE(upper.length, 4);
bytes.writeUInt32LE(lower.length, 8);
bytes.writeUInt32LE(ranges.length, 12);
let offset = 16;
for (const rows of [upper, lower]) {
    for (const [cp, mapping] of rows) {
        bytes.writeUInt32LE(cp, offset);
        bytes.writeBigUInt64LE(mapping, offset + 4);
        offset += 12;
    }
}
for (const [start, end, kind] of ranges) {
    bytes.writeUInt32LE(start, offset);
    bytes.writeUInt32LE(end | (kind << 21), offset + 4);
    offset += 8;
}

if (mode[0] === "--check") {
    if (!readFileSync(path).equals(bytes)) throw new Error("pinned casing table differs");
} else {
    writeFileSync(path, bytes);
}
console.log("Unicode 17.0: " + upper.length + " upper + " + lower.length
    + " lower mappings, " + ranges.length + " context ranges; " + bytes.length + " bytes");
console.log("SHA256 " + createHash("sha256").update(bytes).digest("hex"));
