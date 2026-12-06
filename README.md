# e1647-rs

**An experimental, open-source Rust implementation of tooling for the IEEE 1647 _e_ hardware verification language.**

<p align="center">
  <img src="slopman-logo.png" alt="Slopman: the e wordmark dripping green slop, representing the current state of this repository" width="240">
  &nbsp;&#8594;&nbsp;
  <img src="rustman-logo.png" alt="Rustman: the same e wordmark, clean, representing this repository once enough tokens have been burned" width="240">
  <br>
  <em>Slopman (present) &#8594; Rustman (pending sufficient token expenditure).</em>
</p>

> **Status: pre-alpha — full inventory in [docs/STATUS.md](docs/STATUS.md).**
> Composed methods execute first/also/only wrappers with subtype replacement,
> implicit result slots and retained suspension state in the tested subset.
> The implementation target is **IEEE 1647-2019**. Today the tool
> tokenizes, parses and elaborates a declared subset of the language and
> executes it: `e1647 run` generates seeded-random data under `keep`
> constraints, drives the Table 1 execution phases, runs TCMs on the
> clause 13 scheduler, monitors temporal `expect`/`assume` rules and
> collects coverage. Selected IEEE 1647-2019 additions run: static
> members, interfaces, the template rework, range-generated fields,
> `chosen_from`, custom numeric types, tables, annotations, the clause
> 33 resource-sharing structs (`semaphore`/`rdv_semaphore`/`locker`),
> and the reflection catalogue with `instance_iterator`. A full type
> system (a conservative definite-mismatch check includes coverage items
> and Boolean options, typed parameters and inferred locals),
> full temporal value history, general constraint solving and general
> testbench execution do **not** exist yet, and no
> IEEE conformance is claimed.

An experimental [browser sandbox](docs/BROWSER_SANDBOX.md) exposes
single-source parse/check/run, diagnostics, output and basic/derived coverage through
a local demo and versioned WASM API. Disposable workers provide cancellation
and deadlines. Chromium runtime tests cover the shipped default-feature
build; imports and native HDL are unavailable in the browser. Coverage derived
names and range labels support grouped/concatenated string literals with
runtime escape decoding. Supported initialized integer/string const fields
resolve in coverage schema options and fold to runtime initializers after
composition, following aliases and supported known widths when initializers
already fit. General storage narrowing, unresolved widths, enums and dynamic
constant evaluation remain gaps.

Temporal rules and waits retain sampled proposition and repeat-bound
values, so later state matching uses the recorded values. Temporal
`change`/`rise`/`fall` also sample Boolean, integer, enumeral and finite real
expressions. The event log retains occurrence counts within a cycle, and
matching evaluates one state per cycle.

Type checking traverses nested value operands, `evaluate` and `new ... with`
bodies, statement values, and temporal rule/wait values. Explicit evaluate,
bit-slice and table-test results retain known kinds. Selected list routines
retain item and list kinds and diagnose definite argument mismatches.
Registered `Type::field`
accesses and `Type::method(...)` signatures also retain kinds, and static
bodies use their declaring namespace without an instance. Bare static method
calls remain unsupported; use the qualified form.

Explicit `is a T(name)` bindings retain their matched types along proven
Boolean guard paths, including short-circuit operands and guarded branches.
Ambiguous joins and possible rebinding remain conservative; general
flow-sensitive narrowing is unfinished.

Retained type annotations now check embedded widths, keyed-list keys and
template/typeof arguments in scope. Definite non-integer widths report E0223;
expressions already replaced during elaboration remain outside this pass.

Present concrete methods now receive interface contract checks for definite
parameter, result, arity and static mismatches (E0311). Missing implementations
remain runtime errors; full signature equivalence remains unfinished.
Composed extensions report E0225 for definite signature changes and inherit
omitted annotations, including substituted templates and when views.

Known variable, assignment, field, parameter and return contexts now type
untyped `evaluate` and `new` expressions. This includes qualified calls,
indexed targets and result metadata retained across TCM suspension. Calls and
expression bodies establish their own contexts. Unknown contexts still need
an explicit type; general bidirectional inference and full name resolution
remain unfinished.

Known list indexes and membership operands now receive definite-kind checks.
Membership accepts scalar lookup and list containment; list-to-list containment
respects duplicate counts without changing either input. Integer/Boolean/
enumeral sets support scalar and contained-list queries. Empty lists are
contained. Full set-domain typing, real-valued set membership and reference
qualification remain unfinished.

