//! Minimal ELF64 static executable writer for the in-tree Linux target.
//!
//! The verified slice today emits a hand-linked static x86-64 executable:
//! ELF header, program headers, `.text` / `.rodata` / `.data` / `.bss`
//! sections and a direct-syscall runtime stub. No interpreter, no libc, no
//! PT_INTERP. Linking a Cranelift-produced ELF object (symbol table +
//! `R_X86_64_PC32/PLT32/64` relocations) is still blocked; see the report
//! gap list.

use std::path::Path;

use crate::AotError;

const EM_X86_64: u16 = 62;
const ELFCLASS64: u8 = 2;
const ELFDATA2LSB: u8 = 1;
const EV_CURRENT: u8 = 1;
const ET_EXEC: u16 = 2;

const PT_LOAD: u32 = 1;
const PF_R: u32 = 4;
const PF_W: u32 = 2;
const PF_X: u32 = 1;

const SHT_NULL: u32 = 0;
const SHT_PROGBITS: u32 = 1;
const SHT_NOBITS: u32 = 8;
const SHF_ALLOC: u64 = 2;
const SHF_EXECINSTR: u64 = 4;
const SHF_WRITE: u64 = 1;

const BASE: u64 = 0x40_0000;
const PAGE: u64 = 0x1000;

fn put16(buf: &mut [u8], at: usize, v: u16) {
    buf[at..at + 2].copy_from_slice(&v.to_le_bytes());
}
fn put32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// One output section fed to the ELF writer.
pub struct ElfSection {
    pub name: &'static str,
    pub bytes: Vec<u8>,
    pub bss_size: u64,
    pub flags: u64,
}

