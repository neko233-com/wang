// The manifest is canonical-objects-first, then lexical. Use its order
// verbatim at both validation and link time, including any fallback names.
pub const RUNTIME_X64_WIN_PREFIX: &str = "runtime-fs-x64-windows";
pub const RUNTIME_TYPES_PREFIX: &str = "runtime-types-";

pub fn selected_index<'a>(mut names: impl Iterator<Item = &'a str>, prefix: &str) -> Option<usize> {
    names.position(|name| name.starts_with(prefix))
}
