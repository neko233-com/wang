"""Narrow V1 COFF projection for the optional checked Win64 pack only.

No assembler, linker, approval receipt, or default-runtime installation is
provided here. Unknown COFF forms are not supported. This module operates on
bytes supplied by the separately supervised, reviewed producer.
"""

from dataclasses import dataclass, replace
import hashlib
import re
import struct


class Rejected(ValueError):
    """Input is outside the audited producer profile."""


def require(condition, reason):
    if not condition:
        raise Rejected(reason)


HEADER = struct.Struct("<HHIIIHH")
SECTION = struct.Struct("<8sIIIIIIHHI")
SYMBOL = struct.Struct("<8sIhHBB")
RELOC = struct.Struct("<IIH")
AUX_SECTION = struct.Struct("<IHHIHBBH")

AMD64 = 0x8664
CODE = 0x20
BSS = 0x80
COMDAT = 0x1000
READ = 0x40000000
EXEC = 0x20000000
METADATA = {b".debug$S": 0x42100040, b".chks64": 0x00000A00}
PRESERVE = {b".text$mn", b".data", b".bss", b".rdata", b".pdata",
            b".xdata", b".drectve", b".voltbl"}
# Specific AMD64 relocation widths observed in the supported tool profile.
WIDTH = {1: 8, 3: 4, 4: 4, 5: 4, 8: 4}
SUPPORTED_FLAGS = 0xE2F01AE0  # access, alignment, COMDAT/link-info/remove, content
ROLES = ("entry-fs", "chkstk", "types", "sync", "log")
HOOKS = (b"wang_fs_root_run_v1", b"wang_fs_root_after_v1",
         b"wang_fs_root_observe_v1", b"wang_fs_root_cancel_v1",
         b"wang_fs_root_body_fault_v1", b"wang_fs_root_worker_stop_v1",
         b"wang_fs_root_worker_fault_v1")
MARKERS = (b"wang_fs_root_input_v1_", b"wang_types_input_v1_")
EXPECTED_TOOL_BOUNDS = 8 * 1024 * 1024


@dataclass(frozen=True)
class Contribution:
    name: bytes
    size: int
    flags: int
    data: bytes
    # Preserve the raw ordered records: addends are in data, not in this table.
    relocs: bytes


@dataclass(frozen=True)
class Sym:
    index: int
    name: bytes
    value: int
    section: int
    kind: int
    storage: int
    aux_count: int


@dataclass(frozen=True)
class Obj:
    timestamp: int
    sections: tuple[Contribution, ...]
    symbol_bytes: bytes
    strings: bytes  # Includes its exact four-byte length prefix.
    symbols: tuple[Sym, ...]


def h(data):
    return hashlib.sha256(data).hexdigest()