/// Write a static ELF64 executable from raw section blobs.
pub fn write_static_executable(
    text: &[u8],
    rodata: &[u8],
    data: &[u8],
    bss_size: u64,
    entry: u64,
    out: &Path,
) -> Result<(), AotError> {
    // File layout: ELF header + program headers, then segment file contents.
    const PHDR_COUNT: u16 = 3;
    let ehdr_size: u64 = 64;
    let phdr_size: u64 = PHDR_COUNT as u64 * 56;
    let headers_end = ehdr_size + phdr_size;

    // File offsets / vaddrs. Identity mapping: vaddr = BASE + file offset, so
    // every PT_LOAD satisfies vaddr ≡ offset (mod p_align).
    let text_off = headers_end;
    let text_addr = BASE + text_off;
    let text_file = text.len() as u64;

    let ro_off = align_up(text_off + text_file, PAGE);
    let ro_addr = BASE + ro_off;
    let ro_file = rodata.len() as u64;

    let data_off = align_up(ro_off + ro_file, PAGE);
    let data_addr = BASE + data_off;
    let data_file = data.len() as u64;

    let mut image = Vec::new();
    image.resize(headers_end as usize, 0);

    // .text
    image.resize(text_off as usize + text.len(), 0);
    image[text_off as usize..text_off as usize + text.len()].copy_from_slice(text);
    // .rodata
    image.resize(ro_off as usize + rodata.len(), 0);
    image[ro_off as usize..ro_off as usize + rodata.len()].copy_from_slice(rodata);
    // .data
    image.resize(data_off as usize + data.len(), 0);
    image[data_off as usize..data_off as usize + data.len()].copy_from_slice(data);

    // Section header table (appended after the section name string table).
    let shstrtab = build_shstrtab(&[".text", ".rodata", ".data", ".bss", ".shstrtab"]);
    let sh_off = align_up(image.len() as u64, 8);
    let shnum = 6u16;
    let shdr_table_off = sh_off + shstrtab.len() as u64;
    image.resize(
        shdr_table_off as usize + shnum as usize * 64,
        0,
    );
    image[sh_off as usize..sh_off as usize + shstrtab.len()].copy_from_slice(&shstrtab);

    // --- ELF header ---
    image[0..4].copy_from_slice(b"\x7fELF");
    image[4] = ELFCLASS64;
    image[5] = ELFDATA2LSB;
    image[6] = EV_CURRENT;
    image[7] = 0; // SYSV ABI
    put16(&mut image, 16, ET_EXEC);
    put16(&mut image, 18, EM_X86_64);
    put32(&mut image, 20, EV_CURRENT as u32);
    put64(&mut image, 24, entry);
    put64(&mut image, 32, ehdr_size); // e_phoff
    put64(&mut image, 40, shdr_table_off); // e_shoff
    put32(&mut image, 48, 0); // e_flags
    put16(&mut image, 52, ehdr_size as u16); // e_ehsize
    put16(&mut image, 54, 56); // e_phentsize (Elf64_Phdr)
    put16(&mut image, 56, PHDR_COUNT); // e_phnum
    put16(&mut image, 58, 64); // e_shentsize
    put16(&mut image, 60, shnum); // e_shnum
    put16(&mut image, 62, 5); // e_shstrndx

    // --- Program headers ---
    let ph = ehdr_size as usize;
    // Segment 1: r-x, ELF header + program headers + .text.
    let text_seg_file = align_up(text_off + text_file, PAGE);
    write_phdr(&mut image, ph, PT_LOAD, PF_R | PF_X, 0, BASE, 0, text_seg_file, text_seg_file);
    // Segment 2: r--, rodata.
    write_phdr(&mut image, ph + 56, PT_LOAD, PF_R, 0, ro_addr, ro_off, ro_file, align_up(ro_file, PAGE));
    // Segment 3: rw-, data + bss.
    write_phdr(
        &mut image,
        ph + 112,
        PT_LOAD,
        PF_R | PF_W,
        0,
        data_addr,
        data_off,
        data_file,
        align_up(data_file + bss_size, PAGE),
    );

    // --- Section headers ---
    let sections: [ElfSectionMeta; 5] = [
        ElfSectionMeta { name_off: 1, shtype: SHT_PROGBITS, addr: text_addr, off: text_off, size: text_file, flags: SHF_ALLOC | SHF_EXECINSTR },
        ElfSectionMeta { name_off: 7, shtype: SHT_PROGBITS, addr: ro_addr, off: ro_off, size: ro_file, flags: SHF_ALLOC },
        ElfSectionMeta { name_off: 15, shtype: SHT_PROGBITS, addr: data_addr, off: data_off, size: data_file, flags: SHF_ALLOC | SHF_WRITE },
        ElfSectionMeta { name_off: 21, shtype: SHT_NOBITS, addr: data_addr.checked_add(data_file).unwrap_or(data_addr), off: 0, size: bss_size, flags: SHF_ALLOC | SHF_WRITE },
        ElfSectionMeta { name_off: 26, shtype: SHT_PROGBITS, addr: 0, off: sh_off, size: shstrtab.len() as u64, flags: 0 },
    ];
    let mut sh = shdr_table_off as usize;
    // Null section (space already reserved).
    sh += 64;
    for sec in &sections {
        write_shdr(&mut image, sh, sec);
        sh += 64;
    }

    std::fs::write(out, &image).map_err(|e| {
        AotError::config(format!("cannot write ELF executable {}: {}", out.display(), e))
    })?;
    Ok(())
}

struct ElfSectionMeta {
    name_off: u32,
    shtype: u32,
    addr: u64,
    off: u64,
    size: u64,
    flags: u64,
}

fn write_phdr(
    image: &mut [u8],
    at: usize,
    typ: u32,
    flags: u32,
    _align: u64,
    vaddr: u64,
    file_off: u64,
    file_size: u64,
    mem_size: u64,
) {
    put32(image, at, typ);
    put32(image, at + 4, flags);
    put64(image, at + 8, file_off);
    put64(image, at + 16, vaddr);
    put64(image, at + 24, 0); // paddr
    put64(image, at + 32, file_size);
    put64(image, at + 40, mem_size);
    put64(image, at + 48, PAGE); // align
}

