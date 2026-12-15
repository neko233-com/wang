# Focused Windows plan (not measured)

Use one approved integrated source and the default shared CLI. Rebuild only the private Windows x64 Types object once from the six names and bytes in `crates/wang-aot/build_support/windows_types.inputs`. Verify the corresponding marker and all four objects in the CLI. Do not reuse an older executable for this consumer. Run each command under a private, pre-enrolled bounded Job with a fresh home, requiring exit 0, both EOFs and zero active children. Stop at the first difference.

Use an isolated byte-identical copy of [the consumer](../../../tests/fixtures/yaml-plain-scalars.wang) named `main.wang`.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
wang format tests/fixtures/yaml-plain-scalars.wang --check
openspec validate tag-native-yaml-plain-scalars --strict
openspec validate stdlib-serialization --type spec --strict
```

Confirm the archive contains exactly its entry (ABI 2, matching source), and the manifest identifies the self-linked AMD64 PE32+ image. Move the scratch source aside and use a cold directory containing only the archive. The only permitted additional stderr is the package installation notice from the cold loader.

The expected output is independent of either parser: six explicit flag readings, twelve integer observations (including both tag transitions and signed 64-bit endpoints) and eleven UTF-8 byte strings written here in hexadecimal. Each numeric result must also match its JSON scalar serialization. Compare the following **29 LF-terminated lines, 624 bytes** exactly in each of the three modes.

```text
hot:bool:true
cold:bool:false
music:bool:true
muted:bool:false
ready:bool:true
paused:bool:false
zero:int:0
plusZero:int:0
minusZero:int:0
gain:int:42
loss:int:-42
id:int:9007199254740993
inlineMax:int:2305843009213693951
wideNext:int:2305843009213693952
inlineMin:int:-2305843009213693952
widePrev:int:-2305843009213693953
low:int:-9223372036854775808
high:int:9223372036854775807
engine:text:77616e67
plant:text:74726565
effect:text:666c616d65
mixed:text:54725565
width:text:31367078
code:text:303037
plusCode:text:2b303037
minusCode:text:2d303037
switchText:text:74727565
numberText:text:2d3432
title:text:e78cab00e99fb3
```

The range and wide-allocation refusal paths are **source review only**: a recognized nonzero decimal must pass the shared unsigned-magnitude limit and consume its entire token; failure cannot fall through to the text branch. A null wide allocation records failure before any member access, and the numeric parser propagates it before publication. Do not infer fault injection, an observed range diagnostic, general YAML parity or a full string contract from this healthy set.