Scalar/list/reference aliases default through their declared representation.
Defaulting more than 64 aliases reports a bounded diagnostic; cyclic default
chains are rejected by that bound.

Scheduled instance calls preserve nested callee frames across waits and
blocking resource calls, including calls in assignments, conditions,
arguments, receivers and return expressions. Completed expression values,
operator results and formatted print parts survive resumption without replay.
Scoped `evaluate`/constructor actions, list callbacks, generation/coverage
observation, static methods, `on` blocks and check failure actions remain
atomic and are outside this scheduled value-call support. Static methods are
not TCMs, and on actions prohibit time-consuming actions. Compute arguments now receive the same declared parameter contexts
as ordinary/started calls. Instance events use physical owner identities:
bare, dotted and object-alias references resolve to the same event, while
same-named events on different instances stay separate. Emission receivers
(including indexed/call receivers) evaluate once; hooks and coverage sample
once. Static event paths also work in temporal expressions.

Each created instance owns its expect/assume monitors and expression samples;
failure actions run on that instance. Newly created instances join monitoring,
and declarations without instances create no monitors. Event paths bind when
waits/rules begin; rebinding during an active attempt, full event-specific
timelines and multiple distinct samples within one cycle remain gaps.

List extrema `min`, `max`, `min_index` and `max_index` accept an optional
per-item key expression such as `it.score`. They return the selected
original item or its index; the latest item wins a tie.

List queries `has`, `count`, `all` and `all_indices` accept one boolean
expression with `it` bound to each item. Filtering preserves order and
returns a fresh list; implicit index bindings remain unsupported.
`and_all` and `or_all` also accept an expression and reduce its Boolean
results across the list.
`first`, `last` and their index forms stop at the first match in the
search direction. A search with no match reports `E0402`.
`all_different` checks for duplicate items or expression keys.
`unique()` and `unique(expr)` return the first original item for each
distinct value or key in a fresh list.
`sort()` and `sort(expr)` return stable sorted copies for comparable
integer, real, or string keys of one kind.
`sort_by_field(field)` sorts struct items by a named scalar field.
`get_indices(indexes)` returns a fresh list in index order, including duplicates.
`resize(size)` changes a list in place, keeping its prefix and filling
new slots with the element type's defaults. An optional second argument
supplies an expression evaluated for each new slot. Pass `FALSE` as the
third argument to replace the entire list, and use `UNDEF` as the second
argument to select typed defaults. One call can fill up to 65536 slots.

Coverage starts disabled. Enable it in a `sys.setup()` extension:

```e
extend sys {
    setup() is also {
        set_config(cover, mode, normal, max_int_buckets, 16);
    };
};
```

Declarative options outside the supported group or item scope report `E0224`.
`run --coverage` reports collected data. Mode `off` pauses collection
without clearing counts; `count_only` also collects counts. Boolean
values can enable or disable collection. The bucket limit accepts
0–65536 and can change before the first sampling event. Other
configuration categories/options remain unsupported.
`set_config(cover, at_least, N)` sets the default hit goal before sampling.
`set_config_max(cover, ...)` raises `max_int_buckets` and `at_least`
before sampling and accepts a lower or equal request as a no-op.
Range goals override item goals, which override group/global defaults.
Integral ranges support a bucket width and per-range goal, for example
`range([0..9], "", 3, 2)` creates buckets 0–2, 3–5, 6–8 and 9, each
with goal 2. A named range uses `UNDEF` for its width. Zero-goal buckets
retain counts but do not contribute to bucket grades or show holes.
Explicit range construction is limited to 65536 buckets per item.
Enumeral ranges use declaration order, including aliases and inline
field types. Real items accept finite constant bounds and positive
widths, including supported arithmetic over initialized const fields.
Subdivided intervals are upper-exclusive until the
last bucket, which includes the range endpoint. Basic real bucket
masks support comparisons, Boolean combinations, and bounded interval
classification of real arithmetic. Cross and transition masks use the
same arithmetic proofs on direct sources. Wider unresolved predicates
and general constant/type resolution remain gaps.
Run the independently authored example with
`cargo run -- run examples/coverage_config.e --seed 1 --coverage`.
The range example is `examples/coverage_ranges.e`.

