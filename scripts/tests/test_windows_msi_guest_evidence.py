"""Synthetic inputs only: no guest, installer, registry, shell or service."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "lib"))
from windows_msi_guest_evidence import EvidenceError, validate_msi_rollback_bundle


def sha(raw):
    return hashlib.sha256(raw).hexdigest().upper()


def encoded(value):
    return json.dumps(value, ensure_ascii=True, separators=(",", ":")).encode("ascii")


def guid(n):
    return "{00000000-0000-1000-8000-%012X}" % n


def package(n, version, payload):
    return {
        "sha256": sha(bytes([n])),
        "product": guid(n),
        "version": version,
        "wang_exe_sha256": sha(bytes([payload])),
        "wang_host_sha256": sha(bytes([payload + 10])),
    }


def tables(role, item):
    execution = {"InstallInitialize": 1500, "RemoveExistingProducts": 1501, "InstallFinalize": 6600}
    fault_action = None
    if role == "fault":
        execution["WangAcceptanceRollbackFault"] = 1502
        fault_action = {
            "action": "WangAcceptanceRollbackFault", "type": 19, "source": None,
            "target": "WANG_ACCEPTANCE_ROLLBACK_FAULT",
        }
    return {
        "package_sha256": item["sha256"],
        "product": item["product"],
        "version": item["version"],
        "upgrade_code": "{62177FD4-EE27-410F-A1FD-F8F04350888F}",
        "execution": execution,
        "fault_action": fault_action,
    }


def snapshot(stage, packages):
    baseline = packages["baseline"]
    return {
        "guest_run": guid(12345),
        "stage": stage,
        "machine_path": r"C:\Windows\System32;C:\Windows;C:\Languages\wang",
        "registered": {item["product"]: role == "baseline" for role, item in packages.items()},
        "exe_path": r"C:\Languages\wang\wang.exe",
        "host_path": r"C:\Languages\wang\wang_host.dll",
        "exe_sha256": baseline["wang_exe_sha256"],
        "host_sha256": baseline["wang_host_sha256"],
        "version": baseline["version"],
        "resolved_exe": r"C:\Languages\wang\wang.exe",
    }


def log(product):
    return (
        "Action start 01:02:01: InstallInitialize.\r\n"
        "Action ended 01:02:02: InstallInitialize. Return value 1.\r\n"
        "Action start 01:02:03: RemoveExistingProducts.\r\n"
        "Action ended 01:02:04: RemoveExistingProducts. Return value 1.\r\n"
        "Action start 01:02:05: WangAcceptanceRollbackFault.\r\n"
        "MSI (s) (7A:34) [01:02:05:015]: Product: Wang -- WANG_ACCEPTANCE_ROLLBACK_FAULT\r\n"
        "Action ended 01:02:06: WangAcceptanceRollbackFault. Return value 3.\r\n"
        "MSI (s) (7A:34) [01:02:07:015]: Executing op: Header(Signature=1397708873,ScriptType=2)\r\n"
        f"Property(S): ProductCode = {product}\r\n"
        "MSI (s) (7A:34) [01:02:08:015]: MainEngineThread is returning 1603\r\n"
    )


class MsiGuestEvidence(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).absolute()
        self.packages = {
            "baseline": package(1, "1.0.0", 31),
            "candidate": package(2, "1.1.0", 32),
            "fault": package(3, "1.1.0", 32),
        }
        self.files = {
            f"{role}.tables.json": tables(role, item) for role, item in self.packages.items()
        }
        self.files["before.json"] = snapshot("before", self.packages)
        self.files["after.json"] = snapshot("after", self.packages)
        self.files["fault-msi.log"] = log(self.packages["fault"]["product"]).encode("ascii")

    def emit(self, extra=None):
        hashes = {}
        for leaf, value in self.files.items():
            raw = value if isinstance(value, bytes) else encoded(value)
            (self.root / leaf).write_bytes(raw)
            hashes[leaf] = sha(raw)
        manifest = {"schema": "wang-msi-guest-rollback/1", "guest_run": guid(12345),
                    "release_packages": self.packages, "sha256": hashes}
        if extra is not None:
            manifest.update(extra)
        raw = encoded(manifest)
        (self.root / "manifest.json").write_bytes(raw)
        return sha(raw)

    def test_exact_bundle_accepts_supported_unicode_and_raw_stream(self):
        validate_msi_rollback_bundle(self.root, self.emit())
        self.files["fault-msi.log"] = b"\xff\xfe" + log(self.packages["fault"]["product"]).encode("utf-16-le")
        validate_msi_rollback_bundle(self.root, self.emit())

    def test_client_exit_and_guessed_rollback_do_not_replace_server_evidence(self):
        self.files["fault-msi.log"] = b"MSI (c) (7A:34) [01:02:08:015]: MainEngineThread is returning 1603\r\n"
        pin = self.emit()
        (self.root / "client-job.json").write_bytes(b'{"rc":1603,"natural":true,"active":0}')
        with self.assertRaisesRegex(EvidenceError, "raw server log"):
            validate_msi_rollback_bundle(self.root, pin)
        self.files["fault-msi.log"] = log(self.packages["fault"]["product"]).replace("ScriptType=2", "ScriptType=1").encode("ascii")
        with self.assertRaisesRegex(EvidenceError, "rollback marker"):
            validate_msi_rollback_bundle(self.root, self.emit())

    def test_wrong_stage_or_old_state_is_refused_even_with_an_approved_transcript(self):
        for key, bad in (
            ("registered", {item["product"]: True for item in self.packages.values()}),
            ("machine_path", r"C:\Windows;C:\Languages\wang"),
            ("resolved_exe", r"C:\Other\wang.exe"),
            ("host_sha256", "A" * 64),
            ("guest_run", guid(12346)),
            ("stage", "before"),
        ):
            with self.subTest(key=key):
                self.files["after.json"] = snapshot("after", self.packages)
                self.files["after.json"][key] = bad
                with self.assertRaises(EvidenceError):
                    validate_msi_rollback_bundle(self.root, self.emit())

    def test_role_alias_fault_in_release_and_out_of_transaction_removal_are_refused(self):
        self.files["candidate.tables.json"]["fault_action"] = self.files["fault.tables.json"]["fault_action"]
        with self.assertRaisesRegex(EvidenceError, "release-role"):
            validate_msi_rollback_bundle(self.root, self.emit())
        self.files["candidate.tables.json"] = tables("candidate", self.packages["candidate"])
        self.files["fault.tables.json"]["execution"]["RemoveExistingProducts"] = 7000
        with self.assertRaisesRegex(EvidenceError, "transaction"):
            validate_msi_rollback_bundle(self.root, self.emit())
        self.files["fault.tables.json"] = tables("fault", self.packages["fault"])
        self.packages["fault"]["product"] = self.packages["candidate"]["product"]
        with self.assertRaisesRegex(EvidenceError, "roles alias"):
            validate_msi_rollback_bundle(self.root, self.emit())

    def test_wrong_fault_product_or_duplicate_transaction_marker_is_refused(self):
        self.files["fault-msi.log"] = log(self.packages["candidate"]["product"]).encode("ascii")
        with self.assertRaisesRegex(EvidenceError, "approved fault product"):
            validate_msi_rollback_bundle(self.root, self.emit())
        self.files["fault-msi.log"] = log(self.packages["fault"]["product"]).replace(
            "Action start 01:02:05: WangAcceptanceRollbackFault.\r\n",
            "Action start 01:02:05: WangAcceptanceRollbackFault.\r\n" * 2,
        ).encode("ascii")
        with self.assertRaisesRegex(EvidenceError, "ambiguous"):
            validate_msi_rollback_bundle(self.root, self.emit())

    def test_hashes_are_not_relearned_from_changed_or_duplicate_json(self):
        pin = self.emit()
        (self.root / "before.json").write_bytes(b"{}")
        with self.assertRaisesRegex(EvidenceError, "digest mismatch"):
            validate_msi_rollback_bundle(self.root, pin)
        self.files["before.json"] = b'{"stage":"before","stage":"after"}'
        with self.assertRaisesRegex(EvidenceError, "duplicate"):
            validate_msi_rollback_bundle(self.root, self.emit())
        with self.assertRaisesRegex(EvidenceError, "digest mismatch"):
            validate_msi_rollback_bundle(self.root, "A" * 64)
