"""Pure, synthetic V1 COFF tests. Nothing here runs a compiler or program."""

from dataclasses import replace
import struct
import unittest

import checked_root_coff_v1 as c
import prepare_checked_root_assets_v1 as p


def debug(path):
    # Use a synthetic C13 symbol-subsection payload; never run these 'code' bytes.
    b = path.encode("ascii") + b"\x00"
    return struct.pack("<III", 4, 0xf1, len(b)) + b + bytes(-len(b) % 4)


def record(name, value, section, coff_type, storage, aux=0):
    require_short = len(name) <= 8
    return (c.SYMBOL.pack(name, value, section, coff_type, storage, aux)
            if require_short else None)


def fixture(role, *, path=r"R:\artifacts\debug\long-stack.obj", timestamp=4321,
            directive=b" /OK", assoc=1, reloc_type=3, extra_metadata_label=False):
    stack = role == "chkstk"
    meta = debug(path)
    code = bytes(range(35 if stack else 8))
    sections = [c.Contribution(b".text$mn", len(code), 0x60500020 if stack else 0x60501020,
                               code, b"")]
    if stack:
        sections.extend([c.Contribution(b".data", 0, 0xC0500040, b"", b""),
                         c.Contribution(b".debug$S", len(meta), c.METADATA[b".debug$S"], meta, b"")])
        targets = ((b"__chkstk", 0, 0x20), (b"_chkstk", 33, 0))
    else:
        sections.extend([c.Contribution(b".pdata", 4, 0x40301040, bytes(4),
                                        c.RELOC.pack(0, 0, reloc_type)),
                         c.Contribution(b".bss", 64, 0xC0401080, b"", b""),
                         c.Contribution(b".drectve", len(directive), 0x00100A00, directive, b""),
                         c.Contribution(b".debug$S", len(meta), c.METADATA[b".debug$S"], meta, b""),
                         c.Contribution(b".chks64", 48, c.METADATA[b".chks64"], b"c" * 48, b"")])
        targets = ((b"syncrt_mutex_new", 0, 0x20),)
    strtab = bytearray(4)
    tbl = bytearray()
    for name, value, kind in targets:
        if len(name) <= 8:
            tbl.extend(record(name, value, 1, kind, 2))
        else:
            offset = len(strtab)
            strtab.extend(name + b"\x00")
            tbl.extend(c.SYMBOL.pack(struct.pack("<II", 0, offset), value, 1, kind, 2, 0))
    for n, s in enumerate(sections, 1):
        tbl.extend(record(s.name, 0, n, 0, 3, 1))
        is_associated = s.name == b".pdata"
        selects = 5 if is_associated else (1 if s.flags & c.COMDAT else 0)
        checksum = 0 if s.name in c.METADATA else 0x12345678
        tbl.extend(c.AUX_SECTION.pack(s.size, len(s.relocs) // c.RELOC.size, 0,
                                     checksum, assoc if is_associated else 0,
                                     selects, 0, 0))
    if extra_metadata_label:
        tbl.extend(record(b"debug", 0, len(sections), 0, 3))
    struct.pack_into("<I", strtab, 0, len(strtab))
    # The reader, not the synthetic constructor, reconstructs all symbols.
    result = c.Obj(timestamp, tuple(sections), bytes(tbl), bytes(strtab), ())
    return result