Basic items accept `ignore` and `illegal` Boolean predicates over their own
value and constants. Per-unit `instance_ignore` and `instance_illegal`
also bind `inst` to the containing unit. Excluded observations do not add
hits or derived combinations; wholly excluded buckets leave grades and
holes. Illegal observations add DUT errors after check hooks by default;
`set_config(cover, check_illegal_immediately, TRUE)` reports them at sampling.
The example is `examples/coverage_effects.e`. Simultaneous ignore/illegal
matches currently prefer ignore; this policy and deferred phase ordering
have not been compared against Specman.

Cross/transition `ignore` and `illegal` predicates can use participating
basic scalar items. Transitions also bind `prev_<source>` to the previous
sampled value, even inside one bucket. Instance variants additionally bind
`inst`. Excluded observations do not reach child items; wholly excluded
combinations leave grades. Integral/Boolean classifiers use interval proofs
for supported comparisons, logic, membership and safe arithmetic, then split
uncertain ranges and test concrete witnesses. The per-item refresh budget is
65536 scalar-domain work units, including proofs and concrete checks; excess
work reports E0402. See `examples/coverage_domain_proofs.e` for wide ranges.
Real/string/enumeral sources filter observations without finite grades.
Composite-valued predicate operands remain unsupported; whole-node constant
filters work over nested sources. See `examples/derived_effects.e`.

Crosses and transitions accept their own `when`, `no_collect`,
`instance_no_collect`, `at_least` and `weight` options. A filtered transition
still follows consecutive legal source observations. Derived goals inherit
item → group → runtime precedence; zero goals are ungraded, and hidden
items leave group grades. Crosses and transitions can consume previously
named basic, cross or transition items in the same group. Nested histories
preserve bucket identities and per-unit masks; filtered parents provide no
fresh child source. E0224 diagnoses unknown/forward references, duplicate
names and malformed source counts. Expanded tuples are limited to 65536
scalar components; this is a resource bound, not a standard restriction.
Run `examples/coverage_derived.e` for a filtered cross/transition example
and `examples/coverage_graphs.e` for nested transition history.

Coverage groups can use `per_unit_instance` (or
`per_unit_instance = unit_type`) to keep separate counts for containing
units. Group/basic-item `when` expressions filter sampling; per-unit
`instance_no_collect = inst.flag` expressions filter presentation.
`no_collect` hides an item while preserving its values for crosses and
transitions. See `examples/coverage_units.e` for a runnable unit example.
Scope follows the field tree under `sys`; shared objects use their first
visited path, with the existing bounded instance walk. A detached owner
without the requested containing unit reports an error.

The native HDL bridge has an [explicit xezim qualification profile](docs/HDL_QUALIFICATION.md)
covering signed 32-bit transfers, counter edges, errors, VCD and HDL code
coverage. Startup and command waits are bounded; wider/MVL transfers are
rejected. A separate CI job builds the image and runs the real profile.
Explicit `hdl_run` returns after due SystemVerilog nonblocking updates at the
target tick. The e scheduler advances independently.

## From Slopman to Rustman

In keeping with this repository's policy of honest staged claims, the
mascot above is a status report. Everything here is authored by AI coding
agents under human review, and until the qualification corpus is complete
the honest word for that output is *slop*. Slopman wears his without
embarrassment: he is what this repository currently is — plausible, usefully
wrong in documented ways, and improving with every token.

He is not a permanent appointment. Every reviewed pull request, every
diagnostic fixture that earns its expected output, and every reference run
recorded in [docs/VERIFICATION.md](docs/VERIFICATION.md) burns more tokens
and drains a little more green from the *e*. No date is promised — only the
mechanism: work the staged plan in [docs/ROADMAP.md](docs/ROADMAP.md), keep
every claim matched by its tests, and one day, when enough tokens have been
burned, Slopman will quietly become Rustman. Same letter; less slime. Until
then, no conformance is claimed, and no cleanliness either.

A [differential case runner](qualification/README.md) checks selected native
outputs and can compare an explicitly configured authorized reference
adapter. Its initial corpus is verified natively; it has no qualified Specman
adapter or new reference results yet. CI native-only success is not simulator
compatibility evidence.

## Goals

- Implement the language from independently developed Rust source code.
- Develop a reproducible conformance corpus for syntax, elaboration, random generation, temporal semantics, and coverage.
- Provide a usable CLI first, with an embeddable library and eventual WebAssembly target.
- Eventually integrate with open-source HDL simulators (including SystemVerilog and VHDL backends) via an explicit simulation API.

