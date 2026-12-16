"""Read-only preflight for a pinned, local Wang focused-build candidate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tomllib


ASSET_DIR = "crates/wang-aot/assets/"
ASSETS = tuple(ASSET_DIR + f"runtime-{kind}-x64-windows.obj"
               for kind in ("fs", "types", "sync", "log"))
CLI_MANIFEST = "crates/wang-cli/Cargo.toml"
SCHEMA = "wang-focused-preflight/1"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def record(value, keys, label):
    require(isinstance(value, dict) and value.keys() == set(keys.split()),
            f"{label}: unknown or missing field")


def relative(name):
    require(isinstance(name, str) and re.fullmatch(r"[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*", name)
            and not {".", ".."}.intersection(name.split("/")),
            f"not a literal repository path: {name!r}")
    return name


def real_file(root, name):
    item = root
    for segment in relative(name).split("/"):
        item = item / segment
        mode = item.lstat()
        require(not stat.S_ISLNK(mode.st_mode)
                and not (getattr(mode, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT),
                f"linked repository input: {name}")
    require(item.is_file(), f"not a regular input: {name}")
    return item


def pin(root, name, digest):
    require(isinstance(digest, str) and re.fullmatch("[0-9A-Fa-f]{64}", digest),
            f"expected SHA-256 pin: {name}")
    with real_file(root, name).open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    require(actual == digest.lower(), f"SHA-256 mismatch: {name}")


def git(root, *words, allowed=(0,)):
    # Inherited GIT_DIR / GIT_INDEX_FILE must not change the candidate.
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith("GIT_")}
    proc = subprocess.run(["git", "--no-optional-locks", "--no-pager",
                           "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
                           "-C", str(root), *words],
                          capture_output=True, env=env, check=False, timeout=30)
    require(proc.returncode in allowed,
            f"git {words[0]} failed ({proc.returncode}): {proc.stderr.decode(errors='replace').strip()}")
    return proc.returncode, proc.stdout


def load_toml(root, name):
    with real_file(root, name).open("rb") as stream:
        return tomllib.load(stream)


def target_source(root, manifest, cargo, name, kind):
    """Resolve only Wang's local lib/bin/test conventions, not arbitrary Cargo."""
    folder = manifest.removesuffix("/Cargo.toml")
    package = cargo["package"]
    if kind == "lib":
        target = cargo.get("lib", {})
        require(("lib" in cargo or package.get("autolib", True))
                and target.get("name", package["name"].replace("-", "_")) == name,
                f"no enabled lib target {manifest}:{name}")
        choices = [target.get("path", "src/lib.rs")]
    else:
        declarations = cargo.get(kind, [])
        require(all(isinstance(item.get("name"), str) for item in declarations),
                f"unnamed explicit {kind} target in {manifest}")
        explicit = [item for item in declarations if item["name"] == name]
        require(len(explicit) <= 1, f"ambiguous {kind} target {manifest}:{name}")
        target = explicit[0] if explicit else {}
        if "path" in target:
            choices = [target["path"]]
        else:
            require(explicit or package.get("auto" + kind + "s", True),
                    f"no enabled {kind} target {manifest}:{name}")
            if kind == "bin":
                choices = [f"src/bin/{name}.rs", f"src/bin/{name}/main.rs"]
                if name == package["name"]:
                    choices.append("src/main.rs")
            else:
                choices = [f"tests/{name}.rs", f"tests/{name}/main.rs"]
    require(not target.get("required-features"), f"feature-dependent target {manifest}:{name}")
    present = []
    for candidate in choices:
        path = folder + "/" + relative(candidate)
        try:
            real_file(root, path)
        except FileNotFoundError:
            continue
        present.append(path)
    require(len(present) == 1, f"missing or ambiguous target source {manifest}:{kind}:{name}")
    return present[0]


