# Part 2 Specman checks

These checks are pending. Run them together in one authorized Specman
session and record the simulator version. Keep raw simulator output
under the gitignored `local/` directory. Record the individual observed
values or diagnostic categories in the verification log.

## CRC checks

Run [part2-crc32.e](probes/part2-crc32.e) first. It prints labeled
results for both 32-bit routines, alongside CRC-8 controls. Once the run
completes, save its log under `local/` and analyze the markers from the
repository root.

```sh
python3 scripts/analyze_part2_crc.py local/part2-crc32.log
```

The JSON reports the initial register and the final XOR applied before
output reflection. It validates the inferred parameters against the
independent digit sequence and byte and bit windows. It reports whether
the two routines agree after applying the expected bit reversals. A
mismatch requires review before adopting a runtime profile.

| Check | Observe |
| --- | --- |
| Initial register and final XOR | Capture `crc32_zero1` and `crc32_zero2`, then the two corresponding `flip` values. The pair distinguishes even the common cases where a single all-zero message gives the same result. |
| Independent payload | Capture both `digits` results for ASCII 123456789. Use them to check the register settings inferred from zero input. |
| Byte offset and bit order | Compare `window` with `bits` for each routine. The byte window is the second and third byte of a four-byte list. The bit list independently encodes those two bytes with the most-significant bit first. |
| Meaning of `flip` | Compare `flip_window` with the 32-bit bit reversal of `crc32_reversed_bytes`. This tests reversing bits within each input byte and reversing the final word. |
| Return value | Capture `digits_is_negative` and `window_is_negative` for each routine. If both corresponding words for a routine have bit 31 clear, apply the same check to a different vector with bit 31 set. |
| CRC-8 controls | Capture `crc8_digits`, `crc8_window`, and `crc8_bits`. The native expectations are `f4` for the check string and `5c` for both window encodings. |

For the non-reflected MSB-first polynomial calculation, the following
are independently calculated candidate fingerprints. They are aids for
interpreting the output. Specman results are pending.

| Initial register | Final XOR | One zero byte | Two zero bytes |
| --- | --- | --- | --- |
| `00000000` | `00000000` | `00000000` | `00000000` |
| `00000000` | `ffffffff` | `ffffffff` | `ffffffff` |
| `ffffffff` | `00000000` | `4e08bfb4` | `00b7647d` |
| `ffffffff` | `ffffffff` | `b1f7404b` | `ff489b82` |

For a fully bit-reversed output, reverse all 32 bits of each fingerprint
before comparing. If the pair differs from all rows, retain both words.
With the stated polynomial and bit order, XORing the two observed words
cancels the final XOR. The difference between advancing the initial
register by eight and sixteen zero bits is an invertible 32-bit linear
map. The pair therefore determines the initial register and final XOR
even when neither setting is all zeros or all ones.

Run the range probes independently because an expected error may end the
run. Use both routines on the same input for each probe.

| Input | Call arguments | Observe |
| --- | --- | --- |
| Two bytes | `(0, 0)`, then `(2, 0)` | Whether an empty window is accepted at the start and at the end, and its result |
| Empty byte list | `(0, 0)` | Whether an empty receiver is accepted |
| Two bytes | `(-1, 1)`, `(0, -1)`, or `(1, 2)` | Whether each invalid window gives a diagnostic |
| One complete byte plus one trailing bit | `(0, 1)`, then `(1, 1)` | Whether the complete byte can be read and whether the trailing partial byte is accepted |

## Other Part 2 checks for the same session

- **Empty extrema.** Run [part2-real-min.e](probes/part2-real-min.e)
  and [part2-real-max.e](probes/part2-real-max.e) separately. Run
  `min_value()` and `max_value()` separately on empty `int`, `uint`,
  `longint`, and `longuint` lists as controls.
  Repeat for a narrow signed integer and an empty struct list with a
  typed numeric field as the item expression. Record the returned value
  or diagnostic for each call. Test real and long types in separate
  runs so one diagnostic cannot hide the other. The public e reference
  documents an error for an empty long integer result. Verify the real
  result behavior and any version-specific diagnostic differences.
- **Duplicate keyed lookups.** Insert a new item at the beginning of a
  list with the same key as an older item, and give the two items distinct
  payloads. Record both `key_index()` and the payload returned by
  `key()` after insertion and after deleting the match at the highest
  index. The public e reference specifies the highest current index for
  duplicates. Also record the missing-key results for an integer item
  and a struct reference.
- **Struct reference keys.** Query a keyed list with an alias of the
  stored object and then with a distinct object carrying identical field
  values. Record `key_exists()` and `key_index()` for both.
