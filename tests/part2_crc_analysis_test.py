"""Exercise CRC profile recovery using independently generated markers."""
import binascii
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


def polynomial_remainder(payload, seed, xor_out):
    # Divide the message polynomial, with the initial register XORed in
    # above the input bits. This avoids the analyzer's streaming algorithm.
    bit_count = 8 * len(payload)
    dividend = (int.from_bytes(payload, "big") << 32) ^ (seed << bit_count)
    generator = 0x104C11DB7
    while dividend.bit_length() > 32:
        dividend ^= generator << (dividend.bit_length() - 33)
    return dividend ^ xor_out


def marker_values(initial, final_xor):
    direct_inputs = {
        "zero1": b"\0",
        "zero2": b"\0\0",
        "digits": b"123456789",
        "window": b"\x96\x2d",
        "bits": b"\x96\x2d",
    }
    results = {
        f"crc32_{key}": f"{polynomial_remainder(value, initial, final_xor):08x}"
        for key, value in direct_inputs.items()
    }
    results["crc32_reversed_bytes"] = f"{polynomial_remainder(bytes.fromhex('69 b4'), initial, final_xor):08x}"
    # The standard reflected CRC-32 implementation has all-ones seed and XOR.
    results.update({f"flip_{key}": f"{binascii.crc32(value):08x}" for key, value in direct_inputs.items()})
    # The synthetic direct result is unsigned and the flipped result is signed.
    for vector in ("digits", "window"):
        results[f"crc32_{vector}_is_negative"] = "FALSE"
        results[f"flip_{vector}_is_negative"] = (
            "TRUE" if int(results[f"flip_{vector}"], 16) >= 1 << 31 else "FALSE"
        )
    return dict(results, crc8_digits="f4", crc8_window="5c", crc8_bits="5c")


class Part2CrcAnalysisTests(unittest.TestCase):
    def run_analyzer(self, values, suffix="E1647_DONE part2-crc32\n"):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory, "probe.log")
            owned = "".join(f"E1647_RESULT {key}={value}\n" for key, value in values.items())
            log.write_text("unrelated simulator diagnostic\n" + owned + suffix, encoding="utf-8")
            return subprocess.run(
                [sys.executable, str(ROOT / "scripts/analyze_part2_crc.py"), str(log)],
                capture_output=True,
                text=True,
            )

    def test_recovers_standard_and_arbitrary_profiles(self):
        for initial, final_xor in [(0xFFFFFFFF, 0xFFFFFFFF), (0x1234ABCD, 0x7654FEDC)]:
            with self.subTest(initial=initial, final_xor=final_xor):
                values = marker_values(initial, final_xor)
                result = self.run_analyzer(values)
                self.assertEqual(result.returncode, 0, result.stderr)
                profile = json.loads(result.stdout)
                self.assertEqual(profile["crc_32"]["initial_register"], f"{initial:08x}")
                self.assertEqual(
                    profile["crc_32"]["final_xor_before_output_reflection"], f"{final_xor:08x}"
                )
                self.assertEqual(profile["crc_32_flip"]["initial_register"], "ffffffff")
                self.assertEqual(profile["crc_32_flip"]["final_xor_before_output_reflection"], "ffffffff")
                self.assertEqual(profile["crc_32_flip"]["result_signedness"], "signed")
                expected_signedness = "unsigned" if initial == 0xFFFFFFFF else "undetermined"
                self.assertEqual(profile["crc_32"]["result_signedness"], expected_signedness)
                self.assertEqual(
                    profile["flip_window_matches_reversed_direct"], initial == final_xor == 0xFFFFFFFF
                )
                self.assertNotIn("unrelated simulator diagnostic", result.stdout)

    def test_checks_independent_vectors_and_controls(self):
        for key in ("crc32_digits", "flip_bits", "crc8_digits", "crc8_bits"):
            with self.subTest(key=key):
                values = marker_values(0xFFFFFFFF, 0xFFFFFFFF)
                values[key] = "0" * len(values[key])
                result = self.run_analyzer(values)
                self.assertEqual(result.returncode, 1)
                self.assertIn("disagree", result.stderr)
                self.assertEqual(result.stdout, "")

    def test_rejects_partial_duplicate_and_malformed_markers(self):
        values = marker_values(0xFFFFFFFF, 0xFFFFFFFF)
        for suffix in ("", "E1647_RESULT flip_zero1=00000000\nE1647_DONE part2-crc32\n"):
            result = self.run_analyzer(values, suffix)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, "")
        values["crc32_zero1"] = "00000oops"
        result = self.run_analyzer(values)
        self.assertEqual(result.returncode, 1)
        self.assertIn("crc32_zero1", result.stderr)
