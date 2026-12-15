# Focused verification plan

Pending Windows execution. No rejected source is an executable fixture.

- `cargo test --locked --offline -j 2 -p wang-core --test global_interface_initialization`
  uses the normal source checker. Inspect the exact root span, reader and
  declaration notes, argument precedence and the independent qualified bindings.
- Copy only `tests/f2-global-interface-read.test.wang` to a fresh `main.wang`.
  Compare `wang run main.wang`, a source-free `wang run program.wanglib` after
  `wang build-lib main.wang -o program.wanglib`, and a fresh AMD64 executable
  from `wang build main.wang --no-plugins -o native`. Use the same candidate
  compiler and isolated archive directory. Expected stdout: `12\n23\n`,
  exit zero. The first implementation runs before the view exists; the
  second is reached through a stable alias only after the view is initialized.
- `openspec validate check-immutable-interface-initializers --strict`
- `openspec validate language-core --type spec --strict`

This evidence would cover only these statically proven interface edges and
their positive consumer, not unknown dynamic receivers or all nullability.
