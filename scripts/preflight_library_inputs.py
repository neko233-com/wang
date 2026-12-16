r"""Read-only Windows F01 source admission. Python 3.11+; run with -I -B.
Use trusted, quiescent independent clones (not linked worktrees) and trusted Git.
Supply --root and --pins as absolute local paths outside Wang, --git as an
absolute git.exe, and --sha256 from an independent review of the UTF-8 JSON:
  {"schema":"wang-library-inputs/1","root":"C:\\approved","libraries":{
    "wang-redis":{"kind":"public-control","origin":"https://github.com/neko233-com/wang-redis.git",
    "commit":"<40 lowercase hex>","package":"<package.name>","version":"<package.version>",
    "manifest_sha256":"<64 lowercase hex>","license_file":"LICENSE",
    "license_sha256":"<64 lowercase hex>","lock_sha256":null}}}
Use reviewed-private for private revisions. A public-control must identify a
published catalog row; it matches a reviewed public revision, not a tag attestation.
Clean means Git-reported status in quiescent clones, not a byte-for-byte checkout
audit or a guarantee against concurrent changes. Origins are literal credential-free
HTTPS URLs. Digests cover exact checkout bytes; null requires absent wang.lock.
Never derive approvals from the candidate. Exit 0 only for all 27 source pins;
1 incomplete, 2 invalid inputs. No tag resolution, sync, execution of Wang,
offline restore, licensing judgment or test verdict. Recheck before consumption.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import tomllib


class Rejected(ValueError):
    pass


def check(ok, reason="invalid-input"):
    if not ok:
        raise Rejected(reason)


def unique(pairs):
    result = dict(pairs)
    check(len(result) == len(pairs))
    return result


def local(path):
    check(path.is_absolute() and re.fullmatch("[A-Za-z]:", path.drive))
    for part in path.parts[1:]:
        check(part not in (".", "..") and ":" not in part and not part.endswith((" ", ".")))
    for node in (*reversed(path.parents), path):
        plain(node)
    return path


def plain(path):
    info = path.lstat()
    check(not stat.S_ISLNK(info.st_mode) and not (
        getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    ), "linked-input")
    check(stat.S_ISREG(info.st_mode) or stat.S_ISDIR(info.st_mode), "special-file")
    return info


def read(path, digest=None):
    info = plain(path)
    check(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= 1024 * 1024, "invalid-file")
    data = path.read_bytes()
    if digest is not None:
        check(hashlib.sha256(data).hexdigest() == digest, "digest-mismatch")
    return data


def validate(name, pin, catalog_row):
    check(type(pin) is dict and pin.keys() == set(
        "kind origin commit package version manifest_sha256 license_file license_sha256 lock_sha256".split()))
    check(pin["kind"] in ("public-control", "reviewed-private"))
    check(re.fullmatch(r"https://[A-Za-z0-9.-]+(?:/[A-Za-z0-9_.-]+)+", pin["origin"]))
    if pin["kind"] == "public-control":
        check(catalog_row.get("local_only", False) is False and type(catalog_row["tag"]) is str
              and catalog_row["tag"].strip(), "no-catalog-publication")
        check(pin["origin"] == catalog_row["remote"] == f"https://github.com/neko233-com/{name}.git")
    check(re.fullmatch("[0-9a-f]{40}", pin["commit"]) and int(pin["commit"], 16))
    for key in ("package", "version"):
        check(type(pin[key]) is str and pin[key].strip())
    check(re.fullmatch(r"(?i)(LICENSE|LICENCE|COPYING)(\.(md|txt))?", pin["license_file"]))
    for key in ("manifest_sha256", "license_sha256", "lock_sha256"):
        if key != "lock_sha256" or pin[key] is not None:
            check(re.fullmatch("[0-9a-f]{64}", pin[key]))


def inspect(repo, pin, executable):
    check(stat.S_ISDIR(plain(repo).st_mode), "not-directory")
    admin = repo / ".git"
    check(stat.S_ISDIR(plain(admin).st_mode), "not-independent")
    # Bound traversal to approved children, inspecting metadata before descent.
    stack = [repo]
    count = 0
    while stack:
        for item in stack.pop().iterdir():
            count += 1
            check(count <= 50000, "metadata-limit")
            if stat.S_ISDIR(plain(item).st_mode):
                stack.append(item)
    check(stat.S_ISREG(plain(admin / "index").st_mode), "nonstandard-index")
    for special in ("commondir", "objects/info/alternates", "info/grafts", "config.worktree"):
        check(not (admin / special).exists(), "nonstandard-git")

    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_ALLOW_PROTOCOL="", GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0")

    def git(*args, absent=False):
        proc = subprocess.run(
            [str(executable), "--no-pager", "--no-optional-locks", "--no-replace-objects",
             "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
             "--git-dir=" + str(admin), "--work-tree=" + str(repo), *args],
            cwd=repo, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=15)
        check(proc.returncode in ((0, 1) if absent else (0,)), "git-error")
        return proc.stdout

    keys = git("config", "--local", "--no-includes", "--name-only", "-z", "--list")
    check(not any(k.lower().startswith((b"include.", b"includeif.", b"filter.", b"extensions.",
        b"core.worktree", b"core.attributesfile", b"core.excludesfile", b"core.sparsecheckout",
        b"core.hookspath", b"core.splitindex", b"submodule.", b"url.")) or
        k.lower().endswith(b".promisor") for k in keys.split(b"\0")), "nonstandard-git")
    check(git("config", "--local", "--no-includes", "-z", "--get-all", "remote.origin.url",
              absent=True) == pin["origin"].encode() + b"\0", "origin-mismatch")
    expected = pin["commit"].encode()
    check(git("rev-parse", "--verify", "HEAD^{commit}").splitlines() == [expected], "commit-mismatch")
    # Never report filenames, diffs, raw diagnostics or candidate file contents.
    check(not git("rev-parse", "--shared-index-path").strip(), "nonstandard-index")
    index = git("ls-files", "-v", "--stage", "-z").split(b"\0")
    check(all(row.startswith((b"H 100644 ", b"H 100755 ")) for row in index if row),
          "nonstandard-index")
    check(not git("status", "--porcelain=v1", "-z", "--untracked-files=normal",
                  "--ignored=matching", "--ignore-submodules=all"), "dirty")
    tracked = {row.split(b"\t", 1)[1] for row in index if row}
    license_file = pin["license_file"]
    check({b"wang.toml", license_file.encode()} <= tracked, "untracked-evidence")
    package = tomllib.loads(read(repo / "wang.toml", pin["manifest_sha256"]).decode("utf-8"))["package"]
    check(package["name"] == pin["package"] and package["version"] == pin["version"], "package-mismatch")
    read(repo / license_file, pin["license_sha256"])
    lock = repo / "wang.lock"
    if pin["lock_sha256"] is None:
        check(not lock.exists() and b"wang.lock" not in tracked, "unexpected-lock")
    else:
        check(b"wang.lock" in tracked, "missing-lock")
        read(lock, pin["lock_sha256"])
    check(git("rev-parse", "--verify", "HEAD").splitlines() == [expected], "head-changed")


class PrivateArgParser(argparse.ArgumentParser):
    def error(self, message):
        # Default argparse diagnostics include untrusted paths and option values.
        raise Rejected("invalid-arguments")


def main():
    parser = PrivateArgParser(description=__doc__)
    for key in ("root", "pins", "git"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--sha256", required=True)
    args = parser.parse_args()
    project = local(Path(__file__).parents[1])
    root, pins, exe = map(local, (args.root, args.pins, args.git))
    check(root.parent != root and root.is_dir() and exe.is_file() and exe.name.lower() == "git.exe")
    check(not root.is_relative_to(project) and not project.is_relative_to(root))
    check(not pins.is_relative_to(root) and not pins.is_relative_to(project) and not exe.is_relative_to(root))
    approved = json.loads(read(pins, args.sha256).decode("utf-8"), object_pairs_hook=unique)
    check(approved.keys() == {"root", "schema", "libraries"} and approved["schema"] == "wang-library-inputs/1")
    check(approved["root"] == str(root))
    catalog = json.loads(read(local(project / "libraries/libraries.json")), object_pairs_hook=unique)
    rows = catalog["libraries"]
    check(len(rows) == 27)
    names = {}
    for row in rows:
        name = row["name"]
        check(re.fullmatch("wang-[a-z0-9-]+", name) and name not in names and row["path"] == "libraries/" + name)
        check(type(row["remote"]) is str and type(row.get("local_only", False)) is bool)
        check((row["tag"] is None) if row.get("local_only", False)
              else (type(row["tag"]) is str and bool(row["tag"].strip())))
        names[name] = row
    selected = approved["libraries"]
    check(type(selected) is dict and selected.keys() <= names.keys())
    for name, pin in selected.items():
        validate(name, pin, names[name])
    check(len({p["origin"] for p in selected.values()}) == len(selected))

    results = {}
    for name in names:
        if name not in selected:
            results[name] = {"status": "unpinned"}
            continue
        pin = selected[name]
        try:
            inspect(root / name, pin, exe)
            status = "source-matched"
        except FileNotFoundError:
            status = "unavailable"
        except Rejected as exc:
            status = str(exc)
        except ValueError:
            status = "invalid-metadata"
        except (OSError, subprocess.SubprocessError, KeyError, TypeError, IndexError, RecursionError):
            status = "unreadable"
        results[name] = {"kind": pin["kind"], "status": status}
    matched = sum(r["status"] == "source-matched" for r in results.values())
    print(json.dumps({"schema": "wang-library-source-report/1", "pins_sha256": args.sha256,
                      "source_matches": matched, "total": len(names), "libraries": results}))
    return int(matched != len(names))


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, ValueError, KeyError, AttributeError, TypeError, RecursionError):
        print('{"error":"invalid-library-inputs"}')
        raise SystemExit(2)