def parse(data: bytes) -> Obj:
    require(HEADER.size <= len(data) <= EXPECTED_TOOL_BOUNDS, "object byte bound")
    machine, count, when, symptr, nsyms, opt, flags = HEADER.unpack_from(data)
    require(machine == AMD64 and opt == flags == 0 and 0 < count < 0x8000,
            "not the supported standard AMD64 COFF dialect")
    head_end = HEADER.size + count * SECTION.size
    require(head_end <= symptr and nsyms and symptr + nsyms * SYMBOL.size + 4 <= len(data),
            "invalid symbol bounds")
    st = symptr + nsyms * SYMBOL.size
    strings = data[st:]
    require(struct.unpack_from("<I", strings)[0] == len(strings), "invalid string table tail")
    regions = [(0, head_end), (symptr, len(data))]

    def claim(at, size):
        require(size > 0 and head_end <= at <= symptr - size, "invalid section extent")
        regions.append((at, at + size))
        return data[at:at + size]

    sections = []
    for n in range(count):
        tag, paddr, vaddr, size, at, rel, line, nr, nl, ch = SECTION.unpack_from(
            data, HEADER.size + n * SECTION.size)
        name = tag.rstrip(b"\0")
        require(name in PRESERVE or name in METADATA, "unknown section form")
        require(not (paddr or vaddr or line or nl or nr == 0xffff) and not ch & ~SUPPORTED_FLAGS,
                "unsupported section attributes or tables")
        require((rel != 0) == (nr != 0), "relocation pointer mismatch")
        require(not (at and not size), "data pointer without data")
        if at:
            require(not ch & BSS, "unexpected initialized BSS")
            payload = claim(at, size)
        else:
            require(not size or (ch & BSS and not nr), "missing section bytes")
            payload = b""
        relocs = claim(rel, nr * RELOC.size) if nr else b""
        sections.append(Contribution(name, size, ch, payload, relocs))

    pos = 0
    for start, end in sorted(regions):
        require(start >= pos and not any(data[pos:start]), "overlap or unclassified object payload")
        pos = end
    require(pos == len(data), "unclassified object trailer")

    symbols = []
    ix = 0
    while ix < nsyms:
        field, value, sec, kind, storage, aux = SYMBOL.unpack_from(data, symptr + ix * SYMBOL.size)
        require(-1 <= sec <= count and ix + 1 + aux <= nsyms,
                "invalid symbol extent or special section")
        if field[:4] == b"\0" * 4:
            off = struct.unpack_from("<I", field, 4)[0]
            require(4 <= off < len(strings), "invalid string table offset")
            end = strings.find(b"\0", off)
            require(end > off, "unterminated long symbol")
            name = strings[off:end]
        else:
            name = field.rstrip(b"\0")
        require(re.fullmatch(rb"[!-~]+", name) is not None, "unknown symbol name form")
        require(storage in (2, 3, 6) and kind in (0, 0x20) and aux in (0, 1),
                "unsupported symbol records")
        if aux:
            require(storage == 3 and kind == value == 0 and sec > 0
                    and sections[sec - 1].name == name, "not a section definition aux")
        elif sec == 0:
            require(storage == 2 and value == 0, "not a regular unresolved symbol")
        elif sec > 0:
            require(value <= sections[sec - 1].size, "symbol out of contribution")
        else:
            require(storage == 3 and kind == 0, "unsupported absolute symbol")
        symbols.append(Sym(ix, name, value, sec, kind, storage, aux))
        ix += 1 + aux
    obj = Obj(when, tuple(sections), data[symptr:st], strings, tuple(symbols))
    validate_graph(obj)
    return obj


def section_aux(obj, symbol):
    return AUX_SECTION.unpack_from(obj.symbol_bytes, (symbol.index + 1) * SYMBOL.size)


def validate_graph(obj: Obj):
    """Validate all index-bearing forms, including dormant contributions."""
    count = len(obj.sections)
    metadata = {n for n, s in enumerate(obj.sections, 1) if s.name in METADATA}
    primary = {s.index: s for s in obj.symbols}
    definitions = {}
    associations = {}
    for sym in obj.symbols:
        if sym.section in metadata:
            require(sym.aux_count == 1, "extra symbol in discarded contribution")
        if not sym.aux_count:
            continue
        require(sym.section not in definitions, "duplicate section definition record")
        definitions[sym.section] = sym
        length, nrel, nline, checksum, low, selection, reserved, high = section_aux(obj, sym)
        sec = obj.sections[sym.section - 1]
        require(nline == reserved == 0 and nrel * RELOC.size == len(sec.relocs),
                "section definition table mismatch")
        require(selection in (0, 1, 2, 5) and bool(selection) == bool(sec.flags & COMDAT),
                "unknown COMDAT semantics")
        link = low | (high << 16)
        if selection == 5:
            require(0 < link <= count and link != sym.section and link not in metadata
                    and sym.section not in metadata and obj.sections[link - 1].flags & COMDAT,
                    "invalid or metadata COMDAT association")
            associations[sym.section] = link
        else:
            require(link == 0, "unexpected section association field")
        if sym.section in metadata:
            require((length, nrel, nline, checksum, low, selection, reserved, high) ==
                    (sec.size, 0, 0, 0, 0, 0, 0, 0), "unknown metadata auxiliary")
    require(len(definitions) == count, "missing section definition")
    # Iterative: untrusted association depth must not recurse.
    seen = set()
    for start in associations:
        walk = set()
        at = start
        while at in associations and at not in seen:
            require(at not in walk, "COMDAT association cycle")
            walk.add(at)
            at = associations[at]
        seen.update(walk)
    for n, s in enumerate(obj.sections, 1):
        for site, index, code in RELOC.iter_unpack(s.relocs):
            symbol = primary.get(index)
            require(code in WIDTH and site + WIDTH[code] <= len(s.data) and symbol is not None,
                    "unknown or out-of-range relocation")
            require(n not in metadata and symbol.section not in metadata,
                    "relocation touches discard candidate")
    return definitions


