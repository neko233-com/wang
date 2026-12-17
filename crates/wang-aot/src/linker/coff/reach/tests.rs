mod packed_pe;

use super::*;
use super::super::{parse_coff, RelIn, IMAGE_REL_AMD64_ADDR32NB};

fn section(name: &str, length: usize, refs: &[u32]) -> SectionIn {
    SectionIn {
        name: name.into(), chars: 0, data: vec![0; length], parent: None, vsize: 0, span: 0,
        declared: length as u32, align: 4,
        relocs: refs.iter().enumerate().map(|(i, &sym)| RelIn {
            offset: i as u32 * 4, sym, typ: IMAGE_REL_AMD64_ADDR32NB,
        }).collect(),
    }
}

fn obj(sections: Vec<SectionIn>, syms: &[(&str, i16, u8)]) -> ObjIn {
    ObjIn {
        label: "fixture".into(), sections,
        symbols: syms.iter().map(|&(name, section, class)|
            Some(SymIn { name: name.into(), typ: 0, section, value: 0, class })
        ).collect(),
    }
}

fn user() -> ObjIn {
    obj(vec![section(".text", 4, &[1])], &[("main", 1, 2), ("wang_print", 0, 2)])
}

fn runtime() -> ObjIn {
    obj(vec![
        section(".text$mn", 4, &[1]),        // mainCRTStartup -> user main
        section(".text$mn", 8, &[3, 4]),     // print -> private table + WriteFile
        section(".rdata", 4, &[5]),          // table -> function pointer
        section(".text", 8, &[6, 7]),        // callback -> local BSS + image anchor
        section(".bss", 0, &[]),
        section(".data", 8, &[]),            // anchor is not this object
        section(".text$mn", 8, &[9, 10]),    // unused server
        section(".xdata", 4, &[]),
        section(".pdata", 12, &[2, 2, 11]),
    ], &[
        ("mainCRTStartup", 1, 2), ("main", 0, 2), ("wang_print", 2, 2),
        ("table", 3, 3), ("WriteFile", 0, 2), ("callback", 4, 3),
        ("state", 5, 3), ("__ImageBase", 6, 2), ("wang_server", 7, 2),
        ("WSAStartup", 0, 2), ("wang_missing", 0, 2), (".xdata", 8, 3),
        ("NeverReferenced", 0, 2),
    ])
}

#[test]
fn typed_start_is_exclusive_and_never_falls_back_to_ordinary() {
    let typed = super::super::TYPED_START;
    let fixture = || [
        user(),
        obj(vec![section(".text$mn", 4, &[]), section(".text$mn", 4, &[])],
            &[("mainCRTStartup", 1, 2), (typed, 2, 2)]),
    ];
    let ordinary = plan(&mut fixture()).unwrap();
    assert!(ordinary.live.contains(&(1, 0)) && !ordinary.live.contains(&(1, 1)));
    let worker = plan_for(&mut fixture(), typed).unwrap();
    assert!(worker.live.contains(&(1, 1)) && !worker.live.contains(&(1, 0)));
    assert!(plan_for(&mut [user(), runtime()], typed).is_err());
}

#[test]
fn relocation_closure_tracks_local_data_and_only_imports_live_externals() {
    let mut objs = [user(), runtime(), runtime()];
    objs[1].sections[8].parent = Some(1);
    objs[2].sections[8].parent = Some(1);
    let p = plan(&mut objs).unwrap();
    assert_eq!(p.live, HashSet::from([
        (0, 0), (1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 7), (1, 8),
    ]));
    assert_eq!(p.externals, BTreeSet::from(["WriteFile".into()]));
    assert_eq!(p.stats.kept_entries, BTreeSet::from(["wang_print".into()]));
    assert_eq!(p.stats.kept_chunks, 7);
    assert_eq!(p.stats.omitted_chunks, 11);
    assert_eq!(p.stats.kept_raw_bytes, 40);
    // A used missing helper must reach the linker's error path, not go
    // missing because the graph saw a different copy of the runtime.
    objs[1].sections[3].relocs[1].sym = 8;
    let p = plan(&mut objs).unwrap();
    assert!(p.externals.contains("WSAStartup"));
    assert!(p.externals.contains("wang_missing"));
    assert!(super::super::external_dll("wang_missing").is_err());
}

#[test]
fn shared_unwind_table_is_not_a_root_for_dead_functions() {
    let mut objs = [user(), runtime()];
    let rt = &mut objs[1];
    rt.sections[8] = section(".pdata", 24, &[8, 8, 11, 2, 2, 11]);
    rt.sections[8].data[16] = 7; // retain EndAddress addend across the split
    let p = plan(&mut objs).unwrap();
    assert!(!p.live.contains(&(1, 6)));
    assert!(!p.live.contains(&(1, 8)));
    assert!(p.live.contains(&(1, 9)));
    assert!(p.live.contains(&(1, 7)));
    assert_eq!(objs[1].sections[9].relocs[1].offset, 4);
    assert_eq!(objs[1].sections[9].data[4], 7);
    assert!(!p.externals.contains("WSAStartup"));
}

#[test]
fn live_invalid_relocation_is_an_error_not_a_lost_edge() {
    let mut objs = [user(), runtime()];
    objs[1].sections[2].relocs[0].offset = 1;
    assert!(plan(&mut objs).err().unwrap().contains("overruns input section"));
    objs[1].sections[2].relocs[0].offset = 0;
    objs[1].sections[2].relocs[0].sym = 99;
    assert!(plan(&mut objs).err().unwrap().contains("invalid relocation symbol 99"));
    objs[1].sections[2].relocs[0].sym = 5;
    objs[1].sections[3].name = ".debug$S".into();
    assert!(plan(&mut objs).err().unwrap().contains("unmapped section"));
}

#[test]
fn associative_aux_record_is_decoded_as_one_based_section_number() {
    // Header + two sections + static section symbol and its auxiliary record.
    let mut data = vec![0u8; 136];
    data[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
    data[2..4].copy_from_slice(&2u16.to_le_bytes());
    data[8..12].copy_from_slice(&100u32.to_le_bytes());
    data[12..16].copy_from_slice(&2u32.to_le_bytes());
    data[20..25].copy_from_slice(b".text");
    data[60..66].copy_from_slice(b".xdata");
    data[96..100].copy_from_slice(&0x4000_1040u32.to_le_bytes());
    data[100..106].copy_from_slice(b".xdata");
    data[112] = 2;
    data[116] = 3;
    data[117] = 1;
    data[130] = 1;
    data[132] = 5;
    let input = parse_coff(&data, "assoc").unwrap();
    assert_eq!(input.sections[1].parent, Some(0));
    for bad in [0, 2, 3] {
        data[130] = bad;
        assert!(parse_coff(&data, "assoc").err().unwrap().contains("associative parent"));
    }
}
