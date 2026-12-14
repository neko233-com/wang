/* Native gzip/zlib profile: byte-aligned DEFLATE stored blocks, no external
 * library or dynamic loader. Payloads only leave the codec as Base64 or UTF-8. */
static uint32_t t_compress_checksum(const uint8_t *p, t_u64 n, int gzip) {
    if (gzip) {
        uint32_t crc = ~0u;
        for (t_u64 i = 0; i < n; i++) {
            crc ^= p[i];
            for (int k = 0; k < 8; k++)
                crc = (crc >> 1) ^ ((crc & 1) ? 0xedb88320u : 0u);
        }
        return ~crc;
    }
    uint32_t a = 1, b = 0;
    for (t_u64 i = 0; i < n; i++) {
        a = (a + p[i]) % 65521u;
        b = (b + a) % 65521u;
    }
    return (b << 16) | a;
}

/* gzip uses little-endian CRC32 + ISIZE; zlib uses big-endian Adler-32. */
static void t_compress_trailer(uint8_t *out, const uint8_t *data, t_u64 n, int gzip) {
    uint32_t sum = t_compress_checksum(data, n, gzip);
    for (int i = 0; i < 4; i++) {
        out[gzip ? i : 3 - i] = (uint8_t)(sum >> (8 * i));
        if (gzip) out[4 + i] = (uint8_t)(n >> (8 * i));
    }
}

static int64_t t_compress_encode(const TWangStr *input, int gzip) {
    const uint8_t *data = (const uint8_t *)(input ? input->data : "");
    t_u64 n = input ? input->len : 0;
    t_u64 blocks = n ? 1 + (n - 1) / 65535 : 1;
    if (n > 0x3fffffffffffffffULL) return 0;
    t_u64 size = n + blocks * 5 + (gzip ? 18 : 6);
    uint8_t *buf = (uint8_t *)t_alloc(size);
    if (!buf) return 0;
    t_u64 pos = gzip ? 10 : 2;
    if (gzip) {
        static const uint8_t header[10] = {31, 139, 8, 0, 0, 0, 0, 0, 0, 255};
        t_copy(buf, header, 10);
    } else {
        buf[0] = 0x78;
        buf[1] = 0x01;
    }
    t_u64 offset = 0;
    do {
        uint32_t part = n - offset > 65535 ? 65535u : (uint32_t)(n - offset);
        buf[pos++] = (uint8_t)(offset + part == n);
        buf[pos++] = (uint8_t)part;
        buf[pos++] = (uint8_t)(part >> 8);
        buf[pos++] = (uint8_t)~part;
        buf[pos++] = (uint8_t)(~part >> 8);
        t_copy(buf + pos, data + offset, part);
        pos += part;
        offset += part;
    } while (offset < n);
    t_compress_trailer(buf + pos, data, n, gzip);
    TWangStr packed = {(char *)buf, size, size};
    int64_t encoded = wang_b64_encode((int64_t)(intptr_t)&packed);
    t_free(buf);
    return encoded;
}

/* Compact blocks in the private decoded buffer. Only publish a result after
 * checking the entire stream, including the checksum and final block. */
static int t_compress_unpack(TWangStr *packed, int gzip) {
    uint8_t *data = (uint8_t *)packed->data;
    if (packed->len < (gzip ? 23u : 11u)) return 0;
    if (gzip) {
        if (data[0] != 31 || data[1] != 139 || data[2] != 8 || data[3] != 0) return 0;
    } else {
        if ((data[0] & 15) != 8 || data[0] > 0x78 || (data[1] & 32) ||
            ((data[0] << 8) | data[1]) % 31 != 0) return 0;
    }
    t_u64 trailer = gzip ? 8 : 4;
    t_u64 end = packed->len - trailer, pos = gzip ? 10 : 2, out = 0;
    int final_block;
    do {
        if (end - pos < 5 || (data[pos] & 6) != 0) return 0;
        final_block = data[pos++] & 1;
        uint32_t count = data[pos] | (data[pos + 1] << 8);
        uint32_t inverse = data[pos + 2] | (data[pos + 3] << 8);
        pos += 4;
        if ((count ^ inverse) != 65535u || count > end - pos) return 0;
        for (uint32_t i = 0; i < count; i++) data[out++] = data[pos++];
    } while (!final_block);
    if (pos != end) return 0;
    uint8_t expected[8];
    t_compress_trailer(expected, data, out, gzip);
    for (t_u64 i = 0; i < trailer; i++) if (data[end + i] != expected[i]) return 0;
    data[out] = 0;
    packed->len = out;
    return 1;
}

/* 0 gzip, 1 gunzip, 2 zlib, 3 unzlib. */
int64_t wang_compress(int64_t op, int64_t h) {
    const TWangStr *s = (const TWangStr *)(intptr_t)h;
    int gzip = op < 2;
    if (!(op & 1)) {
        int64_t result = t_compress_encode(s, gzip);
        if (!result) wang_fail("compress: allocation failed", sizeof("compress: allocation failed") - 1);
        return result;
    }
    TWangStr *packed = t_decode_base64(s);
    if (packed && t_compress_unpack(packed, gzip)) {
        if (bytes_valid_utf8((const unsigned char *)packed->data, packed->len))
            return (int64_t)(intptr_t)packed;
        TStrBuf text = {packed->data, (int64_t)packed->len, (int64_t)packed->cap};
        int64_t value = t_utf8_lossy(text);
        t_free(packed->data);
        t_free(packed);
        return value;
    }
    if (packed) {
        t_free(packed->data);
        t_free(packed);
    }
    if (gzip) {
        const char msg[] = "compress.gunzip_base64: invalid input or unsupported DEFLATE block";
        wang_fail(msg, sizeof(msg) - 1);
    } else {
        const char msg[] = "compress.unzlib_base64: invalid input or unsupported DEFLATE block";
        wang_fail(msg, sizeof(msg) - 1);
    }
    return (int64_t)(intptr_t)t_wstr_new("", 0);
}
