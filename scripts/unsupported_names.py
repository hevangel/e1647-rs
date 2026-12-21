#!/usr/bin/env python3
"""Regenerate spec/UNSUPPORTED_NAMES.md from the E0405/E0419 source surface.

Static inventory only: the E0419 registries are finite, while E0405 sites
are open fallbacks whose names cannot be enumerated from source.  The
script records the last source-changing commit as the basis and refuses
to run when the scanned files differ from that basis.
"""

from __future__ import annotations

import argparse
import difflib
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "spec" / "UNSUPPORTED_NAMES.md"
SOURCES = ("src/interp.rs", "src/builtins.rs", "src/tables.rs")

# Fixed-name E0419 entries in UNIMPLEMENTED_2019 that belong to a more
# specific task than the clause 32.1 reflection model.
TABLE_TASKS = {
    "rerun": "LANG-14",
    "do_bind_unit": "LANG-14",
    "connect": "LANG-14",
    "remap_hdl_path": "LANG-14",
    "set_per_inst_for_struct": "LANG-16",
    "set_unicov_hier": "LANG-16",
    "set_cross_instance_collection": "LANG-16",
    "get_top_size_items": "LANG-16",
    "swap": "LANG-17",
    "get_attached_annotation": "LANG-17",
    "get_attached_annotations_list": "LANG-17",
    "get_definition_element": "LANG-17",
    "is_applicable": "LANG-17",
}

ITERATOR_32_2 = {
    "instance_path_item",
    "unit_instance_iterator",
    "unit_and_port_instance_iterator",
    "port_instance_iterator",
}

