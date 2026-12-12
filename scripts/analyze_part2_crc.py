#!/usr/bin/env python3
"""Infer a CRC-32 profile from the owned markers in the Part 2 probe."""
import argparse
import json
import re
from pathlib import Path

from qualify import native_values

POLYNOMIAL = 0x04C11DB7
WORD_MASK = 0xFFFFFFFF
WINDOW = bytes.fromhex("96 2d")
REVERSED_WINDOW = bytes.fromhex("69 b4")


def reverse_bits(word, width):
    return int(f"{word:0{width}b}"[::-1], 2)


def advance(register, payload):
    for byte in payload:
        register ^= byte << 24
        for _ in range(8):
            tap = POLYNOMIAL if register & (1 << 31) else 0
            register = ((register << 1) & WORD_MASK) ^ tap
    return register


def recover_register(difference):
    """Invert advance(seed, zero1) XOR advance(seed, zero2) over GF(2)."""
    basis = {}
    for bit in range(32):
        seed = 1 << bit
        column = advance(seed, b"\0") ^ advance(seed, b"\0\0")
        while column:
            pivot = column.bit_length() - 1
            if pivot not in basis:
                basis[pivot] = (column, seed)
                break
            known_column, known_seed = basis[pivot]
            column ^= known_column
            seed ^= known_seed
    if len(basis) != 32:
        raise ValueError("CRC zero-byte observations cannot determine a unique register")

    seed = 0
    while difference:
        column, contribution = basis[difference.bit_length() - 1]
        difference ^= column
        seed ^= contribution
    return seed


def hex_value(markers, key, digits):
    raw = markers.get(key, "").strip()
    if re.fullmatch(rf"[0-9a-fA-F]{{{digits}}}", raw) is None:
        raise ValueError(f"{key} must contain exactly {digits} hex digits")
    return int(raw, 16)


def routine_profile(markers, prefix, reflect):
    zero1 = hex_value(markers, f"{prefix}_zero1", 8)
    zero2 = hex_value(markers, f"{prefix}_zero2", 8)
    if reflect:
        zero1 = reverse_bits(zero1, 32)
        zero2 = reverse_bits(zero2, 32)
    initial = recover_register(zero1 ^ zero2)
    final_xor = zero1 ^ advance(initial, b"\0")

    checks = {"digits": b"123456789", "window": WINDOW, "bits": WINDOW}
    if not reflect:
        checks["reversed_bytes"] = REVERSED_WINDOW
    for label, payload in checks.items():
        if reflect:
            payload = bytes(reverse_bits(byte, 8) for byte in payload)
        predicted = advance(initial, payload) ^ final_xor
        if reflect:
            predicted = reverse_bits(predicted, 32)
        if hex_value(markers, f"{prefix}_{label}", 8) != predicted:
            raise ValueError(f"{prefix}_{label} disagrees with the inferred profile")

    signedness = set()
    for label in ("digits", "window"):
        word_key = f"{prefix}_{label}"
        negative_key = f"{word_key}_is_negative"
        negative = markers.get(negative_key, "").strip().upper()
        has_high_bit = hex_value(markers, word_key, 8) >= 1 << 31
        if negative not in {"TRUE", "FALSE"} or (negative == "TRUE" and not has_high_bit):
            raise ValueError(f"{negative_key} is missing or inconsistent with the checksum")
        if has_high_bit:
            signedness.add("signed" if negative == "TRUE" else "unsigned")
    if len(signedness) > 1:
        raise ValueError(f"{prefix} returned inconsistent signs for high-bit checksums")
    return {
        "initial_register": f"{initial:08x}",
        "final_xor_before_output_reflection": f"{final_xor:08x}",
        "reflect_input_bytes": reflect,
        "reflect_output_word": reflect,
        "result_signedness": next(iter(signedness), "undetermined"),
    }


def analyze(log):
    markers = native_values(log, "part2-crc32")
    for label, expected in (("digits", 0xF4), ("window", 0x5C), ("bits", 0x5C)):
        key = f"crc8_{label}"
        if hex_value(markers, key, 2) != expected:
            raise ValueError(f"{key} disagrees with the CRC-8 control")
    direct = routine_profile(markers, "crc32", False)
    flipped = routine_profile(markers, "flip", True)
    flip_matches = hex_value(markers, "flip_window", 8) == reverse_bits(
        hex_value(markers, "crc32_reversed_bytes", 8), 32
    )
    return {
        "scope": "crc_profile_from_supplied_markers",
        "polynomial": f"{POLYNOMIAL:08x}",
        "crc_32": direct,
        "crc_32_flip": flipped,
        "flip_window_matches_reversed_direct": flip_matches,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, help="local log from qualification/probes/part2-crc32.e")
    args = parser.parse_args()
    try:
        result = analyze(args.log.read_text(encoding="utf-8"))
    except (OSError, UnicodeError):
        parser.exit(1, "Could not read the probe log as UTF-8.\n")
    except ValueError as error:
        parser.exit(1, f"Probe validation failed: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
