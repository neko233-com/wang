//! Build real x64 COFF objects and inspect the linked PE; never execute the fixture.
use crate::linker::coff::link_pe32plus;
use crate::WindowsSubsystem;
use object::pe::{IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_AMD64_REL32};
use object::write::{Object, Relocation, SectionId, Symbol, SymbolId, SymbolSection};
use object::{
    Architecture, BinaryFormat, Endianness, Object as _, ObjectSection, RelocationFlags,
    SectionKind, SymbolFlags, SymbolKind, SymbolScope,
};

const NET_DATA: &[u8] = b"\0\0\0\0private-network-marker";

fn section(obj: &mut Object<'_>, name: &str, data: &[u8]) -> SectionId {
    let kind = if name.starts_with(".text") {
        SectionKind::Text
    } else {
        SectionKind::ReadOnlyData
    };
    let id = obj.add_section(vec![], name.as_bytes().to_vec(), kind);
    obj.append_section_data(id, data, 4);
    id
}

fn global(obj: &mut Object<'_>, name: &str, section: Option<SectionId>) -> SymbolId {
    obj.add_symbol(Symbol {
        name: name.as_bytes().to_vec(),
        value: 0,
        size: 0,
        kind: if name == "runtime_table" {
            SymbolKind::Data
        } else {
            SymbolKind::Text
        },
        scope: SymbolScope::Linkage,
        weak: false,
        section: section.map_or(SymbolSection::Undefined, SymbolSection::Section),
        flags: SymbolFlags::None,
    })
}

fn rva(obj: &mut Object<'_>, sec: SectionId, offset: u64, symbol: SymbolId, addend: i64) {
    obj.add_relocation(
        sec,
        Relocation {
            offset,
            symbol,
            addend,
            flags: RelocationFlags::Coff {
                typ: IMAGE_REL_AMD64_ADDR32NB,
            },
        },
    )
    .unwrap();
}

fn user_object(root: Option<&str>) -> Vec<u8> {
    let mut obj = Object::new(BinaryFormat::Coff, Architecture::X86_64, Endianness::Little);
    let code = section(&mut obj, ".text", &[0xc3, 0x90, 0x90, 0x90]);
    global(&mut obj, "main", Some(code));
    if let Some(name) = root {
        let reference = section(&mut obj, ".rdata", &[0; 4]);
        let symbol = global(&mut obj, name, None);
        rva(
            &mut obj,
            reference,
            0,
            symbol,
            if name == "runtime_table" { 12 } else { 0 },
        );
    }
    obj.write().unwrap()
}

fn runtime_object(local_back_edge: bool) -> Vec<u8> {
    let mut obj = Object::new(BinaryFormat::Coff, Architecture::X86_64, Endianness::Little);
    let start = section(&mut obj, ".text$start", &[0xc3, 0x90, 0x90, 0x90]);
    let net = section(
        &mut obj,
        ".text$net",
        &[0xe8, 0, 0, 0, 0, 0xc3, 0x90, 0x90, 0, 0, 0, 0],
    );
    let entry = global(&mut obj, "mainCRTStartup", Some(start));
    let network = global(&mut obj, "wang_win_net", Some(net));
    let winsock = global(&mut obj, "WSAStartup", None);
    let private = section(&mut obj, ".rdata$net", NET_DATA);
    let data = obj.section_symbol(private);
    rva(&mut obj, net, 8, data, 0);
    obj.add_relocation(
        net,
        Relocation {
            offset: 1,
            symbol: winsock,
            addend: -4,
            flags: RelocationFlags::Coff {
                typ: IMAGE_REL_AMD64_REL32,
            },
        },
    )
    .unwrap();

    let start_x = section(&mut obj, ".xdata$a", &[1, 0, 0, 0]);
    let net_x = section(&mut obj, ".xdata$b", &[1, 0, 0, 0]);
    let table = section(&mut obj, ".pdata", &[0; 24]);
    if local_back_edge {
        // Dead code -> private data -> table -> dead code is not a root.
        let local = obj.section_symbol(table);
        rva(&mut obj, private, 0, local, 12);
    } else {
        global(&mut obj, "runtime_table", Some(table));
    }
    // Reverse code order so the final exception directory must be sorted.
    for (offset, code, length, xdata) in [(0, network, 12, net_x), (12, entry, 4, start_x)] {
        let unwind = obj.section_symbol(xdata);
        rva(&mut obj, table, offset, code, 0);
        rva(&mut obj, table, offset + 4, code, length);
        rva(&mut obj, table, offset + 8, unwind, 0);
    }
    obj.write().unwrap()
}

fn dword(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

#[test]
fn packed_unwind_only_live_addresses_retain_the_network_domain() {
    let temp = std::env::temp_dir().join(format!("wang-packed-unwind-{}.bin", std::process::id()));
    for (back_edge, root) in [
        (true, None),
        (false, None),
        (false, Some("wang_win_net")),
        (true, Some("wang_win_net")),
        (false, Some("runtime_table")),
    ] {
        let user = user_object(root);
        let runtime = runtime_object(back_edge);
        let stats = link_pe32plus(&[&user, &runtime], &temp, WindowsSubsystem::Console).unwrap();
        let bytes = std::fs::read(&temp).unwrap();
        std::fs::remove_file(&temp).unwrap();
        let pe = object::File::parse(bytes.as_slice()).unwrap();
        let network = root.is_some();
        let all = 4 + 12 + 8 + 24 + NET_DATA.len() as u64;
        assert_eq!(stats.kept_entries.contains("wang_win_net"), network);
        assert_eq!(stats.kept_raw_bytes, if network { all } else { 20 });
        assert_eq!(stats.kept_raw_bytes + stats.omitted_raw_bytes, all);
        assert_eq!(
            bytes
                .windows(NET_DATA.len() - 4)
                .any(|w| w == &NET_DATA[4..]),
            network
        );
        assert_eq!(
            pe.imports()
                .unwrap()
                .any(|item| item.unwrap().library() == b"ws2_32.dll"),
            network
        );

        let rva = |name| {
            (pe.section_by_name(name).unwrap().address() - pe.relative_address_base()) as u32
        };
        let table = pe.section_by_name(".pdata").unwrap().data().unwrap();
        let directory = dword(&bytes, 0x3c) as usize + 24 + 112 + 3 * 8;
        assert_eq!(dword(&bytes, directory), rva(".pdata"));
        assert_eq!(dword(&bytes, directory + 4), if network { 24 } else { 12 });
        let entry = (pe.entry() - pe.relative_address_base()) as u32;
        assert_eq!(dword(table, 0), entry);
        assert_eq!(dword(table, 4), entry + 4);
        assert_eq!(dword(table, 8), rva(".xdata"));
        if network {
            assert_eq!(dword(table, 12), entry + 4);
            assert_eq!(dword(table, 16), entry + 4 + 12);
            assert_eq!(dword(table, 20), rva(".xdata") + 4);
        }
        if root == Some("runtime_table") {
            let data = pe.section_by_name(".rdata").unwrap().data().unwrap();
            assert_eq!(dword(data, 0), rva(".pdata") + 12);
        }
    }
}
