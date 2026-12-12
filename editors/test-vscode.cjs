const assert = require('node:assert/strict');
const { format } = require('./vscode/extension');
const grammar = require('./vscode/syntaxes/wang.tmLanguage.json');
const { readFileSync } = require('node:fs');
const path = require('node:path');

async function test(cli) {
    const sample = 'fn main() {\r\nlet n = 1;   // 汪\r\n}\r\n';
    const result = await format(sample, cli);
    assert.equal(result, sample.replace('let', '    let'));
    assert.equal(await format(result, cli), result);
    await assert.rejects(format('fn main() { let a = ; }', cli), /refusing to format/);
    await assert.rejects(format(sample, './wang'), /absolute/);

    const primitive = new RegExp('^(?:' + grammar.repository.types.patterns[0].match + ')$');
    const source = readFileSync(path.join(__dirname, '../crates/wang-core/src/types.rs'), 'utf8');
    const names = [...source.matchAll(/"(\w+)" => Type::\w+/g)].map(m => m[1]);
    assert.ok(names.includes('int64'));
    for (const name of names) assert.ok(primitive.test(name), 'Missing Wang type: ' + name);
    for (const short of ['i32', 'i64', 'f64']) assert.ok(!primitive.test(short));
}

test(process.argv[2]).catch(error => { console.error(error); process.exitCode = 1; });
