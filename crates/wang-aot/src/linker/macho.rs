//! Minimal Mach-O 64 (x86-64) writer skeleton.
//!
//! The in-tree linker can emit a Mach-O 64 executable image: header,
//! `LC_SEGMENT_64` (`__TEXT` / `__text`) and `LC_MAIN`. This host has no macOS
//! runtime, so produced images are structure-validated only; execution
//! verification is blocked until a macOS runner or cross toolchain exists.

use std::path::Path;

use crate::AotError;

const MH_MAGIC_64: u32 = 0xFEEDFACF;
const CPU_TYPE_X86_64: i32 = 0x0100_0007;
const CPU_SUBTYPE_X86_64_ALL: i32 = 3;
const MH_EXECUTE: u32 = 2;
const LC_SEGMENT_64: u32 = 0x19;
const LC_MAIN: u32 = 0x8000_0028;

const VMADDR: u64 = 0x1_0000_0000;

fn put32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

/// Write a minimal x86-64 Mach-O 64 executable carrying `text`.
pub fn write_macho_x64(text: &[u8], entry_offset: u64, out: &Path) -> Result<(), AotError> {
    // Command sizes.
    let section_64_size: u32 = 16 + 16 + 8 + 8 + 4 + 4 + 4 + 4 + 4 + 4 * 3; // 80
    let seg_cmd_size: u32 = 72 + section_64_size; // cmd header + one section
    let main_cmd_size: u32 = 24;
    let sizeofcmds = seg_cmd_size + main_cmd_size;

    let mut image = Vec::new();
    image.resize(32, 0); // mach header

    // LC_SEGMENT_64
    let seg_at = image.len();
    image.resize(seg_at + seg_cmd_size as usize, 0);
    put32(&mut image, seg_at, LC_SEGMENT_64);
    put32(&mut image, seg_at + 4, seg_cmd_size);
    // segname "__TEXT"
    image[seg_at + 8..seg_at + 14].copy_from_slice(b"__TEXT");
    put64(&mut image, seg_at + 24, VMADDR); // vmaddr
    put64(&mut image, seg_at + 32, align_up(text.len() as u64, 0x1000)); // vmsize
    put64(&mut image, seg_at + 40, 32 + sizeofcmds as u64); // fileoff
    put64(&mut image, seg_at + 48, text.len() as u64); // filesize
    put32(&mut image, seg_at + 56, 7); // maxprot rwx
    put32(&mut image, seg_at + 60, 5); // initprot rx
    put32(&mut image, seg_at + 64, 1); // nsects
    put32(&mut image, seg_at + 68, 0); // flags

    // section_64 inside the segment command.
    let sect_at = seg_at + 72;
    image[sect_at..sect_at + 6].copy_from_slice(b"__text");
    image[sect_at + 16..sect_at + 22].copy_from_slice(b"__TEXT");
    put64(&mut image, sect_at + 32, VMADDR + 32 + sizeofcmds as u64); // addr
    put64(&mut image, sect_at + 40, text.len() as u64); // size
    put32(&mut image, sect_at + 48, (32 + sizeofcmds) as u32); // offset
    put32(&mut image, sect_at + 52, 4); // align
    put32(&mut image, sect_at + 56, 0); // reloff
    put32(&mut image, sect_at + 60, 0); // nreloc
    put32(&mut image, sect_at + 64, 0x80000400); // S_ATTR_PURE_INSTRUCTIONS | S_REGULAR

    // LC_MAIN. entryoff is a file offset into the image; 0 means "start of
    // the __text payload", which sits right after the mach header + commands.
    let text_file_off: u64 = 32 + sizeofcmds as u64;
    let main_at = image.len();
    image.resize(main_at + main_cmd_size as usize, 0);
    put32(&mut image, main_at, LC_MAIN);
    put32(&mut image, main_at + 4, main_cmd_size);
    put64(&mut image, main_at + 8, if entry_offset == 0 { text_file_off } else { entry_offset });
    put64(&mut image, main_at + 16, 0); // stacksize

    // Text payload.
    let text_off = image.len();
    image.extend_from_slice(text);
    let _ = text_off;

    // Header.
    put32(&mut image, 0, MH_MAGIC_64);
    image[4..8].copy_from_slice(&CPU_TYPE_X86_64.to_le_bytes());
    image[8..12].copy_from_slice(&CPU_SUBTYPE_X86_64_ALL.to_le_bytes());
    put32(&mut image, 12, MH_EXECUTE);
    put32(&mut image, 16, 2); // ncmds
    put32(&mut image, 20, sizeofcmds);
    put32(&mut image, 24, 0); // flags
    put32(&mut image, 28, 0); // reserved

    std::fs::write(out, &image).map_err(|e| {
        AotError::config(format!("cannot write Mach-O {}: {}", out.display(), e))
    })?;
    Ok(())
}

/// Emit a minimal Mach-O demo: a single `ret` instruction.
pub fn write_demo_x64(out: &Path) -> Result<(), AotError> {
    let text = [0xC3u8]; // ret
    write_macho_x64(&text, 0, out)
}

fn align_up(v: u64, a: u64) -> u64 {
    (v + a - 1) & !(a - 1)
}
