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

## Command line

`e1647 run` accepts two flags (both are `run`-only; `--flag FILE` and
`--flag=FILE` are both accepted):

- `--ucd-load FILE` reads the database before the run and merges it into
  the run's coverage. An unreadable or malformed file ends the invocation
  before the phases start (E0660, E0663 or E0664) with exit status 1.
- `--ucd-save FILE` writes the run's raw coverage state after the run.
  With both flags the saved file holds the loaded counts plus the run's,
  so repeated runs accumulate.

Both need collection enabled in the program with
`set_config(cover, mode, normal)`; otherwise the run reports E0665. A
model mismatch (E0661) or an unknown group, item or bucket (E0662) in the
loaded file is a run diagnostic. The library entry point is
`e1647::interp::run_with_ucd` with an `e1647::interp::UcdRun`.

## Per-unit-instance groups

A group of a per-unit instance exists only once its unit instance is
created, which can be after `read_ucd` or `--ucd-load` merges the database.
Those groups are kept pending, not rejected: they merge at the next point
where the run's instance groups are prepared (a later `covers.*` call, or
the end of the run), once the instance exists. Any other mismatch is E0662
at once. A pending group whose instance never exists in the run is
reported as E0662 at the end of the run, naming the group and instance.

## Limits

- The wasm behavior (E0664) is compiled only for `wasm32`. CI's
  `check-wasm` jobs (`cargo check --target wasm32-unknown-unknown
  --all-targets`) compile it; the wasm32 target is not installed in the
  development environment. Both stubs are two-line functions that return
  `ucd::unavailable_error(action, path)`; that function is compiled on
  every target and tested natively (`tests/coverage_ucd.rs`).

Tests: `tests/coverage_ucd.rs`, with generated files in a temp directory.
