"""Protocol tests use an owned fixture process, never a reference simulator."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("qualification_runner", ROOT / "scripts/qualify.py")
runner = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(runner)

FIXTURE_PROCESS = r"""
import hashlib, json, pathlib, sys, time
backend, mode = sys.argv[1:3]
if mode == "timeout": time.sleep(2)


def bundle_root(source):
    for parent in (source.parent, *source.parents):
        if parent.name == "bundle":
            return parent
    return source.parent


def tree_digest(root):
    digest = hashlib.sha256()
    digest.update(b"e1647-qualification-bundle-v1\0")
    entries = []
    for path in sorted(root.rglob("*")):
        if path.is_file() and not path.is_symlink():
            entries.append((path.relative_to(root).as_posix(), path.read_bytes()))
    for name, data in entries:
        encoded = name.encode("utf-8")
        digest.update(len(encoded).to_bytes(8, "big"))
        digest.update(encoded)
        digest.update(len(data).to_bytes(8, "big"))
        digest.update(data)
    return digest.hexdigest()


def nested_ok(source):
    return ((source.parent / "lib/a.e").read_text(encoding="utf-8") == "A\n"
            and (source.parent / "lib/b.e").read_text(encoding="utf-8") == "B\n")


def sibling_ok(source):
    return ((source.parent / "a.e").read_text(encoding="utf-8") == "A\n"
            and (source.parent / "b.e").read_text(encoding="utf-8") == "B\n")


if backend == "native":
    source = pathlib.Path(sys.argv[3])
    if mode == "mutate": source.write_text("changed source", encoding="utf-8")
    if mode == "delete": source.unlink()
    if mode == "mutate_dependency": (source.parent / "lib/a.e").write_text("mutated\n", encoding="utf-8")
    if mode == "delete_dependency": (source.parent / "lib/a.e").unlink()
    if mode == "large": print("x" * 1100000)
    if mode == "bundle_digest":
        value = tree_digest(bundle_root(source))
    elif mode == "check_nested":
        value = "7" if nested_ok(source) else "0"
    elif mode == "check_siblings":
        value = "7" if sibling_ok(source) else "0"
    elif mode == "seed_dependent":
        value = "7" if sys.argv[4] == "1" else "8"
    else:
        value = "8" if mode == "wrong" else "7"
    print("PRIVATE_BACKEND_TEXT", file=sys.stderr)
    print("E1647_RESULT answer=" + value)
    if mode == "duplicate": print("E1647_RESULT answer=7")
    if mode != "missing_done": print("E1647_DONE sample")
else:
    request = json.load(sys.stdin)
    if mode == "malformed": print("PRIVATE_BACKEND_TEXT"); raise SystemExit(0)
    response = {key: request[key] for key in ("schema_version", "case_id", "source_sha256", "seed")}
    if mode == "bundle_digest":
        values = {"answer": tree_digest(pathlib.Path(request["work_dir"]) / "bundle")}
    elif mode == "check_nested":
        values = {"answer": "7" if nested_ok(pathlib.Path(request["source"])) else "0"}
    elif mode == "check_siblings":
        values = {"answer": "7" if sibling_ok(pathlib.Path(request["source"])) else "0"}
    elif mode == "seed_dependent":
        values = {"answer": "7" if request["seed"] == 1 else "8"}
    else:
        values = {"answer": "8" if mode == "wrong" else "7"}
    response.update(status="passed", values=values,
                    tool={"name": "Owned protocol fixture", "version": "test-only", "profile": "protocol-only"})
    if hashlib.sha256(pathlib.Path(request["source"]).read_bytes()).hexdigest() != request["source_sha256"]:
        response["status"] = "failed"
    if mode == "mutate_dependency":
        (pathlib.Path(request["source"]).parent / "lib/a.e").write_text("mutated\n", encoding="utf-8")
    if mode == "delete_dependency":
        (pathlib.Path(request["source"]).parent / "lib/a.e").unlink()
    if mode == "tool_drift" and request["seed"] != 1: response["tool"]["version"] = "other"
    if mode == "wrong_hash": response["source_sha256"] = "0" * 64
    if mode == "wrong_seed": response["seed"] += 1
    if mode == "wrong_case": response["case_id"] = "different"
    if mode == "failed_status": response["status"] = "failed"
    if mode == "missing_profile": del response["tool"]["profile"]
    if mode == "extra": response["values"]["unexpected"] = "1"
    print("PRIVATE_BACKEND_TEXT", file=sys.stderr)
    print(json.dumps(response))