def metadata_profile(obj, role, *, empty: bool):
    expected = (b".debug$S",) if role == "chkstk" else (b".debug$S", b".chks64")
    actual = tuple(s.name for s in obj.sections if s.name in METADATA)
    require(actual == expected, "unexpected producer metadata profile")
    for s in obj.sections:
        if s.name not in METADATA:
            continue
        require(s.flags == METADATA[s.name] and not s.relocs and len(s.data) == s.size,
                "metadata storage or flags changed")
        if empty:
            require(s.size == 0, "canonical metadata is not empty")
        elif s.name == b".chks64":
            require(s.size == 8 * len(obj.sections), "unknown compiler checksum shape")
        else:
            # Exact C13 framing seen here: one symbol subsection whose bytes
            # cannot be referenced or comprise program code in this profile.
            require(s.size >= 12, "short CodeView contribution")
            magic, kind, count = struct.unpack_from("<III", s.data)
            require(magic == 4 and kind == 0xf1 and count and
                    ((12 + count + 3) & ~3) == s.size
                    and not any(s.data[12 + count:]), "unknown CodeView subsection shape")


def prove_roles(obj, role, marker: bytes | None):
    def group(name):
        return [sym for sym in obj.symbols if sym.name == name]

    def text_owner(name, *, label=False):
        same = group(name)
        require(len(same) == 1, "missing or ambiguous role")
        sym = same[0]
        require(sym.storage == 2 and sym.section > 0 and sym.kind in
                ((0, 0x20) if label else (0x20,)), "not a strong code owner")
        sec = obj.sections[sym.section - 1]
        require(sec.name == b".text$mn" and (sec.flags & (CODE | EXEC | READ)) == (CODE | EXEC | READ)
                and sym.value < len(sec.data), "role outside executable contribution")
        return sym

    def unresolved(name):
        same = group(name)
        return len(same) == 1 and same[0].storage == 2 and same[0].section == 0

    marks = [sym.name for sym in obj.symbols if sym.name.startswith(MARKERS)]
    if role in ("entry-fs", "types"):
        prefix = MARKERS[0 if role == "entry-fs" else 1]
        require(marker is not None and re.fullmatch(re.escape(prefix) + rb"[0-9a-f]{64}", marker)
                and marks == [marker], "source marker missing or ambiguous")
        text_owner(marker)
    else:
        require(marker is None and not marks, "unexpected source marker")

    if role == "entry-fs":
        for name in (b"mainCRTStartup", b"wang_hex_encode") + HOOKS:
            text_owner(name)
        need = (b"main", b"wang_fs_root_image_v1", b"ExitProcess", b"CreateThread",
                b"WaitForSingleObject", b"CloseHandle", b"TlsGetValue", b"TlsSetValue")
        bound = {sym.index: sym.name for sym in obj.symbols}
        targets = {bound[ix] for s in obj.sections if s.name == b".text$mn"
                   for _, ix, _ in RELOC.iter_unpack(s.relocs)}
        require(all(unresolved(name) and name in targets for name in need), "wrong ENTRY role edges")
        require(not any(sym.storage == 2 and sym.section > 0 and
                        (sym.name.startswith((b"wang_task_", b"wang_deadline_")) or
                         sym.name in (b"_chkstk", b"__chkstk", b"wang_fail"))
                        for sym in obj.symbols), "unexpected legacy or duplicate provider")
    elif role == "chkstk":
        first = text_owner(b"__chkstk", label=True)
        alias = text_owner(b"_chkstk", label=True)
        require(tuple(s.name for s in obj.sections) == (b".text$mn", b".data", b".debug$S")
                and obj.sections[0].size == 35 and obj.sections[1].size == 0
                and first.section == alias.section == 1 and (first.value, alias.value) == (0, 33)
                and {s.name for s in obj.symbols if s.storage == 2} == {b"__chkstk", b"_chkstk"}
                and all(not s.relocs for s in obj.sections), "unexpected stack shape")
    elif role == "types":
        text_owner(b"wang_hex_decode")
        text_owner(b"wang_str_concat_imm")
    elif role == "sync":
        text_owner(b"syncrt_mutex_new")
    elif role == "log":
        text_owner(b"wang_log_set_clock")
    else:
        raise Rejected("unknown object role")

    require(not any(sym.name.startswith((b"fsrl", b"wang_fs_root_trial_", b"wang_private_", b"wang_wk1_"))
                    for sym in obj.symbols), "validation-only symbol in candidate")