# (path, code, occurrence index in that file) -> (function, surface, owner)
# The occurrence indexes make the curated classification explicit: an
# added or removed emission site fails generation until it is classified.
SITES = {
    ("src/interp.rs", "E0405", 0): (
        "call_builtin",
        "A recognized builtin with neither an implementation nor a table entry",
        "Non-goal/defensive: every current BUILTIN_ROUTINES name is implemented, "
        "handled before call_builtin, or in UNIMPLEMENTED_2019. Reaching this is "
        "a dispatch defect, not a standard-name backlog item.",
    ),
    ("src/interp.rs", "E0405", 1): (
        "call_annotation_type_method",
        "Any method on @T other than get_all_annotations and the four recognized stubs",
        "Non-goal for arbitrary unknown names; LANG-17 owns the four recognized "
        "clause 35.4 stubs.",
    ),
    ("src/interp.rs", "E0405", 2): (
        "call_covers_method",
        "Any covers.* method outside the implemented sampling/grade subset",
        "LANG-16 for the remaining standard coverage surface (with COV-07); "
        "non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 3): (
        "call_files_method",
        "Any files.* method other than the E0419-dispatched names",
        "LANG-11 for the remaining Part 2 library (flush_log_file is "
        "implemented); "
        "non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 4): (
        "call_instance_iterator_method",
        "Any instance_iterator method outside the implemented 32.2 subset",
        "STD-05 for the remaining standard iterator surface; non-goal for "
        "arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 5): (
        "call_instance_path_item_method",
        "Any instance_path_item method outside the implemented accessors",
        "STD-05; non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 6): (
        "call_sync_method",
        "Any unknown method on semaphore, rdv_semaphore or locker",
        "Non-goal: the implemented clause 33 surface is a deliberate scope "
        "boundary (semaphores are not deferred work).",
    ),
    ("src/interp.rs", "E0405", 7): (
        "call_table_manager_method",
        "Any table_manager method outside the implemented 32.3 subset",
        "LANG-11; the two Excel readers are STD-02; non-goal for arbitrary "
        "unknown names.",
    ),
    ("src/interp.rs", "E0405", 8): (
        "call_table_value_method",
        "Any table method outside the implemented 32.3 subset",
        "LANG-11; non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 9): (
        "call_table_row_value_method",
        "Any table_row method outside the implemented 32.3 subset",
        "LANG-11; non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0405", 10): (
        "call_hdl",
        "An hdl_* name with no implementation",
        "Non-goal/defensive: BUILTIN_ROUTINES admits only the five implemented "
        "hdl_* names, so an arbitrary suffix does not reach this arm.",
    ),
    ("src/interp.rs", "E0405", 11): (
        "eval_inner",
        "Any list pseudo-method outside the implemented clause 27 subset",
        "LANG-11 for remaining standard list names; non-goal for arbitrary "
        "unknown names. EX-06 verified the expression-taking forms and "
        "implicit index bindings present in the current subset.",
    ),
    ("src/interp.rs", "E0405", 12): (
        "eval_inner",
        "Any set pseudo-method outside the implemented clause 28.5 subset",
        "LANG-11; non-goal for arbitrary unknown names.",
    ),
    ("src/interp.rs", "E0419", 0): (
        "call_annotation_type_method",
        "get_attached_annotation / get_attached_annotations_list",
        "LANG-17",
    ),
    ("src/interp.rs", "E0419", 1): (
        "call_annotation_type_method",
        "get_definition_element",
        "LANG-17",
    ),
    ("src/interp.rs", "E0419", 2): (
        "call_annotation_type_method",
        "is_applicable",
        "LANG-17",
    ),
    ("src/interp.rs", "E0419", 3): (
        "unimplemented_2019",
        "Every name in UNIMPLEMENTED_2019 with compatible arity",
        "Mapped per entry in the table below",
    ),
    ("src/interp.rs", "E0419", 4): (
        "set_runtime_config",
        "Any set_config/set_config_max category other than cover",
        "COV-07; LANG-16 owns the four named coverage-configuration routines",
    ),
    ("src/interp.rs", "E0419", 5): (
        "set_runtime_config",
        "Any unsupported cover option keyword",
        "COV-07; LANG-16 owns the four named coverage-configuration routines",
    ),
    ("src/interp.rs", "E0419", 6): (
        "call_set_check",
        "The ERROR_AUTOMATIC check effect",
        "LANG-15",
    ),
    ("src/interp.rs", "E0419", 7): (
        "call_instance_iterator_method",
        "skip_field / skip_instance / with_ports",
        "STD-05",
    ),
    ("src/interp.rs", "E0419", 8): (
        "call_table_manager_method",
        "read_table_from_excel / read_all_tables_from_excel",
        "STD-02",
    ),
    ("src/interp.rs", "E0419", 9): (
        "eval_inner",
        "Construction of every RECOGNIZED_REFLECTION_TYPES name",
        "STD-04, except the four 32.2 iterator types in STD-05",
    ),
    ("src/tables.rs", "E0419", 0): (
        "expand_from_data",
        "The table-operator form excel_to_table(...)",
        "STD-02",
    ),
}

DIRECT_NAMES = [
    ("get_attached_annotation", "35.4", "src/interp.rs", "E0419", 0, "LANG-17"),
    ("get_attached_annotations_list", "35.4", "src/interp.rs", "E0419", 0, "LANG-17"),
    ("get_definition_element", "35.4", "src/interp.rs", "E0419", 1, "LANG-17"),
    ("is_applicable", "35.4", "src/interp.rs", "E0419", 2, "LANG-17"),
    ("ERROR_AUTOMATIC", "16.3.6", "src/interp.rs", "E0419", 6, "LANG-15"),
    ("skip_field", "32.2", "src/interp.rs", "E0419", 7, "STD-05"),
    ("skip_instance", "32.2", "src/interp.rs", "E0419", 7, "STD-05"),
    ("with_ports", "32.2", "src/interp.rs", "E0419", 7, "STD-05"),
    ("read_table_from_excel", "32.3", "src/interp.rs", "E0419", 8, "STD-02"),
    ("read_all_tables_from_excel", "32.3", "src/interp.rs", "E0419", 8, "STD-02"),
    ("excel_to_table", "26.3", "src/tables.rs", "E0419", 0, "STD-02"),
]


def git(*args: str) -> str:
    return subprocess.check_output(["git", "-C", str(ROOT), *args], text=True).strip()


def source_basis() -> str:
    return git("log", "-1", "--format=%H", "--", *SOURCES)


