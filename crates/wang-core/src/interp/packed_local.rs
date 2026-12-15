//! Raw words for checked locals only; no Value slots or borrowed row handles.
use crate::{ast::ExprId, ir::PackedRecordLayout};

#[derive(Clone, Copy, Debug)]
struct PackedBinding {
    declaration: ExprId,
    layout: PackedRecordLayout,
    // Units are u32 words for alignment 4, aligned pairs for alignment 8.
    start: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PackedFrame {
    start4: usize,
    start8: usize,
    bindings: [Option<PackedBinding>; PackedRecordLayout::PLACES_PER_FRAME],
}

// The type gives every pair an actual 8-byte alignment independent of the
// odd number of u32 words a parent frame may be using in its other slab.
#[repr(C, align(8))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AlignedPair([u32; 2]);

#[derive(Debug, Default)]
pub(super) struct PackedLocalWords {
    words: Vec<u32>,
    aligned: Vec<AlignedPair>,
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
                start4: self.words.len(),
                start8: self.aligned.len(),
                bindings: [None; PackedRecordLayout::PLACES_PER_FRAME],
            },
        )
    }

    pub(super) fn leave(&mut self, parent: PackedFrame) {
        self.words.truncate(self.frame.start4);
        self.aligned.truncate(self.frame.start8);
        self.frame = parent;
    }

    pub(super) fn reserve(
        &mut self,
        declaration: ExprId,
        layout: PackedRecordLayout,
    ) -> Option<()> {
        if self.frame.bindings.iter().flatten().any(|place| place.declaration == declaration)
            || self.words.len() < self.frame.start4
            || self.aligned.len() < self.frame.start8
        {
            return None;
        }
        let entry = self.frame.bindings.iter().position(Option::is_none)?;
        let count = layout.rows() * layout.row_words();
        // Append in exactly one slab and remember its offset. A later
        // initializer or nested invocation may move the slab, not this place.
        let start = match layout.align() {
            4 => {
                let start = self.words.len();
                let end = start.checked_add(count)?;
                #[cfg(test)]
                {
                    self.growths += usize::from(end > self.words.capacity());
                }
                self.words.resize(end, 0);
                start
            }
            8 => {
                if count % 2 != 0 || layout.row_words() % 2 != 0 {
                    return None;
                }
                let start = self.aligned.len();
                let end = start.checked_add(count / 2)?;
                #[cfg(test)]
                {
                    self.growths += usize::from(end > self.aligned.capacity());
                }
                self.aligned.resize(end, AlignedPair([0; 2]));
                start
            }
            _ => return None,
        };
        #[cfg(test)]
        {
            self.peak_words = self.peak_words.max(self.words.len() + self.aligned.len() * 2);
        }
        self.frame.bindings[entry] = Some(PackedBinding { declaration, layout, start });
        Some(())
    }

    fn row(
        &self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
    ) -> Option<(usize, std::ops::Range<usize>)> {
        let binding = self.frame.bindings.iter().flatten()
            .find(|binding| binding.declaration == declaration && binding.layout == layout)?;
        Some((binding.start, layout.word_range(index)?))
    }

    pub(super) fn write(
        &mut self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
        value: [u32; 4],
    ) -> Option<()> {
        let (start, range) = self.row(declaration, layout, index)?;
        match layout.align() {
            4 => {
                self.words.get_mut(start + range.start..start + range.end)?
                    .copy_from_slice(&value[..layout.row_words()]);
            }
            8 => {
                let pair_range = start + range.start / 2..start + range.end / 2;
                for (pair, words) in self.aligned.get_mut(pair_range)?.iter_mut().zip(value.chunks_exact(2)) {
                    pair.0.copy_from_slice(words);
                }
            }
            _ => return None,
        }
        Some(())
    }

    pub(super) fn read(
        &self,
        declaration: ExprId,
        layout: PackedRecordLayout,
        index: i64,
    ) -> Option<[u32; 4]> {
        let (start, range) = self.row(declaration, layout, index)?;
        let mut value = [0; 4];
        match layout.align() {
            4 => {
                value[..layout.row_words()].copy_from_slice(self.words.get(start + range.start..start + range.end)?);
            }
            8 => {
                let pair_range = start + range.start / 2..start + range.end / 2;
                for (pair, words) in self.aligned.get(pair_range)?.iter().zip(value.chunks_exact_mut(2)) {
                    words.copy_from_slice(&pair.0);
                }
            }
            _ => return None,
        }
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

    #[test]
    fn actual_eight_byte_pairs_reuse_capacity_and_unwind_under_an_odd_parent() {
        let fixture = include_str!("../../../../tests/checked-aligned-packed-record-arrays.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), fixture.into())]).unwrap();
        let module = project.entry;
        let mut vm = Vm::new(BufferHost::new());
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        let state = &vm.packed_local_words;
        assert_eq!(std::mem::size_of::<super::AlignedPair>(), 8);
        assert_eq!(std::mem::align_of::<super::AlignedPair>(), 8);
        assert!(state.aligned.capacity() >= 12);
        assert_eq!(state.aligned.as_ptr() as usize % 8, 0);
        assert_eq!(state.peak_words, 27); // 3 parent, 8 for two Header, 16 for eight Counter
        let watermarks = (state.words.capacity(), state.aligned.capacity(), state.growths);
        for index in [-1, 2, i64::MIN, i64::MAX] {
            assert!(vm.run_function(module, "outer", vec![Value::Int(index)]).is_err());
            assert!(vm.packed_local_words.words.is_empty());
            assert!(vm.packed_local_words.aligned.is_empty());
        }
        for index in [0, 1].into_iter().cycle().take(16) {
            assert!(matches!(
                vm.run_function(module, "outer", vec![Value::Int(index)]).unwrap(),
                Value::Record([u32::MAX, 0, u32::MAX, u32::MAX])
            ));
        }
        let state = &vm.packed_local_words;
        assert!(state.words.is_empty() && state.aligned.is_empty());
        assert_eq!((state.words.capacity(), state.aligned.capacity(), state.growths), watermarks);
    }

    #[test]
    fn paired_game_tables_stay_disjoint_and_reuse_both_slabs_after_nested_calls() {
        let fixture = include_str!("../../../../tests/checked-paired-packed-local-records.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), fixture.into())]).unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().out, "51\n12884902600\n123456\n99\n4294967999\n");
        let arena = &vm.packed_local_words;
        // Parent: 3 u32 words + 2 aligned pairs. The nested position pass
        // adds 12 u32 words; the timestamp pass adds 4 aligned pairs.
        assert_eq!(arena.peak_words, 19);
        assert!(arena.words.is_empty() && arena.aligned.is_empty());
        assert_eq!(arena.aligned.as_ptr() as usize % 8, 0);
        assert!(arena.frame.bindings.iter().all(Option::is_none));
    }
}
