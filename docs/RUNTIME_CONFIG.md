# Runtime configuration (`set_config`)

IEEE 1647-2019 clause 29.9 defines `set_config(category, option, value, ...)`
and `set_config_max(category, option, value, ...)`. The standard gives the
call shape but leaves the categories, options and values to the
implementation. This page is the catalog this interpreter accepts. The
choices below are implementation decisions, not readings of a vendor tool.

## Call shape

- The first argument is a category keyword. Arguments after it come in
  option/value pairs. Category and option positions are parsed as names and
  are never evaluated.
- Values evaluate in the caller's scope, once, in argument order. Keyword
  values (`normal`, `hex` and so on) are matched by name.
- A call with no pairs or an odd pair count reports E0402.
- An unknown category or option reports E0419 at its source span.
- An invalid value reports E0402 at the value's span.
- `set_config_max` accepts only numeric options. It keeps the larger of the
  current and requested values. A non-numeric option reports E0402.

## Atomic application

Each call validates every pair against a staged copy of its category's
configuration. Nothing commits unless every pair is valid, so a call that
reports a diagnostic leaves the configuration unchanged. A repeated option
within one call takes its last value.

The final state is available to library clients as
`RunResult::runtime_config` (`e1647::interp::RuntimeConfig`).

## Categories and options

### `cover`

| Option | Values | Default | Lifecycle |
| --- | --- | --- | --- |
| `mode` | `normal`, `count_only`, `off` or a Boolean | `off` | Any time. `off` pauses collection and keeps counts. Both collecting modes record counts. |
| `max_int_buckets` | integer 0..65536 | 16 | Before the first coverage sample. A change rebuilds the schema. A change after sampling reports E0402. |
| `at_least` | nonnegative integer | 1 | Same rules as `max_int_buckets`. |
| `check_illegal_immediately` | Boolean | `FALSE` | Any time. Applies to later illegal observations. |

`max_int_buckets` and `at_least` cannot change while a coverage expression
is being evaluated (E0402). `set_config_max` applies to `max_int_buckets`
and `at_least`.

### `print`

| Option | Values | Default | Lifecycle |
| --- | --- | --- | --- |
| `radix` | `dec`, `hex`, `bin` | `dec` | Any time. Applies to `print` actions executed after the call. |

The radix applies to integer values rendered by the `print` action,
including integers inside lists and struct fields. Hexadecimal renders as
`0x1f` and binary as `0b101`. Negative values keep a leading `-`
(`-0x1a`). `out()`, `outf()`, string conversion and message formatting stay
decimal. Custom numeric values still render through
`numeric_to_string(dec)`. The value must be one of the three keywords. An
expression that evaluates to a radix is not accepted.

### `memory`

| Option | Values | Default | Lifecycle |
| --- | --- | --- | --- |
| `gc_threshold` | nonnegative integer (`K`/`M` suffixes allowed) | unset | Any time. |

The interpreter has no garbage collector. The value is validated and
recorded in `RunResult::runtime_config.memory_gc_threshold` and has no
other effect. `set_config_max` applies.

### `message`

Controls which `message(level, ...)` actions (24.4.1) reach the run log and
what is recorded. All options are implementation decisions: no lawful
source available to this project lists the clause 24.9 message-manager
option names, so none of them are modeled on a vendor tool.

| Option | Values | Default | Lifecycle |
| --- | --- | --- | --- |
| `verbosity` | `none`, `low`, `medium`, `high` | `high` | Any time. Applies to later messages. |
| `show_level` | Boolean | `FALSE` | Any time. |
| `log` | Boolean | `TRUE` | Any time. |
| `record` | Boolean | `FALSE` | Any time. |
| `max_count` | nonnegative integer | unlimited | Any time. |

A message whose first argument is `LOW`, `MEDIUM` or `HIGH` is admitted
when the verbosity is at least that detailed: `none` admits no leveled
message, `low` admits `LOW`, `medium` admits `LOW` and `MEDIUM`, `high`
admits all three. `max_count` then admits at most that many messages
in total; later ones are dropped. `set_config_max` applies to `max_count`
only and keeps the larger of the current and requested limit. The other
options are not numeric and report E0402 under `set_config_max`.

`messagef(level, format, ...)` filters, labels and records exactly like
`message`. After the level it takes a printf-style format string with the
same specifiers and errors as `outf` (`%d`, `%x`, `%X`, `%s`, `%%`; a
missing argument is E0402). The standard's `messagef` argument rules are
not available to this project, so this is an implementation decision.

The first argument of `message` and `messagef` must evaluate to `LOW`,
`MEDIUM` or `HIGH`. Any other first argument (a string, or an integer
outside those levels) is an E0402 error and the message is neither
filtered nor printed. A call without arguments is also E0402.

A dropped message does not call `user_message_handler()` (24.9.2.14) and
prints nothing. An admitted message calls the hook, then:

- `show_level` `TRUE` prefixes the logged line with `[LOW] `, `[MEDIUM] `
  or `[HIGH] `.
- `log` `FALSE` keeps the line out of the run output (`RunResult::output`).
- `record` `TRUE` appends the admitted message (level name and unprefixed
  text) to `RunResult::runtime_config.messages.recorded`, whether or not
  `log` is on.

