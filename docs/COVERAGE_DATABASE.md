# Coverage database (`.ucd`)

This is the project-owned coverage database format of e1647-rs (COV-11).
The format is defined by this repository only.

## Non-goal: vendor interchange

The vendor `ucd` format is proprietary. This project does not read it,
write it or guess its layout, and a vendor file is rejected as malformed
(E0660). Interchange with vendor coverage tools is an explicit non-goal.
Only the `.ucd` extension is shared by convention; the contents are not.

## Routines

See `docs/RUNTIME_CONFIG.md` (`covers.set_ucd_path`, `get_ucd_path`,
`write_ucd`, `read_ucd`). The library API is `e1647::coverage::ucd`
(`write_string`, `parse`, `merge_into`, `model_fingerprint`, `write_file`,
`read_file`).

## Format (version 1)

Text, one record per line, fields separated by a tab. Inside a field,
backslash, tab, newline and carriage return are written `\\`, `\t`, `\n`
and `\r`.

```text
e1647-ucd<TAB>1
model<TAB><16 lowercase hex digits>
type<TAB>name
group<TAB>name<TAB>(-|=unit-instance)<TAB>samples
item<TAB>name<TAB>samples<TAB>ungradeable
bucket<TAB>label<TAB>lo<TAB>hi<TAB>hits
derived<TAB>name<TAB>samples
combo<TAB>label<TAB>hits
end
```

`group` follows its `type`; `item` and `derived` follow their `group`;
`bucket` follows its `item`; `combo` follows its `derived`. The `end`
record is required, so a truncated file is rejected.

## Determinism

Records follow the declaration order of the run's coverage state. No
timestamp, host name or path is written. Two runs with the same counts
write byte-identical files.

## Model fingerprint

The `model` line is the FNV-1a 64-bit hash of the type-level schema names
(types, groups, items and derived items, in order). Counts, buckets and
per-unit-instance groups are not hashed. It only detects a database written
for a different set of cover declarations; it is not a security check.

## Read (merge) semantics

`read_ucd` adds counts to the current run: group, item and derived sample
counts, ungradeable hits, bucket hits and derived combination hits.
Combinations not yet seen are appended. The merge is all-or-nothing. Every
named type, group (including its unit instance), item, bucket (label and
bounds) and derived item must exist in the run. Merging does not touch
the per-event "previous value" state used by transitions.

## Diagnostics

| Code | Meaning |
| --- | --- |
| E0660 | Malformed file, unsupported version, or truncated file. |
| E0661 | Model fingerprint differs from the run's model. |
| E0662 | A named type, group, item, bucket or derived item is not in the run. |
| E0663 | The file could not be read or written. |
| E0664 | File access is unavailable (browser sandbox, `wasm32`). |
| E0665 | `write_ucd`/`read_ucd` used without collection enabled or without a path. |

## Limits

- No CLI flag reads or writes a database yet; use the `covers.*` routines.
- Per-unit-instance groups appear only after their instances exist, so
  `read_ucd` of a file that has them fails with E0662 if called earlier.
- The wasm behavior (E0664) is compiled only for `wasm32` and was not
  executed in this repository's native tests.

Tests: `tests/coverage_ucd.rs`, with generated files in a temp directory.
