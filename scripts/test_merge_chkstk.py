import struct
import unittest

from merge_chkstk import SYM_REC, without_compiler_metadata


def section(name, raw, relocs=()):
    return dict(name=name, raw=raw, relocs=list(relocs), sc=0, vsize=0)


def obj(path):
    symbols = bytearray(4 * SYM_REC)
    # These are the length, relocation/line counts, checksum, and the
    # association / selection fields of a COFF section-definition record.
    struct.pack_into("<IHHI", symbols, SYM_REC, len(path), 1, 2, len(path) * 13)
    symbols[SYM_REC + 12:SYM_REC + 18] = b"assoc!"
    return dict(
        sections=[
            section(".debug$S", path, [(0, 2, 4)]),
            section(".text", b"\x90\xc3", [(0, 2, 4)]),
            section(".chks64", bytes([len(path)]) * 16),
        ],
        raw_sym=symbols,
        syms=[
            dict(name=".debug$S", section=1, cls=3, aux=1, index=0, value=0),
            dict(name="fn", section=2, cls=2, aux=0, index=2, value=0),
        ],
    )


class RuntimeMetadata(unittest.TestCase):
    def test_checkout_path_never_affects_embedded_object(self):
        a = obj(b"D:\\checkout\\source\\runtime.c")
        b = obj(b"C:\\different-root\\runtime.c")
        sa, syma = without_compiler_metadata(a)
        self.assertEqual((sa, syma), without_compiler_metadata(b))
        self.assertEqual(sa[1], a["sections"][1])
        self.assertEqual(sa[0]["raw"], b"")
        self.assertEqual(sa[2]["raw"], b"")
        self.assertEqual(syma[SYM_REC + 12:SYM_REC + 18], b"assoc!")

    def test_runtime_reference_to_discarded_metadata_is_an_error(self):
        a = obj(b"path")
        a["sections"][1]["relocs"] = [(0, 0, 4)]
        with self.assertRaisesRegex(ValueError, "references compiler metadata"):
            without_compiler_metadata(a)


if __name__ == "__main__":
    unittest.main()
