"""Prepare neutral inputs and collect the optional Win64 COFF pack candidates.

This producer never starts a tool, publishes a pack or issues a compiler
trust manifest. A separately reviewed BeforeExecution Job runner performs
the fixed commands and supplies an independently pinned execution receipt.
Exact shapes and user-selectable unsupported modes fail closed.
"""

import argparse
from datetime import datetime
import json
from pathlib import Path
import os
import re
import stat
import struct
import sys

import checked_root_coff_v1 as coff
from checked_root_coff_v1 import h, require, Rejected


PROFILE = "wang-win64-checked-root-coff-v1"
C_FLAGS = ("/nologo", "/O2", "/Gy", "/Gw", "/GS-", "/Zl", "/Brepro",
           "/TC", "/DWANG_FREESTANDING", "/c")
ENTRY_FLAG = "/DWANG_FS_ROOT_ENTRY_V1=1"
ENTRY_MARKER = "/DWANG_FS_ROOT_INPUT_MARKER="
TYPES_MARKER = "/DWANG_TYPES_SOURCE_MARKER="
ENTRY = ("runtime.c", "fs_root/kernel.inc", "deadline_queue.inc", "fs_root/types.inc",
         "fs_root/executor.inc", "fs_root/graph.inc", "fs_root/turn.inc",
         "fs_root/service.inc", "fs_root_authority.inc", "fs_root/exit.inc",
         "fs_root/terminal.inc", "fs_root/invoke.inc", "fs_root/receiver.inc",
         "fs_root/entry.inc", "fs_root/deadline.inc", "clock_us.h",
         "plugin_windows.inc", "fs_root/startup.inc")
TYPES = ("runtime_types.c", "bytes_runtime.inc", "compress_runtime.inc",
         "json_parse.inc", "ownership_runtime.inc", "server_runtime.inc")
UNITS = {"entry-fs": ENTRY, "chkstk": ("chkstk.asm",), "types": TYPES,
         "sync": ("sync_runtime.c",), "log": ("log_runtime.c",)}
NAMES = {"entry-fs": "entry.obj", "chkstk": "stack.obj", "types": "types.obj",
         "sync": "sync.obj", "log": "log.obj"}
TOOLS = {"entry-fs": "cl", "chkstk": "ml64", "types": "cl", "sync": "cl", "log": "cl"}
OPTIONAL = Path("assets/checked-root-v1")
KNOWN_TOOL = {"cl": "88c8344236a27a6e727e0a8edc49aaa2690bdc7a9464b9d18cc7abe70a9f1c0d",
              "ml64": "a776cf32777d2df2e201a769bb5bd6502bb72bac98f60c6f53a4bfcecd0db8ed"}
KNOWN_TOOL_SUPPORT = {
    "c1.dll": "48bb561939cfd8fbf194bb73b111b2083912da4fb81af2c181cbe8f4b89e5ad1",
    "c2.dll": "98050f97d60f7e95fcaf3525a7103e4818fba498a43563922476819ce88ed162",
    "vctip.exe": "e175c981ca866689bf8f8d9bd5ba1e71e2eb1c9d389de555744b0cb439250996",
}
CAP = 60000
MAX_JSON = 1024 * 1024


def exact(obj, keys, reason):
    require(isinstance(obj, dict) and set(obj) == set(keys), reason)


def sha(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value)
            and int(value, 16) != 0, "not an exact nonzero SHA-256")
    return value


def git_id(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{40}", value)
            and int(value, 16) != 0, "invalid source commit or tree")
    return value


def digest_fields(*fields):
    import hashlib
    digest = hashlib.sha256()
    for field in fields:
        digest.update(struct.pack("<Q", len(field)))
        digest.update(field)
    return digest.hexdigest()


def computed_markers(raw):
    def pairs(names):
        return [field for name in names for field in (name.encode("ascii"), raw[name])]
    ep = b"wang_fs_root_input_v1_"
    flags = " ".join((*C_FLAGS, ENTRY_FLAG, ENTRY_MARKER)).encode("ascii")
    return {"entry-fs": ep + digest_fields(ep, flags, *pairs(ENTRY)).encode("ascii"),
            "types": b"wang_types_input_v1_" + digest_fields(*pairs(TYPES)).encode("ascii")}


