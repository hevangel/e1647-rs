#!/usr/bin/env python3
"""Compare owned e case values with an explicitly configured reference adapter.

Raw subprocess output and command arguments never enter the report. This is
case-level comparison infrastructure, not a claim of IEEE conformance.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath, PureWindowsPath
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
IDENTIFIER = re.compile(r"[a-zA-Z0-9_.-]+\Z")
RESULT = re.compile(r"E1647_RESULT ([a-zA-Z0-9_.-]+)=(.*)\Z")
OUTPUT_LIMIT = 1_048_576
BUNDLE_TAG = b"e1647-qualification-bundle-v1\0"
# A generation summary records seed-independent properties of generated
# objects, so every listed seed (and a repeat of the case seed) must yield
# the same owned values on each backend.
OBSERVATIONS = ("deterministic", "generation_summary")
SUMMARY_SEED_LIMIT = 8


class ConfigurationError(ValueError):
    pass


class AdapterFailure(ValueError):
    pass


def digest(data):
    return hashlib.sha256(data).hexdigest()


def repository_relative_path(value, label):
    """Return one canonical repository-relative path, or reject unsafe input.

    Manifest paths are POSIX-style and normalized so the same logical bundle
    always produces the same staging layout and identity. Absolute paths,
    drive/UNC spellings, backslashes, empty/dot components and ``..`` traversal
    are rejected rather than resolved.
    """
    if not isinstance(value, str) or not value or "\x00" in value:
        raise ConfigurationError(f"{label} must be a nonempty path")
    if "\\" in value:
        raise ConfigurationError(f"{label} must use forward slashes")
    windows = PureWindowsPath(value)
    if (value.startswith("/") or PurePosixPath(value).is_absolute()
            or windows.is_absolute() or windows.drive or windows.root):
        raise ConfigurationError(f"{label} must be repository-relative")
    if any(part in ("", ".", "..") for part in value.split("/")):
        raise ConfigurationError(f"{label} must not contain empty, dot or parent components")
    relative = PurePosixPath(value)
    if not relative.parts:
        raise ConfigurationError(f"{label} must be repository-relative")
    return relative


def resolve_repository_file(root, relative, label):
    """Resolve a validated repository file, rejecting symlink escapes."""
    candidate = root.joinpath(*relative.parts)
    try:
        resolved = candidate.resolve()
    except (OSError, RuntimeError) as error:
        raise ConfigurationError(f"{label} is not accessible") from error
    if not resolved.is_relative_to(root):
        raise ConfigurationError(f"{label} escapes the repository")
    if not resolved.is_file():
        raise ConfigurationError(f"{label} is missing")
    return resolved


def case_bundle(case, root=ROOT):
    """Read the entry source and declared dependencies as one sorted snapshot.

    Dependency order in the manifest does not affect bundle identity. Loaded
    cases carry resolved paths; hand-built cases are resolved from ``root``.
    """
    root = Path(root).resolve()
    if isinstance(case.get("source_relative"), str) and "dependency_paths" in case:
        source_relative = case["source_relative"]
        source_path = Path(case["source_path"])
        dependencies = list(zip(case["dependencies"], case["dependency_paths"]))
    else:
        source_rel = repository_relative_path(case.get("source"), "case source")
        source_relative = source_rel.as_posix()
        source_path = resolve_repository_file(root, source_rel, "case source")
        dependencies = []
        seen = {source_relative}
        declared = case.get("dependencies", [])
        if not isinstance(declared, list):
            raise ConfigurationError("case dependencies must be a list")
        for value in declared:
            relative = repository_relative_path(value, "case dependency")
            key = relative.as_posix()
            if key in seen:
                continue
            seen.add(key)
            dependencies.append((key, resolve_repository_file(root, relative, "case dependency")))
    entries = [{"path": source_relative, "data": Path(source_path).read_bytes(), "source": True}]
    entries.extend(
        {"path": relative, "data": Path(path).read_bytes(), "source": False}
        for relative, path in dependencies
    )
    entries.sort(key=lambda entry: entry["path"])
    return entries


def bundle_digest(entries):
    """Hash every bundle path and byte, independent of manifest ordering."""
    digest = hashlib.sha256()
    digest.update(BUNDLE_TAG)
    validated = []
    seen = set()
    for entry in entries:
        relative = repository_relative_path(entry.get("path"), "bundle entry path")
        if relative.as_posix() != entry["path"] or relative.as_posix() in seen:
            raise ConfigurationError("bundle entry paths must be unique normalized paths")
        seen.add(relative.as_posix())
        data = entry.get("data")
        if not isinstance(data, bytes):
            raise ConfigurationError("bundle entry data must be bytes")
        validated.append((relative.as_posix(), data))
    for path, data in sorted(validated):
        path_bytes = path.encode("utf-8")
        digest.update(len(path_bytes).to_bytes(8, "big"))
        digest.update(path_bytes)
        digest.update(len(data).to_bytes(8, "big"))
        digest.update(data)
    return digest.hexdigest()


def bundle_file_records(entries):
    return [
        {"path": path, "sha256": digest(data)}
        for path, data in sorted((entry["path"], entry["data"]) for entry in entries)
    ]


def staging_parent_is_safe(root, root_real, parent):
    """Check the nearest existing ancestor before creating staging directories."""
    ancestor = parent
    while not ancestor.exists() and not ancestor.is_symlink():
        if ancestor == root:
            break
        ancestor = ancestor.parent
    try:
        resolved = ancestor.resolve()
    except (OSError, RuntimeError) as error:
        raise ConfigurationError("bundle staging path is not accessible") from error
    if not resolved.is_relative_to(root_real):
        raise ConfigurationError("bundle file escapes the staging root")


def stage_bundle(entries, root):
    """Stage regular files below ``root`` and verify every resolved path."""
    root = Path(root)
    if root.is_symlink():
        raise ConfigurationError("bundle staging root must not be a symlink")
    root.mkdir(parents=True, exist_ok=True)
    if not root.is_dir():
        raise ConfigurationError("bundle staging root is not a directory")
    root_real = root.resolve()
    seen = set()
    for entry in entries:
        relative = repository_relative_path(entry.get("path"), "bundle entry path")
        if relative.as_posix() != entry["path"] or relative.as_posix() in seen:
            raise ConfigurationError("bundle entry paths must be unique normalized paths")
        seen.add(relative.as_posix())
        data = entry.get("data")
        if not isinstance(data, bytes):
            raise ConfigurationError("bundle entry data must be bytes")
        target = root.joinpath(*relative.parts)
        staging_parent_is_safe(root, root_real, target.parent)
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.parent.resolve().is_relative_to(root_real):
            raise ConfigurationError("bundle file escapes the staging root")
        if target.is_symlink() or (target.exists() and not target.is_file()):
            raise ConfigurationError("bundle file collides with a non-regular file")
        if target.exists():
            target.unlink()
        target.write_bytes(data)
        if not target.resolve().is_relative_to(root_real) or not target.is_file():
            raise ConfigurationError("bundle file escapes the staging root")
    return root


def bundle_state(root):
    """Return exact regular-file/symlink state below a staging directory."""
    root = Path(root)
    state = {}
    if root.is_symlink():
        return {"": ("symlink", os.readlink(root))}
    if not root.is_dir():
        return state
    for base, directories, files in os.walk(root, followlinks=False):
        base_path = Path(base)
        for name in list(directories):
            path = base_path / name
            relative = path.relative_to(root).as_posix()
            if path.is_symlink():
                state[relative] = ("symlink", os.readlink(path))
                directories.remove(name)
        for name in files:
            path = base_path / name
            relative = path.relative_to(root).as_posix()
            if path.is_symlink():
                state[relative] = ("symlink", os.readlink(path))
            elif path.is_file():
                state[relative] = ("file", path.read_bytes())
            else:
                state[relative] = ("other", "")
    return state


def stage_case_bundle(case, work, entries):
    """Stage one case, preserving the historical one-file layout when possible."""
    source_entry = next((entry for entry in entries if entry["source"]), None)
    if source_entry is None:
        raise ConfigurationError("bundle needs one entry source")
    checksum = bundle_digest(entries)
    if len(entries) == 1:
        if not isinstance(case.get("id"), str) or not IDENTIFIER.fullmatch(case["id"]):
            raise ConfigurationError("case ID must be a valid identifier")
        source = work / f"{case['id']}.e"
        if source.is_symlink():
            raise ConfigurationError("staged source must not be a symlink")
        source.write_bytes(source_entry["data"])
        return {"entries": entries, "root": work, "source": source, "single": True,
                "expected": {source.name: source_entry["data"]}, "bundle_sha256": checksum}
    bundle_root = work / "bundle"
    if bundle_root.is_symlink() or not bundle_root.resolve().is_relative_to(work.resolve()):
        raise ConfigurationError("bundle staging root escaped its work directory")
    stage_bundle(entries, bundle_root)
    source = bundle_root.joinpath(*PurePosixPath(source_entry["path"]).parts)
    return {"entries": entries, "root": bundle_root, "source": source, "single": False,
            "expected": {entry["path"]: entry["data"] for entry in entries},
            "bundle_sha256": checksum}


def staged_bundle_matches(staged):
    """Check the exact staged bundle; single-source keeps its historical scope."""
    if staged["single"]:
        source = staged["source"]
        return (not source.is_symlink() and source.is_file()
                and source.read_bytes() == staged["entries"][0]["data"])
    expected = {path: ("file", data) for path, data in staged["expected"].items()}
    return bundle_state(staged["root"]) == expected


def restore_staged_bundle(staged, work):
    """Restore the complete staged bundle before the reference backend runs."""
    if staged["single"]:
        source = staged["source"]
        if source.is_symlink():
            source.unlink()
        source.write_bytes(staged["entries"][0]["data"])
        return
    root = staged["root"]
    if root.is_symlink() or (root.exists() and not root.is_dir()):
        root.unlink()
    elif root.exists():
        shutil.rmtree(root)
    if not root.resolve().is_relative_to(work.resolve()):
        raise ConfigurationError("bundle staging root escaped its work directory")
    stage_bundle(staged["entries"], root)
    if not staged_bundle_matches(staged):
        raise OSError("staged bundle could not be restored")


def command_fingerprint(command):
    return digest(json.dumps(command, ensure_ascii=True).encode("utf-8"))


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON key")
        result[key] = value
    return result


def launcher_fingerprint(command):
    executable = shutil.which(command[0])
    if executable is None:
        return None
    try:
        return digest(Path(executable).read_bytes())
    except OSError:
        return None


def command_json(value):
    try:
        command = json.loads(value, object_pairs_hook=unique_object)
    except (ValueError, TypeError) as error:
        raise ConfigurationError("command must be a JSON argument array") from error
    if not isinstance(command, list) or not command or not command[0] or any(not isinstance(arg, str) for arg in command):
        raise ConfigurationError("command must be a nonempty JSON string array")
    return command


def values_valid(values):
    return isinstance(values, dict) and bool(values) and all(
        isinstance(key, str) and IDENTIFIER.fullmatch(key) and
        isinstance(value, str) and len(value) <= 256 and "\n" not in value and "\r" not in value
        for key, value in values.items()
    )


def unsigned_seed(value):
    return type(value) is int and 0 <= value <= 2**64 - 1


def validate_observation(case):
    """Check the optional observation kind and its summary seeds."""
    observation = case.get("observation", "deterministic")
    if observation not in OBSERVATIONS:
        raise ConfigurationError("case observation must be deterministic or generation_summary")
    seeds = case.get("summary_seeds")
    if observation == "deterministic":
        if seeds is not None:
            raise ConfigurationError("summary seeds require a generation_summary observation")
        return
    if (not isinstance(seeds, list) or not 1 <= len(seeds) <= SUMMARY_SEED_LIMIT
            or not all(unsigned_seed(seed) for seed in seeds)):
        raise ConfigurationError(
            f"generation summaries need 1..{SUMMARY_SEED_LIMIT} unsigned 64-bit summary seeds")
    if len(set(seeds)) != len(seeds) or case["seed"] in seeds:
        raise ConfigurationError("summary seeds must be distinct from each other and the case seed")


def summary_seeds(case):
    """Seeds re-run after the primary run: the case seed again, then each summary seed."""
    if case.get("observation", "deterministic") != "generation_summary":
        return []
    return [case["seed"], *case["summary_seeds"]]


def load_cases(path, root=ROOT):
    try:
        document = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)
    except (OSError, UnicodeError, ValueError) as error:
        raise ConfigurationError("manifest is not readable JSON") from error
    if not isinstance(document, dict) or type(document.get("schema_version")) is not int or document["schema_version"] != 1:
        raise ConfigurationError("unsupported manifest schema")
    cases = document.get("cases")
    if not isinstance(cases, list) or not cases:
        raise ConfigurationError("manifest needs at least one case")
    root = Path(root).resolve()
    seen = set()
    for case in cases:
        if not isinstance(case, dict):
            raise ConfigurationError("case must be an object")
        name = case.get("id")
        if not isinstance(name, str) or not IDENTIFIER.fullmatch(name) or name in seen:
            raise ConfigurationError("case IDs must be unique identifiers")
        seen.add(name)
        if not unsigned_seed(case.get("seed")):
            raise ConfigurationError("case seed must be an unsigned 64-bit integer")
        validate_observation(case)
        if not values_valid(case.get("expected")):
            raise ConfigurationError("case expected values must be nonempty string markers")
        source_rel = repository_relative_path(case.get("source"), "case source")
        if source_rel.suffix != ".e":
            raise ConfigurationError("case source must be an e file inside the repository")
        source = resolve_repository_file(root, source_rel, "case source")
        declared = case.get("dependencies", [])
        if not isinstance(declared, list):
            raise ConfigurationError("case dependencies must be a list")
        dependency_rels = []
        dependency_seen = {source_rel.as_posix()}
        for value in declared:
            relative = repository_relative_path(value, "case dependency")
            key = relative.as_posix()
            if key in dependency_seen:
                continue
            dependency_seen.add(key)
            dependency_rels.append(relative)
        dependency_rels.sort(key=lambda item: item.as_posix())
        case["source_path"] = source
        case["source_relative"] = source_rel.as_posix()
        case["dependencies"] = [relative.as_posix() for relative in dependency_rels]
        case["dependency_paths"] = [
            resolve_repository_file(root, relative, "case dependency") for relative in dependency_rels
        ]
        if not isinstance(case.get("clauses"), list) or not case["clauses"] or any(not isinstance(clause, str) or not re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", clause) for clause in case["clauses"]):
            raise ConfigurationError("case needs numeric clause references")
    return cases


def execute(command, timeout, request=None):
    """Timeout kills the adapter itself; simulator descendant cleanup is its contract."""
    try:
        completed = subprocess.run(command, input=None if request is None else json.dumps(request).encode("utf-8"),
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout, cwd=ROOT)
    except subprocess.TimeoutExpired:
        return {"status": "timeout"}, None
    except OSError:
        return {"status": "spawn_error"}, None
    metadata = {"status": "ok" if completed.returncode == 0 else "nonzero_exit", "exit_code": completed.returncode}
    if completed.returncode != 0:
        return metadata, None
    if len(completed.stdout) + len(completed.stderr) > OUTPUT_LIMIT:
        return {"status": "output_limit"}, None
    try:
        output = completed.stdout.decode("utf-8")
    except UnicodeError:
        return {"status": "invalid_output"}, None
    return metadata, output


def native_values(output, case_id):
    values = {}
    completed = False
    for line in output.splitlines():
        if line.startswith("E1647_RESULT"):
            match = RESULT.fullmatch(line)
            if not match or completed or match[1] in values:
                raise ValueError("invalid result marker")
            values[match[1]] = match[2]
        elif line.startswith("E1647_DONE"):
            if line != f"E1647_DONE {case_id}" or completed:
                raise ValueError("invalid completion marker")
            completed = True
    if not completed or not values_valid(values):
        raise ValueError("missing owned result markers")
    return values


def reference_values(output, request):
    response = json.loads(output, object_pairs_hook=unique_object)
    if not isinstance(response, dict) or type(response.get("schema_version")) is not int or response["schema_version"] != 1:
        raise ValueError("invalid adapter schema")
    for key in ("case_id", "source_sha256", "seed"):
        if type(response.get(key)) is not type(request[key]) or response[key] != request[key]:
            raise ValueError("adapter input identity mismatch")
    if response.get("status") == "failed":
        raise AdapterFailure("adapter reported a failed case")
    if response.get("status") != "passed" or not values_valid(response.get("values")):
        raise ValueError("adapter did not report a successful case")
    tool = response.get("tool")
    if not isinstance(tool, dict) or any(not isinstance(tool.get(key), str) or not tool[key].strip() or len(tool[key]) > 256 for key in ("name", "version", "profile")):
        raise ValueError("adapter must identify its tool and version")
    return response["values"], {key: tool[key] for key in ("name", "version", "profile")}


def native_attempt(case, native_command, staged, seed, timeout):
    arguments = [arg.replace("{source}", str(staged["source"])).replace("{seed}", str(seed)) for arg in native_command]
    native, output = execute(arguments, timeout)
    if not staged_bundle_matches(staged):
        native["status"] = "source_changed"
    if native["status"] == "ok":
        try:
            native["values"] = native_values(output, case["id"])
            if native["values"] != case["expected"]:
                native["status"] = "value_mismatch"
        except ValueError:
            native["status"] = "invalid_markers"
    return native


def reference_attempt(case, reference_command, staged, work, checksum, seed, timeout):
    restore_staged_bundle(staged, work)
    request = {"schema_version": 1, "case_id": case["id"], "source": str(staged["source"]),
               "source_sha256": checksum, "seed": seed, "work_dir": str(work)}
    reference, output = execute(reference_command, timeout, request)
    if not staged_bundle_matches(staged):
        reference["status"] = "source_changed"
    if reference["status"] == "ok":
        try:
            reference["values"], reference["tool"] = reference_values(output, request)
            if reference["values"] != case["expected"]:
                reference["status"] = "value_mismatch"
        except AdapterFailure:
            reference["status"] = "adapter_failed"
        except (ValueError, TypeError):
            reference["status"] = "invalid_envelope"
    return reference


def summary_record(seed, attempt):
    record = {"seed": seed, "status": attempt["status"]}
    # Matching values equal the case's expected values; keep only mismatches.
    if "values" in attempt and attempt["status"] != "ok":
        record["values"] = attempt["values"]
    return record


def apply_summary_runs(primary, runs):
    """A generation summary passes only if every repeat matched the oracle."""
    if primary["status"] == "ok" and any(run["status"] != "ok" for run in runs):
        primary["status"] = "summary_unstable"


def run_case(case, native_command, reference_command, timeout, work_root=None):
    entries = case_bundle(case)
    source_entry = next(entry for entry in entries if entry["source"])
    source_bytes = source_entry["data"]
    checksum = digest(source_bytes)
    bundle_checksum = bundle_digest(entries)
    repeats = summary_seeds(case)
    result = {"id": case["id"], "source": case["source"], "source_sha256": checksum,
              "bundle_sha256": bundle_checksum, "bundle_files": bundle_file_records(entries),
              "seed": case["seed"], "observation": case.get("observation", "deterministic"),
              "clauses": case["clauses"], "expected": case["expected"],
              "comparison": "not_run"}
    # Both backends receive the same staged bundle. The complete bundle is
    # checked after each process; it is restored before every later process.
    work_root = ROOT / "local/qualification-work" if work_root is None else Path(work_root)
    work_root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="case-", dir=work_root, ignore_cleanup_errors=True) as directory:
        work = Path(directory).resolve()
        if not work.is_relative_to(work_root.resolve()):
            raise ConfigurationError("staging directory escaped its work root")
        staged = stage_case_bundle(case, work, entries)
        native = native_attempt(case, native_command, staged, case["seed"], timeout)
        result["native"] = native
        if repeats:
            runs = []
            for seed in repeats:
                restore_staged_bundle(staged, work)
                runs.append(summary_record(seed, native_attempt(case, native_command, staged, seed, timeout)))
            result["summary_runs"] = {"native": runs}
            apply_summary_runs(native, runs)
        if reference_command is None:
            result["reference"] = {"status": "not_requested"}
            if repeats:
                result["summary_runs"]["reference"] = "not_requested"
            return result
        reference = reference_attempt(case, reference_command, staged, work, checksum, case["seed"], timeout)
        result["reference"] = reference
        if repeats:
            runs = []
            for seed in repeats:
                attempt = reference_attempt(case, reference_command, staged, work, checksum, seed, timeout)
                # Every summary run must come from the tool that produced the primary run.
                if attempt["status"] == "ok" and attempt.get("tool") != reference.get("tool"):
                    attempt["status"] = "tool_changed"
                runs.append(summary_record(seed, attempt))
            result["summary_runs"]["reference"] = runs
            apply_summary_runs(reference, runs)
        if native["status"] == "ok" and reference["status"] == "ok":
            result["comparison"] = "matched"
        else:
            result["comparison"] = "failed"
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path, default=ROOT / "qualification/cases.json")
    parser.add_argument("--report", type=Path, default=ROOT / "local/qualification-report.json")
    parser.add_argument("--native", type=Path, default=ROOT / ("target/debug/e1647.exe" if sys.platform == "win32" else "target/debug/e1647"))
    parser.add_argument("--native-command", help='JSON argv array with {source} and {seed} placeholders; overrides --native')
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--native-only", action="store_true")
    mode.add_argument("--reference-command", help="JSON argv array for an explicitly authorized local adapter")
    parser.add_argument("--timeout", type=float, default=60)
    args = parser.parse_args(argv)
    try:
        if not math.isfinite(args.timeout) or args.timeout <= 0:
            raise ConfigurationError("timeout must be finite and positive")
        cases = load_cases(args.manifest)
        native = command_json(args.native_command) if args.native_command else [str(args.native.resolve()), "run", "{source}", "--seed", "{seed}"]
        if not all(any(placeholder in arg for arg in native) for placeholder in ("{source}", "{seed}")):
            raise ConfigurationError("native command must pass source and seed")
        reference = None if args.native_only else command_json(args.reference_command)
        results = [run_case(case, native, reference, args.timeout) for case in cases]
        report = {"schema_version": 1, "scope": "native_expected_values_only" if reference is None else "configured_adapter_comparison_only",
                  "native_command_sha256": command_fingerprint(native),
                  "native_launcher_sha256": launcher_fingerprint(native),
                  "reference_command_sha256": None if reference is None else command_fingerprint(reference),
                  "reference_launcher_sha256": None if reference is None else launcher_fingerprint(reference),
                  "reference_identity": "not_requested" if reference is None else "adapter_reported",
                  "reference_launcher_identity": "not_requested" if reference is None else "runner_hashed",
                  "cases": results}
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        failed = any(case["native"]["status"] != "ok" or (reference is not None and case["comparison"] != "matched") for case in results)
        print(f"{len(results)} case(s): {'failed' if failed else 'passed'}; scope={report['scope']}")
        return 1 if failed else 0
    except ConfigurationError as error:
        print(f"qualification configuration failed: {error}", file=sys.stderr)
        return 2
    except OSError as error:
        # Never echo subprocess output, argv, paths or malformed input text.
        print(f"qualification file access failed: {type(error).__name__}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