## Quick start

Requires a recent stable Rust toolchain supporting edition 2024.

```sh
cargo test
cargo run -- tokens examples/packet.e   # tokenize (does not parse)
cargo run -- parse examples/packet.e    # parse and print the AST or diagnostics
cargo run -- elab examples/methods_types.e  # fold like/extend, print the types
cargo run -- run --seed 1 examples/reference_subset.e  # execute sys.run()
```

With Docker, no local Rust toolchain is needed, and the pumpkin solver
feature can be verified on machines without a C compiler:

```sh
docker compose build               # build the toolchain image
docker compose run --rm verify     # fmt + clippy + tests, all features
docker compose run --rm demo       # run and elaborate the example programs
docker compose run --rm mixed      # mixed e + SystemVerilog testcase (xezim)
docker compose run --rm qualify-hdl # assert the explicit xezim VPI profile
docker compose run --rm toolchain  # interactive shell in the container
```

`hdl_load(file, top)` uses the platform default simulator. Supply a third
string argument to select a registered backend, for example
`hdl_load("counter.sv", "top", "xezim")` on native builds. Unknown names
report the available backends.

`run` executes the built-in `sys` unit's `run()` methods. Every run takes
an explicit `--seed` and is fully deterministic per backend. By default
`gen` is a rejection sampler; translatable `keep` constraints solve
instead — linear ones through the backend conjunction solver (the
`solver-pumpkin` cargo feature), non-linear polynomial ones through a
feature-independent bounded enumeration solver — and everything else
falls back to rejection sampling (see `src/interp.rs` for the exact
semantics and its honest limits).

Use `e1647 run --solver enumerate <source.e>` to select bounded integer
enumeration, including for linear problems. `--solver pumpkin` selects
the Pumpkin backend in builds with `solver-pumpkin`. `auto` is the
default. Unsupported problems fall back to seeded runtime sampling.
Rust callers can supply a `SolverBackend` to `interp::run_with_solver`.

## Repository layout

| Path | Contents |
| --- | --- |
| `src/` | The Rust crate (`lexer`, `ast`, `diagnostic`, `parser`, `check`, `elab`, `builtins`, `interp`, `solve`, `hdl`) and the `e1647` CLI |
| `c/` | The VPI control bridge for mixed e + SystemVerilog testcases (simulated by xezim; see `examples/mixed_counter.e`) |
| `Dockerfile`, `compose.yml` | The toolchain container (see Quick start) |
| `tests/` | Integration tests and `tests/fixtures/` diagnostic fixtures |
| `examples/` | Small e-language sources used by tests and the CLI |
| `docs/` | Architecture, roadmap, status inventory, references and the verification log |
| `external/` | Pinned read-only reference repositories (see [external/README.md](external/README.md)) |
| `slopman-logo.png`, `rustman-logo.png` | The project mascot, present and prospective (see [From Slopman to Rustman](#from-slopman-to-rustman)) |

## Working on this repository

**Humans do not edit files here.** All changes are made by AI coding agents
and land through reviewed pull requests — see
[CONTRIBUTING.md](CONTRIBUTING.md). Agents follow
[AGENTS.md](AGENTS.md).

Verification before any pull request:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Reference runs against the Cadence Specman implementation use
[EDA Playground](https://www.edaplayground.com). Credentials are read from a
gitignored `.env` file (copy `.env.example`); they must never be committed.
The automation playbook (login, run setup, reading logs, saving) lives at
[skills/edaplayground/SKILL.md](skills/edaplayground/SKILL.md); reference
rules and lawful access to the IEEE 1647 standard are described in
[docs/REFERENCES.md](docs/REFERENCES.md).

## Standards and trademarks

This is an independent project targeting the IEEE 1647 _e_ language. The IEEE standard is copyrighted and must be obtained through appropriate channels; this repository does not redistribute the standard or proprietary Specman software.

**Specman®** is a registered trademark of Cadence Design Systems, Inc. This project is not affiliated with, sponsored by, or endorsed by Cadence Design Systems, Inc. References to Specman, if any, are descriptive only.

## License

Licensed under [Apache-2.0](LICENSE).

Contributions should be independently authored, without copying proprietary compiler/runtime code or proprietary verification libraries.