def flag_list(role, markers):
    if role == "chkstk":
        return ("/nologo", "/c")
    if role == "entry-fs":
        return (*C_FLAGS, ENTRY_FLAG, ENTRY_MARKER + markers[role].decode("ascii"))
    if role == "types":
        return (*C_FLAGS, TYPES_MARKER + markers[role].decode("ascii"))
    if role == "sync":
        return (*C_FLAGS, "/std:c11", "/experimental:c11atomics")
    return C_FLAGS


def qualified_path(value, *, exists=True):
    require(isinstance(value, (str, Path)), "invalid path")
    p = Path(value)
    require(p.is_absolute() and ".." not in p.parts and p.drive and not p.drive.startswith("\\\\"),
            "not a local absolute path")
    require(p.resolve(strict=exists) == p, "path is aliased")
    for node in (p, *p.parents):
        if node == p and not exists and not node.exists():
            continue
        info = node.lstat()
        require(not stat.S_ISLNK(info.st_mode) and not
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
                "reparse or link path rejected")
    return p


def bounded_read(path, maximum):
    p = qualified_path(path)
    index = p.stat()
    require(stat.S_ISREG(index.st_mode) and 0 < index.st_size <= maximum, "file size or kind")
    with p.open("rb") as stream:
        start = os.fstat(stream.fileno())
        data = stream.read(maximum + 1)
        end = os.fstat(stream.fileno())
    def mark(s):
        return s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns
    require(len(data) == index.st_size and mark(index) == mark(start) ==
            mark(end) == mark(p.stat()), "file drift during read")
    return data


def read_json(path, approved_sha=None):
    data = bounded_read(path, MAX_JSON)
    if approved_sha is not None:
        require(h(data) == sha(approved_sha), "independent JSON pin mismatch")

    def no_duplicates(pairs):
        out = {}
        for k, v in pairs:
            require(k not in out, "repeated JSON key")
            out[k] = v
        return out
    return json.loads(data, object_pairs_hook=no_duplicates, parse_constant=reject_constant), h(data)


def reject_constant(_):
    raise Rejected("nonstandard JSON value")


def bytes_json(doc):
    return (json.dumps(doc, sort_keys=True, indent=2, ensure_ascii=True,
                       allow_nan=False) + "\n").encode("utf-8")


