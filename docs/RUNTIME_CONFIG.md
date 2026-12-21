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

## Not accepted

Every other category (for example `gen`) and every other option reports
E0419. The coverage-configuration routines owned by LANG-16
(`set_per_inst_for_struct`, `set_unicov_hier`,
`set_cross_instance_collection`, `get_top_size_items`) are separate calls
and are not part of `set_config`.

Tests: `tests/coverage_config.rs` and the fixtures in
`tests/fixtures/coverage-config/`.
