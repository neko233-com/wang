use super::RelIn;

const IMAGE_SCN_LNK_NRELOC_OVFL: u32 = 0x0100_0000;
const RECORD: usize = 10;
const BOUNDS: &str = "relocation table out of bounds";

pub(super) fn read(
    data: &[u8],
    start: usize,
    count: usize,
    characteristics: u32,
) -> Result<Vec<RelIn>, &'static str> {
    let overflow = characteristics & IMAGE_SCN_LNK_NRELOC_OVFL != 0;
    if !overflow && count == 0 {
        return Ok(Vec::new());
    }
    if start == 0 {
        return Err(BOUNDS);
    }
    let table = data.get(start..).ok_or(BOUNDS)?;
    // COFF uses the first record's VirtualAddress as a physical count,
    // including the marker itself. 0xffff without the flag is a real count.
    let total = if overflow {
        let marker = table.get(..RECORD).ok_or(BOUNDS)?;
        let total = u32::from_le_bytes(marker[..4].try_into().unwrap()) as usize;
        if count != u16::MAX as usize || total <= count || marker[4..] != [0; 6] {
            return Err("invalid extended relocation count");
        }
        total
    } else {
        count
    };
    let skip = usize::from(overflow);
    let end = total.checked_mul(RECORD).ok_or(BOUNDS)?;
    let bytes = table.get(skip * RECORD..end).ok_or(BOUNDS)?;
    let mut relocs = Vec::new();
    relocs
        .try_reserve_exact(total - skip)
        .map_err(|_| "cannot reserve relocation table")?;
    for row in bytes.chunks_exact(RECORD) {
        relocs.push(RelIn {
            offset: u32::from_le_bytes(row[..4].try_into().unwrap()),
            sym: u32::from_le_bytes(row[4..8].try_into().unwrap()),
            typ: u16::from_le_bytes(row[8..].try_into().unwrap()),
        });
    }
    Ok(relocs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linker::coff::{parse_coff, put16, put32};

    const START: usize = 60;

    // One x64 section; the synthetic offsets and symbol indexes make
    // missing, duplicated or out-of-order entries individually detectable.
    fn fixture(n: usize) -> Vec<u8> {
        let overflow = n > u16::MAX as usize;
        let total = n + usize::from(overflow);
        let mut data = vec![0; START + total * RECORD];
        put16(&mut data, 0, 0x8664);
        put16(&mut data, 2, 1);
        data[20..25].copy_from_slice(b".text");
        put32(&mut data, 44, START as u32);
        put16(&mut data, 52, n.min(u16::MAX as usize) as u16);
        if overflow {
            put32(&mut data, 56, IMAGE_SCN_LNK_NRELOC_OVFL);
            put32(&mut data, START, total as u32);
        }
        let start = START + usize::from(overflow) * RECORD;
        for (i, row) in data[start..].chunks_exact_mut(RECORD).enumerate() {
            put32(row, 0, 4 * i as u32);
            put32(row, 4, i as u32 + 1);
            put16(row, 8, 4);
        }
        data
    }

    #[test]
    fn ordinary_and_extended_counts() {
        for n in [0, 1, 65534, 65535, 65536, 67844, 1_000_000] {
            let object = parse_coff(&fixture(n), "large").unwrap();
            let rows = &object.sections[0].relocs;
            assert_eq!(rows.len(), n);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!((row.offset, row.sym, row.typ), (4 * i as u32, i as u32 + 1, 4));
            }
        }
    }

    #[test]
    fn million_rel32_fixups_reach_the_final_image() {
        // This image is data for inspection only, never executed. Every
        // field references the first byte of its own code section.
        let n = 1_000_000;
        let mut obj = fixture(n);
        for record in obj[START + RECORD..].chunks_exact_mut(RECORD) {
            put32(record, 4, 0);
        }
        let raw = obj.len();
        put32(&mut obj, 36, (4 * n) as u32);
        put32(&mut obj, 40, raw as u32);
        let sym = raw + 4 * n;
        put32(&mut obj, 8, sym as u32);
        put32(&mut obj, 12, 1);
        obj.resize(sym + 18, 0);
        put32(&mut obj, sym + 4, 4);
        put16(&mut obj, sym + 12, 1);
        obj[sym + 16] = 2; // IMAGE_SYM_CLASS_EXTERNAL
        let name = b"mainCRTStartup\0";
        obj.extend_from_slice(&(4 + name.len() as u32).to_le_bytes());
        obj.extend_from_slice(name);

        let dir = std::env::temp_dir().join(format!("wang-coff-large-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("fixups.bin");
        let result = super::super::link_pe32plus(&[&obj], &path, crate::WindowsSubsystem::Console);
        let image = std::fs::read(&path);
        let _ = std::fs::remove_file(&path);
        std::fs::remove_dir(&dir).unwrap();
        result.expect("link synthetic large .text");
        let image = image.unwrap();
        let read32 = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().unwrap());
        let pe = read32(0x3c) as usize;
        let first = pe + 24 + (read32(pe + 20) & 0xffff) as usize;
        assert_eq!(&image[first..first + 5], b".text");
        let text = read32(first + 20) as usize;
        for i in 0..n {
            assert_eq!(read32(text + 4 * i) as i32, -((4 * i + 4) as i32));
        }
    }

    #[test]
    fn reject_malformed_tables_before_reserving() {
        let invalid = |bytes: &[u8]| {
            let error = parse_coff(bytes, "broken").err().expect("expected failure");
            assert!(error.contains("object `broken` section `.text`"), "{error}");
        };
        let mut bytes = fixture(65536);
        invalid(&bytes[..START + 9]);
        invalid(&bytes[..bytes.len() - 1]);
        for count in [0, 1, 65535, u32::MAX] {
            put32(&mut bytes, START, count);
            invalid(&bytes);
        }
        put32(&mut bytes, START, 65537);
        for pos in [START + 4, START + 8] {
            bytes[pos] = 1;
            invalid(&bytes);
            bytes[pos] = 0;
        }
        put16(&mut bytes, 52, 5);
        invalid(&bytes);
        let mut plain = fixture(1);
        put32(&mut plain, 44, 0);
        invalid(&plain);
    }
}