def line_number(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def function_at(text: str, line: int) -> str:
    prefix = "\n".join(text.splitlines()[: line - 1])
    matches = list(re.finditer(r"(?m)^\s*fn\s+([A-Za-z0-9_]+)", prefix))
    return matches[-1].group(1) if matches else "<file scope>"


def emission_sites(path: str, text: str) -> dict[tuple[str, str, int], int]:
    found: dict[tuple[str, str, int], int] = {}
    counts = {"E0405": 0, "E0419": 0}
    for match in re.finditer(r'"(E0405|E0419)"', text):
        code = match.group(1)
        line = line_number(text, match.start())
        key = (path, code, counts[code])
        counts[code] += 1
        found[key] = line
    return found


def parse_unimplemented(text: str) -> list[dict[str, object]]:
    start = text.index("const UNIMPLEMENTED_2019")
    end = text.index("\n];", start)
    block = text[start:end]
    entries = []
    pattern = re.compile(
        r'\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*'
        r'\(\s*([^,()]+?)\s*,\s*([^,()]+?)\s*\)\s*,?\s*\)'
    )
    for match in pattern.finditer(block):
        name, clause, minimum, maximum = match.groups()
        if name in TABLE_TASKS:
            task = TABLE_TASKS[name]
        elif clause.startswith("32.1"):
            task = "STD-04"
        else:
            raise SystemExit(f"no task mapping for UNIMPLEMENTED_2019 entry {name!r}")
        entries.append(
            {
                "name": name,
                "clause": clause,
                "arity": format_arity(minimum.strip(), maximum.strip()),
                "line": line_number(text, start + match.start()),
                "task": task,
            }
        )
    if not entries:
        raise SystemExit("UNIMPLEMENTED_2019 parse produced no entries")
    return entries


def parse_reflection_types(text: str) -> list[dict[str, object]]:
    start = text.index("pub const RECOGNIZED_REFLECTION_TYPES")
    end = text.index("\n];", start)
    block = text[start:end]
    entries = []
    for match in re.finditer(r'\("([^"]+)"\s*,\s*"([^"]+)"\)', block):
        name, clause = match.groups()
        entries.append(
            {
                "name": name,
                "clause": clause,
                "line": line_number(text, start + match.start()),
                "task": "STD-05" if name in ITERATOR_32_2 else "STD-04",
            }
        )
    if len(entries) != 43:
        raise SystemExit(f"expected 43 reflection type names, found {len(entries)}")
    return entries


def format_arity(minimum: str, maximum: str) -> str:
    if maximum == "MAX_STUB_ARGS":
        return f"{minimum}..*"
    if minimum == maximum:
        return minimum
    return f"{minimum}..{maximum}"


def source_link(path: str, line: int) -> str:
    return f"`{path}:{line}`"


def render(basis: str, blobs: dict[str, str], sites: dict[tuple[str, str, int], int],
           table: list[dict[str, object]], reflection: list[dict[str, object]]) -> str:
    e0405 = [key for key in sites if key[1] == "E0405"]
    e0419 = [key for key in sites if key[1] == "E0419"]
    if len(e0405) != 13 or len(e0419) != 11:
        raise SystemExit(f"unexpected emission-site counts: E0405={len(e0405)}, E0419={len(e0419)}")
    if len(table) != 74:
        raise SystemExit(f"expected 74 UNIMPLEMENTED_2019 entries, found {len(table)}")

    out: list[str] = []
    add = out.append
    add("# Unsupported predefined-name inventory (E0405/E0419)")
    add("")
    add("This is the reproducible static inventory required by DOC-01. It lists")
    add("the finite E0419 registries and every source emission site of E0405")
    add("and E0419, grouped by source, and maps each entry to its owning task")
    add("in [REMAINING_WORK.md](REMAINING_WORK.md) or to an explicit non-goal.")
    add("STD-* mappings are candidate backlog items, not committed work;")
    add("\"non-goal/defensive\" marks a closed boundary that needs a new product")
    add("decision before it becomes an implementation task. This is a")
    add("completion checklist for LANG-11; EX-06's current expression-taking")
    add("forms and index bindings are verified by the list-query fixtures.")
    add("conformance or runtime-exhaustive coverage.")
    add("")
    add("## Source and commit basis")
    add("")
    add(f"- Last commit that changed any scanned source file: `{basis}`.")
    add("  Documentation-only commits after this basis do not change the")
    add("  inventory; a source change requires a deliberate regeneration.")
    add("- The generator verifies that the working tree copies of the scanned")
    add("  files still match that basis; otherwise it stops and asks for an")
    add("  updated inventory rather than silently mixing revisions.")
    for path in SOURCES:
        add(f"- `{path}` blob at this basis: `{blobs[path]}`.")
    add("- Regenerate exactly with: `python3 scripts/unsupported_names.py --write`.")
    add("- Verify the checked-in file with: `python3 scripts/unsupported_names.py --check`.")
    add("  Use `--basis <commit>` only when intentionally re-basing the inventory;")
    add("  the output then records that commit and the scan must match it.")
    add("")
    add("## What the scan proves — and what it does not")
    add("")
    add("The scan reads string literals and the two registries in the current")
    add("source files. It proves:")
    add("")
    add(f"- `UNIMPLEMENTED_2019` contains {len(table)} names (74 expected at this")
    add("  basis), each with its clause and, where the plan states a signature,")
    add("  an arity check. `n..*` means no upper arity is claimed.")
    task_counts = Counter(entry["task"] for entry in table)
    add(
        "  They map to "
        + ", ".join(f"{task} ({task_counts[task]})" for task in sorted(task_counts))
        + "."
    )
    add(f"- `RECOGNIZED_REFLECTION_TYPES` contains {len(reflection)} construction")
    add("  stubs: 39 clause 32.1 names mapped to STD-04 and four clause 32.2")
    add("  iterator names mapped to STD-05.")
    add(f"- There are {len(e0405)} E0405 emission sites and {len(e0419)} E0419")
    add("  emission sites. One E0419 site is the table dispatcher; two are open")
    add("  configuration-category/option sites; the rest are named below.")
    add("")
    add("It does **not** prove runtime exhaustiveness. E0405 sites are open")
    add("fallbacks: source does not contain a finite list of every name that can")
    add("reach them. A user method of the same name wins, a wrong arity can")
    add("report E0402 before E0419, and other unsupported forms use other")
    add("diagnostics or E0401. Some E0405 arms are defensive for the current")
    add("closed builtin set. The inventory therefore lists **sites** for E0405")
    add("and only expands names where the source has a finite registry or arm.")
    add("Do not treat the absence of a name here as proof of support, and do not")
    add("treat every open fallback as reachable with an arbitrary name.")
    add("")
    add("## Emission sites by source")
    add("")
    for path in SOURCES:
        rows = [(key, line) for key, line in sites.items() if key[0] == path]
        if not rows:
            continue
        add(f"### `{path}`")
        add("")
        add("| Line | Code | Function | Surface | Owner / classification |")
        add("| --- | --- | --- | --- | --- |")
        for (site_path, code, index), line in sorted(rows, key=lambda item: item[1]):
            expected_fn, surface, owner = SITES[(site_path, code, index)]
            add(f"| {line} | {code} | `{expected_fn}` | {surface} | {owner} |")
        add("")
    add("## Fixed non-table E0419 names")
    add("")
    add("These names have direct E0419 arms outside the table. The four")
    add("clause 35.4 names also occur in `UNIMPLEMENTED_2019`, which handles")
    add("the ordinary call form; the direct arms cover the annotation-type")
    add("member spelling.")
    add("")
    add("| Name | Clause | Site | Task |")
    add("| --- | --- | --- | --- |")
    for name, clause, path, code, index, task in DIRECT_NAMES:
        line = sites[(path, code, index)]
        add(f"| `{name}` | {clause} | {source_link(path, line)} | {task} |")
    add("")
    add("## `UNIMPLEMENTED_2019` entries")
    add("")
    add("Source: `src/interp.rs`, the `UNIMPLEMENTED_2019` table. A compatible")
    add("arity reaches E0419; an incompatible arity reaches E0402. A user")
    add("method of the same name takes precedence.")
    add("")
    add("| Name | Clause | Arity | Site | Task |")
    add("| --- | --- | --- | --- | --- |")
    for entry in table:
        add(
            f"| `{entry['name']}` | {entry['clause']} | {entry['arity']} | "
            f"{source_link('src/interp.rs', entry['line'])} | {entry['task']} |"
        )
    add("")
    add("## Recognized reflection-type construction stubs")
    add("")
    add("Source: `src/builtins.rs`, `RECOGNIZED_REFLECTION_TYPES`; construction")
    add("dispatches through `src/interp.rs` and reports E0419. The four 32.2")
    add("iterator names belong to STD-05; the remaining 32.1 names belong to")
    add("the STD-04 reflection model.")
    add("")
    add("| Name | Clause | Site | Task |")
    add("| --- | --- | --- | --- |")
    for entry in reflection:
        add(
            f"| `{entry['name']}` | {entry['clause']} | "
            f"{source_link('src/builtins.rs', entry['line'])} | {entry['task']} |"
        )
    add("")
    add("## Related stubs outside this scan")
    add("")
    add("These are deliberately not counted as E0405/E0419 entries, but they")
    add("belong to the same completion work:")
    add("`covers.get_ucd_path()` returns an empty string (COV-11);")
    add("`table_row.get_excel_file_name()`/`get_excel_sheet_name()` return empty")
    add("strings (STD-02). This inventory does not claim to enumerate every")
    add("other diagnostic or approximation in the repository.")
    add("")
    return "\n".join(out)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--basis", help="commit the scanned source must match")
    parser.add_argument("--write", action="store_true", help=f"write {OUT.relative_to(ROOT)}")
    parser.add_argument("--check", action="store_true", help="fail if the checked-in file differs")
    args = parser.parse_args()
    if args.write and args.check:
        parser.error("--write and --check are mutually exclusive")

    basis = args.basis or source_basis()
    result = subprocess.run(
        ["git", "-C", str(ROOT), "diff", "--quiet", basis, "--", *SOURCES]
    )
    if result.returncode != 0:
        print(
            f"scanned source differs from basis {basis}; commit the source "
            "change (or use --basis with a matching commit) before regenerating",
            file=sys.stderr,
        )
        return 1

    texts = {path: (ROOT / path).read_text() for path in SOURCES}
    blobs = {path: git("rev-parse", f"{basis}:{path}") for path in SOURCES}
    sites: dict[tuple[str, str, int], int] = {}
    for path in SOURCES:
        sites.update(emission_sites(path, texts[path]))

    unknown = set(sites) - set(SITES)
    if unknown:
        for key in sorted(unknown):
            print(f"unclassified emission site: {key} line {sites[key]}", file=sys.stderr)
        return 1
    missing = set(SITES) - set(sites)
    if missing:
        for key in sorted(missing):
            print(f"classified emission site no longer present: {key}", file=sys.stderr)
        return 1

    for key, line in sites.items():
        path, code, index = key
        expected_fn = SITES[key][0]
        actual_fn = function_at(texts[path], line)
        if actual_fn != expected_fn:
            print(
                f"{path}:{line}: {code} site moved: expected {expected_fn}, "
                f"found {actual_fn}",
                file=sys.stderr,
            )
            return 1

    table = parse_unimplemented(texts["src/interp.rs"])
    reflection = parse_reflection_types(texts["src/builtins.rs"])
    rendered = render(basis, blobs, sites, table, reflection)

    if args.check:
        current = OUT.read_text() if OUT.exists() else ""
        if current != rendered:
            diff = difflib.unified_diff(
                current.splitlines(), rendered.splitlines(),
                fromfile=str(OUT.relative_to(ROOT)), tofile="generated", lineterm="",
            )
            print("\n".join(diff), file=sys.stderr)
            return 1
        print(f"{OUT.relative_to(ROOT)} is up to date")
        return 0
    if args.write:
        OUT.write_text(rendered)
        print(f"wrote {OUT.relative_to(ROOT)}")
        return 0
    sys.stdout.write(rendered)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())