class Canonicalization(unittest.TestCase):
    def test_stack_reproduces_across_private_path_lengths_and_clock(self):
        a = c.serialize(fixture("chkstk", path=r"R:\A\old.obj", timestamp=128))
        b = c.serialize(fixture("chkstk", path=r"S:\scratch\other-lane\different.obj", timestamp=991))
        self.assertNotEqual(a, b)
        ca, am = c.canonicalize(a, "chkstk", None)
        cb, bm = c.canonicalize(b, "chkstk", None)
        self.assertEqual(ca, cb)
        self.assertNotEqual(am["raw_sha256"], bm["raw_sha256"])
        self.assertEqual(am["retained_sha256"], bm["retained_sha256"])
        self.assertEqual(c.parse(ca).sections[0].data, bytes(range(35)))

    def test_exact_directives_unwind_relocation_bss_and_association(self):
        raw = c.parse(c.serialize(fixture("sync")))
        result, evidence = c.canonicalize(c.serialize(raw), "sync", None)
        parsed = c.parse(result)
        self.assertEqual(parsed.timestamp, 0)
        self.assertEqual(parsed.sections[:4], raw.sections[:4])
        self.assertEqual(parsed.sections[2].size, 64)
        self.assertEqual(parsed.strings, raw.strings)
        self.assertEqual(parsed.symbols, raw.symbols)
        self.assertEqual(c.RELOC.unpack(parsed.sections[1].relocs), (0, 0, 3))
        self.assertEqual(evidence["retained_sha256"], c.retained_ledger(parsed, parsed))
        a = {s.section: c.section_aux(parsed, s) for s in parsed.symbols if s.aux_count}
        self.assertEqual(a[2][3:6], (0x12345678, 1, 5))
        self.assertEqual(parsed.sections[-1].data, b"")

    def test_reject_incoming_relocation_to_metadata_even_dormant(self):
        x = fixture("sync")
        # Primary records: role first; each section thereafter consumes two.
        debug_symbol_index = 1 + 2 * 4
        bad = replace(x.sections[1], relocs=c.RELOC.pack(0, debug_symbol_index, 3))
        with self.assertRaisesRegex(c.Rejected, "touches discard"):
            c.canonicalize(c.serialize(replace(x, sections=(x.sections[0], bad, *x.sections[2:]))),
                           "sync", None)

    def test_reject_comdat_association_to_metadata(self):
        with self.assertRaisesRegex(c.Rejected, "metadata COMDAT"):
            c.canonicalize(c.serialize(fixture("sync", assoc=5)), "sync", None)

    def test_reject_unknown_relocation_kind(self):
        with self.assertRaisesRegex(c.Rejected, "unknown or out-of-range"):
            c.canonicalize(c.serialize(fixture("sync", reloc_type=7)), "sync", None)

    def test_reject_extra_metadata_symbol(self):
        with self.assertRaisesRegex(c.Rejected, "extra symbol"):
            c.canonicalize(c.serialize(fixture("sync", extra_metadata_label=True)), "sync", None)

    def test_reject_input_range_overlap_and_no_unknown_payload(self):
        x = bytearray(c.serialize(fixture("sync")))
        struct.pack_into("<I", x, c.HEADER.size + c.SECTION.size + 20,
                         struct.unpack_from("<I", x, c.HEADER.size + 20)[0])
        with self.assertRaisesRegex(c.Rejected, "overlap"):
            c.canonicalize(bytes(x), "sync", None)
        with self.assertRaisesRegex(c.Rejected, "string table"):
            c.canonicalize(c.serialize(fixture("sync")) + b"tail", "sync", None)

    def test_private_paths_rejected_in_preserved_directive_or_unicode(self):
        with self.assertRaisesRegex(c.Rejected, "private byte pattern"):
            c.canonicalize(c.serialize(fixture("sync", directive=br"/LIBPATH:R:\hidden\sdk")),
                           "sync", None)
        for extra in (b"", b"x"):
            with self.assertRaisesRegex(c.Rejected, "private byte pattern"):
                c.privacy_audit(extra + r"R:\hidden\sdk".encode("utf-16-le"))

    def test_reject_changed_metadata_header_without_fuzzy_scrub(self):
        x = fixture("chkstk")
        d = replace(x.sections[2], flags=x.sections[2].flags | c.EXEC)
        with self.assertRaisesRegex(c.Rejected, "metadata storage"):
            c.canonicalize(c.serialize(replace(x, sections=(*x.sections[:2], d))), "chkstk", None)

    def test_source_marker_binds_flags_and_exact_raw_bytes(self):
        raw = {name: name.encode() + b"\r\n" for names in p.UNITS.values() for name in names}
        a = p.computed_markers(raw)
        self.assertIn(p.ENTRY_FLAG, p.flag_list("entry-fs", a))
        self.assertEqual(a["entry-fs"].decode(), p.flag_list("entry-fs", a)[-1][len(p.ENTRY_MARKER):])
        changed = dict(raw, **{"runtime.c": b"runtime.c\n"})
        z = p.computed_markers(changed)
        self.assertNotEqual(a["entry-fs"], z["entry-fs"])
        self.assertEqual(a["types"], z["types"])


if __name__ == "__main__":
    unittest.main()
