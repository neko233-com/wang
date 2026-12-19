//! Small SIMD byte-search helpers shared by string builtins.
//!
//! AVX2/SSE2 on x86_64 and NEON on aarch64 accelerate the common byte scan and
//! UTF-8 scalar count. Everything falls back to a scalar loop elsewhere.

#[inline]
fn count_utf8_scalar(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| (b & 0xC0) != 0x80).count()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn count_utf8_avx2(bytes: &[u8]) -> usize {
    use std::arch::x86_64::*;
    let mut count = 0usize;
    let mut i = 0usize;
    let cont_mask = _mm256_set1_epi8(0x80u8 as i8);
    let class_mask = _mm256_set1_epi8(0xC0u8 as i8);
    while i + 32 <= bytes.len() {
        let chunk = _mm256_loadu_si256(bytes.as_ptr().add(i) as *const __m256i);
        let is_cont = _mm256_cmpeq_epi8(_mm256_and_si256(chunk, class_mask), cont_mask);
        let mask = _mm256_movemask_epi8(is_cont) as u32;
        count += 32 - mask.count_ones() as usize;
        i += 32;
    }
    if i + 16 <= bytes.len() {
        let chunk = _mm_loadu_si128(bytes.as_ptr().add(i) as *const __m128i);
        let is_cont = _mm_cmpeq_epi8(_mm_and_si128(chunk, _mm_set1_epi8(0xC0u8 as i8)), _mm_set1_epi8(0x80u8 as i8));
        let mask = _mm_movemask_epi8(is_cont) as u32 & 0xFFFF;
        count += 16 - mask.count_ones() as usize;
        i += 16;
    }
    count + count_utf8_scalar(&bytes[i..])
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn count_utf8_sse2(bytes: &[u8]) -> usize {
    use std::arch::x86_64::*;
    let mut count = 0usize;
    let mut i = 0usize;
    let cont_mask = _mm_set1_epi8(0x80u8 as i8);
    let class_mask = _mm_set1_epi8(0xC0u8 as i8);
    while i + 16 <= bytes.len() {
        let chunk = _mm_loadu_si128(bytes.as_ptr().add(i) as *const __m128i);
        let is_cont = _mm_cmpeq_epi8(_mm_and_si128(chunk, class_mask), cont_mask);
        let mask = _mm_movemask_epi8(is_cont) as u32 & 0xFFFF;
        count += 16 - mask.count_ones() as usize;
        i += 16;
    }
    count + count_utf8_scalar(&bytes[i..])
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn count_utf8_neon(bytes: &[u8]) -> usize {
    use std::arch::aarch64::*;
    let mut count = 0usize;
    let mut i = 0usize;
    let cont_mask = vdupq_n_u8(0x80);
    let class_mask = vdupq_n_u8(0xC0);
    while i + 16 <= bytes.len() {
        let chunk = vld1q_u8(bytes.as_ptr().add(i));
        let is_cont = vceqq_u8(vandq_u8(chunk, class_mask), cont_mask);
        // 0xFF -> 1, 0x00 -> 0; one horizontal add replaces a stack spill and
        // scalar lane scan per 16 bytes.
        let conts = vaddvq_u8(vshrq_n_u8(is_cont, 7)) as usize;
        count += 16 - conts;
        i += 16;
    }
    count + count_utf8_scalar(&bytes[i..])
}

#[inline]
pub fn count_utf8_chars(bytes: &[u8]) -> usize {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            return unsafe { count_utf8_avx2(bytes) };
        }
        if std::arch::is_x86_feature_detected!("sse2") {
            return unsafe { count_utf8_sse2(bytes) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        return unsafe { count_utf8_neon(bytes) };
    }
    #[allow(unreachable_code)]
    count_utf8_scalar(bytes)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn find_byte_avx2(hay: &[u8], needle: u8) -> Option<usize> {
    use std::arch::x86_64::*;
    let mut i = 0usize;
    let target = _mm256_set1_epi8(needle as i8);
    while i + 32 <= hay.len() {
        let chunk = _mm256_loadu_si256(hay.as_ptr().add(i) as *const __m256i);
        let mask = _mm256_movemask_epi8(_mm256_cmpeq_epi8(chunk, target)) as u32;
        if mask != 0 {
            return Some(i + mask.trailing_zeros() as usize);
        }
        i += 32;
    }
    if i + 16 <= hay.len() {
        let chunk = _mm_loadu_si128(hay.as_ptr().add(i) as *const __m128i);
        let mask = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk, _mm_set1_epi8(needle as i8))) as u32;
        if mask != 0 {
            return Some(i + mask.trailing_zeros() as usize);
        }
        i += 16;
    }
    while i < hay.len() {
        if hay[i] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn find_byte_sse2(hay: &[u8], needle: u8) -> Option<usize> {
    use std::arch::x86_64::*;
    let mut i = 0usize;
    let target = _mm_set1_epi8(needle as i8);
    while i + 16 <= hay.len() {
        let chunk = _mm_loadu_si128(hay.as_ptr().add(i) as *const __m128i);
        let mask = _mm_movemask_epi8(_mm_cmpeq_epi8(chunk, target)) as u32;
        if mask != 0 {
            return Some(i + mask.trailing_zeros() as usize);
        }
        i += 16;
    }
    while i < hay.len() {
        if hay[i] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn find_byte_neon(hay: &[u8], needle: u8) -> Option<usize> {
    use std::arch::aarch64::*;
    let mut i = 0usize;
    let target = vdupq_n_u8(needle);
    while i + 16 <= hay.len() {
        let chunk = vld1q_u8(hay.as_ptr().add(i));
        let eq = vceqq_u8(chunk, target);
        // Keep the common miss path on vector lanes; spill only on a hit.
        if vmaxvq_u8(eq) != 0 {
            let mut lanes = [0u8; 16];
            vst1q_u8(lanes.as_mut_ptr(), eq);
            if let Some(lane) = lanes.iter().position(|&m| m != 0) {
                return Some(i + lane);
            }
        }
        i += 16;
    }
    while i < hay.len() {
        if hay[i] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[inline]
fn find_byte_scalar(hay: &[u8], needle: u8) -> Option<usize> {
    hay.iter().position(|&b| b == needle)
}

#[inline]
pub fn find_byte(hay: &[u8], needle: u8) -> Option<usize> {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            return unsafe { find_byte_avx2(hay, needle) };
        }
        if std::arch::is_x86_feature_detected!("sse2") {
            return unsafe { find_byte_sse2(hay, needle) };
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        return unsafe { find_byte_neon(hay, needle) };
    }
    #[allow(unreachable_code)]
    find_byte_scalar(hay, needle)
}

/// Byte offset of the first occurrence of `needle` in `hay`.
#[inline]
pub fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > hay.len() {
        return None;
    }
    let last = hay.len() - needle.len();
    let first = needle[0];
    let mut offset = 0usize;
    loop {
        let rel = find_byte(&hay[offset..=last], first)?;
        let pos = offset + rel;
        if &hay[pos + 1..pos + needle.len()] == &needle[1..] {
            return Some(pos);
        }
        if pos == last {
            return None;
        }
        offset = pos + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_char_counts_match_scalar() {
        for text in ["", "a", "hello world", "中文测试", "a中b文c🙂", &"long ascii ".repeat(17)] {
            assert_eq!(count_utf8_chars(text.as_bytes()), text.chars().count(), "{text:?}");
        }
    }

    #[test]
    fn byte_and_subslice_search_cross_chunk_boundaries() {
        let hay = format!("{}needle{}", "a".repeat(37), "b".repeat(41));
        assert_eq!(find_byte(hay.as_bytes(), b'n'), Some(37));
        assert_eq!(find_subslice(hay.as_bytes(), b"needle"), Some(37));
        assert_eq!(find_subslice(hay.as_bytes(), b"needlebbbb"), Some(37));
        assert_eq!(find_subslice(hay.as_bytes(), b"missing"), None);
        assert_eq!(find_subslice(b"abc", b""), Some(0));
        assert_eq!(find_subslice(b"abc", b"abcd"), None);
        let repeated = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaab".repeat(5);
        assert_eq!(find_subslice(repeated.as_bytes(), b"aaab"), repeated.find("aaab"));
        assert_eq!(find_byte(b"0123456789abcdefX", b'X'), Some(16));
        assert_eq!(find_byte(b"short", b'z'), None);
    }
}