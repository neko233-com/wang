//! Minimal COFF reader + PE32+ writer for the Windows x86-64 self-link slice.
//!
//! Only the relocation set exercised by the hello-scale subset is supported;
//! anything else fails loudly instead of producing a broken binary.

use std::collections::HashMap;
use std::path::Path;

use crate::AotError;

fn put16(buf: &mut [u8], at: usize, v: u16) {
    buf[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

const IMAGE_REL_AMD64_ADDR64: u16 = 1;
const IMAGE_REL_AMD64_ADDR32NB: u16 = 2;
const IMAGE_REL_AMD64_REL32: u16 = 3;
const IMAGE_REL_AMD64_REL32_1: u16 = 4;
const IMAGE_REL_AMD64_REL32_2: u16 = 5;
const IMAGE_REL_AMD64_REL32_3: u16 = 6;
const IMAGE_REL_AMD64_REL32_4: u16 = 7;
const IMAGE_REL_AMD64_REL32_5: u16 = 8;

const IMAGE_FILE_EXECUTABLE_IMAGE: u16 = 0x0002;
const IMAGE_FILE_LINE_NUMS_STRIPPED: u16 = 0x0200;
const IMAGE_FILE_LOCAL_SYMS_STRIPPED: u16 = 0x0008;
const IMAGE_FILE_RELOCS_STRIPPED: u16 = 0x0001;
const IMAGE_FILE_LARGE_ADDRESS_AWARE: u16 = 0x0020;

const IMAGE_SCN_CNT_CODE: u32 = 0x0000_0020;
const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x4000_0040;
const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

const IMAGE_SUBSYSTEM_WINDOWS_CUI: u16 = 3;
const IMAGE_DIRECTORY_IMPORT: usize = 1;
const IMAGE_DIRECTORY_IAT: usize = 12;

const IMAGE_BASE: u64 = 0x140_000_000;
const SECTION_ALIGN: u32 = 0x1000;
const FILE_ALIGN: u32 = 0x200;

/// kernel32 imports the freestanding runtime may reference.
const KERNEL32_IMPORTS: &[&str] = &[
    "GetStdHandle",
    "WriteFile",
    "VirtualAlloc",
    "VirtualFree",
    "ExitProcess",
];

struct RelIn {
    offset: u32,
    sym: u32,
    typ: u16,
}

struct SectionIn {
    name: String,
    data: Vec<u8>,
    relocs: Vec<RelIn>,
}

struct SymIn {
    name: String,
    section: i16,
    value: u32,
    class: u8,
}

struct ObjIn {
    sections: Vec<SectionIn>,
    symbols: Vec<Option<SymIn>>,
}

struct Chunk {
    obj: usize,
    sec: usize,
    out_off: u32,
}

struct OutSec {
    chunks: Vec<Chunk>,
    data: Vec<u8>,
    vaddr: u32,
    vsize: u32,
    chars: u32,
    bss: bool,
    desc_rva: u32,
    iat_rva: u32,
}

#[derive(Debug)]
enum Resolved {
    Defined(u32),
    Import(usize),
}

struct Import {
    name: String,
    iat_rva: u32,
    thunk_rva: u32,
}

fn align_up(v: u32, a: u32) -> u32 {
    (v + a - 1) & !(a - 1)
}


fn map_section(input: &str) -> Option<&'static str> {
    match input {
        ".text" | ".text$mn" => Some(".text"),
        ".rdata" => Some(".rdata"),
        ".data" => Some(".data"),
        ".xdata" => Some(".xdata"),
        ".pdata" => Some(".pdata"),
        // Fold BSS into .data: a separate uninitialized section trips the
        // loader on this slice; MSVC does the same coalescing.
        ".bss" => Some(".data"),
        // Debug, directive and checksum sections carry no runtime state.
        _ => None,
    }
}

fn parse_coff(data: &[u8]) -> Result<ObjIn, String> {
    if data.len() < 20 {
        return Err("object too small to be COFF".to_string());
    }
    let machine = u16::from_le_bytes([data[0], data[1]]);
    if machine != 0x8664 {
        return Err(format!("unsupported COFF machine 0x{machine:x} (want x86-64)"));
    }
    let nsec = u16::from_le_bytes([data[2], data[3]]) as usize;
    let sym_ptr = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
    let nsym = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
    let opt_size = u16::from_le_bytes([data[16], data[17]]) as usize;

    let sec_table = 20 + opt_size;
    let mut sections = Vec::with_capacity(nsec);
    for i in 0..nsec {
        let off = sec_table + i * 40;
        if off + 40 > data.len() {
            return Err("section table out of bounds".to_string());
        }
        let raw_name = &data[off..off + 8];
        let name = String::from_utf8_lossy(raw_name.split(|b| *b == 0).next().unwrap())
            .into_owned();
        let rawsize = u32::from_le_bytes(data[off + 16..off + 20].try_into().unwrap());
        let rawptr = u32::from_le_bytes(data[off + 20..off + 24].try_into().unwrap());
        let relptr = u32::from_le_bytes(data[off + 24..off + 28].try_into().unwrap());
        let nrel = u16::from_le_bytes([data[off + 32], data[off + 33]]) as usize;

        // A BSS section carries a virtual size but no raw data: its raw
        // pointer is 0 even though rawsize describes the uninitialized area.
        let sec_data = if rawsize > 0 && rawptr > 0 {
            let start = rawptr as usize;
            let end = start + rawsize as usize;
            if end > data.len() {
                return Err(format!("section `{name}` raw data out of bounds"));
            }
            data[start..end].to_vec()
        } else {
            Vec::new()
        };

        let mut relocs = Vec::with_capacity(nrel);
        for r in 0..nrel {
            let roff = relptr as usize + r * 10;
            if roff + 10 > data.len() {
                return Err("relocation table out of bounds".to_string());
            }
            let offset = u32::from_le_bytes(data[roff..roff + 4].try_into().unwrap());
            let sym = u32::from_le_bytes(data[roff + 4..roff + 8].try_into().unwrap());
            let typ = u16::from_le_bytes([data[roff + 8], data[roff + 9]]);
            relocs.push(RelIn { offset, sym, typ });
        }
        sections.push(SectionIn {
            name,
            data: sec_data,
            relocs,
        });
    }

    let str_base = sym_ptr + nsym * 18;
    let mut symbols: Vec<Option<SymIn>> = Vec::with_capacity(nsym);
    let mut i = 0usize;
    while i < nsym {
        let off = sym_ptr + i * 18;
        if off + 18 > data.len() {
            return Err("symbol table out of bounds".to_string());
        }
        let raw = &data[off..off + 8];
        let n0 = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let value = u32::from_le_bytes(data[off + 8..off + 12].try_into().unwrap());
        let section = i16::from_le_bytes([data[off + 12], data[off + 13]]);
        let class = data[off + 16];
        let aux = data[off + 17] as usize;

        let name = if n0 == 0 {
            let str_off = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
            let start = str_base + str_off;
            let end = data[start..]
                .iter()
                .position(|b| *b == 0)
                .map(|p| start + p)
                .unwrap_or(data.len());
            String::from_utf8_lossy(&data[start..end]).into_owned()
        } else {
            String::from_utf8_lossy(raw.split(|b| *b == 0).next().unwrap()).into_owned()
        };
        symbols.push(Some(SymIn {
            name,
            section,
            value,
            class,
        }));
        for _ in 0..aux {
            symbols.push(None);
        }
        i += 1 + aux;
    }

    Ok(ObjIn { sections, symbols })
}

pub fn link_pe32plus(code: &[u8], runtime: &[u8], exe: &Path) -> Result<(), AotError> {
    let objs = [
        parse_coff(code).map_err(AotError::linker_internal)?,
        parse_coff(runtime).map_err(AotError::linker_internal)?,
    ];

    let order = [".text", ".rdata", ".data", ".xdata", ".pdata", ".idata"];
    let mut out: HashMap<&str, OutSec> = HashMap::new();
    for &name in &order {
        let chars = if name == ".text" {
            IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ
        } else if name == ".data" {
            IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE
        } else {
            IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ
        };
        out.insert(
            name,
            OutSec {
                chunks: Vec::new(),
                data: Vec::new(),
                vaddr: 0,
                vsize: 0,
                chars,
                bss: false,
                desc_rva: 0,
                iat_rva: 0,
            },
        );
    }

    // Collect chunks first (input section order is arbitrary; BSS may sit
    // before initialized data), then lay non-empty chunks out in order so an
    // empty chunk records the trailing offset instead of offset 0.
    for (oi, obj) in objs.iter().enumerate() {
        for (si, sec) in obj.sections.iter().enumerate() {
            let Some(oname) = map_section(&sec.name) else {
                continue;
            };
            out.get_mut(oname).unwrap().chunks.push(Chunk {
                obj: oi,
                sec: si,
                out_off: 0,
            });
        }
    }
    for &name in &order {
        let out_sec = out.get_mut(name).unwrap();
        let mut chunks: Vec<Chunk> = std::mem::take(&mut out_sec.chunks);
        let mut off: u32 = 0;
        let mut kept: Vec<Chunk> = Vec::new();
        let mut empty: Vec<Chunk> = Vec::new();
        for chunk in chunks.drain(..) {
            let dlen = objs[chunk.obj].sections[chunk.sec].data.len() as u32;
            if dlen == 0 {
                empty.push(chunk);
                continue;
            }
            let mut chunk = chunk;
            chunk.out_off = off;
            off += dlen;
            out_sec.data.extend_from_slice(&objs[chunk.obj].sections[chunk.sec].data);
            kept.push(chunk);
        }
        for mut chunk in empty {
            chunk.out_off = off;
            kept.push(chunk);
        }
        out_sec.chunks = kept;
    }

    // Lay out section RVA bases. `.idata` is filled after this pass, so reserve
    // a fixed upper bound up front; the runtime data lives in that reservation.
    let idata_reserve: u32 = 0x400;
    let mut cur: u32 = SECTION_ALIGN;
    for &name in &order {
        let sec = out.get_mut(name).unwrap();
        sec.vaddr = cur;
        let size = if name == ".data" {
            // Room for BSS globals folded into .data.
            sec.data.len() as u32 + 0x40
        } else if name == ".idata" {
            idata_reserve
        } else {
            sec.data.len() as u32
        };
        sec.vsize = align_up(size, 16);
        cur = align_up(cur + sec.vsize, SECTION_ALIGN);
    }

    // Base RVA of each input chunk, so symbol resolution never borrows `out`.
    let mut chunk_base: HashMap<(usize, usize), u32> = HashMap::new();
    for (oi, obj) in objs.iter().enumerate() {
        for (si, sec) in obj.sections.iter().enumerate() {
            let Some(oname) = map_section(&sec.name) else {
                continue;
            };
            let Some(c) = out[oname]
                .chunks
                .iter()
                .find(|c| c.obj == oi && c.sec == si)
            else {
                continue;
            };
            chunk_base.insert((oi, si), out[oname].vaddr + c.out_off);
        }
    }

    // Global defined-symbol map (external symbols only).
    let mut globals: HashMap<String, u32> = HashMap::new();
    for (oi, obj) in objs.iter().enumerate() {
        for sym in obj.symbols.iter().flatten() {
            if sym.section > 0 && sym.class == 2 && !sym.name.is_empty() {
                if let Some(base) = chunk_base.get(&(oi, sym.section as usize - 1)) {
                    globals
                        .entry(sym.name.clone())
                        .or_insert(base + sym.value);
                }
            }
        }
    }

    // Collect undefined externals; anything not defined locally must be a
    // whitelisted kernel32 import.
    let mut imports: Vec<Import> = Vec::new();
    let mut import_index: HashMap<String, usize> = HashMap::new();
    for obj in &objs {
        for sym in obj.symbols.iter().flatten() {
            if sym.section == 0
                && sym.class == 2
                && !sym.name.is_empty()
                && !globals.contains_key(&sym.name)
            {
                if !KERNEL32_IMPORTS.contains(&sym.name.as_str()) {
                    return Err(AotError::linker_internal(format!(
                        "undefined symbol `{}` is not a known kernel32 import",
                        sym.name
                    )));
                }
                if !import_index.contains_key(&sym.name) {
                    import_index.insert(sym.name.clone(), imports.len());
                    imports.push(Import {
                        name: sym.name.clone(),
                        iat_rva: 0,
                        thunk_rva: 0,
                    });
                }
            }
        }
    }

    build_import_data(&mut out, &mut imports)?;

    // Append import jump thunks to .text: FF 25 <disp32> jmp [iat].
    {
        let text = out.get_mut(".text").unwrap();
        for imp in imports.iter_mut() {
            imp.thunk_rva = text.vaddr + text.data.len() as u32;
            let disp = (imp.iat_rva as i64) - (imp.thunk_rva as i64 + 6);
            text.data.extend_from_slice(&[0xFF, 0x25]);
            text.data.extend_from_slice(&(disp as i32).to_le_bytes());
        }
        text.vsize = align_up(text.data.len() as u32, 16);
    }

    // Apply relocations into merged section data.
    for (oi, obj) in objs.iter().enumerate() {
        for (si, sec) in obj.sections.iter().enumerate() {
            let Some(oname) = map_section(&sec.name) else {
                continue;
            };
            let chunk_off = out
                .get(oname)
                .unwrap()
                .chunks
                .iter()
                .find(|c| c.obj == oi && c.sec == si)
                .unwrap()
                .out_off;
            let out_sec = out.get_mut(oname).unwrap();
            for reloc in &sec.relocs {
                let target = resolve_sym(
                    &objs,
                    &globals,
                    &import_index,
                    &chunk_base,
                    oi,
                    reloc.sym,
                )
                .map_err(AotError::linker_internal)?;
                let field_rva = out_sec.vaddr + chunk_off + reloc.offset;
                let in_pdata = oname == ".pdata";
                apply_reloc(
                    &mut out_sec.data,
                    chunk_off + reloc.offset,
                    field_rva,
                    reloc.typ,
                    target,
                    &imports,
                    in_pdata,
                )
                .map_err(AotError::linker_internal)?;
            }
        }
    }

    let entry = globals
        .get("mainCRTStartup")
        .copied()
        .ok_or_else(|| AotError::linker_internal("runtime entry `mainCRTStartup` not found"))?;

    write_pe(&out, &imports, entry, exe)
}

#[allow(clippy::too_many_arguments)]
fn resolve_sym(
    objs: &[ObjIn],
    globals: &HashMap<String, u32>,
    import_index: &HashMap<String, usize>,
    chunk_base: &HashMap<(usize, usize), u32>,
    oi: usize,
    sym_idx: u32,
) -> Result<Resolved, String> {
    let obj = &objs[oi];
    let sym = obj
        .symbols
        .get(sym_idx as usize)
        .and_then(|s| s.as_ref())
        .ok_or_else(|| format!("relocation symbol index {sym_idx} out of range"))?;
    if sym.section > 0 {
        let base = chunk_base
            .get(&(oi, sym.section as usize - 1))
            .ok_or_else(|| format!("symbol `{}` references unmapped section", sym.name))?;
        Ok(Resolved::Defined(base + sym.value))
    } else if sym.section == 0 {
        if let Some(rva) = globals.get(&sym.name) {
            Ok(Resolved::Defined(*rva))
        } else if let Some(&ii) = import_index.get(&sym.name) {
            Ok(Resolved::Import(ii))
        } else {
            Err(format!("unresolved external symbol `{}`", sym.name))
        }
    } else {
        Err(format!(
            "symbol `{}` has special section {}",
            sym.name, sym.section
        ))
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_reloc(
    data: &mut [u8],
    field_off: u32,
    field_rva: u32,
    typ: u16,
    target: Resolved,
    imports: &[Import],
    in_pdata: bool,
) -> Result<(), String> {
    let off = field_off as usize;
    match typ {
        IMAGE_REL_AMD64_ADDR64 => {
            let va = match target {
                Resolved::Defined(rva) => IMAGE_BASE + rva as u64,
                Resolved::Import(ii) => IMAGE_BASE + imports[ii].iat_rva as u64,
            };
            data[off..off + 8].copy_from_slice(&va.to_le_bytes());
        }
        IMAGE_REL_AMD64_ADDR32NB => {
            let rva = match target {
                Resolved::Defined(rva) => rva,
                Resolved::Import(ii) => imports[ii].iat_rva,
            };
            data[off..off + 4].copy_from_slice(&rva.to_le_bytes());
        }
        IMAGE_REL_AMD64_REL32
        | IMAGE_REL_AMD64_REL32_1
        | IMAGE_REL_AMD64_REL32_2
        | IMAGE_REL_AMD64_REL32_3
        | IMAGE_REL_AMD64_REL32_4
        | IMAGE_REL_AMD64_REL32_5 => {
            if in_pdata {
                let rva = match target {
                    Resolved::Defined(rva) => rva,
                    Resolved::Import(ii) => imports[ii].iat_rva,
                };
                data[off..off + 4].copy_from_slice(&rva.to_le_bytes());
            } else {
                let target_rva = match target {
                    Resolved::Defined(rva) => rva,
                    Resolved::Import(ii) => imports[ii].thunk_rva,
                };
                let disp = target_rva as i64 - (field_rva as i64 + 4);
                data[off..off + 4].copy_from_slice(&(disp as i32).to_le_bytes());
            }
        }
        other => return Err(format!("unsupported relocation type {other}")),
    }
    Ok(())
}

fn build_import_data(
    out: &mut HashMap<&str, OutSec>,
    imports: &mut [Import],
) -> Result<(), AotError> {
    let idata = out.get_mut(".idata").unwrap();
    let base = idata.vaddr;
    let mut buf: Vec<u8> = Vec::new();

    // Hint/name strings, 2-byte aligned.
    let mut name_rva: Vec<u32> = Vec::with_capacity(imports.len());
    for imp in imports.iter() {
        if buf.len() % 2 == 1 {
            buf.push(0);
        }
        name_rva.push(base + buf.len() as u32);
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(imp.name.as_bytes());
        buf.push(0);
    }

    // ILT / IAT share one 8-byte-aligned array, plus the null terminator.
    while buf.len() % 8 != 0 {
        buf.push(0);
    }
    let ilt_rva = base + buf.len() as u32;
    for (ii, rva) in name_rva.iter().enumerate() {
        buf.extend_from_slice(&(*rva as u64).to_le_bytes());
        imports[ii].iat_rva = ilt_rva + ii as u32 * 8;
    }
    buf.extend_from_slice(&0u64.to_le_bytes());
    idata.iat_rva = ilt_rva;

    // DLL name, 2-byte aligned.
    while buf.len() % 2 == 1 {
        buf.push(0);
    }
    let dll_name = b"kernel32.dll";
    let dll_rva = base + buf.len() as u32;
    buf.extend_from_slice(dll_name);
    buf.push(0);

    // One descriptor plus a 20-byte null terminator.
    let desc_rva = base + buf.len() as u32;
    idata.desc_rva = desc_rva;
    if !imports.is_empty() {
        buf.extend_from_slice(&ilt_rva.to_le_bytes()); // OriginalFirstThunk
        buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
        buf.extend_from_slice(&0u32.to_le_bytes()); // ForwarderChain
        buf.extend_from_slice(&dll_rva.to_le_bytes()); // Name
        buf.extend_from_slice(&idata.iat_rva.to_le_bytes()); // FirstThunk
    }
    buf.extend_from_slice(&[0u8; 20]); // null terminator

    idata.data = buf;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_pe(
    out: &HashMap<&str, OutSec>,
    imports: &[Import],
    entry: u32,
    exe: &Path,
) -> Result<(), AotError> {
    let order = [".text", ".rdata", ".data", ".xdata", ".pdata", ".idata"];
    let nsec = order.len();

    let opt_hdr_size: u16 = 240;
    let headers_size = align_up(
        0x40 + 20 + opt_hdr_size as u32 + nsec as u32 * 40,
        FILE_ALIGN,
    );

    let mut image = vec![0u8; headers_size as usize];

    image[0] = b'M';
    image[1] = b'Z';
    image[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());

    image[0x40..0x44].copy_from_slice(b"PE\0\0");
    let fh = 0x44;
    image[fh..fh + 2].copy_from_slice(&0x8664u16.to_le_bytes());
    image[fh + 2..fh + 4].copy_from_slice(&(nsec as u16).to_le_bytes());
    image[fh + 4..fh + 8].copy_from_slice(&0u32.to_le_bytes());
    image[fh + 8..fh + 12].copy_from_slice(&0u32.to_le_bytes());
    image[fh + 12..fh + 16].copy_from_slice(&0u32.to_le_bytes());
    image[fh + 16..fh + 18].copy_from_slice(&opt_hdr_size.to_le_bytes());
    // No base-relocation section is emitted on this slice, so mark the image
    // stripped and keep DYNAMIC_BASE off: the loader must map it at the
    // preferred base and the ADDR64 / movabs absolute VAs stay valid.
    let chars = IMAGE_FILE_EXECUTABLE_IMAGE
        | IMAGE_FILE_RELOCS_STRIPPED
        | IMAGE_FILE_LARGE_ADDRESS_AWARE
        | IMAGE_FILE_LINE_NUMS_STRIPPED
        | IMAGE_FILE_LOCAL_SYMS_STRIPPED;
    image[fh + 18..fh + 20].copy_from_slice(&chars.to_le_bytes());

    let oh = 0x58;
    put16(&mut image, oh, 0x20B);
    image[oh + 2] = 14;
    put32(&mut image, oh + 16, entry);
    put32(&mut image, oh + 20, out[".text"].vaddr);
    put64(&mut image, oh + 24, IMAGE_BASE);
    put32(&mut image, oh + 32, SECTION_ALIGN);
    put32(&mut image, oh + 36, FILE_ALIGN);
    put16(&mut image, oh + 40, 6); // MajorOSVersion
    put16(&mut image, oh + 48, 6); // MajorSubsystemVersion
    put32(&mut image, oh + 56, image_size(out, &order)); // SizeOfImage
    put32(&mut image, oh + 60, headers_size); // SizeOfHeaders
    put16(&mut image, oh + 68, IMAGE_SUBSYSTEM_WINDOWS_CUI); // Subsystem
    put16(&mut image, oh + 70, 0x100); // DllCharacteristics: NX compat only
    put64(&mut image, oh + 72, 0x100000); // StackReserve
    put64(&mut image, oh + 80, 0x1000); // StackCommit
    put64(&mut image, oh + 88, 0x100000); // HeapReserve
    put64(&mut image, oh + 96, 0x1000); // HeapCommit
    put32(&mut image, oh + 108, 16); // NumberOfRvaAndSizes

    let idata = &out[".idata"];
    let dir = oh + 112;
    if !imports.is_empty() {
        put32(&mut image, dir + IMAGE_DIRECTORY_IMPORT * 8, idata.desc_rva);
        put32(&mut image, dir + IMAGE_DIRECTORY_IMPORT * 8 + 4, 20 * 2);
        put32(&mut image, dir + IMAGE_DIRECTORY_IAT * 8, idata.iat_rva);
        put32(&mut image, dir + IMAGE_DIRECTORY_IAT * 8 + 4, imports.len() as u32 * 8);
    }

    let mut raw_cur = headers_size;
    let mut sec_table = oh + opt_hdr_size as usize;
    for &name in &order {
        let sec = &out[name];
        let sh = sec_table;
        let padded = name.as_bytes();
        image[sh..sh + 8]
            .iter_mut()
            .zip(padded.iter())
            .for_each(|(d, s)| *d = *s);
        put32(&mut image, sh + 8, sec.vsize);
        put32(&mut image, sh + 12, sec.vaddr);
        let raw_size = if sec.bss { 0 } else { align_up(sec.data.len() as u32, FILE_ALIGN) };
        let raw_ptr = if sec.bss { 0 } else { raw_cur };
        put32(&mut image, sh + 16, raw_size);
        put32(&mut image, sh + 20, raw_ptr);
        put32(&mut image, sh + 24, 0);
        put32(&mut image, sh + 28, 0);
        put16(&mut image, sh + 32, 0);
        put16(&mut image, sh + 34, 0);
        put32(&mut image, sh + 36, sec.chars);

        if !sec.bss && !sec.data.is_empty() {
            let start = raw_cur as usize;
            image.extend_from_slice(&sec.data);
            image.resize(start + raw_size as usize, 0);
            raw_cur += raw_size;
        }
        sec_table += 40;
    }

    std::fs::write(exe, &image).map_err(|e| {
        AotError::config(format!("cannot write PE executable {}: {}", exe.display(), e))
    })?;
    Ok(())
}

fn image_size(out: &HashMap<&str, OutSec>, order: &[&str]) -> u32 {
    let mut last = 0u32;
    for name in order {
        let sec = &out[*name];
        last = last.max(sec.vaddr + sec.vsize);
    }
    align_up(last, SECTION_ALIGN)
}