DRIVE = r"(?i)(?:[A-Z]:[\\/][A-Z0-9_.$-]|(?<![\\])\\\\[A-Z0-9_.-]+[\\/][A-Z0-9_.$-])"
PRIVATE = r"(?i)(?:[\\/](?:Users|home|private|tmp)[\\/][A-Z0-9_.-]+|\.codex[\\/]|\.rustup[\\/])"
CREDENTIAL = r"(?i)(?:-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----|(?:https?|ssh)://[^/\s:@]+:[^/\s@]+@|\b(?:sk-proj-|ghp_|github_pat_|AKIA)[A-Za-z0-9_]{12,})"
VALIDATION = r"FSL[123]:|wang_fs_root_trial_|WANG_PRIVATE_FS_ROOT_"


def privacy_audit(data):
    # Scan the complete emitted object, including tables and padding. Never
    # include suspect text, paths or credentials in errors or measurements.
    def check(text):
        require(not any(re.search(pattern, text) for pattern in
                        (DRIVE, PRIVATE, CREDENTIAL, VALIDATION)), "private byte pattern in object")
    check(data.decode("latin1"))
    for align in (0, 1):
        end = len(data) - ((len(data) - align) % 2)
        check(data[align:end].decode("utf-16-le", "replace"))


def serialize(obj: Obj) -> bytes:
    out = bytearray(HEADER.size + len(obj.sections) * SECTION.size)

    def write(data):
        if not data:
            return 0
        out.extend(b"\0" * (-len(out) % 4))
        at = len(out)
        out.extend(data)
        return at

    for ix, s in enumerate(obj.sections):
        data, rel = write(s.data), write(s.relocs)
        SECTION.pack_into(out, HEADER.size + ix * SECTION.size, s.name,
                          0, 0, s.size, data, rel, 0, len(s.relocs) // RELOC.size, 0, s.flags)
    sym = write(obj.symbol_bytes)
    out.extend(obj.strings)
    HEADER.pack_into(out, 0, AMD64, len(obj.sections), obj.timestamp, sym,
                     len(obj.symbol_bytes) // SYMBOL.size, 0, 0)
    return bytes(out)


def retained_ledger(raw: Obj, result: Obj):
    """Exact after-parse comparison; independent of writer offset choices."""
    require(result.timestamp == 0 and raw.strings == result.strings and raw.symbols == result.symbols
            and len(raw.sections) == len(result.sections), "nonmetadata table drift")
    aux_allowed = bytearray(raw.symbol_bytes)
    for before, after in zip(raw.sections, result.sections):
        if before.name in METADATA:
            require(after == replace(before, size=0, data=b""), "metadata placeholder drift")
        else:
            require(before == after, "retained payload, relocation or header semantics changed")
    for sym in raw.symbols:
        if sym.section > 0 and raw.sections[sym.section - 1].name in METADATA:
            pos = (sym.index + 1) * SYMBOL.size
            aux_allowed[pos:pos + 12] = bytes(12)
    require(result.symbol_bytes == bytes(aux_allowed), "retained symbol or auxiliary drift")
    led = hashlib.sha256()
    for s in result.sections:
        led.update(SECTION.pack(s.name, 0, 0, s.size, 0, 0, 0,
                                len(s.relocs) // RELOC.size, 0, s.flags))
        led.update(s.data)
        led.update(s.relocs)
    led.update(result.symbol_bytes)
    led.update(result.strings)
    return led.hexdigest()


def canonicalize(data: bytes, role: str, marker: bytes | None):
    audit = parse(data)
    metadata_profile(audit, role, empty=False)
    prove_roles(audit, role, marker)
    new_sections = tuple(replace(sec, size=0, data=b"") if sec.name in METADATA else sec
                         for sec in audit.sections)
    table = bytearray(audit.symbol_bytes)
    for index, sym in validate_graph(audit).items():
        if audit.sections[index - 1].name in METADATA:
            start = (sym.index + 1) * SYMBOL.size
            table[start:start + 12] = b"\0" * 12
    output = serialize(replace(audit, timestamp=0, sections=new_sections, symbol_bytes=bytes(table)))
    cooked = parse(output)
    metadata_profile(cooked, role, empty=True)
    prove_roles(cooked, role, marker)
    ledger = retained_ledger(audit, cooked)
    require(serialize(cooked) == output, "non-idempotent canonical layout")
    privacy_audit(output)
    return output, {"raw_sha256": h(data), "canonical_sha256": h(output),
                    "retained_sha256": ledger, "canonical_bytes": len(output),
                    "sections": len(audit.sections), "symbols": len(audit.symbols)}
