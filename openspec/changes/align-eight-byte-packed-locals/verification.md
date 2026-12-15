# Bounded aligned locals: focused Windows acceptance

The measured executable source was 212e00665d1ca9cb1f3512bf0ead4e78c26b49da,
tree 6320d9a985dd23cf111a3dcb97b83c94dc929490, on Foshan Windows x64 MSVC.
The layout code and fixture match 84698910c27923879625e206db93df75971092cc.
The default shared CLI SHA-256 was
03030E3DB6B3F903021F8A747AD4E875BC612AE96B39B86FEB78DA951A555FEF.

- Focused Rust tests: three VM tests (including the existing four-aligned
  immutable and mutable cases), and the checked admission of an eight-aligned
  place, passed. The new path read and wrote real 8- and 16-byte records under
  an odd 3-word parent, checked real slab allocation alignment and capacity
  reuse, and released both frame marks after each bounds error.
- Format, source VM, ABI 2 build, and self-link were run once. The wrapper
  expected rows.exe, while the successful link wrote rows/main.exe; preserve
  those receipts. The continuation took the original checked archive and
  PE and executed each once in its own source-free directory. The later
  wrapper expected empty stderr in cold mode, but the only message was the
  exact standard installation banner, with no failure diagnostic. No run
  was repeated to silence informational output.
- Source, cold ABI 2 and Win64 PE all wrote the exact five bytes 1212 LF.
  The native slot checked its actual eight-byte stack alignment before use.
  Cold only stderr: the standard single-module installation banner, SHA-256
  E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825.
  Archive SHA-256 C41F3A13901FF5ADA1E3E3A5D422237704559AE9EFC0D1BA638BA487102E4B10;
  PE SHA-256 43465AE46207C73B610F38DC4C5E8F80F2316518B1A1FB89906C8F34F2D3F138.
- All six short Jobs started in their assigned process group, exited zero,
  reached both EOF, and drained naturally to zero. The two targeted spec
  validations passed at 94c2e785 with raw index SHA-256
  57C23E1B1E6C5C4E6CE2DCAB4348EABFF94C640CB8C6A524E6EFFA39384DFC50.

This is a bounded private local with exact checked POD layout. It does not
establish arbitrary fixed or heap arrays, reference-member lifetimes, a
public pointer/view ABI, full Windows acceptance or other OS behavior.