def write_new(path, data):
    with path.open("xb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())


def new_dir(p):
    p = qualified_path(p, exists=False)
    p.mkdir(mode=0o700, exist_ok=False)
    qualified_path(p)
    return p


def distinct(a, b):
    require(a != b and a not in b.parents and b not in a.parents, "staging paths overlap")


def approved_recipe(path, approval):
    doc, digest = read_json(path, approval)
    exact(doc, ("format", "source_commit", "source_tree", "raw", "tools",
                "tool_support", "system_inputs", "sdk_include_dirs", "system_reads",
                "producer_sources", "system_root"), "unknown recipe format")
    require(doc["format"] == PROFILE, "unsupported approved recipe")
    git_id(doc["source_commit"])
    git_id(doc["source_tree"])
    sysroot = qualified_path(doc["system_root"])
    require(sysroot.is_dir() and sysroot == qualified_path(os.environ.get("SystemRoot", "")),
            "Windows base identity mismatch")
    own_sources = (Path(__file__).resolve(), Path(coff.__file__).resolve())
    exact(doc["producer_sources"], (p.name for p in own_sources), "producer source bindings")
    for p in own_sources:
        require(h(bounded_read(p, MAX_JSON)) == sha(doc["producer_sources"][p.name]),
                "producer source bytes differ from independent recipe")
    all_raw = {name for names in UNITS.values() for name in names}
    exact(doc["raw"], all_raw, "wrong full ordered source raw corpus")
    for v in doc["raw"].values():
        sha(v)
    exact(doc["tools"], KNOWN_TOOL, "unsupported tool roles")
    exact(doc["tool_support"], KNOWN_TOOL_SUPPORT, "unsupported tool support roles")
    vc_dirs = set()
    for field, map_ in (("tools", KNOWN_TOOL), ("tool_support", KNOWN_TOOL_SUPPORT)):
        for key, prior_sha in map_.items():
            tool = doc[field][key]
            exact(tool, ("path", "sha256"), "tool identity shape")
            p = qualified_path(tool["path"])
            basename = key + ".exe" if field == "tools" else key
            require(p.name.lower() == basename and tool["sha256"] == prior_sha
                    and h(bounded_read(p, 32 * 1024 * 1024)) == prior_sha, "wrong actual tool bytes")
            vc_dirs.add(p.parent)
    require(len(vc_dirs) == 1 and tuple(n.lower() for n in next(iter(vc_dirs)).parts[-2:])
            == ("hostx64", "x64"), "tools must be in one reviewed Hostx64/x64 directory")
    require(isinstance(doc["system_inputs"], dict) and len(doc["system_inputs"]) <= 1024,
            "bad system dependency inventory")
    require(isinstance(doc["sdk_include_dirs"], list) and
            0 < len(doc["sdk_include_dirs"]) <= 16, "explicit includes are required")
    includes = tuple(qualified_path(d) for d in doc["sdk_include_dirs"])
    require(all(p.is_dir() for p in includes) and len(set(includes)) == len(includes),
            "invalid pinned include path list")
    exact(doc["system_reads"], UNITS, "missing per-role SDK/host read inventory")
    union = set()
    for listed in doc["system_reads"].values():
        require(isinstance(listed, list) and all(isinstance(p, str) for p in listed)
                and len(set(listed)) == len(listed), "invalid dependency list")
        union.update(listed)
    require(union == set(doc["system_inputs"]) and doc["system_reads"]["sync"],
            "unbound SDK or host dependency")
    for name, expected in doc["system_inputs"].items():
        p = qualified_path(name)
        require(h(bounded_read(p, 32 * 1024 * 1024)) == sha(expected), "toolchain dependency mismatch")
    return doc, digest


def read_sources(src, doc):
    raw = {}
    for name, expected in doc["raw"].items():
        data = bounded_read(src / Path(name), coff.EXPECTED_TOOL_BOUNDS)
        require(h(data) == expected, "source changed or checkout EOLs differ")
        raw[name] = data
    return raw


def planned_jobs(doc, raw):
    marks = computed_markers(raw)
    out = []
    for role, names in UNITS.items():
        tool = doc["tools"][TOOLS[role]]
        args = [*flag_list(role, marks), "src/" + names[0], "/Foraw/" + NAMES[role]]
        out.append({"role": role, "program": tool["path"], "tool_sha256": tool["sha256"],
                    "args": args, "cwd": ".", "limit_ms": CAP})
    return out


def environment(doc, *, temp):
    win = Path(doc["system_root"])
    return {"SystemRoot": str(win), "WINDIR": str(win), "SystemDrive": win.drive,
            "PATH": str(Path(doc["tools"]["cl"]["path"]).parent),
            "INCLUDE": ";".join(doc["sdk_include_dirs"]), "TEMP": temp, "TMP": temp}


def plan_document(doc, digest, raw):
    return {"format": PROFILE, "recipe": digest, "source_commit": doc["source_commit"],
            "source_tree": doc["source_tree"], "jobs": planned_jobs(doc, raw),
            "environment": environment(doc, temp="tmp"), "inherit_environment": False,
            "expected_system_reads": doc["system_reads"],
            "notes": "private runner input only; no approval and no inheritance of CL/_CL_"}


def checkout_root(src):
    require(src.name == "src" and src.parent.name == "wang-aot" and
            src.parent.parent.name == "crates", "use a Wang checkout's crates/wang-aot/src")
    return src.parents[2]


def prepare(source, stage, recipe):
    doc, digest = recipe
    src = qualified_path(source)
    stage = qualified_path(stage, exists=False)
    require(src.is_dir(), "missing source directory")
    distinct(checkout_root(src), stage)
    require(not stage.exists(), "stage must not already exist")
    raw = read_sources(src, doc)
    # This is the approved six-file ordered Types identity, not a newly
    # discovered include set and not permission to omit vendor SDK evidence.
    order = bounded_read(src.parent / "build_support/windows_types.inputs", 4096)
    require(tuple(order.decode("ascii").splitlines()) == TYPES, "wrong Types input order")
    new_dir(stage)
    (stage / "src").mkdir()
    (stage / "raw").mkdir()
    (stage / "tmp").mkdir()
    for name, data in raw.items():
        p = stage / "src" / Path(name)
        p.parent.mkdir(parents=True, exist_ok=True)
        write_new(p, data)
    require(read_sources(stage / "src", doc) == raw and read_sources(src, doc) == raw,
            "source changed during projection")
    write_new(stage / "runner-plan.json", bytes_json(plan_document(doc, digest, raw)))

def utc(stamp):
    require(isinstance(stamp, str) and stamp.endswith("Z") and "T" in stamp,
            "not a UTC observation")
    at = datetime.fromisoformat(stamp[:-1] + "+00:00")
    return at


def unique_names(path, names):
    require({p.name for p in path.iterdir()} == set(names), "unreviewed staged files")


def trusted_observations(stage, doc, plan, receipt_sha):
    rec, pin = read_json(stage / "runner-receipt.json", receipt_sha)
    exact(rec, ("format", "plan_sha256", "stage", "observations"), "execution receipt profile")
    require(rec["format"] == PROFILE and rec["plan_sha256"] == h(bytes_json(plan)) and
            qualified_path(rec["stage"]) == stage, "execution receipt is not for this plan and stage")
    expect = plan["jobs"]
    jobs = rec["observations"]
    require(isinstance(jobs, list) and len(jobs) == len(expect), "wrong compiler job count")
    pids, old = set(), None
    for job, ref in zip(jobs, expect):
        exact(job, ("job", "pid", "started_utc", "exit", "elapsed_ms",
                    "before_execution", "initial_members", "stdout_eof", "stderr_eof",
                    "active_after", "natural", "aux", "raw_sha256", "local_reads",
                    "system_reads", "stdout_sha256", "stderr_sha256", "environment"),
              "execution job receipt shape")
        require(job["environment"] == environment(doc, temp=str(stage / "tmp")),
                "actual child environment differs from closed recipe")
        require(job["job"] == ref and type(job["pid"]) is int and job["pid"] > 0
                and job["pid"] not in pids and job["initial_members"] == [job["pid"]]
                and job["before_execution"] is True and job["stdout_eof"] is True
                and job["stderr_eof"] is True and type(job["exit"]) is int and job["exit"] == 0
                and type(job["active_after"]) is int and job["active_after"] == 0
                and type(job["elapsed_ms"]) is int and 0 <= job["elapsed_ms"] < ref["limit_ms"],
                "unproved supervised compile outcome")
        pids.add(job["pid"])
        when = utc(job["started_utc"])
        require(old is None or when > old, "unproved sequential job ordering")
        old = when
        role = ref["role"]
        if job["aux"] is not None:
            aux = job["aux"]
            exact(aux, ("pid", "path", "sha256", "only_job_member_after_root_eof",
                        "reaped_owned"), "invalid build auxiliary shape")
            expected = doc["tool_support"]["vctip.exe"]
            require(TOOLS[role] == "cl" and job["natural"] is False and
                    type(aux["pid"]) is int and aux["pid"] > 0 and aux["pid"] not in pids
                    and aux["path"] == expected["path"] and aux["sha256"] == expected["sha256"]
                    and aux["only_job_member_after_root_eof"] is True
                    and aux["reaped_owned"] is True, "unknown auxiliary or forced compiler")
            pids.add(aux["pid"])
        else:
            require(job["natural"] is True, "non-natural Job without proven auxiliary")
        require(job["local_reads"] == sorted(UNITS[role]) and
                job["system_reads"] == sorted(doc["system_reads"][role]),
                "actual include/read closure differs from approved recipe")
        for field in ("raw_sha256", "stdout_sha256", "stderr_sha256"):
            sha(job[field])
    return jobs, pin


def collect(stage_path, output, recipe, receipt_sha):
    doc, digest = recipe
    stage = qualified_path(stage_path)
    out = qualified_path(output, exists=False)
    distinct(stage, out)
    require(stage.parent == out.parent and not out.exists(), "fresh pack sibling required")
    unique_names(stage, ("src", "raw", "tmp", "runner-plan.json", "runner-receipt.json"))
    unique_names(qualified_path(stage / "tmp"), ())
    raw_src = read_sources(stage / "src", doc)
    actual_names = set()
    for p in (stage / "src").rglob("*"):
        qualified_path(p)
        if p.is_file():
            actual_names.add(p.relative_to(stage / "src").as_posix())
        else:
            require(p.is_dir(), "unreviewed staged input type")
    require(actual_names == set(raw_src), "unreviewed files in neutral source projection")
    unique_names(stage / "raw", NAMES.values())
    plan = plan_document(doc, digest, raw_src)
    plan_bytes = bounded_read(stage / "runner-plan.json", MAX_JSON)
    require(bytes_json(plan) == plan_bytes, "neutral runner plan changed")
    jobs, receipt = trusted_observations(stage, doc, plan, receipt_sha)
    marks = computed_markers(raw_src)
    gathered = {}
    # Finish all validation in memory before creating any result directory.
    for job in jobs:
        role = job["job"]["role"]
        raw = bounded_read(stage / "raw" / NAMES[role], coff.EXPECTED_TOOL_BOUNDS)
        require(h(raw) == job["raw_sha256"], "raw object is not independently measured")
        gathered[role] = coff.canonicalize(raw, role, marks.get(role))
    require(read_sources(stage / "src", doc) == raw_src, "raw sources changed during collection")
    for job in jobs:
        role = job["job"]["role"]
        require(h(bounded_read(stage / "raw" / NAMES[role], coff.EXPECTED_TOOL_BOUNDS)) ==
                job["raw_sha256"], "raw object changed during collection")
    new_dir(out)
    folder = out / OPTIONAL
    folder.mkdir(parents=True, exist_ok=False)
    for role, (data, _) in gathered.items():
        target = folder / NAMES[role]
        write_new(target, data)
        require(bounded_read(target, coff.EXPECTED_TOOL_BOUNDS) == data, "candidate write-back drift")
    candidate = {
        "format": PROFILE, "status": "candidate-only",
        "source_commit": doc["source_commit"], "source_tree": doc["source_tree"],
        "recipe": digest, "runner_receipt": receipt,
        "stage_id": h(str(stage).casefold().encode("utf-8")),
        "started_utc": jobs[0]["started_utc"],
        "assembly_source": doc["raw"]["chkstk.asm"],
        "measurements": {r: receipt for r, (_, receipt) in gathered.items()},
        "markers": {r: m.decode("ascii") for r, m in marks.items()},
    }
    # Informational candidate; never named or written as the compiler's
    # six-line trust input, never signed or installed here.
    write_new(out / "candidate.json", bytes_json(candidate))


def read_pack(path, recipe_sha):
    base = qualified_path(path)
    unique_names(base, ("assets", "candidate.json"))
    unique_names(base / "assets", ("checked-root-v1",))
    folder = base / OPTIONAL
    unique_names(folder, NAMES.values())
    cand, receipt = read_json(base / "candidate.json")
    exact(cand, ("format", "status", "source_commit", "source_tree", "recipe", "runner_receipt",
                 "stage_id", "started_utc", "assembly_source", "measurements", "markers"),
          "bad candidate receipt")
    require(cand["format"] == PROFILE and cand["status"] == "candidate-only" and
            cand["recipe"] == sha(recipe_sha), "not candidates for the approved recipe")
    git_id(cand["source_commit"])
    git_id(cand["source_tree"])
    utc(cand["started_utc"])
    for field in ("runner_receipt", "stage_id", "assembly_source"):
        sha(cand[field])
    exact(cand["markers"], ("entry-fs", "types"), "wrong marker list")
    exact(cand["measurements"], UNITS, "wrong object roles")
    data = {}
    for role, fields in cand["measurements"].items():
        exact(fields, ("raw_sha256", "canonical_sha256", "retained_sha256", "canonical_bytes",
                       "sections", "symbols"), "bad retained measurement")
        for key in ("raw_sha256", "canonical_sha256", "retained_sha256"):
            sha(fields[key])
        obj = bounded_read(folder / NAMES[role], coff.EXPECTED_TOOL_BOUNDS)
        require(h(obj) == fields["canonical_sha256"] and len(obj) == fields["canonical_bytes"],
                "candidate object drift")
        p = coff.parse(obj)
        coff.metadata_profile(p, role, empty=True)
        marker = cand["markers"].get(role)
        coff.prove_roles(p, role, marker.encode("ascii") if marker is not None else None)
        require(coff.serialize(p) == obj and
                coff.retained_ledger(p, p) == fields["retained_sha256"]
                and len(p.sections) == fields["sections"] and len(p.symbols) == fields["symbols"],
                "candidate metadata or retained ledger drift")
        coff.privacy_audit(obj)
        data[role] = obj
    return cand, receipt, data


def compare(a, b, recipe_sha, output):
    aroot, broot = qualified_path(a), qualified_path(b)
    distinct(aroot, broot)
    out = qualified_path(output, exists=False)
    require(aroot.parent == broot.parent == out.parent and out.name == "comparison.json",
            "comparison must be a new exact sibling receipt")
    for root in (aroot, broot):
        distinct(root, out)
    first, fa, ab = read_pack(aroot, recipe_sha)
    second, fb, bb = read_pack(broot, recipe_sha)
    require(first["stage_id"] != second["stage_id"] and
            first["runner_receipt"] != second["runner_receipt"] and
            utc(first["started_utc"]) != utc(second["started_utc"]), "not distinct staged receipts")
    for k in ("source_commit", "source_tree", "assembly_source", "markers"):
        require(first[k] == second[k], "two builds disagree on the approved input shape")
    require(ab == bb, "canonical pack not reproducible")
    write_new(out, bytes_json({
        "format": PROFILE, "status": "reproduced-candidate-awaiting-independent-approval",
        "recipe": recipe_sha, "first": fa, "second": fb, "source_commit": first["source_commit"],
        "source_tree": first["source_tree"], "assembly_source": first["assembly_source"],
        "canonical_sha256": {r: h(artifact) for r, artifact in ab.items()},
    }))


def main(argv=None):
    cli = argparse.ArgumentParser(description=__doc__)
    routes = cli.add_subparsers(dest="mode", required=True)
    p = routes.add_parser("prepare")
    p.add_argument("--source", required=True)
    p.add_argument("--stage", required=True)
    p = routes.add_parser("collect")
    p.add_argument("--stage", required=True)
    p.add_argument("--candidate", required=True)
    p.add_argument("--runner-receipt-sha", required=True)
    p = routes.add_parser("compare")
    p.add_argument("--first", required=True)
    p.add_argument("--second", required=True)
    p.add_argument("--comparison", required=True)
    for route in routes.choices.values():
        route.add_argument("--recipe", required=True)
        route.add_argument("--approved-recipe-sha", required=True)
    args = cli.parse_args(argv)
    try:
        require(os.name == "nt" and sys.version_info >= (3, 12), "Windows with Python 3.12+ required")
        recipe = approved_recipe(args.recipe, args.approved_recipe_sha)
        if args.mode == "prepare":
            prepare(args.source, args.stage, recipe)
        elif args.mode == "collect":
            collect(args.stage, args.candidate, recipe, args.runner_receipt_sha)
        else:
            compare(args.first, args.second, recipe[1], args.comparison)
        return 0
    except Rejected as problem:
        print(f"checked-root producer refused: {problem}", file=sys.stderr)
    except (OSError, KeyError, ValueError, TypeError, struct.error, OverflowError):
        print("checked-root producer refused: malformed or unreadable input/output", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
