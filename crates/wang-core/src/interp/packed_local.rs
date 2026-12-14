//! Raw words for checked locals only; no Value slots or borrowed row handles.
use crate::{ast::ExprId, ir::PackedRecordLayout};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PackedFrame {
    start: usize,
    declaration: Option<ExprId>,
}

#[derive(Debug, Default)]
pub(super) struct PackedLocalWords {
    words: Vec<u32>,
    frame: PackedFrame,
    #[cfg(test)]
    growths: usize,
    #[cfg(test)]
    peak_words: usize,
}

impl PackedLocalWords {
    pub(super) fn enter(&mut self) -> PackedFrame {
        std::mem::replace(
            &mut self.frame,
            PackedFrame {
                start: self.words.len(),
                declaration: None,
            },
        )
    }

    pub(super) fn leave(&mut self, parent: PackedFrame) {
        self.words.truncate(self.frame.start);
        self.frame = parent;
    }

    pub(super) fn reserve(
        &mut self,
        declaration: ExprId,
        layout: PackedRecordLayout,
    ) -> Option<()> {
        if self.frame.declaration.is_some() || self.words.len() != self.frame.start {
            return None;
        }
        let end = self.frame.start + layout.rows() * layout.row_words();
        #[cfg(test)]
        {
            self.growths += usize::from(end > self.words.capacity());
            self.peak_words = self.peak_words.max(end);
        }
        self.words.resize(end, 0);
        self.frame.declaration = Some(declaration);
        Some(())
    }

    fn row(
        &self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
    ) -> Option<std::ops::Range<usize>> {
        if self.frame.declaration != Some(declaration) {
            return None;
        }
        let range = layout.word_range(index)?;
        Some(self.frame.start + range.start..self.frame.start + range.end)
    }

    pub(super) fn write(
        &mut self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
        value: [u32; 4],
    ) -> Option<()> {
        let range = self.row(declaration, layout, index)?;
        self.words
            .get_mut(range)?
            .copy_from_slice(&value[..layout.row_words()]);
        Some(())
    }

    pub(super) fn read(
        &self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
    ) -> Option<[u32; 4]> {
        let range = self.row(declaration, layout, index)?;
        let mut value = [0; 4];
        value[..layout.row_words()].copy_from_slice(self.words.get(range)?);
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use crate::{driver::build_sources, BufferHost, Value, Vm};

    #[test]
    fn real_packed_pod_calls_reuse_one_raw_area_and_release_nested_frames() {
        let source = include_str!("../../../../tests/checked-packed-local-record-arrays.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let module = project.entry;
        let mut vm = Vm::new(BufferHost::new());
        vm.load(project, false).unwrap();
        assert_eq!(vm.packed_local_words.words.capacity(), 0);
        assert!(matches!(
            vm.run_function(module, "duet", vec![Value::Int(1)])
                .unwrap(),
            Value::Record([_, _, 2, 0])
        ));
        let state = &vm.packed_local_words;
        assert_eq!(state.peak_words, 30); // 2 and 8 live, 3 words per row
        assert!(state.words.is_empty());
        assert!(state.growths > 0);
        let (ptr, capacity, growths) =
            (state.words.as_ptr(), state.words.capacity(), state.growths);
        for index in [-1, 2] {
            assert!(vm
                .run_function(module, "duet", vec![Value::Int(index)])
                .is_err());
            assert!(vm.packed_local_words.words.is_empty());
        }
        for index in [0, 1].into_iter().cycle().take(32) {
            assert!(vm
                .run_function(module, "duet", vec![Value::Int(index)])
                .is_ok());
        }
        let state = &vm.packed_local_words;
        assert!(state.words.is_empty());
        assert_eq!(
            (state.words.as_ptr(), state.words.capacity(), state.growths),
            (ptr, capacity, growths)
        );
        println!("packed local VM arena: peak words={}, capacity words={capacity}, cold growths={growths}, warm growths=0", state.peak_words);
    }
    #[test]
    fn real_replacements_reuse_raw_words_and_bad_ranges_cannot_change_a_row() {
        let source =
            include_str!("../../../../tests/checked-mutable-packed-local-records.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let module = project.entry;
        let mut vm = Vm::new(BufferHost::new());
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        let state = &vm.packed_local_words;
        assert_eq!(state.peak_words, 30); // one live 2-row place and nested 8-row place
        assert!(state.words.is_empty());
        let (ptr, capacity, growths) =
            (state.words.as_ptr(), state.words.capacity(), state.growths);
        for index in [0, 1].into_iter().cycle().take(32) {
            assert!(matches!(
                vm.run_function(module, "replace", vec![Value::Int(index)]).unwrap(),
                Value::Record([x, y, 8, 0]) if x == 8.0_f32.to_bits() && y == (-8.0_f32).to_bits()
            ));
        }
        let state = &vm.packed_local_words;
        assert!(state.words.is_empty());
        assert_eq!(
            (state.words.as_ptr(), state.words.capacity(), state.growths),
            (ptr, capacity, growths)
        );

        // Pin the exact low-level failure invariant even though a source trap
        // aborts the containing function, making its private rows unobservable.
        let mut raw = super::PackedLocalWords::default();
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let function = &project.functions[&format!("m{module}::replace")];
        let body = crate::ir::executable_body(&project, function)
            .unwrap()
            .unwrap();
        let crate::ir::Statement::Bind { init, .. } = &body.instructions[0].op else {
            panic!("missing packed binding");
        };
        let layout = crate::ir::packed_record_init(&project, init)
            .unwrap()
            .unwrap()
            .layout;
        raw.reserve(init.id, layout).unwrap();
        raw.write(init.id, layout, 0, [1, 2, 3, 99]).unwrap();
        raw.write(init.id, layout, 1, [4, 5, 6, 99]).unwrap();
        for invalid in [i64::MIN, -1, 2, i64::MAX] {
            assert!(raw.write(init.id, layout, invalid, [99; 4]).is_none());
            assert_eq!(raw.words, [1, 2, 3, 4, 5, 6]);
        }
        println!("mutable packed VM arena: peak words=30, capacity words={capacity}, cold growths={growths}, warm growths=0");
    }
}