`runtime_config.messages` (`e1647::messages::MessageConfig`) also reports
`admitted` and `suppressed` message counts. The `user_transaction_*`
hooks and the clause 24.9 message-manager helper tables are not driven by
this category: no transaction recording exists, and those names have no
sourced semantics (see "Not accepted").

Tests: `tests/message_config.rs` and the fixtures in
`tests/fixtures/message-config/`.

## Not accepted

Every other category (for example `gen`) and every other option reports
E0419. Transaction recording and the message-manager tables of clause
24.9 are not implemented and have no `set_config` category. The coverage hierarchy routines below are separate `covers.*` calls
and are not part of `set_config`.

Tests: `tests/coverage_config.rs` and the fixtures in
`tests/fixtures/coverage-config/`.

# Coverage hierarchy configuration (`covers.*`)

IEEE 1647-2019 clauses 14.9.15-14.9.17 name four `covers` routines:
`set_per_inst_for_struct`, `set_unicov_hier`,
`set_cross_instance_collection` and `get_top_size_items`. No lawful source
available to this project defines their argument types or effects beyond
the names and argument counts, so everything below is an implementation
decision, not a reading of the standard or of a vendor tool.

The recorded state is available to library clients as
`RunResult::runtime_config.coverage_hierarchy`
(`e1647::coverage::CoverageHierarchy`). A call that reports a diagnostic
changes nothing. A call whose arguments do not have the shape below
reports E0402.

## `covers.set_per_inst_for_struct(type, unit_type)`

Both arguments are type-name strings. The cover groups of `type` that
declare no `per_unit_instance` option then collect per instance of the
nearest containing `unit_type` unit, as if they declared
`per_unit_instance = unit_type`. Groups that declare the option keep their
declared unit type. A later call for the same type replaces the unit type.
The setting applies to cover groups declared on exactly that type name and
survives a schema rebuild caused by `max_int_buckets` or `at_least`.

- An unknown `type` reports E0401.
- A `unit_type` that is not a declared unit reports E0402.
- A `type` with no cover groups reports E0402.
- A call after any of the type's groups sampled, or during coverage
  expression evaluation, reports E0402.

Stored as `per_inst_for_struct` (type name to unit type name). Reports show
each unit instance's group under `unit instance <label>:`.

## `covers.set_unicov_hier(unit, path)`

`unit` is a unit instance and `path` a string. The unit's
per-unit-instance coverage is labelled `path` in reports
(`CoverGroupData::unit_instance`, the `run --coverage` output) and in
illegal-value messages, in place of its e path. The label follows the
unit if it is rebound. A later call for the same unit replaces its label.

- A value that is not a unit instance reports E0402.
- An empty path or a path containing whitespace reports E0402.
- A path that already labels another unit reports E0402.
- A unit outside the `sys` instance tree reports E0402.

Stored as `unicov_hier`, keyed by the unit's e path at the call.

## `covers.set_cross_instance_collection(item, pattern, enable)`

`item` is a `"type.group.item"` string naming a basic item of a
per-unit-instance group (declared, or configured by
`set_per_inst_for_struct` before this call). `pattern` is a nonempty
string matched against the instances' report labels with the `set_check`
wildcards: case-insensitive, `...` matches any characters and `*` any run
of non-whitespace characters. `enable` is a Boolean.

`TRUE` adds a cross-instance aggregate for the (item, pattern) pair.
`FALSE` removes it. At the end of the run the aggregate sums the item's
hits, samples and ungradeable hits over the presented unit instances
whose label matches. A bucket stays when at least one matching instance
keeps it. With no matching instance the aggregate shows the schema's
buckets with zero hits. Aggregates are a report view: they do not enter
any group grade or `covers.compute_overall_grade()`.

- A malformed item string reports E0402.
- An unknown type or group, or an unknown basic item, reports E0401.
- A derived item (cross or transition) reports E0402: aggregation
  supports basic items only.
- A group that collects per type reports E0402.

Stored as `cross_instance` ((item, pattern) pairs in the order first
enabled). Reported in `TypeCoverage::cross_instance` and printed by
`run --coverage` as `cross-instance <group>.<item> over "<pattern>"`. The
browser sandbox JSON does not include aggregates.

## `covers.get_top_size_items(n)`

`n` is a nonnegative integer. The result is a `list of string` with the
`"type.group.item"` names of the `n` largest presented items of the
type-level schemas (per-unit-instance copies are not listed separately),
largest first, ties in declaration order. The size of a basic item is its
bucket count after exclusions. The size of a derived item is its
combination count, or the number of observed combinations when a source
is unbucketed. `n` larger than the item count returns every item. A
negative `n` reports E0402.

Tests: `tests/coverage_hierarchy.rs` and the fixture in
`tests/fixtures/coverage-hierarchy/`.

# Coverage database routines (`covers.*`, COV-11)

`covers.set_ucd_path(path)` sets the database path (a string; empty
clears it) and `covers.get_ucd_path()` returns it (empty until set).
`covers.write_ucd()` writes the run's current coverage state to that path.
`covers.read_ucd()` adds the counts of the file at that path to the run's
current state. Both need collection enabled with
`set_config(cover, mode, normal)` and a path (E0665 otherwise). The file
format, error codes and non-goals are in `docs/COVERAGE_DATABASE.md`.

Tests: `tests/coverage_ucd.rs`.
