"""Passive consistency check for an independently authenticated Windows MSI evidence bundle.

No installers, guest control, operating-system inventory, or child processes.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import stat
from pathlib import Path
from typing import Any


class EvidenceError(ValueError):
    """Evidence does not establish the claimed rollback transcript."""


_FORMAT = "wang-msi-guest-rollback/1"
_UPGRADE = "{62177FD4-EE27-410F-A1FD-F8F04350888F}"
_FAULT = "WangAcceptanceRollbackFault"
_FAULT_TEXT = "WANG_ACCEPTANCE_ROLLBACK_FAULT"
_WANG_EXE = r"C:\Languages\wang\wang.exe"
_WANG_HOST = r"C:\Languages\wang\wang_host.dll"
_INSTALL_DIR = r"C:\Languages\wang"
_FILES = (
    "baseline.tables.json", "candidate.tables.json", "fault.tables.json",
    "before.json", "after.json", "fault-msi.log",
)
_GUID = r"\{[0-9A-F]{8}(?:-[0-9A-F]{4}){3}-[0-9A-F]{12}\}"
_SHA = r"[0-9A-F]{64}"
_TIME = r"[0-9]{2}:[0-9]{2}:[0-9]{2}"
_SERVER = r"MSI \(s\) \([0-9A-F]+:[0-9A-F]+\) \[[0-9:.]+\]: "
_LIMIT = 8 * 1024 * 1024


def _need(value: bool, reason: str) -> None:
    if not value:
        raise EvidenceError(reason)


def _object(value: Any, *keys: str) -> dict:
    _need(type(value) is dict and set(value) == set(keys), "wrong object members")
    return value


def _text(value: Any, pattern: str, reason: str) -> str:
    _need(type(value) is str and re.fullmatch(pattern, value) is not None, reason)
    return value


def _version(value: Any) -> tuple[int, int, int]:
    version = _text(value, r"(?:0|[1-9][0-9]{0,4})(?:\.(?:0|[1-9][0-9]{0,4})){2}",
                    "invalid MSI ProductVersion")
    a, b, c = map(int, version.split("."))
    _need(a <= 255 and b <= 255 and c <= 65535, "MSI ProductVersion out of range")
    return a, b, c


def _count(value: Any, limit: int, reason: str) -> int:
    _need(type(value) is int and 0 <= value <= limit, reason)
    return value


def _json(raw: bytes) -> dict:
    def unique(pairs):
        value = {}
        for key, item in pairs:
            _need(key not in value, "duplicate JSON member")
            value[key] = item
        return value

    try:
        return json.loads(raw.decode("utf-8"), object_pairs_hook=unique,
                          parse_constant=lambda _: _reject_constant())
    except (UnicodeError, json.JSONDecodeError, RecursionError, ValueError) as error:
        if isinstance(error, EvidenceError):
            raise
        raise EvidenceError("invalid bounded UTF-8 JSON evidence") from error


def _reject_constant() -> Any:
    raise EvidenceError("non-finite JSON value")


def _check_path(path: Path, directory: bool) -> None:
    meta = path.lstat()
    reparse = getattr(meta, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
    expected = stat.S_ISDIR if directory else stat.S_ISREG
    _need(expected(meta.st_mode) and not reparse, "evidence path is not a plain local file/directory")


def _read(root: Path, name: str, expected: str) -> bytes:
    _text(expected, _SHA, "invalid approved digest")
    path = root / name  # Internal fixed names only.
    _check_path(path, False)
    with path.open("rb") as stream:
        meta = os.fstat(stream.fileno())
        _need(stat.S_ISREG(meta.st_mode) and meta.st_size <= _LIMIT, "unbounded or non-file evidence")
        raw = stream.read(_LIMIT + 1)
    _need(len(raw) <= _LIMIT, "evidence exceeds its byte limit")
    _need(hashlib.sha256(raw).hexdigest().upper() == expected, f"evidence digest mismatch: {name}")
    return raw


def _manifest(raw: bytes) -> dict:
    record = _object(_json(raw), "schema", "guest_run", "release_packages", "sha256")
    _need(record["schema"] == _FORMAT, "wrong acceptance evidence schema")
    _text(record["guest_run"], _GUID, "invalid externally bound guest run id")
    hashes = _object(record["sha256"], *_FILES)
    for digest in hashes.values():
        _text(digest, _SHA, "missing raw evidence digest")
    packages = _object(record["release_packages"], "baseline", "candidate", "fault")
    for entry in packages.values():
        entry = _object(entry, "sha256", "product", "version", "wang_exe_sha256", "wang_host_sha256")
        _text(entry["sha256"], _SHA, "invalid package fingerprint")
        _text(entry["wang_exe_sha256"], _SHA, "invalid executable fingerprint")
        _text(entry["wang_host_sha256"], _SHA, "invalid Host library fingerprint")
        _text(entry["product"], _GUID, "noncanonical product code")
        _version(entry["version"])
    baseline, candidate, fault = (packages[role] for role in ("baseline", "candidate", "fault"))
    for key in ("sha256", "product"):
        _need(len({baseline[key], candidate[key], fault[key]}) == 3, f"package roles alias: {key}")
    _need(_version(baseline["version"]) < _version(candidate["version"])
          and candidate["version"] == fault["version"]
          and candidate["wang_exe_sha256"] == fault["wang_exe_sha256"]
          and candidate["wang_host_sha256"] == fault["wang_host_sha256"]
          and baseline["wang_exe_sha256"] != candidate["wang_exe_sha256"],
          "fault does not use candidate payload/version or baseline cannot be distinguished")
    return record


def _tables(raw: bytes, approved: dict, role: str) -> None:
    tables = _object(_json(raw), "package_sha256", "product", "version", "upgrade_code",
                     "execution", "fault_action")
    _need(tables["package_sha256"] == approved["sha256"] and tables["product"] == approved["product"]
          and tables["version"] == approved["version"] and tables["upgrade_code"] == _UPGRADE,
          "package table export not bound to exact approved role")
    # Whitelisted raw query export, not an inferred successful installer transaction.
    required = ["InstallInitialize", "RemoveExistingProducts", "InstallFinalize"]
    if role == "fault":
        required.insert(2, _FAULT)
    sequence = _object(tables["execution"], *required)
    positions = [_count(sequence[action], 32767, "invalid execution sequence number") for action in required]
    _need(positions[0] > 0 and all(a < b for a, b in zip(positions, positions[1:])),
          "removal/fault is not inside the rollback-capable execution transaction")
    if role == "fault":
        action = _object(tables["fault_action"], "action", "type", "source", "target")
        _need(action["action"] == _FAULT and type(action["type"]) is int and action["type"] == 19
              and action["source"] is None and action["target"] == _FAULT_TEXT,
              "fault package does not declare the exact test-only Type 19 error")
    else:
        _need(tables["fault_action"] is None, "release-role package contains the test-only fault action")


def _snapshot(raw: bytes, packages: dict, guest_run: str, stage: str) -> str:
    state = _object(_json(raw), "guest_run", "stage", "machine_path", "registered",
                    "exe_path", "exe_sha256", "host_path", "host_sha256", "version", "resolved_exe")
    old = packages["baseline"]
    _need(state["guest_run"] == guest_run and state["stage"] == stage, "wrong guest/stage for raw snapshot")
    expected = {packages[role]["product"]: role == "baseline" for role in packages}
    registrations = _object(state["registered"], *expected)
    _need(all(registrations[code] is present for code, present in expected.items()),
          "old product is missing or candidate/fault product remains registered")
    _need(state["exe_path"] == state["resolved_exe"] == _WANG_EXE
          and state["exe_sha256"] == old["wang_exe_sha256"] and state["version"] == old["version"]
          and state["host_path"] == _WANG_HOST and state["host_sha256"] == old["wang_host_sha256"],
          "installed executable or fresh-shell resolution did not restore the exact baseline")
    machine_path = _text(state["machine_path"], r"[^\r\n\x00]{1,32767}", "invalid observed machine PATH")
    entries = [entry.rstrip("\\").casefold() for entry in machine_path.split(";")]
    _need(entries.count(_INSTALL_DIR.casefold()) == 1, "machine PATH must contain one Wang entry")
    return machine_path


def _rollback_log(raw: bytes, fault_product: str) -> None:
    try:
        text = raw[2:].decode("utf-16-le") if raw.startswith(b"\xff\xfe") else raw.decode("utf-8")
    except UnicodeError as error:
        raise EvidenceError("unsupported raw Windows Installer log encoding") from error
    _need("\0" not in text, "invalid raw Windows Installer log")
    lines = [line.removesuffix("\r") for line in text.split("\n")]
    _need(len(lines) <= 100_000 and all("\r" not in line for line in lines),
          "invalid Windows Installer log line framing")
    patterns = [
        rf"Action start {_TIME}: InstallInitialize\.",
        rf"Action ended {_TIME}: InstallInitialize\. Return value 1\.",
        rf"Action start {_TIME}: RemoveExistingProducts\.",
        rf"Action ended {_TIME}: RemoveExistingProducts\. Return value 1\.",
        rf"Action start {_TIME}: {_FAULT}\.",
        rf"Action ended {_TIME}: {_FAULT}\. Return value 3\.",
        rf"{_SERVER}Executing op: Header\([^()\r\n]*,ScriptType=2(?:,[^()\r\n]*)?\)",
        rf"{_SERVER}MainEngineThread is returning 1603",
    ]
    product = f"Property(S): ProductCode = {fault_product}"
    _need(lines.count(product) == 1, "raw server log does not bind the approved fault product")
    indices = []
    for pattern in patterns:
        match = [i for i, line in enumerate(lines) if re.fullmatch(pattern, line)]
        _need(len(match) == 1, "missing or ambiguous exact transaction/rollback marker")
        indices.append(match[0])
    _need(all(a < b for a, b in zip(indices, indices[1:])), "rollback marker order is invalid")
    process_tag = r"MSI \(s\) \(([0-9A-F]+):"
    rollback_server = re.match(process_tag, lines[indices[6]])
    terminal_server = re.match(process_tag, lines[indices[7]])
    _need(rollback_server is not None and terminal_server is not None
          and rollback_server[1] == terminal_server[1], "rollback and terminal marker name different server logs")
    _need(sum(_FAULT_TEXT in line for line in lines[indices[4] + 1:indices[5]]) == 1,
          "exact fault detail missing or ambiguous")
    _need(not any(re.fullmatch(rf"Action ended {_TIME}: InstallFinalize\. Return value 1\.", line)
                  for line in lines[indices[4]:]), "fault transaction reports successful finalization")


def validate_msi_rollback_bundle(root: Path, approved_manifest_sha256: str) -> None:
    """Raise EvidenceError unless these bytes form a consistent rollback transcript.

    The caller must authenticate the guest/run, package and raw collectors before
    supplying this out-of-band manifest digest. A successful return is explicitly
    not an installation, provenance, service cleanup, or release decision.
    """
    try:
        _need(root.is_absolute() and ".." not in root.parts, "use an absolute local evidence directory")
        _need(not str(root).startswith("\\\\"), "use a local evidence directory")
        for directory in (root, *root.parents):
            _check_path(directory, True)
        record = _manifest(_read(root, "manifest.json", approved_manifest_sha256))
        hashes, packages = record["sha256"], record["release_packages"]
        for role in ("baseline", "candidate", "fault"):
            leaf = f"{role}.tables.json"
            _tables(_read(root, leaf, hashes[leaf]), packages[role], role)
        _rollback_log(_read(root, "fault-msi.log", hashes["fault-msi.log"]), packages["fault"]["product"])
        run = record["guest_run"]
        before = _snapshot(_read(root, "before.json", hashes["before.json"]), packages, run, "before")
        after = _snapshot(_read(root, "after.json", hashes["after.json"]), packages, run, "after")
        _need(after == before, "full machine PATH differs from its independently captured baseline")
    except OSError as error:
        raise EvidenceError("missing or unreadable held evidence") from error