def check_roles(root, roles, files):
    require(isinstance(roles, list) and roles, "roles must be a nonempty array")
    members = load_toml(root, "Cargo.toml")["workspace"]["members"]
    identities, ids, dispositions = set(), set(), []
    for role in roles:
        record(role, "id manifest kind name source profile_test disposition dep_edges", "role")
        ident, manifest, kind, name = (role[k] for k in ("id", "manifest", "kind", "name"))
        require(isinstance(ident, str) and re.fullmatch("[A-Za-z0-9_]+", ident)
                and ident not in ids, f"duplicate or invalid role id: {ident!r}")
        ids.add(ident)
        require(relative(manifest) in {member + "/Cargo.toml" for member in members},
                f"not a literal Wang package manifest: {manifest}")
        require(kind in ("lib", "bin", "test") and isinstance(name, str)
                and re.fullmatch("[A-Za-z0-9_-]+", name), f"invalid target for {ident}")
        identity = (manifest, kind, name)
        require(identity not in identities, f"duplicate Cargo target for {ident}: {identity}")
        identities.add(identity)
        source, edges = role["source"], role["dep_edges"]
        require(isinstance(edges, list) and edges and edges[0] == source
                and manifest in files and all(relative(edge) in files for edge in edges),
                f"target manifest/source/declared direct edges must be pinned: {ident}")
        require(target_source(root, manifest, load_toml(root, manifest), name, kind) == source,
                f"target source mismatch: {ident}")
        disposition = role["disposition"]
        dispositions.append(disposition)
        if disposition == "stock":
            require(identity == (CLI_MANIFEST, "bin", "wang") and role["profile_test"] is False,
                    f"not the normal wang executable role: {ident}")
        elif disposition == "compile_only_trigger":
            require(manifest == CLI_MANIFEST and kind == "test" and role["profile_test"] is True,
                    f"not a CLI integration stock trigger: {ident}")
        else:
            require(disposition == "selected" and kind in ("lib", "test")
                    and role["profile_test"] is True, f"not a selected Rust harness: {ident}")
    require(dispositions.count("stock") == dispositions.count("compile_only_trigger") <= 1
            and "selected" in dispositions, "stock and its trigger must be one pair or both absent")


def check_assets(root, assets):
    require(isinstance(assets, dict) and assets.keys() == set(ASSETS),
            "exactly four Windows runtime assets must be pinned")
    missing = []
    for name in ASSETS:
        try:
            real_file(root, name)
        except FileNotFoundError:
            missing.append(name)
    require(not missing, "runtime assets missing (no copy attempted): " + ", ".join(missing))
    for index, name in enumerate(ASSETS):
        pin(root, name, assets[name])
        if index == 0:
            git(root, "ls-files", "--error-unmatch", "--", name)
        else:
            git(root, "check-ignore", "-q", "--", name)


def unique_object(pairs):
    value = {}
    for key, item in pairs:
        require(key not in value, f"duplicate JSON field: {key}")
        value[key] = item
    return value


def preflight(root, plan):
    record(plan, "schema head tree roles files assets", "manifest")
    require(plan["schema"] == SCHEMA, "unknown preflight manifest schema")
    require(all(isinstance(plan[k], str) and re.fullmatch("[0-9a-f]{40}", plan[k])
                for k in ("head", "tree")), "head and tree must be lowercase Git object IDs")
    top = git(root, "rev-parse", "--show-toplevel")[1].decode("utf-8").strip()
    require(Path(top).resolve(strict=True) == root, "root is not the exact candidate top-level")
    found = git(root, "rev-parse", "HEAD", "HEAD^{tree}")[1].decode("ascii").splitlines()
    require(found == [plan["head"], plan["tree"]], "candidate head/tree mismatch")
    require(not git(root, "status", "--porcelain=v1", "--untracked-files=all")[1],
            "candidate has tracked or untracked changes")
    files = plan["files"]
    require(isinstance(files, dict) and {"Cargo.toml", "Cargo.lock"} <= files.keys(),
            "workspace manifest and lockfile must be pinned")
    for name, digest in files.items():
        pin(root, name, digest)
    git(root, "ls-files", "--error-unmatch", "--", *files)
    check_roles(root, plan["roles"], files)
    check_assets(root, plan["assets"])
    require(found == git(root, "rev-parse", "HEAD", "HEAD^{tree}")[1].decode("ascii").splitlines()
            and not git(root, "status", "--porcelain=v1", "--untracked-files=all")[1],
            "candidate changed during read-only preflight")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("manifest", type=Path)
    args = parser.parse_args()
    try:
        with args.manifest.open(encoding="utf-8") as stream:
            plan = json.load(stream, object_pairs_hook=unique_object)
        preflight(args.root.resolve(strict=True), plan)
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
        print(f"focused preflight: {error}", file=sys.stderr)
        return 1
    print(f"focused preflight: static inputs passed for {plan['head']} (no build or launch)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
