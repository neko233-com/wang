//! Explicit OS yield for the ordinary Win64 freestanding path.
//! This does not park a Wang continuation or promise which thread runs next.
use super::*;

impl AotCompiler<'_> {
    pub(super) fn lower_thread_yield(
        &mut self, builder: &mut FunctionBuilder, args: &[Expr],
    ) -> Result<Value, String> {
        if !args.is_empty() { return Err("AOT Thread.YieldNow takes no arguments".into()); }
        if !self.self_link_win64 || self.runtime.plugin.is_some() {
            return Err(
                "AOT Thread.YieldNow requires the default Win64 MSVC self-linker with --no-plugins".into()
            );
        }
        // The Windows std::thread::yield_now used by the VM invokes the
        // same Win32 routine. Its BOOL acknowledges an OS scheduling choice,
        // not a Wang value, failure, cancellation or guarantee of fairness.
        // The freestanding linker binds this raw Win32 import to kernel32.
        let switch = self.hosted_import("SwitchToThread", &[], &[types::I32])?;
        self.call_runtime(builder, switch, &[]);
        Ok(builder.ins().iconst(types::I64, 0))
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;
    use cranelift_object::object::{self, Object, ObjectSection, ObjectSymbol, RelocationTarget, SectionKind};

    #[test]
    fn thread_yield_emits_only_a_reachable_win64_os_relocation() {
        let root = "fn main() { Thread.YieldNow(); }";
        let unused = "fn unused() { Thread.YieldNow(); } fn main() {}";
        for (source, expected) in [(root, 1), (unused, 0)] {
            let build = crate::tests::in_memory_build(source);
            let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
            let (bytes, _, _) = compiler.compile().unwrap();
            let file = object::File::parse(bytes.as_slice()).unwrap();
            let undefined = file.symbols().filter(|s| {
                s.is_undefined() && s.name().ok() == Some("SwitchToThread")
            }).count();
            let relocations = file.sections().filter(|s| s.kind() == SectionKind::Text)
                .flat_map(|s| s.relocations())
                .filter(|(_, reloc)| {
                    let RelocationTarget::Symbol(index) = reloc.target() else { return false };
                    file.symbol_by_index(index).is_ok_and(|s|
                        s.is_undefined() && s.name().ok() == Some("SwitchToThread"))
                }).count();
            assert_eq!((undefined, relocations), (expected, expected));
        }

        let build = crate::tests::in_memory_build(root);
        let plugin = AotCompiler::new(&build, true, None, Vec::new(), false).unwrap();
        assert!(plugin.compile().unwrap_err().contains("--no-plugins"));
        let cross = AotCompiler::new(&build, false, Some("x86_64-unknown-linux-gnu"), Vec::new(), false).unwrap();
        assert!(cross.compile().unwrap_err().contains("default Win64 MSVC self-linker"));
    }
}
