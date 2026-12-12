#!/usr/bin/env python3
"""Compare the native CLI with observations from recorded Specman runs."""

import argparse
import json
from pathlib import Path
import sys
import tempfile

from qualify import ROOT, digest, execute, unique_object

MANIFEST = ROOT / "qualification" / "recorded.json"


def check_case(case, command, directory, root=ROOT):
    """Use a staged copy whose bytes match the source recorded with the run."""
    source = root / case["source"]
    data = source.read_bytes()
    if digest(data) != case["source_sha256"]:
        return "recorded source hash mismatch"

    staged = directory / source.name
    staged.write_bytes(data)
    metadata, output = execute(
        [*command, "run", "--seed", str(case["seed"]), str(staged)], timeout=60
    )
    if not staged.is_file() or staged.read_bytes() != data:
        return "native process changed the staged source"
    if metadata["status"] != "ok":
        return metadata["status"]

    # The verification log transcribes the program's observations without
    # trailing horizontal whitespace. Specman-only banners and sampled random
    # objects are outside this comparison.
    observed = [line.rstrip(" \t") for line in output.splitlines()]
    expected = case["lines"]
    if case["match"] == "joined_suffix":
        # This example puts no separator between its final two out() calls.
        observed = observed[-1:]
        expected = ["".join(expected)] if expected else []
    elif case["match"] != "exact":
        return "unknown recorded comparison mode"
    if not expected or observed != expected:
        return "recorded observation mismatch"
    return None


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    binary = "e1647.exe" if sys.platform == "win32" else "e1647"
    parser.add_argument("--native", type=Path, default=ROOT / "target" / "debug" / binary)
    args = parser.parse_args(argv)
    try:
        manifest = json.loads(
            MANIFEST.read_text(encoding="utf-8"), object_pairs_hook=unique_object
        )
        cases = manifest["cases"]
        if manifest["schema_version"] != 1 or not cases:
            raise ValueError("invalid recorded manifest")
        failures = 0
        with tempfile.TemporaryDirectory(prefix="e1647-recorded-") as directory:
            for case in cases:
                failure = check_case(case, [str(args.native.resolve())], Path(directory))
                print(f"{case['id']}: {failure or 'matched recorded observations'}")
                failures += failure is not None
        return 1 if failures else 0
    except (OSError, KeyError, TypeError, ValueError) as error:
        print(f"recorded comparison could not run: {type(error).__name__}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
