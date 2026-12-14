//! Pinned default Unicode 17 casing shared with the native string runtime.
const SCALAR_MASK: u32 = 0x1f_ffff;
const CASED: u32 = 1;
const IGNORABLE: u32 = 2;
const CAPITAL_SIGMA: char = '\u{03a3}';
const FINAL_SIGMA: u64 = 0x03c2;

/// Private compiler/runtime data contract; not a Wang or host ABI.
#[doc(hidden)]
pub static TABLE: &[u8] = include_bytes!("unicode_case17.bin");

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

struct Data<'a> {
    lower: &'a [u8],
    upper: &'a [u8],
    classes: &'a [u8],
}

impl Data<'_> {
    fn pinned() -> Self {
        let upper_end = 16 + 12 * word(TABLE, 4) as usize;
        let lower_end = upper_end + 12 * word(TABLE, 8) as usize;
        debug_assert_eq!(&TABLE[..4], b"WC17");
        debug_assert_eq!(TABLE.len(), lower_end + 8 * word(TABLE, 12) as usize);
        Data {
            upper: &TABLE[16..upper_end],
            lower: &TABLE[upper_end..lower_end],
            classes: &TABLE[lower_end..],
        }
    }

    fn class(&self, cp: char) -> u32 {
        let cp = cp as u32;
        let (mut lo, mut hi) = (0, self.classes.len() / 8);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let start = word(self.classes, mid * 8);
            let end_and_class = word(self.classes, mid * 8 + 4);
            if cp < start {
                hi = mid;
            } else if cp > (end_and_class & SCALAR_MASK) {
                lo = mid + 1;
            } else {
                return end_and_class >> 21;
            }
        }
        0
    }
}

fn mapping(table: &[u8], cp: char) -> u64 {
    let (mut lo, mut hi) = (0, table.len() / 12);
    while lo < hi {
        let mid = (lo + hi) / 2;
        match (cp as u32).cmp(&word(table, mid * 12)) {
            std::cmp::Ordering::Less => hi = mid,
            std::cmp::Ordering::Greater => lo = mid + 1,
            std::cmp::Ordering::Equal => {
                return u64::from_le_bytes(table[mid * 12 + 4..mid * 12 + 12].try_into().unwrap());
            }
        }
    }
    cp as u64
}

fn emit(mut packed: u64, out: &mut String) {
    loop {
        let cp = (packed & u64::from(SCALAR_MASK)) as u32;
        out.push(char::from_u32(cp).expect("valid generated Unicode casing scalar"));
        packed >>= 21;
        if packed == 0 {
            break;
        }
    }
}

pub(crate) fn uppercase(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_uppercase();
    }
    let data = Data::pinned();
    let mut out = String::with_capacity(text.len());
    for cp in text.chars() {
        emit(mapping(data.upper, cp), &mut out);
    }
    out
}

pub(crate) fn lowercase(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let data = Data::pinned();
    let mut out = String::with_capacity(text.len());
    let mut preceding_cased = false;
    for (offset, cp) in text.char_indices() {
        let is_final = cp == CAPITAL_SIGMA
            && preceding_cased
            && !text[offset + cp.len_utf8()..]
                .chars()
                .map(|next| data.class(next))
                .find(|&class| class != IGNORABLE)
                .is_some_and(|class| class == CASED);
        let result = if is_final {
            FINAL_SIGMA
        } else {
            mapping(data.lower, cp)
        };
        emit(result, &mut out);
        let class = data.class(cp);
        if class != IGNORABLE {
            preceding_cased = class == CASED;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_lookups_match_ordered_unicode_17_data_over_every_scalar() {
        let data = Data::pinned();
        for table in [data.upper, data.lower] {
            let mut cursor = 0;
            let mut text = String::new();
            for cp in (0..=0x10ffff).filter_map(char::from_u32) {
                let expected = if cursor < table.len() && word(table, cursor) == cp as u32 {
                    let sequence =
                        u64::from_le_bytes(table[cursor + 4..cursor + 12].try_into().unwrap());
                    assert_ne!(sequence, cp as u64);
                    assert_eq!(sequence >> 63, 0);
                    cursor += 12;
                    sequence
                } else {
                    cp as u64
                };
                assert_eq!(mapping(table, cp), expected);
                emit(expected, &mut text);
                assert!(!text.is_empty());
                text.clear();
            }
            assert_eq!(cursor, table.len());
        }

        let mut cursor = 0;
        for cp in (0..=0x10ffff).filter_map(char::from_u32) {
            while cursor < data.classes.len()
                && cp as u32 > (word(data.classes, cursor + 4) & SCALAR_MASK)
            {
                cursor += 8;
            }
            let expected = if cursor < data.classes.len() && cp as u32 >= word(data.classes, cursor)
            {
                word(data.classes, cursor + 4) >> 21
            } else {
                0
            };
            assert!(matches!(expected, 0 | CASED | IGNORABLE));
            assert_eq!(data.class(cp), expected);
        }
    }

    #[test]
    fn when_rust_has_unicode_17_stock_casing_is_an_additional_oracle() {
        // Rust's Unicode data changes independently of the Wang contract.
        if std::char::UNICODE_VERSION != (17, 0, 0) {
            return;
        }
        let data = Data::pinned();
        let mut out = String::new();
        let mut context = String::with_capacity(8);
        for cp in (0..=0x10ffff).filter_map(char::from_u32) {
            emit(mapping(data.upper, cp), &mut out);
            assert!(
                out.chars().eq(cp.to_uppercase()),
                "upper U+{:04X}",
                cp as u32
            );
            out.clear();
            emit(mapping(data.lower, cp), &mut out);
            assert!(
                out.chars().eq(cp.to_lowercase()),
                "lower U+{:04X}",
                cp as u32
            );
            out.clear();

            let class = data.class(cp);
            context.push(cp);
            context.push(CAPITAL_SIGMA);
            assert_eq!(
                context.to_lowercase().ends_with('\u{03c2}'),
                class == CASED,
                "preceding sigma context U+{:04X}",
                cp as u32,
            );
            context.clear();
            context.push_str("AΣ");
            context.push(cp);
            context.push('A');
            assert_eq!(
                context.to_lowercase().chars().nth(1) == Some('\u{03c2}'),
                class == 0,
                "following sigma context U+{:04X}",
                cp as u32,
            );
            context.clear();
        }
    }

    #[test]
    fn default_sigma_requires_cased_neighbors_and_skips_ignorable_scalars() {
        for (text, expected) in [
            ("Σ", "σ"),
            ("ΟΣ", "ος"),
            ("ΟΣΑ", "οσα"),
            ("AΣ'B", "aσ'b"),
            ("AΣ'中B", "aς'中b"),
            ("AΣ\u{0345}B", "aσ\u{0345}b"),
            ("AΣ\u{0345}", "aς\u{0345}"),
            ("\u{0345}Σ", "\u{0345}σ"),
            ("AΣ\0B", "aς\0b"),
        ] {
            assert_eq!(lowercase(text), expected);
            if std::char::UNICODE_VERSION == (17, 0, 0) {
                assert_eq!(lowercase(text), text.to_lowercase());
            }
        }
        assert_eq!(uppercase("ßﬃ\0é\u{10428}"), "SSFFI\0É\u{10400}");
        assert_eq!(lowercase("İIÉ\u{10400}"), "i\u{307}ié\u{10428}");
    }
}
