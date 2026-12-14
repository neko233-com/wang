#!/usr/bin/env python3
"""Merge a small COFF object (the chkstk intrinsic) into the freestanding
runtime object. The in-tree linker embeds objects by name prefix and parses
raw COFF only (no archives), so the intrinsic has to live inside the runtime
object itself.

Only `.text*` sections and their EXTERNAL main symbols from the add object are
carried over; debug/data sections and compiler-generated absolute/section
symbols are dropped. Runtime section numbers, raw bytes, relocations and aux
records are preserved. The embedded runtime does not use CodeView or MSVC
section checksums: clear those payloads, which can contain host checkout paths.
"""
import struct, sys

SEC_HDR = 40
SYM_REC = 18
REL_REC = 10

def u32(b, o): return struct.unpack_from('<I', b, o)[0]

def parse(path):
    d = open(path, 'rb').read()
    machine, nsec, _, sym_ptr, nsym, optsz, chars = struct.unpack_from('<HHIIIHH', d, 0)
    sec_off = 20 + optsz
    sections = []
    for i in range(nsec):
        o = sec_off + i*SEC_HDR
        name = d[o:o+8].split(b'\0')[0].decode('latin1')
        vsize, vaddr, rawsize, rawptr, relptr, lnptr, nrel, nln, sc = \
            struct.unpack_from('<IIIIIIHHI', d, o+8)
        raw = d[rawptr:rawptr+rawsize] if rawsize and rawptr else b''
        relocs = []
        for r in range(nrel):
            ro = relptr + r*REL_REC
            off, sym, typ = struct.unpack_from('<IIH', d, ro)
            relocs.append((off, sym, typ))
        sections.append(dict(name=name, raw=raw, relocs=relocs, sc=sc, vsize=vsize))
    str_base = sym_ptr + nsym*SYM_REC
    str_len = u32(d, str_base) if str_base + 4 <= len(d) else 0
    str_payload = d[str_base+4:str_base+str_len]
    raw_sym = d[sym_ptr:sym_ptr+nsym*SYM_REC]
    syms = []
    i = 0
    while i < nsym:
        o = sym_ptr + i*SYM_REC
        raw = d[o:o+SYM_REC]
        name_raw = raw[0:8]
        if u32(name_raw, 0) == 0:
            soff = u32(name_raw, 4)
            end = str_payload.find(b'\0', soff)
            nm = str_payload[soff:end].decode('latin1')
        else:
            nm = name_raw.split(b'\0')[0].decode('latin1')
        value, section, typ, cls, aux = struct.unpack_from('<IhHBB', raw, 8)
        syms.append(dict(raw=raw, section=section, cls=cls, aux=aux, index=i,
                         name=nm, value=value, typ=typ))
        i += 1 + aux
    return dict(machine=machine, sections=sections, syms=syms,
                raw_sym=raw_sym, str_payload=str_payload, chars=chars)

def without_compiler_metadata(base):
    sections = [dict(s) for s in base['sections']]
    removed = {
        i for i, section in enumerate(sections, start=1)
        if section['name'].startswith('.debug') or section['name'] == '.chks64'
    }
    symbols = bytearray(base['raw_sym'])
    discarded_indices = set()
    for symbol in base['syms']:
        if symbol['section'] not in removed:
            continue
        discarded_indices.add(symbol['index'])
        section_name = sections[symbol['section'] - 1]['name']
        if (symbol['cls'] == 3 and symbol['aux'] == 1
                and symbol['value'] == 0 and symbol['name'] == section_name):
            # Clear Section Definition length, relocation/line counts and CRC.
            # Leave COMDAT selection and associated section numbers untouched.
            aux_offset = (symbol['index'] + 1) * SYM_REC
            symbols[aux_offset:aux_offset + 12] = b'\0' * 12
    for index, section in enumerate(sections, start=1):
        if index in removed:
            section.update(raw=b'', relocs=[], vsize=0)
        elif any(symbol in discarded_indices for _, symbol, _ in section['relocs']):
            raise ValueError("runtime section unexpectedly references compiler metadata")
    return sections, bytes(symbols)


def build(base, add, out_path):
    add_secs = [s for s in add['sections'] if s['name'].startswith('.text')]
    base_sections, base_symbols = without_compiler_metadata(base)
    base_nsec = len(base_sections)
    out_sections = base_sections + [dict(s) for s in add_secs]

    add_sec_map = {}
    for ai, s in enumerate(add['sections']):
        if s['name'].startswith('.text'):
            add_sec_map[ai] = base_nsec + 1 + add_secs.index(s)

    extra = b''
    for sym in add['syms']:
        if sym['cls'] != 2 or sym['aux'] != 0:
            continue
        if (sym['section'] - 1) not in add_sec_map:
            continue
        new_sec = add_sec_map[sym['section'] - 1]
        rec = bytearray(sym['raw'])
        struct.pack_into('<h', rec, 12, new_sec)
        extra += bytes(rec)
        print(f"  add symbol {sym['name']} -> sect {new_sec}")

    nsec = len(out_sections)
    base_nsym = len(base_symbols) // SYM_REC
    sym_bytes = base_symbols + extra
    nsym = base_nsym + len(extra) // SYM_REC

    sec_tab_off = 20
    cur = sec_tab_off + nsec*SEC_HDR
    # lay raw blobs
    for s in out_sections:
        s['rawptr'] = cur if s['raw'] else 0
        s['rawsize'] = len(s['raw'])
        cur += len(s['raw'])
    raw_end = cur
    # lay relocation blobs
    for s in out_sections:
        s['relptr'] = cur if s['relocs'] else 0
        for off, sym, typ in s['relocs']:
            cur += REL_REC
    reloc_end = cur
    sym_off = reloc_end

    out = bytearray()
    out += struct.pack('<HHIIIHH', base['machine'], nsec, 0, sym_off, nsym, 0, base['chars'])
    out += b'\0' * (sec_tab_off - len(out))
    for s in out_sections:
        out += s['name'].encode().ljust(8, b'\0')
        out += struct.pack('<IIIIIIHHI', s['vsize'], 0, s['rawsize'], s['rawptr'],
                           s['relptr'], 0, len(s['relocs']), 0, s['sc'])
    for s in out_sections:
        out += s['raw']
    out += b'\0' * (raw_end - len(out))
    for s in out_sections:
        for off, sym, typ in s['relocs']:
            out += struct.pack('<IIH', off, sym, typ)
    out += b'\0' * (reloc_end - len(out))
    out += sym_bytes
    out += struct.pack('<I', len(base['str_payload']) + 4) + bytes(base['str_payload'])
    open(out_path, 'wb').write(bytes(out))
    print(f"wrote {out_path}: nsec={nsec} nsym={nsym} relocs="
          f"{sum(len(s['relocs']) for s in out_sections)} bytes={len(out)}")

if __name__ == '__main__':
    build(parse(sys.argv[1]), parse(sys.argv[2]), sys.argv[3])
