"""Small source fixtures for the read-only focused preflight companion."""
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import preflight_focused_build as proof


class FocusedPreflight(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {}
        self.write("Cargo.toml", '[workspace]\nmembers=["crates/wang-core","crates/wang-cli"]\n')
        self.write("crates/wang-core/Cargo.toml", '[package]\nname="wang-core"\n')
        self.write(proof.CLI_MANIFEST, '[package]\nname="wang-cli"\n[[bin]]\nname="wang"\npath="src/main.rs"\n')
        self.write("crates/wang-cli/src/main.rs", "")
        for folder in ("wang-core", "wang-cli"):
            self.write(f"crates/{folder}/tests/scoped_window_match.rs", "")

    def write(self, path, content):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        raw = content.encode()
        file.write_bytes(raw)
        self.files[path] = hashlib.sha256(raw).hexdigest()

    def role(self, package, kind, name, display, purpose, source):
        return dict(id=display, disposition=purpose, manifest=f"crates/{package}/Cargo.toml",
                    kind=kind, name=name, source=source, profile_test=kind != "bin",
                    dep_edges=[source])

    def test_same_name_in_core_and_cli_is_disambiguated_by_package(self):
        core = "crates/wang-core/tests/scoped_window_match.rs"
        cli = "crates/wang-cli/tests/scoped_window_match.rs"
        selected = self.role("wang-core", "test", "scoped_window_match", "selected", "selected", core)
        trigger = self.role("wang-cli", "test", "scoped_window_match", "trigger",
                            "compile_only_trigger", cli)
        stock = self.role("wang-cli", "bin", "wang", "wang", "stock", "crates/wang-cli/src/main.rs")
        proof.check_roles(self.root, [selected, trigger, stock], self.files)
        with self.assertRaisesRegex(ValueError, "source mismatch"):
            proof.check_roles(self.root, [dict(selected, source=cli, dep_edges=[cli]), trigger, stock],
                              self.files)
        with self.assertRaisesRegex(ValueError, "duplicate Cargo target"):
            proof.check_roles(self.root, [selected, dict(selected, id="other"), trigger, stock],
                              self.files)

    def test_missing_ignored_assets_fail_before_external_git_and_are_not_created(self):
        self.write(proof.ASSETS[0], "fixture object, not real COFF")
        with patch.object(proof, "git") as forbidden_git:
            with self.assertRaisesRegex(ValueError, "runtime-types.*runtime-sync.*runtime-log"):
                proof.check_assets(self.root, {asset: "0" * 64 for asset in proof.ASSETS})
            forbidden_git.assert_not_called()
        self.assertFalse((self.root / proof.ASSETS[-1]).exists())

    def test_source_hash_mismatch_and_unsafe_paths(self):
        proof.pin(self.root, "Cargo.toml", self.files["Cargo.toml"])
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            proof.pin(self.root, "Cargo.toml", "0" * 64)
        for value in ("../outside", "crates/../Cargo.toml", "C:/outside", "crates\\x"):
            with self.assertRaisesRegex(ValueError, "not a literal repository path"):
                proof.relative(value)


if __name__ == "__main__":
    unittest.main()
