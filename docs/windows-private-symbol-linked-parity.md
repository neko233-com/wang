# Standalone Windows private-label parity gate

This is a fixture specification, not build or execution evidence. It does not
claim program confidentiality or change any public ABI, default or release.

## Link-only step

On the qualified Windows x64 MSVC machine, use the already established
bounded in-process AOT harness. Select exactly
`linker::private_symbols_link_test::ordinary_win64_private_symbol_links_have_the_same_public_image_contract`
with `--ignored --exact`. Keep `WANG_AOT_CC` absent. Provision a dedicated,
owned, non-reparse absolute scratch parent through
`WANG_TEST_PRIVATE_SYMBOL_PARITY_DIR`; the fixture creates a new child named
`private-symbol-parity-v1` with two fresh output directories. It refuses an
existing directory. Do not point it at a source or release output path.

The same checked Wang input is built by the normal standalone AOT route and
the explicit private-label Rust API. Require both COFF objects and both
actual linked AMD64 PE32+ images, with a combined material budget of **8 MiB**.
No maps, packs, caches, overlays, or other files belong in those directories.
The gate checks the original versus replaced private object label, preserved
public and entry object labels, equivalent named PE imports, empty PE exports,
console subsystem, entry RVA inside text, physical section ends, and the
measured hashes. It does not run either program.

Preserve the exact input and real emitted SHA-256 values from the single
`private-symbol-win64-link/1` line and independently rehash the held output
files. Record the normal embedded FS, Types, Sync, and Log object digests.
These are link results only; identical PE hashes do not substitute for two
separate execution receipts.

## Independent behavior steps

After link-only success and separate approval, copy each held, hashed PE to
its own fresh owned directory containing **only that PE**. Never place source,
an archive, an object, a pack report, or a runtime companion in either
execution directory. Rehash each copy, hold the actual file against replacement,
and start that PE before execution in its own Windows Job with **active process
cap 1**, a bounded deadline, and separate stdout and stderr capture. The two
jobs may run at the same time because they share no output path or fixture state.

For each route independently require original signed exit status 0, exact raw
stdout `42\n`, empty stderr, both streams at EOF, and natural terminal active
count zero. Record two distinct process custody receipts even if the linked
images are byte-identical. A rejected or timed-out run is not parity.

Keep immutable receipts and artifacts required by the verification owner.
When explicitly cleared, remove only the known exact copied image paths and
the fixture's four linked files, then remove their own directories only if
empty. Do not recursively delete the scratch parent, touch unrelated Wang
processes, or remove any file whose identity is uncertain.