if mode == "nonzero": raise SystemExit(3)
"""


class QualificationRunnerTests(unittest.TestCase):
    def setUp(self):
        work = ROOT / "local/qualification-tests"
        work.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(dir=work)
        self.root = Path(self.temporary.name).resolve()
        self.assertTrue(self.root.is_relative_to(work.resolve()))
        self.fixture = self.root / "fixture.py"
        self.fixture.write_text(FIXTURE_PROCESS, encoding="utf-8")
        self.source = self.root / "owned.e"
        self.source.write_text("independently owned protocol-test input\n", encoding="utf-8")
        self.case = {"id": "sample", "source": self.source.relative_to(ROOT).as_posix(),
                     "source_path": self.source, "seed": 1, "clauses": ["11.1"], "expected": {"answer": "7"}}

    def tearDown(self):
        self.assertTrue(self.root.is_relative_to((ROOT / "local/qualification-tests").resolve()))
        self.temporary.cleanup()

    def native(self, mode="good"):
        return [sys.executable, str(self.fixture), "native", mode, "{source}", "{seed}"]

    def reference(self, mode="good"):
        return [sys.executable, str(self.fixture), "reference", mode]

    def run_case(self, native="good", reference="good", timeout=5):
        return runner.run_case(self.case, self.native(native), None if reference is None else self.reference(reference),
                               timeout, self.root / "staging")

    def write_bundle(self, files):
        for relative, content in files.items():
            path = self.root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))

    def load_case(self, source, dependencies, expected=None, case_id="sample"):
        case = {
            "id": case_id,
            "source": (self.root / source).relative_to(ROOT).as_posix(),
            "dependencies": [(self.root / item).relative_to(ROOT).as_posix() for item in dependencies],
            "seed": 1,
            "clauses": ["11.1"],
            "expected": {"answer": "7"} if expected is None else expected,
        }
        manifest = self.root / "bundle-manifest.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        return runner.load_cases(manifest)[0]

    def run_loaded(self, case, native="good", reference="good", timeout=5, name="loaded-staging"):
        return runner.run_case(case, self.native(native), None if reference is None else self.reference(reference),
                               timeout, self.root / name)

    def test_successful_adapter_comparison_is_scoped_to_case_values(self):
        result = self.run_case()
        self.assertEqual(result["comparison"], "matched")
        self.assertEqual(result["reference"]["tool"]["version"], "test-only")
        self.assertNotIn("PRIVATE_BACKEND_TEXT", json.dumps(result))

    def test_native_only_explicitly_records_reference_not_run(self):
        result = self.run_case(reference=None)
        self.assertEqual(result["native"]["status"], "ok")
        self.assertEqual(result["comparison"], "not_run")
        self.assertEqual(result["reference"]["status"], "not_requested")

    def test_equal_wrong_backends_do_not_defeat_the_owned_oracle(self):
        result = self.run_case(native="wrong", reference="wrong")
        self.assertEqual(result["native"]["status"], "value_mismatch")
        self.assertEqual(result["reference"]["status"], "value_mismatch")
        self.assertEqual(result["comparison"], "failed")

    def test_reference_input_and_success_identity_must_match(self):
        for mode in ("wrong_hash", "wrong_case", "wrong_seed", "missing_profile", "malformed"):
            with self.subTest(mode=mode):
                result = self.run_case(reference=mode)
                self.assertEqual(result["reference"]["status"], "invalid_envelope")
                self.assertEqual(result["comparison"], "failed")
                self.assertNotIn("PRIVATE_BACKEND_TEXT", json.dumps(result))

    def test_adapter_reported_failure_is_not_a_malformed_success(self):
        result = self.run_case(reference="failed_status")
        self.assertEqual(result["reference"]["status"], "adapter_failed")
        self.assertEqual(result["comparison"], "failed")

    def test_extra_reference_values_fail_the_exact_oracle(self):
        result = self.run_case(reference="extra")
        self.assertEqual(result["reference"]["status"], "value_mismatch")

    def test_nonzero_exit_wins_even_when_output_looks_successful(self):
        for backend in ("native", "reference"):
            with self.subTest(backend=backend):
                result = self.run_case(**{backend: "nonzero"})
                self.assertEqual(result[backend]["status"], "nonzero_exit")
                self.assertEqual(result["comparison"], "failed")

    def test_duplicate_or_incomplete_markers_cannot_pass(self):
        for mode in ("duplicate", "missing_done"):
            with self.subTest(mode=mode):
                result = self.run_case(native=mode)
                self.assertEqual(result["native"]["status"], "invalid_markers")

    def test_timeout_is_not_a_skipped_or_successful_reference(self):
        result = self.run_case(reference="timeout", timeout=0.2)
        self.assertEqual(result["reference"]["status"], "timeout")
        self.assertEqual(result["comparison"], "failed")

    def test_source_mutation_or_deletion_fails_and_restores_reference_input(self):
        for mode in ("mutate", "delete"):
            with self.subTest(mode=mode):
                result = self.run_case(native=mode)
                self.assertEqual(result["native"]["status"], "source_changed")
                self.assertEqual(result["reference"]["status"], "ok")
                self.assertEqual(result["comparison"], "failed")

    def test_excess_output_is_rejected_without_a_dump(self):
        result = self.run_case(native="large")
        self.assertEqual(result["native"]["status"], "output_limit")
        self.assertLess(len(json.dumps(result)), 2000)

    def test_manifest_rejects_duplicate_ids_and_escaping_sources(self):
        case = {key: value for key, value in self.case.items() if key != "source_path"}
        manifest = self.root / "manifest.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case, case]}), encoding="utf-8")
        with self.assertRaises(runner.ConfigurationError): runner.load_cases(manifest)
        case["source"] = "../outside.e"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        with self.assertRaises(runner.ConfigurationError): runner.load_cases(manifest)
        manifest.write_text('{"schema_version":1,"schema_version":1}', encoding="utf-8")
        with self.assertRaises(runner.ConfigurationError): runner.load_cases(manifest)

    def test_nested_dependency_bundles_preserve_import_relative_layout(self):
        self.write_bundle({
            "pkg/main.e": "import a;\n",
            "pkg/a.e": "A\n",
            "pkg/b.e": "B\n",
        })
        case = self.load_case("pkg/main.e", ["pkg/b.e", "pkg/a.e"])
        result = self.run_loaded(case, native="check_siblings", reference="check_siblings")
        self.assertEqual(result["native"]["status"], "ok")
        self.assertEqual(result["reference"]["status"], "ok")
        self.assertEqual(result["native"]["values"], {"answer": "7"})
        self.assertEqual(result["source_sha256"], runner.digest(b"import a;\n"))
        self.assertEqual(result["bundle_sha256"], runner.bundle_digest(runner.case_bundle(case)))
        self.assertEqual([item["path"] for item in result["bundle_files"]],
                         sorted([case["source_relative"], *case["dependencies"]]))

    def test_bundle_hashes_are_order_independent_and_cover_dependencies(self):
        self.write_bundle({"main.e": "main\n", "a.e": "A\n", "b.e": "B\n"})
        first = self.load_case("main.e", ["a.e", "b.e"])
        second = self.load_case("main.e", ["b.e", "a.e"])
        entries = runner.case_bundle(first)
        self.assertEqual(runner.bundle_digest(entries), runner.bundle_digest(list(reversed(entries))))
        first_result = self.run_loaded(first, reference=None, name="staging-first")
        second_result = self.run_loaded(second, reference=None, name="staging-second")
        self.assertEqual(first_result["bundle_sha256"], second_result["bundle_sha256"])
        self.assertEqual(first_result["bundle_files"], second_result["bundle_files"])
        (self.root / "a.e").write_text("changed\n", encoding="utf-8")
        changed = self.run_loaded(first, reference=None, name="staging-changed")
        self.assertEqual(changed["source_sha256"], first_result["source_sha256"])
        self.assertNotEqual(changed["bundle_sha256"], first_result["bundle_sha256"])

    def test_native_and_reference_receive_identical_bundle_identity(self):
        self.write_bundle({"main.e": "main\n", "lib/a.e": "A\n", "lib/b.e": "B\n"})
        case = self.load_case("main.e", ["lib/a.e", "lib/b.e"])
        expected = runner.bundle_digest(runner.case_bundle(case))
        case["expected"] = {"answer": expected}
        result = self.run_loaded(case, native="bundle_digest", reference="bundle_digest")
        self.assertEqual(result["native"]["status"], "ok")
        self.assertEqual(result["reference"]["status"], "ok")
        self.assertEqual(result["native"]["values"], {"answer": expected})
        self.assertEqual(result["reference"]["values"], {"answer": expected})
        self.assertEqual(result["comparison"], "matched")

    def test_dependency_mutation_or_deletion_fails_and_reference_is_restored(self):
        for mode in ("mutate_dependency", "delete_dependency"):
            with self.subTest(mode=mode):
                self.write_bundle({"main.e": "main\n", "lib/a.e": "A\n", "lib/b.e": "B\n"})
                case = self.load_case("main.e", ["lib/a.e", "lib/b.e"])
                result = self.run_loaded(case, native=mode, reference="check_nested", name=f"staging-{mode}")
                self.assertEqual(result["native"]["status"], "source_changed")
                self.assertEqual(result["reference"]["status"], "ok")
                self.assertEqual(result["reference"]["values"], {"answer": "7"})
                self.assertEqual(result["comparison"], "failed")

    def test_reference_dependency_mutation_or_deletion_is_detected(self):
        for mode in ("mutate_dependency", "delete_dependency"):
            with self.subTest(mode=mode):
                self.write_bundle({"main.e": "main\n", "lib/a.e": "A\n", "lib/b.e": "B\n"})
                case = self.load_case("main.e", ["lib/a.e", "lib/b.e"])
                result = self.run_loaded(case, native="good", reference=mode, name=f"staging-ref-{mode}")
                self.assertEqual(result["reference"]["status"], "source_changed")
                self.assertEqual(result["comparison"], "failed")

    def test_manifest_rejects_absolute_traversal_missing_and_symlink_dependencies(self):
        self.write_bundle({"main.e": "main\n", "a.e": "A\n"})

        def manifest_with(dependency):
            case = {
                "id": "sample",
                "source": (self.root / "main.e").relative_to(ROOT).as_posix(),
                "dependencies": [dependency],
                "seed": 1,
                "clauses": ["11.1"],
                "expected": {"answer": "7"},
            }
            manifest = self.root / "escape-manifest.json"
            manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
            return manifest

        for dependency in (str((self.root / "a.e").resolve()), "../outside.e", "missing.e"):
            with self.subTest(dependency=dependency):
                with self.assertRaises(runner.ConfigurationError):
                    runner.load_cases(manifest_with(dependency))
        link = self.root / "link.e"
        try:
            link.symlink_to("/etc/passwd")
        except OSError:
            self.skipTest("symlink creation is not available")
        with self.assertRaises(runner.ConfigurationError):
            runner.load_cases(manifest_with("link.e"))
        case = {
            "id": "sample",
            "source": str((self.root / "main.e").resolve()),
            "seed": 1,
            "clauses": ["11.1"],
            "expected": {"answer": "7"},
        }
        manifest = self.root / "absolute-source.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        with self.assertRaises(runner.ConfigurationError):
            runner.load_cases(manifest)
        for path in ("../escape.e", "/absolute.e"):
            with self.subTest(staging=path):
                with self.assertRaises(runner.ConfigurationError):
                    runner.stage_bundle(
                        [{"path": path, "data": b"escape\n", "source": False}],
                        self.root / "staging-escape",
                    )
        staging = self.root / "staging-symlink"
        staging.mkdir()
        outside = self.root / "outside-staging"
        outside.mkdir()
        try:
            (staging / "link").symlink_to(outside, target_is_directory=True)
        except OSError:
            self.skipTest("symlink creation is not available")
        with self.assertRaises(runner.ConfigurationError):
            runner.stage_bundle(
                [{"path": "link/newdir/file.e", "data": b"escape\n", "source": False}],
                staging,
            )
        self.assertFalse((outside / "newdir").exists())

    def test_cli_report_has_no_raw_output_or_command_arguments(self):
        case = {key: value for key, value in self.case.items() if key != "source_path"}
        manifest = self.root / "manifest.json"
        report = self.root / "report.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()):
            code = runner.main(["--manifest", str(manifest), "--report", str(report), "--native-only",
                                "--native-command", json.dumps(self.native())])
        self.assertEqual(code, 0)
        result = json.loads(report.read_text(encoding="utf-8"))
        self.assertEqual(result["scope"], "native_expected_values_only")
        self.assertNotIn("PRIVATE_BACKEND_TEXT", json.dumps(result))
        self.assertNotIn(str(self.fixture), json.dumps(result))

    def test_reference_launcher_identity_is_runner_hashed(self):
        case = {key: value for key, value in self.case.items() if key != "source_path"}
        manifest = self.root / "manifest.json"
        report = self.root / "report.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        reference = self.reference()
        with contextlib.redirect_stdout(io.StringIO()):
            code = runner.main([
                "--manifest", str(manifest),
                "--report", str(report),
                "--native-command", json.dumps(self.native()),
                "--reference-command", json.dumps(reference),
            ])
        self.assertEqual(code, 0)
        result = json.loads(report.read_text(encoding="utf-8"))
        self.assertEqual(result["reference_identity"], "adapter_reported")
        self.assertEqual(result["reference_launcher_identity"], "runner_hashed")
        self.assertEqual(
            result["reference_launcher_sha256"],
            runner.launcher_fingerprint(reference),
        )

    def summary_case(self, seeds=(2, 1647)):
        return {**self.case, "observation": "generation_summary", "summary_seeds": list(seeds)}

    def write_manifest(self, case):
        case = {key: value for key, value in case.items() if key != "source_path"}
        manifest = self.root / "summary-manifest.json"
        manifest.write_text(json.dumps({"schema_version": 1, "cases": [case]}), encoding="utf-8")
        return manifest

    def test_generation_summary_repeats_every_seed_on_both_backends(self):
        self.case = self.summary_case()
        result = self.run_case()
        self.assertEqual(result["observation"], "generation_summary")
        self.assertEqual(result["comparison"], "matched")
        for backend in ("native", "reference"):
            with self.subTest(backend=backend):
                self.assertEqual(result["summary_runs"][backend],
                                 [{"seed": seed, "status": "ok"} for seed in (1, 2, 1647)])
        self.assertNotIn("PRIVATE_BACKEND_TEXT", json.dumps(result))

    def test_seed_dependent_summary_fails_on_either_backend(self):
        self.case = self.summary_case()
        for backend in ("native", "reference"):
            with self.subTest(backend=backend):
                result = self.run_case(**{backend: "seed_dependent"})
                self.assertEqual(result[backend]["status"], "summary_unstable")
                self.assertEqual(result["comparison"], "failed")
                runs = result["summary_runs"][backend]
                self.assertEqual(runs[0], {"seed": 1, "status": "ok"})
                self.assertEqual(runs[1], {"seed": 2, "status": "value_mismatch", "values": {"answer": "8"}})

    def test_seed_dependent_values_pass_a_deterministic_case_at_its_own_seed(self):
        result = self.run_case(native="seed_dependent", reference="seed_dependent")
        self.assertEqual(result["observation"], "deterministic")
        self.assertNotIn("summary_runs", result)
        self.assertEqual(result["comparison"], "matched")

    def test_reference_summary_runs_must_report_the_same_tool(self):
        self.case = self.summary_case()
        result = self.run_case(reference="tool_drift")
        self.assertEqual(result["reference"]["status"], "summary_unstable")
        self.assertEqual(result["summary_runs"]["reference"][1]["status"], "tool_changed")

    def test_native_only_summary_records_reference_not_requested(self):
        self.case = self.summary_case()
        result = self.run_case(reference=None)
        self.assertEqual(result["native"]["status"], "ok")
        self.assertEqual(result["summary_runs"]["reference"], "not_requested")
        self.assertEqual(len(result["summary_runs"]["native"]), 3)

    def test_manifest_validates_generation_summary_seeds(self):
        self.assertEqual(runner.load_cases(self.write_manifest(self.summary_case()))[0]["summary_seeds"], [2, 1647])
        invalid = [
            {**self.case, "observation": "random_dump"},
            {**self.case, "summary_seeds": [2]},
            {**self.case, "observation": "deterministic", "summary_seeds": [2]},
            {**self.case, "observation": "generation_summary"},
            self.summary_case(()),
            self.summary_case((2, 2)),
            self.summary_case((1, 2)),
            self.summary_case((2**64,)),
            self.summary_case((-1,)),
            self.summary_case((True,)),
            self.summary_case(range(2, 2 + runner.SUMMARY_SEED_LIMIT + 1)),
        ]
        for case in invalid:
            with self.subTest(case={key: case.get(key) for key in ("observation", "summary_seeds")}):
                with self.assertRaises(runner.ConfigurationError):
                    runner.load_cases(self.write_manifest(case))

    def test_repository_generation_cases_are_seed_repeated_summaries(self):
        cases = runner.load_cases(ROOT / "qualification/cases.json")
        summaries = [case for case in cases if case.get("observation") == "generation_summary"]
        self.assertTrue(summaries)
        for case in summaries:
            with self.subTest(case=case["id"]):
                self.assertTrue(case["summary_seeds"])
                self.assertIn("10", case["clauses"])

    def test_cli_requires_an_explicit_reference_or_native_only_mode(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
            runner.main([])
        self.assertEqual(error.exception.code, 2)


class RecordedReferenceTests(unittest.TestCase):
    def test_pinned_source_and_observations_are_checked(self):
        with patch.object(sys, "path", [str(ROOT / "scripts"), *sys.path]):
            from check_recorded_reference import check_case

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "original.e"
            source.write_bytes(b"<'\n'>\n")
            staging = root / "staging"
            staging.mkdir()
            launcher = root / "emit.py"
            launcher.write_text('print("value=7 ")\n', encoding="utf-8")
            case = {
                "source": source.name,
                "source_sha256": runner.digest(source.read_bytes()),
                "seed": 1,
                "match": "exact",
                "lines": ["value=7"],
            }
            command = [sys.executable, str(launcher)]
            self.assertIsNone(check_case(case, command, staging, root))
            self.assertEqual(
                check_case({**case, "lines": ["value=8"]}, command, staging, root),
                "recorded observation mismatch",
            )
            source.write_bytes(b"changed source\n")
            with patch.object(subprocess, "run", side_effect=AssertionError("must not run")):
                self.assertEqual(
                    check_case(case, command, staging, root),
                    "recorded source hash mismatch",
                )


if __name__ == "__main__":
    unittest.main()