fn write_shdr(image: &mut [u8], at: usize, sec: &ElfSectionMeta) {
    put32(image, at, sec.name_off);
    put32(image, at + 4, sec.shtype);
    put64(image, at + 8, sec.flags);
    put64(image, at + 16, sec.addr);
    put64(image, at + 24, sec.off);
    put64(image, at + 32, sec.size);
    put32(image, at + 36, 0);
    put32(image, at + 40, 0);
    put64(image, at + 44, 0);
    put64(image, at + 52, 0);
}

fn build_shstrtab(names: &[&str]) -> Vec<u8> {
    let mut out = vec![0u8];
    for name in names {
        out.extend_from_slice(name.as_bytes());
        out.push(0);
    }
    out
}

/// Emit the verification demo: a static x86-64 executable that writes a line
/// to stdout via the `write` syscall and exits 0.
pub fn write_demo_x86_64(out: &Path) -> Result<(), AotError> {
    let msg = b"wang elf static ok\n";
    let msg_len = msg.len() as u64;

    // text; the lea RIP-relative displacement is patched after the text length
    // is known.
    let mut text: Vec<u8> = Vec::new();
    text.extend_from_slice(&[0x48, 0xC7, 0xC0, 0x01, 0x00, 0x00, 0x00]); // mov rax, 1
    text.extend_from_slice(&[0x48, 0xC7, 0xC7, 0x01, 0x00, 0x00, 0x00]); // mov rdi, 1
    let lea_at = text.len();
    text.extend_from_slice(&[0x48, 0x8D, 0x35, 0x00, 0x00, 0x00, 0x00]); // lea rsi, [rip+disp]
    text.extend_from_slice(&[0x48, 0xC7, 0xC2]); // mov rdx, imm32
    text.extend_from_slice(&msg_len.to_le_bytes()[0..4]);
    text.extend_from_slice(&[0x0F, 0x05]); // syscall
    text.extend_from_slice(&[0x48, 0xC7, 0xC0, 0x3C, 0x00, 0x00, 0x00]); // mov rax, 60
    text.extend_from_slice(&[0x48, 0x31, 0xFF]); // xor rdi, rdi
    text.extend_from_slice(&[0x0F, 0x05]); // syscall

    // Patch lea displacement: target = msg vaddr; next-insn address =
    // BASE + lea_at + 7.
    let text_off = 64 + 3 * 56; // ehdr + phdrs
    let ro_off = align_up(text_off + text.len() as u64, PAGE);
    let msg_vaddr = BASE + ro_off;
    let next_insn = BASE + text_off + lea_at as u64 + 7;
    let disp = (msg_vaddr as i64 - next_insn as i64) as u32;
    text[lea_at + 3..lea_at + 7].copy_from_slice(&disp.to_le_bytes());

    write_static_executable(&text, msg, &[], 0, BASE + text_off as u64, out)
}

/// Link a Cranelift-produced Linux ELF object.
///
/// Blocked: the codegen side has not emitted a Linux ELF object in this slice,
/// and no freestanding syscall runtime object exists for Linux yet. The
/// on-disk ELF writer above is exercised end-to-end by the demo executable;
/// object parsing and `R_X86_64_*` relocation application land with the Linux
/// runtime lane.
pub fn link_static_x86_64(_code_obj: &[u8], _out: &Path) -> Result<(), AotError> {
    Err(AotError::unsupported(
        "Linux x86_64 object linking is blocked: no ELF object reader / syscall \
         runtime object yet; the static ELF writer itself is verified by the \
         demo executable (see docs/aot-cranelift.md §8.5)",
    ))
}

fn align_up(v: u64, a: u64) -> u64 {
    (v + a - 1) & !(a - 1)
}
